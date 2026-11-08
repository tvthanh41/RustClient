//! Kiểm thử bảng mã TCVN3 (Task-08-01).
//!
//! Bảng kỳ vọng dưới đây được khai báo **độc lập** với `TCVN3_HIGH_TABLE` trong
//! `src/encoding/tcvn3.rs` (dùng ký tự Unicode trực tiếp thay vì escape) để phép so
//! khớp thực sự bắt được lỗi sao chép.

use std::collections::HashSet;
use std::path::PathBuf;

use jx2_text::{
    char_to_tcvn3, tcvn3_byte_to_char, tcvn3_to_utf8, utf8_to_tcvn3, TcvnEncodeMode, TextError,
    TCVN3_HIGH_TABLE,
};
use jx2_vfs::PakArchive;

/// Bảng kỳ vọng cho byte `0x80..=0xFF` (128 ký tự), khai báo độc lập.
#[rustfmt::skip]
const EXPECTED_HIGH: [char; 128] = [
    // 0x80
    'À', 'Ả', 'Ã', 'Á', 'Ạ', 'Ặ', 'Ậ', 'È',
    // 0x88
    'Ẻ', 'Ẽ', 'É', 'Ẹ', 'Ệ', 'Ì', 'Ỉ', 'Ĩ',
    // 0x90
    'Í', 'Ị', 'Ò', 'Ỏ', 'Õ', 'Ó', 'Ọ', 'Ộ',
    // 0x98
    'Ờ', 'Ở', 'Ỡ', 'Ớ', 'Ợ', 'Ù', 'Ủ', 'Ũ',
    // 0xA0: NBSP rồi Ă Â Ê Ô Ơ Ư Đ
    '\u{00A0}', 'Ă', 'Â', 'Ê', 'Ô', 'Ơ', 'Ư', 'Đ',
    // 0xA8: ă â ê ô ơ ư đ Ằ
    'ă', 'â', 'ê', 'ô', 'ơ', 'ư', 'đ', 'Ằ',
    // 0xB0: dấu tổ hợp grave, hook above, tilde, acute, dot below; rồi à ả ã
    '\u{0300}', '\u{0309}', '\u{0303}', '\u{0301}', '\u{0323}', 'à', 'ả', 'ã',
    // 0xB8: á ạ Ẳ ằ ẳ ẵ ắ Ẵ
    'á', 'ạ', 'Ẳ', 'ằ', 'ẳ', 'ẵ', 'ắ', 'Ẵ',
    // 0xC0: Ắ Ầ Ẩ Ẫ Ấ Ề ặ ầ
    'Ắ', 'Ầ', 'Ẩ', 'Ẫ', 'Ấ', 'Ề', 'ặ', 'ầ',
    // 0xC8: ẩ ẫ ấ ậ è Ể ẻ ẽ
    'ẩ', 'ẫ', 'ấ', 'ậ', 'è', 'Ể', 'ẻ', 'ẽ',
    // 0xD0: é ẹ ề ể ễ ế ệ ì
    'é', 'ẹ', 'ề', 'ể', 'ễ', 'ế', 'ệ', 'ì',
    // 0xD8: ỉ Ễ Ế Ồ ĩ í ị ò
    'ỉ', 'Ễ', 'Ế', 'Ồ', 'ĩ', 'í', 'ị', 'ò',
    // 0xE0: Ổ ỏ õ ó ọ ồ ổ ỗ
    'Ổ', 'ỏ', 'õ', 'ó', 'ọ', 'ồ', 'ổ', 'ỗ',
    // 0xE8: ố ộ ờ ở ỡ ớ ợ ù
    'ố', 'ộ', 'ờ', 'ở', 'ỡ', 'ớ', 'ợ', 'ù',
    // 0xF0: Ỗ ủ ũ ú ụ ừ ử ữ
    'Ỗ', 'ủ', 'ũ', 'ú', 'ụ', 'ừ', 'ử', 'ữ',
    // 0xF8: ứ ự ỳ ỷ ỹ ý ỵ Ố
    'ứ', 'ự', 'ỳ', 'ỷ', 'ỹ', 'ý', 'ỵ', 'Ố',
];

