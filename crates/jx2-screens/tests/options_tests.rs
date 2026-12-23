use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_audio::{AudioEngine, Bus};
use jx2_screens::host::{startup_shell, world_item_layouts, ScreenHost, STARTUP_HASH};
use jx2_screens::options::{
    LiveSettingsSink, SettingsSink, LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH,
    OPTIONS_SCREEN_HASH,
};
use jx2_ui::layout::{parse_layout, RawValue};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, ShellResult};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const VIEWPORT: (u32, u32) = (800, 600);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_screens_options_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct FailingSink {
    mode: WindowMode,
    volume: u8,
    err: &'static str,
}

impl SettingsSink for FailingSink {
    fn window_mode(&self) -> WindowMode {
        self.mode
    }

    fn resolution(&self) -> (u32, u32) {
        (1024, 768)
    }

    fn master_volume(&self) -> u8 {
        self.volume
    }

    fn apply_and_save(
        &mut self,
        _mode: WindowMode,
        _resolution: (u32, u32),
        _master_volume: u8,
    ) -> Result<(), String> {
        Err(self.err.to_string())
    }
}

fn mock_vfs(root: &Path) -> Arc<VirtualFileSystem> {
    Arc::new(VirtualFileSystem::new(root, FindFileMode::DiskFirst))
}

fn world_fixture_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
}

fn widget_text(host: &ScreenHost, screen_hash: u32, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
    let id = screen.tree.find(name).expect("widget exists");
    let widget = screen.tree.widget(id).expect("widget data exists");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        other => panic!("unexpected $Text value for {name}: {other:?}"),
    }
}

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    name: &str,
    next_ts: &mut impl FnMut() -> u32,
    metrics: &FixedMetrics,
) -> ShellResult {
    let (cx, cy) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == screen_hash)
            .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
        let id = screen.tree.find(name).expect("widget exists");
        let rect = screen.tree.widget(id).expect("widget data exists").absolute;
        (
            (rect.x + rect.width / 2) as f32,
            (rect.y + rect.height / 2) as f32,
        )
    };
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (cx, cy),
        },
        next_ts(),
        metrics,
    );
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (cx, cy),
        },
        next_ts(),
        metrics,
    )
}

fn esc_down() -> InputEvent {
    InputEvent::KeyDown {
        code: KeyCode::Escape,
        is_repeat: false,
    }
}

#[test]
fn options_apply_once_and_cancel_discards_draft() {
    let tmp = TempDir::new("startup");
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write config.ini");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 60);
    audio.save_config().expect("save audio.ini");

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let sink = LiveSettingsSink::new(
        config,
        config_path.clone(),
        Rc::new(RefCell::new(audio)),
        move |mode, res| {
            recorded_cb.borrow_mut().push((mode, res));
        },
    );

    let mut host = ScreenHost::new(VIEWPORT, startup_shell(VIEWPORT));
    host.set_settings_sink(Box::new(sink));

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    assert_eq!(screen_hashes(&host), vec![STARTUP_HASH]);
    let res = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(res.closed, Some(STARTUP_HASH));
    assert!(screen_hashes(&host).is_empty());

    let res = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(res.opened, Some(SYSTEM_MENU_HASH));
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);

    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        screen_hashes(&host),
        vec![SYSTEM_MENU_HASH, OPTIONS_SCREEN_HASH]
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ModeLabel"),
        "MODE: WINDOWED"
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "VolLabel"),
        "VOLUME: 60"
    );

    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "BorderlessBtn",
        &mut next_ts,
        &metrics,
    );
    for _ in 0..3 {
        let _ = click_widget(
            &mut host,
            OPTIONS_SCREEN_HASH,
            "VolDownBtn",
            &mut next_ts,
            &metrics,
        );
    }
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ModeLabel"),
        "MODE: BORDERLESS"
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "VolLabel"),
        "VOLUME: 30"
    );
    assert!(recorded.borrow().is_empty());

    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ApplyBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Borderless, (800, 600))]
    );
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    assert_eq!(
        AppConfig::from_file(&config_path)
            .expect("reload config.ini")
            .mode,
        WindowMode::Borderless
    );
    let reloaded_audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("reload mock audio")
        .with_config_root(tmp.path())
        .expect("reload audio config root");
    assert_eq!(reloaded_audio.volume(Bus::Master), 30);

    // Cancel discards draft without calling apply_window or writing to disk.
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ModeLabel"),
        "MODE: BORDERLESS"
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "VolLabel"),
        "VOLUME: 30"
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "WindowedBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "VolDownBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "CancelBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Borderless, (800, 600))]
    );
    assert_eq!(
        AppConfig::from_file(&config_path)
            .expect("reload config.ini")
            .mode,
        WindowMode::Borderless
    );

    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ModeLabel"),
        "MODE: BORDERLESS"
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "VolLabel"),
        "VOLUME: 30"
    );

    // Escape closes only OPTIONS_SCREEN_HASH and discards draft.
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "WindowedBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Borderless, (800, 600))]
    );

    // Failing sink keeps OPTIONS_SCREEN_HASH open and displays StatusText error.
    host.set_settings_sink(Box::new(FailingSink {
        mode: WindowMode::Borderless,
        volume: 30,
        err: "SAVE FAILED: io",
    }));
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ApplyBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        screen_hashes(&host),
        vec![SYSTEM_MENU_HASH, OPTIONS_SCREEN_HASH]
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "StatusText"),
        "SAVE FAILED: io"
    );

    // Escape out of options, then click ExitBtn on SYSTEM_MENU_HASH.
    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    assert!(!host.exit_requested());
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "ExitBtn",
        &mut next_ts,
        &metrics,
    );
    assert!(host.exit_requested());
}

