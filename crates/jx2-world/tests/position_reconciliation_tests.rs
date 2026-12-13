//! `TASK-12-05-02`: `WorldSyncHandler` `ReconcileEvent` emission (`0x25`, `0x22`, `0x29`, `0x27`)
//! and non-destructive visual offset application in `WorldSimulation::render_snapshot_with_offsets`.

use std::path::Path;
use std::sync::Arc;

use jx2_nav::{ReconcileEvent, VisualPositionReconciler};
use jx2_protocol::npc::{
    PackedNpcPosition, S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::ServerPacket;
use jx2_render::{calculate_isometric_sort_key, IsometricCamera, RegionCoord, SceneItem};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    FiveElementSeries, NpcCommand, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable, WorldMpsCoord,
    WorldSimulation, WorldState, WorldSyncHandler,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 4,
        name: "Dummy".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 120,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "木人桩".to_string(),
        replace_res: String::new(),
    });
    table
}

fn test_world() -> WorldState {
    let mut world = WorldState::new(test_templates());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    world
}

fn pos_min_packet(id: u32, mps_x: i32, mps_y: i32, flag_bit30: bool) -> ServerPacket {
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps_x as u32,
            mps_y: mps_y as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30,
        },
        flags1: 1 << 4,
        flags2: 0,
    })
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-12-05-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-12-05-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-12-05-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

#[test]
fn local_pos_min_emits_smooth_drift_or_hard_snap_by_legacy_threshold() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let local_id = 1001;
    let start_mps = (512, 1024);
    let local_key = world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn local");
    world.get_mut(local_key).expect("local").kind = NpcKind::Player;
    assert!(world.bind_local_player_counterpart(local_key, local_id));

    // delta == 0 -> 0 events, spatial untouched
    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, start_mps.0, start_mps.1, false),
        1,
    );
    assert!(sync.take_reconcile_events().is_empty());
    assert_eq!(
        world.get(local_key).expect("local").mps_pos(),
        WorldMpsCoord::new_2d(start_mps.0, start_mps.1)
    );

    // delta == 1..=400 -> no-op (0 reconcile events, WorldEntity.spatial untouched)
    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, start_mps.0 + 1, start_mps.1, false),
        2,
    );
    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, start_mps.0 + 400, start_mps.1 - 120, false),
        3,
    );
    assert!(sync.take_reconcile_events().is_empty());
    assert_eq!(
        world.get(local_key).expect("local").mps_pos(),
        WorldMpsCoord::new_2d(start_mps.0, start_mps.1)
    );

    // delta == 401 -> HardSnap and snaps WorldEntity.spatial
    let snap_target = (start_mps.0 + 401, start_mps.1);
    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, snap_target.0, snap_target.1, false),
        4,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(local_id, start_mps, snap_target)]
    );
    assert_eq!(
        world.get(local_key).expect("local").mps_pos(),
        WorldMpsCoord::new_2d(snap_target.0, snap_target.1)
    );

    // flag_bit30 == true with delta == 0 -> HardSnap and clears flag 0x10
    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, snap_target.0, snap_target.1, true),
        5,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(
            local_id,
            snap_target,
            snap_target
        )]
    );
    assert_eq!(world.get(local_key).expect("local").entity_flags & 0x10, 0);
}

#[test]
fn remote_pos_min_emits_smooth_drift_and_hard_snap_gates() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let remote_id = 2002;
    let start_mps = (600, 1100);
    let remote_key = world
        .spawn_from_setting_idx(remote_id, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn remote");
    world.get_mut(remote_key).expect("remote").doing = NpcDoing::None;

    // delta <= 50 -> 0 events
    sync.handle_packet(
        &mut world,
        &pos_min_packet(remote_id, start_mps.0 + 50, start_mps.1, false),
        1,
    );
    assert!(sync.take_reconcile_events().is_empty());
    assert_eq!(world.get(remote_key).expect("remote").doing, NpcDoing::None);

    // 51..=200 in NpcDoing::None -> starts Walk with 0 reconcile events
    let walk_target = (start_mps.0 + 120, start_mps.1 + 51);
    sync.handle_packet(
        &mut world,
        &pos_min_packet(remote_id, walk_target.0, walk_target.1, false),
        2,
    );
    assert!(sync.take_reconcile_events().is_empty());
    assert_eq!(world.get(remote_key).expect("remote").doing, NpcDoing::Walk);

    // Reset to Stand for snap gate checks
    world.get_mut(remote_key).expect("remote").doing = NpcDoing::None;

    // delta > 200 -> HardSnap
    let snap_target = (start_mps.0 + 201, start_mps.1);
    sync.handle_packet(
        &mut world,
        &pos_min_packet(remote_id, snap_target.0, snap_target.1, false),
        3,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(remote_id, start_mps, snap_target)]
    );
    assert_eq!(
        world.get(remote_key).expect("remote").mps_pos(),
        WorldMpsCoord::new_2d(snap_target.0, snap_target.1)
    );

    // attr_c1 & 8 -> HardSnap even with delta == 10
    world.get_mut(remote_key).expect("remote").attr_c1 |= 0x8;
    let attr_target = (snap_target.0 + 10, snap_target.1);
    sync.handle_packet(
        &mut world,
        &pos_min_packet(remote_id, attr_target.0, attr_target.1, false),
        4,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(
            remote_id,
            snap_target,
            attr_target
        )]
    );

    // region_gate (region_slot == None) -> HardSnap even with delta == 5
    world.get_mut(remote_key).expect("remote").attr_c1 &= !0x8;
    world.get_mut(remote_key).expect("remote").region_slot = None;
    let region_target = (attr_target.0 + 5, attr_target.1);
    sync.handle_packet(
        &mut world,
        &pos_min_packet(remote_id, region_target.0, region_target.1, false),
        5,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(
            remote_id,
            attr_target,
            region_target
        )]
    );
}

