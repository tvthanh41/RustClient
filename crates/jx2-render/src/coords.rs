//! 2.5D Isometric World & Screen Coordinate Math Engine.
//!
//! Reconstructs the exact coordinate transformation formulas from Kingsoft's JX2 (2021):
//! - Region / Cell / Sub-cell mapping from `SO2GameSvrD_unpacked.bin`:
//!   - `KRegion::Init` (`VA 0x006cde00`)
//!   - `KSubWorld::Map2Mps` (`VA 0x006d99d0`)
//!   - `KSubWorld::Mps2Map` (`VA 0x006d9ade`)
//! - Isometric 2.5D projection & Camera Viewport from `represent3.dll`:
//!   - `LookAt` (`VA 0x10029d30`)
//!   - `ViewPortCoordToSpaceCoord` (`VA 0x1002a2f0`)

/// Width of each Region in cells (16 cells along X axis).
pub const REGION_CELL_WIDTH: i32 = 16;

/// Height of each Region in cells (32 cells along Y axis).
pub const REGION_CELL_HEIGHT: i32 = 32;

/// Size of each Cell in Map Pixel Space (32 x 32 MPS, `1 << 5`).
pub const CELL_MPS_SIZE: i32 = 32;

/// Width of each Region in Map Pixel Space (512 MPS = 16 * 32, `1 << 9`).
pub const REGION_MPS_WIDTH: i32 = REGION_CELL_WIDTH * CELL_MPS_SIZE;

/// Height of each Region in Map Pixel Space (1024 MPS = 32 * 32, `1 << 10`).
pub const REGION_MPS_HEIGHT: i32 = REGION_CELL_HEIGHT * CELL_MPS_SIZE;

/// Fixed-point bit shift for sub-cell intra-cell precision (`Q22.10`, 1024 units = 1 MPS).
pub const SUBCELL_FIXED_SHIFT: i32 = 10;

/// Number of sub-cell fixed-point units per 1 MPS (`1 << 10 = 1024`).
pub const SUBCELL_FIXED_SCALE: i32 = 1 << SUBCELL_FIXED_SHIFT;

/// Vertical camera LookAt focus offset in pixels (`VA 0x10029d42`: `sub eax, 0x50 = 80`).
///
/// Bcompensates for the bottom HUD / skill bar / hotbar overlay in the classic client.
pub const LOOKAT_Y_OFFSET: i32 = 80;

/// Default camera zoom value (`VA 0x1006d75d`: `0x1770 = 6000`).
pub const DEFAULT_CAMERA_ZOOM: i32 = 6000;

/// Base subtraction offset for camera zoom (`VA 0x1002a2ff`: `0x3e8 = 1000`).
pub const BASE_ZOOM_OFFSET: i32 = 1000;

/// Divisor for camera zoom scale factor (`VA 0x1011d508`: `4500.0`).
pub const BASE_ZOOM_DIVISOR: f32 = 4500.0;

/// Numerator factor for vertical elevation projection (`VA 0x1002a43f`: `imul edx, 0x377 = 887`).
pub const Z_ELEVATION_FACTOR: i32 = 887;

/// Bit shift divisor for vertical elevation projection (`VA 0x1002a44b`: `sar edx, 9 = 512`).
///
/// Note: `887 / 512 = 1.732421875 ≈ √3`.
pub const Z_ELEVATION_SHIFT: i32 = 9;

/// Screen-Y elevation scale per world-Z unit (`0.5 * 887 / 512 = 887 / 1024 ≈ 0.86621094`).
/// See `docs/evidence/overhead-nameplate-stature-height.md` (`represent3.dll 0x10029f58`, `0x1002a442`).
pub const Z_ELEVATION_SCREEN_FACTOR: f32 =
    Z_ELEVATION_FACTOR as f32 / (1 << (Z_ELEVATION_SHIFT + 1)) as f32;

/// 2D Region Coordinate identifying a `512 x 1024` MPS region on the world map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RegionCoord {
    /// Horizontal region index (column X).
    pub rx: i32,
    /// Vertical region index (row Y).
    pub ry: i32,
}

impl RegionCoord {
    /// Creates a new region coordinate.
    #[inline]
    pub const fn new(rx: i32, ry: i32) -> Self {
        Self { rx, ry }
    }

