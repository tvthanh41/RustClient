use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyEnvelope, ClientPacket, EncodePacket, PacketWriter, ProtocolDispatcher, S2cOpenUiSync,
    S2cSyncWorld, ServerPacket,
};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_screens::offline_trade_panel::{self, LEGACY_OFFLINE_TRADE_HASH, OFFLINE_TRADE_PANEL_HASH};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader, PointI, WndClass};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    let mut paks: Vec<&str> = Vec::new();
    paks.extend(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied());
    for pak_name in paks {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn encode_c2s_raw(pkt: &C2sNotifyEnvelope) -> Vec<u8> {
    let mut writer = PacketWriter::with_capacity(6);
    pkt.encode(&mut writer).expect("encode C2sNotifyEnvelope");
    writer.into_bytes_mut().to_vec()
}

fn bind_local_player(host: &mut ScreenHost) {
    let sync_world = ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    });
    let player_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 80,
        camp: 2,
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
        life: 5000,
        field_27: 0,
        mana: 2000,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0x0001,
        bag_silver: 100_000,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "Hero".to_owned(),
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
    }));
    let session = host.world_session_mut().expect("session attached");
    assert!(session.feed_network_frame(&encode_s2c(&sync_world)));
    assert!(session.feed_network_frame(&encode_s2c(&player_sync)));
    let _ = session.drain_outbound_packets();
}

fn legacy_offline_trade_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let pak = archives
            .iter()
            .find(|p| p.contains_hash(LEGACY_OFFLINE_TRADE_HASH))
            .expect("0xdd767221 (\\ui\\第三版\\提交物品框_小.ini) must exist in ui.pak");
        let doc = load_layout_from_pak(pak, LEGACY_OFFLINE_TRADE_HASH).expect("load 0xdd767221");
        docs.push(offline_trade_panel::prepare_legacy_offline_trade_layout(
            &doc,
        ));
    }

    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));

    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    bind_local_player(&mut host);
    host
}

fn click_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: u32, metrics: &FixedMetrics) {
    let pos = (x as f32, y as f32);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms + 5,
        metrics,
    );
}

fn open_offline_trade_via_s2c(host: &mut ScreenHost, param: u16, now_ms: u32) {
    let pkt = ServerPacket::OpenUiSync(S2cOpenUiSync::new(
        S2cOpenUiSync::UI_ID_OFFLINE_TRADE,
        param,
    ));
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&encode_s2c(&pkt)));
    host.tick(now_ms);
}

fn offline_trade_screen(host: &ScreenHost) -> &jx2_ui::OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_OFFLINE_TRADE_HASH)
        .expect("legacy 0xdd76_7221 screen must be open")
}

fn widget_flags(host: &ScreenHost, name: &str) -> WidgetFlags {
    let screen = offline_trade_screen(host);
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("missing {name}"));
    screen.tree.widget(id).unwrap().flags
}

fn is_hidden(host: &ScreenHost, name: &str) -> bool {
    widget_flags(host, name).contains(WidgetFlags::HIDDEN)
}

fn page_index_text(host: &ScreenHost) -> String {
    let screen = offline_trade_screen(host);
    let id = screen.tree.find("TxtPageIndex").expect("TxtPageIndex");
    screen
        .tree
        .widget(id)
        .and_then(|w| w.props.get_text("$Text"))
        .map(|s| s.into_owned())
        .unwrap_or_default()
}

