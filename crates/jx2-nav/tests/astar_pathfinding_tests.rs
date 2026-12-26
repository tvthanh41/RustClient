use std::time::Instant;

use jx2_nav::{
    AStarConfig, AStarPathfinder, CellCoord, ExtractedMap, MapRegionRect, NavError, ObstacleGrid,
};
use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};

fn build_open_grid(bounds: MapRegionRect) -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(bounds);
    let empty = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    for ry in bounds.top..=bounds.bottom {
        for rx in bounds.left..=bounds.right {
            grid.insert_raw_region(RegionCoord::new(rx, ry), empty);
        }
    }
    grid
}

fn set_blocked_cell(grid: &mut ObstacleGrid, gx: i32, gy: i32) {
    let bounds = grid.bounds().expect("grid must have bounds");
    let rx = bounds.left + gx / REGION_CELL_WIDTH;
    let cx = (gx % REGION_CELL_WIDTH) as usize;
    let ry = bounds.top + gy / REGION_CELL_HEIGHT;
    let cy = (gy % REGION_CELL_HEIGHT) as usize;
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    for (x, col) in cells.iter_mut().enumerate() {
        for (y, cell) in col.iter_mut().enumerate() {
            if let Some(raw) = grid.get_raw_cell(RegionCoord::new(rx, ry), x as i32, y as i32) {
                *cell = raw;
            }
        }
    }
    cells[cx][cy] = 0x11; // Full-cell ObstacleKind::Normal (nKind = 1, nType = 1)
    grid.insert_raw_region(RegionCoord::new(rx, ry), cells);
}

fn assert_valid_contiguous_path(grid: &ObstacleGrid, waypoints: &[CellCoord]) {
    assert!(!waypoints.is_empty(), "waypoints must not be empty");
    for &wp in waypoints {
        assert!(
            grid.is_grid_cell_walkable(wp.gx, wp.gy),
            "waypoint ({}, {}) is not walkable",
            wp.gx,
            wp.gy
        );
    }
    for pair in waypoints.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = (b.gx - a.gx).abs();
        let dy = (b.gy - a.gy).abs();
        assert!(
            dx <= 1 && dy <= 1 && (dx != 0 || dy != 0),
            "non-contiguous step from {:?} to {:?}",
            a,
            b
        );
        if dx == 1 && dy == 1 {
            assert!(
                grid.is_grid_cell_walkable(b.gx, a.gy) && grid.is_grid_cell_walkable(a.gx, b.gy),
                "diagonal corner cut detected from {:?} to {:?}",
                a,
                b
            );
        }
    }
}

#[test]
fn open_orthogonal_and_diagonal_paths_have_exact_octile_costs() {
    let grid = build_open_grid(MapRegionRect::new(10, 20, 11, 20));
    let mut pf = AStarPathfinder::new();

    // Straight orthogonal path: 5 steps -> cost 50
    let start_ortho = CellCoord::new(2, 3);
    let goal_ortho = CellCoord::new(7, 3);
    let res_ortho = pf
        .find_path(&grid, start_ortho, goal_ortho)
        .expect("orthogonal path should succeed");
    assert_eq!(res_ortho.waypoints.first().copied(), Some(start_ortho));
    assert_eq!(res_ortho.waypoints.last().copied(), Some(goal_ortho));
    assert_eq!(res_ortho.cost, 50);
    assert_eq!(res_ortho.waypoints.len(), 6);
    assert_valid_contiguous_path(&grid, &res_ortho.waypoints);

    // Pure diagonal path: 4 diagonal steps -> cost 56
    let start_diag = CellCoord::new(1, 1);
    let goal_diag = CellCoord::new(5, 5);
    let res_diag = pf
        .find_path(&grid, start_diag, goal_diag)
        .expect("diagonal path should succeed");
    assert_eq!(res_diag.waypoints.first().copied(), Some(start_diag));
    assert_eq!(res_diag.waypoints.last().copied(), Some(goal_diag));
    assert_eq!(res_diag.cost, 56);
    assert_eq!(res_diag.waypoints.len(), 5);
    assert_valid_contiguous_path(&grid, &res_diag.waypoints);

    // Mixed path: (0,0) -> (6,3) = 3 diagonal + 3 orthogonal = 3*14 + 3*10 = 72
    let start_mix = CellCoord::new(0, 0);
    let goal_mix = CellCoord::new(6, 3);
    let res_mix = pf
        .find_path(&grid, start_mix, goal_mix)
        .expect("mixed path should succeed");
    assert_eq!(res_mix.cost, 72);
    assert_valid_contiguous_path(&grid, &res_mix.waypoints);
}

