use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{
    GameSession, ItemProtectionError, ItemProtectionOp, ItemProtectionOutcome,
    ItemProtectionRequest,
};
use jx2_item::{
    EquipRequirements, InventoryLocation, ItemKey, ROOM_BAG, ROOM_EQUIP, ROOM_STORAGE,
    ROOM_SWAP_SCRATCH,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sItemLockOp, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemCountSync, S2cItemMoved,
    S2cItemRemove, S2cItemSync, S2cNpcTagValueSync, S2cOpenSaleSync, S2cOpenStoreBoxSync,
    ServerPacket,
};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::render::UiSpriteAtlas;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, RectI, SpriteKey, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;
use panel_backdrop::assert_panel_backdrop;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const VIEWPORT: (u32, u32) = (1024, 768);

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn encode_outbound(host: &mut ScreenHost) -> Vec<Vec<u8>> {
    let mut dispatcher = ProtocolDispatcher::new();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    session
        .drain_outbound_packets()
        .iter()
        .map(|pkt| dispatcher.encode_c2s(pkt).unwrap().to_vec())
        .collect()
}

fn key_down(code: KeyCode) -> InputEvent {
    InputEvent::KeyDown {
        code,
        is_repeat: false,
    }
}

fn left_down(x: f32, y: f32) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: (x, y),
    }
}

fn left_up(x: f32, y: f32) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: (x, y),
    }
}

#[test]
fn f4_drag_into_f3_uses_the_live_controller() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let mut sync_pkt = S2cItemSync::new(
        101,
        weapon.genre,
        weapon.detail,
        weapon.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    sync_pkt.cur_durability = 40;
    sync_pkt.max_durability = 40;
    feed_s2c(&mut host, &ServerPacket::ItemSync(Box::new(sync_pkt)));

    // 1. Non-repeat F4 then F3 open F4_INVENTORY_HASH and F3_EQUIPMENT_HASH, each frames() + 1.
    let frames_before_f4 = host.shell().frames();
    let f4_res = host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    assert_eq!(host.shell().frames(), frames_before_f4 + 1);

    let frames_before_f3 = host.shell().frames();
    let f3_res = host.handle_input(&key_down(KeyCode::F3), 20, &metrics);
    assert_eq!(f3_res.opened, Some(F3_EQUIPMENT_HASH));
    assert_eq!(host.shell().frames(), frames_before_f3 + 1);

    assert_panel_backdrop(&host, 20, &metrics, F3_EQUIPMENT_HASH, "Equipment");
    assert_panel_backdrop(&host, 20, &metrics, F4_INVENTORY_HASH, "Inventory");
    let draw_1 = host.draw_list(20, &metrics);
    assert!(draw_1.texts().any(|t| t.text.contains("Inventory")));
    assert!(draw_1.texts().any(|t| t.text.contains("Equipment")));
    let bag_4_11 = RectI::new(132, 342, 22, 22);
    let slot_2_rect = RectI::new(306, 78, 52, 30);
    let slot_2_center = slot_2_rect.center();
    let equip_drop = left_up(slot_2_center.x as f32, slot_2_center.y as f32);
    let slot_2_quad_count =
        |draw: &jx2_ui::DrawList| draw.quads().filter(|q| q.dst == slot_2_rect).count();
    let weapon_icon = SpriteKey::from_path(r"\project-ui\icons\weapon.spr", 0);
    assert!(draw_1
        .quads()
        .any(|q| q.dst == bag_4_11 && q.key == weapon_icon));
    let mut atlas = UiSpriteAtlas::new(64);
    assert!(host.fill_sprite_atlas(&mut atlas, &draw_1).unwrap());
    assert_eq!(atlas.entry(weapon_icon).unwrap().width, 12);
    assert_eq!(
        slot_2_quad_count(&draw_1),
        1,
        "empty slot 2 must draw its background"
    );
    assert!(
        draw_1.quads().any(|q| q.dst == slot_2_rect
            && q.key == SpriteKey::SOLID
            && q.tint == [9, 16, 27, 255]),
        "empty slot 2 must have an opaque solid fill"
    );

    // 2. Ordinary handle_input drag (133, 343) -> (37, 79) emits [0x25, 2, 4, 11, 2, 0, 0].
    let _ = host.handle_input(&left_down(133.0, 343.0), 30, &metrics);
    let _ = host.handle_input(&left_up(37.0, 79.0), 40, &metrics);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 2, 4, 11, 2, 0, 0]]
    );
    let bag_0_0 = RectI::new(36, 78, 22, 22);
    let draw_before_bag_move = host.draw_list(40, &metrics);
    assert!(draw_before_bag_move.quads().any(|q| q.dst == bag_4_11));
    assert!(!draw_before_bag_move.quads().any(|q| q.dst == bag_0_0));

    feed_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(101, ItemGridCoord::new(ROOM_BAG, 0, 0))),
    );
    let draw_after_bag_move = host.draw_list(50, &metrics);
    assert!(!draw_after_bag_move.quads().any(|q| q.dst == bag_4_11));
    assert!(draw_after_bag_move.quads().any(|q| q.dst == bag_0_0));

    // 3. Drag to EquipSlot2 with either unknown or met requirements.
    let _ = host.handle_input(&left_down(37.0, 79.0), 60, &metrics);
    let _ = host.handle_input(&equip_drop, 70, &metrics);
    assert!(encode_outbound(&mut host).is_empty());

    let _ = host.handle_input_with_equip_requirements(
        &left_down(37.0, 79.0),
        80,
        &metrics,
        EquipRequirements::Met,
    );
    let _ = host.handle_input_with_equip_requirements(
        &equip_drop,
        90,
        &metrics,
        EquipRequirements::Met,
    );
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 2, 0, 0, 1, 0, 2]]
    );

    let draw_before_equip = host.draw_list(90, &metrics);
    assert!(draw_before_equip.quads().any(|q| q.dst == bag_0_0));
    assert_eq!(slot_2_quad_count(&draw_before_equip), 1);

    feed_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(101, ItemGridCoord::new(ROOM_EQUIP, 0, 2))),
    );
    let draw_after_equip = host.draw_list(100, &metrics);
    assert!(!draw_after_equip.quads().any(|q| q.dst == bag_0_0));
    assert_eq!(slot_2_quad_count(&draw_after_equip), 2);
    assert!(draw_after_equip
        .quads()
        .any(|q| q.dst == slot_2_rect && q.key == weapon_icon));

    // 4. Fresh world shell with F4, F3, and modal SYSTEM_MENU_HASH open blocks drag even with Met.
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut modal_shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(modal_shell.open(F4_INVENTORY_HASH));
    assert!(modal_shell.open(F3_EQUIPMENT_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = ScreenHost::new(VIEWPORT, modal_shell);
    modal_host
        .attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");

    let mut modal_sync = S2cItemSync::new(
        101,
        weapon.genre,
        weapon.detail,
        weapon.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    modal_sync.cur_durability = 40;
    modal_sync.max_durability = 40;
    feed_s2c(
        &mut modal_host,
        &ServerPacket::ItemSync(Box::new(modal_sync)),
    );

    let _ = modal_host.handle_input_with_equip_requirements(
        &left_down(133.0, 343.0),
        10,
        &metrics,
        EquipRequirements::Met,
    );
    let _ = modal_host.handle_input_with_equip_requirements(
        &equip_drop,
        20,
        &metrics,
        EquipRequirements::Met,
    );

    assert_eq!(
        modal_host.shell().screens().last().map(|s| s.hash),
        Some(SYSTEM_MENU_HASH)
    );
    assert!(encode_outbound(&mut modal_host).is_empty());
    assert_panel_backdrop(&modal_host, 20, &metrics, SYSTEM_MENU_HASH, "SYSTEM MENU");
    let modal_draw = modal_host.draw_list(20, &metrics);
    assert!(modal_draw.quads().any(|q| q.dst == bag_4_11));
    assert_eq!(slot_2_quad_count(&modal_draw), 1);
}

fn feed_player_normal_sync(host: &mut ScreenHost, player_id: u32, level: u8, sex: u8, route: u8) {
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex,
            figure: 1,
            level,
            camp: route,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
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
            name: format!("Player{player_id}"),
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
        })),
    );
    // Drain any initial handshake/ready packet emitted upon S2C 0x23.
    let _ = encode_outbound(host);
}

