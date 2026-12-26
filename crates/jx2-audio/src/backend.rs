//! Audio backend — wraps `kira` behind a trait so gameplay stays **backend-agnostic**.
//!
//! Mapping to the legacy `ISoundShell` interface (`docs/tasks/FEAT-09/RE-FINDINGS.md` §3.1):
//!
//! | Legacy (`sound.dll`) | Rust |
//! | :--- | :--- |
//! | `PlayMusic(file, loop)` (slot 7) | [`AudioBackend::play_music_slot`] |
//! | `StopMusic()` (slot 8) | [`AudioBackend::stop_music`] |
//! | `SetMusicVolume(v)` (slot 9) | [`AudioBackend::set_music_slot_gain`] |
//! | `IsMusicPlaying()` (slot 10) | [`AudioBackend::is_music_playing`] |
//! | `PlaySfx(name, pan, volume, loop)` (slot 2) | [`AudioBackend::play_sfx`] |
//! | `StopSfx(name)` (slot 3) | [`AudioBackend::stop_sfx`] |
//! | `SetSfxVolume(name, v)` (slot 4) | [`AudioBackend::set_sfx_gain`] |
//! | `StopAllSfx()` (slot 6) | [`AudioBackend::stop_all_sfx`] |
//!
//! Default backend is `kira` + `cpal` (WASAPI/ALSA/CoreAudio). `MockBackend` allows
//! headless/CI testing **without an audio device**.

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

/// Silence threshold for `kira` (`Decibels::SILENCE = -60 dB`).
const MIN_DECIBELS: f32 = -60.0;

/// Options for BGM playback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicOptions {
    /// Loop infinitely — matches legacy `KMusic::Play` calling `Play(0, 0, 1)`.
    pub looping: bool,
    /// Linear gain in `0.0..=1.0`.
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

/// Parameters for one SFX playback (mapped from `ISoundShell::PlaySfx`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SfxParams {
    /// Linear gain `0.0..=1.0`. `0.0` skips playback (matching legacy `volume <= -10000`).
    pub gain: f32,
    /// Stereo pan `-1.0` (left) .. `+1.0` (right), corresponding to `pan -10000..10000`.
    pub pan: f32,
    /// Loop infinitely (used for ambient/persistent loops).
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

/// State of an active SFX voice reported by the backend.
#[derive(Debug, Clone, PartialEq)]
pub struct SfxVoiceState {
    /// Backend-assigned voice identifier.
    pub id: u32,
    /// Clip name (used for `is_playing`/`stop` lookups).
    pub name: Arc<str>,
    /// Current linear gain (used to select voice-stealing victims).
    pub gain: f32,
    /// Current stereo pan (`-1.0..=1.0`).
    pub pan: f32,
}

/// Immediate tween (zero duration — `kira` handles this as an instant change).
#[must_use]
pub fn instant_tween() -> Tween {
    Tween {
        start_time: StartTime::Immediate,
        duration: Duration::ZERO,
        easing: Easing::Linear,
    }
}

/// Converts linear gain `0.0..=1.0` to decibels, clamped at `kira`'s silence threshold.
///
/// Legacy `DirectSound` uses 1/100 dB units in `-10000..0`; `-10000` (silence) maps to
/// `Decibels::SILENCE` (-60 dB) in `kira`.
#[must_use]
pub fn gain_to_decibels(gain: f32) -> Decibels {
    let g = gain.clamp(0.0, 1.0);
    if g <= 0.001 {
        return Decibels::SILENCE;
    }
    Decibels((20.0 * g.log10()).max(MIN_DECIBELS))
}

