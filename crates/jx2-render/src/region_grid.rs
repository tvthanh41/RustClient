//! 9-Region `3x3` Active Grid Streaming and cross-region obstacle collision system.
//!
//! Reconstructs the dynamic region streaming architecture of Kingsoft Swordsman II (2021):
//! - `KSubWorld` & `KRegion` in `SO2GameSvrD_unpacked.bin` (`VA 0x006cde00..0x006da5a6`)
//! - Maintains the 9 active regions (`3x3` grid) around the Camera / Main Character.
//! - Caches visited regions in an in-memory buffer to prevent thrashing along region borders.
//! - Seamless cross-border obstacle (`ObstacleKind`) and trap queries via Map Pixel Space (`WorldMpsCoord`).

use jx2_vfs::{hash_bytes, VfsError, VirtualFileSystem};
use std::collections::HashMap;

use crate::coords::{mps_to_map, RegionCoord, WorldMpsCoord, SUBCELL_FIXED_SHIFT};
use crate::error::RenderError;
use crate::map_data::{MapListEntry, ObstacleKind, RegionData, WorFile};

/// Default maximum number of regions stored in memory before evicting inactive ones.
///
/// Keeps 49 active regions + 79 boundary buffer regions.
pub const DEFAULT_GRID_CACHE_CAPACITY: usize = 128;

/// Detailed diff of region transitions when camera/player focus moves across regions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionUpdateDiff {
    /// Newly entered region coordinates that were not previously active.
    pub entered: Vec<RegionCoord>,
    /// Exited region coordinates that are no longer part of the active 3x3 window.
    pub exited: Vec<RegionCoord>,
}

/// Dynamic 3x3 Active Region Grid Manager.
///
/// Manages streaming of 9 regions surrounding the viewport center,
/// provides seamless world-space obstacle collision queries, and
/// iterates active regions in 2.5D isometric back-to-front render order.
#[derive(Debug)]
pub struct ActiveRegionGrid {
    /// Numerical Map ID.
    map_id: u32,
    /// Raw GBK directory bytes (e.g. `江南区\泉州`).
    folder_raw_bytes: Vec<u8>,
    /// World boundary and descriptor (.wor).
    wor: WorFile,
    /// Radius of active regions around center (1 = 3x3 / 9 regions, 2 = 5x5 / 25 regions).
    streaming_radius: i32,
    /// Current center region coordinate.
    center_region: Option<RegionCoord>,
    /// Active region coordinates within WOR bounds, sorted back-to-front (ry asc, rx asc).
    active_coords: Vec<RegionCoord>,
    /// In-memory cache of loaded region data.
    cache: HashMap<RegionCoord, RegionData>,
    /// Maximum number of cached regions.
    max_cache_capacity: usize,
}

impl ActiveRegionGrid {
    /// Opens and initializes the active region grid for a map using VFS.
    pub fn open_map(
        vfs: &VirtualFileSystem,
        map_entry: &MapListEntry,
    ) -> Result<Self, RenderError> {
        let wor_path_bytes = map_entry.wor_file_path_bytes();
        let wor_hash = hash_bytes(&wor_path_bytes);

        let raw_wor = vfs.read_file_by_hash(wor_hash)?;
        let wor = WorFile::parse(&raw_wor)?;

        Ok(Self {
            map_id: map_entry.id,
            folder_raw_bytes: map_entry.folder_raw_bytes.clone(),
            wor,
            streaming_radius: 1,
            center_region: None,
            active_coords: Vec::with_capacity(9),
            cache: HashMap::new(),
            max_cache_capacity: DEFAULT_GRID_CACHE_CAPACITY,
        })
    }

    /// Creates an active region grid directly with a `WorFile` (useful for offline/mock testing).
    pub fn with_wor(map_id: u32, folder_raw_bytes: Vec<u8>, wor: WorFile) -> Self {
        Self {
            map_id,
            folder_raw_bytes,
            wor,
            streaming_radius: 1,
            center_region: None,
            active_coords: Vec::with_capacity(9),
            cache: HashMap::new(),
            max_cache_capacity: DEFAULT_GRID_CACHE_CAPACITY,
        }
    }