#[test]
fn u_shaped_maze_detours_cleanly_around_walls() {
    let mut grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    // Build a U-shaped wall open on the left (x = 2):
    // top bar y=4, x=3..=8; right bar x=8, y=4..=10; bottom bar y=10, x=3..=8
    for x in 3..=8 {
        set_blocked_cell(&mut grid, x, 4);
        set_blocked_cell(&mut grid, x, 10);
    }
    for y in 4..=10 {
        set_blocked_cell(&mut grid, 8, y);
    }

    let mut pf = AStarPathfinder::new();
    let start = CellCoord::new(6, 7);
    let goal = CellCoord::new(10, 7);
    let res = pf
        .find_path(&grid, start, goal)
        .expect("U-shaped maze should find a detour");

    assert_eq!(res.waypoints.first().copied(), Some(start));
    assert_eq!(res.waypoints.last().copied(), Some(goal));
    assert_valid_contiguous_path(&grid, &res.waypoints);
    assert!(
        res.waypoints.iter().any(|wp| wp.gx <= 2),
        "path must route out the left opening of the U-wall"
    );
}

#[test]
fn diagonal_corner_cut_prevention_blocks_diagonal_squeeze() {
    let mut grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    // Touching obstacles at (2, 1) and (1, 2) must prevent (1, 1) -> (2, 2)
    set_blocked_cell(&mut grid, 2, 1);
    set_blocked_cell(&mut grid, 1, 2);

    let mut pf = AStarPathfinder::new();
    let start = CellCoord::new(1, 1);
    let goal = CellCoord::new(2, 2);
    let res = pf
        .find_path(&grid, start, goal)
        .expect("detour around touching corner should exist");

    assert_eq!(res.waypoints.first().copied(), Some(start));
    assert_eq!(res.waypoints.last().copied(), Some(goal));
    assert_valid_contiguous_path(&grid, &res.waypoints);
    assert!(
        res.cost > 14,
        "must not cut diagonally from (1,1) to (2,2) with cost 14, got {}",
        res.cost
    );
}

#[test]
fn blocked_endpoint_clamping_and_bounds_errors() {
    let mut pf = AStarPathfinder::new();

    // Unbounded grid -> UnboundedGrid
    let unbounded = ObstacleGrid::new();
    assert_eq!(
        pf.find_path(&unbounded, CellCoord::new(0, 0), CellCoord::new(1, 1)),
        Err(NavError::UnboundedGrid)
    );

    // Inverted bounds -> InvalidBounds
    let inverted = ObstacleGrid::with_bounds(MapRegionRect::new(5, 5, 2, 5));
    assert_eq!(
        pf.find_path(&inverted, CellCoord::new(0, 0), CellCoord::new(1, 1)),
        Err(NavError::InvalidBounds {
            left: 5,
            top: 5,
            right: 2,
            bottom: 5
        })
    );

    // Overflowing MapRegionRect bounds -> None / InvalidBounds
    let max_right = MapRegionRect::new(0, 0, i32::MAX, 0);
    assert_eq!(max_right.grid_dimensions(), None);
    assert_eq!(
        pf.find_path(
            &ObstacleGrid::with_bounds(max_right),
            CellCoord::new(0, 0),
            CellCoord::new(1, 1)
        ),
        Err(NavError::InvalidBounds {
            left: 0,
            top: 0,
            right: i32::MAX,
            bottom: 0
        })
    );

    let huge_bounds = MapRegionRect::new(0, 0, 100_000, 100_000);
    assert_eq!(
        pf.find_path(
            &ObstacleGrid::with_bounds(huge_bounds),
            CellCoord::new(0, 0),
            CellCoord::new(1, 1)
        ),
        Err(NavError::InvalidBounds {
            left: 0,
            top: 0,
            right: 100_000,
            bottom: 100_000
        })
    );

    // 3x3 clamping for blocked start and blocked goal (deterministic tie-break: smaller ny, then smaller nx)
    let mut grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    set_blocked_cell(&mut grid, 2, 2);
    set_blocked_cell(&mut grid, 10, 10);

    let res = pf
        .find_path(&grid, CellCoord::new(2, 2), CellCoord::new(10, 10))
        .expect("blocked endpoints with open neighbors should clamp");
    assert_eq!(res.clamped_start, CellCoord::new(2, 1));
    assert_eq!(res.clamped_goal, CellCoord::new(10, 9));
    assert_valid_contiguous_path(&grid, &res.waypoints);

    // Out-of-bounds start / goal -> StartBlocked / GoalBlocked
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(-1, 0), CellCoord::new(1, 1)),
        Err(NavError::StartBlocked { gx: -1, gy: 0 })
    );
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(1, 1), CellCoord::new(16, 0)),
        Err(NavError::GoalBlocked { gx: 16, gy: 0 })
    );

    // Fully surrounded 3x3 start -> StartBlocked (with clamp_radius = 1)
    let mut pf_r1 = AStarPathfinder::with_config(AStarConfig {
        clamp_radius: 1,
        ..Default::default()
    });
    for dy in -1..=1 {
        for dx in -1..=1 {
            set_blocked_cell(&mut grid, 5 + dx, 5 + dy);
        }
    }
    assert_eq!(
        pf_r1.find_path(&grid, CellCoord::new(5, 5), CellCoord::new(12, 12)),
        Err(NavError::StartBlocked { gx: 5, gy: 5 })
    );

    // Fully surrounded 3x3 goal -> GoalBlocked (with clamp_radius = 1)
    assert_eq!(
        pf_r1.find_path(&grid, CellCoord::new(12, 12), CellCoord::new(5, 5)),
        Err(NavError::GoalBlocked { gx: 5, gy: 5 })
    );
}

