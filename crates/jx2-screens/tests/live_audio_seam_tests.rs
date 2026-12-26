use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_audio::{AudioEngine, Bus, NPC_ACTION_SOUND_TABLE_HASH};
use jx2_combat::MissilePhase;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcSecondarySync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_render::coords::RegionCoord;
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::options::{LiveSettingsSink, SettingsSink};
use jx2_ui::widgets::{MemoryClipboard, TextMetrics};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::render_bridge::{MissileAudioEvent, NpcActionAudioEvent, SkillAudioEvent};
use jx2_world::{
    ActiveCastState, NpcCommand, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const VIEWPORT: (u32, u32) = (800, 600);

/// Real relative `missle_res.txt` cell `普通\棍b.wav` (GBK).
const MISSILE_REL_GBK: &[u8] = b"\xc6\xd5\xcd\xa8\\\xb9\xf7b.wav";
/// Resolved VFS path `\sound\技能音效\普通\棍b.wav` (GBK).
const MISSILE_FULL_GBK: &[u8] =
    b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\\xc6\xd5\xcd\xa8\\\xb9\xf7b.wav";
const SKILL_BURST_1_GBK: &[u8] = b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\burst_1.wav";
const SKILL_PERSIST_GBK: &[u8] = b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\persist_loop.wav";
const NPC_FOOTSTEP_WALK_GBK: &[u8] = b"\\Sound\\\xbd\xc5\xb2\xbd\\walk.wav";
const MONSTER_ATK1_GBK: &[u8] = b"\\Sound\\monster\\atk1.wav";

fn make_npc_action_sound_table_tsv() -> Vec<u8> {
    let mut tsv = Vec::new();
    tsv.extend_from_slice(
        b"Name\tStand\tStand1\tFightStand\tWalk\tRun\tAtk1\tAtk2\tAtk3\tMagic\tHurt\tDeath\tSit\tJump\tRideWalk\tRideRun\r\n",
    );
    tsv.extend_from_slice(b"Body0\t\t\t\t\xbd\xc5\xb2\xbd\\walk.wav\r\n");
    tsv.extend_from_slice(b"Body1\r\n");
    tsv.extend_from_slice(b"Body2\r\n");
    tsv.extend_from_slice(b"Body3\r\n");
    tsv.extend_from_slice(b"Monster0\t\t\t\t\t\tmonster\\atk1.wav\r\n");
    tsv
}

struct FixedMetrics;

impl TextMetrics for FixedMetrics {
    fn advance(&self, text: &str, _font_size: u16) -> i32 {
        (text.chars().count() as i32) * 8
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_live_audio_seam_{tag}_{}_{}",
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

fn tiny_wav(sample_rate: u32, num_samples: u32) -> Vec<u8> {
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

fn setup_audio_fixture(tag: &str) -> (TempDir, Arc<VirtualFileSystem>, Rc<RefCell<AudioEngine>>) {
    let tmp = TempDir::new(tag);
    // 8 samples at 48 kHz finishes within a few MockBackend ticks so voice unpinning is deterministic.
    let sfx_wav = tiny_wav(48_000, 8);
    let bgm_wav = tiny_wav(44_100, 4_410);
    let pak_path = tmp.path().join("audio_seam.pak");
    write_test_pak(
        &pak_path,
        vec![
            (
                hash_bytes(b"\\settings\\sound_list.txt"),
                b"[Ui]\n0=\\Sound\\sound_i001.wav\n1=\\Sound\\sound_i014.wav\n2=\\Sound\\sound_i002.wav\n3=\\Sound\\sound_i012.wav\n\n[Game]\n11=\\Sound\\sound_i023.wav\n12=\\Sound\\sound_i024.wav\n13=\\Sound\\sound_i013.wav\n"
                    .to_vec(),
            ),
            (
                hash_bytes(b"\\settings\\music_list.ini"),
                b"[LIST]\nMusic_001=music\\map100.wav\nMusic_002=music\\map200.wav\n\n[MAP]\nMap_100=1\nMap_200=2\n"
                    .to_vec(),
            ),
            (
                hash_bytes(b"\\ui\\\xd4\xd3\xbb\xe2.ini"),
                b"[JustLaunched]\nTitleMusicCount=1\nTitleMusic_0=\\music\\title.wav\n".to_vec(),
            ),
            (NPC_ACTION_SOUND_TABLE_HASH, make_npc_action_sound_table_tsv()),
            (hash_bytes(b"\\Sound\\sound_i001.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i014.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i002.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i012.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i023.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i024.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i013.wav"), sfx_wav.clone()),
            (hash_bytes(MISSILE_FULL_GBK), sfx_wav.clone()),
            (hash_bytes(SKILL_BURST_1_GBK), sfx_wav.clone()),
            (hash_bytes(SKILL_PERSIST_GBK), sfx_wav.clone()),
            (hash_bytes(NPC_FOOTSTEP_WALK_GBK), sfx_wav.clone()),
            (hash_bytes(MONSTER_ATK1_GBK), sfx_wav),
            (hash_bytes(b"\\music\\title.wav"), bgm_wav.clone()),
            (hash_bytes(b"\\music\\map100.wav"), bgm_wav.clone()),
            (hash_bytes(b"\\music\\map200.wav"), bgm_wav),
        ],
    );

    let mut vfs = VirtualFileSystem::new(tmp.path(), FindFileMode::PakFirst);
    vfs.load_package(&pak_path).expect("load audio_seam.pak");
    let vfs = Arc::new(vfs);
    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(tmp.path())
        .expect("audio config root");
    (tmp, vfs, Rc::new(RefCell::new(engine)))
}

fn widget_center(host: &ScreenHost, screen_hash: u32, widget_name: &str) -> (f32, f32) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget '{widget_name}' not found"));
    let rect = screen.tree.widget(id).expect("widget data").absolute;
    (
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    )
}

fn click_widget(host: &mut ScreenHost, screen_hash: u32, widget_name: &str, now_ms: &mut u32) {
    let pt = widget_center(host, screen_hash, widget_name);
    let metrics = FixedMetrics;
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pt,
        },
        *now_ms,
        &metrics,
    );
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pt,
        },
        *now_ms,
        &metrics,
    );
}

