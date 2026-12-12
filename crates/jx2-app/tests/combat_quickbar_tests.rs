//! `TASK-13-16-01`: Integration tests for `QuickBarState` and
//! `GameSession::assign_quickbar` / `clear_quickbar` / `quickbar_page_views`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::{CombatAction, CombatInputOutcome, GameSession};
use jx2_combat::{
    CastDecision, CastTarget, QuickBarSlotEntry, SkillCombatRow, SkillDef, SkillMutexTable,
};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNpcImmedCommandSync, C2sSetQuickBar, C2sUseItem, ClientPacket, ItemGridCoord,
    NpcCommandKind, ProtocolDispatcher, S2cItemSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-16-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-16-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-16-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn encode_c2s_frame(pkt: &ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(pkt)
        .expect("C2S SetQuickBar packet must encode cleanly")
        .to_vec()
}

fn encode_s2c_frame(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn player_sync_packet(player_id: u32, name: &str) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 0,
        level: 30,
        camp: 1,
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
        life: 100,
        field_27: 0,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 3 * 512 + 128,
        map_y: 3 * 1024 + 128,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: name.to_string(),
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
    }))
}

#[test]
fn quickbar_assignment_and_clear_emit_existing_layout() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    // Out-of-bounds page or column returns None and emits nothing.
    assert_eq!(session.assign_quickbar(4, 0, 4, 0, 26), None);
    assert_eq!(session.assign_quickbar(0, 8, 4, 0, 26), None);
    assert_eq!(session.clear_quickbar(4, 0), None);
    assert_eq!(session.clear_quickbar(0, 8), None);
    assert!(session.quickbar_page_views(4).is_empty());
    assert!(session.drain_outbound_packets().is_empty());

    // Assign type-4 skill (ID 26) to page 0, col 2.
    let expected_assign = C2sSetQuickBar::new(2, 0, 4, 0, 26);
    assert_eq!(
        session.assign_quickbar(0, 2, 4, 0, 26),
        Some(expected_assign)
    );

    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_assign));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    let views = session.quickbar_page_views(0);
    assert_eq!(views.len(), 8);
    assert_eq!(views[2].page, 0);
    assert_eq!(views[2].col, 2);
    assert_eq!(
        views[2].entry,
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );
    assert_eq!(views[2].cooldown_fraction, 0.0);

    // Replace slot (0, 2) with skill ID 42 and verify 6-of-12-tick cooldown == 0.5.
    let expected_replace = C2sSetQuickBar::new(2, 0, 4, 0, 42);
    assert_eq!(
        session.assign_quickbar(0, 2, 4, 0, 42),
        Some(expected_replace)
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_replace));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    session.sim.loop_rate = 10;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(42, 10, 0, 12, 0, 0);
    session.sim.loop_rate = 16;

    let views = session.quickbar_page_views(0);
    assert_eq!(
        views[2].entry,
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 42,
        })
    );
    assert!((views[2].cooldown_fraction - 0.5).abs() < f32::EPSILON);

    // Clear slot (0, 2) and verify type-0 9-byte 0x29 frame and cleared view.
    let expected_clear = C2sSetQuickBar::new(2, 0, 0, 0, 0);
    assert_eq!(session.clear_quickbar(0, 2), Some(expected_clear));
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound.len(), 1);
    assert_eq!(outbound[0], ClientPacket::SetQuickBar(expected_clear));
    let frame = encode_c2s_frame(&outbound[0]);
    assert_eq!(frame.len(), 9);
    assert_eq!(frame[0], 0x29);

    let views = session.quickbar_page_views(0);
    assert_eq!(views[2].entry, None);
    assert_eq!(views[2].cooldown_fraction, 0.0);

    // assign_quickbar with entry_type == 0 normalizes non-zero sub_param/entry_id to clear payload.
    assert!(session.assign_quickbar(0, 5, 4, 0, 26).is_some());
    let _ = session.drain_outbound_packets();
    assert_eq!(
        session.assign_quickbar(0, 5, 0, 99, 12345),
        Some(C2sSetQuickBar::new(5, 0, 0, 0, 0))
    );
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            5, 0, 0, 0, 0
        ))]
    );
    assert_eq!(session.quickbar.get(0, 5), None);

    // Resetting session combat state clears all remaining slots.
    assert!(session.assign_quickbar(1, 0, 4, 0, 26).is_some());
    assert!(session.quickbar.get(1, 0).is_some());
    session.reset_session_combat_state();
    assert_eq!(session.quickbar.get(1, 0), None);
}

