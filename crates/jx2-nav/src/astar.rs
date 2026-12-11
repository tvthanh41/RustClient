//! 8-directional octile A* pathfinder operating on map-local `ObstacleGrid` cells.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_render::map_data::ObstacleKind;

use crate::error::NavError;
use crate::obstacle::{ObstacleGrid, RegionObstacleCells};

const ORTHOGONAL_COST: u32 = 10;
const DIAGONAL_COST: u32 = 14;

const NEIGHBORS: [(i32, i32, u32); 8] = [
    (0, -1, ORTHOGONAL_COST),
    (1, 0, ORTHOGONAL_COST),
    (0, 1, ORTHOGONAL_COST),
    (-1, 0, ORTHOGONAL_COST),
    (1, -1, DIAGONAL_COST),
    (1, 1, DIAGONAL_COST),
    (-1, 1, DIAGONAL_COST),
    (-1, -1, DIAGONAL_COST),
];

/// Map-local grid cell coordinate relative to `MapRegionRect { left, top }` (`z_unpacked.exe` `VA 0x00506260`).
///
/// `(0, 0)` corresponds to region `(bounds.left, bounds.top)`, local cell `(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellCoord {
    pub gx: i32,
    pub gy: i32,
}

impl CellCoord {
    /// Creates a new map-local cell coordinate.
    #[inline]
    pub const fn new(gx: i32, gy: i32) -> Self {
        Self { gx, gy }
    }
}

/// Tuning parameters for [`AStarPathfinder`] (`VA 0x005f5e50`, `0x005f76b0..0x005f8505`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AStarConfig {
    pub max_expansions: usize,
    pub clamp_radius: i32,
}

impl Default for AStarConfig {
    fn default() -> Self {
        Self {
            max_expansions: 256_000,
            clamp_radius: 6,
        }
    }
}

/// Output of one successful [`AStarPathfinder::find_path`] query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathResult {
    pub waypoints: Vec<CellCoord>,
    pub cost: u32,
    pub expansions: usize,
    pub clamped_start: CellCoord,
    pub clamped_goal: CellCoord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpenNode {
    f_score: u32,
    h_score: u32,
    idx: u32,
}

impl Ord for OpenNode {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_score
            .cmp(&self.f_score)
            .then_with(|| other.h_score.cmp(&self.h_score))
            .then_with(|| other.idx.cmp(&self.idx))
    }
}

impl PartialOrd for OpenNode {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Reusable 8-directional octile A* pathfinder with generation-stamped scratch buffers.
#[derive(Debug, Clone)]
pub struct AStarPathfinder {
    config: AStarConfig,
    g_score: Vec<u32>,
    parent: Vec<u32>,
    seen_gen: Vec<u32>,
    closed_gen: Vec<u32>,
    open: BinaryHeap<OpenNode>,
    generation: u32,
    allocated_cells: usize,
}

impl Default for AStarPathfinder {
    fn default() -> Self {
        Self::new()
    }
}

impl AStarPathfinder {
    /// Creates an [`AStarPathfinder`] with default configuration (`max_expansions = 256_000`, `clamp_radius = 6`).
    pub fn new() -> Self {
        Self::with_config(AStarConfig::default())
    }

    /// Creates an [`AStarPathfinder`] with custom configuration.
    pub fn with_config(config: AStarConfig) -> Self {
        Self {
            config,
            g_score: Vec::new(),
            parent: Vec::new(),
            seen_gen: Vec::new(),
            closed_gen: Vec::new(),
            open: BinaryHeap::new(),
            generation: 0,
            allocated_cells: 0,
        }
    }

    /// Returns the active pathfinder configuration.
    #[inline]
    pub const fn config(&self) -> AStarConfig {
        self.config
    }

