//! 64-Direction Trigonometry & Sub-Cell Movement Engine (`KNpc::MoveOneStep`).
//!
//! Provides the 64-direction circle and Q16.10 sub-cell stepping:
//! - 64-direction lookup tables (`DIR64_COS_Q10`, `DIR64_SIN_Q10`).
//! - Sub-cell stepping and 31 MPS speed clamp.
//! - Heading calculation (`dir64_from_delta`) via nearest-neighbor trigonometric lookup.

use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE,
    REGION_CELL_HEIGHT, REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE,
};

/// Maximum speed per step in MPS (31).
///
/// Prevents an entity from traversing more than a full 32-MPS cell in a single simulation tick.
pub const MAX_STEP_SPEED_MPS: u16 = 31;

pub use jx2_nav::{dir64_cos_q10, dir64_from_delta, dir64_sin_q10, DIR64_COS_Q10, DIR64_SIN_Q10};

/// Result of a single movement step towards a destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveStepResult {
    /// New discrete region/cell and sub-cell coordinate.
    pub next_spatial: MapCellCoord,
    /// Facing direction in 64-direction circle (`0..63`).
    pub dir: u8,
    /// Whether the destination was reached during this step.
    pub reached: bool,
}

/// Advances position by one step towards `(target_mps_x, target_mps_y)` at `speed` (MPS/tick).
///
/// - Clamps `speed` to `MAX_STEP_SPEED_MPS = 31`.
/// - If destination is within a single step (`dist_sq <= speed_sq`), snaps directly to `(target_mps_x, target_mps_y)` and reports `reached: true`.
/// - Otherwise steps sub-cell offsets by `DIR64_COS_Q10[dir] * clamped_speed` and
///   `DIR64_SIN_Q10[dir] * clamped_speed`, wrapping per-axis into cells and regions.
pub fn move_one_step(
    cur_spatial: &MapCellCoord,
    target_mps_x: i32,
    target_mps_y: i32,
    speed: u16,
) -> MoveStepResult {
    let cur_mps = map_to_mps(cur_spatial);
    let dx = target_mps_x - cur_mps.x;
    let dy = target_mps_y - cur_mps.y;

    if dx == 0 && dy == 0 {
        return MoveStepResult {
            next_spatial: *cur_spatial,
            dir: 0,
            reached: true,
        };
    }

    let dir = dir64_from_delta(dx, dy);

    if speed == 0 {
        return MoveStepResult {
            next_spatial: *cur_spatial,
            dir,
            reached: true,
        };
    }

    // Enforce 31 MPS speed clamp
    let clamped_speed = speed.min(MAX_STEP_SPEED_MPS);

    let dist_sq = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
    let speed_sq = (clamped_speed as i64) * (clamped_speed as i64);

    // If destination is within a single step (dist_sq <= speed_sq), snap directly to the target destination.
    // This eliminates residual position error from 64-direction quantized trigonometry on diagonal paths
    // and matches arrival semantics.
    if dist_sq <= speed_sq {
        let next_spatial = mps_to_map(WorldMpsCoord::new_2d(target_mps_x, target_mps_y));
        return MoveStepResult {
            next_spatial,
            dir,
            reached: true,
        };
    }

    // Step in Q16.10 offset units along stored direction (1024 units = 1 MPS)
    let step_off_x = dir64_cos_q10(dir) * (clamped_speed as i32);
    let step_off_y = dir64_sin_q10(dir) * (clamped_speed as i32);

    let cell_size_fixed = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE; // 32 * 1024 = 32768

    // Per-axis cell and region wrapping
    let new_dx = cur_spatial.dx_fixed + step_off_x;
    let new_dy = cur_spatial.dy_fixed + step_off_y;

    let cell_delta_x = new_dx.div_euclid(cell_size_fixed);
    let rem_dx = new_dx.rem_euclid(cell_size_fixed);
    let new_cell_x = cur_spatial.cell_x + cell_delta_x;
    let region_delta_x = new_cell_x.div_euclid(REGION_CELL_WIDTH);
    let final_cell_x = new_cell_x.rem_euclid(REGION_CELL_WIDTH);
    let new_rx = cur_spatial.region.rx + region_delta_x;

    let cell_delta_y = new_dy.div_euclid(cell_size_fixed);
    let rem_dy = new_dy.rem_euclid(cell_size_fixed);
    let new_cell_y = cur_spatial.cell_y + cell_delta_y;
    let region_delta_y = new_cell_y.div_euclid(REGION_CELL_HEIGHT);
    let final_cell_y = new_cell_y.rem_euclid(REGION_CELL_HEIGHT);
    let new_ry = cur_spatial.region.ry + region_delta_y;

    let next_spatial = MapCellCoord::with_subcell(
        RegionCoord::new(new_rx, new_ry),
        final_cell_x,
        final_cell_y,
        rem_dx,
        rem_dy,
    );

    let next_mps = map_to_mps(&next_spatial);
    let reached = next_mps.x == target_mps_x && next_mps.y == target_mps_y;

    MoveStepResult {
        next_spatial,
        dir,
        reached,
    }
}
