use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_audio::{AudioEngine, Bus};
use jx2_protocol::bishop::{route_to_faction, BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
use jx2_protocol::{
    ProtocolDispatcher, S2cAntiAddictionSync, S2cCountDownDialog, S2cGTaskNotify, S2cOpenUiSync,
    S2cPlayerShowChat, S2cSyncWorld, S2cUiNoticeSync, ServerPacket,
};
use jx2_screens::bishop_session::{RealmCatalog, RealmEntry, RealmRegion, ServerEndpoint};
use jx2_screens::connect_info::{
    bind_legacy_connect_info_widgets, ConnectInfoStage, LEGACY_CONNECT_INFO_HASH,
    SCRIPT_CONNECT_INFO_ACTIVE, SCRIPT_CONNECT_INFO_CONTINUE, SCRIPT_CONNECT_INFO_UNLOCK,
    SCRIPT_CONNECT_INFO_WEB,
};
use jx2_screens::host::{
    bind_legacy_interactive_bar_widgets, prepare_legacy_interactive_bar_layout, ScreenHost,
    LEGACY_INTERACTIVE_BAR_HASH,
};
use jx2_screens::login::{LoginScreen, LEGACY_LOGIN_HASH, MAX_RECENT_REALMS};
use jx2_screens::options::{
    LiveSettingsSink, OptionsScreen, SettingsSink, SCRIPT_OPT_HELP, SCRIPT_OPT_TOGGLE_GAME_HELP,
    SCRIPT_OPT_TOGGLE_HIDE_NEAR, SCRIPT_SYS_TRUSTEESHIP,
};
use jx2_screens::role_select::{faction_bg_path, RoleSelectScreen, LEGACY_ROLE_SELECT_HASH};
use jx2_screens::script_bridge::{classify_open_target, OpenTarget};
use jx2_ui::layout::RawValue;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI, WidgetFlags};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

const VIEWPORT: (u32, u32) = (800, 600);

const INTERACTIVE_BAR_INI: &[u8] = b"\
[WndMain]\n._WndType=WndWindow\nLeft=544\nTop=560\nWidth=256\nHeight=40\n\
[BntJiaoHu]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=256\nHeight=40\n\
[ImgEnergyProcess]\n._WndType=WndImage\nLeft=4\nTop=32\nWidth=200\nHeight=6\nDummyWnd=1\n\
[BtnExpand]\n._WndType=WndButton\n._Parent=WndMain\nLeft=237\nTop=-4\nWidth=16\nHeight=16\n\
[BtnUnexpand]\n._WndType=WndButton\n._Parent=WndMain\nLeft=237\nTop=-4\nWidth=16\nHeight=16\n\
[BntJiaoHu1]\n._WndType=WndButton\n._Parent=WndMain\nLeft=0\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu2]\n._WndType=WndButton\n._Parent=WndMain\nLeft=24\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu3]\n._WndType=WndButton\n._Parent=WndMain\nLeft=48\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu4]\n._WndType=WndButton\n._Parent=WndMain\nLeft=72\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu5]\n._WndType=WndButton\n._Parent=WndMain\nLeft=96\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu6]\n._WndType=WndButton\n._Parent=WndMain\nLeft=120\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu7]\n._WndType=WndButton\n._Parent=WndMain\nLeft=144\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu8]\n._WndType=WndButton\n._Parent=WndMain\nLeft=168\nTop=0\nWidth=22\nHeight=22\nDummyWnd=1\n\
[BntJiaoHu9]\n._WndType=WndButton\n._Parent=WndMain\nLeft=192\nTop=0\nWidth=22\nHeight=22\n\
[BntJiaoHu10]\n._WndType=WndButton\n._Parent=WndMain\nLeft=216\nTop=0\nWidth=22\nHeight=22\n\
[BtnJXDailyGuide]\n._WndType=WndButton\n._Parent=WndMain\nLeft=240\nTop=0\nWidth=22\nHeight=22\n\
[BntStateChess]\n._WndType=WndButton\n._Parent=WndMain\nLeft=168\nTop=0\nWidth=22\nHeight=22\n";

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
}

