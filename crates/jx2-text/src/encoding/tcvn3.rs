//! Bảng mã **TCVN3** (TCVN 5712:1993, còn gọi là bảng "ABC") ↔ Unicode.
//!
//! # Nguồn gốc bảng
//!
//! Bảng được trích nguyên văn từ mảng `u16[128]` nằm trong `.rdata` của `Shiina.dll`
//! (module iconv `TCVN` — file offset `0x10AB70`, VA `0x1010B770`), là bảng mà client
//! gốc dùng trong `TranscodeTCVNToUtf8` (VA `0x100E3E90`).
//!
//! Bảng này **không có mục trùng và không có mục rỗng** (`0x80..=0xFF` ánh xạ 1-1),
//! nên chuyển đổi hai chiều là song ánh trên 128 byte cao; 128 byte thấp là ASCII.
//!
//! # Ví dụ
//!
//! ```
//! use jx2_text::{tcvn3_to_utf8, utf8_to_tcvn3, TcvnEncodeMode};
//!
//! // "Võ Lâm 2" trong TCVN3 là V <0xE2> L <0xA9> m
//! assert_eq!(tcvn3_to_utf8(b"V\xe2 L\xa9m 2"), "Võ Lâm 2");
//! assert_eq!(
//!     &*utf8_to_tcvn3("Võ Lâm", TcvnEncodeMode::Strict).unwrap(),
//!     &b"V\xe2 L\xa9m"[..]
//! );
//! ```

use std::borrow::Cow;

use crate::error::TextError;

/// 128 ký tự Unicode ứng với byte `0x80..=0xFF` của bảng TCVN3.
///
/// Thứ tự: phần tử `i` ứng với byte `0x80 + i`.
///
/// Ghi chú đặc biệt:
/// - `0xA0` là NBSP (`U+00A0`), không phải chữ `Õ`.
/// - `0xB0..=0xB4` là **dấu tổ hợp** (grave, hook above, tilde, acute, dot below).
#[rustfmt::skip]
pub const TCVN3_HIGH_TABLE: [char; 128] = [
    // 0x80..0x87
    '\u{00C0}', '\u{1EA2}', '\u{00C3}', '\u{00C1}', '\u{1EA0}', '\u{1EB6}', '\u{1EAC}', '\u{00C8}', // À Ả Ã Á Ạ Ặ Ậ È
    // 0x88..0x8F
    '\u{1EBA}', '\u{1EBC}', '\u{00C9}', '\u{1EB8}', '\u{1EC6}', '\u{00CC}', '\u{1EC8}', '\u{0128}', // Ẻ Ẽ É Ẹ Ệ Ì Ỉ Ĩ
    // 0x90..0x97
    '\u{00CD}', '\u{1ECA}', '\u{00D2}', '\u{1ECE}', '\u{00D5}', '\u{00D3}', '\u{1ECC}', '\u{1ED8}', // Í Ị Ò Ỏ Õ Ó Ọ Ộ
    // 0x98..0x9F
    '\u{1EDC}', '\u{1EDE}', '\u{1EE0}', '\u{1EDA}', '\u{1EE2}', '\u{00D9}', '\u{1EE6}', '\u{0168}', // Ờ Ở Ỡ Ớ Ợ Ù Ủ Ũ
    // 0xA0..0xA7
    '\u{00A0}', '\u{0102}', '\u{00C2}', '\u{00CA}', '\u{00D4}', '\u{01A0}', '\u{01AF}', '\u{0110}', // NBSP Ă Â Ê Ô Ơ Ư Đ
    // 0xA8..0xAF
    '\u{0103}', '\u{00E2}', '\u{00EA}', '\u{00F4}', '\u{01A1}', '\u{01B0}', '\u{0111}', '\u{1EB0}', // ă â ê ô ơ ư đ Ằ
    // 0xB0..0xB7
    '\u{0300}', '\u{0309}', '\u{0303}', '\u{0301}', '\u{0323}', '\u{00E0}', '\u{1EA3}', '\u{00E3}', // ` ̉ ̃ ´ ̣ à ả ã
    // 0xB8..0xBF
    '\u{00E1}', '\u{1EA1}', '\u{1EB2}', '\u{1EB1}', '\u{1EB3}', '\u{1EB5}', '\u{1EAF}', '\u{1EB4}', // á ạ Ẳ ằ ẳ ẵ ắ Ẵ
    // 0xC0..0xC7
    '\u{1EAE}', '\u{1EA6}', '\u{1EA8}', '\u{1EAA}', '\u{1EA4}', '\u{1EC0}', '\u{1EB7}', '\u{1EA7}', // Ắ Ầ Ẩ Ẫ Ấ Ề ặ ầ
    // 0xC8..0xCF
    '\u{1EA9}', '\u{1EAB}', '\u{1EA5}', '\u{1EAD}', '\u{00E8}', '\u{1EC2}', '\u{1EBB}', '\u{1EBD}', // ẩ ẫ ấ ậ è Ể ẻ ẽ
    // 0xD0..0xD7
    '\u{00E9}', '\u{1EB9}', '\u{1EC1}', '\u{1EC3}', '\u{1EC5}', '\u{1EBF}', '\u{1EC7}', '\u{00EC}', // é ẹ ề ể ễ ế ệ ì
    // 0xD8..0xDF
    '\u{1EC9}', '\u{1EC4}', '\u{1EBE}', '\u{1ED2}', '\u{0129}', '\u{00ED}', '\u{1ECB}', '\u{00F2}', // ỉ Ễ Ế Ồ ĩ í ị ò
    // 0xE0..0xE7
    '\u{1ED4}', '\u{1ECF}', '\u{00F5}', '\u{00F3}', '\u{1ECD}', '\u{1ED3}', '\u{1ED5}', '\u{1ED7}', // Ổ ỏ õ ó ọ ồ ổ ỗ
    // 0xE8..0xEF
    '\u{1ED1}', '\u{1ED9}', '\u{1EDD}', '\u{1EDF}', '\u{1EE1}', '\u{1EDB}', '\u{1EE3}', '\u{00F9}', // ố ộ ờ ở ỡ ớ ợ ù
    // 0xF0..0xF7
    '\u{1ED6}', '\u{1EE7}', '\u{0169}', '\u{00FA}', '\u{1EE5}', '\u{1EEB}', '\u{1EED}', '\u{1EEF}', // Ỗ ủ ũ ú ụ ừ ử ữ
    // 0xF8..0xFF
    '\u{1EE9}', '\u{1EF1}', '\u{1EF3}', '\u{1EF7}', '\u{1EF9}', '\u{00FD}', '\u{1EF5}', '\u{1ED0}', // ứ ự ỳ ỷ ỹ ý ỵ Ố
];

