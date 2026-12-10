//! `TASK-12-05-03`: End-to-end movement seam tests through `jx2_app::GameSession`.
//!
//! Verifies:
//! 1. Screen click -> triangle `ObstacleGrid` -> A* + DDA LOS -> `AutoMoveController` ->
//!    18-byte `C2S 0x23` + 2-tick debounce.
//! 2. 18 TPS `LocalPathFinder` dynamic monster avoidance.
//! 3. Inbound `S2C 0x25` (`<= 400` MPS) is a no-op; `SmoothDrift` exponential visual decay in `RenderFrame` seeded directly on `session.reconciler`.
//! 4. Inbound `S2C 0x25` `HardSnap` (`> 400` MPS and `flag_bit30 == true`) and `S2C 0x22` `ClearAll`.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::GameSession;
use jx2_nav::{AutoMoveState, BarrierResult, MapRegionRect, ObstacleGrid, ReconcileEvent};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::{IsometricCamera, ObstacleKind, RegionCoord, SceneItem, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const MONSTER_ID: u32 = 0x2001;
const WOODEN_DUMMY_SETTING_IDX: u32 = (4u32 << 16) | 1;
const TICK_STEP: Duration = Duration::from_millis(56);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-12-05-03: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-12-05-03: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-12-05-03: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_s2c(packet)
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

fn local_player_sync_packet_with_flags(
    player_id: u32,
    mps: (i32, i32),
    state_flags: u16,
) -> ServerPacket {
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
        map_x: mps.0,
        map_y: mps.1,
        state_flags,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "HeroLocal".to_string(),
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

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    local_player_sync_packet_with_flags(player_id, mps, 0x0001)
}

fn monster_sync_packet(id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: WOODEN_DUMMY_SETTING_IDX,
        kind: 4, // NpcKind::Monster
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 2,
        command_params: [0; 5],
        aux_flags_57_5d: [0; 7],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: "Monster".to_string(),
    }))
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

fn setup_session() -> (GameSession, IsometricCamera) {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(session.feed_network_frame(&encode_s2c(&sync_world_packet(100, ACTIVE_CENTER))));
    assert!(
        session.feed_network_frame(&encode_s2c(&local_player_sync_packet(
            LOCAL_PLAYER_ID,
            ACTIVE_MPS
        )))
    );
    let _ = session.drain_outbound_packets();
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    (session, camera)
}

fn entity_mps(session: &GameSession, dw_id: u32) -> (i32, i32) {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("entity must exist");
    let pos = session
        .sim
        .world
        .get(key)
        .expect("entity must exist")
        .mps_pos();
    (pos.x, pos.y)
}

fn entity_cell(session: &GameSession, dw_id: u32) -> (RegionCoord, i32, i32) {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("entity must exist");
    let spatial = session
        .sim
        .world
        .get(key)
        .expect("entity must exist")
        .spatial;
    (spatial.region, spatial.cell_x, spatial.cell_y)
}

fn open_active_grid() -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
    ));
    grid.insert_raw_region(ACTIVE_CENTER, [[0u8; 32]; 16]);
    grid
}

fn mesh_translation_x(frame: &jx2_world::RenderFrame, entity_id: u32) -> f32 {
    let item = frame
        .scene
        .items()
        .iter()
        .find(|item| item.entity_id == u64::from(entity_id))
        .expect("entity mesh must be in RenderFrame");
    match &item.item {
        SceneItem::Mesh(mesh) => mesh.world_transform[3][0],
        other => panic!("expected Mesh item for {entity_id}, got {other:?}"),
    }
}

fn overlay_base_world_x(frame: &jx2_world::RenderFrame, entity_id: u32) -> i32 {
    frame
        .overlays
        .iter()
        .find(|o| o.entity_id == entity_id)
        .expect("entity overlay must be in RenderFrame")
        .base_world
        .x
}