#[test]
fn unreachable_pocket_and_expansion_limit_return_expected_errors() {
    let mut grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    // Wall off a 3x3 room around (4, 4) with a 1-cell open center at (4, 4)
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx != 0 || dy != 0 {
                set_blocked_cell(&mut grid, 4 + dx, 4 + dy);
            }
        }
    }

    let mut pf = AStarPathfinder::new();
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(4, 4), CellCoord::new(12, 12)),
        Err(NavError::Unreachable)
    );

    // Open grid with very low max_expansions -> ExpansionLimitExceeded
    let open = build_open_grid(MapRegionRect::new(0, 0, 1, 0));
    let mut limited_pf = AStarPathfinder::with_config(AStarConfig {
        max_expansions: 3,
        clamp_radius: 1,
    });
    assert_eq!(
        limited_pf.find_path(&open, CellCoord::new(0, 0), CellCoord::new(20, 20)),
        Err(NavError::ExpansionLimitExceeded { limit: 3 })
    );
}

#[test]
fn scratch_buffer_reuse_across_queries_and_grid_sizes() {
    let small_grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    let large_grid = build_open_grid(MapRegionRect::new(0, 0, 3, 1));

    let mut pf = AStarPathfinder::new();
    let expected_small = pf
        .find_path(&small_grid, CellCoord::new(1, 1), CellCoord::new(10, 20))
        .expect("initial small query");

    let res_large = pf
        .find_path(&large_grid, CellCoord::new(1, 1), CellCoord::new(50, 50))
        .expect("large query");
    assert_valid_contiguous_path(&large_grid, &res_large.waypoints);

    // Repeat small query after resizing up and back down
    let repeat_small = pf
        .find_path(&small_grid, CellCoord::new(1, 1), CellCoord::new(10, 20))
        .expect("repeat small query");
    assert_eq!(repeat_small, expected_small);

    // Run several more queries to verify generation stamping
    for i in 0..8 {
        let s = CellCoord::new(i, 2);
        let g = CellCoord::new(15 - i, 28);
        let r1 = pf.find_path(&small_grid, s, g).expect("r1");
        let r2 = pf.find_path(&small_grid, s, g).expect("r2");
        assert_eq!(r1, r2);
    }
}

#[test]
fn synthetic_512x512_grid_completes_within_budget() {
    // 32 x 16 regions * (16 x 32 cells/region) = 512 x 512 cells
    let bounds = MapRegionRect::new(0, 0, 31, 15);
    let mut grid = build_open_grid(bounds);
    assert_eq!(grid.grid_dimensions(), Some((512, 512)));

    // Staggered vertical walls forcing detours around the diagonal within max_expansions budget
    for y in 40..240 {
        set_blocked_cell(&mut grid, 128, y);
    }
    for y in 180..400 {
        set_blocked_cell(&mut grid, 256, y);
    }
    for y in 280..480 {
        set_blocked_cell(&mut grid, 384, y);
    }

    let mut pf = AStarPathfinder::new();
    let start = CellCoord::new(8, 8);
    let goal = CellCoord::new(500, 500);

    let t0 = Instant::now();
    let res = pf
        .find_path(&grid, start, goal)
        .expect("512x512 staggered maze should be solvable");
    let elapsed = t0.elapsed();

    assert!(res.expansions <= pf.config().max_expansions);
    assert_valid_contiguous_path(&grid, &res.waypoints);

    #[cfg(debug_assertions)]
    assert!(
        elapsed.as_millis() < 250,
        "512x512 debug A* took {:?}, expected < 250 ms",
        elapsed
    );
    #[cfg(not(debug_assertions))]
    assert!(
        elapsed.as_millis() < 5,
        "512x512 release A* took {:?}, expected < 5 ms",
        elapsed
    );
}

