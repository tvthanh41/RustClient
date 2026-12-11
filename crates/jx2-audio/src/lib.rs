//! # jx2-audio
//!
//! Phân hệ âm thanh của client Võ Lâm Truyền Kỳ 2 (bản Rust) — `FEAT-09`.
//!
//! Tái tạo interface gốc `ISoundShell` của `sound.dll` (`CreateSoundShell`), thay DirectSound 8
//! bằng `kira`/`cpal` đa nền tảng:
//!
//! - **Nhạc nền (BGM)**: giải mã MP3/WAV trực tiếp từ byte trong PAK, phát lặp, đổi âm lượng.
//! - **Hiệu ứng (SFX)**: kho âm thanh preload, cache LRU, giới hạn 3 voice/tên + 32 toàn cục.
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
//! ## Nguyên tắc thiết kế
//!
//! 1. **Không panic** vì lỗi âm thanh: mọi API trả [`AudioError`].
//! 2. **Không phụ thuộc thiết bị**: toàn bộ logic test được qua `kira::backend::MockBackend`.
//! 3. **Không phụ thuộc `kira`**: mọi lời gọi nằm sau [`AudioBackend`].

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

/// Tên facade theo thiết kế `Task-09-04` — cùng một kiểu với [`AudioEngine`].
pub type AudioSystem = AudioEngine;

use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;

/// Hạn mức mặc định của cache SFX (clip).
pub const DEFAULT_BANK_CAPACITY: usize = 128;

/// Facade âm thanh cho game client.
///
/// Sở hữu **một** backend duy nhất (chia sẻ cho nhạc nền và hiệu ứng), VFS, trình phát nhạc,
/// bộ phát hiệu ứng, **mixer 4 bus** và (tuỳ chọn) bộ lưu cấu hình.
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
}

