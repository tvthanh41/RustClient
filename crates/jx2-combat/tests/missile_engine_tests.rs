use jx2_combat::{
    compute_burst_speed_rate, compute_scaled_burst_or_ankylose, scale_missile_wait_time,
    ActiveMissile, MissileDef, MissileEngine, MissileKey, MissileOccupancyQuery, MissilePhase,
    MissilePhaseSfxEvent, MissileSpawnParams, MissileTable, SkillMissileOverrides, SkillTable,
};
use jx2_nav::{dir64_from_delta, EntityOccupancyQuery, MapRegionRect, ObstacleGrid};
use jx2_protocol::{MissileSyncPhase, S2cMissileSync};
use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH,
};
use jx2_render::map_data::ObstacleKind;

fn make_def(id: u16, missile_type: i32, move_kind: i32) -> MissileDef {
    MissileDef {
        id,
        name_raw: b"TestMissile".to_vec(),
        missile_type,
        lifetime: 20,
        height: 60,
        speed: 50,
        z_speed: 0,
        z_acceleration: 0,
        collid_range_w: 1,
        collid_range_h: 1,
        damage_range_w: 1,
        damage_range_h: 1,
        param1: 0,
        param2: 0,
        auto_explode: 1,
        move_kind,
        damage_num_limit: -1,
    }
}

struct MockOcc {
    blocked_cell: (RegionCoord, i32, i32),
}

impl EntityOccupancyQuery for MockOcc {
    fn cell_collision(&self, region: RegionCoord, cell_x: i32, cell_y: i32, check_npc: bool) -> u8 {
        if check_npc && (region, cell_x, cell_y) == self.blocked_cell {
            5
        } else {
            0
        }
    }
}

fn build_tables() -> (MissileTable, SkillTable) {
    let defs_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tNormalBolt\t0\t15\t60\t50\t0\t0\t1\t1\t1\t1\t0\t0\t1\t1\t-1\n",
        "11\tAuraType1\t1\t10\t0\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    );
    let res_tsv = "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    let missiles = MissileTable::parse(defs_tsv.as_bytes(), res_tsv.as_bytes()).expect("missiles");

    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
        "100\t1\t10\t10\t300\t10\t10\t0\t1\t0\n",
        "101\t1\t10\t10\t300\t10\t11\t0\t1\t0\n",
    );
    let skills = SkillTable::parse(skills_tsv.as_bytes());
    (missiles, skills)
}

#[test]
fn straight_move_kind_1_advances_50_mps_per_tick_and_kind_2_reverses() {
    let mut engine = MissileEngine::new();
    let def = make_def(1, 0, 1);
    let key: MissileKey = engine.spawn(
        &def,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    engine.step_tick(1, None, None, |_| None);
    let m: &ActiveMissile = engine.get(key).expect("missile alive");
    assert_eq!(m.phase, MissilePhase::Fly);
    let mps = map_to_mps(&m.spatial);
    assert_eq!((mps.x, mps.y), (0, 50));

    engine.step_tick(1, None, None, |_| None);
    let mps2 = map_to_mps(&engine.get(key).unwrap().spatial);
    assert_eq!((mps2.x, mps2.y), (0, 100));

    let def_kind2 = make_def(2, 0, 2);
    let key2 = engine.spawn(
        &def_kind2,
        MissileSpawnParams {
            dir: 0,
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key2).unwrap().dir, 32);

    let mut def_kind0 = make_def(3, 0, 0);
    def_kind0.speed = 50;
    let key0 = engine.spawn(
        &def_kind0,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(10, 20)),
            ..Default::default()
        },
    );
    engine.step_tick(1, None, None, |_| None);
    let mps0 = map_to_mps(&engine.get(key0).unwrap().spatial);
    assert_eq!((mps0.x, mps0.y), (10, 20));
}

#[test]
fn vertical_arc_integrates_height_and_ground_timeout_transitions() {
    let mut engine = MissileEngine::new();
    let mut def = make_def(1, 0, 0);
    def.height = 60;
    def.z_speed = 5;
    def.z_acceleration = 2;

    let key = engine.spawn(&def, MissileSpawnParams::default());

    engine.step_tick(1, None, None, |_| None);
    assert_eq!(engine.get(key).unwrap().height, 65);
    assert_eq!(engine.get(key).unwrap().z_speed, 3);

    engine.step_tick(1, None, None, |_| None);
    assert_eq!(engine.get(key).unwrap().height, 68);
    assert_eq!(engine.get(key).unwrap().z_speed, 1);

    let mut ground_def = make_def(2, 0, 0);
    ground_def.height = 0;
    ground_def.auto_explode = 0;
    let g_key = engine.spawn(&ground_def, MissileSpawnParams::default());
    engine.step_tick(1, None, None, |_| None);
    assert_eq!(engine.get(g_key).unwrap().phase, MissilePhase::Vanish);
}

