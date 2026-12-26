//! Bộ phát hiệu ứng (SFX) — tương ứng các slot 2/3/4/5/6 của `ISoundShell`.
//!
//! Chính sách (đã đối chiếu `docs/tasks/FEAT-09/RE-FINDINGS.md`):
//! - **3 voice / mỗi tên** (bản gốc: 3 `IDirectSoundBuffer`).
//! - **Trần 32 voice toàn cục** + **voice stealing** (thêm mới; bản gốc chỉ bỏ im lặng).
//! - `gain <= 0` ⇒ **cắt sớm, không chạm backend** (bản gốc: `volume <= -10000`).

use std::{collections::HashMap, sync::Arc};

use jx2_vfs::hash_virtual_path;

use crate::{
    backend::{AudioBackend, SfxParams, SfxVoiceState},
    bank::{PreloadReport, SoundBank},
    error::AudioError,
    voice::{AcquireOutcome, VoiceLimiter},
};

/// Giới hạn voice mỗi tên — đúng bằng 3 buffer của bản gốc.
pub const DEFAULT_PER_NAME_VOICES: u8 = 3;

/// Trần voice toàn cục (giá trị thiết kế hiện đại, bản gốc không có).
pub const DEFAULT_GLOBAL_VOICES: u16 = 32;

/// Đường dẫn ảo của bảng âm thanh UI/Game (`sound.pak`/`settings.pak`).
pub const SOUND_LIST_PATH: &str = r"\settings\sound_list.txt";

/// Kết quả của một lần gọi phát.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayOutcome {
    /// Đã phát, kèm id voice.
    Played {
        /// Id voice do backend cấp.
        voice: u32,
    },
    /// Bỏ qua vì gain `<= 0` (tương đương `volume <= -10000` của bản gốc).
    SkippedSilent,
    /// Bỏ qua vì đã đạt giới hạn voice (3/tên hoặc 32 toàn cục).
    SkippedVoiceLimit,
    /// Bỏ qua vì nguồn âm ngoài tầm nghe (không cấp voice, không chạm backend).
    SkippedOutOfRange,
}

/// Voice đang được theo dõi ở tầng chính sách.
#[derive(Debug, Clone)]
struct ActiveVoice {
    hash: u32,
    name: Arc<str>,
    /// Gain người dùng yêu cầu (chưa nhân bus SFX).
    base_gain: f32,
    /// Spatial attenuation gain (`1.0` for non-spatial voices).
    spatial_gain: f32,
    /// World emitter position for live spatial updates (`None` for non-spatial voices).
    emitter_pos: Option<(f32, f32)>,
}

/// Bộ phát hiệu ứng, sở hữu kho `SoundBank` + bộ đếm voice.
pub struct SfxPlayer {
    bank: SoundBank,
    limiter: VoiceLimiter,
    active: HashMap<u32, ActiveVoice>,
    /// Gain của bus SFX (do `Mixer` đẩy xuống mỗi frame khi ramp).
    bus_gain: f32,
}

impl SfxPlayer {
    /// Tạo bộ phát với giới hạn mặc định (3 voice/tên, 32 toàn cục).
    #[must_use]
    pub fn new(bank: SoundBank) -> Self {
        Self::with_limits(bank, DEFAULT_PER_NAME_VOICES, DEFAULT_GLOBAL_VOICES)
    }

    /// Tạo bộ phát với giới hạn tuỳ chỉnh.
    #[must_use]
    pub fn with_limits(bank: SoundBank, per_name_limit: u8, global_limit: u16) -> Self {
        Self {
            bank,
            limiter: VoiceLimiter::new(per_name_limit, global_limit),
            active: HashMap::new(),
            bus_gain: 1.0,
        }
    }

    /// Gain hiện tại của bus SFX.
    #[must_use]
    pub fn bus_gain(&self) -> f32 {
        self.bus_gain
    }

