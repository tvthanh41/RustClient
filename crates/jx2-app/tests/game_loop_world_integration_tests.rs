//! `TASK-11-07-03`: Cross-crate integration tests for `jx2_app::GameSession` driving
//! `jx2_world::WorldSimulation` via `jx2_app::GameLoop`, backed by real client PAKs.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::game_loop::DEFAULT_MAX_TICKS_PER_FRAME;
use jx2_app::{GameSession, MAX_VISUAL_FRAME_DELTA_MS};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync,
    S2cNpcRemoveSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{IsometricCamera, RegionCoord, SceneItem};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{EntityVisualModel, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const DUMMY_ID: u32 = 0x2001;
const WOODEN_DUMMY_SETTING_IDX: u32 = (4u32 << 16) | 1;
const WASP_SETTING_IDX: u32 = (6u32 << 16) | 1;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-07-03: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-07-03: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-07-03: cannot open {pak_name}: {e}"));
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

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let bytes = encode_s2c(packet);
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
        life: 0,
        field_27: 0,
        mana: 0,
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

fn npc_normal_sync_packet(
    id: u32,
    npc_setting_idx: u32,
    mps: (i32, i32),
    dir: u8,
    life_percent: u8,
    name: &str,
) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
            dir,
            flag_bit30: false,
        },
        npc_setting_idx,
        kind: 3,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 5,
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
        name: name.to_string(),
    }))
}

fn setup_world_with_npc(sim: &mut WorldSimulation, npc_setting_idx: u32, mps: (i32, i32)) {
    assert!(feed_packet(sim, &sync_world_packet(100, ACTIVE_CENTER)));
    assert!(feed_packet(
        sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    assert!(feed_packet(
        sim,
        &npc_normal_sync_packet(DUMMY_ID, npc_setting_idx, mps, 16, 100, "Actor")
    ));
}

fn cached_npc_timing(session: &GameSession, dw_id: u32) -> (f32, f32) {
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("npc entity must exist");
    match &session
        .sim
        .render_bridge
        .get_visual(key)
        .expect("npc visual must be cached")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => {
            let clip_dur = model
                .get_active_clip()
                .expect("active clip must exist")
                .total_duration_ms();
            (model.elapsed_ms, clip_dur)
        }
        other => panic!("expected NormalNpc visual model, got {other:?}"),
    }
}

#[test]
fn one_second_runs_eighteen_ticks_and_crosses_once() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let start_mps = (3 * 512 + 160, 4 * 1024 - 16);
    setup_world_with_npc(&mut session.sim, WASP_SETTING_IDX, start_mps);

    let wasp_key = session
        .sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wasp must be spawned");
    assert_eq!(
        session.sim.world.get(wasp_key).unwrap().spatial.region,
        RegionCoord::new(3, 3)
    );
    assert_eq!(
        session.sim.world.get(wasp_key).unwrap().region_slot,
        Some(0)
    );
    let walk_speed = session.sim.world.get(wasp_key).unwrap().walk_speed;
    assert!(walk_speed > 0, "wasp walk_speed must be positive");

    let walk_pkt = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id: DUMMY_ID,
        cmd_kind: NpcCommandKind::MoveTo,
        param_x: start_mps.0,
        param_y: 4 * 1024 + 960,
        param_z: 0,
        extra: 0,
        skill_params: None,
    });
    assert!(feed_packet(&mut session.sim, &walk_pkt));
    assert_eq!(
        session.sim.world.get(wasp_key).unwrap().doing,
        NpcDoing::Walk
    );
    assert_eq!(session.sim.world.get(wasp_key).unwrap().cur_frame, 0);

    let camera = IsometricCamera::with_focus(start_mps.0, start_mps.1, 1280, 720);
    let base = Instant::now();
    let frame_dt = Duration::from_millis(50);

    let mut prev_slot = session.sim.world.get(wasp_key).unwrap().region_slot;
    let mut prev_cur_frame = session.sim.world.get(wasp_key).unwrap().cur_frame;
    let mut cross_count = 0u32;

    for i in 1..=20 {
        let prev_rate = session.sim.loop_rate;
        let _frame = session.update_simulated(frame_dt, base + frame_dt * i, &camera);
        let ticks_this_frame = (session.sim.loop_rate - prev_rate) as u32;

        let wasp = session.sim.world.get(wasp_key).unwrap();
        assert_eq!(
            wasp.doing,
            NpcDoing::Walk,
            "frame {i}: walk_speed={walk_speed}, pos={:?}, region={:?}",
            wasp.mps_pos(),
            wasp.spatial.region
        );
        assert_eq!(
            wasp.cur_frame,
            prev_cur_frame + ticks_this_frame,
            "entity must advance exactly once per tick without double-ticking on crossing"
        );
        if wasp.region_slot != prev_slot {
            cross_count += 1;
            assert_eq!(prev_slot, Some(0));
            assert_eq!(wasp.region_slot, Some(1));
            prev_slot = wasp.region_slot;
        }
        prev_cur_frame = wasp.cur_frame;
    }

    assert_eq!(session.sim.loop_rate, 18);
    assert_eq!(cross_count, 1);

    let wasp = session.sim.world.get(wasp_key).unwrap();
    assert_eq!(wasp.spatial.region, RegionCoord::new(3, 4));
    assert_eq!(wasp.region_slot, Some(1));
    assert_eq!(wasp.last_active_tick, Some(18));
    assert_eq!(wasp.cur_frame, 18);
}