fn test_host_with_world() -> Option<ScreenHost> {
    let client_path = std::path::Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return None;
    }
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let p = data_dir.join(pak_name);
        if p.exists() {
            if let Ok(archive) = PakArchive::open(&p) {
                vfs.add_package(archive);
            }
        }
    }
    let vfs = Arc::new(vfs);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(jx2_screens::host::world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut session = GameSession::new(sim);
    let _ = feed_s2c(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
    );
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    Some(host)
}

#[test]
fn interactive_bar_binds_all_ten_buttons_and_clears_energy_dummy() {
    let mut doc = parse_layout(INTERACTIVE_BAR_INI, LEGACY_INTERACTIVE_BAR_HASH);
    prepare_legacy_interactive_bar_layout(&mut doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::new()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    shell.loader_mut().upsert(doc);
    assert!(shell.open(LEGACY_INTERACTIVE_BAR_HASH));
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
        .expect("screen");
    bind_legacy_interactive_bar_widgets(screen, true);

    for name in ["BntJiaoHu", "BntJiaoHu8", "BntJiaoHu9"] {
        let wid = screen.tree.find(name).expect(name);
        let widget = screen.tree.widget(wid).expect("widget");
        assert!(
            widget.flags.contains(WidgetFlags::HIDDEN),
            "{name} must be hidden on init"
        );
        assert!(
            !widget.flags.contains(WidgetFlags::INTERACTIVE),
            "{name} must not be interactive on init"
        );
    }

    for name in [
        "BntJiaoHu1",
        "BntJiaoHu2",
        "BntJiaoHu3",
        "BntJiaoHu4",
        "BntJiaoHu5",
        "BntJiaoHu6",
        "BntJiaoHu7",
        "BntJiaoHu10",
        "BtnJXDailyGuide",
        "BntStateChess",
    ] {
        let wid = screen.tree.find(name).expect(name);
        let widget = screen.tree.widget(wid).expect("widget");
        assert!(
            !widget.flags.contains(WidgetFlags::HIDDEN),
            "{name} must be visible when expanded"
        );
        assert!(
            !widget.flags.contains(WidgetFlags::DISABLED),
            "{name} must be enabled"
        );
        assert!(
            !widget.flags.contains(WidgetFlags::DUMMY),
            "{name} must not remain DUMMY"
        );
        assert!(
            widget.props.get_text("Script").is_some(),
            "{name} must have a bound Script"
        );
    }

    let energy_id = screen
        .tree
        .find("ImgEnergyProcess")
        .expect("ImgEnergyProcess");
    let energy_widget = screen.tree.widget(energy_id).expect("energy widget");
    assert!(!energy_widget.flags.contains(WidgetFlags::DUMMY));
    assert!(energy_widget.flags.contains(WidgetFlags::HIDDEN));
    assert_eq!(classify_open_target("crafting"), OpenTarget::Crafting);
    assert_eq!(classify_open_target("trusteeship"), OpenTarget::Help);
}

#[test]
fn help_alerts_and_bounty_reject_fabricated_open_ui_and_route_doscript_or_gtask() {
    let Some(mut host) = test_host_with_world() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    for ui_id in [1001, 1002, 1003, 0x001a] {
        assert!(feed_s2c(
            host.world_session_mut().expect("session"),
            &ServerPacket::OpenUiSync(S2cOpenUiSync { ui_id, param: 0 }),
        ));
    }
    host.tick(16);
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3731));
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3732));
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3722));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"help\")")),
    ));
    host.tick(24);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3731));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"YunBiao\")")),
    ));
    host.tick(32);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3722));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"YunBiao\")")),
    ));
    host.tick(36);
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3722));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::GTaskNotify(S2cGTaskNotify {
            param_a: 1,
            param_b: 2,
            param_c: 555,
            param_d: 0,
        }),
    ));
    host.tick(40);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3722));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(0, 175, u32::MAX)),
    ));
    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::UiNoticeSync(S2cUiNoticeSync {
            text: "Bao tri may chu".into(),
            param1: 1,
            param2: 2,
        }),
    ));
    host.tick(44);
    assert!(
        !host.shell().screens().iter().any(|s| s.hash == 0x4A58_3732),
        "Routine AntiAddictionSync / UiNoticeSync must NOT auto-open AlertsUiState panel"
    );

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(5, 777, "Ready?", vec![])),
    ));
    host.tick(48);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3732));

    let metrics = FixedMetrics { per_char: 8 };
    let draw = host.draw_list(48, &metrics);
    assert!(draw
        .texts()
        .any(|t| t.text.contains("Ready?") || t.text.contains("Đếm ngược")));
}