    /// Đặt gain bus SFX, áp lại cho mọi voice đang phát (`base_gain × bus`).
    pub fn set_bus_gain(&mut self, backend: &mut dyn AudioBackend, gain: f32) {
        let gain = gain.clamp(0.0, 1.0);
        if (gain - self.bus_gain).abs() < f32::EPSILON {
            return;
        }
        self.bus_gain = gain;
        let updates: Vec<(u32, f32)> = self
            .active
            .iter()
            .map(|(id, active)| (*id, active.base_gain * active.spatial_gain * gain))
            .collect();
        for (id, voice_gain) in updates {
            backend.set_sfx_gain(id, voice_gain);
        }
    }

    /// Kho âm thanh (chỉ đọc).
    #[must_use]
    pub fn bank(&self) -> &SoundBank {
        &self.bank
    }

    /// Kho âm thanh (chỉnh sửa — dùng để preload).
    pub fn bank_mut(&mut self) -> &mut SoundBank {
        &mut self.bank
    }

    /// Số voice đang phát.
    #[must_use]
    pub fn active_voices(&self) -> u16 {
        self.limiter.total()
    }

    /// Số voice đang phát của một tên (theo hash đường dẫn).
    #[must_use]
    pub fn count_for(&self, name: &str) -> u8 {
        self.limiter.count_for(hash_virtual_path(name))
    }

    /// Phát một hiệu ứng.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu chưa có tệp trong PAK, [`AudioError::Decode`] nếu hỏng,
    /// [`AudioError::Playback`] nếu backend từ chối.
    pub fn play(
        &mut self,
        backend: &mut dyn AudioBackend,
        name: &str,
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        self.play_hashed(backend, hash_virtual_path(name), name, params, None)
    }

