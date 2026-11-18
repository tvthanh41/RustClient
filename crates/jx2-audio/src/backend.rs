//! Backend âm thanh — bọc `kira` sau một trait để gameplay **không phụ thuộc thư viện**.
//!
//! Ánh xạ với interface gốc `ISoundShell` (`docs/tasks/FEAT-09/RE-FINDINGS.md` §3.1):
//!
//! | Gốc (`sound.dll`) | Rust |
//! | :--- | :--- |
//! | `PlayMusic(file, loop)` (slot 7) | [`AudioBackend::play_music`] |
//! | `StopMusic()` (slot 8) | [`AudioBackend::stop_music`] |
//! | `SetMusicVolume(v)` (slot 9) | [`AudioBackend::set_music_volume`] |
//! | `IsMusicPlaying()` (slot 10) | [`AudioBackend::is_music_playing`] |
//! | `PlaySfx(name, pan, volume, loop)` (slot 2) | [`AudioBackend::play_sfx`] |
//! | `StopSfx(name)` (slot 3) | [`AudioBackend::stop_sfx`] |
//! | `SetSfxVolume(name, v)` (slot 4) | [`AudioBackend::set_sfx_gain`] |
//! | `StopAllSfx()` (slot 6) | [`AudioBackend::stop_all_sfx`] |
//!
//! Backend mặc định là `kira` + `cpal` (WASAPI/ALSA/CoreAudio). Backend `MockBackend`
//! cho phép test **không cần thiết bị âm thanh** (CI/headless).

use std::{sync::Arc, time::Duration};

use kira::{
    backend::{
        mock::{MockBackend, MockBackendSettings},
        Backend, DefaultBackend,
    },
    sound::{static_sound::StaticSoundHandle, PlaybackState},
    track::{TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, Decibels, Easing, StartTime, Tween,
};

use crate::{bank::SoundClip, decode::DecodedAudio, error::AudioError};

/// Ngưỡng im lặng của `kira` (`Decibels::SILENCE = -60 dB`).
const MIN_DECIBELS: f32 = -60.0;

/// Tham số phát nhạc nền.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicOptions {
    /// Lặp vô hạn — mặc định đúng như bản gốc (`KMusic::Play` gọi `Play(0,0,1)`).
    pub looping: bool,
    /// Gain tuyến tính `0.0..=1.0`.
    pub volume: f32,
}

impl Default for MusicOptions {
    fn default() -> Self {
        Self {
            looping: true,
            volume: 1.0,
        }
    }
}

/// Tham số phát một hiệu ứng (ánh xạ tham số của `ISoundShell::PlaySfx`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SfxParams {
    /// Gain tuyến tính `0.0..=1.0`. `0.0` ⇒ **không phát** (giống `volume <= -10000` bản gốc).
    pub gain: f32,
    /// Vị trí stereo `-1.0` (trái) … `+1.0` (phải) — tương ứng `pan -10000..10000`.
    pub pan: f32,
    /// Lặp vô hạn (dùng cho ambience).
    pub looping: bool,
}

impl Default for SfxParams {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            looping: false,
        }
    }
}

/// Trạng thái một voice SFX đang phát (do backend báo lên).
#[derive(Debug, Clone, PartialEq)]
pub struct SfxVoiceState {
    /// Định danh voice do backend cấp.
    pub id: u32,
    /// Tên clip (dùng để đối chiếu `is_playing`/`stop`).
    pub name: Arc<str>,
    /// Gain hiện tại (để chọn nạn nhân khi steal).
    pub gain: f32,
}

/// Tween "áp dụng ngay" (thời lượng 0 — `kira` xử lý riêng trường hợp này).
#[must_use]
pub fn instant_tween() -> Tween {
    Tween {
        start_time: StartTime::Immediate,
        duration: Duration::ZERO,
        easing: Easing::Linear,
    }
}

/// Đổi gain tuyến tính `0.0..=1.0` sang decibel, kẹp tại ngưỡng im lặng của `kira`.
///
/// Liên hệ với bản gốc: `DirectSound` dùng đơn vị 1/100 dB trong `-10000..0`;
/// `-10000` (im lặng) tương ứng `Decibels::SILENCE` (-60 dB) của `kira`.
#[must_use]
pub fn gain_to_decibels(gain: f32) -> Decibels {
    let g = gain.clamp(0.0, 1.0);
    if g <= 0.001 {
        return Decibels::SILENCE;
    }
    Decibels((20.0 * g.log10()).max(MIN_DECIBELS))
}

