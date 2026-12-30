//! `TASK-11-07-02`: `WorldSimulation` facade integration tests backed by real client PAKs.
//!
//! Real-asset fixtures fail loudly via `assert!` when unavailable.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::npc::{
    C2sNpcRequest, NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync,
    S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcRemoveSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{IsometricCamera, LogicalAction, RegionCoord, SceneItem};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    clip_metadata_from_clip, load_normal_npc_model, ticks_from_clip_metadata, EntityVisualModel,
    NpcDoing, WorldRenderBridge, WorldSimulation, WorldState, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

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
        "TASK-11-07-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-07-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-07-02: cannot open {pak_name}: {e}"));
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
    npc_normal_sync_packet_with_title(id, npc_setting_idx, mps, dir, life_percent, "", name)
}

fn npc_normal_sync_packet_with_title(
    id: u32,
    npc_setting_idx: u32,
    mps: (i32, i32),
    dir: u8,
    life_percent: u8,
    title: &str,
    name: &str,
) -> ServerPacket {
    npc_normal_sync_packet_with_title_and_state(
        id,
        npc_setting_idx,
        mps,
        dir,
        life_percent,
        title,
        name,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
fn npc_normal_sync_packet_with_title_and_state(
    id: u32,
    npc_setting_idx: u32,
    mps: (i32, i32),
    dir: u8,
    life_percent: u8,
    title: &str,
    name: &str,
    state_byte: u8,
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
        state_byte,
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
        title: title.to_string(),
        name: name.to_string(),
    }))
}

fn expected_wasp_attack_ticks(vfs: &VirtualFileSystem, sim: &WorldSimulation) -> u16 {
    let validated = load_normal_npc_model(
        vfs,
        sim.render_bridge.registry(),
        "大黄蜂",
        LogicalAction::Attack1,
    )
    .expect("wasp Attack1 model");
    let clip = validated
        .model
        .get_active_clip()
        .expect("wasp Attack1 active clip");
    let meta = clip_metadata_from_clip(
        LogicalAction::Attack1,
        clip,
        validated.resolved.speed_percent,
    )
    .expect("wasp Attack1 clip metadata");
    let ticks = ticks_from_clip_metadata(&meta).expect("wasp Attack1 ticks");
    assert!(ticks > 0);
    ticks
}

struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_11_07_02_{tag}_{}_{id}", std::process::id()));
        if root.exists() {
            let _ = std::fs::remove_dir_all(&root);
        }
        std::fs::create_dir_all(&root).expect("overlay scratch dir");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for OverlayGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn overlay_vfs_with(
    guard: &OverlayGuard,
    virtual_path: &str,
    bytes: &[u8],
) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-07-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let disk_path = virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(guard.path().to_path_buf(), |p, s| p.join(s));
    std::fs::create_dir_all(disk_path.parent().expect("overlay parent")).expect("overlay dirs");
    std::fs::write(&disk_path, bytes).expect("overlay file");

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(guard.path(), FindFileMode::DiskFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-07-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-07-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn setup_world_with_dummy(sim: &mut WorldSimulation) -> (i32, i32) {
    let dummy_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    assert!(feed_packet(sim, &sync_world_packet(100, ACTIVE_CENTER)));
    assert!(feed_packet(
        sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    assert!(feed_packet(
        sim,
        &npc_normal_sync_packet(
            DUMMY_ID,
            WOODEN_DUMMY_SETTING_IDX,
            dummy_mps,
            16,
            100,
            "Dummy"
        )
    ));
    dummy_mps
}

#[test]
fn step_ticks_advances_loop_rate_and_zero_is_noop() {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    assert_eq!(sim.loop_rate, 0);

    sim.step_ticks(0);
    assert_eq!(sim.loop_rate, 0);

    sim.step_ticks(1);
    assert_eq!(sim.loop_rate, 1);

    sim.step_ticks(18);
    assert_eq!(sim.loop_rate, 19);
}

#[test]
fn feed_frame_ingests_and_spawns_entity() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let wasp_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(DUMMY_ID, WASP_SETTING_IDX, wasp_mps, 16, 100, "Wasp")
    ));

    let wasp_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wasp must be spawned");
    assert_eq!(
        sim.render_bridge.cached_visual_count(),
        0,
        "feed_network_frame must prepare durations without populating visual cache"
    );

    {
        let wasp = sim.world.get(wasp_key).expect("wasp entity exists");
        assert_eq!(wasp.npc_res_type, "大黄蜂");
        assert!(
            wasp.action_durations.prepared_states() > 0,
            "action_durations must be prepared during feed_network_frame without render_snapshot"
        );
        assert_eq!(wasp.total_frames, 0);
    }
    assert_eq!(sim.world.duration_fallback_count(DUMMY_ID), Some(0));

    let validated = load_normal_npc_model(
        &vfs,
        sim.render_bridge.registry(),
        "大黄蜂",
        LogicalAction::Attack1,
    )
    .expect("wasp Attack1 model");
    let clip = validated
        .model
        .get_active_clip()
        .expect("wasp Attack1 active clip");
    let meta = clip_metadata_from_clip(
        LogicalAction::Attack1,
        clip,
        validated.resolved.speed_percent,
    )
    .expect("wasp Attack1 clip metadata");
    let expected_attack_ticks = ticks_from_clip_metadata(&meta).expect("wasp Attack1 ticks");
    assert!(expected_attack_ticks > 0);
    assert_eq!(
        sim.world
            .get(wasp_key)
            .expect("wasp entity exists")
            .action_durations
            .frames_for(NpcDoing::Attack),
        Some(expected_attack_ticks)
    );

    let attack_pkt = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id: DUMMY_ID,
        cmd_kind: NpcCommandKind::Attack,
        param_x: ACTIVE_MPS.0,
        param_y: ACTIVE_MPS.1,
        param_z: 0,
        extra: 0,
        skill_params: Some((0, 0)),
    });
    assert!(feed_packet(&mut sim, &attack_pkt));

    let wasp = sim.world.get(wasp_key).expect("wasp entity exists");
    assert_eq!(wasp.doing, NpcDoing::Attack);
    assert!(wasp.total_frames > 0);
    assert_eq!(wasp.total_frames, u32::from(expected_attack_ticks));
    assert_eq!(sim.world.duration_fallback_count(DUMMY_ID), Some(0));

    // Stepping advances the Wasp Attack FSM and returns to Stand once total_frames elapses.
    assert!(expected_attack_ticks > 1);
    sim.step_ticks(1);
    {
        let wasp = sim.world.get(wasp_key).expect("wasp entity exists");
        assert_eq!(wasp.doing, NpcDoing::Attack);
        assert_eq!(wasp.cur_frame, 1);
        assert_eq!(wasp.last_active_tick, Some(1));
    }
    sim.step_ticks(u32::from(expected_attack_ticks) - 1);
    {
        let wasp = sim.world.get(wasp_key).expect("wasp entity exists");
        assert_eq!(wasp.doing, NpcDoing::Stand);
        assert_eq!(wasp.cur_frame, 0);
        assert_eq!(wasp.total_frames, 0);
        assert_eq!(
            wasp.last_active_tick,
            Some(u64::from(expected_attack_ticks))
        );
    }
}

#[test]
fn render_snapshot_contains_scene_and_overlays() {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    setup_world_with_dummy(&mut sim);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);

    let frame = sim.render_snapshot(&camera, 16.0);
    assert!(
        frame
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)
                && matches!(item.item, SceneItem::Mesh(_))),
        "render_snapshot scene must contain mesh item for dummy dw_id"
    );
    assert!(
        frame
            .overlays
            .iter()
            .any(|overlay| overlay.entity_id == DUMMY_ID),
        "render_snapshot overlays must contain entry for dummy dw_id"
    );

    let remove_pkt = ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: DUMMY_ID });
    assert!(feed_packet(&mut sim, &remove_pkt));

    let after_remove = sim.render_snapshot(&camera, 16.0);
    assert!(
        !after_remove
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)),
        "scene must omit removed dummy"
    );
    assert!(
        !after_remove
            .overlays
            .iter()
            .any(|overlay| overlay.entity_id == DUMMY_ID),
        "overlays must omit removed dummy"
    );
}

