//! `TASK-11-06-08`: non-advancing scene collection, world transforms, `SceneQueue` ordering,
//! `nameplate::build_overhead` projection, lifecycle pruning, failure isolation, visibility split,
//! and local sleep-effect delivery backed by real client PAKs.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{
    calculate_isometric_sort_key_mps, read_vfs_gbk, AnimationClip, AnimationSetFile,
    AnimationTrackData, IsometricCamera, LogicalAction, NpcResRegistry, RegionCoord, SceneItem,
    SceneLayer, ScreenCoord, MAT4_IDENTITY,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

mod player_equip_common;
use jx2_world::{
    entity_world_mps, entity_world_transform, load_npc_registry, mps_to_map,
    resolve_available_clip, EntityKey, EntityVisualModel, NameColorPalette, NpcDoing, NpcKind,
    NpcTemplateTable, OverheadDisplayOptions, RenderFrame, WorldMpsCoord, WorldRenderBridge,
    WorldSimulation, WorldState, MAX_VISUAL_LOAD_ATTEMPTS,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs_with_paks(pak_names: &[&str]) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-08: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in pak_names {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-08: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-08: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    real_vfs_with_paks(&["settings_c.pak", "settings.pak", "image.pak"])
}

fn real_vfs_with_shiina() -> Arc<VirtualFileSystem> {
    real_vfs_with_paks(&[
        "shiina.pak",
        "update.pak",
        "update_c.pak",
        "settings.pak",
        "resource.pak",
        "image.pak",
    ])
}

fn real_registry(vfs: &VirtualFileSystem) -> NpcResRegistry {
    load_npc_registry(vfs).expect("TASK-11-06-08: character/npcres tables must load")
}

fn setup_world_with_local_player(
    vfs: &VirtualFileSystem,
    player_dw_id: u32,
    mps: (i32, i32),
) -> (WorldState, EntityKey) {
    let templates = NpcTemplateTable::from_vfs(vfs).expect("TASK-11-06-08: npcs.txt must load");
    let mut world = WorldState::new(templates);
    world.recenter_region_window(ACTIVE_CENTER);

    let player_key = world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(mps))
        .expect("spawn local player");
    {
        let player = world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.name = "LocalHero".to_string();
        player.npc_res_type.clear();
        player.stature_offset = 0;
    }
    assert!(world.bind_local_player_counterpart(player_key, player_dw_id));
    (world, player_key)
}

fn spawn_wooden_dummy(
    world: &mut WorldState,
    dw_id: u32,
    mps: (i32, i32),
    map_z: i32,
    dir: u8,
) -> EntityKey {
    let key = world
        .spawn_from_setting_idx(dw_id, (4u32 << 16) | 1, Some(mps))
        .expect("spawn wooden dummy");
    let npc = world.get_mut(key).expect("npc exists");
    assert_eq!(npc.npc_res_type, "木人桩");
    npc.map_z = map_z;
    npc.dir = dir;
    npc.stature_offset = 0;
    key
}

fn project_origin_through_view_proj(
    camera: &IsometricCamera,
    world_transform: [[f32; 4]; 4],
) -> ScreenCoord {
    let view_proj = camera.build_isometric_view_proj(50_000.0);
    let o = world_transform[3];
    let clip = [
        view_proj[0][0] * o[0]
            + view_proj[1][0] * o[1]
            + view_proj[2][0] * o[2]
            + view_proj[3][0] * o[3],
        view_proj[0][1] * o[0]
            + view_proj[1][1] * o[1]
            + view_proj[2][1] * o[2]
            + view_proj[3][1] * o[3],
        view_proj[0][2] * o[0]
            + view_proj[1][2] * o[1]
            + view_proj[2][2] * o[2]
            + view_proj[3][2] * o[3],
        view_proj[0][3] * o[0]
            + view_proj[1][3] * o[1]
            + view_proj[2][3] * o[2]
            + view_proj[3][3] * o[3],
    ];
    let ndc_x = clip[0] / clip[3];
    let ndc_y = clip[1] / clip[3];
    ScreenCoord::new(
        (ndc_x + 1.0) * 0.5 * camera.viewport_width as f32,
        (1.0 - ndc_y) * 0.5 * camera.viewport_height as f32,
    )
}

fn scene_mesh_ids(frame: &RenderFrame) -> Vec<u64> {
    frame
        .scene
        .items()
        .iter()
        .filter(|entry| matches!(entry.item, SceneItem::Mesh(_)))
        .map(|entry| entry.entity_id)
        .collect()
}

fn overlay_ids(frame: &RenderFrame) -> Vec<u32> {
    frame.overlays.iter().map(|o| o.entity_id).collect()
}