/// Audio backend interface.
///
/// All `kira` calls stay behind this trait so backend API changes stay isolated to this module.
pub trait AudioBackend {
    // ----- Background Music (slotted for crossfade) -----
    /// Plays BGM in a slot (`0` or `1`), replacing any previous track in that slot.
    fn play_music_slot(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError>;
    /// Stops a music slot.
    fn stop_music_slot(&mut self, slot: usize);
    /// Pauses a music slot.
    fn pause_music_slot(&mut self, slot: usize);
    /// Resumes a music slot.
    fn resume_music_slot(&mut self, slot: usize);
    /// Sets linear gain (`0.0..=1.0`) for a music slot (used for fades).
    fn set_music_slot_gain(&mut self, slot: usize, gain: f32);
    /// Returns whether a music slot is currently playing.
    fn is_music_slot_playing(&self, slot: usize) -> bool;
    /// Returns whether any music slot is currently playing.
    fn is_music_playing(&self) -> bool;
    /// Stops all BGM playback.
    fn stop_music(&mut self);

    // ----- Sound Effects -----
    /// Plays an SFX clip and returns its backend-assigned voice ID.
    fn play_sfx(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError>;
    /// Stops an active SFX voice by ID.
    fn stop_sfx(&mut self, id: u32);
    /// Updates linear gain on an active SFX voice.
    fn set_sfx_gain(&mut self, id: u32, gain: f32);
    /// Updates stereo pan (`-1.0..=1.0`) on an active SFX voice.
    fn set_sfx_pan(&mut self, id: u32, pan: f32);
    /// Stops all active SFX voices.
    fn stop_all_sfx(&mut self);
    /// Lists active SFX voices (pruning any finished voices).
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState>;

    // ----- Ambient -----
    /// Plays a looping ambient track on `Bus::Ambient`.
    fn play_ambient_loop(&mut self, _audio: DecodedAudio, _gain: f32) -> Result<(), AudioError> {
        Ok(())
    }
    /// Stops the active ambient loop.
    fn stop_ambient_loop(&mut self) {}
    /// Sets linear gain (`0.0..=1.0`) on the active ambient loop.
    fn set_ambient_gain(&mut self, _gain: f32) {}
    /// Returns whether an ambient loop is currently playing.
    fn is_ambient_playing(&self) -> bool {
        false
    }

    // ----- General -----
    /// Sets main-track master volume (`0.0..=1.0`).
    fn set_master_volume(&mut self, gain: f32);
    /// Advances one render tick on headless/mock backends without a hardware device.
    fn tick(&mut self) {}
}

/// Number of BGM slots (two slots support crossfades between old and new tracks).
pub const MUSIC_SLOTS: usize = 2;

/// SFX voice managed by `kira`.
///
/// Each voice owns a dedicated `TrackHandle` so gain can be updated while playing
/// (`kira 0.12` exposes `set_volume` on tracks rather than `StaticSoundHandle`).
struct KiraVoice {
    id: u32,
    name: Arc<str>,
    gain: f32,
    pan: f32,
    #[allow(dead_code)]
    track: TrackHandle,
    handle: StaticSoundHandle,
}

/// Slotted BGM voice (each slot owns a track for independent crossfade gain).
struct MusicVoice {
    track: TrackHandle,
    handle: StaticSoundHandle,
}

/// Shared `kira` core across real-device and mock backends.
pub struct KiraAudio<B: Backend> {
    manager: AudioManager<B>,
    music_track: TrackHandle,
    music_voices: [Option<MusicVoice>; MUSIC_SLOTS],
    ambient_track: TrackHandle,
    ambient_voice: Option<MusicVoice>,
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
            .map_err(|_| AudioError::Playback("music sub-track capacity exhausted".to_string()))?;
        let ambient_track = manager.add_sub_track(TrackBuilder::new()).map_err(|_| {
            AudioError::Playback("ambient sub-track capacity exhausted".to_string())
        })?;
        let sfx_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("SFX sub-track capacity exhausted".to_string()))?;
        Ok(Self {
            manager,
            music_track,
            music_voices: std::array::from_fn(|_| None),
            ambient_track,
            ambient_voice: None,
            sfx_track,
            voices: Vec::new(),
            next_voice_id: 1,
        })
    }

    // ----- Background Music (slotted for crossfade) -----

    fn play_music_slot_impl(
        &mut self,
        slot: usize,
        audio: DecodedAudio,
        opts: MusicOptions,
    ) -> Result<(), AudioError> {
        if slot >= MUSIC_SLOTS {
            return Err(AudioError::Playback(format!("invalid music slot: {slot}")));
        }
        self.stop_music_slot_impl(slot);

        // Per-slot sub-track enables independent gain updates during crossfade.
        let mut track = self
            .music_track
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("music slot track capacity exhausted".to_string()))?;
        track.set_volume(gain_to_decibels(opts.volume), instant_tween());

        let mut data = audio.sound;
        if opts.looping {
            // Legacy `Play(0, 0, 1)` loops infinitely.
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
            // Dropping the voice drops its TrackHandle and stops audio output.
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

    // ----- Ambient -----

    fn play_ambient_loop_impl(&mut self, audio: DecodedAudio, gain: f32) -> Result<(), AudioError> {
        self.ambient_voice = None;
        let mut track = self
            .ambient_track
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("ambient track capacity exhausted".to_string()))?;
        track.set_volume(gain_to_decibels(gain), instant_tween());
        let data = audio.sound.loop_region(0.0..);
        let handle = track
            .play(data)
            .map_err(|err| AudioError::Playback(err.to_string()))?;
        self.ambient_voice = Some(MusicVoice { track, handle });
        Ok(())
    }

    fn stop_ambient_loop_impl(&mut self) {
        self.ambient_voice = None;
    }

