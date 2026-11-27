use jx2_data::aes_tab::{aes256_decrypt_block, aes256_encrypt_block, encode_hex_aes256_cbc};
use jx2_data::{
    decode_hex_aes256_cbc, default_client_tab_aes_key, load_tab_bytes_from_vfs, load_tab_from_vfs,
    DataError, TabAesKey, XxConfig,
};
use jx2_vfs::{FindFileMode, Vfs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn nist_fips197_appendix_c3_aes256_kat() {
    // NIST FIPS-197 Appendix C.3 (AES-256):
    // Key        = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
    // Plaintext  = 00112233445566778899aabbccddeeff
    // Ciphertext = 8ea2b7ca516745bfeafc49904b496089
    let key: [u8; 32] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d,
        0x1e, 0x1f,
    ];
    let plaintext: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let expected_ciphertext: [u8; 16] = [
        0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49, 0x60,
        0x89,
    ];

    let encrypted = aes256_encrypt_block(plaintext, &key);
    assert_eq!(encrypted, expected_ciphertext);

    let decrypted = aes256_decrypt_block(expected_ciphertext, &key);
    assert_eq!(decrypted, plaintext);
}

#[test]
fn round_trip_cbc_and_pkcs7_lengths() {
    let key = default_client_tab_aes_key();
    assert_eq!(&key.key[..16], b"pz$f&qliovm[qkfh");
    assert_eq!(&key.key[16..], b"0000000000000000");
    assert_eq!(&key.iv, b"igjFoaO@xs7Tlq3j");

    // Test empty, sub-block, exact-block (full 16-byte pad), and multi-block payloads.
    for len in [0usize, 1, 15, 16, 17, 31, 32, 47] {
        let payload: Vec<u8> = (0..len).map(|i| (i * 7 + 3) as u8).collect();
        let hex_ct = encode_hex_aes256_cbc(&payload, &key);
        let decoded = decode_hex_aes256_cbc(&hex_ct, &key).expect("round-trip decode");
        assert_eq!(decoded, payload, "failed round-trip for len={len}");

        // Lowercase hex must also be accepted.
        let lower_hex: Vec<u8> = hex_ct.iter().map(u8::to_ascii_lowercase).collect();
        let decoded_lower =
            decode_hex_aes256_cbc(&lower_hex, &key).expect("lowercase hex round-trip");
        assert_eq!(decoded_lower, payload);
    }
}

#[test]
fn xx_config_parse_and_requires_decode() {
    let raw = b"[Main]\r\nSwitch=1\r\n\r\n[FilePath_X]\r\nX_1=\\settings\\skill\\skills.txt\r\nX_2=settings/skill/skill_res.txt\r\nCount=2\r\n";
    let cfg = XxConfig::parse(raw).expect("parse xx_config");
    assert!(cfg.enabled);
    assert!(cfg.requires_decode(r"\settings\skill\skills.txt"));
    assert!(cfg.requires_decode("settings/skill/skills.txt"));
    assert!(cfg.requires_decode("/SETTINGS/SKILL/SKILL_RES.TXT"));
    assert!(!cfg.requires_decode(r"\settings\skill\missles.txt"));

    let disabled_raw =
        b"[Main]\r\nSwitch=0\r\n[FilePath_X]\r\nX_1=\\settings\\skill\\skills.txt\r\nCount=1\r\n";
    let disabled_cfg = XxConfig::parse(disabled_raw).expect("parse disabled xx_config");
    assert!(!disabled_cfg.enabled);
    assert!(!disabled_cfg.requires_decode(r"\settings\skill\skills.txt"));
}

#[test]
fn synthetic_vfs_switch_1_decrypts_tab_and_switch_0_passes_through() {
    let temp = TempDirGuard::new("jx2_aes_tab_switch");
    let settings_dir = temp.path.join("settings");
    let skill_dir = settings_dir.join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create skill dir");

    let plain_tsv = "ID\tName\tMaxLevel\r\n1\tNormalAttack\t1\r\n26\tGoldenBell\t10\r\n";
    let key = default_client_tab_aes_key();
    let encrypted_hex = encode_hex_aes256_cbc(plain_tsv.as_bytes(), &key);

    // 1. Switch=1 with encrypted skills.txt and plaintext missles.txt
    std::fs::write(
        settings_dir.join("xx_config.ini"),
        "[Main]\r\nSwitch=1\r\n[FilePath_X]\r\nX_1=\\settings\\skill\\skills.txt\r\nCount=1\r\n",
    )
    .expect("write xx_config.ini");
    std::fs::write(skill_dir.join("skills.txt"), &encrypted_hex).expect("write encrypted skills");
    std::fs::write(skill_dir.join("missles.txt"), "ID\tSpeed\r\n74\t12\r\n")
        .expect("write plaintext missles");

    let vfs = Vfs::new(&temp.path, FindFileMode::DiskFirst);
    let raw_decoded =
        load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skills.txt").expect("load encrypted bytes");
    assert_eq!(raw_decoded, plain_tsv.as_bytes());

    let doc = load_tab_from_vfs(&vfs, "settings/skill/skills.txt").expect("load encrypted tab");
    assert_eq!(doc.row_count(), 2);
    assert_eq!(doc.get_str_by_name(1, "Name"), Some("GoldenBell"));

    // Unlisted file remains plaintext even with Switch=1
    let missles = load_tab_from_vfs(&vfs, r"\settings\skill\missles.txt").expect("load missles");
    assert_eq!(missles.get_int_by_name(0, "Speed"), Some(12));

    // 2. Switch=0 passes plaintext through for skills.txt
    std::fs::write(
        settings_dir.join("xx_config.ini"),
        "[Main]\r\nSwitch=0\r\n[FilePath_X]\r\nX_1=\\settings\\skill\\skills.txt\r\nCount=1\r\n",
    )
    .expect("write Switch=0 xx_config.ini");
    std::fs::write(skill_dir.join("skills.txt"), plain_tsv).expect("write plaintext skills");

    let raw_plain =
        load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skills.txt").expect("load plaintext bytes");
    assert_eq!(raw_plain, plain_tsv.as_bytes());
    let doc_plain =
        load_tab_from_vfs(&vfs, r"\settings\skill\skills.txt").expect("load plaintext tab");
    assert_eq!(doc_plain.row_count(), 2);
    assert_eq!(doc_plain.get_str_by_name(0, "Name"), Some("NormalAttack"));
}

