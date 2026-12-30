//! End-to-end parity tests for TASK-23-03B:
//! - F3 Tab 0/2/3 buttons, Pet actions (`C2S 0x26/0x3f..=0x42,0x67`, `0x63` rename), Master/Prentice (`0x26/0x33`, `0x57/0x06`)
//! - F4 primary-bag carry weight (`TxtWeight`) and account gold coin (`txtLowYinPiao`, S2C tags `0x59`/`0x5a`).
//! - `KUiRoleStatus` `BtnRank` (`player_word_ee`) & `Ico-Exp`/`Exp` fill bar (`LevelExpTable`)
//! - `KUiMeridian`, `KUiLeftPearl*` (`0x6b..0x6d`), `KUiParadeItem` (`0x3a`), `KUiCollection*` (`0x64`) + `0x92`/`0x9b` sync & AES table fallback.

use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemKey, ROOM_BAG, ROOM_PEARL_BAG};
use jx2_protocol::npc::{S2cNpcNormalSync, S2cNpcTagValueSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync, S2cPlayerSaveBlobSync};
use jx2_protocol::{
    C2sCollectionOper, C2sMasterPrentice, C2sNotify, ClientPacket, ItemGridCoord,
    MasterPrenticeNode, ProtocolDispatcher, S2cItemSync, S2cMasterPrenticeSync, S2cSyncTaskValue,
    ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_role_status_widgets, compose_legacy_collection_layout, open_legacy_sprite_source,
    prepare_fair_help_pak_doc, prepare_fair_pak_doc, prepare_legacy_role_status_layout,
    prepare_meridian_pak_doc, world_item_layouts, ScreenHost, LEGACY_COLLECTION_COLLECT_HASH,
    LEGACY_COLLECTION_EXHIBIT_HASH, LEGACY_FAIR_HASH, LEGACY_FAIR_HELP_HASH,
    LEGACY_ROLE_STATUS_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, prepare_legacy_f4_layout, DawnUiShell,
    DrawItem, LayoutLoader, SpriteKey, WidgetFlags, WndClass, LEGACY_F3_EQUIP_HASH,
    LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH, LEGACY_F3_TAB2_PET_HASH,
    LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH, LEGACY_F4_EXT_BAG_HASH,
    LEGACY_F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

const LEGACY_MERIDIAN_HASH: u32 = 0xe044_acb4;
const LEGACY_LEFT_PEARL_MAIN_HASH: u32 = 0xe1bf_0ad9;
const LEGACY_LEFT_PEARL_BAG_HASH: u32 = 0x2b54_2c79;
const LEGACY_LEFT_PEARL_FILTER_HASH: u32 = 0x17b7_46ac;
const LEGACY_PARADE_ITEM_HASH: u32 = 0x6900_0935;
const LEGACY_COLLECTION_FRAME_HASH: u32 = 0xb223_21f7;
const MERIDIAN_PANEL_HASH: u32 = 0x4A58_3701;
const COLLECTION_PANEL_HASH: u32 = 0x4A58_3704;

fn open_real_paks() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    ["update_c.pak", "shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect()
}

fn load_pak_layout(paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    paks.iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn build_real_host(include_legacy_progression_layouts: bool) -> ScreenHost {
    let vfs = real_vfs();
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let paks = open_real_paks();

    let frame = load_pak_layout(&paks, LEGACY_F3_FRAME_HASH);
    let equip = load_pak_layout(&paks, LEGACY_F3_EQUIP_HASH);
    let tab1 = load_pak_layout(&paks, LEGACY_F3_TAB1_BASE_INFO_HASH);
    let tab2 = load_pak_layout(&paks, LEGACY_F3_TAB2_PET_HASH);
    let tab3 = load_pak_layout(&paks, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH);
    let tab4 = load_pak_layout(&paks, LEGACY_F3_TAB4_MARRIAGE_HASH);
    let legacy_f3 = compose_legacy_f3_layout(
        &frame,
        &equip,
        [Some(&tab1), Some(&tab2), Some(&tab3), Some(&tab4)],
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);
    docs.push(prepare_legacy_f4_layout(&load_pak_layout(
        &paks,
        LEGACY_F4_INVENTORY_HASH,
    )));
    docs.push(prepare_legacy_f4_layout(&load_pak_layout(
        &paks,
        LEGACY_F4_EXT_BAG_HASH,
    )));
    let mut role_doc = load_pak_layout(&paks, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut role_doc);
    docs.push(role_doc);
    if include_legacy_progression_layouts {
        docs.push(prepare_fair_pak_doc(&load_pak_layout(
            &paks,
            LEGACY_FAIR_HASH,
        )));
        docs.push(prepare_fair_help_pak_doc(&load_pak_layout(
            &paks,
            LEGACY_FAIR_HELP_HASH,
        )));
        docs.push(prepare_meridian_pak_doc(&load_pak_layout(
            &paks,
            LEGACY_MERIDIAN_HASH,
        )));
        for hash in [
            LEGACY_LEFT_PEARL_MAIN_HASH,
            LEGACY_LEFT_PEARL_BAG_HASH,
            LEGACY_LEFT_PEARL_FILTER_HASH,
            LEGACY_PARADE_ITEM_HASH,
        ] {
            docs.push(load_pak_layout(&paks, hash));
        }
        let collection_frame = load_pak_layout(&paks, LEGACY_COLLECTION_FRAME_HASH);
        let collection_exhibit = load_pak_layout(&paks, LEGACY_COLLECTION_EXHIBIT_HASH);
        let collection_collect = load_pak_layout(&paks, LEGACY_COLLECTION_COLLECT_HASH);
        docs.push(compose_legacy_collection_layout(
            &collection_frame,
            Some(&collection_exhibit),
            Some(&collection_collect),
        ));
    }

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let session = GameSession::new(sim);
    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("pak sprite source");

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));
    assert!(shell.open(LEGACY_ROLE_STATUS_HASH));
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
    {
        bind_legacy_role_status_widgets(screen);
    }
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.set_world_vfs(Arc::clone(&vfs));
    host
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(packet).expect("encode s2c").to_vec();
    assert!(
        host.world_session_mut()
            .expect("session attached")
            .feed_network_frame(&bytes),
        "S2C packet must apply: {packet:?}"
    );
}