#[test]
fn scene_transform_and_overlay_share_world_position() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);

    let player_dw_id = 0x1001;
    let player_mps = (ACTIVE_MPS.0 + 40, ACTIVE_MPS.1 + 120);
    let (mut world, player_key) = setup_world_with_local_player(&vfs, player_dw_id, player_mps);
    {
        let player = world.get_mut(player_key).expect("player");
        player.equipment.is_riding = true;
        player.dir = 0;
        player.map_z = 32;
        player_equip_common::arm_with_dual_sabers(player, bridge.registry());
    }

    let npc1_dw_id = 0x2001;
    let npc1_key = spawn_wooden_dummy(
        &mut world,
        npc1_dw_id,
        (ACTIVE_MPS.0 - 60, ACTIVE_MPS.1 + 40),
        0,
        16,
    );
    let npc2_dw_id = 0x2002;
    let npc2_key = spawn_wooden_dummy(
        &mut world,
        npc2_dw_id,
        (ACTIVE_MPS.0 + 120, ACTIVE_MPS.1 + 200),
        64,
        48,
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load character_name_color.ini");
    let options = OverheadDisplayOptions::default();

    bridge.advance_visuals(&world, 50.0);

    let (
        p_elapsed,
        mount_elapsed,
        leg_elapsed,
        body_elapsed,
        head_elapsed,
        rw_elapsed,
        lw_elapsed,
        rider_anchor_is_root,
        player_scale_pct,
        expected_rw_transform,
        expected_lw_transform,
    ) = match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll {
            paperdoll, mount, ..
        } => {
            assert!(mount.rider_anchor_is_root);
            let scale_pct = bridge.get_visual(player_key).expect("player").scale_pct;
            let world_tf = entity_world_transform(world.get(player_key).unwrap(), scale_pct);
            let mut paperdoll_copy = paperdoll.clone();
            jx2_world::apply_paperdoll_world_transform(&mut paperdoll_copy, world_tf);
            (
                paperdoll.elapsed_ms,
                paperdoll.mount.as_ref().expect("mount").elapsed_ms,
                paperdoll.leg.as_ref().expect("leg").elapsed_ms,
                paperdoll.body.as_ref().expect("body").elapsed_ms,
                paperdoll.head.as_ref().expect("head").elapsed_ms,
                paperdoll.right_weapon.as_ref().expect("rw").elapsed_ms,
                paperdoll.left_weapon.as_ref().expect("lw").elapsed_ms,
                mount.rider_anchor_is_root,
                scale_pct,
                paperdoll_copy
                    .right_weapon
                    .as_ref()
                    .expect("rw")
                    .world_transform,
                paperdoll_copy
                    .left_weapon
                    .as_ref()
                    .expect("lw")
                    .world_transform,
            )
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    };
    assert!(rider_anchor_is_root);

    let npc1_elapsed = match &bridge.get_visual(npc1_key).expect("npc1").model {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc, got {other:?}"),
    };
    let npc2_elapsed = match &bridge.get_visual(npc2_key).expect("npc2").model {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc, got {other:?}"),
    };

    let frame1 = bridge.collect_scene(&world, &camera, &palette, &options);
    let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);

    // Repeated collect_scene leaves elapsed_ms identical (non-advancing).
    match &bridge.get_visual(player_key).expect("player visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert_eq!(paperdoll.elapsed_ms, p_elapsed);
            assert_eq!(paperdoll.mount.as_ref().unwrap().elapsed_ms, mount_elapsed);
            assert_eq!(paperdoll.leg.as_ref().unwrap().elapsed_ms, leg_elapsed);
            assert_eq!(paperdoll.body.as_ref().unwrap().elapsed_ms, body_elapsed);
            assert_eq!(paperdoll.head.as_ref().unwrap().elapsed_ms, head_elapsed);
            assert_eq!(
                paperdoll.right_weapon.as_ref().unwrap().elapsed_ms,
                rw_elapsed
            );
            assert_eq!(
                paperdoll.left_weapon.as_ref().unwrap().elapsed_ms,
                lw_elapsed
            );
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
    match &bridge.get_visual(npc1_key).expect("npc1").model {
        EntityVisualModel::NormalNpc { model, .. } => assert_eq!(model.elapsed_ms, npc1_elapsed),
        other => panic!("expected NormalNpc, got {other:?}"),
    }
    match &bridge.get_visual(npc2_key).expect("npc2").model {
        EntityVisualModel::NormalNpc { model, .. } => assert_eq!(model.elapsed_ms, npc2_elapsed),
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // 6 player parts + 2 NPCs = 8 meshes total.
    let items = frame2.scene.items();
    assert_eq!(items.len(), 8);
    assert_eq!(frame1.scene.items().len(), 8);

    // Deterministic ascending (layer, sort_key, entity_id, insert_order).
    for pair in items.windows(2) {
        assert_eq!(pair[0].layer, SceneLayer::WorldEntity);
        assert_eq!(pair[1].layer, SceneLayer::WorldEntity);
        let ord = pair[0]
            .sort_key
            .total_cmp(&pair[1].sort_key)
            .then_with(|| pair[0].entity_id.cmp(&pair[1].entity_id))
            .then_with(|| pair[0].insert_order.cmp(&pair[1].insert_order));
        assert!(ord.is_lt(), "scene items not strictly ordered: {pair:?}");
    }

    let player_root_tf = entity_world_transform(world.get(player_key).unwrap(), player_scale_pct);
    let npc1_tf = entity_world_transform(
        world.get(npc1_key).unwrap(),
        bridge.get_visual(npc1_key).unwrap().scale_pct,
    );
    let npc2_tf = entity_world_transform(
        world.get(npc2_key).unwrap(),
        bridge.get_visual(npc2_key).unwrap().scale_pct,
    );

    let mut player_parts = Vec::new();
    for entry in items {
        assert_eq!(entry.layer, SceneLayer::WorldEntity);
        let mesh_item = match &entry.item {
            SceneItem::Mesh(mesh) => mesh,
            other => panic!("expected Mesh item, got {other:?}"),
        };
        assert_ne!(mesh_item.world_transform, MAT4_IDENTITY);

        if entry.entity_id == u64::from(player_dw_id) {
            player_parts.push((entry.insert_order, mesh_item.world_transform));
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(player_key).unwrap()))
            );
        } else if entry.entity_id == u64::from(npc1_dw_id) {
            assert_eq!(mesh_item.world_transform, npc1_tf);
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(npc1_key).unwrap()))
            );
        } else if entry.entity_id == u64::from(npc2_dw_id) {
            assert_eq!(mesh_item.world_transform, npc2_tf);
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(npc2_key).unwrap()))
            );
        } else {
            panic!("unexpected entity_id {}", entry.entity_id);
        }
    }

    // All 6 player parts (mount -> leg -> body -> head -> right_weapon -> left_weapon) in ascending insert_order.
    assert_eq!(player_parts.len(), 6);
    for pair in player_parts.windows(2) {
        assert!(pair[0].0 < pair[1].0);
    }
    assert_eq!(player_parts[0].1, player_root_tf); // mount
    assert_eq!(player_parts[1].1, player_root_tf); // leg
    assert_eq!(player_parts[2].1, player_root_tf); // body
    assert_eq!(player_parts[3].1, player_root_tf); // head
    assert_eq!(player_parts[4].1, expected_rw_transform); // right weapon
    assert_eq!(player_parts[5].1, expected_lw_transform); // left weapon

    // World transform origin projected via view_proj agrees with OverheadOverlayDescriptor::anchor (< 1.0 px).
    assert_eq!(frame2.overlays.len(), 3);
    for (dw_id, tf) in [
        (player_dw_id, player_root_tf),
        (npc1_dw_id, npc1_tf),
        (npc2_dw_id, npc2_tf),
    ] {
        let overlay = frame2
            .overlays
            .iter()
            .find(|o| o.entity_id == dw_id)
            .unwrap_or_else(|| panic!("missing overlay for {dw_id}"));
        let projected = project_origin_through_view_proj(&camera, tf);
        let dx = (projected.x - overlay.anchor.x).abs();
        let dy = (projected.y - overlay.anchor.y).abs();
        assert!(
            dx < 1.0 && dy < 1.0,
            "entity {dw_id:#x}: projected {projected:?} vs overlay anchor {:?} (dx={dx}, dy={dy})",
            overlay.anchor
        );
    }
}