#[test]
fn render_snapshot_does_not_step_simulation() {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    setup_world_with_dummy(&mut sim);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);

    let dummy_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wooden dummy must be spawned");
    sim.step_ticks(3);
    let rate_before = sim.loop_rate;
    let cur_frame_before = sim.world.get(dummy_key).unwrap().cur_frame;
    assert_eq!(cur_frame_before, 3);
    assert_eq!(sim.world.get(dummy_key).unwrap().last_active_tick, Some(3));

    let _ = sim.render_snapshot(&camera, 25.0);
    let elapsed_after_first = match &sim
        .render_bridge
        .get_visual(dummy_key)
        .expect("dummy cached after render_snapshot")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc model, got {other:?}"),
    };
    assert!((elapsed_after_first - 25.0).abs() < 1e-4);
    assert_eq!(sim.loop_rate, rate_before);
    assert_eq!(
        sim.world.get(dummy_key).unwrap().cur_frame,
        cur_frame_before
    );

    let _ = sim.render_snapshot(&camera, 25.0);
    let elapsed_after_second = match &sim
        .render_bridge
        .get_visual(dummy_key)
        .expect("dummy still cached")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc model, got {other:?}"),
    };
    assert!((elapsed_after_second - 50.0).abs() < 1e-4);
    assert_eq!(sim.loop_rate, rate_before);
    assert_eq!(
        sim.world.get(dummy_key).unwrap().cur_frame,
        cur_frame_before
    );

    // Calling render_bridge.collect_scene directly must not advance elapsed_ms.
    let _ =
        sim.render_bridge
            .collect_scene(&sim.world, &camera, &sim.palette, &sim.overhead_options);
    let elapsed_after_collect = match &sim
        .render_bridge
        .get_visual(dummy_key)
        .expect("dummy still cached")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc model, got {other:?}"),
    };
    assert_eq!(elapsed_after_collect, elapsed_after_second);
    assert_eq!(sim.loop_rate, rate_before);
    assert_eq!(
        sim.world.get(dummy_key).unwrap().cur_frame,
        cur_frame_before
    );
}

#[test]
fn drain_outbound_returns_requests_once() {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    let unknown_id = 0x9999u32;
    let pos_min_pkt = ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id: unknown_id,
        position: PackedNpcPosition {
            mps_x: ACTIVE_MPS.0 as u32,
            mps_y: ACTIVE_MPS.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        flags1: 0,
        flags2: 0,
    });
    assert!(feed_packet(&mut sim, &pos_min_pkt));

    // Before step_ticks: drains once, then empty.
    let first = sim.drain_outbound();
    assert_eq!(first, vec![C2sNpcRequest { id: unknown_id }]);
    assert!(sim.drain_outbound().is_empty());

    // After step_ticks past cooldown: same unknown entity re-requests and drains once.
    sim.step_ticks(20);
    assert!(feed_packet(&mut sim, &pos_min_pkt));
    sim.step_ticks(1);
    let after_ticks = sim.drain_outbound();
    assert_eq!(after_ticks, vec![C2sNpcRequest { id: unknown_id }]);
    assert!(sim.drain_outbound().is_empty());
}

#[test]
fn unknown_and_malformed_frames_return_false_without_mutating_world() {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    setup_world_with_dummy(&mut sim);
    sim.step_ticks(5);

    let entity_count_before = sim.world.entity_count();
    let loop_rate_before = sim.loop_rate;
    let errors_before = sim.dispatcher.stats().error_count;
    let unknown_before = sim.dispatcher.stats().unknown_s2c_opcodes;

    assert!(!sim.feed_network_frame(&[]));
    assert_eq!(sim.dispatcher.stats().error_count, errors_before + 1);

    assert!(!sim.feed_network_frame(&[0xFF, 0x01, 0x02]));
    assert_eq!(sim.dispatcher.stats().error_count, errors_before + 2);

    assert!(!sim.feed_network_frame(&[0xa6, 5, 0, 0, 0, 1]));
    assert_eq!(sim.dispatcher.stats().error_count, errors_before + 3);
    assert_eq!(sim.dispatcher.stats().unknown_s2c_opcodes, unknown_before);

    assert_eq!(sim.world.entity_count(), entity_count_before);
    assert_eq!(sim.loop_rate, loop_rate_before);
}