#[test]
fn ac1_table_matches_authoritative_reference() {
    assert_eq!(TCVN3_HIGH_TABLE.len(), EXPECTED_HIGH.len());
    for (i, (actual, expected)) in TCVN3_HIGH_TABLE
        .iter()
        .zip(EXPECTED_HIGH.iter())
        .enumerate()
    {
        let byte = 0x80 + i as u8;
        assert_eq!(
            actual, expected,
            "byte 0x{byte:02X}: bảng crate = U+{:04X} ({actual:?}), kỳ vọng = U+{:04X} ({expected:?})",
            *actual as u32, *expected as u32
        );
        assert_eq!(tcvn3_byte_to_char(byte), *expected);
    }
}

#[test]
fn ac1_table_is_injective_without_holes() {
    let unique: HashSet<char> = TCVN3_HIGH_TABLE.iter().copied().collect();
    assert_eq!(unique.len(), 128, "bảng phải không có ký tự trùng");
    assert!(
        !TCVN3_HIGH_TABLE.contains(&'\u{FFFD}'),
        "bảng không được chứa ký tự thay thế"
    );
}

#[test]
fn ac2_ascii_is_identity_and_borrowed() {
    for b in 0u8..0x80 {
        assert_eq!(tcvn3_byte_to_char(b), b as char);
        assert_eq!(char_to_tcvn3(b as char), Some(b));
    }

    let ascii = b"Hello, JX2!";
    let decoded = tcvn3_to_utf8(ascii);
    assert!(matches!(decoded, std::borrow::Cow::Borrowed(_)));
    assert_eq!(decoded, "Hello, JX2!");
}

#[test]
fn ac2_real_vietnamese_words() {
    // "Nhạc" — 0xB9 = ạ
    assert_eq!(tcvn3_to_utf8(b"Nh\xb9c"), "Nhạc");
    // "Biện Kinh" — 0xD6 = ệ
    assert_eq!(tcvn3_to_utf8(b"Bi\xd6n Kinh"), "Biện Kinh");
    // "Thiếu Lâm" — 0xD5 = ế, 0xA9 = â
    assert_eq!(tcvn3_to_utf8(b"Thi\xd5u L\xa9m"), "Thiếu Lâm");
    // "Chủng loại vật phẩm" — 0xF1 = ủ, 0xB9 = ạ, 0xCB = ậ, 0xC8 = ẩ
    assert_eq!(
        tcvn3_to_utf8(b"Ch\xf1ng lo\xb9i v\xcbt ph\xc8m"),
        "Chủng loại vật phẩm"
    );
    // "Võ Lâm" — 0xE2 = õ (byte mà bảng cũ ánh xạ sai thành 'ọ')
    assert_eq!(tcvn3_to_utf8(b"V\xe2 L\xa9m"), "Võ Lâm");
    // "Hoàn thành" — 0xB5 = à
    assert_eq!(tcvn3_to_utf8(b"Ho\xb5n th\xb5nh"), "Hoàn thành");
}

#[test]
fn ac3_roundtrip_is_total_on_both_directions() {
    for b in 0u8..=0xFF {
        let ch = tcvn3_byte_to_char(b);
        assert_eq!(
            char_to_tcvn3(ch),
            Some(b),
            "byte 0x{b:02X} không round-trip"
        );
    }

    for (i, &ch) in TCVN3_HIGH_TABLE.iter().enumerate() {
        let s = ch.to_string();
        let byte =
            utf8_to_tcvn3(&s, TcvnEncodeMode::Strict).expect("ký tự thuộc bảng phải mã hóa được");
        assert_eq!(&*byte, &[0x80 + i as u8][..]);
    }
}

#[test]
fn ac3_strict_reports_position_and_char() {
    let err = utf8_to_tcvn3("Việt€Nam", TcvnEncodeMode::Strict).unwrap_err();
    let TextError::UnmappableChar { ch, code, index } = err else {
        panic!("phải là UnmappableChar, nhận được {err:?}");
    };
    assert_eq!(ch, '€');
    assert_eq!(code, 0x20AC);
    assert_eq!(index, 4, "vị trí tính theo char: V-i-ệ-t-€");
}

#[test]
fn ac3_replace_mode_uses_question_mark() {
    let encoded =
        utf8_to_tcvn3("Việt€Nam", TcvnEncodeMode::Replace).expect("Replace không bao giờ lỗi");
    assert_eq!(&*encoded, &b"Vi\xd6t?Nam"[..]);
}

