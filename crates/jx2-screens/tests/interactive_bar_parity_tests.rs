use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::{
    C2sViewEquip, ClientPacket, ProtocolDispatcher, S2cNpcBattleStateSync, S2cPlayerAttrSync,
    S2cPlayerNormalSync, S2cSyncTaskValue, S2cSyncWorld, ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_interactive_bar_widgets, draw_interactive_bar_overlay,
    prepare_legacy_interactive_bar_layout, sync_interactive_bar_life_energy, world_item_layouts,
    ScreenHost, LEGACY_INTERACTIVE_BAR_HASH, SCRIPT_INTERACTIVE_DAILY_GUIDE,
    SCRIPT_INTERACTIVE_HELP, SCRIPT_INTERACTIVE_STATE_CHESS,
};
use jx2_social::{build_add_friend_relation_packet, RelationKind};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, WidgetFlags};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

const BOUNTY_PANEL_HASH: u32 = 0x4A58_3722;
const LEGACY_DAILY_GUIDE_HASH: u32 = 0xe925_94e2;
const LEGACY_HELPER2_HASH: u32 = 0xf8f5_17a8;
const PARADE_ITEM_PANEL_HASH: u32 = 0x4A58_3703;
const LEGACY_PARADE_ITEM_HASH: u32 = 0x6900_0935;
const FRIENDS_PANEL_HASH: u32 = 0x4A58_3710;
const LEGACY_CHAT_CENTRE_HASH: u32 = 0x701d_2957;
const ALERTS_PANEL_HASH: u32 = 0x4A58_3732;
const LEGACY_FOLLOW_INFO_HASH: u32 = 0x710a_3303;

const INTERACTIVE_BAR_INI: &[u8] = b"\
[WndMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=320\nHeight=48\nDummyWnd=1\n\
[BntJiaoHu]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=280\nHeight=32\n\
[BtnEnergy]\n._WndType=WndButton\n._Parent=WndMain\nLeft=0\nTop=32\nWidth=135\nHeight=16\n\
[ImgEnergyProcess]\n._WndType=WndImage\n._Parent=WndMain\nLeft=0\nTop=32\nWidth=135\nHeight=16\n\
[BtnExpand]\n._WndType=WndButton\n._Parent=WndMain\nLeft=296\nTop=4\nWidth=20\nHeight=20\n\
[BtnUnexpand]\n._WndType=WndButton\n._Parent=WndMain\nLeft=296\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu1]\n._WndType=WndButton\n._Parent=WndMain\nLeft=2\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu2]\n._WndType=WndButton\n._Parent=WndMain\nLeft=24\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu3]\n._WndType=WndButton\n._Parent=WndMain\nLeft=46\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu4]\n._WndType=WndButton\n._Parent=WndMain\nLeft=68\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu5]\n._WndType=WndButton\n._Parent=WndMain\nLeft=90\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu6]\n._WndType=WndButton\n._Parent=WndMain\nLeft=112\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu7]\n._WndType=WndButton\n._Parent=WndMain\nLeft=134\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu8]\n._WndType=WndButton\n._Parent=WndMain\nLeft=156\nTop=4\nWidth=20\nHeight=20\nDummyWnd=1\n\
[BntStateChess]\n._WndType=WndButton\n._Parent=WndMain\nLeft=156\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu9]\n._WndType=WndButton\n._Parent=WndMain\nLeft=178\nTop=4\nWidth=20\nHeight=20\n\
[BntJiaoHu10]\n._WndType=WndButton\n._Parent=WndMain\nLeft=200\nTop=4\nWidth=20\nHeight=20\n\
[BtnJXDailyGuide]\n._WndType=WndButton\n._Parent=WndMain\nLeft=222\nTop=4\nWidth=20\nHeight=20\n";

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
}

fn test_host_with_interactive_bar() -> Option<ScreenHost> {
    test_host_with_interactive_bar_config(false)
}