#[test]
fn countdown_dialog_expires_silently_via_session_ticks_and_closes_alerts_panel() {
    let Some(mut host) = test_host_with_world() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    assert!(feed_s2c(
        host.world_session_mut().unwrap(),
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            2,
            888,
            "Accept?",
            vec!["OK".into()],
        )),
    ));
    host.tick(16);
    assert!(host.shell().screens().iter().any(|s| s.hash == 0x4A58_3732));
    let metrics = FixedMetrics { per_char: 8 };
    let draw = host.draw_list(16, &metrics);
    assert!(draw.texts().any(|t| t.text.contains("Accept?")));

    host.world_session_mut().unwrap().step_ticks(36);
    host.tick(32);
    assert!(host
        .world_session()
        .unwrap()
        .countdown_dialog_view()
        .is_none());
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0x4A58_3732));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn options_separates_music_and_sfx_buses_and_handles_toggles() {
    let mut opts = OptionsScreen::default();
    let vfs = Arc::new(VirtualFileSystem::new(
        std::path::Path::new("."),
        FindFileMode::PakFirst,
    ));
    let audio = Rc::new(RefCell::new(AudioEngine::mock(vfs).expect("mock audio")));
    let tmp = std::env::temp_dir().join("jx2_test_options_buses.ini");
    let mut sink = LiveSettingsSink::new(
        jx2_app::config::AppConfig::default(),
        tmp.clone(),
        Rc::clone(&audio),
        |_, _| {},
    );
    opts.open_from(Some(&sink));
    let expected_music = opts.music_volume().saturating_sub(30);
    let expected_sfx = opts.sfx_volume().saturating_sub(10);
    opts.adjust_music_volume(-30);
    opts.adjust_sfx_volume(-10);
    assert_eq!(opts.music_volume(), expected_music);
    assert_eq!(opts.sfx_volume(), expected_sfx);
    assert!(opts.apply(Some(&mut sink)));
    assert_eq!(sink.music_volume(), expected_music);
    assert_eq!(sink.sfx_volume(), expected_sfx);
    assert_eq!(audio.borrow().volume(Bus::Music), expected_music);
    assert_eq!(audio.borrow().volume(Bus::Sfx), expected_sfx);
    let _ = std::fs::remove_file(&tmp);

    assert!(opts.handle_script_token(SCRIPT_OPT_TOGGLE_HIDE_NEAR));
    assert!(opts.hide_near_player);
    assert!(opts.handle_script_token(SCRIPT_OPT_TOGGLE_GAME_HELP));
    assert!(!opts.game_help);
    assert!(opts.handle_script_token(SCRIPT_OPT_HELP));
    assert!(opts.show_help);
    assert_eq!(SCRIPT_SYS_TRUSTEESHIP, "Open([[trusteeship]])");
    opts.toggle_resolution_dropdown();
    assert!(opts.is_resolution_dropdown_open());
    assert!(opts.select_resolution_index(0));
    assert!(!opts.is_resolution_dropdown_open());
}

