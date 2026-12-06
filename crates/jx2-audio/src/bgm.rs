//! Trình phát nhạc nền (BGM) mức cao — tương ứng `KMusic`/`KMp3Music` trong `sound.dll`.
//!
//! Bản gốc (`docs/tasks/FEAT-09/RE-FINDINGS.md` §5) dùng một `IDirectSoundBuffer` double-buffer
//! cộng thêm thread giải mã riêng, và **không có crossfade**. Ở bản Rust:
//! - `kira` đảm nhận việc trộn/stream;
//! - lớp này giữ **trạng thái logic** (bài đang phát, gain bus, cờ lặp);
//! - **crossfade là cải tiến chủ động** (Task-09-03), dùng 2 slot nhạc + track riêng cho từng slot.

use std::time::Duration;

use jx2_vfs::{normalize_virtual_path, VfsError, VirtualFileSystem};

use crate::{
    backend::{AudioBackend, MusicOptions, MUSIC_SLOTS},
    decode::{self, DecodedAudio},
    error::AudioError,
    fade::Crossfade,
};

/// Trình phát nhạc nền (không sở hữu backend — backend do [`crate::AudioEngine`] giữ để chia sẻ
/// giữa nhạc nền và hiệu ứng).
#[derive(Debug)]
pub struct MusicPlayer {
    volume: f32,
    active_slot: usize,
    fade_from_slot: usize,
    current_path: Option<String>,
    current_hash: Option<u32>,
    looping: bool,
    crossfade: Option<Crossfade>,
}

impl Default for MusicPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl MusicPlayer {
    /// Tạo trình phát với gain 1.0 và bật lặp.
    #[must_use]
    pub fn new() -> Self {
        Self {
            volume: 1.0,
            active_slot: 0,
            fade_from_slot: 0,
            current_path: None,
            current_hash: None,
            looping: true,
            crossfade: None,
        }
    }

    /// Gain hiện tại của kênh nhạc nền (`0.0..=1.0`).
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Đặt gain kênh nhạc nền (`0.0..=1.0`, tự kẹp) — áp ngay xuống slot đang phát.
    pub fn set_bus_gain(&mut self, backend: &mut dyn AudioBackend, gain: f32) {
        self.volume = gain.clamp(0.0, 1.0);
        self.apply_gains(backend);
    }

    /// Đường dẫn ảo của bài đang phát (đã chuẩn hoá).
    #[must_use]
    pub fn current_path(&self) -> Option<&str> {
        self.current_path.as_deref()
    }

    /// Hash `g_FileNameHash` of the currently loaded/playing track, if any.
    #[must_use]
    pub fn current_track_hash(&self) -> Option<u32> {
        self.current_hash
    }

    /// Cờ lặp đang áp dụng cho bài hiện tại.
    #[must_use]
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Có đang crossfade không.
    #[must_use]
    pub fn is_crossfading(&self) -> bool {
        self.crossfade.is_some()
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

    /// Load and decode audio from VFS using raw path bytes (preserving GBK encoding).
    pub fn load_from_vfs_raw(
        vfs: &VirtualFileSystem,
        raw_path: &[u8],
    ) -> Result<DecodedAudio, AudioError> {
        let norm = normalize_raw_path(raw_path);
        let label = String::from_utf8_lossy(&norm);
        let hash = jx2_vfs::hash_bytes(&norm);
        let bytes = match vfs.read_file_by_hash(hash) {
            Ok(bytes) => bytes,
            Err(VfsError::FileNotFound(_)) => {
                return Err(AudioError::NotFound {
                    path: label.into_owned(),
                });
            }
            Err(other) => return Err(AudioError::Vfs(other)),
        };
        decode::decode_bytes(bytes, &label)
    }

    /// Nạp và phát nhạc nền từ VFS (chuyển ngay, không crossfade).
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
        let normalized = normalize_virtual_path(virtual_path);
        self.play_from_vfs_raw(vfs, backend, normalized.as_bytes(), looping)
    }

    /// Load and immediately play BGM from VFS using raw path bytes (preserving GBK encoding).
    pub fn play_from_vfs_raw(
        &mut self,
        vfs: &VirtualFileSystem,
        backend: &mut dyn AudioBackend,
        raw_path: &[u8],
        looping: bool,
    ) -> Result<(), AudioError> {
        let norm = normalize_raw_path(raw_path);
        let hash = jx2_vfs::hash_bytes(&norm);
        let audio = Self::load_from_vfs_raw(vfs, &norm)?;
        self.play_decoded(backend, audio, looping)?;
        self.current_hash = Some(hash);
        self.current_path = Some(String::from_utf8_lossy(&norm).into_owned());
        Ok(())
    }

