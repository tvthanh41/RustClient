//! Kiểu lỗi của phân hệ âm thanh (`FEAT-09`).
//!
//! Toàn bộ API trong crate trả `Result` thay vì panic: lỗi âm thanh không bao giờ
//! được làm sập vòng lặp game.

use thiserror::Error;

/// Lỗi của phân hệ âm thanh.
#[derive(Debug, Error)]
pub enum AudioError {
    /// Không mở được thiết bị âm thanh (headless/CI, thiếu driver, device bị chiếm).
    #[error("không mở được thiết bị âm thanh: {0}")]
    DeviceUnavailable(String),

    /// Tệp ảo không tồn tại trong VFS/PAK.
    #[error("không tìm thấy tệp âm thanh trong VFS: {path}")]
    NotFound {
        /// Đường dẫn ảo đã yêu cầu (dạng `\music\Music150.mp3`).
        path: String,
    },

    /// Dữ liệu âm thanh rỗng (0 byte) — không thể giải mã.
    #[error("tệp âm thanh rỗng: {path}")]
    EmptyAudio {
        /// Đường dẫn ảo của entry rỗng.
        path: String,
    },

    /// Lỗi tầng VFS (PAK hỏng, giải nén lỗi…).
    #[error("lỗi VFS: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    /// Bộ giải mã (symphonia) từ chối dữ liệu.
    #[error("giải mã âm thanh thất bại ({path}): {reason}")]
    Decode {
        /// Đường dẫn ảo / nhãn của dữ liệu.
        path: String,
        /// Mô tả lỗi gốc từ bộ giải mã.
        reason: String,
    },

    /// Lỗi khi đưa âm thanh vào thiết bị (vượt capacity, track đã đóng…).
    #[error("lỗi phát âm thanh: {0}")]
    Playback(String),
}
