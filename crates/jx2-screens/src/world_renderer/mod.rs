//! Live 2.5D/3D GPU world renderer bridging `ScreenHost::world_render_inputs` to `jx2-render`.
//!
//! Owns GPU-side terrain atlas/renderer, `EntityRenderPipeline`, `EntityTextureCache`,
//! and `Depth24Plus` depth buffer without duplicating `ActiveRegionGrid` or
//! `IsometricCamera` (see `docs/evidence/live-world-render-and-tick-seam.md`).

use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use jx2_combat::{MissileKey, MissilePhase};
use jx2_render::{
    calculate_isometric_sort_key, decode_gbk_text, decode_subset_texture_rgba, decode_tga,
    hash_gbk_path, map_to_mps, mat4_mul, read_vfs_gbk, resolve_blade_ani_path,
    resolve_blade_mtl_path, resolve_blade_path, resolve_subset_texture_paths,
    subset_texture_cache_key, sync_region_textures_to_atlas, AfterimageTrail, AnimationSetFile,
    BladeBinaryFile, BladeBinaryFrame, BladeRibbonVertex, BladeTrail, BladeTrailConfig,
    BladeTrailDraw, BlendMode, CameraUniform, Effect3eFile, EffectKeyTracks,
    EntityPipelineCacheStats, EntityRenderPipeline, EntityTextureCache, GpuPointLight,
    GraphicsContext, IsometricCamera, MaterialFile, MeshFile, MeshId, MeshSubset, MeshVertex,
    Model3D, SceneItem, SceneLayer, SceneMeshItem, SceneQueue, ShadowConfig, SkeletalPose,
    SkinnedSceneUniforms, SprFile, SpriteQuad, TerrainBatchBuilder, TerrainDecodeWorker,
    TerrainRenderer, TerrainTextureAtlas, TimeAmbientTable, WeatherConfig, WeatherKind,
    WeatherTable, WorldMpsCoord, BLADE_BINARY_MAGIC, DEFAULT_TICK_MS, MAX_POINT_LIGHTS,
    WEATHER_INI_PATH, Z_ELEVATION_SCREEN_FACTOR,
};
use jx2_vfs::VirtualFileSystem;
use jx2_world::{
    dir64_to_yaw_radians, AfterimageTargetDescriptor, BladeTrailRenderDescriptor,
    DecorateEffectRenderDescriptor, EntityShadowDescriptor, MissileBlurDescriptor,
    MissileRenderDescriptor, RenderFrame, SkillEffectRenderDescriptor, WorldState,
};

use crate::host::WorldRenderInputs;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const ISOMETRIC_DEPTH_RANGE: f32 = 50000.0;
const MAX_TERRAIN_ATLAS_DIM: u32 = 8192;

mod afterimage_shadow;
mod cache;
mod environment;
#[cfg(test)]
mod tests;
mod trails;
mod vfx_3e;
mod vfx_math;

#[cfg(test)]
use afterimage_shadow::SHADOW_TEX_KEY_BASE;
use cache::{CachedSprFrame, LruCacheMap, SPR_FRAME_CACHE_CAP, TEX_CACHE_CAP, VFX_CACHE_CAP};
pub use cache::{WorldCacheStatsForTest, DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME};
pub(crate) use environment::world_entity_lighting;
#[cfg(test)]
use environment::{parse_missile_light_color, WEATHER_SNOW_TEX_KEY, WEATHER_TEX_KEY};
pub use environment::{resolve_world_hour_of_day, weather_lightning_flash_boost};
use trails::ActiveBladeTrailState;
#[cfg(test)]
use vfx_3e::MISSILE_BLUR_FALLBACK_TEX_KEY;
use vfx_math::build_unit_quad_mesh;
pub use vfx_math::{
    build_3e_socket_world_transform, build_3e_world_transform, resolve_sfx_virtual_path,
};
#[cfg(test)]
use vfx_math::{empty_pose, make_static_mesh, static_vertex};

fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("jx2_world_depth_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Terrain tile decoding and GPU upload scheduling mode for `WorldGpuRenderer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainStreamingMode {
    Sync,
    Async { upload_budget: Duration },
}

/// GPU-side world renderer executing Terrain -> Skinned Entities on a shared encoder.
pub struct WorldGpuRenderer {
    atlas: TerrainTextureAtlas,
    batch_builder: TerrainBatchBuilder,
    terrain: TerrainRenderer,
    terrain_streaming_mode: TerrainStreamingMode,
    terrain_worker: TerrainDecodeWorker,
    entity_pipeline: EntityRenderPipeline,
    tex_cache: EntityTextureCache,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    viewport: (u32, u32),
    uploaded_map_id: Option<u32>,
    uploaded_map_generation: u64,
    frame_counter: u64,
    missing_textures: HashSet<u32>,
    entity_texture_load_budget: usize,
    entity_tex_load_attempts_total: u64,
    pending_entity_tex_map: HashMap<u32, (f64, u64, usize)>,
    pending_entity_tex_sorted: Vec<(f64, u64, usize, u32)>,
    effect_3e_cache: LruCacheMap<u32, Arc<Effect3eFile>>,
    spr_cache: LruCacheMap<u32, (SprFile, Option<String>)>,
    spr_frame_cache: LruCacheMap<(u32, usize), CachedSprFrame>,
    mesh_cache: LruCacheMap<u32, Option<Arc<MeshFile>>>,
    ani_cache: LruCacheMap<u32, Option<Arc<AnimationSetFile>>>,
    unit_quad_mesh: Arc<MeshFile>,
    unit_sphere_cache: HashMap<(u32, u32), Arc<MeshFile>>,
    unit_cylinder_cache: HashMap<(u32, i16, i16), Arc<MeshFile>>,
    type6_model_cache: LruCacheMap<(u32, u32), Model3D>,
    vfx_scene: SceneQueue,
    time_ambient: Option<TimeAmbientTable>,
    weather_table: Option<WeatherTable>,
    weather_tex_uploaded: bool,
    weather_snow_tex_uploaded: bool,
    blade_config_cache: LruCacheMap<u32, BladeTrailConfig>,
    blade_binary_cache: LruCacheMap<u32, Option<Arc<BladeBinaryFile>>>,
    blade_mtl_tex_cache: LruCacheMap<u32, Option<u32>>,
    active_blade_trails: HashMap<(u32, u8), ActiveBladeTrailState>,
    trail_vertices_scratch: Vec<BladeRibbonVertex>,
    trail_batches_scratch: Vec<(Range<usize>, Option<u32>, bool)>,
    entity_afterimages: HashMap<u32, AfterimageTrail<Vec<SceneMeshItem>>>,
    missile_afterimages: HashMap<MissileKey, AfterimageTrail<MissileBlurDescriptor>>,
    server_frame: Option<u32>,
    last_ambient_rgba: Option<[f32; 4]>,
    light_switch: bool,
    last_point_light_count: usize,
}

