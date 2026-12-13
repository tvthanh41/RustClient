//! `TASK-11-06-73`: framed packet-to-render assembly seam tests.
//!
//! Exercises complete framed S2C packets (`0x22`, `0x23`, `0x24`, `0x25`, `0x6d`, `0x7e`,
//! `0x27`, `0x26`, `0x29`) across `ProtocolDispatcher -> WorldSyncHandler -> WorldState ->
//! WorldRenderBridge` backed by real client PAKs, without test-only entity builders or GPU
//! devices. Real-asset fixtures fail loudly via `assert!` when unavailable.

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::npc::{
    C2sNpcRequest, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition,
    S2cNpcCommandSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPosMinSync,
    S2cNpcRemoveSync, S2cNpcSecondarySync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{
    calculate_isometric_sort_key_mps, IsometricCamera, LogicalAction, RegionCoord, SceneItem,
    SceneLayer,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

mod player_equip_common;
use jx2_world::{
    apply_paperdoll_world_transform, entity_world_mps, entity_world_transform, load_npc_registry,
    wooden_dummy_expectation, EntityKey, EntityVisualModel, FiveElementSeries, NameColorPalette,
    NpcKind, NpcTemplate, NpcTemplateTable, OverheadDisplayOptions, OverheadTextKind, RenderFrame,
    WorldRenderBridge, WorldState, WorldSyncHandler, MAX_VISUAL_LOAD_ATTEMPTS,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const DUMMY_A_ID: u32 = 0x2001;
const DUMMY_B_ID: u32 = 0x2002;
const WOODEN_DUMMY_SETTING_IDX: u32 = (4u32 << 16) | 1;
const WASP_SETTING_IDX: u32 = (6u32 << 16) | 1;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-73: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-73: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-73: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn deliver_framed(
    dispatcher: &mut ProtocolDispatcher,
    handler: &mut WorldSyncHandler,
    world: &mut WorldState,
    packet: ServerPacket,
    tick: u64,
) {
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("S2C packet must encode cleanly");
    let decoded = dispatcher
        .decode_s2c(&bytes)
        .expect("S2C packet must decode cleanly");
    handler.handle_packet(world, &decoded, tick);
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
        secondary_name: "HeroStall".to_string(),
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

fn assert_finite_pose(pose: &jx2_render::SkeletalPose, expected_bones: usize) {
    assert_eq!(pose.bone_palette.len(), expected_bones);
    for (bone_idx, mat) in pose.bone_palette.iter().enumerate() {
        for (r, row) in mat.iter().enumerate() {
            for (c, val) in row.iter().enumerate() {
                assert!(
                    val.is_finite(),
                    "non-finite bone_palette[{bone_idx}][{r}][{c}] = {val}"
                );
            }
        }
    }
}

fn setup_assembly_pipeline(
    vfs: &Arc<VirtualFileSystem>,
) -> (
    WorldState,
    WorldSyncHandler,
    ProtocolDispatcher,
    WorldRenderBridge,
) {
    let templates = NpcTemplateTable::from_vfs(vfs).expect("npcs.txt must load from real VFS");
    let registry = load_npc_registry(vfs).expect("NpcResRegistry must load from real VFS");
    let world = WorldState::new(templates);
    let handler = WorldSyncHandler::new();
    let dispatcher = ProtocolDispatcher::new();
    let bridge = WorldRenderBridge::with_registry(Arc::clone(vfs), registry);
    (world, handler, dispatcher, bridge)
}

#[test]
fn framed_packet_replay_produces_expected_scene_and_overhead() {
    let vfs = real_vfs();
    let (mut world, mut handler, mut dispatcher, mut bridge) = setup_assembly_pipeline(&vfs);
    let palette = NameColorPalette::from_vfs(&vfs).expect("character_name_color.ini must load");
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let options = OverheadDisplayOptions::default();

    let dummy_a_mps = (ACTIVE_MPS.0 - 64, ACTIVE_MPS.1 + 32);
    let dummy_b_mps = (ACTIVE_MPS.0 + 96, ACTIVE_MPS.1 + 144);

    // 1. S2cSyncWorld (0x22)
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        sync_world_packet(100, ACTIVE_CENTER),
        1,
    );

    // 2. S2cPlayerNormalSync (0x23)
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
        2,
    );

    // 3. Two S2cNpcNormalSync (0x24) spawns:
    //    - DummyA uses real "大黄蜂" (template 6, supports Attack1)
    //    - DummyB uses real "木人桩" (template 4, wooden_dummy_expectation)
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(DUMMY_A_ID, WASP_SETTING_IDX, dummy_a_mps, 16, 80, "DummyA"),
        3,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(
            DUMMY_B_ID,
            WOODEN_DUMMY_SETTING_IDX,
            dummy_b_mps,
            48,
            100,
            "DummyB",
        ),
        4,
    );

    // 4. S2cNpcPosMinSync (0x25) on local player (sleep bit, stall hint=1, val8=1, camp=1)
    //    and on DummyA (life_percent=60, dir=32).
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: ACTIVE_MPS.0 as u32,
                mps_y: ACTIVE_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            flags1: (1 << 12) | (1 << 8) | (1 << 3) | (1 << 4) | 1,
            flags2: 0,
        }),
        5,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: DUMMY_A_ID,
            position: PackedNpcPosition {
                mps_x: dummy_a_mps.0 as u32,
                mps_y: dummy_a_mps.1 as u32,
                life_percent: 60,
                dir: 32,
                flag_bit30: false,
            },
            flags1: (1 << 4) | 5,
            flags2: 0,
        }),
        6,
    );

    // 5. S2cNpcMinSync (0x6d) on DummyB (life_percent=45), plus S2cNpcMedSync (0x7e) and
    //    S2cNpcSecondarySync (0x27) on DummyA verifying no crash/corrupted state.
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: DUMMY_B_ID,
            life_percent: 45,
            dir: 48,
            flags: NpcMinFlags {
                bit15: true,
                value3: 5,
                ..Default::default()
            },
        }),
        7,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: DUMMY_A_ID,
            mps_x: dummy_a_mps.0 as u32,
            life_percent: 60,
            mps_y: dummy_a_mps.1 as u32,
            dir: 32,
            related_id: 0,
            word_param: 0,
            byte_param1: 0,
            byte_param2: 0,
        }),
        8,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: DUMMY_A_ID,
            cmd_state: 1,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 0,
        }),
        9,
    );

    // 6. S2cNpcCommandSync (0x26) Attack (3) on DummyA, then advance and collect.
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: DUMMY_A_ID,
            cmd_kind: NpcCommandKind::Attack,
            param_x: ACTIVE_MPS.0,
            param_y: ACTIVE_MPS.1,
            param_z: 0,
            extra: 0,
            skill_params: Some((0, 0)),
        }),
        10,
    );

    let player_key = world.get_by_dw_id(LOCAL_PLAYER_ID).expect("local player");
    player_equip_common::arm_with_dual_sabers(
        world.get_mut(player_key).expect("local player"),
        bridge.registry(),
    );

    bridge.advance_visuals(&world, 50.0);
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);

    let dummy_a_key = world.get_by_dw_id(DUMMY_A_ID).expect("DummyA");
    let dummy_b_key = world.get_by_dw_id(DUMMY_B_ID).expect("DummyB");

    // Verify DummyA ("大黄蜂") paths, finite bone pose, and Attack1 active clip,
    // plus DummyB ("木人桩") matching wooden_dummy_expectation() with 4 finite bones.
    let expected_attack = bridge
        .registry()
        .resolve_normal_npc("大黄蜂", LogicalAction::Attack1)
        .expect("DummyA Attack1 clip resolution");
    match &bridge.get_visual(dummy_a_key).expect("DummyA visual").model {
        EntityVisualModel::NormalNpc {
            model,
            mesh_path,
            mtl_path,
            ani_path,
            ..
        } => {
            assert_eq!(mesh_path, &expected_attack.mesh_path);
            assert_eq!(mtl_path, &expected_attack.mtl_path);
            assert_eq!(ani_path, &expected_attack.ani_path);
            assert_eq!(
                model.active_clip.as_deref(),
                Some(expected_attack.clip_name.as_str())
            );
            let pose = model.evaluate_pose();
            assert_finite_pose(&pose, model.mesh.bone_count());
        }
        other => panic!("expected NormalNpc for DummyA, got {other:?}"),
    }

    let dummy_expected = wooden_dummy_expectation();
    match &bridge.get_visual(dummy_b_key).expect("DummyB visual").model {
        EntityVisualModel::NormalNpc {
            model,
            mesh_path,
            mtl_path,
            ani_path,
            ..
        } => {
            assert_eq!(mesh_path, dummy_expected.mesh_path);
            assert_eq!(mtl_path, dummy_expected.mtl_path);
            assert_eq!(ani_path, dummy_expected.ani_path);
            assert_eq!(model.active_clip.as_deref(), Some(dummy_expected.clip_name));
            let pose = model.evaluate_pose();
            assert_finite_pose(&pose, dummy_expected.bones);
        }
        other => panic!("expected NormalNpc for DummyB, got {other:?}"),
    }

    // Verify player 5 unmounted parts + DummyA + DummyB meshes and transforms/order.
    let items = frame.scene.items();
    assert_eq!(items.len(), 7, "5 player parts + 2 NPCs = 7 scene meshes");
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

    let player_scale = bridge.get_visual(player_key).unwrap().scale_pct;
    let player_root_tf = entity_world_transform(world.get(player_key).unwrap(), player_scale);
    let (expected_rw_tf, expected_lw_tf) = match &bridge.get_visual(player_key).unwrap().model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.mount.is_none());
            let mut copy = paperdoll.clone();
            apply_paperdoll_world_transform(&mut copy, player_root_tf);
            (
                copy.right_weapon.as_ref().unwrap().world_transform,
                copy.left_weapon.as_ref().unwrap().world_transform,
            )
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    };
    let dummy_a_tf = entity_world_transform(
        world.get(dummy_a_key).unwrap(),
        bridge.get_visual(dummy_a_key).unwrap().scale_pct,
    );
    let dummy_b_tf = entity_world_transform(
        world.get(dummy_b_key).unwrap(),
        bridge.get_visual(dummy_b_key).unwrap().scale_pct,
    );

    let mut player_part_tfs = Vec::new();
    let mut dummy_a_count = 0usize;
    let mut dummy_b_count = 0usize;
    for entry in items {
        let mesh = match &entry.item {
            SceneItem::Mesh(mesh) => mesh,
            other => panic!("expected Mesh item, got {other:?}"),
        };
        if entry.entity_id == u64::from(LOCAL_PLAYER_ID) {
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(player_key).unwrap()))
            );
            player_part_tfs.push(mesh.world_transform);
        } else if entry.entity_id == u64::from(DUMMY_A_ID) {
            assert_eq!(mesh.world_transform, dummy_a_tf);
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(dummy_a_key).unwrap()))
            );
            dummy_a_count += 1;
        } else if entry.entity_id == u64::from(DUMMY_B_ID) {
            assert_eq!(mesh.world_transform, dummy_b_tf);
            assert_eq!(
                entry.sort_key,
                calculate_isometric_sort_key_mps(entity_world_mps(world.get(dummy_b_key).unwrap()))
            );
            dummy_b_count += 1;
        } else {
            panic!("unexpected entity_id {}", entry.entity_id);
        }
    }
    assert_eq!(player_part_tfs.len(), 5);
    assert_eq!(player_part_tfs[0], player_root_tf); // leg
    assert_eq!(player_part_tfs[1], player_root_tf); // body
    assert_eq!(player_part_tfs[2], player_root_tf); // head
    assert_eq!(player_part_tfs[3], expected_rw_tf); // right_weapon
    assert_eq!(player_part_tfs[4], expected_lw_tf); // left_weapon
    assert_eq!(dummy_a_count, 1);
    assert_eq!(dummy_b_count, 1);

    // Local sleep effect active.
    assert!(frame.local_sleep_effect_active);

    // Verify overlays.
    assert_eq!(
        overlay_ids(&frame),
        vec![LOCAL_PLAYER_ID, DUMMY_A_ID, DUMMY_B_ID]
    );
    let expected_dummy_color = palette.npc_level_diff_color(1 - 30);

    let player_ov = &frame.overlays[0];
    assert!(player_ov.anchor.x.is_finite() && player_ov.anchor.y.is_finite());
    assert_eq!(player_ov.health_bar.unwrap().life_percent, 100);
    assert_eq!(player_ov.lines.len(), 2);
    assert_eq!(player_ov.lines[0].kind, OverheadTextKind::PrimaryName);
    assert_eq!(player_ov.lines[0].text, "HeroLocal");
    assert_eq!(player_ov.lines[0].color_argb, palette.player_faction_belong);
    assert_eq!(player_ov.lines[1].kind, OverheadTextKind::StallBanner);
    assert_eq!(player_ov.lines[1].text, "HeroStall");

    let dummy_a_ov = &frame.overlays[1];
    assert!(dummy_a_ov.anchor.x.is_finite() && dummy_a_ov.anchor.y.is_finite());
    assert_eq!(dummy_a_ov.health_bar.unwrap().life_percent, 60);
    assert_eq!(dummy_a_ov.lines.len(), 1);
    assert_eq!(dummy_a_ov.lines[0].text, "DummyA");
    assert_eq!(dummy_a_ov.lines[0].color_argb, expected_dummy_color);

    let dummy_b_ov = &frame.overlays[2];
    assert!(dummy_b_ov.anchor.x.is_finite() && dummy_b_ov.anchor.y.is_finite());
    assert_eq!(dummy_b_ov.health_bar.unwrap().life_percent, 45);
    assert_eq!(dummy_b_ov.lines.len(), 1);
    assert_eq!(dummy_b_ov.lines[0].text, "DummyB");
    assert_eq!(dummy_b_ov.lines[0].color_argb, expected_dummy_color);

    // Documented TODO(FEAT-11-05A) mount-rebuild check: is_riding true -> 6 parts, false -> 5 parts.
    world.get_mut(player_key).unwrap().equipment.is_riding = true;
    let mounted_frame = bridge.collect_scene(&world, &camera, &palette, &options);
    let mounted_player_meshes = scene_mesh_ids(&mounted_frame)
        .into_iter()
        .filter(|&id| id == u64::from(LOCAL_PLAYER_ID))
        .count();
    assert_eq!(mounted_player_meshes, 6);

    world.get_mut(player_key).unwrap().equipment.is_riding = false;
    let unmounted_frame = bridge.collect_scene(&world, &camera, &palette, &options);
    let unmounted_player_meshes = scene_mesh_ids(&unmounted_frame)
        .into_iter()
        .filter(|&id| id == u64::from(LOCAL_PLAYER_ID))
        .count();
    assert_eq!(unmounted_player_meshes, 5);

    // Framed S2cNpcRemoveSync (0x29) for DummyA drops its meshes and overlay while keeping player & DummyB.
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: DUMMY_A_ID }),
        11,
    );
    let after_remove = bridge.collect_scene(&world, &camera, &palette, &options);
    let after_ids = scene_mesh_ids(&after_remove);
    assert!(!after_ids.contains(&u64::from(DUMMY_A_ID)));
    assert!(after_ids.contains(&u64::from(LOCAL_PLAYER_ID)));
    assert!(after_ids.contains(&u64::from(DUMMY_B_ID)));
    assert_eq!(
        overlay_ids(&after_remove),
        vec![LOCAL_PLAYER_ID, DUMMY_B_ID]
    );
}