    /// Finds an optimal 8-directional octile path from `start` to `goal` on `grid`.
    pub fn find_path(
        &mut self,
        grid: &ObstacleGrid,
        start: CellCoord,
        goal: CellCoord,
    ) -> Result<PathResult, NavError> {
        let bounds = grid.bounds().ok_or(NavError::UnboundedGrid)?;
        let (width, height) = bounds.grid_dimensions().ok_or(NavError::InvalidBounds {
            left: bounds.left,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.bottom,
        })?;
        let width_usize = width as usize;
        let height_usize = height as usize;
        let total_cells = width_usize
            .checked_mul(height_usize)
            .filter(|&n| n <= u32::MAX as usize)
            .ok_or(NavError::InvalidBounds {
                left: bounds.left,
                top: bounds.top,
                right: bounds.right,
                bottom: bounds.bottom,
            })?;

        let reg_w = bounds.region_width() as usize;
        let reg_h = bounds.region_height() as usize;
        let reg_count = reg_w.checked_mul(reg_h).ok_or(NavError::InvalidBounds {
            left: bounds.left,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.bottom,
        })?;
        let mut region_table: Vec<Option<&RegionObstacleCells>> = Vec::with_capacity(reg_count);
        for ry_off in 0..reg_h {
            let ry = bounds.top + ry_off as i32;
            for rx_off in 0..reg_w {
                let rx = bounds.left + rx_off as i32;
                region_table.push(grid.region_cells(RegionCoord::new(rx, ry)));
            }
        }

        let radius = self.config.clamp_radius.max(0);
        let clamped_start = clamp_endpoint(&region_table, reg_w, width, height, start, radius)
            .ok_or(NavError::StartBlocked {
                gx: start.gx,
                gy: start.gy,
            })?;
        let clamped_goal = clamp_endpoint(&region_table, reg_w, width, height, goal, radius)
            .ok_or(NavError::GoalBlocked {
                gx: goal.gx,
                gy: goal.gy,
            })?;

        if clamped_start == clamped_goal {
            return Ok(PathResult {
                waypoints: vec![clamped_start],
                cost: 0,
                expansions: 0,
                clamped_start,
                clamped_goal,
            });
        }

        self.prepare_scratch(total_cells);
        let gen = self.generation;

        let start_idx = (clamped_start.gy as usize) * width_usize + (clamped_start.gx as usize);
        let goal_idx = (clamped_goal.gy as usize) * width_usize + (clamped_goal.gx as usize);

        self.seen_gen[start_idx] = gen;
        self.g_score[start_idx] = 0;
        self.parent[start_idx] = start_idx as u32;

        let h0 = octile_heuristic(
            clamped_start.gx,
            clamped_start.gy,
            clamped_goal.gx,
            clamped_goal.gy,
        );
        self.open.push(OpenNode {
            f_score: h0,
            h_score: h0,
            idx: start_idx as u32,
        });

        let mut expansions = 0usize;
        while let Some(node) = self.open.pop() {
            let idx = node.idx as usize;
            if self.closed_gen[idx] == gen {
                continue;
            }
            if idx == goal_idx {
                let waypoints = reconstruct_path(&self.parent, start_idx, goal_idx, width_usize);
                return Ok(PathResult {
                    waypoints,
                    cost: self.g_score[goal_idx],
                    expansions,
                    clamped_start,
                    clamped_goal,
                });
            }
            if expansions >= self.config.max_expansions {
                return Err(NavError::ExpansionLimitExceeded {
                    limit: self.config.max_expansions,
                });
            }

            self.closed_gen[idx] = gen;
            expansions += 1;

            let cx = (idx % width_usize) as i32;
            let cy = (idx / width_usize) as i32;
            let cur_g = self.g_score[idx];

            for &(dx, dy, step_cost) in &NEIGHBORS {
                let nx = cx + dx;
                let ny = cy + dy;
                if nx < 0 || nx >= width || ny < 0 || ny >= height {
                    continue;
                }
                let nidx = (ny as usize) * width_usize + (nx as usize);
                if self.closed_gen[nidx] == gen {
                    continue;
                }
                if !is_walkable_cached(&region_table, reg_w, nx, ny) {
                    continue;
                }
                if dx != 0
                    && dy != 0
                    && (!is_walkable_cached(&region_table, reg_w, cx + dx, cy)
                        || !is_walkable_cached(&region_table, reg_w, cx, cy + dy))
                {
                    continue;
                }

                let tentative_g = cur_g.saturating_add(step_cost);
                if self.seen_gen[nidx] != gen || tentative_g < self.g_score[nidx] {
                    self.seen_gen[nidx] = gen;
                    self.g_score[nidx] = tentative_g;
                    self.parent[nidx] = idx as u32;
                    let h = octile_heuristic(nx, ny, clamped_goal.gx, clamped_goal.gy);
                    self.open.push(OpenNode {
                        f_score: tentative_g.saturating_add(h),
                        h_score: h,
                        idx: nidx as u32,
                    });
                }
            }
        }

        Err(NavError::Unreachable)
    }

