//! Local wall-following obstacle avoidance and line-of-sight ray-marching (`KFindPath`).
//!
//! Mirrors `KFindPath::GetDir` (`z_unpacked.exe` `VA 0x005b05f0..0x005b0c90`) and
//! `has_direct_los` (`VA 0x005b0ea0..0x005b0f9d`).

use jx2_render::coords::{map_to_mps, MapCellCoord};
use jx2_render::map_data::ObstacleKind;

use crate::obstacle::{BarrierResult, EntityOccupancyQuery, ObstacleGrid};
use crate::trig::{dir64_cos_q10, dir64_from_delta, dir64_sin_q10};

const ARRIVAL_DIST_MPS: i32 = 16;
const BLOCKED_GOAL_ABORT_DIST_MPS: i32 = 64;
const WALL_FOLLOW_TIMEOUT_TICKS: u32 = 90;
const LOS_STEP_MPS: i32 = 31;
const LOS_MAX_STEPS: usize = 100;

/// Result of one `KFindPath::GetDir` query (`z_unpacked.exe` `VA 0x005b0670`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindPathStep {
    Move(u8),
    ArrivedOrBlocked,
    UnloadedRegion,
}

/// Per-entity local wall-following obstacle avoidance state (`KNpc+0xd4`, `VA 0x005b05f0..0x005b0c5f`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalPathFinder {
    pub find_timer: u32,
    pub find_state: u8,
    pub path_side: u8,
    pub find_times: u32,
}

impl LocalPathFinder {
    /// Creates a new `LocalPathFinder` with zeroed state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all wall-following state fields to zero.
    pub fn reset(&mut self) {
        self.find_timer = 0;
        self.find_state = 0;
        self.path_side = 0;
        self.find_times = 0;
    }

    #[inline]
    fn check_distance(ax: i32, ay: i32, bx: i32, by: i32, dist: i32) -> bool {
        let dx = (ax - bx) as i64;
        let dy = (ay - by) as i64;
        let d = dist as i64;
        dx * dx + dy * dy >= d * d
    }

    #[inline]
    fn step_q10(dir64: u8, speed: u16) -> (i32, i32) {
        (
            dir64_cos_q10(dir64) * speed as i32,
            dir64_sin_q10(dir64) * speed as i32,
        )
    }

    #[inline]
    fn prefers_left_side(cand_dir: u8, want_dir: u8) -> bool {
        (cand_dir < want_dir && want_dir - cand_dir <= 4)
            || (cand_dir > want_dir && cand_dir - want_dir >= 60)
    }

