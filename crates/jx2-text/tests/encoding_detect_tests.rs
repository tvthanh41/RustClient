//! Kiểm thử nhận diện bảng mã & giải mã hỗn hợp (Task-08-02).

use std::path::PathBuf;

use jx2_text::{
    decode_auto, decode_mixed, decode_with, detect_encoding, gbk_to_utf8, is_valid_gbk,
    looks_like_gbk_text, utf8_to_gbk, MixedPolicy, TextEncoding,
};
use jx2_vfs::{PakArchive, PakEntry};

// ---------------------------------------------------------------------------
// Helpers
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

fn load_pak(name: &str) -> Option<PakArchive> {
    let dir = client_data_dir()?;
    let path = dir.join(name);
    if !path.exists() {
        println!("Bỏ qua: không tìm thấy {}", path.display());
        return None;
    }
    Some(PakArchive::open(&path).expect("mở được pak"))
}

fn entry_bytes(archive: &PakArchive, hash: u32) -> Option<Vec<u8>> {
    archive.read_file_by_hash(hash).ok()
}

/// Bỏ qua các entry nhị phân (tỷ lệ byte điều khiển > 5%) giống script phân tích.
fn is_text_like(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let control = bytes
        .iter()
        .filter(|&&b| b < 9 || (13 < b && b < 32))
        .count();
    (control as f64) / (bytes.len() as f64) <= 0.05
}

fn first_line_with_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.lines().find(|line| line.starts_with(prefix))
}

// ---------------------------------------------------------------------------
// Nhận diện bảng mã
// ---------------------------------------------------------------------------

#[test]
fn detect_ascii_and_utf8() {
    assert_eq!(detect_encoding(b"Hello JX2").encoding, TextEncoding::Utf8);
    assert_eq!(
        detect_encoding("Võ Lâm Truyền Kỳ".as_bytes()).encoding,
        TextEncoding::Utf8
    );

    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice("Võ Lâm".as_bytes());
    assert_eq!(detect_encoding(&with_bom).encoding, TextEncoding::Utf8);
}

#[test]
fn detect_gbk_chinese() {
    // 8 chữ Hán liền nhau → GBK rõ ràng
    let gbk = utf8_to_gbk("经脉系统境界控制").expect("mã hóa GBK được");
    let detection = detect_encoding(&gbk);
    assert_eq!(detection.encoding, TextEncoding::Gbk, "{detection:?}");
    assert_eq!(decode_with(&gbk, TextEncoding::Gbk), "经脉系统境界控制");

    // Đường dẫn tài nguyên tiếng Trung (trộn ASCII + Hán)
    let path = utf8_to_gbk(r"\UImage\第三版\t通用\t图素\x小面板底图_任务.spr").unwrap();
    assert_eq!(detect_encoding(&path).encoding, TextEncoding::Gbk);
}

#[test]
fn detect_tcvn3_not_fooled_by_valid_gbk() {
    // Đây là false-positive nguy hiểm nhất: các byte này là GBK HỢP LỆ nhưng là tiếng Việt.
    let cases: [&[u8]; 4] = [
        b"Nh\xb9c",
        b"Bi\xd6n Kinh",
        b"Thi\xd5u L\xa9m",
        b"Ch\xf1ng lo\xb9i v\xcbt ph\xc8m",
    ];
    for case in cases {
        assert!(
            is_valid_gbk(case),
            "chuỗi phải là GBK hợp lệ để test có ý nghĩa"
        );
        let detection = detect_encoding(case);
        assert_eq!(
            detection.encoding,
            TextEncoding::Tcvn3,
            "phải nhận diện TCVN3 cho {case:?} (lý do: {})",
            detection.reason
        );
    }

    // Chuỗi không hợp lệ GBK → chắc chắn TCVN3
    assert_eq!(
        detect_encoding(b"V\xe2 L\xa9m").encoding,
        TextEncoding::Tcvn3
    );
}

