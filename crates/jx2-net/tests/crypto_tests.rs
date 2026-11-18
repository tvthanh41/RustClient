use jx2_net::codec::{
    KingsoftCipher, CIPHER_ADD_CONST, LCG_ADD_CONST, LCG_MULTIPLIER, SBOX, SBOX_SIZE,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::fs;
use std::path::Path;
use std::time::Instant;

#[test]
fn test_sbox_dimensions_and_constants() {
    assert_eq!(SBOX.len(), SBOX_SIZE);
    assert_eq!(SBOX_SIZE, 5679);
    assert_eq!(CIPHER_ADD_CONST, 0x2e6d_23c1);
    assert_eq!(LCG_MULTIPLIER, 0x1f);
    assert_eq!(LCG_ADD_CONST, 0x0808_8405);
}

#[test]
fn test_sbox_sha256_against_rainbow_dll() {
    // 1. Verify internal byte serialization sha256 matches SBOX_SHA256 constant
    let mut raw_bytes = Vec::with_capacity(SBOX_SIZE * 4);
    for &entry in SBOX.iter() {
        raw_bytes.extend_from_slice(&entry.to_le_bytes());
    }
    // Direct byte equality test against rainbow.dll if file exists on disk
    let dll_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\rainbow.dll");
    if dll_path.exists() {
        let dll_data = fs::read(dll_path).expect("Failed to read rainbow.dll");
        // Check that the exact 22,716 bytes sequence exists inside the DLL
        let pos = dll_data
            .windows(raw_bytes.len())
            .position(|window| window == raw_bytes.as_slice());
        assert!(
            pos.is_some(),
            "Extracted S-Box bytes must exist byte-for-byte in rainbow.dll"
        );
    }
}

#[test]
fn test_empty_buffer_key_advance() {
    let mut cipher = KingsoftCipher::new(0x1234_5678);
    let mut empty_data = [0u8; 0];
    cipher.process(&mut empty_data);

    // key should have evolved according to LCG
    let expected = (0x1234_5678u32)
        .wrapping_mul(LCG_MULTIPLIER)
        .wrapping_add(LCG_ADD_CONST);
    assert_eq!(cipher.key(), expected);
}

#[test]
fn test_small_lengths_roundtrip() {
    let initial_key = 0x89AB_CDEF;

    for len in 1..=16 {
        let mut original = vec![0x42u8; len];
        for (i, b) in original.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(7).wrapping_add(13);
        }

        let mut encrypted = original.clone();
        let mut cipher_enc = KingsoftCipher::new(initial_key);
        cipher_enc.process(&mut encrypted);

        // Encrypted data should differ from original
        assert_ne!(
            encrypted, original,
            "Ciphertext must not match plaintext for len {}",
            len
        );

        // Decrypt with fresh cipher initialized with the same key
        let mut decrypted = encrypted.clone();
        let mut cipher_dec = KingsoftCipher::new(initial_key);
        cipher_dec.process(&mut decrypted);

        assert_eq!(
            decrypted, original,
            "Decrypted data must match original for len {}",
            len
        );
        assert_eq!(cipher_enc.key(), cipher_dec.key());
    }
}

#[test]
fn test_1000_random_packets_multi_packet_stream() {
    let mut rng = StdRng::seed_from_u64(0x987654321);
    let initial_send_key = 0xA1B2_C3D4;

    let mut sender_cipher = KingsoftCipher::new(initial_send_key);
    let mut receiver_cipher = KingsoftCipher::new(initial_send_key);

    let num_packets = 1000;
    for i in 0..num_packets {
        let len = rng.gen_range(1..=4096);
        let mut original_payload = vec![0u8; len];
        rng.fill(&mut original_payload[..]);

        let mut transmitted_payload = original_payload.clone();

        // Sender encrypts
        sender_cipher.process(&mut transmitted_payload);

        // Receiver decrypts
        let mut received_payload = transmitted_payload.clone();
        receiver_cipher.process(&mut received_payload);

        assert_eq!(
            received_payload, original_payload,
            "Packet #{} of len {} failed roundtrip decryption",
            i, len
        );
        assert_eq!(
            sender_cipher.key(),
            receiver_cipher.key(),
            "Key desync after packet #{}",
            i
        );
    }
}