#[test]
fn live_settings_sink_and_screen_host_share_single_audio_engine() {
    let (tmp, vfs, audio) = setup_audio_fixture("shared_engine");
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write config.ini");
    let config = AppConfig::from_file(&config_path).expect("load config.ini");

    let mut host = ScreenHost::with_login(VIEWPORT, Vec::new(), Some(config_path.clone()))
        .expect("login host");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    let mut sink = LiveSettingsSink::new(
        config,
        config_path,
        Rc::clone(&audio),
        |_mode: WindowMode, _res: (u32, u32)| {},
    );

    let director = host.audio_director().expect("audio director attached");
    assert!(
        Rc::ptr_eq(&audio, director.audio()),
        "ScreenHost and LiveSettingsSink must share the exact same AudioEngine Rc"
    );

    sink.apply_and_save(WindowMode::Windowed, (1024, 768), 35)
        .expect("apply_and_save");

    assert_eq!(
        director.audio().borrow().volume(Bus::Master),
        35,
        "volume updated through LiveSettingsSink must be visible on ScreenHost's AudioEngine"
    );
}

#[test]
fn login_title_bgm_map_bgm_dedup_and_return_to_login_restore() {
    let (_tmp, vfs, audio) = setup_audio_fixture("bgm_lifecycle");
    let mut host = ScreenHost::with_login(VIEWPORT, Vec::new(), None).expect("login host");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    let title_hash = hash_bytes(b"\\music\\title.wav");
    let map100_hash = hash_bytes(b"\\music\\map100.wav");
    let map200_hash = hash_bytes(b"\\music\\map200.wav");

    assert!(host.audio_director().unwrap().is_in_title_mode());
    assert!(audio.borrow().is_music_playing());
    assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));

    host.audio_director_mut().unwrap().on_map_changed(100);
    assert!(!host.audio_director().unwrap().is_in_title_mode());
    assert_eq!(host.audio_director().unwrap().active_map_id(), Some(100));
    assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));

    // Repeated map change to the same map deduplicates without restarting or crossfading.
    host.audio_director_mut().unwrap().on_map_changed(100);
    assert_eq!(audio.borrow().current_music_hash(), Some(map100_hash));
    assert!(audio.borrow().is_music_playing());

    // Switching to another map transitions to map 200.
    host.audio_director_mut().unwrap().on_map_changed(200);
    assert_eq!(host.audio_director().unwrap().active_map_id(), Some(200));
    assert_eq!(audio.borrow().current_music_hash(), Some(map200_hash));

    // Returning to login restores Title BGM and preserves DawnUiShell SfxSink across shell swap.
    host.return_to_login_from_world();
    assert!(host.audio_director().unwrap().is_in_title_mode());
    assert_eq!(host.audio_director().unwrap().active_map_id(), None);
    assert_eq!(audio.borrow().current_music_hash(), Some(title_hash));

    let mut now_ms = 100u32;
    click_widget(&mut host, LOGIN_SCREEN_HASH, "SubmitBtn", &mut now_ms);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i001.wav"),
        "SfxSink must remain attached after return_to_login_from_world replaces DawnUiShell"
    );
}