#[test]
fn sync_world_remove_and_secondary_forced_move_emit_reconcile_events() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let local_id = 3001;
    let remote_id = 3002;
    let local_key = world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some((512, 1024)))
        .expect("spawn local");
    world.get_mut(local_key).expect("local").kind = NpcKind::Player;
    assert!(world.bind_local_player_counterpart(local_key, local_id));
    let _remote_key = world
        .spawn_from_setting_idx(remote_id, (4u32 << 16) | 1, Some((540, 1060)))
        .expect("spawn remote");

    // 0x27 cmd_state == 0x0e emits HardSnap
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: remote_id,
            cmd_state: 0x0e,
            param1: 600,
            param2: 1120,
            param3: 0,
            flag: 1,
        }),
        1,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::hard_snap(
            remote_id,
            (540, 1060),
            (600, 1120)
        )]
    );

    // 0x29 removes remote only; local player removal is ignored and emits nothing
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: local_id }),
        2,
    );
    assert!(sync.take_reconcile_events().is_empty());

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: remote_id }),
        3,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::remove(remote_id)]
    );

    // Queue a stale event via flag_bit30 HardSnap, then send 0x22 S2cSyncWorld: clears stale events and emits ClearAll
    sync.handle_packet(&mut world, &pos_min_packet(local_id, 520, 1030, true), 4);
    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            reserved: [0; 4],
            subworld_id: 0,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
        }),
        5,
    );
    assert_eq!(
        sync.take_reconcile_events(),
        vec![ReconcileEvent::clear_all()]
    );
}

#[test]
fn render_snapshot_with_offsets_shifts_mesh_sort_key_and_overhead_without_mutating_spatial() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    sim.world.recenter_region_window(ACTIVE_CENTER);

    let local_id = 4000;
    let local_key = sim
        .world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(local_key).expect("local player");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.name = "LocalHero".to_string();
        player.npc_res_type.clear();
        player.stature_offset = 0;
    }
    assert!(sim.world.bind_local_player_counterpart(local_key, local_id));

    let dummy_id = 4001;
    let dummy_mps = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 48);
    let dummy_key = sim
        .world
        .spawn_from_setting_idx(dummy_id, (4u32 << 16) | 1, Some(dummy_mps))
        .expect("spawn wooden dummy");
    {
        let npc = sim.world.get_mut(dummy_key).expect("dummy");
        npc.map_z = 24;
        npc.stature_offset = 64;
        npc.life_percent = 80;
    }

    let mut reconciler = VisualPositionReconciler::new();
    // old = (dummy_mps - 18, dummy_mps + 26) -> initial offset = (-18.0, +26.0)
    reconciler.apply_event(ReconcileEvent::smooth_drift(
        dummy_id,
        (dummy_mps.0 - 18, dummy_mps.1 + 26),
        dummy_mps,
    ));
    let expected_offset = reconciler.offset(dummy_id);
    assert_eq!(expected_offset, (-18.0, 26.0));

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1024, 768);
    let baseline = sim.render_snapshot(&camera, 0.0);
    let shifted = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    // Authoritative spatial state must remain completely untouched
    let entity = sim.world.get(dummy_key).expect("dummy");
    assert_eq!(
        entity.mps_pos(),
        WorldMpsCoord::new_2d(dummy_mps.0, dummy_mps.1)
    );

    // Mesh world_transform[3][0..2] and SceneSortItem.sort_key reflect the visual offset
    let base_item = baseline
        .scene
        .items()
        .iter()
        .find(|item| item.entity_id == u64::from(dummy_id))
        .expect("baseline dummy mesh");
    let shifted_item = shifted
        .scene
        .items()
        .iter()
        .find(|item| item.entity_id == u64::from(dummy_id))
        .expect("shifted dummy mesh");

    let (base_tf, shifted_tf) = match (&base_item.item, &shifted_item.item) {
        (SceneItem::Mesh(b), SceneItem::Mesh(s)) => (b.world_transform, s.world_transform),
        _ => panic!("expected Mesh items"),
    };
    assert!((shifted_tf[3][0] - (base_tf[3][0] + expected_offset.0)).abs() < 1e-4);
    assert!((shifted_tf[3][1] - (base_tf[3][1] + expected_offset.1)).abs() < 1e-4);
    assert_eq!(shifted_tf[3][2], base_tf[3][2]);

    let expected_sort_key = calculate_isometric_sort_key(
        dummy_mps.1 as f64 + f64::from(expected_offset.1),
        entity.map_z as f64,
    );
    assert_eq!(shifted_item.sort_key, expected_sort_key);
    assert_ne!(shifted_item.sort_key, base_item.sort_key);

    // OverheadOverlayDescriptor.base_world reflects the rounded offset
    let shifted_overlay = shifted
        .overlays
        .iter()
        .find(|o| o.entity_id == dummy_id)
        .expect("shifted dummy overlay");
    assert_eq!(
        shifted_overlay.base_world,
        WorldMpsCoord::new(
            dummy_mps.0 + expected_offset.0.round() as i32,
            dummy_mps.1 + expected_offset.1.round() as i32,
            entity.map_z.saturating_add(entity.stature_offset),
        )
    );
}

