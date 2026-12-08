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
use crate::spr::SprFile;
use crate::terrain::{CameraUniform, TerrainBatchBuilder, TerrainRenderer, TimeAmbientTable};
use jx2_vfs::VirtualFileSystem;

/// Clears a color render target view to `clear_color`.
pub fn clear_color_target(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target_view: &wgpu::TextureView,
    clear_color: wgpu::Color,
) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("jx2_clear_color_target_encoder"),
    });
    {
        let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_clear_color_target_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    queue.submit(std::iter::once(encoder.finish()));
}

/// Synchronizes and uploads all ground tiles and ground/buildin objects from active regions
/// into the GPU texture atlas.
pub fn sync_region_textures_to_atlas(
    grid: &ActiveRegionGrid,
    vfs: &VirtualFileSystem,
    atlas: &mut TerrainTextureAtlas,
    queue: &wgpu::Queue,
) -> usize {
    match sync_region_textures_to_atlas_opt(grid, vfs, atlas, Some(queue)) {
        Ok(uploaded) => uploaded,
        Err(err) => {
            tracing::warn!(error = ?err, "TerrainTextureAtlas remained full after clear");
            0
        }
    }
}

fn sync_region_textures_to_atlas_opt(
    grid: &ActiveRegionGrid,
    vfs: &VirtualFileSystem,
    atlas: &mut TerrainTextureAtlas,
    queue: Option<&wgpu::Queue>,
) -> Result<usize, RenderError> {
    let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);

    struct PendingItem {
        key: TileAtlasKey,
        path_bytes: Vec<u8>,
        frame_index: u16,
        is_ground: bool,
    }

    let had_prior_allocations = atlas.packer().allocation_count() > 0;
    let mut retried = false;

    loop {
        let mut seen = std::collections::HashSet::new();
        let mut pending = Vec::new();

        for region in grid.active_regions() {
            if region.is_empty {
                continue;
            }

            for tile in &region.ground_tiles {
                let key = TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index);
                if !atlas.packer().contains(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
                        path_bytes: tile.spr_path_bytes.clone(),
                        frame_index: tile.frame_index,
                        is_ground: true,
                    });
                }
            }

            for obj in &region.ground_objects {
                let key = TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index);
                if !atlas.packer().contains(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
                        path_bytes: obj.spr_path_bytes.clone(),
                        frame_index: obj.frame_index,
                        is_ground: false,
                    });
                }
            }

            for obj in &region.buildin_objects {
                let key = TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index);
                if !atlas.packer().contains(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
                        path_bytes: obj.spr_path_bytes.clone(),
                        frame_index: obj.frame_index,
                        is_ground: false,
                    });
                }
            }
        }

        if pending.is_empty() {
            return Ok(0);
        }

        use rayon::prelude::*;
        let mut decoded_items: Vec<_> = pending
            .into_par_iter()
            .map(|item| {
                let hash = jx2_vfs::hash_bytes(&item.path_bytes);
                if let Ok(data) = vfs.read_file_by_hash(hash) {
                    if let Ok(spr) = SprFile::parse(&data) {
                        let frame_idx =
                            (item.frame_index as usize).min(spr.frame_count().saturating_sub(1));
                        if let Ok(decoded) = spr.decode_frame(frame_idx) {
                            if decoded.width > 0 && decoded.height > 0 && !decoded.rgba.is_empty() {
                                return (
                                    item.key,
                                    decoded.width as u32,
                                    decoded.height as u32,
                                    Some(decoded.rgba),
                                );
                            }
                        }
                    }
                }
                if item.is_ground {
                    (item.key, 64, 64, None)
                } else {
                    (item.key, 0, 0, None)
                }
            })
            .collect();

        decoded_items.sort_by_key(|a| std::cmp::Reverse(a.2));

        let mut uploaded_count = 0;
        let mut needs_retry = false;

        for (key, w, h, rgba) in decoded_items {
            let upload_res = if let Some(buf) = rgba {
                atlas.upload_tile(queue, key, w, h, &buf)
            } else if w > 0 && h > 0 {
                atlas.upload_tile(queue, key, w, h, &fallback_rgba)
            } else {
                continue;
            };

            match upload_res {
                Ok(_) => uploaded_count += 1,
                Err(err @ RenderError::AtlasFull { .. }) => {
                    if had_prior_allocations && !retried {
                        tracing::info!(
                            "TerrainTextureAtlas full; clearing stale tiles and re-uploading active regions"
                        );
                        atlas.clear();
                        retried = true;
                        needs_retry = true;
                        break;
                    }
                    return Err(err);
                }
                Err(err) => {
                    tracing::warn!(error = ?err, ?key, w, h, "Skipping terrain tile upload");
                }
            }
        }

        if needs_retry {
            continue;
        }

        return Ok(uploaded_count);
    }
}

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
        // Radius 2 (5x5 = 25 active regions) guarantees full screen coverage at modern resolutions
        // without black border diamond artifacts.
        // For modern 1080p+ widescreen displays, streaming radius 3 (7x7 = 49 regions)
        // guarantees 100% viewport coverage with zero black diamond borders.
        grid.set_streaming_radius(3);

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

        let atlas_size = ctx
            .map(|c| c.device().limits().max_texture_dimension_2d.min(8192))
            .unwrap_or(4096);
        let atlas = TerrainTextureAtlas::new(atlas_size, atlas_size, ctx.map(|c| c.device()));
        let queue = ctx.map(|c| c.queue());

        let renderer = ctx.map(|c| TerrainRenderer::new(c, c.config.max_batched_quad_count));
        let batch_builder = TerrainBatchBuilder::new();

        let mut scene = Self {
            grid,
            camera,
            camera_controller,
            time_ambient,
            hour_of_day,
            atlas,
            batch_builder,
            renderer,
        };

        // Populate Atlas with real SPR tiles & objects from VFS
        scene.sync_active_region_textures(vfs, queue)?;
        scene
            .batch_builder
            .build_visible_quads(&scene.grid, &scene.camera, &scene.atlas);

        Ok(scene)
    }

    /// Synchronizes and uploads all ground tiles and ground overlay objects from currently active
    /// regions into the texture atlas.
    ///
    /// Reads `.spr` files from VFS, decompresses the required frame index, and uploads RGBA8
    /// pixels to the GPU texture atlas. If the atlas fills up, resets and repacks active regions.
    pub fn sync_active_region_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        queue: Option<&wgpu::Queue>,
    ) -> Result<usize, RenderError> {
        sync_region_textures_to_atlas_opt(&self.grid, vfs, &mut self.atlas, queue)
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
        queue: Option<&wgpu::Queue>,
        dt: f32,
    ) -> Result<usize, RenderError> {
        self.camera_controller
            .update(&mut self.camera, self.grid.wor(), dt);

        let focus_mps = WorldMpsCoord::new(self.camera.focus_x, self.camera.focus_y, 0);
        self.grid.update_focus(vfs, focus_mps)?;

        self.sync_active_region_textures(vfs, queue)?;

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