    /// Returns the world descriptor (.wor).
    #[inline]
    pub fn wor(&self) -> &WorFile {
        &self.wor
    }

    /// Returns the numerical Map ID.
    #[inline]
    pub fn map_id(&self) -> u32 {
        self.map_id
    }

    /// Returns the raw GBK folder path bytes.
    #[inline]
    pub fn folder_raw_bytes(&self) -> &[u8] {
        &self.folder_raw_bytes
    }

    /// Returns the current streaming radius around center region (1 = 3x3, 2 = 5x5).
    #[inline]
    pub fn streaming_radius(&self) -> i32 {
        self.streaming_radius
    }

    /// Sets the streaming radius around center region (1 = 3x3, 2 = 5x5).
    pub fn set_streaming_radius(&mut self, radius: i32) {
        let r = radius.clamp(1, 3);
        if self.streaming_radius != r {
            self.streaming_radius = r;
            self.active_coords.clear();
            self.center_region = None;
        }
    }

    /// Returns the current center region coordinate, if initialized.
    #[inline]
    pub fn center_region(&self) -> Option<RegionCoord> {
        self.center_region
    }

    /// Returns the slice of active region coordinates (up to 9 regions).
    #[inline]
    pub fn active_coords(&self) -> &[RegionCoord] {
        &self.active_coords
    }

    /// Returns the total number of regions currently cached in memory.
    #[inline]
    pub fn loaded_count(&self) -> usize {
        self.cache.len()
    }

    /// Returns the configured maximum cache capacity.
    #[inline]
    pub fn max_cache_capacity(&self) -> usize {
        self.max_cache_capacity
    }

    /// Sets the maximum cache capacity.
    #[inline]
    pub fn set_max_cache_capacity(&mut self, capacity: usize) {
        self.max_cache_capacity = capacity;
    }