impl WorldGpuRenderer {
    pub fn new(ctx: &GraphicsContext, dims: (u32, u32)) -> Self {
        let width = dims.0.max(1);
        let height = dims.1.max(1);

        let atlas_size = ctx
            .device()
            .limits()
            .max_texture_dimension_2d
            .min(MAX_TERRAIN_ATLAS_DIM);
        let atlas = TerrainTextureAtlas::new(atlas_size, atlas_size, Some(ctx.device()));
        let batch_builder = TerrainBatchBuilder::new();
        let terrain = TerrainRenderer::new(ctx, ctx.config.max_batched_quad_count);
        let entity_pipeline =
            EntityRenderPipeline::new(ctx.device(), ctx.texture_format, Some(DEPTH_FORMAT));
        let tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
        let (depth_texture, depth_view) = create_depth_target(ctx.device(), width, height);

        Self {
            atlas,
            batch_builder,
            terrain,
            terrain_streaming_mode: TerrainStreamingMode::Sync,
            terrain_worker: TerrainDecodeWorker::new(),
            entity_pipeline,
            tex_cache,
            depth_texture,
            depth_view,
            viewport: (width, height),
            uploaded_map_id: None,
            uploaded_map_generation: 0,
            frame_counter: 0,
            missing_textures: HashSet::new(),
            entity_texture_load_budget: DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME,
            entity_tex_load_attempts_total: 0,
            pending_entity_tex_map: HashMap::new(),
            pending_entity_tex_sorted: Vec::new(),
            effect_3e_cache: LruCacheMap::new(VFX_CACHE_CAP),
            spr_cache: LruCacheMap::new(VFX_CACHE_CAP),
            spr_frame_cache: LruCacheMap::new(SPR_FRAME_CACHE_CAP),
            mesh_cache: LruCacheMap::new(VFX_CACHE_CAP),
            ani_cache: LruCacheMap::new(VFX_CACHE_CAP),
            unit_quad_mesh: Arc::new(build_unit_quad_mesh()),
            unit_sphere_cache: HashMap::new(),
            unit_cylinder_cache: HashMap::new(),
            type6_model_cache: LruCacheMap::new(VFX_CACHE_CAP),
            vfx_scene: SceneQueue::new(),
            time_ambient: None,
            weather_table: None,
            weather_tex_uploaded: false,
            weather_snow_tex_uploaded: false,
            blade_config_cache: LruCacheMap::new(VFX_CACHE_CAP),
            blade_binary_cache: LruCacheMap::new(VFX_CACHE_CAP),
            blade_mtl_tex_cache: LruCacheMap::new(VFX_CACHE_CAP),
            active_blade_trails: HashMap::new(),
            trail_vertices_scratch: Vec::new(),
            trail_batches_scratch: Vec::new(),
            entity_afterimages: HashMap::new(),
            missile_afterimages: HashMap::new(),
            server_frame: None,
            last_ambient_rgba: None,
            light_switch: true,
            last_point_light_count: 0,
        }
    }

    #[must_use]
    pub const fn with_terrain_streaming_mode(mut self, mode: TerrainStreamingMode) -> Self {
        self.terrain_streaming_mode = mode;
        self
    }

    #[must_use]
    pub fn with_terrain_atlas_size_for_test(mut self, ctx: &GraphicsContext, size: u32) -> Self {
        let size = size.max(1);
        self.atlas = TerrainTextureAtlas::new(size, size, Some(ctx.device()));
        self
    }

    pub fn flush_pending_terrain_uploads_for_test(&mut self, queue: &wgpu::Queue) {
        self.terrain_worker.flush_pending(&mut self.atlas, queue);
    }

    #[must_use]
    pub fn terrain_in_flight_count_for_test(&self) -> usize {
        self.terrain_worker.in_flight_count()
    }

    #[must_use]
    pub const fn viewport(&self) -> (u32, u32) {
        self.viewport
    }

    #[must_use]
    pub fn terrain_atlas_allocations(&self) -> usize {
        self.atlas.packer().allocation_count()
    }

    #[must_use]
    pub fn entity_pipeline_cache_stats(&self) -> EntityPipelineCacheStats {
        self.entity_pipeline.cache_stats()
    }

    pub fn set_entity_mesh_cache_capacity(&mut self, capacity: usize) {
        self.entity_pipeline.set_mesh_cache_capacity(capacity);
    }

    /// Sets the maximum number of distinct uncached entity textures attempted per frame (clamped to `>= 1`).
    pub fn set_entity_texture_load_budget(&mut self, limit: usize) {
        self.entity_texture_load_budget = limit.max(1);
    }

    #[must_use]
    pub fn cache_stats_for_test(&self) -> WorldCacheStatsForTest {
        WorldCacheStatsForTest {
            tex_cache_len: self.tex_cache.len(),
            missing_textures_len: self.missing_textures.len(),
            entity_tex_load_attempts: self.entity_tex_load_attempts_total,
            effect_3e_len: self.effect_3e_cache.len(),
            spr_len: self.spr_cache.len(),
            spr_frame_len: self.spr_frame_cache.len(),
            mesh_len: self.mesh_cache.len(),
            ani_len: self.ani_cache.len(),
            type6_model_len: self.type6_model_cache.len(),
        }
    }

