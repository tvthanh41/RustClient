//! `TASK-11-06-66`: generational visual cache, resource identity, bounded failure isolation,
//! and independent duration preparation tests backed by real client PAKs.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_nav::VisualPositionReconciler;
use jx2_render::{
    read_vfs_gbk, AnimationSetFile, CharacterBodyType, IsometricCamera, LogicalAction,
    PlayerEquipmentIds, RegionCoord, ANI_EOF_SENTINEL,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    EntityVisualModel, NpcDoing, NpcKind, NpcTemplateTable, RenderFrame, VisualRequestKey,
    WorldRenderBridge, WorldSimulation, WorldState, DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT,
    MAX_VISUAL_LOAD_ATTEMPTS,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-66: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-66: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-66: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn setup_world_with_local_player(vfs: &VirtualFileSystem) -> (WorldState, jx2_world::EntityKey) {
    let templates = NpcTemplateTable::from_vfs(vfs).expect("TASK-11-06-66: npcs.txt must load");
    let mut world = WorldState::new(templates);
    world.recenter_region_window(ACTIVE_CENTER);

    // Spawn local player via template 4 and configure as slot-1 player.
    let player_dw_id = 0x1001;
    let player_key = world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn local player");
    {
        let player = world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    // Re-sync region occupancy kind if needed and bind slot-1 counterpart.
    assert!(world.bind_local_player_counterpart(player_key, player_dw_id));
    (world, player_key)
}

#[test]
fn visual_cache_tracks_resource_identity_and_generation() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player_key) = setup_world_with_local_player(&vfs);

    let npc_dw_id = 0x2001;
    let npc_key = world
        .spawn_from_setting_idx(npc_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");
    assert_eq!(
        world.get(npc_key).expect("npc exists").npc_res_type,
        "木人桩"
    );

    // First advance loads both player and NPC at elapsed_ms == 100.0.
    bridge.advance_visuals(&world, 100.0);
    assert_eq!(bridge.cached_visual_count(), 2);
    assert_eq!(bridge.failed_visual_count(), 0);
    let initial_attempts = bridge.load_attempts_total();
    assert_eq!(initial_attempts, 2);

    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            assert!((paperdoll.elapsed_ms - 100.0).abs() < 1e-3);
            assert!(mount.mount_mesh_path.is_empty());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc {
            model, mesh_path, ..
        } => {
            assert!((model.elapsed_ms - 100.0).abs() < 1e-3);
            assert_eq!(mesh_path, r"\image\enemy\001\001.mesh");
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Unchanged entities across another 100ms advance do NOT reload and advance continuously to 200ms.
    bridge.advance_visuals(&world, 100.0);
    assert_eq!(bridge.load_attempts_total(), initial_attempts);
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!((paperdoll.elapsed_ms - 200.0).abs() < 1e-3);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
    match &bridge.get_visual(npc_key).expect("npc visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!((model.elapsed_ms - 200.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Mutate player figure 0 -> 2.
    world.get_mut(player_key).expect("player").figure = 2;
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.load_attempts_total() > initial_attempts);
    let inst = bridge.get_visual(player_key).expect("rebuilt player");
    assert_eq!(
        inst.request_key,
        VisualRequestKey::Player {
            body_type: CharacterBodyType::SexyFemale,
            mounted: false,
            equipment: PlayerEquipmentIds::default(),
            action: LogicalAction::NormalStand,
            skill_id: 0,
            cast_stage: 0,
            cast_seq: 0,
        }
    );

    // Mutate player is_riding false -> true.
    world
        .get_mut(player_key)
        .expect("player")
        .equipment
        .is_riding = true;
    bridge.advance_visuals(&world, 16.0);
    let inst = bridge.get_visual(player_key).expect("mounted player");
    assert_eq!(
        inst.request_key,
        VisualRequestKey::Player {
            body_type: CharacterBodyType::SexyFemale,
            mounted: true,
            equipment: PlayerEquipmentIds::default(),
            action: LogicalAction::NormalStand,
            skill_id: 0,
            cast_stage: 0,
            cast_seq: 0,
        }
    );
    match &inst.model {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            assert!(paperdoll.mount.is_some());
            assert!(!mount.mount_mesh_path.is_empty());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Mutate player doing Stand -> Run.
    world.get_mut(player_key).expect("player").doing = NpcDoing::Run;
    bridge.advance_visuals(&world, 16.0);
    let inst = bridge.get_visual(player_key).expect("running player");
    assert_eq!(
        inst.request_key,
        VisualRequestKey::Player {
            body_type: CharacterBodyType::SexyFemale,
            mounted: true,
            equipment: PlayerEquipmentIds::default(),
            action: LogicalAction::Run,
            skill_id: 0,
            cast_stage: 0,
            cast_seq: 0,
        }
    );

    // NPC `title` model override matching a real template name in `world.templates`.
    let override_tpl = world
        .templates
        .get(6)
        .expect("template 6 exists in npcs.txt")
        .clone();
    assert_ne!(override_tpl.npc_res_type, "木人桩");
    assert_eq!(
        world.templates.res_type_override(&override_tpl.name),
        Some(override_tpl.npc_res_type.as_str())
    );
    world.get_mut(npc_key).expect("npc").title = override_tpl.name.clone();
    bridge.advance_visuals(&world, 16.0);
    let npc_inst = bridge.get_visual(npc_key).expect("overridden npc visual");
    assert_eq!(
        npc_inst.request_key,
        VisualRequestKey::NormalNpc {
            display_type: override_tpl.npc_res_type.clone(),
            action: LogicalAction::NormalStand,
        }
    );
    match &npc_inst.model {
        EntityVisualModel::NormalNpc { mesh_path, .. } => {
            assert_ne!(mesh_path, r"\image\enemy\001\001.mesh");
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Mutate NPC `kind` CombatNpc -> Player; must rebuild as PlayerPaperdoll.
    {
        let npc = world.get_mut(npc_key).expect("npc");
        npc.kind = NpcKind::Player;
        npc.figure = 1;
        npc.sex = 1;
    }
    bridge.advance_visuals(&world, 16.0);
    let npc_as_player = bridge.get_visual(npc_key).expect("npc rebuilt as player");
    assert_eq!(
        npc_as_player.request_key,
        VisualRequestKey::Player {
            body_type: CharacterBodyType::MuscularMale,
            mounted: false,
            equipment: PlayerEquipmentIds::default(),
            action: LogicalAction::NormalStand,
            skill_id: 0,
            cast_stage: 0,
            cast_seq: 0,
        }
    );
    assert!(matches!(
        npc_as_player.model,
        EntityVisualModel::PlayerPaperdoll { .. }
    ));

    // Same-dw_id remove + respawn allocates a new EntityKey generation at elapsed_ms == 0.0
    // while pruning the dead key.
    assert!(world.remove_remote_by_dw_id(npc_dw_id).is_some());
    let respawned_key = world
        .spawn_from_setting_idx(npc_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("respawn npc");
    assert_ne!(respawned_key, npc_key);

    bridge.advance_visuals(&world, 0.0);
    assert!(bridge.get_visual(npc_key).is_none());
    assert_eq!(bridge.cached_visual_count(), 2);
    match &bridge
        .get_visual(respawned_key)
        .expect("respawned visual")
        .model
    {
        EntityVisualModel::NormalNpc {
            model, mesh_path, ..
        } => {
            assert_eq!(model.elapsed_ms, 0.0);
            assert_eq!(mesh_path, r"\image\enemy\001\001.mesh");
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

#[test]
fn resource_failure_does_not_loop_or_leak_stale_parts() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let bad_key = world
        .spawn_from_setting_idx(0x3001, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn bad npc");
    world.get_mut(bad_key).expect("bad npc").npc_res_type = "__missing_npc__".to_string();

    let good_key = world
        .spawn_from_setting_idx(0x3002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn good npc");

    bridge.advance_visuals(&world, 50.0);
    assert!(bridge.get_visual(bad_key).is_none());
    let failure = bridge.failure_for(bad_key).expect("failure recorded");
    assert_eq!(failure.attempts, MAX_VISUAL_LOAD_ATTEMPTS);
    assert_eq!(
        failure.request_key,
        VisualRequestKey::NormalNpc {
            display_type: "__missing_npc__".to_string(),
            action: LogicalAction::NormalStand,
        }
    );
    assert!(bridge.get_visual(good_key).is_some());
    let attempts_after_first = bridge.load_attempts_total();

    // Repeated advance_visuals calls do NOT increment load_attempts_total or failure attempts,
    // while valid sibling NPC advances continuously.
    bridge.advance_visuals(&world, 50.0);
    bridge.advance_visuals(&world, 50.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_first);
    assert_eq!(
        bridge.failure_for(bad_key).expect("failure kept").attempts,
        MAX_VISUAL_LOAD_ATTEMPTS
    );
    match &bridge.get_visual(good_key).expect("good npc").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!((model.elapsed_ms - 150.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Mutating a previously valid NPC to "__missing_npc__" immediately evicts its old cached visual.
    world.get_mut(good_key).expect("good npc").npc_res_type = "__missing_npc__".to_string();
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.get_visual(good_key).is_none());
    assert_eq!(
        bridge.failure_for(good_key).expect("good failed").attempts,
        MAX_VISUAL_LOAD_ATTEMPTS
    );

    // Correcting npc_res_type back to "木人桩" clears the failure entry and recovers immediately.
    world.get_mut(good_key).expect("good npc").npc_res_type = "木人桩".to_string();
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.failure_for(good_key).is_none());
    assert!(bridge.get_visual(good_key).is_some());
}

#[test]
fn prepare_entity_durations_populates_world_table_independently() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc_key = world
        .spawn_from_setting_idx(0x4001, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy");
    assert_eq!(world.get(npc_key).expect("npc").npc_res_type, "木人桩");

    let prep = bridge
        .prepare_entity_durations(&mut world, npc_key)
        .expect("prepare_entity_durations returns Some for live entity");
    assert!(prep.prepared_states > 0);
    assert_eq!(bridge.cached_visual_count(), 0);
    assert!(
        world
            .get(npc_key)
            .expect("npc")
            .action_durations
            .prepared_states()
            > 0
    );
}

#[test]
fn normal_npc_cold_load_and_fast_path_apply_resolved_speed_percent() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    // Cold-load `山贼头目` directly in Attack (`攻击1` speed_percent == 150 in settings.pak).
    let cold_key = world
        .spawn_from_setting_idx(0x5001, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn cold npc");
    {
        let npc = world.get_mut(cold_key).expect("cold npc");
        npc.npc_res_type = "山贼头目".to_string();
        npc.doing = NpcDoing::Attack;
    }

    // Sibling starts in Stand (speed 100) then switches to Attack via the same-file fast path.
    let warm_key = world
        .spawn_from_setting_idx(0x5002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn warm npc");
    world.get_mut(warm_key).expect("warm npc").npc_res_type = "山贼头目".to_string();

    bridge.advance_visuals(&world, 100.0);
    match &bridge.get_visual(cold_key).expect("cold visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.speed_percent, 150.0);
            assert!((model.elapsed_ms - 150.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Transition warm sibling Stand -> Attack; must match cold-load speed and elapsed progression.
    let attempts_before_switch = bridge.load_attempts_total();
    world.get_mut(warm_key).expect("warm npc").doing = NpcDoing::Attack;
    bridge.advance_visuals(&world, 100.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before_switch);
    match &bridge.get_visual(warm_key).expect("warm visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.speed_percent, 150.0);
            assert!((model.elapsed_ms - 150.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_11_06_69_{tag}_{}_{id}", std::process::id()));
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
    let disk_path = virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(guard.path().to_path_buf(), |p, s| p.join(s));
    std::fs::create_dir_all(disk_path.parent().expect("overlay parent")).expect("overlay dirs");
    std::fs::write(&disk_path, bytes).expect("overlay file");

    let mut vfs = VirtualFileSystem::new(guard.path(), FindFileMode::DiskFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak = PakArchive::open(Path::new(REAL_CLIENT_DIR).join("data").join(pak_name))
            .unwrap_or_else(|e| panic!("TASK-11-06-69: overlay open {pak_name}: {e}"));
        vfs.add_package(pak);
    }
    Arc::new(vfs)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

struct ClipPatchOffsets {
    interval_offset: usize,
    first_matrix_offset: Option<usize>,
}

fn find_clip_patch_offsets(ani_bytes: &[u8], clip_name: &str) -> ClipPatchOffsets {
    let parsed = AnimationSetFile::parse(ani_bytes).expect("real .ani parses");
    let target_idx = parsed
        .clips
        .iter()
        .position(|c| c.name == clip_name)
        .unwrap_or_else(|| panic!("clip '{clip_name}' not found in .ani"));

    let num_anims = read_u32_le(ani_bytes, 8) as usize;
    let mut cursor = 12usize;
    for clip_idx in 0..num_anims {
        if clip_idx > 0
            && cursor + 4 <= ani_bytes.len()
            && read_u32_le(ani_bytes, cursor) == ANI_EOF_SENTINEL
        {
            break;
        }
        let anim_type = read_u32_le(ani_bytes, cursor);
        cursor += 34;
        match anim_type {
            10 => {
                let num_bones = read_u32_le(ani_bytes, cursor) as usize;
                let num_frames = read_u32_le(ani_bytes, cursor + 4) as usize;
                let interval_offset = cursor + 8;
                let matrices_offset = cursor + 12 + num_bones * 30;
                if clip_idx == target_idx {
                    return ClipPatchOffsets {
                        interval_offset,
                        first_matrix_offset: (num_bones > 0 && num_frames > 0)
                            .then_some(matrices_offset),
                    };
                }
                cursor = matrices_offset + num_bones * num_frames * 64;
            }
            1 | 2 => {
                let num_verts = read_u32_le(ani_bytes, cursor + 4) as usize;
                let num_frames = read_u32_le(ani_bytes, cursor + 8) as usize;
                let interval_offset = cursor + 12;
                if clip_idx == target_idx {
                    return ClipPatchOffsets {
                        interval_offset,
                        first_matrix_offset: None,
                    };
                }
                cursor += 16 + num_verts * 4 + num_verts * num_frames * 12;
            }
            100 => {
                let count1 = read_u32_le(ani_bytes, cursor) as usize;
                let count2 = read_u32_le(ani_bytes, cursor + 4) as usize;
                assert_ne!(
                    clip_idx, target_idx,
                    "clip '{clip_name}' cannot be aux track"
                );
                cursor += 8 + 16 + count1 * count2 * 8;
            }
            other => panic!("unexpected anim_type {other} in .ani"),
        }
    }
    panic!("clip '{clip_name}' index {target_idx} not reached");
}

#[test]
fn normal_npc_same_file_clip_switch_fast_path_reuses_model_without_reload() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc_key = world
        .spawn_from_setting_idx(0x6001, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");
    assert_eq!(world.get(npc_key).expect("npc").npc_res_type, "木人桩");

    // Advance 100.0ms in NpcDoing::Stand ("站立01").
    bridge.advance_visuals(&world, 100.0);
    match &bridge.get_visual(npc_key).expect("stand visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.active_clip.as_deref(), Some("站立01"));
            assert!((model.elapsed_ms - 100.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    let attempts_before = bridge.load_attempts_total();

    // Switch doing = NpcDoing::Hurt ("被击01") -> fast path switches clip without reload,
    // resetting elapsed_ms on switch and advancing once by 16.0ms.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Hurt;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before);
    match &bridge.get_visual(npc_key).expect("hurt visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.active_clip.as_deref(), Some("被击01"));
            assert!((model.elapsed_ms - 16.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Switch doing = NpcDoing::None (NormalStand, "站立01") -> switches clip via fast path.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::None;
    bridge.advance_visuals(&world, 20.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before);
    match &bridge.get_visual(npc_key).expect("none visual").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.active_clip.as_deref(), Some("站立01"));
            assert!((model.elapsed_ms - 20.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // Switch doing = NpcDoing::Stand (same LogicalAction::NormalStand, "站立01") ->
    // clip does not change and elapsed_ms is preserved across the transition.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Stand;
    bridge.advance_visuals(&world, 10.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before);
    match &bridge.get_visual(npc_key).expect("stand again").model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.active_clip.as_deref(), Some("站立01"));
            assert!((model.elapsed_ms - 30.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

#[test]
fn normal_npc_fast_path_rejects_invalid_clip_and_evicts_stale_visual() {
    let base_vfs = real_vfs();
    let ani_path = r"\image\enemy\001\001a.Ani";
    let base_ani_bytes = read_vfs_gbk(&base_vfs, ani_path).expect("read real 001a.Ani");
    let offsets = find_clip_patch_offsets(&base_ani_bytes, "被击01");

    // Case 1: zero frame_interval on "被击01" (fails clip duration validation on fast path).
    let mut zero_interval_bytes = base_ani_bytes.clone();
    zero_interval_bytes[offsets.interval_offset..offsets.interval_offset + 4]
        .copy_from_slice(&0.0f32.to_le_bytes());
    let zero_parsed =
        AnimationSetFile::parse(&zero_interval_bytes).expect("zero-interval .ani parses");
    assert_eq!(
        zero_parsed
            .find_clip("被击01")
            .expect("hurt clip")
            .total_duration_ms(),
        0.0
    );

    // Case 2: NaN bone matrix on "被击01" (passes duration check, fails pose validation on fast path).
    let matrix_offset = offsets
        .first_matrix_offset
        .expect("木人桩 被击01 must be skeletal with non-zero bones/frames");
    let mut nan_pose_bytes = base_ani_bytes;
    nan_pose_bytes[matrix_offset..matrix_offset + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(AnimationSetFile::parse(&nan_pose_bytes).is_ok());

    for (tag, patched_bytes) in [
        ("zero_interval", zero_interval_bytes),
        ("nan_pose", nan_pose_bytes),
    ] {
        let guard = OverlayGuard::new(tag);
        let vfs = overlay_vfs_with(&guard, ani_path, &patched_bytes);
        let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
        let (mut world, _player_key) = setup_world_with_local_player(&vfs);

        let npc_key = world
            .spawn_from_setting_idx(0x6002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
            .expect("spawn wooden dummy npc");

        // Load in NpcDoing::Stand ("站立01" remains valid).
        bridge.advance_visuals(&world, 16.0);
        assert!(
            bridge.get_visual(npc_key).is_some(),
            "{tag}: initial Stand visual must load"
        );

        // Switch to NpcDoing::Hurt ("被击01" is invalid): fast path must reject,
        // fall through to npc_cache.load_model, evict stale visual, and record bounded failure.
        world.get_mut(npc_key).expect("npc").doing = NpcDoing::Hurt;
        bridge.advance_visuals(&world, 16.0);

        assert!(
            bridge.get_visual(npc_key).is_none(),
            "{tag}: stale visual must be evicted when fast path rejects invalid clip"
        );
        let failure = bridge
            .failure_for(npc_key)
            .unwrap_or_else(|| panic!("{tag}: expected FailedVisualEntry"));
        assert_eq!(failure.attempts, MAX_VISUAL_LOAD_ATTEMPTS);

        let attempts_after_failure = bridge.load_attempts_total();
        bridge.advance_visuals(&world, 16.0);
        assert_eq!(
            bridge.load_attempts_total(),
            attempts_after_failure,
            "{tag}: bounded failure must suppress repeated reload attempts"
        );
    }
}

#[test]
fn hidden_entities_skip_vfs_load_and_evict_cached_visuals() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    // 1. Concealed at spawn (no VFS load): attr_c2 = 1 suppresses model for all targets.
    let npc_key = world
        .spawn_from_setting_idx(0x7001, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");
    assert_eq!(world.get(npc_key).expect("npc").npc_res_type, "木人桩");
    world.mark_counterpart_verified_absent(npc_key);
    world.get_mut(npc_key).expect("npc").attr_c2 = 1;

    bridge.advance_visuals(&world, 50.0);
    assert!(bridge.get_visual(npc_key).is_none());
    assert!(bridge.failure_for(npc_key).is_none());
    assert_eq!(bridge.load_attempts_total(), 1);

    // 2. Visible -> concealed: clearing attr_c2 loads the visual, then attr_c1 |= 2 evicts it.
    world.get_mut(npc_key).expect("npc").attr_c2 = 0;
    bridge.advance_visuals(&world, 50.0);
    assert!(bridge.get_visual(npc_key).is_some());
    assert_eq!(bridge.load_attempts_total(), 2);

    world.get_mut(npc_key).expect("npc").attr_c1 |= 2;
    bridge.advance_visuals(&world, 50.0);
    assert!(bridge.get_visual(npc_key).is_none());
    assert_eq!(bridge.load_attempts_total(), 2);

    // 3. Concealed -> visible: clearing attr_c1 reloads cleanly at fresh elapsed_ms (25.0).
    world.get_mut(npc_key).expect("npc").attr_c1 = 0;
    bridge.advance_visuals(&world, 25.0);
    let inst = bridge.get_visual(npc_key).expect("reloaded npc visual");
    assert_eq!(bridge.load_attempts_total(), 3);
    match &inst.model {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert!((model.elapsed_ms - 25.0).abs() < 1e-3);
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // 4. Unbound local viewer: without bind_local_player_counterpart, active NPCs stay unloaded.
    let templates = NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt must load");
    let mut unbound_world = WorldState::new(templates);
    unbound_world.recenter_region_window(ACTIVE_CENTER);
    let unbound_npc_key = unbound_world
        .spawn_from_setting_idx(0x7002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn unbound npc");
    assert_eq!(
        unbound_world
            .get(unbound_npc_key)
            .expect("npc")
            .npc_res_type,
        "木人桩"
    );

    let attempts_before_unbound = bridge.load_attempts_total();
    bridge.advance_visuals(&unbound_world, 50.0);
    assert_eq!(bridge.cached_visual_count(), 0);
    assert_eq!(bridge.load_attempts_total(), attempts_before_unbound);
}

#[test]
fn action_independent_normal_npc_failure_suppresses_retries_across_stance_transitions() {
    let guard = OverlayGuard::new("corrupt_mesh_suppression");
    let vfs = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", b"CORRUPT_MESH");
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc_dw_id = 0x8001;
    let npc_key = world
        .spawn_from_setting_idx(npc_dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");
    assert_eq!(world.get(npc_key).expect("npc").npc_res_type, "木人桩");

    // Exhaust MAX_VISUAL_LOAD_ATTEMPTS in Stand.
    for _ in 0..MAX_VISUAL_LOAD_ATTEMPTS {
        bridge.advance_visuals(&world, 16.0);
    }
    assert!(bridge.get_visual(npc_key).is_none());
    let failure = bridge.failure_for(npc_key).expect("failure recorded");
    assert_eq!(failure.attempts, MAX_VISUAL_LOAD_ATTEMPTS);
    assert!(failure.action_independent);
    assert!(
        failure.last_error.contains("corrupt mesh"),
        "unexpected error: {}",
        failure.last_error
    );

    let attempts_after_failure = bridge.load_attempts_total();
    for doing in [
        NpcDoing::Walk,
        NpcDoing::Run,
        NpcDoing::Attack,
        NpcDoing::Hurt,
    ] {
        world.get_mut(npc_key).expect("npc").doing = doing;
        bridge.advance_visuals(&world, 16.0);
        assert_eq!(
            bridge.load_attempts_total(),
            attempts_after_failure,
            "action-independent failure must not retry on transition to {doing:?}"
        );
        assert!(bridge.get_visual(npc_key).is_none());
        let retained = bridge.failure_for(npc_key).expect("failure retained");
        assert_eq!(retained.attempts, MAX_VISUAL_LOAD_ATTEMPTS);
        assert!(retained.action_independent);
    }

    // Despawning the entity clears its failure entry.
    assert!(world.remove_remote_by_dw_id(npc_dw_id).is_some());
    bridge.advance_visuals(&world, 16.0);
    assert!(bridge.failure_for(npc_key).is_none());
    assert_eq!(bridge.failed_visual_count(), 0);
}

#[test]
fn changing_normal_npc_display_type_resets_action_independent_suppression() {
    let guard = OverlayGuard::new("corrupt_mtl_reset");
    let vfs = overlay_vfs_with(&guard, r"\image\enemy\001\001a.Mtl", b"CORRUPT_MTL");
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc_key = world
        .spawn_from_setting_idx(0x8002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");

    for _ in 0..MAX_VISUAL_LOAD_ATTEMPTS {
        bridge.advance_visuals(&world, 16.0);
    }
    let failure = bridge.failure_for(npc_key).expect("failure recorded");
    assert!(failure.action_independent);
    let attempts_after_failure = bridge.load_attempts_total();

    // Stance transition stays suppressed while display_type is unchanged.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Walk;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_failure);

    // Changing display_type resets suppression and loads the new visual.
    world.get_mut(npc_key).expect("npc").npc_res_type = "山贼头目".to_string();
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_failure + 1);
    assert!(bridge.failure_for(npc_key).is_none());
    assert_eq!(bridge.failed_visual_count(), 0);
    let inst = bridge
        .get_visual(npc_key)
        .expect("new display_type visual loaded");
    assert_eq!(
        inst.request_key,
        VisualRequestKey::NormalNpc {
            display_type: "山贼头目".to_string(),
            action: LogicalAction::Walk,
        }
    );
}

#[test]
fn action_specific_normal_npc_failure_still_retries_on_other_actions() {
    let base_vfs = real_vfs();
    let ani_path = r"\image\enemy\001\001a.Ani";
    let mut zero_interval_bytes = read_vfs_gbk(&base_vfs, ani_path).expect("read real 001a.Ani");
    let offsets = find_clip_patch_offsets(&zero_interval_bytes, "被击01");
    zero_interval_bytes[offsets.interval_offset..offsets.interval_offset + 4]
        .copy_from_slice(&0.0f32.to_le_bytes());

    let guard = OverlayGuard::new("action_specific_recovery");
    let vfs = overlay_vfs_with(&guard, ani_path, &zero_interval_bytes);
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc_key = world
        .spawn_from_setting_idx(0x8003, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn wooden dummy npc");
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Hurt;

    // Hurt fails with action-specific InvalidPose (non-positive clip duration).
    for _ in 0..MAX_VISUAL_LOAD_ATTEMPTS {
        bridge.advance_visuals(&world, 16.0);
    }
    assert!(bridge.get_visual(npc_key).is_none());
    let failure = bridge.failure_for(npc_key).expect("hurt failure recorded");
    assert_eq!(failure.attempts, MAX_VISUAL_LOAD_ATTEMPTS);
    assert!(!failure.action_independent);

    // Staying in Hurt suppresses repeated retries.
    let attempts_after_hurt = bridge.load_attempts_total();
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_hurt);

    // Transitioning to Stand (valid clip "站立01") must NOT be suppressed.
    world.get_mut(npc_key).expect("npc").doing = NpcDoing::Stand;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_hurt + 1);
    assert!(bridge.failure_for(npc_key).is_none());
    match &bridge
        .get_visual(npc_key)
        .expect("stand visual loaded")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => {
            assert_eq!(model.active_clip.as_deref(), Some("站立01"));
        }
        other => panic!("expected NormalNpc, got {other:?}"),
    }
}

#[test]
fn player_clip_switch_fast_path_reuses_meshes_and_shares_asset_cache() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, player1_key) = setup_world_with_local_player(&vfs);

    // Spawn a second player with identical body_type and equipment.
    let player2_key = world
        .spawn_from_setting_idx(0x1002, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn remote player");
    {
        let p2 = world.get_mut(player2_key).expect("player2");
        p2.kind = NpcKind::Player;
        p2.figure = 0;
        p2.sex = 1;
        p2.npc_res_type.clear();
    }

    bridge.advance_visuals(&world, 50.0);
    assert_eq!(bridge.cached_visual_count(), 2);
    assert_eq!(bridge.load_attempts_total(), 2);

    // Both players must share the exact same Arc<MeshFile> and Arc<MaterialFile> from the unified cache.
    let (p1_head_mesh, p1_body_mesh, p1_body_mtl, p1_stand_clip) =
        match &bridge.get_visual(player1_key).expect("p1 visual").model {
            EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => (
                Arc::clone(&paperdoll.head.as_ref().expect("p1 head").mesh),
                Arc::clone(&paperdoll.body.as_ref().expect("p1 body").mesh),
                Arc::clone(
                    paperdoll
                        .body
                        .as_ref()
                        .expect("p1 body")
                        .material
                        .as_ref()
                        .expect("p1 body mtl"),
                ),
                paperdoll
                    .body
                    .as_ref()
                    .and_then(|b| b.active_clip.clone())
                    .expect("p1 stand clip"),
            ),
            other => panic!("expected PlayerPaperdoll, got {other:?}"),
        };
    match &bridge.get_visual(player2_key).expect("p2 visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(Arc::ptr_eq(
                &p1_head_mesh,
                &paperdoll.head.as_ref().expect("p2 head").mesh
            ));
            assert!(Arc::ptr_eq(
                &p1_body_mesh,
                &paperdoll.body.as_ref().expect("p2 body").mesh
            ));
            assert!(Arc::ptr_eq(
                &p1_body_mtl,
                paperdoll
                    .body
                    .as_ref()
                    .expect("p2 body")
                    .material
                    .as_ref()
                    .expect("p2 body mtl")
            ));
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Animation-only switch Stand -> Run -> Attack -> Stand must NOT increment load_attempts_total
    // and must keep the exact same head/body MeshFile Arcs while swapping clips.
    let attempts_before = bridge.load_attempts_total();
    world.get_mut(player1_key).expect("p1").doing = NpcDoing::Run;
    bridge.advance_visuals(&world, 20.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before);
    let run_clip = match &bridge.get_visual(player1_key).expect("p1 run").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(Arc::ptr_eq(
                &p1_head_mesh,
                &paperdoll.head.as_ref().expect("p1 head").mesh
            ));
            assert!(Arc::ptr_eq(
                &p1_body_mesh,
                &paperdoll.body.as_ref().expect("p1 body").mesh
            ));
            assert!((paperdoll.elapsed_ms - 20.0).abs() < 1e-3);
            paperdoll
                .body
                .as_ref()
                .and_then(|b| b.active_clip.clone())
                .expect("p1 run clip")
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    };
    assert_ne!(run_clip, p1_stand_clip);

    world.get_mut(player1_key).expect("p1").doing = NpcDoing::Attack;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before);
    match &bridge.get_visual(player1_key).expect("p1 attack").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(Arc::ptr_eq(
                &p1_body_mesh,
                &paperdoll.body.as_ref().expect("p1 body").mesh
            ));
            assert!((paperdoll.elapsed_ms - 16.0).abs() < 1e-3);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Boundary: equipment/coat/mount change MUST bypass the fast path and increment load_attempts_total.
    world.get_mut(player1_key).expect("p1").equipment.is_riding = true;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_before + 1);
    match &bridge.get_visual(player1_key).expect("p1 mounted").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.mount.is_some());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Mounted animation-only switch Attack -> Run uses the fast path and updates mount clip.
    let attempts_after_mount = bridge.load_attempts_total();
    world.get_mut(player1_key).expect("p1").doing = NpcDoing::Run;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_mount);
    match &bridge
        .get_visual(player1_key)
        .expect("p1 mounted run")
        .model
    {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            let mount_clip = paperdoll
                .mount
                .as_ref()
                .and_then(|m| m.active_clip.as_deref())
                .expect("mounted run clip");
            assert_eq!(mount.mount_clip, mount_clip);
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    // Coat suppression change MUST bypass fast path and drop body mesh.
    world
        .get_mut(player1_key)
        .expect("p1")
        .equipment
        .ids
        .coat_body = -1;
    bridge.advance_visuals(&world, 16.0);
    assert_eq!(bridge.load_attempts_total(), attempts_after_mount + 1);
    match &bridge
        .get_visual(player1_key)
        .expect("p1 coat suppressed")
        .model
    {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.body.is_none());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn prepare_entity_durations_succeeds_with_corrupt_mesh_and_reuses_cache_on_repeated_spawns() {
    let guard = OverlayGuard::new("ani_only_durations");
    let vfs = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", b"CORRUPT_MESH");
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs);

    let npc1 = world
        .spawn_from_setting_idx(0x9101, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn npc1");
    let npc2 = world
        .spawn_from_setting_idx(0x9102, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn npc2");

    // Even though `001.mesh` is corrupt, `.ani`-only duration preparation must succeed for both.
    let prep1 = bridge
        .prepare_entity_durations(&mut world, npc1)
        .expect("npc1 duration prep");
    let prep2 = bridge
        .prepare_entity_durations(&mut world, npc2)
        .expect("npc2 duration prep");
    assert!(prep1.prepared_states > 0);
    assert_eq!(prep1, prep2);
    assert_eq!(bridge.cached_visual_count(), 0);
    assert_eq!(bridge.load_attempts_total(), 0);
}

#[test]
fn snapshot_prioritizes_current_visual_requests() {
    assert_eq!(DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT, 6);

    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    sim.world.recenter_region_window(ACTIVE_CENTER);

    let focus = ACTIVE_MPS;
    let mut camera = IsometricCamera::new(640, 480);
    camera.look_at(focus.0, focus.1, Some(6000));
    let reconciler = VisualPositionReconciler::new();
    let mut frame = RenderFrame::default();

    // Local player placed far offscreen with a high dw_id so `is_local_desc` must beat closer/lower-dw_id NPCs.
    let local_key = sim
        .world
        .spawn_from_setting_idx(
            0x5000,
            (4u32 << 16) | 1,
            Some((focus.0 + 480, focus.1 + 900)),
        )
        .expect("spawn local player");
    {
        let p = sim.world.get_mut(local_key).expect("local player");
        p.kind = NpcKind::Player;
        p.figure = 0;
        p.sex = 1;
        p.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(local_key, 0x5000));

    // In-frustum NPCs at equal distance (32 MPS): tie-break by dw_id_asc (0x2001 before 0x2002).
    let npc_near_hi = sim
        .world
        .spawn_from_setting_idx(0x2002, (4u32 << 16) | 1, Some((focus.0 + 32, focus.1)))
        .expect("spawn npc_near_hi");
    let npc_near_lo = sim
        .world
        .spawn_from_setting_idx(0x2001, (4u32 << 16) | 1, Some((focus.0 - 32, focus.1)))
        .expect("spawn npc_near_lo");

    // In-frustum broken NPC at 64 MPS: real failure consumes 1 budget slot and is suppressed afterwards.
    let npc_broken = sim
        .world
        .spawn_from_setting_idx(0x2003, (4u32 << 16) | 1, Some((focus.0 + 64, focus.1)))
        .expect("spawn npc_broken");
    sim.world
        .get_mut(npc_broken)
        .expect("npc_broken")
        .npc_res_type = "__nonexistent_budget_test_npc__".to_string();

    // In-frustum mid NPC at 128 MPS.
    let npc_mid = sim
        .world
        .spawn_from_setting_idx(0x1002, (4u32 << 16) | 1, Some((focus.0 + 128, focus.1)))
        .expect("spawn npc_mid");

    // Offscreen NPC with the lowest dw_id: must sort after all in-frustum entities.
    let npc_offscreen = sim
        .world
        .spawn_from_setting_idx(
            0x1001,
            (4u32 << 16) | 1,
            Some((focus.0 + 480, focus.1 + 920)),
        )
        .expect("spawn npc_offscreen");

    // Clamp check: budget 0 must clamp to 1, loading only the highest-priority entity (local player).
    sim.render_bridge.set_visual_load_budget(0);
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 1);
    assert!(sim.render_bridge.get_visual(local_key).is_some());
    assert!(sim.render_bridge.get_visual(npc_near_lo).is_none());
    assert!(sim.render_bridge.failure_for(npc_near_lo).is_none());

    // Budget = 1: equal-distance in-frustum NPCs must tie-break by dw_id_asc (0x2001 before 0x2002).
    sim.render_bridge.set_visual_load_budget(1);
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 2);
    assert!(sim.render_bridge.get_visual(npc_near_lo).is_some());
    assert!(sim.render_bridge.get_visual(npc_near_hi).is_none());
    assert!(sim.render_bridge.failure_for(npc_near_hi).is_none());

    // Next budget = 1 snapshot loads npc_near_hi (dw_id 0x2002) while farther NPCs stay deferred.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 3);
    assert!(sim.render_bridge.get_visual(npc_near_hi).is_some());
    assert!(sim.render_bridge.get_visual(npc_mid).is_none());
    assert!(sim.render_bridge.failure_for(npc_mid).is_none());
    assert!(sim.render_bridge.failure_for(npc_broken).is_none());

    // Budget = 2: npc_broken (64 MPS) fails (consumes 1 slot) + npc_mid (128 MPS) loads (consumes 1 slot).
    sim.render_bridge.set_visual_load_budget(2);
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 5);
    assert!(sim.render_bridge.get_visual(npc_broken).is_none());
    assert_eq!(
        sim.render_bridge
            .failure_for(npc_broken)
            .expect("broken npc failure")
            .attempts,
        1
    );
    assert!(sim.render_bridge.get_visual(npc_mid).is_some());
    assert!(sim.render_bridge.get_visual(npc_offscreen).is_none());
    assert!(sim.render_bridge.failure_for(npc_offscreen).is_none());

    // Next snapshot: npc_broken is failure-capped (free skip), npc_offscreen loads.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 6);
    assert!(sim.render_bridge.get_visual(npc_offscreen).is_some());
    assert_eq!(sim.render_bridge.cached_visual_count(), 5);

    // Warm steady-state: 0 new load attempts.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 6);

    // Spawn a second player (same body type) and warm its Stand visual.
    let remote_player = sim
        .world
        .spawn_from_setting_idx(0x5001, (4u32 << 16) | 1, Some((focus.0 + 48, focus.1)))
        .expect("spawn remote player");
    {
        let p = sim.world.get_mut(remote_player).expect("remote player");
        p.kind = NpcKind::Player;
        p.figure = 0;
        p.sex = 1;
        p.npc_res_type.clear();
    }
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), 7);
    assert!(sim.render_bridge.get_visual(remote_player).is_some());

    // Uncached player clip switch is budgeted (budget=1) without incrementing load_attempts_total().
    let attempts_before_clip_switch = sim.render_bridge.load_attempts_total();
    sim.render_bridge.set_visual_load_budget(1);
    sim.world.get_mut(local_key).expect("local").doing = NpcDoing::Run;
    sim.world.get_mut(remote_player).expect("remote").doing = NpcDoing::Run;
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(
        sim.render_bridge.load_attempts_total(),
        attempts_before_clip_switch
    );
    assert!(matches!(
        sim.render_bridge
            .get_visual(local_key)
            .expect("local run")
            .request_key,
        VisualRequestKey::Player {
            action: LogicalAction::Run,
            ..
        }
    ));
    assert!(
        matches!(
            sim.render_bridge
                .get_visual(remote_player)
                .expect("remote deferred")
                .request_key,
            VisualRequestKey::Player {
                action: LogicalAction::NormalStand,
                ..
            }
        ),
        "remote player uncached clip switch must defer when budget=1 is consumed by local player"
    );

    // Next snapshot: Run .ani is now cached in VisualAssetCache, so remote_player switches for free
    // in Pass 1 while a newly spawned NPC can still use the 1 budgeted slot in the same snapshot!
    let npc_new_near = sim
        .world
        .spawn_from_setting_idx(0x2004, (4u32 << 16) | 1, Some((focus.0 + 16, focus.1)))
        .expect("spawn npc_new_near");
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert!(matches!(
        sim.render_bridge
            .get_visual(remote_player)
            .expect("remote run")
            .request_key,
        VisualRequestKey::Player {
            action: LogicalAction::Run,
            ..
        }
    ));
    assert!(sim.render_bridge.get_visual(npc_new_near).is_some());
    assert_eq!(
        sim.render_bridge.load_attempts_total(),
        attempts_before_clip_switch + 1
    );

    // Changed mount/equipment on a deferred entity must evict stale visual without incrementing failures;
    // removed entity must also be pruned cleanly.
    sim.world.remove_entity(npc_offscreen);
    let npc_closer = sim
        .world
        .spawn_from_setting_idx(0x2005, (4u32 << 16) | 1, Some((focus.0 + 8, focus.1)))
        .expect("spawn npc_closer");
    sim.world
        .get_mut(remote_player)
        .expect("remote player")
        .equipment
        .is_riding = true;
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert!(sim.render_bridge.get_visual(npc_offscreen).is_none());
    assert!(sim.render_bridge.get_visual(npc_closer).is_some());
    assert!(
        sim.render_bridge.get_visual(remote_player).is_none(),
        "deferred player with changed mount/equipment must not retain stale visual"
    );
    assert!(
        sim.render_bridge.failure_for(remote_player).is_none(),
        "deferral must not record a failure"
    );

    // Following snapshot loads the updated mounted visual, then warm steady-state performs 0 loads.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    match &sim
        .render_bridge
        .get_visual(remote_player)
        .expect("remote mounted visual")
        .model
    {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.mount.is_some());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
    let settled_attempts = sim.render_bridge.load_attempts_total();
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(sim.render_bridge.load_attempts_total(), settled_attempts);
}
