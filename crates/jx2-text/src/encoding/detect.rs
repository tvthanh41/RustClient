//! Nhận diện bảng mã văn bản (UTF-8 / GBK / TCVN3) cho dữ liệu JX2.
//!
//! # Vì sao cần heuristic riêng
//!
//! Không thể chỉ dựa vào "có giải mã được GBK hay không": nhiều chuỗi TCVN3 **tình cờ**
//! là GBK hợp lệ. Ví dụ `b"Nh\xb9c"` (="Nhạc") giải mã GBK thành `Nh` + 1 chữ Hán.
//! Phân tích 824 entry văn bản thật (`settings.pak` + `ui.pak`) cho thấy dấu hiệu phân
//! biệt rõ nhất là **cấu trúc cụm chữ Hán** (CJK run) trong bản giải mã GBK:
//!
//! | Loại nội dung | `cjk_ratio` | `max_run` | `latin_ratio` |
//! | :--- | ---: | ---: | ---: |
//! | Tiếng Trung thật | 0,65 – 0,97 | 5 – 417 | 0,00 – 0,05 |
//! | Chữ Việt (TCVN3) bị giải mã nhầm | 0,02 – 0,33 | **1 – 2** | 0,33 – 0,90 |
//!
//! Nguyên nhân: mỗi nguyên âm có dấu TCVN3 là **một byte**, khi ghép đôi GBK chỉ tạo ra
//! **một** chữ Hán đơn lẻ (run = 1) và bị ngăn cách bởi các chữ Latin.
//!
//! # Quy tắc (đã kiểm chứng trên dữ liệu thật)
//!
//! Sau khi loại UTF-8, coi luồng là GBK nếu:
//! 1. `cjk_ratio ≥ 0,5` (chữ Hán chiếm nửa số ký tự), **hoặc**
//! 2. `max_run ≥ 3` (có cụm ≥ 3 chữ Hán liền nhau), **hoặc**
//! 3. `max_run ≥ 2` **và** `cjk_ratio ≥ 0,25` **và** `latin_ratio ≤ 0,35`.
//!
//! Ngược lại → TCVN3.

use std::borrow::Cow;

use crate::encoding::gbk::gbk_to_utf8;
use crate::encoding::tcvn3::tcvn3_to_utf8;

/// Bảng mã văn bản được nhận diện.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEncoding {
    /// UTF-8 (hoặc ASCII thuần) — phần lớn `.txt`/`.ini` dạng bảng.
    Utf8,
    /// GBK/CP936 — đường dẫn tài nguyên và nội dung tiếng Trung.
    Gbk,
    /// TCVN3 (TCVN 5712:1993) — toàn bộ chữ Việt của bản 2021.
    Tcvn3,
}

impl TextEncoding {
    /// Tên ngắn để log.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            TextEncoding::Utf8 => "utf-8",
            TextEncoding::Gbk => "gbk",
            TextEncoding::Tcvn3 => "tcvn3",
        }
    }
}

/// Kết quả nhận diện kèm độ tin cậy và lý do (phục vụ test/log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detection {
    /// Bảng mã được chọn.
    pub encoding: TextEncoding,
    /// Độ tin cậy 0–100 (chỉ mang tính chẩn đoán, không dùng để quyết định).
    pub confidence: u8,
    /// Lý do bằng tiếng Anh ngắn gọn, ổn định để test so khớp.
    pub reason: &'static str,
}

/// Thống kê cấu trúc của một chuỗi sau khi giải mã thử bằng GBK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GbkShape {
    /// Tổng số ký tự khác khoảng trắng.
    non_space: usize,
    /// Số ký tự thuộc khối CJK.
    cjk: usize,
    /// Độ dài cụm CJK liền nhau dài nhất.
    max_run: usize,
    /// Số chữ cái ASCII.
    latin: usize,
}

/// `true` nếu ký tự thuộc các khối chữ Hán (CJK Unified Ideographs + Ext-A + Compatibility).
#[inline]
#[must_use]
pub fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
    )
}

fn gbk_shape(text: &str) -> Option<GbkShape> {
    let mut non_space = 0usize;
    let mut cjk = 0usize;
    let mut latin = 0usize;
    let mut max_run = 0usize;
    let mut run = 0usize;

    for c in text.chars() {
        if c.is_whitespace() {
            continue;
        }
        non_space += 1;
        if is_cjk(c) {
            cjk += 1;
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
            if c.is_ascii_alphabetic() {
                latin += 1;
            }
        }
    }

    (cjk > 0).then_some(GbkShape {
        non_space,
        cjk,
        max_run,
        latin,
    })
}