    pub fn evict_tex_cache_for_test(&mut self, min_frame: u64, max_entries: usize) -> Vec<u32> {
        let evicted = self.tex_cache.evict_unused_before(min_frame, max_entries);
        if !evicted.is_empty() {
            self.entity_pipeline
                .invalidate_texture_bind_groups(self.tex_cache.cache_id(), &evicted);
        }
        evicted
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let (depth_texture, depth_view) = create_depth_target(device, width, height);
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
        self.viewport = (width, height);
    }

    fn clear_terrain_atlas_if_nonempty(&mut self) {
        if self.atlas.packer().allocation_count() > 0 {
            self.atlas.clear();
        }
    }

    fn prune_map_caches(&mut self) {
        let evicted = self
            .tex_cache
            .evict_unused_before(self.frame_counter, TEX_CACHE_CAP);
        if !evicted.is_empty() {
            self.entity_pipeline
                .invalidate_texture_bind_groups(self.tex_cache.cache_id(), &evicted);
        }
        self.effect_3e_cache.evict_unused_before(self.frame_counter);
        self.spr_cache.evict_unused_before(self.frame_counter);
        self.spr_frame_cache.evict_unused_before(self.frame_counter);
        self.mesh_cache.evict_unused_before(self.frame_counter);
        self.ani_cache.evict_unused_before(self.frame_counter);
        self.type6_model_cache
            .evict_unused_before(self.frame_counter);
        self.blade_binary_cache
            .evict_unused_before(self.frame_counter);
        self.blade_mtl_tex_cache
            .evict_unused_before(self.frame_counter);
    }

    pub fn clear_map_cache(&mut self) {
        self.clear_terrain_atlas_if_nonempty();
        self.terrain_worker.reset_generation();
        self.uploaded_map_id = None;
        self.uploaded_map_generation = 0;
        self.missing_textures.clear();
        self.active_blade_trails.clear();
        self.trail_vertices_scratch.clear();
        self.trail_batches_scratch.clear();
        self.entity_afterimages.clear();
        self.missile_afterimages.clear();
        self.last_ambient_rgba = None;
        self.last_point_light_count = 0;
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.tex_cache.touch_frame(self.frame_counter);
        self.prune_map_caches();
    }

    /// Updates the authoritative `S2C 0x60` server frame used for day/night ambient lighting.
    /// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.6.
    pub fn set_server_frame(&mut self, server_frame: Option<u32>) {
        self.server_frame = server_frame;
    }

    /// Returns the last sampled world ambient color `[R, G, B, A]` from `record_world`.
    #[must_use]
    pub const fn last_ambient_rgba(&self) -> Option<[f32; 4]> {
        self.last_ambient_rgba
    }

    /// Sets the runtime `KUiOptions` `BtnLightSwitch` toggle gating 3D mesh point lights.
    /// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.7.
    pub fn set_light_switch(&mut self, enabled: bool) {
        self.light_switch = enabled;
    }

    /// Returns the number of 3D mesh point lights uploaded during the last `record_world` pass.
    #[must_use]
    pub const fn last_point_light_count(&self) -> usize {
        self.last_point_light_count
    }

    /// Records terrain and entity render passes onto `encoder` without submitting.
    ///
    /// Clears `target_view` with `clear_color` on the first active pass (`TerrainRenderer` when
    /// visible quads exist, otherwise `EntityRenderPipeline` or a clear-only pass).
    pub fn record_world(
        &mut self,
        ctx: &GraphicsContext,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        clear_color: wgpu::Color,
        inputs: &WorldRenderInputs<'_>,
        now_ms: u32,
    ) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.tex_cache.touch_frame(self.frame_counter);