#[test]
fn homing_move_kind_3_reaims_at_param1_interval() {
    let mut engine = MissileEngine::new();
    let mut def = make_def(1, 0, 3);
    def.param1 = 2;
    def.speed = 10;

    let key = engine.spawn(
        &def,
        MissileSpawnParams {
            dir: 0,
            target_dw_id: Some(42),
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    // Tick 1 (age = 1): 1 % 2 != 0, keeps dir = 0 (South)
    engine.step_tick(1, None, None, |id| (id == 42).then_some((200, 0)));
    assert_eq!(engine.get(key).unwrap().dir, 0);

    // Tick 2 (age = 2): 2 % 2 == 0, re-aims from (0, 10) toward (200, 0)
    engine.step_tick(2, None, None, |id| (id == 42).then_some((200, 0)));
    let expected_dir = dir64_from_delta(200, -10);
    assert_eq!(engine.get(key).unwrap().dir, expected_dir);
}

#[test]
fn terrain_and_occupancy_block_normal_missiles_with_type_bypasses() {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    cells[0][1] = ObstacleKind::Normal.to_n_type();
    cells[1][1] = ObstacleKind::Jump.to_n_type();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);

    let occ = MockOcc {
        blocked_cell: (RegionCoord::new(0, 0), 0, 2),
    };

    let mut engine = MissileEngine::new();

    // Type 0 blocked by Normal terrain at cell (0, 1) -> unconditionally Vanish even when auto_explode = 1
    let mut def_t0 = make_def(1, 0, 1);
    def_t0.speed = 40;
    def_t0.auto_explode = 1;
    let k_t0 = engine.spawn(
        &def_t0,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    // Type 0 blocked by Jump terrain at cell (1, 1) -> unconditionally Vanish even when auto_explode = 1
    let mut def_jump = make_def(2, 0, 1);
    def_jump.speed = 40;
    def_jump.auto_explode = 1;
    let k_jump = engine.spawn(
        &def_jump,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(32, 0)),
            ..Default::default()
        },
    );

    // Type 2 bypasses Normal/Jump terrain and occupancy
    let mut def_t2 = make_def(3, 2, 1);
    def_t2.speed = 70;
    let k_t2 = engine.spawn(
        &def_t2,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );
    let k_t2_jump = engine.spawn(
        &def_t2,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(32, 0)),
            ..Default::default()
        },
    );

    engine.step_tick(1, Some(&grid), Some(&occ), |_| None);
    assert_eq!(engine.get(k_t0).unwrap().phase, MissilePhase::Vanish);
    assert_eq!(engine.get(k_jump).unwrap().phase, MissilePhase::Vanish);
    assert_eq!(engine.get(k_t2).unwrap().phase, MissilePhase::Fly);
    assert_eq!(engine.get(k_t2_jump).unwrap().phase, MissilePhase::Fly);

    // Type 0 on clear terrain hits occupancy at cell (0, 2) -> unconditionally Collision even when auto_explode = 0
    let mut grid_clear = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    grid_clear.insert_raw_region(
        RegionCoord::new(0, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );

    let mut def_occ = make_def(4, 0, 1);
    def_occ.speed = 70;
    def_occ.auto_explode = 0;
    let k_occ = engine.spawn(
        &def_occ,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    // Unloaded region boundary -> unconditionally Vanish even for type 2 with auto_explode = 1
    let mut def_unloaded = make_def(5, 2, 1);
    def_unloaded.speed = 20;
    def_unloaded.auto_explode = 1;
    let k_unloaded = engine.spawn(
        &def_unloaded,
        MissileSpawnParams {
            dir: 32, // North (-Y), stepping from y=0 into region ry=-1 (unloaded)
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    engine.step_tick(2, Some(&grid_clear), Some(&occ), |_| None);
    assert_eq!(engine.get(k_occ).unwrap().phase, MissilePhase::Collision);
    assert_eq!(engine.get(k_unloaded).unwrap().phase, MissilePhase::Vanish);
}

#[test]
fn move_kind_0_and_zero_speed_and_start_cell_check_barriers_and_occupancy() {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    cells[0][1] = ObstacleKind::Normal.to_n_type();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);

    let occ = MockOcc {
        blocked_cell: (RegionCoord::new(0, 0), 0, 2),
    };

    let mut engine = MissileEngine::new();

    // MoveKind 0 on Normal terrain -> Vanish
    let mut def_mk0_terrain = make_def(1, 0, 0);
    def_mk0_terrain.auto_explode = 1;
    let k_mk0_terrain = engine.spawn(
        &def_mk0_terrain,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 32)),
            ..Default::default()
        },
    );

    // MoveKind 0 on occupied cell -> Collision
    let mut def_mk0_occ = make_def(2, 0, 0);
    def_mk0_occ.auto_explode = 0;
    let k_mk0_occ = engine.spawn(
        &def_mk0_occ,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 64)),
            ..Default::default()
        },
    );

    // MoveKind 1 with speed == 0 on occupied cell -> Collision
    let mut def_zero_speed = make_def(3, 0, 1);
    def_zero_speed.speed = 0;
    def_zero_speed.auto_explode = 0;
    let k_zero_speed = engine.spawn(
        &def_zero_speed,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 64)),
            ..Default::default()
        },
    );

    // MoveKind 1 starting on a blocked cell stops before advancing
    let mut def_start_blocked = make_def(4, 0, 1);
    def_start_blocked.speed = 50;
    let start_pos = mps_to_map(WorldMpsCoord::new_2d(0, 32));
    let k_start_blocked = engine.spawn(
        &def_start_blocked,
        MissileSpawnParams {
            dir: 0,
            spatial: start_pos,
            ..Default::default()
        },
    );

    // MoveKind 1 with speed == 40 (speed % 10 == 0) catches destination cell (0, 1) on same tick
    let mut def_exact_mult = make_def(5, 0, 1);
    def_exact_mult.speed = 40;
    let k_exact_mult = engine.spawn(
        &def_exact_mult,
        MissileSpawnParams {
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );

    engine.step_tick(1, Some(&grid), Some(&occ), |_| None);
    assert_eq!(
        engine.get(k_mk0_terrain).unwrap().phase,
        MissilePhase::Vanish
    );
    assert_eq!(
        engine.get(k_mk0_occ).unwrap().phase,
        MissilePhase::Collision
    );
    assert_eq!(
        engine.get(k_zero_speed).unwrap().phase,
        MissilePhase::Collision
    );
    assert_eq!(
        engine.get(k_start_blocked).unwrap().phase,
        MissilePhase::Vanish
    );
    assert_eq!(engine.get(k_start_blocked).unwrap().spatial, start_pos);
    assert_eq!(
        engine.get(k_exact_mult).unwrap().phase,
        MissilePhase::Vanish
    );
}

