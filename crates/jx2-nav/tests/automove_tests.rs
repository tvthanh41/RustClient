use jx2_nav::{
    cell_to_mps_center, AStarPathfinder, AutoMoveAction, AutoMoveController, AutoMoveState,
    CellCoord, MapRegionRect, NavError, ObstacleGrid, AUTOMOVE_ARRIVAL_DIST_MPS,
    AUTOMOVE_CHUNK_SIZE, DEFAULT_STUCK_CANCEL_TICKS,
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
fn full_pipeline_u_maze_advances_and_arrives() {
    let bounds = MapRegionRect::new(0, 0, 1, 0);
    let mut grid = build_open_grid(bounds);
    // U-shaped barrier forcing a multi-waypoint detour from (2, 10) to (12, 10).
    for y in 4..=16 {
        set_blocked_cell(&mut grid, 7, y);
    }
    for x in 3..=7 {
        set_blocked_cell(&mut grid, x, 4);
        set_blocked_cell(&mut grid, x, 16);
    }

    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(2, 10));
    let dest_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(12, 10));

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();

    let chunk_len = ctrl
        .start_to_mps(&grid, &mut pathfinder, start_mps, dest_mps)
        .expect("U-maze path should succeed")
        .len();
    assert!(ctrl.is_active());
    assert_eq!(ctrl.state(), AutoMoveState::Moving);
    assert!(
        chunk_len >= 2,
        "U-maze must produce multiple waypoints, got {chunk_len}"
    );

    let wp0 = ctrl.current_target_mps().expect("wp0 must exist");
    assert_eq!(
        ctrl.advance_if_arrived(start_mps, 0),
        AutoMoveAction::MoveTo(wp0.0, wp0.1)
    );

    // Mid-segment tick (farther than 16 MPS from wp0) emits Continue.
    let far_pos = (wp0.0 + AUTOMOVE_ARRIVAL_DIST_MPS + 1, wp0.1);
    assert_eq!(
        ctrl.advance_if_arrived(far_pos, 0),
        AutoMoveAction::Continue
    );

    // Arriving within < 16 MPS of wp0 advances to wp1.
    let near_wp0 = (wp0.0 + AUTOMOVE_ARRIVAL_DIST_MPS - 1, wp0.1);
    let action_next = ctrl.advance_if_arrived(near_wp0, 0);
    let wp1 = ctrl.current_target_mps().expect("wp1 must exist");
    assert_ne!(wp1, wp0);
    assert_eq!(action_next, AutoMoveAction::MoveTo(wp1.0, wp1.1));

    // Walk through all remaining waypoints until Arrived.
    let mut steps = 0;
    loop {
        let target = ctrl
            .current_target_mps()
            .expect("target must exist while moving");
        let action = ctrl.advance_if_arrived(target, 0);
        steps += 1;
        assert!(steps < 64, "loop did not converge");
        if action == AutoMoveAction::Arrived {
            break;
        }
        assert!(matches!(action, AutoMoveAction::MoveTo(_, _)));
    }

    assert_eq!(ctrl.state(), AutoMoveState::Arrived);
    assert!(!ctrl.is_active());
    assert_eq!(ctrl.current_target_mps(), None);
    assert!(ctrl.active_chunk().is_empty());
    assert!(ctrl.remaining_waypoints().is_empty());
    assert_eq!(ctrl.advance_if_arrived(dest_mps, 0), AutoMoveAction::Idle);
}

#[test]
fn already_at_goal_transitions_straight_to_arrived() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let grid = build_open_grid(bounds);
    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(5, 5));
    let dest_mps = (start_mps.0 + 4, start_mps.1 - 3);

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, dest_mps)
        .expect("same-cell path should succeed");

    // Distance is sqrt(4^2 + 3^2) = 5 < 16 MPS, so no MoveTo should be emitted.
    assert_eq!(
        ctrl.advance_if_arrived(dest_mps, 0),
        AutoMoveAction::Arrived
    );
    assert_eq!(ctrl.state(), AutoMoveState::Arrived);
    assert_eq!(ctrl.advance_if_arrived(dest_mps, 0), AutoMoveAction::Idle);
}

#[test]
fn cancel_clears_waypoints_and_subsequent_ticks_return_idle() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let grid = build_open_grid(bounds);
    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(1, 1));
    let dest_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(10, 10));

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, dest_mps)
        .expect("open path should succeed");
    assert!(ctrl.is_active());

    ctrl.cancel();
    assert_eq!(ctrl.state(), AutoMoveState::Cancelled);
    assert!(!ctrl.is_active());
    assert_eq!(ctrl.current_target_mps(), None);
    assert!(ctrl.active_chunk().is_empty());
    assert!(ctrl.remaining_waypoints().is_empty());
    assert_eq!(ctrl.advance_if_arrived(start_mps, 0), AutoMoveAction::Idle);
}

#[test]
fn stuck_ticks_at_threshold_cancels_movement() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let grid = build_open_grid(bounds);
    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(1, 1));
    let dest_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(12, 12));

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, dest_mps)
        .expect("open path should succeed");

    // Just below threshold should still dispatch MoveTo.
    let wp = ctrl.current_target_mps().unwrap();
    assert_eq!(
        ctrl.advance_if_arrived(start_mps, DEFAULT_STUCK_CANCEL_TICKS - 1),
        AutoMoveAction::MoveTo(wp.0, wp.1)
    );

    // Reaching DEFAULT_STUCK_CANCEL_TICKS cancels.
    assert_eq!(
        ctrl.advance_if_arrived(start_mps, DEFAULT_STUCK_CANCEL_TICKS),
        AutoMoveAction::Cancelled
    );
    assert_eq!(ctrl.state(), AutoMoveState::Cancelled);
    assert!(!ctrl.is_active());
    assert_eq!(ctrl.advance_if_arrived(start_mps, 0), AutoMoveAction::Idle);
}