    fn prepare_scratch(&mut self, total_cells: usize) {
        if self.allocated_cells != total_cells {
            self.g_score.resize(total_cells, 0);
            self.parent.resize(total_cells, 0);
            self.seen_gen.resize(total_cells, 0);
            self.closed_gen.resize(total_cells, 0);
            self.allocated_cells = total_cells;
        }
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.seen_gen.fill(0);
            self.closed_gen.fill(0);
            self.generation = 1;
        }
        self.open.clear();
    }
}

#[inline]
fn is_walkable_cached(
    region_table: &[Option<&RegionObstacleCells>],
    reg_w: usize,
    gx: i32,
    gy: i32,
) -> bool {
    let rx_off = (gx / REGION_CELL_WIDTH) as usize;
    let cx = (gx % REGION_CELL_WIDTH) as usize;
    let ry_off = (gy / REGION_CELL_HEIGHT) as usize;
    let cy = (gy % REGION_CELL_HEIGHT) as usize;
    match region_table[ry_off * reg_w + rx_off] {
        Some(cells) => ObstacleKind::from_raw(cells[cx][cy] as i32) == ObstacleKind::None,
        None => false,
    }
}

fn clamp_endpoint(
    region_table: &[Option<&RegionObstacleCells>],
    reg_w: usize,
    width: i32,
    height: i32,
    c: CellCoord,
    radius: i32,
) -> Option<CellCoord> {
    if c.gx < 0 || c.gx >= width || c.gy < 0 || c.gy >= height {
        return None;
    }
    if is_walkable_cached(region_table, reg_w, c.gx, c.gy) {
        return Some(c);
    }
    if radius <= 0 {
        return None;
    }

    let x_min = c.gx.saturating_sub(radius).max(0);
    let x_max = c.gx.saturating_add(radius).min(width - 1);
    let y_min = c.gy.saturating_sub(radius).max(0);
    let y_max = c.gy.saturating_add(radius).min(height - 1);

    let mut best: Option<(i64, CellCoord)> = None;
    for ny in y_min..=y_max {
        let dy = (ny - c.gy) as i64;
        for nx in x_min..=x_max {
            if !is_walkable_cached(region_table, reg_w, nx, ny) {
                continue;
            }
            let dx = (nx - c.gx) as i64;
            let dist_sq = dx * dx + dy * dy;
            if best.is_none_or(|(best_dist, _)| dist_sq < best_dist) {
                best = Some((dist_sq, CellCoord::new(nx, ny)));
            }
        }
    }

    best.map(|(_, coord)| coord)
}

#[inline]
fn octile_heuristic(ax: i32, ay: i32, bx: i32, by: i32) -> u32 {
    let dx = ax.abs_diff(bx);
    let dy = ay.abs_diff(by);
    let (min_d, max_d) = if dx < dy { (dx, dy) } else { (dy, dx) };
    min_d
        .saturating_mul(DIAGONAL_COST)
        .saturating_add((max_d - min_d).saturating_mul(ORTHOGONAL_COST))
}

fn reconstruct_path(
    parent: &[u32],
    start_idx: usize,
    goal_idx: usize,
    width_usize: usize,
) -> Vec<CellCoord> {
    let mut waypoints = Vec::new();
    let mut cur = goal_idx;
    loop {
        let gx = (cur % width_usize) as i32;
        let gy = (cur / width_usize) as i32;
        waypoints.push(CellCoord::new(gx, gy));
        if cur == start_idx {
            break;
        }
        cur = parent[cur] as usize;
    }
    waypoints.reverse();
    waypoints
}
