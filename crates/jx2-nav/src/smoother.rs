//! Map-local grid-cell/MPS coordinate helpers, DDA line-of-sight, and `[32, 16, 8, 4, 2]` path smoother.

use jx2_render::coords::CELL_MPS_SIZE;

use crate::astar::CellCoord;
use crate::obstacle::ObstacleGrid;

/// Kingsoft DDA string-pulling lookahead schedule (`z_unpacked.exe` `VA 0x00888770`).
pub const LOS_LOOKAHEAD_STEPS: [usize; 5] = [32, 16, 8, 4, 2];

/// Converts a map-local grid cell to its world MPS center (`z_unpacked.exe` `VA 0x00506260`).
///
/// Formula: `mps_x = ((rect_left << 4) + cell.gx) * 32 + 16`, `mps_y = ((rect_top << 5) + cell.gy) * 32 + 16`.
#[inline]
pub const fn cell_to_mps_center(rect_left: i32, rect_top: i32, cell: CellCoord) -> (i32, i32) {
    let mps_x = ((rect_left << 4) + cell.gx) * CELL_MPS_SIZE + (CELL_MPS_SIZE / 2);
    let mps_y = ((rect_top << 5) + cell.gy) * CELL_MPS_SIZE + (CELL_MPS_SIZE / 2);
    (mps_x, mps_y)
}

/// Converts world MPS coordinates to a map-local grid cell relative to `(rect_left, rect_top)` (`VA 0x00506260` inverse).
#[inline]
pub const fn mps_to_grid_cell(rect_left: i32, rect_top: i32, mps_x: i32, mps_y: i32) -> CellCoord {
    CellCoord {
        gx: (mps_x >> 5) - (rect_left << 4),
        gy: (mps_y >> 5) - (rect_top << 5),
    }
}

/// Exact integer Amanatides-Woo DDA grid raycast verifying all traversed cells are walkable without diagonal squeeze-through (`VA 0x005f86d0`).
pub fn dda_line_of_sight(grid: &ObstacleGrid, a: CellCoord, b: CellCoord) -> bool {
    if !grid.is_grid_cell_walkable(a.gx, a.gy) || !grid.is_grid_cell_walkable(b.gx, b.gy) {
        return false;
    }
    if a == b {
        return true;
    }

    let dx = (b.gx - a.gx).abs() as i64;
    let dy = (b.gy - a.gy).abs() as i64;
    let sx = (b.gx - a.gx).signum();
    let sy = (b.gy - a.gy).signum();
    let (mut x, mut y) = (a.gx, a.gy);

    if dx == 0 {
        while y != b.gy {
            y += sy;
            if !grid.is_grid_cell_walkable(x, y) {
                return false;
            }
        }
        return true;
    }

    if dy == 0 {
        while x != b.gx {
            x += sx;
            if !grid.is_grid_cell_walkable(x, y) {
                return false;
            }
        }
        return true;
    }

    let mut t_max_x = dy;
    let mut t_max_y = dx;
    let t_delta_x = 2 * dy;
    let t_delta_y = 2 * dx;

    while (x, y) != (b.gx, b.gy) {
        if t_max_x < t_max_y {
            x += sx;
            t_max_x += t_delta_x;
            if !grid.is_grid_cell_walkable(x, y) {
                return false;
            }
        } else if t_max_y < t_max_x {
            y += sy;
            t_max_y += t_delta_y;
            if !grid.is_grid_cell_walkable(x, y) {
                return false;
            }
        } else {
            // Exact corner crossing: both orthogonal neighbors must be walkable to prevent diagonal squeeze-through.
            if !grid.is_grid_cell_walkable(x + sx, y) || !grid.is_grid_cell_walkable(x, y + sy) {
                return false;
            }
            x += sx;
            y += sy;
            t_max_x += t_delta_x;
            t_max_y += t_delta_y;
            if !grid.is_grid_cell_walkable(x, y) {
                return false;
            }
        }
    }

    true
}

/// Prunes jagged A* waypoints using Kingsoft's `[32, 16, 8, 4, 2]` DDA lookahead schedule (`VA 0x005f6150..0x005f63e0`, `VA 0x00888770`).
pub fn smooth_path_los(grid: &ObstacleGrid, waypoints: &[CellCoord]) -> Vec<CellCoord> {
    if waypoints.len() <= 2 {
        return waypoints.to_vec();
    }

    let mut out = Vec::with_capacity(waypoints.len());
    out.push(waypoints[0]);

    let mut cur = 0usize;
    let last = waypoints.len() - 1;

    while cur < last {
        if last - cur <= LOS_LOOKAHEAD_STEPS[0]
            && dda_line_of_sight(grid, waypoints[cur], waypoints[last])
        {
            out.push(waypoints[last]);
            break;
        }

        let mut jumped = false;
        for &step in &LOS_LOOKAHEAD_STEPS {
            let target = cur + step;
            if target <= last && dda_line_of_sight(grid, waypoints[cur], waypoints[target]) {
                out.push(waypoints[target]);
                cur = target;
                jumped = true;
                break;
            }
        }

        if !jumped {
            cur += 1;
            out.push(waypoints[cur]);
        }
    }

    out
}