#[test]
fn scene_lifecycle_prunes_removed_reset_and_inactive_entities() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");

    // Place local player in (2, 3) so recentering to (1, 3) keeps player active while moving (4, 3) into buffer.
    let player_dw_id = 0x1001;
    let player_mps = (2 * 512 + 128, 3 * 1024 + 128);
    let (mut world, player_key) = setup_world_with_local_player(&vfs, player_dw_id, player_mps);

    let npc_a_dw_id = 0x2001;
    let npc_a_key = spawn_wooden_dummy(&mut world, npc_a_dw_id, ACTIVE_MPS, 0, 0);
    let npc_b_dw_id = 0x2002;
    let npc_b_mps = (4 * 512 + 128, 3 * 1024 + 128);
    let _npc_b_key = spawn_wooden_dummy(&mut world, npc_b_dw_id, npc_b_mps, 0, 16);

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(
        overlay_ids(&frame),
        vec![player_dw_id, npc_a_dw_id, npc_b_dw_id]
    );
    assert!(scene_mesh_ids(&frame).contains(&u64::from(npc_a_dw_id)));
    assert!(scene_mesh_ids(&frame).contains(&u64::from(npc_b_dw_id)));

    // Remove npc_a: drops exact meshes and overlay.
    assert!(world.remove_entity(npc_a_key).is_some());
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(overlay_ids(&frame), vec![player_dw_id, npc_b_dw_id]);
    assert!(!scene_mesh_ids(&frame).contains(&u64::from(npc_a_dw_id)));
    assert!(scene_mesh_ids(&frame).contains(&u64::from(npc_b_dw_id)));

    // Recenter to (1, 3): (4, 3) leaves active 3x3 window into buffered pool; npc_b meshes and overlay drop.
    world.recenter_region_window(RegionCoord::new(1, 3));
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(overlay_ids(&frame), vec![player_dw_id]);
    assert!(!scene_mesh_ids(&frame).contains(&u64::from(npc_b_dw_id)));

    // Recenter back to (3, 3): (4, 3) re-enters active 3x3 window; npc_b meshes and overlay return cleanly.
    world.recenter_region_window(RegionCoord::new(3, 3));
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(overlay_ids(&frame), vec![player_dw_id, npc_b_dw_id]);
    assert!(scene_mesh_ids(&frame).contains(&u64::from(npc_b_dw_id)));

    // sync_world preserves local_player (detached: region_slot == None) and clears non-local entities,
    // so the active-window scene, overlays, and visual cache are empty until re-attached.
    world.sync_world(100, 0x0003_0003, 0);
    assert_eq!(world.local_player, Some(player_key));
    assert_eq!(world.get(player_key).unwrap().region_slot, None);
    assert!(world.get_by_dw_id(npc_b_dw_id).is_none());
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame.scene.is_empty());
    assert!(frame.overlays.is_empty());
    assert_eq!(bridge.cached_visual_count(), 0);

    // Full teardown via unbind + remove_entity clears local_player so same-dw_id respawn works cleanly.
    world.unbind_local_player_counterpart(true);
    assert!(world.remove_entity(player_key).is_some());
    assert!(world.local_player.is_none());

    // Re-bind local player in the reset world, then verify same-dw_id respawn after removal emits
    // the new generation cleanly.
    let reset_player_key = world
        .spawn_from_setting_idx(player_dw_id, (4u32 << 16) | 1, Some(player_mps))
        .expect("spawn reset local player");
    {
        let player = world.get_mut(reset_player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.name = "LocalHero".to_string();
        player.npc_res_type.clear();
        player.stature_offset = 0;
    }
    assert!(world.bind_local_player_counterpart(reset_player_key, player_dw_id));

    let first_key = spawn_wooden_dummy(&mut world, npc_a_dw_id, ACTIVE_MPS, 0, 0);
    bridge.advance_visuals(&world, 50.0);
    assert!(world.remove_entity(first_key).is_some());
    let respawn_key = spawn_wooden_dummy(&mut world, npc_a_dw_id, ACTIVE_MPS, 0, 32);
    assert_ne!(first_key, respawn_key);

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(overlay_ids(&frame), vec![player_dw_id, npc_a_dw_id]);
    assert!(scene_mesh_ids(&frame).contains(&u64::from(npc_a_dw_id)));
    match &bridge
        .get_visual(respawn_key)
        .expect("respawned visual")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => assert_eq!(model.elapsed_ms, 0.0),
        other => panic!("expected NormalNpc, got {other:?}"),
    }
    assert!(bridge.get_visual(first_key).is_none());
    assert!(bridge.get_visual(respawn_key).unwrap().scale_pct > 0.0);
    assert_eq!(
        mps_to_map(WorldMpsCoord::new(ACTIVE_MPS.0, ACTIVE_MPS.1, 0)).region,
        ACTIVE_CENTER
    );
}

#[test]
fn failed_model_preserves_siblings_and_eligible_overheads() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs, 0x1001, ACTIVE_MPS);

    let bad_dw_id = 0x3001;
    let bad_key = spawn_wooden_dummy(&mut world, bad_dw_id, ACTIVE_MPS, 0, 0);
    world.get_mut(bad_key).expect("bad npc").npc_res_type = "__broken__".to_string();

    let good_dw_id = 0x3002;
    let _good_key = spawn_wooden_dummy(
        &mut world,
        good_dw_id,
        (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1 + 64),
        0,
        0,
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let frame1 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(
        bridge
            .failure_for(bad_key)
            .expect("failure recorded")
            .attempts,
        MAX_VISUAL_LOAD_ATTEMPTS
    );
    assert!(!scene_mesh_ids(&frame1).contains(&u64::from(bad_dw_id)));
    assert!(scene_mesh_ids(&frame1).contains(&u64::from(good_dw_id)));
    assert!(overlay_ids(&frame1).contains(&bad_dw_id));
    assert!(overlay_ids(&frame1).contains(&good_dw_id));

    bridge.advance_visuals(&world, 16.0);
    let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(
        bridge.failure_for(bad_key).expect("failure kept").attempts,
        MAX_VISUAL_LOAD_ATTEMPTS
    );
    assert!(!scene_mesh_ids(&frame2).contains(&u64::from(bad_dw_id)));
    assert!(scene_mesh_ids(&frame2).contains(&u64::from(good_dw_id)));
    assert!(overlay_ids(&frame2).contains(&bad_dw_id));
    assert!(overlay_ids(&frame2).contains(&good_dw_id));
}