#[test]
fn click_triangle_obstacle_astar_c2s_wire_and_two_tick_debounce() {
    let (mut session, camera) = setup_session();
    assert!(session.set_run_mode(true));

    // Wall at cell_x = 6 (ACTIVE_MPS.0 + 64), cell_y = 2..=6, with cell_y = 4 set to
    // LeftTop triangle obstacle (0x21) blocking the direct chord at (off_x <= 32 - off_y).
    let mut raw_cells = [[0u8; 32]; 16];
    raw_cells[6][2..=6].fill(0x11);
    raw_cells[6][4] = 0x21;
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
    ));
    grid.insert_raw_region(ACTIVE_CENTER, raw_cells);

    let tri_cell_origin = (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1);
    assert_eq!(
        grid.get_barrier_at_mps(tri_cell_origin.0 + 4, tri_cell_origin.1 + 4, None),
        BarrierResult::Blocked(ObstacleKind::Normal),
        "occluded LeftTop half of 0x21 must be blocked"
    );
    assert_eq!(
        grid.get_barrier_at_mps(tri_cell_origin.0 + 28, tri_cell_origin.1 + 28, None),
        BarrierResult::Clear,
        "open RightBottom half of 0x21 must be clear"
    );

    session.sim.world.obstacle_grid = Some(grid);

    // Verify 2-tick debounce on open space before starting the A* detour across the wall.
    let base = Instant::now();
    let mut now = base;
    let open_a = camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 - 32, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, open_a));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    now += TICK_STEP;
    session.update_simulated(TICK_STEP, now, &camera);
    let open_b =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 - 32, ACTIVE_MPS.1 + 32));
    assert!(
        !session.request_click_move(&camera, open_b),
        "second click at tick 1 must be debounced"
    );
    assert!(
        session.drain_outbound_packets().is_empty(),
        "debounced click must emit 0 extra packets"
    );

    // Tick 2: debounce clears; click behind the triangle-wall barrier -> A* + DDA LOS.
    now += TICK_STEP;
    session.update_simulated(TICK_STEP, now, &camera);
    let dest = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    let dest_screen = camera.world_to_screen(WorldMpsCoord::new_2d(dest.0, dest.1));
    assert!(session.request_click_move(&camera, dest_screen));
    assert!(session.auto_move.is_active());

    let packets = session.drain_outbound_packets();
    let move_pkt = packets
        .iter()
        .find_map(|pkt| match pkt {
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo => {
                Some(cmd.clone())
            }
            _ => None,
        })
        .expect("click must queue C2S 0x23 NpcCommandSync");
    assert_eq!(move_pkt.cmd_kind, NpcCommandKind::MoveTo);

    let mut c2s_encoder = ProtocolDispatcher::new();
    let wire = c2s_encoder
        .encode_c2s(&ClientPacket::NpcCommandSync(move_pkt))
        .expect("C2S 0x23 must encode cleanly");
    assert_eq!(wire.len(), 18, "C2S 0x23 wire length must be 18 bytes");
    assert_eq!(wire[0], 0x23, "C2S opcode must be 0x23");

    // Advance ticks until AutoMoveController arrives around the barrier.
    for _ in 0..80 {
        if session.auto_move.state() == AutoMoveState::Arrived {
            break;
        }
        now += TICK_STEP;
        session.update_simulated(TICK_STEP, now, &camera);
    }

    assert_eq!(session.auto_move.state(), AutoMoveState::Arrived);
    let end_pos = entity_mps(&session, LOCAL_PLAYER_ID);
    assert!(
        (end_pos.0 - dest.0).abs() <= 32 && (end_pos.1 - dest.1).abs() <= 32,
        "player must arrive near destination around the barrier, got {end_pos:?}"
    );
}

#[test]
fn local_pathfinder_avoids_monster_during_18_tps_ticks() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(open_active_grid());
    assert!(session.set_run_mode(true));

    let monster_mps = (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1);
    assert!(session.feed_network_frame(&encode_s2c(&monster_sync_packet(MONSTER_ID, monster_mps))));
    let monster_cell = entity_cell(&session, MONSTER_ID);

    let dest = (ACTIVE_MPS.0 + 160, ACTIVE_MPS.1);
    let dest_screen = camera.world_to_screen(WorldMpsCoord::new_2d(dest.0, dest.1));
    assert!(session.request_click_move(&camera, dest_screen));

    let base = Instant::now();
    for tick in 1..=45 {
        session.update_simulated(TICK_STEP, base + TICK_STEP * tick, &camera);
        let player_cell = entity_cell(&session, LOCAL_PLAYER_ID);
        assert_ne!(
            player_cell, monster_cell,
            "tick {tick}: local player must never land on monster cell {monster_cell:?}"
        );
    }

    let end_pos = entity_mps(&session, LOCAL_PLAYER_ID);
    assert!(
        end_pos.0 > monster_mps.0,
        "player should advance past the monster via LocalPathFinder detour, got {end_pos:?}"
    );
}