#[test]
fn new_fails_loudly_on_missing_palette_ini() {
    let empty_vfs = Arc::new(VirtualFileSystem::new(
        Path::new("nonexistent_empty_vfs_root"),
        FindFileMode::PakFirst,
    ));
    let res = WorldSimulation::new(empty_vfs);
    assert!(
        res.is_err(),
        "WorldSimulation::new must fail loudly on empty VFS without palette INI"
    );

    let guard = OverlayGuard::new("invalid_palette_ini");
    let overlaid_vfs = overlay_vfs_with(&guard, "settings/npcres/character_name_color.ini", b"");
    assert!(
        WorldState::from_vfs(&overlaid_vfs).is_ok(),
        "WorldState::from_vfs must succeed with real PAKs when only palette INI is invalid"
    );
    assert!(
        WorldRenderBridge::new(Arc::clone(&overlaid_vfs)).is_ok(),
        "WorldRenderBridge::new must succeed with real PAKs when only palette INI is invalid"
    );
    let err = WorldSimulation::new(overlaid_vfs)
        .err()
        .expect("WorldSimulation::new must fail loudly when character_name_color.ini is invalid");
    assert!(
        err.to_string().contains("LEVEL_DIFF_1"),
        "expected NameColorPalette::from_vfs error, got: {err}"
    );
}

#[test]
fn feed_frame_reprepares_durations_on_identity_change() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let dummy_mps = setup_world_with_dummy(&mut sim);
    let dummy_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wooden dummy must be spawned");

    let wasp_tpl = sim
        .world
        .templates
        .get(6)
        .expect("template 6 (wasp) must exist")
        .clone();
    assert_eq!(wasp_tpl.npc_res_type, "大黄蜂");
    assert_eq!(
        sim.world.templates.res_type_override(&wasp_tpl.name),
        Some("大黄蜂")
    );

    let validated = load_normal_npc_model(
        &vfs,
        sim.render_bridge.registry(),
        "大黄蜂",
        LogicalAction::Attack1,
    )
    .expect("wasp Attack1 model");
    let clip = validated
        .model
        .get_active_clip()
        .expect("wasp Attack1 active clip");
    let meta = clip_metadata_from_clip(
        LogicalAction::Attack1,
        clip,
        validated.resolved.speed_percent,
    )
    .expect("wasp Attack1 clip metadata");
    let expected_wasp_attack_ticks = ticks_from_clip_metadata(&meta).expect("wasp Attack1 ticks");
    assert!(expected_wasp_attack_ticks > 0);

    let attack_frames_before = sim
        .world
        .get(dummy_key)
        .expect("dummy exists")
        .action_durations
        .frames_for(NpcDoing::Attack);
    assert_ne!(
        attack_frames_before,
        Some(expected_wasp_attack_ticks),
        "initial Wooden Dummy attack duration must differ from Wasp so re-preparation is observable"
    );
    let spawned_before = sim.sync.stats.spawned;
    let updated_before = sim.sync.stats.updated;

    // Update the existing entity in-place via 0x24 with title matching template 6 (`res_type_override`),
    // exercising the `(Some((bk, bid)), Some(aid)) => *bk != after_key || bid != aid` branch.
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet_with_title(
            DUMMY_ID,
            WOODEN_DUMMY_SETTING_IDX,
            dummy_mps,
            16,
            100,
            &wasp_tpl.name,
            "Dummy",
        )
    ));

    assert_eq!(
        sim.world.get_by_dw_id(DUMMY_ID),
        Some(dummy_key),
        "entity must update in-place without despawning"
    );
    assert_eq!(sim.sync.stats.spawned, spawned_before);
    assert_eq!(sim.sync.stats.updated, updated_before + 1);
    assert_eq!(sim.world.get(dummy_key).unwrap().title, wasp_tpl.name);
    assert_eq!(
        sim.world
            .get(dummy_key)
            .unwrap()
            .action_durations
            .frames_for(NpcDoing::Attack),
        Some(expected_wasp_attack_ticks)
    );

    let attack_pkt = ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id: DUMMY_ID,
        cmd_kind: NpcCommandKind::Attack,
        param_x: ACTIVE_MPS.0,
        param_y: ACTIVE_MPS.1,
        param_z: 0,
        extra: 0,
        skill_params: Some((0, 0)),
    });
    assert!(feed_packet(&mut sim, &attack_pkt));

    let entity = sim.world.get(dummy_key).expect("entity exists");
    assert_eq!(entity.doing, NpcDoing::Attack);
    assert_eq!(entity.total_frames, u32::from(expected_wasp_attack_ticks));
    assert_eq!(sim.world.duration_fallback_count(DUMMY_ID), Some(0));
}

