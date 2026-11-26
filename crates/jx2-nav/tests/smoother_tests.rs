use jx2_nav::{
    cell_to_mps_center, dda_line_of_sight, mps_to_grid_cell, smooth_path_los, AStarPathfinder,
    CellCoord, MapRegionRect, ObstacleGrid, LOS_LOOKAHEAD_STEPS,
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
    let rx = bounds.left + gx.div_euclid(REGION_CELL_WIDTH);
    let cx = gx.rem_euclid(REGION_CELL_WIDTH) as usize;
    let ry = bounds.top + gy.div_euclid(REGION_CELL_HEIGHT);
    let cy = gy.rem_euclid(REGION_CELL_HEIGHT) as usize;
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    for (x, col) in cells.iter_mut().enumerate() {
        for (y, cell) in col.iter_mut().enumerate() {
            if let Some(raw) = grid.get_raw_cell(RegionCoord::new(rx, ry), x as i32, y as i32) {
                *cell = raw;
            }
        }
    }
    cells[cx][cy] = 0x11; // Full-cell ObstacleKind::Normal
    grid.insert_raw_region(RegionCoord::new(rx, ry), cells);
}

#[test]
fn cell_mps_round_trip_quanzhou_origin_and_negative_bounds() {
    // Quanzhou bounds: rect_left = 76, rect_top = 85
    let cases = [
        (76, 85, CellCoord::new(0, 0)),
        (76, 85, CellCoord::new(15, 31)),
        (76, 85, CellCoord::new(42, 77)),
        (0, 0, CellCoord::new(0, 0)),
        (0, 0, CellCoord::new(19, 33)),
        (-5, -3, CellCoord::new(0, 0)),
        (-5, -3, CellCoord::new(23, 41)),
    ];

    for (rect_left, rect_top, cell) in cases {
        let (mps_x, mps_y) = cell_to_mps_center(rect_left, rect_top, cell);
        let expected_x = ((rect_left << 4) + cell.gx) * 32 + 16;
        let expected_y = ((rect_top << 5) + cell.gy) * 32 + 16;
        assert_eq!((mps_x, mps_y), (expected_x, expected_y));
        assert_eq!(mps_to_grid_cell(rect_left, rect_top, mps_x, mps_y), cell);

        // Any sub-cell MPS offset within [0..31] maps back to the same cell.
        assert_eq!(
            mps_to_grid_cell(rect_left, rect_top, mps_x - 16, mps_y - 16),
            cell
        );
        assert_eq!(
            mps_to_grid_cell(rect_left, rect_top, mps_x + 15, mps_y + 15),
            cell
        );
    }
}

#[test]
fn dda_los_open_rays_and_symmetry() {
    let grid = build_open_grid(MapRegionRect::new(0, 0, 2, 1));

    let pairs = [
        (CellCoord::new(5, 5), CellCoord::new(5, 5)), // same cell
        (CellCoord::new(2, 5), CellCoord::new(25, 5)), // horizontal
        (CellCoord::new(5, 2), CellCoord::new(5, 30)), // vertical
        (CellCoord::new(1, 1), CellCoord::new(20, 20)), // diagonal
        (CellCoord::new(3, 4), CellCoord::new(27, 11)), // shallow slope (+x, +y)
        (CellCoord::new(30, 4), CellCoord::new(5, 19)), // shallow slope (-x, +y)
        (CellCoord::new(4, 30), CellCoord::new(22, 3)), // steep slope (+x, -y)
    ];

    for (a, b) in pairs {
        assert!(
            dda_line_of_sight(&grid, a, b),
            "expected LOS {:?} -> {:?}",
            a,
            b
        );
        assert_eq!(
            dda_line_of_sight(&grid, a, b),
            dda_line_of_sight(&grid, b, a),
            "LOS symmetry failed for {:?} <-> {:?}",
            a,
            b
        );
    }
}