#[test]
fn options_master_bus_is_independent_and_save_failure_skips_bus_mutation() {
    struct FailingBusSink {
        music: u8,
        sfx: u8,
        ambient: u8,
        bus_calls: usize,
        last_master: Option<u8>,
    }
    impl SettingsSink for FailingBusSink {
        fn window_mode(&self) -> jx2_app::config::WindowMode {
            jx2_app::config::WindowMode::Windowed
        }
        fn resolution(&self) -> (u32, u32) {
            (1024, 768)
        }
        fn master_volume(&self) -> u8 {
            80
        }
        fn music_volume(&self) -> u8 {
            self.music
        }
        fn sfx_volume(&self) -> u8 {
            self.sfx
        }
        fn ambient_volume(&self) -> u8 {
            self.ambient
        }
        fn apply_audio_buses(&mut self, music_volume: u8, sfx_volume: u8) {
            self.bus_calls += 1;
            self.music = music_volume;
            self.sfx = sfx_volume;
        }
        fn apply_ambient_bus(&mut self, ambient_volume: u8) {
            self.bus_calls += 1;
            self.ambient = ambient_volume;
        }
        fn apply_and_save(
            &mut self,
            _mode: jx2_app::config::WindowMode,
            _resolution: (u32, u32),
            master_volume: u8,
        ) -> Result<(), String> {
            self.last_master = Some(master_volume);
            Err("SAVE FAILED: mock".into())
        }
    }

    let mut sink = FailingBusSink {
        music: 70,
        sfx: 55,
        ambient: 60,
        bus_calls: 0,
        last_master: None,
    };
    let mut opts = OptionsScreen::default();
    opts.open_from(Some(&sink));
    opts.adjust_volume(-20);
    assert_eq!(opts.sfx_volume(), 55, "Master adjust must not alter Sfx");
    assert_eq!(
        opts.music_volume(),
        70,
        "Master adjust must not alter Music"
    );
    assert_eq!(
        opts.ambient_volume(),
        60,
        "Master adjust must not alter Ambient"
    );
    assert!(!opts.apply(Some(&mut sink)));
    assert_eq!(sink.last_master, Some(60));
    assert_eq!(sink.bus_calls, 0);
    assert_eq!(sink.music, 70);
    assert_eq!(sink.sfx, 55);
    assert_eq!(sink.ambient, 60);

    let vfs = Arc::new(VirtualFileSystem::new(
        std::path::Path::new("."),
        FindFileMode::PakFirst,
    ));
    let mut engine = AudioEngine::mock(vfs).expect("mock audio");
    engine.set_volume(Bus::Master, 80);
    engine.set_volume(Bus::Sfx, 55);
    engine.set_volume(Bus::Ambient, 60);
    engine.update(jx2_audio::DEFAULT_RAMP);
    let audio = Rc::new(RefCell::new(engine));
    let tmp = std::env::temp_dir().join("jx2_test_options_master_independent.ini");
    let mut live_sink = LiveSettingsSink::new(
        jx2_app::config::AppConfig::default(),
        tmp.clone(),
        Rc::clone(&audio),
        |_, _| {},
    );
    opts.open_from(Some(&live_sink));
    opts.adjust_volume(-20);
    opts.set_ambient_volume(40);
    assert!(opts.apply(Some(&mut live_sink)));
    assert_eq!(audio.borrow().volume(Bus::Master), 60);
    assert_eq!(audio.borrow().volume(Bus::Sfx), 55);
    assert_eq!(audio.borrow().volume(Bus::Ambient), 40);
    assert!(
        (audio.borrow().mixer().effective(Bus::Sfx)
            - jx2_audio::slider_to_gain(55) * jx2_audio::slider_to_gain(60))
        .abs()
            < 1e-5
    );
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn login_recent_realms_capped_to_seven_and_empty_disconnect_fixed() {
    let servers: Vec<RealmEntry> = (0..10)
        .map(|i| RealmEntry {
            id: format!("r{i}"),
            name: format!("Realm {i}"),
            addr: ServerEndpoint::new("127.0.0.1", 5000 + i as u16),
        })
        .collect();
    let catalog = RealmCatalog {
        regions: vec![RealmRegion {
            index: 0,
            name: "Region 0".into(),
            servers,
        }],
        top_servers: Vec::new(),
    };
    let mut login = LoginScreen::with_catalog(catalog, None);
    for _ in 0..9 {
        login.step_realm(1);
        assert!(login.recent_realm_entries().len() <= MAX_RECENT_REALMS);
    }
    assert_eq!(login.recent_realm_entries().len(), 7);

    login.on_auth_failed("DISCONNECTED: ");
    assert_eq!(login.status(), "DISCONNECTED");

    login.toggle_mini_keyboard();
    assert!(login.is_mini_keyboard_open());
    assert_ne!(login.status(), "VIRTUAL KEYBOARD NOT SUPPORTED");

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::new()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n[Password]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n",
        LEGACY_LOGIN_HASH,
    );
    shell.loader_mut().upsert(doc);
    assert!(shell.open(LEGACY_LOGIN_HASH));
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .expect("screen");
    let clicked = login.handle_mini_keyboard_click(screen, (800, 600), PointI::new(265, 435));
    assert!(clicked);
    let pw_id = screen.tree.find("Password").expect("Password");
    assert_eq!(screen.edit_value(pw_id), "1");
}

