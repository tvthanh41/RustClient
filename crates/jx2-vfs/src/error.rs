//! Thư viện mã nguồn định dạng lỗi của `jx2-vfs`.

use thiserror::Error;

/// Các lỗi có thể phát sinh trong hệ thống VFS và xử lý gói PAK.
#[derive(Debug, Error)]
pub enum VfsError {
    #[error("Lỗi I/O hệ thống: {0}")]
    Io(#[from] std::io::Error),

    #[error("Header tệp PAK không hợp lệ: kích thước quá nhỏ ({0} bytes)")]
    HeaderTooSmall(usize),

    #[error("Chữ ký Magic PAK không được hỗ trợ: 0x{0:08X}")]
    UnsupportedMagic(u32),

    #[error("Bảng chỉ mục PAK nằm ngoài phạm vi tệp: offset 0x{offset:X}, count {count}")]
    IndexOutOfBounds { offset: u64, count: u32 },

    #[error("Khối dữ liệu entry nằm ngoài phạm vi tệp: offset 0x{offset:X}, size {size}")]
    DataOutOfBounds { offset: u64, size: u32 },

    #[error("Phương thức nén không được hỗ trợ: cờ 0x{0:08X}")]
    UnsupportedCompression(u32),

    #[error("Luồng bitstream nén bị hỏng hoặc cụt đuôi")]
    CorruptedBitstream,

    #[error("Khoảng cách tham chiếu lịch sử lùi không hợp lệ: offset={offset}, current={current}")]
    InvalidMatchOffset { offset: usize, current: usize },

    #[error("Kích thước sau khi giải nén không khớp: thực tế {actual}, kỳ vọng {expected}")]
    DecompressSizeMismatch { actual: usize, expected: usize },

    #[error("Không tìm thấy tệp ảo: {0}")]
    FileNotFound(String),
}