#[test]
fn ui_button_click_missile_sfx_and_screen_host_tick_unpins_voices() {
    let (_tmp, vfs, audio) = setup_audio_fixture("sfx_unpin");
    let mut host = ScreenHost::with_login(VIEWPORT, Vec::new(), None).expect("login host");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    let mut now_ms = 0u32;
    click_widget(&mut host, LOGIN_SCREEN_HASH, "SubmitBtn", &mut now_ms);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i001.wav"),
        "clicking a UI button via DawnUiShell must trigger [Ui] 0 SFX"
    );
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"),
        "hovering a UI button via DawnUiShell must trigger [Ui] 2 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 2);
    assert_eq!(audio.borrow().sfx().bank().pinned_count(), 2);

    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        0,
        "ScreenHost::tick must release finished UI SFX voices"
    );
    assert_eq!(
        audio.borrow().sfx().bank().pinned_count(),
        0,
        "ScreenHost::tick must unpin finished UI SFX clips"
    );

    host.audio_director().unwrap().play_missile_events(&[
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
            sound_index: 1,
            sound_raw: MISSILE_REL_GBK.to_vec(),
            world_mps: (0, 0),
        },
    ]);
    assert_eq!(audio.borrow().sfx().active_voices(), 1);
    assert_eq!(audio.borrow().sfx().bank().pinned_count(), 1);

    // Out-of-range missile event is spatially culled.
    host.audio_director()
        .unwrap()
        .play_missile_events(&[MissileAudioEvent {
            def_id: 3,
            phase: MissilePhase::Collision,
            sound_index: 1,
            sound_raw: MISSILE_REL_GBK.to_vec(),
            world_mps: (50_000, 50_000),
        }]);
    assert_eq!(audio.borrow().sfx().active_voices(), 1);

    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        0,
        "ScreenHost::tick must release finished missile SFX voices"
    );
    assert_eq!(
        audio.borrow().sfx().bank().pinned_count(),
        0,
        "ScreenHost::tick must unpin finished missile SFX clips"
    );
}

