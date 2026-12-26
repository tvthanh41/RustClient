//! # jx2-audio
//!
//! Audio subsystem for the Rust JX2 client (`FEAT-09`).
//!
//! Reimplements legacy `sound.dll` (`CreateSoundShell` / `ISoundShell`) on top of
//! cross-platform `kira`/`cpal`, replacing DirectSound 8:
//!
//! - **Background Music (BGM)**: streams/decodes MP3/WAV from PAK bytes with looping and volume control.
//! - **Sound Effects (SFX)**: preloaded sound bank with LRU cache and voice limits (3 per clip + 32 global).
//! - **Mixing**: 4-bus mixer (`Master`/`Music`/`SFX`/`Ambient`), 0..100 UI scale (Task-09-03).
//! - **2D Spatialization**: listener-relative stereo panning and distance attenuation (Task-09-04).
//!
//! ## Example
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
//! vfs.load_package(data_dir.join("sound.pak"))?;
//! vfs.load_package(data_dir.join("settings.pak"))?;
//!
//! let mut audio = AudioEngine::new(Arc::new(vfs))?;
//! audio.play_music(r"\music\Music150.mp3")?;
//! audio.preload_sound_list()?;
//! audio.play_sfx(r"\sound\sound_i008.wav")?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Design Principles
//!
//! 1. **Never panic** on audio failures: all fallible APIs return [`AudioError`].
//! 2. **Device-independent tests**: all logic can run against `kira::backend::MockBackend`.
//! 3. **Backend isolation**: all `kira` usage stays behind [`AudioBackend`].

pub mod ambient;
pub mod backend;
pub mod bank;
pub mod bgm;
pub mod config;
pub mod decode;
pub mod error;
pub mod fade;
pub mod map_music;
pub mod mixer;
pub mod npc_sound;
pub mod sfx;
pub mod spatial;
pub mod voice;

pub use ambient::{WeatherAudioEntry, WeatherAudioTable, WEATHER_INI_PATH};
pub use backend::{
    gain_to_decibels, instant_tween, AudioBackend, KiraAudio, MusicOptions, SfxParams,
    SfxVoiceState, MUSIC_SLOTS,
};
pub use bank::{
    parse_sound_list, BankStats, PreloadReport, SoundBank, SoundClip, SoundListEntry,
    SoundListTable,
};
pub use bgm::MusicPlayer;
pub use config::ConfigStore;
pub use decode::probe::WavProbe;
pub use decode::{decode_bytes, inspect_header, AudioInfo, DecodedAudio};
pub use error::AudioError;
pub use fade::{Crossfade, Fade, DEFAULT_CROSSFADE};
pub use map_music::{MusicEntry, MusicTable, TitleMusicConfig, MUSIC_LIST_PATH};
pub use mixer::{
    gain_to_ds_volume, slider_to_gain, Bus, Mixer, MixerConfig, BUS_COUNT, DEFAULT_RAMP,
};
pub use npc_sound::{
    NpcActionSoundTable, NPC_ACTION_SOUND_COLUMNS, NPC_ACTION_SOUND_TABLE_HASH,
    NPC_ACTION_SOUND_TABLE_RAW_PATH,
};
pub use sfx::{
    PlayOutcome, SfxPlayer, DEFAULT_GLOBAL_VOICES, DEFAULT_PER_NAME_VOICES, SOUND_LIST_PATH,
};
pub use spatial::{Listener, Rolloff, SpatialConfig, SpatialGain};
pub use voice::{AcquireOutcome, VoiceLimiter};

/// Compatibility alias per `Task-09-04` design — same type as [`AudioEngine`].
pub type AudioSystem = AudioEngine;

use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;

/// Default capacity of the SFX clip cache.
pub const DEFAULT_BANK_CAPACITY: usize = 128;