#[test]
fn wait_to_fly_lifetime_timeout_and_type_1_bypasses() {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    grid.insert_raw_region(
        RegionCoord::new(0, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );
    let occ = MockOcc {
        blocked_cell: (RegionCoord::new(0, 0), 0, 0),
    };

    let mut engine = MissileEngine::new();

    // Wait -> Fly with wait_ticks > 1 decremented once on spawn (3 -> 2)
    let mut def_wait = make_def(1, 0, 1);
    def_wait.speed = 10;
    def_wait.lifetime = 3;
    def_wait.auto_explode = 1;
    let k_wait = engine.spawn(
        &def_wait,
        MissileSpawnParams {
            dir: 0,
            wait_ticks: 3,
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 32)),
            ..Default::default()
        },
    );
    assert_eq!(engine.get(k_wait).unwrap().wait_ticks, 2);
    assert_eq!(engine.get(k_wait).unwrap().phase, MissilePhase::Wait);
    assert_eq!(engine.get(k_wait).unwrap().lifetime, 5);

    // Tick 1: age=1 < 2 -> stays Wait, does not move
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(engine.get(k_wait).unwrap().phase, MissilePhase::Wait);
    assert_eq!(map_to_mps(&engine.get(k_wait).unwrap().spatial).y, 32);

    // Tick 2: age=2 >= 2 -> enters Fly (no movement yet on transition tick)
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(engine.get(k_wait).unwrap().phase, MissilePhase::Fly);
    assert_eq!(map_to_mps(&engine.get(k_wait).unwrap().spatial).y, 32);

    // Ticks 3 & 4: flies 10 MPS per tick (age 3, 4)
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(map_to_mps(&engine.get(k_wait).unwrap().spatial).y, 42);
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(map_to_mps(&engine.get(k_wait).unwrap().spatial).y, 52);

    // Tick 5: age=5 >= lifetime(5) -> timeout uses auto_explode (true -> Collision)
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(engine.get(k_wait).unwrap().phase, MissilePhase::Collision);

    // Timeout with auto_explode = false -> Vanish
    let mut def_timeout_vanish = make_def(2, 0, 0);
    def_timeout_vanish.lifetime = 1;
    def_timeout_vanish.auto_explode = 0;
    let k_timeout_vanish = engine.spawn(
        &def_timeout_vanish,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 32)),
            ..Default::default()
        },
    );
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(
        engine.get(k_timeout_vanish).unwrap().phase,
        MissilePhase::Vanish
    );

    // Type 1 bypasses height <= 0 ground timeout and occupancy checks
    let mut def_t1 = make_def(3, 1, 0);
    def_t1.height = 0;
    def_t1.lifetime = 1;
    let k_t1 = engine.spawn(
        &def_t1,
        MissileSpawnParams {
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );
    assert_eq!(engine.get(k_t1).unwrap().lifetime, i32::MAX);
    engine.step_tick(1, Some(&grid), Some(&occ), |_| None);
    assert_eq!(engine.get(k_t1).unwrap().phase, MissilePhase::Fly);
}