#[test]
fn corrupt_hex_and_bad_padding_return_decryption_failed_without_fallback() {
    let key = TabAesKey {
        key: *b"0123456789abcdef0123456789abcdef",
        iv: *b"abcdef0123456789",
    };

    // Non-hex plaintext must fail rather than falling back.
    assert!(matches!(
        decode_hex_aes256_cbc(b"ID\tName\r\n1\tTest\r\n", &key),
        Err(DataError::DecryptionFailed(_))
    ));
    // Empty and odd-length hex must fail.
    assert!(matches!(
        decode_hex_aes256_cbc(b"", &key),
        Err(DataError::DecryptionFailed(_))
    ));
    assert!(matches!(
        decode_hex_aes256_cbc(b"001", &key),
        Err(DataError::DecryptionFailed(_))
    ));
    // Non-block-aligned hex ciphertext (15 bytes = 30 hex chars).
    assert!(matches!(
        decode_hex_aes256_cbc(b"00112233445566778899AABBCCDDEE", &key),
        Err(DataError::DecryptionFailed(_))
    ));

    // Corrupt ciphertext flipping a bit in the final padding block (16-byte plaintext -> 2 blocks).
    let mut valid_hex = encode_hex_aes256_cbc(b"0123456789abcdef", &key);
    let last = valid_hex.len() - 1;
    valid_hex[last] = if valid_hex[last] == b'0' { b'1' } else { b'0' };
    assert!(matches!(
        decode_hex_aes256_cbc(&valid_hex, &key),
        Err(DataError::DecryptionFailed(_))
    ));

    // VFS path with Switch=1 and unencrypted TSV in skills.txt must fail with DecryptionFailed, not fall back!
    let temp = TempDirGuard::new("jx2_aes_tab_corrupt");
    let settings_dir = temp.path.join("settings");
    let skill_dir = settings_dir.join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create skill dir");

    std::fs::write(
        settings_dir.join("xx_config.ini"),
        "[Main]\r\nSwitch=1\r\n[FilePath_X]\r\nX_1=\\settings\\skill\\skills.txt\r\nCount=1\r\n",
    )
    .expect("write xx_config.ini");
    std::fs::write(
        skill_dir.join("skills.txt"),
        "ID\tName\r\n1\tUnencryptedFallbackTrap\r\n",
    )
    .expect("write unencrypted skills.txt");

    let vfs = Vfs::new(&temp.path, FindFileMode::DiskFirst);
    assert!(matches!(
        load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skills.txt"),
        Err(DataError::DecryptionFailed(_))
    ));
    assert!(matches!(
        load_tab_from_vfs(&vfs, r"\settings\skill\skills.txt"),
        Err(DataError::DecryptionFailed(_))
    ));
}

#[test]
fn real_original_update_pak_skills_and_skill_res_decrypt_when_present() {
    let client_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let update_pak = client_dir.join("data").join("update_c.pak");
    if !update_pak.is_file() {
        return;
    }

    let mut vfs = Vfs::new(client_dir, FindFileMode::PakFirst);
    vfs.load_package(&update_pak).expect("load update_c.pak");

    let skills_bytes =
        load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skills.txt").expect("decrypt skills.txt");
    assert_eq!(skills_bytes.len(), 384_404);
    let skills_doc =
        load_tab_from_vfs(&vfs, r"\settings\skill\skills.txt").expect("parse skills.txt");
    assert_eq!(skills_doc.row_count(), 2_234);
    assert_eq!(skills_doc.col_count(), 61);

    let skill_res_bytes = load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skill_res.txt")
        .expect("decrypt skill_res.txt");
    assert_eq!(skill_res_bytes.len(), 646_450);
    let skill_res_doc =
        load_tab_from_vfs(&vfs, r"\settings\skill\skill_res.txt").expect("parse skill_res.txt");
    assert_eq!(skill_res_doc.row_count(), 1_774);
    assert_eq!(skill_res_doc.col_count(), 44);
}
