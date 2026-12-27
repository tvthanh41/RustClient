//! High-level `WorldMapScene` facade coordinating camera, map streaming, picking, and rendering.
//!
//! Provides a unified interface for the client game loop to load maps, handle input
//! picking, step camera movement, and render terrain in a single call.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

fn decode_terrain_tile(
    vfs: &VirtualFileSystem,
    key: TileAtlasKey,
    is_ground: bool,
) -> (TileAtlasKey, u32, u32, Option<Vec<u8>>) {
    if let Ok(data) = vfs.read_file_by_hash(key.path_hash) {
        if let Ok(spr) = SprFile::parse(&data) {
            let frame_idx = (key.frame_index as usize).min(spr.frame_count().saturating_sub(1));
            if let Ok(decoded) = spr.decode_frame_with_vfs(vfs, frame_idx, None) {
                if decoded.width > 0 && decoded.height > 0 && !decoded.rgba.is_empty() {
                    return (
                        key,
                        decoded.width as u32,
                        decoded.height as u32,
                        Some(decoded.rgba),
                    );
                }
            }
        }
    }
    if is_ground {
        (key, 64, 64, None)
    } else {
        (key, 0, 0, None)
    }
}

struct TerrainDecodeRequest {
    generation: u64,
    key: TileAtlasKey,
    is_ground: bool,
    vfs: Arc<VirtualFileSystem>,
}

struct TerrainDecodeResult {
    generation: u64,
    key: TileAtlasKey,
    width: u32,
    height: u32,
    rgba: Option<Vec<u8>>,
}

/// Summary of a single drain or flush pass on [`TerrainDecodeWorker`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TerrainDrainSummary {
    /// Number of decoded terrain tiles uploaded to the GPU atlas in this pass.
    pub uploaded: usize,
    /// `true` if `RenderError::AtlasFull` triggered `atlas.clear()` during this pass.
    pub atlas_cleared: bool,
}

/// Background worker pool decoding terrain `.spr` tiles from PAK archives off the render thread.
pub struct TerrainDecodeWorker {
    request_tx: Option<mpsc::Sender<TerrainDecodeRequest>>,
    result_rx: mpsc::Receiver<TerrainDecodeResult>,
    workers: Vec<JoinHandle<()>>,
    // INVARIANT: tracks keys queued for the current map_generation until drained on the main thread.
    in_flight: HashSet<TileAtlasKey>,
    current_generation: Arc<AtomicU64>,
    shutdown: Arc<AtomicBool>,
    atlas_cleared_in_active_set: bool,
    fallback_rgba: Vec<u8>,
}

impl Default for TerrainDecodeWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl TerrainDecodeWorker {
    const WORKER_COUNT: usize = 2;