#[test]
fn replay_covers_generation_window_and_failure_recovery() {
    let vfs = real_vfs();
    let (mut world, mut handler, mut dispatcher, mut bridge) = setup_assembly_pipeline(&vfs);
    let palette = NameColorPalette::from_vfs(&vfs).expect("character_name_color.ini must load");
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let options = OverheadDisplayOptions::default();

    let dummy_a_mps = (ACTIVE_MPS.0 - 48, ACTIVE_MPS.1 + 32);
    let respawn_id = 0x2099u32;
    let respawn_mps = (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1 + 64);

    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        sync_world_packet(100, ACTIVE_CENTER),
        1,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
        2,
    );

    // 1. Repeat packet idempotence: identical 0x24 twice for DummyA.
    let dummy_a_pkt = npc_normal_sync_packet(
        DUMMY_A_ID,
        WOODEN_DUMMY_SETTING_IDX,
        dummy_a_mps,
        16,
        100,
        "DummyA",
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        dummy_a_pkt.clone(),
        3,
    );
    deliver_framed(&mut dispatcher, &mut handler, &mut world, dummy_a_pkt, 4);
    let frame_idempotent = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(bridge.cached_visual_count(), 2);
    assert_eq!(
        scene_mesh_ids(&frame_idempotent)
            .into_iter()
            .filter(|&id| id == u64::from(DUMMY_A_ID))
            .count(),
        1
    );
    assert_eq!(
        overlay_ids(&frame_idempotent),
        vec![LOCAL_PLAYER_ID, DUMMY_A_ID]
    );

    // 2. Unknown-before-spawn recovery: 0x25 for unknown 0x2099 emits C2sNpcRequest and no ghost visual.
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: respawn_id,
            position: PackedNpcPosition {
                mps_x: respawn_mps.0 as u32,
                mps_y: respawn_mps.1 as u32,
                life_percent: 100,
                dir: 8,
                flag_bit30: false,
            },
            flags1: (1 << 4) | 5,
            flags2: 0,
        }),
        5,
    );
    assert_eq!(
        handler.drain_outbound_requests(),
        vec![C2sNpcRequest::new(respawn_id).unwrap()]
    );
    assert!(world.get_by_dw_id(respawn_id).is_none());
    let before_respawn_spawn = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(!scene_mesh_ids(&before_respawn_spawn).contains(&u64::from(respawn_id)));
    assert!(!overlay_ids(&before_respawn_spawn).contains(&respawn_id));

    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(
            respawn_id,
            WOODEN_DUMMY_SETTING_IDX,
            respawn_mps,
            8,
            100,
            "RespawnDummy",
        ),
        6,
    );
    let after_respawn_spawn = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(scene_mesh_ids(&after_respawn_spawn).contains(&u64::from(respawn_id)));
    assert!(overlay_ids(&after_respawn_spawn).contains(&respawn_id));

    // 3. Same-ID generation respawn: advance 80ms -> remove 0x29 -> respawn 0x24.
    let old_key: EntityKey = world.get_by_dw_id(respawn_id).expect("0x2099 spawned");
    bridge.advance_visuals(&world, 80.0);
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: respawn_id }),
        7,
    );
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(
            respawn_id,
            WOODEN_DUMMY_SETTING_IDX,
            respawn_mps,
            24,
            100,
            "RespawnDummy",
        ),
        8,
    );
    let new_key = world.get_by_dw_id(respawn_id).expect("0x2099 respawned");
    assert_ne!(new_key, old_key);
    let respawn_frame = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(bridge.get_visual(old_key).is_none());
    assert!(scene_mesh_ids(&respawn_frame).contains(&u64::from(respawn_id)));
    match &bridge.get_visual(new_key).expect("respawned visual").model {
        EntityVisualModel::NormalNpc { model, .. } => assert_eq!(model.elapsed_ms, 0.0),
        other => panic!("expected NormalNpc, got {other:?}"),
    }

    // 4. Missing-asset failure isolation.
    let bad_template_id = 9999u16;
    assert!(world.templates.get(bad_template_id).is_none());
    world.templates.insert(NpcTemplate {
        template_id: bad_template_id,
        name: "MissingAssemblyNpc".to_string(),
        kind: NpcKind::Monster,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 100,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "__missing_assembly_npc__".to_string(),
        replace_res: String::new(),
    });
    let bad_id = 0x3099u32;
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(
            bad_id,
            (u32::from(bad_template_id) << 16) | 1,
            (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1 + 32),
            0,
            100,
            "BrokenNpc",
        ),
        9,
    );
    let bad_key = world.get_by_dw_id(bad_id).expect("bad npc spawned");
    for tick_idx in 0..3 {
        let frame = bridge.collect_scene(&world, &camera, &palette, &options);
        assert_eq!(
            bridge
                .failure_for(bad_key)
                .expect("failure recorded")
                .attempts,
            MAX_VISUAL_LOAD_ATTEMPTS
        );
        assert!(!scene_mesh_ids(&frame).contains(&u64::from(bad_id)));
        assert!(overlay_ids(&frame).contains(&bad_id));
        assert!(scene_mesh_ids(&frame).contains(&u64::from(DUMMY_A_ID)));
        assert!(overlay_ids(&frame).contains(&DUMMY_A_ID));
        if tick_idx < 2 {
            bridge.advance_visuals(&world, 16.0);
        }
    }

    // 5. Active 3x3 window exit/reentry & 0x22 reset.
    let edge_id = 0x4099u32;
    let edge_mps = (4 * 512 + 128, 3 * 1024 + 128);
    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        npc_normal_sync_packet(
            edge_id,
            WOODEN_DUMMY_SETTING_IDX,
            edge_mps,
            0,
            100,
            "DummyEdge",
        ),
        10,
    );
    let edge_in_window = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(scene_mesh_ids(&edge_in_window).contains(&u64::from(edge_id)));
    assert!(overlay_ids(&edge_in_window).contains(&edge_id));

    world.recenter_region_window(RegionCoord::new(1, 3));
    let edge_out_of_window = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(!scene_mesh_ids(&edge_out_of_window).contains(&u64::from(edge_id)));
    assert!(!overlay_ids(&edge_out_of_window).contains(&edge_id));

    world.recenter_region_window(ACTIVE_CENTER);
    let edge_reentered = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(scene_mesh_ids(&edge_reentered).contains(&u64::from(edge_id)));
    assert!(overlay_ids(&edge_reentered).contains(&edge_id));

    deliver_framed(
        &mut dispatcher,
        &mut handler,
        &mut world,
        sync_world_packet(101, ACTIVE_CENTER),
        11,
    );
    let after_reset = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(after_reset.scene.is_empty());
    assert!(after_reset.overlays.is_empty());
    assert_eq!(bridge.cached_visual_count(), 0);
    assert_eq!(bridge.failed_visual_count(), 0);
}

