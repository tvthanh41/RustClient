//! Live BGM and SFX coordinator over a single [`SharedAudioEngine`].

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use jx2_audio::{
    NpcActionSoundTable, PlayOutcome, SoundListTable, TitleMusicConfig, WeatherAudioTable,
};
use jx2_combat::resolve_combat_sound_path;
use jx2_ui::audio::{SfxName, SfxSink};
use jx2_vfs::VirtualFileSystem;
use jx2_world::render_bridge::{
    GameAudioEvent, MissileAudioEvent, NpcActionAudioEvent, SkillAudioEvent,
};

use crate::options::SharedAudioEngine;

/// `[Ui] 0 = \Sound\sound_i001.wav` (primary UI click/action; legacy `UiSoundPlay(0)`).
const UI_CLICK_SFX_INDEX: u32 = 0;
/// `[Ui] 2 = \Sound\sound_i002.wav` (button hover; legacy `KWndButton` `0x71a0f4`, `NoOverSound`-gated).
const UI_HOVER_SFX_INDEX: u32 = 2;

struct ActiveLoopVoice {
    path: Vec<u8>,
    voice: u32,
}

/// Coordinates title BGM, per-map BGM, UI/game SFX tables, combat/NPC SFX, and
/// frame updates against a shared [`SharedAudioEngine`].
pub struct WorldAudioDirector {
    audio: SharedAudioEngine,
    sound_list: Arc<SoundListTable>,
    title_music: TitleMusicConfig,
    npc_sounds: NpcActionSoundTable,
    weather_audio: WeatherAudioTable,
    active_persist_loops: HashMap<(u32, u16), ActiveLoopVoice>,
    active_npc_loops: HashMap<u32, ActiveLoopVoice>,
    active_map_id: Option<u32>,
    active_weather_id: Option<u8>,
    flare_elapsed_ms: u32,
    flare_sound_cursor: usize,
    title_rng_state: u64,
    in_title_mode: bool,
}

impl WorldAudioDirector {
    /// Load `\settings\sound_list.txt`, `\ui\杂烩.ini`, and `\settings\music\人物动作声音表.txt`
    /// from `vfs` when available, falling back to empty tables if `vfs` or any file is absent.
    pub fn new(audio: SharedAudioEngine, vfs: Option<&Arc<VirtualFileSystem>>) -> Self {
        let sound_list = vfs
            .and_then(|fs| SoundListTable::load_from_vfs(fs).ok())
            .unwrap_or_default();
        let title_music = vfs
            .and_then(|fs| TitleMusicConfig::load_from_vfs(fs).ok())
            .unwrap_or_default();
        let npc_sounds = vfs
            .and_then(|fs| NpcActionSoundTable::load_from_vfs(fs).ok())
            .unwrap_or_default();
        let weather_audio = vfs
            .and_then(|fs| WeatherAudioTable::load_from_vfs(fs).ok())
            .unwrap_or_default();

        Self {
            audio,
            sound_list: Arc::new(sound_list),
            title_music,
            npc_sounds,
            weather_audio,
            active_persist_loops: HashMap::new(),
            active_npc_loops: HashMap::new(),
            active_map_id: None,
            active_weather_id: None,
            flare_elapsed_ms: 0,
            flare_sound_cursor: 0,
            title_rng_state: 0x9E37_79B9_7F4A_7C15,
            in_title_mode: false,
        }
    }

    /// Plays `TitleMusic_*` entry `index % tracks.len()` in a loop (`0x6586d3..0x65875c`).
    pub fn play_title_track(&mut self, index: usize) -> bool {
        let tracks = self.title_music.tracks();
        if tracks.is_empty() {
            return false;
        }
        let track = &tracks[index % tracks.len()];
        self.audio.borrow_mut().play_music_raw(track, true).is_ok()
    }