#[test]
fn skill_and_npc_action_audio_spatial_playback_and_loop_lifecycle() {
    let (_tmp, vfs, audio) = setup_audio_fixture("skill_npc_audio_seam");
    let mut host = ScreenHost::with_login(VIEWPORT, Vec::new(), None).expect("login host");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));
    let mut now_ms = 0u32;

    // 1. skill_res.txt LauncherBurstSound_1 one-shot plays spatially and releases after tick.
    host.audio_director_mut()
        .unwrap()
        .play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 1,
            skill_id: 42,
            raw_cell: b"burst_1.wav".to_vec(),
            world_mps: (32, 0),
            crit: false,
            variant_seed: 0,
            looping: false,
            stop: false,
        }]);
    assert_eq!(audio.borrow().sfx().active_voices(), 1);
    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 2. PersistSound start + refcounted shared stop across two players.
    host.audio_director_mut()
        .unwrap()
        .play_skill_audio_events(&[
            SkillAudioEvent {
                owner_dw_id: 1,
                skill_id: 99,
                raw_cell: b"persist_loop.wav".to_vec(),
                world_mps: (0, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: false,
            },
            SkillAudioEvent {
                owner_dw_id: 2,
                skill_id: 99,
                raw_cell: b"persist_loop.wav".to_vec(),
                world_mps: (16, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: false,
            },
        ]);
    for _ in 0..32 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 2);

    host.audio_director_mut()
        .unwrap()
        .play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 1,
            skill_id: 99,
            raw_cell: Vec::new(),
            world_mps: (0, 0),
            crit: false,
            variant_seed: 0,
            looping: true,
            stop: true,
        }]);
    assert_eq!(audio.borrow().sfx().active_voices(), 2);

    host.audio_director_mut()
        .unwrap()
        .play_skill_audio_events(&[SkillAudioEvent {
            owner_dw_id: 2,
            skill_id: 99,
            raw_cell: Vec::new(),
            world_mps: (0, 0),
            crit: false,
            variant_seed: 0,
            looping: true,
            stop: true,
        }]);
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 3. 人物动作声音表.txt player footstep loop + monster attack one-shot (spatial culling).
    host.audio_director_mut()
        .unwrap()
        .play_npc_action_audio_events(&[
            NpcActionAudioEvent {
                entity_dw_id: 1,
                sound_table_row: 0,
                action_index: 3,
                world_mps: (0, 0),
                looping: true,
                stop_loop: false,
            },
            NpcActionAudioEvent {
                entity_dw_id: 50,
                sound_table_row: 4,
                action_index: 5,
                world_mps: (50_000, 50_000),
                looping: false,
                stop_loop: false,
            },
            NpcActionAudioEvent {
                entity_dw_id: 51,
                sound_table_row: 4,
                action_index: 5,
                world_mps: (64, 0),
                looping: false,
                stop_loop: false,
            },
        ]);
    assert_eq!(audio.borrow().sfx().active_voices(), 2);

    // After ticking, monster one-shot finishes while player footstep loop stays alive.
    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 1);

    // 4. return_to_login_from_world stops active world loops cleanly.
    host.return_to_login_from_world();
    assert_eq!(audio.borrow().sfx().active_voices(), 0);
}

#[test]
fn quickbar_shortcuts_play_game_sfx_13_when_triggered() {
    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if !client_path.is_dir() {
        return;
    }

    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut world_vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        let archive = PakArchive::open(pak_path).expect("open client pak");
        world_vfs.add_package(archive);
    }
    let world_vfs = Arc::new(world_vfs);

    let (_tmp, audio_vfs, audio) = setup_audio_fixture("quickbar_sfx");
    let sim = WorldSimulation::new(Arc::clone(&world_vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &world_vfs, None)
        .expect("attach_world_items");
    host.set_audio_engine(Rc::clone(&audio), Some(&audio_vfs));

    let metrics = FixedMetrics;
    let mut now_ms = 100u32;

    // 1. Plain `1` -> ShortcutUseItem(0) -> CombatInputOutcome::QuickBarTriggered(0) -> [Game] 13.
    let res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit1),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        &metrics,
    );
    assert!(res.consumed);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i013.wav"),
        "ShortcutUseItem returning QuickBarTriggered must trigger [Game] 13 SFX"
    );

    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 2. `Shift + 1` -> ShortcutUseItemByPage(0, 2) -> QuickBarTriggered(0) -> [Game] 13.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        &metrics,
    );
    now_ms += 16;
    let res_page = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Digit1),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        &metrics,
    );
    assert!(res_page.consumed);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i013.wav"),
        "ShortcutUseItemByPage returning QuickBarTriggered must trigger [Game] 13 SFX"
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Released,
        false,
        None,
        now_ms + 8,
        &metrics,
    );

    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 3. Non-quickbar combat shortcut (`Q` -> DirectShortcutSkill with no local player -> None)
    //    must not trigger [Game] 13.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyQ),
        ElementState::Pressed,
        false,
        None,
        now_ms + 16,
        &metrics,
    );
    assert!(
        !audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i013.wav"),
        "non-QuickBarTriggered combat action must not trigger [Game] 13 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 0);
}

