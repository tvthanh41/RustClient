use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_audio::{AudioEngine, Bus};
use jx2_combat::MissilePhase;
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::options::{LiveSettingsSink, SettingsSink};
use jx2_ui::widgets::{MemoryClipboard, TextMetrics};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::render_bridge::MissileAudioEvent;
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const VIEWPORT: (u32, u32) = (800, 600);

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
                b"[Ui]\n1=\\Sound\\sound_i014.wav\n2=\\Sound\\sound_i002.wav\n3=\\Sound\\sound_i012.wav\n\n[Game]\n11=\\Sound\\sound_i023.wav\n12=\\Sound\\sound_i024.wav\n13=\\Sound\\sound_i013.wav\n"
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
            (hash_bytes(b"\\Sound\\sound_i014.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i002.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i012.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i023.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i024.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\sound_i013.wav"), sfx_wav.clone()),
            (hash_bytes(b"\\Sound\\missile_fly.wav"), sfx_wav),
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
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"),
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
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i002.wav"),
        "clicking a UI button via DawnUiShell must trigger [Ui] 2 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 1);
    assert_eq!(audio.borrow().sfx().bank().pinned_count(), 1);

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
            sound_raw: b"\\Sound\\missile_fly.wav".to_vec(),
            world_mps: (0, 0),
        },
    ]);
    assert!(audio
        .borrow_mut()
        .is_sfx_playing("\\Sound\\missile_fly.wav"));
    assert_eq!(audio.borrow().sfx().active_voices(), 1);
    assert_eq!(audio.borrow().sfx().bank().pinned_count(), 1);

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