#[test]
fn connect_info_binds_account_action_links_and_role_select_low_22_02() {
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(Vec::new()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n[ActiveCountUrl]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n[BtnUnlock]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=40\nWidth=80\nHeight=20\n[BtnActive]\n._WndType=WndButton\n._Parent=Main\nLeft=100\nTop=40\nWidth=80\nHeight=20\n[ContinueBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=190\nTop=40\nWidth=80\nHeight=20\n[WebBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=280\nTop=40\nWidth=80\nHeight=20\n",
        LEGACY_CONNECT_INFO_HASH,
    );
    shell.loader_mut().upsert(doc);
    assert!(shell.open(LEGACY_CONNECT_INFO_HASH));
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        .expect("screen");
    bind_legacy_connect_info_widgets(
        screen,
        &ConnectInfoStage::AccountAction {
            message: "Locked".into(),
            url: "https://example.invalid/unlock".into(),
        },
    );
    for (name, script) in [
        ("BtnUnlock", SCRIPT_CONNECT_INFO_UNLOCK),
        ("BtnActive", SCRIPT_CONNECT_INFO_ACTIVE),
        ("ContinueBtn", SCRIPT_CONNECT_INFO_CONTINUE),
        ("WebBtn", SCRIPT_CONNECT_INFO_WEB),
    ] {
        let wid = screen.tree.find(name).expect(name);
        let w = screen.tree.widget(wid).expect("widget");
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(w.props.get_text("Script").as_deref(), Some(script));
    }

    assert_eq!(route_to_faction(2), 1);
    assert_eq!(route_to_faction(5), 5);
    assert_eq!(route_to_faction(13), 2);
    assert!(faction_bg_path(2).ends_with("少林.jpg"));
    assert!(faction_bg_path(5).ends_with("唐门.jpg"));
    assert!(faction_bg_path(13).ends_with("武当.jpg"));

    let mut role_sel = RoleSelectScreen::new();
    let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
    raw[..4].copy_from_slice(b"Hero");
    raw[0x22] = 5;
    role_sel.set_roles(vec![BishopRoleEntry {
        name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        raw,
    }]);
    role_sel.set_body_type(2);
    role_sel.set_create_city(3);
    role_sel.set_create_appearance(4);
    assert_eq!(role_sel.create_params(), [2, 3, 4]);
    assert!(!role_sel.handle_virtual_btn_click(100));
    assert!(role_sel.handle_virtual_btn_click(250));
    assert!(role_sel.request_transfer());

    let rs_doc = parse_layout(
        b"[SelRole]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n[Player0]\n._WndType=WndButton\n._Parent=SelRole\nLeft=10\nTop=10\nWidth=100\nHeight=40\n[ImgHover]\n._WndType=WndImage\n._Parent=SelRole\nLeft=0\nTop=0\nWidth=10\nHeight=10\n[ImgBg]\n._WndType=WndImage\n._Parent=SelRole\nLeft=0\nTop=0\nWidth=800\nHeight=600\n",
        LEGACY_ROLE_SELECT_HASH,
    );
    shell.loader_mut().upsert(rs_doc);
    assert!(shell.open(LEGACY_ROLE_SELECT_HASH));
    let rs_screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
        .expect("screen");
    role_sel.sync_widgets(rs_screen);
    let img_bg_id = rs_screen.tree.find("ImgBg").expect("ImgBg");
    let expected_gbk = jx2_text::utf8_to_gbk(faction_bg_path(5)).expect("gbk");
    assert_eq!(
        rs_screen
            .tree
            .widget(img_bg_id)
            .expect("ImgBg widget")
            .props
            .get("Image"),
        Some(&RawValue::raw(expected_gbk))
    );
    assert_eq!(
        role_sel.update_hover(rs_screen, PointI::new(20, 20)),
        Some(0)
    );
}