    /// Packs the region coordinate into a 32-bit Region ID (`VA 0x006cde20`).
    ///
    /// Format: `(ry << 16) | (rx & 0xFFFF)`.
    #[inline]
    pub fn region_id(&self) -> u32 {
        ((self.ry as u32) << 16) | ((self.rx as u32) & 0xFFFF)
    }

    /// Unpacks a 32-bit Region ID back into signed `(rx, ry)` coordinate.
    #[inline]
    pub fn from_region_id(id: u32) -> Self {
        let ry = (id >> 16) as i16 as i32;
        let rx = (id & 0xFFFF) as i16 as i32;
        Self { rx, ry }
    }

    /// Left boundary in Map Pixel Space (MPS): `rx * 512 = rx << 9`.
    ///
    /// Saturating: an out-of-range coordinate cannot overflow (and panic in debug builds).
    #[inline]
    pub const fn left_mps(&self) -> i32 {
        self.rx.saturating_mul(512)
    }

    /// Top boundary in Map Pixel Space (MPS): `ry * 1024 = ry << 10`.
    ///
    /// Saturating: an out-of-range coordinate cannot overflow.
    #[inline]
    pub const fn top_mps(&self) -> i32 {
        self.ry.saturating_mul(1024)
    }

    /// Computes the 8 surrounding neighbor regions matching the exact `m_nConnectRegion[8]` order
    /// from `KRegion::Init` (`VA 0x006cde55..0x006cdf23`):
    /// - `[0]`: South `(rx, ry + 1)`
    /// - `[1]`: South-West `(rx - 1, ry + 1)`
    /// - `[2]`: West `(rx - 1, ry)`
    /// - `[3]`: North-West `(rx - 1, ry - 1)`
    /// - `[4]`: North `(rx, ry - 1)`
    /// - `[5]`: North-East `(rx + 1, ry - 1)`
    /// - `[6]`: East `(rx + 1, ry)`
    /// - `[7]`: South-East `(rx + 1, ry + 1)`
    pub fn neighbors_8(&self) -> [RegionCoord; 8] {
        let rx = self.rx;
        let ry = self.ry;
        [
            RegionCoord::new(rx, ry.saturating_add(1)),
            RegionCoord::new(rx.saturating_sub(1), ry.saturating_add(1)),
            RegionCoord::new(rx.saturating_sub(1), ry),
            RegionCoord::new(rx.saturating_sub(1), ry.saturating_sub(1)),
            RegionCoord::new(rx, ry.saturating_sub(1)),
            RegionCoord::new(rx.saturating_add(1), ry.saturating_sub(1)),
            RegionCoord::new(rx.saturating_add(1), ry),
            RegionCoord::new(rx.saturating_add(1), ry.saturating_add(1)),
        ]
    }
}

/// Detailed Cell position within a Region, including intra-cell fixed-point offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MapCellCoord {
    /// Owning region coordinate.
    pub region: RegionCoord,
    /// Cell horizontal index within the region `[0..15]`.
    pub cell_x: i32,
    /// Cell vertical index within the region `[0..31]`.
    pub cell_y: i32,
    /// Sub-cell fixed-point horizontal offset `Q22.10` (`1024` units = 1 MPS).
    pub dx_fixed: i32,
    /// Sub-cell fixed-point vertical offset `Q22.10` (`1024` units = 1 MPS).
    pub dy_fixed: i32,
}

impl MapCellCoord {
    /// Creates a cell coordinate at cell origin (`dx_fixed = 0, dy_fixed = 0`).
    #[inline]
    pub const fn new(region: RegionCoord, cell_x: i32, cell_y: i32) -> Self {
        Self {
            region,
            cell_x,
            cell_y,
            dx_fixed: 0,
            dy_fixed: 0,
        }
    }

    /// Creates a cell coordinate with sub-cell fixed-point offsets.
    #[inline]
    pub const fn with_subcell(
        region: RegionCoord,
        cell_x: i32,
        cell_y: i32,
        dx_fixed: i32,
        dy_fixed: i32,
    ) -> Self {
        Self {
            region,
            cell_x,
            cell_y,
            dx_fixed,
            dy_fixed,
        }
    }
}

