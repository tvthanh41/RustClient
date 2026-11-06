//! Camera controller with world boundary clamping and screen-to-world picking.
//!
//! In Kingsoft's client (`represent3.dll` `LookAt` `VA 0x10029d30` and `ViewPortCoordToSpaceCoord` `VA 0x1002a2f0`),
//! mouse clicks are transformed to world coordinates to query obstacle flags and trigger walking/pathfinding.
//!
//! `CameraController` manages camera modes (following target player or free panning),
//! ensures the camera viewport is clamped within map boundaries defined in `WorFile`,
//! and provides raycasting queries (`MapPickResult`) to determine whether a clicked tile is walkable.

use crate::coords::{
    mps_to_map, IsometricCamera, MapCellCoord, ScreenCoord, WorldMpsCoord,
    DEFAULT_CAMERA_ZOOM,
};
use crate::map_data::{ObstacleKind, WorFile};
use crate::region_grid::ActiveRegionGrid;

/// Minimum zoom level in fixed-point representation (`2500` = ~0.41x zoom).
pub const MIN_ZOOM: i32 = 2500;
/// Maximum zoom level in fixed-point representation (`10000` = ~1.66x zoom).
pub const MAX_ZOOM: i32 = 10000;

/// Result of picking a 2D screen coordinate onto the 2.5D isometric map terrain.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPickResult {
    /// Original screen click coordinate.
    pub screen: ScreenCoord,
    /// Projected World Map Pixel Space coordinate on the ground (`z = 0`).
    pub world_mps: WorldMpsCoord,
    /// Decoded cell and subcell coordinate.
    pub map_cell: MapCellCoord,
    /// Obstacle classification at the picked cell.
    pub obstacle: ObstacleKind,
    /// Script ID of any trap trigger at the picked cell, or 0.
    pub trap_script_id: u32,
    /// `true` if the picked cell is in-bounds and walkable (`ObstacleKind::None`).
    pub is_walkable: bool,
}

/// Operational mode of the camera controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraMode {
    /// Camera tracks a dynamic target (e.g. main character position).
    FollowTarget {
        /// Target World MPS coordinate.
        target_mps: WorldMpsCoord,
    },
    /// Free-panning camera for map exploration or developer inspection.
    FreePan {
        /// Panning speed in World MPS units per second.
        speed_mps_per_sec: f32,
    },
}

/// Dynamic camera controller managing tracking, panning, zoom, and boundary clamping.
#[derive(Debug, Clone)]
pub struct CameraController {
    mode: CameraMode,
    min_zoom: i32,
    max_zoom: i32,
}

impl Default for CameraController {
    fn default() -> Self {
        Self {
            mode: CameraMode::FreePan {
                speed_mps_per_sec: 500.0,
            },
            min_zoom: MIN_ZOOM,
            max_zoom: MAX_ZOOM,
        }
    }
}

impl CameraController {
    /// Creates a camera controller with the specified mode and standard zoom limits.
    pub fn new(mode: CameraMode) -> Self {
        Self {
            mode,
            min_zoom: MIN_ZOOM,
            max_zoom: MAX_ZOOM,
        }
    }

    /// Current operational mode of the camera.
    #[inline]
    pub const fn mode(&self) -> CameraMode {
        self.mode
    }

    /// Sets the camera to track a target coordinate.
    #[inline]
    pub fn set_follow_target(&mut self, target_mps: WorldMpsCoord) {
        self.mode = CameraMode::FollowTarget { target_mps };
    }

    /// Sets the camera to free-panning mode.
    #[inline]
    pub fn set_free_pan(&mut self, speed_mps_per_sec: f32) {
        self.mode = CameraMode::FreePan { speed_mps_per_sec };
    }

    /// Zooms in by the given delta (clamped to `max_zoom`).
    pub fn zoom_in(&mut self, camera: &mut IsometricCamera, delta_zoom: i32) {
        let new_zoom = (camera.zoom + delta_zoom).min(self.max_zoom);
        camera.set_zoom(new_zoom);
    }

    /// Zooms out by the given delta (clamped to `min_zoom`).
    pub fn zoom_out(&mut self, camera: &mut IsometricCamera, delta_zoom: i32) {
        let new_zoom = (camera.zoom - delta_zoom).max(self.min_zoom);
        camera.set_zoom(new_zoom);
    }

    /// Sets an explicit zoom level clamped to valid bounds.
    pub fn set_zoom(&mut self, camera: &mut IsometricCamera, zoom: i32) {
        let clamped = zoom.clamp(self.min_zoom, self.max_zoom);
        camera.set_zoom(clamped);
    }

    /// Resets camera zoom to the Kingsoft default (`DEFAULT_CAMERA_ZOOM = 6000`).
    #[inline]
    pub fn reset_zoom(&mut self, camera: &mut IsometricCamera) {
        camera.set_zoom(DEFAULT_CAMERA_ZOOM);
    }

    /// Pans the camera by a 2D screen pixel offset (e.g. from mouse dragging).
    pub fn pan_by_screen_delta(
        &mut self,
        camera: &mut IsometricCamera,
        wor: &WorFile,
        delta_screen_x: f32,
        delta_screen_y: f32,
    ) {
        let scale = camera.zoom_scale();
        if scale.abs() < 1e-6 {
            return;
        }

        let delta_mps_x = (delta_screen_x / scale).round() as i32;
        let delta_mps_y = ((delta_screen_y * 2.0) / scale).round() as i32;

        let new_focus_x = camera.focus_x - delta_mps_x;
        let new_focus_y = camera.focus_y - delta_mps_y;

        let clamped = Self::clamp_to_wor_bounds(WorldMpsCoord::new(new_focus_x, new_focus_y, camera.focus_z), wor);
        camera.look_at(clamped.x, clamped.y, None);
    }