fn drag_bag_4_11_to_equip_slot_2(host: &mut ScreenHost, metrics: &FixedMetrics) {
    let _ = host.handle_input(&key_down(KeyCode::F4), 10, metrics);
    let _ = host.handle_input(&key_down(KeyCode::F3), 20, metrics);
    let slot_2_center = RectI::new(306, 78, 52, 30).center();
    let _ = host.handle_input(&left_down(133.0, 343.0), 30, metrics);
    let _ = host.handle_input(
        &left_up(slot_2_center.x as f32, slot_2_center.y as f32),
        40,
        metrics,
    );
}

fn sync_bag_item(host: &mut ScreenHost, item_id: u32, key: ItemKey, bit_flags: u32) {
    let mut sync_pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 4, 11),
    );
    sync_pkt.bit_flags = bit_flags;
    sync_pkt.cur_durability = 40;
    sync_pkt.max_durability = 40;
    feed_s2c(host, &ServerPacket::ItemSync(Box::new(sync_pkt)));
}

#[test]
fn handle_input_equip_met_with_deferred_unknowns_dispatches_c2s_0x25() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    feed_player_normal_sync(&mut host, 1, 99, u8::from(RoleSex::Male), 2);
    sync_bag_item(
        &mut host,
        101,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        1,
    );

    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .evaluate_equip_requirements_detailed(101, jx2_item::EquipmentSlot::new(2)),
        (EquipRequirements::Met, None)
    );
    drag_bag_4_11_to_equip_slot_2(&mut host, &metrics);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 2, 4, 11, 1, 0, 2]]
    );
}

#[test]
fn handle_input_equip_unmet_unidentified_and_weapon_mask_emit_zero_packets() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let weapon = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };

    // Unidentified item (bit_flags = 0) -> Unmet, zero packets.
    let mut unidentified_host = world_host(&vfs);
    feed_player_normal_sync(&mut unidentified_host, 1, 80, u8::from(RoleSex::Male), 1);
    sync_bag_item(&mut unidentified_host, 101, weapon, 0);
    drag_bag_4_11_to_equip_slot_2(&mut unidentified_host, &metrics);
    assert!(encode_outbound(&mut unidentified_host).is_empty());

    // Wrong allowed_weapon_mask (S2C 0x34 tag 0x48 = 0x0002 excludes detail = 0) -> Unmet, zero packets.
    let mut mask_host = world_host(&vfs);
    feed_player_normal_sync(&mut mask_host, 1, 80, u8::from(RoleSex::Male), 1);
    feed_s2c(
        &mut mask_host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1,
            pairs: vec![(0x48, 0x0002)],
        }),
    );
    sync_bag_item(&mut mask_host, 101, weapon, 1);
    drag_bag_4_11_to_equip_slot_2(&mut mask_host, &metrics);
    assert!(encode_outbound(&mut mask_host).is_empty());
}

#[test]
fn handle_input_equip_unknown_before_s2c_0x23_and_unknown_template_fail_closed() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };

    // Before S2C 0x23 arrives -> Unknown, fail-closed zero packets.
    let mut pre_sync_host = world_host(&vfs);
    sync_bag_item(
        &mut pre_sync_host,
        101,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        1,
    );
    drag_bag_4_11_to_equip_slot_2(&mut pre_sync_host, &metrics);
    assert!(encode_outbound(&mut pre_sync_host).is_empty());

    // Unknown template key -> Unknown, fail-closed zero packets.
    let mut unknown_tpl_host = world_host(&vfs);
    feed_player_normal_sync(&mut unknown_tpl_host, 1, 80, u8::from(RoleSex::Male), 1);
    sync_bag_item(
        &mut unknown_tpl_host,
        101,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 65000,
        },
        1,
    );
    drag_bag_4_11_to_equip_slot_2(&mut unknown_tpl_host, &metrics);
    assert!(encode_outbound(&mut unknown_tpl_host).is_empty());
}

#[test]
fn f4_protection_display_follows_server_confirmation() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    sync_bag_item(
        &mut host,
        101,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        1,
    );
    let f4_res = host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));

    let protection_text = |host: &ScreenHost| -> Option<String> {
        let draw = host.draw_list(20, &metrics);
        let found = draw
            .texts()
            .find(|t| t.text.as_ref() == "Protection on" || t.text.as_ref() == "Protection off")
            .map(|t| t.text.to_string());
        found
    };

    assert_eq!(protection_text(&host), None);
    assert!(encode_outbound(&mut host).is_empty());

    let steps: [([u8; 6], Option<&str>); 9] = [
        ([0x32, 0x2b, 0x01, 0x00, 0x00, 0x00], None),
        ([0x32, 0x2b, 0x01, 0x00, 0x01, 0x00], Some("Protection on")),
        ([0x32, 0x2b, 0x01, 0x00, 0x00, 0x00], Some("Protection on")),
        ([0x32, 0x2b, 0x07, 0x00, 0x00, 0x00], Some("Protection on")),
        ([0x32, 0x2b, 0x05, 0x00, 0x01, 0x00], Some("Protection off")),
        ([0x32, 0x2b, 0x0e, 0x00, 0x01, 0x00], Some("Protection on")),
        ([0x32, 0x2b, 0x05, 0x00, 0x00, 0x00], Some("Protection on")),
        ([0x32, 0x2b, 0x00, 0x00, 0x00, 0x00], Some("Protection off")),
        ([0x32, 0x2b, 0x00, 0x00, 0x01, 0x00], Some("Protection on")),
    ];

    for (idx, (frame, expected)) in steps.iter().enumerate() {
        assert!(
            host.world_session_mut().unwrap().feed_network_frame(frame),
            "frame {idx} must apply"
        );
        assert_eq!(
            protection_text(&host).as_deref(),
            *expected,
            "unexpected protection status after frame {idx}"
        );
        assert!(
            encode_outbound(&mut host).is_empty(),
            "unexpected outbound packet after frame {idx}"
        );
        if idx == 0 {
            let item = host
                .world_session_mut()
                .unwrap()
                .inventory()
                .unwrap()
                .item(101)
                .expect("item 101 must remain after 01 00 00 00 rejection");
            assert_eq!(item.location.room, ROOM_BAG);
            assert_eq!((item.location.x, item.location.y), (4, 11));
        }
    }

    let item = host
        .world_session_mut()
        .unwrap()
        .inventory()
        .unwrap()
        .item(101)
        .expect("item 101 must remain before item session reset");
    assert_eq!(item.location.room, ROOM_BAG);
    assert_eq!((item.location.x, item.location.y), (4, 11));

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x20, 0x00, 0x00, 0x00, 0x00]));
    assert_eq!(protection_text(&host), None);
    assert!(encode_outbound(&mut host).is_empty());
}