#[test]
fn s2c_0x2b_idempotency_and_0x75_removal() {
    let (table, skills) = build_tables();
    let mut engine = MissileEngine::new();

    // Non-type-1 requires launcher_exists
    let sync_no_launcher = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 100,
        mps_x: 100,
        mps_y: 200,
        missile_id: 9001,
        launcher_dw_id: 77,
    };
    let default_overrides = SkillMissileOverrides::default();
    assert!(engine
        .apply_s2c_sync(
            &sync_no_launcher,
            &table,
            &skills,
            false,
            0,
            &default_overrides,
            10,
        )
        .is_none());
    assert!(engine.is_empty());

    // With launcher_exists, allocates 1 slot
    let key = engine
        .apply_s2c_sync(
            &sync_no_launcher,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            10,
        )
        .expect("allocated");
    assert_eq!(engine.len(), 1);
    let initial_spatial = engine.get(key).unwrap().spatial;

    // Duplicate 0x2b with same phase and different coords keeps 1 slot and preserves spatial
    let dup_sync = S2cMissileSync {
        mps_x: 999,
        mps_y: 999,
        ..sync_no_launcher
    };
    let key_dup = engine
        .apply_s2c_sync(&dup_sync, &table, &skills, true, 0, &default_overrides, 20)
        .expect("idempotent");
    assert_eq!(key_dup, key);
    assert_eq!(engine.len(), 1);
    assert_eq!(engine.get(key).unwrap().spatial, initial_spatial);
    assert_eq!(engine.get(key).unwrap().phase, MissilePhase::Fly);

    // Different phase transitions without overwriting spatial
    let vanish_sync = S2cMissileSync {
        phase: MissileSyncPhase::Vanish,
        ..dup_sync
    };
    let key_vanish = engine
        .apply_s2c_sync(
            &vanish_sync,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            30,
        )
        .expect("transition");
    assert_eq!(key_vanish, key);
    assert_eq!(engine.get(key).unwrap().phase, MissilePhase::Vanish);
    assert_eq!(engine.get(key).unwrap().spatial, initial_spatial);

    // Type-1 allows missing launcher and updates last_sync_tick
    let sync_type1 = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 101,
        mps_x: 32,
        mps_y: 64,
        missile_id: 9002,
        launcher_dw_id: 88,
    };
    let key_t1 = engine
        .apply_s2c_sync(
            &sync_type1,
            &table,
            &skills,
            false,
            0,
            &default_overrides,
            18,
        )
        .expect("type 1 allowed without launcher");
    assert_eq!(engine.get(key_t1).unwrap().last_sync_tick, 18);
    assert_eq!(engine.get(key_t1).unwrap().lifetime, i32::MAX);

    engine
        .apply_s2c_sync(
            &sync_type1,
            &table,
            &skills,
            false,
            0,
            &default_overrides,
            36,
        )
        .expect("type 1 refresh");
    assert_eq!(engine.get(key_t1).unwrap().last_sync_tick, 36);

    // Invalid skill/level on existing net_id must return None without mutating live slot
    let invalid_skill_sync = S2cMissileSync {
        phase: MissileSyncPhase::Vanish,
        skill_id: 9999,
        ..sync_type1
    };
    assert!(engine
        .apply_s2c_sync(
            &invalid_skill_sync,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            99,
        )
        .is_none());
    assert_eq!(engine.get(key_t1).unwrap().last_sync_tick, 36);
    assert_eq!(engine.get(key_t1).unwrap().phase, MissilePhase::Fly);

    let invalid_level_sync = S2cMissileSync {
        phase: MissileSyncPhase::Collision,
        skill_level: 0,
        ..sync_type1
    };
    assert!(engine
        .apply_s2c_sync(
            &invalid_level_sync,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            99,
        )
        .is_none());
    assert_eq!(engine.get(key_t1).unwrap().last_sync_tick, 36);
    assert_eq!(engine.get(key_t1).unwrap().phase, MissilePhase::Fly);

    // Direct spawn with duplicate nonzero net_id replaces previous slot without orphaning
    let def_dup = make_def(10, 0, 1);
    let replaced_key = engine.spawn(
        &def_dup,
        MissileSpawnParams {
            net_id: Some(9002),
            ..Default::default()
        },
    );
    assert_ne!(replaced_key, key_t1);
    assert!(engine.get(key_t1).is_none());
    assert_eq!(engine.get_by_net_id(9002).unwrap().0, replaced_key);
    assert_eq!(engine.len(), 2);

    // 0x75 removal
    assert!(engine.apply_s2c_remove(9001));
    assert!(!engine.apply_s2c_remove(9001));
    assert!(engine.get(key).is_none());
    assert_eq!(engine.len(), 1);
}

struct SnappingOcc {
    hit_spatial: MapCellCoord,
}

impl MissileOccupancyQuery for SnappingOcc {
    fn find_hit_cell(&self, missile: &ActiveMissile) -> Option<MapCellCoord> {
        (missile.collid_range_w == 9
            && missile.collid_range_h == 9
            && missile.valid_object == 0x1c8)
            .then_some(self.hit_spatial)
    }
}

#[test]
fn collision_snaps_missile_to_hit_cell_and_propagates_dir_and_move_kind() {
    let mut engine = MissileEngine::new();
    let mut def = make_def(67, 0, 1);
    def.collid_range_w = 9;
    def.collid_range_h = 9;
    def.auto_explode = 0;

    let spawn_spatial = mps_to_map(WorldMpsCoord::new_2d(100, 100));
    let hit_spatial = mps_to_map(WorldMpsCoord::new_2d(196, 164));
    let key = engine.spawn(
        &def,
        MissileSpawnParams {
            dir: 48,
            valid_object: 0x1c8,
            spatial: spawn_spatial,
            ..Default::default()
        },
    );

    let spawned = engine.get(key).expect("missile spawned");
    assert_eq!(spawned.collid_range_w, 9);
    assert_eq!(spawned.collid_range_h, 9);
    assert_eq!(spawned.valid_object, 0x1c8);

    let occ = SnappingOcc { hit_spatial };
    engine.step_tick(1, None, Some(&occ), |_| None);

    let collided = engine.get(key).expect("missile in collision");
    assert_eq!(collided.phase, MissilePhase::Collision);
    assert_eq!(collided.spatial, hit_spatial);

    let events = engine.drain_phase_sfx_events();
    assert_eq!(
        events,
        vec![MissilePhaseSfxEvent {
            def_id: 67,
            phase: MissilePhase::Collision,
            world_mps: (196, 164),
            height: 60,
            dir: 48,
            move_kind: 1,
            crit: false,
        }]
    );
}