/// Giao diện backend âm thanh.
///
/// Mọi lời gọi `kira` đều nằm sau trait này: nếu thư viện đổi API, chỉ sửa file này.
pub trait AudioBackend {
    // ----- Nhạc nền (theo slot để hỗ trợ crossfade) -----
    /// Phát nhạc vào một slot (0 hoặc 1), thay thế nội dung slot đó nếu có.
    fn play_music_slot(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError>;
    /// Dừng một slot.
    fn stop_music_slot(&mut self, slot: usize);
    /// Tạm dừng một slot.
    fn pause_music_slot(&mut self, slot: usize);
    /// Tiếp tục một slot.
    fn resume_music_slot(&mut self, slot: usize);
    /// Đặt gain (fade) cho một slot — `0.0..=1.0`.
    fn set_music_slot_gain(&mut self, slot: usize, gain: f32);
    /// Slot có đang phát không.
    fn is_music_slot_playing(&self, slot: usize) -> bool;
    /// Có slot nào đang phát không.
    fn is_music_playing(&self) -> bool;
    /// Dừng toàn bộ nhạc nền.
    fn stop_music(&mut self);

    // ----- Hiệu ứng -----
    /// Phát một hiệu ứng, trả về id voice do backend cấp.
    fn play_sfx(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError>;
    /// Dừng một voice theo id.
    fn stop_sfx(&mut self, id: u32);
    /// Đổi gain của một voice **đang phát**.
    fn set_sfx_gain(&mut self, id: u32, gain: f32);
    /// Dừng toàn bộ hiệu ứng.
    fn stop_all_sfx(&mut self);
    /// Liệt kê các voice còn phát (bỏ các voice đã kết thúc).
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState>;

    // ----- Chung -----
    /// Đặt âm lượng tổng (main track).
    fn set_master_volume(&mut self, gain: f32);
    /// Chỉ backend không có thiết bị thật (mock/CI) cần: đẩy một bước render.
    fn tick(&mut self) {}
}

/// Số slot nhạc nền (đủ cho crossfade: bài cũ + bài mới).
pub const MUSIC_SLOTS: usize = 2;

/// Một voice SFX do `kira` quản lý.
///
/// Mỗi voice có **track riêng** (`TrackHandle`) để có thể đổi gain khi đang phát —
/// `kira 0.12` không có `StaticSoundHandle::set_volume`, chỉ track mới có.
struct KiraVoice {
    id: u32,
    name: Arc<str>,
    gain: f32,
    #[allow(dead_code)]
    track: TrackHandle,
    handle: StaticSoundHandle,
}

/// Một slot nhạc nền (mỗi slot có track riêng để crossfade bằng gain).
struct MusicVoice {
    track: TrackHandle,
    handle: StaticSoundHandle,
}

/// Phần lõi dùng chung cho mọi backend `kira`.
pub struct KiraAudio<B: Backend> {
    manager: AudioManager<B>,
    music_track: TrackHandle,
    music_voices: [Option<MusicVoice>; MUSIC_SLOTS],
    sfx_track: TrackHandle,
    voices: Vec<KiraVoice>,
    next_voice_id: u32,
}

impl<B: Backend> KiraAudio<B> {
    fn from_settings(settings: AudioManagerSettings<B>) -> Result<Self, AudioError>
    where
        B::Error: std::fmt::Debug,
    {
        let mut manager = AudioManager::new(settings)
            .map_err(|err| AudioError::DeviceUnavailable(format!("{err:?}")))?;
        let music_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("hết capacity cho track nhạc nền".to_string()))?;
        let sfx_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("hết capacity cho track SFX".to_string()))?;
        Ok(Self {
            manager,
            music_track,
            music_voices: std::array::from_fn(|_| None),
            sfx_track,
            voices: Vec::new(),
            next_voice_id: 1,
        })
    }

    // ----- Nhạc nền (theo slot, phục vụ crossfade) -----

    fn play_music_slot_impl(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError> {
        if slot >= MUSIC_SLOTS {
            return Err(AudioError::Playback(format!(
                "slot nhạc không hợp lệ: {slot}"
            )));
        }
        self.stop_music_slot_impl(slot);

        // Track riêng cho slot ⇒ đổi gain được trong lúc crossfade.
        let mut track = self
            .music_track
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("hết capacity cho slot nhạc".to_string()))?;
        track.set_volume(gain_to_decibels(opts.volume), instant_tween());

        let mut data = audio.sound;
        if opts.looping {
            // Bản gốc gọi `Play(0, 0, 1)` ⇒ buffer lặp vô hạn.
            data = data.loop_region(0.0..);
        }

        let handle = track
            .play(data)
            .map_err(|err| AudioError::Playback(err.to_string()))?;
        self.music_voices[slot] = Some(MusicVoice { track, handle });
        Ok(())
    }

