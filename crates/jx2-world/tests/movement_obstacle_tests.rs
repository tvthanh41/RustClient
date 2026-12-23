use jx2_nav::{has_direct_los, EntityOccupancyQuery, LocalPathFinder, ObstacleGrid};
use jx2_render::coords::{
    map_to_mps, MapCellCoord, RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
};
use jx2_world::{
    move_multi_step_with_avoidance, EntityEquipment, FiveElementSeries, KSubWorld, NpcCommand,
    NpcDoing, NpcKind, NpcTemplateTable, PlayerNormalSyncMirror, WorldEntity, WorldState,
    COLLISION_CLEAR, COLLISION_MONSTER, COLLISION_NPC, MAX_STEP_SPEED_MPS,
};
use slotmap::KeyData;

fn dummy_key(id: u64) -> jx2_world::EntityKey {
    KeyData::from_ffi(id).into()
}

fn empty_region_cells() -> [[u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize] {
    [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize]
}

#[test]
fn subworld_entity_occupancy_query_respects_monster_npc_and_unloaded_regions() {
    let mut subworld = KSubWorld::new(1);
    let loaded = RegionCoord::new(10, 10);
    subworld.recenter_window(loaded);

    {
        let reg = subworld
            .get_region_mut(loaded)
            .expect("center region must be loaded");
        // Monster at (5, 5) creates a 3x3 monster_ref footprint around (5, 5).
        assert!(reg.add_entity(dummy_key(1), NpcKind::Monster, 5, 5));
        // Non-monster NPC at (10, 10) sets only npc_ref.
        assert!(reg.add_entity(dummy_key(2), NpcKind::Dialoger, 10, 10));
    }

    // Monster cell and 3x3 neighbors return COLLISION_MONSTER regardless of check_npc.
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 5, 5, true),
        COLLISION_MONSTER
    );
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 5, 5, false),
        COLLISION_MONSTER
    );
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 4, 4, false),
        COLLISION_MONSTER
    );

    // Non-monster NPC returns COLLISION_NPC only when check_npc == true.
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 10, 10, true),
        COLLISION_NPC
    );
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 10, 10, false),
        COLLISION_CLEAR
    );

    // Empty cell and unloaded region return COLLISION_CLEAR.
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, loaded, 1, 1, true),
        COLLISION_CLEAR
    );
    let unloaded = RegionCoord::new(99, 99);
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, unloaded, 5, 5, true),
        COLLISION_CLEAR
    );
    assert_eq!(
        EntityOccupancyQuery::cell_collision(&subworld, unloaded, 5, 5, false),
        COLLISION_CLEAR
    );
}

#[test]
fn multi_step_advances_90_mps_open_and_does_not_tunnel_32_mps_wall() {
    let reg = RegionCoord::new(0, 0);

    // 1. Open terrain: speed = 90, allow_high_speed = true advances 90 MPS.
    let mut open_grid = ObstacleGrid::new();
    open_grid.insert_raw_region(reg, empty_region_cells());

    let start = MapCellCoord::new(reg, 2, 5); // (64, 160)
    let mut finder = LocalPathFinder::new();
    let open_res = move_multi_step_with_avoidance(
        &open_grid,
        None,
        &mut finder,
        &start,
        48,
        (64 + 200, 160),
        90,
        true,
    );
    assert!(!open_res.stopped);
    assert_eq!(open_res.unloaded_region, None);
    let open_mps = map_to_mps(&open_res.next_spatial);
    assert_eq!((open_mps.x, open_mps.y), (64 + 90, 160));

    // 2. 1-cell (32-MPS) Normal wall (0x11) at cell_x = 4 across all rows:
    // starting at cell_x = 3 (mps_x = 96) with speed = 90 must NOT tunnel to x >= 128.
    let mut wall_cells = empty_region_cells();
    wall_cells[4].fill(0x11);
    let mut wall_grid = ObstacleGrid::new();
    wall_grid.insert_raw_region(reg, wall_cells);

    let wall_start = MapCellCoord::new(reg, 3, 5); // (96, 160)
    let mut wall_finder = LocalPathFinder::new();
    let wall_res = move_multi_step_with_avoidance(
        &wall_grid,
        None,
        &mut wall_finder,
        &wall_start,
        48,
        (256, 160),
        90,
        true,
    );
    let wall_mps = map_to_mps(&wall_res.next_spatial);
    assert!(
        wall_mps.x < 4 * 32,
        "entity tunneled past 32-MPS wall at x=128: landed at {:?}",
        wall_mps
    );
}

