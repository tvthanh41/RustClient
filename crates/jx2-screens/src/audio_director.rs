//! Live BGM and SFX coordinator over a single [`SharedAudioEngine`].

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use jx2_audio::{SoundListTable, TitleMusicConfig};
use jx2_ui::audio::{SfxName, SfxSink};
use jx2_vfs::VirtualFileSystem;
use jx2_world::render_bridge::MissileAudioEvent;

use crate::options::SharedAudioEngine;

/// `[Ui] 2 = \Sound\sound_i002.wav` (standard button click SFX; see
/// `docs/evidence/world-viewport-input-and-audio-wiring.md` §2.1).
const UI_CLICK_SFX_INDEX: u32 = 2;

/// Coordinates title BGM, per-map BGM, UI/game SFX tables, missile SFX, and
/// frame updates against a shared [`SharedAudioEngine`].
pub struct WorldAudioDirector {
    audio: SharedAudioEngine,
    sound_list: Arc<SoundListTable>,
    title_music: TitleMusicConfig,
    active_map_id: Option<u32>,
    in_title_mode: bool,
}

impl WorldAudioDirector {
    /// Load `\settings\sound_list.txt` and `\ui\杂烩.ini` from `vfs` when
    /// available, falling back to empty tables if `vfs` or either file is absent.
    pub fn new(audio: SharedAudioEngine, vfs: Option<&Arc<VirtualFileSystem>>) -> Self {
        let sound_list = vfs
            .and_then(|fs| SoundListTable::load_from_vfs(fs).ok())
            .unwrap_or_default();
        let title_music = vfs
            .and_then(|fs| TitleMusicConfig::load_from_vfs(fs).ok())
            .unwrap_or_default();

        Self {
            audio,
            sound_list: Arc::new(sound_list),
            title_music,
            active_map_id: None,
            in_title_mode: false,
        }
    }

    /// Enter title/login/role-select BGM mode and reset the active world map.
    pub fn enter_title_screen(&mut self) {
        self.active_map_id = None;
        if self.in_title_mode && self.audio.borrow().is_music_playing() {
            return;
        }
        self.in_title_mode = true;
        if let Some(track) = self.title_music.tracks().first() {
            let _ = self.audio.borrow_mut().play_music_raw(track, true);
        }
    }

    /// Switch BGM to the track configured for `map_id` in `\settings\music_list.ini`.
    pub fn on_map_changed(&mut self, map_id: u32) {
        self.in_title_mode = false;
        self.active_map_id = Some(map_id);
        let _ = self.audio.borrow_mut().play_music_for_map(map_id);
    }

    /// Play a `[Ui]` SFX entry by index from `\settings\sound_list.txt`.
    pub fn play_ui_sfx(&self, index: u32) {
        if let Some(raw) = self.sound_list.ui_raw(index) {
            let _ = self.audio.borrow_mut().play_sfx_raw(raw);
        }
    }

    /// Play a `[Game]` SFX entry by index from `\settings\sound_list.txt`.
    pub fn play_game_sfx(&self, index: u32) {
        if let Some(raw) = self.sound_list.game_raw(index) {
            let _ = self.audio.borrow_mut().play_sfx_raw(raw);
        }
    }

    /// Play one-shot missile audio events, skipping entries with empty `sound_raw`.
    pub fn play_missile_events(&self, events: &[MissileAudioEvent]) {
        if events.is_empty() {
            return;
        }
        let mut audio = self.audio.borrow_mut();
        for event in events {
            if event.sound_raw.is_empty() {
                continue;
            }
            let _ = audio.play_sfx_raw(&event.sound_raw);
        }
    }

    /// Update the 2D listener position (when in-world) and advance the audio engine.
    pub fn tick(&self, dt: Duration, listener_mps: Option<(f32, f32)>) {
        let mut audio = self.audio.borrow_mut();
        if let Some((x, y)) = listener_mps {
            audio.set_listener(x, y);
        }
        audio.update(dt);
    }