    /// Phát một hiệu ứng bằng **byte gốc** của đường dẫn (dùng cho tên CJK mã hoá GBK trong
    /// `sound_list.txt`).
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play`].
    pub fn play_raw(
        &mut self,
        backend: &mut dyn AudioBackend,
        raw_name: &[u8],
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        let label = String::from_utf8_lossy(raw_name).to_string();
        self.play_hashed(backend, jx2_vfs::hash_bytes(raw_name), &label, params, None)
    }

    /// Plays a spatialized SFX tracked at `pos` for live listener/emitter updates.
    pub fn play_spatial(
        &mut self,
        backend: &mut dyn AudioBackend,
        name: &str,
        pos: (f32, f32),
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        self.play_hashed(backend, hash_virtual_path(name), name, params, Some(pos))
    }

    /// Plays a spatialized SFX using raw GBK path bytes tracked at `pos`.
    pub fn play_raw_spatial(
        &mut self,
        backend: &mut dyn AudioBackend,
        raw_name: &[u8],
        pos: (f32, f32),
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        let label = String::from_utf8_lossy(raw_name).to_string();
        self.play_hashed(
            backend,
            jx2_vfs::hash_bytes(raw_name),
            &label,
            params,
            Some(pos),
        )
    }

    /// Returns `(voice_id, (x, y))` for all active positional voices.
    #[must_use]
    pub fn spatial_voices(&self) -> Vec<(u32, (f32, f32))> {
        self.active
            .iter()
            .filter_map(|(id, v)| v.emitter_pos.map(|pos| (*id, pos)))
            .collect()
    }

    /// Updates a positional voice's tracked emitter coordinates.
    pub fn update_emitter(&mut self, id: u32, x: f32, y: f32) -> bool {
        let Some(active) = self.active.get_mut(&id) else {
            return false;
        };
        if active.emitter_pos.is_none() {
            return false;
        }
        active.emitter_pos = Some((x, y));
        true
    }

    /// Updates spatial gain and stereo pan for an active voice.
    pub fn update_voice_spatial(
        &mut self,
        backend: &mut dyn AudioBackend,
        id: u32,
        spatial_gain: f32,
        pan: f32,
    ) -> bool {
        let Some(active) = self.active.get_mut(&id) else {
            return false;
        };
        let spatial_gain = if spatial_gain.is_finite() {
            spatial_gain.clamp(0.0, 1.0)
        } else {
            0.0
        };
        active.spatial_gain = spatial_gain;
        backend.set_sfx_gain(id, active.base_gain * spatial_gain * self.bus_gain);
        backend.set_sfx_pan(
            id,
            if pan.is_finite() {
                pan.clamp(-1.0, 1.0)
            } else {
                0.0
            },
        );
        true
    }

    /// Stops a single active voice by ID and releases its limiter slot and pin.
    pub fn stop_voice(&mut self, backend: &mut dyn AudioBackend, id: u32) -> bool {
        let Some(active) = self.active.remove(&id) else {
            return false;
        };
        backend.stop_sfx(id);
        self.limiter.release(active.hash);
        self.unpin_if_unused(active.hash);
        true
    }

    fn play_hashed(
        &mut self,
        backend: &mut dyn AudioBackend,
        hash: u32,
        label: &str,
        params: SfxParams,
        emitter_pos: Option<(f32, f32)>,
    ) -> Result<PlayOutcome, AudioError> {
        // 1) Cắt sớm khi im lặng — không nạp, không chạm backend (giống bản gốc).
        let requested_gain = params.gain.clamp(0.0, 1.0);
        let (base_gain, spatial_gain) = if emitter_pos.is_some() {
            (1.0, requested_gain)
        } else {
            (requested_gain, 1.0)
        };
        let effective = base_gain * spatial_gain * self.bus_gain;
        if !requested_gain.is_finite() || effective <= 0.0 {
            return Ok(PlayOutcome::SkippedSilent);
        }

        // 2) Dọn các voice đã kết thúc để bộ đếm chính xác.
        self.update(backend);

        // 3) Nạp clip (có thể evict LRU clip không bị ghim).
        let clip = self.bank.clip_by_hash(hash, label)?;

        // 4) Xin voice; nếu chạm trần toàn cục thì steal voice yếu nhất/cũ nhất.
        match self.limiter.try_acquire(clip.hash) {
            AcquireOutcome::Acquired => {}
            AcquireOutcome::NameLimitReached => return Ok(PlayOutcome::SkippedVoiceLimit),
            AcquireOutcome::GlobalLimitReached => {
                let voices = backend.active_sfx_voices();
                let Some(victim) = pick_victim(&voices) else {
                    return Ok(PlayOutcome::SkippedVoiceLimit);
                };
                backend.stop_sfx(victim.id);
                if let Some(active) = self.active.remove(&victim.id) {
                    self.limiter.release(active.hash);
                    self.unpin_if_unused(active.hash);
                }
                if self.limiter.try_acquire(clip.hash) != AcquireOutcome::Acquired {
                    return Ok(PlayOutcome::SkippedVoiceLimit);
                }
            }
        }

        // 5) Phát thật (gain đã nhân bus).
        let voice = match backend.play_sfx(
            &clip,
            SfxParams {
                gain: effective,
                ..params
            },
        ) {
            Ok(id) => id,
            Err(err) => {
                self.limiter.release(clip.hash);
                return Err(err);
            }
        };

        self.active.insert(
            voice,
            ActiveVoice {
                hash: clip.hash,
                name: Arc::clone(&clip.name),
                base_gain,
                spatial_gain,
                emitter_pos,
            },
        );
        self.bank.pin(clip.hash);
        Ok(PlayOutcome::Played { voice })
    }

    /// Dừng mọi voice của một tên bằng **byte gốc** của đường dẫn.
    pub fn stop_raw(&mut self, backend: &mut dyn AudioBackend, raw_name: &[u8]) {
        let hash = jx2_vfs::hash_bytes(raw_name);
        self.stop_hashed(backend, hash);
    }

    /// Dừng mọi voice của một tên.
    pub fn stop(&mut self, backend: &mut dyn AudioBackend, name: &str) {
        let hash = hash_virtual_path(name);
        self.stop_hashed(backend, hash);
    }

    fn stop_hashed(&mut self, backend: &mut dyn AudioBackend, hash: u32) {
        let ids: Vec<u32> = self
            .active
            .iter()
            .filter(|(_, active)| active.hash == hash)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            backend.stop_sfx(id);
            if let Some(active) = self.active.remove(&id) {
                self.limiter.release(active.hash);
                self.unpin_if_unused(active.hash);
            }
        }
    }

    /// Dừng toàn bộ hiệu ứng (slot 6 `StopAllSfx`).
    pub fn stop_all(&mut self, backend: &mut dyn AudioBackend) {
        backend.stop_all_sfx();
        self.active.clear();
        self.limiter.clear();
        self.bank.unpin_all();
    }

    /// Đổi gain của các voice **đang phát** mang tên này (slot 4 `SetSfxVolume`).
    ///
    /// Gain được hiểu là gain người dùng; gain thực tế = `gain × bus SFX`.
    pub fn set_gain(&mut self, backend: &mut dyn AudioBackend, name: &str, gain: f32) {
        let hash = hash_virtual_path(name);
        let base_gain = gain.clamp(0.0, 1.0);
        let ids: Vec<u32> = self
            .active
            .iter()
            .filter(|(_, active)| matches(active, name, hash))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(active) = self.active.get_mut(&id) {
                active.base_gain = base_gain;
                backend.set_sfx_gain(id, base_gain * active.spatial_gain * self.bus_gain);
            }
        }
    }

    /// Có voice nào của tên này đang phát không (slot 5 `IsSfxPlaying`).
    pub fn is_playing(&mut self, backend: &mut dyn AudioBackend, name: &str) -> bool {
        let hash = hash_virtual_path(name);
        backend
            .active_sfx_voices()
            .iter()
            .any(|voice| voice.name.as_ref() == name || hash_virtual_path(&voice.name) == hash)
    }

    /// Đồng bộ bộ đếm với backend (voice kết thúc tự nhiên → giải phóng).
    pub fn update(&mut self, backend: &mut dyn AudioBackend) {
        if self.active.is_empty() {
            return;
        }
        let live: Vec<u32> = backend
            .active_sfx_voices()
            .iter()
            .map(|voice| voice.id)
            .collect();
        let finished: Vec<u32> = self
            .active
            .keys()
            .copied()
            .filter(|id| !live.contains(id))
            .collect();
        for id in finished {
            if let Some(active) = self.active.remove(&id) {
                self.limiter.release(active.hash);
                self.unpin_if_unused(active.hash);
            }
        }
    }

    /// Đọc `\settings\sound_list.txt` từ VFS và nạp trước các section cho trước.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu thiếu tệp cấu hình.
    pub fn preload_sound_list(
        &mut self,
        sections: &[&str],
    ) -> Result<(usize, PreloadReport), AudioError> {
        let bytes = match self.bank.vfs().read(SOUND_LIST_PATH) {
            Ok(bytes) => bytes,
            Err(jx2_vfs::VfsError::FileNotFound(_)) => {
                return Err(AudioError::NotFound {
                    path: SOUND_LIST_PATH.to_string(),
                });
            }
            Err(other) => return Err(AudioError::Vfs(other)),
        };
        Ok(self.bank.load_sound_list(&bytes, sections))
    }

    fn unpin_if_unused(&mut self, hash: u32) {
        if !self.active.values().any(|active| active.hash == hash) {
            self.bank.unpin(hash);
        }
    }
}

fn matches(active: &ActiveVoice, name: &str, hash: u32) -> bool {
    active.hash == hash || active.name.as_ref() == name
}

/// Chọn nạn nhân để steal: gain thấp nhất, cùng gain thì id nhỏ nhất (cũ nhất).
fn pick_victim(voices: &[SfxVoiceState]) -> Option<&SfxVoiceState> {
    voices.iter().min_by(|a, b| {
        a.gain
            .partial_cmp(&b.gain)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.id.cmp(&b.id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::SoundClip;
    use crate::decode;
    use std::sync::Mutex;

    /// Backend giả: đếm lời gọi, mô phỏng voice.
    #[derive(Default)]
    struct FakeBackend {
        next_id: u32,
        voices: Vec<SfxVoiceState>,
        pub plays: Mutex<u32>,
        pub stops: Mutex<u32>,
        pub gains: Mutex<Vec<(u32, f32)>>,
    }

    impl AudioBackend for FakeBackend {
        fn play_music_slot(
            &mut self,
            _slot: usize,
            _audio: decode::DecodedAudio,
            _opts: crate::backend::MusicOptions,
        ) -> Result<(), AudioError> {
            Ok(())
        }
        fn stop_music_slot(&mut self, _slot: usize) {}
        fn pause_music_slot(&mut self, _slot: usize) {}
        fn resume_music_slot(&mut self, _slot: usize) {}
        fn set_music_slot_gain(&mut self, _slot: usize, _gain: f32) {}
        fn is_music_slot_playing(&self, _slot: usize) -> bool {
            false
        }
        fn is_music_playing(&self) -> bool {
            false
        }
        fn stop_music(&mut self) {}
        fn play_sfx(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError> {
            self.next_id += 1;
            *self.plays.lock().unwrap() += 1;
            self.voices.push(SfxVoiceState {
                id: self.next_id,
                name: Arc::clone(&clip.name),
                gain: params.gain,
                pan: if params.pan.is_finite() {
                    params.pan.clamp(-1.0, 1.0)
                } else {
                    0.0
                },
            });
            Ok(self.next_id)
        }
        fn stop_sfx(&mut self, id: u32) {
            *self.stops.lock().unwrap() += 1;
            self.voices.retain(|voice| voice.id != id);
        }
        fn set_sfx_gain(&mut self, id: u32, gain: f32) {
            self.gains.lock().unwrap().push((id, gain));
            if let Some(voice) = self.voices.iter_mut().find(|v| v.id == id) {
                voice.gain = gain;
            }
        }
        fn set_sfx_pan(&mut self, id: u32, pan: f32) {
            let pan = if pan.is_finite() {
                pan.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if let Some(voice) = self.voices.iter_mut().find(|v| v.id == id) {
                voice.pan = pan;
            }
        }
        fn stop_all_sfx(&mut self) {
            self.voices.clear();
        }
        fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState> {
            self.voices.clone()
        }
        fn set_master_volume(&mut self, _gain: f32) {}
    }

    #[test]
    fn pick_victim_prefers_quietest_then_oldest() {
        let voices = vec![
            SfxVoiceState {
                id: 3,
                name: "a".into(),
                gain: 0.5,
                pan: 0.0,
            },
            SfxVoiceState {
                id: 2,
                name: "b".into(),
                gain: 0.2,
                pan: 0.0,
            },
            SfxVoiceState {
                id: 1,
                name: "c".into(),
                gain: 0.2,
                pan: 0.0,
            },
        ];
        let victim = pick_victim(&voices).expect("phải chọn được");
        assert_eq!(victim.id, 1, "cùng gain thì chọn id nhỏ (cũ) hơn");
        assert!(pick_victim(&[]).is_none());
    }

    #[test]
    fn silent_gain_never_touches_backend() {
        // Dùng bank rỗng: nếu code cố nạp clip sẽ lỗi NotFound.
        let vfs = std::sync::Arc::new(jx2_vfs::VirtualFileSystem::default());
        let bank = SoundBank::new(vfs, 8);
        let mut player = SfxPlayer::new(bank);
        let mut backend = FakeBackend::default();

        let outcome = player
            .play(
                &mut backend,
                r"\sound\x.wav",
                SfxParams {
                    gain: 0.0,
                    ..Default::default()
                },
            )
            .expect("không được lỗi");
        assert_eq!(outcome, PlayOutcome::SkippedSilent);
        assert_eq!(*backend.plays.lock().unwrap(), 0);
    }
}