fn click_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    let logical = (x as f32, y as f32);
    let physical = (f64::from(x), f64::from(y));
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove { physical, logical },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
}

fn click_widget(host: &mut ScreenHost, hash: u32, name: &str, now_ms: &mut u32) {
    let center = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
        let id = s
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
        s.tree.widget(id).unwrap().absolute.center()
    };
    click_point(host, center.x, center.y, now_ms);
}

fn sample_player_sync(player_id: u32, level: u8, exp_low: u32, rank_word: u16) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 1,
        level,
        camp: 0,
        raw_0b: 0,
        aux_0c: 0,
        exp_low,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 1000,
        life: 900,
        field_27: 500,
        mana: 450,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 100,
        map_y: 100,
        state_flags: 0x0001,
        bag_silver: 123_456,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "Hero".to_owned(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: rank_word,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

#[test]
fn f3_tab0_tab2_pet_actions_and_tab3_master_prentice_route_packets_and_screens() {
    let mut host = build_real_host(true);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    feed_s2c(&mut host, &sample_player_sync(1001, 55, 123_456, 3));
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 2907,
            value: 1,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 2861,
            value: i32::from_le_bytes(*b"HoLy"),
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 2908,
            value: 2,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 2865,
            value: i32::from_le_bytes(*b"PhuH"),
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 2912,
            value: 0,
        }),
    );
    let mp_root = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
    feed_s2c(
        &mut host,
        &ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::FullTree {
            words: "Cu".to_owned(),
            root_name: "SuPhu".to_owned(),
            root: Box::new(mp_root),
        })),
    );
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    host.set_f3_marriage_enabled(true);
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let draw_f3 = host.draw_list(now_ms, &metrics);
        for label in ["Sư đồ", "Kết hôn"] {
            assert!(
                draw_f3.texts().any(|t| t.text.as_ref() == label),
                "BtnInfoPad_3/4 must render untruncated label '{label}'"
            );
        }
        assert!(
            f3.tree
                .find("AttributePad2")
                .and_then(|id| f3.tree.widget(id))
                .is_none_or(|w| w.flags.contains(WidgetFlags::HIDDEN)),
            "AttributePad2 starts hidden"
        );
        let attr_pad = f3
            .tree
            .widget(f3.tree.find("AttributePad").unwrap())
            .unwrap();
        let open_attr2 = f3
            .tree
            .widget(f3.tree.find("btnOpenAttr2").unwrap())
            .unwrap();
        let close_attr2 = f3
            .tree
            .widget(f3.tree.find("btnCloseAttr2").unwrap())
            .unwrap();
        assert_eq!(open_attr2.parent, Some(attr_pad.id));
        assert_eq!(close_attr2.parent, Some(attr_pad.id));
        assert!(
            open_attr2.absolute.x >= attr_pad.absolute.x + 140,
            "btnOpenAttr2 must anchor relative to AttributePad"
        );
        assert!(!open_attr2.flags.contains(WidgetFlags::HIDDEN));
        assert!(close_attr2.flags.contains(WidgetFlags::HIDDEN));
    }

    // Open and close AttributePad2 via btnOpenAttr2 / btnCloseAttr2 mutually exclusively,
    // verifying TextAttrs2 dummy placeholder ("111"/"1111") does not render.
    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "btnOpenAttr2", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let pad2 = f3
            .tree
            .widget(f3.tree.find("AttributePad2").unwrap())
            .unwrap();
        let open_btn = f3
            .tree
            .widget(f3.tree.find("btnOpenAttr2").unwrap())
            .unwrap();
        let close_btn = f3
            .tree
            .widget(f3.tree.find("btnCloseAttr2").unwrap())
            .unwrap();
        assert!(
            !pad2.flags.contains(WidgetFlags::HIDDEN),
            "AttributePad2 must open"
        );
        assert!(
            open_btn.flags.contains(WidgetFlags::HIDDEN),
            "btnOpenAttr2 must hide when open"
        );
        assert!(
            !close_btn.flags.contains(WidgetFlags::HIDDEN),
            "btnCloseAttr2 must show when open"
        );
        let draw_open = host.draw_list(now_ms, &metrics);
        assert!(
            !draw_open
                .texts()
                .any(|t| t.text.contains("1111") || t.text.as_ref() == "111"),
            "TextAttrs2 dummy 111/1111 must be stripped"
        );
    }
    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "btnCloseAttr2",
        &mut now_ms,
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let pad2 = f3
            .tree
            .widget(f3.tree.find("AttributePad2").unwrap())
            .unwrap();
        let open_btn = f3
            .tree
            .widget(f3.tree.find("btnOpenAttr2").unwrap())
            .unwrap();
        let close_btn = f3
            .tree
            .widget(f3.tree.find("btnCloseAttr2").unwrap())
            .unwrap();
        assert!(
            pad2.flags.contains(WidgetFlags::HIDDEN),
            "AttributePad2 must close"
        );
        assert!(
            !open_btn.flags.contains(WidgetFlags::HIDDEN),
            "btnOpenAttr2 must show when closed"
        );
        assert!(
            close_btn.flags.contains(WidgetFlags::HIDDEN),
            "btnCloseAttr2 must hide when closed"
        );
    }

    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "btnLeftPearl", &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH),
        "btnLeftPearl must open KUiLeftPearlMain"
    );
    click_widget(&mut host, LEGACY_LEFT_PEARL_MAIN_HASH, "close", &mut now_ms);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH),
        "close button must close KUiLeftPearlMain"
    );

    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "LevelUpFairBtn",
        &mut now_ms,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FAIR_HASH),
        "LevelUpFairBtn must open KUiFair"
    );
    click_widget(&mut host, LEGACY_FAIR_HASH, "btnClose", &mut now_ms);

    // Below next_exp: LevelUpBtn must NOT emit C2S 0x26/0x06.
    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "LevelUpBtn", &mut now_ms);
    let pre_lvl_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !pre_lvl_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n)) if n.sub_opcode == 0x06
        )),
        "LevelUpBtn below next_exp must not emit C2S 0x26/0x06"
    );
    // Above next_exp and level < 99, LevelUpBtn must emit C2S 0x26/0x06.
    let enough_exp = host
        .world_session()
        .unwrap()
        .local_next_level_exp()
        .expect("next_exp for Lv.55") as u32
        + 100;
    feed_s2c(&mut host, &sample_player_sync(1001, 55, enough_exp, 3));
    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "LevelUpBtn", &mut now_ms);
    let lvl_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        lvl_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
                if *n == C2sNotify::new(0x06, 0)
        )),
        "LevelUpBtn with exp >= next_exp && level < 99 must emit C2S 0x26/0x06, got {lvl_pkts:?}"
    );
    let f3_root = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("F3 is open")
        .root;
    let draw_lvl = host.draw_list(now_ms, &metrics);
    assert!(
        !draw_lvl.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.widget == f3_root && q.key == SpriteKey::SOLID
                && matches!(q.tint, [20, 24, 34, 232] | [136, 172, 152, 255])
        )),
        "F3 must emit no synthetic level-up banner boxes"
    );

    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "BtnInfoPad_2", &mut now_ms);
    let pet_btn_centers = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let list_rect = f3
            .tree
            .widget(f3.tree.find("TabPage_2_listPet").unwrap())
            .unwrap()
            .absolute;
        let rects = jx2_ui::item_screen::f3_tab2_pet_button_rects(f3);
        assert_eq!(rects.len(), 7, "Tab 2 must expose 7 pet action buttons");
        ((list_rect.x + 20, list_rect.y + 24), rects)
    };
    click_point(
        &mut host,
        pet_btn_centers.0 .0,
        pet_btn_centers.0 .1,
        &mut now_ms,
    );
    for btn_idx in [2usize, 5, 6, 4, 0] {
        let pt = pet_btn_centers.1[btn_idx].2.center();
        click_point(&mut host, pt.x, pt.y, &mut now_ms);
    }
    let pet_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(pet_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::pet_lock(1)
    )));
    assert!(pet_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::pet_call(1)
    )));
    assert!(pet_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::pet_summon_or_rest(1)
    )));
    assert!(pet_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::pet_auxiliary(1)
    )));
    assert!(pet_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::pet_dismiss(1)
    )));

    // Button 1 ("Luyện sách") must open KUiPetBook (Collection Follower tab).
    let pet_book_pt = pet_btn_centers.1[1].2.center();
    click_point(&mut host, pet_book_pt.x, pet_book_pt.y, &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH),
        "Tab 2 button 1 (Luyện sách) must open Collection / KUiPetBook"
    );
    let draw_pet_book = host.draw_list(now_ms, &metrics);
    assert!(
        draw_pet_book
            .texts()
            .any(|t| t.text.contains("Category: Thú nuôi") && !t.text.contains("Entries 0")),
        "KUiPetBook must open on Follower category with real PAK entries"
    );
    assert!(
        draw_pet_book
            .texts()
            .any(|t| t.text.contains("Tables: total=") && t.text.contains("owned=")),
        "KUiPetBook must render Exhibit_txtTips synced table summary"
    );
    assert!(
        draw_pet_book.texts().any(|t| t.text.starts_with("Item #")),
        "KUiPetBook must render Exhibit_listContents_List rows"
    );
    assert!(
        !draw_pet_book.texts().any(|t| {
            t.text.contains("< Prev")
                || t.text.contains("Next >")
                || t.text.contains("Collect (0x64)")
        }),
        "KUiPetBook must not render synthetic draw_screen_overlay output"
    );
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnClose",
        &mut now_ms,
    );

    let rename_pt = pet_btn_centers.1[3].2.center();
    click_point(&mut host, rename_pt.x, rename_pt.y, &mut now_ms);
    for _ in 0..8 {
        now_ms += 5;
        host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::Backspace,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
    }
    for ch in "TieuHo".chars() {
        now_ms += 5;
        host.handle_input(&InputEvent::CharReceived(ch), now_ms, &metrics);
    }
    now_ms += 5;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Enter,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let rename_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        rename_pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::OnNotifyString(pkt) if pkt.text == "TieuHo")),
        "Tab 2 Rename must emit C2S 0x63 pet_rename, got {rename_pkts:?}"
    );

    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "BtnInfoPad_3", &mut now_ms);
    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_BtnCreateTask",
        &mut now_ms,
    );
    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_EditMasterWords",
        &mut now_ms,
    );
    for ch in "NewWords".chars() {
        now_ms += 5;
        host.handle_input(&InputEvent::CharReceived(ch), now_ms, &metrics);
    }
    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_BtnConfirmChangeWords",
        &mut now_ms,
    );
    let mp_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(mp_pkts.iter().any(|p| matches!(
        p,
        ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(n))
            if *n == C2sNotify::master_prentice_create_task()
    )));
    assert!(
        mp_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::MasterPrentice(C2sMasterPrentice::ChangeWords { words }) if words == "NewWords"
        )),
        "BtnConfirmChangeWords must send C2S 0x57/0x06 with edited words, got {mp_pkts:?}"
    );
}

