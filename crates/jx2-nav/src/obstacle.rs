//! Two-layer obstacle grid and barrier queries for JX2 navigation.
//!
//! Unifies static `Region_C.dat` cell bitmasks (`nKind << 4 | nType`) with
//! dynamic entity occupancy (`EntityOccupancyQuery`) as the single barrier
//! source of truth (`z_unpacked.exe` `KSubWorld::TestBarrier*`).

use std::collections::HashMap;

use jx2_render::coords::{
    mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE, SUBCELL_FIXED_SHIFT,
};
use jx2_render::map_data::{decode_raw_obstacle_at_subcell, ObstacleKind, RegionData, WorFile};
use jx2_render::region_grid::ActiveRegionGrid;

use crate::error::NavError;
use crate::extracted_map::ExtractedMap;

const CELL_FIXED_SCALE: i32 = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE;

/// Inclusive map region rectangle from `.wor` (`[MAIN] rect=left,top,right,bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapRegionRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl MapRegionRect {
    /// Creates an inclusive region bounds rectangle.
    #[inline]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Extracts inclusive region bounds from a parsed `.wor` descriptor.
    #[inline]
    pub fn from_wor(wor: &WorFile) -> Self {
        Self::new(wor.rect_left, wor.rect_top, wor.rect_right, wor.rect_bottom)
    }

    /// Returns `true` if `coord` lies within `[left..=right] x [top..=bottom]`.
    #[inline]
    pub const fn contains(self, coord: RegionCoord) -> bool {
        coord.rx >= self.left
            && coord.rx <= self.right
            && coord.ry >= self.top
            && coord.ry <= self.bottom
    }

    /// Returns the inclusive region count along the X axis (`right - left + 1`).
    #[inline]
    pub const fn region_width(self) -> i32 {
        self.right - self.left + 1
    }

    /// Returns the inclusive region count along the Y axis (`bottom - top + 1`).
    #[inline]
    pub const fn region_height(self) -> i32 {
        self.bottom - self.top + 1
    }

    /// Returns the total `(grid_width, grid_height)` in cells, or `None` if inverted or overflowing.
    #[inline]
    pub fn grid_dimensions(self) -> Option<(i32, i32)> {
        if self.right < self.left || self.bottom < self.top {
            return None;
        }
        let reg_w = self.right.checked_sub(self.left)?.checked_add(1)?;
        let reg_h = self.bottom.checked_sub(self.top)?.checked_add(1)?;
        let width = reg_w.checked_mul(REGION_CELL_WIDTH)?;
        let height = reg_h.checked_mul(REGION_CELL_HEIGHT)?;
        Some((width, height))
    }
}

/// Dynamic entity collision query bridge implemented by `jx2-world::KSubWorld` (TASK-12-02).
///
/// Mirrors `KRegion::GetBarrier` (`z_unpacked.exe` `VA 0x005aea00` / `0x005aea50`):
/// returns `5` (`COLLISION_MONSTER`) when `monster_ref > 0`, `4` (`COLLISION_NPC`) when
/// `check_npc` is `true` and `npc_ref > 0`, and `0` otherwise.
pub trait EntityOccupancyQuery {
    fn cell_collision(&self, region: RegionCoord, cell_x: i32, cell_y: i32, check_npc: bool) -> u8;
}

/// Result of a two-layer barrier query (`z_unpacked.exe` `KSubWorld::TestBarrier*` `VA 0x00553980..0x005540fb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarrierResult {
    Clear,
    Blocked(ObstacleKind),
    UnloadedRegion,
}

impl BarrierResult {
    /// Returns `true` if the queried position is completely unobstructed.
    #[inline]
    pub const fn is_clear(self) -> bool {
        matches!(self, Self::Clear)
    }

    /// Returns `true` if a walking entity can pass through (`Clear` only).
    #[inline]
    pub const fn is_walkable(self) -> bool {
        matches!(self, Self::Clear)
    }

    /// Returns `true` if a jumping entity can pass through (`Clear` or jumpable obstacle).
    #[inline]
    pub const fn is_jumpable(self) -> bool {
        match self {
            Self::Clear => true,
            Self::Blocked(kind) => kind.is_jumpable(),
            Self::UnloadedRegion => false,
        }
    }