fn sync_u2_sort_item(
    host: &mut ScreenHost,
    item_id: u32,
    key: ItemKey,
    coord: ItemGridCoord,
    cur: u16,
    max: u16,
) {
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.cur_durability = cur;
    pkt.max_durability = max;
    feed_s2c(host, &ServerPacket::ItemSync(Box::new(pkt)));
}

fn sync_u2_sort_fixture(host: &mut ScreenHost) {
    let equip_a = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let equip_b = ItemKey {
        genre: 0,
        detail: 100,
        particular: 1,
    };
    let stack_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    sync_u2_sort_item(
        host,
        100,
        equip_a,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
        40,
        40,
    );
    sync_u2_sort_item(
        host,
        101,
        equip_a,
        ItemGridCoord::new(ROOM_BAG, 3, 0),
        40,
        40,
    );
    sync_u2_sort_item(
        host,
        102,
        equip_b,
        ItemGridCoord::new(ROOM_BAG, 1, 0),
        40,
        40,
    );
    sync_u2_sort_item(
        host,
        103,
        stack_key,
        ItemGridCoord::new(ROOM_BAG, 4, 0),
        5,
        999,
    );
    sync_u2_sort_item(
        host,
        104,
        stack_key,
        ItemGridCoord::new(ROOM_BAG, 2, 0),
        7,
        999,
    );
    sync_u2_sort_item(
        host,
        105,
        stack_key,
        ItemGridCoord::new(ROOM_BAG, 2, 1),
        3,
        999,
    );
}

fn find_drawn_text_center(
    host: &ScreenHost,
    now_ms: u32,
    metrics: &FixedMetrics,
    label: &str,
) -> (f32, f32) {
    let draw = host.draw_list(now_ms, metrics);
    let rect = draw
        .texts()
        .filter(|t| t.text.as_ref() == label)
        .last()
        .unwrap_or_else(|| panic!("missing drawn label {label:?}"))
        .rect;
    let center = rect.center();
    (center.x as f32, center.y as f32)
}

fn click_point(host: &mut ScreenHost, pt: (f32, f32), now_ms: u32, metrics: &FixedMetrics) {
    let _ = host.handle_input(&left_down(pt.0, pt.1), now_ms, metrics);
    let _ = host.handle_input(&left_up(pt.0, pt.1), now_ms + 5, metrics);
}

