//! `TASK-12-04-03`: Integration tests for click-to-move, walk/run toggle,
//! blocking gates, 2-tick debounce, A* `AutoMoveController`, and outbound `C2S 0x24`
//! packets in `jx2_app::GameSession`.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::GameSession;
use jx2_nav::{AutoMoveController, AutoMoveState, MapRegionRect, ObstacleGrid};
use jx2_protocol::npc::{NpcCommandKind, PackedNpcPosition, S2cNpcPosMinSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::{IsometricCamera, ObstacleKind, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const TICK_STEP: Duration = Duration::from_millis(56);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-12-04-03: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-12-04-03: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-12-04-03: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    sim.feed_network_frame(&bytes)
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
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
        state_flags: 0x0001,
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

fn setup_session() -> (GameSession, IsometricCamera) {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    (session, camera)
}

fn local_player_doing(session: &GameSession) -> NpcDoing {
    let key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    session
        .sim
        .world
        .get(key)
        .expect("local player entity must exist")
        .doing
}

fn local_player_mps(session: &GameSession) -> (i32, i32) {
    let key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let pos = session
        .sim
        .world
        .get(key)
        .expect("local player entity must exist")
        .mps_pos();
    (pos.x, pos.y)
}

fn build_wall_grid() -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
        ACTIVE_CENTER.rx,
        ACTIVE_CENTER.ry,
    ));
    grid.insert_raw_region(ACTIVE_CENTER, [[0u8; 32]; 16]);
    for dy in -2..=2 {
        grid.set_dynamic_obstacle(
            ACTIVE_MPS.0 + 64,
            ACTIVE_MPS.1 + dy * 32,
            ObstacleKind::Normal,
        )
        .expect("wall cell must be inside active region");
    }
    grid
}

#[test]
fn direct_screen_click_predicts_walk_and_queues_move_to() {
    let (mut session, camera) = setup_session();
    let target = (ACTIVE_MPS.0 + 96, ACTIVE_MPS.1 + 32);
    let screen = camera.world_to_screen(WorldMpsCoord::new_2d(target.0, target.1));

    assert!(session.request_click_move(&camera, screen));
    assert_eq!(local_player_doing(&session), NpcDoing::Walk);

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    match &packets[0] {
        ClientPacket::NpcImmedCommandSync(pkt) => {
            assert_eq!(pkt.npc_id, LOCAL_PLAYER_ID);
            assert_eq!(pkt.cmd_kind, NpcCommandKind::MoveTo);
            assert!((pkt.param_x - target.0).abs() <= 1);
            assert!((pkt.param_y - target.1).abs() <= 1);
            assert_eq!(pkt.param_z, 0);
        }
        other => panic!("expected NpcImmedCommandSync, got {other:?}"),
    }

    assert!(
        session.drain_outbound_packets().is_empty(),
        "drain_outbound_packets must empty the buffer"
    );
}

#[test]
fn walk_run_toggle_updates_active_doing_and_next_packet() {
    let (mut session, camera) = setup_session();
    let base = Instant::now();

    let first_target = (ACTIVE_MPS.0 + 96, ACTIVE_MPS.1);
    let first_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(first_target.0, first_target.1));
    assert!(session.request_click_move(&camera, first_screen));
    assert_eq!(local_player_doing(&session), NpcDoing::Walk);
    let _ = session.drain_outbound_packets();

    assert_eq!(session.toggle_run_mode(), Some(true));
    assert_eq!(
        local_player_doing(&session),
        NpcDoing::Run,
        "toggling while walking must flip active doing to Run"
    );

    // Advance >= 2 ticks to clear debounce before issuing second click.
    session.update_simulated(TICK_STEP * 2, base + TICK_STEP * 2, &camera);

    let second_target = (ACTIVE_MPS.0 + 160, ACTIVE_MPS.1 + 48);
    let second_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(second_target.0, second_target.1));
    assert!(session.request_click_move(&camera, second_screen));
    assert_eq!(local_player_doing(&session), NpcDoing::Run);

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    match &packets[0] {
        ClientPacket::NpcImmedCommandSync(pkt) => {
            assert_eq!(pkt.cmd_kind, NpcCommandKind::MoveTo);
            assert_eq!(pkt.param_z, 1);
        }
        other => panic!("expected NpcImmedCommandSync, got {other:?}"),
    }
}