#[test]
fn world_mode_system_menu_opens_options_and_exits() {
    let tmp = TempDir::new("world");
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write config.ini");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 80);
    audio.save_config().expect("save audio.ini");

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let sink = LiveSettingsSink::new(
        config,
        config_path.clone(),
        Rc::new(RefCell::new(audio)),
        move |mode, res| {
            recorded_cb.borrow_mut().push((mode, res));
        },
    );

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let world_vfs = world_fixture_vfs();
    let sim =
        WorldSimulation::new(Arc::clone(&world_vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &world_vfs, None)
        .expect("attach_world_items should succeed");
    host.set_settings_sink(Box::new(sink));

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    let res = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(res.opened, Some(SYSTEM_MENU_HASH));
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);

    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        screen_hashes(&host),
        vec![SYSTEM_MENU_HASH, OPTIONS_SCREEN_HASH]
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "BorderlessBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "VolUpBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ApplyBtn",
        &mut next_ts,
        &metrics,
    );

    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Borderless, (800, 600))]
    );
    assert_eq!(
        AppConfig::from_file(&config_path)
            .expect("reload config.ini")
            .mode,
        WindowMode::Borderless
    );
    let reloaded_audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("reload mock audio")
        .with_config_root(tmp.path())
        .expect("reload audio config root");
    assert_eq!(reloaded_audio.volume(Bus::Master), 90);

    assert!(!host.exit_requested());
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "ExitBtn",
        &mut next_ts,
        &metrics,
    );
    assert!(host.exit_requested());
}

#[test]
fn res_next_button_cycles_draft_resolution() {
    let tmp = TempDir::new("res_next");
    let config_path = tmp.path().join("config.ini");
    fs::write(
        &config_path,
        "[Client]\nFullScreen=0\nWidth=1024\nHeight=768\n",
    )
    .expect("write config.ini");

    let vfs = mock_vfs(tmp.path());
    let audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let sink = LiveSettingsSink::new(
        config,
        config_path.clone(),
        Rc::new(RefCell::new(audio)),
        move |mode, res| {
            recorded_cb.borrow_mut().push((mode, res));
        },
    );

    let mut host = ScreenHost::new(VIEWPORT, startup_shell(VIEWPORT));
    host.set_settings_sink(Box::new(sink));

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ResLabel"),
        "RES: 1024x768"
    );

    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ResNextBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "ResLabel"),
        "RES: 1280x960"
    );

    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ApplyBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Windowed, (1280, 960))]
    );
    let reloaded = AppConfig::from_file(&config_path).expect("reload config.ini");
    assert_eq!((reloaded.width, reloaded.height), (1280, 960));
}

#[test]
fn legacy_btn_default_mode_resets_draft() {
    let tmp = TempDir::new("legacy_default");
    let config_path = tmp.path().join("config.ini");
    fs::write(
        &config_path,
        "[Client]\nFullScreen=0\nWidth=800\nHeight=600\n",
    )
    .expect("write config.ini");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 60);
    audio.save_config().expect("save audio.ini");

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let sink = LiveSettingsSink::new(config, config_path, Rc::new(RefCell::new(audio)), |_, _| {});

    let sys_menu_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=100\n\
Top=100\n\
Width=200\n\
Height=200\n\
\n\
[Options]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=100\n\
Height=28\n\
$Label=Options\n\
";
    let legacy_opt_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=100\n\