#[test]
fn init_fly_move_kind_0_snaps_to_moving_target_and_vanishes_if_target_missing() {
    let mut engine = MissileEngine::new();
    let def_kind0 = make_def(67, 0, 0);

    // 1. Wait -> Fly snaps move_kind == 0 to live target MPS and adds +35 height for mounted Type == 0.
    let key_snap = engine.spawn(
        &def_kind0,
        MissileSpawnParams {
            launcher_dw_id: 10,
            target_dw_id: Some(42),
            wait_ticks: 3, // decremented to 2 on spawn
            launcher_mounted: true,
            spatial: mps_to_map(WorldMpsCoord::new_2d(100, 100)),
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key_snap).unwrap().phase, MissilePhase::Wait);
    assert_eq!(engine.get(key_snap).unwrap().height, 60);

    // Tick 1 (age = 1 < 2): stays in Wait without snapping or adding mounted height.
    engine.step_tick(1, None, None, |id| (id == 42).then_some((250, 300)));
    let m_wait = engine.get(key_snap).unwrap();
    assert_eq!(m_wait.phase, MissilePhase::Wait);
    let mps_wait = map_to_mps(&m_wait.spatial);
    assert_eq!((mps_wait.x, mps_wait.y), (100, 100));
    assert_eq!(m_wait.height, 60);

    // Tick 2 (age = 2 == wait_ticks): InitFly snaps to live target (320, 440) and adds +35 height.
    engine.step_tick(2, None, None, |id| (id == 42).then_some((320, 440)));
    let m_fly = engine.get(key_snap).unwrap();
    assert_eq!(m_fly.phase, MissilePhase::Fly);
    let mps_fly = map_to_mps(&m_fly.spatial);
    assert_eq!((mps_fly.x, mps_fly.y), (320, 440));
    assert_eq!(m_fly.height, 95);

    // 2. Missing target at Wait -> Fly aborts silently to Vanish (bForce=1: no VanishSFX or vanish_skill_id).
    let _ = engine.drain_phase_sfx_events();
    let _ = engine.drain_chained_skill_events();
    let key_missing = engine.spawn(
        &def_kind0,
        MissileSpawnParams {
            launcher_dw_id: 10,
            target_dw_id: Some(99),
            wait_ticks: 2, // decremented to 1 on spawn
            vanish_skill_id: 555,
            skill_level: 3,
            spatial: mps_to_map(WorldMpsCoord::new_2d(100, 100)),
            ..Default::default()
        },
    );
    engine.step_tick(3, None, None, |id| (id == 42).then_some((320, 440)));
    assert_eq!(engine.get(key_missing).unwrap().phase, MissilePhase::Vanish);
    assert!(
        engine.drain_phase_sfx_events().is_empty(),
        "forced InitFly abort must not emit VanishSFX"
    );
    assert!(
        engine.drain_chained_skill_events().is_empty(),
        "forced InitFly abort must not emit vanish_skill_id"
    );

    // 3. missle_reference_frame == 3 and follow_launcher (target_dw_id == None) shift by launcher delta.
    let key_ref3 = engine.spawn(
        &def_kind0,
        MissileSpawnParams {
            launcher_dw_id: 7,
            target_dw_id: None,
            wait_ticks: 2,
            missle_reference_frame: 3,
            initial_launcher_mps: (100, 100),
            spatial: mps_to_map(WorldMpsCoord::new_2d(120, 130)),
            ..Default::default()
        },
    );
    let key_follow = engine.spawn(
        &def_kind0,
        MissileSpawnParams {
            launcher_dw_id: 7,
            target_dw_id: None,
            wait_ticks: 2,
            follow_launcher: true,
            initial_launcher_mps: (100, 100),
            spatial: mps_to_map(WorldMpsCoord::new_2d(110, 110)),
            ..Default::default()
        },
    );
    engine.step_tick(4, None, None, |id| (id == 7).then_some((150, 180)));
    let mps_ref3 = map_to_mps(&engine.get(key_ref3).unwrap().spatial);
    let mps_follow = map_to_mps(&engine.get(key_follow).unwrap().spatial);
    assert_eq!((mps_ref3.x, mps_ref3.y), (170, 210));
    assert_eq!((mps_follow.x, mps_follow.y), (160, 190));
}

#[test]
fn init_fly_move_kind_1_recomputes_dir_toward_moving_target() {
    let mut engine = MissileEngine::new();
    let def_kind1 = make_def(68, 0, 1);

    // 1. move_kind == 1 recomputes dir toward moving target at Wait -> Fly without translating spatial.
    let key_k1 = engine.spawn(
        &def_kind1,
        MissileSpawnParams {
            launcher_dw_id: 10,
            target_dw_id: Some(42),
            wait_ticks: 3, // decremented to 2
            dir: 0,
            spatial: mps_to_map(WorldMpsCoord::new_2d(100, 100)),
            ..Default::default()
        },
    );
    engine.step_tick(1, None, None, |id| (id == 42).then_some((300, 100)));
    assert_eq!(engine.get(key_k1).unwrap().phase, MissilePhase::Wait);
    assert_eq!(engine.get(key_k1).unwrap().dir, 0);

    engine.step_tick(2, None, None, |id| (id == 42).then_some((300, 100)));
    let m_fly = engine.get(key_k1).unwrap();
    assert_eq!(m_fly.phase, MissilePhase::Fly);
    assert_eq!(m_fly.dir, dir64_from_delta(200, 0));
    let mps_fly = map_to_mps(&m_fly.spatial);
    assert_eq!((mps_fly.x, mps_fly.y), (100, 100));

    // 2. move_kind == 2 reverses dir in InitFly (on Wait -> Fly when wait_ticks > 0).
    let def_kind2 = make_def(69, 0, 2);
    let key_k2 = engine.spawn(
        &def_kind2,
        MissileSpawnParams {
            wait_ticks: 2, // decremented to 1
            dir: 5,
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key_k2).unwrap().phase, MissilePhase::Wait);
    assert_eq!(engine.get(key_k2).unwrap().dir, 5);
    engine.step_tick(3, None, None, |_| None);
    assert_eq!(engine.get(key_k2).unwrap().phase, MissilePhase::Fly);
    assert_eq!(engine.get(key_k2).unwrap().dir, (5 + 32) & 63);

    // 3. Non-Type-0 mounted missile does NOT receive the +35 mounted height offset.
    let def_type1 = make_def(70, 1, 0);
    let key_t1 = engine.spawn(
        &def_type1,
        MissileSpawnParams {
            wait_ticks: 0,
            launcher_mounted: true,
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key_t1).unwrap().height, 60);
}