#[test]
fn render_cadence_does_not_change_world_outcomes() {
    let vfs = real_vfs();
    let palette = NameColorPalette::from_vfs(&vfs).expect("character_name_color.ini must load");
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    let options = OverheadDisplayOptions::default();
    let dummy_mps = (ACTIVE_MPS.0 - 32, ACTIVE_MPS.1 + 48);

    let (mut world_a, mut handler_a, mut dispatcher_a, mut bridge_a) =
        setup_assembly_pipeline(&vfs);
    let (mut world_b, mut handler_b, mut dispatcher_b, mut bridge_b) =
        setup_assembly_pipeline(&vfs);

    // Feed identical framed 0x22, 0x23, 0x24 ("DummyA"), prepare_entity_durations, and 0x26 Attack.
    for (world, handler, dispatcher, bridge) in [
        (
            &mut world_a,
            &mut handler_a,
            &mut dispatcher_a,
            &mut bridge_a,
        ),
        (
            &mut world_b,
            &mut handler_b,
            &mut dispatcher_b,
            &mut bridge_b,
        ),
    ] {
        deliver_framed(
            dispatcher,
            handler,
            world,
            sync_world_packet(100, ACTIVE_CENTER),
            1,
        );
        deliver_framed(
            dispatcher,
            handler,
            world,
            local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS),
            2,
        );
        deliver_framed(
            dispatcher,
            handler,
            world,
            npc_normal_sync_packet(DUMMY_A_ID, WASP_SETTING_IDX, dummy_mps, 16, 100, "DummyA"),
            3,
        );
        let dummy_key = world.get_by_dw_id(DUMMY_A_ID).expect("DummyA spawned");
        assert!(bridge.prepare_entity_durations(world, dummy_key).is_some());
        deliver_framed(
            dispatcher,
            handler,
            world,
            ServerPacket::NpcCommandSync(S2cNpcCommandSync {
                npc_id: DUMMY_A_ID,
                cmd_kind: NpcCommandKind::Attack,
                param_x: ACTIVE_MPS.0,
                param_y: ACTIVE_MPS.1,
                param_z: 0,
                extra: 0,
                skill_params: Some((0, 0)),
            }),
            4,
        );
    }

    let key_a = world_a.get_by_dw_id(DUMMY_A_ID).expect("DummyA in world A");
    let key_b = world_b.get_by_dw_id(DUMMY_A_ID).expect("DummyA in world B");
    for _ in 0..5 {
        world_a.step_entity_fsm(key_a).expect("step FSM A");
        world_b.step_entity_fsm(key_b).expect("step FSM B");
    }

    // Bridge A: single 100.0 ms advance + single collect.
    bridge_a.advance_visuals(&world_a, 100.0);
    let frame_a = bridge_a.collect_scene(&world_a, &camera, &palette, &options);

    // Bridge B: 5 x 20.0 ms advances interleaved with 3 extra collect_scene calls.
    for iter in 0..5 {
        bridge_b.advance_visuals(&world_b, 20.0);
        if iter < 3 {
            let _ = bridge_b.collect_scene(&world_b, &camera, &palette, &options);
        }
    }
    let frame_b = bridge_b.collect_scene(&world_b, &camera, &palette, &options);

    // Identical simulation state on A and B.
    let sim_snapshot = |world: &WorldState, key: EntityKey| {
        let e = world.get(key).expect("entity exists");
        (
            e.doing,
            e.cur_frame,
            e.total_frames,
            e.spatial,
            e.life_percent,
            e.duration_fallbacks,
        )
    };
    let snap_a = sim_snapshot(&world_a, key_a);
    let snap_b = sim_snapshot(&world_b, key_b);
    assert_eq!(snap_a, snap_b);

    // Matching visual progression (elapsed_ms and evaluated bone palette).
    let (elapsed_a, pose_a) = match &bridge_a.get_visual(key_a).unwrap().model {
        EntityVisualModel::NormalNpc { model, .. } => (model.elapsed_ms, model.evaluate_pose()),
        other => panic!("expected NormalNpc in A, got {other:?}"),
    };
    let (elapsed_b, pose_b) = match &bridge_b.get_visual(key_b).unwrap().model {
        EntityVisualModel::NormalNpc { model, .. } => (model.elapsed_ms, model.evaluate_pose()),
        other => panic!("expected NormalNpc in B, got {other:?}"),
    };
    assert!(
        (elapsed_a - elapsed_b).abs() < 1e-3,
        "elapsed mismatch: {elapsed_a} vs {elapsed_b}"
    );
    assert_eq!(pose_a.bone_palette.len(), pose_b.bone_palette.len());
    for (bone_idx, (ma, mb)) in pose_a
        .bone_palette
        .iter()
        .zip(pose_b.bone_palette.iter())
        .enumerate()
    {
        for r in 0..4 {
            for c in 0..4 {
                assert!(
                    (ma[r][c] - mb[r][c]).abs() < 1e-4,
                    "bone[{bone_idx}][{r}][{c}] mismatch: {} vs {}",
                    ma[r][c],
                    mb[r][c]
                );
            }
        }
    }

    // Identical scene mesh count, entity IDs, transforms, sort keys, and overlay descriptors.
    assert_eq!(frame_a.scene.items().len(), frame_b.scene.items().len());
    for (ia, ib) in frame_a
        .scene
        .items()
        .iter()
        .zip(frame_b.scene.items().iter())
    {
        assert_eq!(ia.layer, ib.layer);
        assert_eq!(ia.entity_id, ib.entity_id);
        assert_eq!(ia.sort_key.to_bits(), ib.sort_key.to_bits());
        match (&ia.item, &ib.item) {
            (SceneItem::Mesh(ma), SceneItem::Mesh(mb)) => {
                assert_eq!(ma.world_transform, mb.world_transform);
            }
            _ => panic!("expected Mesh items"),
        }
    }
    assert_eq!(frame_a.overlays, frame_b.overlays);

    // Calling collect_scene 3 more times on Bridge B changes neither elapsed_ms nor any WorldEntity field.
    for _ in 0..3 {
        let extra = bridge_b.collect_scene(&world_b, &camera, &palette, &options);
        assert_eq!(extra.overlays, frame_b.overlays);
    }
    let elapsed_b_after = match &bridge_b.get_visual(key_b).unwrap().model {
        EntityVisualModel::NormalNpc { model, .. } => model.elapsed_ms,
        other => panic!("expected NormalNpc in B, got {other:?}"),
    };
    assert_eq!(elapsed_b_after, elapsed_b);
    assert_eq!(sim_snapshot(&world_b, key_b), snap_b);
}
