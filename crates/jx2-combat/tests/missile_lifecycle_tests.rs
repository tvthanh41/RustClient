use jx2_combat::{
    MissileDef, MissileEngine, MissilePhase, MissileSpawnParams, MissileTable, SkillTable,
};
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::{MissileSyncPhase, S2cMissileSync};
use jx2_render::coords::{
    mps_to_map, RegionCoord, WorldMpsCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
};

fn build_tables() -> (MissileTable, SkillTable) {
    let defs_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tNormalBolt\t0\t3\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t1\t0\t-1\n",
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

#[test]
fn type1_missile_stamped_at_18_survives_36_and_expires_at_54() {
    let (table, skills) = build_tables();
    let mut engine = MissileEngine::new();

    let sync = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 101,
        mps_x: 32,
        mps_y: 64,
        missile_id: 5001,
        launcher_dw_id: 77,
    };
    let key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 18)
        .expect("type-1 spawned at tick 18");
    assert_eq!(engine.get(key).unwrap().last_sync_tick, 18);

    // Non-sweep tick 35: alive.
    engine.step_tick(35, None, None, |_| None);
    assert!(engine.get(key).is_some());
    assert!(engine.get_by_net_id(5001).is_some());

    // Sweep tick 36: 36 - 18 == 18 (not > 18) -> survives.
    engine.step_tick(36, None, None, |_| None);
    assert!(engine.get(key).is_some());
    assert!(engine.get_by_net_id(5001).is_some());

    // Non-sweep tick 53: still alive.
    engine.step_tick(53, None, None, |_| None);
    assert!(engine.get(key).is_some());
    assert!(engine.get_by_net_id(5001).is_some());

    // Sweep tick 54: 54 - 18 == 36 > 18 -> retired and removed from by_net_id.
    engine.step_tick(54, None, None, |_| None);
    assert!(engine.get(key).is_none());
    assert!(engine.get_by_net_id(5001).is_none());
    assert!(engine.is_empty());
}

#[test]
fn type1_renewal_at_36_keeps_missile_alive_past_54() {
    let (table, skills) = build_tables();
    let mut engine = MissileEngine::new();

    let sync = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 101,
        mps_x: 32,
        mps_y: 64,
        missile_id: 5002,
        launcher_dw_id: 77,
    };
    let key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 18)
        .expect("type-1 spawned at tick 18");

    // Renew at tick 36.
    let renewed_key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 36)
        .expect("type-1 renewed at tick 36");
    assert_eq!(renewed_key, key);
    assert_eq!(engine.get(key).unwrap().last_sync_tick, 36);

    // Sweep tick 54: 54 - 36 == 18 (not > 18) -> survives.
    engine.step_tick(54, None, None, |_| None);
    assert!(engine.get(key).is_some());
    assert!(engine.get_by_net_id(5002).is_some());

    // Sweep tick 72: 72 - 36 == 36 > 18 -> expires.
    engine.step_tick(72, None, None, |_| None);
    assert!(engine.get(key).is_none());
    assert!(engine.get_by_net_id(5002).is_none());
    assert!(engine.is_empty());
}

#[test]
fn collision_advances_to_vanish_then_retires_and_unloaded_region_retires_consistently() {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 1, 1));
    grid.insert_raw_region(
        RegionCoord::new(0, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );

    let mut engine = MissileEngine::new();

    // 1. Wait -> Fly -> Collision -> Vanish -> Retired, keeping by_net_id consistent.
    let mut def = make_def(10, 0, 0);
    def.lifetime = 1;
    def.auto_explode = 1;
    let key_lifecycle = engine.spawn(
        &def,
        MissileSpawnParams {
            net_id: Some(6001),
            wait_ticks: 2, // decremented to 1 on spawn
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key_lifecycle).unwrap().phase, MissilePhase::Wait);

    // Tick 1: Wait -> Fly (age = 1).
    engine.step_tick(1, Some(&grid), None, |_| None);
    assert_eq!(engine.get(key_lifecycle).unwrap().phase, MissilePhase::Fly);

    // Tick 2: Fly -> Collision on timeout (age = 2 >= lifetime = 2), still observable on tick 2.
    engine.step_tick(2, Some(&grid), None, |_| None);
    assert_eq!(
        engine.get(key_lifecycle).unwrap().phase,
        MissilePhase::Collision
    );
    assert!(engine.get_by_net_id(6001).is_some());

    // Tick 3: Collision -> Vanish, still observable on tick 3.
    engine.step_tick(3, Some(&grid), None, |_| None);
    assert_eq!(
        engine.get(key_lifecycle).unwrap().phase,
        MissilePhase::Vanish
    );
    assert!(engine.get_by_net_id(6001).is_some());

    // Tick 4: Vanish completes -> retired from SlotMap and by_net_id.
    engine.step_tick(4, Some(&grid), None, |_| None);
    assert!(engine.get(key_lifecycle).is_none());
    assert!(engine.get_by_net_id(6001).is_none());
    assert!(engine.is_empty());

    // 2. Crossing into an unloaded region enters Vanish on that tick and retires on the next.
    let mut def_move = make_def(11, 0, 1);
    def_move.speed = 20;
    let key_crossing = engine.spawn(
        &def_move,
        MissileSpawnParams {
            net_id: Some(6002),
            dir: 32, // North (-Y) from y=0 into unloaded region ry=-1
            spatial: mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            ..Default::default()
        },
    );
    engine.step_tick(5, Some(&grid), None, |_| None);
    assert_eq!(
        engine.get(key_crossing).unwrap().phase,
        MissilePhase::Vanish
    );
    assert!(engine.get_by_net_id(6002).is_some());

    engine.step_tick(6, Some(&grid), None, |_| None);
    assert!(engine.get(key_crossing).is_none());
    assert!(engine.get_by_net_id(6002).is_none());

    // 3. Being in an unloaded region retires immediately and clears by_net_id.
    let key_unloaded = engine.spawn(
        &def,
        MissileSpawnParams {
            net_id: Some(6003),
            spatial: mps_to_map(WorldMpsCoord::new_2d(512, 0)), // region (1, 0), not loaded in grid
            ..Default::default()
        },
    );
    engine.step_tick(7, Some(&grid), None, |_| None);
    assert!(engine.get(key_unloaded).is_none());
    assert!(engine.get_by_net_id(6003).is_none());
    assert!(engine.is_empty());
}