#[test]
fn blocking_gates_prevent_click_and_preserve_active_automove() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(build_wall_grid());

    let dest_behind_wall = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    assert!(session
        .request_automove(dest_behind_wall)
        .expect("request_automove must succeed"));
    assert!(session.auto_move.is_active());
    let _ = session.drain_outbound_packets();

    let key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let direct_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 - 64, ACTIVE_MPS.1));

    for blocked_doing in [NpcDoing::Death, NpcDoing::Stall, NpcDoing::Hurt] {
        session.sim.world.get_mut(key).unwrap().doing = blocked_doing;
        assert!(
            !session.request_click_move(&camera, direct_screen),
            "click must be rejected in {blocked_doing:?}"
        );
        assert!(session.drain_outbound_packets().is_empty());
        assert!(
            session.auto_move.is_active(),
            "blocked click in {blocked_doing:?} must not cancel active AutoMoveController"
        );
    }

    let player = session.sim.world.get_mut(key).unwrap();
    player.doing = NpcDoing::Stand;
    player.immobilize_root = true;
    assert!(!session.request_click_move(&camera, direct_screen));
    assert!(session.drain_outbound_packets().is_empty());
    assert!(
        session.auto_move.is_active(),
        "immobilize_root must not cancel active AutoMoveController"
    );

    let player = session.sim.world.get_mut(key).unwrap();
    player.immobilize_root = false;
    player.attr_c2 |= 1;
    assert!(!session.request_click_move(&camera, direct_screen));
    assert!(session.drain_outbound_packets().is_empty());
    assert!(
        session.auto_move.is_active(),
        "attr_c2 & 1 must not cancel active AutoMoveController"
    );
}

#[test]
fn two_tick_debounce_suppresses_immediate_reclick_until_tick_two() {
    let (mut session, camera) = setup_session();
    let base = Instant::now();

    let target_a = camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 64, ACTIVE_MPS.1));
    let target_b = camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0, ACTIVE_MPS.1 + 64));
    let target_c =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 64, ACTIVE_MPS.1 + 64));

    assert!(session.request_click_move(&camera, target_a));
    session.update_simulated(TICK_STEP, base + TICK_STEP, &camera);
    assert!(
        !session.request_click_move(&camera, target_b),
        "click at tick 1 must be debounced"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);

    session.update_simulated(TICK_STEP, base + TICK_STEP * 2, &camera);
    assert!(
        session.request_click_move(&camera, target_c),
        "click at tick 2 must succeed"
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
}

#[test]
fn blocked_los_starts_astar_automove_and_manual_click_cancels_it() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(build_wall_grid());
    assert!(session.set_run_mode(true));

    let dest_behind_wall = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    let wall_screen = camera.world_to_screen(WorldMpsCoord::new_2d(
        dest_behind_wall.0,
        dest_behind_wall.1,
    ));
    assert!(session.request_click_move(&camera, wall_screen));
    assert!(session.auto_move.is_active());

    let mut emitted_move_packets = session.drain_outbound_packets();
    assert_eq!(emitted_move_packets.len(), 1);

    let base = Instant::now();
    let mut now = base;
    for _ in 0..80 {
        now += TICK_STEP;
        session.update_simulated(TICK_STEP, now, &camera);
        emitted_move_packets.extend(session.drain_outbound_packets());
        if session.auto_move.state() == AutoMoveState::Arrived {
            break;
        }
    }

    assert_eq!(session.auto_move.state(), AutoMoveState::Arrived);
    assert!(
        emitted_move_packets.len() >= 2,
        "multi-waypoint auto-move must emit multiple C2S 0x24 packets, got {}",
        emitted_move_packets.len()
    );
    let end_pos = local_player_mps(&session);
    assert!(
        (end_pos.0 - dest_behind_wall.0).abs() <= 32
            && (end_pos.1 - dest_behind_wall.1).abs() <= 32,
        "player should arrive near destination around the wall, got {end_pos:?}"
    );

    // Start a fresh auto-move back across the wall, then cancel it with a direct click.
    now += TICK_STEP * 2;
    session.update_simulated(TICK_STEP * 2, now, &camera);
    let return_screen = camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, return_screen));
    assert!(session.auto_move.is_active());
    let _ = session.drain_outbound_packets();

    now += TICK_STEP * 2;
    session.update_simulated(TICK_STEP * 2, now, &camera);
    let cur = local_player_mps(&session);
    let redirect_target = (cur.0 + 64, cur.1);
    let redirect_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(redirect_target.0, redirect_target.1));
    assert!(session.request_click_move(&camera, redirect_screen));
    assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);

    let redirect_packets = session.drain_outbound_packets();
    assert_eq!(redirect_packets.len(), 1);
    match &redirect_packets[0] {
        ClientPacket::NpcImmedCommandSync(pkt) => {
            assert_eq!(pkt.cmd_kind, NpcCommandKind::MoveTo);
            assert!((pkt.param_x - redirect_target.0).abs() <= 1);
            assert!((pkt.param_y - redirect_target.1).abs() <= 1);
        }
        other => panic!("expected NpcImmedCommandSync, got {other:?}"),
    }
}

