//! Same-map auto-move controller (`KPlayerAutoMove`, `VA 0x00505ba0..0x00506ed0`).

use std::collections::VecDeque;

use crate::astar::{AStarPathfinder, CellCoord};
use crate::error::NavError;
use crate::obstacle::ObstacleGrid;
use crate::smoother::{cell_to_mps_center, mps_to_grid_cell, smooth_path_los};
use crate::world_path::{CrossMapAdvance, CrossMapPlan, WorldPathHop};

/// Maximum waypoints exposed per output chunk (`z_unpacked.exe` `VA 0x005f607f`: `0x20`).
pub const AUTOMOVE_CHUNK_SIZE: usize = 32;

/// Euclidean arrival radius in MPS to advance to the next waypoint (`KPlayerAutoMove` / `VA 0x005b0670`).
pub const AUTOMOVE_ARRIVAL_DIST_MPS: i32 = 16;

/// Default consecutive stuck ticks before auto-move cancels (2 seconds at 18 TPS).
pub const DEFAULT_STUCK_CANCEL_TICKS: u32 = 36;

/// Lifecycle state of same-map auto-movement (`KPlayerAutoMove`, `VA 0x00505ba0..0x00506ed0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoMoveState {
    #[default]
    Idle,
    Moving,
    Arrived,
    Cancelled,
}

/// Tick output returned by [`AutoMoveController::advance_if_arrived`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoMoveAction {
    /// Controller is not moving (`Idle`, `Arrived`, or `Cancelled`).
    Idle,
    /// Continue walking toward the already-dispatched current waypoint.
    Continue,
    /// Dispatch a move command to the next waypoint MPS center `(mps_x, mps_y)`.
    MoveTo(i32, i32),
    /// Reached the final destination waypoint.
    Arrived,
    /// Cancelled because `stuck_ticks >= stuck_cancel_ticks`.
    Cancelled,
}

/// Same-map A* waypoint queue controller with optional cross-map hop plan tracking
/// (`KPlayerAutoMove`, `VA 0x00505ba0..0x00506ed0`).
#[derive(Debug, Clone)]
pub struct AutoMoveController {
    state: AutoMoveState,
    cells: Vec<CellCoord>,
    mps_waypoints: Vec<(i32, i32)>,
    current_index: usize,
    dispatched_current: bool,
    stuck_cancel_ticks: u32,
    cross_map_plan: Option<CrossMapPlan>,
}

impl Default for AutoMoveController {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoMoveController {
    /// Creates an [`AutoMoveController`] with [`DEFAULT_STUCK_CANCEL_TICKS`].
    pub fn new() -> Self {
        Self::with_stuck_cancel_ticks(DEFAULT_STUCK_CANCEL_TICKS)
    }

    /// Creates an [`AutoMoveController`] with a custom stuck cancellation threshold (clamped to at least 1).
    pub fn with_stuck_cancel_ticks(stuck_cancel_ticks: u32) -> Self {
        Self {
            state: AutoMoveState::Idle,
            cells: Vec::new(),
            mps_waypoints: Vec::new(),
            current_index: 0,
            dispatched_current: false,
            stuck_cancel_ticks: stuck_cancel_ticks.max(1),
            cross_map_plan: None,
        }
    }

    /// Returns the current lifecycle state.
    #[inline]
    pub const fn state(&self) -> AutoMoveState {
        self.state
    }

    /// Returns `true` when the controller is actively moving along a path.
    #[inline]
    pub const fn is_active(&self) -> bool {
        matches!(self.state, AutoMoveState::Moving)
    }

    /// Returns the active target waypoint in world MPS coordinates, if moving.
    pub fn current_target_mps(&self) -> Option<(i32, i32)> {
        if self.is_active() {
            self.mps_waypoints.get(self.current_index).copied()
        } else {
            None
        }
    }

    /// Returns the current `AUTOMOVE_CHUNK_SIZE`-aligned slice of cell waypoints.
    pub fn active_chunk(&self) -> &[CellCoord] {
        if self.is_active() && self.current_index < self.cells.len() {
            let chunk_start = (self.current_index / AUTOMOVE_CHUNK_SIZE) * AUTOMOVE_CHUNK_SIZE;
            let chunk_end = (chunk_start + AUTOMOVE_CHUNK_SIZE).min(self.cells.len());
            &self.cells[chunk_start..chunk_end]
        } else {
            &[]
        }
    }