#[test]
fn f4_weight_and_low_yinpiao_render_on_primary_bag_only() {
    let mut host = build_real_host(false);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    let player_id = 2001;
    feed_s2c(&mut host, &sample_player_sync(player_id, 42, 0, 0));

    let (k1, k2) = {
        let session = host.world_session().unwrap();
        let cat = session.item_catalog().unwrap();
        let mut found = Vec::new();
        'outer: for genre in 0..=2u8 {
            for detail in 0..=20u8 {
                for particular in 1..=80u16 {
                    let key = ItemKey {
                        genre,
                        detail,
                        particular,
                    };
                    if cat.get(key).and_then(|t| t.weight()).is_some_and(|w| w > 0) {
                        found.push(key);
                        if found.len() == 2 {
                            break 'outer;
                        }
                    }
                }
            }
        }
        assert_eq!(found.len(), 2, "must find 2 weighted templates");
        (found[0], found[1])
    };

    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            6001,
            k1.genre,
            k1.detail,
            k1.particular,
            2,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            6002,
            k2.genre,
            k2.detail,
            k2.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        ))),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![(0x59, 77), (0x5a, 0)],
        }),
    );

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    click_widget(&mut host, LEGACY_F4_INVENTORY_HASH, "BtnExBag", &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "extension bag must be open alongside primary bag"
    );

    let expected_weight = {
        let session = host.world_session().unwrap();
        let cat = session.item_catalog().unwrap();
        let view = session.inventory().unwrap().room_view(ROOM_BAG).unwrap();
        let mut seen = HashSet::new();
        let mut total: i64 = 0;
        for placed in view.cells.iter().flatten() {
            if !seen.insert(placed.item.id) {
                continue;
            }
            let unit = i64::from(
                cat.get(placed.item.key)
                    .and_then(|t| t.weight())
                    .unwrap_or(0),
            );
            let qty = i64::from(placed.item.quantity().map_or(1, |q| q.get()));
            total += unit * qty;
        }
        assert!(total > 0);
        total.to_string()
    };

    let draw = host.draw_list(now_ms, &metrics);
    assert_eq!(
        draw.texts()
            .filter(|t| t.text.as_ref() == expected_weight)
            .count(),
        1,
        "TxtWeight ({expected_weight}) must draw once on primary 0x4b7593bb only"
    );
    assert_eq!(
        draw.texts()
            .filter(|t| t.text.as_ref() == "Tiền Xu: 77")
            .count(),
        1,
        "txtLowYinPiao ('Tiền Xu: 77') must draw once on primary 0x4b7593bb only"
    );
}

