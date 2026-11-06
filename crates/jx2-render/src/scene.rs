//! High-level `WorldMapScene` facade coordinating camera, map streaming, picking, and rendering.
//!
//! Provides a unified interface for the client game loop to load maps, handle input
//! picking, step camera movement, and render terrain in a single call.

use crate::atlas::{TerrainTextureAtlas, TileAtlasKey};
use crate::camera_controller::{CameraController, CameraMode, MapPickResult};
use crate::context::GraphicsContext;
use crate::coords::{IsometricCamera, ScreenCoord, WorldMpsCoord};
use crate::error::RenderError;
use crate::map_data::MapListEntry;
use crate::region_grid::ActiveRegionGrid;
use crate::terrain::{CameraUniform, TerrainBatchBuilder, TerrainRenderer, TimeAmbientTable};
use jx2_vfs::VirtualFileSystem;

/// Central facade for an active 2.5D isometric world map scene.
pub struct WorldMapScene {
    /// Active 3x3 region grid manager.
    pub grid: ActiveRegionGrid,
    /// Isometric camera projection.
    pub camera: IsometricCamera,
    /// Camera controller managing tracking, panning, and zoom.
    pub camera_controller: CameraController,
    /// Time-of-day ambient lighting table.
    pub time_ambient: TimeAmbientTable,
    /// Current time of day in hours `[0.0 .. 24.0]`.
    pub hour_of_day: f32,
    /// GPU Texture Atlas holding ground tiles and objects.
    pub atlas: TerrainTextureAtlas,
    /// Quad batch builder with 2D frustum culling.
    pub batch_builder: TerrainBatchBuilder,
    /// Optional GPU terrain renderer (present if GraphicsContext was provided).
    pub renderer: Option<TerrainRenderer>,
}

impl WorldMapScene {
    /// Opens and initializes a full world map scene from a `MapListEntry` via VFS.
    pub fn open_map(
        vfs: &VirtualFileSystem,
        map_entry: &MapListEntry,
        viewport_w: u32,
        viewport_h: u32,
        ctx: Option<&GraphicsContext>,
        time_table: Option<TimeAmbientTable>,
    ) -> Result<Self, RenderError> {
        let mut grid = ActiveRegionGrid::open_map(vfs, map_entry)?;

        // Center camera in the middle of the world bounds
        let center_rx = (grid.wor().rect_left + grid.wor().rect_right) / 2;
        let center_ry = (grid.wor().rect_top + grid.wor().rect_bottom) / 2;
        let center_mps = WorldMpsCoord::new(center_rx * 512 + 256, center_ry * 1024 + 512, 0);

        let mut camera = IsometricCamera::new(viewport_w, viewport_h);
        camera.look_at(center_mps.x, center_mps.y, None);

        // Preload initial 9 regions surrounding the center
        grid.update_focus(vfs, center_mps)?;

        let camera_controller = CameraController::new(CameraMode::FollowTarget {
            target_mps: center_mps,
        });

        let time_ambient = time_table.unwrap_or_default();
        let hour_of_day = 12.0f32; // Default to noon (full daylight)

        let mut atlas = TerrainTextureAtlas::new(2048, 2048, ctx.map(|c| c.device()));

        // Populate Atlas with fallback tile for any default ground tiles
        let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);
        let queue = ctx.map(|c| c.queue());
        for region in grid.active_regions() {
            for tile in &region.ground_tiles {
                let key = TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index);
                let _ = atlas.upload_tile(queue, key, 64, 64, &fallback_rgba);
            }
        }

        let renderer = ctx.map(|c| TerrainRenderer::new(c, c.config.max_batched_quad_count));
        let mut batch_builder = TerrainBatchBuilder::new();
        batch_builder.build_visible_quads(&grid, &camera, &atlas);

        Ok(Self {
            grid,
            camera,
            camera_controller,
            time_ambient,
            hour_of_day,
            atlas,
            batch_builder,
            renderer,
        })
    }

    /// Picks a screen coordinate and queries terrain walkable state.
    #[inline]
    pub fn pick_screen_point(&self, screen: ScreenCoord) -> MapPickResult {
        CameraController::pick_screen_point(&self.camera, &self.grid, screen)
    }

    /// Steps the camera controller, streams region grid if camera moved, and rebuilds visible quads.
    ///
    /// Returns the number of visible quads prepared for the current frame.
    pub fn step_and_prepare_batches(
        &mut self,
        vfs: &VirtualFileSystem,
        dt: f32,
    ) -> Result<usize, RenderError> {
        self.camera_controller
            .update(&mut self.camera, self.grid.wor(), dt);

        let focus_mps = WorldMpsCoord::new(self.camera.focus_x, self.camera.focus_y, 0);
        self.grid.update_focus(vfs, focus_mps)?;

        self.batch_builder
            .build_visible_quads(&self.grid, &self.camera, &self.atlas);

        Ok(self.batch_builder.quad_count())
    }

    /// Renders the prepared terrain quad batches to the specified target texture view.
    pub fn render(
        &mut self,
        ctx: &GraphicsContext,
        target_view: &wgpu::TextureView,
    ) -> Result<(), RenderError> {
        if let Some(renderer) = &mut self.renderer {
            let ambient = self
                .time_ambient
                .sample_ambient_color(self.hour_of_day, self.grid.wor());

            let uniform = CameraUniform {
                viewport_size: [
                    self.camera.viewport_width as f32,
                    self.camera.viewport_height as f32,
                ],
                _padding: [0.0; 2],
                ambient_rgba: ambient,
            };

            renderer.render_batch(
                ctx,
                target_view,
                &self.atlas,
                uniform,
                self.batch_builder.vertices(),
            )?;
        }
        Ok(())
    }
}
