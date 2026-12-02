//! Lỗi của crate `jx2-ui`.

use thiserror::Error;

/// Lỗi khi nạp/parse layout.
#[derive(Debug, Error)]
pub enum UiError {
    /// Lỗi tầng VFS (không mở được gói, entry không tồn tại, giải nén lỗi).
    #[error("lỗi VFS: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    /// Không tìm thấy entry theo mã băm trong các gói đã nạp.
    #[error("không tìm thấy entry 0x{hash:08X}")]
    EntryNotFound {
        /// Mã băm entry (`g_FileNameHash`).
        hash: u32,
    },

    /// Dữ liệu đọc được nhưng không có section nào.
    #[error("layout 0x{hash:08X} không có section nào")]
    EmptyLayout {
        /// Mã băm entry.
        hash: u32,
    },

    /// I/O error outside archive loading.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
