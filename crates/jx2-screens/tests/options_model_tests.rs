use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::config::{AppConfig, WindowMode};
use jx2_audio::{AudioEngine, Bus};
use jx2_screens::options::{LiveSettingsSink, OptionsScreen, SettingsSink, OPTIONS_SCREEN_HASH};
use jx2_ui::layout::RawValue;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, OpenScreen};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_screens_{prefix}_{}_{}",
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

fn mock_vfs(root: &Path) -> Arc<VirtualFileSystem> {
    Arc::new(VirtualFileSystem::new(root, FindFileMode::DiskFirst))
}

fn widget_text(screen: &OpenScreen, name: &str) -> String {
    let id = screen.tree.find(name).expect("widget exists");
    let widget = screen.tree.widget(id).expect("widget data exists");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        other => panic!("unexpected $Text value for {name}: {other:?}"),
    }
}

#[test]
fn live_sink_applies_persists_and_preserves_login_section() {
    let tmp = TempDir::new("persist");
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write initial config.ini");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 60);
    audio.save_config().expect("save initial audio.ini");

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let mut sink = LiveSettingsSink::new(
        config,
        config_path.clone(),
        Rc::new(RefCell::new(audio)),
        move |mode, res| {
            recorded_cb.borrow_mut().push((mode, res));
        },
    );

    // Simulate LoginScreen writing [login] to disk after startup.
    fs::write(
        &config_path,
        "[Client]\nFullScreen=0\n\n[login]\nlast_realm_id=local\n",
    )
    .expect("append [login] section after startup");

    sink.apply_and_save(WindowMode::Borderless, (1280, 960), 30)
        .expect("apply_and_save succeeds");

    assert_eq!(
        *recorded.borrow(),
        vec![(WindowMode::Borderless, (1280, 960))]
    );
    let reloaded_cfg = AppConfig::from_file(&config_path).expect("reload config.ini");
    assert_eq!(reloaded_cfg.mode, WindowMode::Borderless);
    assert_eq!((reloaded_cfg.width, reloaded_cfg.height), (1280, 960));

    let raw = fs::read_to_string(&config_path).expect("read raw config.ini");
    assert!(
        raw.contains("last_realm_id=local"),
        "expected [login] section to survive save, got:\n{raw}"
    );

    let reloaded_audio = AudioEngine::mock(vfs)
        .expect("mock audio reload")
        .with_config_root(tmp.path())
        .expect("audio config reload");
    assert_eq!(reloaded_audio.volume(Bus::Master), 30);
}

#[test]
fn live_sink_rolls_back_on_config_write_failure() {
    let tmp = TempDir::new("cfg_fail");
    let bad_config_path = tmp.path().join("config_dir");
    fs::create_dir_all(&bad_config_path).expect("create dir as bad config path");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(vfs)
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 60);

    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let mut sink = LiveSettingsSink::new(
        AppConfig::default(),
        bad_config_path,
        Rc::new(RefCell::new(audio)),
        move |m, r| {
            recorded_cb.borrow_mut().push((m, r));
        },
    );

    let err = sink
        .apply_and_save(WindowMode::Borderless, (1280, 960), 30)
        .expect_err("directory config_path must fail save");
    assert!(err.starts_with("SAVE FAILED:"), "unexpected error: {err}");
    assert_eq!(
        *recorded.borrow(),
        vec![
            (WindowMode::Borderless, (1280, 960)),
            (WindowMode::Windowed, (800, 600)),
        ]
    );
    assert_eq!(sink.window_mode(), WindowMode::Windowed);
    assert_eq!(sink.resolution(), (800, 600));
    assert_eq!(sink.master_volume(), 60);
}