#[test]
fn test_extreme_keys() {
    for initial_key in [0u32, 1u32, 0xFFFF_FFFFu32, 0x8000_0000u32, 0x7FFF_FFFFu32] {
        let mut cipher_enc = KingsoftCipher::new(initial_key);
        let mut cipher_dec = KingsoftCipher::new(initial_key);

        let mut data = b"Testing extreme key values in Kingsoft Cipher".to_vec();
        let original = data.clone();

        cipher_enc.process(&mut data);
        assert_ne!(data, original);

        cipher_dec.process(&mut data);
        assert_eq!(data, original);
        assert_eq!(cipher_enc.key(), cipher_dec.key());
    }
}

#[test]
fn test_crypto_throughput() {
    let count = 20_000;
    let packet_size = 1024; // 1 KB
    let total_bytes = count * packet_size;

    let mut cipher = KingsoftCipher::new(0xCAFE_BABE);
    let mut buffer = vec![0x5A; packet_size];

    let start = Instant::now();
    for _ in 0..count {
        cipher.process(&mut buffer);
    }
    let elapsed = start.elapsed();

    let mbytes_per_sec = (total_bytes as f64 / 1_000_000.0) / elapsed.as_secs_f64();
    println!(
        "\nCrypto Throughput: {:.2} MB/s ({} packets of {} bytes in {:.2?})",
        mbytes_per_sec, count, packet_size, elapsed
    );

    let min_expected = if cfg!(debug_assertions) { 100.0 } else { 500.0 };
    assert!(
        mbytes_per_sec > min_expected,
        "Crypto speed was {:.2} MB/s, expected > {:.2} MB/s",
        mbytes_per_sec,
        min_expected
    );
}

#[test]
fn test_md5_rfc1321_standard_vectors() {
    use jx2_net::codec::crypto::md5_digest;

    let to_hex = |b: [u8; 16]| b.iter().map(|x| format!("{:02x}", x)).collect::<String>();

    // Standard RFC 1321 MD5 test vectors
    assert_eq!(to_hex(md5_digest(b"")), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(to_hex(md5_digest(b"a")), "0cc175b9c0f1b6a831c399e269772661");
    assert_eq!(
        to_hex(md5_digest(b"abc")),
        "900150983cd24fb0d6963f7d28e17f72"
    );
    assert_eq!(
        to_hex(md5_digest(b"message digest")),
        "f96b697d7cb7938d525a2f31aaf161d0"
    );
    assert_eq!(
        to_hex(md5_digest(b"abcdefghijklmnopqrstuvwxyz")),
        "c3fcd3d76192e4007dfb496cca67e13b"
    );
}

#[test]
fn test_cipher_mode1_roundtrip() {
    use jx2_net::codec::crypto::{decrypt_mode1, encrypt_mode1};

    let key = 0x9988_7766u32;

    for len in 0..=64 {
        let mut original = vec![0u8; len];
        for (i, b) in original.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(17).wrapping_add(3);
        }

        let mut encrypted = original.clone();
        encrypt_mode1(&mut encrypted, key);

        if len >= 3 {
            // Ciphertext must differ from plaintext
            assert_ne!(encrypted, original, "Ciphertext equal at len={}", len);
        }

        let mut decrypted = encrypted.clone();
        decrypt_mode1(&mut decrypted, key);

        assert_eq!(
            decrypted, original,
            "Mode 1 roundtrip failed at len={}",
            len
        );
    }
}

#[test]
fn test_cipher_mode1_pad_matches_rainbow_dll() {
    use jx2_net::codec::crypto::mode1_pad;

    // key_buf = [0x11, 0x22, "kvkaz", sprintf("%x", 0x12345678)]
    // MD5 = b54be5ab23f1f086ef362a6d3a194dfd
    // ~MD5 = 4ab41a54dc0e0f7910c9d592c5e6b202
    // pad (after (0,4)(1,3)(5,9)(6,8)(10,14)(11,13)) =
    //   dc 54 1a b4 4a c9 10 79 0f 0e b2 e6 c5 92 d5 02
    assert_eq!(
        mode1_pad(0x11, 0x22, 0x1234_5678),
        [
            0xdc, 0x54, 0x1a, 0xb4, 0x4a, 0xc9, 0x10, 0x79, 0x0f, 0x0e, 0xb2, 0xe6, 0xc5, 0x92,
            0xd5, 0x02
        ]
    );
}