#[test]
fn type_4_child_spawner_rejects_zero_skill_level_and_emits_nonzero() {
    let mut engine = MissileEngine::new();
    let mut def_zero_level = make_def(71, 4, 0);
    def_zero_level.param1 = 2;
    def_zero_level.param2 = 301i32 << 16; // skill_id = 301, skill_level = 0
    engine.spawn(
        &def_zero_level,
        MissileSpawnParams {
            launcher_dw_id: 10,
            wait_ticks: 0,
            ..Default::default()
        },
    );

    engine.step_tick(1, None, None, |_| None);
    engine.step_tick(2, None, None, |_| None);
    assert!(
        engine.drain_chained_skill_events().is_empty(),
        "Type == 4 child spawner must reject child_skill_level == 0"
    );

    let mut def_valid = make_def(72, 4, 0);
    def_valid.param1 = 2;
    def_valid.param2 = (301i32 << 16) | 3; // skill_id = 301, skill_level = 3
    engine.spawn(
        &def_valid,
        MissileSpawnParams {
            launcher_dw_id: 10,
            wait_ticks: 0,
            ..Default::default()
        },
    );

    engine.step_tick(3, None, None, |_| None);
    assert!(engine.drain_chained_skill_events().is_empty());
    engine.step_tick(4, None, None, |_| None);
    let events = engine.drain_chained_skill_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].skill_id, 301);
    assert_eq!(events[0].skill_level, 3);
    assert_eq!(events[0].chain_depth, 1);
}

#[test]
fn compute_scaled_burst_or_ankylose_matches_legacy_branches_and_gates() {
    // Martial skill (skill_type != 0): cast_speed = 0 -> identity; cast_speed = 40 -> ceil(18 / 1.4) = 13.
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, false, 100, 100, 0),
        18
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, false, 100, 100, 40),
        13
    );
    // Ankylose branch uses skill_speed_percent without cast_speed.
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, true, 100, 100, 40),
        18
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, true, 150, 100, 40),
        12
    );
    // Negative skill_speed_percent negates without cast_speed (-1 -> 0.01 clamped to 0.05 -> 360; -100 -> 1.0 -> 18).
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, false, -1, 100, 40),
        360
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 0, false, -100, 100, 40),
        18
    );

    // Basic attack (skill_type == 0, -1 normalized to 0, or multiple of 100): scales by attack_speed * (base_time / 18.0).
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 0, 0, false, 100, 150, 0),
        12
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, -1, 0, false, 100, 150, 0),
        12
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 100, 0, false, 100, 150, 0),
        12
    );

    // Style1 == 3 | 7 forces f_rate = 1.0 (unscaled) even with speed bonuses.
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 3, false, 100, 100, 40),
        18
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, 1, 7, false, 100, 100, 40),
        18
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(18, -1, 3, false, 100, 200, 0),
        18
    );

    // 0.05 floor clamps near-zero or negative speed rates to 20x base_time.
    assert_eq!(
        compute_scaled_burst_or_ankylose(10, 1, 0, false, 100, 100, -200),
        200
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(10, 0, 0, false, 100, 0, 0),
        200
    );

    // Non-positive base_time returns 0.
    assert_eq!(
        compute_scaled_burst_or_ankylose(0, 1, 0, false, 100, 100, 40),
        0
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose(-5, 1, 0, false, 100, 100, 40),
        0
    );
}

#[test]
fn compute_burst_speed_rate_and_scale_missile_wait_time_match_legacy_math() {
    assert_eq!(compute_burst_speed_rate(18, 13), 138);
    assert_eq!(compute_burst_speed_rate(18, 18), 100);
    assert_eq!(compute_burst_speed_rate(0, 13), 100);
    assert_eq!(compute_burst_speed_rate(18, 0), 100);
    assert_eq!(compute_burst_speed_rate(-1, 10), 100);

    assert_eq!(scale_missile_wait_time(-1, 138), 0);
    assert_eq!(scale_missile_wait_time(12, 0), 0);
    assert_eq!(scale_missile_wait_time(12, -50), 0);
    assert_eq!(scale_missile_wait_time(12, 100), 12);
    assert_eq!(scale_missile_wait_time(0, 100), 0);
    assert_eq!(scale_missile_wait_time(12, 138), 8);
}