    /// Updates the camera focus based on the current mode and clamps to map bounds.
    pub fn update(&mut self, camera: &mut IsometricCamera, wor: &WorFile, _dt: f32) {
        match self.mode {
            CameraMode::FollowTarget { target_mps } => {
                let clamped = Self::clamp_to_wor_bounds(target_mps, wor);
                camera.look_at(clamped.x, clamped.y, None);
            }
            CameraMode::FreePan { .. } => {
                let current = WorldMpsCoord::new(camera.focus_x, camera.focus_y, camera.focus_z);
                let clamped = Self::clamp_to_wor_bounds(current, wor);
                if clamped.x != camera.focus_x || clamped.y != camera.focus_y {
                    camera.look_at(clamped.x, clamped.y, None);
                }
            }
        }
    }

    /// Clamps an MPS coordinate within the geographic boundaries defined in `WorFile::rect`.
    pub fn clamp_to_wor_bounds(mps: WorldMpsCoord, wor: &WorFile) -> WorldMpsCoord {
        if wor.rect_right < wor.rect_left || wor.rect_bottom < wor.rect_top {
            return mps;
        }

        let min_x = wor.rect_left * 512;
        let max_x = (wor.rect_right + 1) * 512 - 1;

        let min_y = wor.rect_top * 1024;
        let max_y = (wor.rect_bottom + 1) * 1024 - 1;

        WorldMpsCoord::new(
            mps.x.clamp(min_x, max_x),
            mps.y.clamp(min_y, max_y),
            mps.z,
        )
    }

    /// Picks a screen coordinate, converting it to world space and querying terrain walkable state.
    pub fn pick_screen_point(
        camera: &IsometricCamera,
        grid: &ActiveRegionGrid,
        screen: ScreenCoord,
    ) -> MapPickResult {
        let world_mps = camera.screen_to_world(screen, 0);
        let map_cell = mps_to_map(world_mps);
        let obstacle = grid.get_obstacle_at_mps(world_mps);
        let trap_script_id = grid.get_trap_at_mps(world_mps).unwrap_or(0);

        let is_walkable = grid.wor().contains_region(map_cell.region) && obstacle == ObstacleKind::None;

        MapPickResult {
            screen,
            world_mps,
            map_cell,
            obstacle,
            trap_script_id,
            is_walkable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_wor() -> WorFile {
        WorFile {
            rect_left: 76,
            rect_top: 85,
            rect_right: 105,
            rect_bottom: 102,
            is_indoor: false,
            ambient_color: [255; 4],
            wind_speed: [0.0; 3],
        }
    }

    #[test]
    fn test_clamp_to_wor_bounds() {
        let wor = dummy_wor();
        let min_x = 76 * 512;
        let max_x = 106 * 512 - 1;
        let min_y = 85 * 1024;
        let max_y = 103 * 1024 - 1;

        // Inside bounds
        let p_in = WorldMpsCoord::new(80 * 512, 90 * 1024, 0);
        assert_eq!(CameraController::clamp_to_wor_bounds(p_in, &wor), p_in);

        // Outside bounds - left/top
        let p_out_lt = WorldMpsCoord::new(100, 100, 0);
        let clamped_lt = CameraController::clamp_to_wor_bounds(p_out_lt, &wor);
        assert_eq!(clamped_lt.x, min_x);
        assert_eq!(clamped_lt.y, min_y);

        // Outside bounds - right/bottom
        let p_out_rb = WorldMpsCoord::new(200 * 512, 200 * 1024, 0);
        let clamped_rb = CameraController::clamp_to_wor_bounds(p_out_rb, &wor);
        assert_eq!(clamped_rb.x, max_x);
        assert_eq!(clamped_rb.y, max_y);
    }

    #[test]
    fn test_zoom_limits() {
        let mut camera = IsometricCamera::new(800, 600);
        let mut controller = CameraController::default();

        assert_eq!(camera.zoom, DEFAULT_CAMERA_ZOOM);

        // Zoom out beyond minimum
        controller.zoom_out(&mut camera, 10000);
        assert_eq!(camera.zoom, MIN_ZOOM);

        // Zoom in beyond maximum
        controller.zoom_in(&mut camera, 20000);
        assert_eq!(camera.zoom, MAX_ZOOM);

        // Reset
        controller.reset_zoom(&mut camera);
        assert_eq!(camera.zoom, DEFAULT_CAMERA_ZOOM);
    }

    #[test]
    fn test_camera_follow_target_update() {
        let wor = dummy_wor();
        let mut camera = IsometricCamera::new(800, 600);
        let target = WorldMpsCoord::new(80 * 512 + 100, 90 * 1024 + 200, 0);

        let mut controller = CameraController::new(CameraMode::FollowTarget { target_mps: target });
        controller.update(&mut camera, &wor, 0.016);

        assert_eq!(camera.focus_x, target.x);
        assert_eq!(camera.focus_y, target.y);
    }
}