    /// Clears all loaded regions from cache and resets active coordinates.
    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.active_coords.clear();
        self.center_region = None;
    }

    /// Inserts a region directly into the cache (for testing/mocking).
    pub fn insert_region_for_testing(&mut self, region: RegionData) {
        self.cache.insert(region.coord, region);
    }

    /// Updates the grid focus to the given World Map Pixel Space position.
    ///
    /// Determines the new 3x3 active region window, loads newly entered regions
    /// from VFS, and evicts stale regions if cache capacity is exceeded.
    pub fn update_focus(
        &mut self,
        vfs: &VirtualFileSystem,
        focus_mps: WorldMpsCoord,
    ) -> Result<RegionUpdateDiff, RenderError> {
        let cell_coord = mps_to_map(focus_mps);
        let new_center = cell_coord.region;

        // If center region hasn't changed and grid is populated, no update needed
        if self.center_region == Some(new_center) && !self.active_coords.is_empty() {
            return Ok(RegionUpdateDiff::default());
        }

        // Generate region coordinates around new center (clamped by WorFile bounds)
        let r = self.streaming_radius;
        let capacity = ((2 * r + 1) * (2 * r + 1)) as usize;
        let mut new_active = Vec::with_capacity(capacity);
        for dy in -r..=r {
            for dx in -r..=r {
                let coord = RegionCoord::new(new_center.rx + dx, new_center.ry + dy);
                if self.wor.contains_region(coord) {
                    new_active.push(coord);
                }
            }
        }

        // Sort in 2.5D Isometric back-to-front rendering order:
        // row by row (ry ascending), then column by column (rx ascending)
        new_active.sort_by(|a, b| a.ry.cmp(&b.ry).then_with(|| a.rx.cmp(&b.rx)));

        let entered: Vec<RegionCoord> = new_active
            .iter()
            .filter(|c| !self.active_coords.contains(c))
            .copied()
            .collect();

        let exited: Vec<RegionCoord> = self
            .active_coords
            .iter()
            .filter(|c| !new_active.contains(c))
            .copied()
            .collect();

        // Load any newly entered regions that are not yet cached
        for &coord in &entered {
            if !self.cache.contains_key(&coord) {
                let region_data = self.load_region_from_vfs(vfs, coord)?;
                self.cache.insert(coord, region_data);
            }
        }

        self.center_region = Some(new_center);
        self.active_coords = new_active;

        // Evict distant inactive regions if cache capacity is exceeded
        if self.cache.len() > self.max_cache_capacity {
            let inactive: Vec<RegionCoord> = self
                .cache
                .keys()
                .filter(|k| !self.active_coords.contains(k))
                .copied()
                .collect();

            for k in inactive {
                if self.cache.len() <= self.max_cache_capacity {
                    break;
                }
                self.cache.remove(&k);
            }
        }

        Ok(RegionUpdateDiff { entered, exited })
    }

    /// Loads a single region file from VFS.
    ///
    /// If the region file does not exist in PAK (empty border area), creates an empty `RegionData`.
    pub fn load_region_from_vfs(
        &self,
        vfs: &VirtualFileSystem,
        coord: RegionCoord,
    ) -> Result<RegionData, RenderError> {
        let mut path = Vec::with_capacity(32 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        let sub = format!("\\v_{:03}\\{:03}_Region_C.dat", coord.ry, coord.rx);
        path.extend_from_slice(sub.as_bytes());

        let hash = hash_bytes(&path);
        match vfs.read_file_by_hash(hash) {
            Ok(bytes) => RegionData::parse(coord, &bytes),
            Err(VfsError::FileNotFound(_)) => Ok(RegionData::empty(coord)),
            Err(e) => Err(RenderError::Vfs(e)),
        }
    }

    /// Iterates active regions in back-to-front rendering order (`ry` asc, then `rx` asc).
    pub fn active_regions(&self) -> impl Iterator<Item = &RegionData> {
        self.active_coords.iter().filter_map(|c| self.cache.get(c))
    }

    /// Looks up a loaded region by coordinate.
    #[inline]
    pub fn get_region(&self, coord: RegionCoord) -> Option<&RegionData> {
        self.cache.get(&coord)
    }

    /// Queries the obstacle flag for a continuous World Map Pixel Space coordinate.
    ///
    /// Returns `ObstacleKind::Normal` for coordinates outside map bounds or unloaded regions.
    pub fn get_obstacle_at_mps(&self, mps: WorldMpsCoord) -> ObstacleKind {
        let cell_coord = mps_to_map(mps);
        if !self.wor.contains_region(cell_coord.region) {
            return ObstacleKind::Normal;
        }

        match self.cache.get(&cell_coord.region) {
            Some(region) => {
                let off_x = cell_coord.dx_fixed >> SUBCELL_FIXED_SHIFT;
                let off_y = cell_coord.dy_fixed >> SUBCELL_FIXED_SHIFT;
                region.get_obstacle_at_subcell(
                    cell_coord.cell_x as usize,
                    cell_coord.cell_y as usize,
                    off_x,
                    off_y,
                )
            }
            None => ObstacleKind::Normal,
        }
    }

    /// Queries the raw integer obstacle value for a continuous World Map Pixel Space coordinate.
    ///
    /// Returns `1` (`ObstacleKind::Normal`) for coordinates outside map bounds.
    pub fn get_raw_obstacle_at_mps(&self, mps: WorldMpsCoord) -> i32 {
        let cell_coord = mps_to_map(mps);
        if !self.wor.contains_region(cell_coord.region) {
            return 1;
        }

        match self.cache.get(&cell_coord.region) {
            Some(region) => {
                region.get_raw_obstacle(cell_coord.cell_x as usize, cell_coord.cell_y as usize)
            }
            None => 1,
        }
    }

    /// Queries any trap script ID triggered at the continuous World Map Pixel Space coordinate.
    pub fn get_trap_at_mps(&self, mps: WorldMpsCoord) -> Option<u32> {
        let cell_coord = mps_to_map(mps);
        if !self.wor.contains_region(cell_coord.region) {
            return None;
        }

        self.cache
            .get(&cell_coord.region)
            .and_then(|r| r.get_trap(cell_coord.cell_x as u8, cell_coord.cell_y as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wor() -> WorFile {
        WorFile {
            rect_left: 76,
            rect_top: 85,
            rect_right: 105,
            rect_bottom: 102,
            is_indoor: false,
            ambient_color: [255, 255, 255, 255],
            wind_speed: [0.0, 0.0, 0.0],
        }
    }

    #[test]
    fn test_active_grid_clamping_at_corners() {
        let wor = sample_wor();
        let grid = ActiveRegionGrid::with_wor(100, b"test".to_vec(), wor);

        // Position at top-left corner: region (76, 85)
        let corner_mps = WorldMpsCoord::new(76 * 512 + 10, 85 * 1024 + 10, 0);
        let cell = mps_to_map(corner_mps);
        assert_eq!(cell.region, RegionCoord::new(76, 85));

        // Center at corner (76, 85) should only have 4 active regions:
        // (76, 85), (77, 85), (76, 86), (77, 86)
        let mut new_active = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = RegionCoord::new(76 + dx, 85 + dy);
                if grid.wor().contains_region(c) {
                    new_active.push(c);
                }
            }
        }
        assert_eq!(new_active.len(), 4);
        assert!(new_active.contains(&RegionCoord::new(76, 85)));
        assert!(new_active.contains(&RegionCoord::new(77, 85)));
        assert!(new_active.contains(&RegionCoord::new(76, 86)));
        assert!(new_active.contains(&RegionCoord::new(77, 86)));
    }

    #[test]
    fn test_obstacle_outside_world_is_full() {
        let wor = sample_wor();
        let grid = ActiveRegionGrid::with_wor(100, b"test".to_vec(), wor);

        // Out of bounds MPS: region 50, 50
        let outside_mps = WorldMpsCoord::new(50 * 512, 50 * 1024, 0);
        assert_eq!(grid.get_obstacle_at_mps(outside_mps), ObstacleKind::Normal);
        assert_eq!(grid.get_raw_obstacle_at_mps(outside_mps), 1);
        assert_eq!(grid.get_trap_at_mps(outside_mps), None);
    }

    #[test]
    fn test_obstacle_at_mps_subcell_left_top_triangle() {
        let wor = sample_wor();
        let mut grid = ActiveRegionGrid::with_wor(100, b"test".to_vec(), wor);
        let coord = RegionCoord::new(80, 86);
        let mut region = RegionData::empty(coord);
        region.is_empty = false;
        region.obstacles[0][0] = 0x21; // LeftTop + Normal
        grid.insert_region_for_testing(region);

        let base_x = 80 * 512;
        let base_y = 86 * 1024;
        // Blocked half: (0, 0) -> 0 + 0 <= 32
        assert_eq!(
            grid.get_obstacle_at_mps(WorldMpsCoord::new(base_x, base_y, 0)),
            ObstacleKind::Normal
        );
        // Open half: (31, 31) -> 31 + 31 > 32
        assert_eq!(
            grid.get_obstacle_at_mps(WorldMpsCoord::new(base_x + 31, base_y + 31, 0)),
            ObstacleKind::None
        );
    }

    #[test]
    fn test_back_to_front_sorting() {
        let mut coords = vec![
            RegionCoord::new(91, 93),
            RegionCoord::new(89, 91),
            RegionCoord::new(90, 92),
            RegionCoord::new(91, 91),
            RegionCoord::new(89, 93),
            RegionCoord::new(90, 91),
            RegionCoord::new(89, 92),
            RegionCoord::new(91, 92),
            RegionCoord::new(90, 93),
        ];

        coords.sort_by(|a, b| a.ry.cmp(&b.ry).then_with(|| a.rx.cmp(&b.rx)));

        assert_eq!(coords[0], RegionCoord::new(89, 91));
        assert_eq!(coords[1], RegionCoord::new(90, 91));
        assert_eq!(coords[2], RegionCoord::new(91, 91));
        assert_eq!(coords[3], RegionCoord::new(89, 92));
        assert_eq!(coords[4], RegionCoord::new(90, 92));
        assert_eq!(coords[5], RegionCoord::new(91, 92));
        assert_eq!(coords[6], RegionCoord::new(89, 93));
        assert_eq!(coords[7], RegionCoord::new(90, 93));
        assert_eq!(coords[8], RegionCoord::new(91, 93));
    }
}