#[test]
fn live_sink_rolls_back_memory_and_disk_on_audio_write_failure() {
    let tmp = TempDir::new("audio_fail");
    let config_path = tmp.path().join("config.ini");
    fs::write(&config_path, "[Client]\nFullScreen=0\n").expect("write initial config.ini");
    // Regular file named UserData blocks creating UserData/audio.ini on save.
    fs::write(tmp.path().join("UserData"), b"blocker").expect("write UserData blocker file");

    let vfs = mock_vfs(tmp.path());
    let mut audio = AudioEngine::mock(vfs)
        .expect("mock audio")
        .with_config_root(tmp.path())
        .expect("audio config root");
    audio.set_volume(Bus::Master, 60);

    let config = AppConfig::from_file(&config_path).expect("load config.ini");
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let recorded_cb = Rc::clone(&recorded);
    let mut sink = LiveSettingsSink::new(
        config,
        config_path.clone(),
        Rc::new(RefCell::new(audio)),
        move |mode, res| {
            recorded_cb.borrow_mut().push((mode, res));
        },
    );

    let err = sink
        .apply_and_save(WindowMode::Borderless, (1280, 960), 30)
        .expect_err("UserData file blocker must fail audio save");
    assert!(err.starts_with("SAVE FAILED:"), "unexpected error: {err}");
    assert_eq!(
        *recorded.borrow(),
        vec![
            (WindowMode::Borderless, (1280, 960)),
            (WindowMode::Windowed, (800, 600)),
        ]
    );
    assert_eq!(sink.window_mode(), WindowMode::Windowed);
    assert_eq!(sink.resolution(), (800, 600));
    assert_eq!(sink.master_volume(), 60);

    let reloaded = AppConfig::from_file(&config_path).expect("reload config.ini after rollback");
    assert_eq!(reloaded.mode, WindowMode::Windowed);
    assert_eq!((reloaded.width, reloaded.height), (800, 600));
}

#[test]
fn options_screen_handles_missing_sink_and_exclusive_fullscreen() {
    let ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[ModeLabel]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=0\nWidth=200\nHeight=20\n\
[VolLabel]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=20\nWidth=200\nHeight=20\n\
[StatusText]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=40\nWidth=200\nHeight=20\n";
    let doc = parse_layout(ini, OPTIONS_SCREEN_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(OPTIONS_SCREEN_HASH));
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == OPTIONS_SCREEN_HASH)
        .expect("options screen open");

    let mut model = OptionsScreen::default();
    model.open_from(None);
    assert!(!model.apply(None));
    model.sync_widgets(screen);
    assert_eq!(widget_text(screen, "StatusText"), "SETTINGS UNAVAILABLE");

    model.set_mode(WindowMode::ExclusiveFullscreen);
    model.sync_widgets(screen);
    assert_eq!(widget_text(screen, "ModeLabel"), "MODE: FULLSCREEN");
}

#[test]
fn cycle_resolution_wraps_and_reset_defaults() {
    let ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[ModeLabel]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=0\nWidth=200\nHeight=20\n\
[VolLabel]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=20\nWidth=200\nHeight=20\n\
[StatusText]\n\
._WndType=WndText\n._Parent=Main\nLeft=0\nTop=40\nWidth=200\nHeight=20\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n";
    let doc = parse_layout(ini, OPTIONS_SCREEN_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(OPTIONS_SCREEN_HASH));
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == OPTIONS_SCREEN_HASH)
        .expect("options screen open");

    let mut model = OptionsScreen::default();
    model.sync_widgets(screen);
    assert_eq!(
        widget_text(screen, "BtnResolution"),
        "Độ phân giải 1024x768"
    );

    for expected in [
        "Độ phân giải 1280x960",
        "Độ phân giải 1920x1080",
        "Độ phân giải 800x600",
        "Độ phân giải 1024x768",
    ] {
        model.cycle_resolution();
        model.sync_widgets(screen);
        assert_eq!(widget_text(screen, "BtnResolution"), expected);
    }

    model.set_mode(WindowMode::Borderless);
    model.cycle_resolution();
    model.adjust_volume(-40);
    model.reset_defaults();
    model.sync_widgets(screen);
    assert_eq!(widget_text(screen, "ModeLabel"), "MODE: WINDOWED");
    assert_eq!(
        widget_text(screen, "BtnResolution"),
        "Độ phân giải 1024x768"
    );
    assert_eq!(widget_text(screen, "VolLabel"), "VOLUME: 100");
}

