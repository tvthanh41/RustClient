#[allow(dead_code)]
mod economy_legacy_common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use economy_legacy_common::{
    click_widget, click_widget_no_tick, enter_legacy_economy_world, feed_world_s2c,
    legacy_data_dir, make_item_sync, press_key, LegacyEconomyHarness, LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_audio::{AudioEngine, Bus};
use jx2_item::{ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::bishop::{route_to_faction, BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cAntiAddictionSync, S2cCountDownDialog,
    S2cGTaskNotify, S2cItemSync, S2cMailOperation, S2cNpcTagValueSync, S2cOpenUiSync,
    S2cPlayerShowChat, S2cSyncWorld, S2cTeamSync, S2cUiNoticeSync, ServerPacket,
};
use jx2_screens::bishop_session::{RealmCatalog, RealmEntry, RealmRegion, ServerEndpoint};
use jx2_screens::connect_info::{
    bind_legacy_connect_info_widgets, ConnectInfoStage, LEGACY_CONNECT_INFO_HASH,
    SCRIPT_CONNECT_INFO_ACTIVE, SCRIPT_CONNECT_INFO_CONTINUE, SCRIPT_CONNECT_INFO_UNLOCK,
    SCRIPT_CONNECT_INFO_WEB,
};
use jx2_screens::host::{
    bind_legacy_interactive_bar_widgets, compute_banked_exp_progress,
    prepare_legacy_interactive_bar_layout, ScreenHost, SysMsgCategory,
    LEGACY_ANTI_ENTHRALLMENT_HASH, LEGACY_CARRY_ALERT_HASH, LEGACY_COMPOSE_PROGRESS_HASH,
    LEGACY_EQUIP_REPAIR_ALERT_HASH, LEGACY_F11_QUEST_FRAME_HASH, LEGACY_GUILD_PANEL_HASH,
    LEGACY_INTERACTIVE_BAR_HASH, LEGACY_NOTICE_FUNC_ZONE_HASH, LEGACY_PARTY_HUD_HASH,
    LEGACY_SYS_MSG_CENTRE_HASH, LEGACY_TOP_SCORE_HASH, LEGACY_XVX_3V3_HASH, SYS_MSG_EXPIRY_MS,
};
use jx2_screens::login::{LoginScreen, LEGACY_LOGIN_HASH, MAX_RECENT_REALMS};
use jx2_screens::options::{
    LiveSettingsSink, OptionsScreen, SettingsSink, LEGACY_SYSTEM_MENU_HASH, SCRIPT_OPT_HELP,
    SCRIPT_OPT_TOGGLE_GAME_HELP, SCRIPT_OPT_TOGGLE_HIDE_NEAR, SCRIPT_SYS_TRUSTEESHIP,
};
use jx2_screens::role_select::{faction_bg_path, RoleSelectScreen, LEGACY_ROLE_SELECT_HASH};
use jx2_screens::script_bridge::{classify_open_target, OpenTarget};
use jx2_ui::layout::RawValue;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutLoader, OpenScreen, PointI, RectI, ScreenLayer, WidgetFlags,
    LEGACY_F3_FRAME_HASH,
};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use winit::{dpi::PhysicalSize, event::WindowEvent};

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
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    for ui_id in [1001, 1002, 1003, 0x001a] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::OpenUiSync(S2cOpenUiSync { ui_id, param: 0 }),
        );
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let screens = h.host.shell().screens();
    assert!(!screens.iter().any(|s| s.hash == 0xba19_49a7));
    assert!(!screens.iter().any(|s| s.hash == 0x9910_4a54));
    assert!(!screens.iter().any(|s| s.hash == 0xd89b_d846));
    assert!(!screens.iter().any(|s| s.hash == 0xe925_94e2));
    assert!(!screens.iter().any(|s| s.hash == 0x4A58_3722));

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"help\")")),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0xba19_49a7));

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"YunBiao\")")),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0xe925_94e2));

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open(\"YunBiao\")")),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0xe925_94e2));

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::GTaskNotify(S2cGTaskNotify {
            param_a: 1,
            param_b: 2,
            param_c: 555,
            param_d: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == 0xe925_94e2));

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(0, 175, u32::MAX)),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::UiNoticeSync(S2cUiNoticeSync {
            text: "Bao tri may chu".into(),
            param1: 1,
            param2: 2,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let screens = h.host.shell().screens();
    assert!(
        !screens
            .iter()
            .any(|s| s.hash == 0x9910_4a54 || s.hash == 0xd89b_d846),
        "Routine AntiAddictionSync / UiNoticeSync must NOT auto-open AlertsUiState panel"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(5, 777, "Ready?", vec![])),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == jx2_screens::npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH));

    let metrics = FixedMetrics { per_char: 8 };
    let draw = h.host.draw_list(h.now_ms, &metrics);
    assert!(draw
        .texts()
        .any(|t| t.text.contains("Ready?") || t.text.contains("Đếm ngược")));
}

