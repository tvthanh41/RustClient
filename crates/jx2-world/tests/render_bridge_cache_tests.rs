//! `TASK-11-06-66`: generational visual cache, resource identity, bounded failure isolation,
//! and independent duration preparation tests backed by real client PAKs.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{CharacterBodyType, LogicalAction, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    EntityVisualModel, NpcDoing, NpcKind, NpcTemplateTable, VisualRequestKey, WorldRenderBridge,
    WorldState, MAX_VISUAL_LOAD_ATTEMPTS,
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
            action: LogicalAction::NormalStand,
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
            action: LogicalAction::NormalStand,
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
            action: LogicalAction::Run,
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
            action: LogicalAction::NormalStand,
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