/// World coordinate in Map Pixel Space (MPS) with integer elevation `z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WorldMpsCoord {
    /// Map pixel space horizontal position.
    pub x: i32,
    /// Map pixel space vertical position.
    pub y: i32,
    /// Elevation along world vertical axis.
    pub z: i32,
}

impl WorldMpsCoord {
    /// Creates a world MPS coordinate with 3D elevation.
    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Creates a 2D world MPS coordinate on the ground (`z = 0`).
    #[inline]
    pub const fn new_2d(x: i32, y: i32) -> Self {
        Self { x, y, z: 0 }
    }
}

/// 2D Screen pixel coordinate in the client viewport.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScreenCoord {
    /// Horizontal screen pixel position (0 = left, +X = right).
    pub x: f32,
    /// Vertical screen pixel position (0 = top, +Y = down).
    pub y: f32,
}

impl ScreenCoord {
    /// Creates a new screen pixel coordinate.
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Converts a Region/Cell coordinate to continuous World Map Pixel Space (`KSubWorld::Map2Mps`).
///
/// Formula:
/// ```text
/// mps_x = (((rx << 4) + cell_x) << 5) + (dx_fixed >> 10)
/// mps_y = (((ry << 5) + cell_y) << 5) + (dy_fixed >> 10)
/// ```
#[inline]
pub fn map_to_mps(coord: &MapCellCoord) -> WorldMpsCoord {
    let rx = coord.region.rx;
    let ry = coord.region.ry;
    let mps_x = (((rx << 4) + coord.cell_x) << 5) + (coord.dx_fixed >> SUBCELL_FIXED_SHIFT);
    let mps_y = (((ry << 5) + coord.cell_y) << 5) + (coord.dy_fixed >> SUBCELL_FIXED_SHIFT);
    WorldMpsCoord::new(mps_x, mps_y, 0)
}

/// Converts continuous World Map Pixel Space to discrete Region/Cell coordinate (`KSubWorld::Mps2Map`).
///
/// Correctly handles negative coordinates using two's complement arithmetic right shift:
/// - Region width is `512` MPS (`>> 9`), height is `1024` MPS (`>> 10`).
/// - Cell size is `32` MPS (`>> 5`).
/// - Intra-cell remainder is encoded in `Q22.10` fixed point (`<< 10`).
#[inline]
pub fn mps_to_map(mps: WorldMpsCoord) -> MapCellCoord {
    let rx = mps.x >> 9;
    let ry = mps.y >> 10;
    let local_x = mps.x - (rx << 9);
    let local_y = mps.y - (ry << 10);

    let cell_x = local_x >> 5;
    let cell_y = local_y >> 5;

    let rem_x = local_x - (cell_x << 5);
    let rem_y = local_y - (cell_y << 5);

    let dx_fixed = rem_x << SUBCELL_FIXED_SHIFT;
    let dy_fixed = rem_y << SUBCELL_FIXED_SHIFT;

    MapCellCoord {
        region: RegionCoord::new(rx, ry),
        cell_x,
        cell_y,
        dx_fixed,
        dy_fixed,
    }
}

/// 2.5D Isometric Camera and Viewport Controller (`represent3.dll` `iRepresentShell`).
///
/// Manages the viewport projection between 3D World Map Pixel Space and 2D Screen space.
#[derive(Debug, Clone, PartialEq)]
pub struct IsometricCamera {
    /// World X focus position (MPS).
    pub focus_x: i32,
    /// World Y focus position (MPS).
    pub focus_y: i32,
    /// World Z focus elevation.
    pub focus_z: i32,
    /// Viewport width in pixels.
    pub viewport_width: u32,
    /// Viewport height in pixels.
    pub viewport_height: u32,
    /// Camera zoom factor (default 6000).
    pub zoom: i32,
}

impl IsometricCamera {
    /// Creates a camera at origin `(0, 0, 0)` with default zoom `6000`.
    pub fn new(viewport_width: u32, viewport_height: u32) -> Self {
        Self {
            focus_x: 0,
            focus_y: 0,
            focus_z: 0,
            viewport_width,
            viewport_height,
            zoom: DEFAULT_CAMERA_ZOOM,
        }
    }

    /// Creates a camera focused at `(focus_x, focus_y, 0)` with default zoom `6000`.
    pub fn with_focus(
        focus_x: i32,
        focus_y: i32,
        viewport_width: u32,
        viewport_height: u32,
    ) -> Self {
        Self {
            focus_x,
            focus_y,
            focus_z: 0,
            viewport_width,
            viewport_height,
            zoom: DEFAULT_CAMERA_ZOOM,
        }
    }