#[test]
fn looks_like_gbk_text_thresholds() {
    // Hán chiếm ≥ 1/2 số ký tự khác khoảng trắng
    assert!(looks_like_gbk_text("中"));
    assert!(looks_like_gbk_text("确定"));
    // Cụm ≥ 3 chữ Hán
    assert!(looks_like_gbk_text("abc第三版def"));
    // Cụm 2 chữ Hán nhưng tỷ lệ thấp và nhiều Latin → không phải tiếng Trung
    assert!(!looks_like_gbk_text("Nh中c"));
    // Không có Hán
    assert!(!looks_like_gbk_text("Hello world"));
}

#[test]
fn gbk_roundtrip_and_errors() {
    let text = "第三版通用图素";
    let bytes = utf8_to_gbk(text).expect("mã hóa được");
    assert_eq!(gbk_to_utf8(&bytes).as_deref(), Some(text));

    // Chuỗi có ký tự ngoài GBK (emoji) → không mã hóa được
    assert!(utf8_to_gbk("Võ Lâm 😀").is_none());
    // Byte không hợp lệ GBK
    assert!(gbk_to_utf8(b"\x81").is_none());
}

#[test]
fn decode_auto_uses_detected_encoding() {
    let gbk = utf8_to_gbk("经脉系统").unwrap();
    assert_eq!(decode_auto(&gbk).0, "经脉系统");

    assert_eq!(decode_auto(b"Nh\xb9c").0, "Nhạc");

    // Dữ liệu hỏng hoàn toàn không được panic và phải trả chuỗi (TCVN3) nào đó.
    let garbage: Vec<u8> = (0u8..=255).collect();
    let (text, _) = decode_auto(&garbage);
    assert!(!text.is_empty());
}

// ---------------------------------------------------------------------------
// Giải mã hỗn hợp trên tệp thật
// ---------------------------------------------------------------------------

#[test]
fn mixed_ui_pak_112_keeps_paths_and_vietnamese() {
    let Some(archive) = load_pak("ui.pak") else {
        return;
    };
    let Some(bytes) = entry_bytes(&archive, 0x3fe8_b771) else {
        return;
    };

    let mixed = decode_mixed(&bytes, MixedPolicy::LineLevel);
    assert!(
        mixed.text.contains("Ta là nội dung chính"),
        "phải giải mã đúng dòng tiếng Việt TCVN3"
    );
    assert!(
        mixed.text.contains("第三版"),
        "phải giải mã đúng đường dẫn GBK"
    );
    assert!(
        mixed.segment_count() >= 2,
        "phải có ít nhất 2 đoạn bảng mã khác nhau"
    );

    // Đường dẫn GBK sau khi giải mã phải mã hóa lại ra ĐÚNG byte gốc (dùng được để hash VFS).
    let raw_line = bytes
        .split_inclusive(|&b| b == b'\n')
        .find(|line| line.starts_with(b"Image="))
        .expect("có dòng Image=");
    let raw_value = raw_line
        .splitn(2, |&b| b == b'=')
        .nth(1)
        .expect("có dấu =")
        .trim_ascii_end()
        .to_vec();

    let decoded_line =
        first_line_with_prefix(&mixed.text, "Image=").expect("có dòng Image= đã giải mã");
    let decoded_value = decoded_line
        .split_once('=')
        .expect("có dấu =")
        .1
        .trim_end_matches(['\r', '\n']);

    assert_eq!(
        utf8_to_gbk(decoded_value).expect("mã hóa lại GBK"),
        raw_value,
        "byte đường dẫn phải được bảo toàn"
    );
}