#[test]
fn ac3_ascii_encode_is_borrowed() {
    let encoded = utf8_to_tcvn3("ABCDEF", TcvnEncodeMode::Strict).unwrap();
    assert!(matches!(encoded, std::borrow::Cow::Borrowed(_)));
}

#[test]
fn ac6_no_panic_on_arbitrary_byte_streams() {
    // Sinh 12.800 luồng byte xác định (LCG) — mọi byte 0x00..=0xFF đều phải round-trip.
    let mut state: u64 = 0x1234_5678_9ABC_DEF0;
    for len in 0..64usize {
        for _ in 0..200 {
            let mut bytes = vec![0u8; len];
            for slot in bytes.iter_mut() {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                *slot = (state >> 33) as u8;
            }

            let decoded = tcvn3_to_utf8(&bytes);
            assert_eq!(decoded.chars().count(), bytes.len());
            let reencoded = utf8_to_tcvn3(&decoded, TcvnEncodeMode::Strict)
                .expect("mọi ký tự TCVN3 phải mã hóa lại được");
            assert_eq!(&*reencoded, &bytes[..], "round-trip lệch ở len={len}");
        }
    }
}

// ---------------------------------------------------------------------------
// Kiểm thử dữ liệu thật từ client 2021 (bỏ qua nếu không có thư mục client).
// ---------------------------------------------------------------------------

fn client_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        let dir = PathBuf::from(dir);
        if dir.exists() {
            return Some(dir);
        }
    }
    let default = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    default.exists().then_some(default)
}

fn read_pak_entry(pak_name: &str, hash: u32) -> Option<Vec<u8>> {
    let dir = client_data_dir()?;
    let path: PathBuf = dir.join(pak_name);
    if !path.exists() {
        println!("Bỏ qua: không tìm thấy {}", path.display());
        return None;
    }
    let archive = PakArchive::open(&path).expect("mở được pak");
    Some(archive.read_file_by_hash(hash).expect("đọc được entry"))
}

fn assert_contains_decoded(pak: &str, hash: u32, needle: &str) {
    let Some(bytes) = read_pak_entry(pak, hash) else {
        return;
    };
    let text = tcvn3_to_utf8(&bytes);
    assert!(
        text.contains(needle),
        "entry 0x{hash:08X} của {pak} phải chứa {needle:?} (độ dài {})",
        bytes.len()
    );
}

#[test]
fn ac2_real_data_settings_pak_216() {
    // settings.pak[216] chứa "TopRegion_0=V<0xE2> L<0xA9>m 2"
    assert_contains_decoded("settings.pak", 0x9ccc_5641, "Võ Lâm 2");
}

#[test]
fn ac2_real_data_settings_pak_19() {
    // settings.pak[19] chứa "Hoàn thành chuỗi nhiệm vụ T..."
    assert_contains_decoded("settings.pak", 0x0d9a_dd2b, "Hoàn thành chuỗi nhiệm vụ");
}

#[test]
fn ac2_real_data_ui_pak_112() {
    // ui.pak[112] chứa "$Text=Ta lµ néi dung chÝnh"
    assert_contains_decoded("ui.pak", 0x3fe8_b771, "Ta là nội dung chính");
}

/// Mọi byte TCVN3 phải ứng với đúng một `char` (giải mã bảo toàn 1-1).
#[test]
fn ac2_real_data_bulk_decoding_is_lossless() {
    let Some(dir) = client_data_dir() else {
        println!("Bỏ qua: không có thư mục client");
        return;
    };
    let path: PathBuf = dir.join("settings.pak");
    if !path.exists() {
        return;
    }
    let archive = PakArchive::open(&path).expect("mở settings.pak");
    let mut total = 0usize;
    for entry in archive.entries() {
        if entry.uncompressed_size as usize > 2_000_000 {
            continue;
        }
        let Ok(bytes) = archive.read_entry(entry) else {
            continue;
        };
        total += bytes.len();
        let decoded = tcvn3_to_utf8(&bytes);
        assert_eq!(
            decoded.chars().count(),
            bytes.len(),
            "mỗi byte TCVN3 phải ứng với đúng một char"
        );
    }
    assert!(
        total > 100_000,
        "phải giải mã được lượng dữ liệu thật đáng kể (được {total} byte)"
    );
}