    /// Returns all remaining cell waypoints starting from the current target.
    pub fn remaining_waypoints(&self) -> &[CellCoord] {
        if self.is_active() && self.current_index < self.cells.len() {
            &self.cells[self.current_index..]
        } else {
            &[]
        }
    }

    /// Plans a smoothed same-map path from `start_mps` to `dest_mps` and activates movement.
    ///
    /// On failure, `self` is left unmodified.
    pub fn start_to_mps(
        &mut self,
        grid: &ObstacleGrid,
        pathfinder: &mut AStarPathfinder,
        start_mps: (i32, i32),
        dest_mps: (i32, i32),
    ) -> Result<&[CellCoord], NavError> {
        let bounds = grid.bounds().ok_or(NavError::UnboundedGrid)?;
        let start_cell = mps_to_grid_cell(bounds.left, bounds.top, start_mps.0, start_mps.1);
        let dest_cell = mps_to_grid_cell(bounds.left, bounds.top, dest_mps.0, dest_mps.1);

        let raw = pathfinder.find_path(grid, start_cell, dest_cell)?;
        let smoothed = smooth_path_los(grid, &raw.waypoints);
        let target_cells = if smoothed.len() > 1 {
            smoothed[1..].to_vec()
        } else {
            smoothed
        };

        let target_mps = target_cells
            .iter()
            .map(|&cell| cell_to_mps_center(bounds.left, bounds.top, cell))
            .collect();

        self.cells = target_cells;
        self.mps_waypoints = target_mps;
        self.current_index = 0;
        self.dispatched_current = false;
        self.state = AutoMoveState::Moving;

        Ok(self.active_chunk())
    }

    /// Attaches a multi-map route plan to track alongside same-map leg movement.
    pub fn set_cross_map_plan(&mut self, plan: CrossMapPlan) {
        self.cross_map_plan = Some(plan);
    }

    /// Starts tracking a cross-map plan from a hop sequence and optional final destination MPS.
    pub fn start_cross_map_plan(
        &mut self,
        hops: impl Into<VecDeque<WorldPathHop>>,
        final_dest_mps: Option<(i32, i32)>,
    ) {
        self.cross_map_plan = Some(CrossMapPlan::new(hops, final_dest_mps));
    }

    /// Returns the active [`CrossMapPlan`], if any.
    #[inline]
    pub fn cross_map_plan(&self) -> Option<&CrossMapPlan> {
        self.cross_map_plan.as_ref()
    }

    /// Returns a mutable reference to the active [`CrossMapPlan`], if any.
    #[inline]
    pub fn cross_map_plan_mut(&mut self) -> Option<&mut CrossMapPlan> {
        self.cross_map_plan.as_mut()
    }

    /// Returns the active hop whose `from_map_id` matches `current_map_id`.
    pub fn active_cross_map_hop(&self, current_map_id: u16) -> Option<&WorldPathHop> {
        self.cross_map_plan
            .as_ref()
            .and_then(|plan| plan.active_hop(current_map_id))
    }

    /// Advances the active [`CrossMapPlan`] when the player transitions into `new_map_id`.
    ///
    /// Returns `None` when no cross-map plan is active. Clears the previous map's same-map leg
    /// state and resets to [`AutoMoveState::Idle`] on `NextHop` or `ArrivedFinalMap`, clears the
    /// plan on arrival at the final map, and cancels movement on an unexpected map transition.
    pub fn advance_cross_map_on_map_change(&mut self, new_map_id: u16) -> Option<CrossMapAdvance> {
        let outcome = self
            .cross_map_plan
            .as_mut()?
            .advance_on_map_change(new_map_id);
        match outcome {
            CrossMapAdvance::NextHop => {
                self.clear_same_map_leg();
                self.state = AutoMoveState::Idle;
                Some(CrossMapAdvance::NextHop)
            }
            CrossMapAdvance::ArrivedFinalMap { dest_mps } => {
                self.clear_same_map_leg();
                self.state = AutoMoveState::Idle;
                self.cross_map_plan = None;
                Some(CrossMapAdvance::ArrivedFinalMap { dest_mps })
            }
            CrossMapAdvance::UnexpectedMap => {
                self.cancel();
                Some(CrossMapAdvance::UnexpectedMap)
            }
        }
    }

    /// Clears the active [`CrossMapPlan`] without altering same-map waypoint state.
    pub fn clear_cross_map_plan(&mut self) {
        self.cross_map_plan = None;
    }