fn test_host_with_interactive_bar_config(show_counter: bool) -> Option<ScreenHost> {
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
    let ini = if show_counter {
        let mut bytes = b"[UiConfig]\nIsShowCounter=1\n".to_vec();
        bytes.extend_from_slice(INTERACTIVE_BAR_INI);
        bytes
    } else {
        INTERACTIVE_BAR_INI.to_vec()
    };
    let mut bar_doc = parse_layout(&ini, LEGACY_INTERACTIVE_BAR_HASH);
    prepare_legacy_interactive_bar_layout(&mut bar_doc);
    let mut docs = world_item_layouts();
    docs.push(bar_doc);
    let ui = PakArchive::open(data_dir.join("ui.pak")).expect("ui.pak");
    docs.push(jx2_ui::load_layout_from_pak(&ui, LEGACY_HELPER2_HASH).expect("detailed help"));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_INTERACTIVE_BAR_HASH));
    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
            .expect("interactive bar open");
        bind_legacy_interactive_bar_widgets(screen, true);
    }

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

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FixedMetrics,
) {
    let rect = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .and_then(|s| s.tree.find(widget_name).and_then(|id| s.tree.widget(id)))
        .unwrap_or_else(|| panic!("widget {widget_name} on {screen_hash:#x}"))
        .absolute;
    let x = rect.x + rect.width / 2;
    let y = rect.y + rect.height / 2;
    for ev in [
        jx2_app::input::InputEvent::MouseMove {
            physical: (x as f64, y as f64),
            logical: (x as f32, y as f32),
        },
        jx2_app::input::InputEvent::MouseDown {
            button: jx2_app::input::MouseButton::Left,
            logical: (x as f32, y as f32),
        },
        jx2_app::input::InputEvent::MouseUp {
            button: jx2_app::input::MouseButton::Left,
            logical: (x as f32, y as f32),
        },
    ] {
        *now_ms += 10;
        let _ = host.handle_input(&ev, *now_ms, metrics);
    }
}

fn widget_flags(host: &ScreenHost, name: &str) -> WidgetFlags {
    let bar = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
        .expect("interactive bar open");
    let id = bar
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("{name} missing"));
    bar.tree.widget(id).expect("widget").flags
}

#[test]
fn interactive_bar_hides_obsolete_buttons_and_binds_daily_guide_and_state_chess() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let bar = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
        .expect("interactive bar");

    for hidden_name in ["BntJiaoHu", "BntJiaoHu8"] {
        let w = bar
            .tree
            .widget(bar.tree.find(hidden_name).expect(hidden_name))
            .expect("widget");
        assert!(
            w.flags.contains(WidgetFlags::HIDDEN),
            "{hidden_name} must be hidden"
        );
        assert!(
            !w.flags.contains(WidgetFlags::INTERACTIVE),
            "{hidden_name} must not be interactive"
        );
        assert_eq!(
            w.props.get_text("Script"),
            None,
            "{hidden_name} must have no Script binding"
        );
    }

    for (btn, expected_script) in [
        ("BtnJXDailyGuide", SCRIPT_INTERACTIVE_DAILY_GUIDE),
        ("BntStateChess", SCRIPT_INTERACTIVE_STATE_CHESS),
        ("BntJiaoHu10", SCRIPT_INTERACTIVE_HELP),
    ] {
        let w = bar
            .tree
            .widget(bar.tree.find(btn).expect(btn))
            .expect("widget");
        assert!(
            !w.flags.contains(WidgetFlags::HIDDEN),
            "{btn} must be visible"
        );
        assert!(
            !w.flags.contains(WidgetFlags::DISABLED),
            "{btn} must be enabled"
        );
        assert!(
            w.flags.contains(WidgetFlags::INTERACTIVE),
            "{btn} must be interactive"
        );
        assert_eq!(w.props.get_text("Script").as_deref(), Some(expected_script));
    }

    let energy_btn = bar
        .tree
        .widget(bar.tree.find("BtnEnergy").expect("BtnEnergy"))
        .expect("widget");
    assert_eq!(
        energy_btn.props.get_text("Script"),
        None,
        "BtnEnergy click must remain unbound"
    );

    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnJXDailyGuide",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == BOUNTY_PANEL_HASH || s.hash == LEGACY_DAILY_GUIDE_HASH),
        "clicking BtnJXDailyGuide must open BountyUiState"
    );
}