#[test]
fn visibility_split_and_local_sleep_effect_reach_render_frame() {
    let vfs = real_vfs();
    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let local_dw_id = 0x1001;
    let (mut world, player_key) = setup_world_with_local_player(&vfs, local_dw_id, ACTIVE_MPS);

    let concealed_dw_id = 0x4001;
    let concealed_key = spawn_wooden_dummy(
        &mut world,
        concealed_dw_id,
        (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1 + 48),
        0,
        0,
    );

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    // Local player attr_c2 = 1 suppresses meshes while keeping local overhead (0x004efd12..0x004efd31).
    world.get_mut(player_key).expect("local player").attr_c2 = 1;
    // Remote NPC concealed (attr_c1 = 2, non-teammate) suppresses both mesh and overhead.
    world.get_mut(concealed_key).expect("remote npc").attr_c1 = 2;

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(!scene_mesh_ids(&frame).contains(&u64::from(local_dw_id)));
    assert!(overlay_ids(&frame).contains(&local_dw_id));
    assert!(!scene_mesh_ids(&frame).contains(&u64::from(concealed_dw_id)));
    assert!(!overlay_ids(&frame).contains(&concealed_dw_id));
    assert!(!frame.local_sleep_effect_active);

    // Toggle local sleep bit true -> false and verify RenderFrame::local_sleep_effect_active.
    world.apply_local_sleep_bit(local_dw_id, true);
    let frame_sleeping = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame_sleeping.local_sleep_effect_active);

    world.apply_local_sleep_bit(local_dw_id, false);
    let frame_awake = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(!frame_awake.local_sleep_effect_active);
}

#[test]
fn missing_clip_falls_back_instead_of_removing_visual() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let run_res = registry
        .resolve_normal_npc("木人桩", LogicalAction::Run)
        .expect("resolve wooden dummy run");
    let ani_bytes = read_vfs_gbk(&vfs, &run_res.ani_path).expect("001a.Ani bytes");
    let ani_set = AnimationSetFile::parse(&ani_bytes).expect("001a.Ani parses");
    assert!(
        ani_set.find_clip(&run_res.clip_name).is_none(),
        "requested Run clip '{}' must be absent from {}",
        run_res.clip_name,
        run_res.ani_path
    );

    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let (mut world, _player_key) = setup_world_with_local_player(&vfs, 0x1001, ACTIVE_MPS);

    let stand_npc_dw_id = 0x5001;
    let stand_npc_key = spawn_wooden_dummy(
        &mut world,
        stand_npc_dw_id,
        (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32),
        0,
        0,
    );

    let cold_run_dw_id = 0x5002;
    let cold_run_key = spawn_wooden_dummy(
        &mut world,
        cold_run_dw_id,
        (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1 + 64),
        0,
        0,
    );
    world.get_mut(cold_run_key).expect("cold run npc").doing = NpcDoing::Run;

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let active_clip = |bridge: &WorldRenderBridge, key: EntityKey| match &bridge
        .get_visual(key)
        .expect("visual present")
        .model
    {
        EntityVisualModel::NormalNpc { model, .. } => model.active_clip.clone(),
        other => panic!("expected NormalNpc, got {other:?}"),
    };

    let frame1 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(scene_mesh_ids(&frame1).contains(&u64::from(stand_npc_dw_id)));
    assert!(scene_mesh_ids(&frame1).contains(&u64::from(cold_run_dw_id)));
    assert!(bridge.failure_for(stand_npc_key).is_none());
    assert!(bridge.failure_for(cold_run_key).is_none());
    assert_eq!(
        active_clip(&bridge, stand_npc_key).as_deref(),
        Some("站立01")
    );
    assert_eq!(
        active_clip(&bridge, cold_run_key).as_deref(),
        Some("站立01")
    );

    let attempts_after_frame1 = bridge.load_attempts_total();

    // Transition stand_npc to Run (missing in 001a.Ani): same-file fast path must keep it visible without reloading.
    world.get_mut(stand_npc_key).expect("stand npc").doing = NpcDoing::Run;
    let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(
        bridge.load_attempts_total(),
        attempts_after_frame1,
        "Stand->Run must reuse the same-file fast path without a full reload"
    );
    assert!(scene_mesh_ids(&frame2).contains(&u64::from(stand_npc_dw_id)));
    assert!(bridge.failure_for(stand_npc_key).is_none());
    assert_eq!(
        active_clip(&bridge, stand_npc_key).as_deref(),
        Some("站立01")
    );
}

fn make_test_anim_set(names: &[&str]) -> AnimationSetFile {
    let clips = names
        .iter()
        .map(|name| AnimationClip {
            name: (*name).to_string(),
            anim_type: 0,
            track: AnimationTrackData::Unknown {
                anim_type: 0,
                raw_data: Vec::new(),
            },
        })
        .collect();
    AnimationSetFile { mask: 0, clips }
}

#[test]
fn resolve_available_clip_chain_order() {
    let empty = make_test_anim_set(&[]);
    assert_eq!(resolve_available_clip(&empty, "站立01", false), None);

    let full = make_test_anim_set(&["其他", "待机", "站立01", "行走01", "行走02"]);
    assert_eq!(resolve_available_clip(&full, "其他", false), Some("其他"));
    assert_eq!(
        resolve_available_clip(&full, "不存在", false),
        Some("行走02")
    );

    let no_walk2 = make_test_anim_set(&["其他", "待机", "站立01", "行走01"]);
    assert_eq!(
        resolve_available_clip(&no_walk2, "不存在", false),
        Some("行走01")
    );

    let no_walk = make_test_anim_set(&["其他", "待机", "站立01"]);
    assert_eq!(
        resolve_available_clip(&no_walk, "不存在", false),
        Some("站立01")
    );

    let idle_only = make_test_anim_set(&["其他", "待机"]);
    assert_eq!(
        resolve_available_clip(&idle_only, "不存在", false),
        Some("待机")
    );

    let arbitrary_only = make_test_anim_set(&["自定义动作", "备用"]);
    assert_eq!(
        resolve_available_clip(&arbitrary_only, "不存在", false),
        Some("自定义动作")
    );

    let mounted = make_test_anim_set(&["行走02", "骑马空手站立", "骑马空手行走"]);
    assert_eq!(
        resolve_available_clip(&mounted, "不存在", true),
        Some("骑马空手行走")
    );
    assert_eq!(
        resolve_available_clip(&mounted, "不存在", false),
        Some("行走02")
    );
}

fn setup_normal_npc_world(
    vfs: &VirtualFileSystem,
    dw_id: u32,
    npc_res_type: &str,
) -> (WorldState, EntityKey) {
    let (mut world, _player_key) = setup_world_with_local_player(vfs, 0x1001, ACTIVE_MPS);
    let key = world
        .spawn_from_setting_idx(dw_id, (4u32 << 16) | 1, Some(ACTIVE_MPS))
        .expect("spawn normal npc");
    let npc = world.get_mut(key).expect("npc exists");
    npc.npc_res_type = npc_res_type.to_string();
    npc.stature_offset = 0;
    (world, key)
}