    /// Sets camera look-at position and optional zoom factor (`LookAt` VA `0x10029d30`).
    pub fn look_at(&mut self, focus_x: i32, focus_y: i32, zoom: Option<i32>) {
        self.focus_x = focus_x;
        self.focus_y = focus_y;
        if let Some(z) = zoom {
            self.zoom = z;
        }
    }

    /// Updates viewport dimensions.
    pub fn set_viewport(&mut self, width: u32, height: u32) {
        self.viewport_width = width;
        self.viewport_height = height;
    }

    /// Sets the camera zoom factor directly.
    #[inline]
    pub fn set_zoom(&mut self, zoom: i32) {
        self.zoom = zoom;
    }

    /// Computes the zoom scale multiplier (`VA 0x1002a2ff`, `0x1011d508`).
    ///
    /// Formula: `(zoom - 1000) / 4500.0`.
    /// - `zoom = 5500`: scale = `1.0`
    /// - `zoom = 6000` (default): scale = `1.1111112`
    /// - `zoom = 10000`: scale = `2.0`
    /// - `zoom = 3250`: scale = `0.5`
    #[inline]
    pub fn zoom_scale(&self) -> f32 {
        (self.zoom - BASE_ZOOM_OFFSET) as f32 / BASE_ZOOM_DIVISOR
    }

    /// Projects World Map Pixel Space coordinate to 2D Screen pixel coordinate.
    ///
    /// Employs:
    /// - 2:1 isometric vertical foreshortening (`dy * 0.5`)
    /// - Vertical LookAt camera offset `LOOKAT_Y_OFFSET = 80`
    /// - Vertical elevation projection in world-Y: `((world.z - focus_z) * 887) >> 9`
    ///   (halved with `dy` into screen-Y; see `docs/evidence/overhead-nameplate-stature-height.md`)
    /// - Viewport centering & zoom scaling
    pub fn world_to_screen(&self, world: WorldMpsCoord) -> ScreenCoord {
        let cam_x = self.focus_x;
        let cam_y = self.focus_y - LOOKAT_Y_OFFSET;

        let dx = (world.x - cam_x) as f32;
        let dy = (world.y - cam_y) as f32;
        let delta_z = world.z - self.focus_z;
        let elevation_world_y = ((delta_z * Z_ELEVATION_FACTOR) >> Z_ELEVATION_SHIFT) as f32;

        let scale = self.zoom_scale();
        let center_x = self.viewport_width as f32 * 0.5;
        let center_y = self.viewport_height as f32 * 0.5;

        let screen_x = center_x + dx * scale;
        let screen_y = center_y + ((dy - elevation_world_y) * 0.5) * scale;

        ScreenCoord::new(screen_x, screen_y)
    }

    #[inline]
    fn isometric_depth_params(&self, depth_range: f32) -> (f32, f32) {
        let cam_y = (self.focus_y - LOOKAT_Y_OFFSET) as f32;
        let depth_half = if depth_range.abs() > 0.001 {
            depth_range.abs() * 0.5
        } else {
            50000.0
        };
        let inv_depth_span = 1.0 / (2.0 * depth_half);
        (cam_y, inv_depth_span)
    }

    /// Projects `(world_y, world_z)` to NDC `depth_z` using the same isometric depth formula as
    /// `build_isometric_view_proj`.
    #[inline]
    pub fn project_isometric_depth(&self, world_y: f32, world_z: f32, depth_range: f32) -> f32 {
        let (cam_y, inv_depth_span) = self.isometric_depth_params(depth_range);
        0.5 + (cam_y - world_y - 0.5 * world_z) * inv_depth_span
    }