#[test]
fn interactive_bar_gates_bnt_jiao_hu_9_on_battlefield_state_and_expanded() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    let initial = widget_flags(&host, "BntJiaoHu9");
    assert!(initial.contains(WidgetFlags::HIDDEN));
    assert!(!initial.contains(WidgetFlags::INTERACTIVE));

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::NpcBattleStateSync(S2cNpcBattleStateSync::new(1, 1)),
    ));
    now_ms += 16;
    host.tick(now_ms);
    let active = widget_flags(&host, "BntJiaoHu9");
    assert!(
        !active.contains(WidgetFlags::HIDDEN) && active.contains(WidgetFlags::INTERACTIVE),
        "BntJiaoHu9 must be visible and interactive when battlefield is active and bar is expanded"
    );

    // Collapse bar: BntJiaoHu9 must hide immediately before the next tick().
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnUnexpand",
        &mut now_ms,
        &metrics,
    );
    let collapsed = widget_flags(&host, "BntJiaoHu9");
    assert!(
        collapsed.contains(WidgetFlags::HIDDEN) && !collapsed.contains(WidgetFlags::INTERACTIVE),
        "BntJiaoHu9 must hide when bar collapses"
    );

    // Re-expand bar: BntJiaoHu9 must reappear immediately before the next tick().
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnExpand",
        &mut now_ms,
        &metrics,
    );
    let reexpanded = widget_flags(&host, "BntJiaoHu9");
    assert!(
        !reexpanded.contains(WidgetFlags::HIDDEN) && reexpanded.contains(WidgetFlags::INTERACTIVE),
        "BntJiaoHu9 must be visible immediately on re-expand while battlefield is active"
    );

    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::NpcBattleStateSync(S2cNpcBattleStateSync::new(1, 0)),
    ));
    now_ms += 16;
    host.tick(now_ms);
    let inactive = widget_flags(&host, "BntJiaoHu9");
    assert!(
        inactive.contains(WidgetFlags::HIDDEN) && !inactive.contains(WidgetFlags::INTERACTIVE),
        "BntJiaoHu9 must hide again when battlefield state clears"
    );
}

#[test]
fn interactive_bar_bnt_jiao_hu_10_opens_help_without_options_swallow() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu10",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_HELPER2_HASH),
        "clicking BntJiaoHu10 must open HelpUiState"
    );

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu10",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_HELPER2_HASH),
        "clicking BntJiaoHu10 again must toggle HelpUiState closed"
    );
}

fn spawn_local_and_remote_players(session: &mut GameSession, remotes: &[(u32, &str, NpcKind)]) {
    let _ = feed_s2c(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 10,
            sex: 1,
            figure: 0,
            level: 1,
            camp: 0,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 100,
            attr_11_raw: 100,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".into(),
            secondary_name: String::new(),
            feature_flags: 0,
            anti_addiction: Default::default(),
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            player_word_ee: 0,
            stat_f9: 0,
            stat_fd: 0,
            tong_name_id: 0,
        })),
    );
    let local_key = session.sim.world.local_player.expect("local player");
    let template = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .clone();
    for &(dw_id, name, kind) in remotes {
        let mut ent = template.clone();
        ent.dw_id = dw_id;
        ent.name = name.to_owned();
        ent.kind = kind;
        session.sim.world.spawn_entity(ent).expect("spawn remote");
    }
    let _ = session.drain_outbound_packets();
}

#[test]
fn interactive_bar_bnt_jiao_hu_5_view_equip_uses_selected_player_not_lowest_id() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    spawn_local_and_remote_players(
        host.world_session_mut().expect("session"),
        &[
            (100, "PlayerLow", NpcKind::Player),
            (200, "PlayerHigh", NpcKind::Player),
        ],
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // No selection: must not queue ViewEquip and must not open panel.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu5",
        &mut now_ms,
        &metrics,
    );
    let pkts = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    assert!(
        !pkts.iter().any(|p| matches!(p, ClientPacket::ViewEquip(_))),
        "BntJiaoHu5 with no selection must not send ViewEquip"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH || s.hash == LEGACY_PARADE_ITEM_HASH),
        "BntJiaoHu5 with no selection must not open ParadeItem panel"
    );

    // Select 200 (not lowest id 100): must send ViewEquip for 200.
    assert!(host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .select_entity_by_dw_id(200));
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu5",
        &mut now_ms,
        &metrics,
    );
    let pkts = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    assert!(
        pkts.iter().any(|p| matches!(
            p,
            ClientPacket::ViewEquip(C2sViewEquip { target_npc_id: 200 })
        )),
        "BntJiaoHu5 must send ViewEquip for selected player 200, not lowest id 100"
    );
    assert!(
        !pkts.iter().any(|p| matches!(
            p,
            ClientPacket::ViewEquip(C2sViewEquip { target_npc_id: 100 })
        )),
        "BntJiaoHu5 must never fall back to lowest id 100"
    );

    // Toggle panel closed, clear selection by removing 200, trigger again.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu5",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH || s.hash == LEGACY_PARADE_ITEM_HASH),
        "clicking BntJiaoHu5 while open must close ParadeItem panel"
    );
    {
        let world = &mut host.world_session_mut().expect("session").sim.world;
        let key_200 = world.get_by_dw_id(200).expect("entity 200");
        assert!(world.remove_entity(key_200).is_some());
        assert!(world.selected_entity().is_none());
    }
    let _ = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu5",
        &mut now_ms,
        &metrics,
    );
    let pkts = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    assert!(
        !pkts.iter().any(|p| matches!(p, ClientPacket::ViewEquip(_))),
        "BntJiaoHu5 after clearing selection must not send ViewEquip even when player 100 exists"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH || s.hash == LEGACY_PARADE_ITEM_HASH),
        "BntJiaoHu5 after clearing selection must keep ParadeItem panel closed"
    );
}