#[test]
fn countdown_dialog_expires_silently_via_session_ticks_and_closes_alerts_panel() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    while h.c2s_rx.try_recv().is_ok() {}
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            2,
            888,
            "Accept?",
            vec!["OK".into()],
        )),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == jx2_screens::npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH));
    let metrics = FixedMetrics { per_char: 8 };
    let draw = h.host.draw_list(h.now_ms, &metrics);
    assert!(draw.texts().any(|t| t.text.contains("Accept?")));

    h.host.world_session_mut().unwrap().step_ticks(36);
    assert!(h
        .host
        .world_session()
        .unwrap()
        .countdown_dialog_view()
        .is_none());
    assert!(!h
        .host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .iter()
        .any(|p| matches!(p, ClientPacket::CountDownChoice(_))));

    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .world_session()
        .unwrap()
        .countdown_dialog_view()
        .is_none());
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == jx2_screens::npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH));

    std::thread::sleep(std::time::Duration::from_millis(20));
    while let Ok(pkt) = h.c2s_rx.try_recv() {
        assert!(
            !matches!(pkt, ClientPacket::CountDownChoice(_)),
            "silent countdown expiry must not emit C2S CountDownChoice"
        );
    }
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
    assert!(!opts.handle_script_token(SCRIPT_OPT_HELP));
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
    assert_eq!(role_sel.create_params(), [2, 0, 0]);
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

fn hud_screen(h: &economy_legacy_common::LegacyEconomyHarness, hash: u32) -> &OpenScreen {
    h.host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("HUD 0x{hash:08x} must be open"))
}