fn open_test_options_shell(ini: &[u8]) -> DawnUiShell {
    let doc = parse_layout(ini, OPTIONS_SCREEN_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(OPTIONS_SCREEN_HASH));
    shell
}

struct StubResolutionSink((u32, u32));

impl SettingsSink for StubResolutionSink {
    fn window_mode(&self) -> WindowMode {
        WindowMode::Windowed
    }

    fn resolution(&self) -> (u32, u32) {
        self.0
    }

    fn master_volume(&self) -> u8 {
        100
    }

    fn apply_and_save(
        &mut self,
        _mode: WindowMode,
        _resolution: (u32, u32),
        _master_volume: u8,
    ) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn load_resolutions_from_screen_parses_valid_entries() {
    let ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n\
[Resolutions]\n\
._WndType=WndText\n._Parent=Main\n\
Count=3\n\
Name_0=640x480\n\
Name_1=invalid\n\
Name_2=1600x900\n";
    let mut shell = open_test_options_shell(ini);
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == OPTIONS_SCREEN_HASH)
        .expect("options screen open");

    let mut model = OptionsScreen::default();
    model.load_resolutions_from_screen(screen);

    for expected in [
        "Độ phân giải 640x480",
        "Độ phân giải 1600x900",
        "Độ phân giải 640x480",
    ] {
        model.cycle_resolution();
        model.sync_widgets(screen);
        assert_eq!(widget_text(screen, "BtnResolution"), expected);
    }
}

#[test]
fn load_resolutions_from_screen_keeps_builtin_when_absent_or_empty() {
    let absent_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n";
    let empty_count_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n\
[Resolutions]\n\
._WndType=WndText\n._Parent=Main\n\
Count=0\n";
    let unparseable_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n\
[Resolutions]\n\
._WndType=WndText\n._Parent=Main\n\
Count=2\n\
Name_0=bad\n\
Name_1=100x100\n";

    for ini in [
        absent_ini.as_slice(),
        empty_count_ini.as_slice(),
        unparseable_ini.as_slice(),
    ] {
        let mut shell = open_test_options_shell(ini);
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == OPTIONS_SCREEN_HASH)
            .expect("options screen open");

        let mut model = OptionsScreen::default();
        model.load_resolutions_from_screen(screen);
        model.cycle_resolution();
        model.sync_widgets(screen);
        assert_eq!(
            widget_text(screen, "BtnResolution"),
            "Độ phân giải 1280x960"
        );
    }
}

#[test]
fn cycle_resolution_unknown_draft_jumps_to_first_entry() {
    let ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\nTop=0\nWidth=360\nHeight=260\n\
[BtnResolution]\n\
._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=60\nWidth=200\nHeight=20\n";
    let mut shell = open_test_options_shell(ini);
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == OPTIONS_SCREEN_HASH)
        .expect("options screen open");

    let mut model = OptionsScreen::default();
    let sink = StubResolutionSink((1366, 768));
    model.open_from(Some(&sink));
    model.sync_widgets(screen);
    assert_eq!(
        widget_text(screen, "BtnResolution"),
        "Độ phân giải 1366x768"
    );

    model.cycle_resolution();
    model.sync_widgets(screen);
    assert_eq!(widget_text(screen, "BtnResolution"), "Độ phân giải 800x600");

    model.cycle_resolution();
    model.sync_widgets(screen);
    assert_eq!(
        widget_text(screen, "BtnResolution"),
        "Độ phân giải 1024x768"
    );
}
