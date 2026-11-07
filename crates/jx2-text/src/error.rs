//! Lỗi của tầng xử lý văn bản.

use thiserror::Error;

/// Lỗi phát sinh khi chuyển đổi bảng mã hoặc xử lý văn bản.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextError {
    /// Ký tự không tồn tại trong bảng mã TCVN3 (ví dụ: `€`, emoji, chữ Hán).
    #[error("Ký tự '{ch}' (U+{code:04X}) tại vị trí {index} không có trong bảng mã TCVN3")]
    UnmappableChar {
        /// Ký tự không ánh xạ được.
        ch: char,
        /// Mã điểm Unicode của ký tự (tiện cho log mà không cần `ch`).
        code: u32,
        /// Vị trí của ký tự trong chuỗi nguồn (tính theo `char`, bắt đầu từ 0).
        index: usize,
    },
}

impl TextError {
    /// Tạo lỗi `UnmappableChar` từ ký tự và vị trí.
    pub fn unmappable(ch: char, index: usize) -> Self {
        Self::UnmappableChar {
            ch,
            code: ch as u32,
            index,
        }
    }
}
