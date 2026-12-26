//! 8-directional octile A* pathfinder operating on map-local `ObstacleGrid` cells.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use jx2_render::coords::{RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_render::map_data::ObstacleKind;

use crate::error::NavError;
use crate::extracted_map::ExtractedMap;
use crate::obstacle::{MapRegionRect, ObstacleGrid, RegionObstacleCells};

const ORTHOGONAL_COST: u32 = 10;
const DIAGONAL_COST: u32 = 14;
const DEFAULT_CELL_WEIGHT: u32 = 0x20;
const HIERARCHICAL_DIST_SQ_THRESHOLD: i64 = 200;

enum LegStop {
    ExactCell(CellCoord),
    Region(u16),
}

struct GridView<'a> {
    grid: &'a ObstacleGrid,
    bounds: MapRegionRect,
    region_table: &'a [Option<&'a RegionObstacleCells>],
    reg_w: usize,
    width: i32,
    height: i32,
    total_cells: usize,
    extracted: Option<&'a ExtractedMap>,
}

#[inline]
fn dist_sq(a: CellCoord, b: CellCoord) -> i64 {
    let (dx, dy) = (i64::from(a.gx - b.gx), i64::from(a.gy - b.gy));
    dx * dx + dy * dy
}

/// Legacy clearance-weight edge cost (`0x005f82ef` diagonal, `0x005f8339` cardinal).
/// When `extracted` is `None`, preserves plain octile step costs (`10` / `14`).
#[inline]
fn step_edge_cost(
    extracted: Option<&ExtractedMap>,
    cx: i32,
    cy: i32,
    nx: i32,
    ny: i32,
    base_cost: u32,
) -> u32 {
    let Some(ext) = extracted else {
        return base_cost;
    };
    let w1 = u32::from(ext.cell_weight(cx, cy)).max(DEFAULT_CELL_WEIGHT);
    let w2 = u32::from(ext.cell_weight(nx, ny)).max(DEFAULT_CELL_WEIGHT);
    ((w1 + w2) * base_cost) / 2
}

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

        let view = GridView {
            grid,
            bounds,
            region_table: &region_table,
            reg_w,
            width,
            height,
            total_cells,
            extracted: grid.extracted_map(),
        };

        let radius = self.config.clamp_radius.max(0);
        let clamped_start = clamp_endpoint(&view, start, radius).ok_or(NavError::StartBlocked {
            gx: start.gx,
            gy: start.gy,
        })?;
        let clamped_goal = clamp_endpoint(&view, goal, radius).ok_or(NavError::GoalBlocked {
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
        if let Some(ext) = view.extracted {
            let src_reg = ext.cell_region_id(clamped_start.gx, clamped_start.gy);
            let goal_reg = ext.cell_region_id(clamped_goal.gx, clamped_goal.gy);
            if src_reg > 0 && goal_reg > 0 {
                // O(1) reachability pre-check (0x005f77a1..0x005f77ce).
                if ext.next_hop_region(src_reg, goal_reg).is_none() {
                    return Err(NavError::Unreachable);
                }
                // Long-distance centroid-guided hierarchical routing (0x005f77d3..0x005f78c6, 0x005f7ac2).
                if src_reg != goal_reg
                    && dist_sq(clamped_start, clamped_goal) > HIERARCHICAL_DIST_SQ_THRESHOLD
                {
                    let mut cur = clamped_start;
                    let mut cur_reg = src_reg;
                    let mut combined: Vec<CellCoord> = Vec::new();
                    let mut total_cost = 0u32;
                    let mut total_exp = 0usize;
                    let mut hop_failed = false;
                    for _ in 0..ext.region_count().max(1) {
                        if cur_reg == goal_reg
                            || dist_sq(cur, clamped_goal) <= HIERARCHICAL_DIST_SQ_THRESHOLD
                        {
                            break;
                        }
                        let Some(next_reg) = ext.next_hop_region(cur_reg, goal_reg) else {
                            break;
                        };
                        if next_reg == cur_reg {
                            break;
                        }
                        let Some((tx, ty)) = ext.region_centroid(next_reg) else {
                            break;
                        };
                        match self.run_astar_leg(
                            &view,
                            cur,
                            CellCoord::new(i32::from(tx), i32::from(ty)),
                            LegStop::Region(next_reg),
                        ) {
                            Ok((leg, c, e)) => {
                                cur = *leg.last().unwrap_or(&cur);
                                combined.extend(
                                    leg.into_iter().skip(usize::from(!combined.is_empty())),
                                );
                                total_cost = total_cost.saturating_add(c);
                                total_exp += e;
                                cur_reg = next_reg;
                            }
                            Err(NavError::Unreachable) => {
                                hop_failed = true;
                                break;
                            }
                            Err(err) => return Err(err),
                        }
                    }
                    if !hop_failed {
                        match self.run_astar_leg(
                            &view,
                            cur,
                            clamped_goal,
                            LegStop::ExactCell(clamped_goal),
                        ) {
                            Ok((leg, c, e)) => {
                                combined.extend(
                                    leg.into_iter().skip(usize::from(!combined.is_empty())),
                                );
                                return Ok(PathResult {
                                    waypoints: combined,
                                    cost: total_cost.saturating_add(c),
                                    expansions: total_exp + e,
                                    clamped_start,
                                    clamped_goal,
                                });
                            }
                            Err(NavError::Unreachable) if cur != clamped_start => {}
                            Err(err) => return Err(err),
                        }
                    }
                }
            }
        }
        let (waypoints, cost, expansions) = self.run_astar_leg(
            &view,
            clamped_start,
            clamped_goal,
            LegStop::ExactCell(clamped_goal),
        )?;
        Ok(PathResult {
            waypoints,
            cost,
            expansions,
            clamped_start,
            clamped_goal,
        })
    }

    fn run_astar_leg(
        &mut self,
        view: &GridView<'_>,
        start: CellCoord,
        heuristic_target: CellCoord,
        stop_at: LegStop,
    ) -> Result<(Vec<CellCoord>, u32, usize), NavError> {
        let width_usize = view.width as usize;
        self.prepare_scratch(view.total_cells);
        let gen = self.generation;
        let h_scale = if view.extracted.is_some() {
            DEFAULT_CELL_WEIGHT
        } else {
            1
        };
        let start_idx = (start.gy as usize) * width_usize + (start.gx as usize);
        self.seen_gen[start_idx] = gen;
        self.g_score[start_idx] = 0;
        self.parent[start_idx] = start_idx as u32;
        let h0 = octile_heuristic(start.gx, start.gy, heuristic_target.gx, heuristic_target.gy)
            .saturating_mul(h_scale);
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
            let (cx, cy) = ((idx % width_usize) as i32, (idx / width_usize) as i32);
            let reached = match stop_at {
                LegStop::ExactCell(g) => cx == g.gx && cy == g.gy,
                LegStop::Region(target_reg) => view
                    .extracted
                    .is_some_and(|ext| ext.cell_region_id(cx, cy) == target_reg),
            };
            if reached {
                let waypoints = reconstruct_path(&self.parent, start_idx, idx, width_usize);
                return Ok((waypoints, self.g_score[idx], expansions));
            }
            if expansions >= self.config.max_expansions {
                return Err(NavError::ExpansionLimitExceeded {
                    limit: self.config.max_expansions,
                });
            }
            self.closed_gen[idx] = gen;
            expansions += 1;
            let cur_g = self.g_score[idx];
            for &(dx, dy, base_cost) in &NEIGHBORS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || nx >= view.width || ny < 0 || ny >= view.height {
                    continue;
                }
                let nidx = (ny as usize) * width_usize + (nx as usize);
                if self.closed_gen[nidx] == gen || !is_walkable_cached(view, nx, ny) {
                    continue;
                }
                if dx != 0
                    && dy != 0
                    && (!is_walkable_cached(view, cx + dx, cy)
                        || !is_walkable_cached(view, cx, cy + dy))
                {
                    continue;
                }
                let tentative_g =
                    cur_g.saturating_add(step_edge_cost(view.extracted, cx, cy, nx, ny, base_cost));
                if self.seen_gen[nidx] != gen || tentative_g < self.g_score[nidx] {
                    self.seen_gen[nidx] = gen;
                    self.g_score[nidx] = tentative_g;
                    self.parent[nidx] = idx as u32;
                    let h = octile_heuristic(nx, ny, heuristic_target.gx, heuristic_target.gy)
                        .saturating_mul(h_scale);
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
fn is_walkable_cached(view: &GridView<'_>, gx: i32, gy: i32) -> bool {
    let (rx_off, cx) = (
        (gx / REGION_CELL_WIDTH) as usize,
        (gx % REGION_CELL_WIDTH) as usize,
    );
    let (ry_off, cy) = (
        (gy / REGION_CELL_HEIGHT) as usize,
        (gy % REGION_CELL_HEIGHT) as usize,
    );
    let Some(cells) = view.region_table[ry_off * view.reg_w + rx_off] else {
        return false;
    };
    let raw = if view.grid.has_dynamic_obstacles() {
        let reg = RegionCoord::new(
            view.bounds.left + rx_off as i32,
            view.bounds.top + ry_off as i32,
        );
        view.grid
            .dynamic_raw_cell(reg, cx as i32, cy as i32)
            .unwrap_or(cells[cx][cy])
    } else {
        cells[cx][cy]
    };
    ObstacleKind::from_raw(raw as i32) == ObstacleKind::None
}

fn clamp_endpoint(view: &GridView<'_>, c: CellCoord, radius: i32) -> Option<CellCoord> {
    if c.gx < 0 || c.gx >= view.width || c.gy < 0 || c.gy >= view.height {
        return None;
    }
    if is_walkable_cached(view, c.gx, c.gy) {
        return Some(c);
    }
    if radius <= 0 {
        return None;
    }

    let x_min = c.gx.saturating_sub(radius).max(0);
    let x_max = c.gx.saturating_add(radius).min(view.width - 1);
    let y_min = c.gy.saturating_sub(radius).max(0);
    let y_max = c.gy.saturating_add(radius).min(view.height - 1);

    let mut best: Option<(i64, CellCoord)> = None;
    for ny in y_min..=y_max {
        let dy = (ny - c.gy) as i64;
        for nx in x_min..=x_max {
            if !is_walkable_cached(view, nx, ny) {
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