#[test]
fn f4_sort_waits_for_authoritative_placements() {
    const F4_SORT_CONFIRM_MODAL_HASH: u32 = 0x4A58_3525;

    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    sync_u2_sort_fixture(&mut host);
    // Unrelated storage item used to verify non-matching S2cItemMoved does not advance Move 1.
    sync_u2_sort_item(
        &mut host,
        200,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        ItemGridCoord::new(ROOM_STORAGE, 0, 0),
        40,
        40,
    );

    let f4_res = host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    let sort_pt = find_drawn_text_center(&host, 20, &metrics, "Sort");

    // 1a. Click Sort -> modal opens with 0 outbound packets; Cancel / Escape emit 0 packets.
    click_point(&mut host, sort_pt, 30, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH));
    assert!(encode_outbound(&mut host).is_empty());

    let cancel_pt = find_drawn_text_center(&host, 40, &metrics, "Cancel");
    click_point(&mut host, cancel_pt, 50, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH));
    assert!(encode_outbound(&mut host).is_empty());

    click_point(&mut host, sort_pt, 60, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH));
    let esc_modal = host.handle_input(&key_down(KeyCode::Escape), 70, &metrics);
    assert_eq!(esc_modal.closed, Some(F4_SORT_CONFIRM_MODAL_HASH));
    assert!(encode_outbound(&mut host).is_empty());

    // 1b. Reopen and click Confirm -> emits Move 1 (`101 -> (2, 1, 0)`).
    click_point(&mut host, sort_pt, 80, &metrics);
    let confirm_pt = find_drawn_text_center(&host, 90, &metrics, "Confirm");
    click_point(&mut host, confirm_pt, 100, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH));
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 0x02, 0x03, 0x00, 0x02, 0x01, 0x00]]
    );

    // 2. Unrelated S2cItemMoved leaves Move 1 pending and queues 0 outbound packets.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(
            200,
            ItemGridCoord::new(ROOM_STORAGE, 1, 0),
        )),
    );
    assert!(host.world_session_mut().unwrap().is_bag_sort_active());
    assert!(encode_outbound(&mut host).is_empty());
    {
        let session = host.world_session_mut().unwrap();
        assert!(!session.request_item_move(
            100,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 0,
                y: 1,
            },
            jx2_item::EquipRequirements::Unknown,
        ));
        assert!(!session.request_item_split(103, 1));
    }
    assert!(encode_outbound(&mut host).is_empty());

    // 3. S2C 1a parks 102 in scratch 0x21 (0, 0) with 0 outbound; S2C 1b confirms swap and queues Move 2.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x65, 0x00, 0x00, 0x00, 0x02, 0x01, 0x00, 0x00]));
    {
        let inv = host.world_session_mut().unwrap().inventory().unwrap();
        assert_eq!(
            inv.item(101).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0
            }
        );
        assert_eq!(
            inv.item(102).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_SWAP_SCRATCH,
                x: 0,
                y: 0
            }
        );
    }
    assert!(encode_outbound(&mut host).is_empty());
    {
        let session = host.world_session_mut().unwrap();
        assert!(!session.request_item_move(
            100,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 0,
                y: 1,
            },
            jx2_item::EquipRequirements::Unknown,
        ));
        assert!(!session.request_item_split(103, 1));
    }
    assert!(encode_outbound(&mut host).is_empty());

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x66, 0x00, 0x00, 0x00, 0x02, 0x03, 0x00, 0x00]));
    {
        let inv = host.world_session_mut().unwrap().inventory().unwrap();
        assert_eq!(
            inv.item(101).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0
            }
        );
        assert_eq!(
            inv.item(102).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 3,
                y: 0
            }
        );
    }
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 0x02, 0x03, 0x00, 0x02, 0x02, 0x00]]
    );

    // 4. Complete Move 2, Move 3 (identical stacks preserve counts 5 and 7, dynamic skip of entry 4), and Move 4.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x66, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00, 0x00]));
    assert!(encode_outbound(&mut host).is_empty());
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x68, 0x00, 0x00, 0x00, 0x02, 0x03, 0x00, 0x00]));
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 0x02, 0x04, 0x00, 0x02, 0x03, 0x00]]
    );

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x67, 0x00, 0x00, 0x00, 0x02, 0x03, 0x00, 0x00]));
    assert!(encode_outbound(&mut host).is_empty());
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x68, 0x00, 0x00, 0x00, 0x02, 0x04, 0x00, 0x00]));
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 0x02, 0x02, 0x01, 0x02, 0x00, 0x01]]
    );

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x33, 0x0b, 0x69, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0x00]));
    assert!(encode_outbound(&mut host).is_empty());
    {
        let session = host.world_session_mut().unwrap();
        assert!(!session.is_bag_sort_active());
        let inv = session.inventory().unwrap();
        assert!(inv
            .room_view(ROOM_SWAP_SCRATCH)
            .unwrap()
            .cells
            .iter()
            .all(Option::is_none));
        let expect = [
            (100u32, (0u8, 0u8), None),
            (101, (1, 0), None),
            (102, (2, 0), None),
            (103, (3, 0), Some(5u16)),
            (104, (4, 0), Some(7)),
            (105, (0, 1), Some(3)),
        ];
        for (id, (x, y), qty) in expect {
            let placed = inv.item(id).unwrap();
            assert_eq!(
                placed.location,
                jx2_item::InventoryLocation {
                    room: ROOM_BAG,
                    x,
                    y
                }
            );
            assert_eq!(placed.item.quantity().map(std::num::NonZeroU16::get), qty);
        }
    }

    // 5. S2C 0x32/0x16 skip-and-continue + S2C 0x32/0x20 mid-run reset + BOX_STATE_ACTIVE_LOCK_GATE.
    let mut reject_host = world_host(&vfs);
    sync_u2_sort_fixture(&mut reject_host);
    let _ = reject_host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    let sort_pt = find_drawn_text_center(&reject_host, 20, &metrics, "Sort");
    click_point(&mut reject_host, sort_pt, 30, &metrics);
    let confirm_pt = find_drawn_text_center(&reject_host, 40, &metrics, "Confirm");
    click_point(&mut reject_host, confirm_pt, 50, &metrics);
    assert_eq!(
        encode_outbound(&mut reject_host),
        vec![vec![0x25, 0x02, 0x03, 0x00, 0x02, 0x01, 0x00]]
    );

    assert!(reject_host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x16, 0x00, 0x00, 0x00, 0x00]));
    {
        let inv = reject_host
            .world_session_mut()
            .unwrap()
            .inventory()
            .unwrap();
        assert_eq!(
            inv.item(101).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 3,
                y: 0
            }
        );
        assert_eq!(
            inv.item(102).unwrap().location,
            jx2_item::InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0
            }
        );
    }
    assert_eq!(
        encode_outbound(&mut reject_host),
        vec![vec![0x25, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00]]
    );

    assert!(reject_host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x20, 0x00, 0x00, 0x00, 0x00]));
    assert!(!reject_host
        .world_session_mut()
        .unwrap()
        .is_bag_sort_active());
    assert!(encode_outbound(&mut reject_host).is_empty());
    assert!(reject_host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x16, 0x00, 0x00, 0x00, 0x00]));
    assert!(encode_outbound(&mut reject_host).is_empty());

    // Lock gate (BOX_STATE_ACTIVE_LOCK_GATE = 0x0001) blocks sorting before planning.
    let mut locked_host = world_host(&vfs);
    sync_u2_sort_fixture(&mut locked_host);
    feed_s2c(
        &mut locked_host,
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0001 }),
    );
    let _ = locked_host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    let sort_pt = find_drawn_text_center(&locked_host, 20, &metrics, "Sort");
    click_point(&mut locked_host, sort_pt, 30, &metrics);
    let confirm_pt = find_drawn_text_center(&locked_host, 40, &metrics, "Confirm");
    click_point(&mut locked_host, confirm_pt, 50, &metrics);
    assert!(!locked_host
        .world_session_mut()
        .unwrap()
        .is_bag_sort_active());
    assert!(encode_outbound(&mut locked_host).is_empty());

    // A modal above F4 blocks clicking Sort.
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut modal_shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(modal_shell.open(F4_INVENTORY_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = ScreenHost::new(VIEWPORT, modal_shell);
    modal_host
        .attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach_world_items should succeed");
    sync_u2_sort_fixture(&mut modal_host);
    click_point(&mut modal_host, sort_pt, 10, &metrics);
    assert!(!modal_host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH));
    assert!(!modal_host.world_session_mut().unwrap().is_bag_sort_active());
    assert!(encode_outbound(&mut modal_host).is_empty());
}

fn type_ascii_chars(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FixedMetrics) {
    for ch in text.chars() {
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
        *now_ms += 5;
    }
}

fn expected_lock_op_frame(op: u8, md5_hex: &[u8; 32]) -> Vec<u8> {
    let mut frame = vec![0u8; 130];
    frame[0] = 0x54;
    frame[1] = op;
    frame[2..34].copy_from_slice(md5_hex);
    frame
}

fn modal_edit_center(host: &ScreenHost, modal_hash: u32, name: &str) -> (f32, f32) {
    let modal = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == modal_hash)
        .expect("modal must be open");
    let id = modal.tree.find(name).expect("edit widget must exist");
    let center = modal.tree.widget(id).unwrap().absolute.center();
    (center.x as f32, center.y as f32)
}

fn modal_edit_value(host: &ScreenHost, modal_hash: u32, name: &str) -> String {
    let modal = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == modal_hash)
        .expect("modal must be open");
    let id = modal.tree.find(name).expect("edit widget must exist");
    modal.edit_value(id)
}

fn modal_edit_state_text(host: &ScreenHost, modal_hash: u32) -> String {
    let modal = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == modal_hash)
        .expect("modal must be open");
    modal.edits().state().text()
}

fn assert_no_text_committed(res: &jx2_ui::ShellResult, context: &str) {
    assert!(
        !res.actions
            .iter()
            .any(|action| matches!(action, jx2_ui::UiAction::TextCommitted { .. })),
        "{context}: must not leak protection password via TextCommitted: {:?}",
        res.actions
    );
}