Top=80\n\
Width=320\n\
Height=240\n\
\n\
[ModeLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=200\n\
Height=20\n\
\n\
[VolLabel]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=10\n\
Top=35\n\
Width=200\n\
Height=20\n\
\n\
[BtnFullScreenMode]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=10\n\
Top=60\n\
Width=100\n\
Height=24\n\
\n\
[BtnSoundDown]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=120\n\
Top=60\n\
Width=40\n\
Height=24\n\
\n\
[BtnResolution]\n\
._WndType=WndPureTextBtn\n\
._Parent=Main\n\
Left=10\n\
Top=95\n\
Width=180\n\
Height=24\n\
\n\
[BtnDefaultMode]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=10\n\
Top=130\n\
Width=120\n\
Height=28\n\
$Label=Default\n\
";

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![
            parse_layout(sys_menu_ini, LEGACY_SYSTEM_MENU_HASH),
            parse_layout(legacy_opt_ini, LEGACY_OPTIONS_HASH),
        ]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_settings_sink(Box::new(sink));

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    let res = host.handle_input(&esc_down(), next_ts(), &metrics);
    assert_eq!(res.opened, Some(LEGACY_SYSTEM_MENU_HASH));
    let res = click_widget(
        &mut host,
        LEGACY_SYSTEM_MENU_HASH,
        "Options",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_OPTIONS_HASH));

    let _ = click_widget(
        &mut host,
        LEGACY_OPTIONS_HASH,
        "BtnFullScreenMode",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        LEGACY_OPTIONS_HASH,
        "BtnSoundDown",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, LEGACY_OPTIONS_HASH, "ModeLabel"),
        "MODE: BORDERLESS"
    );
    assert_eq!(
        widget_text(&host, LEGACY_OPTIONS_HASH, "VolLabel"),
        "VOLUME: 60"
    );

    let _ = click_widget(
        &mut host,
        LEGACY_OPTIONS_HASH,
        "BtnDefaultMode",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, LEGACY_OPTIONS_HASH, "ModeLabel"),
        "MODE: WINDOWED"
    );
    assert_eq!(
        widget_text(&host, LEGACY_OPTIONS_HASH, "VolLabel"),
        "VOLUME: 100"
    );
    assert!(
        widget_text(&host, LEGACY_OPTIONS_HASH, "BtnResolution").contains("1024x768"),
        "BtnResolution must contain 1024x768 after reset"
    );
}

