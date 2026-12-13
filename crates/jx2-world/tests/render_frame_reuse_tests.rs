//! `TASK-22-86B`: `RenderFrame` reuse, independent pooled skeletal poses, active-entity key reuse,
//! borrowed NormalNpc key cache hits/invalidation, and conservative overhead edge culling.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_nav::{ReconcileEvent, ReconcileKind, VisualPositionReconciler};
use jx2_protocol::{CombatStatusPayload, S2cCombatStatus};
use jx2_render::{
    mat4_mul, BoneKind, IsometricCamera, MeshBone, MeshFile, MeshSocket, Model3D,
    PaperdollCharacter, PoseEvalScratch, RegionCoord, SceneItem, SkeletalPose, MAT4_IDENTITY,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    apply_normal_npc_world_transform_with_pose_pooled,
    apply_paperdoll_world_transform_with_poses_pooled, entity_world_transform_with_offset,
    EntityKey, NormalNpcWeaponModel, NpcDoing, NpcKind, RenderFrame, WorldSimulation,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
            let pak_path = data_dir.join(pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn setup_sim_with_local_player(player_dw_id: u32, mps: (i32, i32)) -> (WorldSimulation, EntityKey) {
    let mut sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation must initialize");
    sim.world.recenter_region_window(ACTIVE_CENTER);
    let player_key = sim
        .world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(mps))
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.name = "LocalHero".to_string();
        player.npc_res_type.clear();
        player.stature_offset = 0;
    }
    assert!(sim
        .world
        .bind_local_player_counterpart(player_key, player_dw_id));
    (sim, player_key)
}

fn spawn_wooden_dummy(
    sim: &mut WorldSimulation,
    dw_id: u32,
    mps: (i32, i32),
    name: &str,
) -> EntityKey {
    let key = sim
        .world
        .spawn_from_setting_idx(dw_id, (4u32 << 16) | 1, Some(mps))
        .expect("spawn wooden dummy");
    let npc = sim.world.get_mut(key).expect("npc exists");
    assert_eq!(npc.npc_res_type, "木人桩");
    npc.name = name.to_string();
    npc.stature_offset = 48;
    key
}

fn synthetic_mesh(bone_count: usize, sockets: Vec<MeshSocket>) -> Arc<MeshFile> {
    let bones = (0..bone_count)
        .map(|idx| MeshBone {
            name: format!("Bone{idx:02}"),
            parent_name: if idx == 0 {
                String::new()
            } else {
                format!("Bone{:02}", idx - 1)
            },
            parent_index: if idx == 0 { None } else { Some(idx - 1) },
            kind: BoneKind::Standard,
            offset_matrix: MAT4_IDENTITY,
            local_bind_matrix: MAT4_IDENTITY,
        })
        .collect();
    Arc::new(MeshFile {
        id: jx2_render::MeshId::next(),
        vertices: Vec::new(),
        indices: Vec::new(),
        subsets: Vec::new(),
        bones,
        sockets,
        max_blend_weights_per_vertex: if bone_count > 0 { 1 } else { 0 },
    })
}

fn translation_matrix(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
    let mut m = MAT4_IDENTITY;
    m[3][0] = x;
    m[3][1] = y;
    m[3][2] = z;
    m
}