fn expect_mesh_item(entry: &jx2_render::SceneSortItem) -> &jx2_render::SceneMeshItem {
    match &entry.item {
        SceneItem::Mesh(mesh) => mesh,
        other => panic!("expected SceneItem::Mesh, got {other:?}"),
    }
}

fn assert_strictly_ascending_insert_order(items: &[&jx2_render::SceneSortItem]) {
    for pair in items.windows(2) {
        assert!(
            pair[0].insert_order < pair[1].insert_order,
            "expected ascending insert_order: {} vs {}",
            pair[0].insert_order,
            pair[1].insert_order
        );
    }
}

#[test]
fn armed_npc_collects_weapon_model_at_body_socket() {
    let vfs = real_vfs_with_shiina();
    let registry = real_registry(&vfs);
    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);
    let dw_id = 0x3001;
    let (world, npc_key) = setup_normal_npc_world(&vfs, dw_id, "刀匪");

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load character_name_color.ini");
    let options = OverheadDisplayOptions::default();

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    let npc_items: Vec<_> = frame
        .scene
        .items()
        .iter()
        .filter(|item| item.entity_id == u64::from(dw_id))
        .collect();
    assert_eq!(
        npc_items.len(),
        3,
        "armed NPC should submit body + 2 weapons"
    );
    assert_strictly_ascending_insert_order(&npc_items);

    let EntityVisualModel::NormalNpc { model, weapons, .. } =
        &bridge.get_visual(npc_key).expect("NPC visual").model
    else {
        panic!("expected NormalNpc");
    };
    assert_eq!(weapons.len(), 2, "刀匪 should load 2 positional weapons");

    // Push order: body -> weapons[0] -> weapons[1].
    let body_mesh = expect_mesh_item(npc_items[0]);
    assert!(Arc::ptr_eq(&body_mesh.mesh, &model.mesh));
    assert_eq!(body_mesh.world_transform, model.world_transform);
    assert_eq!(body_mesh.texture_hash, model.texture_hash);

    for (idx, weapon) in weapons.iter().enumerate() {
        let expected_matrix = model
            .get_socket_world_matrix(&weapon.socket_name)
            .unwrap_or_else(|| {
                panic!(
                    "armed NPC body must expose weapon socket '{}'",
                    weapon.socket_name
                )
            });
        assert_eq!(weapon.model.world_transform, expected_matrix);
        let tex_hash = weapon
            .model
            .texture_hash
            .expect("weapon should have a texture hash");
        assert!(
            bridge.resolved_texture_path(tex_hash).is_some(),
            "weapon texture hash 0x{tex_hash:08x} should resolve"
        );
        let submitted_weapon = expect_mesh_item(npc_items[idx + 1]);
        assert!(Arc::ptr_eq(&submitted_weapon.mesh, &weapon.model.mesh));
        assert_eq!(submitted_weapon.world_transform, expected_matrix);
        assert_eq!(submitted_weapon.texture_hash, Some(tex_hash));
    }
}

#[test]
fn mounted_npc_collects_peer_mount_at_shared_root() {
    let vfs = real_vfs_with_shiina();
    let registry = real_registry(&vfs);
    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);
    let dw_id = 0x3002;
    let (world, npc_key) = setup_normal_npc_world(&vfs, dw_id, "杨铠");

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load character_name_color.ini");
    let options = OverheadDisplayOptions::default();

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    let npc_items: Vec<_> = frame
        .scene
        .items()
        .iter()
        .filter(|item| item.entity_id == u64::from(dw_id))
        .collect();
    assert_eq!(
        npc_items.len(),
        3,
        "mounted NPC should submit mount + body + weapon; failure={:?}",
        bridge.failure_for(npc_key)
    );
    assert_strictly_ascending_insert_order(&npc_items);

    let (mount_tex_hash, weapon_tex_hash) = {
        let EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } = &bridge.get_visual(npc_key).expect("NPC visual").model
        else {
            panic!("expected NormalNpc");
        };
        let mount_model = mount.as_ref().expect("杨铠 should have a peer mount");
        assert_eq!(model.active_clip.as_deref(), Some("骑马空手站立"));
        assert_eq!(mount_model.active_clip.as_deref(), Some("骑马空手站立"));
        assert_eq!(mount_model.world_transform, model.world_transform);
        assert_eq!(weapons.len(), 1, "杨铠 should load 1 weapon");
        let weapon = &weapons[0];
        let expected_weapon_tf = model
            .get_socket_world_matrix(&weapon.socket_name)
            .unwrap_or_else(|| {
                panic!(
                    "mounted NPC body must expose weapon socket '{}'",
                    weapon.socket_name
                )
            });
        assert_eq!(weapon.model.world_transform, expected_weapon_tf);

        let mount_tex_hash = mount_model
            .texture_hash
            .expect("mount should have a texture hash");
        let weapon_tex_hash = weapon
            .model
            .texture_hash
            .expect("mounted NPC weapon should have a texture hash");

        // Push order: mount -> body -> weapon.
        let mount_item = expect_mesh_item(npc_items[0]);
        assert!(Arc::ptr_eq(&mount_item.mesh, &mount_model.mesh));
        assert_eq!(mount_item.world_transform, model.world_transform);
        assert_eq!(mount_item.texture_hash, Some(mount_tex_hash));

        let body_item = expect_mesh_item(npc_items[1]);
        assert!(Arc::ptr_eq(&body_item.mesh, &model.mesh));
        assert_eq!(body_item.world_transform, model.world_transform);
        assert_eq!(body_item.texture_hash, model.texture_hash);

        let weapon_item = expect_mesh_item(npc_items[2]);
        assert!(Arc::ptr_eq(&weapon_item.mesh, &weapon.model.mesh));
        assert_eq!(weapon_item.world_transform, expected_weapon_tf);
        assert_eq!(weapon_item.texture_hash, Some(weapon_tex_hash));

        (mount_tex_hash, weapon_tex_hash)
    };
    assert!(
        bridge.resolved_texture_path(mount_tex_hash).is_some(),
        "mount texture hash 0x{mount_tex_hash:08x} should resolve"
    );
    assert!(
        bridge.resolved_texture_path(weapon_tex_hash).is_some(),
        "weapon texture hash 0x{weapon_tex_hash:08x} should resolve"
    );

    bridge.advance_visuals(&world, 100.0);
    let EntityVisualModel::NormalNpc { model, mount, .. } =
        &bridge.get_visual(npc_key).expect("NPC visual").model
    else {
        panic!("expected NormalNpc");
    };
    let mount_model = mount.as_ref().expect("mount still present");
    assert!(model.elapsed_ms > 0.0, "body elapsed_ms should advance");
    assert!(
        mount_model.elapsed_ms > 0.0,
        "mount elapsed_ms should advance"
    );
}