/// Main audio facade for the game client.
///
/// Owns a single shared [`AudioBackend`] (used for BGM, SFX, and ambient), a VFS handle,
/// [`MusicPlayer`], [`SfxPlayer`], the **4-bus [`Mixer`]**, and an optional [`ConfigStore`].
pub struct AudioEngine {
    backend: Box<dyn AudioBackend>,
    vfs: Arc<VirtualFileSystem>,
    music: MusicPlayer,
    sfx: SfxPlayer,
    mixer: Mixer,
    config_store: Option<ConfigStore>,
    listener: Listener,
    spatial: SpatialConfig,
    music_table: Option<MusicTable>,
    ambient_hash: Option<u32>,
    ambient_bus_gain: f32,
}

impl AudioEngine {
    /// Opens the system audio playback device (WASAPI/ALSA/CoreAudio).
    ///
    /// # Errors
    /// Returns [`AudioError::DeviceUnavailable`] when no audio device is available.
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::DefaultBackend>::new_device()?;
        Self::with_backend(vfs, Box::new(backend))
    }

    /// Creates a headless mock engine (silent) for unit and CI tests.
    ///
    /// # Errors
    /// Fails only if `kira` rejects the mock backend settings.
    pub fn mock(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::mock::MockBackend>::new_mock(48_000)?;
        Self::with_backend(vfs, Box::new(backend))
    }

    /// Creates an engine backed by a custom [`AudioBackend`].
    ///
    /// # Errors
    /// Reserved for future lazy backend initialization errors.
    pub fn with_backend(
        vfs: Arc<VirtualFileSystem>,
        backend: Box<dyn AudioBackend>,
    ) -> Result<Self, AudioError> {
        let bank = SoundBank::new(Arc::clone(&vfs), DEFAULT_BANK_CAPACITY);
        let mixer = Mixer::new(MixerConfig::default());
        let ambient_bus_gain = mixer.effective(Bus::Ambient);
        Ok(Self {
            backend,
            vfs,
            music: MusicPlayer::new(),
            sfx: SfxPlayer::new(bank),
            mixer,
            config_store: None,
            listener: Listener::default(),
            spatial: SpatialConfig::default(),
            music_table: None,
            ambient_hash: None,
            ambient_bus_gain,
        })
    }

    /// Enables loading/saving volume settings at `root\UserData\audio.ini` and applies them immediately.
    ///
    /// # Errors
    /// Falls back to defaults with a warning log if the file is missing or malformed.
    pub fn with_config_root(
        mut self,
        root: impl AsRef<std::path::Path>,
    ) -> Result<Self, AudioError> {
        let store = ConfigStore::load(root.as_ref(), config::DEFAULT_DEBOUNCE);
        self.mixer.apply_config(store.current());
        self.mixer.update(std::time::Duration::from_secs(1));
        self.config_store = Some(store);
        self.apply_mixer_gains();
        Ok(self)
    }

    /// Read-only mixer accessor.
    #[must_use]
    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    /// Current volume/mute mixer configuration.
    #[must_use]
    pub fn mixer_config(&self) -> MixerConfig {
        *self.mixer.config()
    }

    /// Sets volume for a bus (`0..=100`, matching legacy UI slider scale).
    pub fn set_volume(&mut self, bus: Bus, value: u8) {
        self.mixer.set(bus, value);
        self.apply_mixer_gains();
        self.mark_config_dirty();
    }

    /// Current configured volume for a bus (`0..=100`).
    #[must_use]
    pub fn volume(&self, bus: Bus) -> u8 {
        self.mixer.config().volume(bus)
    }

    /// Mutes or unmutes a bus.
    pub fn set_muted(&mut self, bus: Bus, muted: bool) {
        self.mixer.set_muted(bus, muted);
        self.apply_mixer_gains();
        self.mark_config_dirty();
    }

    /// Returns whether a bus is muted.
    #[must_use]
    pub fn is_muted(&self, bus: Bus) -> bool {
        self.mixer.config().muted(bus)
    }

    /// Flushes dirty audio config immediately (call on client exit). Returns `Ok(false)` if clean.
    ///
    /// # Errors
    /// Returns an I/O error if writing the config file fails.
    pub fn save_config(&mut self) -> std::io::Result<bool> {
        match &mut self.config_store {
            Some(store) if store.is_dirty() => {
                store.flush()?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Active VFS handle.
    #[must_use]
    pub fn vfs(&self) -> &Arc<VirtualFileSystem> {
        &self.vfs
    }

    /// Mutable access to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut dyn AudioBackend {
        self.backend.as_mut()
    }

    /// Read-only music player accessor.
    #[must_use]
    pub fn music(&self) -> &MusicPlayer {
        &self.music
    }

    /// Read-only SFX player accessor.
    #[must_use]
    pub fn sfx(&self) -> &SfxPlayer {
        &self.sfx
    }

    /// Mutable SFX player accessor.
    pub fn sfx_mut(&mut self) -> &mut SfxPlayer {
        &mut self.sfx
    }

    /// Read-only sound bank accessor.
    #[must_use]
    pub fn bank(&self) -> &SoundBank {
        self.sfx.bank()
    }

    /// Reads and decodes an audio file from VFS without playing it.
    ///
    /// # Errors
    /// Returns [`AudioError::NotFound`], [`AudioError::Decode`], or [`AudioError::Vfs`].
    pub fn load(&self, virtual_path: &str) -> Result<DecodedAudio, AudioError> {
        MusicPlayer::load_from_vfs(&self.vfs, virtual_path)
    }

    // ------------------------------------------------------------------
    // Background Music
    // ------------------------------------------------------------------

    /// Plays BGM with infinite looping (matching legacy `KMusic::Play`).
    ///
    /// # Errors
    /// Same as [`AudioEngine::load`] and [`AudioError::Playback`].
    pub fn play_music(&mut self, virtual_path: &str) -> Result<(), AudioError> {
        self.play_music_looped(virtual_path, true)
    }

    /// Plays BGM with explicit looping control.
    ///
    /// # Errors
    /// Same as [`AudioEngine::play_music`].
    pub fn play_music_looped(
        &mut self,
        virtual_path: &str,
        looping: bool,
    ) -> Result<(), AudioError> {
        self.music
            .play_from_vfs(&self.vfs, self.backend.as_mut(), virtual_path, looping)
    }

    /// Crossfades to a new BGM track (default 1.5s when using [`DEFAULT_CROSSFADE`]).
    ///
    /// # Errors
    /// Same as [`AudioEngine::play_music`].
    pub fn crossfade_music(
        &mut self,
        virtual_path: &str,
        duration: std::time::Duration,
    ) -> Result<(), AudioError> {
        self.music.crossfade_to(
            &self.vfs,
            self.backend.as_mut(),
            virtual_path,
            true,
            duration,
        )
    }

    /// Play BGM from VFS using raw path bytes (preserving GBK encoding).
    pub fn play_music_raw(&mut self, raw_path: &[u8], looping: bool) -> Result<(), AudioError> {
        self.music
            .play_from_vfs_raw(&self.vfs, self.backend.as_mut(), raw_path, looping)
    }

    /// Crossfade to a BGM track from VFS using raw path bytes (preserving GBK encoding).
    pub fn crossfade_music_raw(
        &mut self,
        raw_path: &[u8],
        duration: std::time::Duration,
    ) -> Result<(), AudioError> {
        self.music
            .crossfade_to_raw(&self.vfs, self.backend.as_mut(), raw_path, true, duration)
    }

    /// Hash `g_FileNameHash` of the currently loaded/playing BGM track, if any.
    #[must_use]
    pub fn current_music_hash(&self) -> Option<u32> {
        self.music.current_track_hash()
    }

    /// Stops BGM playback.
    pub fn stop_music(&mut self) {
        self.music.stop(self.backend.as_mut());
    }

    /// Pauses BGM playback.
    pub fn pause_music(&mut self) {
        self.music.pause(self.backend.as_mut());
    }

    /// Resumes BGM playback.
    pub fn resume_music(&mut self) {
        self.music.resume(self.backend.as_mut());
    }

    /// Returns whether BGM is currently playing.
    #[must_use]
    pub fn is_music_playing(&self) -> bool {
        self.music.is_playing(self.backend.as_ref())
    }

    /// Sets BGM volume using linear gain `0.0..=1.0` (compatibility API).
    ///
    /// Converts to the `0..100` slider scale and routes through [`Mixer`].
    pub fn set_music_volume(&mut self, gain: f32) {
        self.set_volume(Bus::Music, gain_to_slider(gain));
    }

    /// Sets master volume using linear gain `0.0..=1.0` (compatibility API).
    pub fn set_master_volume(&mut self, gain: f32) {
        self.set_volume(Bus::Master, gain_to_slider(gain));
    }

    /// Advances per-frame state: mixer ramps, crossfade, bus gains, and debounced config writes.
    pub fn update(&mut self, dt: std::time::Duration) {
        self.mixer.update(dt);
        self.apply_mixer_gains();
        self.music.update(self.backend.as_mut(), dt);
        self.backend.tick();
        self.sfx.update(self.backend.as_mut());
        if let Some(store) = self.config_store.as_mut() {
            let _ = store.update(dt);
        }
    }

    /// Pushes effective mixer bus gains down to the active channels.
    fn apply_mixer_gains(&mut self) {
        let music_gain = self.mixer.effective(Bus::Music);
        self.music.set_bus_gain(self.backend.as_mut(), music_gain);
        let sfx_gain = self.mixer.effective(Bus::Sfx);
        self.sfx.set_bus_gain(self.backend.as_mut(), sfx_gain);
        let ambient_gain = self.mixer.effective(Bus::Ambient);
        self.ambient_bus_gain = ambient_gain;
        self.backend.set_ambient_gain(ambient_gain);
    }

    // ------------------------------------------------------------------
    // Ambient Audio (Bus::Ambient)
    // ------------------------------------------------------------------

    /// Plays a looping ambient sound from a virtual path on `Bus::Ambient`.
    pub fn play_ambient(&mut self, virtual_path: &str) -> Result<(), AudioError> {
        let hash = jx2_vfs::hash_virtual_path(virtual_path);
        if self.ambient_hash == Some(hash) && self.backend.is_ambient_playing() {
            return Ok(());
        }
        let audio = MusicPlayer::load_from_vfs(&self.vfs, virtual_path)?;
        let gain = self.mixer.effective(Bus::Ambient);
        self.ambient_bus_gain = gain;
        self.backend.play_ambient_loop(audio, gain)?;
        self.ambient_hash = Some(hash);
        Ok(())
    }

    /// Plays a looping ambient sound from raw GBK path bytes on `Bus::Ambient`.
    pub fn play_ambient_raw(&mut self, raw_path: &[u8]) -> Result<(), AudioError> {
        let norm = bgm::normalize_raw_path(raw_path);
        let hash = jx2_vfs::hash_bytes(&norm);
        if self.ambient_hash == Some(hash) && self.backend.is_ambient_playing() {
            return Ok(());
        }
        let audio = MusicPlayer::load_from_vfs_raw(&self.vfs, raw_path)?;
        let gain = self.mixer.effective(Bus::Ambient);
        self.ambient_bus_gain = gain;
        self.backend.play_ambient_loop(audio, gain)?;
        self.ambient_hash = Some(hash);
        Ok(())
    }

    /// Stops the active ambient loop.
    pub fn stop_ambient(&mut self) {
        self.ambient_hash = None;
        self.backend.stop_ambient_loop();
    }

    /// Returns whether an ambient loop is currently playing.
    #[must_use]
    pub fn is_ambient_playing(&self) -> bool {
        self.backend.is_ambient_playing()
    }

    /// Current effective linear gain of `Bus::Ambient`.
    #[must_use]
    pub fn ambient_bus_gain(&self) -> f32 {
        self.ambient_bus_gain
    }

    fn mark_config_dirty(&mut self) {
        if let Some(store) = self.config_store.as_mut() {
            let config = *self.mixer.config();
            store.mark(config);
        }
    }

    // ------------------------------------------------------------------
    // Sound Effects
    // ------------------------------------------------------------------

    /// Plays an SFX clip at full gain, centered pan, non-looping.
    ///
    /// # Errors
    /// Same as [`SfxPlayer::play`].
    pub fn play_sfx(&mut self, virtual_path: &str) -> Result<PlayOutcome, AudioError> {
        self.sfx
            .play(self.backend.as_mut(), virtual_path, SfxParams::default())
    }

    /// Plays an SFX clip with explicit parameters.
    ///
    /// # Errors
    /// Same as [`SfxPlayer::play`].
    pub fn play_sfx_with(
        &mut self,
        virtual_path: &str,
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        self.sfx.play(self.backend.as_mut(), virtual_path, params)
    }

    /// Plays an SFX clip using **raw bytes** of the path (CJK/GBK names in `sound_list.txt`).
    ///
    /// # Errors
    /// Same as [`SfxPlayer::play_raw`].
    pub fn play_sfx_raw(&mut self, raw_name: &[u8]) -> Result<PlayOutcome, AudioError> {
        self.sfx
            .play_raw(self.backend.as_mut(), raw_name, SfxParams::default())
    }

    /// Stops all voices matching a raw GBK path.
    pub fn stop_sfx_raw(&mut self, raw_name: &[u8]) {
        self.sfx.stop_raw(self.backend.as_mut(), raw_name);
    }

    /// Stops all voices matching a virtual path.
    pub fn stop_sfx(&mut self, virtual_path: &str) {
        self.sfx.stop(self.backend.as_mut(), virtual_path);
    }

    /// Updates gain for all **currently playing** voices matching this virtual path.
    pub fn set_sfx_gain(&mut self, virtual_path: &str, gain: f32) {
        self.sfx.set_gain(self.backend.as_mut(), virtual_path, gain);
    }

    /// Stops all playing SFX voices.
    pub fn stop_all_sfx(&mut self) {
        self.sfx.stop_all(self.backend.as_mut());
    }

    /// Returns whether any voice for this virtual path is currently playing.
    pub fn is_sfx_playing(&mut self, virtual_path: &str) -> bool {
        self.sfx.is_playing(self.backend.as_mut(), virtual_path)
    }

    // ------------------------------------------------------------------
    // 2D Spatialization (Task-09-04)
    // ------------------------------------------------------------------

    /// Sets the listener position (local player / camera focus).
    pub fn set_listener(&mut self, x: f32, y: f32) {
        self.listener = Listener::new(x, y);
        for (voice, (ex, ey)) in self.sfx.spatial_voices() {
            let spatial = spatial::compute(self.listener, ex, ey, &self.spatial);
            self.sfx
                .update_voice_spatial(self.backend.as_mut(), voice, spatial.gain, spatial.pan);
        }
    }

    /// Updates a positional voice's emitter position and recomputes its 2D spatial gain/pan.
    pub fn update_voice_position(&mut self, voice: u32, x: f32, y: f32) -> bool {
        if !self.sfx.update_emitter(voice, x, y) {
            return false;
        }
        let spatial = spatial::compute(self.listener, x, y, &self.spatial);
        self.sfx
            .update_voice_spatial(self.backend.as_mut(), voice, spatial.gain, spatial.pan)
    }

    /// Stops a single active SFX voice by backend voice ID.
    pub fn stop_sfx_voice(&mut self, voice: u32) -> bool {
        self.sfx.stop_voice(self.backend.as_mut(), voice)
    }

    /// Current listener position.
    #[must_use]
    pub fn listener(&self) -> Listener {
        self.listener
    }

    /// Current spatial attenuation configuration.
    #[must_use]
    pub fn spatial_config(&self) -> &SpatialConfig {
        &self.spatial
    }

    /// Updates spatial attenuation configuration.
    pub fn set_spatial_config(&mut self, config: SpatialConfig) {
        self.spatial = config;
    }

    /// Plays an SFX clip at a world coordinate (stereo pan + distance attenuation).
    ///
    /// Returns [`PlayOutcome::SkippedOutOfRange`] if culled beyond listener range without allocating a voice.
    ///
    /// # Errors
    /// Same as [`SfxPlayer::play`].
    pub fn play_sfx_at(
        &mut self,
        virtual_path: &str,
        x: f32,
        y: f32,
    ) -> Result<PlayOutcome, AudioError> {
        let spatial = spatial::compute(self.listener, x, y, &self.spatial);
        if spatial.culled {
            return Ok(PlayOutcome::SkippedOutOfRange);
        }
        self.sfx.play_spatial(
            self.backend.as_mut(),
            virtual_path,
            (x, y),
            SfxParams {
                gain: spatial.gain,
                pan: spatial.pan,
                looping: false,
            },
        )
    }

    /// Same as [`AudioEngine::play_sfx_at`], using **raw GBK bytes** for the path.
    ///
    /// # Errors
    /// Same as [`SfxPlayer::play_raw`].
    pub fn play_sfx_at_raw(
        &mut self,
        raw_name: &[u8],
        x: f32,
        y: f32,
    ) -> Result<PlayOutcome, AudioError> {
        self.play_sfx_at_raw_with(raw_name, x, y, false)
    }

    /// Spatialized playback using raw GBK path bytes with explicit looping control.
    ///
    /// Returns [`PlayOutcome::SkippedOutOfRange`] when culled beyond listener range.
    pub fn play_sfx_at_raw_with(
        &mut self,
        raw_name: &[u8],
        x: f32,
        y: f32,
        looping: bool,
    ) -> Result<PlayOutcome, AudioError> {
        let spatial = spatial::compute(self.listener, x, y, &self.spatial);
        if spatial.culled {
            return Ok(PlayOutcome::SkippedOutOfRange);
        }
        self.sfx.play_raw_spatial(
            self.backend.as_mut(),
            raw_name,
            (x, y),
            SfxParams {
                gain: spatial.gain,
                pan: spatial.pan,
                looping,
            },
        )
    }

    // ------------------------------------------------------------------
    // Map -> Music Table (Task-09-04)
    // ------------------------------------------------------------------

    /// Lazily loaded `map -> music` table from `\settings\music_list.ini`.
    ///
    /// # Errors
    /// Returns [`AudioError::NotFound`] if missing, or a VFS error if a PAK is corrupt.
    pub fn music_table(&mut self) -> Result<&MusicTable, AudioError> {
        if self.music_table.is_none() {
            self.music_table = Some(MusicTable::from_vfs(&self.vfs)?);
        }
        Ok(self
            .music_table
            .as_ref()
            .expect("music_table populated above"))
    }

    /// Plays the BGM track mapped to `map_id` (crossfading if another track is playing).
    ///
    /// Returns `Ok(None)` without changing playback if `map_id` is absent from `[MAP]`.
    /// Does not restart playback if the mapped track is already playing.
    ///
    /// # Errors
    /// Same as [`AudioEngine::music_table`] and [`AudioEngine::play_music`].
    pub fn play_music_for_map(&mut self, map_id: u32) -> Result<Option<String>, AudioError> {
        let (raw_path, display_path, hash) = {
            let table = self.music_table()?;
            match table.music_for_map(map_id) {
                Some(entry) => (entry.raw_path.clone(), entry.path.clone(), entry.hash),
                None => return Ok(None),
            }
        };

        if self.is_music_playing() && self.music.current_track_hash() == Some(hash) {
            return Ok(Some(display_path));
        }

        if self.is_music_playing() {
            self.crossfade_music_raw(&raw_path, DEFAULT_CROSSFADE)?;
        } else {
            self.play_music_raw(&raw_path, true)?;
        }
        Ok(Some(display_path))
    }

    /// Preloads a list of SFX clip paths.
    pub fn preload_sounds<'a>(
        &mut self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> PreloadReport {
        self.sfx.bank_mut().preload(names)
    }

    /// Preloads all `[Ui]` and `[Game]` entries from `\settings\sound_list.txt`.
    ///
    /// # Errors
    /// Returns [`AudioError::NotFound`] if the config file is missing.
    pub fn preload_sound_list(&mut self) -> Result<(usize, PreloadReport), AudioError> {
        self.sfx.preload_sound_list(&["Ui", "Game"])
    }

    /// Advances one render tick — required for tests using the mock backend.
    pub fn tick(&mut self) {
        self.backend.tick();
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        // Flush any pending dirty config on drop without panicking on error.
        if let Some(store) = self.config_store.as_mut() {
            let _ = store.flush();
        }
    }
}

/// Converts linear gain `0..1` to the `0..100` UI slider scale (for legacy compatibility APIs).
fn gain_to_slider(gain: f32) -> u8 {
    (gain.clamp(0.0, 1.0) * 100.0).round() as u8
}