    /// Computes a 4x4 View-Projection matrix for rendering 3D hardware-skinned entities
    /// in the 2.5D Isometric viewport matching `world_to_screen`.
    ///
    /// The matrix is formatted in WGSL column-major layout (`[[f32; 4]; 4]` where each inner array
    /// is a column). When multiplying `view_proj * vec4(X, Y, Z, 1.0)` in WGSL, the resulting
    /// NDC coordinate maps to screen space identically to `world_to_screen(WorldMpsCoord::new(X, Y, Z))`.
    pub fn build_isometric_view_proj(&self, depth_range: f32) -> [[f32; 4]; 4] {
        let scale = self.zoom_scale();
        let w = self.viewport_width as f32;
        let h = self.viewport_height as f32;
        let cam_x = self.focus_x as f32;
        let (cam_y, inv_depth_span) = self.isometric_depth_params(depth_range);
        let focus_z = self.focus_z as f32;

        let elevation_factor = Z_ELEVATION_SCREEN_FACTOR; // 887.0 / 1024.0

        let col0 = [2.0 * scale / w, 0.0, 0.0, 0.0];
        let col1 = [0.0, -scale / h, -inv_depth_span, 0.0];
        let col2 = [
            0.0,
            2.0 * scale * elevation_factor / h,
            -0.5 * inv_depth_span,
            0.0,
        ];
        let col3 = [
            -(2.0 * scale / w) * cam_x,
            (scale / h) * cam_y - (2.0 * scale * elevation_factor / h) * focus_z,
            self.project_isometric_depth(0.0, 0.0, depth_range),
            1.0,
        ];

        [col0, col1, col2, col3]
    }

    /// Unprojects 2D Screen pixel coordinate back to World Map Pixel Space at given elevation `z`.
    ///
    /// Corresponds to `ViewPortCoordToSpaceCoord` (`VA 0x1002a2f0`).
    pub fn screen_to_world(&self, screen: ScreenCoord, z: i32) -> WorldMpsCoord {
        let cam_x = self.focus_x;
        let cam_y = self.focus_y - LOOKAT_Y_OFFSET;

        let scale = self.zoom_scale();
        let center_x = self.viewport_width as f32 * 0.5;
        let center_y = self.viewport_height as f32 * 0.5;

        let rel_x = (screen.x - center_x) / scale;
        let rel_y = (screen.y - center_y) / scale;

        let delta_z = z - self.focus_z;
        let elevation_world_y = ((delta_z * Z_ELEVATION_FACTOR) >> Z_ELEVATION_SHIFT) as f32;

        let world_x = (cam_x as f64 + rel_x as f64).round() as i32;
        let world_y = (cam_y as f64 + rel_y as f64 * 2.0 + elevation_world_y as f64).round() as i32;

        WorldMpsCoord::new(world_x, world_y, z)
    }

    /// Associated wrapper for `map_to_mps`.
    #[inline]
    pub fn map_to_mps(coord: &MapCellCoord) -> WorldMpsCoord {
        map_to_mps(coord)
    }