#[test]
fn in_place_display_type_change_with_shared_body_paths_reloads_weapons_and_mount() {
    let vfs = real_vfs_with_shiina();
    let registry = real_registry(&vfs);

    // Find two valid normal NPCs that share body paths and mount_ani_path
    // but differ in weapon count/meshes or mount mesh/mtl.
    let mut keys: Vec<_> = registry.normal_npcs.keys().cloned().collect();
    keys.sort();

    type BodyFileSignature = (String, String, String, Option<String>);
    let mut groups: std::collections::HashMap<
        BodyFileSignature,
        Vec<(String, jx2_render::NormalNpcResolvedRes)>,
    > = std::collections::HashMap::new();
    let stand_action = NpcDoing::Stand.to_logical_action();
    for display_type in keys {
        if let Ok(resolved) = registry.resolve_normal_npc(&display_type, stand_action) {
            if resolved.weapons.is_empty() && resolved.mount.is_none() {
                continue;
            }
            let sig = (
                resolved.mesh_path.clone(),
                resolved.mtl_path.clone(),
                resolved.ani_path.clone(),
                resolved.mount.as_ref().map(|m| m.ani_path.clone()),
            );
            groups
                .entry(sig)
                .or_default()
                .push((display_type, resolved));
        }
    }

    let mut cache = jx2_world::NpcVisualCache::new();
    let mut selected_pair = None;
    for mut candidates in groups.into_values() {
        if candidates.len() < 2 {
            continue;
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0));
        let mut valid_loaded = Vec::new();
        for (dt, resolved) in candidates {
            if let Ok(loaded) = cache.load_model(&vfs, &registry, &dt, stand_action) {
                valid_loaded.push((dt, resolved, loaded));
            }
        }
        for i in 0..valid_loaded.len() {
            for j in (i + 1)..valid_loaded.len() {
                let (dt_a, res_a, load_a) = &valid_loaded[i];
                let (dt_b, res_b, load_b) = &valid_loaded[j];
                let weapons_differ = res_a.weapons != res_b.weapons
                    && (load_a.weapons.len() != load_b.weapons.len()
                        || load_a
                            .weapons
                            .iter()
                            .zip(load_b.weapons.iter())
                            .any(|(wa, wb)| !Arc::ptr_eq(&wa.model.mesh, &wb.model.mesh)));
                let mount_differs = res_a.mount != res_b.mount
                    && (load_a.mount.is_some() != load_b.mount.is_some()
                        || matches!(
                            (&load_a.mount, &load_b.mount),
                            (Some(ma), Some(mb)) if ma.texture_hash != mb.texture_hash || !Arc::ptr_eq(&ma.mesh, &mb.mesh)
                        ));
                if weapons_differ || mount_differs {
                    selected_pair = Some((
                        dt_a.clone(),
                        load_a.weapons.len(),
                        load_a.mount.is_some(),
                        dt_b.clone(),
                        load_b.weapons.len(),
                        load_b.mount.as_ref().and_then(|m| m.texture_hash),
                    ));
                    break;
                }
            }
            if selected_pair.is_some() {
                break;
            }
        }
        if selected_pair.is_some() {
            break;
        }
    }

    let (first_dt, _first_w, _first_m, second_dt, expected_w_len, expected_mount_tex) =
        selected_pair.expect(
            "real registry must contain two NPCs sharing body paths with distinct weapons/mount",
        );

    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);
    let dw_id = 0x3003;
    let (mut world, npc_key) = setup_normal_npc_world(&vfs, dw_id, &first_dt);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load character_name_color.ini");
    let options = OverheadDisplayOptions::default();

    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let attempts_after_first = bridge.load_attempts_total();

    world.get_mut(npc_key).expect("npc exists").npc_res_type = second_dt.clone();
    let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);

    assert!(
        bridge.load_attempts_total() > attempts_after_first,
        "changing display_type from '{first_dt}' to '{second_dt}' must bypass fast path and reload"
    );
    let instance = bridge.get_visual(npc_key).expect("reloaded visual");
    assert_eq!(
        instance.request_key,
        jx2_world::VisualRequestKey::NormalNpc {
            display_type: second_dt,
            action: stand_action,
        }
    );
    let EntityVisualModel::NormalNpc { weapons, mount, .. } = &instance.model else {
        panic!("expected NormalNpc");
    };
    assert_eq!(weapons.len(), expected_w_len);
    assert_eq!(
        mount.as_ref().and_then(|m| m.texture_hash),
        expected_mount_tex
    );
    let expected_mesh_count = 1 + usize::from(mount.is_some()) + expected_w_len;
    let npc_items: Vec<_> = frame2
        .scene
        .items()
        .iter()
        .filter(|item| item.entity_id == u64::from(dw_id))
        .collect();
    assert_eq!(npc_items.len(), expected_mesh_count);
}

