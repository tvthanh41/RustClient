//! # jx2-audio
//!
//! Phân hệ âm thanh của client Võ Lâm Truyền Kỳ 2 (bản Rust) — `FEAT-09`.
//!
//! Tái tạo interface gốc `ISoundShell` của `sound.dll` (`CreateSoundShell`), thay DirectSound 8
//! bằng `kira`/`cpal` đa nền tảng:
//!
//! - **Nhạc nền (BGM)**: giải mã MP3/WAV trực tiếp từ byte trong PAK, phát lặp, đổi âm lượng.
//! - **Hiệu ứng (SFX)**: kho âm thanh preload + giới hạn voice (Task-09-02).
//! - **Trộn âm**: bus Master/Music/SFX/Ambient, thang 0..100 (Task-09-03).
//! - **Không gian hoá 2D**: pan + suy giảm theo khoảng cách (Task-09-04).
//!
//! ## Ví dụ
//!
//! ```no_run
//! use std::sync::Arc;
//! use jx2_audio::AudioEngine;
//! use jx2_vfs::{FindFileMode, VirtualFileSystem};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let data_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
//! let mut vfs = VirtualFileSystem::new(data_dir, FindFileMode::PakFirst);
//! vfs.load_package(data_dir.join("music.pak"))?;
//!
//! let mut audio = AudioEngine::new(Arc::new(vfs))?;
//! audio.play_music(r"\music\Music150.mp3")?;
//! assert!(audio.is_music_playing());
//! # Ok(())
//! # }
//! ```
//!
//! ## Nguyên tắc thiết kế
//!
//! 1. **Không panic** vì lỗi âm thanh: mọi API trả [`AudioError`].
//! 2. **Không phụ thuộc thiết bị**: toàn bộ logic test được qua `kira::backend::MockBackend`.
//! 3. **Không phụ thuộc `kira`**: mọi lời gọi nằm sau [`AudioBackend`].

pub mod backend;
pub mod bgm;
pub mod decode;
pub mod error;

pub use backend::{AudioBackend, KiraAudio, MusicOptions, gain_to_decibels, instant_tween};
pub use bgm::MusicPlayer;
pub use decode::{AudioInfo, DecodedAudio, decode_bytes, inspect_header};
pub use decode::probe::WavProbe;
pub use error::AudioError;

use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;

/// Facade âm thanh cho game client.
///
/// Sở hữu VFS + trình phát nhạc nền. Các task sau sẽ mở rộng thêm `SoundBank`, `Mixer`,
/// `AudioSystem` (Task-09-02/03/04) nhưng giữ nguyên các hàm trong khối này.
pub struct AudioEngine {
    player: MusicPlayer,
    vfs: Arc<VirtualFileSystem>,
}

impl AudioEngine {
    /// Mở thiết bị âm thanh thật (WASAPI/ALSA/CoreAudio).
    ///
    /// # Lỗi
    /// [`AudioError::DeviceUnavailable`] khi máy không có thiết bị âm thanh.
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::DefaultBackend>::new_device()?;
        Ok(Self {
            player: MusicPlayer::new(Box::new(backend)),
            vfs,
        })
    }

    /// Backend mock: không phát ra loa, dùng cho test/CI.
    ///
    /// # Lỗi
    /// Gần như không bao giờ lỗi (chỉ khi `kira` từ chối cấu hình).
    pub fn mock(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::mock::MockBackend>::new_mock(48_000)?;
        Ok(Self {
            player: MusicPlayer::new(Box::new(backend)),
            vfs,
        })
    }

    /// VFS đang dùng.
    #[must_use]
    pub fn vfs(&self) -> &Arc<VirtualFileSystem> {
        &self.vfs
    }

    /// Trình phát nhạc nền (chỉ đọc).
    #[must_use]
    pub fn player(&self) -> &MusicPlayer {
        &self.player
    }

    /// Trình phát nhạc nền (chỉnh sửa).
    pub fn player_mut(&mut self) -> &mut MusicPlayer {
        &mut self.player
    }

    /// Đọc + giải mã một tệp âm thanh từ VFS (không phát).
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] / [`AudioError::Decode`] / [`AudioError::Vfs`].
    pub fn load(&self, virtual_path: &str) -> Result<DecodedAudio, AudioError> {
        MusicPlayer::load_from_vfs(&self.vfs, virtual_path)
    }

    /// Phát nhạc nền, mặc định **lặp vô hạn** (giống `KMusic::Play` của bản gốc).
    ///
    /// # Lỗi
    /// Như [`AudioEngine::load`] và [`AudioError::Playback`].
    pub fn play_music(&mut self, virtual_path: &str) -> Result<(), AudioError> {
        self.play_music_looped(virtual_path, true)
    }

    /// Phát nhạc nền với cờ lặp tuỳ chọn.
    ///
    /// # Lỗi
    /// Như [`AudioEngine::play_music`].
    pub fn play_music_looped(
        &mut self,
        virtual_path: &str,
        looping: bool,
    ) -> Result<(), AudioError> {
        self.player.play_from_vfs(&self.vfs, virtual_path, looping)
    }

    /// Dừng nhạc nền.
    pub fn stop_music(&mut self) {
        self.player.stop();
    }

    /// Tạm dừng nhạc nền.
    pub fn pause_music(&mut self) {
        self.player.pause();
    }

    /// Tiếp tục phát nhạc nền.
    pub fn resume_music(&mut self) {
        self.player.resume();
    }

    /// Nhạc nền có đang phát không.
    #[must_use]
    pub fn is_music_playing(&self) -> bool {
        self.player.is_playing()
    }

    /// Đặt âm lượng kênh nhạc nền (`0.0..=1.0`).
    pub fn set_music_volume(&mut self, gain: f32) {
        self.player.set_volume(gain);
    }

    /// Đặt âm lượng tổng (`0.0..=1.0`).
    pub fn set_master_volume(&mut self, gain: f32) {
        self.player.backend_mut().set_master_volume(gain.clamp(0.0, 1.0));
    }

    /// Đẩy một bước render — chỉ cần cho test với backend mock.
    pub fn tick(&mut self) {
        self.player.tick();
    }
}