#[test]
fn fresh_0x24_spawn_with_timed_initial_state_uses_prepared_clip_duration() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let expected_wasp_attack_ticks = expected_wasp_attack_ticks(&vfs, &sim);

    let spawn_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet_with_title_and_state(
            DUMMY_ID,
            WASP_SETTING_IDX,
            spawn_mps,
            16,
            100,
            "",
            "Wasp",
            7,
        )
    ));

    let wasp_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wasp must be spawned");
    let wasp = sim.world.get(wasp_key).expect("wasp exists");
    assert_eq!(wasp.doing, NpcDoing::Attack);
    assert_eq!(
        wasp.action_durations.frames_for(NpcDoing::Attack),
        Some(expected_wasp_attack_ticks)
    );
    assert_eq!(wasp.total_frames, u32::from(expected_wasp_attack_ticks));
    if expected_wasp_attack_ticks != 18 {
        assert_ne!(wasp.total_frames, 18);
    }
    assert_eq!(sim.world.duration_fallback_count(DUMMY_ID), Some(0));

    let wooden_dummy_id = DUMMY_ID + 1;
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet_with_title_and_state(
            wooden_dummy_id,
            WOODEN_DUMMY_SETTING_IDX,
            (spawn_mps.0 + 32, spawn_mps.1),
            16,
            100,
            "",
            "Dummy",
            7,
        )
    ));
    let dummy_key = sim
        .world
        .get_by_dw_id(wooden_dummy_id)
        .expect("wooden dummy must be spawned");
    let dummy = sim.world.get(dummy_key).expect("wooden dummy exists");
    assert_eq!(dummy.doing, NpcDoing::Attack);
    assert_eq!(dummy.total_frames, 18);
    assert_eq!(sim.world.duration_fallback_count(wooden_dummy_id), Some(1));
}

#[test]
fn inplace_0x24_identity_change_with_timed_initial_state_uses_new_clip_duration() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let dummy_mps = setup_world_with_dummy(&mut sim);
    let dummy_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("wooden dummy must be spawned");

    let wasp_tpl = sim
        .world
        .templates
        .get(6)
        .expect("template 6 (wasp) must exist")
        .clone();
    assert_eq!(
        sim.world.templates.res_type_override(&wasp_tpl.name),
        Some("大黄蜂")
    );
    let expected_wasp_attack_ticks = expected_wasp_attack_ticks(&vfs, &sim);

    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet_with_title_and_state(
            DUMMY_ID,
            WOODEN_DUMMY_SETTING_IDX,
            dummy_mps,
            16,
            100,
            &wasp_tpl.name,
            "Dummy",
            7,
        )
    ));

    assert_eq!(
        sim.world.get_by_dw_id(DUMMY_ID),
        Some(dummy_key),
        "entity must update in-place without despawning"
    );
    let entity = sim.world.get(dummy_key).expect("entity exists");
    assert_eq!(entity.doing, NpcDoing::Attack);
    assert_eq!(entity.total_frames, u32::from(expected_wasp_attack_ticks));
    assert_eq!(sim.world.duration_fallback_count(DUMMY_ID), Some(0));
}