#[test]
fn snapshot_reuses_independent_poses_and_resets_events() {
    // 1. Direct pooled helper checks: zero-bone local sockets, identity bind poses, missing subset slots,
    // and recycled pose capacity reuse.
    let mut scratch = PoseEvalScratch::default();
    let mut prewarmed_pose = SkeletalPose {
        bone_palette: Vec::with_capacity(16),
        socket_matrices: Vec::with_capacity(4),
    };
    prewarmed_pose.bone_palette.push(MAT4_IDENTITY);
    let mut pose_pool = vec![prewarmed_pose];

    let socket_local = translation_matrix(1.5, 2.5, 3.5);
    let zero_bone_body_mesh = synthetic_mesh(
        0,
        vec![MeshSocket {
            name: "S_HR".to_string(),
            parent_bone_name: String::new(),
            parent_bone_index: None,
            local_matrix: socket_local,
        }],
    );
    let weapon_mesh = synthetic_mesh(3, Vec::new());
    let root_transform = translation_matrix(10.0, 20.0, 30.0);

    // Paperdoll with missing subset slots (mount=None, head=None, leg=None, left_weapon=None).
    let mut paperdoll = PaperdollCharacter::new();
    paperdoll.body = Some(Model3D::new(Arc::clone(&zero_bone_body_mesh), None, None));
    paperdoll.right_weapon = Some(Model3D::new(Arc::clone(&weapon_mesh), None, None));

    let poses = apply_paperdoll_world_transform_with_poses_pooled(
        &mut paperdoll,
        root_transform,
        &mut scratch,
        &mut pose_pool,
    );
    assert!(pose_pool.is_empty(), "body must pop the recycled pose");
    assert!(poses.mount.is_none());
    let body_pose = poses.body.expect("body pose evaluated");
    assert_eq!(body_pose.bone_palette.len(), 0);
    assert!(
        body_pose.bone_palette.capacity() >= 16,
        "recycled pose must retain prior bone_palette capacity"
    );
    assert_eq!(body_pose.socket_matrices, vec![socket_local]);
    let expected_weapon_world = mat4_mul(&socket_local, &root_transform);
    assert_eq!(
        paperdoll.right_weapon.as_ref().unwrap().world_transform,
        expected_weapon_world
    );

    // Return pose to pool and verify identity bind pose for a 3-bone normal NPC body + weapon socket.
    pose_pool.push(body_pose);
    let mut npc_body = Model3D::new(
        synthetic_mesh(
            3,
            vec![MeshSocket {
                name: "S_HR".to_string(),
                parent_bone_name: "Bone01".to_string(),
                parent_bone_index: Some(1),
                local_matrix: socket_local,
            }],
        ),
        None,
        None,
    );
    let mut npc_weapons = vec![NormalNpcWeaponModel {
        socket_name: "S_HR".to_string(),
        model: Model3D::new(Arc::clone(&weapon_mesh), None, None),
    }];
    let npc_pose = apply_normal_npc_world_transform_with_pose_pooled(
        &mut npc_body,
        &mut npc_weapons,
        None,
        root_transform,
        &mut scratch,
        &mut pose_pool,
    );
    assert_eq!(npc_pose.bone_palette, vec![MAT4_IDENTITY; 3]);
    assert!(npc_pose.bone_palette.capacity() >= 16);
    assert_eq!(npc_weapons[0].model.world_transform, expected_weapon_world);

    // 2. End-to-end `render_snapshot_with_offsets_into` across warm frames with different parts,
    // reconciliation offsets, and transient events/statuses/feedback.
    let (mut sim, player_key) = setup_sim_with_local_player(1001, LOCAL_MPS);
    let npc_mps = (LOCAL_MPS.0 + 48, LOCAL_MPS.1 + 16);
    let npc_key = spawn_wooden_dummy(&mut sim, 2002, npc_mps, "DummyA");

    let mut reconciler = VisualPositionReconciler::new();
    reconciler.apply_event(ReconcileEvent {
        dw_id: 2002,
        kind: ReconcileKind::SmoothDrift,
        old_mps: (npc_mps.0 + 12, npc_mps.1 - 8),
        new_mps: npc_mps,
    });

    // Inject transient per-frame signals for Frame 1.
    let tick = sim.world.current_tick;
    sim.world.get_mut(player_key).unwrap().doing = NpcDoing::Run;
    sim.world
        .get_mut(npc_key)
        .unwrap()
        .overhead_feedback
        .push(321, 0, tick);
    sim.world.local_statuses.apply_update(
        &S2cCombatStatus {
            status_id: 77,
            active: true,
            duration_ticks: 18,
            payload: CombatStatusPayload::None,
        },
        tick,
    );
    let _ = sim.world.apply_local_sleep_bit(1001, true);

    let camera = IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, 800, 600);
    let mut frame = RenderFrame::default();
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);

    assert!(frame.local_sleep_effect_active);
    assert!(!frame.local_statuses.is_empty());
    assert!(!frame.combat_feedback.is_empty());
    assert!(
        !frame.npc_action_audio_events.is_empty(),
        "local player entering Run must emit footstep start event"
    );

    let frame1_mesh_count = frame
        .scene
        .items()
        .iter()
        .filter(|item| matches!(item.item, SceneItem::Mesh(_)))
        .count();
    assert!(
        frame1_mesh_count >= 2,
        "expected player paperdoll parts + wooden dummy in scene, got {frame1_mesh_count}"
    );

    let expected_npc_transform = entity_world_transform_with_offset(
        sim.world.get(npc_key).unwrap(),
        sim.render_bridge.get_visual(npc_key).unwrap().scale_pct,
        reconciler.offset(2002),
    );
    let mut saw_npc_mesh = false;
    let mut frame1_capacities = Vec::new();
    for sort_item in frame.scene.items() {
        if let SceneItem::Mesh(mesh_item) = &sort_item.item {
            assert_eq!(
                mesh_item.pose.bone_palette.len(),
                mesh_item.mesh.bone_count(),
                "each scene part must hold an independent pose matching its own mesh bone count"
            );
            frame1_capacities.push((sort_item.entity_id, mesh_item.pose.bone_palette.capacity()));
            if sort_item.entity_id == 2002 {
                saw_npc_mesh = true;
                assert_eq!(mesh_item.world_transform, expected_npc_transform);
            }
        }
    }
    assert!(
        saw_npc_mesh,
        "expected wooden dummy mesh with offset transform"
    );

    // Warm Frame 2 with identical scene: pose capacities must remain stable (reused from pool).
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    let frame2_capacities: Vec<(u64, usize)> = frame
        .scene
        .items()
        .iter()
        .filter_map(|sort_item| match &sort_item.item {
            SceneItem::Mesh(mesh_item) => {
                assert_eq!(
                    mesh_item.pose.bone_palette.len(),
                    mesh_item.mesh.bone_count()
                );
                Some((sort_item.entity_id, mesh_item.pose.bone_palette.capacity()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(frame2_capacities.len(), frame1_capacities.len());
    for (idx, ((_, cap1), (_, cap2))) in frame1_capacities
        .iter()
        .zip(frame2_capacities.iter())
        .enumerate()
    {
        assert_eq!(
            cap2, cap1,
            "warm frame part {idx} bone_palette capacity must stay stable without realloc churn"
        );
    }

    // Expire transient statuses/feedback, stop running, clear sleep effect, and step two warm frames.
    sim.world.get_mut(player_key).unwrap().doing = NpcDoing::Stand;
    let _ = sim.world.apply_local_sleep_bit(1001, false);
    sim.world.local_statuses.apply_update(
        &S2cCombatStatus {
            status_id: 77,
            active: false,
            duration_ticks: 0,
            payload: CombatStatusPayload::None,
        },
        sim.world.current_tick,
    );
    sim.step_ticks(40);
    // Frame 3 emits the footstep stop event once.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert!(!frame.local_sleep_effect_active);
    assert!(frame.local_statuses.is_empty());
    assert!(frame.combat_feedback.is_empty());
    // Frame 4 must have zero stale audio events, statuses, or combat feedback.
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert!(!frame.local_sleep_effect_active);
    assert!(frame.local_statuses.is_empty());
    assert!(frame.combat_feedback.is_empty());
    assert!(frame.npc_action_audio_events.is_empty());
    assert!(frame.skill_audio_events.is_empty());
    assert!(frame.missile_audio_events.is_empty());
}

#[test]
fn active_region_change_preserves_order_and_overhead_edges() {
    let (mut sim, player_key) = setup_sim_with_local_player(1000, LOCAL_MPS);
    let _ = player_key;

    // Entity A (dw_id = 300): valid wooden dummy near center.
    let key_a = spawn_wooden_dummy(
        &mut sim,
        300,
        (LOCAL_MPS.0 + 24, LOCAL_MPS.1),
        "CenterDummy",
    );

    // Entity B (dw_id = 100): missing/invalid 3D model, positioned near left viewport edge so its
    // nameplate text still intersects `[0, 800]` even though its model fails to load.
    let key_b = spawn_wooden_dummy(
        &mut sim,
        100,
        (LOCAL_MPS.0 - 415, LOCAL_MPS.1),
        "LeftEdgeMissingModelLabel",
    );
    sim.world.get_mut(key_b).unwrap().npc_res_type = "__missing_model_for_86b__".to_string();

    // Entity C (dw_id = 200): far offscreen east (same active region window, well outside viewport).
    // Region (4, 3) is inside the 3x3 window centered on (3, 3): rx=4 => x in [2048, 2560).
    let _key_c = spawn_wooden_dummy(
        &mut sim,
        200,
        (4 * 512 + 480, LOCAL_MPS.1),
        "FarOffscreenDummy",
    );

    // Entity D (dw_id = 50): spawned in region (5, 3), initially outside the (3, 3) 3x3 window;
    // becomes active when focus shifts to (4, 3) without respawning.
    let key_d = sim
        .world
        .spawn_from_setting_idx(50, (4u32 << 16) | 1, Some((5 * 512 + 64, LOCAL_MPS.1)))
        .expect("spawn buffered-region dummy");
    sim.world.get_mut(key_d).unwrap().name = "EastRegionDummy".to_string();

    let mut seen = HashSet::new();
    let mut keys = Vec::new();
    sim.world
        .collect_active_entity_keys_into(&mut seen, &mut keys);
    let dw_ids: Vec<u32> = keys
        .iter()
        .map(|&k| sim.world.get(k).unwrap().dw_id)
        .collect();
    assert_eq!(dw_ids, vec![100, 200, 300, 1000]);
    let expected_from_active: Vec<EntityKey> = sim
        .world
        .active_entities()
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys, expected_from_active);

    // Cold snapshot at focus (3, 3).
    let camera = IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, 800, 600);
    let reconciler = VisualPositionReconciler::new();
    let mut frame = RenderFrame::default();
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);

    assert!(
        sim.render_bridge.get_visual(key_b).is_none(),
        "Entity B's missing model must fail to load"
    );
    assert!(
        sim.render_bridge.failure_for(key_b).is_some(),
        "Entity B failure must be tracked"
    );
    let overlay_ids: Vec<u32> = frame.overlays.iter().map(|o| o.entity_id).collect();
    assert!(
        overlay_ids.contains(&100),
        "visible left-edge entity with missing 3D model must keep its overhead label, got {overlay_ids:?}"
    );
    assert!(
        overlay_ids.contains(&300),
        "center entity must emit overhead, got {overlay_ids:?}"
    );
    assert!(
        !overlay_ids.contains(&200),
        "far-offscreen entity must be rejected by conservative overhead culling, got {overlay_ids:?}"
    );
    assert!(
        overlay_ids.windows(2).all(|w| w[0] < w[1]),
        "overlays must remain in strict ascending dw_id order, got {overlay_ids:?}"
    );

    // Warm snapshot: borrowed NormalNpc key hits cache and suppresses failed Entity B retry.
    let attempts_after_cold = sim.render_bridge.load_attempts_total();
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(
        sim.render_bridge.load_attempts_total(),
        attempts_after_cold,
        "warm frame must hit borrowed NormalNpc cache and suppress failed retry without reloading"
    );

    // Invalidate Entity A's display_type: borrowed comparison detects mismatch and triggers reload.
    sim.world.get_mut(key_a).unwrap().npc_res_type = "__invalidated_display_type__".to_string();
    sim.render_snapshot_with_offsets_into(&camera, 16.0, &reconciler, &mut frame);
    assert_eq!(
        sim.render_bridge.load_attempts_total(),
        attempts_after_cold + 1,
        "changing NormalNpc display_type must invalidate borrowed cache hit and trigger exactly one load"
    );

    // Shift focus to (4, 3) without respawning: Entity B in (2, 3) exits the 3x3 window while
    // Entity D (dw_id = 50) in (5, 3) enters in strict ascending dw_id order.
    sim.world.recenter_region_window(RegionCoord::new(4, 3));
    let cap_before = keys.capacity();
    sim.world
        .collect_active_entity_keys_into(&mut seen, &mut keys);
    let dw_ids_after_shift: Vec<u32> = keys
        .iter()
        .map(|&k| sim.world.get(k).unwrap().dw_id)
        .collect();
    assert_eq!(dw_ids_after_shift, vec![50, 200, 300, 1000]);
    let expected_after_shift: Vec<EntityKey> = sim
        .world
        .active_entities()
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys, expected_after_shift);
    assert!(keys.capacity() >= cap_before);
}