/// Chế độ mã hóa Unicode → TCVN3 khi gặp ký tự không có trong bảng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TcvnEncodeMode {
    /// Trả lỗi [`TextError::UnmappableChar`] (an toàn dữ liệu).
    #[default]
    Strict,
    /// Thay bằng `'?'` (0x3F) — tương thích hành vi cũ của `jx2-data`.
    Replace,
}

/// Ghi nhận một byte không chuyển đổi được (dùng cho API `*_lossy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LossNote {
    /// Vị trí byte trong luồng nguồn.
    pub index: usize,
    /// Giá trị byte.
    pub byte: u8,
}

/// Chuyển một byte TCVN3 sang ký tự Unicode tương ứng.
///
/// Byte `0x00..=0x7F` giữ nguyên (ASCII).
#[inline]
pub fn tcvn3_byte_to_char(b: u8) -> char {
    if b < 0x80 {
        b as char
    } else {
        TCVN3_HIGH_TABLE[(b - 0x80) as usize]
    }
}

/// Chuyển một ký tự Unicode sang byte TCVN3.
///
/// Trả `None` nếu ký tự không thuộc ASCII hoặc bảng TCVN3.
#[must_use]
pub fn char_to_tcvn3(c: char) -> Option<u8> {
    if c.is_ascii() {
        return Some(c as u8);
    }
    // Bảng chỉ có 128 mục nên quét tuyến tính là đủ nhanh và không cần bảng nghịch đảo.
    TCVN3_HIGH_TABLE
        .iter()
        .position(|&t| t == c)
        .map(|i| 0x80 + i as u8)
}

/// Giải mã một luồng byte TCVN3 sang UTF-8.
///
/// Trả `Cow::Borrowed` (không cấp phát) khi toàn bộ là ASCII.
#[must_use]
pub fn tcvn3_to_utf8(bytes: &[u8]) -> Cow<'_, str> {
    if bytes.is_ascii() {
        // Chuỗi ASCII luôn là UTF-8 hợp lệ; không cần `unsafe`.
        return Cow::Borrowed(std::str::from_utf8(bytes).expect("ASCII là UTF-8 hợp lệ"));
    }

    let mut out = String::with_capacity(bytes.len() + bytes.len() / 2);
    for &b in bytes {
        out.push(tcvn3_byte_to_char(b));
    }
    Cow::Owned(out)
}

/// Giải mã TCVN3 kèm ghi nhận byte lỗi.
///
/// Hiện tại bảng TCVN3 ánh xạ đủ 256 byte nên `notes` luôn rỗng; API được giữ để
/// các bảng mã khác (GBK, ANSI) dùng chung khuôn mẫu ở các task sau.
#[must_use]
pub fn tcvn3_to_utf8_lossy(bytes: &[u8]) -> (String, Vec<LossNote>) {
    (tcvn3_to_utf8(bytes).into_owned(), Vec::new())
}

/// Mã hóa một chuỗi UTF-8 sang TCVN3.
///
/// Trả `Cow::Borrowed` (không cấp phát) khi toàn bộ là ASCII.
///
/// # Lỗi
///
/// Với [`TcvnEncodeMode::Strict`], trả [`TextError::UnmappableChar`] khi gặp ký tự
/// không có trong bảng (kèm vị trí `index` tính theo `char`).
pub fn utf8_to_tcvn3<'a>(
    s: &'a str,
    mode: TcvnEncodeMode,
) -> Result<Cow<'a, [u8]>, TextError> {
    if s.is_ascii() {
        return Ok(Cow::Borrowed(s.as_bytes()));
    }

    let mut out = Vec::with_capacity(s.len());
    for (index, ch) in s.chars().enumerate() {
        match char_to_tcvn3(ch) {
            Some(b) => out.push(b),
            None => match mode {
                TcvnEncodeMode::Strict => return Err(TextError::unmappable(ch, index)),
                TcvnEncodeMode::Replace => out.push(b'?'),
            },
        }
    }
    Ok(Cow::Owned(out))
}

/// `true` nếu luồng byte chỉ chứa ASCII (không cần chuyển đổi).
#[inline]
#[must_use]
pub fn is_ascii_only(bytes: &[u8]) -> bool {
    bytes.is_ascii()
}