#[test]
fn single_stall_respects_existing_catchup_cap() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let dummy_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    setup_world_with_npc(&mut session.sim, WOODEN_DUMMY_SETTING_IDX, dummy_mps);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let base = Instant::now();

    // Seed visual cache with zero dt so elapsed_ms starts at 0.0 before the 1s stall.
    let _ = session.update_simulated(Duration::ZERO, base, &camera);
    let (initial_elapsed, clip_dur) = cached_npc_timing(&session, DUMMY_ID);
    assert_eq!(initial_elapsed, 0.0);
    assert!(
        clip_dur > MAX_VISUAL_FRAME_DELTA_MS,
        "Wooden Dummy Stand clip duration ({clip_dur} ms) must exceed MAX_VISUAL_FRAME_DELTA_MS so capping is observable"
    );

    let stall = Duration::from_secs(1);
    let _ = session.update_simulated(stall, base + stall, &camera);
    assert_eq!(
        session.sim.loop_rate,
        u64::from(DEFAULT_MAX_TICKS_PER_FRAME)
    );
    let (elapsed_after_stall, _) = cached_npc_timing(&session, DUMMY_ID);
    assert!(
        (elapsed_after_stall - MAX_VISUAL_FRAME_DELTA_MS).abs() < 1e-3,
        "1s stall visual advance must be capped at {MAX_VISUAL_FRAME_DELTA_MS} ms, got {elapsed_after_stall}"
    );

    // Following zero-delta frame must not replay dropped accumulator debt.
    let _ = session.update_simulated(Duration::ZERO, base + stall, &camera);
    assert_eq!(
        session.sim.loop_rate,
        u64::from(DEFAULT_MAX_TICKS_PER_FRAME)
    );
    let (elapsed_after_zero, _) = cached_npc_timing(&session, DUMMY_ID);
    assert_eq!(elapsed_after_zero, elapsed_after_stall);
}

#[test]
fn visual_frame_delta_is_consumed_once() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let dummy_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    setup_world_with_npc(&mut session.sim, WOODEN_DUMMY_SETTING_IDX, dummy_mps);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let base = Instant::now();
    let dt = Duration::from_millis(30);

    let _ = session.update_simulated(dt, base + dt, &camera);
    assert_eq!(session.sim.loop_rate, 0);

    let (elapsed_after_step, clip_dur) = cached_npc_timing(&session, DUMMY_ID);
    assert!(clip_dur > 30.0);
    let expected = 30.0 % clip_dur;
    assert!(
        (elapsed_after_step - expected).abs() < 1e-3,
        "expected elapsed_ms={expected}, got {elapsed_after_step}"
    );

    // Direct collect_scene must not consume or advance elapsed_ms.
    let _ = session.sim.render_bridge.collect_scene(
        &session.sim.world,
        &camera,
        &session.sim.palette,
        &session.sim.overhead_options,
    );
    let (elapsed_after_collect, _) = cached_npc_timing(&session, DUMMY_ID);
    assert_eq!(elapsed_after_collect, elapsed_after_step);
}

#[test]
fn framed_spawn_render_and_remove_across_session() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let dummy_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    setup_world_with_npc(&mut session.sim, WOODEN_DUMMY_SETTING_IDX, dummy_mps);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let base = Instant::now();
    let frame_dt = Duration::from_millis(16);

    let frame = session.update_simulated(frame_dt, base + frame_dt, &camera);
    assert!(!frame.local_sleep_effect_active);
    assert!(
        frame
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)
                && matches!(item.item, SceneItem::Mesh(_))),
        "scene must contain mesh item for spawned dummy"
    );
    assert!(
        frame
            .overlays
            .iter()
            .any(|overlay| overlay.entity_id == DUMMY_ID),
        "overlays must contain spawned dummy"
    );

    let remove_pkt = ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: DUMMY_ID });
    assert!(feed_packet(&mut session.sim, &remove_pkt));

    let after = session.update_simulated(frame_dt, base + frame_dt * 2, &camera);
    assert!(
        !after
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)),
        "scene must omit removed dummy"
    );
    assert!(
        !after
            .overlays
            .iter()
            .any(|overlay| overlay.entity_id == DUMMY_ID),
        "overlays must omit removed dummy"
    );
}