#[test]
fn legacy_0xdd767221_loads_12_widgets_and_toggles_lock_occlusion() {
    let vfs = real_vfs();
    let mut host = legacy_offline_trade_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    assert_eq!(OFFLINE_TRADE_PANEL_HASH, 0x4A58_352D);
    open_offline_trade_via_s2c(&mut host, 1, 100);

    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_OFFLINE_TRADE_HASH));
    assert!(
        host.world_session_mut()
            .unwrap()
            .offline_trade_view()
            .is_open
    );

    let screen = offline_trade_screen(&host);
    let expected_classes = [
        ("TxtTitle", WndClass::WndText),
        ("TxtPageIndex", WndClass::WndText),
        ("ItemBox", WndClass::WndObjectMatrix),
        ("BtnConfirm", WndClass::WndLabeledBtn),
        ("BtnLock", WndClass::WndLabeledBtn),
        ("BtnUnLock", WndClass::WndLabeledBtn),
        ("BtnClose", WndClass::WndButton),
        ("BtnHelp", WndClass::WndButton),
        ("BtnPrevPage", WndClass::WndButton),
        ("BtnNextPage", WndClass::WndButton),
        ("TxtPageIndexBkImg", WndClass::WndImage),
        ("StoreBoxLock", WndClass::WndText),
    ];
    assert_eq!(expected_classes.len(), 12);
    for (name, expected_class) in &expected_classes {
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("missing widget {name}"));
        let w = screen.tree.widget(id).unwrap();
        assert_eq!(
            w.class, *expected_class,
            "widget {name} class mismatch (got {:?})",
            w.class
        );
        assert_ne!(id, screen.root, "{name} must be a child widget");
    }

    assert!(is_hidden(&host, "Msg"), "Msg config section must be hidden");
    let help_id = screen.tree.find("BtnHelp").unwrap();
    assert!(
        !screen
            .tree
            .widget(help_id)
            .unwrap()
            .props
            .get_text("Script")
            .unwrap_or_default()
            .is_empty(),
        "BtnHelp must preserve INI Script"
    );
    assert!(is_hidden(&host, "StoreBoxLock"));
    assert!(is_hidden(&host, "BtnUnLock"));
    assert!(!is_hidden(&host, "BtnLock"));

    let mut view = host.world_session_mut().unwrap().offline_trade_view();
    view.items = vec![5001, 5002, 5003, 5004, 5005];
    let screen = offline_trade_screen(&host);
    let item_box_id = screen.tree.find("ItemBox").expect("ItemBox");
    for col in 0..5usize {
        let cell_x = 14 + (col as i32) * 41 + 20;
        assert_eq!(
            screen.tree.hit_test(PointI::new(cell_x, 114)),
            Some(item_box_id),
            "cell {col} must hit ItemBox directly while unlocked"
        );
        let mut ui = offline_trade_panel::OfflineTradeUiState::default();
        assert_eq!(
            offline_trade_panel::handle_offline_trade_click(
                host.shell(),
                &view,
                PointI::new(cell_x, 114),
                None,
                &mut ui,
            ),
            Some(offline_trade_panel::OfflineTradeClickOutcome::SelectSlot(
                col
            )),
            "cell {col} must select slot {col} while unlocked"
        );
    }

    click_point(&mut host, 126, 155, 120, &metrics);
    host.tick(130);
    assert!(!is_hidden(&host, "StoreBoxLock"));
    assert!(!is_hidden(&host, "BtnUnLock"));
    assert!(is_hidden(&host, "BtnLock"));

    let screen = offline_trade_screen(&host);
    for col in 0..5i32 {
        let cell_x = 14 + col * 41 + 20;
        assert_ne!(
            screen.tree.hit_test(PointI::new(cell_x, 114)),
            Some(item_box_id),
            "cell {col} must be occluded by StoreBoxLock while locked"
        );
        let mut ui = offline_trade_panel::OfflineTradeUiState {
            locked: true,
            ..Default::default()
        };
        assert_eq!(
            offline_trade_panel::handle_offline_trade_click(
                host.shell(),
                &view,
                PointI::new(cell_x, 114),
                None,
                &mut ui,
            ),
            Some(offline_trade_panel::OfflineTradeClickOutcome::Consumed),
            "cell {col} click must be Consumed without selection while locked"
        );
    }

    click_point(&mut host, 126, 155, 140, &metrics);
    host.tick(150);
    assert!(is_hidden(&host, "StoreBoxLock"));
    assert!(is_hidden(&host, "BtnUnLock"));
    assert!(!is_hidden(&host, "BtnLock"));

    let screen = offline_trade_screen(&host);
    for col in 0..5i32 {
        let cell_x = 14 + col * 41 + 20;
        assert_eq!(
            screen.tree.hit_test(PointI::new(cell_x, 114)),
            Some(item_box_id),
            "cell {col} must be unoccluded again after unlocking"
        );
    }

    open_offline_trade_via_s2c(&mut host, 0, 160);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| offline_trade_panel::is_offline_trade_hash(s.hash)));
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .offline_trade_view()
            .is_open
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn offline_trade_add_remove_emits_c2s_0x26_0x39_0x3a_and_close_is_local_only() {
    let vfs = real_vfs();
    let mut host = legacy_offline_trade_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    open_offline_trade_via_s2c(&mut host, 1, 100);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    {
        let session = host.world_session_mut().unwrap();
        assert!(session.offline_trade_add_item(5001));
        assert!(!session.offline_trade_add_item(5001));
        assert!(!session.offline_trade_add_item(0));
        let outbound = session.drain_outbound_packets();
        assert_eq!(outbound.len(), 1, "expected single C2S packet on add");
        assert_eq!(
            outbound[0],
            ClientPacket::Notify(C2sNotifyEnvelope::standard(0x39, 5001))
        );
        if let ClientPacket::Notify(env) = &outbound[0] {
            assert_eq!(
                encode_c2s_raw(env),
                vec![0x26, 0x39, 0x89, 0x13, 0x00, 0x00]
            );
        } else {
            panic!("expected ClientPacket::Notify");
        }
        let view = session.offline_trade_view();
        assert_eq!(view.items, vec![5001]);
        assert!(view.pending_s2c_sync);
    }
    host.tick(110);

    click_point(&mut host, 34, 114, 120, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    click_point(&mut host, 34, 114, 140, &metrics);

    {
        let session = host.world_session_mut().unwrap();
        let outbound = session.drain_outbound_packets();
        assert_eq!(outbound.len(), 1, "expected single C2S packet on remove");
        assert_eq!(
            outbound[0],
            ClientPacket::Notify(C2sNotifyEnvelope::standard(0x3a, 5001))
        );
        if let ClientPacket::Notify(env) = &outbound[0] {
            assert_eq!(
                encode_c2s_raw(env),
                vec![0x26, 0x3a, 0x89, 0x13, 0x00, 0x00]
            );
        }
        assert!(session.offline_trade_view().items.is_empty());
    }

    click_point(&mut host, 215, 69, 160, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| offline_trade_panel::is_offline_trade_hash(s.hash)));
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .offline_trade_view()
            .is_open
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn offline_trade_paging_clamps_and_escape_closes_locally() {
    let vfs = real_vfs();
    let mut host = legacy_offline_trade_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    open_offline_trade_via_s2c(&mut host, 1, 100);
    {
        let session = host.world_session_mut().unwrap();
        for id in 101..=107u32 {
            assert!(session.offline_trade_add_item(id));
        }
        assert_eq!(session.drain_outbound_packets().len(), 7);
    }
    host.tick(120);

    assert_eq!(page_index_text(&host), "1/2");
    assert!(widget_flags(&host, "BtnPrevPage").contains(WidgetFlags::DISABLED));
    assert!(!widget_flags(&host, "BtnNextPage").contains(WidgetFlags::DISABLED));

    click_point(&mut host, 75, 156, 130, &metrics);
    assert_eq!(page_index_text(&host), "2/2");
    assert!(widget_flags(&host, "BtnNextPage").contains(WidgetFlags::DISABLED));

    click_point(&mut host, 75, 156, 150, &metrics);
    assert_eq!(page_index_text(&host), "2/2");

    click_point(&mut host, 23, 156, 170, &metrics);
    assert_eq!(page_index_text(&host), "1/2");

    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        200,
        &metrics,
    );
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| offline_trade_panel::is_offline_trade_hash(s.hash)));
    assert!(
        !host
            .world_session_mut()
            .unwrap()
            .offline_trade_view()
            .is_open
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}