fn click_point_checked(
    host: &mut ScreenHost,
    pt: (f32, f32),
    now_ms: u32,
    metrics: &FixedMetrics,
    context: &str,
) {
    let down_res = host.handle_input(&left_down(pt.0, pt.1), now_ms, metrics);
    assert_no_text_committed(&down_res, context);
    let up_res = host.handle_input(&left_up(pt.0, pt.1), now_ms + 5, metrics);
    assert_no_text_committed(&up_res, context);
}

#[test]
fn f4_protection_actions_wait_for_server_result() {
    const F4_PROTECTION_MODAL_HASH: u32 = 0x4A58_3526;
    const MD5_OK: &[u8; 32] = b"E10ADC3949BA59ABBE56E057F20F883E";
    const MD5_BAD: &[u8; 32] = b"52C69E3A57331081823331C4E69D3F2E";

    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    let f4_res = host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));

    let has_text = |host: &ScreenHost, now_ms: u32, expected: &str| -> bool {
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == expected)
    };
    let protection_indicator = |host: &ScreenHost, now_ms: u32| -> Option<String> {
        host.draw_list(now_ms, &metrics)
            .texts()
            .find(|t| t.text.as_ref() == "Protection on" || t.text.as_ref() == "Protection off")
            .map(|t| t.text.to_string())
    };
    let modal_open = |host: &ScreenHost| -> bool {
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F4_PROTECTION_MODAL_HASH)
    };

    // Initial unconfigured state: indicator hidden, button shows "Lock".
    assert_eq!(protection_indicator(&host, 20), None);
    assert!(has_text(&host, 20, "Lock"));

    // 1. Open F4 unconfigured -> Lock modal opens with 0 outbound packets;
    //    local validation failures (short password, confirm mismatch) emit 0 packets;
    //    Cancel and Escape clear edits and emit 0 packets.
    let lock_pt = find_drawn_text_center(&host, 20, &metrics, "Lock");
    click_point(&mut host, lock_pt, 30, &metrics);
    assert!(modal_open(&host));
    assert!(encode_outbound(&mut host).is_empty());

    // Over-long password rejected at session boundary with 0 packets.
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .request_item_protection(ItemProtectionRequest::Unlock {
                password: "123456789",
            }),
        Err(ItemProtectionError::InvalidPasswordLength)
    );
    assert!(encode_outbound(&mut host).is_empty());

    // Short password ("12") in Lock mode -> local error, modal stays open, 0 packets.
    let mut now_ms = 40;
    let pw_pt = modal_edit_center(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword");
    let cfg_pt = modal_edit_center(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm");
    click_point_checked(&mut host, pw_pt, now_ms, &metrics, "focus password");
    now_ms += 10;
    type_ascii_chars(&mut host, "12", &mut now_ms, &metrics);
    let enter_pw_res = host.handle_input(&key_down(KeyCode::Enter), now_ms, &metrics);
    assert_no_text_committed(&enter_pw_res, "Enter in InputProtectPassword");
    now_ms += 5;
    click_point_checked(
        &mut host,
        cfg_pt,
        now_ms,
        &metrics,
        "field switch to confirm",
    );
    now_ms += 10;
    type_ascii_chars(&mut host, "12", &mut now_ms, &metrics);
    let enter_cfg_res = host.handle_input(&key_down(KeyCode::Enter), now_ms, &metrics);
    assert_no_text_committed(&enter_cfg_res, "Enter in InputProtectConfirm");
    now_ms += 5;
    let confirm_pt = find_drawn_text_center(&host, now_ms, &metrics, "Confirm");
    click_point_checked(&mut host, confirm_pt, now_ms + 5, &metrics, "Confirm error");
    now_ms += 20;
    assert!(modal_open(&host));
    assert!(encode_outbound(&mut host).is_empty());
    assert!(has_text(&host, now_ms, "Password must be 3 to 8 bytes"));

    // Cancel clears edits and closes modal with 0 packets.
    click_point_checked(&mut host, pw_pt, now_ms, &metrics, "refocus before Cancel");
    now_ms += 10;
    let cancel_pt = find_drawn_text_center(&host, now_ms, &metrics, "Cancel");
    click_point_checked(&mut host, cancel_pt, now_ms + 5, &metrics, "Cancel");
    now_ms += 20;
    assert!(!modal_open(&host));
    assert!(encode_outbound(&mut host).is_empty());

    // Reopen, test Confirm mismatch ("123456" / "654321"), then Escape clears edits & closes with 0 packets.
    click_point(&mut host, lock_pt, now_ms, &metrics);
    now_ms += 20;
    assert!(modal_open(&host));
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        ""
    );
    click_point_checked(
        &mut host,
        pw_pt,
        now_ms,
        &metrics,
        "focus password mismatch",
    );
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point_checked(&mut host, cfg_pt, now_ms, &metrics, "field switch mismatch");
    now_ms += 10;
    type_ascii_chars(&mut host, "654321", &mut now_ms, &metrics);
    // Password=1 masks drawn text.
    assert!(!has_text(&host, now_ms, "123456"));
    assert!(!has_text(&host, now_ms, "654321"));
    click_point_checked(
        &mut host,
        confirm_pt,
        now_ms + 5,
        &metrics,
        "Confirm mismatch",
    );
    now_ms += 20;
    assert!(modal_open(&host));
    assert!(encode_outbound(&mut host).is_empty());
    assert!(has_text(&host, now_ms, "Passwords do not match"));

    // Refocus confirm edit and press Escape directly -> closes in one Escape with 0 packets.
    click_point_checked(&mut host, cfg_pt, now_ms, &metrics, "refocus before Escape");
    now_ms += 10;
    let esc_res = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    assert_no_text_committed(&esc_res, "Escape");
    now_ms += 10;
    assert_eq!(esc_res.closed, Some(F4_PROTECTION_MODAL_HASH));
    assert!(!modal_open(&host));
    assert!(encode_outbound(&mut host).is_empty());

    // 2. Reopen in Lock mode, type "123456" + "123456", click Confirm -> exact 130-byte C2S 0x54 op=0x01,
    //    edits cleared immediately, duplicate Confirm emits 0 extra packets.
    click_point(&mut host, lock_pt, now_ms, &metrics);
    now_ms += 20;
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        ""
    );
    click_point_checked(&mut host, pw_pt, now_ms, &metrics, "focus password lock");
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point_checked(&mut host, cfg_pt, now_ms, &metrics, "field switch lock");
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point_checked(&mut host, confirm_pt, now_ms + 5, &metrics, "Confirm lock");
    now_ms += 20;

    let frames = encode_outbound(&mut host);
    assert_eq!(frames, vec![expected_lock_op_frame(0x01, MD5_OK)]);
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        ""
    );
    assert!(
        modal_edit_state_text(&host, F4_PROTECTION_MODAL_HASH).is_empty(),
        "EditInteraction::state must be empty after Lock submit"
    );
    assert_eq!(
        host.world_session_mut().unwrap().pending_item_protection(),
        Some(ItemProtectionOp::Enable)
    );
    assert!(has_text(&host, now_ms, "Request pending..."));

    // Verify Debug redacts both 64-byte fields on C2sItemLockOp.
    let decoded = ProtocolDispatcher::new().decode_c2s(&frames[0]).unwrap();
    let ClientPacket::ItemLockOp(ref lock_pkt) = decoded else {
        panic!("expected ClientPacket::ItemLockOp, got {decoded:?}");
    };
    assert_eq!(lock_pkt.operation, C2sItemLockOp::OP_SET_PASSWORD);
    let dbg = format!("{lock_pkt:?}");
    assert!(
        dbg.contains("<redacted>"),
        "Debug must redact fields: {dbg}"
    );
    assert!(
        !dbg.contains("E10ADC") && !dbg.contains("69, 49"),
        "Debug must not leak field bytes: {dbg}"
    );

    // Duplicate Confirm while pending emits 0 extra packets.
    click_point(&mut host, confirm_pt, now_ms + 5, &metrics);
    now_ms += 20;
    assert!(encode_outbound(&mut host).is_empty());
    assert_eq!(
        host.world_session_mut().unwrap().pending_item_protection(),
        Some(ItemProtectionOp::Enable)
    );

    // 3. Feed auxiliary kind=8 (retries=10): keeps Enable pending; duplicate Confirm still 0 packets.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x08, 0x00, 0x0a, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_retries(), Some(10));
        assert_eq!(
            session.pending_item_protection(),
            Some(ItemProtectionOp::Enable)
        );
    }
    click_point(&mut host, confirm_pt, now_ms + 5, &metrics);
    now_ms += 20;
    assert!(encode_outbound(&mut host).is_empty());

    // Feed kind=1, result=1 -> enabled=Some(true), "Protection on" visible, pending cleared, outcome shown.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x01, 0x00, 0x01, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(
            session.last_item_protection_outcome(),
            Some(ItemProtectionOutcome::Enabled)
        );
    }
    assert_eq!(
        protection_indicator(&host, now_ms).as_deref(),
        Some("Protection on")
    );
    assert!(has_text(&host, now_ms, "Protection enabled"));

    // Close modal via Escape before testing Unlock mode & already-configured rejection.
    let _ = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    now_ms += 20;
    assert!(!modal_open(&host));
    assert!(has_text(&host, now_ms, "Unlock"));

    // Also test Lock-rejected (already configured) at session boundary: enabled stays Some(true), unlocked=false.
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .request_item_protection(ItemProtectionRequest::Enable {
                password: "123456",
                confirm_password: "123456",
            }),
        Ok(())
    );
    assert_eq!(
        encode_outbound(&mut host),
        vec![expected_lock_op_frame(0x01, MD5_OK)]
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x01, 0x00, 0x00, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(
            session.last_item_protection_outcome(),
            Some(ItemProtectionOutcome::AlreadyConfigured)
        );
    }

    // 4. Reopen in Unlock mode -> submit wrong password "999999" -> exact C2S 0x54 op=0x06 MD5_BAD;
    //    feed [0x32, 0x2b, 0x06, 0x00, 0x00, 0x00] -> unlocked=false, retries=Some(9), retry allowed.
    let unlock_pt = find_drawn_text_center(&host, now_ms, &metrics, "Unlock");
    click_point(&mut host, unlock_pt, now_ms + 5, &metrics);
    now_ms += 20;
    assert!(modal_open(&host));
    assert!(!has_text(&host, now_ms, "Confirm:"));
    assert!(encode_outbound(&mut host).is_empty());

    click_point_checked(
        &mut host,
        pw_pt,
        now_ms,
        &metrics,
        "focus password unlock bad",
    );
    now_ms += 10;
    type_ascii_chars(&mut host, "999999", &mut now_ms, &metrics);
    click_point_checked(
        &mut host,
        confirm_pt,
        now_ms + 5,
        &metrics,
        "Confirm unlock bad",
    );
    now_ms += 20;
    assert_eq!(
        encode_outbound(&mut host),
        vec![expected_lock_op_frame(0x06, MD5_BAD)]
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert!(
        modal_edit_state_text(&host, F4_PROTECTION_MODAL_HASH).is_empty(),
        "EditInteraction::state must be empty after Unlock submit"
    );

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x06, 0x00, 0x00, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.item_protection_retries(), Some(9));
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(
            session.last_item_protection_outcome(),
            Some(ItemProtectionOutcome::WrongPassword {
                remaining_retries: Some(9),
            })
        );
    }
    assert!(has_text(&host, now_ms, "Wrong password (9 retries left)"));

    // 5. Submit correct password "123456" in Unlock mode -> exact C2S 0x54 op=0x06 MD5_OK;
    //    feed [0x32, 0x2b, 0x06, 0x00, 0x01, 0x00] -> enabled=Some(true), unlocked=true, outcome shown.
    click_point(&mut host, pw_pt, now_ms, &metrics);
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point(&mut host, confirm_pt, now_ms + 5, &metrics);
    now_ms += 20;
    assert_eq!(
        encode_outbound(&mut host),
        vec![expected_lock_op_frame(0x06, MD5_OK)]
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x06, 0x00, 0x01, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(session.item_protection_unlocked());
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(
            session.last_item_protection_outcome(),
            Some(ItemProtectionOutcome::Unlocked)
        );
    }
    assert_eq!(
        protection_indicator(&host, now_ms).as_deref(),
        Some("Protection on")
    );
    assert!(has_text(&host, now_ms, "Session unlocked"));

    // 6. Verify retry-limit-exceeded (0x06, 0x02) from retries=1 -> retries=Some(0), outcome shown.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x08, 0x00, 0x01, 0x00]));
    click_point(&mut host, pw_pt, now_ms, &metrics);
    now_ms += 10;
    type_ascii_chars(&mut host, "999999", &mut now_ms, &metrics);
    click_point(&mut host, confirm_pt, now_ms + 5, &metrics);
    now_ms += 20;
    assert_eq!(
        encode_outbound(&mut host),
        vec![expected_lock_op_frame(0x06, MD5_BAD)]
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x06, 0x00, 0x02, 0x00]));
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.item_protection_retries(), Some(0));
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(
            session.last_item_protection_outcome(),
            Some(ItemProtectionOutcome::RetryLimitExceeded)
        );
    }
    assert!(has_text(&host, now_ms, "Retry limit exceeded"));

    // 7. Initial login sync fixture (configured): (0, 1) then (8, 10) -> (Some(true), false, Some(10)).
    let mut login_host = world_host(&vfs);
    let _ = login_host.handle_input(&key_down(KeyCode::F4), 10, &metrics);
    assert!(login_host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x00, 0x00, 0x01, 0x00]));
    assert!(login_host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x08, 0x00, 0x0a, 0x00]));
    {
        let session = login_host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), Some(true));
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.item_protection_retries(), Some(10));
    }
    assert_eq!(
        protection_indicator(&login_host, 20).as_deref(),
        Some("Protection on")
    );
    assert!(has_text(&login_host, 20, "Unlock"));

    // 8. Type into modal, queue ItemLockOp, then feed ItemSessionReset (0x32/0x20) ->
    //    protection status/unlocked/retries/pending reset, queued ItemLockOp discarded, modal edits cleared.
    let _ = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    now_ms += 20;
    // Queue an op, then reset session before draining outbound packets; also open modal with typed text.
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x2b, 0x00, 0x00, 0x00, 0x00]));
    let lock_pt_after_reset = find_drawn_text_center(&host, now_ms, &metrics, "Lock");
    click_point(&mut host, lock_pt_after_reset, now_ms + 5, &metrics);
    now_ms += 20;
    click_point(&mut host, pw_pt, now_ms, &metrics);
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point(&mut host, cfg_pt, now_ms, &metrics);
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point(&mut host, confirm_pt, now_ms + 5, &metrics);
    now_ms += 20;
    // Also type residual draft before reset arrives.
    click_point(&mut host, pw_pt, now_ms, &metrics);
    now_ms += 10;
    type_ascii_chars(&mut host, "999", &mut now_ms, &metrics);

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 0x20, 0x00, 0x00, 0x00, 0x00]));
    host.tick(now_ms + 10);
    {
        let session = host.world_session_mut().unwrap();
        assert_eq!(session.item_protection_enabled(), None);
        assert!(!session.item_protection_unlocked());
        assert_eq!(session.item_protection_retries(), None);
        assert_eq!(session.pending_item_protection(), None);
        assert_eq!(session.last_item_protection_outcome(), None);
    }
    assert!(encode_outbound(&mut host).is_empty());
    assert_eq!(protection_indicator(&host, now_ms + 20), None);
    assert!(!modal_open(&host));

    // Reopening after reset has empty fields and Lock mode.
    let reopen_lock_pt = find_drawn_text_center(&host, now_ms + 20, &metrics, "Lock");
    click_point(&mut host, reopen_lock_pt, now_ms + 25, &metrics);
    now_ms += 30;
    assert!(modal_open(&host));
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        ""
    );
    assert!(encode_outbound(&mut host).is_empty());

    // 9. Owner change (PlayerNormalSync with a new player_id) closes and clears open protection modal.
    let esc_before_owner = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    assert_no_text_committed(&esc_before_owner, "Escape before owner change");
    now_ms += 10;
    assert!(!modal_open(&host));

    feed_player_normal_sync(&mut host, 1001, 50, u8::from(RoleSex::Male), 1);
    host.tick(now_ms);
    now_ms += 10;

    click_point(&mut host, reopen_lock_pt, now_ms, &metrics);
    now_ms += 10;
    assert!(modal_open(&host));
    click_point_checked(&mut host, pw_pt, now_ms, &metrics, "owner pw");
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    click_point_checked(&mut host, cfg_pt, now_ms, &metrics, "owner cfg");
    now_ms += 10;
    type_ascii_chars(&mut host, "123456", &mut now_ms, &metrics);
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        "123456"
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        "123456"
    );

    feed_player_normal_sync(&mut host, 1002, 50, u8::from(RoleSex::Male), 1);
    host.tick(now_ms);
    now_ms += 10;
    assert!(
        !modal_open(&host),
        "owner change must close open protection modal"
    );
    assert!(encode_outbound(&mut host).is_empty());

    click_point(&mut host, reopen_lock_pt, now_ms, &metrics);
    assert!(modal_open(&host));
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectPassword"),
        ""
    );
    assert_eq!(
        modal_edit_value(&host, F4_PROTECTION_MODAL_HASH, "InputProtectConfirm"),
        ""
    );
    assert!(
        modal_edit_state_text(&host, F4_PROTECTION_MODAL_HASH).is_empty(),
        "EditInteraction::state must be empty after owner change"
    );

    // 10. Modal above F4 blocks clicking F4 protection button.
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut modal_shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(modal_shell.open(F4_INVENTORY_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = ScreenHost::new(VIEWPORT, modal_shell);
    modal_host
        .attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach_world_items should succeed");
    click_point(&mut modal_host, reopen_lock_pt, 10, &metrics);
    assert!(!modal_open(&modal_host));
    assert!(encode_outbound(&mut modal_host).is_empty());
}

fn bag_cell_center(x: i32, y: i32) -> (f32, f32) {
    let center = RectI::new(36 + 24 * x, 78 + 24 * y, 22, 22).center();
    (center.x as f32, center.y as f32)
}

fn right_up(pt: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Right,
        logical: pt,
    }
}