    /// Build a [`SfxSink`] for `DawnUiShell` backed by the shared engine and sound list.
    pub fn ui_sfx_sink(&self) -> Box<dyn SfxSink> {
        Box::new(DirectorUiSfxSink {
            audio: Rc::clone(&self.audio),
            sound_list: Arc::clone(&self.sound_list),
        })
    }

    #[must_use]
    pub fn active_map_id(&self) -> Option<u32> {
        self.active_map_id
    }

    #[must_use]
    pub fn is_in_title_mode(&self) -> bool {
        self.in_title_mode
    }

    #[must_use]
    pub fn audio(&self) -> &SharedAudioEngine {
        &self.audio
    }
}

struct DirectorUiSfxSink {
    audio: SharedAudioEngine,
    sound_list: Arc<SoundListTable>,
}

impl SfxSink for DirectorUiSfxSink {
    fn play(&mut self, name: &SfxName) {
        match name {
            SfxName::Click => {
                if let Some(raw) = self.sound_list.ui_raw(UI_CLICK_SFX_INDEX) {
                    let _ = self.audio.borrow_mut().play_sfx_raw(raw);
                }
            }
            SfxName::Hover => {}
            SfxName::Custom(path) => {
                if !path.is_empty() {
                    let _ = self.audio.borrow_mut().play_sfx(path);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::RefCell;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use jx2_audio::AudioEngine;
    use jx2_combat::MissilePhase;
    use jx2_vfs::{hash_bytes, FindFileMode};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "jx2_audio_director_{tag}_{}_{}",
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_test_wav_bytes() -> Vec<u8> {
        let sample_rate: u32 = 44_100;
        let num_samples: u32 = 4_410;
        let data_size = num_samples * 2;
        let riff_size = 36 + data_size;
        let mut wav = Vec::with_capacity((44 + data_size) as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());
        wav.resize((44 + data_size) as usize, 0);
        wav
    }

    fn write_test_pak(path: &Path, mut entries: Vec<(u32, Vec<u8>)>) {
        entries.sort_by_key(|(hash, _)| *hash);
        let data_offset = 32u32;
        let mut data_buf = Vec::new();
        let mut index_entries = Vec::with_capacity(entries.len());
        for (hash, payload) in entries {
            let offset = data_offset + data_buf.len() as u32;
            let len = payload.len() as u32;
            data_buf.extend_from_slice(&payload);
            index_entries.push((hash, offset, len));
        }
        let index_offset = data_offset + data_buf.len() as u32;
        let mut pak = Vec::with_capacity(index_offset as usize + index_entries.len() * 16);
        pak.extend_from_slice(b"PACK");
        pak.extend_from_slice(&(index_entries.len() as u32).to_le_bytes());
        pak.extend_from_slice(&index_offset.to_le_bytes());
        pak.extend_from_slice(&data_offset.to_le_bytes());
        pak.extend_from_slice(&0u32.to_le_bytes());
        pak.resize(32, 0);
        pak.extend_from_slice(&data_buf);
        for (hash, offset, len) in index_entries {
            pak.extend_from_slice(&hash.to_le_bytes());
            pak.extend_from_slice(&offset.to_le_bytes());
            pak.extend_from_slice(&len.to_le_bytes());
            pak.extend_from_slice(&len.to_le_bytes());
        }
        fs::write(path, pak).expect("write test pak");
    }

    fn setup_fixture(tag: &str) -> (TempDir, Arc<VirtualFileSystem>, SharedAudioEngine) {
        let tmp = TempDir::new(tag);
        let wav = make_test_wav_bytes();
        let pak_path = tmp.path().join("audio_test.pak");
        write_test_pak(
            &pak_path,
            vec![
                (
                    hash_bytes(b"\\settings\\sound_list.txt"),
                    b"[Ui]\n2=\\Sound\\sound_i002.wav\n\n[Game]\n9=\\Sound\\sound_i016.wav\n"
                        .to_vec(),
                ),
                (
                    hash_bytes(b"\\settings\\music_list.ini"),
                    b"[LIST]\nMusic_001=music\\map100.wav\n\n[MAP]\nMap_100=1\n".to_vec(),
                ),
                (
                    hash_bytes(b"\\ui\\\xd4\xd3\xbb\xe2.ini"),
                    b"[JustLaunched]\nTitleMusicCount=1\nTitleMusic_0=\\music\\title.wav\n"
                        .to_vec(),
                ),
                (hash_bytes(b"\\Sound\\sound_i002.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\sound_i016.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\missile_fly.wav"), wav.clone()),
                (hash_bytes(b"\\music\\map100.wav"), wav.clone()),
                (hash_bytes(b"\\music\\title.wav"), wav),
            ],
        );

        let mut vfs = VirtualFileSystem::new(tmp.path(), FindFileMode::PakFirst);
        vfs.load_package(&pak_path).expect("load test pak");
        let vfs = Arc::new(vfs);
        let engine = AudioEngine::mock(Arc::clone(&vfs)).expect("mock audio engine");
        (tmp, vfs, Rc::new(RefCell::new(engine)))
    }

    #[test]
    fn new_without_vfs_falls_back_to_empty_tables() {
        let tmp = TempDir::new("empty");
        let vfs = Arc::new(VirtualFileSystem::new(tmp.path(), FindFileMode::DiskFirst));
        let audio = Rc::new(RefCell::new(
            AudioEngine::mock(vfs).expect("mock audio engine"),
        ));

        let mut director = WorldAudioDirector::new(Rc::clone(&audio), None);
        director.enter_title_screen();
        assert!(director.is_in_title_mode());
        assert_eq!(director.active_map_id(), None);
        assert!(!audio.borrow().is_music_playing());

        director.play_ui_sfx(2);
        director.play_game_sfx(9);
        director.tick(Duration::from_millis(16), Some((120.0, 240.0)));
        assert_eq!(audio.borrow().listener().x, 120.0);
        assert_eq!(audio.borrow().listener().y, 240.0);
    }

    #[test]
    fn map_bgm_and_title_transition_update_state() {
        let (_tmp, vfs, audio) = setup_fixture("map_bgm");
        let mut director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        director.enter_title_screen();
        assert!(director.is_in_title_mode());
        assert_eq!(director.active_map_id(), None);
        assert!(audio.borrow().is_music_playing());
        assert_eq!(
            audio.borrow().current_music_hash(),
            Some(hash_bytes(b"\\music\\title.wav"))
        );

        director.on_map_changed(100);
        assert!(!director.is_in_title_mode());
        assert_eq!(director.active_map_id(), Some(100));
        assert!(audio.borrow().is_music_playing());
        assert_eq!(
            audio.borrow().current_music_hash(),
            Some(hash_bytes(b"\\music\\map100.wav"))
        );

        director.enter_title_screen();
        assert!(director.is_in_title_mode());
        assert_eq!(director.active_map_id(), None);
        assert_eq!(
            audio.borrow().current_music_hash(),
            Some(hash_bytes(b"\\music\\title.wav"))
        );
    }

    #[test]
    fn ui_sfx_sink_maps_click_to_ui_slot_2_and_missile_events_play() {
        let (_tmp, vfs, audio) = setup_fixture("sfx_routing");
        let director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        let mut sink = director.ui_sfx_sink();
        sink.play(&SfxName::Hover);
        assert!(!audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"));

        sink.play(&SfxName::Click);
        assert!(audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"));

        director.play_game_sfx(9);
        assert!(audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i016.wav"));

        director.play_missile_events(&[
            MissileAudioEvent {
                def_id: 1,
                phase: MissilePhase::Fly,
                sound_index: 0,
                sound_raw: Vec::new(),
                world_mps: (0, 0),
            },
            MissileAudioEvent {
                def_id: 2,
                phase: MissilePhase::Fly,
                sound_index: 0,
                sound_raw: b"\\Sound\\missile_fly.wav".to_vec(),
                world_mps: (0, 0),
            },
        ]);
        assert!(audio
            .borrow_mut()
            .is_sfx_playing("\\Sound\\missile_fly.wav"));

        director.tick(Duration::from_millis(16), Some((512.0, 1024.0)));
        assert_eq!(audio.borrow().listener().x, 512.0);
        assert_eq!(audio.borrow().listener().y, 1024.0);
    }
}
