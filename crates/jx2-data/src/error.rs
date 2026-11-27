use thiserror::Error;

/// Các lỗi phát sinh trong quá trình phân tích và nạp dữ liệu cấu hình
#[derive(Debug, Error)]
pub enum DataError {
    #[error("Lỗi phân tích cú pháp INI tại dòng {line}: {message}")]
    IniParseError { line: usize, message: String },

    #[error("Lỗi phân tích bảng dữ liệu TSV tại hàng {row}: {message}")]
    TabParseError { row: usize, message: String },

    #[error("Không tìm thấy tệp dữ liệu: {0}")]
    FileNotFound(String),

    #[error("Lỗi định dạng giá trị không hợp lệ: {0}")]
    InvalidValue(String),

    #[error("Decryption failed: {0}")]
    DecryptionFailed(String),

    #[error("Lỗi I/O: {0}")]
    Io(#[from] std::io::Error),
}