#[test]
fn mixed_settings_pak_19_decodes_both_languages() {
    let Some(archive) = load_pak("settings.pak") else {
        return;
    };
    let Some(bytes) = entry_bytes(&archive, 0x0d9a_dd2b) else {
        return;
    };

    let mixed = decode_mixed(&bytes, MixedPolicy::LineLevel);
    assert!(
        mixed.text.contains("经脉系统"),
        "phải giải mã comment tiếng Trung"
    );
    assert!(
        mixed.text.contains("Hoàn thành chuỗi nhiệm vụ"),
        "phải giải mã chuỗi tiếng Việt"
    );

    // FileLevel (một bảng mã cho cả tệp) không thể đúng với tệp trộn.
    let file_level = decode_mixed(&bytes, MixedPolicy::FileLevel);
    assert_ne!(
        file_level.segments.first().map(|s| s.encoding),
        Some(TextEncoding::Gbk),
        "tệp này không phải GBK thuần (đa số là Lua tiếng Việt)"
    );
    assert!(
        !(file_level.text.contains("Hoàn thành chuỗi nhiệm vụ")
            && file_level.text.contains("经脉系统")),
        "FileLevel không thể giải mã đúng cả hai ngôn ngữ"
    );
}

#[test]
fn mixed_edge_cases_do_not_panic() {
    for input in [
        Vec::new(),
        b"\n".to_vec(),
        b"\r\n\r\n".to_vec(),
        b"A".to_vec(),
        b"=".to_vec(),
        vec![0xFF; 10_000],
        vec![0x80; 10_000],
    ] {
        let mixed = decode_mixed(&input, MixedPolicy::LineLevel);
        assert_eq!(mixed.text.is_empty(), input.is_empty());
        let _ = decode_mixed(&input, MixedPolicy::FileLevel);
        let _ = decode_auto(&input);
    }
}

// ---------------------------------------------------------------------------
// Thống kê phân loại trên dữ liệu thật (khóa hành vi heuristic)
// ---------------------------------------------------------------------------

fn count_classification(pak_name: &str) -> Option<(usize, usize, usize, usize)> {
    let archive = load_pak(pak_name)?;
    let (mut utf8, mut gbk, mut tcvn3, mut skipped) = (0, 0, 0, 0);
    for entry in archive.entries() {
        if entry.uncompressed_size as usize > 6_000_000 {
            skipped += 1;
            continue;
        }
        let Ok(bytes) = archive.read_entry(entry) else {
            skipped += 1;
            continue;
        };
        if !is_text_like(&bytes) {
            skipped += 1;
            continue;
        }
        match detect_encoding(&bytes).encoding {
            TextEncoding::Utf8 => utf8 += 1,
            TextEncoding::Gbk => gbk += 1,
            TextEncoding::Tcvn3 => tcvn3 += 1,
        }
    }
    Some((utf8, gbk, tcvn3, skipped))
}

#[test]
fn classification_counts_on_real_settings_pak() {
    let Some((utf8, gbk, tcvn3, skipped)) = count_classification("settings.pak") else {
        return;
    };
    assert_eq!(
        (utf8, gbk, tcvn3),
        (115, 68, 168),
        "phân loại 351 entry settings.pak (bỏ qua {skipped} entry nhị phân)"
    );
}

#[test]
fn classification_counts_on_real_ui_pak() {
    let Some((utf8, gbk, tcvn3, skipped)) = count_classification("ui.pak") else {
        return;
    };
    assert_eq!(
        (utf8, gbk, tcvn3),
        (7, 42, 424),
        "phân loại 473 entry văn bản ui.pak (bỏ qua {skipped} entry nhị phân)"
    );
}

/// Đối chiếu vài entry cụ thể đã kiểm tra thủ công.
#[test]
fn classification_spot_checks_on_real_entries() {
    let Some(archive) = load_pak("settings.pak") else {
        return;
    };
    for (index, expected) in [
        (0usize, TextEncoding::Utf8),
        (5usize, TextEncoding::Tcvn3),
        (7usize, TextEncoding::Gbk), // bảng 191 KB: cột/tiêu đề tiếng Trung (CJK run dài 210)
        (10usize, TextEncoding::Gbk), // bảng cấu hình tiếng Trung
        (19usize, TextEncoding::Tcvn3), // Lua trộn: đa số tiếng Việt (GBK chỉ ở comment)
    ] {
        let entry: &PakEntry = &archive.entries()[index];
        let bytes = archive.read_entry(entry).expect("đọc entry");
        assert_eq!(
            detect_encoding(&bytes).encoding,
            expected,
            "settings.pak[{index}]"
        );
    }
}