fn write_disk_file(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(&path, bytes).expect("write disk file");
}

fn feed_world_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let frame = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.sim.feed_network_frame(&frame),
        "S2C packet must be accepted by WorldSimulation"
    );
}

fn world_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 0,
        figure: 0,
        level: 30,
        camp: 1,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: mps.0,
        map_y: mps.1,
        state_flags: 0,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "LocalHero".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn world_npc_sync_packet(id: u32, template_name: &[u8], mps: (u32, u32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0,
            mps_y: mps.1,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: jx2_world::hash_npc_template_name(template_name),
        kind: 0,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 1,
        command_params: [0; 5],
        aux_flags_57_5d: [0; 7],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: String::from_utf8_lossy(template_name).into_owned(),
    }))
}

#[test]
fn screen_host_tick_dispatches_spatial_combat_npc_sfx_and_stops_loops_on_map_change() {
    const LOCAL_PLAYER_ID: u32 = 0x1001;
    const NEAR_MONSTER_ID: u32 = 0x2002;
    const FAR_MONSTER_ID: u32 = 0x2003;
    // Far from origin (> 5000 MPS) so stale (0, 0) listener would cull first-tick SFX.
    const SPAWN_MPS: (i32, i32) = (40_000, 40_000);
    const MAP2_MPS: (i32, i32) = (80_000, 80_000);

    let tmp = TempDir::new("world_tick_audio_seam");
    let root = tmp.path();

    // Synthetic offline world tables (missle_res.txt, skill_res.txt, npcs.txt, npcres).
    write_disk_file(
        root,
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
            "WildWolf\t0\t0\t0\t100\t6\t0\t0\t0\t0\tWolfRes\t\n",
        )
        .as_bytes(),
    );
    write_disk_file(
        root,
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    write_disk_file(
        root,
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    // GBK header `Npc显示类型`: row 0 = DummyRes, row 1 = WolfRes (sound_table_row = 4 + 1 = 5).
    write_disk_file(
        root,
        "settings/npcres/普通npc资源.txt",
        b"Npc\xcf\xd4\xca\xbe\xc0\xe0\xd0\xcd\tMesh\tMtl\tAni\nDummyRes\t001.mesh\t001.mtl\t001.ani\nWolfRes\t002.mesh\t002.mtl\t002.ani\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        write_disk_file(root, npcres_file, b"ID\n");
    }
    write_disk_file(
        root,
        "settings/skill/skills.txt",
        concat!(
            "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
            "26\t1\t10\t10\t300\t2\t0\t0\t0\t0\n",
            "101\t1\t10\t10\t300\t1\t11\t0\t1\t0\n",
            "105\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
        )
        .as_bytes(),
    );
    write_disk_file(
        root,
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tLauncherBurstSound_1\tLauncherBurstSoundWaittime_1\tLauncherBurstSound_2\tLauncherBurstSoundWaittime_2\tTargetSound\tPersistSound\n",
            "26\tBurstSkill\tburst_1.wav\t0\t\t0\t\t\n",
            "101\tMissileSkill\t\t0\t\t0\t\t\n",
            "105\tPersistAura\t\t0\t\t0\t\tpersist_loop.wav\n",
        )
        .as_bytes(),
    );
    write_disk_file(
        root,
        "settings/skill/missles.txt",
        concat!(
            "ID\tType\tMoveKind\tLifeTime\tSpeed\tHeight\tAutoExplode\n",
            "11\t0\t1\t1\t0\t32\t1\n",
        )
        .as_bytes(),
    );
    let mut missle_res = Vec::new();
    missle_res.extend_from_slice(
        b"ID\tFlySFX\tFlySound\tCollisionSFX\tCollisionSound\tVanishSFX\tVanishSound\n",
    );
    missle_res.extend_from_slice(b"11\tbolt_fly.3e\t");
    missle_res.extend_from_slice(MISSILE_REL_GBK);
    missle_res.extend_from_slice(b"\tbolt_hit.3e\t");
    missle_res.extend_from_slice(MISSILE_REL_GBK);
    missle_res.extend_from_slice(b"\t\t\n");
    write_disk_file(root, "settings/skill/missle_res.txt", &missle_res);

    // 人物动作声音表.txt: row 0 Walk (action 3 -> cell 4), row 5 WolfRes Attack (action 12 -> cell 13).
    let mut npc_sound_tsv = Vec::new();
    npc_sound_tsv
        .extend_from_slice(b"Name\tA0\tA1\tA2\tWalk\tRun\tA5\tA6\tA7\tA8\tA9\tA10\tA11\tAtk1\r\n");
    npc_sound_tsv.extend_from_slice(b"Body0\t\t\t\t\xbd\xc5\xb2\xbd\\walk.wav\r\n");
    npc_sound_tsv.extend_from_slice(b"Body1\r\n");
    npc_sound_tsv.extend_from_slice(b"Body2\r\n");
    npc_sound_tsv.extend_from_slice(b"Body3\r\n");
    npc_sound_tsv.extend_from_slice(b"DummyRes\r\n");
    npc_sound_tsv.extend_from_slice(b"WolfRes\t\t\t\t\t\t\t\t\t\t\t\t\tmonster\\atk1.wav\r\n");

    let sfx_wav = tiny_wav(48_000, 8);
    let bgm_wav = tiny_wav(44_100, 4_410);
    let pak_path = root.join("world_audio_seam.pak");
    write_test_pak(
        &pak_path,
        vec![
            (
                hash_bytes(b"\\settings\\music_list.ini"),
                b"[LIST]\nMusic_001=music\\map100.wav\nMusic_002=music\\map200.wav\n\n[MAP]\nMap_100=1\nMap_200=2\n"
                    .to_vec(),
            ),
            (NPC_ACTION_SOUND_TABLE_HASH, npc_sound_tsv),
            (hash_bytes(MISSILE_FULL_GBK), sfx_wav.clone()),
            (hash_bytes(SKILL_BURST_1_GBK), sfx_wav.clone()),
            (hash_bytes(SKILL_PERSIST_GBK), sfx_wav.clone()),
            (hash_bytes(NPC_FOOTSTEP_WALK_GBK), sfx_wav.clone()),
            (hash_bytes(MONSTER_ATK1_GBK), sfx_wav),
            (hash_bytes(b"\\music\\map100.wav"), bgm_wav.clone()),
            (hash_bytes(b"\\music\\map200.wav"), bgm_wav),
        ],
    );

    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    vfs.load_package(&pak_path)
        .expect("load world_audio_seam.pak");
    let vfs = Arc::new(vfs);

    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(root)
        .expect("audio config root");
    let audio = Rc::new(RefCell::new(engine));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    // Spawn map 100 and local player at (40_000, 40_000) plus near & far monsters.
    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(SPAWN_MPS.0 / 512, SPAWN_MPS.1 / 1024).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &world_player_sync_packet(LOCAL_PLAYER_ID, SPAWN_MPS),
    );
    feed_world_s2c(
        &mut host,
        &world_npc_sync_packet(
            NEAR_MONSTER_ID,
            b"WildWolf",
            ((SPAWN_MPS.0 + 64) as u32, SPAWN_MPS.1 as u32),
        ),
    );
    feed_world_s2c(
        &mut host,
        &world_npc_sync_packet(
            FAR_MONSTER_ID,
            b"WildWolf",
            ((SPAWN_MPS.0 + 6_000) as u32, SPAWN_MPS.1 as u32),
        ),
    );

    // 1. First world tick: listener must sync to (40_000, 40_000) before spatial SFX dispatch
    //    so local player footstep loop plays instead of being culled against stale (0, 0).
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        world.get_mut(local_key).unwrap().doing = NpcDoing::Walk;
    }
    let mut now_ms = 100u32;
    host.tick(now_ms);
    let listener = audio.borrow().listener();
    assert_eq!(
        (listener.x, listener.y),
        (SPAWN_MPS.0 as f32, SPAWN_MPS.1 as f32)
    );
    assert_eq!(
        audio.borrow().current_music_hash(),
        Some(hash_bytes(b"\\music\\map100.wav"))
    );
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        1,
        "first-tick local player footstep loop at (40_000, 40_000) must not be culled"
    );

    // Standing stops the footstep loop via ScreenHost::tick -> play_npc_action_audio_events.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    }
    now_ms += 16;
    host.tick(now_ms);
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 2. Relative missle_res.txt (`普通\棍b.wav`) through ScreenHost::tick -> play_missile_events.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        let entity = world.get_mut(local_key).unwrap();
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: SPAWN_MPS.0,
            target_y: SPAWN_MPS.1,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 101,
            skill_level: 1,
            target: WireAttackTarget::GroundMps {
                x: SPAWN_MPS.0,
                y: SPAWN_MPS.1,
            },
            release_frame: 1,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    now_ms += 60;
    host.tick(now_ms);
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        1,
        "relative missle_res.txt SFX must play through ScreenHost::tick at (40_000, 40_000)"
    );
    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 3. Relative skill_res.txt (`LauncherBurstSound_1`) through ScreenHost::tick -> play_skill_audio_events.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        let entity = world.get_mut(local_key).unwrap();
        entity.doing = NpcDoing::Stand;
        entity.active_cast = None;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: SPAWN_MPS.0 + 64,
            target_y: SPAWN_MPS.1,
            frames: Some(5),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::EntityId(NEAR_MONSTER_ID),
            release_frame: 2,
            total_frames: 5,
            released: false,
            cast_seq: 2,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    now_ms += 60;
    host.tick(now_ms);
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        1,
        "skill_res.txt LauncherBurstSound_1 must play through ScreenHost::tick"
    );
    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 4. Monster 人物动作声音表.txt spatial culling (far monster culled, near monster plays).
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let far_key = world.get_by_dw_id(FAR_MONSTER_ID).expect("far monster");
        world.get_mut(far_key).unwrap().doing = NpcDoing::Attack;
    }
    now_ms += 16;
    host.tick(now_ms);
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        0,
        "out-of-range monster attack must be spatially culled"
    );

    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let near_key = world.get_by_dw_id(NEAR_MONSTER_ID).expect("near monster");
        world.get_mut(near_key).unwrap().doing = NpcDoing::Attack;
    }
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\monster\\atk1.wav"),
        "in-range monster attack must play through ScreenHost::tick -> play_npc_action_audio_events"
    );
    for _ in 0..64 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    // 5. PersistSound loop on local player + S2C 0x22 map change triggers stop_world_loops()
    //    and moves listener to new map coords so immediate post-teleport SFX is not culled.
    feed_world_s2c(
        &mut host,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: LOCAL_PLAYER_ID,
            cmd_state: 0x0b,
            param1: 105 | (1 << 16),
            param2: 1,
            param3: 0,
            flag: 1,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    for _ in 0..16 {
        now_ms += 16;
        host.tick(now_ms);
    }
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        1,
        "PersistSound loop on local player must stay alive across ticks"
    );

    // S2C 0x22 keeps local player persist state in WorldState, so only ScreenHost::tick_with
    // calling audio.stop_world_loops() stops the active PersistSound voice here.
    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: RegionCoord::new(MAP2_MPS.0 / 512, MAP2_MPS.1 / 1024).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &world_player_sync_packet(LOCAL_PLAYER_ID, MAP2_MPS),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert_eq!(
        audio.borrow().current_music_hash(),
        Some(hash_bytes(b"\\music\\map200.wav"))
    );
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        0,
        "S2C 0x22 map change in ScreenHost::tick must stop active world loops"
    );
    let new_listener = audio.borrow().listener();
    assert_eq!(
        (new_listener.x, new_listener.y),
        (MAP2_MPS.0 as f32, MAP2_MPS.1 as f32)
    );

    // Post-teleport spatial SFX at (80_000, 80_000) plays on the very tick it starts.
    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        world.get_mut(local_key).unwrap().doing = NpcDoing::Walk;
    }
    now_ms += 16;
    host.tick(now_ms);
    assert_eq!(
        audio.borrow().sfx().active_voices(),
        1,
        "post-map-change local footstep loop at (80_000, 80_000) must play"
    );
}

