//! Bảng mã **GBK / CP936** (tiếng Trung 2 byte) — lớp bọc `encoding_rs`.
//!
//! Client 2021 dùng GBK cho đường dẫn tài nguyên và các bản cấu hình tiếng Trung
//! chưa dịch (`settings_c.pak`, `ui.pak`…). `Shiina.dll` xử lý chúng bằng module
//! iconv `GBK` qua `TranscodeANSIToUtf8` (VA `0x100E3E30`).

use std::borrow::Cow;

use encoding_rs::GBK;

/// Giải mã GBK nghiêm ngặt: trả `None` nếu có bất kỳ byte nào không hợp lệ.
///
/// Đây là phép kiểm tra dùng cho heuristic nhận diện bảng mã: một luồng TCVN3
/// thường **không** giải mã được bằng GBK, nên `None` là bằng chứng mạnh.
#[must_use]
pub fn gbk_to_utf8(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let (text, _, had_errors) = GBK.decode(bytes);
    if had_errors {
        None
    } else {
        Some(text)
    }
}

/// `true` nếu toàn bộ luồng byte là GBK hợp lệ.
#[must_use]
pub fn is_valid_gbk(bytes: &[u8]) -> bool {
    let (_, _, had_errors) = GBK.decode(bytes);
    !had_errors
}

/// Mã hóa UTF-8 sang GBK; `None` nếu chuỗi có ký tự không biểu diễn được bằng GBK.
///
/// Dùng để tái tạo lại byte đường dẫn tài nguyên sau khi giải mã.
#[must_use]
pub fn utf8_to_gbk(text: &str) -> Option<Vec<u8>> {
    let (bytes, _, had_errors) = GBK.encode(text);
    if had_errors {
        None
    } else {
        Some(bytes.into_owned())
    }
}