impl AudioEngine {
    /// Mở thiết bị âm thanh thật (WASAPI/ALSA/CoreAudio).
    ///
    /// # Lỗi
    /// [`AudioError::DeviceUnavailable`] khi máy không có thiết bị âm thanh.
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::DefaultBackend>::new_device()?;
        Self::with_backend(vfs, Box::new(backend))
    }

    /// Backend mock: không phát ra loa, dùng cho test/CI.
    ///
    /// # Lỗi
    /// Gần như không bao giờ lỗi (chỉ khi `kira` từ chối cấu hình).
    pub fn mock(vfs: Arc<VirtualFileSystem>) -> Result<Self, AudioError> {
        let backend = KiraAudio::<kira::backend::mock::MockBackend>::new_mock(48_000)?;
        Self::with_backend(vfs, Box::new(backend))
    }

    /// Tạo engine trên một backend bất kỳ.
    ///
    /// # Lỗi
    /// Hiện không trả lỗi; giữ `Result` để API ổn định khi backend cần khởi tạo lười.
    pub fn with_backend(
        vfs: Arc<VirtualFileSystem>,
        backend: Box<dyn AudioBackend>,
    ) -> Result<Self, AudioError> {
        let bank = SoundBank::new(Arc::clone(&vfs), DEFAULT_BANK_CAPACITY);
        let mixer = Mixer::new(MixerConfig::default());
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
        })
    }

    /// Bật lưu/đọc cấu hình âm lượng tại `root\UserData\audio.ini` và áp dụng ngay.
    ///
    /// # Lỗi
    /// Không lỗi khi tệp thiếu/hỏng (dùng mặc định); chỉ log cảnh báo.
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

    /// Mixer (chỉ đọc).
    #[must_use]
    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    /// Cấu hình âm lượng hiện tại.
    #[must_use]
    pub fn mixer_config(&self) -> MixerConfig {
        *self.mixer.config()
    }

    /// Đặt âm lượng một bus (0..=100, thang UI gốc).
    pub fn set_volume(&mut self, bus: Bus, value: u8) {
        self.mixer.set(bus, value);
        self.apply_mixer_gains();
        self.mark_config_dirty();
    }

    /// Âm lượng đang đặt của một bus (0..=100).
    #[must_use]
    pub fn volume(&self, bus: Bus) -> u8 {
        self.mixer.config().volume(bus)
    }

    /// Bật/tắt tiếng một bus.
    pub fn set_muted(&mut self, bus: Bus, muted: bool) {
        self.mixer.set_muted(bus, muted);
        self.apply_mixer_gains();
        self.mark_config_dirty();
    }

    /// Bus có đang tắt tiếng không.
    #[must_use]
    pub fn is_muted(&self, bus: Bus) -> bool {
        self.mixer.config().muted(bus)
    }

    /// Ghi cấu hình ngay (gọi khi thoát game). `Ok(false)` nếu không có gì để ghi.
    ///
    /// # Lỗi
    /// Lỗi I/O khi ghi tệp.
    pub fn save_config(&mut self) -> std::io::Result<bool> {
        match &mut self.config_store {
            Some(store) if store.is_dirty() => {
                store.flush()?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// VFS đang dùng.
    #[must_use]
    pub fn vfs(&self) -> &Arc<VirtualFileSystem> {
        &self.vfs
    }

    /// Backend bên dưới (chỉnh sửa).
    pub fn backend_mut(&mut self) -> &mut dyn AudioBackend {
        self.backend.as_mut()
    }

    /// Trình phát nhạc nền (chỉ đọc).
    #[must_use]
    pub fn music(&self) -> &MusicPlayer {
        &self.music
    }

    /// Bộ phát hiệu ứng (chỉ đọc).
    #[must_use]
    pub fn sfx(&self) -> &SfxPlayer {
        &self.sfx
    }

    /// Bộ phát hiệu ứng (chỉnh sửa).
    pub fn sfx_mut(&mut self) -> &mut SfxPlayer {
        &mut self.sfx
    }

    /// Kho âm thanh (chỉ đọc).
    #[must_use]
    pub fn bank(&self) -> &SoundBank {
        self.sfx.bank()
    }

    /// Đọc + giải mã một tệp âm thanh từ VFS (không phát).
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] / [`AudioError::Decode`] / [`AudioError::Vfs`].
    pub fn load(&self, virtual_path: &str) -> Result<DecodedAudio, AudioError> {
        MusicPlayer::load_from_vfs(&self.vfs, virtual_path)
    }

    // ------------------------------------------------------------------
    // Nhạc nền
    // ------------------------------------------------------------------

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
        self.music
            .play_from_vfs(&self.vfs, self.backend.as_mut(), virtual_path, looping)
    }

    /// Chuyển nhạc nền bằng **crossfade** (mặc định 1,5 s nếu dùng [`DEFAULT_CROSSFADE`]).
    ///
    /// # Lỗi
    /// Như [`AudioEngine::play_music`].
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

    /// Dừng nhạc nền.
    pub fn stop_music(&mut self) {
        self.music.stop(self.backend.as_mut());
    }

    /// Tạm dừng nhạc nền.
    pub fn pause_music(&mut self) {
        self.music.pause(self.backend.as_mut());
    }

    /// Tiếp tục phát nhạc nền.
    pub fn resume_music(&mut self) {
        self.music.resume(self.backend.as_mut());
    }

    /// Nhạc nền có đang phát không.
    #[must_use]
    pub fn is_music_playing(&self) -> bool {
        self.music.is_playing(self.backend.as_ref())
    }

    /// Đặt âm lượng kênh nhạc nền theo gain tuyến tính `0.0..=1.0` (tương thích API cũ).
    ///
    /// Quy đổi sang thang 0..100 của UI gốc rồi đi qua [`Mixer`].
    pub fn set_music_volume(&mut self, gain: f32) {
        self.set_volume(Bus::Music, gain_to_slider(gain));
    }

    /// Đặt âm lượng tổng theo gain tuyến tính `0.0..=1.0` (tương thích API cũ).
    pub fn set_master_volume(&mut self, gain: f32) {
        self.set_volume(Bus::Master, gain_to_slider(gain));
    }

    /// Cập nhật mỗi frame: tiến ramp mixer, crossfade, áp bus gain, ghi cấu hình (debounce).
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

    /// Áp gain hiệu dụng của mixer xuống các kênh.
    fn apply_mixer_gains(&mut self) {
        let music_gain = self.mixer.effective(Bus::Music);
        self.music.set_bus_gain(self.backend.as_mut(), music_gain);
        let sfx_gain = self.mixer.effective(Bus::Sfx);
        self.sfx.set_bus_gain(self.backend.as_mut(), sfx_gain);
    }

    fn mark_config_dirty(&mut self) {
        if let Some(store) = self.config_store.as_mut() {
            let config = *self.mixer.config();
            store.mark(config);
        }
    }

    // ------------------------------------------------------------------
    // Hiệu ứng
    // ------------------------------------------------------------------

    /// Phát hiệu ứng với gain 1.0, pan giữa, không lặp.
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play`].
    pub fn play_sfx(&mut self, virtual_path: &str) -> Result<PlayOutcome, AudioError> {
        self.sfx
            .play(self.backend.as_mut(), virtual_path, SfxParams::default())
    }

    /// Phát hiệu ứng với tham số tuỳ chỉnh.
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play`].
    pub fn play_sfx_with(
        &mut self,
        virtual_path: &str,
        params: SfxParams,
    ) -> Result<PlayOutcome, AudioError> {
        self.sfx.play(self.backend.as_mut(), virtual_path, params)
    }

    /// Phát hiệu ứng bằng **byte gốc** của đường dẫn (tên CJK/GBK trong `sound_list.txt`).
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play_raw`].
    pub fn play_sfx_raw(&mut self, raw_name: &[u8]) -> Result<PlayOutcome, AudioError> {
        self.sfx
            .play_raw(self.backend.as_mut(), raw_name, SfxParams::default())
    }

    /// Dừng mọi voice của một tên bằng byte gốc.
    pub fn stop_sfx_raw(&mut self, raw_name: &[u8]) {
        self.sfx.stop_raw(self.backend.as_mut(), raw_name);
    }

    /// Dừng mọi voice của một tên hiệu ứng.
    pub fn stop_sfx(&mut self, virtual_path: &str) {
        self.sfx.stop(self.backend.as_mut(), virtual_path);
    }

    /// Đổi gain của các voice **đang phát** mang tên này.
    pub fn set_sfx_gain(&mut self, virtual_path: &str, gain: f32) {
        self.sfx.set_gain(self.backend.as_mut(), virtual_path, gain);
    }

    /// Dừng toàn bộ hiệu ứng.
    pub fn stop_all_sfx(&mut self) {
        self.sfx.stop_all(self.backend.as_mut());
    }

    /// Có voice nào của tên này đang phát không.
    pub fn is_sfx_playing(&mut self, virtual_path: &str) -> bool {
        self.sfx.is_playing(self.backend.as_mut(), virtual_path)
    }

    // ------------------------------------------------------------------
    // Không gian hoá 2D (Task-09-04)
    // ------------------------------------------------------------------

    /// Đặt vị trí người nghe (nhân vật chính / tâm camera).
    pub fn set_listener(&mut self, x: f32, y: f32) {
        self.listener = Listener::new(x, y);
    }

    /// Vị trí người nghe hiện tại.
    #[must_use]
    pub fn listener(&self) -> Listener {
        self.listener
    }

    /// Cấu hình không gian hoá.
    #[must_use]
    pub fn spatial_config(&self) -> &SpatialConfig {
        &self.spatial
    }

    /// Đặt cấu hình không gian hoá.
    pub fn set_spatial_config(&mut self, config: SpatialConfig) {
        self.spatial = config;
    }

    /// Phát hiệu ứng tại toạ độ thế giới (pan + suy giảm theo người nghe).
    ///
    /// Trả [`PlayOutcome::SkippedOutOfRange`] nếu ngoài tầm nghe — **không** cấp voice.
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play`].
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
        self.sfx.play(
            self.backend.as_mut(),
            virtual_path,
            SfxParams {
                gain: spatial.gain,
                pan: spatial.pan,
                looping: false,
            },
        )
    }

    /// Như [`AudioEngine::play_sfx_at`] nhưng dùng **byte gốc** của đường dẫn (tên GBK).
    ///
    /// # Lỗi
    /// Như [`SfxPlayer::play_raw`].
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
        self.sfx.play_raw(
            self.backend.as_mut(),
            raw_name,
            SfxParams {
                gain: spatial.gain,
                pan: spatial.pan,
                looping,
            },
        )
    }

    // ------------------------------------------------------------------
    // Bảng map → nhạc (Task-09-04)
    // ------------------------------------------------------------------

    /// Bảng `map → nhạc`, nạp lười từ `\settings\music_list.ini`.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu thiếu tệp; lỗi VFS khác nếu PAK hỏng.
    pub fn music_table(&mut self) -> Result<&MusicTable, AudioError> {
        if self.music_table.is_none() {
            self.music_table = Some(MusicTable::from_vfs(&self.vfs)?);
        }
        Ok(self
            .music_table
            .as_ref()
            .expect("music_table vừa được nạp ở trên"))
    }

    /// Phát nhạc nền tương ứng bản đồ (crossfade nếu đang có nhạc khác).
    ///
    /// Trả `None` nếu bản đồ không có trong `[MAP]` — **không** đổi nhạc đang phát.
    /// Nếu bản đồ đã phát đúng bài đó thì **không khởi động lại**.
    ///
    /// # Lỗi
    /// Như [`AudioEngine::music_table`] và [`AudioEngine::play_music`].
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

    /// Nạp trước một danh sách tên hiệu ứng.
    pub fn preload_sounds<'a>(
        &mut self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> PreloadReport {
        self.sfx.bank_mut().preload(names)
    }

    /// Nạp trước toàn bộ bảng `\settings\sound_list.txt` (`[Ui]` + `[Game]`).
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu thiếu tệp cấu hình.
    pub fn preload_sound_list(&mut self) -> Result<(usize, PreloadReport), AudioError> {
        self.sfx.preload_sound_list(&["Ui", "Game"])
    }

    /// Đẩy một bước render — chỉ cần cho test với backend mock.
    pub fn tick(&mut self) {
        self.backend.tick();
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        // Ghi nốt cấu hình còn treo (không panic nếu lỗi).
        if let Some(store) = self.config_store.as_mut() {
            let _ = store.flush();
        }
    }
}

/// Đổi gain tuyến tính `0..1` về thang 0..100 của UI gốc (dùng cho API tương thích).
fn gain_to_slider(gain: f32) -> u8 {
    (gain.clamp(0.0, 1.0) * 100.0).round() as u8
}
