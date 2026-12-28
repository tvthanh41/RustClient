//! Headless runtime map loader, active region streamer, obstacle grid sync, and camera bounds clamping.
//!
//! Keeps `wgpu` out of this module so headless simulation and seam tests run without a GPU device.
//! See `docs/evidence/live-world-render-and-tick-seam.md` (§3.1, §3.2, Addendum 2026-12-06).

use jx2_nav::{ExtractedMap, MapRegionRect, ObstacleGrid};
use jx2_render::camera_controller::CameraController;
use jx2_render::coords::{mps_to_map, IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_render::map_data::{MapList, MapListEntry, WorFile};
use jx2_render::region_grid::ActiveRegionGrid;
use jx2_vfs::VirtualFileSystem;
use jx2_world::WorldState;

const MAP_LIST_VFS_PATH: &str = r"\maps\map_list.ini";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailedMapLoad {
    MissingVfs(u32),
    VfsFailure(u32),
}

#[derive(Debug, Default)]
pub struct WorldMapRuntime {
    map_list: Option<MapList>,
    map_list_attempted: bool,
    active_map_id: Option<u32>,
    region_grid: Option<ActiveRegionGrid>,
    last_region_coord: Option<RegionCoord>,
    failed_region_coord: Option<RegionCoord>,
    camera_controller: CameraController,
    map_generation: u64,
    cached_minimap_jpg_hash: Option<u32>,
    cached_minimap_lt_region: Option<(i32, i32)>,
    failed_map_load: Option<FailedMapLoad>,
}

impl WorldMapRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_map_if_changed(
        &mut self,
        vfs: Option<&VirtualFileSystem>,
        map_id: u32,
        center_mps: WorldMpsCoord,
        world: &mut WorldState,
    ) -> bool {
        if self.active_map_id == Some(map_id)
            && self.region_grid.is_some()
            && world.obstacle_grid.is_some()
        {
            return false;
        }

        let Some(vfs) = vfs else {
            self.reset_active_map(world);
            if self.failed_map_load != Some(FailedMapLoad::MissingVfs(map_id)) {
                tracing::warn!(
                    map_id,
                    "WorldMapRuntime: VFS unavailable; running without map/obstacle grid"
                );
                self.failed_map_load = Some(FailedMapLoad::MissingVfs(map_id));
            }
            return false;
        };

        if self.active_map_id == Some(map_id) {
            if let Some(grid) = self.region_grid.as_mut() {
                let clamped = clamp_mps_to_wor(grid.wor(), center_mps);
                if let Err(err) = grid.update_focus(vfs, clamped) {
                    self.reset_active_map(world);
                    if self.failed_map_load != Some(FailedMapLoad::VfsFailure(map_id)) {
                        tracing::warn!(
                            map_id,
                            %err,
                            "WorldMapRuntime: failed to stream initial regions"
                        );
                        self.failed_map_load = Some(FailedMapLoad::VfsFailure(map_id));
                    }
                    return false;
                }

                let obstacle_grid = build_map_obstacle_grid(vfs, map_id, grid);
                world.set_obstacle_grid(Some(obstacle_grid));
                self.last_region_coord = Some(mps_to_map(clamped).region);
                self.failed_region_coord = None;
                self.failed_map_load = None;
                self.map_generation = self.map_generation.wrapping_add(1);
                return true;
            }
        }

        if self.failed_map_load == Some(FailedMapLoad::VfsFailure(map_id)) {
            return false;
        }

        if !self.map_list_attempted {
            self.map_list_attempted = true;
            match vfs.read_file(MAP_LIST_VFS_PATH) {
                Ok(raw) => match MapList::parse(&raw) {
                    Ok(list) => self.map_list = Some(list),
                    Err(err) => {
                        tracing::warn!(
                            path = MAP_LIST_VFS_PATH,
                            %err,
                            "WorldMapRuntime: failed to parse map_list.ini"
                        );
                    }
                },
                Err(err) => {
                    tracing::warn!(
                        path = MAP_LIST_VFS_PATH,
                        %err,
                        "WorldMapRuntime: failed to read map_list.ini"
                    );
                }
            }
        }

        let Some(entry) = self.map_list.as_ref().and_then(|list| list.get(map_id)) else {
            self.reset_active_map(world);
            if self.failed_map_load != Some(FailedMapLoad::VfsFailure(map_id)) {
                tracing::warn!(
                    map_id,
                    "WorldMapRuntime: map_id missing from map_list.ini; running without obstacle grid"
                );
                self.failed_map_load = Some(FailedMapLoad::VfsFailure(map_id));
            }
            return false;
        };

        let minimap_jpg_hash = compute_minimap_jpg_hash(entry);
        let minimap_lt_region = load_minimap_lt_region(vfs, entry);

        let mut grid = match ActiveRegionGrid::open_map(vfs, entry) {
            Ok(grid) => grid,
            Err(err) => {
                self.reset_active_map(world);
                if self.failed_map_load != Some(FailedMapLoad::VfsFailure(map_id)) {
                    tracing::warn!(
                        map_id,
                        %err,
                        "WorldMapRuntime: failed to open map .wor descriptor"
                    );
                    self.failed_map_load = Some(FailedMapLoad::VfsFailure(map_id));
                }
                return false;
            }
        };

        let radius = if grid.wor().region_width() > 3 || grid.wor().region_height() > 3 {
            3
        } else {
            1
        };
        grid.set_streaming_radius(radius);

        let clamped = clamp_mps_to_wor(grid.wor(), center_mps);
        if let Err(err) = grid.update_focus(vfs, clamped) {
            self.reset_active_map(world);
            if self.failed_map_load != Some(FailedMapLoad::VfsFailure(map_id)) {
                tracing::warn!(
                    map_id,
                    %err,
                    "WorldMapRuntime: failed to stream initial regions"
                );
                self.failed_map_load = Some(FailedMapLoad::VfsFailure(map_id));
            }
            return false;
        }

        let obstacle_grid = build_map_obstacle_grid(vfs, map_id, &grid);
        world.set_obstacle_grid(Some(obstacle_grid));

        self.active_map_id = Some(map_id);
        self.cached_minimap_jpg_hash = minimap_jpg_hash;
        self.cached_minimap_lt_region = minimap_lt_region;
        self.last_region_coord = Some(mps_to_map(clamped).region);
        self.failed_region_coord = None;
        self.region_grid = Some(grid);
        self.failed_map_load = None;
        self.map_generation = self.map_generation.wrapping_add(1);
        true
    }

    pub fn update_focus_regions(
        &mut self,
        vfs: Option<&VirtualFileSystem>,
        player_mps: WorldMpsCoord,
        world: &mut WorldState,
    ) -> bool {
        let (Some(vfs), Some(grid)) = (vfs, self.region_grid.as_mut()) else {
            return false;
        };

        let clamped = clamp_mps_to_wor(grid.wor(), player_mps);
        let current_region = mps_to_map(clamped).region;
        if self.last_region_coord == Some(current_region)
            || self.failed_region_coord == Some(current_region)
        {
            return false;
        }

        match grid.update_focus(vfs, clamped) {
            Ok(diff) => {
                self.last_region_coord = Some(current_region);
                self.failed_region_coord = None;
                let changed = !diff.entered.is_empty() || !diff.exited.is_empty();
                if changed || world.obstacle_grid.is_none() {
                    let wor_bounds = MapRegionRect::from_wor(grid.wor());
                    match world.obstacle_grid {
                        Some(ref mut existing) if existing.bounds() == Some(wor_bounds) => {
                            // Preserve full-map walkability outside the active 7x7 window while overlaying newly streamed regions.
                            for region in grid.active_regions() {
                                existing.overlay_region(region);
                            }
                        }
                        _ => {
                            let obstacle_grid = self
                                .active_map_id
                                .map(|map_id| build_map_obstacle_grid(vfs, map_id, grid))
                                .unwrap_or_else(|| ObstacleGrid::from_active_region_grid(grid));
                            world.set_obstacle_grid(Some(obstacle_grid));
                        }
                    }
                }
                if changed {
                    self.map_generation = self.map_generation.wrapping_add(1);
                }
                changed
            }
            Err(err) => {
                self.failed_region_coord = Some(current_region);
                tracing::warn!(
                    rx = current_region.rx,
                    ry = current_region.ry,
                    %err,
                    "WorldMapRuntime: failed to update focus regions"
                );
                false
            }
        }
    }

    pub fn sync_camera(
        &mut self,
        camera: &mut IsometricCamera,
        focus_mps: (f32, f32),
        focus_z: i32,
    ) {
        let target = WorldMpsCoord::new(
            focus_mps.0.round() as i32,
            focus_mps.1.round() as i32,
            focus_z,
        );
        self.camera_controller.set_follow_target(target);

        let clamped = if let Some(grid) = self.region_grid.as_ref() {
            clamp_mps_to_wor(grid.wor(), target)
        } else {
            target
        };

        camera.look_at(clamped.x, clamped.y, None);
        camera.focus_z = focus_z;
    }

    #[inline]
    pub const fn active_map_id(&self) -> Option<u32> {
        self.active_map_id
    }

    #[inline]
    pub fn has_failed_vfs_load(&self, map_id: u32) -> bool {
        self.failed_map_load == Some(FailedMapLoad::VfsFailure(map_id))
    }

    #[inline]
    pub fn active_map_entry(&self) -> Option<&MapListEntry> {
        let map_id = self.active_map_id?;
        self.map_list.as_ref()?.get(map_id)
    }

    #[inline]
    pub fn active_wor(&self) -> Option<&WorFile> {
        self.region_grid.as_ref().map(ActiveRegionGrid::wor)
    }

    #[inline]
    pub const fn minimap_jpg_hash(&self) -> Option<u32> {
        self.cached_minimap_jpg_hash
    }

    #[inline]
    pub const fn minimap_lt_region(&self) -> Option<(i32, i32)> {
        self.cached_minimap_lt_region
    }

    #[inline]
    pub fn region_grid(&self) -> Option<&ActiveRegionGrid> {
        self.region_grid.as_ref()
    }

    #[inline]
    pub const fn map_generation(&self) -> u64 {
        self.map_generation
    }

    #[inline]
    pub fn camera_controller_mut(&mut self) -> &mut CameraController {
        &mut self.camera_controller
    }

    pub fn clear(&mut self) {
        let had_active_map = self.active_map_id.is_some() || self.region_grid.is_some();
        self.map_list = None;
        self.map_list_attempted = false;
        self.active_map_id = None;
        self.cached_minimap_jpg_hash = None;
        self.cached_minimap_lt_region = None;
        self.region_grid = None;
        self.last_region_coord = None;
        self.failed_region_coord = None;
        self.failed_map_load = None;
        self.camera_controller = CameraController::default();
        if had_active_map {
            self.map_generation = self.map_generation.wrapping_add(1);
        }
    }

    fn reset_active_map(&mut self, world: &mut WorldState) {
        let had_active_map = self.active_map_id.is_some() || self.region_grid.is_some();
        self.active_map_id = None;
        self.cached_minimap_jpg_hash = None;
        self.cached_minimap_lt_region = None;
        self.region_grid = None;
        self.last_region_coord = None;
        self.failed_region_coord = None;
        world.set_obstacle_grid(None);
        if had_active_map {
            self.map_generation = self.map_generation.wrapping_add(1);
        }
    }
}