#[test]
fn compute_scaled_burst_or_ankylose_folds_secondary_speed_modifiers() {
    use jx2_combat::{compute_scaled_burst_or_ankylose_with_modifiers, SecondarySpeedModifiers};

    // Burst with attr[0x97] < 0 (-25 => +25), player_skill_speed_bonus (+15), and attr[0x153] (+10).
    // fRate = (100 + 25 + 15 + 0) / 100 + 0.10 = 1.50; ceil(18 / 1.50) = 12.
    let mut mods = SecondarySpeedModifiers {
        skill_id: 110,
        attr_97_burst_slow: -25,
        player_skill_speed_bonus: 15,
        ..Default::default()
    };
    mods.per_skill_speed_slots[0] = (110_u32 << 16) | 10_u32;
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(18, 1, 0, false, 100, 100, 0, &mods),
        12
    );

    // Ankylose with attr[0xa2] (+20), attr[0x97] < 0 (-15 => +15), and player_ankylose_speed_bonus (+15):
    // fRate = (100 + 15 + 15 + 20) / 100 = 1.50; ceil(18 / 1.50) = 12 (attr[0x153] skipped when is_ankylose == true).
    let mods_ankylose = SecondarySpeedModifiers {
        skill_id: 110,
        attr_97_burst_slow: -15,
        attr_a2_ankylose_speed: 20,
        player_ankylose_speed_bonus: 15,
        per_skill_speed_slots: mods.per_skill_speed_slots,
        ..Default::default()
    };
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(
            18,
            1,
            0,
            true,
            100,
            100,
            0,
            &mods_ankylose
        ),
        12
    );

    // Negative skill_speed_percent gates attr[0x93]/attr[0x98] on effective_type == 8,
    // and computes slow_98 = max(0, -attr[0x98]).
    let mods_neg = SecondarySpeedModifiers {
        attr_93_burst_neg: 60,
        attr_98_ankylose_neg: -40,
        ..Default::default()
    };
    // effective_type == 1 (!= 8): ignores attr[0x93] and attr[0x98] -> fRate = 1.00 -> 18.
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(18, 1, 0, false, -100, 100, 0, &mods_neg),
        18
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(18, 1, 0, true, -100, 100, 0, &mods_neg),
        18
    );

    // effective_type == 8:
    // Burst: (-(-100) + slow_98(40) + attr[0x93](60)) / 100 = 2.00 -> ceil(18 / 2.00) = 9.
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(18, 8, 0, false, -100, 100, 0, &mods_neg),
        9
    );
    // Ankylose: (-(-100) + slow_98(40)) / 100 = 1.40 -> ceil(18 / 1.40) = 13.
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(18, 8, 0, true, -100, 100, 0, &mods_neg),
        13
    );

    // Positive attr[0x98] yields slow_98 = 0 even when effective_type == 8 (via override).
    let mods_neg_pos98 = SecondarySpeedModifiers {
        attr_93_burst_neg: 50,
        attr_98_ankylose_neg: 100,
        effective_skill_type_override: Some(8),
        ..Default::default()
    };
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(
            18,
            1,
            0,
            false,
            -100,
            100,
            0,
            &mods_neg_pos98
        ),
        12
    );
    assert_eq!(
        compute_scaled_burst_or_ankylose_with_modifiers(
            18,
            1,
            0,
            true,
            -100,
            100,
            0,
            &mods_neg_pos98
        ),
        18
    );
}

#[test]
fn missle_stop_when_move_relative_pos_damage_range_and_damage_num_limit() {
    use jx2_combat::{
        LocalSkillRoster, SecondarySpeedModifiers, SkillCombatRow, SkillLevelData,
        SkillMissileOverrides,
    };
    use jx2_protocol::S2cSkillModifierRecord;
    use jx2_render::coords::map_to_mps;

    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 2, 2));
    for rx in 0..=2 {
        for ry in 0..=2 {
            grid.insert_raw_region(
                RegionCoord::new(rx, ry),
                [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
            );
        }
    }

    let mut engine = MissileEngine::new();
    let mut def = make_def(99, 0, 0);
    def.lifetime = 20;
    def.damage_range_w = 3;
    def.damage_range_h = 3;
    def.damage_num_limit = 2;

    // 1. MissleStopWhenMove != 0 && MoveType == 0 vanishes when launcher moves.
    let row_stop = SkillCombatRow {
        move_type: 0,
        missle_stop_when_move: true,
        missle_relative_pos_type: 2,
        ..SkillCombatRow::default()
    };
    let ov = SkillMissileOverrides::from_level_data(Some(&SkillLevelData {
        skill_id: 500,
        level: 1,
        missile_attribs: vec![
            ("missle_damage_range_w".into(), 5),
            ("missle_damage_range_h".into(), 3),
        ],
        ..Default::default()
    }));
    let origin = mps_to_map(WorldMpsCoord::new_2d(100, 100));
    let k1 = engine.spawn_with_skill(
        &def,
        MissileSpawnParams {
            skill_id: 500,
            launcher_dw_id: 42,
            initial_launcher_mps: (100, 100),
            spatial: origin,
            ..Default::default()
        },
        &row_stop,
        &ov,
    );
    assert_eq!(engine.damage_footprint_cells(k1).len(), 15); // 5 x 3
    assert_eq!(engine.apply_damage_budget(k1, &[1, 2, 3]), &[1, 2]);
    assert!(!engine.can_apply_damage(k1));
    assert!(!engine.record_damage_hit(k1));

    // Launcher stationary -> stays in Fly.
    engine.step_tick(1, Some(&grid), None, |id| (id == 42).then_some((100, 100)));
    assert_eq!(engine.get(k1).unwrap().phase, MissilePhase::Fly);
    // Launcher moves -> transitions to Vanish on that tick.
    engine.step_tick(2, Some(&grid), None, |id| (id == 42).then_some((132, 100)));
    assert_eq!(engine.get(k1).unwrap().phase, MissilePhase::Vanish);

    // 2. MissleStopWhenMove != 0 && MoveType != 0 (follow_launcher) stays alive AND relative_pos_type == 2 tracks launcher.
    let row_follow = SkillCombatRow {
        move_type: 1,
        missle_stop_when_move: true,
        missle_relative_pos_type: 2,
        ..SkillCombatRow::default()
    };
    let k2 = engine.spawn_with_skill(
        &def,
        MissileSpawnParams {
            skill_id: 501,
            launcher_dw_id: 42,
            initial_launcher_mps: (100, 100),
            spatial: origin,
            follow_launcher: row_follow.follow_launcher(),
            ..Default::default()
        },
        &row_follow,
        &SkillMissileOverrides::default(),
    );
    engine.step_tick(3, Some(&grid), None, |id| (id == 42).then_some((164, 164)));
    let m2 = engine.get(k2).unwrap();
    assert_eq!(m2.phase, MissilePhase::Fly);
    let mps2 = map_to_mps(&m2.spatial);
    assert_eq!((mps2.x, mps2.y), (164, 164));

    // 3. SecondarySpeedModifiers::from_roster consumes LocalSkillRoster field_0 & field_2.
    let mut roster = LocalSkillRoster::default();
    roster.apply_modifier(S2cSkillModifierRecord {
        skill_id: 500,
        field_0: 15,
        timing_adjust: 0,
        field_4: 0,
        field_6: 0,
        field_2: 20,
        completion_byte: 0,
        field_c: 0,
    });
    let from_r = SecondarySpeedModifiers::from_roster(&roster, 500);
    assert_eq!(from_r.player_skill_speed_bonus, 15);
    assert_eq!(from_r.player_ankylose_speed_bonus, 20);
}

