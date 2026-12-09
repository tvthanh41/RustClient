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
use jx2_world::{
    entity_world_mps, entity_world_transform, load_npc_registry, mps_to_map,
    resolve_available_clip, EntityKey, EntityVisualModel, NameColorPalette, NpcDoing, NpcKind,
    NpcTemplateTable, OverheadDisplayOptions, RenderFrame, WorldMpsCoord, WorldRenderBridge,
    WorldState, MAX_VISUAL_LOAD_ATTEMPTS,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-08: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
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
    let (mut world, _player_key) = setup_world_with_local_player(&vfs, player_dw_id, player_mps);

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

    // sync_world clears every visual and overlay.
    world.sync_world(100, 0x0003_0003, 0);
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame.scene.is_empty());
    assert!(frame.overlays.is_empty());
    assert_eq!(bridge.cached_visual_count(), 0);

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
