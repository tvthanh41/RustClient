use std::collections::HashMap;

use jx2_nav::{
    dir64_cos_q10, dir64_sin_q10, has_direct_los, EntityOccupancyQuery, FindPathStep,
    LocalPathFinder, ObstacleGrid,
};
use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE,
    REGION_CELL_HEIGHT, REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE,
};

#[derive(Default)]
struct MockOccupancy {
    cells: HashMap<(RegionCoord, i32, i32), (bool, bool)>,
}

impl MockOccupancy {
    fn set(&mut self, region: RegionCoord, cell_x: i32, cell_y: i32, monster: bool, npc: bool) {
        self.cells.insert((region, cell_x, cell_y), (monster, npc));
    }
}

impl EntityOccupancyQuery for MockOccupancy {
    fn cell_collision(&self, region: RegionCoord, cell_x: i32, cell_y: i32, check_npc: bool) -> u8 {
        let Some(&(monster, npc)) = self.cells.get(&(region, cell_x, cell_y)) else {
            return 0;
        };
        if monster {
            5
        } else if check_npc && npc {
            4
        } else {
            0
        }
    }
}

fn step_spatial(cur: &MapCellCoord, dir64: u8, speed: u16) -> MapCellCoord {
    let cell_size_fixed = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE;
    let new_dx = cur.dx_fixed + dir64_cos_q10(dir64) * speed as i32;
    let new_dy = cur.dy_fixed + dir64_sin_q10(dir64) * speed as i32;

    let cell_delta_x = new_dx.div_euclid(cell_size_fixed);
    let rem_dx = new_dx.rem_euclid(cell_size_fixed);
    let new_cell_x = cur.cell_x + cell_delta_x;
    let reg_dx = new_cell_x.div_euclid(REGION_CELL_WIDTH);
    let final_cx = new_cell_x.rem_euclid(REGION_CELL_WIDTH);

    let cell_delta_y = new_dy.div_euclid(cell_size_fixed);
    let rem_dy = new_dy.rem_euclid(cell_size_fixed);
    let new_cell_y = cur.cell_y + cell_delta_y;
    let reg_dy = new_cell_y.div_euclid(REGION_CELL_HEIGHT);
    let final_cy = new_cell_y.rem_euclid(REGION_CELL_HEIGHT);

    MapCellCoord::with_subcell(
        RegionCoord::new(cur.region.rx + reg_dx, cur.region.ry + reg_dy),
        final_cx,
        final_cy,
        rem_dx,
        rem_dy,
    )
}

fn make_open_grid(rx_end: i32) -> ObstacleGrid {
    let mut grid = ObstacleGrid::new();
    for rx in 0..=rx_end {
        grid.insert_raw_region(RegionCoord::new(rx, 0), [[0u8; 32]; 16]);
    }
    grid
}

#[test]
fn arrival_stop_under_16_mps_resets_state() {
    let grid = make_open_grid(0);
    let cur = mps_to_map(WorldMpsCoord::new_2d(160, 160));
    let mut finder = LocalPathFinder {
        find_timer: 42,
        find_state: 1,
        path_side: 1,
        find_times: 1,
    };

    // Distance = 15 MPS (< 16)
    let step = finder.next_step(&grid, &cur, 48, (175, 160), 10, None);
    assert_eq!(step, FindPathStep::ArrivedOrBlocked);
    assert_eq!(finder.find_timer, 0);
    assert_eq!(finder.find_state, 0);
    assert_eq!(finder.find_times, 0);

    // Distance == 16 MPS (>= 16) should move
    let step_at_16 = finder.next_step(&grid, &cur, 48, (176, 160), 10, None);
    assert_eq!(step_at_16, FindPathStep::Move(48));
}

#[test]
fn blocked_goal_abort_under_64_mps_and_find_times_retry_limit() {
    let mut cells = [[0u8; 32]; 16];
    // Block cell (6, 5) -> MPS x in [192..224), y in [160..192)
    cells[6][5] = 0x11;
    // Block cell (8, 5) -> MPS x in [256..288), y in [160..192)
    cells[8][5] = 0x11;
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);

    // 1. Blocked destination at distance < 64 MPS aborts immediately without incrementing find_times
    let cur_close = mps_to_map(WorldMpsCoord::new_2d(176, 176));
    let mut finder = LocalPathFinder::new();
    // Target (208, 176) is 32 MPS away (< 64) and inside blocked cell (6, 5)
    let step = finder.next_step(&grid, &cur_close, 48, (208, 176), 24, None);
    assert_eq!(step, FindPathStep::ArrivedOrBlocked);
    assert_eq!(finder.find_state, 0);
    assert_eq!(finder.find_times, 0);

    // 2. Blocked destination >= 64 MPS enters wall-follow (find_times = 1)
    let cur_far = mps_to_map(WorldMpsCoord::new_2d(176, 176));
    // Target (272, 176) is 96 MPS away (>= 64), direct step of 24 MPS hits cell (6, 5)
    let step_enter = finder.next_step(&grid, &cur_far, 48, (272, 176), 24, None);
    assert!(matches!(step_enter, FindPathStep::Move(_)));
    assert_eq!(finder.find_state, 1);
    assert_eq!(finder.find_times, 1);

    // Simulate returning to direct mode (find_state = 0) while find_times is still 1,
    // then hitting another obstacle: find_times becomes 2 (> 1) -> aborts and resets find_times = 0.
    finder.find_state = 0;
    let step_retry_abort = finder.next_step(&grid, &cur_far, 48, (272, 176), 24, None);
    assert_eq!(step_retry_abort, FindPathStep::ArrivedOrBlocked);
    assert_eq!(finder.find_times, 0);
}