#[test]
fn chunking_exposes_32_waypoints_and_shifts_to_next_batch() {
    // Grid width = 6 * 16 = 96 cells, height = 2 * 32 = 64 cells.
    let bounds = MapRegionRect::new(0, 0, 5, 1);
    let mut grid = build_open_grid(bounds);

    // Build a serpentine corridor of 24 vertical walls at even x = 2, 4, ..., 48.
    // Walls at x = 2, 6, 10, ... leave y = 63 open; walls at x = 4, 8, 12, ... leave y = 0 open.
    for wall_idx in 0..24 {
        let x = 2 + wall_idx * 2;
        if wall_idx % 2 == 0 {
            for y in 0..63 {
                set_blocked_cell(&mut grid, x, y);
            }
        } else {
            for y in 1..64 {
                set_blocked_cell(&mut grid, x, y);
            }
        }
    }

    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(1, 1));
    let dest_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(50, 1));

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();
    let initial_chunk_len = ctrl
        .start_to_mps(&grid, &mut pathfinder, start_mps, dest_mps)
        .expect("serpentine path should succeed")
        .len();
    let total_waypoints = ctrl.remaining_waypoints().len();

    assert_eq!(initial_chunk_len, AUTOMOVE_CHUNK_SIZE);
    assert!(
        total_waypoints > AUTOMOVE_CHUNK_SIZE,
        "expected > {AUTOMOVE_CHUNK_SIZE} smoothed waypoints, got {total_waypoints}"
    );

    let first_chunk = ctrl.active_chunk().to_vec();
    assert_eq!(first_chunk.len(), AUTOMOVE_CHUNK_SIZE);

    // Advance through the first 32 waypoints.
    for idx in 0..AUTOMOVE_CHUNK_SIZE {
        let target = ctrl.current_target_mps().expect("target must exist");
        let action = ctrl.advance_if_arrived(target, 0);
        if idx + 1 < total_waypoints {
            assert!(
                matches!(action, AutoMoveAction::MoveTo(_, _)),
                "expected MoveTo after waypoint {idx}, got {action:?}"
            );
        }
    }

    // After waypoint 31 (index 32), active_chunk() must shift to the second batch.
    let second_chunk = ctrl.active_chunk();
    assert!(!second_chunk.is_empty());
    assert_eq!(
        second_chunk.len(),
        AUTOMOVE_CHUNK_SIZE.min(total_waypoints - AUTOMOVE_CHUNK_SIZE)
    );
    assert_ne!(second_chunk[0], first_chunk[0]);

    // Finish remaining waypoints.
    let mut guard = 0;
    loop {
        let target = ctrl.current_target_mps().expect("target must exist");
        let action = ctrl.advance_if_arrived(target, 0);
        guard += 1;
        assert!(guard <= total_waypoints + 1);
        if action == AutoMoveAction::Arrived {
            break;
        }
    }
    assert_eq!(ctrl.state(), AutoMoveState::Arrived);
}

#[test]
fn failed_start_to_mps_preserves_existing_active_path() {
    let bounds = MapRegionRect::new(0, 0, 0, 0);
    let mut grid = build_open_grid(bounds);
    // Seal off (13..=14, 13..=14) completely so (14, 14) is unreachable.
    for x in 12..=15 {
        set_blocked_cell(&mut grid, x, 12);
        set_blocked_cell(&mut grid, x, 15);
    }
    for y in 12..=15 {
        set_blocked_cell(&mut grid, 12, y);
        set_blocked_cell(&mut grid, 15, y);
    }

    let start_mps = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(1, 1));
    let good_dest = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(8, 8));
    let unreachable_dest = cell_to_mps_center(bounds.left, bounds.top, CellCoord::new(14, 14));

    let mut pathfinder = AStarPathfinder::new();
    let mut ctrl = AutoMoveController::new();
    ctrl.start_to_mps(&grid, &mut pathfinder, start_mps, good_dest)
        .expect("initial path should succeed");
    let expected_target = ctrl.current_target_mps();
    let expected_remaining = ctrl.remaining_waypoints().to_vec();

    let err_unreachable = ctrl
        .start_to_mps(&grid, &mut pathfinder, start_mps, unreachable_dest)
        .expect_err("unreachable goal must fail");
    assert_eq!(err_unreachable, NavError::Unreachable);
    assert_eq!(ctrl.state(), AutoMoveState::Moving);
    assert_eq!(ctrl.current_target_mps(), expected_target);
    assert_eq!(ctrl.remaining_waypoints(), expected_remaining.as_slice());

    let unbounded = ObstacleGrid::new();
    let err_unbounded = ctrl
        .start_to_mps(&unbounded, &mut pathfinder, start_mps, good_dest)
        .expect_err("unbounded grid must fail");
    assert_eq!(err_unbounded, NavError::UnboundedGrid);
    assert_eq!(ctrl.state(), AutoMoveState::Moving);
    assert_eq!(ctrl.current_target_mps(), expected_target);
    assert_eq!(ctrl.remaining_waypoints(), expected_remaining.as_slice());
}