fn root_hidden(screen: &OpenScreen) -> bool {
    screen
        .tree
        .widget(screen.root)
        .expect("HUD root widget")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn root_rect(screen: &OpenScreen) -> RectI {
    screen
        .tree
        .widget(screen.root)
        .expect("HUD root widget")
        .absolute
}

fn root_text(screen: &OpenScreen, key: &str) -> Option<String> {
    screen
        .tree
        .widget(screen.root)
        .and_then(|w| w.props.get_text(key).map(|text| text.into_owned()))
}

fn widget_flags(screen: &OpenScreen, name: &str) -> WidgetFlags {
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing"));
    screen.tree.widget(id).expect("widget").flags
}

fn widget_text(screen: &OpenScreen, name: &str, key: &str) -> Option<String> {
    let id = screen.tree.find(name)?;
    screen
        .tree
        .widget(id)?
        .props
        .get_text(key)
        .map(|text| text.into_owned())
}

fn assert_anti_button_state(screen: &OpenScreen, active: Option<&str>) {
    for btn in ["BtnStatusNormal", "BtnStatusTired", "BtnStatusForbid"] {
        let flags = widget_flags(screen, btn);
        let is_active = active == Some(btn);
        assert_eq!(
            !flags.contains(WidgetFlags::HIDDEN),
            is_active,
            "{btn} hidden flag mismatch for active={active:?}"
        );
        assert_eq!(
            flags.contains(WidgetFlags::INTERACTIVE),
            is_active,
            "{btn} interactive flag mismatch for active={active:?}"
        );
    }
}

fn item_sync_with_durability(
    item_id: u32,
    key: ItemKey,
    coord: ItemGridCoord,
    max_durability: u16,
    cur_durability: u16,
) -> ServerPacket {
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.max_durability = max_durability;
    pkt.cur_durability = cur_durability;
    ServerPacket::ItemSync(Box::new(pkt))
}

#[test]
fn sys_msg_centre_dispatches_levelup_quest_guild_friend_and_mail_clicks() {
    const LEGACY_CHAT_CENTRE_HASH: u32 = 0x701d_2957;
    const LEGACY_POST_OFFICE_FRAME_HASH: u32 = 0xde6a_8fb0;

    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping system notification test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    // Keep the notification icons reachable when the target panel is already open.
    h.host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1280, 720)),
        h.now_ms,
        &metrics,
    );
    let icon_hidden = |h: &LegacyEconomyHarness, icon| {
        widget_flags(hud_screen(h, LEGACY_SYS_MSG_CENTRE_HASH), icon).contains(WidgetFlags::HIDDEN)
    };
    let set_banked_exp = |host: &mut ScreenHost, levels: u16| {
        let session = host.world_session_mut().unwrap();
        let world = &mut session.sim.world;
        let level = 50;
        let experience: u64 = (level..level + levels)
            .map(|lv| world.level_exp.next_level_exp(lv, 0).unwrap() as u64)
            .sum();
        let player = world.get_mut(world.local_player.unwrap()).unwrap();
        player.level = level;
        player.reborn_hi = 0;
        player.player_normal_sync_mirror.experience = experience;
        assert_eq!(compute_banked_exp_progress(session).0, u32::from(levels));
    };
    let announce_mail = |host: &mut ScreenHost, sender: &str| {
        feed_world_s2c(
            host,
            &ServerPacket::MailOperation(Box::new(S2cMailOperation::NewMailAnnounce {
                sender: sender.to_owned(),
            })),
        );
    };

    assert!(icon_hidden(&h, "MsgIcon_2"));
    assert!(icon_hidden(&h, "MsgIcon_7"));
    set_banked_exp(&mut h.host, 1);
    announce_mail(&mut h.host, "First sender");
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!icon_hidden(&h, "MsgIcon_2"));
    assert!(!icon_hidden(&h, "MsgIcon_7"));
    let mail_key = h.host.world_session().unwrap().mail_view().epoch.max(1);

    h.now_ms += SYS_MSG_EXPIRY_MS;
    h.host.tick(h.now_ms);
    assert!(icon_hidden(&h, "MsgIcon_2"));
    assert!(icon_hidden(&h, "MsgIcon_7"));
    assert!(!h
        .host
        .push_sys_msg(SysMsgCategory::LevelUp, 1, "Duplicate", h.now_ms));
    assert!(!h
        .host
        .push_sys_msg(SysMsgCategory::Other, mail_key, "Duplicate", h.now_ms));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(icon_hidden(&h, "MsgIcon_2"));
    assert!(icon_hidden(&h, "MsgIcon_7"));

    set_banked_exp(&mut h.host, 2);
    announce_mail(&mut h.host, "Second sender");
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!icon_hidden(&h, "MsgIcon_2"));
    assert!(!icon_hidden(&h, "MsgIcon_7"));

    for (category, icon, hash, has_live_source) in [
        (
            SysMsgCategory::LevelUp,
            "MsgIcon_2",
            LEGACY_F3_FRAME_HASH,
            true,
        ),
        (
            SysMsgCategory::Other,
            "MsgIcon_7",
            LEGACY_POST_OFFICE_FRAME_HASH,
            true,
        ),
        (
            SysMsgCategory::QuestNotice,
            "MsgIcon_5",
            LEGACY_F11_QUEST_FRAME_HASH,
            false,
        ),
        (
            SysMsgCategory::GuildNotice,
            "MsgIcon_6",
            LEGACY_GUILD_PANEL_HASH,
            false,
        ),
        (
            SysMsgCategory::FriendRequest,
            "MsgIcon_4",
            LEGACY_CHAT_CENTRE_HASH,
            false,
        ),
    ] {
        if !has_live_source {
            assert!(h.host.push_sys_msg(category, 1, "Test notice", h.now_ms));
        }
        assert!(!h
            .host
            .shell()
            .screens()
            .iter()
            .any(|screen| screen.hash == hash));
        assert!(!icon_hidden(&h, icon));
        click_widget_no_tick(
            &mut h.host,
            LEGACY_SYS_MSG_CENTRE_HASH,
            icon,
            &mut h.now_ms,
            &metrics,
        );
        let panel_id = hud_screen(&h, hash).id;
        assert!(icon_hidden(&h, icon));

        assert!(h
            .host
            .push_sys_msg(category, u64::MAX, "Another notice", h.now_ms));
        click_widget_no_tick(
            &mut h.host,
            LEGACY_SYS_MSG_CENTRE_HASH,
            icon,
            &mut h.now_ms,
            &metrics,
        );
        assert!(
            icon_hidden(&h, icon),
            "second {category:?} click must be handled"
        );
        assert_eq!(
            hud_screen(&h, hash).id,
            panel_id,
            "second {category:?} click must keep the panel open"
        );

        press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
        assert!(!h
            .host
            .shell()
            .screens()
            .iter()
            .any(|screen| screen.hash == hash));
    }
}