#[test]
fn multi_step_clamps_to_31_mps_when_high_speed_disallowed() {
    let reg = RegionCoord::new(0, 0);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, empty_region_cells());

    let start = MapCellCoord::new(reg, 2, 5); // (64, 160)
    let mut finder = LocalPathFinder::new();
    let res =
        move_multi_step_with_avoidance(&grid, None, &mut finder, &start, 48, (256, 160), 90, false);
    assert!(!res.stopped);
    assert_eq!(res.unloaded_region, None);
    let end_mps = map_to_mps(&res.next_spatial);
    assert_eq!(
        (end_mps.x, end_mps.y),
        (64 + MAX_STEP_SPEED_MPS as i32, 160)
    );
}

#[test]
fn monster_footprint_blocks_or_detours_while_dialoger_npc_is_los_passable() {
    let reg = RegionCoord::new(0, 0);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, empty_region_cells());

    // Live KSubWorld with a Monster at (5, 5) -> 3x3 footprint covers x=4..=6, y=4..=6.
    let mut monster_world = KSubWorld::new(1);
    monster_world.recenter_window(reg);
    monster_world
        .get_region_mut(reg)
        .unwrap()
        .add_entity(dummy_key(1), NpcKind::Monster, 5, 5);

    let mut cur = MapCellCoord::new(reg, 3, 5); // (96, 160)
    let dest = (320, 160);
    let mut finder = LocalPathFinder::new();
    let mut detoured_or_stopped = false;

    for _ in 0..4 {
        let res = move_multi_step_with_avoidance(
            &grid,
            Some(&monster_world),
            &mut finder,
            &cur,
            48,
            dest,
            31,
            false,
        );
        cur = res.next_spatial;
        assert!(
            !(cur.cell_x == 5 && cur.cell_y == 5),
            "entity stepped onto occupied monster cell (5, 5)"
        );
        if res.stopped || res.dir != 48 {
            detoured_or_stopped = true;
            break;
        }
    }
    assert!(
        detoured_or_stopped,
        "expected monster 3x3 footprint to block or detour due-East path"
    );

    // Live KSubWorld with a Dialoger (COLLISION_NPC = 4) at (5, 5): has_direct_los passes through.
    let mut npc_world = KSubWorld::new(2);
    npc_world.recenter_window(reg);
    npc_world
        .get_region_mut(reg)
        .unwrap()
        .add_entity(dummy_key(2), NpcKind::Dialoger, 5, 5);

    let los_start = MapCellCoord::new(reg, 3, 5);
    assert!(has_direct_los(
        &grid,
        &los_start,
        (8 * 32, 5 * 32),
        Some(&npc_world)
    ));
}