    /// Associated wrapper for `mps_to_map`.
    #[inline]
    pub fn mps_to_map(mps: WorldMpsCoord) -> MapCellCoord {
        mps_to_map(mps)
    }
}

/// Builds a 4x4 Direct3D row-major Model-to-World transformation matrix for a 3D entity
/// standing at `mps` with yaw angle `yaw_radians` (`0.0` = facing South / towards viewer)
/// and scale percentage `scale_pct` (e.g. `60.0` for standard character, `50.0` for NPC).
///
/// Applies uniform `(s, s, s)` scale matching `represent3.dll 0x1001ca9b..0x1001cb63`.
/// See docs/evidence/monster-model-scale-and-bone-interp-distortion.md.
pub fn build_entity_world_transform(
    mps: WorldMpsCoord,
    yaw_radians: f32,
    scale_pct: f32,
) -> [[f32; 4]; 4] {
    let s = (scale_pct / 100.0).max(0.01);
    let (sin_y, cos_y) = yaw_radians.sin_cos();

    [
        [s * cos_y, -s * sin_y, 0.0, 0.0],
        [0.0, 0.0, s, 0.0],
        [-s * sin_y, -s * cos_y, 0.0, 0.0],
        [mps.x as f32, mps.y as f32, mps.z as f32, 1.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_region_id_roundtrip_positive() {
        // Tuyền Châu: Region (80, 85)
        let rc = RegionCoord::new(80, 85);
        let id = rc.region_id();
        assert_eq!(id, 0x00550050);

        let decoded = RegionCoord::from_region_id(id);
        assert_eq!(decoded, rc);
    }

    #[test]
    fn test_region_id_roundtrip_negative() {
        let rc = RegionCoord::new(-1, -2);
        let id = rc.region_id();
        let decoded = RegionCoord::from_region_id(id);
        assert_eq!(decoded, rc);

        let rc2 = RegionCoord::new(-120, -300);
        let id2 = rc2.region_id();
        let decoded2 = RegionCoord::from_region_id(id2);
        assert_eq!(decoded2, rc2);
    }

    #[test]
    fn test_region_bounds_mps() {
        let rc = RegionCoord::new(80, 85);
        assert_eq!(rc.left_mps(), 80 * 512);
        assert_eq!(rc.top_mps(), 85 * 1024);
        assert_eq!(rc.left_mps(), 40960);
        assert_eq!(rc.top_mps(), 87040);
    }

    #[test]
    fn test_neighbors_8_order() {
        let rc = RegionCoord::new(10, 20);
        let neighbors = rc.neighbors_8();
        assert_eq!(neighbors[0], RegionCoord::new(10, 21));
        assert_eq!(neighbors[1], RegionCoord::new(9, 21));
        assert_eq!(neighbors[2], RegionCoord::new(9, 20));
        assert_eq!(neighbors[3], RegionCoord::new(9, 19));
        assert_eq!(neighbors[4], RegionCoord::new(10, 19));
        assert_eq!(neighbors[5], RegionCoord::new(11, 19));
        assert_eq!(neighbors[6], RegionCoord::new(11, 20));
        assert_eq!(neighbors[7], RegionCoord::new(11, 21));
    }

    #[test]
    fn test_map_to_mps_and_mps_to_map_exact_roundtrip() {
        // Test standard coordinates
        for rx in [-5, 0, 80, 150] {
            for ry in [-10, 0, 85, 200] {
                for cell_x in [0, 7, 15] {
                    for cell_y in [0, 15, 31] {
                        let original = MapCellCoord::new(RegionCoord::new(rx, ry), cell_x, cell_y);
                        let mps = map_to_mps(&original);
                        let restored = mps_to_map(mps);

                        assert_eq!(restored.region, original.region);
                        assert_eq!(restored.cell_x, original.cell_x);
                        assert_eq!(restored.cell_y, original.cell_y);
                        assert_eq!(restored.dx_fixed, 0);
                        assert_eq!(restored.dy_fixed, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn test_mps_to_map_with_subcell_remainder() {
        let mps = WorldMpsCoord::new(512 + 35, 1024 + 67, 0);
        let cell = mps_to_map(mps);

        assert_eq!(cell.region, RegionCoord::new(1, 1));
        assert_eq!(cell.cell_x, 1); // 35 / 32 = 1
        assert_eq!(cell.cell_y, 2); // 67 / 32 = 2
        assert_eq!(cell.dx_fixed, 3 << SUBCELL_FIXED_SHIFT); // 35 % 32 = 3
        assert_eq!(cell.dy_fixed, 3 << SUBCELL_FIXED_SHIFT); // 67 % 32 = 3

        let recon_mps = map_to_mps(&cell);
        assert_eq!(recon_mps.x, mps.x);
        assert_eq!(recon_mps.y, mps.y);
    }

    #[test]
    fn test_negative_mps_roundtrip() {
        for x in [
            -1500, -1025, -1024, -513, -512, -1, 0, 1, 511, 512, 1023, 1024,
        ] {
            for y in [
                -2500, -1025, -1024, -513, -512, -1, 0, 1, 511, 512, 1023, 1024,
            ] {
                let mps = WorldMpsCoord::new(x, y, 0);
                let cell = mps_to_map(mps);
                assert!(cell.cell_x >= 0 && cell.cell_x < REGION_CELL_WIDTH);
                assert!(cell.cell_y >= 0 && cell.cell_y < REGION_CELL_HEIGHT);
                assert!(cell.dx_fixed >= 0 && cell.dx_fixed < (32 << SUBCELL_FIXED_SHIFT));
                assert!(cell.dy_fixed >= 0 && cell.dy_fixed < (32 << SUBCELL_FIXED_SHIFT));

                let recon = map_to_mps(&cell);
                assert_eq!(recon.x, mps.x, "Failed for x={x}");
                assert_eq!(recon.y, mps.y, "Failed for y={y}");
            }
        }
    }

    #[test]
    fn test_camera_zoom_scale() {
        let mut cam = IsometricCamera::new(800, 600);

        cam.zoom = 5500;
        assert!((cam.zoom_scale() - 1.0).abs() < 1e-6);

        cam.zoom = 10000;
        assert!((cam.zoom_scale() - 2.0).abs() < 1e-6);

        cam.zoom = 3250;
        assert!((cam.zoom_scale() - 0.5).abs() < 1e-6);

        cam.zoom = DEFAULT_CAMERA_ZOOM; // 6000
        assert!((cam.zoom_scale() - (5000.0 / 4500.0)).abs() < 1e-6);
    }

    #[test]
    fn test_isometric_projection_2_to_1_ratio() {
        // A region is 512 x 1024 MPS.
        // At zoom 1.0 (zoom = 5500), it must project to a 512 x 512 pixel square!
        let mut cam = IsometricCamera::new(800, 600);
        cam.zoom = 5500; // 1.0x
        cam.look_at(0, 0, None);

        let p_top_left = WorldMpsCoord::new(0, 0, 0);
        let p_bottom_right = WorldMpsCoord::new(512, 1024, 0);

        let s1 = cam.world_to_screen(p_top_left);
        let s2 = cam.world_to_screen(p_bottom_right);

        let screen_width = s2.x - s1.x;
        let screen_height = s2.y - s1.y;

        assert_eq!(screen_width, 512.0);
        assert_eq!(screen_height, 512.0);
    }

    #[test]
    fn test_lookat_vertical_offset() {
        let mut cam = IsometricCamera::new(800, 600);
        cam.zoom = 5500; // 1.0x
        cam.look_at(1000, 2000, None);

        // The target look-at point (1000, 2000, 0)
        let s = cam.world_to_screen(WorldMpsCoord::new(1000, 2000, 0));

        // Horizontal: exactly centered at viewport_width / 2 = 400.0
        assert_eq!(s.x, 400.0);

        // Vertical: offset by LOOKAT_Y_OFFSET * 0.5 = 40.0 downwards from center (300.0 + 40.0 = 340.0)
        assert_eq!(s.y, 340.0);
    }

    #[test]
    fn test_elevation_z_shift() {
        let mut cam = IsometricCamera::new(800, 600);
        cam.zoom = 5500; // 1.0x
        cam.look_at(0, 0, None);

        let ground = cam.world_to_screen(WorldMpsCoord::new(0, 0, 0));
        let elevated = cam.world_to_screen(WorldMpsCoord::new(0, 0, 512));

        // Delta Y due to elevation: 0.5 * ((512 * 887) >> 9) = 443.5 pixels upwards.
        assert_eq!(elevated.x, ground.x);
        assert_eq!(ground.y - elevated.y, 443.5);
    }

    #[test]
    fn test_screen_to_world_z_matches_represent3() {
        let mut cam = IsometricCamera::new(800, 600);
        cam.look_at(1000, 2000, Some(5500)); // scale = 1.0
        let cam_y = cam.focus_y - LOOKAT_Y_OFFSET;

        for (screen_y, z) in [(300.0_f32, 0_i32), (350.0, 130), (240.0, 512), (310.0, -64)] {
            let world = cam.screen_to_world(ScreenCoord::new(400.0, screen_y), z);
            let rel_y = screen_y - 300.0;
            let expected_y =
                (cam_y as f64 + rel_y as f64 * 2.0 + (((z * 887) >> 9) as f64)).round() as i32;
            assert_eq!(world.x, 1000);
            assert_eq!(
                world.y, expected_y,
                "mismatch for screen_y={screen_y}, z={z}"
            );
            assert_eq!(world.z, z);
        }
    }

    #[test]
    fn test_entity_world_transform_preserves_screen_height() {
        let mut cam = IsometricCamera::new(1024, 768);
        let mps = WorldMpsCoord::new(5000, 6000, 0);

        for (zoom, scale_pct) in [(5500, 100.0_f32), (6000, 60.0), (8200, 75.0)] {
            cam.look_at(mps.x, mps.y, Some(zoom));
            let vp = cam.build_isometric_view_proj(50000.0);
            let model = build_entity_world_transform(mps, 0.0, scale_pct);

            let project_local = |local: [f32; 4]| -> (f32, f32) {
                // Direct3D row-vector convention: world = local * model.
                let mut w = [0.0_f32; 4];
                for c in 0..4 {
                    w[c] = local[0] * model[0][c]
                        + local[1] * model[1][c]
                        + local[2] * model[2][c]
                        + local[3] * model[3][c];
                }
                // WGSL column-major matrix multiplication: clip = vp * world.
                let clip_x = vp[0][0] * w[0] + vp[1][0] * w[1] + vp[2][0] * w[2] + vp[3][0] * w[3];
                let clip_y = vp[0][1] * w[0] + vp[1][1] * w[1] + vp[2][1] * w[2] + vp[3][1] * w[3];
                let screen_x = (clip_x + 1.0) * 0.5 * cam.viewport_width as f32;
                let screen_y = (1.0 - clip_y) * 0.5 * cam.viewport_height as f32;
                (screen_x, screen_y)
            };

            let (foot_x, foot_y) = project_local([0.0, 0.0, 0.0, 1.0]);
            let (head_x, head_y) = project_local([0.0, 100.0, 0.0, 1.0]);
            let expected_dy =
                -100.0 * (scale_pct / 100.0) * Z_ELEVATION_SCREEN_FACTOR * cam.zoom_scale();

            assert!((head_x - foot_x).abs() < 1e-4);
            assert!(
                ((head_y - foot_y) - expected_dy).abs() < 1e-3,
                "zoom={zoom}, scale_pct={scale_pct}: got dy={}, expected {expected_dy} (isometric cos(30°) foreshortening)",
                head_y - foot_y
            );
        }
    }

    #[test]
    fn entity_world_transform_is_uniformly_scaled_and_orthogonal() {
        let mps = WorldMpsCoord::new(5000, 6000, 128);
        let row_len = |r: [f32; 4]| (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let row_dot = |a: [f32; 4], b: [f32; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

        for scale_pct in [60.0_f32, 100.0, 0.0] {
            let s = (scale_pct / 100.0).max(0.01);
            for dir in [0_u8, 8, 16, 24, 32, 48] {
                let yaw = -(dir as f32) * (std::f32::consts::PI / 32.0);
                let m = build_entity_world_transform(mps, yaw, scale_pct);

                for (axis, row) in [m[0], m[1], m[2]].iter().enumerate() {
                    let len = row_len(*row);
                    assert!(
                        (len - s).abs() <= 1e-5,
                        "scale_pct={scale_pct}, dir={dir}, axis={axis}: row len {len} != {s}"
                    );
                }

                for (label, d) in [
                    ("r0·r1", row_dot(m[0], m[1])),
                    ("r0·r2", row_dot(m[0], m[2])),
                    ("r1·r2", row_dot(m[1], m[2])),
                ] {
                    assert!(
                        d.abs() <= 1e-5,
                        "scale_pct={scale_pct}, dir={dir}: {label} = {d} != 0.0"
                    );
                }

                let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                    - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                    + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
                let expected_det = s.powi(3);
                assert!(
                    (det - expected_det).abs() <= 1e-5,
                    "scale_pct={scale_pct}, dir={dir}: det {det} != {expected_det}"
                );
            }
        }
    }

    #[test]
    fn test_world_to_screen_and_screen_to_world_roundtrip() {
        let mut cam = IsometricCamera::new(1920, 1080);
        cam.look_at(40960, 87040, Some(DEFAULT_CAMERA_ZOOM));

        let test_cases = [
            WorldMpsCoord::new(40960, 87040, 0),
            WorldMpsCoord::new(40900, 87100, 150),
            WorldMpsCoord::new(42000, 86000, -50),
            WorldMpsCoord::new(0, 0, 0),
            WorldMpsCoord::new(-1500, -2000, 300),
            WorldMpsCoord::new(100_000, 200_000, 512),
        ];

        for world in test_cases {
            let screen = cam.world_to_screen(world);
            let restored = cam.screen_to_world(screen, world.z);

            assert!(
                (restored.x - world.x).abs() <= 1,
                "Restored X mismatch: expected {}, got {}",
                world.x,
                restored.x
            );
            assert!(
                (restored.y - world.y).abs() <= 1,
                "Restored Y mismatch: expected {}, got {}",
                world.y,
                restored.y
            );
            assert_eq!(restored.z, world.z);
        }
    }
}