#[test]
fn world_entry_spawns_alert_huds_hidden_and_clears_on_return_to_login() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    let alert_huds = [
        LEGACY_ANTI_ENTHRALLMENT_HASH,
        LEGACY_EQUIP_REPAIR_ALERT_HASH,
        LEGACY_CARRY_ALERT_HASH,
    ];
    for hash in alert_huds {
        let screen = hud_screen(&h, hash);
        assert_eq!(screen.layer, ScreenLayer::Hud, "0x{hash:08x} layer");
        assert!(!screen.modal, "0x{hash:08x} must not be modal");
        assert!(!screen.closable, "0x{hash:08x} must not be closable");
        assert!(root_hidden(screen), "0x{hash:08x} must start hidden");
    }
    {
        let anti = hud_screen(&h, LEGACY_ANTI_ENTHRALLMENT_HASH);
        assert_anti_button_state(anti, None);
        for btn in ["BtnStatusNormal", "BtnStatusTired", "BtnStatusForbid"] {
            assert!(
                !widget_flags(anti, btn).contains(WidgetFlags::DUMMY),
                "{btn} must not remain DUMMY"
            );
            assert_eq!(
                widget_text(anti, btn, "Script").as_deref(),
                Some("AntiEnthrallmentClick()"),
                "{btn} Script binding"
            );
        }
        let carry = hud_screen(&h, LEGACY_CARRY_ALERT_HASH);
        let tip = root_text(carry, "$Tip").expect("carry alert $Tip must be decoded");
        assert!(tip.contains("Hành trang"), "decoded carry $Tip: {tip}");
    }

    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SYSTEM_MENU_HASH),
        "Escape must still open System Menu with persistent alert HUDs"
    );

    h.host.return_to_login_from_world();
    for hash in alert_huds {
        assert!(
            !h.host.shell().screens().iter().any(|s| s.hash == hash),
            "return_to_login_from_world must close HUD 0x{hash:08x}"
        );
    }
}