#[test]
fn quickbar_preserves_on_sync_world_and_same_owner_resync_but_resets_on_player_switch() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let center = RegionCoord::new(3, 3);

    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(100, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert!(session.assign_quickbar(0, 1, 4, 0, 26).is_some());
    assert!(session.skill_shortcuts.bind_direct(1, 26));
    session.left_skill = Some((1, 1));
    session.right_skill = Some((26, 3));
    assert!(session.quickbar.get(0, 1).is_some());

    // Same-dw_id 0x23 re-sync preserves QuickBar, skill shortcuts, and active skills.
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );
    assert_eq!(session.skill_shortcuts.get(1), Some(26));
    assert_eq!(session.left_skill, Some((1, 1)));
    assert_eq!(session.right_skill, Some((26, 3)));

    // Same-character map transition (S2C 0x22 -> S2C 0x23) preserves all four.
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(101, center))));
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );
    assert_eq!(session.skill_shortcuts.get(1), Some(26));
    assert_eq!(session.left_skill, Some((1, 1)));
    assert_eq!(session.right_skill, Some((26, 3)));

    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 26,
        })
    );
    assert_eq!(session.skill_shortcuts.get(1), Some(26));
    assert_eq!(session.left_skill, Some((1, 1)));
    assert_eq!(session.right_skill, Some((26, 3)));

    // Different-dw_id 0x23 replacement clears all four.
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x2002, "HeroB"))));
    assert_eq!(session.quickbar.get(0, 1), None);
    assert_eq!(session.skill_shortcuts.get(1), None);
    assert_eq!(session.left_skill, None);
    assert_eq!(session.right_skill, None);
}

#[test]
fn duplicate_sync_world_preserves_quickbar_and_active_skills_while_clearing_sit() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let center = RegionCoord::new(3, 3);

    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(100, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    assert!(session.assign_quickbar(0, 0, 5, 0, 401).is_some());
    assert!(session.assign_quickbar(0, 1, 4, 2, 26).is_some());
    assert!(session.skill_shortcuts.bind_direct(2, 26));
    session.left_skill = Some((1, 1));
    session.right_skill = Some((26, 2));

    assert!(session.toggle_sit());
    let _ = session.drain_outbound_packets();

    // Duplicate S2C 0x22 -> S2C 0x23 (same dw_id) preserves item/skill QuickBar and active skills.
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(101, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(101, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));

    assert_eq!(
        session.quickbar.get(0, 0),
        Some(QuickBarSlotEntry {
            entry_type: 5,
            sub_param: 0,
            entry_id: 401,
        })
    );
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 2,
            entry_id: 26,
        })
    );
    assert_eq!(session.skill_shortcuts.get(2), Some(26));
    assert_eq!(session.left_skill, Some((1, 1)));
    assert_eq!(session.right_skill, Some((26, 2)));

    // Transient sit_requested was cleared on SyncWorld, so toggling sit re-enters sit (cmd_kind 2).
    assert!(session.toggle_sit());
    let outbound = session.drain_outbound_packets();
    assert!(outbound.iter().any(|pkt| {
        matches!(
            pkt,
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync { cmd_kind, .. })
                if *cmd_kind == NpcCommandKind::from(2)
        )
    }));
}