#[test]
fn s2c_pos_min_smooth_drift_exponential_decay_in_render_frame() {
    let (mut session, camera) = setup_session();
    let base = Instant::now();
    let baseline = session.update_simulated(Duration::ZERO, base, &camera);
    let base_mesh_x = mesh_translation_x(&baseline, LOCAL_PLAYER_ID);

    // Repeated S2C 0x25 with delta <= 400 must produce zero offset and keep spatial untouched.
    assert!(session.feed_network_frame(&encode_s2c(&pos_min_packet(
        LOCAL_PLAYER_ID,
        ACTIVE_MPS.0 + 100,
        ACTIVE_MPS.1,
        false
    ))));
    assert!(session.feed_network_frame(&encode_s2c(&pos_min_packet(
        LOCAL_PLAYER_ID,
        ACTIVE_MPS.0 + 3,
        ACTIVE_MPS.1 - 3,
        false
    ))));
    assert_eq!(entity_mps(&session, LOCAL_PLAYER_ID), ACTIVE_MPS);
    assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));
    assert_eq!(
        session.visual_entity_mps(LOCAL_PLAYER_ID),
        Some((ACTIVE_MPS.0 as f32, ACTIVE_MPS.1 as f32))
    );

    // Seed SmoothDrift directly to verify exponential decay in RenderFrame.
    session.reconciler.apply_event(ReconcileEvent::smooth_drift(
        LOCAL_PLAYER_ID,
        (ACTIVE_MPS.0 - 100, ACTIVE_MPS.1),
        ACTIVE_MPS,
    ));
    assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (-100.0, 0.0));
    assert_eq!(
        session.visual_entity_mps(LOCAL_PLAYER_ID),
        Some((ACTIVE_MPS.0 as f32 - 100.0, ACTIVE_MPS.1 as f32))
    );

    // Advance 120 ms (2 x 60 ms) -> residual offset halves (~ -50.0 MPS).
    let frame_60ms = Duration::from_millis(60);
    let _ = session.update_simulated(frame_60ms, base + frame_60ms, &camera);
    let mid_frame = session.update_simulated(frame_60ms, base + frame_60ms * 2, &camera);
    let mid_offset = session.reconciler.offset(LOCAL_PLAYER_ID);
    assert!(
        (mid_offset.0 + 50.0).abs() <= 1.0 && mid_offset.1 == 0.0,
        "after 120 ms half-life, offset should be ~(-50.0, 0.0), got {mid_offset:?}"
    );

    let mid_mesh_x = mesh_translation_x(&mid_frame, LOCAL_PLAYER_ID);
    assert!(
        (mid_mesh_x - (base_mesh_x + mid_offset.0)).abs() < 1e-3,
        "RenderFrame mesh world_transform[3][0] must reflect smoothed visual X: got {mid_mesh_x}, expected {}",
        base_mesh_x + mid_offset.0
    );
    assert_eq!(
        overlay_base_world_x(&mid_frame, LOCAL_PLAYER_ID),
        ACTIVE_MPS.0 + mid_offset.0.round() as i32,
        "RenderFrame overlay base_world.x must reflect smoothed visual X"
    );

    // Advance to ~1200 ms total elapsed (18 more 60 ms frames).
    let mut now = base + frame_60ms * 2;
    for _ in 0..18 {
        now += frame_60ms;
        let _ = session.update_simulated(frame_60ms, now, &camera);
    }
    assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));
    assert_eq!(
        session.visual_entity_mps(LOCAL_PLAYER_ID),
        Some((ACTIVE_MPS.0 as f32, ACTIVE_MPS.1 as f32))
    );
}