/// Quyết định một chuỗi (đã giải mã GBK) có phải tiếng Trung thật hay không.
///
/// Dùng phép nhân thay cho chia số thực để kết quả xác định tuyệt đối:
/// - `cjk_ratio ≥ 1/2` ⇔ `cjk * 2 ≥ non_space`
/// - `cjk_ratio ≥ 1/4` ⇔ `cjk * 4 ≥ non_space`
/// - `latin_ratio ≤ 0,35` ⇔ `latin * 20 ≤ non_space * 7`
#[must_use]
pub fn looks_like_gbk_text(text: &str) -> bool {
    let Some(s) = gbk_shape(text) else {
        return false;
    };

    // Nhánh "nửa số ký tự là CJK" chỉ đáng tin khi CJK đứng thành cụm (≥ 2 ký tự liền)
    // hoặc chuỗi **không có** chữ Latin. Nếu không, một chuỗi TCVN3 như `Tên` (byte
    // `54 AA 6E`) bị GBK ăn mất `n` và tạo ra **một** CJK lẻ loi (`T猲`) — đúng nửa số
    // ký tự, khiến heuristic cũ nhận nhầm là tiếng Trung.
    if s.cjk * 2 >= s.non_space && (s.max_run >= 2 || s.latin == 0) {
        return true;
    }
    if s.max_run >= 3 {
        return true;
    }
    s.max_run >= 2 && s.cjk * 4 >= s.non_space && s.latin * 20 <= s.non_space * 7
}

/// Nhận diện bảng mã của một luồng byte.
#[must_use]
pub fn detect_encoding(bytes: &[u8]) -> Detection {
    let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);

    if std::str::from_utf8(data).is_ok() {
        return Detection {
            encoding: TextEncoding::Utf8,
            confidence: 100,
            reason: "valid-utf8",
        };
    }

    if let Some(text) = gbk_to_utf8(data) {
        if looks_like_gbk_text(&text) {
            return Detection {
                encoding: TextEncoding::Gbk,
                confidence: 90,
                reason: "gbk-valid-with-cjk-runs",
            };
        }
        return Detection {
            encoding: TextEncoding::Tcvn3,
            confidence: 75,
            reason: "gbk-valid-but-vietnamese-shape",
        };
    }

    Detection {
        encoding: TextEncoding::Tcvn3,
        confidence: 85,
        reason: "invalid-gbk",
    }
}

/// Nhận diện và giải mã trong một lần.
#[must_use]
pub fn decode_auto(bytes: &[u8]) -> (String, Detection) {
    let detection = detect_encoding(bytes);
    let text = decode_with(bytes, detection.encoding);
    (text, detection)
}

/// Giải mã theo bảng mã chỉ định (loại bỏ UTF-8 BOM nếu có).
#[must_use]
pub fn decode_with(bytes: &[u8], encoding: TextEncoding) -> String {
    let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match encoding {
        TextEncoding::Utf8 => match String::from_utf8(data.to_vec()) {
            Ok(text) => text,
            // UTF-8 hỏng: rơi về TCVN3 thay vì panic/mất dữ liệu.
            Err(_) => tcvn3_to_utf8(data).into_owned(),
        },
        TextEncoding::Gbk => match gbk_to_utf8(data) {
            Some(text) => text.into_owned(),
            None => tcvn3_to_utf8(data).into_owned(),
        },
        TextEncoding::Tcvn3 => tcvn3_to_utf8(data).into_owned(),
    }
}

/// Giải mã GBK, trả `Cow::Borrowed` khi không có gì thay đổi (thuần ASCII).
#[must_use]
pub fn decode_gbk_lossy(bytes: &[u8]) -> Cow<'_, str> {
    if bytes.is_ascii() {
        return Cow::Borrowed(std::str::from_utf8(bytes).expect("ASCII là UTF-8 hợp lệ"));
    }
    let (text, _, _) = encoding_rs::GBK.decode(bytes);
    text
}

#[cfg(test)]
mod tests {
    use super::looks_like_gbk_text;

    #[test]
    fn isolated_cjk_next_to_latin_is_not_chinese() {
        // Byte TCVN3 `54 AA 6E` (Tên) bị GBK ăn mất `n` → `T` + U+7332 lẻ loi.
        assert!(!looks_like_gbk_text("T\u{7332}        T\u{7332}"));
        assert!(!looks_like_gbk_text("T\u{7332}"));
    }

    #[test]
    fn real_chinese_strings_stay_chinese() {
        assert!(looks_like_gbk_text("失去连接"));
        assert!(looks_like_gbk_text("取消"));
        assert!(looks_like_gbk_text("是"), "một ký tự CJK, không có Latin");
    }

    #[test]
    fn ascii_and_vietnamese_are_not_chinese() {
        assert!(!looks_like_gbk_text("Hello world"));
        assert!(!looks_like_gbk_text("Nguyễn Hoàng"));
        assert!(!looks_like_gbk_text(""));
    }
}
