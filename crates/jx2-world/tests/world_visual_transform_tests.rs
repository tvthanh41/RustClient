//! `TASK-11-06-65`: active-entity iteration, title override lookup, and 64-direction world transforms.

use std::collections::HashSet;
use std::path::Path;

use jx2_render::{LogicalAction, NpcResRegistry, MAT4_IDENTITY};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

mod player_equip_common;
use jx2_world::{
    apply_paperdoll_world_transform, apply_paperdoll_world_transform_with_poses,
    build_player_visual, entity_world_transform, load_npc_registry, mps_to_map, EntityEquipment,
    EntityKey, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable,
    PlayerNormalSyncMirror, PlayerVisualRequest, RegionCoord, WorldEntity, WorldMpsCoord,
    WorldState, DIR64_COS_Q10, DIR64_SIN_Q10,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-65: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-65: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-65: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

fn real_registry(vfs: &VirtualFileSystem) -> NpcResRegistry {
    load_npc_registry(vfs).expect("TASK-11-06-65: 人物类型/npcres tables must load")
}

fn synthetic_entity(dw_id: u32, spatial: MapCellCoord) -> WorldEntity {
    WorldEntity {
        key: slotmap::KeyData::default().into(),
        dw_id,
        template_id: 1,
        level: 1,
        sex: 1,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 0,
        route: 0,
        current_camp: 0,
        name: format!("Entity_{dw_id}"),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: "标准男主角".into(),
        walk_speed: 8,
        run_speed: 16,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        action_durations: Default::default(),
        duration_fallbacks: 0,
        target_mps: None,
        spatial,
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
    }
}

#[test]
fn active_entities_excludes_buffered_and_detached_without_duplicates() {
    let mut world = WorldState::new(NpcTemplateTable::empty());

    // First center around (12, 10) and spawn an entity in (13, 10).
    // When we later recenter around (10, 10), (13, 10) remains in the 15-slot pool
    // as an inactive buffered slot (only 10 slots used out of 15).
    world.recenter_region_window(RegionCoord::new(12, 10));
    let buffered_key = world
        .spawn_entity(synthetic_entity(
            20,
            MapCellCoord::new(RegionCoord::new(13, 10), 2, 3),
        ))
        .expect("spawn buffered entity");
    assert!(world.get(buffered_key).unwrap().region_slot.is_some());

    // Recenter active 3x3 window to (10, 10): x in 9..=11, y in 9..=11.
    world.recenter_region_window(RegionCoord::new(10, 10));
    assert!(
        world.get_region(RegionCoord::new(13, 10)).is_some(),
        "(13, 10) must stay loaded in an inactive buffered pool slot"
    );
    assert!(
        world.get_active_region(RegionCoord::new(13, 10)).is_none(),
        "(13, 10) must be outside the active 3x3 window"
    );
    assert!(world.get(buffered_key).unwrap().region_slot.is_some());

    // Spawn two active-window entities out of dw_id order.
    let active_hi = world
        .spawn_entity(synthetic_entity(
            30,
            MapCellCoord::new(RegionCoord::new(10, 10), 4, 5),
        ))
        .expect("spawn active_hi");
    let active_lo = world
        .spawn_entity(synthetic_entity(
            10,
            MapCellCoord::new(RegionCoord::new(9, 9), 1, 2),
        ))
        .expect("spawn active_lo");

    // Spawn a detached entity whose region is not in the 15-slot pool at all.
    let detached_key = world
        .spawn_entity(synthetic_entity(
            5,
            MapCellCoord::new(RegionCoord::new(50, 50), 0, 0),
        ))
        .expect("spawn detached entity");
    assert!(world.get(detached_key).unwrap().region_slot.is_none());

    // Inject a duplicate key entry into an active region to verify deduplication.
    world
        .get_region_mut(RegionCoord::new(10, 10))
        .expect("active center region")
        .entities
        .push(active_hi);

    let active = world.active_entities();
    let returned_keys: Vec<EntityKey> = active.iter().map(|&(k, _)| k).collect();
    let returned_dw_ids: Vec<u32> = active.iter().map(|(_, e)| e.dw_id).collect();

    assert_eq!(returned_keys, vec![active_lo, active_hi]);
    assert_eq!(returned_dw_ids, vec![10, 30]);
    assert!(!returned_keys.contains(&buffered_key));
    assert!(!returned_keys.contains(&detached_key));

    let unique: HashSet<EntityKey> = returned_keys.iter().copied().collect();
    assert_eq!(unique.len(), returned_keys.len());
}

#[test]
fn dir64_world_transform_matches_movement_trig_and_elevation() {
    let scale_pct = 60.0_f32;
    let s = scale_pct / 100.0;
    let expected_up_z = s;

    let mps_x = 41234;
    let mps_y = 87654;
    let map_z = 321;
    let spatial = mps_to_map(WorldMpsCoord::new(mps_x, mps_y, 0));

    for dir in 0u8..64 {
        let mut entity = synthetic_entity(100 + dir as u32, spatial);
        entity.dir = dir;
        entity.map_z = map_z;

        let m = entity_world_transform(&entity, scale_pct);

        // Translation row [3][0..4] equals [mps.x, mps.y, map_z, 1.0].
        assert_eq!(m[3], [mps_x as f32, mps_y as f32, map_z as f32, 1.0]);

        // Model forward (0, 0, -1, 0) * m = (-m[2][0], -m[2][1], -m[2][2], -m[2][3]).
        let fwd_x = -m[2][0] / s;
        let fwd_y = -m[2][1] / s;
        let fwd_z = -m[2][2];
        let expected_x = DIR64_COS_Q10[dir as usize] as f32 / 1024.0;
        let expected_y = DIR64_SIN_Q10[dir as usize] as f32 / 1024.0;

        assert!(
            (fwd_x - expected_x).abs() < 2e-3,
            "dir {dir}: forward x {fwd_x} != expected {expected_x}"
        );
        assert!(
            (fwd_y - expected_y).abs() < 2e-3,
            "dir {dir}: forward y {fwd_y} != expected {expected_y}"
        );
        assert!(
            fwd_z.abs() < 1e-6,
            "dir {dir}: forward z must be 0, got {fwd_z}"
        );

        // Model up (0, 1, 0, 0) * m = m[1].
        assert!(m[1][0].abs() < 1e-6);
        assert!(m[1][1].abs() < 1e-6);
        assert!(
            (m[1][2] - expected_up_z).abs() < 1e-6,
            "dir {dir}: up z {} != expected {expected_up_z}",
            m[1][2]
        );
        assert!(m[1][3].abs() < 1e-6);
    }
}

#[test]
fn apply_paperdoll_world_transform_syncs_mount_and_weapons_without_advancing_time() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let mut armed = synthetic_entity(0, MapCellCoord::default());
    player_equip_common::arm_with_dual_sabers(&mut armed, &registry);
    let equipment = armed.equipment;

    let mut visual = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: true,
            equipment: &equipment,
            action: LogicalAction::NormalStand,
            skill_clip: None,
            speed_percent_override: None,
        },
    )
    .expect("mounted player visual must build from real PAKs");

    assert!(
        visual.mount.rider_anchor_is_root,
        "default real mount must anchor rider at root"
    );
    assert!(visual.paperdoll.mount.is_some());

    visual.paperdoll.update(125.0);

    let paperdoll_elapsed = visual.paperdoll.elapsed_ms;
    let mount_elapsed = visual.paperdoll.mount.as_ref().unwrap().elapsed_ms;
    let head_elapsed = visual.paperdoll.head.as_ref().unwrap().elapsed_ms;
    let body_elapsed = visual.paperdoll.body.as_ref().unwrap().elapsed_ms;
    let leg_elapsed = visual.paperdoll.leg.as_ref().unwrap().elapsed_ms;
    let rw_elapsed = visual.paperdoll.right_weapon.as_ref().unwrap().elapsed_ms;
    let lw_elapsed = visual.paperdoll.left_weapon.as_ref().unwrap().elapsed_ms;

    let mut entity = synthetic_entity(777, mps_to_map(WorldMpsCoord::new(40960, 87040, 0)));
    entity.dir = 16;
    entity.map_z = 256;
    let transform = entity_world_transform(&entity, 60.0);
    assert_ne!(transform, MAT4_IDENTITY);

    apply_paperdoll_world_transform(&mut visual.paperdoll, transform);

    assert_eq!(visual.paperdoll.world_transform, transform);
    assert_eq!(
        visual.paperdoll.mount.as_ref().unwrap().world_transform,
        transform
    );
    assert_eq!(
        visual.paperdoll.head.as_ref().unwrap().world_transform,
        transform
    );
    assert_eq!(
        visual.paperdoll.body.as_ref().unwrap().world_transform,
        transform
    );
    assert_eq!(
        visual.paperdoll.leg.as_ref().unwrap().world_transform,
        transform
    );

    let body = visual.paperdoll.body.as_ref().unwrap();
    let expected_rw = body
        .get_socket_world_matrix("S_HR")
        .expect("body must expose S_HR socket");
    let expected_lw = body
        .get_socket_world_matrix("S_HL")
        .expect("body must expose S_HL socket");
    assert_eq!(
        visual
            .paperdoll
            .right_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        expected_rw
    );
    assert_eq!(
        visual
            .paperdoll
            .left_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        expected_lw
    );

    // Non-advancing guarantee: neither paperdoll nor any part advanced elapsed_ms.
    assert_eq!(visual.paperdoll.elapsed_ms, paperdoll_elapsed);
    assert_eq!(
        visual.paperdoll.mount.as_ref().unwrap().elapsed_ms,
        mount_elapsed
    );
    assert_eq!(
        visual.paperdoll.head.as_ref().unwrap().elapsed_ms,
        head_elapsed
    );
    assert_eq!(
        visual.paperdoll.body.as_ref().unwrap().elapsed_ms,
        body_elapsed
    );
    assert_eq!(
        visual.paperdoll.leg.as_ref().unwrap().elapsed_ms,
        leg_elapsed
    );
    assert_eq!(
        visual.paperdoll.right_weapon.as_ref().unwrap().elapsed_ms,
        rw_elapsed
    );
    assert_eq!(
        visual.paperdoll.left_weapon.as_ref().unwrap().elapsed_ms,
        lw_elapsed
    );
}