#[test]
fn legacy_sound_buttons_and_ambient_fallback_adjust_independent_buses() {
    let tmp = TempDir::new("legacy_sfx_ambient");
    let config_path = tmp.path().join("config.ini");
    fs::write(
        &config_path,
        "[Client]\nFullScreen=0\nWidth=800\nHeight=600\n",
    )
    .expect("write config.ini");

    let vfs = mock_vfs(tmp.path());
    let mut engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    engine.set_volume(Bus::Master, 80);
    engine.set_volume(Bus::Music, 70);
    engine.set_volume(Bus::Sfx, 55);
    engine.set_volume(Bus::Ambient, 60);
    engine.save_config().expect("save audio.ini");
    let audio = Rc::new(RefCell::new(engine));

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let sink = LiveSettingsSink::new(
        config.clone(),
        config_path.clone(),
        Rc::clone(&audio),
        |_, _| {},
    );

    let sys_menu_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=100\n\
Top=100\n\
Width=200\n\
Height=200\n\
\n\
[Options]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=100\n\
Height=28\n\
$Label=Options\n\
";
    let legacy_opt_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=100\n\
Top=80\n\
Width=320\n\
Height=240\n\
\n\
[BtnSoundDown]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=20\n\
Top=60\n\
Width=40\n\
Height=24\n\
\n\
[BtnSoundUp]\n\
._WndType=WndButton\n\
._Parent=Main\n\
Left=70\n\
Top=60\n\
Width=40\n\
Height=24\n\
\n\
[BtnOk]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=20\n\
Top=120\n\
Width=80\n\
Height=28\n\
$Label=OK\n\
";

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![
            parse_layout(sys_menu_ini, LEGACY_SYSTEM_MENU_HASH),
            parse_layout(legacy_opt_ini, LEGACY_OPTIONS_HASH),
        ]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut legacy_host = ScreenHost::new(VIEWPORT, shell);
    legacy_host.set_settings_sink(Box::new(sink));

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    let _ = legacy_host.handle_input(&esc_down(), next_ts(), &metrics);
    let _ = click_widget(
        &mut legacy_host,
        LEGACY_SYSTEM_MENU_HASH,
        "Options",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut legacy_host,
        LEGACY_OPTIONS_HASH,
        "BtnSoundDown",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut legacy_host,
        LEGACY_OPTIONS_HASH,
        "BtnSoundDown",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut legacy_host,
        LEGACY_OPTIONS_HASH,
        "BtnSoundUp",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut legacy_host,
        LEGACY_OPTIONS_HASH,
        "BtnOk",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(audio.borrow().volume(Bus::Sfx), 45);
    assert_eq!(audio.borrow().volume(Bus::Master), 80);
    assert_eq!(audio.borrow().volume(Bus::Music), 70);
    assert_eq!(audio.borrow().volume(Bus::Ambient), 60);

    let fallback_sink = LiveSettingsSink::new(config, config_path, Rc::clone(&audio), |_, _| {});
    let mut host = ScreenHost::new(VIEWPORT, startup_shell(VIEWPORT));
    host.set_settings_sink(Box::new(fallback_sink));
    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    let _ = host.handle_input(&esc_down(), next_ts(), &metrics);
    let _ = click_widget(
        &mut host,
        SYSTEM_MENU_HASH,
        "OptionsBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "AmbientDownBtn",
        &mut next_ts,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "AmbientDownBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(
        widget_text(&host, OPTIONS_SCREEN_HASH, "AmbientLabel"),
        "AMBIENT: 40"
    );
    let _ = click_widget(
        &mut host,
        OPTIONS_SCREEN_HASH,
        "ApplyBtn",
        &mut next_ts,
        &metrics,
    );
    assert_eq!(audio.borrow().volume(Bus::Ambient), 40);
    assert_eq!(audio.borrow().volume(Bus::Master), 80);
    assert_eq!(audio.borrow().volume(Bus::Music), 70);
    assert_eq!(audio.borrow().volume(Bus::Sfx), 45);
}

#[test]
fn options_apply_persists_toggles_to_ui_common_ini() {
    use jx2_app::user_settings::UiCommonConfig;
    use jx2_screens::options::OptionsScreen;

    let tmp = TempDir::new("ui_common_options");
    let config_path = tmp.path().join("config.ini");
    fs::write(
        &config_path,
        "[Client]\nFullScreen=0\nWidth=800\nHeight=600\n",
    )
    .unwrap();
    let ui_common_path = tmp.path().join("uiCommon.ini");
    fs::write(
        &ui_common_path,
        "[Login]\nLastGameServer=Shiina Eopi\n\n[Options]\noption_00=0\noption_01=0\noption_02=0\noption_03=0\noption_04=0\noption_05=0\noption_06=0\noption_07=1\noption_08=1\noption_09=0\noption_10=1\n",
    )
    .unwrap();

    let vfs = mock_vfs(tmp.path());
    let audio = AudioEngine::mock(Arc::clone(&vfs))
        .unwrap()
        .with_config_root(tmp.path())
        .unwrap();
    let config = AppConfig::from_file(&config_path).unwrap();
    let sink = LiveSettingsSink::new(config, config_path, Rc::new(RefCell::new(audio)), |_, _| {});

    let sys_menu_ini = b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=100\nWidth=200\nHeight=200\n\n[Options]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=28\n$Label=Options\n";
    let legacy_opt_ini = b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=80\nWidth=320\nHeight=240\n\n[BtnHideNearPlayer]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=24\n\n[BtnLightSwitch]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=40\nWidth=80\nHeight=24\n\n[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=70\nWidth=80\nHeight=24\n\n[BtnOk]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=110\nWidth=100\nHeight=28\n$Label=OK\n";
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![
            parse_layout(sys_menu_ini, LEGACY_SYSTEM_MENU_HASH),
            parse_layout(legacy_opt_ini, LEGACY_OPTIONS_HASH),
        ]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_settings_sink(Box::new(sink));
    host.set_ui_common_ini_path(ui_common_path.clone());

    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };
    assert_eq!(
        host.handle_input(&esc_down(), next_ts(), &metrics).opened,
        Some(LEGACY_SYSTEM_MENU_HASH)
    );
    assert_eq!(
        click_widget(
            &mut host,
            LEGACY_SYSTEM_MENU_HASH,
            "Options",
            &mut next_ts,
            &metrics
        )
        .opened,
        Some(LEGACY_OPTIONS_HASH)
    );
    for btn in ["BtnHideNearPlayer", "BtnLightSwitch", "BtnHelp", "BtnOk"] {
        let _ = click_widget(&mut host, LEGACY_OPTIONS_HASH, btn, &mut next_ts, &metrics);
    }

    let saved = UiCommonConfig::load(&ui_common_path).unwrap();
    assert_eq!(
        [
            saved.option(0),
            saved.option(1),
            saved.option(2),
            saved.option(3),
            saved.option(4),
            saved.option(5),
            saved.option(6)
        ],
        [1, 0, 1, 0, 0, 0, 1]
    );
    assert_eq!(
        [
            saved.option(7),
            saved.option(8),
            saved.option(9),
            saved.option(10)
        ],
        [1, 1, 0, 1]
    );
    assert_eq!(saved.get_login("LastGameServer"), Some("Shiina Eopi"));

    let mut fresh = OptionsScreen::default();
    fresh.set_ui_common_ini_path(ui_common_path);
    fresh.open_from(None);
    assert!(
        (
            fresh.hide_near_player,
            fresh.allow_exchange,
            fresh.light_switch,
            fresh.show_outfits,
            fresh.show_enhance,
            fresh.game_help,
            fresh.show_help
        ) == (true, false, true, false, false, false, true)
    );
}