    /// Returns `true` if a projectile/missile can pass through (`Clear` or projectile-passable obstacle).
    #[inline]
    pub const fn is_projectile_passable(self) -> bool {
        match self {
            Self::Clear => true,
            Self::Blocked(kind) => kind.is_projectile_passable(),
            Self::UnloadedRegion => false,
        }
    }
}

pub(crate) type RegionObstacleCells =
    [[u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];

/// Compact static `Region_C.dat` obstacle grid with optional dynamic entity occupancy queries.
#[derive(Debug, Clone, Default)]
pub struct ObstacleGrid {
    bounds: Option<MapRegionRect>,
    regions: HashMap<RegionCoord, Box<RegionObstacleCells>>,
    dynamic_obstacles: HashMap<(RegionCoord, u8, u8), u8>,
    extracted: Option<ExtractedMap>,
}

impl ObstacleGrid {
    /// Creates an empty, unbounded `ObstacleGrid`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty `ObstacleGrid` constrained to `bounds`.
    pub fn with_bounds(bounds: MapRegionRect) -> Self {
        Self {
            bounds: Some(bounds),
            regions: HashMap::new(),
            dynamic_obstacles: HashMap::new(),
            extracted: None,
        }
    }

    /// Creates an empty `ObstacleGrid` with bounds copied from `wor`.
    pub fn from_wor(wor: &WorFile) -> Self {
        Self::with_bounds(MapRegionRect::from_wor(wor))
    }

    /// Creates an `ObstacleGrid` populated with `grid.wor()` bounds and all `grid.active_regions()`.
    pub fn from_active_region_grid(grid: &ActiveRegionGrid) -> Self {
        let mut out = Self::from_wor(grid.wor());
        for region in grid.active_regions() {
            out.insert_region(region);
        }
        out
    }

    /// Creates a full-map `ObstacleGrid` from a decoded `Extracted_Map_%d.map` walkability grid.
    ///
    /// Walkable cells are encoded as `0x00` (`Clear`) and blocked cells as `0x11`
    /// (`ObstacleShape::Full | ObstacleKind::Normal`).
    pub fn from_extracted_map(map: &ExtractedMap) -> Self {
        let mut out = Self::with_bounds(map.bounds);
        if map.width <= 0
            || map.height <= 0
            || map.bounds.right < map.bounds.left
            || map.bounds.bottom < map.bounds.top
        {
            return out;
        }

        let height = map.height as usize;
        for ry in map.bounds.top..=map.bounds.bottom {
            let base_gy = ((ry - map.bounds.top) * REGION_CELL_HEIGHT) as usize;
            for rx in map.bounds.left..=map.bounds.right {
                let base_gx = ((rx - map.bounds.left) * REGION_CELL_WIDTH) as usize;
                let mut cells =
                    Box::new([[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize]);
                for (cx, col) in cells.iter_mut().enumerate() {
                    let col_offset = (base_gx + cx) * height;
                    for (cy, cell) in col.iter_mut().enumerate() {
                        let walkable = map
                            .walkable
                            .get(col_offset + base_gy + cy)
                            .copied()
                            .unwrap_or(false);
                        *cell = if walkable { 0x00 } else { 0x11 };
                    }
                }
                out.regions.insert(RegionCoord::new(rx, ry), cells);
            }
        }
        out.extracted = Some(map.clone());
        out
    }

    /// Returns the backing `ExtractedMap` routing graph and clearance weights, if built via `from_extracted_map`.
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    #[inline]
    #[must_use]
    pub fn extracted_map(&self) -> Option<&ExtractedMap> {
        self.extracted.as_ref()
    }

    /// Overlays an active streamed `Region_C.dat` region onto the full-map grid,
    /// replacing coarse `ExtractedMap` bits with exact local obstacle and sub-cell detail.
    pub fn overlay_region(&mut self, region: &RegionData) {
        self.insert_region(region);
    }

    /// Returns the optional inclusive map region bounds.
    #[inline]
    pub const fn bounds(&self) -> Option<MapRegionRect> {
        self.bounds
    }

    /// Returns the total `(grid_width, grid_height)` in cells if bounded and valid.
    #[inline]
    pub fn grid_dimensions(&self) -> Option<(i32, i32)> {
        self.bounds.and_then(MapRegionRect::grid_dimensions)
    }

    /// Returns a reference to the compact obstacle cells for `coord`, if loaded.
    #[inline]
    pub(crate) fn region_cells(&self, coord: RegionCoord) -> Option<&RegionObstacleCells> {
        self.regions.get(&coord).map(Box::as_ref)
    }

    /// Returns `true` if map-local cell `(gx, gy)` is in bounds, loaded, and walkable.
    pub fn is_grid_cell_walkable(&self, gx: i32, gy: i32) -> bool {
        let Some(bounds) = self.bounds else {
            return false;
        };
        let Some((w, h)) = bounds.grid_dimensions() else {
            return false;
        };
        if gx < 0 || gx >= w || gy < 0 || gy >= h {
            return false;
        }
        let rx = bounds.left + gx / REGION_CELL_WIDTH;
        let cx = gx % REGION_CELL_WIDTH;
        let ry = bounds.top + gy / REGION_CELL_HEIGHT;
        let cy = gy % REGION_CELL_HEIGHT;
        self.get_cell_barrier(RegionCoord::new(rx, ry), cx, cy)
            .is_walkable()
    }

    /// Inserts or replaces a region's compact `(obstacles[x][y] & 0xFF) as u8` cells.
    pub fn insert_region(&mut self, region: &RegionData) {
        let mut cells = Box::new([[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize]);
        for (x, col) in cells.iter_mut().enumerate() {
            for (y, cell) in col.iter_mut().enumerate() {
                *cell = (region.obstacles[x][y] & 0xFF) as u8;
            }
        }
        self.regions.insert(region.coord, cells);
    }

    /// Inserts or replaces a region from raw compact `u8` cells (`[16][32]`).
    pub fn insert_raw_region(&mut self, coord: RegionCoord, cells: RegionObstacleCells) {
        self.regions.insert(coord, Box::new(cells));
    }

    /// Removes a loaded region, returning `true` if it was present.
    pub fn remove_region(&mut self, coord: RegionCoord) -> bool {
        self.regions.remove(&coord).is_some()
    }

    /// Returns `true` if `coord` is currently loaded in the grid.
    #[inline]
    pub fn has_region(&self, coord: RegionCoord) -> bool {
        self.regions.contains_key(&coord)
    }

    /// Returns the number of currently loaded regions.
    #[inline]
    pub fn loaded_region_count(&self) -> usize {
        self.regions.len()
    }

    #[inline]
    fn is_in_bounds(&self, reg: RegionCoord) -> bool {
        self.bounds.is_none_or(|b| b.contains(reg))
    }

    #[inline]
    fn is_valid_cell(cx: i32, cy: i32) -> bool {
        (0..REGION_CELL_WIDTH).contains(&cx) && (0..REGION_CELL_HEIGHT).contains(&cy)
    }

    #[inline]
    pub(crate) fn has_dynamic_obstacles(&self) -> bool {
        !self.dynamic_obstacles.is_empty()
    }

    #[inline]
    pub(crate) fn dynamic_raw_cell(&self, reg: RegionCoord, cx: i32, cy: i32) -> Option<u8> {
        if self.dynamic_obstacles.is_empty() || !Self::is_valid_cell(cx, cy) {
            return None;
        }
        self.dynamic_obstacles
            .get(&(reg, cx as u8, cy as u8))
            .copied()
    }

    #[inline]
    fn effective_raw_cell(
        &self,
        reg: RegionCoord,
        cells: &RegionObstacleCells,
        cx: i32,
        cy: i32,
    ) -> u8 {
        self.dynamic_raw_cell(reg, cx, cy)
            .unwrap_or(cells[cx as usize][cy as usize])
    }

    /// Returns the raw compact obstacle byte (`nKind << 4 | nType`) for `(reg, cx, cy)`.
    pub fn get_raw_cell(&self, reg: RegionCoord, cx: i32, cy: i32) -> Option<u8> {
        if !self.is_in_bounds(reg) || !Self::is_valid_cell(cx, cy) {
            return None;
        }
        self.regions
            .get(&reg)
            .map(|cells| self.effective_raw_cell(reg, cells, cx, cy))
    }

    /// Evaluates coarse cell-level barrier (ignoring sub-cell triangle geometry).
    pub fn get_cell_barrier(&self, reg: RegionCoord, cx: i32, cy: i32) -> BarrierResult {
        if !self.is_in_bounds(reg) {
            return BarrierResult::UnloadedRegion;
        }
        let Some(cells) = self.regions.get(&reg) else {
            return BarrierResult::UnloadedRegion;
        };
        if !Self::is_valid_cell(cx, cy) {
            return BarrierResult::Blocked(ObstacleKind::Normal);
        }
        let raw = self.effective_raw_cell(reg, cells, cx, cy);
        match ObstacleKind::from_raw(raw as i32) {
            ObstacleKind::None => BarrierResult::Clear,
            kind => BarrierResult::Blocked(kind),
        }
    }

    /// Evaluates static terrain only at sub-cell `(off_x, off_y)` (`VA 0x004e0630` -> `0x005e1620`).
    ///
    /// Returns `ObstacleKind::Normal` if out of bounds, unloaded, or cell index OOB.
    pub fn get_barrier_min(
        &self,
        reg: RegionCoord,
        cx: i32,
        cy: i32,
        off_x: i32,
        off_y: i32,
    ) -> ObstacleKind {
        if !self.is_in_bounds(reg) {
            return ObstacleKind::Normal;
        }
        let Some(cells) = self.regions.get(&reg) else {
            return ObstacleKind::Normal;
        };
        if !Self::is_valid_cell(cx, cy) {
            return ObstacleKind::Normal;
        }
        let raw = self.effective_raw_cell(reg, cells, cx, cy);
        decode_raw_obstacle_at_subcell(raw as i32, off_x, off_y)
    }

    fn query_barrier_at_mps(
        &self,
        mps_x: i32,
        mps_y: i32,
        occ: Option<&dyn EntityOccupancyQuery>,
        check_npc: bool,
    ) -> BarrierResult {
        let coord = mps_to_map(WorldMpsCoord::new_2d(mps_x, mps_y));
        let off_x = coord.dx_fixed >> SUBCELL_FIXED_SHIFT;
        let off_y = coord.dy_fixed >> SUBCELL_FIXED_SHIFT;
        if !self.is_in_bounds(coord.region) {
            return BarrierResult::UnloadedRegion;
        }
        let Some(cells) = self.regions.get(&coord.region) else {
            return BarrierResult::UnloadedRegion;
        };
        if !Self::is_valid_cell(coord.cell_x, coord.cell_y) {
            return BarrierResult::Blocked(ObstacleKind::Normal);
        }
        let raw = self.effective_raw_cell(coord.region, cells, coord.cell_x, coord.cell_y);
        let static_kind = decode_raw_obstacle_at_subcell(raw as i32, off_x, off_y);
        if static_kind != ObstacleKind::None {
            return BarrierResult::Blocked(static_kind);
        }
        match occ {
            Some(query) => {
                match query.cell_collision(coord.region, coord.cell_x, coord.cell_y, check_npc) {
                    0 => BarrierResult::Clear,
                    n => BarrierResult::Blocked(ObstacleKind::from_raw(n as i32)),
                }
            }
            None => BarrierResult::Clear,
        }
    }

    /// Two-layer barrier query at MPS coordinates checking both monsters and NPCs (`VA 0x00553980`).
    pub fn get_barrier_at_mps(
        &self,
        mps_x: i32,
        mps_y: i32,
        occ: Option<&dyn EntityOccupancyQuery>,
    ) -> BarrierResult {
        self.query_barrier_at_mps(mps_x, mps_y, occ, true)
    }

    /// Two-layer barrier query at MPS coordinates checking monsters only (`check_npc = false`, `VA 0x00553d20`).
    pub fn get_barrier_min_at_mps(
        &self,
        mps_x: i32,
        mps_y: i32,
        occ: Option<&dyn EntityOccupancyQuery>,
    ) -> BarrierResult {
        self.query_barrier_at_mps(mps_x, mps_y, occ, false)
    }

    /// Steps from `src` by `step_q10` (`Q22.10`), wrapping across cell and region borders (`VA 0x00553e70`).
    ///
    /// Checks static terrain first; if clear and the destination remains in the same `(region, cell_x, cell_y)`,
    /// returns `BarrierResult::Clear` (self-collision bypass); otherwise queries `occ` with `check_npc = true`.
    pub fn test_barrier_min_step(
        &self,
        src: &MapCellCoord,
        step_q10: (i32, i32),
        occ: Option<&dyn EntityOccupancyQuery>,
    ) -> BarrierResult {
        let total_dx = src.dx_fixed + step_q10.0;
        let total_dy = src.dy_fixed + step_q10.1;

        let cell_delta_x = total_dx.div_euclid(CELL_FIXED_SCALE);
        let rem_dx = total_dx.rem_euclid(CELL_FIXED_SCALE);
        let cell_delta_y = total_dy.div_euclid(CELL_FIXED_SCALE);
        let rem_dy = total_dy.rem_euclid(CELL_FIXED_SCALE);

        let abs_cx = src.cell_x + cell_delta_x;
        let abs_cy = src.cell_y + cell_delta_y;

        let reg_delta_x = abs_cx.div_euclid(REGION_CELL_WIDTH);
        let dest_cx = abs_cx.rem_euclid(REGION_CELL_WIDTH);
        let reg_delta_y = abs_cy.div_euclid(REGION_CELL_HEIGHT);
        let dest_cy = abs_cy.rem_euclid(REGION_CELL_HEIGHT);

        let dest_reg = RegionCoord::new(src.region.rx + reg_delta_x, src.region.ry + reg_delta_y);
        let off_x = rem_dx >> SUBCELL_FIXED_SHIFT;
        let off_y = rem_dy >> SUBCELL_FIXED_SHIFT;

        if !self.is_in_bounds(dest_reg) {
            return BarrierResult::UnloadedRegion;
        }
        let Some(cells) = self.regions.get(&dest_reg) else {
            return BarrierResult::UnloadedRegion;
        };

        let raw = self.effective_raw_cell(dest_reg, cells, dest_cx, dest_cy);
        let static_kind = decode_raw_obstacle_at_subcell(raw as i32, off_x, off_y);
        if static_kind != ObstacleKind::None {
            return BarrierResult::Blocked(static_kind);
        }

        if (dest_reg, dest_cx, dest_cy) == (src.region, src.cell_x, src.cell_y) {
            return BarrierResult::Clear;
        }

        match occ {
            Some(query) => match query.cell_collision(dest_reg, dest_cx, dest_cy, true) {
                0 => BarrierResult::Clear,
                n => BarrierResult::Blocked(ObstacleKind::from_raw(n as i32)),
            },
            None => BarrierResult::Clear,
        }
    }

    /// Writes a dynamic full-cell obstacle (`0x10 | kind.to_n_type()`) at `(mps_x, mps_y)` (`VA 0x005e1720`).
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    pub fn set_dynamic_obstacle(
        &mut self,
        mps_x: i32,
        mps_y: i32,
        kind: ObstacleKind,
    ) -> Result<(), NavError> {
        let coord = mps_to_map(WorldMpsCoord::new_2d(mps_x, mps_y));
        if !self.is_in_bounds(coord.region) || !self.regions.contains_key(&coord.region) {
            return Err(NavError::RegionNotLoaded(coord.region));
        }
        self.dynamic_obstacles.insert(
            (coord.region, coord.cell_x as u8, coord.cell_y as u8),
            0x10 | kind.to_n_type(),
        );
        Ok(())
    }

    /// Removes any dynamic obstacle override at `(mps_x, mps_y)`, restoring static terrain (`VA 0x005e17b0`).
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    pub fn clear_dynamic_obstacle(&mut self, mps_x: i32, mps_y: i32) -> Result<(), NavError> {
        let coord = mps_to_map(WorldMpsCoord::new_2d(mps_x, mps_y));
        if !self.is_in_bounds(coord.region) || !self.regions.contains_key(&coord.region) {
            return Err(NavError::RegionNotLoaded(coord.region));
        }
        self.dynamic_obstacles
            .remove(&(coord.region, coord.cell_x as u8, coord.cell_y as u8));
        Ok(())
    }
}