#[test]
fn anti_enthrallment_switches_stage_buttons_tip_and_click_message() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // kind=0 hides the HUD even when values are present.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(0, 3600, 1800)),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    {
        let screen = hud_screen(&h, LEGACY_ANTI_ENTHRALLMENT_HASH);
        assert!(
            root_hidden(screen),
            "kind=0 must hide anti-enthrallment HUD"
        );
        assert_anti_button_state(screen, None);
    }

    for (value_lo, value_hi, active, expected_msg) in [
        (
            3600u32,
            1800u32,
            "BtnStatusNormal",
            "Bạn đang ở giai đoạn lành mạnh.",
        ),
        (
            10_800,
            0,
            "BtnStatusTired",
            "Bạn đang ở giai đoạn mệt mỏi, hãy chú ý nghỉ ngơi",
        ),
        (
            18_000,
            0,
            "BtnStatusForbid",
            "Bạn đang ở giai đoạn không lành mạnh, hãy nhanh chóng rời mạng nghỉ ngơi",
        ),
    ] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(1, value_lo, value_hi)),
        );
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        let expected_tip = format!(
            "Đã Online: {} giờ {} phút\n Rời mạng: {} giờ {} phút",
            value_lo / 3600,
            (value_lo % 3600) / 60,
            value_hi / 3600,
            (value_hi % 3600) / 60,
        );
        {
            let screen = hud_screen(&h, LEGACY_ANTI_ENTHRALLMENT_HASH);
            assert!(
                !root_hidden(screen),
                "kind=1 must show anti-enthrallment HUD for {value_lo}s"
            );
            assert_eq!(
                root_text(screen, "$Tip").as_deref(),
                Some(expected_tip.as_str()),
                "root $Tip for {value_lo}s"
            );
            assert_anti_button_state(screen, Some(active));
            for btn in ["BtnStatusNormal", "BtnStatusTired", "BtnStatusForbid"] {
                assert_eq!(
                    widget_text(screen, btn, "$Tip").as_deref(),
                    Some(expected_tip.as_str()),
                    "{btn} $Tip for {value_lo}s"
                );
            }
        }
        let messages_before = h
            .host
            .world_session()
            .expect("world session")
            .chat_view()
            .messages
            .len();
        click_widget(
            &mut h.host,
            LEGACY_ANTI_ENTHRALLMENT_HASH,
            active,
            &mut h.now_ms,
            &metrics,
        );
        let messages = h
            .host
            .world_session()
            .expect("world session")
            .chat_view()
            .messages;
        assert!(
            messages.len() > messages_before,
            "clicking {active} must append a system message"
        );
        assert_eq!(
            messages.last().map(|m| m.text.as_str()),
            Some(expected_msg),
            "click message for {value_lo}s"
        );
        assert!(
            !h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == 0x9910_4a54 || s.hash == 0xd89b_d846),
            "anti-addiction click must not open AlertsUiState panel"
        );
    }
}