fn quickbar_item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn setup_quickbar_session() -> (GameSession, IsometricCamera) {
    let vfs = quickbar_item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![
        EquipmentSlot::new(0),
        EquipmentSlot::new(2),
        EquipmentSlot::new(0xa),
    ];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    let center = RegionCoord::new(3, 3);
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(100, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    let _ = session.drain_outbound_packets();
    let camera = IsometricCamera::new(1024, 768);
    (session, camera)
}

fn item_sync_packet(item_id: u32, key: ItemKey, coord: ItemGridCoord) -> ServerPacket {
    ServerPacket::ItemSync(Box::new(S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        coord,
    )))
}

#[test]
fn quickbar_item_slot_uses_bag_item() {
    let (mut session, camera) = setup_quickbar_session();
    let potion = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    let item_id = 7001;
    assert!(
        session.feed_network_frame(&encode_s2c_frame(&item_sync_packet(
            item_id,
            potion,
            ItemGridCoord::new(ROOM_BAG, 2, 1),
        )))
    );
    assert!(session
        .assign_quickbar(0, 0, 5, 0, item_id as i32)
        .is_some());
    let _ = session.drain_outbound_packets();

    let outcome =
        session.handle_combat_action(CombatAction::ShortcutUseItem(0), &camera, None, None);
    assert_eq!(outcome, CombatInputOutcome::QuickBarTriggered(0));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 1).expect("valid C2sUseItem")
        )]
    );
}

#[test]
fn quickbar_page_is_one_based_for_by_page() {
    let (mut session, camera) = setup_quickbar_session();
    let potion = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    let item_id = 7002;
    assert!(
        session.feed_network_frame(&encode_s2c_frame(&item_sync_packet(
            item_id,
            potion,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        )))
    );
    assert!(session
        .assign_quickbar(0, 1, 5, 0, item_id as i32)
        .is_some());
    assert!(session
        .assign_quickbar(2, 1, 5, 0, item_id as i32)
        .is_some());
    let _ = session.drain_outbound_packets();

    // 1-based page == 0 is a no-op (must not saturate to page 0).
    let zero_page = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 1, page: 0 },
        &camera,
        None,
        None,
    );
    assert_eq!(zero_page, CombatInputOutcome::QuickBarTriggered(1));
    assert!(session.drain_outbound_packets().is_empty());

    let wrong_page = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 1, page: 2 },
        &camera,
        None,
        None,
    );
    assert_eq!(wrong_page, CombatInputOutcome::QuickBarTriggered(1));
    assert!(session.drain_outbound_packets().is_empty());

    let right_page = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 1, page: 3 },
        &camera,
        None,
        None,
    );
    assert_eq!(right_page, CombatInputOutcome::QuickBarTriggered(1));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 1, 0).expect("valid C2sUseItem")
        )]
    );
}

#[test]
fn quickbar_skill_slot_selects_skill() {
    let (mut session, camera) = setup_quickbar_session();
    session.sim.world.local_skills.apply_learned_level(26, 3);
    assert!(session.assign_quickbar(0, 2, 4, 0, 26).is_some());
    let _ = session.drain_outbound_packets();

    let outcome =
        session.handle_combat_action(CombatAction::ShortcutUseItem(2), &camera, None, None);
    assert_eq!(outcome, CombatInputOutcome::QuickBarTriggered(2));
    assert_eq!(session.right_skill, Some((26, 3)));
}