#[test]
fn collect_scene_culls_offscreen_entities_with_zoom_scaled_margin() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load character_name_color.ini");
    let options = OverheadDisplayOptions::default();

    let (mut world, _player_key) = setup_world_with_local_player(&vfs, 0x4001, ACTIVE_MPS);
    // Viewport width = 400 (half = 200). With zoom-scaled +/-256 px margin:
    // - At zoom = 5500 (scale = 1.0): max dx = 200 + 256 = 456 MPS.
    // - At zoom = 10000 (scale = 2.0): max dx = 100 + 256 = 356 MPS.
    // - At zoom = 3250 (scale = 0.5): max dx = 400 + 256 = 656 MPS.
    // Both NPCs stay inside the active 3x3 region window (rx = 4 ends at 2559):
    // mid_id at dx = +400 (inside at 1.0x/0.5x, culled at 2.0x), far_id at dx = +750 (culled at all).
    let mid_id = 0x4002;
    let far_id = 0x4003;
    let mid_mps = (ACTIVE_MPS.0 + 400, ACTIVE_MPS.1);
    let far_mps = (ACTIVE_MPS.0 + 750, ACTIVE_MPS.1);
    world
        .spawn_from_setting_idx(mid_id, (4u32 << 16) | 1, Some(mid_mps))
        .expect("spawn mid npc");
    world
        .spawn_from_setting_idx(far_id, (4u32 << 16) | 1, Some(far_mps))
        .expect("spawn far npc");
    assert!(
        world
            .active_entities()
            .iter()
            .any(|(_, e)| e.dw_id == mid_id)
            && world
                .active_entities()
                .iter()
                .any(|(_, e)| e.dw_id == far_id),
        "both test NPCs must be active in WorldState so culling is strictly frustum-driven"
    );

    let mut camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 400, 480);

    // scale = 1.0 (zoom 5500): dx=+400 -> screen_x = 200 + 400 = 600 <= 400 + 256 = 656 (kept);
    // dx=+750 -> screen_x = 950 > 656 (culled).
    camera.set_zoom(5500);
    let frame_1x = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame_1x.scene.items().iter().any(|i| i.entity_id == 0x4001));
    assert!(
        frame_1x
            .scene
            .items()
            .iter()
            .any(|i| i.entity_id == u64::from(mid_id)),
        "entity inside 1.0x zoom-scaled margin must be queued"
    );
    assert!(
        !frame_1x
            .scene
            .items()
            .iter()
            .any(|i| i.entity_id == u64::from(far_id)),
        "entity outside 1.0x zoom-scaled margin must be culled"
    );

    // scale = 2.0 (zoom 10000): dx=+400 -> screen_x = 200 + 800 = 1000 > 400 + 512 = 912 (culled).
    camera.set_zoom(10000);
    let frame_2x = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame_2x.scene.items().iter().any(|i| i.entity_id == 0x4001));
    assert!(
        !frame_2x
            .scene
            .items()
            .iter()
            .any(|i| i.entity_id == u64::from(mid_id)),
        "entity outside 2.0x zoom-scaled margin must be culled when zoomed in"
    );
    assert!(!frame_2x
        .scene
        .items()
        .iter()
        .any(|i| i.entity_id == u64::from(far_id)));

    // scale = 0.5 (zoom 3250): dx=+400 -> screen_x = 200 + 200 = 400 <= 400 + 128 = 528 (kept);
    // dx=+750 -> screen_x = 200 + 375 = 575 > 528 (culled).
    camera.set_zoom(3250);
    let frame_half = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(
        frame_half
            .scene
            .items()
            .iter()
            .any(|i| i.entity_id == u64::from(mid_id)),
        "entity inside 0.5x zoom-scaled margin must be queued when zoomed out"
    );
    assert!(
        !frame_half
            .scene
            .items()
            .iter()
            .any(|i| i.entity_id == u64::from(far_id)),
        "entity outside 0.5x zoom-scaled margin must stay culled"
    );
}

#[test]
fn render_frame_projects_ground_objects_with_state_metrics_and_formatted_label() {
    use jx2_protocol::{S2cObjSyncPayload, S2cObjSyncState};
    use jx2_vfs::hash_bytes;
    use jx2_world::{ObjDataKindTable, ObjVisualMetrics};

    let tsv = b"Name\tKind\tObstacle\tLifeTime\tLayer\tHeight\tScale\tMesh\tMtl\tImage\tSound\n\
MoneyRow\tMoney\t0\t0\t0\t0\t\tmoney.mesh\tmoney.mtl\tmoney.spr\tcoin.wav\n\
BoxRow\tBox\t1\t45\t2\t32\t120\tbox.mesh\tbox.mtl\tbox.spr\tbox.wav\n";
    let table = ObjDataKindTable::parse(tsv);
    let money_data_id = hash_bytes(b"MoneyRow") as i32;
    let box_data_id = hash_bytes(b"BoxRow") as i32;

    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.ground_objects.set_kind_table(table);

    world.ground_objects.apply_add(&S2cObjSyncPayload {
        obj_id: 20,
        data_id: money_data_id,
        map_x: ACTIVE_MPS.0 + 16,
        map_y: ACTIVE_MPS.1 + 16,
        dir: 70,
        state: 0,
        param0: 250,
        param1: 0,
        color_or_flag: 1,
        raw_name: b"Luong".to_vec(),
        sound_flag: false,
        have_name: true,
    });
    world.ground_objects.apply_add(&S2cObjSyncPayload {
        obj_id: 10,
        data_id: box_data_id,
        map_x: ACTIVE_MPS.0,
        map_y: ACTIVE_MPS.1,
        dir: 16,
        state: 0,
        param0: 0,
        param1: 0,
        color_or_flag: 0,
        raw_name: b"Chest".to_vec(),
        sound_flag: false,
        have_name: true,
    });
    assert!(world.ground_objects.apply_state(&S2cObjSyncState {
        obj_id: 10,
        state: 1,
    }));

    let vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
    let mut bridge = WorldRenderBridge::with_registry(vfs, NpcResRegistry::new_empty());
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 800, 600);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(frame.ground_objects.len(), 2);
    assert_eq!(frame.ground_objects[0].obj_id, 10);
    assert_eq!(frame.ground_objects[1].obj_id, 20);

    let box_desc = &frame.ground_objects[0];
    assert_eq!(box_desc.state, 1);
    assert_eq!(box_desc.lifetime_remaining, 45);
    assert_eq!(box_desc.dir, 16);
    assert_eq!(
        box_desc.visual_metrics,
        ObjVisualMetrics {
            obstacle: 1,
            layer: 2,
            height: 32,
            scale: 120,
        }
    );

    let money_desc = &frame.ground_objects[1];
    assert_eq!(money_desc.label, "250Luong");
    assert_eq!(money_desc.dir, 0);
    assert_eq!(money_desc.visual_metrics.scale, 100);
    assert_eq!(money_desc.mesh, "money.mesh");
    assert_eq!(money_desc.mtl, "money.mtl");
    assert_eq!(money_desc.image_or_sfx, "money.spr");
    assert_eq!(money_desc.sound, "coin.wav");
}

#[test]
fn decorate_model_and_effect_socket_attachment_transforms() {
    use jx2_render::{DecorateEffectEntry, DecorateModelEntry};

    let mut registry = NpcResRegistry::new_empty();
    registry.decorate_models.insert(
        "ModelDeco".to_string(),
        DecorateModelEntry {
            section_name: "ModelDeco".to_string(),
            trans: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 10.0, 20.0, 30.0],
            slot_name: "S_HR".to_string(),
            mesh_name: r"\image\player\deco.mesh".to_string(),
            mtl_name: String::new(),
            ani_name: String::new(),
        },
    );
    registry.decorate_effects.insert(
        "EffectDeco".to_string(),
        DecorateEffectEntry {
            section_name: "EffectDeco".to_string(),
            trans_scale: [1.0, 1.0, 1.0],
            trans_rot: [0.0, 0.0, 0.0],
            trans_translate: [5.0, -3.0, 2.0],
            slot_name: "S_HR".to_string(),
            effect_name: r"\image\effect\sfx\deco.3e".to_string(),
        },
    );
    registry.decorate_effects.insert(
        "EmptyEffect".to_string(),
        DecorateEffectEntry {
            section_name: "EmptyEffect".to_string(),
            trans_scale: [1.0, 1.0, 1.0],
            trans_rot: [0.0, 0.0, 0.0],
            trans_translate: [0.0, 0.0, 0.0],
            slot_name: "S_HR".to_string(),
            effect_name: "   ".to_string(),
        },
    );

    let vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
    let bridge = WorldRenderBridge::with_registry(vfs, registry);
    let socket_world = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [100.0, 200.0, 300.0, 1.0],
    ];

    let (entry, model_world) = bridge
        .resolve_decorate_model_transform("ModelDeco", socket_world)
        .expect("ModelDeco must resolve");
    assert_eq!(entry.section_name, "ModelDeco");
    assert_eq!(model_world[3], [110.0, 220.0, 330.0, 1.0]);
    assert!(bridge
        .resolve_decorate_model_transform("MissingModel", socket_world)
        .is_none());

    let mut out = Vec::new();
    assert!(bridge.push_decorate_effect("EffectDeco", 42, socket_world, &mut out));
    assert!(!bridge.push_decorate_effect("MissingEffect", 42, socket_world, &mut out));
    assert!(!bridge.push_decorate_effect("EmptyEffect", 42, socket_world, &mut out));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].entity_dw_id, 42);
    assert_eq!(out[0].effect_path, r"\image\effect\sfx\deco.3e");
    assert_eq!(out[0].socket_world_transform[3], [105.0, 197.0, 302.0, 1.0]);
}