#[test]
fn equip_repair_alert_thresholds_frame_and_localized_tip() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let key = ItemKey {
        genre: 0,
        detail: 100,
        particular: 1,
    };
    let item_name = h
        .host
        .world_session()
        .expect("world session")
        .item_catalog()
        .expect("item catalog")
        .get(key)
        .map(|tpl| tpl.name().to_owned())
        .expect("cloth item template");
    assert!(!item_name.is_empty(), "cloth item name must be non-empty");
    let coord = ItemGridCoord::new(ROOM_EQUIP, 0, 1);

    // 20% is above Yellow=15 -> hidden.
    feed_world_s2c(
        &mut h.host,
        &item_sync_with_durability(901, key, coord, 100, 20),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        root_hidden(hud_screen(&h, LEGACY_EQUIP_REPAIR_ALERT_HASH)),
        "20% durability must hide repair alert"
    );

    // 10% is within Red=5..=Yellow=15 -> yellow frame 0.
    feed_world_s2c(
        &mut h.host,
        &item_sync_with_durability(901, key, coord, 100, 10),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    {
        let screen = hud_screen(&h, LEGACY_EQUIP_REPAIR_ALERT_HASH);
        assert!(
            !root_hidden(screen),
            "10% durability must show repair alert"
        );
        assert_eq!(root_text(screen, "Frame").as_deref(), Some("0"));
        assert_eq!(
            root_text(screen, "$Tip"),
            Some(format!(
                "Bạn cảm thấy {item_name} của bạn có một số vết nứt."
            ))
        );
    }

    // 5% is within 0..=Red=5 -> red frame 1.
    feed_world_s2c(
        &mut h.host,
        &item_sync_with_durability(901, key, coord, 100, 5),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    {
        let screen = hud_screen(&h, LEGACY_EQUIP_REPAIR_ALERT_HASH);
        assert!(!root_hidden(screen), "5% durability must show repair alert");
        assert_eq!(root_text(screen, "Frame").as_deref(), Some("1"));
        assert_eq!(
            root_text(screen, "$Tip"),
            Some(format!("{item_name} của bạn sắp hỏng rồi!"))
        );
    }
}

#[test]
fn carry_alert_threshold_and_decoded_utf8_tip() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let unit_weight = h
        .host
        .world_session()
        .expect("world session")
        .item_catalog()
        .expect("item catalog")
        .get(key)
        .and_then(|tpl| tpl.weight())
        .expect("weapon weight");
    assert!(unit_weight > 0, "weapon (0,0,1) must have positive weight");
    let unit_weight = u16::try_from(unit_weight).expect("weapon weight fits u16");
    let below_threshold_max = unit_weight
        .checked_mul(2)
        .expect("doubled weapon weight fits u16");

    feed_world_s2c(&mut h.host, &make_item_sync(1001, key, ROOM_BAG, 0, 0, 0));
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_DW_ID,
            pairs: vec![(0x40, below_threshold_max)],
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host
            .world_session()
            .expect("world session")
            .carry_weight_pct(),
        Some(50),
        "1x weight against 2x max must be 50%"
    );
    assert!(
        root_hidden(hud_screen(&h, LEGACY_CARRY_ALERT_HASH)),
        "50% carry weight must hide carry alert"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_DW_ID,
            pairs: vec![(0x40, unit_weight)],
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host
            .world_session()
            .expect("world session")
            .carry_weight_pct(),
        Some(100),
        "1x weight against 1x max must be 100%"
    );
    {
        let screen = hud_screen(&h, LEGACY_CARRY_ALERT_HASH);
        assert!(
            !root_hidden(screen),
            "100% carry weight must show carry alert"
        );
        let tip = root_text(screen, "$Tip").expect("carry alert $Tip");
        assert!(
            tip.contains("Hành trang"),
            "carry $Tip must be UTF-8: {tip}"
        );
        assert!(
            !tip.contains('\u{fffd}'),
            "carry $Tip must not contain replacement chars: {tip}"
        );
    }
}

#[test]
fn alert_huds_auto_align_reposition_at_1280x720() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    let alert_huds = [
        LEGACY_ANTI_ENTHRALLMENT_HASH,
        LEGACY_EQUIP_REPAIR_ALERT_HASH,
        LEGACY_CARRY_ALERT_HASH,
    ];
    let before: Vec<(i32, i32)> = alert_huds
        .iter()
        .map(|&hash| {
            let rect = root_rect(hud_screen(&h, hash));
            (rect.x, rect.y)
        })
        .collect();

    h.host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1280, 720)),
        h.now_ms,
        &metrics,
    );

    for (hash, (x0, y0)) in alert_huds.iter().zip(before) {
        let rect = root_rect(hud_screen(&h, *hash));
        assert_eq!(
            rect.x,
            x0 + 480,
            "0x{hash:08x} X must shift by +480 at 1280x720"
        );
        assert_eq!(
            rect.y, y0,
            "0x{hash:08x} Y must stay top-anchored at 1280x720"
        );
    }
}

fn fixed_party_cstr(buf: &mut Vec<u8>, text: &str, len: usize) {
    let mut slot = vec![0u8; len];
    let bytes = text.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    slot[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf.extend_from_slice(&slot);
}

fn two_member_party_snapshot() -> Vec<u8> {
    let members = [
        (LOCAL_DW_ID, 2u8, "ThanhLong"),
        (PARTNER_DW_ID, 3u8, "KiemKhach"),
    ];
    let mut body = Vec::new();
    body.extend_from_slice(&PARTNER_DW_ID.to_le_bytes());
    body.extend_from_slice(&(members.len() as u32).to_le_bytes());
    body.push(0);
    for idx in 0..8 {
        body.extend_from_slice(&members.get(idx).map_or(0, |m| m.0).to_le_bytes());
    }
    for _ in 0..3 {
        for idx in 0..8 {
            body.push(u8::from(idx < members.len()));
        }
    }
    for idx in 0..8 {
        body.push(members.get(idx).map_or(0, |m| m.1));
    }
    for (_, _, name) in members {
        fixed_party_cstr(&mut body, name, 21);
    }
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(5, body)))
        .expect("encode S2cTeamSync")
        .to_vec()
}