#[test]
fn screen_host_tick_dispatches_weather_ambient_flare_and_game_audio_events() {
    const LOCAL_PLAYER_ID: u32 = 0x1001;
    const SPAWN_MPS: (i32, i32) = (40_000, 40_000);

    let tmp = TempDir::new("world_tick_weather_game_audio");
    let root = tmp.path();

    write_disk_file(
        root,
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
        )
        .as_bytes(),
    );
    write_disk_file(
        root,
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    write_disk_file(
        root,
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        write_disk_file(root, npcres_file, b"ID\n");
    }
    write_disk_file(
        root,
        "settings/skill/skills.txt",
        b"ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
    );
    write_disk_file(
        root,
        "settings/skill/skill_res.txt",
        b"ID\tName\tLauncherBurstSound_1\tLauncherBurstSoundWaittime_1\tLauncherBurstSound_2\tLauncherBurstSoundWaittime_2\tTargetSound\tPersistSound\n",
    );
    write_disk_file(
        root,
        "settings/skill/missles.txt",
        b"ID\tType\tMoveKind\tLifeTime\tSpeed\tHeight\tAutoExplode\n",
    );
    write_disk_file(
        root,
        "settings/skill/missle_res.txt",
        b"ID\tFlySFX\tFlySound\tCollisionSFX\tCollisionSound\tVanishSFX\tVanishSound\n",
    );

    let bgm_wav = tiny_wav(44_100, 4_410);
    let pak_path = root.join("weather_game_audio.pak");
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
            (NPC_ACTION_SOUND_TABLE_HASH, make_npc_action_sound_table_tsv()),
            (hash_bytes(b"\\Sound\\weather\\rain.wav"), bgm_wav.clone()),
            (hash_bytes(b"\\Sound\\weather\\thunder1.wav"), bgm_wav.clone()),
            (hash_bytes(b"\\Sound\\levelup.wav"), bgm_wav),
        ],
    );

    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    vfs.load_package(&pak_path)
        .expect("load weather_game_audio.pak");
    let vfs = Arc::new(vfs);

    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(root)
        .expect("audio config root");
    let audio = Rc::new(RefCell::new(engine));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.set_audio_engine(Rc::clone(&audio), Some(&vfs));

    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(SPAWN_MPS.0 / 512, SPAWN_MPS.1 / 1024).region_id(),
            weather: 1,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &world_player_sync_packet(LOCAL_PLAYER_ID, SPAWN_MPS),
    );

    let mut now_ms = 100u32;
    host.tick(now_ms);
    assert!(
        audio.borrow().is_ambient_playing(),
        "SyncWorld weather=1 must start ambient rain loop via ScreenHost::tick_with"
    );

    for _ in 0..10 {
        now_ms += 250;
        host.tick(now_ms);
    }
    assert!(
        audio
            .borrow_mut()
            .is_sfx_playing("\\Sound\\weather\\thunder1.wav"),
        "10 ticks of 250 ms must trigger FlareSound1 at FlareTime=2500"
    );

    {
        let world = &mut host.world_session_mut().unwrap().sim.world;
        let local_key = world.local_player.expect("local player");
        world.get_mut(local_key).unwrap().level += 1;
    }
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\levelup.wav"),
        "local player level up must play [Game] 9 via ScreenHost::tick_with"
    );
}
