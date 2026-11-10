//! 64-Direction Trigonometry & Sub-Cell Movement Engine (`KNpc::MoveOneStep`).
//!
//! Reconstructs the 64-direction circle and Q16.10 sub-cell stepping from Kingsoft's JX2 (2021):
//! - Lookup tables: `g_DirCos` (`VA 0x008F7AB0`), `g_DirSin` (`VA 0x008F79B0`).
//! - Sub-cell stepping & 0x1F speed clamp: `KNpc::MoveOneStep` at `VA 0x004a5a00..0x004a5a5c`.
//! - Heading calculation: `g_GetDirIndex` from 2D delta `(dx, dy)` using integer octants.

use jx2_render::coords::{
    map_to_mps, MapCellCoord, RegionCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT, REGION_CELL_WIDTH,
    SUBCELL_FIXED_SCALE,
};

/// Maximum speed per step in MPS (`0x1F` = 31), from `KNpc::MoveOneStep` (`VA 0x004a5a4f`).
///
/// Prevents an entity from traversing more than a full 32-MPS cell in a single simulation tick.
pub const MAX_STEP_SPEED_MPS: u16 = 31;

/// 64-direction cosine table in Q10 fixed-point (base 1024), dumped from `g_DirCos` at `VA 0x008F7AB0`.
pub const DIR64_COS_Q10: [i32; 64] = [
    0, -100, -199, -297, -391, -482, -568, -649, -724, -791, -851, -903, -946, -979, -1004, -1019,
    -1024, -1019, -1004, -979, -946, -903, -851, -791, -724, -649, -568, -482, -391, -297, -199,
    -100, 0, 100, 199, 297, 391, 482, 568, 649, 724, 791, 851, 903, 946, 979, 1004, 1019, 1024,
    1019, 1004, 979, 946, 903, 851, 791, 724, 649, 568, 482, 391, 297, 199, 100,
];

/// 64-direction sine table in Q10 fixed-point (base 1024), dumped from `g_DirSin` at `VA 0x008F79B0`.
pub const DIR64_SIN_Q10: [i32; 64] = [
    1024, 1019, 1004, 979, 946, 903, 851, 791, 724, 649, 568, 482, 391, 297, 199, 100, 0, -100,
    -199, -297, -391, -482, -568, -649, -724, -791, -851, -903, -946, -979, -1004, -1019, -1024,
    -1019, -1004, -979, -946, -903, -851, -791, -724, -649, -568, -482, -391, -297, -199, -100, 0,
    100, 199, 297, 391, 482, 568, 649, 724, 791, 851, 903, 946, 979, 1004, 1019,
];

/// Returns the Q10 cosine factor for a 64-direction circle index (`0..63`).
#[inline]
pub fn dir64_cos_q10(dir: u8) -> i32 {
    DIR64_COS_Q10[(dir as usize) & 63]
}

/// Returns the Q10 sine factor for a 64-direction circle index (`0..63`).
#[inline]
pub fn dir64_sin_q10(dir: u8) -> i32 {
    DIR64_SIN_Q10[(dir as usize) & 63]
}

/// Computes the 64-direction circle index (`0..63`) from a 2D delta `(dx, dy)`.
///
/// Uses integer octant decomposition matching Kingsoft's `g_GetDirIndex`:
/// Clockwise from Due South (`0 = South`, `16 = West`, `32 = North`, `48 = East`).
/// In Map Pixel Space (MPS), +X is East, -X is West, +Y is South, -Y is North.
pub fn dir64_from_delta(dx: i32, dy: i32) -> u8 {
    if dx == 0 && dy == 0 {
        return 0;
    }

    let ax = dx.abs() as i64;
    let ay = dy.abs() as i64;

    let dir = if dx <= 0 && dy >= 0 {
        if ax <= ay {
            // Octant 0: South towards South-West (0..=8)
            let ratio = (ax * 8 + ay / 2) / ay.max(1);
            ratio as u8
        } else {
            // Octant 1: South-West towards West (8..=16)
            let ratio = (ay * 8 + ax / 2) / ax.max(1);
            16 - ratio as u8
        }
    } else if dx <= 0 && dy <= 0 {
        if ax >= ay {
            // Octant 2: West towards North-West (16..=24)
            let ratio = (ay * 8 + ax / 2) / ax.max(1);
            16 + ratio as u8
        } else {
            // Octant 3: North-West towards North (24..=32)
            let ratio = (ax * 8 + ay / 2) / ay.max(1);
            32 - ratio as u8
        }
    } else if dx >= 0 && dy <= 0 {
        if ax <= ay {
            // Octant 4: North towards North-East (32..=40)
            let ratio = (ax * 8 + ay / 2) / ay.max(1);
            32 + ratio as u8
        } else {
            // Octant 5: North-East towards East (40..=48)
            let ratio = (ay * 8 + ax / 2) / ax.max(1);
            48 - ratio as u8
        }
    } else {
        // dx >= 0 && dy >= 0
        if ax >= ay {
            // Octant 6: East towards South-East (48..=56)
            let ratio = (ay * 8 + ax / 2) / ax.max(1);
            48 + ratio as u8
        } else {
            // Octant 7: South-East towards South (56..=64 -> 0)
            let ratio = (ax * 8 + ay / 2) / ay.max(1);
            ((64 - ratio as u32) % 64) as u8
        }
    };

    dir & 63
}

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
/// Grounded in `KNpc::MoveOneStep` (`VA 0x004a5a00`):
/// - Clamps `speed` to `MAX_STEP_SPEED_MPS = 31` (`0x1F` at `VA 0x004a5a4f`).
/// - If destination is within single step, snaps directly to destination and reports `reached: true`.
/// - Steps sub-cell offsets `(m_OffX, m_OffY)` by `DIR64_COS_Q10[dir] * clamped_speed` and
///   `DIR64_SIN_Q10[dir] * clamped_speed`, wrapping per-axis into cells and regions (`VA 0x004a5bfb..0x004a5ca8`).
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

    // Enforce 0x1F (31 MPS) speed clamp from VA 0x004a5a4f
    let clamped_speed = speed.min(MAX_STEP_SPEED_MPS);

    let dist_sq = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
    let speed_sq = (clamped_speed as i64) * (clamped_speed as i64);

    // If remaining distance is within one step, clamp step speed to remaining distance to prevent overshoot
    // without teleporting or snapping coordinates (MoveOneStep always steps and wraps per axis).
    let (step_speed, will_reach) = if dist_sq <= speed_sq {
        let dist = ((dist_sq as f64).sqrt().round() as u16).max(1);
        (clamped_speed.min(dist), true)
    } else {
        (clamped_speed, false)
    };

    // Step in Q16.10 offset units along stored direction (1024 units = 1 MPS)
    let step_off_x = dir64_cos_q10(dir) * (step_speed as i32);
    let step_off_y = dir64_sin_q10(dir) * (step_speed as i32);

    let cell_size_fixed = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE; // 32 * 1024 = 32768

    // Per-axis cell and region wrapping matching VA 0x004a5bfb..0x004a5ca8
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
    let reached = will_reach || (next_mps.x == target_mps_x && next_mps.y == target_mps_y);

    MoveStepResult {
        next_spatial,
        dir,
        reached,
    }
}