    /// Stops the active same-map A* leg without clearing any active [`CrossMapPlan`].
    pub fn stop_same_map_leg(&mut self) {
        self.clear_same_map_leg();
        self.state = AutoMoveState::Idle;
    }

    /// Advances waypoint progress for `current_mps` and returns the next tick action.
    pub fn advance_if_arrived(
        &mut self,
        current_mps: (i32, i32),
        stuck_ticks: u32,
    ) -> AutoMoveAction {
        if !self.is_active() {
            return AutoMoveAction::Idle;
        }
        if stuck_ticks >= self.stuck_cancel_ticks {
            self.cancel();
            return AutoMoveAction::Cancelled;
        }

        while self.current_index < self.mps_waypoints.len()
            && within_arrival(current_mps, self.mps_waypoints[self.current_index])
        {
            self.current_index += 1;
            self.dispatched_current = false;
        }

        if self.current_index >= self.mps_waypoints.len() {
            self.state = AutoMoveState::Arrived;
            return AutoMoveAction::Arrived;
        }

        if !self.dispatched_current {
            self.dispatched_current = true;
            let (tx, ty) = self.mps_waypoints[self.current_index];
            return AutoMoveAction::MoveTo(tx, ty);
        }

        AutoMoveAction::Continue
    }

    /// Cancels active auto-movement and clears any pending cross-map plan (`VA 0x005068d0`).
    pub fn cancel(&mut self) {
        self.clear_same_map_leg();
        self.cross_map_plan = None;
        self.state = AutoMoveState::Cancelled;
    }

    fn clear_same_map_leg(&mut self) {
        self.cells.clear();
        self.mps_waypoints.clear();
        self.current_index = 0;
        self.dispatched_current = false;
    }
}

#[inline]
fn within_arrival(a: (i32, i32), b: (i32, i32)) -> bool {
    let dx = i64::from(a.0) - i64::from(b.0);
    let dy = i64::from(a.1) - i64::from(b.1);
    let threshold = i64::from(AUTOMOVE_ARRIVAL_DIST_MPS);
    dx * dx + dy * dy < threshold * threshold
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_path::WorldPathEdgeKind;

    fn sample_hop(from_map_id: u16, to_map_id: u16) -> WorldPathHop {
        WorldPathHop {
            from_map_id,
            to_map_id,
            copper_cost: 0,
            kind: WorldPathEdgeKind::Trap {
                src_cell: (10, 20),
                source_script_file: String::new(),
            },
        }
    }

    #[test]
    fn advance_cross_map_clears_internal_same_map_leg_fields() {
        let mut ctrl = AutoMoveController::new();
        ctrl.start_cross_map_plan(
            vec![sample_hop(100, 200), sample_hop(200, 300)],
            Some((51200, 102400)),
        );
        ctrl.cells = vec![CellCoord::new(1, 2), CellCoord::new(3, 4)];
        ctrl.mps_waypoints = vec![(100, 200), (300, 400)];
        ctrl.current_index = 1;
        ctrl.dispatched_current = true;
        ctrl.state = AutoMoveState::Moving;

        assert_eq!(
            ctrl.advance_cross_map_on_map_change(200),
            Some(CrossMapAdvance::NextHop)
        );
        assert_eq!(ctrl.state, AutoMoveState::Idle);
        assert!(ctrl.cells.is_empty());
        assert!(ctrl.mps_waypoints.is_empty());
        assert_eq!(ctrl.current_index, 0);
        assert!(!ctrl.dispatched_current);
        assert!(ctrl.cross_map_plan.is_some());

        ctrl.cells = vec![CellCoord::new(5, 6)];
        ctrl.mps_waypoints = vec![(500, 600)];
        ctrl.current_index = 1;
        ctrl.dispatched_current = true;
        ctrl.state = AutoMoveState::Moving;

        assert_eq!(
            ctrl.advance_cross_map_on_map_change(300),
            Some(CrossMapAdvance::ArrivedFinalMap {
                dest_mps: Some((51200, 102400))
            })
        );
        assert_eq!(ctrl.state, AutoMoveState::Idle);
        assert!(ctrl.cells.is_empty());
        assert!(ctrl.mps_waypoints.is_empty());
        assert_eq!(ctrl.current_index, 0);
        assert!(!ctrl.dispatched_current);
        assert!(ctrl.cross_map_plan.is_none());
    }
}