    fn set_ambient_gain_impl(&mut self, gain: f32) {
        if let Some(voice) = self.ambient_voice.as_mut() {
            voice
                .track
                .set_volume(gain_to_decibels(gain), instant_tween());
        }
    }

    fn is_ambient_playing_impl(&self) -> bool {
        self.ambient_voice.as_ref().is_some_and(|voice| {
            matches!(
                voice.handle.state(),
                PlaybackState::Playing | PlaybackState::Resuming
            )
        })
    }

    // ----- Sound Effects -----

    fn play_sfx_impl(&mut self, clip: &SoundClip, params: SfxParams) -> Result<u32, AudioError> {
        self.prune_voices();

        // Dedicated sub-track per voice enables live gain updates while playing.
        let mut track = self
            .sfx_track
            .add_sub_track(TrackBuilder::new())
            .map_err(|_| AudioError::Playback("SFX voice track capacity exhausted".to_string()))?;

        let gain = params.gain.clamp(0.0, 1.0);
        track.set_volume(gain_to_decibels(gain), instant_tween());

        let pan = if params.pan.is_finite() {
            params.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let mut data = clip.audio.sound.clone();
        data = data.panning(pan);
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
            pan,
            track,
            handle,
        });
        Ok(id)
    }

    fn stop_sfx_impl(&mut self, id: u32) {
        // Removing the voice drops its TrackHandle and stops its audio.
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

    fn set_sfx_pan_impl(&mut self, id: u32, pan: f32) {
        let pan = if pan.is_finite() {
            pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if let Some(voice) = self.voices.iter_mut().find(|voice| voice.id == id) {
            voice.pan = pan;
            voice.handle.set_panning(pan, instant_tween());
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
                pan: voice.pan,
            })
            .collect()
    }

    fn prune_voices(&mut self) {
        self.voices
            .retain(|voice| !matches!(voice.handle.state(), PlaybackState::Stopped));
    }

    // ----- General -----

    fn set_master_volume_impl(&mut self, gain: f32) {
        self.manager
            .main_track()
            .set_volume(gain_to_decibels(gain), instant_tween());
    }
}

impl KiraAudio<DefaultBackend> {
    /// Opens the default OS audio playback device.
    ///
    /// # Errors
    /// Returns [`AudioError::DeviceUnavailable`] when no audio device is present (CI/headless) or driver initialization fails.
    pub fn new_device() -> Result<Self, AudioError> {
        Self::from_settings(AudioManagerSettings::<DefaultBackend>::default())
    }
}

impl KiraAudio<MockBackend> {
    /// Headless mock backend (no audio hardware output) for unit/CI tests; lower `sample_rate` renders faster.
    pub fn new_mock(sample_rate: u32) -> Result<Self, AudioError> {
        let settings = AudioManagerSettings::<MockBackend> {
            backend_settings: MockBackendSettings { sample_rate },
            ..Default::default()
        };
        Self::from_settings(settings)
    }

    /// Advances one render step (flushes commands and mixes samples) so playback state updates.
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
    fn set_sfx_pan(&mut self, id: u32, pan: f32) {
        self.set_sfx_pan_impl(id, pan);
    }
    fn stop_all_sfx(&mut self) {
        self.stop_all_sfx_impl();
    }
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState> {
        self.active_sfx_voices_impl()
    }
    fn play_ambient_loop(&mut self, audio: DecodedAudio, gain: f32) -> Result<(), AudioError> {
        self.play_ambient_loop_impl(audio, gain)
    }
    fn stop_ambient_loop(&mut self) {
        self.stop_ambient_loop_impl();
    }
    fn set_ambient_gain(&mut self, gain: f32) {
        self.set_ambient_gain_impl(gain);
    }
    fn is_ambient_playing(&self) -> bool {
        self.is_ambient_playing_impl()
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
    fn set_sfx_pan(&mut self, id: u32, pan: f32) {
        self.set_sfx_pan_impl(id, pan);
    }
    fn stop_all_sfx(&mut self) {
        self.stop_all_sfx_impl();
    }
    fn active_sfx_voices(&mut self) -> Vec<SfxVoiceState> {
        self.active_sfx_voices_impl()
    }
    fn play_ambient_loop(&mut self, audio: DecodedAudio, gain: f32) -> Result<(), AudioError> {
        self.play_ambient_loop_impl(audio, gain)
    }
    fn stop_ambient_loop(&mut self) {
        self.stop_ambient_loop_impl();
    }
    fn set_ambient_gain(&mut self, gain: f32) {
        self.set_ambient_gain_impl(gain);
    }
    fn is_ambient_playing(&self) -> bool {
        self.is_ambient_playing_impl()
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
