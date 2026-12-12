use jx2_combat::{
    MissileDef, MissileEngine, MissilePhase, MissilePhaseSfxEvent, MissileSpawnParams,
    MissileTable, SkillMissileOverrides, SkillTable,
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
    let default_overrides = SkillMissileOverrides::default();
    let key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 0, &default_overrides, 18)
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
    let default_overrides = SkillMissileOverrides::default();
    let key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 0, &default_overrides, 18)
        .expect("type-1 spawned at tick 18");

    // Renew at tick 36.
    let renewed_key = engine
        .apply_s2c_sync(&sync, &table, &skills, false, 0, &default_overrides, 36)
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

#[test]
fn phase_start_tick_updates_on_every_transition_and_terminal_sfx_events_deduplicate() {
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    grid.insert_raw_region(
        RegionCoord::new(0, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );
    let (table, skills) = build_tables();
    let mut engine = MissileEngine::new();

    // 1. Predicted missile with MissileWaitTime = 18 -> wait_ticks = 17, lifetime = 2 + 17 = 19.
    let mut def = make_def(68, 0, 0);
    def.lifetime = 2;
    def.auto_explode = 1;
    let origin = mps_to_map(WorldMpsCoord::new_2d(64, 96));
    let key = engine.spawn(
        &def,
        MissileSpawnParams {
            skill_id: 112,
            wait_ticks: 18,
            spatial: origin,
            spawn_tick: 10,
            ..Default::default()
        },
    );
    assert_eq!(engine.get(key).unwrap().wait_ticks, 17);
    assert_eq!(engine.get(key).unwrap().phase, MissilePhase::Wait);
    assert_eq!(engine.get(key).unwrap().phase_start_tick, 10);
    assert!(engine.drain_phase_sfx_events().is_empty());

    // Wait -> Fly at tick 27 (age = 17).
    for t in 11..=27 {
        engine.step_tick(t, Some(&grid), None, |_| None);
    }
    let m_fly = engine.get(key).unwrap();
    assert_eq!(m_fly.phase, MissilePhase::Fly);
    assert_eq!(m_fly.phase_start_tick, 27);
    assert!(engine.drain_phase_sfx_events().is_empty());

    // Fly -> Collision at tick 29 (age = 19 == lifetime).
    engine.step_tick(28, Some(&grid), None, |_| None);
    engine.step_tick(29, Some(&grid), None, |_| None);
    let m_col = engine.get(key).unwrap();
    assert_eq!(m_col.phase, MissilePhase::Collision);
    assert_eq!(m_col.phase_start_tick, 29);
    assert_eq!(
        engine.drain_phase_sfx_events(),
        vec![MissilePhaseSfxEvent {
            def_id: 68,
            phase: MissilePhase::Collision,
            world_mps: (64, 96),
            height: 60,
            dir: 0,
            move_kind: 0,
            crit: false,
        }]
    );

    // Collision -> Vanish at tick 30 emits Vanish once.
    engine.step_tick(30, Some(&grid), None, |_| None);
    let m_vanish = engine.get(key).unwrap();
    assert_eq!(m_vanish.phase, MissilePhase::Vanish);
    assert_eq!(m_vanish.phase_start_tick, 30);
    assert_eq!(
        engine.drain_phase_sfx_events(),
        vec![MissilePhaseSfxEvent {
            def_id: 68,
            phase: MissilePhase::Vanish,
            world_mps: (64, 96),
            height: 60,
            dir: 0,
            move_kind: 0,
            crit: false,
        }]
    );

    // 2. Repeated S2C 0x2b Collision resets phase_start_tick without duplicating Collision SFX.
    let sync_col_1 = S2cMissileSync {
        phase: MissileSyncPhase::Collision,
        skill_level: 1,
        skill_id: 100,
        mps_x: 32,
        mps_y: 64,
        missile_id: 7001,
        launcher_dw_id: 1,
    };
    let default_overrides = SkillMissileOverrides::default();
    let net_key = engine
        .apply_s2c_sync(
            &sync_col_1,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            40,
        )
        .expect("collision sync spawns");
    assert_eq!(engine.get(net_key).unwrap().phase_start_tick, 40);
    assert_eq!(engine.drain_phase_sfx_events().len(), 1);

    // Repeated Collision at tick 43 refreshes phase_start_tick to 43 but emits 0 events.
    assert_eq!(
        engine.apply_s2c_sync(
            &sync_col_1,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            43
        ),
        Some(net_key)
    );
    assert_eq!(engine.get(net_key).unwrap().phase_start_tick, 43);
    assert!(engine.drain_phase_sfx_events().is_empty());

    // Subsequent Vanish via S2C 0x2b emits Vanish once and updates phase_start_tick to 45.
    let sync_vanish = S2cMissileSync {
        phase: MissileSyncPhase::Vanish,
        ..sync_col_1
    };
    assert_eq!(
        engine.apply_s2c_sync(
            &sync_vanish,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            45,
        ),
        Some(net_key)
    );
    assert_eq!(engine.get(net_key).unwrap().phase_start_tick, 45);
    assert_eq!(engine.drain_phase_sfx_events().len(), 1);

    assert_eq!(
        engine.apply_s2c_sync(
            &sync_vanish,
            &table,
            &skills,
            true,
            0,
            &default_overrides,
            46,
        ),
        Some(net_key)
    );
    assert!(engine.drain_phase_sfx_events().is_empty());
}
