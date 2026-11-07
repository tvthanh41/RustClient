//! Bảng mã **TCVN3** (TCVN 5712:1993) — lớp ủy thác mỏng sang crate `jx2-text`.
//!
//! # Lịch sử
//!
//! Trước Task-08-01, module này chứa một bảng chép tay **sai 69/128 byte và thiếu
//! 26 byte** (mất toàn bộ Ă Â Ê Ô Ơ Ư, đảo `0xE2` thành `ọ` thay vì `õ`, …). Bảng
//! đúng được trích từ `Shiina.dll` (module iconv `TCVN`, file offset `0x10AB70`)
//! và nay chỉ tồn tại **một nguồn chân lý duy nhất** trong [`jx2_text`].
//!
//! API công khai của module được giữ nguyên để các crate khác (`jx2-protocol`,
//! `jx2-render`) không phải sửa.

use jx2_text::TcvnEncodeMode;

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

/// Tự động nhận diện và chuyển đổi bảng mã của dữ liệu văn bản.
///
/// 1. Loại bỏ UTF-8 BOM nếu có.
/// 2. Nếu là UTF-8 hợp lệ → giữ nguyên.
/// 3. Ngược lại → giải mã theo TCVN3.
///
/// > Task-08-02 sẽ mở rộng hàm này để tự nhận diện GBK và xử lý chuỗi hỗn hợp.
#[must_use]
pub fn decode_text(bytes: &[u8]) -> String {
    let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);

    if let Ok(text) = std::str::from_utf8(data) {
        return text.to_string();
    }

    tcvn3_to_utf8(data)
}