fn spawn_test_entity(
    dw_id: u32,
    kind: NpcKind,
    spatial: MapCellCoord,
    walk_speed: u16,
    run_speed: u16,
) -> WorldEntity {
    WorldEntity {
        key: KeyData::default().into(),
        dw_id,
        template_id: 1,
        level: 1,
        sex: 0,
        figure: 0,
        kind,
        series: FiveElementSeries::Metal,
        camp: 0,
        route: 0,
        current_camp: 0,
        name: "TestEntity".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: String::new(),
        walk_speed,
        run_speed,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 48,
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
fn step_entity_fsm_routes_around_normal_barrier_to_stand() {
    let reg = RegionCoord::new(0, 0);
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, reg.region_id(), 0);

    let mut cells = empty_region_cells();
    // 1-cell Normal barrier at cell_x = 4, cell_y = 5
    cells[4][5] = 0x11;
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, cells);
    world.set_obstacle_grid(Some(grid));

    let start = MapCellCoord::new(reg, 2, 5); // (64, 160)
    let dest = (6 * 32, 5 * 32); // (192, 160)
    let key = world
        .spawn_entity(spawn_test_entity(101, NpcKind::Player, start, 16, 24))
        .unwrap();
    assert!(world
        .send_command(
            key,
            NpcCommand::Run {
                target_mps_x: dest.0,
                target_mps_y: dest.1,
            }
        )
        .unwrap());

    for _ in 0..40 {
        world.step_entity_fsm(key).unwrap();
        let ent = world.get(key).unwrap();
        assert!(
            !(ent.spatial.cell_x == 4 && ent.spatial.cell_y == 5),
            "entity stepped onto Normal barrier at {:?}",
            ent.spatial
        );
        if ent.doing == NpcDoing::Stand {
            break;
        }
    }

    let ent = world.get(key).unwrap();
    assert_eq!(ent.doing, NpcDoing::Stand);
    let pos = ent.mps_pos();
    let dist_sq = (pos.x - dest.0).pow(2) + (pos.y - dest.1).pow(2);
    assert!(
        dist_sq < 16 * 16,
        "expected entity within 16 MPS of {:?}, got {:?}",
        dest,
        pos
    );
}

#[test]
fn step_entity_fsm_live_monster_blocks_player_walk() {
    let reg = RegionCoord::new(0, 0);
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, reg.region_id(), 0);

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, empty_region_cells());
    world.set_obstacle_grid(Some(grid));

    // Live Monster at (5, 5) creates a 3x3 monster_ref footprint around (5, 5).
    let _monster = world
        .spawn_entity(spawn_test_entity(
            201,
            NpcKind::Monster,
            MapCellCoord::new(reg, 5, 5),
            8,
            12,
        ))
        .unwrap();

    // Non-Monster walker (Player) walking due East through (5, 5).
    let walker = world
        .spawn_entity(spawn_test_entity(
            202,
            NpcKind::Player,
            MapCellCoord::new(reg, 3, 5),
            31,
            31,
        ))
        .unwrap();
    assert!(world
        .send_command(
            walker,
            NpcCommand::Walk {
                target_mps_x: 10 * 32,
                target_mps_y: 5 * 32,
            }
        )
        .unwrap());

    let mut detoured_or_stopped = false;
    for _ in 0..4 {
        world.step_entity_fsm(walker).unwrap();
        let ent = world.get(walker).unwrap();
        assert!(
            !(ent.spatial.cell_x == 5 && ent.spatial.cell_y == 5),
            "walker stepped onto occupied monster cell (5, 5)"
        );
        if ent.doing == NpcDoing::Stand || ent.dir != 48 {
            detoured_or_stopped = true;
            break;
        }
    }
    assert!(
        detoured_or_stopped,
        "expected live KRegion NpcKind::Monster to block or detour walker"
    );
}

#[test]
fn step_entity_fsm_immobilize_root_stops_walk_while_attr_c1_concealment_does_not() {
    let reg = RegionCoord::new(0, 0);
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, reg.region_id(), 0);

    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, empty_region_cells());
    world.set_obstacle_grid(Some(grid));

    let start = MapCellCoord::new(reg, 2, 5);

    // 1. immobilize_root = true -> Stand on next tick with zero coordinate change.
    let mut rooted_seed = spawn_test_entity(301, NpcKind::Player, start, 16, 24);
    rooted_seed.immobilize_root = true;
    let rooted = world.spawn_entity(rooted_seed).unwrap();
    assert!(world
        .send_command(
            rooted,
            NpcCommand::Run {
                target_mps_x: 8 * 32,
                target_mps_y: 5 * 32,
            }
        )
        .unwrap());
    world.step_entity_fsm(rooted).unwrap();
    let rooted_ent = world.get(rooted).unwrap();
    assert_eq!(rooted_ent.doing, NpcDoing::Stand);
    assert_eq!(rooted_ent.spatial, start);
    assert_eq!(rooted_ent.target_mps, None);

    // 2. attr_c1 & 2 concealment alone does NOT block movement.
    let mut concealed_seed = spawn_test_entity(302, NpcKind::Player, start, 16, 24);
    concealed_seed.attr_c1 = 2;
    let concealed = world.spawn_entity(concealed_seed).unwrap();
    assert!(world
        .send_command(
            concealed,
            NpcCommand::Walk {
                target_mps_x: 8 * 32,
                target_mps_y: 5 * 32,
            }
        )
        .unwrap());
    world.step_entity_fsm(concealed).unwrap();
    let concealed_ent = world.get(concealed).unwrap();
    assert_eq!(concealed_ent.doing, NpcDoing::Walk);
    assert!(concealed_ent.mps_pos().x > map_to_mps(&start).x);
}