#[test]
fn template_table_res_type_override_resolves_deterministically() {
    let mut table = NpcTemplateTable::empty();
    table.insert(NpcTemplate {
        template_id: 20,
        name: "BOSSALPHA".into(),
        kind: NpcKind::Monster,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 1000,
        walk_speed: 8,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "res_20".into(),
        replace_res: String::new(),
    });
    table.insert(NpcTemplate {
        template_id: 5,
        name: "BossAlpha".into(),
        kind: NpcKind::Monster,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 500,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "res_5".into(),
        replace_res: String::new(),
    });
    table.insert(NpcTemplate {
        template_id: 30,
        name: "BlankRes".into(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Unknown,
        series_atk: FiveElementSeries::Unknown,
        life_max: 100,
        walk_speed: 0,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: String::new(),
        replace_res: String::new(),
    });
    table.insert(NpcTemplate {
        template_id: 40,
        name: "BLANKRES".into(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Unknown,
        series_atk: FiveElementSeries::Unknown,
        life_max: 100,
        walk_speed: 0,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "res_40".into(),
        replace_res: String::new(),
    });

    assert_eq!(
        table.find_by_name("BossAlpha").map(|t| t.template_id),
        Some(5)
    );
    assert_eq!(
        table.find_by_name("bossalpha").map(|t| t.template_id),
        Some(5)
    );
    assert_eq!(
        table.find_by_name("BOSSALPHA").map(|t| t.template_id),
        Some(5)
    );
    assert_eq!(table.res_type_override("BossAlpha"), Some("res_5"));
    assert_eq!(table.res_type_override("bossalpha"), Some("res_5"));
    assert_eq!(table.res_type_override("bOsSaLpHa"), Some("res_5"));
    assert_eq!(table.res_type_override("BlankRes"), None);
    assert_eq!(table.res_type_override("blankres"), None);
    assert_eq!(table.res_type_override(""), None);
    assert_eq!(table.res_type_override("MissingNpc"), None);
}

#[test]
fn apply_paperdoll_world_transform_with_poses_reuses_single_body_pose_for_weapons() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);

    let mut equipment = EntityEquipment::default();
    player_equip_common::arm_equipment_with_dual_sabers(&mut equipment, &registry);
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: true,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
    };
    let mut visual =
        build_player_visual(&vfs, &registry, &request).expect("dual-wield mounted player");
    let mut entity = synthetic_entity(77, mps_to_map(WorldMpsCoord::new(1664, 3200, 0)));
    entity.dir = 16;
    let transform = entity_world_transform(&entity, 60.0);

    let poses = apply_paperdoll_world_transform_with_poses(&mut visual.paperdoll, transform);
    let body = visual.paperdoll.body.as_ref().expect("body part");
    let body_pose = poses.body.as_ref().expect("body pose must be returned");

    assert_eq!(visual.paperdoll.elapsed_ms, 0.0);
    assert_eq!(
        visual
            .paperdoll
            .right_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        body.socket_world_matrix_from_pose(body_pose, "S_HR")
            .unwrap()
    );
    assert_eq!(
        visual
            .paperdoll
            .right_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        body.get_socket_world_matrix("S_HR").unwrap()
    );
    assert_eq!(
        visual
            .paperdoll
            .left_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        body.socket_world_matrix_from_pose(body_pose, "S_HL")
            .unwrap()
    );
    assert_eq!(
        visual
            .paperdoll
            .left_weapon
            .as_ref()
            .unwrap()
            .world_transform,
        body.get_socket_world_matrix("S_HL").unwrap()
    );
}