        let (ambient, weather_cfg) = self.frame_environment(inputs, now_ms);
        let mut target_cleared =
            self.record_terrain(ctx, encoder, target_view, clear_color, inputs, ambient);
        if let Some(frame) = inputs.render_frame {
            self.upload_entity_textures(ctx, inputs, frame);
            let scene_uniforms = self.entity_uniforms(ctx, inputs, ambient);
            self.update_blade_trails(ctx, inputs.vfs, &frame.blade_trails, now_ms);
            let has_vfx = self.prepare_vfx_scene(ctx, inputs, frame, weather_cfg, now_ms);
            let entity_load_op = if target_cleared {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(clear_color)
            };
            let trail_draws: Vec<BladeTrailDraw<'_>> = self
                .trail_batches_scratch
                .iter()
                .map(|(range, texture_key, screen_blend)| BladeTrailDraw {
                    vertices: &self.trail_vertices_scratch[range.clone()],
                    texture_key: *texture_key,
                    screen_blend: *screen_blend,
                })
                .collect();
            if has_vfx && !self.vfx_scene.is_empty() {
                let scenes = [&frame.scene, &self.vfx_scene];
                self.entity_pipeline.record_scene_queues_with_trails(
                    ctx.device(),
                    ctx.queue(),
                    encoder,
                    target_view,
                    Some(&self.depth_view),
                    entity_load_op,
                    self.viewport,
                    &scene_uniforms,
                    &self.tex_cache,
                    &scenes,
                    &trail_draws,
                );
            } else {
                let scenes = [&frame.scene];
                self.entity_pipeline.record_scene_queues_with_trails(
                    ctx.device(),
                    ctx.queue(),
                    encoder,
                    target_view,
                    Some(&self.depth_view),
                    entity_load_op,
                    self.viewport,
                    &scene_uniforms,
                    &self.tex_cache,
                    &scenes,
                    &trail_draws,
                );
            }
            target_cleared = true;
            let evicted = self.tex_cache.evict_unused_before(0, TEX_CACHE_CAP);
            if !evicted.is_empty() {
                self.entity_pipeline
                    .invalidate_texture_bind_groups(self.tex_cache.cache_id(), &evicted);
            }
        }

