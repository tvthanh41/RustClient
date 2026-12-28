//! End-to-end seam tests for TASK-14-11-01:
//! - F3 / F3 Tab 3 / F4 / F4 Ext-Bag `BtnHelp` wiring (`Open([[help]])` -> `HelpUiState`).
//! - F4 `TxtWeight` appending local `attr[0x17]` max carry cap from `GameSession::max_carry_weight`.

use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemKey, ROOM_BAG};
use jx2_protocol::npc::S2cNpcTagValueSync;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, MasterPrenticeNode, ProtocolDispatcher, S2cItemSync, S2cMasterPrenticeSync,
    ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_role_status_widgets, open_legacy_sprite_source, prepare_legacy_role_status_layout,
    world_item_layouts, ScreenHost, LEGACY_ROLE_STATUS_HASH,
};
use jx2_ui::widgets::{button_spec, FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, prepare_legacy_f4_layout, DawnUiShell,
    LayoutLoader, OpenScreen, WidgetFlags, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
    LEGACY_F3_TAB1_BASE_INFO_HASH, LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH,
    LEGACY_F3_TAB4_MARRIAGE_HASH, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LEGACY_HELPER_HASH: u32 = 0xba19_49a7;
const VIEWPORT: (u32, u32) = (800, 600);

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

fn build_real_host() -> ScreenHost {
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
    docs.push(load_pak_layout(&paks, LEGACY_HELPER_HASH));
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

fn click_widget(host: &mut ScreenHost, hash: u32, name: &str, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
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
    let logical = (center.x as f32, center.y as f32);
    let physical = (f64::from(center.x), f64::from(center.y));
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

fn assert_help_button(screen: &OpenScreen, name: &str) {
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("missing widget {name}"));
    let widget = screen.tree.widget(id).unwrap();
    assert!(
        !widget.flags.contains(WidgetFlags::DISABLED),
        "{name} must not be DISABLED"
    );
    assert!(
        widget.flags.contains(WidgetFlags::INTERACTIVE),
        "{name} must be INTERACTIVE"
    );
    assert_eq!(
        button_spec(widget).and_then(|s| s.script_raw).as_deref(),
        Some("Open([[help]])"),
        "{name} must bind Open([[help]])"
    );
}

#[test]
fn f3_and_f4_btn_help_widgets_are_enabled_and_open_help_panel() {
    let mut host = build_real_host();
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    // Open F3 and verify its header BtnHelp.
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH),
        "F3 must open"
    );
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        assert_help_button(f3, "BtnHelp");
    }

    // Feed master/prentice tree so BtnInfoPad_3 is enabled, then switch to Tab 3.
    feed_s2c(
        &mut host,
        &ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::FullTree {
            words: String::new(),
            root_name: String::new(),
            root: Box::new(MasterPrenticeNode::new(
                MasterPrenticeNode::FLAG_ENABLED,
                true,
            )),
        })),
    );
    click_widget(&mut host, LEGACY_F3_FRAME_HASH, "BtnInfoPad_3", &mut now_ms);
    {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        assert_help_button(f3, "TabPage_3_BtnHelp");
    }

    // Open F4 and verify its BtnHelp.
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "F4 must open"
    );
    {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .unwrap();
        assert_help_button(f4, "BtnHelp");
    }

    // Open F4 Ext-Bag and verify its BtnHelp.
    click_widget(&mut host, LEGACY_F4_INVENTORY_HASH, "BtnExBag", &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "F4 Ext-Bag must open"
    );
    {
        let ext_bag = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
            .unwrap();
        assert_help_button(ext_bag, "BtnHelp");
    }

    // Click F4 BtnHelp through ScreenHost::handle_input and assert HelpUiState opens.
    click_widget(&mut host, LEGACY_F4_INVENTORY_HASH, "BtnHelp", &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_HELPER_HASH),
        "clicking F4 BtnHelp must open the help panel"
    );
}

