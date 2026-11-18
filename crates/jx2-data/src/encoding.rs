//! Bảng mã văn bản JX2 — lớp ủy thác mỏng sang crate `jx2-text`.
//!
//! # Lịch sử
//!
//! Trước Task-08-01, module này chứa một bảng TCVN3 chép tay **sai 69/128 byte và thiếu
//! 26 byte**. Bảng đúng được trích từ `Shiina.dll` (module iconv `TCVN`, file offset
//! `0x10AB70`); Task-08-02 bổ sung **nhận diện bảng mã** (UTF-8/GBK/TCVN3) và **giải mã
//! tệp trộn** — nay chỉ tồn tại một nguồn chân lý duy nhất trong [`jx2_text`].
//!
//! API công khai của module được giữ nguyên để các crate khác (`jx2-protocol`,
//! `jx2-render`) không phải sửa.

use jx2_text::{TcvnEncodeMode, TextEncoding};

/// Chuyển một byte TCVN3 sang ký tự Unicode tương ứng (ASCII giữ nguyên).
#[inline]
#[must_use]
pub fn tcvn3_byte_to_char(b: u8) -> char {
    jx2_text::tcvn3_byte_to_char(b)
}

/// Chuyển một ký tự Unicode sang byte TCVN3; `None` nếu không thuộc bảng.
#[inline]
#[must_use]
pub fn char_to_tcvn3_byte(c: char) -> Option<u8> {
    jx2_text::char_to_tcvn3(c)
}

/// Giải mã toàn bộ luồng byte TCVN3 sang chuỗi UTF-8.
#[must_use]
pub fn tcvn3_to_utf8(bytes: &[u8]) -> String {
    jx2_text::tcvn3_to_utf8(bytes).into_owned()
}

/// Mã hóa chuỗi UTF-8 sang TCVN3; ký tự ngoài bảng được thay bằng `?` (0x3F).
///
/// Đây là hành vi tương thích của API cũ trong `jx2-data`. Nơi nào cần báo lỗi
/// thay vì thay thế, hãy dùng trực tiếp
/// `jx2_text::utf8_to_tcvn3(s, TcvnEncodeMode::Strict)`.
#[must_use]
pub fn utf8_to_tcvn3(s: &str) -> Vec<u8> {
    match jx2_text::utf8_to_tcvn3(s, TcvnEncodeMode::Replace) {
        Ok(encoded) => encoded.into_owned(),
        // `Replace` không bao giờ trả lỗi; nhánh này chỉ để không dùng `unwrap`.
        Err(_) => Vec::new(),
    }
}

/// Tự động nhận diện bảng mã và giải mã văn bản.
///
/// Thứ tự: UTF-8 (kể cả ASCII và BOM) → GBK (nếu có hình dạng tiếng Trung) → TCVN3.
#[must_use]
pub fn decode_text(bytes: &[u8]) -> String {
    jx2_text::decode_auto(bytes).0
}

/// Giải mã theo bảng mã chỉ định (dùng khi biết chắc định dạng của tệp).
#[must_use]
pub fn decode_text_with(bytes: &[u8], encoding: TextEncoding) -> String {
    jx2_text::decode_with(bytes, encoding)
}