    /// Computes the next 64-direction step toward `dest_mps` (`VA 0x005b0670`).
    pub fn next_step(
        &mut self,
        grid: &ObstacleGrid,
        cur_spatial: &MapCellCoord,
        cur_dir: u8,
        dest_mps: (i32, i32),
        speed: u16,
        occ: Option<&dyn EntityOccupancyQuery>,
    ) -> FindPathStep {
        let cur_mps = map_to_mps(cur_spatial);
        if !Self::check_distance(
            cur_mps.x,
            cur_mps.y,
            dest_mps.0,
            dest_mps.1,
            ARRIVAL_DIST_MPS,
        ) {
            self.find_timer = 0;
            self.find_state = 0;
            self.find_times = 0;
            return FindPathStep::ArrivedOrBlocked;
        }

        let want_dir = dir64_from_delta(dest_mps.0 - cur_mps.x, dest_mps.1 - cur_mps.y);
        match grid.test_barrier_min_step(cur_spatial, Self::step_q10(want_dir, speed), occ) {
            BarrierResult::Clear => {
                self.find_state = 0;
                return FindPathStep::Move(want_dir);
            }
            BarrierResult::UnloadedRegion => return FindPathStep::UnloadedRegion,
            BarrierResult::Blocked(_) => {}
        }

        if self.find_state == 0 {
            if !grid
                .get_barrier_at_mps(dest_mps.0, dest_mps.1, occ)
                .is_clear()
                && !Self::check_distance(
                    cur_mps.x,
                    cur_mps.y,
                    dest_mps.0,
                    dest_mps.1,
                    BLOCKED_GOAL_ABORT_DIST_MPS,
                )
            {
                self.find_times = 0;
                return FindPathStep::ArrivedOrBlocked;
            }

            self.find_times += 1;
            if self.find_times > 1 {
                self.find_times = 0;
                return FindPathStep::ArrivedOrBlocked;
            }

            let base_d8 = ((want_dir as i32 + 4) >> 3) & 7;
            let d0 = ((base_d8 as u8) << 3) & 63;
            if grid
                .test_barrier_min_step(cur_spatial, Self::step_q10(d0, speed), occ)
                .is_clear()
            {
                self.find_state = 1;
                self.find_timer = 0;
                self.path_side = if Self::prefers_left_side(d0, want_dir) {
                    0
                } else {
                    1
                };
                return FindPathStep::Move(d0);
            }

            for i in 1..4i32 {
                let d_plus = (((base_d8 + i) & 7) as u8) << 3;
                if grid
                    .test_barrier_min_step(cur_spatial, Self::step_q10(d_plus, speed), occ)
                    .is_clear()
                {
                    self.find_state = 1;
                    self.find_timer = 0;
                    self.path_side = 1;
                    return FindPathStep::Move(d_plus);
                }

                let d_minus = ((base_d8 - i).rem_euclid(8) as u8) << 3;
                if grid
                    .test_barrier_min_step(cur_spatial, Self::step_q10(d_minus, speed), occ)
                    .is_clear()
                {
                    self.find_state = 1;
                    self.find_timer = 0;
                    self.path_side = 0;
                    return FindPathStep::Move(d_minus);
                }
            }

            FindPathStep::ArrivedOrBlocked
        } else {
            if self.find_timer >= WALL_FOLLOW_TIMEOUT_TICKS {
                self.find_state = 0;
                return FindPathStep::ArrivedOrBlocked;
            }
            self.find_timer += 1;

            let cur_d = cur_dir & 63;
            if grid
                .test_barrier_min_step(cur_spatial, Self::step_q10(cur_d, speed), occ)
                .is_clear()
            {
                return FindPathStep::Move(cur_d);
            }

            let base_d8 = ((want_dir as i32 + 4) >> 3) & 7;
            let d0 = ((base_d8 as u8) << 3) & 63;
            let left = Self::prefers_left_side(d0, want_dir);

            if self.path_side == 1 {
                let start_i = if left { 1 } else { 0 };
                for i in start_i..4i32 {
                    let d = (((base_d8 + i) & 7) as u8) << 3;
                    if grid
                        .test_barrier_min_step(cur_spatial, Self::step_q10(d, speed), occ)
                        .is_clear()
                    {
                        return FindPathStep::Move(d);
                    }
                }
            } else {
                let start_i = if left { 0 } else { 1 };
                for i in start_i..4i32 {
                    let d = ((base_d8 - i).rem_euclid(8) as u8) << 3;
                    if grid
                        .test_barrier_min_step(cur_spatial, Self::step_q10(d, speed), occ)
                        .is_clear()
                    {
                        return FindPathStep::Move(d);
                    }
                }
            }

            self.find_state = 0;
            self.find_timer = 0;
            FindPathStep::ArrivedOrBlocked
        }
    }
}

/// Ray-marches in 31-MPS increments up to 100 steps to test direct line-of-sight (`VA 0x005b0ea0..0x005b0f9d`).
///
/// Only `BarrierResult::Clear` and `BarrierResult::Blocked(ObstacleKind::JumpFly)` are passable.
pub fn has_direct_los(
    grid: &ObstacleGrid,
    cur_spatial: &MapCellCoord,
    dest_mps: (i32, i32),
    occ: Option<&dyn EntityOccupancyQuery>,
) -> bool {
    let cur_mps = map_to_mps(cur_spatial);
    let dir = dir64_from_delta(dest_mps.0 - cur_mps.x, dest_mps.1 - cur_mps.y);
    let (cos_q10, sin_q10) = (dir64_cos_q10(dir), dir64_sin_q10(dir));

    for step_idx in 1..=LOS_MAX_STEPS {
        let step_dist = (step_idx as i32) * LOS_STEP_MPS;
        match grid.test_barrier_min_step(
            cur_spatial,
            (cos_q10 * step_dist, sin_q10 * step_dist),
            occ,
        ) {
            BarrierResult::Clear | BarrierResult::Blocked(ObstacleKind::JumpFly) => {}
            _ => return false,
        }

        let probe_x = cur_mps.x + ((cos_q10 * step_dist) >> 10);
        let probe_y = cur_mps.y + ((sin_q10 * step_dist) >> 10);
        if !LocalPathFinder::check_distance(probe_x, probe_y, dest_mps.0, dest_mps.1, LOS_STEP_MPS)
        {
            return true;
        }
    }

    false
}