#[test]
fn dda_los_blocks_diagonal_squeeze_endpoints_and_unloaded() {
    // 1. Diagonal corner squeeze-through: (1,0) and (0,1) blocked
    let mut grid = build_open_grid(MapRegionRect::new(0, 0, 1, 1));
    set_blocked_cell(&mut grid, 1, 0);
    set_blocked_cell(&mut grid, 0, 1);

    assert!(!dda_line_of_sight(
        &grid,
        CellCoord::new(0, 0),
        CellCoord::new(1, 1)
    ));
    assert!(!dda_line_of_sight(
        &grid,
        CellCoord::new(1, 1),
        CellCoord::new(0, 0)
    ));
    assert!(!dda_line_of_sight(
        &grid,
        CellCoord::new(0, 0),
        CellCoord::new(2, 2)
    ));

    // Single orthogonal corner neighbor blocked also prevents squeeze-through
    let mut one_corner_grid = build_open_grid(MapRegionRect::new(0, 0, 1, 1));
    set_blocked_cell(&mut one_corner_grid, 5, 4);
    assert!(!dda_line_of_sight(
        &one_corner_grid,
        CellCoord::new(4, 4),
        CellCoord::new(5, 5)
    ));

    // 2. Blocked endpoints
    let mut endpoint_grid = build_open_grid(MapRegionRect::new(0, 0, 0, 0));
    set_blocked_cell(&mut endpoint_grid, 2, 2);
    assert!(!dda_line_of_sight(
        &endpoint_grid,
        CellCoord::new(2, 2),
        CellCoord::new(4, 4)
    ));
    assert!(!dda_line_of_sight(
        &endpoint_grid,
        CellCoord::new(4, 4),
        CellCoord::new(2, 2)
    ));

    // 3. Unbounded / unloaded grids
    let unbounded = ObstacleGrid::new();
    assert!(!dda_line_of_sight(
        &unbounded,
        CellCoord::new(0, 0),
        CellCoord::new(1, 1)
    ));

    let bounded_unloaded = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    assert!(!dda_line_of_sight(
        &bounded_unloaded,
        CellCoord::new(0, 0),
        CellCoord::new(1, 1)
    ));
}

#[test]
fn smooth_path_los_compresses_staircase_handles_short_and_preserves_u_maze_bends() {
    assert_eq!(LOS_LOOKAHEAD_STEPS, [32, 16, 8, 4, 2]);

    let grid = build_open_grid(MapRegionRect::new(0, 0, 3, 2));

    // Short paths (len <= 2) returned unchanged
    assert_eq!(smooth_path_los(&grid, &[]), Vec::<CellCoord>::new());
    let single = vec![CellCoord::new(3, 3)];
    assert_eq!(smooth_path_los(&grid, &single), single);
    let pair = vec![CellCoord::new(3, 3), CellCoord::new(4, 4)];
    assert_eq!(smooth_path_los(&grid, &pair), pair);

    // 50-cell open staircase: 50 waypoints -> [start, wp[32], end] (len <= 3)
    let mut staircase = Vec::with_capacity(50);
    let mut x = 1;
    let mut y = 1;
    staircase.push(CellCoord::new(x, y));
    for i in 0..49 {
        if i % 2 == 0 {
            x += 1;
        } else {
            y += 1;
        }
        staircase.push(CellCoord::new(x, y));
    }
    assert_eq!(staircase.len(), 50);

    let smoothed = smooth_path_los(&grid, &staircase);
    assert!(
        smoothed.len() <= 3,
        "expected <= 3 waypoints for 50-cell open staircase, got {}",
        smoothed.len()
    );
    assert_eq!(smoothed.first().copied(), Some(staircase[0]));
    assert_eq!(smoothed.get(1).copied(), Some(staircase[32]));
    assert_eq!(smoothed.last().copied(), Some(staircase[49]));

    // U-shaped maze: every consecutive smoothed segment must pass DDA LOS (or be 1-cell step)
    let mut maze = build_open_grid(MapRegionRect::new(0, 0, 1, 0));
    for gy in 4..=18 {
        set_blocked_cell(&mut maze, 12, gy);
    }
    for gx in 6..=12 {
        set_blocked_cell(&mut maze, gx, 4);
        set_blocked_cell(&mut maze, gx, 18);
    }

    let mut pf = AStarPathfinder::new();
    let start = CellCoord::new(8, 11);
    let goal = CellCoord::new(16, 11);
    let res = pf
        .find_path(&maze, start, goal)
        .expect("U-maze path should exist");
    let smoothed_maze = smooth_path_los(&maze, &res.waypoints);

    assert_eq!(smoothed_maze.first().copied(), Some(start));
    assert_eq!(smoothed_maze.last().copied(), Some(goal));
    assert!(
        smoothed_maze.len() < res.waypoints.len(),
        "expected smoother to prune U-maze waypoints ({} vs {})",
        smoothed_maze.len(),
        res.waypoints.len()
    );

    for seg in smoothed_maze.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let is_one_step = (b.gx - a.gx).abs() <= 1 && (b.gy - a.gy).abs() <= 1;
        assert!(
            is_one_step || dda_line_of_sight(&maze, a, b),
            "smoothed segment {:?} -> {:?} lacks DDA LOS",
            a,
            b
        );
    }
}