#[test]
fn default_config_clamp_radius_6_nearest_euclidean_and_blocked_rejection() {
    let default_cfg = AStarConfig::default();
    assert_eq!(default_cfg.clamp_radius, 6);
    assert_eq!(default_cfg.max_expansions, 256_000);

    // 2x2 regions -> 32x64 cells.
    let bounds = MapRegionRect::new(0, 0, 1, 1);
    let mut grid = build_open_grid(bounds);

    let center = CellCoord::new(16, 20);
    // Block the full 13x13 (-6..=6) neighborhood around center.
    for dy in -6..=6 {
        for dx in -6..=6 {
            set_blocked_cell(&mut grid, center.gx + dx, center.gy + dy);
        }
    }

    let mut pf = AStarPathfinder::new();
    // Completely surrounded within radius 6 -> StartBlocked / GoalBlocked even though distance 7 is open.
    assert_eq!(
        pf.find_path(&grid, center, CellCoord::new(2, 2)),
        Err(NavError::StartBlocked {
            gx: center.gx,
            gy: center.gy,
        })
    );
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(2, 2), center),
        Err(NavError::GoalBlocked {
            gx: center.gx,
            gy: center.gy,
        })
    );

    // Unblock two cells inside radius 6:
    // - far corner (10, 14): dx=-6, dy=-6 -> dist_sq = 72 (visited first in scan order)
    // - closer orthogonal (21, 20): dx=+5, dy=0 -> dist_sq = 25 (visited later in scan order)
    let clear_cell = |grid: &mut ObstacleGrid, gx: i32, gy: i32| {
        let rx = bounds.left + gx / REGION_CELL_WIDTH;
        let cx = (gx % REGION_CELL_WIDTH) as usize;
        let ry = bounds.top + gy / REGION_CELL_HEIGHT;
        let cy = (gy % REGION_CELL_HEIGHT) as usize;
        let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
        for (x, col) in cells.iter_mut().enumerate() {
            for (y, cell) in col.iter_mut().enumerate() {
                if let Some(raw) = grid.get_raw_cell(RegionCoord::new(rx, ry), x as i32, y as i32) {
                    *cell = raw;
                }
            }
        }
        cells[cx][cy] = 0x00;
        grid.insert_raw_region(RegionCoord::new(rx, ry), cells);
    };
    clear_cell(&mut grid, 10, 14);
    clear_cell(&mut grid, 21, 20);
    // Also open a corridor from (21, 20) out of the blocked box so A* can reach (2, 2).
    clear_cell(&mut grid, 22, 20);

    let res = pf
        .find_path(&grid, CellCoord::new(2, 2), center)
        .expect("goal within clamp_radius=6 should clamp to nearest Euclidean cell");
    assert_eq!(
        res.clamped_goal,
        CellCoord::new(21, 20),
        "must pick nearest Euclidean cell (dist_sq=25) over earlier scan-order corner (dist_sq=72)"
    );
    assert_valid_contiguous_path(&grid, &res.waypoints);
}

fn make_extracted_map(
    bounds: MapRegionRect,
    cells: &[(i32, i32, i16)],
    region_x: Vec<i16>,
    region_y: Vec<i16>,
    next_hop: Vec<i16>,
) -> ExtractedMap {
    let (width, height) = bounds.grid_dimensions().expect("valid bounds");
    let total = (width as usize) * (height as usize);
    let mut walkable = vec![false; total];
    let mut region_id = vec![0u16; total];
    let mut weight = vec![0u8; total];
    for &(gx, gy, val) in cells {
        assert!(val >= 0, "expected walkable cell val >= 0");
        let idx = (gx as usize) * (height as usize) + (gy as usize);
        walkable[idx] = true;
        region_id[idx] = (val as u16) >> 4;
        weight[idx] = ((val as u8) & 0x0f) + 0x20;
    }
    ExtractedMap {
        budget_scale: 1,
        bounds,
        width,
        height,
        walkable,
        region_id,
        weight,
        region_x,
        region_y,
        next_hop,
    }
}