fn switch_notice_map(host: &mut ScreenHost, now_ms: &mut u32, map_id: u32) {
    feed_world_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: map_id,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
    );
    for _ in 0..4 {
        *now_ms += 16;
        host.tick(*now_ms);
        if host
            .world_session()
            .is_some_and(|s| s.sim.world.subworld.subworld_id == map_id)
        {
            break;
        }
    }
    assert_eq!(
        host.world_session()
            .expect("world session")
            .sim
            .world
            .subworld
            .subworld_id,
        map_id,
        "S2cSyncWorld must update local subworld_id to {map_id}"
    );
}

#[test]
fn world_entry_spawns_compose_and_notice_huds_without_hiding_party_hud() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    {
        let session = h.host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&two_member_party_snapshot()));
        let _ = session.drain_outbound_packets();
    }
    for _ in 0..2 {
        h.now_ms += 16;
        h.host.tick(h.now_ms);
    }

    let local_id = h
        .host
        .world_session()
        .and_then(|s| s.sim.world.local_player.and_then(|k| s.sim.world.get(k)))
        .map(|e| e.dw_id);
    assert_eq!(local_id, Some(LOCAL_DW_ID));
    assert!(h
        .host
        .world_session()
        .expect("world session")
        .has_party_hud_members(Some(LOCAL_DW_ID)));

    for hash in [LEGACY_COMPOSE_PROGRESS_HASH, LEGACY_NOTICE_FUNC_ZONE_HASH] {
        let screen = hud_screen(&h, hash);
        assert_eq!(screen.layer, ScreenLayer::Hud, "0x{hash:08x} layer");
        assert!(!screen.modal, "0x{hash:08x} must not be modal");
        assert!(!screen.closable, "0x{hash:08x} must not be closable");
        assert!(root_hidden(screen), "0x{hash:08x} must start hidden");
    }
    let party_hud = hud_screen(&h, LEGACY_PARTY_HUD_HASH);
    assert!(
        !root_hidden(party_hud),
        "Party HUD root must stay visible with a 2-member party and persistent compose HUD"
    );

    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SYSTEM_MENU_HASH));

    h.host.return_to_login_from_world();
    for hash in [LEGACY_COMPOSE_PROGRESS_HASH, LEGACY_NOTICE_FUNC_ZONE_HASH] {
        assert!(!h.host.shell().screens().iter().any(|s| s.hash == hash));
    }
}

#[test]
fn compose_progress_shows_draws_mask_and_hides_out_of_range() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    h.host.set_compose_progress(3, 10, "");
    {
        let screen = hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH);
        assert!(!root_hidden(screen));
        assert_eq!(
            widget_text(screen, "txtLabel", "$Text").as_deref(),
            Some("Hợp thành(30%)")
        );
    }

    h.host.set_compose_progress(5, 10, "Chế tạo");
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let bar_rect = {
        let screen = hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH);
        assert!(!root_hidden(screen));
        assert_eq!(
            widget_text(screen, "txtLabel", "$Text").as_deref(),
            Some("Chế tạo(50%)")
        );
        let bar_id = screen.tree.find("ProgressBar").expect("ProgressBar");
        screen.tree.widget(bar_id).expect("bar widget").absolute
    };

    let draw = h.host.draw_list(h.now_ms, &metrics);
    assert!(draw.texts().any(|t| t.text.as_ref() == "Chế tạo(50%)"));
    let bar_id = hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH)
        .tree
        .find("ProgressBar")
        .expect("ProgressBar");
    let mask_quad = draw
        .quads()
        .find(|q| {
            q.widget == bar_id
                && q.dst.x == bar_rect.x + bar_rect.width / 2
                && q.dst.width == bar_rect.width - bar_rect.width / 2
        })
        .expect("compose progress mask quad emitted for unfilled half");
    assert_eq!(
        [mask_quad.tint[0], mask_quad.tint[1], mask_quad.tint[2]],
        [128, 128, 0],
        "lerped RGB at ratio=0.5 between (0,255,0) and (255,0,0)"
    );

    for (cur, max) in [(0, 10), (11, 10)] {
        h.host.set_compose_progress(cur, max, "");
        assert!(
            root_hidden(hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH)),
            "({cur}, {max}) must hide compose progress root immediately"
        );
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        assert!(
            root_hidden(hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH)),
            "({cur}, {max}) must stay hidden after tick"
        );
    }
}