#[test]
fn render_snapshot_with_offsets_culls_offscreen_and_advances_once() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    // Spawn dummy outside a 640x480 viewport at zoom 5500 (margin = 256, max dx = 576)
    // while staying inside the active 3x3 region window (rx = 4 ends at 2559).
    let offscreen_mps = (ACTIVE_MPS.0 + 700, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet_with_title_and_state(
            DUMMY_ID,
            WOODEN_DUMMY_SETTING_IDX,
            offscreen_mps,
            0,
            100,
            "",
            "OffscreenDummy",
            1,
        )
    ));

    let mut camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 640, 480);
    camera.set_zoom(5500);
    let reconciler = jx2_nav::VisualPositionReconciler::new();
    let loop_before = sim.loop_rate;

    let frame = sim.render_snapshot_with_offsets(&camera, 40.0, &reconciler);
    assert_eq!(sim.loop_rate, loop_before);
    assert!(
        frame
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(LOCAL_PLAYER_ID)),
        "on-screen local player must be queued"
    );
    assert!(
        !frame
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)),
        "offscreen NPC outside viewport margin must be culled before pose submission"
    );

    // Pan camera to the dummy's position: it must now appear in the scene without stepping sim.
    camera.look_at(offscreen_mps.0, offscreen_mps.1, Some(5500));
    let frame2 = sim.render_snapshot_with_offsets(&camera, 40.0, &reconciler);
    assert_eq!(sim.loop_rate, loop_before);
    assert!(
        frame2
            .scene
            .items()
            .iter()
            .any(|item| item.entity_id == u64::from(DUMMY_ID)),
        "NPC must appear once camera pans it inside the viewport frustum"
    );
}

#[test]
fn initial_command_5_respects_attack_exception() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation loads from real PAKs");

    assert!(feed_packet(&mut sim, &sync_world_packet(1, ACTIVE_CENTER)));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    // Remote 0x24 with state_byte = 2 (initial command 5) and param_x = -1 must be dropped:
    // entity stays Stand with total_frames == 0 even after post-preparation reconciliation.
    let mut remote_pkt = match npc_normal_sync_packet_with_title_and_state(
        DUMMY_ID,
        WASP_SETTING_IDX,
        (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1),
        12,
        100,
        "",
        "RemoteDrop",
        2,
    ) {
        ServerPacket::NpcNormalSync(p) => p,
        _ => unreachable!(),
    };
    remote_pkt.command_params = [-1, LOCAL_PLAYER_ID as i32, (3 << 24) | 20, 0, 0];
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcNormalSync(remote_pkt)
    ));

    let remote_key = sim
        .world
        .get_by_dw_id(DUMMY_ID)
        .expect("remote entity spawned");
    let remote = sim.world.get(remote_key).expect("remote entity exists");
    assert_eq!(remote.doing, NpcDoing::Stand);
    assert_eq!(remote.total_frames, 0);
    assert!(remote.active_cast.is_none());

    // Local 0x24 with state_byte = 2 (initial command 5) and param_x = -1 must rewrite to Attack,
    // decode skill_id/skill_level from param_z, preserve dir, set active_cast, and refresh
    // total_frames to the post-preparation Attack clip duration.
    let mut local_pkt = match npc_normal_sync_packet_with_title_and_state(
        LOCAL_PLAYER_ID,
        0,
        ACTIVE_MPS,
        19,
        100,
        "",
        "HeroLocal",
        2,
    ) {
        ServerPacket::NpcNormalSync(p) => p,
        _ => unreachable!(),
    };
    local_pkt.kind = 5;
    local_pkt.series = 1; // figure 1 -> forces duration identity change and re-preparation
    local_pkt.command_params = [-1, DUMMY_ID as i32, (4 << 24) | 20, 0, 0];
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcNormalSync(local_pkt)
    ));

    let local_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player exists");
    let local = sim.world.get(local_key).expect("local entity exists");
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.dir, 19);
    assert_eq!(local.last_skill_id, 20);
    assert_eq!(local.last_skill_level, 4);
    let cast = local
        .active_cast
        .expect("local cmd 5 X=-1 must initialize active_cast");
    assert_eq!(cast.skill_id, 20);
    assert_eq!(cast.skill_level, 4);
    let prepared_attack = local
        .action_durations
        .frames_for(NpcDoing::Attack)
        .expect("local player Attack clip duration prepared from real PAKs");
    assert_eq!(local.total_frames, u32::from(prepared_attack).max(1));
}
