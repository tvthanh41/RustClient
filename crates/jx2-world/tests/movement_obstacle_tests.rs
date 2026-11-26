use jx2_nav::{has_direct_los, EntityOccupancyQuery, LocalPathFinder, ObstacleGrid};
use jx2_render::coords::{
    map_to_mps, MapCellCoord, RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
};
use jx2_world::{
    move_multi_step_with_avoidance, KSubWorld, NpcKind, COLLISION_CLEAR, COLLISION_MONSTER,
    COLLISION_NPC, MAX_STEP_SPEED_MPS,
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