    /// Phát dữ liệu đã giải mã sẵn (chuyển ngay).
    ///
    /// # Lỗi
    /// [`AudioError::Playback`] nếu backend từ chối (hết capacity, track đóng…).
    pub fn play_decoded(
        &mut self,
        backend: &mut dyn AudioBackend,
        audio: DecodedAudio,
        looping: bool,
    ) -> Result<(), AudioError> {
        backend.stop_music();
        self.crossfade = None;
        self.looping = looping;
        backend.play_music_slot(
            self.active_slot,
            audio,
            MusicOptions {
                looping,
                volume: self.volume,
            },
        )
    }

    /// Chuyển sang bài khác bằng **crossfade** (cải tiến; bản gốc cắt ngang).
    ///
    /// `duration = 0` ⇒ chuyển ngay.
    ///
    /// # Lỗi
    /// Như [`MusicPlayer::play_from_vfs`].
    pub fn crossfade_to(
        &mut self,
        vfs: &VirtualFileSystem,
        backend: &mut dyn AudioBackend,
        virtual_path: &str,
        looping: bool,
        duration: Duration,
    ) -> Result<(), AudioError> {
        let normalized = normalize_virtual_path(virtual_path);
        self.crossfade_to_raw(vfs, backend, normalized.as_bytes(), looping, duration)
    }

    /// Crossfade to a track loaded from VFS using raw path bytes (preserving GBK encoding).
    pub fn crossfade_to_raw(
        &mut self,
        vfs: &VirtualFileSystem,
        backend: &mut dyn AudioBackend,
        raw_path: &[u8],
        looping: bool,
        duration: Duration,
    ) -> Result<(), AudioError> {
        let norm = normalize_raw_path(raw_path);
        let hash = jx2_vfs::hash_bytes(&norm);
        let audio = Self::load_from_vfs_raw(vfs, &norm)?;
        self.crossfade_decoded(backend, audio, looping, duration)?;
        self.current_hash = Some(hash);
        self.current_path = Some(String::from_utf8_lossy(&norm).into_owned());
        Ok(())
    }

    /// Crossfade với dữ liệu đã giải mã sẵn.
    ///
    /// # Lỗi
    /// [`AudioError::Playback`] nếu backend từ chối.
    pub fn crossfade_decoded(
        &mut self,
        backend: &mut dyn AudioBackend,
        audio: DecodedAudio,
        looping: bool,
        duration: Duration,
    ) -> Result<(), AudioError> {
        // Nếu đang crossfade dở: dừng hết để tránh chồng 3 bài.
        if self.crossfade.is_some() {
            backend.stop_music();
            self.crossfade = None;
        }

        let next_slot = (self.active_slot + 1) % MUSIC_SLOTS;
        backend.play_music_slot(
            next_slot,
            audio,
            MusicOptions {
                looping,
                volume: 0.0,
            },
        )?;
        backend.set_music_slot_gain(self.fade_from_slot, 0.0);
        backend.set_music_slot_gain(self.active_slot, self.volume);

        self.looping = looping;

        if duration.is_zero() {
            backend.set_music_slot_gain(next_slot, self.volume);
            backend.stop_music_slot(self.active_slot);
            self.active_slot = next_slot;
            self.fade_from_slot = next_slot;
            self.crossfade = None;
        } else {
            self.fade_from_slot = self.active_slot;
            self.active_slot = next_slot;
            self.crossfade = Some(Crossfade::new(duration));
        }
        Ok(())
    }

    /// Slot nhạc đang phát (0 hoặc 1) — chủ yếu để chẩn đoán/test.
    #[must_use]
    pub fn active_slot(&self) -> usize {
        self.active_slot
    }

    /// Tiến crossfade và áp gain (gọi mỗi frame từ [`crate::AudioEngine::update`]).
    pub fn update(&mut self, backend: &mut dyn AudioBackend, dt: Duration) {
        if let Some(cross) = self.crossfade.as_mut() {
            let (old, new) = cross.progress(dt);
            backend.set_music_slot_gain(self.fade_from_slot, self.volume * old);
            backend.set_music_slot_gain(self.active_slot, self.volume * new);
            if cross.is_done() {
                backend.stop_music_slot(self.fade_from_slot);
                self.crossfade = None;
            }
        } else {
            backend.set_music_slot_gain(self.active_slot, self.volume);
        }
    }