    /// Spawns background worker threads for asynchronous terrain tile decoding.
    #[must_use]
    pub fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel::<TerrainDecodeRequest>();
        let (result_tx, result_rx) = mpsc::channel::<TerrainDecodeResult>();
        let shared_rx = Arc::new(Mutex::new(request_rx));
        let current_generation = Arc::new(AtomicU64::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let mut workers = Vec::with_capacity(Self::WORKER_COUNT);

        for idx in 0..Self::WORKER_COUNT {
            let rx = Arc::clone(&shared_rx);
            let tx = result_tx.clone();
            let gen_atomic = Arc::clone(&current_generation);
            let shutdown_flag = Arc::clone(&shutdown);
            let handle = std::thread::Builder::new()
                .name(format!("jx2-terrain-decode-{idx}"))
                .spawn(move || loop {
                    if shutdown_flag.load(Ordering::Acquire) {
                        break;
                    }
                    let req = match rx.lock() {
                        Ok(guard) => guard.recv(),
                        Err(_) => break,
                    };
                    let Ok(req) = req else {
                        break;
                    };
                    if shutdown_flag.load(Ordering::Acquire) {
                        break;
                    }
                    if req.generation != gen_atomic.load(Ordering::Acquire) {
                        continue;
                    }
                    let (key, width, height, rgba) =
                        decode_terrain_tile(&req.vfs, req.key, req.is_ground);
                    if shutdown_flag.load(Ordering::Acquire)
                        || req.generation != gen_atomic.load(Ordering::Acquire)
                    {
                        continue;
                    }
                    if tx
                        .send(TerrainDecodeResult {
                            generation: req.generation,
                            key,
                            width,
                            height,
                            rgba,
                        })
                        .is_err()
                    {
                        break;
                    }
                })
                .expect("spawn terrain decode worker thread");
            workers.push(handle);
        }

        Self {
            request_tx: Some(request_tx),
            result_rx,
            workers,
            in_flight: HashSet::new(),
            current_generation,
            shutdown,
            atlas_cleared_in_active_set: false,
            fallback_rgba: TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0),
        }
    }

    /// Number of tiles currently queued or decoded and awaiting main-thread drain.
    #[must_use]
    pub fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }

    /// Current map generation tag attached to newly queued decode requests.
    #[must_use]
    pub fn map_generation(&self) -> u64 {
        self.current_generation.load(Ordering::Acquire)
    }

    /// Bumps the generation counter and drops in-flight tracking on map switch or cache clear.
    pub fn reset_generation(&mut self) {
        self.current_generation.fetch_add(1, Ordering::AcqRel);
        self.in_flight.clear();
        self.atlas_cleared_in_active_set = false;
    }

    /// Resets the clear-at-most-once guard when the active region set changes.
    ///
    /// Allows clearing stale allocations once if `atlas` currently holds prior tiles; skips
    /// clearing when `atlas` is already empty so an overflowing single active set fails cleanly.
    pub fn reset_atlas_clear_guard(&mut self, atlas: &TerrainTextureAtlas) {
        self.atlas_cleared_in_active_set = atlas.packer().allocation_count() == 0;
    }

    /// Enqueues active region tiles missing from `atlas` and not already in flight.
    pub fn enqueue_missing_tiles(
        &mut self,
        grid: &ActiveRegionGrid,
        vfs: &Arc<VirtualFileSystem>,
        atlas: &TerrainTextureAtlas,
    ) {
        let Some(tx) = self.request_tx.as_ref() else {
            return;
        };
        let generation = self.map_generation();

        for region in grid.active_regions() {
            if region.is_empty {
                continue;
            }

            let items = region
                .ground_tiles
                .iter()
                .map(|tile| (tile.atlas_key, true))
                .chain(
                    region
                        .ground_objects
                        .iter()
                        .map(|obj| (obj.atlas_key, false)),
                )
                .chain(
                    region
                        .buildin_objects
                        .iter()
                        .map(|obj| (obj.atlas_key, false)),
                );

            for (key, is_ground) in items {
                if atlas.packer().contains(&key)
                    || atlas.is_missing(&key)
                    || !self.in_flight.insert(key)
                {
                    continue;
                }
                let req = TerrainDecodeRequest {
                    generation,
                    key,
                    is_ground,
                    vfs: Arc::clone(vfs),
                };
                if tx.send(req).is_err() {
                    self.in_flight.remove(&key);
                    return;
                }
            }
        }
    }

    /// Drains ready current-generation tiles into `atlas` within `budget` (at least 1 tile if ready).
    pub fn drain_decoded_with_budget(
        &mut self,
        atlas: &mut TerrainTextureAtlas,
        queue: &wgpu::Queue,
        budget: Duration,
    ) -> TerrainDrainSummary {
        let start = Instant::now();
        let mut summary = TerrainDrainSummary::default();
        loop {
            if summary.uploaded >= 1 && start.elapsed() >= budget {
                break;
            }
            match self.result_rx.try_recv() {
                Ok(item) => {
                    let (uploaded, cleared) = self.apply_decoded_result(item, atlas, queue);
                    if uploaded {
                        summary.uploaded += 1;
                    }
                    summary.atlas_cleared |= cleared;
                }
                Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected) => break,
            }
        }
        summary
    }

    /// Blocks until all in-flight tiles for the current generation are decoded and drained.
    pub fn flush_pending(
        &mut self,
        atlas: &mut TerrainTextureAtlas,
        queue: &wgpu::Queue,
    ) -> TerrainDrainSummary {
        let mut summary = TerrainDrainSummary::default();
        while !self.in_flight.is_empty() {
            match self.result_rx.recv_timeout(Duration::from_secs(10)) {
                Ok(item) => {
                    let (uploaded, cleared) = self.apply_decoded_result(item, atlas, queue);
                    if uploaded {
                        summary.uploaded += 1;
                    }
                    summary.atlas_cleared |= cleared;
                }
                Err(_) => break,
            }
        }
        while let Ok(item) = self.result_rx.try_recv() {
            let (uploaded, cleared) = self.apply_decoded_result(item, atlas, queue);
            if uploaded {
                summary.uploaded += 1;
            }
            summary.atlas_cleared |= cleared;
        }
        summary
    }

    fn apply_decoded_result(
        &mut self,
        item: TerrainDecodeResult,
        atlas: &mut TerrainTextureAtlas,
        queue: &wgpu::Queue,
    ) -> (bool, bool) {
        if item.generation != self.map_generation() {
            return (false, false);
        }
        self.in_flight.remove(&item.key);

        let upload_res = if let Some(buf) = item.rgba.as_deref() {
            atlas.upload_tile(Some(queue), item.key, item.width, item.height, buf)
        } else if item.width > 0 && item.height > 0 {
            atlas.upload_tile(
                Some(queue),
                item.key,
                item.width,
                item.height,
                &self.fallback_rgba,
            )
        } else {
            atlas.mark_missing(item.key);
            return (false, false);
        };

        match upload_res {
            Ok(_) => (true, false),
            Err(err @ RenderError::AtlasFull { .. }) => {
                if !self.atlas_cleared_in_active_set && atlas.packer().allocation_count() > 0 {
                    tracing::info!(
                        "TerrainTextureAtlas full during async upload; clearing stale tiles"
                    );
                    atlas.clear();
                    self.atlas_cleared_in_active_set = true;
                    let retry_pixels = item.rgba.as_deref().unwrap_or(&self.fallback_rgba);
                    if let Err(retry_err) = atlas.upload_tile(
                        Some(queue),
                        item.key,
                        item.width,
                        item.height,
                        retry_pixels,
                    ) {
                        tracing::warn!(
                            error = ?retry_err,
                            key = ?item.key,
                            "Skipping terrain tile upload after atlas clear"
                        );
                        return (false, true);
                    }
                    return (true, true);
                }
                tracing::warn!(
                    error = ?err,
                    key = ?item.key,
                    "TerrainTextureAtlas full; skipping terrain tile upload"
                );
                (false, false)
            }
            Err(err) => {
                tracing::warn!(
                    error = ?err,
                    key = ?item.key,
                    w = item.width,
                    h = item.height,
                    "Skipping terrain tile upload"
                );
                (false, false)
            }
        }
    }
}