#[test]
fn sit_and_mount_toggles_emit_immed_commands() {
    let (mut session, _) = setup_quickbar_session();
    let catalog = session.item_catalog().expect("item_catalog configured");
    let horse = (1..=100u16)
        .map(|particular| ItemKey {
            genre: 0,
            detail: 105,
            particular,
        })
        .find(|&key| catalog.get(key).is_some())
        .expect("horse item in catalog");
    assert!(
        session.feed_network_frame(&encode_s2c_frame(&item_sync_packet(
            9001,
            horse,
            ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
        )))
    );

    assert!(session.toggle_sit());
    assert!(!session.toggle_sit());
    assert_eq!(session.toggle_mount(), Some(true));
    let key = session.sim.world.local_player.expect("local player");
    session
        .sim
        .world
        .get_mut(key)
        .expect("local entity")
        .entity_flags |= 0x2;
    assert_eq!(session.toggle_mount(), Some(false));

    assert_eq!(
        session.drain_outbound_packets(),
        vec![
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 0x1001,
                cmd_kind: NpcCommandKind::from(2),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 0x1001,
                cmd_kind: NpcCommandKind::from(1),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 0x1001,
                cmd_kind: NpcCommandKind::from(5),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id: 0x1001,
                cmd_kind: NpcCommandKind::from(6),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }),
        ]
    );
}

#[test]
fn sit_clears_on_move_and_reset_and_ignores_pre_spawn() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    // Pre-spawn toggle_sit() is a no-op and must not invert the first live toggle.
    assert!(!session.toggle_sit());
    assert!(session.drain_outbound_packets().is_empty());

    let center = RegionCoord::new(3, 3);
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(100, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "HeroA"))));
    let _ = session.drain_outbound_packets();

    assert!(session.toggle_sit());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x1001,
            cmd_kind: NpcCommandKind::from(2),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    // Moving via request_click_move clears sit_requested so the next toggle_sit() emits Sit (2), not Stand (1).
    let player_mps = (3 * 512 + 128, 3 * 1024 + 128);
    let camera = IsometricCamera::with_focus(player_mps.0, player_mps.1, 1024, 768);
    let move_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(player_mps.0 + 64, player_mps.1 + 32));
    assert!(session.request_click_move(&camera, move_screen));
    let move_pkts = session.drain_outbound_packets();
    assert!(move_pkts
        .iter()
        .any(|pkt| matches!(pkt, ClientPacket::NpcCommandSync(_))));

    assert!(session.toggle_sit());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x1001,
            cmd_kind: NpcCommandKind::from(2),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    // Local-player switch and SyncWorld reset sit_requested so the next toggle_sit() emits Sit (2).
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x2002, "HeroB"))));
    let _ = session.drain_outbound_packets();
    assert!(session.toggle_sit());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x2002,
            cmd_kind: NpcCommandKind::from(2),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );

    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(101, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x2002, "HeroB"))));
    let _ = session.drain_outbound_packets();
    assert!(session.toggle_sit());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x2002,
            cmd_kind: NpcCommandKind::from(2),
            param_x: 0,
            param_y: 0,
            param_z: 0,
        })]
    );
}

#[test]
fn quickbar_chosen_level_drives_selection_check_cast_and_type25_self_cast() {
    let (mut session, camera) = setup_quickbar_session();
    let player_mps = (3 * 512 + 128, 3 * 1024 + 128);
    let gloves = {
        let catalog = session.item_catalog().expect("item_catalog configured");
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 0,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("gloves (detail 0) in catalog")
    };
    assert!(
        session.feed_network_frame(&encode_s2c_frame(&item_sync_packet(
            9101,
            gloves,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        )))
    );

    // Learn active combat skill 105 (WeaponLimit=1, Type=2) at level 5 and Lang Ba Vi Bo (ID 477, Type=25) at level 4.
    session.sim.world.local_skills.apply_learned_level(105, 5);
    session.sim.world.local_skills.apply_learned_level(477, 4);

    // Bind skill 105 at chosen level 3 onto page 1 col 2, and type-25 skill 477 at level 4 onto page 1 col 3.
    assert!(session.assign_quickbar(1, 2, 4, 3, 105).is_some());
    assert!(session.assign_quickbar(1, 3, 4, 4, 477).is_some());
    let _ = session.drain_outbound_packets();

    // Trigger page 1 col 2 (1-based page=2) -> selects (105, 3) instead of learned level 5.
    let outcome = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 2, page: 2 },
        &camera,
        None,
        None,
    );
    assert_eq!(outcome, CombatInputOutcome::QuickBarTriggered(2));
    assert_eq!(session.selected_right_skill(), Some((105, 3)));
    assert!(session.drain_outbound_packets().is_empty());

    // check_cast honors the selected chosen level (3), not learned level (5).
    let decision = session.check_cast(
        105,
        CastTarget::GroundMps {
            x: player_mps.0 + 32,
            y: player_mps.1,
        },
    );
    match decision {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, 105);
            assert_eq!(admitted.skill_level, 3);
        }
        other => panic!("expected admitted cast at chosen level 3, got {other:?}"),
    }

    // Triggering type-25 skill (ID 477) dispatches immediate command 0x11 without overwriting right_skill.
    let type25_outcome = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 3, page: 2 },
        &camera,
        None,
        None,
    );
    assert_eq!(type25_outcome, CombatInputOutcome::QuickBarTriggered(3));
    assert_eq!(session.selected_right_skill(), Some((105, 3)));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x1001,
            cmd_kind: NpcCommandKind::from(0x11),
            param_x: 477,
            param_y: 4,
            param_z: 0,
        })]
    );
}