    fn stop_music_slot_impl(&mut self, slot: usize) {
        if slot < MUSIC_SLOTS {
            // Bỏ voice ⇒ track bị drop ⇒ âm thanh dừng.
            self.music_voices[slot] = None;
        }
    }

    fn pause_music_slot_impl(&mut self, slot: usize) {
        if let Some(Some(voice)) = self.music_voices.get_mut(slot) {
            voice.handle.pause(instant_tween());
        }
    }

    fn resume_music_slot_impl(&mut self, slot: usize) {
        if let Some(Some(voice)) = self.music_voices.get_mut(slot) {
            voice.handle.resume(instant_tween());
        }
    }

    fn set_music_slot_gain_impl(&mut self, slot: usize, gain: f32) {
        if let Some(Some(voice)) = self.music_voices.get_mut(slot) {
            voice
                .track
                .set_volume(gain_to_decibels(gain), instant_tween());
        }
    }

    fn is_music_slot_playing_impl(&self, slot: usize) -> bool {
        self.music_voices
            .get(slot)
            .and_then(|voice| voice.as_ref())
            .is_some_and(|voice| {
                matches!(
                    voice.handle.state(),
                    PlaybackState::Playing | PlaybackState::Resuming
                )
            })
    }

    fn is_music_playing_impl(&self) -> bool {
        (0..MUSIC_SLOTS).any(|slot| self.is_music_slot_playing_impl(slot))
    }

    fn stop_music_impl(&mut self) {
        for slot in 0..MUSIC_SLOTS {
            self.music_voices[slot] = None;
        }
    }

    // ----- Hiệu ứng -----

    fn play_sfx_impl(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError> {
        self.prune_voices();

        // Track riêng cho từng voice ⇒ đổi được gain khi đang phát.
        let mut track = self
            .sfx_track
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("hết capacity cho voice SFX".to_string()))?;

        let gain = params.gain.clamp(0.0, 1.0);
        track.set_volume(gain_to_decibels(gain), instant_tween());

        let mut data = clip.audio.sound.clone();
        data = data.panning(params.pan.clamp(-1.0, 1.0));
        if params.looping {
            data = data.loop_region(0.0..);
        }

        let handle = track
            .play(data)
            .map_err(|err| AudioError::Playback(err.to_string()))?;

        let id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.wrapping_add(1).max(1);
        self.voices.push(KiraVoice {
            id,
            name: Arc::clone(&clip.name),
            gain,
            track,
            handle,
        });
        Ok(id)
    }

    fn stop_sfx_impl(&mut self, id: u32) {
        // Bỏ voice khỏi danh sách ⇒ `TrackHandle` bị drop ⇒ track và âm thanh của nó bị gỡ.
        self.voices.retain(|voice| voice.id != id);
    }

    fn set_sfx_gain_impl(&mut self, id: u32, gain: f32) {
        let gain = gain.clamp(0.0, 1.0);
        if let Some(voice) = self.voices.iter_mut().find(|voice| voice.id == id) {
            voice.gain = gain;
            voice
                .track
                .set_volume(gain_to_decibels(gain), instant_tween());
        }
    }

    fn stop_all_sfx_impl(&mut self) {
        self.voices.clear();
    }

    fn active_sfx_voices_impl(&mut self) -> Vec<SfxVoiceState> {
        self.prune_voices();
        self.voices
            .iter()
            .map(|voice| SfxVoiceState {
                id: voice.id,
                name: Arc::clone(&voice.name),
                gain: voice.gain,
            })
            .collect()
    }

    fn prune_voices(&mut self) {
        self.voices
            .retain(|voice| !matches!(voice.handle.state(), PlaybackState::Stopped));
    }

    // ----- Chung -----

    fn set_master_volume_impl(&mut self, gain: f32) {
        self.manager
            .main_track()
            .set_volume(gain_to_decibels(gain), instant_tween());
    }
}

impl KiraAudio<DefaultBackend> {
    /// Mở thiết bị âm thanh mặc định của hệ điều hành.
    ///
    /// # Lỗi
    /// [`AudioError::DeviceUnavailable`] khi không có thiết bị (CI/headless) hoặc driver lỗi.
    pub fn new_device() -> Result<Self, AudioError> {
        Self::from_settings(AudioManagerSettings::<DefaultBackend>::default())
    }
}