#[test]
fn step_entity_fsm_high_speed_does_not_tunnel_normal_wall() {
    let reg = RegionCoord::new(0, 0);
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(1, reg.region_id(), 0);

    let mut wall_cells = empty_region_cells();
    wall_cells[4].fill(0x11);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(reg, wall_cells);
    world.set_obstacle_grid(Some(grid));

    let start = MapCellCoord::new(reg, 3, 5); // (96, 160)
    let mut runner_seed = spawn_test_entity(401, NpcKind::Player, start, 90, 90);
    runner_seed.allow_high_speed = true;
    let runner = world.spawn_entity(runner_seed).unwrap();
    assert!(world
        .send_command(
            runner,
            NpcCommand::Run {
                target_mps_x: 8 * 32,
                target_mps_y: 5 * 32,
            }
        )
        .unwrap());

    for tick in 0..3 {
        world.step_entity_fsm(runner).unwrap();
        let ent = world.get(runner).unwrap();
        let pos = ent.mps_pos();
        assert!(
            pos.x < 4 * 32,
            "tick {tick}: high-speed entity tunneled past 32-MPS Normal wall at x=128: landed at {:?}",
            pos
        );
    }

    // Verify allow_high_speed wiring in both directions on open terrain.
    let mut open_world = WorldState::new(NpcTemplateTable::empty());
    open_world.sync_world(1, reg.region_id(), 0);
    let mut open_grid = ObstacleGrid::new();
    open_grid.insert_raw_region(reg, empty_region_cells());
    open_world.set_obstacle_grid(Some(open_grid));

    let open_start = MapCellCoord::new(reg, 2, 5); // (64, 160)
    let mut fast_seed = spawn_test_entity(402, NpcKind::Player, open_start, 90, 90);
    fast_seed.allow_high_speed = true;
    let fast_runner = open_world.spawn_entity(fast_seed).unwrap();
    assert!(open_world
        .send_command(
            fast_runner,
            NpcCommand::Run {
                target_mps_x: 64 + 200,
                target_mps_y: 160,
            }
        )
        .unwrap());
    open_world.step_entity_fsm(fast_runner).unwrap();
    let fast_pos = open_world.get(fast_runner).unwrap().mps_pos();
    assert_eq!(
        (fast_pos.x, fast_pos.y),
        (64 + 90, 160),
        "allow_high_speed=true should advance full 90 MPS on open terrain"
    );

    let mut clamped_seed = spawn_test_entity(403, NpcKind::Player, open_start, 90, 90);
    clamped_seed.allow_high_speed = false;
    let clamped_runner = open_world.spawn_entity(clamped_seed).unwrap();
    assert!(open_world
        .send_command(
            clamped_runner,
            NpcCommand::Run {
                target_mps_x: 64 + 200,
                target_mps_y: 160,
            }
        )
        .unwrap());
    open_world.step_entity_fsm(clamped_runner).unwrap();
    let clamped_pos = open_world.get(clamped_runner).unwrap().mps_pos();
    assert_eq!(
        (clamped_pos.x, clamped_pos.y),
        (64 + MAX_STEP_SPEED_MPS as i32, 160),
        "allow_high_speed=false should clamp to MAX_STEP_SPEED_MPS (31)"
    );
}