#[test]
fn f4_txt_weight_appends_attr_0x17_max_carry_cap_when_positive() {
    let mut host = build_real_host();
    let metrics = FixedMetrics { per_char: 7 };
    let now_ms = 100;

    let npc_id = 1001u32;
    feed_s2c(&mut host, &sample_player_sync(npc_id, 55, 123_456, 3));
    assert!(
        host.world_session()
            .unwrap()
            .max_carry_weight()
            .is_none_or(|weight| weight <= 0),
        "attr[0x17] must start unset/0"
    );

    let weighted_key = {
        let session = host.world_session().unwrap();
        let cat = session.item_catalog().unwrap();
        let mut found = None;
        'outer: for genre in 0..=2u8 {
            for detail in 0..=20u8 {
                for particular in 1..=80u16 {
                    let key = ItemKey {
                        genre,
                        detail,
                        particular,
                    };
                    if cat.get(key).and_then(|t| t.weight()).is_some_and(|w| w > 0) {
                        found = Some(key);
                        break 'outer;
                    }
                }
            }
        }
        found.expect("must find a weighted item template")
    };
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            6001,
            weighted_key.genre,
            weighted_key.detail,
            weighted_key.particular,
            2,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let mut click_ms = now_ms + 10;
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "BtnExBag",
        &mut click_ms,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "extension bag must be open alongside primary bag"
    );

    let carry_weight = {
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
                    .unwrap_or(0)
                    .max(0),
            );
            let qty = i64::from(placed.item.quantity().map_or(1, |q| q.get()));
            total += unit * qty;
        }
        assert!(total > 0, "carry_weight must be positive");
        total
    };

    let weight_widget_id = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
        .unwrap()
        .tree
        .find("TxtWeight")
        .expect("TxtWeight widget on primary F4");

    let expected_bare = carry_weight.to_string();
    let draw = host.draw_list(click_ms, &metrics);
    let weight_cmds: Vec<_> = draw
        .texts()
        .filter(|t| t.widget == weight_widget_id)
        .collect();
    assert_eq!(
        weight_cmds.len(),
        1,
        "TxtWeight must draw exactly once on primary F4"
    );
    assert_eq!(
        weight_cmds[0].text.as_ref(),
        expected_bare.as_str(),
        "TxtWeight must render bare carry_weight when attr[0x17] is unset/0"
    );
    assert_eq!(
        draw.texts()
            .filter(|t| t.text.as_ref() == expected_bare)
            .count(),
        1,
        "TxtWeight ({expected_bare}) must draw once on primary F4 only"
    );

    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id,
            pairs: vec![(0x40, 240)],
        }),
    );
    assert_eq!(
        host.world_session().unwrap().max_carry_weight(),
        Some(240),
        "tag 0x40 must sync local attr[0x17]"
    );
    let expected_capped = format!("{carry_weight}/240");
    let draw = host.draw_list(click_ms + 10, &metrics);
    let weight_cmds: Vec<_> = draw
        .texts()
        .filter(|t| t.widget == weight_widget_id)
        .collect();
    assert_eq!(
        weight_cmds.len(),
        1,
        "TxtWeight must draw exactly once on primary F4"
    );
    assert_eq!(
        weight_cmds[0].text.as_ref(),
        expected_capped.as_str(),
        "TxtWeight must append max carry cap when attr[0x17] > 0"
    );
    assert_eq!(
        draw.texts()
            .filter(|t| t.text.as_ref() == expected_capped)
            .count(),
        1,
        "TxtWeight ({expected_capped}) must draw once on primary F4 only"
    );

    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id,
            pairs: vec![(0x40, 0)],
        }),
    );
    let draw = host.draw_list(click_ms + 20, &metrics);
    let weight_cmds: Vec<_> = draw
        .texts()
        .filter(|t| t.widget == weight_widget_id)
        .collect();
    assert_eq!(
        weight_cmds.len(),
        1,
        "TxtWeight must draw exactly once on primary F4"
    );
    assert_eq!(
        weight_cmds[0].text.as_ref(),
        expected_bare.as_str(),
        "TxtWeight must revert to bare carry_weight when attr[0x17] is 0"
    );
    assert_eq!(
        draw.texts()
            .filter(|t| t.text.as_ref() == expected_bare)
            .count(),
        1,
        "TxtWeight ({expected_bare}) must draw once on primary F4 only"
    );
}