    /// Enter title/login/role-select BGM mode and reset the active world map and weather ambient.
    pub fn enter_title_screen(&mut self) {
        self.active_map_id = None;
        self.active_weather_id = None;
        self.flare_elapsed_ms = 0;
        self.flare_sound_cursor = 0;
        self.audio.borrow_mut().stop_ambient();
        if self.in_title_mode && self.audio.borrow().is_music_playing() {
            return;
        }
        self.in_title_mode = true;
        let count = self.title_music.tracks().len();
        if count > 0 {
            let mut x = self.title_rng_state;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.title_rng_state = x;
            let _ = self.play_title_track((x as usize) % count);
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

    /// Update ambient weather loop on `Bus::Ambient` from `\settings\weather\weather.ini`.
    pub fn on_weather_changed(&mut self, weather_id: u8) {
        if self.active_weather_id == Some(weather_id) {
            return;
        }
        self.flare_elapsed_ms = 0;
        self.flare_sound_cursor = 0;
        self.active_weather_id = Some(weather_id);
        if weather_id == 0xff {
            self.audio.borrow_mut().stop_ambient();
            return;
        }
        if let Some(entry) = self.weather_audio.get(weather_id) {
            if !entry.rain_sound.is_empty() {
                let _ = self.audio.borrow_mut().play_ambient_raw(&entry.rain_sound);
                return;
            }
        }
        self.audio.borrow_mut().stop_ambient();
    }

    /// Play projected `[Game]` audio events (ground drops `0..=8`, level-up `9`, learn-skill `10`).
    pub fn play_game_audio_events(&self, events: &[GameAudioEvent]) {
        for event in events {
            match event {
                GameAudioEvent::GroundDrop { sound_index, .. } => {
                    self.play_game_sfx(*sound_index);
                }
                GameAudioEvent::LevelUp { .. } => self.play_game_sfx(9),
                GameAudioEvent::LearnSkill { .. } => self.play_game_sfx(10),
            }
        }
    }

    /// Play spatial one-shot missile audio events, resolving relative `missle_res.txt` cells
    /// under `\sound\技能音效\` (see `docs/evidence/combat-skill-and-npc-action-sfx.md` §1).
    pub fn play_missile_events(&self, events: &[MissileAudioEvent]) {
        if events.is_empty() {
            return;
        }
        let mut audio = self.audio.borrow_mut();
        for event in events {
            let Some((path, _)) = resolve_combat_sound_path(&event.sound_raw, false, 0) else {
                continue;
            };
            if let Err(err) =
                audio.play_sfx_at_raw(&path, event.world_mps.0 as f32, event.world_mps.1 as f32)
            {
                tracing::debug!(
                    def_id = event.def_id,
                    phase = ?event.phase,
                    error = %err,
                    "failed to play missile SFX"
                );
            }
        }
    }

    /// Play spatial skill one-shot/looping audio events and manage reference-counted
    /// `PersistSound` loops (see `docs/evidence/combat-skill-and-npc-action-sfx.md` §2).
    pub fn play_skill_audio_events(&mut self, events: &[SkillAudioEvent]) {
        if events.is_empty() {
            return;
        }
        let mut audio = self.audio.borrow_mut();
        for event in events {
            let key = (event.owner_dw_id, event.skill_id);
            if event.stop {
                if let Some(prev) = self.active_persist_loops.remove(&key) {
                    audio.stop_sfx_voice(prev.voice);
                }
                continue;
            }

            let Some((path, has_plus)) =
                resolve_combat_sound_path(&event.raw_cell, event.crit, event.variant_seed)
            else {
                continue;
            };
            let looping = event.looping || has_plus;
            if looping {
                if let Some(prev) = self.active_persist_loops.get(&key) {
                    if prev.path == path
                        && audio.update_voice_position(
                            prev.voice,
                            event.world_mps.0 as f32,
                            event.world_mps.1 as f32,
                        )
                    {
                        continue;
                    }
                }
                if let Some(prev) = self.active_persist_loops.remove(&key) {
                    audio.stop_sfx_voice(prev.voice);
                }
            }
            match audio.play_sfx_at_raw_with(
                &path,
                event.world_mps.0 as f32,
                event.world_mps.1 as f32,
                looping,
            ) {
                Ok(PlayOutcome::Played { voice }) => {
                    if looping {
                        self.active_persist_loops
                            .insert(key, ActiveLoopVoice { path, voice });
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::debug!(
                        owner_dw_id = event.owner_dw_id,
                        skill_id = event.skill_id,
                        error = %err,
                        "failed to play skill SFX"
                    );
                }
            }
        }
    }

    /// Play spatial character, monster, and NPC action SFX from `\settings\music\人物动作声音表.txt`
    /// and track active footstep loops (see `docs/evidence/combat-skill-and-npc-action-sfx.md` §3).
    pub fn play_npc_action_audio_events(&mut self, events: &[NpcActionAudioEvent]) {
        if events.is_empty() {
            return;
        }
        let mut audio = self.audio.borrow_mut();
        for event in events {
            if event.stop_loop {
                if let Some(prev) = self.active_npc_loops.remove(&event.entity_dw_id) {
                    audio.stop_sfx_voice(prev.voice);
                }
                continue;
            }

            let Some(path) = self
                .npc_sounds
                .action_sound_raw(event.sound_table_row, event.action_index)
            else {
                if event.looping {
                    if let Some(prev) = self.active_npc_loops.remove(&event.entity_dw_id) {
                        audio.stop_sfx_voice(prev.voice);
                    }
                }
                continue;
            };
            if event.looping {
                if let Some(prev) = self.active_npc_loops.get(&event.entity_dw_id) {
                    if prev.path == path
                        && audio.update_voice_position(
                            prev.voice,
                            event.world_mps.0 as f32,
                            event.world_mps.1 as f32,
                        )
                    {
                        continue;
                    }
                }
                if let Some(prev) = self.active_npc_loops.remove(&event.entity_dw_id) {
                    audio.stop_sfx_voice(prev.voice);
                }
            }
            match audio.play_sfx_at_raw_with(
                &path,
                event.world_mps.0 as f32,
                event.world_mps.1 as f32,
                event.looping,
            ) {
                Ok(PlayOutcome::Played { voice }) => {
                    if event.looping {
                        self.active_npc_loops
                            .insert(event.entity_dw_id, ActiveLoopVoice { path, voice });
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::debug!(
                        entity_dw_id = event.entity_dw_id,
                        row = event.sound_table_row,
                        action = event.action_index,
                        error = %err,
                        "failed to play NPC action SFX"
                    );
                }
            }
        }
    }

    /// Stop all active looping world SFX (skill `PersistSound` and NPC/player footstep loops).
    pub fn stop_world_loops(&mut self) {
        if self.active_persist_loops.is_empty() && self.active_npc_loops.is_empty() {
            return;
        }
        let mut audio = self.audio.borrow_mut();
        for (_, entry) in self.active_persist_loops.drain() {
            audio.stop_sfx_voice(entry.voice);
        }
        for (_, entry) in self.active_npc_loops.drain() {
            audio.stop_sfx_voice(entry.voice);
        }
    }

    /// Update the 2D listener position, advance the audio engine, and trigger weather thunder flares.
    pub fn tick(&mut self, dt: Duration, listener_mps: Option<(f32, f32)>) {
        let mut audio = self.audio.borrow_mut();
        if let Some((x, y)) = listener_mps {
            audio.set_listener(x, y);
        }
        audio.update(dt);
        let Some(entry) = self
            .active_weather_id
            .and_then(|id| self.weather_audio.get(id))
        else {
            return;
        };
        if entry.flare_time_ms == 0 {
            return;
        }
        let flare_count = entry.flare_sounds.iter().filter(|s| !s.is_empty()).count();
        if flare_count == 0 {
            return;
        }
        let dt_ms = dt.as_millis().min(u128::from(u32::MAX)) as u32;
        self.flare_elapsed_ms = self.flare_elapsed_ms.saturating_add(dt_ms);
        if self.flare_elapsed_ms >= entry.flare_time_ms {
            self.flare_elapsed_ms %= entry.flare_time_ms;
            let pick = self.flare_sound_cursor % flare_count;
            self.flare_sound_cursor = self.flare_sound_cursor.wrapping_add(1);
            if let Some(sound) = entry
                .flare_sounds
                .iter()
                .filter(|s| !s.is_empty())
                .nth(pick)
            {
                let _ = audio.play_sfx_raw(sound);
            }
        }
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
    pub fn active_weather_id(&self) -> Option<u8> {
        self.active_weather_id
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
            SfxName::Hover => {
                if let Some(raw) = self.sound_list.ui_raw(UI_HOVER_SFX_INDEX) {
                    let _ = self.audio.borrow_mut().play_sfx_raw(raw);
                }
            }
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

    use jx2_audio::{AudioEngine, NPC_ACTION_SOUND_TABLE_HASH};
    use jx2_combat::MissilePhase;
    use jx2_vfs::{hash_bytes, FindFileMode};

    /// Relative `missle_res.txt` cell `普通\棍b.wav` (GBK).
    const MISSILE_REL_GBK: &[u8] = b"\xc6\xd5\xcd\xa8\\\xb9\xf7b.wav";
    /// Resolved VFS path `\sound\技能音效\普通\棍b.wav` (GBK).
    const MISSILE_FULL_GBK: &[u8] =
        b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\\xc6\xd5\xcd\xa8\\\xb9\xf7b.wav";
    const SKILL_BURST_M_GBK: &[u8] = b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\burst_m.wav";
    const SKILL_BURST_F_GBK: &[u8] = b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\burst_f.wav";
    const SKILL_PERSIST_GBK: &[u8] = b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\persist_a.wav";
    const NPC_WALK_GBK: &[u8] = b"\\Sound\\\xbd\xc5\xb2\xbd\\walk.wav";
    const NPC_RUN_GBK: &[u8] = b"\\Sound\\\xbd\xc5\xb2\xbd\\run.wav";
    const MONSTER_ATK_GBK: &[u8] = b"\\Sound\\monster\\atk1.wav";

    fn make_short_wav_bytes() -> Vec<u8> {
        let sample_rate: u32 = 48_000;
        let num_samples: u32 = 8;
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

    fn make_npc_action_table_bytes() -> Vec<u8> {
        let mut tsv = Vec::new();
        tsv.extend_from_slice(
            b"Name\tStand\tStand1\tFightStand\tWalk\tRun\tAtk1\tAtk2\tAtk3\tMagic\tHurt\tDeath\tSit\tJump\tRideWalk\tRideRun\r\n",
        );
        // Row 0: player body type 0 with Walk (action 3) and Run (action 4).
        tsv.extend_from_slice(
            b"Body0\t\t\t\t\xbd\xc5\xb2\xbd\\walk.wav\t\xbd\xc5\xb2\xbd\\run.wav\r\n",
        );
        tsv.extend_from_slice(b"Body1\r\n");
        tsv.extend_from_slice(b"Body2\r\n");
        tsv.extend_from_slice(b"Body3\r\n");
        // Row 4: monster with Atk1 (action 5).
        tsv.extend_from_slice(b"Wolf\t\t\t\t\t\tmonster\\atk1.wav\r\n");
        tsv
    }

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
        let short_wav = make_short_wav_bytes();
        let pak_path = tmp.path().join("audio_test.pak");
        write_test_pak(
            &pak_path,
            vec![
                (
                    hash_bytes(b"\\settings\\sound_list.txt"),
                    b"[Ui]\n0=\\Sound\\sound_i001.wav\n2=\\Sound\\sound_i002.wav\n\n[Game]\n9=\\Sound\\sound_i016.wav\n"
                        .to_vec(),
                ),
                (
                    hash_bytes(b"\\settings\\music_list.ini"),
                    b"[LIST]\nMusic_001=music\\map100.wav\n\n[MAP]\nMap_100=1\n".to_vec(),
                ),
                (
                    hash_bytes(b"\\ui\\\xd4\xd3\xbb\xe2.ini"),
                    b"[JustLaunched]\nTitleMusicCount=2\nTitleMusic_0=\\music\\title.wav\nTitleMusic_1=\\music\\title2.wav\n"
                        .to_vec(),
                ),
                (NPC_ACTION_SOUND_TABLE_HASH, make_npc_action_table_bytes()),
                (hash_bytes(b"\\Sound\\sound_i001.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\sound_i002.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\sound_i016.wav"), wav.clone()),
                (hash_bytes(MISSILE_FULL_GBK), short_wav.clone()),
                (hash_bytes(SKILL_BURST_M_GBK), short_wav.clone()),
                (hash_bytes(SKILL_BURST_F_GBK), short_wav.clone()),
                (hash_bytes(SKILL_PERSIST_GBK), short_wav.clone()),
                (hash_bytes(NPC_WALK_GBK), short_wav.clone()),
                (hash_bytes(NPC_RUN_GBK), short_wav.clone()),
                (hash_bytes(MONSTER_ATK_GBK), short_wav),
                (hash_bytes(b"\\music\\map100.wav"), wav.clone()),
                (hash_bytes(b"\\music\\title.wav"), wav.clone()),
                (hash_bytes(b"\\music\\title2.wav"), wav),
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
        let title_hashes = [
            hash_bytes(b"\\music\\title.wav"),
            hash_bytes(b"\\music\\title2.wav"),
        ];

        director.enter_title_screen();
        assert!(director.is_in_title_mode());
        assert_eq!(director.active_map_id(), None);
        assert!(audio.borrow().is_music_playing());
        assert!(audio
            .borrow()
            .current_music_hash()
            .is_some_and(|h| title_hashes.contains(&h)));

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
        assert!(audio
            .borrow()
            .current_music_hash()
            .is_some_and(|h| title_hashes.contains(&h)));
    }

    #[test]
    fn title_music_selects_all_configured_tracks() {
        let (_tmp, vfs, audio) = setup_fixture("title_tracks");
        let mut director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        assert!(director.play_title_track(0));
        assert_eq!(
            audio.borrow().current_music_hash(),
            Some(hash_bytes(b"\\music\\title.wav"))
        );

        assert!(director.play_title_track(1));
        assert_eq!(
            audio.borrow().current_music_hash(),
            Some(hash_bytes(b"\\music\\title2.wav"))
        );
    }

    #[test]
    fn ui_sfx_sink_maps_hover_to_ui_slot_2_and_click_to_ui_slot_0() {
        let (_tmp, vfs, audio) = setup_fixture("sfx_routing");
        let mut director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        let mut sink = director.ui_sfx_sink();
        sink.play(&SfxName::Hover);
        assert!(audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"));

        sink.play(&SfxName::Click);
        assert!(audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i001.wav"));

        director.play_game_sfx(9);
        assert!(audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i016.wav"));

        // Out-of-range missile is spatially culled and does not allocate a voice.
        let before = audio.borrow().sfx().active_voices();
        director.play_missile_events(&[MissileAudioEvent {
            def_id: 3,
            phase: MissilePhase::Fly,
            sound_index: 0,
            sound_raw: MISSILE_REL_GBK.to_vec(),
            world_mps: (50_000, 50_000),
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), before);

        // In-range relative missle_res.txt path resolves under \sound\技能音效\.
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
                sound_raw: MISSILE_REL_GBK.to_vec(),
                world_mps: (16, 16),
            },
        ]);
        assert_eq!(audio.borrow().sfx().active_voices(), before + 1);

        director.tick(Duration::from_millis(16), Some((512.0, 1024.0)));
        assert_eq!(audio.borrow().listener().x, 512.0);
        assert_eq!(audio.borrow().listener().y, 1024.0);
    }

    #[test]
    fn skill_audio_events_support_oneshot_plus_loop_and_refcounted_persist_stop() {
        let (_tmp, vfs, audio) = setup_fixture("skill_sfx");
        let mut director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        // Comma-split one-shot selects male/female variant and finishes cleanly.
        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 10,
            skill_id: 5,
            raw_cell: b"burst_m.wav,burst_f.wav".to_vec(),
            world_mps: (0, 0),
            crit: true,
            variant_seed: 0,
            looping: false,
            stop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 1);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 0);

        // Out-of-range persist start is culled and does not record a phantom loop owner.
        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 99,
            skill_id: 7,
            raw_cell: b"persist_a.wav".to_vec(),
            world_mps: (50_000, 50_000),
            crit: false,
            variant_seed: 0,
            looping: true,
            stop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 0);

        // Two players share the same PersistSound path; stopping the first keeps the loop alive.
        director.play_skill_audio_events(&[
            SkillAudioEvent {
                owner_dw_id: 101,
                skill_id: 7,
                raw_cell: b"persist_a.wav".to_vec(),
                world_mps: (0, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: false,
            },
            SkillAudioEvent {
                owner_dw_id: 102,
                skill_id: 7,
                raw_cell: b"persist_a.wav".to_vec(),
                world_mps: (32, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: false,
            },
        ]);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 2);

        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 101,
            skill_id: 7,
            raw_cell: Vec::new(),
            world_mps: (0, 0),
            crit: false,
            variant_seed: 0,
            looping: true,
            stop: true,
        }]);
        assert_eq!(
            audio.borrow().sfx().active_voices(),
            1,
            "stopping owner 101 must release only its voice while owner 102 stays active"
        );

        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 102,
            skill_id: 7,
            raw_cell: Vec::new(),
            world_mps: (0, 0),
            crit: false,
            variant_seed: 0,
            looping: true,
            stop: true,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 0);

        // Trailing '+' enables looping even when event.looping == false; stop_world_loops clears it.
        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 103,
            skill_id: 8,
            raw_cell: b"persist_a.wav+".to_vec(),
            world_mps: (0, 0),
            crit: false,
            variant_seed: 0,
            looping: false,
            stop: false,
        }]);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 1);
        director.play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 103,
            skill_id: 8,
            raw_cell: b"persist_a.wav+".to_vec(),
            world_mps: (1000, 0),
            crit: false,
            variant_seed: 0,
            looping: false,
            stop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 1);
        let pan = audio.borrow_mut().backend_mut().active_sfx_voices()[0].pan;
        assert!(
            (pan - 0.5).abs() < 1e-3,
            "expected updated skill loop pan near 0.5, got {pan}"
        );
        director.stop_world_loops();
        assert_eq!(audio.borrow().sfx().active_voices(), 0);
    }

    #[test]
    fn npc_action_audio_events_manage_footstep_loops_and_monster_oneshots() {
        let (_tmp, vfs, audio) = setup_fixture("npc_action_sfx");
        let mut director = WorldAudioDirector::new(Rc::clone(&audio), Some(&vfs));

        // Player body row 0 Walk (action 3) loops until switched or stopped.
        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 1,
            sound_table_row: 0,
            action_index: 3,
            world_mps: (0, 0),
            looping: true,
            stop_loop: false,
        }]);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 1);

        // Repeat Walk event updates pan in place instead of recreating the voice.
        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 1,
            sound_table_row: 0,
            action_index: 3,
            world_mps: (1000, 0),
            looping: true,
            stop_loop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 1);
        let pan = audio.borrow_mut().backend_mut().active_sfx_voices()[0].pan;
        assert!(
            (pan - 0.5).abs() < 1e-3,
            "expected updated NPC loop pan near 0.5, got {pan}"
        );

        // Switching to Run (action 4) replaces the Walk loop without leaking voices.
        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 1,
            sound_table_row: 0,
            action_index: 4,
            world_mps: (0, 0),
            looping: true,
            stop_loop: false,
        }]);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 1);

        // Explicit stop_loop stops the active footstep loop.
        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 1,
            sound_table_row: 0,
            action_index: 0,
            world_mps: (0, 0),
            looping: false,
            stop_loop: true,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 0);

        // Monster row 4 Atk1 (action 5) is spatially culled when far and plays one-shot when near.
        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 50,
            sound_table_row: 4,
            action_index: 5,
            world_mps: (50_000, 50_000),
            looping: false,
            stop_loop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 0);

        director.play_npc_action_audio_events(&[NpcActionAudioEvent {
            entity_dw_id: 50,
            sound_table_row: 4,
            action_index: 5,
            world_mps: (64, 0),
            looping: false,
            stop_loop: false,
        }]);
        assert_eq!(audio.borrow().sfx().active_voices(), 1);
        for _ in 0..32 {
            director.tick(Duration::from_millis(16), Some((0.0, 0.0)));
        }
        assert_eq!(audio.borrow().sfx().active_voices(), 0);
    }

    #[test]
    fn weather_ambient_and_game_audio_events_drive_director() {
        let tmp = TempDir::new("weather_and_game_sfx");
        let wav = make_test_wav_bytes();
        let short_wav = make_short_wav_bytes();
        let pak_path = tmp.path().join("weather_audio.pak");
        write_test_pak(
            &pak_path,
            vec![
                (
                    hash_bytes(b"\\settings\\weather\\weather.ini"),
                    b"[Weather001]\nRainSound=\\Sound\\weather\\rain.wav\nFlareSound1=\\Sound\\weather\\thunder1.wav\nFlareTime=2500\n"
                        .to_vec(),
                ),
                (
                    hash_bytes(b"\\settings\\sound_list.txt"),
                    b"[Game]\n0=\\Sound\\drop0.wav\n9=\\Sound\\levelup.wav\n10=\\Sound\\learnskill.wav\n"
                        .to_vec(),
                ),
                (NPC_ACTION_SOUND_TABLE_HASH, make_npc_action_table_bytes()),
                (hash_bytes(b"\\Sound\\weather\\rain.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\weather\\thunder1.wav"), short_wav),
                (hash_bytes(b"\\Sound\\drop0.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\levelup.wav"), wav.clone()),
                (hash_bytes(b"\\Sound\\learnskill.wav"), wav),
            ],
        );
        let mut vfs2 = VirtualFileSystem::new(tmp.path(), FindFileMode::PakFirst);
        vfs2.load_package(&pak_path).expect("load weather test pak");
        let vfs2 = Arc::new(vfs2);
        let audio2 = Rc::new(RefCell::new(
            AudioEngine::mock(Arc::clone(&vfs2)).expect("mock audio"),
        ));
        let mut director = WorldAudioDirector::new(Rc::clone(&audio2), Some(&vfs2));

        director.on_weather_changed(1);
        director.tick(Duration::from_millis(32), None);
        assert!(audio2.borrow().is_ambient_playing());
        assert_eq!(director.active_weather_id(), Some(1));
        director.tick(Duration::from_millis(2500), None);
        assert!(audio2
            .borrow_mut()
            .is_sfx_playing("\\Sound\\weather\\thunder1.wav"));

        director.on_weather_changed(0xff);
        director.tick(Duration::from_millis(32), None);
        assert!(!audio2.borrow().is_ambient_playing());
        for _ in 0..32 {
            director.tick(Duration::from_millis(100), None);
        }
        assert_eq!(audio2.borrow().sfx().active_voices(), 0);

        director.on_weather_changed(1);
        director.tick(Duration::from_millis(32), None);
        assert!(audio2.borrow().is_ambient_playing());
        director.enter_title_screen();
        director.tick(Duration::from_millis(32), None);
        assert!(!audio2.borrow().is_ambient_playing());
        assert_eq!(director.active_weather_id, None);
        director.on_weather_changed(1);
        director.tick(Duration::from_millis(32), None);
        assert!(audio2.borrow().is_ambient_playing());

        director.play_game_audio_events(&[
            GameAudioEvent::GroundDrop {
                obj_id: 1,
                sound_index: 0,
            },
            GameAudioEvent::LevelUp { new_level: 2 },
            GameAudioEvent::LearnSkill { skill_id: 10 },
        ]);
        assert_eq!(audio2.borrow().sfx().active_voices(), 3);
    }
}