fn assert_bag_item_state(
    host: &mut ScreenHost,
    item_id: u32,
    x: u8,
    y: u8,
    expected_count: Option<u16>,
) {
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    let inv = session.inventory().expect("inventory must be initialized");
    let placed = inv
        .item(item_id)
        .unwrap_or_else(|| panic!("expected item {item_id} in inventory"));
    assert_eq!(
        placed.location,
        InventoryLocation {
            room: ROOM_BAG,
            x,
            y,
        }
    );
    assert_eq!(
        placed.item.quantity().map(std::num::NonZeroU16::get),
        expected_count
    );
}

#[test]
fn f4_consumable_use_reconciles_server_inventory() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs);

    let consumable_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    let misc_key = ItemKey {
        genre: 2,
        detail: 1,
        particular: 1,
    };
    let equip_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };

    sync_u2_sort_item(
        &mut host,
        301,
        consumable_key,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
        3,
        999,
    );
    sync_u2_sort_item(
        &mut host,
        302,
        consumable_key,
        ItemGridCoord::new(ROOM_BAG, 1, 0),
        1,
        999,
    );
    sync_u2_sort_item(
        &mut host,
        303,
        misc_key,
        ItemGridCoord::new(ROOM_BAG, 2, 0),
        2,
        99,
    );
    sync_u2_sort_item(
        &mut host,
        304,
        equip_key,
        ItemGridCoord::new(ROOM_BAG, 3, 0),
        40,
        40,
    );
    let mut disabled_pkt = S2cItemSync::new(
        305,
        consumable_key.genre,
        consumable_key.detail,
        consumable_key.particular,
        1,
        0x80,
        ItemGridCoord::new(ROOM_BAG, 4, 0),
    );
    disabled_pkt.cur_durability = 2;
    disabled_pkt.max_durability = 999;
    feed_s2c(&mut host, &ServerPacket::ItemSync(Box::new(disabled_pkt)));

    let mut now_ms = 10;
    let f4_res = host.handle_input(&key_down(KeyCode::F4), now_ms, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    now_ms += 10;

    // 1. Usable consumable (decrement): sends 0x26/0x02, leaves count=3 until S2C 0x3b arrives.
    let c00 = bag_cell_center(0, 0);
    let res1 = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res1.consumed);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x26, 0x02, 0x02, 0x00, 0x00, 0x7f]]
    );
    assert_bag_item_state(&mut host, 301, 0, 0, Some(3));

    let mut dispatcher = ProtocolDispatcher::new();
    let count_sync_pkt = ServerPacket::ItemCountSync(S2cItemCountSync::new(301, 2));
    let count_sync_wire = dispatcher.encode_s2c(&count_sync_pkt).unwrap().to_vec();
    assert_eq!(
        count_sync_wire,
        vec![0x3b, 0x2d, 0x01, 0x00, 0x00, 0x02, 0x00]
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&count_sync_wire));
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 10;

    // 2. Usable consumable (final charge remove): sends 0x26/0x02, keeps item until S2C 0x32/0x01.
    let c10 = bag_cell_center(1, 0);
    let res2 = host.handle_input(&right_up(c10), now_ms, &metrics);
    assert!(res2.consumed);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x26, 0x02, 0x02, 0x01, 0x00, 0x7f]]
    );
    assert_bag_item_state(&mut host, 302, 1, 0, Some(1));

    let remove_pkt = ServerPacket::ItemRemove(S2cItemRemove { item_id: 302 });
    let remove_wire = dispatcher.encode_s2c(&remove_pkt).unwrap().to_vec();
    assert_eq!(remove_wire, vec![0x32, 0x01, 0x2e, 0x01, 0x00, 0x00]);
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&remove_wire));
    assert!(host
        .world_session_mut()
        .unwrap()
        .inventory()
        .unwrap()
        .item(302)
        .is_none());
    now_ms += 10;

    // 3. Unusable item — server-silent (genre == 2): sends 0x26/0x02, silence leaves state & drag unblocked.
    let c20 = bag_cell_center(2, 0);
    let res3 = host.handle_input(&right_up(c20), now_ms, &metrics);
    assert!(res3.consumed);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x26, 0x02, 0x02, 0x02, 0x00, 0x7f]]
    );
    assert_bag_item_state(&mut host, 303, 2, 0, Some(2));
    now_ms += 10;
    // Subsequent use still dispatches without waiting on any pending_move.
    let res3_next = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res3_next.consumed);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x26, 0x02, 0x02, 0x00, 0x00, 0x7f]]
    );
    now_ms += 10;

    // 4. Unusable item — client-rejected (genre == 0 and disabled series=0x80): 0 outbound bytes.
    let c30 = bag_cell_center(3, 0);
    let c40 = bag_cell_center(4, 0);
    let res4_equip = host.handle_input(&right_up(c30), now_ms, &metrics);
    assert!(res4_equip.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 304, 3, 0, None);
    now_ms += 10;

    let res4_disabled = host.handle_input(&right_up(c40), now_ms, &metrics);
    assert!(res4_disabled.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 305, 4, 0, Some(2));
    now_ms += 10;

    // 5. Empty F4 cell: consumed, 0 outbound bytes, inventory unchanged.
    let c01 = bag_cell_center(0, 1);
    let res5 = host.handle_input(&right_up(c01), now_ms, &metrics);
    assert!(res5.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 10;

    // 6. Active left-button drag blocks right-click use and completes on MouseUp(Left).
    let _ = host.handle_input(&left_down(c00.0, c00.1), now_ms, &metrics);
    now_ms += 5;
    let res6_right = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res6_right.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 5;
    let res6_right_other = host.handle_input(&right_up(c10), now_ms, &metrics);
    assert!(res6_right_other.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    now_ms += 5;
    let _ = host.handle_input(&left_up(c01.0, c01.1), now_ms, &metrics);
    assert_eq!(
        encode_outbound(&mut host),
        vec![vec![0x25, 0x02, 0x00, 0x00, 0x02, 0x00, 0x01]]
    );
    // Reconcile the drag back to (0, 0) for the remaining checks.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(301, ItemGridCoord::new(ROOM_BAG, 0, 0))),
    );
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 10;

    // 7. Modal overlap (SYSTEM_MENU_HASH): consumed, 0 outbound bytes, item unchanged.
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut modal_shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(modal_shell.open(F4_INVENTORY_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = ScreenHost::new(VIEWPORT, modal_shell);
    modal_host
        .attach_world_items(GameSession::new(sim), &vfs, None)
        .expect("attach_world_items should succeed");
    sync_u2_sort_item(
        &mut modal_host,
        301,
        consumable_key,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
        2,
        999,
    );
    let res7 = modal_host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res7.consumed);
    assert!(encode_outbound(&mut modal_host).is_empty());
    assert_bag_item_state(&mut modal_host, 301, 0, 0, Some(2));
    now_ms += 10;

    // 8a. Non-neutral F4 context: Shift held.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        &metrics,
    );
    now_ms += 5;
    let res8_shift = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res8_shift.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ShiftLeft),
        ElementState::Released,
        false,
        None,
        now_ms,
        &metrics,
    );
    now_ms += 10;

    // 8b. Non-neutral F4 context: Merchant shop open in ShopMode::Sell and ShopMode::Repair.
    feed_s2c(
        &mut host,
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 100,
        }),
    );
    host.tick(now_ms);
    now_ms += 10;

    let sell_pt = find_drawn_text_center(&host, now_ms, &metrics, "SELL");
    click_point(&mut host, sell_pt, now_ms, &metrics);
    now_ms += 10;
    let res8_sell = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res8_sell.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 10;

    let repair_pt = find_drawn_text_center(&host, now_ms, &metrics, "REPAIR");
    click_point(&mut host, repair_pt, now_ms, &metrics);
    now_ms += 10;
    let res8_repair = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res8_repair.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
    now_ms += 10;

    // Close Repair mode, then close shop, and reopen F4 for active bag sort check.
    let _ = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    now_ms += 10;
    let _ = host.handle_input(&key_down(KeyCode::Escape), now_ms, &metrics);
    now_ms += 10;
    let f4_reopen = host.handle_input(&key_down(KeyCode::F4), now_ms, &metrics);
    assert_eq!(f4_reopen.opened, Some(F4_INVENTORY_HASH));
    now_ms += 10;

    // 8c. Non-neutral F4 context: Bag sort active.
    let sort_pt = find_drawn_text_center(&host, now_ms, &metrics, "Sort");
    click_point(&mut host, sort_pt, now_ms, &metrics);
    now_ms += 10;
    let confirm_pt = find_drawn_text_center(&host, now_ms, &metrics, "Confirm");
    click_point(&mut host, confirm_pt, now_ms, &metrics);
    now_ms += 10;
    assert!(host.world_session_mut().unwrap().is_bag_sort_active());
    assert!(!encode_outbound(&mut host).is_empty());

    let res8_sort = host.handle_input(&right_up(c00), now_ms, &metrics);
    assert!(res8_sort.consumed);
    assert!(encode_outbound(&mut host).is_empty());
    assert_bag_item_state(&mut host, 301, 0, 0, Some(2));
}