impl KiraAudio<MockBackend> {
    /// Backend không phát ra loa — dùng cho test/CI. `sample_rate` càng nhỏ thì render càng nhanh.
    pub fn new_mock(sample_rate: u32) -> Result<Self, AudioError> {
        let settings = AudioManagerSettings::<MockBackend> {
            backend_settings: MockBackendSettings { sample_rate },
            ..Default::default()
        };
        Self::from_settings(settings)
    }

    /// Đẩy một bước render (xử lý lệnh + trộn) để trạng thái phát được cập nhật.
    pub fn drive(&mut self) {
        self.manager.backend_mut().on_start_processing();
        self.manager.backend_mut().process();
    }
}

impl AudioBackend for KiraAudio<DefaultBackend> {
    fn play_music_slot(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError> {
        self.play_music_slot_impl(slot, audio, opts)
    }
    fn stop_music_slot(&mut self, slot: usize) {
        self.stop_music_slot_impl(slot);
    }
    fn pause_music_slot(&mut self, slot: usize) {
        self.pause_music_slot_impl(slot);
    }
    fn resume_music_slot(&mut self, slot: usize) {
        self.resume_music_slot_impl(slot);
    }
    fn set_music_slot_gain(&mut self, slot: usize, gain: f32) {
        self.set_music_slot_gain_impl(slot, gain);
    }
    fn is_music_slot_playing(&self, slot: usize) -> bool {
        self.is_music_slot_playing_impl(slot)
    }
    fn is_music_playing(&self) -> bool {
        self.is_music_playing_impl()
    }
    fn stop_music(&mut self) {
        self.stop_music_impl();
    }
    fn play_sfx(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError> {
        self.play_sfx_impl(clip, params)
    }
    fn stop_sfx(&mut self, id: u32) {
        self.stop_sfx_impl(id);
    }
    fn set_sfx_gain(&mut self, id: u32, gain: f32) {
        self.set_sfx_gain_impl(id, gain);
    }
    fn stop_all_sfx(&mut self) {
        self.stop_all_sfx_impl();
    }
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState> {
        self.active_sfx_voices_impl()
    }
    fn set_master_volume(&mut self, gain: f32) {
        self.set_master_volume_impl(gain);
    }
    fn tick(&mut self) {
        self.prune_voices();
    }
}

impl AudioBackend for KiraAudio<MockBackend> {
    fn play_music_slot(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError> {
        self.play_music_slot_impl(slot, audio, opts)
    }
    fn stop_music_slot(&mut self, slot: usize) {
        self.stop_music_slot_impl(slot);
    }
    fn pause_music_slot(&mut self, slot: usize) {
        self.pause_music_slot_impl(slot);
    }
    fn resume_music_slot(&mut self, slot: usize) {
        self.resume_music_slot_impl(slot);
    }
    fn set_music_slot_gain(&mut self, slot: usize, gain: f32) {
        self.set_music_slot_gain_impl(slot, gain);
    }
    fn is_music_slot_playing(&self, slot: usize) -> bool {
        self.is_music_slot_playing_impl(slot)
    }
    fn is_music_playing(&self) -> bool {
        self.is_music_playing_impl()
    }
    fn stop_music(&mut self) {
        self.stop_music_impl();
    }
    fn play_sfx(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError> {
        self.play_sfx_impl(clip, params)
    }
    fn stop_sfx(&mut self, id: u32) {
        self.stop_sfx_impl(id);
    }
    fn set_sfx_gain(&mut self, id: u32, gain: f32) {
        self.set_sfx_gain_impl(id, gain);
    }
    fn stop_all_sfx(&mut self) {
        self.stop_all_sfx_impl();
    }
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState> {
        self.active_sfx_voices_impl()
    }
    fn set_master_volume(&mut self, gain: f32) {
        self.set_master_volume_impl(gain);
    }
    fn tick(&mut self) {
        self.prune_voices();
        self.drive();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_maps_to_expected_decibels() {
        assert!((gain_to_decibels(1.0).0 - 0.0).abs() < 1e-5);
        assert!((gain_to_decibels(0.5).0 + 6.0206).abs() < 1e-3);
        assert_eq!(gain_to_decibels(0.0), Decibels::SILENCE);
        assert_eq!(gain_to_decibels(-5.0), Decibels::SILENCE);
        assert_eq!(gain_to_decibels(2.0), Decibels(0.0));
    }

    #[test]
    fn instant_tween_is_zero_duration() {
        assert_eq!(instant_tween().duration, Duration::ZERO);
    }

    #[test]
    fn sfx_params_default_is_full_gain_center_no_loop() {
        let p = SfxParams::default();
        assert!((p.gain - 1.0).abs() < f32::EPSILON);
        assert!((p.pan - 0.0).abs() < f32::EPSILON);
        assert!(!p.looping);
    }
}