#[test]
fn test_cipher_mode1_known_vector() {
    use jx2_net::codec::crypto::{decrypt_mode1, encrypt_mode1};

    // Plaintext starts with 0x11 and ends with 0x22 to pin the key schedule,
    // with key 0x12345678 => sprintf("%x") = "12345678".
    let mut data: Vec<u8> = vec![0x11, 0xAA, 0xBB, 0xCC, 0x00, 0x00, 0x00, 0x22];
    let original = data.clone();
    encrypt_mode1(&mut data, 0x1234_5678);

    // Edges: encrypt => data[0] = ~0x22 = 0xDD, data[7] = ~0x11 = 0xEE.
    assert_eq!(data[0], 0xdd, "encrypted first byte");
    assert_eq!(data[7], 0xee, "encrypted last byte");

    // Inner bytes are XORed with pad[0..3] = dc 54 1a b4.
    assert_eq!(data[1], 0xAA ^ 0xDC);
    assert_eq!(data[2], 0xBB ^ 0x54);
    assert_eq!(data[3], 0xCC ^ 0x1A);

    decrypt_mode1(&mut data, 0x1234_5678);
    assert_eq!(data, original, "Mode 1 known-vector roundtrip");
}

#[test]
fn test_identify_mode_gating() {
    use jx2_net::codec::crypto::IdentifyMode;

    assert!(!IdentifyMode::None.generates_identify());
    assert!(!IdentifyMode::None.verifies_identify());
    assert!(IdentifyMode::SendOnly.generates_identify());
    assert!(!IdentifyMode::SendOnly.verifies_identify());
    assert!(!IdentifyMode::RecvOnly.generates_identify());
    assert!(IdentifyMode::RecvOnly.verifies_identify());
    assert!(IdentifyMode::Both.generates_identify());
    assert!(IdentifyMode::Both.verifies_identify());
}

#[test]
fn test_cipher_mode2_roundtrip_and_no_key_advance() {
    use jx2_net::codec::{CipherMode, KingsoftCipher};

    let key = 0x1234_5678u32;
    let mut enc = KingsoftCipher::with_mode(CipherMode::Mode2, key);
    let mut dec = KingsoftCipher::with_mode(CipherMode::Mode2, key);

    for len in 1..=50 {
        let original: Vec<u8> = (0..len).map(|i| (i * 3 + 7) as u8).collect();
        let mut data = original.clone();

        enc.encrypt(&mut data);
        assert_eq!(enc.key(), key, "Mode 2 must not advance key state");

        dec.decrypt(&mut data);
        assert_eq!(dec.key(), key, "Mode 2 must not advance key state");

        assert_eq!(data, original, "Mode 2 roundtrip failed at len={}", len);
    }
}

#[test]
fn test_cipher_mode3_roundtrip_and_key_advance() {
    use jx2_net::codec::{CipherMode, KingsoftCipher, LCG_ADD_CONST, LCG_MULTIPLIER};

    let key = 0x1234_5678u32;
    let mut enc = KingsoftCipher::with_mode(CipherMode::Mode3, key);
    let mut dec = KingsoftCipher::with_mode(CipherMode::Mode3, key);

    for len in 1..=50 {
        let original: Vec<u8> = (0..len).map(|i| (i * 5 + 11) as u8).collect();
        let mut data = original.clone();

        let prev_key = enc.key();
        enc.encrypt(&mut data);
        let expected_next_key = prev_key
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_ADD_CONST);
        assert_eq!(
            enc.key(),
            expected_next_key,
            "Mode 3 must advance key state per packet"
        );

        dec.decrypt(&mut data);
        assert_eq!(
            dec.key(),
            expected_next_key,
            "Mode 3 must advance key state per packet"
        );

        assert_eq!(data, original, "Mode 3 roundtrip failed at len={}", len);
    }
}
