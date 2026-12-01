use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{EquipRequirements, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemMoved, S2cItemSync, S2cNpcTagValueSync, ServerPacket,
};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, RectI, SpriteKey, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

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
    assert!(
        draw_1
            .quads()
            .any(|q| q.dst == bag_4_11 && q.key != SpriteKey::SOLID)
            || draw_1
                .quads()
                .any(|q| q.dst == bag_4_11 && q.key == SpriteKey::SOLID),
        "item marker must appear at (132, 342, 22, 22)"
    );
    assert_eq!(
        slot_2_quad_count(&draw_1),
        1,
        "empty slot 2 must draw its background"
    );
    assert!(
        draw_1.quads().any(|q| q.dst == slot_2_rect
            && q.key == SpriteKey::SOLID
            && q.tint == [12, 16, 24, 255]),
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