#[test]
fn s2c_pos_min_hard_snap_and_sync_world_clear_all() {
    let (mut session, camera) = setup_session();
    let base = Instant::now();
    let baseline = session.update_simulated(Duration::ZERO, base, &camera);
    let base_mesh_x = mesh_translation_x(&baseline, LOCAL_PLAYER_ID);

    // 1. Seed SmoothDrift (-80 MPS), then deliver HardSnap (+450 MPS > 400).
    session.reconciler.apply_event(ReconcileEvent::smooth_drift(
        LOCAL_PLAYER_ID,
        (ACTIVE_MPS.0 - 80, ACTIVE_MPS.1),
        ACTIVE_MPS,
    ));
    assert_ne!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));

    let snap_pos_1 = (ACTIVE_MPS.0 + 450, ACTIVE_MPS.1);
    assert!(session.feed_network_frame(&encode_s2c(&pos_min_packet(
        LOCAL_PLAYER_ID,
        snap_pos_1.0,
        snap_pos_1.1,
        false
    ))));
    assert_eq!(entity_mps(&session, LOCAL_PLAYER_ID), snap_pos_1);
    assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));

    let snap_frame = session.update_simulated(Duration::ZERO, base, &camera);
    assert_eq!(
        overlay_base_world_x(&snap_frame, LOCAL_PLAYER_ID),
        snap_pos_1.0
    );
    assert!(
        (mesh_translation_x(&snap_frame, LOCAL_PLAYER_ID) - (base_mesh_x + 450.0)).abs() < 1e-3,
        "HardSnap must update RenderFrame mesh X immediately"
    );

    // 2. Seed SmoothDrift (-80 MPS), then deliver flag_bit30 == true (+16 MPS) -> HardSnap.
    session.reconciler.apply_event(ReconcileEvent::smooth_drift(
        LOCAL_PLAYER_ID,
        (snap_pos_1.0 - 80, snap_pos_1.1),
        snap_pos_1,
    ));
    assert_ne!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));

    let snap_pos_2 = (snap_pos_1.0 + 16, snap_pos_1.1);
    assert!(session.feed_network_frame(&encode_s2c(&pos_min_packet(
        LOCAL_PLAYER_ID,
        snap_pos_2.0,
        snap_pos_2.1,
        true
    ))));
    assert_eq!(entity_mps(&session, LOCAL_PLAYER_ID), snap_pos_2);
    assert_eq!(session.reconciler.offset(LOCAL_PLAYER_ID), (0.0, 0.0));

    // 3. Seed SmoothDrift (-80 MPS), then deliver S2C 0x22 (SyncWorld) -> ClearAll.
    session.reconciler.apply_event(ReconcileEvent::smooth_drift(
        LOCAL_PLAYER_ID,
        (snap_pos_2.0 - 80, snap_pos_2.1),
        snap_pos_2,
    ));
    assert!(session.reconciler.active_offset_count() > 0);

    assert!(session.feed_network_frame(&encode_s2c(&sync_world_packet(101, ACTIVE_CENTER))));
    assert_eq!(session.reconciler.active_offset_count(), 0);
}

#[test]
fn spawn_with_state_flags_0006_is_running() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(session.feed_network_frame(&encode_s2c(&sync_world_packet(100, ACTIVE_CENTER))));
    assert!(
        session.feed_network_frame(&encode_s2c(&local_player_sync_packet_with_flags(
            LOCAL_PLAYER_ID,
            ACTIVE_MPS,
            0x0006
        )))
    );
    let local_key = session.sim.world.local_player.expect("local player");
    assert!(session.sim.world.get(local_key).expect("local").run_mode);
}

#[test]
fn toggle_run_mode_queues_exact_c2s_0x24_run_then_walk() {
    let (mut session, _camera) = setup_session();
    let mut encoder = ProtocolDispatcher::new();

    assert_eq!(session.toggle_run_mode(), Some(true));
    let first = session.drain_outbound_packets();
    assert_eq!(first.len(), 1);
    let wire_run = encoder
        .encode_c2s(&first[0])
        .expect("C2S 0x24 Run must encode");
    assert_eq!(wire_run.len(), 18);
    assert_eq!(wire_run[0], 0x24);
    assert_eq!(&wire_run[1..5], &LOCAL_PLAYER_ID.to_le_bytes());
    assert_eq!(wire_run[5], 3);
    assert!(wire_run[6..18].iter().all(|&b| b == 0));

    assert_eq!(session.toggle_run_mode(), Some(false));
    let second = session.drain_outbound_packets();
    assert_eq!(second.len(), 1);
    let wire_walk = encoder
        .encode_c2s(&second[0])
        .expect("C2S 0x24 Walk must encode");
    assert_eq!(wire_walk.len(), 18);
    assert_eq!(wire_walk[0], 0x24);
    assert_eq!(&wire_walk[1..5], &LOCAL_PLAYER_ID.to_le_bytes());
    assert_eq!(wire_walk[5], 4);
    assert!(wire_walk[6..18].iter().all(|&b| b == 0));
}

#[test]
fn local_hard_snap_stops_click_walk() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(open_active_grid());

    let target_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 96, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, target_screen));
    let local_key = session.sim.world.local_player.expect("local player");
    assert_eq!(
        session.sim.world.get(local_key).expect("local").doing,
        NpcDoing::Walk
    );

    assert!(session.feed_network_frame(&encode_s2c(&pos_min_packet(
        LOCAL_PLAYER_ID,
        ACTIVE_MPS.0 + 450,
        ACTIVE_MPS.1,
        false
    ))));

    let local = session.sim.world.get(local_key).expect("local");
    assert_eq!(local.doing, NpcDoing::Stand);
    assert_eq!(local.target_mps, None);
}
