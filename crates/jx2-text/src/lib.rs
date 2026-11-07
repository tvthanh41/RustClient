//! # jx2-text
//!
//! Bộ xử lý văn bản cho client Võ Lâm Truyền Kỳ 2 (JX2) tái thiết lập bằng Rust.
//!
//! Crate này là tầng **thuần dữ liệu** (không phụ thuộc GPU/hệ điều hành), bao gồm:
//! - Bảng mã **TCVN3 (TCVN 5712:1993 / "ABC") ↔ Unicode**, trích nguyên văn từ bảng
//!   `tcvn_2uni` nhúng trong `Shiina.dll` (module iconv `TCVN`: file offset `0x10AB70`,
//!   VA `0x1010B770`..`0x1010B86F`, 128 mục `u16`).
//! - (Các task sau) nhận diện bảng mã GBK, bộ phân tích rich-text, giải mã font bitmap
//!   `ASF` và dàn trang văn bản.
//!
//! ## Bối cảnh
//!
//! Client gốc dùng bảng mã 1 byte TCVN3 cho toàn bộ chữ Việt; chuỗi byte trong `.pak`
//! được giải mã qua `TranscodeTCVNToUtf8` (export của `Shiina.dll`, VA `0x100E3E90`).
//! Bảng sai trước đây (trong `jx2-data`) lệch 69/128 byte và thiếu 26 byte nên chữ Việt
//! bị mất dấu; crate này thay thế bằng bảng chuẩn đã đối chiếu.

pub mod encoding;
pub mod error;

pub use encoding::tcvn3::{
    char_to_tcvn3, tcvn3_byte_to_char, tcvn3_to_utf8, utf8_to_tcvn3, LossNote, TcvnEncodeMode,
    TCVN3_HIGH_TABLE,
};
pub use error::TextError;