#[test]
fn role_status_hud_wires_rank_and_level_exp_table() {
    let mut host = build_real_host(false);
    let metrics = FixedMetrics { per_char: 7 };

    feed_s2c(&mut host, &sample_player_sync(2001, 42, 98_765, 7));
    host.tick_with(100, &metrics);

    let hud = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
        .expect("role status HUD open");
    let rank_label = hud
        .tree
        .widget(hud.tree.find("BtnRank").unwrap())
        .unwrap()
        .props
        .get_text("$Label");
    let exp_label = hud
        .tree
        .widget(hud.tree.find("Ico-Exp").unwrap())
        .unwrap()
        .props
        .get_text("$Label");
    assert_eq!(rank_label.as_deref(), Some("7"));
    assert_eq!(exp_label.as_deref(), Some("0"));

    let exp_id = hud.tree.find("Exp").unwrap();
    let draw = host.draw_list(100, &metrics);
    let exp_mask = draw
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Quad(q) if q.widget == exp_id && q.key == SpriteKey::SOLID => Some(q),
            _ => None,
        })
        .expect("Exp mask quad emitted");
    assert!(exp_mask.dst.width > 0 && exp_mask.dst.width < 120);
}

#[test]
fn meridian_left_pearl_parade_item_and_collection_work_across_real_and_synthetic_hosts() {
    // 1. Real PAK layouts: Meridian (J), LeftPearl (0x6b..0x6d), ParadeItem (0x3a), Collection frame.
    let mut host = build_real_host(true);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    host.apply_shortcut_ini(
        "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F11\", \"\", \"Open([[paradeitem]])\")\n1=AddCommand(\"F12\", \"\", \"Open([[collection]])\")\n2=AddCommand(\"F9\", \"\", \"Open([[leftpearl]])\")\n3=AddCommand(\"J\", \"\", \"Open([[meridian]])\")\n4=AddCommand(\"F8\", \"\", \"Open([[leftpearlfilter]])\")\n5=AddCommand(\"F7\", \"\", \"Open([[leftpearlbag]])\")\n",
    )
    .expect("shortcut ini");

    feed_s2c(&mut host, &sample_player_sync(3001, 60, 10_000, 1));
    feed_s2c(
        &mut host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: 9002,
            kind: 5,
            ..S2cNpcNormalSync::default()
        })),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            8001,
            0,
            122,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_PEARL_BAG, 0, 0),
        ))),
    );
    for (task_id, value) in [(2933u32, 5i32), (2934, 250), (2947, 4)] {
        feed_s2c(
            &mut host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(4, 2, [0x03; 1024]))),
    );
    host.tick(now_ms);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::KeyJ,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let meridian = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_MERIDIAN_HASH)
        .expect("Meridian PAK screen is open");
    let widget_id = |name: &str| {
        meridian
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("missing Meridian widget {name}"))
    };
    for (name, class) in [
        ("WndTitle", WndClass::WndText),
        ("m_txtQiHaiTitle", WndClass::WndText),
        ("m_txtQiHai", WndClass::WndText),
        ("m_txtZhenQiTitle", WndClass::WndText),
        ("m_txtZhenQi", WndClass::WndText),
        ("m_txtOpreatingDesc", WndClass::WndText),
        ("m_btnNodes", WndClass::WndButton),
        ("Main", WndClass::WndImage),
        ("m_imgQiHaiBg", WndClass::WndImage),
        ("m_imgZhenQiBg", WndClass::WndImage),
        ("m_imgJingJieBg", WndClass::WndImage),
        ("m_imgBgNodes", WndClass::WndImage),
        ("m_imgBgLevels", WndClass::WndImage),
        ("m_imgMeridianLevels", WndClass::WndImage),
    ] {
        assert_eq!(
            meridian.tree.widget(widget_id(name)).unwrap().class,
            class,
            "{name}"
        );
    }
    assert!(meridian
        .tree
        .widget(widget_id("_Connections"))
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    let draw_meridian = host.draw_list(now_ms, &metrics);
    for (background, title, value) in [
        ("m_imgQiHaiBg", "m_txtQiHaiTitle", "m_txtQiHai"),
        ("m_imgZhenQiBg", "m_txtZhenQiTitle", "m_txtZhenQi"),
    ] {
        let background_id = widget_id(background);
        let image_position = draw_meridian.items.iter().position(|item| matches!(
            item, DrawItem::Quad(q) if q.widget == background_id && q.key != SpriteKey::SOLID
        )).unwrap_or_else(|| panic!("{background} did not render a sprite"));
        for name in [title, value] {
            let id = widget_id(name);
            let text_position = draw_meridian
                .items
                .iter()
                .position(|item| {
                    matches!(
                        item, DrawItem::Text(t) if t.widget == id
                    )
                })
                .unwrap_or_else(|| panic!("{name} did not render text"));
            assert!(
                image_position < text_position,
                "{background} must render before {name}"
            );
        }
    }
    assert!(draw_meridian
        .texts()
        .any(|t| { t.widget == widget_id("WndTitle") && t.text.starts_with("Meridian Lv.5:") }));
    let summary = draw_meridian
        .texts()
        .find(|t| t.widget == widget_id("m_txtOpreatingDesc") && t.text.contains("Tables: levels="))
        .expect("Meridian PAK description renders the table summary");
    for fragment in [
        "Node #",
        "active_nodes=1",
        "Select channel/node to inspect meridian progress",
    ] {
        assert!(
            summary.text.contains(fragment),
            "missing {fragment} in {}",
            summary.text
        );
    }
    for zero_fragment in ["levels=0", "types=0", "nodes=0", "conns=0"] {
        assert!(
            !summary.text.contains(zero_fragment),
            "Meridian real-PAK tables must be non-zero, got: {}",
            summary.text
        );
    }
    assert!(
        !draw_meridian.texts().any(|t| {
            t.widget == meridian.root && (t.text.starts_with("Meridian Lv.") || t.text.starts_with("Tables: levels="))
        }) && !draw_meridian.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.widget == meridian.root && q.key == SpriteKey::SOLID
                && matches!(q.tint, [18, 22, 32, 236] | [116, 168, 142, 255] | [24, 30, 42, 220] | [90, 128, 112, 255])
        )),
        "Meridian must emit no synthetic overlay text or boxes"
    );
    click_widget(&mut host, LEGACY_MERIDIAN_HASH, "BtnClose", &mut now_ms);

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F9,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH));
    let (title_id, main_root) = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH)
            .unwrap();
        let title_id = s.tree.find("WndTitle").expect("WndTitle on LeftPearlMain");
        let desc_id = s
            .tree
            .find("peral_describe")
            .expect("peral_describe on LeftPearlMain");
        let desc_w = s.tree.widget(desc_id).unwrap();
        assert_eq!(
            desc_w.props.get_i32("ScrollOffsetX"),
            Some(0),
            "peral_describe ScrollOffsetX must reset to 0"
        );
        assert_eq!(
            desc_w.props.get_bool("MultiLine"),
            Some(true),
            "peral_describe MultiLine must be enabled"
        );
        (title_id, s.root)
    };
    let draw_lp = host.draw_list(now_ms, &metrics);
    assert!(
        draw_lp.texts().any(|t| t.widget == title_id
            && (t.text.contains("Left Pearl") || t.text.contains("C2S 0x6b"))),
        "WndTitle must render synced title + status"
    );
    let lp_tables_cmd = draw_lp
        .texts()
        .find(|t| t.text.contains("Tables: pearls="))
        .expect("LeftPearl table summary rendered via PAK widgets");
    let lp_tables = lp_tables_cmd.text.to_string();
    assert!(
        lp_tables.contains("Tables: pearls=") && !lp_tables.contains("pearls=0"),
        "LeftPearl summary must render non-zero pearls count, got: {lp_tables}"
    );
    for fragment in ["suit=", "attr=", "quench=", "cap ", "disasm=", "wl="] {
        assert!(
            lp_tables.contains(fragment),
            "missing {fragment} in LeftPearl summary: {lp_tables}"
        );
    }
    assert!(
        !lp_tables.contains("suit=none ") && !lp_tables.contains("attr=none "),
        "LeftPearl suit/attr rules must resolve from ProgressionCatalog, got: {lp_tables}"
    );
    assert!(
        !lp_tables.contains("blob=") && lp_tables.contains("C2S 0x6b"),
        "peral_describe must not render blob= and must keep status_banner, got: {lp_tables}"
    );
    let desc_cmd = draw_lp
        .texts()
        .find(|cmd| {
            host.shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH)
                .and_then(|s| s.tree.find("peral_describe"))
                == Some(cmd.widget)
        })
        .expect("peral_describe emits UiTextCmd");
    assert!(
        !desc_cmd.rect.intersect(&desc_cmd.scissor).is_empty(),
        "peral_describe UiTextCmd must intersect its scissor: rect={:?} scissor={:?}",
        desc_cmd.rect,
        desc_cmd.scissor
    );
    assert!(
        !draw_lp.texts().any(|t| {
            t.widget == main_root
                && (t.text.contains("Tables: pearls=") || t.text.starts_with("Pearl #"))
        }) && !draw_lp.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q)
                if q.widget == main_root
                    && q.key == SpriteKey::SOLID
                    && (q.tint == [20, 24, 34, 240] || q.tint == [28, 34, 48, 220])
        )),
        "LeftPearlMain must emit zero synthetic draw_screen_overlay quads or root texts"
    );
    for btn in [
        "pearl_identify",
        "pearl_quench",
        "pearl_disassembly",
        "close",
    ] {
        click_widget(&mut host, LEGACY_LEFT_PEARL_MAIN_HASH, btn, &mut now_ms);
    }
    let lp_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(lp_pkts
        .iter()
        .any(|p| matches!(p, ClientPacket::IdentifyLeftPearl(x) if x.item_id == 8001)));
    assert!(lp_pkts
        .iter()
        .any(|p| matches!(p, ClientPacket::QuenchLeftPearl(x) if x.item_id == 8001)));
    assert!(lp_pkts
        .iter()
        .any(|p| matches!(p, ClientPacket::DisassembleLeftPearl(x) if x.item_ids == vec![8001])));
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LEFT_PEARL_MAIN_HASH),
        "close on LeftPearlMain closes only LeftPearlMain"
    );

    // Open LeftPearlBag via Open([[leftpearlbag]]) and verify txtTitle / txtRoomCount sync.
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F7,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH));
    let draw_bag = host.draw_list(now_ms, &metrics);
    assert!(draw_bag
        .texts()
        .any(|t| t.text.as_ref() == "Left Pearl Bag"));
    assert!(draw_bag
        .texts()
        .any(|t| t.text.contains("Tables: pearls=") && !t.text.contains("blob=")));

    // Clicking btnFilterWnd on LeftPearlBag opens 0x17b7_46ac alongside LeftPearlBag.
    click_widget(
        &mut host,
        LEGACY_LEFT_PEARL_BAG_HASH,
        "btnFilterWnd",
        &mut now_ms,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH),
        "btnFilterWnd must open KUiLeftPearlBagFilter (0x17b7_46ac)"
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH),
        "opening LeftPearlFilter must NOT close LeftPearlBag"
    );

    // Filter level/suit selection updates checked state and bag summary; btnReset clears it.
    click_widget(
        &mut host,
        LEGACY_LEFT_PEARL_FILTER_HASH,
        "btnLevel1",
        &mut now_ms,
    );
    click_widget(
        &mut host,
        LEGACY_LEFT_PEARL_FILTER_HASH,
        "btnSuit1",
        &mut now_ms,
    );
    {
        let f = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH)
            .unwrap();
        let lvl1 = f.tree.widget(f.tree.find("btnLevel1").unwrap()).unwrap();
        let suit1 = f.tree.widget(f.tree.find("btnSuit1").unwrap()).unwrap();
        assert!(lvl1.flags.contains(WidgetFlags::CHECKED));
        assert!(suit1.flags.contains(WidgetFlags::CHECKED));
    }
    let draw_bag_filtered = host.draw_list(now_ms, &metrics);
    assert!(draw_bag_filtered
        .texts()
        .any(|t| t.text.contains("level=1") && t.text.contains("suit=1")));

    click_widget(
        &mut host,
        LEGACY_LEFT_PEARL_FILTER_HASH,
        "btnReset",
        &mut now_ms,
    );
    {
        let f = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH)
            .unwrap();
        let lvl1 = f.tree.widget(f.tree.find("btnLevel1").unwrap()).unwrap();
        let suit1 = f.tree.widget(f.tree.find("btnSuit1").unwrap()).unwrap();
        assert!(!lvl1.flags.contains(WidgetFlags::CHECKED));
        assert!(!suit1.flags.contains(WidgetFlags::CHECKED));
    }
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH));

    // Opening "leftpearlfilter" toggles only Filter without closing Bag.
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F8,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH));
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F8,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH));
    // Toggle LeftPearlBag closed while leaving Filter unaffected.
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F7,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_BAG_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_LEFT_PEARL_FILTER_HASH));

    assert!(host
        .world_session_mut()
        .unwrap()
        .sim
        .world
        .select_entity_by_dw_id(9002));
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F11,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_PARADE_ITEM_HASH));
    let parade_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(parade_pkts
        .iter()
        .any(|p| matches!(p, ClientPacket::ViewEquip(v) if v.target_npc_id == 9002)));
    click_widget(&mut host, LEGACY_PARADE_ITEM_HASH, "eft", &mut now_ms);
    {
        let parade = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARADE_ITEM_HASH)
            .expect("ParadeItem screen open");
        let role_img = parade
            .tree
            .widget(parade.tree.find("RoleImg").expect("RoleImg widget"))
            .unwrap();
        assert_eq!(
            role_img.props.get_text("_PreviewYaw").as_deref(),
            Some("7"),
            "ParadeItem [eft] must turn left to _PreviewYaw 7"
        );
    }
    click_widget(&mut host, LEGACY_PARADE_ITEM_HASH, "left", &mut now_ms);
    {
        let parade = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARADE_ITEM_HASH)
            .expect("ParadeItem screen open");
        let role_img = parade
            .tree
            .widget(parade.tree.find("RoleImg").expect("RoleImg widget"))
            .unwrap();
        assert_eq!(role_img.props.get_text("_PreviewYaw").as_deref(), Some("0"));
        let head = parade
            .tree
            .widget(parade.tree.find("head").expect("head widget"))
            .unwrap();
        assert_eq!(head.class, jx2_ui::WndClass::WndObjectBox);
        let name = parade
            .tree
            .widget(parade.tree.find("Name").expect("Name widget"))
            .unwrap();
        assert_eq!(name.class, jx2_ui::WndClass::WndText);
    }
    let draw_parade_right = host.draw_list(now_ms, &metrics);
    assert!(!draw_parade_right.texts().any(|t| t.text.contains("blob=")));
    assert!(!draw_parade_right
        .texts()
        .any(|t| t.text.contains("Target #9002:")));
    click_widget(&mut host, LEGACY_PARADE_ITEM_HASH, "Close", &mut now_ms);

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F12,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH));
    // Verify real-PAK widgets/classes and synced state on composed 0xb223_21f7.
    {
        let frame = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH)
            .expect("composed collection frame open");
        let list = frame
            .tree
            .widget(
                frame
                    .tree
                    .find("Exhibit_listContents_List")
                    .expect("Exhibit_listContents_List widget"),
            )
            .unwrap();
        assert_eq!(list.class, jx2_ui::WndClass::WndList);
        let matrix = frame
            .tree
            .widget(
                frame
                    .tree
                    .find("Exhibit_objItemRooms")
                    .expect("Exhibit_objItemRooms widget"),
            )
            .unwrap();
        assert_eq!(matrix.class, jx2_ui::WndClass::WndObjectMatrix);
        let object_box = frame
            .tree
            .widget(
                frame
                    .tree
                    .find("Collect_objItem")
                    .expect("Collect_objItem widget"),
            )
            .unwrap();
        assert_eq!(object_box.class, jx2_ui::WndClass::WndObjectBox);
    }
    // Verify real-PAK coat.txt GroupName & coat_enchants_convert.txt counts.
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnType_0",
        &mut now_ms,
    );
    let draw_coat = host.draw_list(now_ms, &metrics);
    let coat_title = draw_coat
        .texts()
        .find(|t| t.text.contains("Category: "))
        .expect("Collection txtTitle rendered")
        .text
        .clone();
    assert!(
        coat_title.contains("Category: Ngoại trang") && coat_title.contains("Page 0"),
        "txtTitle must render active category and page, got: {coat_title}"
    );
    let coat_tables = draw_coat
        .texts()
        .find(|t| t.text.contains("Tables: total="))
        .expect("Collection table summary rendered")
        .text
        .clone();
    for zero_frag in ["total=0", "enchants=0", "converts=0"] {
        assert!(
            !coat_tables.contains(zero_frag),
            "Collection real-PAK counts must be non-zero, got: {coat_tables}"
        );
    }
    assert!(
        draw_coat.texts().any(|t| t.text.contains("Thiên Âm Trang")),
        "coat.txt must parse GroupName 'Thiên Âm Trang', not BodyType '1'"
    );
    assert!(
        draw_coat.texts().any(|t| t.text.starts_with("Item #")),
        "Exhibit_listContents_List must render real PAK entry rows"
    );
    assert!(
        !draw_coat.texts().any(|t| {
            t.text.contains("< Prev")
                || t.text.contains("Next >")
                || t.text.contains("Collect (0x64)")
        }),
        "Collection screen must not render synthetic draw_screen_overlay output"
    );
    // Explicit btnType_3 ("Trang sức") selects Ornament (ornament.txt -> "Tinh Hải Linh"), not +1 cycling.
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnType_3",
        &mut now_ms,
    );
    let draw_ornament = host.draw_list(now_ms, &metrics);
    assert!(
        draw_ornament
            .texts()
            .any(|t| t.text.contains("Category: Trang sức"))
            && draw_ornament
                .texts()
                .any(|t| t.text.contains("Tinh Hải Linh")),
        "btnType_3 must select Ornament ('Tinh Hải Linh') explicitly"
    );
    // Explicit btnPage_1 (click uncovered left edge before overlapping btnPage_2 at x=231) selects Page 1.
    let page1_pt = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH)
            .unwrap();
        let rect = s
            .tree
            .widget(s.tree.find("btnPage_1").unwrap())
            .unwrap()
            .absolute;
        (rect.x + 8, rect.center().y)
    };
    click_point(&mut host, page1_pt.0, page1_pt.1, &mut now_ms);
    let draw_page1 = host.draw_list(now_ms, &metrics);
    assert!(
        draw_page1.texts().any(|t| t.text.contains("Page 1")),
        "btnPage_1 must select Page 1 explicitly"
    );
    // Real PAK btnScrollDown advances selected entry from Item #1 to Item #2.
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnScrollDown",
        &mut now_ms,
    );
    let draw_scrolled = host.draw_list(now_ms, &metrics);
    assert!(
        draw_scrolled.texts().any(|t| t.text.contains("Item #2:")),
        "btnScrollDown on real 0xb22321f7 must render Item #2"
    );
    assert!(
        !draw_scrolled.texts().any(|t| {
            t.text.contains("< Prev")
                || t.text.contains("Next >")
                || t.text.contains("Collect (0x64)")
        }),
        "btnScrollDown redraw must have zero synthetic draw_screen_overlay output"
    );
    // Real PAK Exhibit_btnConfirm emits C2S 0x64 for scrolled Ornament #2 on Page 1.
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "Exhibit_btnConfirm",
        &mut now_ms,
    );
    let collect_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        collect_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::CollectionOper(op)
                if op.mode == 3 && op.target_id == 2 && op.sub_cmd == C2sCollectionOper::SUB_WITHDRAW
        )),
        "Exhibit_btnConfirm on 0xb22321f7 must emit C2S 0x64 withdraw for scrolled Ornament #2 on Page 1, got {collect_pkts:?}"
    );
    let draw_confirmed = host.draw_list(now_ms, &metrics);
    assert!(
        draw_confirmed
            .texts()
            .any(|t| { t.text.contains("Tables: total=") && t.text.contains("target=#2") }),
        "Exhibit_txtTips must render table summary plus confirm status_banner"
    );
    // Click btnPage_3: CollectPanel becomes visible and ExhibitPanel hides.
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnPage_3",
        &mut now_ms,
    );
    {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_COLLECTION_FRAME_HASH)
            .unwrap();
        let item_name_id = s
            .tree
            .find("Collect_txtItemNameValue")
            .expect("Collect_txtItemNameValue widget");
        let rect = s.tree.widget(item_name_id).unwrap().absolute;
        assert!(
            rect.width > 0 && rect.height > 0,
            "Collect_txtItemNameValue must have non-zero bounds, got {rect:?}"
        );
        let obj_box_id = s
            .tree
            .find("Collect_objItem")
            .expect("Collect_objItem widget");
        assert_eq!(
            s.tree.object_box_slot(obj_box_id),
            Some(1),
            "Collect_objItem must carry selected_entry_idx slot"
        );
    }
    let draw_collect = host.draw_list(now_ms, &metrics);
    assert!(
        draw_collect
            .texts()
            .any(|t| t.text.contains("Tinh Hải Linh") && t.text.contains("[Owned]")),
        "Collect_txtItemNameValue must render selected entry name and ownership"
    );
    assert!(
        draw_collect.texts().any(|t| t.text.contains("ID #2")),
        "Collect_txtEffectValue must render selected entry ID/category detail"
    );
    assert!(
        draw_collect.texts().any(|t| t.text.contains("target=#2")),
        "Collect_txtTip must render status_banner synced text"
    );
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "Collect_btnConfirm",
        &mut now_ms,
    );
    let collect_page3_pkts = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        collect_page3_pkts.iter().any(|p| matches!(
            p,
            ClientPacket::CollectionOper(op)
                if op.mode == 3 && op.target_id == 2 && op.sub_cmd == C2sCollectionOper::SUB_COLLECT
        )),
        "Collect_btnConfirm must emit C2S 0x64 collect subcommand on page 3, got {collect_page3_pkts:?}"
    );
    click_widget(
        &mut host,
        LEGACY_COLLECTION_FRAME_HASH,
        "btnClose",
        &mut now_ms,
    );
    host.disconnect_active_sessions();

    // 2. Synthetic fallback host (empty VFS: all .txt tables hit FileNotFound and fall back gracefully).
    let empty_vfs = Arc::new(VirtualFileSystem::new(
        Path::new("."),
        FindFileMode::PakFirst,
    ));
    let sim = WorldSimulation::new(real_vfs()).expect("sim");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut syn_host = ScreenHost::new(VIEWPORT, shell);
    syn_host
        .attach_world_items(session, &empty_vfs, None)
        .expect("attach empty vfs");
    syn_host.set_world_vfs(Arc::clone(&empty_vfs));
    syn_host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F12\", \"\", \"Open([[collection]])\")\n1=AddCommand(\"J\", \"\", \"Open([[meridian]])\")\n",
        )
        .expect("shortcut ini");
    syn_host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::KeyJ,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(syn_host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == MERIDIAN_PANEL_HASH));
    click_widget(
        &mut syn_host,
        MERIDIAN_PANEL_HASH,
        "BtnTypeNext",
        &mut now_ms,
    );
    click_widget(
        &mut syn_host,
        MERIDIAN_PANEL_HASH,
        "BtnNodeNext",
        &mut now_ms,
    );
    click_widget(&mut syn_host, MERIDIAN_PANEL_HASH, "BtnClose", &mut now_ms);

    syn_host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F12,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(syn_host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == COLLECTION_PANEL_HASH));
    let draw_syn = syn_host.draw_list(now_ms, &metrics);
    assert!(
        draw_syn
            .texts()
            .any(|t| t.text.contains("Category: Ngoại trang") && t.text.contains("Page 0")),
        "Fallback COLLECTION_PANEL_INI txtTitle must render synced category/page"
    );
    assert!(
        !draw_syn.texts().any(|t| {
            t.text.contains("< Prev")
                || t.text.contains("Next >")
                || t.text.contains("Collect (0x64)")
        }),
        "Fallback COLLECTION_PANEL_INI must not render synthetic draw_screen_overlay output"
    );
    {
        let s = syn_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == COLLECTION_PANEL_HASH)
            .unwrap();
        assert!(s.tree.find("txtTitle").is_some());
        assert!(s.tree.find("btnConfirm").is_some());
        assert!(s.tree.find("Exhibit_listContents_List").is_none());
        assert!(s.tree.find("Collect_txtItemNameValue").is_none());
    }
    click_widget(
        &mut syn_host,
        COLLECTION_PANEL_HASH,
        "btnConfirm",
        &mut now_ms,
    );
    let syn_pkts = syn_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(
        syn_pkts
            .iter()
            .any(|p| matches!(p, ClientPacket::CollectionOper(_))),
        "Collection btnConfirm must emit C2S 0x64 CollectionOper, got {syn_pkts:?}"
    );
}