    /// Dừng nhạc nền (cả 2 slot).
    pub fn stop(&mut self, backend: &mut dyn AudioBackend) {
        backend.stop_music();
        self.crossfade = None;
    }

    /// Tạm dừng nhạc nền.
    pub fn pause(&mut self, backend: &mut dyn AudioBackend) {
        backend.pause_music_slot(self.active_slot);
        if self.crossfade.is_some() {
            backend.pause_music_slot(self.fade_from_slot);
        }
    }

    /// Tiếp tục phát.
    pub fn resume(&mut self, backend: &mut dyn AudioBackend) {
        backend.resume_music_slot(self.active_slot);
        if self.crossfade.is_some() {
            backend.resume_music_slot(self.fade_from_slot);
        }
    }

    /// Nhạc nền có đang phát không.
    #[must_use]
    pub fn is_playing(&self, backend: &dyn AudioBackend) -> bool {
        backend.is_music_slot_playing(self.active_slot)
    }

    /// Xoá trạng thái đường dẫn (dùng khi test hoặc khi dừng hẳn).
    pub fn clear_state(&mut self) {
        self.current_path = None;
        self.current_hash = None;
    }

    fn apply_gains(&self, backend: &mut dyn AudioBackend) {
        match &self.crossfade {
            Some(cross) => {
                let t = cross.fraction();
                backend.set_music_slot_gain(self.fade_from_slot, self.volume * (1.0 - t));
                backend.set_music_slot_gain(self.active_slot, self.volume * t);
            }
            None => backend.set_music_slot_gain(self.active_slot, self.volume),
        }
    }
}

/// Prepend a leading `\` to raw VFS path bytes when absent so `hash_bytes` matches PAK entries.
pub(crate) fn normalize_raw_path(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 1);
    if !raw.starts_with(b"\\") && !raw.starts_with(b"/") {
        out.push(b'\\');
    }
    out.extend_from_slice(raw);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::KiraAudio;
    use crate::fade::DEFAULT_CROSSFADE;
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

    fn mock() -> KiraAudio<MockBackend> {
        KiraAudio::<MockBackend>::new_mock(48_000).expect("mock backend")
    }

    #[test]
    fn state_machine_with_mock_backend() {
        let mut backend = mock();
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
        let mut backend = mock();
        let mut player = MusicPlayer::new();
        player.set_bus_gain(&mut backend, 2.5);
        assert_eq!(player.volume(), 1.0);
        player.set_bus_gain(&mut backend, -1.0);
        assert_eq!(player.volume(), 0.0);
    }

    #[test]
    fn crossfade_switches_slot_and_ends() {
        let mut backend = mock();
        let mut player = MusicPlayer::new();

        let audio = decode::decode_bytes(tiny_wav(), "a.wav").expect("decode");
        player
            .play_decoded(&mut backend, audio, true)
            .expect("play a");
        assert_eq!(player.active_slot(), 0);

        let audio2 = decode::decode_bytes(tiny_wav(), "b.wav").expect("decode");
        player
            .crossfade_decoded(&mut backend, audio2, true, Duration::from_millis(100))
            .expect("crossfade");
        assert!(player.is_crossfading());
        assert_eq!(player.active_slot(), 1, "slot mới trở thành active ngay");

        player.update(&mut backend, Duration::from_millis(120));
        backend.tick();
        assert!(!player.is_crossfading(), "sau 120 ms phải xong crossfade");
        assert_eq!(player.active_slot(), 1);
    }

    #[test]
    fn zero_duration_crossfade_is_immediate() {
        let mut backend = mock();
        let mut player = MusicPlayer::new();
        let audio = decode::decode_bytes(tiny_wav(), "a.wav").expect("decode");
        player
            .crossfade_decoded(&mut backend, audio, true, Duration::ZERO)
            .expect("crossfade");
        assert!(!player.is_crossfading());
        assert_eq!(player.active_slot(), 1);
        let _ = DEFAULT_CROSSFADE;
    }

    #[test]
    fn clear_state_clears_hash_and_path() {
        let mut player = MusicPlayer::new();
        player.current_hash = Some(0x1234_5678);
        player.current_path = Some(r"\music\a.mp3".to_string());
        assert_eq!(player.current_track_hash(), Some(0x1234_5678));
        assert_eq!(player.current_path(), Some(r"\music\a.mp3"));

        player.clear_state();
        assert_eq!(player.current_track_hash(), None);
        assert_eq!(player.current_path(), None);
    }
}
