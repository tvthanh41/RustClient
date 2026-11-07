//! Trình phát nhạc nền (BGM) mức cao — tương ứng `KMusic`/`KMp3Music` trong `sound.dll`.
//!
//! Bản gốc (`docs/tasks/FEAT-09/RE-FINDINGS.md` §5) dùng một `IDirectSoundBuffer` double-buffer
//! cộng thêm thread giải mã riêng. Ở bản Rust, `kira` đảm nhận việc trộn/stream; lớp này chỉ giữ
//! **trạng thái logic** (bài đang phát, gain, cờ lặp) và chuyển lệnh xuống [`AudioBackend`].

use jx2_vfs::{VirtualFileSystem, VfsError, normalize_virtual_path};

use crate::{
    backend::{AudioBackend, MusicOptions},
    decode::{self, DecodedAudio},
    error::AudioError,
};

/// Trình phát nhạc nền (không sở hữu backend — backend do [`crate::AudioEngine`] giữ để chia sẻ
/// giữa nhạc nền và hiệu ứng).
#[derive(Debug, Default)]
pub struct MusicPlayer {
    current_path: Option<String>,
    volume: f32,
    looping: bool,
}

impl MusicPlayer {
    /// Tạo trình phát với gain 1.0 và bật lặp.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current_path: None,
            volume: 1.0,
            looping: true,
        }
    }

    /// Gain hiện tại của kênh nhạc nền (`0.0..=1.0`).
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Đặt gain kênh nhạc nền (`0.0..=1.0`, tự kẹp) — áp ngay lên bus nhạc nền.
    pub fn set_volume(&mut self, backend: &mut dyn AudioBackend, gain: f32) {
        self.volume = gain.clamp(0.0, 1.0);
        backend.set_music_volume(self.volume);
    }

    /// Đường dẫn ảo của bài đang phát (đã chuẩn hoá).
    #[must_use]
    pub fn current_path(&self) -> Option<&str> {
        self.current_path.as_deref()
    }

    /// Cờ lặp đang áp dụng cho bài hiện tại.
    #[must_use]
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Đọc + giải mã một tệp âm thanh từ VFS mà không phát.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu tệp không có trong PAK/đĩa; [`AudioError::Decode`] nếu hỏng.
    pub fn load_from_vfs(
        vfs: &VirtualFileSystem,
        virtual_path: &str,
    ) -> Result<DecodedAudio, AudioError> {
        let bytes = match vfs.read(virtual_path) {
            Ok(bytes) => bytes,
            Err(VfsError::FileNotFound(_)) => {
                return Err(AudioError::NotFound {
                    path: normalize_virtual_path(virtual_path),
                });
            }
            Err(other) => return Err(AudioError::Vfs(other)),
        };
        decode::decode_bytes(bytes, &normalize_virtual_path(virtual_path))
    }

    /// Nạp và phát nhạc nền từ VFS.
    ///
    /// # Lỗi
    /// Như [`MusicPlayer::load_from_vfs`] và [`AudioError::Playback`].
    pub fn play_from_vfs(
        &mut self,
        vfs: &VirtualFileSystem,
        backend: &mut dyn AudioBackend,
        virtual_path: &str,
        looping: bool,
    ) -> Result<(), AudioError> {
        let audio = Self::load_from_vfs(vfs, virtual_path)?;
        self.play_decoded(backend, audio, looping)?;
        self.current_path = Some(normalize_virtual_path(virtual_path));
        Ok(())
    }

    /// Phát dữ liệu đã giải mã sẵn.
    ///
    /// # Lỗi
    /// [`AudioError::Playback`] nếu backend từ chối (hết capacity, track đóng…).
    pub fn play_decoded(
        &mut self,
        backend: &mut dyn AudioBackend,
        audio: DecodedAudio,
        looping: bool,
    ) -> Result<(), AudioError> {
        self.looping = looping;
        backend.play_music(
            audio,
            MusicOptions {
                looping,
                volume: self.volume,
            },
        )?;
        backend.set_music_volume(self.volume);
        Ok(())
    }

    /// Dừng nhạc nền (giữ lại đường dẫn để chẩn đoán).
    pub fn stop(&mut self, backend: &mut dyn AudioBackend) {
        backend.stop_music();
    }

    /// Tạm dừng nhạc nền.
    pub fn pause(&mut self, backend: &mut dyn AudioBackend) {
        backend.pause_music();
    }

    /// Tiếp tục phát.
    pub fn resume(&mut self, backend: &mut dyn AudioBackend) {
        backend.resume_music();
    }

    /// Nhạc nền có đang phát không.
    #[must_use]
    pub fn is_playing(&self, backend: &dyn AudioBackend) -> bool {
        backend.is_music_playing()
    }

    /// Xoá trạng thái đường dẫn (dùng khi test hoặc khi dừng hẳn).
    pub fn clear_state(&mut self) {
        self.current_path = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::KiraAudio;
    use kira::backend::mock::MockBackend;

    fn tiny_wav() -> Vec<u8> {
        let data = vec![0u8; 800];
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&8_000u32.to_le_bytes());
        out.extend_from_slice(&16_000u32.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn state_machine_with_mock_backend() {
        let mut backend = KiraAudio::<MockBackend>::new_mock(48_000).expect("mock backend");
        let mut player = MusicPlayer::new();

        let audio = decode::decode_bytes(tiny_wav(), "tiny.wav").expect("decode");
        player
            .play_decoded(&mut backend, audio, true)
            .expect("play");
        backend.tick();
        backend.tick();
        assert!(player.is_playing(&backend), "sau play phải đang phát");

        player.pause(&mut backend);
        backend.tick();
        backend.tick();
        assert!(!player.is_playing(&backend), "sau pause phải dừng tiến");

        player.resume(&mut backend);
        backend.tick();
        backend.tick();
        assert!(player.is_playing(&backend), "sau resume phải phát lại");

        player.stop(&mut backend);
        backend.tick();
        assert!(!player.is_playing(&backend), "sau stop phải im lặng");
    }

    #[test]
    fn volume_is_clamped() {
        let mut backend = KiraAudio::<MockBackend>::new_mock(48_000).expect("mock backend");
        let mut player = MusicPlayer::new();
        player.set_volume(&mut backend, 2.5);
        assert_eq!(player.volume(), 1.0);
        player.set_volume(&mut backend, -1.0);
        assert_eq!(player.volume(), 0.0);
    }
}