#[test]
fn interactive_bar_bnt_jiao_hu_3_add_friend_targets_selected_player() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    spawn_local_and_remote_players(
        host.world_session_mut().expect("session"),
        &[
            (200, "FriendTarget", NpcKind::Player),
            (300, "SomeMonster", NpcKind::Monster),
        ],
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // No selection: no packet, no panel.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu3",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets()
        .is_empty());

    // NPC selected: no packet.
    assert!(host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .select_entity_by_dw_id(300));
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu3",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets()
        .is_empty());

    // Remote player selected: queues RelationKind::Friend add packet without opening Friends panel.
    assert!(host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .select_entity_by_dw_id(200));
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu3",
        &mut now_ms,
        &metrics,
    );
    let expected = build_add_friend_relation_packet(RelationKind::Friend, "FriendTarget")
        .expect("friend packet");
    let pkts = host
        .world_session_mut()
        .expect("session")
        .drain_outbound_packets();
    assert!(
        pkts.contains(&expected),
        "BntJiaoHu3 must queue AddRelation(Friend, FriendTarget), got {pkts:?}"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == FRIENDS_PANEL_HASH || s.hash == LEGACY_CHAT_CENTRE_HASH),
        "BntJiaoHu3 must not open the Friends window"
    );
}

#[test]
fn interactive_bar_bnt_jiao_hu_6_follow_sets_session_follow_without_alert_modal() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    spawn_local_and_remote_players(
        host.world_session_mut().expect("session"),
        &[(200, "FollowTarget", NpcKind::Player)],
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    // No selection: follow_target_dw_id remains None.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu6",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(
        host.world_session().expect("session").follow_target_dw_id(),
        None
    );

    // Select remote player 200: sets session follow without opening alerts.rs modal.
    assert!(host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .select_entity_by_dw_id(200));
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu6",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(
        host.world_session().expect("session").follow_target_dw_id(),
        Some(200)
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == ALERTS_PANEL_HASH || s.hash == LEGACY_FOLLOW_INFO_HASH),
        "BntJiaoHu6 must not open the synthetic alerts.rs FollowInfo modal"
    );
}

fn energy_texts(
    host: &ScreenHost,
    now_ms: u32,
    metrics: &dyn jx2_ui::widgets::TextMetrics,
) -> Vec<String> {
    let bar = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
        .expect("interactive bar");
    let img_id = bar.tree.find("ImgEnergyProcess").expect("ImgEnergyProcess");
    host.draw_list(now_ms, metrics)
        .items
        .into_iter()
        .filter_map(|item| match item {
            DrawItem::Text(t) if t.widget == img_id => Some(t.text.to_string()),
            _ => None,
        })
        .collect()
}

fn build_interactive_bar_shell(show_counter: bool) -> DawnUiShell {
    let ini = if show_counter {
        let mut bytes = b"[UiConfig]\nIsShowCounter=1\n".to_vec();
        bytes.extend_from_slice(INTERACTIVE_BAR_INI);
        bytes
    } else {
        INTERACTIVE_BAR_INI.to_vec()
    };
    let mut doc = parse_layout(&ini, LEGACY_INTERACTIVE_BAR_HASH);
    prepare_legacy_interactive_bar_layout(&mut doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_INTERACTIVE_BAR_HASH));
    shell
}

#[test]
fn interactive_bar_life_energy_hides_when_missing_invalid_or_collapsed() {
    let mut standalone_shell = build_interactive_bar_shell(true);
    for (energy, expanded) in [
        (None, true),
        (Some((0, 0, 0)), true),
        (Some((-1, 100, 0)), true),
        (Some((30, 100, 0)), false),
    ] {
        let standalone = &mut standalone_shell.screens_mut()[0];
        sync_interactive_bar_life_energy(standalone, energy, expanded, true);
        for name in ["BtnEnergy", "ImgEnergyProcess"] {
            let id = standalone.tree.find(name).expect(name);
            assert!(
                standalone
                    .tree
                    .widget(id)
                    .expect("widget")
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{name} must be HIDDEN for {energy:?}, expanded={expanded}"
            );
        }
    }

    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    host.tick(100);
    for name in ["BtnEnergy", "ImgEnergyProcess"] {
        assert!(
            widget_flags(&host, name).contains(WidgetFlags::HIDDEN),
            "{name} must stay HIDDEN on tick when session life_energy() is None"
        );
    }
}