#[test]
fn extracted_map_unreachable_regions_short_circuit_with_zero_expansions() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let ext = make_extracted_map(
        bounds,
        &[(1, 1, 0x0010), (5, 1, 0x0020)],
        vec![1, 5],
        vec![1, 1],
        vec![0, -1, -1, 1],
    );
    let grid = ObstacleGrid::from_extracted_map(&ext);
    assert_eq!(grid.extracted_map(), Some(&ext));

    let mut pf = AStarPathfinder::with_config(AStarConfig {
        max_expansions: 0,
        clamp_radius: 0,
    });
    assert_eq!(
        pf.find_path(&grid, CellCoord::new(1, 1), CellCoord::new(5, 1)),
        Err(NavError::Unreachable)
    );
}

#[test]
fn extracted_map_clearance_weights_prefer_low_weight_corridor() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let mut cells = vec![(1, 1, 0x0010), (7, 1, 0x0010)];
    for x in 1..=7 {
        cells.push((x, 0, 0x0010)); // upper corridor: weight = 0x20
        cells.push((x, 2, 0x001f)); // lower corridor: weight = 0x2f
    }
    let ext = make_extracted_map(bounds, &cells, vec![1], vec![1], vec![0]);
    let grid = ObstacleGrid::from_extracted_map(&ext);

    let mut pf = AStarPathfinder::new();
    let res = pf
        .find_path(&grid, CellCoord::new(1, 1), CellCoord::new(7, 1))
        .expect("weighted corridor path should succeed");
    assert_eq!(res.waypoints.first().copied(), Some(CellCoord::new(1, 1)));
    assert_eq!(res.waypoints.last().copied(), Some(CellCoord::new(7, 1)));
    assert!(
        res.waypoints.iter().all(|c| c.gy <= 1),
        "must prefer lower-weight upper corridor, got {:?}",
        res.waypoints
    );

    let expected_cost: u32 = res
        .waypoints
        .windows(2)
        .map(|w| {
            let base = if w[0].gx != w[1].gx && w[0].gy != w[1].gy {
                14
            } else {
                10
            };
            ((0x20 + 0x20) * base) / 2
        })
        .sum();
    assert_eq!(res.cost, expected_cost);
    assert_valid_contiguous_path(&grid, &res.waypoints);
}

#[test]
fn extracted_map_hierarchical_centroid_routing_chains_multi_region_path() {
    let bounds = MapRegionRect::new(0, 0, 1, 0);
    let mut cells = Vec::new();
    // Direct open corridor along y = 2, x = 1..=20 (dx = 19, dx^2 = 361 > 200).
    for x in 1..=10 {
        cells.push((x, 2, 0x0010)); // region 1
    }
    for x in 11..=20 {
        cells.push((x, 2, 0x0030)); // region 3
    }
    // Vertical connectors to off-axis region 2.
    for y in 3..=8 {
        cells.push((8, y, 0x0010)); // region 1
        cells.push((12, y, 0x0030)); // region 3
    }
    // Off-axis region 2 (centroid (10, 9)).
    for x in 8..=12 {
        for y in 8..=10 {
            cells.push((x, y, 0x0020)); // region 2
        }
    }
    let ext = make_extracted_map(
        bounds,
        &cells,
        vec![5, 10, 15],
        vec![2, 9, 2],
        vec![0, 1, 1, 0, 1, 2, 0, 1, 2],
    );
    let grid = ObstacleGrid::from_extracted_map(&ext);

    let mut pf = AStarPathfinder::new();
    let res = pf
        .find_path(&grid, CellCoord::new(1, 2), CellCoord::new(20, 2))
        .expect("hierarchical multi-region path should succeed");
    assert_eq!(res.waypoints.first().copied(), Some(CellCoord::new(1, 2)));
    assert_eq!(res.waypoints.last().copied(), Some(CellCoord::new(20, 2)));
    assert!(
        res.waypoints
            .iter()
            .any(|c| ext.cell_region_id(c.gx, c.gy) == 2),
        "expected detour through region 2 via hierarchical centroid routing, got {:?}",
        res.waypoints
    );
    assert_valid_contiguous_path(&grid, &res.waypoints);
}