#[test]
fn skill_cooldown_progress_normal_attack_zero_cd_and_type25_quickbar_cooldown() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let center = RegionCoord::new(3, 3);
    assert!(session.feed_network_frame(&encode_s2c_frame(&sync_world_packet(1, center))));
    assert!(session.feed_network_frame(&encode_s2c_frame(&player_sync_packet(0x1001, "CdTest"))));

    // Unlearned skill always returns 1.0.
    assert_eq!(session.skill_cooldown_progress(105), 1.0);

    // Learn normal attack (ID 1, 0-cooldown) and a skill with cooldown (465 or 477).
    session.sim.world.local_skills.apply_learned_level(1, 1);
    session.sim.world.local_skills.apply_learned_level(105, 5);
    session.sim.world.local_skills.apply_learned_level(477, 4);
    assert_eq!(session.skill_cooldown_progress(1), 1.0);

    // Cast normal attack (ID 1) through Attack -> Cast release: 0-cooldown stays progress == 1.0.
    let local_key = session.sim.world.local_player.expect("local player");
    let player_mps = session.sim.world.get(local_key).expect("player").mps_pos();
    let decision = session.request_cast(
        1,
        CastTarget::GroundMps {
            x: player_mps.x + 16,
            y: player_mps.y,
        },
    );
    assert!(matches!(decision, CastDecision::Admitted(_)));
    let cast = session
        .sim
        .world
        .get(local_key)
        .expect("player")
        .active_cast
        .expect("active_cast");
    let release_frame = cast.release_frame;
    let total_frames = cast.total_frames;
    let camera = IsometricCamera::new(1280, 720);
    let mut now = std::time::Instant::now();
    let step_dt = std::time::Duration::from_millis(56);
    for step in 1..=25 {
        now += step_dt;
        let _ = session.update_simulated(step_dt, now, &camera);
        assert_eq!(session.skill_cooldown_progress(1), 1.0);
        let expected_remaining = if step < release_frame {
            u64::from(total_frames.saturating_sub(step))
        } else {
            0
        };
        assert_eq!(
            session.sim.world.cooldowns.remaining_ticks(
                1,
                session.sim.world.current_tick,
                &session.sim.world.skill_mutex
            ),
            expected_remaining
        );
    }

    // Record a cooldown on learned skill 105 and verify skill_cooldown_progress sweeps 0.0..1.0 -> 1.0.
    let start_tick = session.sim.world.current_tick;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(105, start_tick, 0, 10, 0, 0);
    assert_eq!(session.skill_cooldown_progress(105), 0.0);
    for step in 1..10 {
        session.sim.world.current_tick = start_tick + step;
        let p = session.skill_cooldown_progress(105);
        assert!(
            (0.0..1.0).contains(&p),
            "expected progress in 0.0..1.0 at step {step}, got {p}"
        );
    }
    session.sim.world.current_tick = start_tick + 10;
    assert_eq!(session.skill_cooldown_progress(105), 1.0);

    // Synthetic Type-25 skill with non-zero skill_cast_interval (18 ticks):
    // verifies delay > 0, cooldown guard blocks re-trigger while active without resetting deadline,
    // and re-triggering succeeds once cooldown expires.
    const TYPE25_ID: u16 = 9477;
    session.sim.world.skills.insert(SkillDef {
        id: TYPE25_ID,
        skill_type: 25,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    session.sim.world.skills.insert_combat_row(
        TYPE25_ID,
        SkillCombatRow {
            default_attribs: vec![("skill_cast_interval".to_string(), 18)],
            ..SkillCombatRow::default()
        },
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(TYPE25_ID, 2);
    assert!(session
        .assign_quickbar(0, 4, 4, 2, i32::from(TYPE25_ID))
        .is_some());
    let _ = session.drain_outbound_packets();

    let before_tick = session.sim.world.current_tick;
    let outcome = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 4, page: 1 },
        &camera,
        None,
        None,
    );
    assert_eq!(outcome, CombatInputOutcome::QuickBarTriggered(4));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: 0x1001,
            cmd_kind: NpcCommandKind::from(0x11),
            param_x: i32::from(TYPE25_ID),
            param_y: 2,
            param_z: 0,
        })]
    );
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(TYPE25_ID),
        Some(before_tick)
    );
    let initial_remaining = session.sim.world.cooldowns.remaining_ticks(
        TYPE25_ID,
        before_tick,
        &session.sim.world.skill_mutex,
    );
    assert_eq!(initial_remaining, 18);

    // Re-trigger while on cooldown: must neither emit a packet nor reset the deadline.
    session.sim.world.current_tick = before_tick + 5;
    let blocked = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 4, page: 1 },
        &camera,
        None,
        None,
    );
    assert_eq!(blocked, CombatInputOutcome::QuickBarTriggered(4));
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.sim.world.cooldowns.action_deadline(TYPE25_ID),
        Some(before_tick)
    );
    assert_eq!(
        session.sim.world.cooldowns.remaining_ticks(
            TYPE25_ID,
            before_tick + 5,
            &session.sim.world.skill_mutex,
        ),
        13
    );

    // Once expired, triggering again emits the immediate skill packet.
    session.sim.world.current_tick = before_tick + 18;
    let _ = session.handle_combat_action(
        CombatAction::ShortcutUseItemByPage { slot: 4, page: 1 },
        &camera,
        None,
        None,
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    // [SkillCDShare] mutex propagation through GameSession::skill_cooldown_progress:
    // unlearned partner returns 1.0 even while mutex partner is on cooldown; once learned, it adopts
    // the active max-deadline cooldown sweep.
    const MUTEX_PARTNER_ID: u16 = 9106;
    session.sim.world.skill_mutex = SkillMutexTable::parse_ini(
        format!("[SkillCDShare]\nSkillSet0=105,{MUTEX_PARTNER_ID}\n").as_bytes(),
    );
    let mutex_start = session.sim.world.current_tick;
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(105, mutex_start, 0, 10, 0, 0);
    assert_eq!(session.skill_cooldown_progress(MUTEX_PARTNER_ID), 1.0);
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(MUTEX_PARTNER_ID, 1);
    session.sim.world.current_tick = mutex_start + 5;
    assert_eq!(session.skill_cooldown_progress(105), 0.5);
    assert_eq!(session.skill_cooldown_progress(MUTEX_PARTNER_ID), 0.5);
    session.sim.world.current_tick = mutex_start + 10;
    assert_eq!(session.skill_cooldown_progress(MUTEX_PARTNER_ID), 1.0);
}