fn build_map_obstacle_grid(
    vfs: &VirtualFileSystem,
    map_id: u32,
    grid: &ActiveRegionGrid,
) -> ObstacleGrid {
    let extracted_path = format!(r"\maps\extracted_maps\Extracted_Map_{map_id}.map");
    if let Ok(bytes) = vfs.read_file(&extracted_path) {
        match ExtractedMap::parse(&bytes) {
            Ok(extracted) => {
                let wor_bounds = MapRegionRect::from_wor(grid.wor());
                if extracted.bounds == wor_bounds {
                    // Overlay active Region_C.dat detail on top of full-map Extracted_Map walkability.
                    // See docs/evidence/minimap-input-and-fullmap-automove.md
                    let mut obstacle_grid = ObstacleGrid::from_extracted_map(&extracted);
                    for region in grid.active_regions() {
                        obstacle_grid.overlay_region(region);
                    }
                    return obstacle_grid;
                }
                tracing::warn!(
                    map_id,
                    path = %extracted_path,
                    extracted_bounds = ?extracted.bounds,
                    wor_bounds = ?wor_bounds,
                    "WorldMapRuntime: Extracted_Map bounds differ from .wor rect; falling back to active regions"
                );
            }
            Err(err) => {
                tracing::warn!(
                    map_id,
                    path = %extracted_path,
                    %err,
                    "WorldMapRuntime: failed to parse Extracted_Map; falling back to active regions"
                );
            }
        }
    }
    ObstacleGrid::from_active_region_grid(grid)
}

fn compute_minimap_jpg_hash(entry: &MapListEntry) -> Option<u32> {
    if entry.folder_raw_bytes.is_empty() {
        return None;
    }
    let mut path = Vec::with_capacity(14 + entry.folder_raw_bytes.len());
    path.extend_from_slice(b"\\maps\\");
    path.extend_from_slice(&entry.folder_raw_bytes);
    path.extend_from_slice(b"24.jpg");
    Some(jx2_vfs::hash_bytes(&path))
}

fn load_minimap_lt_region(vfs: &VirtualFileSystem, entry: &MapListEntry) -> Option<(i32, i32)> {
    if entry.folder_raw_bytes.is_empty() {
        return None;
    }
    let bytes = vfs
        .read_file_by_hash(jx2_vfs::hash_bytes(&entry.ini_file_path_bytes()))
        .ok()?;
    jx2_render::map_data::parse_map_lt_region_index(&bytes)
}

fn clamp_mps_to_wor(wor: &WorFile, mps: WorldMpsCoord) -> WorldMpsCoord {
    CameraController::clamp_to_wor_bounds(mps, wor)
}