impl Drop for TerrainDecodeWorker {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        self.request_tx.take();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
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
                let key = tile.atlas_key;
                if !atlas.packer().contains(&key) && !atlas.is_missing(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
                        is_ground: true,
                    });
                }
            }

            for obj in &region.ground_objects {
                let key = obj.atlas_key;
                if !atlas.packer().contains(&key) && !atlas.is_missing(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
                        is_ground: false,
                    });
                }
            }

            for obj in &region.buildin_objects {
                let key = obj.atlas_key;
                if !atlas.packer().contains(&key) && !atlas.is_missing(&key) && seen.insert(key) {
                    pending.push(PendingItem {
                        key,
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
            .map(|item| decode_terrain_tile(vfs, item.key, item.is_ground))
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
                atlas.mark_missing(key);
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
        let hour_of_day = TimeAmbientTable::DEFAULT_HOUR_OF_DAY;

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

    /// Updates `hour_of_day` from the simulation tick with half-day noon phase offset.
    /// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.6.
    #[inline]
    pub fn set_hour_from_tick(&mut self, current_tick: u64) {
        self.hour_of_day = TimeAmbientTable::hour_of_day_from_tick(
            current_tick.wrapping_add(TimeAmbientTable::TICKS_PER_GAME_DAY / 2),
        );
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