#[test]
fn deferred_debounce_waypoint_flushes_at_tick_two_and_direct_cancel_clears_stale_sync() {
    let (mut session, camera) = setup_session();
    let base = Instant::now();

    // Tick 0: direct click emits 1 packet and arms the 2-tick debounce.
    let direct_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 32, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, direct_screen));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    // Tick 1: start auto-move while debounced; local movement begins immediately with 0 new packets.
    session.update_simulated(TICK_STEP, base + TICK_STEP, &camera);
    session.sim.world.obstacle_grid = Some(build_wall_grid());
    let dest_behind_wall = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    assert!(session
        .request_automove(dest_behind_wall)
        .expect("request_automove must succeed"));
    assert!(session.auto_move.is_active());
    assert_eq!(local_player_doing(&session), NpcDoing::Walk);
    assert!(
        session.drain_outbound_packets().is_empty(),
        "debounced waypoint transition at tick 1 must defer packet emission"
    );

    // Tick 2: drive_automove_tick flushes the deferred C2S 0x24 packet.
    session.update_simulated(TICK_STEP, base + TICK_STEP * 2, &camera);
    let flushed = session.drain_outbound_packets();
    assert_eq!(
        flushed.len(),
        1,
        "tick 2 must flush the deferred waypoint C2S 0x24 packet"
    );
    assert!(matches!(
        &flushed[0],
        ClientPacket::NpcImmedCommandSync(pkt)
            if pkt.npc_id == LOCAL_PLAYER_ID && pkt.cmd_kind == NpcCommandKind::MoveTo
    ));

    // Direct session.auto_move.cancel() before tick 2 must prevent a stale deferred flush.
    let (mut session2, camera2) = setup_session();
    let base2 = Instant::now();
    let direct_screen2 =
        camera2.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 32, ACTIVE_MPS.1));
    assert!(session2.request_click_move(&camera2, direct_screen2));
    assert_eq!(session2.drain_outbound_packets().len(), 1);

    session2.update_simulated(TICK_STEP, base2 + TICK_STEP, &camera2);
    session2.sim.world.obstacle_grid = Some(build_wall_grid());
    assert!(session2
        .request_automove(dest_behind_wall)
        .expect("request_automove must succeed"));
    assert!(session2.drain_outbound_packets().is_empty());

    session2.auto_move.cancel();
    session2.update_simulated(TICK_STEP, base2 + TICK_STEP * 2, &camera2);
    assert!(
        session2.drain_outbound_packets().is_empty(),
        "direct auto_move.cancel() must clear stale pending_waypoint_sync without flushing"
    );
}

#[test]
fn automove_stuck_ticks_cancel_when_player_cannot_progress() {
    let (mut session, camera) = setup_session();
    session.auto_move = AutoMoveController::with_stuck_cancel_ticks(3);
    session.sim.world.obstacle_grid = Some(build_wall_grid());

    let dest_behind_wall = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    assert!(session
        .request_automove(dest_behind_wall)
        .expect("request_automove must succeed"));
    assert!(session.auto_move.is_active());

    let key = session
        .sim
        .world
        .local_player
        .expect("local player must exist");
    let player = session.sim.world.get_mut(key).unwrap();
    player.doing = NpcDoing::Stand;
    player.immobilize_root = true;

    let base = Instant::now();
    for tick in 1..=4 {
        session.update_simulated(TICK_STEP, base + TICK_STEP * tick, &camera);
    }

    assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);
}

#[test]
fn drain_outbound_packets_combines_world_npc_request_and_move_command() {
    let (mut session, camera) = setup_session();
    let unknown_npc_id = 0xDEAD_BEEF;
    assert!(feed_packet(
        &mut session.sim,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: unknown_npc_id,
            position: PackedNpcPosition {
                mps_x: ACTIVE_MPS.0 as u32,
                mps_y: ACTIVE_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: 0,
            flags2: 0,
        })
    ));

    let target_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 + 64, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, target_screen));

    let packets = session.drain_outbound_packets();
    assert_eq!(packets.len(), 2);
    assert!(matches!(
        packets[0],
        ClientPacket::NpcRequest(req) if req.id == unknown_npc_id
    ));
    assert!(matches!(
        &packets[1],
        ClientPacket::NpcImmedCommandSync(pkt)
            if pkt.npc_id == LOCAL_PLAYER_ID && pkt.cmd_kind == NpcCommandKind::MoveTo
    ));
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn reset_movement_state_cancels_automove_and_clears_debounce() {
    let (mut session, camera) = setup_session();
    session.sim.world.obstacle_grid = Some(build_wall_grid());

    let dest_behind_wall = (ACTIVE_MPS.0 + 128, ACTIVE_MPS.1);
    assert!(session
        .request_automove(dest_behind_wall)
        .expect("request_automove must succeed"));
    assert!(session.auto_move.is_active());
    assert_eq!(session.drain_outbound_packets().len(), 1);

    session.reset_movement_state();
    assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);
    assert!(!session.auto_move.is_active());

    // Same-tick click must succeed immediately because reset_movement_state cleared debounce.
    let target_screen =
        camera.world_to_screen(WorldMpsCoord::new_2d(ACTIVE_MPS.0 - 64, ACTIVE_MPS.1));
    assert!(session.request_click_move(&camera, target_screen));
    assert_eq!(session.drain_outbound_packets().len(), 1);
}