fn player_sync_with_flags(id: u32, state_flags: u16) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 42,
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
        life: 100,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 512,
        map_y: 1024,
        state_flags,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: "Tông".to_string(),
        tong_title: "Đệ tử".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: "Sạp".to_string(),
        name: "Runner".to_string(),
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
fn player_sync_state_flags_0006_sets_run_mode() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    sync.handle_packet(&mut world, &player_sync_with_flags(1001, 0x0006), 1);
    let local_key = world.local_player.expect("local player");
    let local = world.get(local_key).expect("local entity");
    assert!(local.run_mode);
    assert_ne!(local.entity_flags & 0x100, 0);

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 1001,
            cmd_state: 4,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        2,
    );
    let local = world.get(local_key).expect("local entity");
    assert!(!local.run_mode);
    assert_eq!(local.entity_flags & 0x100, 0);

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 1001,
            cmd_state: 3,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        3,
    );
    let local = world.get(local_key).expect("local entity");
    assert!(local.run_mode);
    assert_ne!(local.entity_flags & 0x100, 0);

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 1001,
            cmd_state: 5,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        4,
    );
    assert_ne!(
        world.get(local_key).expect("local entity").entity_flags & 0x2,
        0
    );

    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 1001,
            cmd_state: 6,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        5,
    );
    assert_eq!(
        world.get(local_key).expect("local entity").entity_flags & 0x2,
        0
    );
}

#[test]
fn local_hard_snap_halts_walk_and_clears_target() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let local_id = 1001;
    let start_mps = (512, 1024);
    let local_key = world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn local");
    world.get_mut(local_key).expect("local").kind = NpcKind::Player;
    assert!(world.bind_local_player_counterpart(local_key, local_id));

    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: start_mps.0 + 300,
                target_mps_y: start_mps.1,
            }
        )
        .expect("walk command"));

    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, start_mps.0 + 450, start_mps.1, false),
        1,
    );

    let local = world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.target_mps, None);
}

#[test]
fn local_smooth_drift_keeps_walk_target() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let local_id = 1001;
    let start_mps = (512, 1024);
    let local_key = world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn local");
    world.get_mut(local_key).expect("local").kind = NpcKind::Player;
    assert!(world.bind_local_player_counterpart(local_key, local_id));

    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: start_mps.0 + 300,
                target_mps_y: start_mps.1,
            }
        )
        .expect("walk command"));

    sync.handle_packet(
        &mut world,
        &pos_min_packet(local_id, start_mps.0 + 120, start_mps.1, false),
        1,
    );

    let local = world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Walk);
    assert!(local.target_mps.is_some());
}

#[test]
fn repeated_six_tick_local_pos_min_delta_3_emits_zero_reconcile_events() {
    let mut world = test_world();
    let mut sync = WorldSyncHandler::new();

    let local_id = 1002;
    let start_mps = (512, 1024);
    let local_key = world
        .spawn_from_setting_idx(local_id, (4u32 << 16) | 1, Some(start_mps))
        .expect("spawn local");
    world.get_mut(local_key).expect("local").kind = NpcKind::Player;
    assert!(world.bind_local_player_counterpart(local_key, local_id));

    for cycle in 0..5u64 {
        sync.handle_packet(
            &mut world,
            &pos_min_packet(local_id, start_mps.0 + 3, start_mps.1 - 3, false),
            (cycle + 1) * 6,
        );
        assert!(sync.take_reconcile_events().is_empty());
        assert_eq!(
            world.get(local_key).expect("local").mps_pos(),
            WorldMpsCoord::new_2d(start_mps.0, start_mps.1)
        );
    }
}
