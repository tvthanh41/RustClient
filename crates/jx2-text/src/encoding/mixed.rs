//! Giải mã văn bản **hỗn hợp nhiều bảng mã** trong cùng một tệp.
//!
//! Dữ liệu 2021 trộn GBK (đường dẫn/tên tài nguyên tiếng Trung, ghi chú cấu hình) với
//! TCVN3 (toàn bộ chữ Việt). Ví dụ `ui.pak[112]`:
//!
//! ```text
//! Image=\UImage\第三版\t通用\t图素\...     <- GBK
//! $Text=Ta lµ néi dung chÝnh <enter/>…       <- TCVN3
//! ```
//!
//! Vì vậy không thể chọn một bảng mã cho cả tệp. Module này giải mã **theo từng dòng**
//! (mặc định) để cả hai loại nội dung đều đúng.

use std::ops::Range;

use crate::encoding::detect::{
    decode_with, detect_encoding, looks_like_gbk_text, TextEncoding,
};
use crate::encoding::gbk::gbk_to_utf8;

/// Phạm vi giải mã hỗn hợp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MixedPolicy {
    /// Nhận diện và giải mã **từng dòng** (mặc định) — xử lý đúng tệp trộn.
    #[default]
    LineLevel,
    /// Nhận diện một lần cho cả tệp rồi giải mã (nhanh hơn, sai với tệp trộn).
    FileLevel,
}

/// Một đoạn liên tiếp có cùng bảng mã trong kết quả giải mã.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegment {
    /// Phạm vi byte trong luồng gốc.
    pub range: Range<usize>,
    /// Bảng mã đã dùng cho đoạn này.
    pub encoding: TextEncoding,
}

/// Kết quả giải mã hỗn hợp: văn bản UTF-8 + bản đồ đoạn nguồn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixedText {
    /// Văn bản đã giải mã (UTF-8).
    pub text: String,
    /// Các đoạn nguồn tương ứng (đã gộp các dòng liền nhau cùng bảng mã).
    pub segments: Vec<TextSegment>,
}

impl MixedText {
    /// Bảng mã tại vị trí byte gốc, nếu nằm trong một đoạn đã ghi.
    #[must_use]
    pub fn encoding_at(&self, byte_offset: usize) -> Option<TextEncoding> {
        self.segments
            .iter()
            .find(|s| s.range.contains(&byte_offset))
            .map(|s| s.encoding)
    }

    /// Số đoạn khác nhau về bảng mã.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }
}

/// Giải mã một luồng byte có thể trộn GBK và TCVN3.
#[must_use]
pub fn decode_mixed(bytes: &[u8], policy: MixedPolicy) -> MixedText {
    match policy {
        MixedPolicy::FileLevel => {
            let detection = detect_encoding(bytes);
            let mut segments = Vec::new();
            if !bytes.is_empty() {
                segments.push(TextSegment {
                    range: 0..bytes.len(),
                    encoding: detection.encoding,
                });
            }
            MixedText {
                text: decode_with(bytes, detection.encoding),
                segments,
            }
        }
        MixedPolicy::LineLevel => decode_lines(bytes),
    }
}

fn decode_lines(bytes: &[u8]) -> MixedText {
    let mut text = String::with_capacity(bytes.len());
    let mut segments: Vec<TextSegment> = Vec::new();
    let mut offset = 0usize;

    for line in bytes.split_inclusive(|&b| b == b'\n') {
        let range = offset..offset + line.len();
        offset = range.end;

        let (decoded, encoding) = decode_line(line);

        if let Some(last) = segments.last_mut() {
            if last.encoding == encoding && last.range.end == range.start {
                last.range.end = range.end;
            } else {
                segments.push(TextSegment { range, encoding });
            }
        } else {
            segments.push(TextSegment { range, encoding });
        }

        text.push_str(&decoded);
    }

    MixedText { text, segments }
}

/// Giải mã một dòng: ưu tiên UTF-8, sau đó GBK (nếu có hình dạng tiếng Trung), cuối cùng TCVN3.
fn decode_line(line: &[u8]) -> (String, TextEncoding) {
    if let Ok(text) = std::str::from_utf8(line) {
        return (text.to_string(), TextEncoding::Utf8);
    }

    if let Some(text) = gbk_to_utf8(line) {
        if looks_like_gbk_text(&text) {
            return (text.into_owned(), TextEncoding::Gbk);
        }
    }

    (
        crate::encoding::tcvn3::tcvn3_to_utf8(line).into_owned(),
        TextEncoding::Tcvn3,
    )
}