#[test]
fn interactive_bar_life_energy_selects_exact_18_frames() {
    let Some(mut host) = test_host_with_interactive_bar() else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    for (cur, expected_frame) in [(0, 0), (1, 1), (50, 8), (100, 17), (150, 17)] {
        let raw = ((cur as u32) << 16 | 100u32) as i32;
        assert!(feed_s2c(
            host.world_session_mut().expect("session"),
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
                task_id: 0x0c44,
                value: raw,
            }),
        ));
        now_ms += 16;
        host.tick(now_ms);

        let bar = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
            .expect("interactive bar");
        for name in ["BtnEnergy", "ImgEnergyProcess"] {
            let id = bar.tree.find(name).expect(name);
            assert!(!bar
                .tree
                .widget(id)
                .expect("widget")
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        let img_id = bar.tree.find("ImgEnergyProcess").expect("ImgEnergyProcess");
        assert_eq!(
            bar.tree
                .widget(img_id)
                .expect("widget")
                .props
                .get_i32("Frame"),
            Some(expected_frame),
            "Frame mismatch for {cur}/100"
        );
    }

    // Collapse and re-expand via handle_world_ui_scripts: sync runs immediately before next tick().
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnUnexpand",
        &mut now_ms,
        &metrics,
    );
    assert!(widget_flags(&host, "ImgEnergyProcess").contains(WidgetFlags::HIDDEN));
    assert!(widget_flags(&host, "BtnEnergy").contains(WidgetFlags::HIDDEN));

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnExpand",
        &mut now_ms,
        &metrics,
    );
    assert!(!widget_flags(&host, "ImgEnergyProcess").contains(WidgetFlags::HIDDEN));
    assert!(!widget_flags(&host, "BtnEnergy").contains(WidgetFlags::HIDDEN));
}

#[test]
fn interactive_bar_life_energy_draws_label_and_countdown_only_when_counter_enabled() {
    let Some(mut host) = test_host_with_interactive_bar_config(true) else {
        eprintln!("Skipping test: client folder not found");
        return;
    };
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;

    let raw = ((30u32) << 16 | 100u32) as i32;
    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x0c44,
            value: raw,
        }),
    ));
    assert!(feed_s2c(
        host.world_session_mut().expect("session"),
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 0x44,
            value: 18 * 125,
        }),
    ));
    now_ms += 16;
    host.tick(now_ms);

    let texts = energy_texts(&host, now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "30/100"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "02:05"), "texts: {texts:?}");

    // Counter disabled on sync: label present, timer omitted.
    let mut sync_shell = build_interactive_bar_shell(true);
    let screen = &mut sync_shell.screens_mut()[0];
    sync_interactive_bar_life_energy(screen, Some((30, 100, 18 * 125)), true, false);
    let mut direct_part = jx2_ui::DrawList::default();
    draw_interactive_bar_overlay(screen, &mut direct_part);
    let direct: Vec<String> = direct_part
        .items
        .into_iter()
        .filter_map(|item| match item {
            DrawItem::Text(t) => Some(t.text.to_string()),
            _ => None,
        })
        .collect();
    assert!(direct.iter().any(|t| t == "30/100"), "direct: {direct:?}");
    assert!(!direct.iter().any(|t| t == "02:05"), "direct: {direct:?}");

    // cur == max with show_counter=true: label present, timer omitted.
    sync_interactive_bar_life_energy(screen, Some((100, 100, 18 * 125)), true, true);
    let mut full_part = jx2_ui::DrawList::default();
    draw_interactive_bar_overlay(screen, &mut full_part);
    let full_texts: Vec<String> = full_part
        .items
        .into_iter()
        .filter_map(|item| match item {
            DrawItem::Text(t) => Some(t.text.to_string()),
            _ => None,
        })
        .collect();
    assert!(
        full_texts.iter().any(|t| t == "100/100"),
        "full: {full_texts:?}"
    );
    assert!(
        !full_texts.iter().any(|t| t.contains(':')),
        "full: {full_texts:?}"
    );

    // Hidden: 0 texts emitted.
    sync_interactive_bar_life_energy(screen, Some((30, 100, 18 * 125)), false, true);
    let mut hidden_part = jx2_ui::DrawList::default();
    draw_interactive_bar_overlay(screen, &mut hidden_part);
    assert_eq!(hidden_part.stats.texts, 0);
    assert!(hidden_part.items.is_empty());

    // Collapse via UI script: draw_list emits 0 overlay texts for ImgEnergyProcess.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnUnexpand",
        &mut now_ms,
        &metrics,
    );
    assert!(energy_texts(&host, now_ms, &metrics).is_empty());
}