#[test]
fn zero_speed_relative_pos_tracks_launcher_and_s2c_sync_applies_damage_range_and_rel_pos() {
    use jx2_combat::{SkillCombatRow, SkillLevelData, SkillMissileOverrides};
    use jx2_render::coords::map_to_mps;

    let mut engine = MissileEngine::new();
    let mut def_zero = make_def(12, 0, 1);
    def_zero.speed = 0;
    def_zero.lifetime = 10;

    // 1. move_kind == 1, speed == 0, missle_relative_pos_type == 2 still calls resolve_relative_origin_mps.
    let row_rel2 = SkillCombatRow {
        missle_relative_pos_type: 2,
        ..SkillCombatRow::default()
    };
    let k_rel2 = engine.spawn_with_skill(
        &def_zero,
        MissileSpawnParams {
            launcher_dw_id: 77,
            spatial: mps_to_map(WorldMpsCoord::new_2d(100, 100)),
            ..Default::default()
        },
        &row_rel2,
        &SkillMissileOverrides::default(),
    );
    // missle_relative_pos_type == 0 with speed == 0 stays at initial position.
    let row_rel0 = SkillCombatRow {
        missle_relative_pos_type: 0,
        ..SkillCombatRow::default()
    };
    let k_rel0 = engine.spawn_with_skill(
        &def_zero,
        MissileSpawnParams {
            launcher_dw_id: 77,
            spatial: mps_to_map(WorldMpsCoord::new_2d(100, 100)),
            ..Default::default()
        },
        &row_rel0,
        &SkillMissileOverrides::default(),
    );

    engine.step_tick(1, None, None, |id| (id == 77).then_some((250, 300)));
    let m_rel2 = map_to_mps(&engine.get(k_rel2).unwrap().spatial);
    assert_eq!((m_rel2.x, m_rel2.y), (250, 300));
    let m_rel0 = map_to_mps(&engine.get(k_rel0).unwrap().spatial);
    assert_eq!((m_rel0.x, m_rel0.y), (100, 100));

    // 2. apply_s2c_sync applies damage_range_w/h overrides & missle_relative_pos_type,
    // while keeping missle_stop_when_move guarded when initial_launcher_mps is unknown.
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "20\tSyncRel\t0\t15\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t1\t1\t-1\n",
    );
    let res_tsv = "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    let missiles = MissileTable::parse(missiles_tsv.as_bytes(), res_tsv.as_bytes()).unwrap();
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\tMissleStopWhenMove\tMissleRelativePosType\n",
        "200\t1\t10\t10\t300\t10\t20\t0\t1\t0\t1\t2\n",
    );
    let skills = SkillTable::parse(skills_tsv.as_bytes());
    let overrides = SkillMissileOverrides::from_level_data(Some(&SkillLevelData {
        skill_id: 200,
        level: 1,
        missile_attribs: vec![
            ("missle_damage_range_w".into(), 5),
            ("missle_damage_range_h".into(), 3),
        ],
        ..Default::default()
    }));
    let sync = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 200,
        mps_x: 250,
        mps_y: 300,
        missile_id: 9001,
        launcher_dw_id: 77,
    };
    let k_sync = engine
        .apply_s2c_sync(&sync, &missiles, &skills, true, 0, &overrides, 10)
        .expect("apply_s2c_sync");
    let m_sync = engine.get(k_sync).unwrap();
    assert_eq!(m_sync.damage_range_w, 5);
    assert_eq!(m_sync.damage_range_h, 3);
    assert_eq!(m_sync.missle_relative_pos_type, 2);
    assert!(!m_sync.missle_stop_when_move);
    assert_eq!(engine.damage_footprint_cells(k_sync).len(), 15);
}