#[test]
fn wall_follow_navigates_around_barrier_reopens_and_detects_unloaded_region() {
    let mut cells = [[0u8; 32]; 16];
    // 1-cell Normal barrier at cell (6, 5)
    cells[6][5] = 0x11;
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);

    let mut cur = mps_to_map(WorldMpsCoord::new_2d(176, 176)); // cell (5, 5) center
    let dest = (272, 176); // cell (8, 5) center
    let speed = 16;
    let mut cur_dir = 48u8;
    let mut finder = LocalPathFinder::new();

    let mut entered_wall_follow = false;
    let mut reopened_direct = false;

    for _ in 0..40 {
        match finder.next_step(&grid, &cur, cur_dir, dest, speed, None) {
            FindPathStep::Move(dir) => {
                if finder.find_state == 1 {
                    entered_wall_follow = true;
                } else if entered_wall_follow && finder.find_state == 0 {
                    reopened_direct = true;
                }
                cur_dir = dir;
                cur = step_spatial(&cur, dir, speed);
            }
            FindPathStep::ArrivedOrBlocked => break,
            FindPathStep::UnloadedRegion => panic!("unexpected UnloadedRegion inside region (0,0)"),
        }
    }

    assert!(
        entered_wall_follow,
        "should enter wall-follow around barrier"
    );
    assert!(
        reopened_direct,
        "should clear find_state once direct path reopens"
    );
    let final_mps = map_to_mps(&cur);
    let dx = (final_mps.x - dest.0) as i64;
    let dy = (final_mps.y - dest.1) as i64;
    assert!(
        dx * dx + dy * dy < 16 * 16,
        "should arrive within 16 MPS of destination"
    );

    // Stepping outside loaded region (0, 0) into unloaded (1, 0) returns UnloadedRegion
    let edge = mps_to_map(WorldMpsCoord::new_2d(15 * CELL_MPS_SIZE + 24, 160));
    let mut edge_finder = LocalPathFinder::new();
    let edge_step = edge_finder.next_step(&grid, &edge, 48, (600, 160), 16, None);
    assert_eq!(edge_step, FindPathStep::UnloadedRegion);
}

#[test]
fn wall_follow_timeout_at_90_ticks() {
    let mut cells = [[0u8; 32]; 16];
    // Full column wall at cell_x = 6
    cells[6].fill(0x11);
    let mut grid = ObstacleGrid::new();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);

    let cur = mps_to_map(WorldMpsCoord::new_2d(176, 512));
    let dest = (272, 512);
    let mut finder = LocalPathFinder::new();

    // Tick 0 enters wall-follow (find_state = 1, find_timer = 0)
    let first = finder.next_step(&grid, &cur, 48, dest, 16, None);
    let mut dir = match first {
        FindPathStep::Move(d) => d,
        other => panic!("expected Move on wall-follow entry, got {other:?}"),
    };
    assert_eq!(finder.find_state, 1);
    assert_eq!(finder.find_timer, 0);

    // Ticks 1..=90 advance find_timer from 0 to 90 while staying in place (probing along wall)
    for tick in 1..=90u32 {
        let step = finder.next_step(&grid, &cur, dir, dest, 16, None);
        match step {
            FindPathStep::Move(d) => {
                dir = d;
                assert_eq!(finder.find_timer, tick);
                assert_eq!(finder.find_state, 1);
            }
            other => panic!("expected Move at wall-follow tick {tick}, got {other:?}"),
        }
    }

    // Next call sees find_timer >= 90 and aborts with find_state = 0
    let timeout_step = finder.next_step(&grid, &cur, dir, dest, 16, None);
    assert_eq!(timeout_step, FindPathStep::ArrivedOrBlocked);
    assert_eq!(finder.find_state, 0);
}

#[test]
fn has_direct_los_respects_clear_jumpfly_normal_monster_and_max_range() {
    let mut grid = make_open_grid(7); // 8 regions wide = 4096 MPS
    let start = mps_to_map(WorldMpsCoord::new_2d(16, 160));

    // 1. Clear path -> true
    assert!(has_direct_los(&grid, &start, (200, 160), None));

    // 2. JumpFly (0x14) cell along path -> still true
    grid.set_dynamic_obstacle(80, 160, jx2_render::map_data::ObstacleKind::JumpFly)
        .unwrap();
    assert!(has_direct_los(&grid, &start, (200, 160), None));

    // 3. Monster (5) occupancy along path -> false
    let mut occ = MockOccupancy::default();
    occ.set(RegionCoord::new(0, 0), 3, 5, true, false); // cell_x = 3 (96..128), cell_y = 5 (160..192)
    assert!(!has_direct_los(&grid, &start, (200, 160), Some(&occ)));

    // 4. Normal (0x11) static obstacle along path -> false
    grid.set_dynamic_obstacle(144, 160, jx2_render::map_data::ObstacleKind::Normal)
        .unwrap();
    assert!(!has_direct_los(&grid, &start, (200, 160), None));

    // Clear obstacle for range test
    grid.clear_dynamic_obstacle(80, 160).unwrap();
    grid.clear_dynamic_obstacle(144, 160).unwrap();

    // 5. Max range: 100 * 31 = 3100 MPS.
    // Distance = 3050 MPS (< 3100) -> true; distance = 3184 MPS (> 3100) -> false.
    assert!(has_direct_los(&grid, &start, (16 + 3050, 160), None));
    assert!(!has_direct_los(&grid, &start, (16 + 3184, 160), None));
}