        if !target_cleared {
            let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("jx2_world_clear_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
    }

    fn record_terrain(
        &mut self,
        ctx: &GraphicsContext,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        clear_color: wgpu::Color,
        inputs: &WorldRenderInputs<'_>,
        ambient: Option<[f32; 4]>,
    ) -> bool {
        let mut target_cleared = false;

        if let (Some(grid), Some(vfs)) = (inputs.region_grid, inputs.vfs) {
            let map_changed = self.uploaded_map_id != Some(grid.map_id());
            if map_changed {
                self.clear_terrain_atlas_if_nonempty();
                self.terrain_worker.reset_generation();
                self.uploaded_map_id = Some(grid.map_id());
                self.prune_map_caches();
            }
            match self.terrain_streaming_mode {
                TerrainStreamingMode::Sync => {
                    if map_changed || self.uploaded_map_generation != inputs.map_generation {
                        let uploaded =
                            sync_region_textures_to_atlas(grid, vfs, &mut self.atlas, ctx.queue());
                        tracing::info!(map_id = ?grid.map_id(), uploaded, "terrain textures uploaded");
                        self.uploaded_map_generation = inputs.map_generation;
                    }
                }
                TerrainStreamingMode::Async { upload_budget } => {
                    if map_changed || self.uploaded_map_generation != inputs.map_generation {
                        self.terrain_worker.reset_atlas_clear_guard(&self.atlas);
                        self.terrain_worker
                            .enqueue_missing_tiles(grid, vfs, &self.atlas);
                        self.uploaded_map_generation = inputs.map_generation;
                    }
                    let drain = self.terrain_worker.drain_decoded_with_budget(
                        &mut self.atlas,
                        ctx.queue(),
                        upload_budget,
                    );
                    if drain.uploaded > 0 {
                        tracing::debug!(
                            map_id = ?grid.map_id(),
                            uploaded = drain.uploaded,
                            "terrain textures streamed"
                        );
                    }
                    if drain.atlas_cleared {
                        self.terrain_worker
                            .enqueue_missing_tiles(grid, vfs, &self.atlas);
                    }
                }
            }
            let quads = self
                .batch_builder
                .build_visible_quads(grid, inputs.camera, &self.atlas);
            if quads.len() >= 4 {
                let camera_uniform = CameraUniform {
                    viewport_size: [
                        inputs.camera.viewport_width.max(1) as f32,
                        inputs.camera.viewport_height.max(1) as f32,
                    ],
                    _padding: [0.0; 2],
                    ambient_rgba: ambient.unwrap_or([1.0, 1.0, 1.0, 1.0]),
                };
                match self.terrain.record_batch(
                    ctx,
                    encoder,
                    target_view,
                    wgpu::LoadOp::Clear(clear_color),
                    &self.atlas,
                    camera_uniform,
                    quads,
                ) {
                    Ok(()) => target_cleared = true,
                    Err(err) => {
                        tracing::warn!(%err, "WorldGpuRenderer: terrain record_batch failed");
                    }
                }
            }
        }
        target_cleared
    }

    fn prepare_vfx_scene(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        frame: &RenderFrame,
        weather_cfg: Option<WeatherConfig>,
        now_ms: u32,
    ) -> bool {
        let has_vfx = !frame.missiles.is_empty()
            || !frame.skill_effects.is_empty()
            || !frame.decorate_effects.is_empty()
            || !frame.afterimage_targets.is_empty()
            || !self.entity_afterimages.is_empty()
            || !frame.missile_blurs.is_empty()
            || !self.missile_afterimages.is_empty()
            || (!frame.entity_shadows.is_empty() && !frame.scene.is_empty())
            || weather_cfg.is_some();
        if has_vfx {
            let mut vfx_scene = std::mem::take(&mut self.vfx_scene);
            vfx_scene.clear();
            if !frame.entity_shadows.is_empty() && !frame.scene.is_empty() {
                self.append_entity_shadows(
                    ctx,
                    inputs.camera,
                    inputs.vfs,
                    &frame.entity_shadows,
                    &mut vfx_scene,
                );
            }
            if !frame.afterimage_targets.is_empty() || !self.entity_afterimages.is_empty() {
                self.append_entity_afterimages(
                    &frame.scene,
                    &frame.afterimage_targets,
                    now_ms,
                    &mut vfx_scene,
                );
            }
            if !frame.missile_blurs.is_empty() || !self.missile_afterimages.is_empty() {
                self.append_missile_afterimages(
                    ctx,
                    inputs.camera,
                    inputs.vfs,
                    &frame.missile_blurs,
                    now_ms,
                    &mut vfx_scene,
                );
            }
            if !frame.missiles.is_empty() {
                self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut vfx_scene);
            }
            if !frame.skill_effects.is_empty() {
                self.append_skill_effects(ctx, inputs, &frame.skill_effects, &mut vfx_scene);
            }
            if !frame.decorate_effects.is_empty() {
                self.append_decorate_effects(
                    ctx,
                    inputs,
                    &frame.decorate_effects,
                    now_ms,
                    &mut vfx_scene,
                );
            }
            if let Some(cfg) = weather_cfg {
                self.append_weather_particles(ctx, inputs.camera, &cfg, now_ms, &mut vfx_scene);
            }
            self.vfx_scene = vfx_scene;
        } else {
            self.vfx_scene.clear();
        }
        has_vfx
    }

    /// Convenience wrapper recording terrain and entities into one encoder and submitting once.
    pub fn render_world(
        &mut self,
        ctx: &GraphicsContext,
        target_view: &wgpu::TextureView,
        clear_color: wgpu::Color,
        inputs: &WorldRenderInputs<'_>,
        now_ms: u32,
    ) {
        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("jx2_world_render_encoder"),
            });
        self.record_world(ctx, &mut encoder, target_view, clear_color, inputs, now_ms);
        ctx.queue().submit(std::iter::once(encoder.finish()));
    }
}