#[test]
fn notice_func_zone_gates_buttons_by_map_id_and_dispatches_open() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    switch_notice_map(&mut h.host, &mut h.now_ms, 100);
    assert_notice_state(&h, 100, None);
    for (map_id, btn) in [
        (8000, "Btn3V3"),
        (6068, "Btn3V3"),
        (6074, "BtnTongMelee"),
        (6006, "BtnTianMenZhen"),
        (8907, "BtnOneRoadBattle"),
    ] {
        switch_notice_map(&mut h.host, &mut h.now_ms, map_id);
        assert_notice_state(&h, map_id, Some(btn));
    }
    switch_notice_map(&mut h.host, &mut h.now_ms, 100);
    assert_notice_state(&h, 100, None);

    switch_notice_map(&mut h.host, &mut h.now_ms, 8000);
    assert_notice_state(&h, 8000, Some("Btn3V3"));
    click_widget(
        &mut h.host,
        LEGACY_NOTICE_FUNC_ZONE_HASH,
        "Btn3V3",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_XVX_3V3_HASH),
        "Btn3V3 click must open LEGACY_XVX_3V3_HASH"
    );

    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_XVX_3V3_HASH),
        "Escape must close Arena before clicking BtnOneRoadBattle"
    );

    switch_notice_map(&mut h.host, &mut h.now_ms, 8907);
    assert_notice_state(&h, 8907, Some("BtnOneRoadBattle"));
    click_widget(
        &mut h.host,
        LEGACY_NOTICE_FUNC_ZONE_HASH,
        "BtnOneRoadBattle",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_TOP_SCORE_HASH),
        "BtnOneRoadBattle click must open LEGACY_TOP_SCORE_HASH"
    );
}

fn assert_notice_state(
    h: &economy_legacy_common::LegacyEconomyHarness,
    map_id: u32,
    active: Option<&str>,
) {
    let screen = hud_screen(h, LEGACY_NOTICE_FUNC_ZONE_HASH);
    assert_eq!(
        !root_hidden(screen),
        active.is_some(),
        "map {map_id} notice zone root visibility"
    );
    for btn in [
        "Btn3V3",
        "BtnTongMelee",
        "BtnTianMenZhen",
        "BtnOneRoadBattle",
    ] {
        let show = active == Some(btn);
        let flags = widget_flags(screen, btn);
        assert_eq!(
            !flags.contains(WidgetFlags::HIDDEN),
            show,
            "map {map_id} {btn} hidden mismatch"
        );
        assert_eq!(
            flags.contains(WidgetFlags::INTERACTIVE),
            show,
            "map {map_id} {btn} interactive mismatch"
        );
    }
}

#[test]
fn compose_and_notice_huds_auto_align_at_1280x720() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let compose_before = root_rect(hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH));
    assert_eq!((compose_before.x, compose_before.y), (340, 500));
    let notice_before = root_rect(hud_screen(&h, LEGACY_NOTICE_FUNC_ZONE_HASH));
    assert_eq!((notice_before.x, notice_before.y), (575, 65));

    h.host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1280, 720)),
        h.now_ms,
        &metrics,
    );

    let compose_rect = root_rect(hud_screen(&h, LEGACY_COMPOSE_PROGRESS_HASH));
    assert_eq!((compose_rect.x, compose_rect.y), (580, 620));
    let notice_rect = root_rect(hud_screen(&h, LEGACY_NOTICE_FUNC_ZONE_HASH));
    assert_eq!((notice_rect.x, notice_rect.y), (1055, 65));
}