#[test]
fn cosmetic_extra_slots_mount_aura_and_packed_23_emit_decorate_effects() {
    use jx2_render::{DecorateEffectEntry, WeaponEffectActiveEntry};
    use jx2_world::{decorate_effect_slot_key, mount_aura_decorate_key};

    assert_eq!(decorate_effect_slot_key(0, 5).as_deref(), Some("Cap_5"));
    assert_eq!(decorate_effect_slot_key(1, 7).as_deref(), Some("Cloth_7"));
    assert_eq!(decorate_effect_slot_key(2, 9).as_deref(), Some("Foot_9"));
    assert_eq!(decorate_effect_slot_key(0, 0), None);
    assert_eq!(decorate_effect_slot_key(3, 5), None);

    assert_eq!(mount_aura_decorate_key(3, 0).as_deref(), Some("Horse_3"));
    assert_eq!(mount_aura_decorate_key(3, 1).as_deref(), Some("Horse_3_1"));
    assert_eq!(mount_aura_decorate_key(3, 9).as_deref(), Some("Horse_3_9"));
    assert_eq!(mount_aura_decorate_key(0, 0), None);
    assert_eq!(mount_aura_decorate_key(3, 10), None);

    let vfs = real_vfs();
    let mut registry = real_registry(&vfs);
    for (key, path) in [
        ("Cap_5", r"\image\effect\sfx\cap_5.3e"),
        ("Cloth_7", r"\image\effect\sfx\cloth_7.3e"),
        ("Foot_9", r"\image\effect\sfx\foot_9.3e"),
        ("Horse_3", r"\image\effect\sfx\horse_3.3e"),
        ("Horse_3_1", r"\image\effect\sfx\horse_3_1.3e"),
    ] {
        registry.decorate_effects.insert(
            key.to_string(),
            DecorateEffectEntry {
                section_name: key.to_string(),
                trans_scale: [1.0, 1.0, 1.0],
                trans_rot: [0.0, 0.0, 0.0],
                trans_translate: [0.0, 0.0, 0.0],
                slot_name: String::new(),
                effect_name: path.to_string(),
            },
        );
    }
    registry.weapon_effect_active.insert(
        2,
        WeaponEffectActiveEntry {
            weapon_detail_type: 2,
            active_ani_on_horse: r"\image\effect\sfx\wea_horse.3e".to_string(),
            active_ani_not_on_horse: r"\image\effect\sfx\wea_foot.3e".to_string(),
            active_sound_delay: 0,
            active_effect_delay: 0,
        },
    );

    let mut bridge = WorldRenderBridge::with_registry(vfs.clone(), registry);
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    let (mut world, player_key) = setup_world_with_local_player(&vfs, 0x1001, ACTIVE_MPS);
    world.set_mount_aura(player_key, 0, true, 3);
    {
        let player = world.get_mut(player_key).expect("player");
        player.equipment.extra_slots = [5, 0, 7, 0, 9, 0];
        player.set_riding(true);
        player.equipment.packed_23 = (2 << 11) | 1;
    }

    let frame_riding = bridge.collect_scene(&world, &camera, &palette, &options);
    let paths_riding: Vec<&str> = frame_riding
        .decorate_effects
        .iter()
        .map(|d| d.effect_path.as_str())
        .collect();
    assert_eq!(
        paths_riding,
        vec![
            r"\image\effect\sfx\cap_5.3e",
            r"\image\effect\sfx\cloth_7.3e",
            r"\image\effect\sfx\foot_9.3e",
            r"\image\effect\sfx\horse_3.3e",
            r"\image\effect\sfx\horse_3_1.3e",
            r"\image\effect\sfx\wea_horse.3e",
        ]
    );

    world.set_mount_aura(player_key, 0, false, 3);
    {
        let player = world.get_mut(player_key).expect("player");
        player.set_riding(false);
    }
    let frame_foot = bridge.collect_scene(&world, &camera, &palette, &options);
    let paths_foot: Vec<&str> = frame_foot
        .decorate_effects
        .iter()
        .map(|d| d.effect_path.as_str())
        .collect();
    assert_eq!(
        paths_foot,
        vec![
            r"\image\effect\sfx\cap_5.3e",
            r"\image\effect\sfx\cloth_7.3e",
            r"\image\effect\sfx\foot_9.3e",
            r"\image\effect\sfx\wea_foot.3e",
        ]
    );

    {
        let player = world.get_mut(player_key).expect("player");
        player.equipment.extra_slots = [0; 6];
        player.equipment.packed_23 = 0;
    }
    let frame_empty = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame_empty.decorate_effects.is_empty());
}

#[test]
fn shared_npc_res_registry_arc_is_reused_by_bridge_and_simulation() {
    let vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
    let shared = Arc::new(NpcResRegistry::new_empty());
    let bridge = WorldRenderBridge::with_shared_registry(Arc::clone(&vfs), Arc::clone(&shared));
    assert!(Arc::ptr_eq(&shared, &bridge.shared_registry()));

    if Path::new(REAL_CLIENT_DIR).exists() {
        let vfs = real_vfs();
        let real_shared = Arc::new(real_registry(&vfs));
        let sim = WorldSimulation::with_shared_registry(Arc::clone(&vfs), Arc::clone(&real_shared))
            .expect("WorldSimulation::with_shared_registry");
        assert!(Arc::ptr_eq(&real_shared, &sim.shared_npc_res()));
    }
}
