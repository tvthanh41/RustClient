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
const MIN_MISSILE_SPRITE_DIM_PX: f32 = 24.0;
const VFX_CACHE_CAP: usize = 256;
const SPR_FRAME_CACHE_CAP: usize = 1024;
const TEX_CACHE_CAP: usize = 1024;
/// Default maximum number of distinct uncached entity textures decoded and uploaded per frame.
pub const DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME: usize = 8;
// Offset above 32-bit entity dw_ids so additive missiles sort after entities at equal depth.
const MISSILE_ENTITY_ID_BASE: u64 = 1 << 40;
const SKILL_EFFECT_ENTITY_ID_BASE: u64 = 2 << 40;
const SHADOW_ENTITY_ID_BASE: u64 = 3 << 40;
const WEATHER_ENTITY_ID_BASE: u64 = 4 << 40;
const DECORATE_EFFECT_ENTITY_ID_BASE: u64 = 5 << 40;
const SHADOW_TEX_KEY_BASE: u32 = 0x7E00_0000;
const WEATHER_TEX_KEY: u32 = 0x7E00_0100;
const WEATHER_SNOW_TEX_KEY: u32 = 0x7E00_0101;
const MISSILE_BLUR_FALLBACK_TEX_KEY: u32 = 0x7E00_0200;

struct ActiveBladeTrailState {
    cast_seq: u32,
    trail: BladeTrail,
    texture_key: Option<u32>,
    screen_blend: bool,
}

fn sample_blade_binary_frame(bin: &BladeBinaryFile, elapsed_ms: f32) -> Option<&BladeBinaryFrame> {
    if bin.frames.is_empty() {
        return None;
    }
    if bin.frames.last().map_or(0, |f| f.time_or_flag) > 0 {
        bin.frames
            .iter()
            .rfind(|f| (f.time_or_flag as f32) <= elapsed_ms)
            .or_else(|| bin.frames.first())
    } else {
        let idx = ((elapsed_ms.max(0.0) / DEFAULT_TICK_MS).floor() as usize) % bin.frames.len();
        Some(&bin.frames[idx])
    }
}

fn transform_row_vec3(v: [f32; 3], m: &[[f32; 4]; 4]) -> [f32; 3] {
    [
        v[0] * m[0][0] + v[1] * m[1][0] + v[2] * m[2][0] + m[3][0],
        v[0] * m[0][1] + v[1] * m[1][1] + v[2] * m[2][1] + m[3][1],
        v[0] * m[0][2] + v[1] * m[1][2] + v[2] * m[2][2] + m[3][2],
    ]
}

#[derive(Debug, Clone, Copy)]
struct CachedSprFrame {
    tex_key: u32,
    width: f32,
    height: f32,
}

struct LruEntry<V> {
    value: V,
    last_used_frame: u64,
}

struct LruCacheMap<K, V> {
    entries: HashMap<K, LruEntry<V>>,
    capacity: usize,
}

impl<K: Eq + std::hash::Hash, V> LruCacheMap<K, V> {
    fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(1),
        }
    }

    fn get(&mut self, key: &K, frame: u64) -> Option<&V> {
        let entry = self.entries.get_mut(key)?;
        entry.last_used_frame = frame;
        Some(&entry.value)
    }

    fn get_mut(&mut self, key: &K, frame: u64) -> Option<&mut V> {
        let entry = self.entries.get_mut(key)?;
        entry.last_used_frame = frame;
        Some(&mut entry.value)
    }

    fn contains_key(&mut self, key: &K, frame: u64) -> bool {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used_frame = frame;
            true
        } else {
            false
        }
    }

    fn insert(&mut self, key: K, value: V, frame: u64)
    where
        K: Clone,
    {
        if !self.entries.contains_key(&key) && self.entries.len() >= self.capacity {
            if let Some(evict_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&evict_key);
            }
        }
        self.entries.insert(
            key,
            LruEntry {
                value,
                last_used_frame: frame,
            },
        );
    }

    fn evict_unused_before(&mut self, min_frame: u64) {
        self.entries
            .retain(|_, entry| entry.last_used_frame >= min_frame);
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Snapshot of `WorldGpuRenderer` CPU/GPU cache entry counts for eviction tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldCacheStatsForTest {
    pub tex_cache_len: usize,
    pub missing_textures_len: usize,
    pub entity_tex_load_attempts: u64,
    pub effect_3e_len: usize,
    pub spr_len: usize,
    pub spr_frame_len: usize,
    pub mesh_len: usize,
    pub ani_len: usize,
    pub type6_model_len: usize,
}

#[inline]
fn cmp_entity_tex_priority(a: (f64, u64, usize), b: (f64, u64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0)
        .then_with(|| a.1.cmp(&b.1))
        .then_with(|| a.2.cmp(&b.2))
}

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
    fn note_missing_texture(&mut self, hash: u32, why: &'static str) {
        if self.missing_textures.insert(hash) {
            tracing::warn!(
                texture_hash = format_args!("{hash:#010x}"),
                why,
                "texture fallback"
            );
        }
    }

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
        let mut target_cleared = false;

        let weather_cfg = inputs
            .render_frame
            .and_then(|frame| self.resolve_weather_config(inputs.vfs, frame.weather));
        let hour_of_day = match self.server_frame {
            Some(frame) => TimeAmbientTable::hour_of_day_from_server_frame(frame),
            None => resolve_world_hour_of_day(inputs.sim.world.current_tick),
        };
        let time_ambient = self.get_or_load_time_ambient(inputs.vfs);
        let mut ambient = inputs
            .region_grid
            .map(|grid| time_ambient.sample_ambient_color(hour_of_day, grid.wor()));
        if let Some(ref cfg) = weather_cfg {
            let flash = weather_lightning_flash_boost(cfg, now_ms);
            if flash > 0.0 {
                if let Some(rgba) = ambient.as_mut() {
                    rgba[0] = (rgba[0] + flash).min(1.0);
                    rgba[1] = (rgba[1] + flash).min(1.0);
                    rgba[2] = (rgba[2] + flash).min(1.0);
                }
            }
        }
        self.last_ambient_rgba = ambient;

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

        if let Some(frame) = inputs.render_frame {
            if let Some(vfs) = inputs.vfs {
                let focus_x = f64::from(inputs.camera.focus_x);
                let focus_y = f64::from(inputs.camera.focus_y);
                self.pending_entity_tex_map.clear();
                self.pending_entity_tex_sorted.clear();
                let mut seen_seq = 0usize;

                for entry in frame.scene.items() {
                    let SceneItem::Mesh(mesh_item) = &entry.item else {
                        continue;
                    };
                    let dx = f64::from(mesh_item.world_transform[3][0]) - focus_x;
                    let dy = f64::from(mesh_item.world_transform[3][1]) - focus_y;
                    let raw_dist_sq = dx * dx + dy * dy;
                    let dist_sq = if raw_dist_sq.is_finite() {
                        raw_dist_sq
                    } else {
                        f64::INFINITY
                    };
                    let needs_fallback = mesh_item.subset_texture_hashes.is_empty()
                        || mesh_item.subset_texture_hashes.iter().any(Option::is_none)
                        || mesh_item.mesh.subsets.len() > mesh_item.subset_texture_hashes.len()
                        || mesh_item.material.as_ref().is_some_and(|m| {
                            m.subsets.len() > mesh_item.subset_texture_hashes.len()
                        });
                    let fallback = if needs_fallback {
                        mesh_item.texture_hash
                    } else {
                        None
                    };
                    for hash in mesh_item
                        .subset_texture_hashes
                        .iter()
                        .copied()
                        .flatten()
                        .chain(fallback)
                    {
                        if self.tex_cache.get_view(hash).is_some()
                            || self.missing_textures.contains(&hash)
                        {
                            continue;
                        }
                        let prio = (dist_sq, entry.insert_order, seen_seq);
                        seen_seq += 1;
                        self.pending_entity_tex_map
                            .entry(hash)
                            .and_modify(|best| {
                                if cmp_entity_tex_priority(prio, *best).is_lt() {
                                    *best = prio;
                                }
                            })
                            .or_insert(prio);
                    }
                }

                if !self.pending_entity_tex_map.is_empty() {
                    self.pending_entity_tex_sorted
                        .extend(self.pending_entity_tex_map.drain().map(
                            |(hash, (dist_sq, insert_order, seq))| {
                                (dist_sq, insert_order, seq, hash)
                            },
                        ));
                    self.pending_entity_tex_sorted.sort_by(|a, b| {
                        cmp_entity_tex_priority((a.0, a.1, a.2), (b.0, b.1, b.2))
                            .then_with(|| a.3.cmp(&b.3))
                    });

                    let attempt_count = self
                        .pending_entity_tex_sorted
                        .len()
                        .min(self.entity_texture_load_budget);
                    for idx in 0..attempt_count {
                        let hash = self.pending_entity_tex_sorted[idx].3;
                        self.entity_tex_load_attempts_total += 1;
                        let uploaded = inputs
                            .sim
                            .resolved_texture_source(hash)
                            .and_then(|(diffuse_path, opacity_path)| {
                                decode_subset_texture_rgba(vfs, diffuse_path, opacity_path)
                            })
                            .is_some_and(|img| {
                                self.tex_cache.upload_rgba8_with_mips(
                                    ctx.device(),
                                    ctx.queue(),
                                    hash,
                                    img.width,
                                    img.height,
                                    &img.rgba,
                                );
                                true
                            });
                        if !uploaded {
                            self.note_missing_texture(
                                hash,
                                "entity texture missing or undecodable",
                            );
                        }
                    }
                }
            }

            // Gate existing 3D mesh PointLights on config + runtime toggle (U-VFX-2).
            // See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.7.
            let point_lights = if ctx.config.dynamic_light && self.light_switch {
                gather_missile_point_lights(&inputs.sim.world)
            } else {
                Vec::new()
            };
            self.last_point_light_count = point_lights.len();
            self.entity_pipeline
                .set_point_lights(ctx.queue(), &point_lights);

            let (ambient_color, diffuse_color) = world_entity_lighting(ambient);
            let scene_uniforms = SkinnedSceneUniforms {
                view_proj: inputs
                    .camera
                    .build_isometric_view_proj(ISOMETRIC_DEPTH_RANGE),
                light_dir: [-0.35, 0.45, -0.82, 0.0],
                ambient_color,
                diffuse_color,
            };

            self.update_blade_trails(ctx, inputs.vfs, &frame.blade_trails, now_ms);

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

    /// Clones `frame.scene`, appends evaluated missile and skill `.3e`/`.spr` items, and sorts.
    pub fn compose_scene_queue(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        frame: &RenderFrame,
    ) -> SceneQueue {
        let mut merged = frame.scene.clone();
        if !frame.missiles.is_empty() {
            self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut merged);
        }
        if !frame.skill_effects.is_empty() {
            self.append_skill_effects(ctx, inputs, &frame.skill_effects, &mut merged);
        }
        merged.sort();
        merged
    }

    fn append_missile_sprites(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        missiles: &[MissileRenderDescriptor],
        scene: &mut SceneQueue,
    ) {
        let zoom_scale = inputs.camera.zoom_scale().max(0.01);
        for missile in missiles {
            if trim_ascii_ws(&missile.sfx_raw).is_empty() {
                continue;
            }
            let Some(fallback_color) = missile_phase_fallback_color(missile.phase) else {
                continue;
            };
            let entity_id = MISSILE_ENTITY_ID_BASE | u64::from(missile.def_id);
            let looping = missile.phase == MissilePhase::Fly;
            let resolved = inputs.vfs.and_then(|vfs| {
                self.evaluate_3e_emitter_quads(
                    ctx,
                    vfs,
                    inputs.camera,
                    &missile.sfx_raw,
                    missile.world_mps,
                    missile.height,
                    missile.dir,
                    true,
                    None,
                    false,
                    missile.elapsed_ms,
                    looping,
                    missile.crit,
                    entity_id,
                    scene,
                )
            });
            if resolved.is_some() {
                continue;
            }

            let screen = inputs.camera.world_to_screen(WorldMpsCoord::new(
                missile.world_mps.0,
                missile.world_mps.1,
                missile.height,
            ));
            let w = MIN_MISSILE_SPRITE_DIM_PX * zoom_scale;
            let h = MIN_MISSILE_SPRITE_DIM_PX * zoom_scale;
            let sort_key = calculate_isometric_sort_key(
                f64::from(missile.world_mps.1),
                f64::from(missile.height),
            );
            let depth_z = inputs.camera.project_isometric_depth(
                missile.world_mps.1 as f32,
                missile.height as f32,
                ISOMETRIC_DEPTH_RANGE,
            );
            push_centered_sprite_quad(
                scene,
                SceneLayer::WorldEntity,
                sort_key,
                entity_id,
                screen.x,
                screen.y,
                w,
                h,
                fallback_color,
                0,
                BlendMode::Additive,
                true,
                depth_z,
            );
        }
    }

    fn append_skill_effects(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        effects: &[SkillEffectRenderDescriptor],
        scene: &mut SceneQueue,
    ) {
        let Some(vfs) = inputs.vfs else {
            return;
        };
        for (idx, effect) in effects.iter().enumerate() {
            let entity_id = SKILL_EFFECT_ENTITY_ID_BASE | (idx as u64);
            let _ = self.evaluate_3e_emitter_quads(
                ctx,
                vfs,
                inputs.camera,
                &effect.raw_sfx_path,
                effect.world_mps,
                effect.height,
                effect.dir,
                effect.rotate_by_dir,
                effect.socket_world_transform,
                effect.render_below_entity,
                effect.elapsed_ms,
                effect.looping,
                effect.crit,
                entity_id,
                scene,
            );
        }
    }

    fn append_decorate_effects(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        effects: &[DecorateEffectRenderDescriptor],
        now_ms: u32,
        scene: &mut SceneQueue,
    ) {
        let Some(vfs) = inputs.vfs else {
            return;
        };
        for (idx, desc) in effects.iter().enumerate() {
            let sfx_raw = jx2_render::encode_gbk_bytes(&desc.effect_path);
            let world_mps = (
                desc.socket_world_transform[3][0].round() as i32,
                desc.socket_world_transform[3][1].round() as i32,
            );
            let height = desc.socket_world_transform[3][2].round() as i32;
            let _ = self.evaluate_3e_emitter_quads(
                ctx,
                vfs,
                inputs.camera,
                &sfx_raw,
                world_mps,
                height,
                0,
                false,
                Some(desc.socket_world_transform),
                false,
                now_ms as f32,
                true,
                false,
                DECORATE_EFFECT_ENTITY_ID_BASE | (idx as u64),
                scene,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_3e_emitter_quads(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        camera: &IsometricCamera,
        sfx_raw: &[u8],
        world_mps: (i32, i32),
        height: i32,
        dir: u8,
        rotate_by_dir: bool,
        socket_world_transform: Option<[[f32; 4]; 4]>,
        render_below_entity: bool,
        elapsed_ms: f32,
        looping: bool,
        crit: bool,
        entity_id: u64,
        scene: &mut SceneQueue,
    ) -> Option<usize> {
        let resolved_path = resolve_sfx_virtual_path(sfx_raw, crit)?;
        let path = resolved_path.as_slice();
        let zoom_scale = camera.zoom_scale().max(0.01);
        let layer = if render_below_entity {
            SceneLayer::Ground
        } else {
            SceneLayer::WorldEntity
        };
        let base_mps = socket_world_transform.map_or(
            WorldMpsCoord::new(world_mps.0, world_mps.1, height),
            |sock| {
                WorldMpsCoord::new(
                    sock[3][0].round() as i32,
                    sock[3][1].round() as i32,
                    sock[3][2].round() as i32,
                )
            },
        );
        let base_screen = camera.world_to_screen(base_mps);

        if raw_ends_with_ascii_ci(path, b".spr") {
            let spr_hash = jx2_vfs::hash_bytes(path);
            if spr_hash == 0 {
                return None;
            }
            let frame = self.resolve_spr_frame_raw(ctx, vfs, spr_hash, path, elapsed_ms)?;
            let w = frame.width.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let h = frame.height.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let sort_key =
                calculate_isometric_sort_key(f64::from(base_mps.y), f64::from(base_mps.z));
            let depth_z = camera.project_isometric_depth(
                base_mps.y as f32,
                base_mps.z as f32,
                ISOMETRIC_DEPTH_RANGE,
            );
            push_centered_sprite_quad(
                scene,
                layer,
                sort_key,
                entity_id,
                base_screen.x,
                base_screen.y,
                w,
                h,
                [1.0, 1.0, 1.0, 1.0],
                frame.tex_key,
                BlendMode::Additive,
                true,
                depth_z,
            );
            return Some(1);
        }

        if raw_ends_with_ascii_ci(path, b".3e") {
            let effect = self.resolve_3e_effect(vfs, path)?;

            if !looping && effect.duration_ms > 0 && elapsed_ms > effect.duration_ms as f32 {
                return Some(0);
            }
            let track_time_ms = evaluate_track_time_ms(elapsed_ms, effect.duration_ms, looping);
            let mut emitted = 0usize;
            let mut resolved_any_asset = false;

            for emitter in &effect.emitters {
                let spr_frame = emitter
                    .spr_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .and_then(|spr_path| {
                        let spr_hash = hash_gbk_path(spr_path);
                        (spr_hash != 0).then(|| {
                            self.resolve_spr_frame_gbk(
                                ctx,
                                vfs,
                                spr_hash,
                                spr_path,
                                elapsed_ms,
                                emitter.tex_fps,
                                emitter.tex_loop,
                                effect.duration_ms,
                            )
                        })?
                    });

                if spr_frame.is_some() {
                    resolved_any_asset = true;
                } else if emitter.emitter_type != 6 {
                    continue;
                }

                let pos_delta = sample_vec3_track(
                    &emitter.tracks.pos_times,
                    &emitter.tracks.pos_values,
                    track_time_ms,
                    [0.0, 0.0, 0.0],
                );
                let pos = [
                    emitter.base_offset[0] + pos_delta[0],
                    emitter.base_offset[1] + pos_delta[1],
                    emitter.base_offset[2] + pos_delta[2],
                ];
                let rot_y = sample_scalar_track(
                    &emitter.tracks.rotation_y_times,
                    &emitter.tracks.rotation_y_values,
                    track_time_ms,
                    0.0,
                );
                let scale_xyz = sample_vec3_track(
                    &emitter.tracks.scale_xyz_times,
                    &emitter.tracks.scale_xyz_values,
                    track_time_ms,
                    [1.0, 1.0, 1.0],
                );
                if !scale_xyz[0].is_finite()
                    || !scale_xyz[1].is_finite()
                    || !scale_xyz[2].is_finite()
                {
                    continue;
                }

                let base_color =
                    evaluate_emitter_color(&emitter.tracks, emitter.color_bias, track_time_ms);
                if base_color[3] <= 0.0 {
                    continue;
                }

                let blend_mode = emitter.blend_mode();
                let color = if emitter.is_bright_additive() {
                    [
                        (base_color[0] * 2.0).clamp(0.0, 2.0),
                        (base_color[1] * 2.0).clamp(0.0, 2.0),
                        (base_color[2] * 2.0).clamp(0.0, 2.0),
                        base_color[3],
                    ]
                } else {
                    base_color
                };
                // Ground-layer emitters (`SFXPos == 0`) must stay in pass 1 so `WorldEntity` occludes them.
                let depth_test = render_below_entity || emitter.depth_test_enabled();
                let tex_key = spr_frame.map(|f| f.tex_key);
                let sort_key_from_transform = |m: &[[f32; 4]; 4]| {
                    calculate_isometric_sort_key(f64::from(m[3][1]), f64::from(m[3][2]))
                };
                let effective_dir = if rotate_by_dir { dir } else { 0 };
                let resolve_3d_transform =
                    |x_pitch: f32, scale: [f32; 3], pivot: [f32; 3]| -> [[f32; 4]; 4] {
                        if let Some(sock) = socket_world_transform {
                            build_3e_socket_world_transform_with_pivot(
                                sock, pos, rot_y, x_pitch, scale, pivot,
                            )
                        } else {
                            build_3e_world_transform_with_pivot(
                                world_mps,
                                height,
                                effective_dir,
                                pos,
                                rot_y,
                                x_pitch,
                                scale,
                                pivot,
                            )
                        }
                    };

                let raw_w = if emitter.base_size[0].is_finite() && emitter.base_size[0] > 0.0 {
                    emitter.base_size[0]
                } else {
                    spr_frame
                        .map_or(MIN_MISSILE_SPRITE_DIM_PX, |f| f.width)
                        .max(MIN_MISSILE_SPRITE_DIM_PX)
                };
                let raw_h = if emitter.base_size[1].is_finite() && emitter.base_size[1] > 0.0 {
                    emitter.base_size[1]
                } else {
                    spr_frame
                        .map_or(MIN_MISSILE_SPRITE_DIM_PX, |f| f.height)
                        .max(MIN_MISSILE_SPRITE_DIM_PX)
                };

                match emitter.emitter_type {
                    1 | 2 => {
                        let hw = raw_w * 0.5 * scale_xyz[0];
                        let hh = raw_h * 0.5 * scale_xyz[1];
                        if scale_xyz[0].abs() <= 1e-6
                            || scale_xyz[1].abs() <= 1e-6
                            || hw.abs() <= 1e-6
                            || hh.abs() <= 1e-6
                        {
                            continue;
                        }
                        let x_pitch = if emitter.emitter_type == 1 {
                            FRAC_PI_2
                        } else {
                            0.0
                        };
                        let pivot = sample_vec3_track(
                            &emitter.tracks.rotation_pivot_times,
                            &emitter.tracks.rotation_pivot_values,
                            track_time_ms,
                            [0.0, 0.0, 0.0],
                        );
                        let world_transform = resolve_3d_transform(x_pitch, [hw, hh, 1.0], pivot);
                        let sort_key = sort_key_from_transform(&world_transform);
                        scene.push_vfx_mesh(
                            layer,
                            sort_key,
                            entity_id,
                            Arc::clone(&self.unit_quad_mesh),
                            empty_pose(),
                            tex_key,
                            world_transform,
                            blend_mode,
                            color,
                            depth_test,
                        );
                        emitted += 1;
                    }
                    3 => {
                        let radius = emitter.base_size[0];
                        if !radius.is_finite() || radius <= 0.0 {
                            continue;
                        }
                        let sx = scale_xyz[0];
                        let sy = scale_xyz[1];
                        let sz = scale_xyz[2];
                        if sx.abs() <= 1e-6 || sy.abs() <= 1e-6 || sz.abs() <= 1e-6 {
                            continue;
                        }
                        let mesh = self.cached_unit_sphere_mesh(emitter.seg_u, emitter.seg_v);
                        let world_transform = resolve_3d_transform(
                            0.0,
                            [radius * sx, radius * sy, radius * sz],
                            [0.0, 0.0, 0.0],
                        );
                        let sort_key = sort_key_from_transform(&world_transform);
                        scene.push_vfx_mesh(
                            layer,
                            sort_key,
                            entity_id,
                            mesh,
                            empty_pose(),
                            tex_key,
                            world_transform,
                            blend_mode,
                            color,
                            depth_test,
                        );
                        emitted += 1;
                    }
                    4 => {
                        let top_r = emitter.base_size[0].max(0.0) * scale_xyz[0];
                        let bottom_r = emitter.base_size[1].max(0.0) * scale_xyz[1];
                        let half_h = emitter.base_height.max(0.0) * 0.5 * scale_xyz[2];
                        if !top_r.is_finite()
                            || !bottom_r.is_finite()
                            || !half_h.is_finite()
                            || (top_r.abs() <= 1e-6 && bottom_r.abs() <= 1e-6)
                            || (half_h.abs() <= 1e-6 && (top_r - bottom_r).abs() <= f32::EPSILON)
                        {
                            continue;
                        }
                        let max_r = top_r.abs().max(bottom_r.abs());
                        let q_top =
                            ((top_r / max_r) * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
                        let q_bottom =
                            ((bottom_r / max_r) * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
                        let mesh = self.cached_unit_cylinder_mesh(emitter.seg_u, q_top, q_bottom);
                        let world_transform =
                            resolve_3d_transform(0.0, [max_r, half_h, max_r], [0.0, 0.0, 0.0]);
                        let sort_key = sort_key_from_transform(&world_transform);
                        scene.push_vfx_mesh(
                            layer,
                            sort_key,
                            entity_id,
                            mesh,
                            empty_pose(),
                            tex_key,
                            world_transform,
                            blend_mode,
                            color,
                            depth_test,
                        );
                        emitted += 1;
                    }
                    5 => {
                        let Some(frame) = spr_frame else {
                            continue;
                        };
                        let w = raw_w * scale_xyz[0] * zoom_scale;
                        let h = raw_h * scale_xyz[1] * zoom_scale;
                        if scale_xyz[0].abs() <= 1e-6
                            || scale_xyz[1].abs() <= 1e-6
                            || w.abs() <= 1e-6
                            || h.abs() <= 1e-6
                        {
                            continue;
                        }
                        let cx = base_screen.x + pos[0] * zoom_scale;
                        let cy = base_screen.y + (-pos[2] * 0.5 - pos[1]) * zoom_scale;
                        let (sprite_world_y, sprite_world_z) =
                            if let Some(sock) = socket_world_transform {
                                (sock[3][1] - pos[2], sock[3][2] + pos[1])
                            } else {
                                (world_mps.1 as f32 - pos[2], height as f32 + pos[1])
                            };
                        let sort_key = calculate_isometric_sort_key(
                            f64::from(sprite_world_y),
                            f64::from(sprite_world_z),
                        );
                        let depth_z = camera.project_isometric_depth(
                            sprite_world_y,
                            sprite_world_z,
                            ISOMETRIC_DEPTH_RANGE,
                        );
                        push_centered_sprite_quad(
                            scene,
                            layer,
                            sort_key,
                            entity_id,
                            cx,
                            cy,
                            w,
                            h,
                            color,
                            frame.tex_key,
                            blend_mode,
                            depth_test,
                            depth_z,
                        );
                        emitted += 1;
                    }
                    6 => {
                        let Some(mesh_path) = emitter
                            .mesh_path
                            .as_deref()
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                        else {
                            continue;
                        };
                        let sx = scale_xyz[0];
                        let sy = scale_xyz[1];
                        if sx.abs() <= 1e-6 || sy.abs() <= 1e-6 {
                            continue;
                        }
                        let ani_path = emitter
                            .ani_path
                            .as_deref()
                            .map(str::trim)
                            .filter(|p| !p.is_empty());
                        let Some(evaluated) = self.evaluate_type6_mesh(
                            vfs,
                            mesh_path,
                            ani_path,
                            track_time_ms,
                            effect.duration_ms,
                            looping,
                        ) else {
                            continue;
                        };
                        resolved_any_asset = true;
                        // See docs/evidence/skill-animation-and-3e-sfx-rendering.md (Addendum 2026-12-11, `0x10036724`).
                        let world_transform =
                            resolve_3d_transform(0.0, [sx, sy, sx], [0.0, 0.0, 0.0]);
                        let sort_key = sort_key_from_transform(&world_transform);
                        scene.push_vfx_morphed_mesh(
                            layer,
                            sort_key,
                            entity_id,
                            evaluated.mesh,
                            evaluated.pose,
                            evaluated.morph_overrides,
                            tex_key,
                            world_transform,
                            blend_mode,
                            color,
                            depth_test,
                        );
                        emitted += 1;
                    }
                    _ => {}
                }
            }

            return resolved_any_asset.then_some(emitted);
        }

        self.note_missing_texture(
            jx2_vfs::hash_bytes(path),
            "unsupported missile sfx extension",
        );
        None
    }

    fn resolve_3e_effect(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &[u8],
    ) -> Option<Arc<Effect3eFile>> {
        let raw_hash = jx2_vfs::hash_bytes(path);
        if raw_hash == 0 || self.missing_textures.contains(&raw_hash) {
            return None;
        }
        if let Some(cached) = self.effect_3e_cache.get(&raw_hash, self.frame_counter) {
            return Some(Arc::clone(cached));
        }
        let parsed = read_raw_vfs_bytes(vfs, path, raw_hash)
            .and_then(|bytes| Effect3eFile::parse(&bytes).ok());
        let Some(parsed) = parsed else {
            self.note_missing_texture(raw_hash, ".3e missing or parse failed");
            return None;
        };
        let arc = Arc::new(parsed);
        self.effect_3e_cache
            .insert(raw_hash, Arc::clone(&arc), self.frame_counter);
        Some(arc)
    }

    fn resolve_spr_frame_raw(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        raw_path: &[u8],
        elapsed_ms: f32,
    ) -> Option<CachedSprFrame> {
        if !self.spr_cache.contains_key(&spr_hash, self.frame_counter) {
            if self.missing_textures.contains(&spr_hash) {
                return None;
            }
            let spr = read_raw_vfs_bytes(vfs, raw_path, spr_hash)
                .and_then(|bytes| SprFile::parse(&bytes).ok())
                .filter(|s| s.frame_count() > 0);
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(
                spr_hash,
                (
                    spr,
                    (!raw_path.is_empty()).then(|| decode_gbk_text(raw_path)),
                ),
                self.frame_counter,
            );
        }
        self.decode_cached_spr_frame(ctx, vfs, spr_hash, elapsed_ms, None, 0, 0)
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_spr_frame_gbk(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        spr_path: &str,
        elapsed_ms: f32,
        tex_fps: f32,
        tex_loop: u32,
        effect_duration_ms: u32,
    ) -> Option<CachedSprFrame> {
        if !self.spr_cache.contains_key(&spr_hash, self.frame_counter) {
            if self.missing_textures.contains(&spr_hash) {
                return None;
            }
            let spr = read_vfs_gbk(vfs, spr_path)
                .ok()
                .and_then(|bytes| SprFile::parse(&bytes).ok())
                .filter(|s| s.frame_count() > 0);
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".3e spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(
                spr_hash,
                (spr, Some(spr_path.to_owned())),
                self.frame_counter,
            );
        }
        self.decode_cached_spr_frame(
            ctx,
            vfs,
            spr_hash,
            elapsed_ms,
            Some(tex_fps),
            tex_loop,
            effect_duration_ms,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_cached_spr_frame(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        elapsed_ms: f32,
        tex_fps: Option<f32>,
        tex_loop: u32,
        effect_duration_ms: u32,
    ) -> Option<CachedSprFrame> {
        let (spr, fallback_path) = self.spr_cache.get(&spr_hash, self.frame_counter)?;
        let frame_count = spr.frame_count().max(1);
        // `represent3.dll 0x1001e9ca`: when `tex_fps > 0`, frame step is `spr.interval * tex_fps` ms;
        // when `tex_fps <= 0` (`0x1001e9a8`), use `effect_duration_ms / frame_count`, adding `tex_loop` as start offset.
        let frame_interval_ms = match tex_fps {
            Some(fps) if fps > 0.0 && fps.is_finite() => f32::from(spr.interval().max(1)) * fps,
            Some(_) if effect_duration_ms > 0 => effect_duration_ms as f32 / frame_count as f32,
            Some(_) => 1000.0 / 18.0,
            None => {
                let interval = spr.interval();
                if interval == 0 {
                    DEFAULT_TICK_MS
                } else {
                    f32::from(interval) * DEFAULT_TICK_MS
                }
            }
        };
        let step = if frame_count <= 1 || !frame_interval_ms.is_finite() || frame_interval_ms <= 0.0
        {
            0
        } else {
            let ratio = elapsed_ms.max(0.0) / frame_interval_ms.max(1e-3);
            if ratio >= usize::MAX as f32 {
                0
            } else {
                ratio as usize
            }
        };
        let frame_idx = (step.wrapping_add(tex_loop as usize)) % frame_count;

        if let Some(&cached) = self
            .spr_frame_cache
            .get(&(spr_hash, frame_idx), self.frame_counter)
        {
            if self.tex_cache.get_view(cached.tex_key).is_some() {
                return Some(cached);
            }
        }

        let Ok(decoded) = spr.decode_frame_with_vfs(vfs, frame_idx, fallback_path.as_deref())
        else {
            self.note_missing_texture(spr_hash, ".spr frame decode failed");
            return None;
        };
        if decoded.width == 0 || decoded.height == 0 || decoded.rgba.is_empty() {
            return None;
        }
        let tex_key = spr_frame_tex_key(spr_hash, frame_idx);
        self.tex_cache.upload_rgba8(
            ctx.device(),
            ctx.queue(),
            tex_key,
            u32::from(decoded.width),
            u32::from(decoded.height),
            &decoded.rgba,
        );
        let cached = CachedSprFrame {
            tex_key,
            width: f32::from(decoded.width),
            height: f32::from(decoded.height),
        };
        self.spr_frame_cache
            .insert((spr_hash, frame_idx), cached, self.frame_counter);
        Some(cached)
    }

    fn resolve_mesh_gbk(
        &mut self,
        vfs: &VirtualFileSystem,
        mesh_path: &str,
    ) -> Option<Arc<MeshFile>> {
        let hash = hash_gbk_path(mesh_path);
        if hash == 0 {
            return None;
        }
        if let Some(cached) = self.mesh_cache.get(&hash, self.frame_counter) {
            return cached.as_ref().map(Arc::clone);
        }
        let parsed = read_vfs_gbk(vfs, mesh_path)
            .ok()
            .and_then(|bytes| MeshFile::parse(&bytes).ok())
            .map(Arc::new);
        if parsed.is_none() {
            self.note_missing_texture(hash, ".3e mesh missing or parse failed");
        }
        self.mesh_cache
            .insert(hash, parsed.as_ref().map(Arc::clone), self.frame_counter);
        parsed
    }

    fn resolve_ani_gbk(
        &mut self,
        vfs: &VirtualFileSystem,
        ani_path: &str,
    ) -> Option<Arc<AnimationSetFile>> {
        let hash = hash_gbk_path(ani_path);
        if hash == 0 {
            return None;
        }
        if let Some(cached) = self.ani_cache.get(&hash, self.frame_counter) {
            return cached.as_ref().map(Arc::clone);
        }
        let parsed = read_vfs_gbk(vfs, ani_path)
            .ok()
            .and_then(|bytes| AnimationSetFile::parse(&bytes).ok())
            .map(Arc::new);
        if parsed.is_none() {
            self.note_missing_texture(hash, ".3e ani missing or parse failed");
        }
        self.ani_cache
            .insert(hash, parsed.as_ref().map(Arc::clone), self.frame_counter);
        parsed
    }

    fn cached_unit_sphere_mesh(&mut self, seg_u: u32, seg_v: u32) -> Arc<MeshFile> {
        let stacks = (if seg_u >= 3 { seg_u } else { 12 }).min(48);
        let slices = (if seg_v >= 3 { seg_v } else { 16 }).min(48);
        Arc::clone(
            self.unit_sphere_cache
                .entry((stacks, slices))
                .or_insert_with(|| Arc::new(build_unit_sphere_mesh(stacks, slices))),
        )
    }

    fn cached_unit_cylinder_mesh(
        &mut self,
        seg_u: u32,
        q_top: i16,
        q_bottom: i16,
    ) -> Arc<MeshFile> {
        let slices = (if seg_u >= 3 { seg_u } else { 16 }).min(48);
        Arc::clone(
            self.unit_cylinder_cache
                .entry((slices, q_top, q_bottom))
                .or_insert_with(|| {
                    Arc::new(build_unit_cylinder_mesh(
                        slices,
                        f32::from(q_top) / 1000.0,
                        f32::from(q_bottom) / 1000.0,
                    ))
                }),
        )
    }

    fn evaluate_type6_mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        mesh_path: &str,
        ani_path: Option<&str>,
        track_time_ms: f32,
        effect_duration_ms: u32,
        looping: bool,
    ) -> Option<EvaluatedType6Mesh> {
        let mesh_hash = hash_gbk_path(mesh_path);
        if mesh_hash == 0 {
            return None;
        }
        let ani_hash = ani_path.map_or(0, hash_gbk_path);
        let cache_key = (mesh_hash, ani_hash);

        if !self
            .type6_model_cache
            .contains_key(&cache_key, self.frame_counter)
        {
            let mesh = self.resolve_mesh_gbk(vfs, mesh_path)?;
            let ani = ani_path.and_then(|p| self.resolve_ani_gbk(vfs, p));
            let mut model = Model3D::new(Arc::clone(&mesh), None, ani.clone());
            if let Some(first_clip) = ani.as_ref().and_then(|a| a.clips.first()) {
                let clip_name = first_clip.name.clone();
                model.set_clip(&clip_name);
            }
            self.type6_model_cache
                .insert(cache_key, model, self.frame_counter);
        }

        let model = self
            .type6_model_cache
            .get_mut(&cache_key, self.frame_counter)?;
        if let Some(first_clip) = model.anim_set.as_ref().and_then(|a| a.clips.first()) {
            let clip_dur = first_clip.total_duration_ms();
            model.set_looping(looping);
            model.elapsed_ms = if effect_duration_ms > 0 && clip_dur > 0.0 {
                (track_time_ms / (effect_duration_ms as f32)) * clip_dur
            } else {
                track_time_ms
            };

            if let Some(morph_overrides) = model.evaluate_morph_overrides() {
                return Some(EvaluatedType6Mesh {
                    mesh: Arc::clone(&model.mesh),
                    pose: empty_pose(),
                    morph_overrides,
                });
            }
        }

        let pose = model.evaluate_pose();
        Some(EvaluatedType6Mesh {
            mesh: Arc::clone(&model.mesh),
            pose,
            morph_overrides: Vec::new(),
        })
    }

    fn get_or_load_time_ambient(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
    ) -> TimeAmbientTable {
        if let Some(cached) = self.time_ambient {
            return cached;
        }
        let Some(vfs) = vfs else {
            return TimeAmbientTable::default();
        };
        let table = vfs
            .read(r"\config.ini")
            .or_else(|_| vfs.read("config.ini"))
            .map(|bytes| TimeAmbientTable::from_ini_bytes(&bytes))
            .unwrap_or_default();
        self.time_ambient = Some(table);
        table
    }

    fn resolve_weather_config(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        weather_id: u8,
    ) -> Option<WeatherConfig> {
        if weather_id == 0xff {
            return None;
        }
        if self.weather_table.is_none() {
            if let Some(vfs) = vfs {
                if let Ok(bytes) = read_vfs_gbk(vfs, WEATHER_INI_PATH) {
                    self.weather_table = Some(WeatherTable::parse_ini(&bytes));
                }
            }
        }
        let cfg = self.weather_table.as_ref()?.get(weather_id)?.clone();
        (cfg.particle_num > 0).then_some(cfg)
    }

    fn update_blade_trails(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        descs: &[BladeTrailRenderDescriptor],
        now_ms: u32,
    ) {
        self.trail_vertices_scratch.clear();
        self.trail_batches_scratch.clear();
        if descs.is_empty() && self.active_blade_trails.is_empty() {
            return;
        }
        let now_f32 = now_ms as f32;
        for desc in descs {
            let config = self.resolve_blade_config(vfs, &desc.blade);
            let blade_binary = self.resolve_blade_binary(vfs, &desc.blade_ani, &desc.blade);
            let texture_key = self.resolve_blade_mtl_texture(
                ctx,
                vfs,
                &desc.blade_mtl,
                &config.texture_path,
                desc.elapsed_ms,
            );
            let slots: [(u8, Option<[[f32; 4]; 4]>); 2] = match desc.weapon_hand_mode {
                1 => [(1, desc.socket_hl), (0, None)],
                2 => [(0, desc.socket_hr), (1, desc.socket_hl)],
                _ => [(0, desc.socket_hr), (1, None)],
            };
            for (slot, sock_opt) in slots {
                let Some(sock) = sock_opt else {
                    continue;
                };
                let key = (desc.entity_dw_id, slot);
                let entry =
                    self.active_blade_trails
                        .entry(key)
                        .or_insert_with(|| ActiveBladeTrailState {
                            cast_seq: desc.cast_seq,
                            trail: BladeTrail::new(config.clone()),
                            texture_key,
                            screen_blend: desc.screen_blend,
                        });
                if entry.cast_seq != desc.cast_seq {
                    entry.cast_seq = desc.cast_seq;
                    entry.trail.clear();
                    entry.trail.config = config.clone();
                }
                entry.texture_key = texture_key;
                entry.screen_blend = desc.screen_blend;

                let (base_pos, tip_pos) = if let Some(frame) = blade_binary
                    .as_deref()
                    .and_then(|b| sample_blade_binary_frame(b, desc.elapsed_ms))
                {
                    (
                        transform_row_vec3(frame.base, &sock),
                        transform_row_vec3(frame.tip, &sock),
                    )
                } else {
                    (
                        [sock[3][0], sock[3][1], sock[3][2]],
                        [
                            sock[3][0] + sock[0][0] * 75.0,
                            sock[3][1] + sock[0][1] * 75.0,
                            sock[3][2] + sock[0][2] * 75.0,
                        ],
                    )
                };
                entry.trail.push_sample(tip_pos, base_pos, now_f32);
            }
        }

        self.active_blade_trails.retain(|_, state| {
            state.trail.update(now_f32);
            !state.trail.samples().is_empty()
        });
        for state in self.active_blade_trails.values() {
            let verts = state.trail.generate_ribbon_mesh(now_f32);
            if verts.is_empty() {
                continue;
            }
            let start = self.trail_vertices_scratch.len();
            self.trail_vertices_scratch.extend(verts);
            let end = self.trail_vertices_scratch.len();
            self.trail_batches_scratch
                .push((start..end, state.texture_key, state.screen_blend));
        }
    }

    fn resolve_blade_binary(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_ani: &str,
        blade_fallback: &str,
    ) -> Option<Arc<BladeBinaryFile>> {
        let vfs = vfs?;
        if let Some(vpath) = resolve_blade_ani_path(blade_ani) {
            if let Some(bin) = self.load_blade_binary_cached(vfs, &vpath) {
                if !bin.frames.is_empty() {
                    return Some(bin);
                }
            }
        }
        let vpath = resolve_blade_path(blade_fallback)?;
        let bin = self.load_blade_binary_cached(vfs, &vpath)?;
        (!bin.frames.is_empty()).then_some(bin)
    }

    fn load_blade_binary_cached(
        &mut self,
        vfs: &VirtualFileSystem,
        vpath: &str,
    ) -> Option<Arc<BladeBinaryFile>> {
        let hash = hash_gbk_path(vpath);
        if let Some(cached) = self.blade_binary_cache.get(&hash, self.frame_counter) {
            return cached.clone();
        }
        let parsed = read_vfs_gbk(vfs, vpath).ok().and_then(|bytes| {
            if bytes.len() < 4
                || u32::from_le_bytes(bytes[..4].try_into().ok()?) != BLADE_BINARY_MAGIC
            {
                return None;
            }
            BladeBinaryFile::parse(&bytes).ok().map(Arc::new)
        });
        self.blade_binary_cache
            .insert(hash, parsed.clone(), self.frame_counter);
        parsed
    }

    fn resolve_blade_mtl_texture(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_mtl: &str,
        config_texture_path: &str,
        elapsed_ms: f32,
    ) -> Option<u32> {
        let vfs = vfs?;
        let raw = if !blade_mtl.trim().is_empty() {
            blade_mtl
        } else {
            config_texture_path
        };
        let vpath = resolve_blade_mtl_path(raw)?;
        let hash = hash_gbk_path(&vpath);
        if let Some(cached) = self.blade_mtl_tex_cache.get(&hash, self.frame_counter) {
            match *cached {
                Some(key) if self.tex_cache.get_view(key).is_some() => return Some(key),
                None => return None,
                Some(_) => {}
            }
        }
        let lower = vpath.to_ascii_lowercase();
        let resolved = if lower.ends_with(".mtl") {
            let bytes = read_vfs_gbk(vfs, &vpath).ok();
            let mtl = bytes.as_deref().and_then(|b| MaterialFile::parse(b).ok());
            mtl.as_ref()
                .and_then(|m| m.subsets.first())
                .and_then(|subset| resolve_subset_texture_paths(vfs, &vpath, subset))
                .and_then(|(diffuse_path, opacity_path)| {
                    let tex_key = subset_texture_cache_key(&diffuse_path, opacity_path.as_deref());
                    if self.tex_cache.get_view(tex_key).is_none() {
                        let img = decode_subset_texture_rgba(
                            vfs,
                            &diffuse_path,
                            opacity_path.as_deref(),
                        )?;
                        self.tex_cache.upload_rgba8_with_mips(
                            ctx.device(),
                            ctx.queue(),
                            tex_key,
                            img.width,
                            img.height,
                            &img.rgba,
                        );
                    }
                    Some(tex_key)
                })
        } else if lower.ends_with(".tga") {
            if self.tex_cache.get_view(hash).is_some() {
                Some(hash)
            } else {
                read_vfs_gbk(vfs, &vpath)
                    .ok()
                    .and_then(|bytes| decode_tga(&bytes).ok())
                    .filter(|img| img.width > 0 && img.height > 0 && !img.rgba.is_empty())
                    .map(|img| {
                        self.tex_cache.upload_rgba8_with_mips(
                            ctx.device(),
                            ctx.queue(),
                            hash,
                            img.width,
                            img.height,
                            &img.rgba,
                        );
                        hash
                    })
            }
        } else if lower.ends_with(".spr") {
            self.resolve_spr_frame_gbk(ctx, vfs, hash, &vpath, elapsed_ms, 0.0, 0, 0)
                .map(|frame| frame.tex_key)
        } else {
            None
        };
        self.blade_mtl_tex_cache
            .insert(hash, resolved, self.frame_counter);
        resolved
    }

    fn resolve_blade_config(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_raw: &str,
    ) -> BladeTrailConfig {
        let Some(vpath) = resolve_blade_path(blade_raw) else {
            return BladeTrailConfig::default();
        };
        let hash = hash_gbk_path(&vpath);
        if let Some(cached) = self.blade_config_cache.get(&hash, self.frame_counter) {
            return cached.clone();
        }
        let cfg = vfs
            .and_then(|fs| read_vfs_gbk(fs, &vpath).ok())
            .and_then(|bytes| BladeTrailConfig::parse_ini(&bytes).ok())
            .unwrap_or_default();
        self.blade_config_cache
            .insert(hash, cfg.clone(), self.frame_counter);
        cfg
    }

    fn append_entity_shadows(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        vfs: Option<&Arc<VirtualFileSystem>>,
        shadows: &[EntityShadowDescriptor],
        scene: &mut SceneQueue,
    ) {
        let zoom_scale = camera.zoom_scale().max(0.01);
        for sh in shadows {
            let cfg = &sh.config;
            if cfg.shadow_type == 0 {
                continue;
            }
            let tex_key = self.ensure_shadow_texture(ctx, vfs, sh.shadow_size, cfg);
            let color = [
                f32::from(cfg.color[1]) / 255.0,
                f32::from(cfg.color[2]) / 255.0,
                f32::from(cfg.color[3]) / 255.0,
                f32::from(cfg.color[0]) / 255.0,
            ];
            let entity_id = SHADOW_ENTITY_ID_BASE | u64::from(sh.entity_dw_id);
            if cfg.rotation.abs() > 1e-4 {
                let world_transform = build_3e_world_transform_with_pivot(
                    sh.world_mps,
                    sh.map_z,
                    0,
                    [0.0; 3],
                    cfg.rotation.to_radians(),
                    FRAC_PI_2,
                    [cfg.size * 0.5, cfg.size * 0.5, 1.0],
                    [0.0; 3],
                );
                scene.push_vfx_mesh(
                    SceneLayer::Ground,
                    sh.sort_key,
                    entity_id,
                    Arc::clone(&self.unit_quad_mesh),
                    empty_pose(),
                    Some(tex_key),
                    world_transform,
                    BlendMode::AlphaBlend,
                    color,
                    true,
                );
            } else {
                let screen = camera.world_to_screen(WorldMpsCoord::new(
                    sh.world_mps.0,
                    sh.world_mps.1,
                    sh.map_z,
                ));
                let w = cfg.size * zoom_scale;
                let h = cfg.size * 0.5 * zoom_scale;
                let depth_z = camera.project_isometric_depth(
                    sh.world_mps.1 as f32,
                    sh.map_z as f32,
                    ISOMETRIC_DEPTH_RANGE,
                );
                push_centered_sprite_quad(
                    scene,
                    SceneLayer::Ground,
                    sh.sort_key,
                    entity_id,
                    screen.x,
                    screen.y,
                    w,
                    h,
                    color,
                    tex_key,
                    BlendMode::AlphaBlend,
                    true,
                    depth_z,
                );
            }
        }
    }

    fn ensure_shadow_texture(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        shadow_size: u32,
        cfg: &ShadowConfig,
    ) -> u32 {
        let default_path = ShadowConfig::default_for_size(shadow_size)
            .map(|d| d.file_name)
            .unwrap_or_default();
        let tex_key = if cfg.file_name.trim().is_empty()
            || cfg.file_name.eq_ignore_ascii_case(&default_path)
        {
            SHADOW_TEX_KEY_BASE | shadow_size
        } else {
            SHADOW_TEX_KEY_BASE | (hash_gbk_path(&cfg.file_name) & 0x00FF_FFFF)
        };
        if self.tex_cache.get_view(tex_key).is_none() {
            let lower = cfg.file_name.to_ascii_lowercase();
            let decoded: Option<(u32, u32, Vec<u8>)> = vfs
                .and_then(|fs| read_vfs_gbk(fs, &cfg.file_name).ok())
                .and_then(|bytes| {
                    if lower.ends_with(".png") {
                        jx2_render::decode_png(&bytes)
                            .ok()
                            .map(|i| (i.width, i.height, i.rgba))
                    } else if lower.ends_with(".tga") {
                        decode_tga(&bytes).ok().map(|i| (i.width, i.height, i.rgba))
                    } else if lower.ends_with(".spr") {
                        SprFile::parse(&bytes)
                            .ok()
                            .and_then(|s| s.decode_frame(0).ok())
                            .map(|f| (u32::from(f.width), u32::from(f.height), f.rgba))
                    } else {
                        None
                    }
                })
                .filter(|(w, h, rgba)| *w > 0 && *h > 0 && !rgba.is_empty());
            if let Some((w, h, rgba)) = decoded {
                self.tex_cache
                    .upload_rgba8(ctx.device(), ctx.queue(), tex_key, w, h, &rgba);
            } else {
                const DIM: u32 = 32;
                let rgba = build_radial_shadow_rgba8(DIM);
                self.tex_cache
                    .upload_rgba8(ctx.device(), ctx.queue(), tex_key, DIM, DIM, &rgba);
            }
        }
        tex_key
    }

    fn append_entity_afterimages(
        &mut self,
        main_scene: &SceneQueue,
        targets: &[AfterimageTargetDescriptor],
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let active_ids: HashSet<u32> = targets.iter().map(|t| t.entity_dw_id).collect();
        self.entity_afterimages
            .retain(|dw_id, _| active_ids.contains(dw_id));

        let now_f32 = now_ms as f32;
        for target in targets {
            let entity_id_u64 = u64::from(target.entity_dw_id);
            let meshes: Vec<SceneMeshItem> = main_scene
                .items()
                .iter()
                .filter(|entry| entry.entity_id == entity_id_u64)
                .filter_map(|entry| match &entry.item {
                    SceneItem::Mesh(m) => Some(m.clone()),
                    SceneItem::Sprite(_) => None,
                })
                .collect();
            let trail = self
                .entity_afterimages
                .entry(target.entity_dw_id)
                .or_insert_with(|| {
                    AfterimageTrail::new(target.blur_num as usize, target.blur_interval_ms as f32)
                });
            trail.max_snapshots = (target.blur_num as usize).max(1);
            trail.interval_ms = (target.blur_interval_ms as f32).max(1.0);
            if !meshes.is_empty() {
                trail.push_snapshot(meshes, now_f32);
            }
            let lifetime_ms = (trail.max_snapshots as f32) * trail.interval_ms * 1.5;
            trail.update(now_f32, lifetime_ms);

            for (snapshot_meshes, alpha) in trail.iter_with_alpha() {
                for mesh in snapshot_meshes {
                    let mut ghost = mesh.clone();
                    ghost.blend_mode = BlendMode::AlphaBlend;
                    ghost.tint = [1.0, 1.0, 1.0, alpha];
                    let sort_key = calculate_isometric_sort_key(
                        f64::from(ghost.world_transform[3][1]) - 0.5,
                        f64::from(ghost.world_transform[3][2]),
                    );
                    vfx_scene.push(
                        SceneLayer::WorldEntity,
                        sort_key,
                        entity_id_u64,
                        SceneItem::Mesh(ghost),
                    );
                }
            }
        }
    }

    fn resolve_missile_afterimage_layers(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        sfx_raw: &[u8],
        elapsed_ms: f32,
    ) -> Vec<(u32, f32, f32, BlendMode)> {
        if let Some((vfs, resolved_path)) =
            vfs.and_then(|fs| resolve_sfx_virtual_path(sfx_raw, false).map(|p| (fs, p)))
        {
            let path = resolved_path.as_slice();
            if raw_ends_with_ascii_ci(path, b".spr") {
                let spr_hash = jx2_vfs::hash_bytes(path);
                if spr_hash != 0 {
                    if let Some(frame) =
                        self.resolve_spr_frame_raw(ctx, vfs, spr_hash, path, elapsed_ms)
                    {
                        return vec![(
                            frame.tex_key,
                            frame.width.max(MIN_MISSILE_SPRITE_DIM_PX),
                            frame.height.max(MIN_MISSILE_SPRITE_DIM_PX),
                            BlendMode::AlphaBlend,
                        )];
                    }
                }
            } else if raw_ends_with_ascii_ci(path, b".3e") {
                if let Some(effect) = self.resolve_3e_effect(vfs, path) {
                    let mut layers = Vec::new();
                    for emitter in &effect.emitters {
                        let Some(spr_path) = emitter
                            .spr_path
                            .as_deref()
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                        else {
                            continue;
                        };
                        let spr_hash = hash_gbk_path(spr_path);
                        if spr_hash == 0 {
                            continue;
                        }
                        if let Some(frame) = self.resolve_spr_frame_gbk(
                            ctx,
                            vfs,
                            spr_hash,
                            spr_path,
                            elapsed_ms,
                            emitter.tex_fps,
                            emitter.tex_loop,
                            effect.duration_ms,
                        ) {
                            let w =
                                if emitter.base_size[0].is_finite() && emitter.base_size[0] > 0.0 {
                                    emitter.base_size[0]
                                } else {
                                    frame.width.max(MIN_MISSILE_SPRITE_DIM_PX)
                                };
                            let h =
                                if emitter.base_size[1].is_finite() && emitter.base_size[1] > 0.0 {
                                    emitter.base_size[1]
                                } else {
                                    frame.height.max(MIN_MISSILE_SPRITE_DIM_PX)
                                };
                            layers.push((frame.tex_key, w, h, emitter.blend_mode()));
                        }
                    }
                    if !layers.is_empty() {
                        return layers;
                    }
                }
            }
        }

        if self
            .tex_cache
            .get_view(MISSILE_BLUR_FALLBACK_TEX_KEY)
            .is_none()
        {
            const DIM: u32 = 32;
            let rgba = build_radial_shadow_rgba8(DIM);
            self.tex_cache.upload_rgba8(
                ctx.device(),
                ctx.queue(),
                MISSILE_BLUR_FALLBACK_TEX_KEY,
                DIM,
                DIM,
                &rgba,
            );
        }
        vec![(
            MISSILE_BLUR_FALLBACK_TEX_KEY,
            MIN_MISSILE_SPRITE_DIM_PX,
            MIN_MISSILE_SPRITE_DIM_PX,
            BlendMode::AlphaBlend,
        )]
    }

    fn append_missile_afterimages(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blurs: &[MissileBlurDescriptor],
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let mut trails = std::mem::take(&mut self.missile_afterimages);
        let active_keys: HashSet<MissileKey> = blurs.iter().map(|b| b.missile_key).collect();
        trails.retain(|key, _| active_keys.contains(key));

        let now_f32 = now_ms as f32;
        let zoom_scale = camera.zoom_scale().max(0.01);
        for blur in blurs {
            let trail = trails.entry(blur.missile_key).or_insert_with(|| {
                AfterimageTrail::new(blur.blur_num as usize, blur.blur_interval_ms as f32)
            });
            trail.max_snapshots = (blur.blur_num as usize).max(1);
            trail.interval_ms = (blur.blur_interval_ms as f32).max(1.0);
            trail.push_snapshot(blur.clone(), now_f32);
            let lifetime_ms = (trail.max_snapshots as f32) * trail.interval_ms * 1.5;
            trail.update(now_f32, lifetime_ms);

            let entity_id = MISSILE_ENTITY_ID_BASE | u64::from(blur.def_id);
            for (snap, alpha) in trail.iter_with_alpha() {
                let layers = self.resolve_missile_afterimage_layers(
                    ctx,
                    vfs,
                    &snap.sfx_raw,
                    snap.elapsed_ms,
                );
                let screen = camera.world_to_screen(WorldMpsCoord::new(
                    snap.world_mps.0,
                    snap.world_mps.1,
                    snap.height,
                ));
                let sort_key = calculate_isometric_sort_key(
                    f64::from(snap.world_mps.1) - 0.5,
                    f64::from(snap.height),
                );
                let depth_z = camera.project_isometric_depth(
                    snap.world_mps.1 as f32,
                    snap.height as f32,
                    ISOMETRIC_DEPTH_RANGE,
                );
                for (tex_key, base_w, base_h, blend_mode) in layers {
                    let w = base_w * 0.75 * zoom_scale;
                    let h = base_h * 0.75 * zoom_scale;
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::WorldEntity,
                        sort_key,
                        entity_id,
                        screen.x,
                        screen.y,
                        w,
                        h,
                        [1.0, 1.0, 1.0, alpha],
                        tex_key,
                        blend_mode,
                        true,
                        depth_z,
                    );
                }
            }
        }
        self.missile_afterimages = trails;
    }

    fn append_weather_particles(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        cfg: &WeatherConfig,
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let vp_w = camera.viewport_width.max(1) as f32;
        let vp_h = camera.viewport_height.max(1) as f32;
        let count = cfg.particle_num.min(256);
        let t_sec = now_ms as f32 * 0.001;

        match cfg.kind {
            WeatherKind::None => {}
            WeatherKind::Rain => {
                if !self.weather_tex_uploaded || self.tex_cache.get_view(WEATHER_TEX_KEY).is_none()
                {
                    let rgba = [255u8; 2 * 8 * 4];
                    self.tex_cache.upload_rgba8(
                        ctx.device(),
                        ctx.queue(),
                        WEATHER_TEX_KEY,
                        2,
                        8,
                        &rgba,
                    );
                    self.weather_tex_uploaded = true;
                }
                let down_speed = cfg.down_speed.abs().max(40.0);
                let wind_speed = cfg.wind_speed;
                let streak_h = (6.0 * cfg.len_rate.clamp(0.5, 4.0)).max(3.0);
                let streak_w = 2.0;
                let life_min = cfg.life_time_min.max(100.0) * 0.001;
                let life_max = cfg.life_time_max.max(cfg.life_time_min.max(100.0)) * 0.001;

                for i in 0..count {
                    let seed = i.wrapping_mul(2654435761);
                    let seed2 = seed.rotate_left(13).wrapping_mul(2246822519);
                    let x0 = (seed & 0xffff) as f32 / 65535.0 * vp_w;
                    let y0 = ((seed >> 16) & 0xffff) as f32 / 65535.0 * vp_h;
                    let u_life = (seed2 & 0xffff) as f32 / 65535.0;
                    let u_phase = ((seed2 >> 16) & 0xffff) as f32 / 65535.0;
                    let life_sec = (life_min + (life_max - life_min) * u_life).max(0.1);
                    let phase = u_phase * life_sec;
                    let age = (t_sec + phase).rem_euclid(life_sec);
                    let sx = (x0 + wind_speed * age).rem_euclid(vp_w);
                    let sy = (y0 + down_speed * age).rem_euclid(vp_h);
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::SkyOverlay,
                        f64::from(i),
                        WEATHER_ENTITY_ID_BASE | u64::from(i),
                        sx,
                        sy,
                        streak_w,
                        streak_h,
                        [0.82, 0.90, 1.0, 0.55],
                        WEATHER_TEX_KEY,
                        BlendMode::AlphaBlend,
                        false,
                        0.0,
                    );
                }
            }
            WeatherKind::Snow => {
                if !self.weather_snow_tex_uploaded
                    || self.tex_cache.get_view(WEATHER_SNOW_TEX_KEY).is_none()
                {
                    let mut rgba = [0u8; 4 * 4 * 4];
                    for y in 0..4usize {
                        for x in 0..4usize {
                            let corner = (x == 0 || x == 3) && (y == 0 || y == 3);
                            let alpha = if corner { 96 } else { 255 };
                            let idx = (y * 4 + x) * 4;
                            rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, alpha]);
                        }
                    }
                    self.tex_cache.upload_rgba8(
                        ctx.device(),
                        ctx.queue(),
                        WEATHER_SNOW_TEX_KEY,
                        4,
                        4,
                        &rgba,
                    );
                    self.weather_snow_tex_uploaded = true;
                }
                let down_speed = cfg.down_speed.abs().clamp(15.0, 180.0);
                let wind_speed = cfg.wind_speed;
                let life_sec = (cfg.life_time_min.max(200.0) * 0.001).max(0.2);

                for i in 0..count {
                    let seed = i.wrapping_mul(2654435761);
                    let seed2 = seed.rotate_left(13).wrapping_mul(2246822519);
                    let x0 = (seed & 0xffff) as f32 / 65535.0 * vp_w;
                    let y0 = ((seed >> 16) & 0xffff) as f32 / 65535.0 * vp_h;
                    let u_phase = ((seed2 >> 16) & 0xffff) as f32 / 65535.0;
                    let phase = u_phase * life_sec;
                    let age = (t_sec + phase).rem_euclid(life_sec);
                    let sx = (x0 + wind_speed * age + (age * 2.0 + i as f32).sin() * 8.0)
                        .rem_euclid(vp_w);
                    let sy = (y0 + down_speed * age).rem_euclid(vp_h);
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::SkyOverlay,
                        f64::from(i),
                        WEATHER_ENTITY_ID_BASE | u64::from(i),
                        sx,
                        sy,
                        4.0,
                        4.0,
                        [0.96, 0.98, 1.0, 0.85],
                        WEATHER_SNOW_TEX_KEY,
                        BlendMode::AlphaBlend,
                        false,
                        0.0,
                    );
                }
            }
        }
    }
}

/// Returns an additive ambient brightness boost `[0.0..=0.45]` during a `KWeatherRain` lightning flash.
/// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.5.
#[must_use]
pub fn weather_lightning_flash_boost(cfg: &WeatherConfig, now_ms: u32) -> f32 {
    if cfg.kind != WeatherKind::Rain || cfg.flare_time <= 0.0 || !cfg.flare_time.is_finite() {
        return 0.0;
    }
    let period_ms = (cfg.flare_time.max(0.5) * 1000.0).round() as u32;
    let phase_ms = now_ms % period_ms.max(1);
    const FLASH_DURATION_MS: u32 = 180;
    if phase_ms < FLASH_DURATION_MS {
        0.45 * (1.0 - (phase_ms as f32 / FLASH_DURATION_MS as f32))
    } else {
        0.0
    }
}

#[inline]
pub fn resolve_world_hour_of_day(current_tick: u64) -> f32 {
    TimeAmbientTable::hour_of_day_from_tick(
        current_tick.wrapping_add(TimeAmbientTable::TICKS_PER_GAME_DAY / 2),
    )
}

fn gather_missile_point_lights(world: &WorldState) -> Vec<GpuPointLight> {
    let mut lights = Vec::new();
    for (_, m) in world.missiles.iter() {
        if m.phase != MissilePhase::Fly {
            continue;
        }
        let Some(res) = world.missile_table.get_res(m.def_id) else {
            continue;
        };
        if res.light_radius <= 0 {
            continue;
        }
        let mps = map_to_mps(&m.spatial);
        let rgb = parse_missile_light_color(&res.light_color_raw);
        lights.push(GpuPointLight {
            pos_radius: [
                mps.x as f32,
                mps.y as f32,
                m.height as f32,
                res.light_radius as f32,
            ],
            color_intensity: [rgb[0], rgb[1], rgb[2], 1.0],
        });
        if lights.len() >= MAX_POINT_LIGHTS {
            break;
        }
    }
    lights
}

fn parse_missile_light_color(raw: &[u8]) -> [f32; 3] {
    let text = String::from_utf8_lossy(raw);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return [1.0, 0.9, 0.7];
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if let Ok(argb) = u32::from_str_radix(hex, 16) {
            return [
                f32::from(((argb >> 16) & 0xff) as u8) / 255.0,
                f32::from(((argb >> 8) & 0xff) as u8) / 255.0,
                f32::from((argb & 0xff) as u8) / 255.0,
            ];
        }
    }
    let parts: Vec<f32> = trimmed
        .split(',')
        .filter_map(|p| p.trim().parse::<u8>().ok())
        .map(|v| f32::from(v) / 255.0)
        .collect();
    if parts.len() >= 3 {
        return [parts[0], parts[1], parts[2]];
    }
    if let Ok(argb) = trimmed.parse::<u32>() {
        if argb != 0 {
            return [
                f32::from(((argb >> 16) & 0xff) as u8) / 255.0,
                f32::from(((argb >> 8) & 0xff) as u8) / 255.0,
                f32::from((argb & 0xff) as u8) / 255.0,
            ];
        }
    }
    [1.0, 0.9, 0.7]
}

fn build_radial_shadow_rgba8(dim: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((dim * dim * 4) as usize);
    let half = (dim as f32 - 1.0) * 0.5;
    for y in 0..dim {
        let dy = (y as f32 - half) / half.max(1.0);
        for x in 0..dim {
            let dx = (x as f32 - half) / half.max(1.0);
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = (1.0 - dist).clamp(0.0, 1.0);
            let a_u8 = (alpha * alpha * 255.0).round() as u8;
            out.extend_from_slice(&[255, 255, 255, a_u8]);
        }
    }
    out
}

struct EvaluatedType6Mesh {
    mesh: Arc<MeshFile>,
    pose: SkeletalPose,
    morph_overrides: Vec<(u32, [f32; 3])>,
}

fn empty_pose() -> SkeletalPose {
    SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    }
}

fn make_static_mesh(id: MeshId, vertices: Vec<MeshVertex>, indices: Vec<u32>) -> MeshFile {
    let subset = MeshSubset {
        material_id: 0,
        index_start: 0,
        index_count: indices.len() as u32,
    };
    MeshFile {
        id,
        vertices,
        indices,
        subsets: vec![subset],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    }
}

fn static_vertex(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> MeshVertex {
    MeshVertex {
        position,
        normal,
        uv,
        bone_indices: [0; 4],
        bone_weights: [0.0; 4],
    }
}

fn build_unit_quad_mesh() -> MeshFile {
    let normal = [0.0, 0.0, -1.0];
    let vertices = vec![
        static_vertex([-1.0, 1.0, 0.0], normal, [0.0, 0.0]),
        static_vertex([1.0, 1.0, 0.0], normal, [1.0, 0.0]),
        static_vertex([1.0, -1.0, 0.0], normal, [1.0, 1.0]),
        static_vertex([-1.0, -1.0, 0.0], normal, [0.0, 1.0]),
    ];
    make_static_mesh(MeshId::next(), vertices, vec![0, 1, 2, 0, 2, 3])
}

/// Unit upper hemisphere dome matching `represent3.dll 0x10010e00` (`phi in 0..=PI/2`, planar polar UVs).
fn build_unit_sphere_mesh(stacks: u32, slices: u32) -> MeshFile {
    let mut vertices = Vec::with_capacity(((stacks + 1) * (slices + 1)) as usize);
    let mut indices = Vec::with_capacity((stacks * slices * 6) as usize);

    for i in 0..=stacks {
        let v_frac = i as f32 / stacks as f32;
        let phi = v_frac * FRAC_PI_2;
        let (sin_p, cos_p) = phi.sin_cos();
        for j in 0..=slices {
            let u_frac = j as f32 / slices as f32;
            let theta = u_frac * TAU;
            let (sin_t, cos_t) = theta.sin_cos();
            let normal = [cos_p * cos_t, sin_p, cos_p * sin_t];
            let uv = [0.5 + 0.5 * normal[0], 0.5 + 0.5 * normal[2]];
            vertices.push(static_vertex(normal, normal, uv));
        }
    }

    let stride = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = i * stride + j;
            let b = a + stride;
            let c = a + 1;
            let d = b + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    make_static_mesh(MeshId::next(), vertices, indices)
}

fn build_unit_cylinder_mesh(slices: u32, norm_top: f32, norm_bottom: f32) -> MeshFile {
    let mut vertices = Vec::with_capacity(((slices + 1) * 2) as usize);
    let mut indices = Vec::with_capacity((slices * 6) as usize);

    for ring in 0..=1u32 {
        let (y, r, v) = if ring == 0 {
            (1.0, norm_top, 0.0)
        } else {
            (-1.0, norm_bottom, 1.0)
        };
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let (sin_t, cos_t) = (u * TAU).sin_cos();
            let pos = [r * cos_t, y, r * sin_t];
            let normal = [cos_t, 0.0, sin_t];
            vertices.push(static_vertex(pos, normal, [u, v]));
        }
    }

    let stride = slices + 1;
    for j in 0..slices {
        let a = j;
        let b = j + stride;
        let c = j + 1;
        let d = b + 1;
        indices.extend_from_slice(&[a, b, c, b, d, c]);
    }

    make_static_mesh(MeshId::next(), vertices, indices)
}

fn build_3e_local_srt_with_pivot(
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let scale_m = [
        [scale[0], 0.0, 0.0, 0.0],
        [0.0, scale[1], 0.0, 0.0],
        [0.0, 0.0, scale[2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (sin_x, cos_x) = x_pitch.sin_cos();
    let rx_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos_x, sin_x, 0.0],
        [0.0, -sin_x, cos_x, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (sin_y, cos_y) = rot_y.sin_cos();
    let ry_m = [
        [cos_y, 0.0, sin_y, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_y, 0.0, cos_y, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    // `represent3.dll 0x100114dd..0x100115a9`: S * T(-pivot) * (Rx * Ry) * T(pos + pivot).
    let neg_pivot_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-pivot[0], -pivot[1], -pivot[2], 1.0],
    ];
    let rot_xy = mat4_mul(&rx_m, &ry_m);
    let rot_pivoted = mat4_mul(&neg_pivot_m, &rot_xy);
    let mut local = mat4_mul(&scale_m, &rot_pivoted);
    local[3][0] += pos[0] + pivot[0];
    local[3][1] += pos[1] + pivot[1];
    local[3][2] += pos[2] + pivot[2];
    local
}

/// Builds the 4x4 world-space transform for an unbound `.3e` emitter with 64-direction heading `dir`.
#[must_use]
pub fn build_3e_world_transform(
    world_mps: (i32, i32),
    height: i32,
    dir: u8,
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
) -> [[f32; 4]; 4] {
    build_3e_world_transform_with_pivot(
        world_mps,
        height,
        dir,
        pos,
        rot_y,
        x_pitch,
        scale,
        [0.0, 0.0, 0.0],
    )
}

#[allow(clippy::too_many_arguments)]
fn build_3e_world_transform_with_pivot(
    world_mps: (i32, i32),
    height: i32,
    dir: u8,
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let local_srt = build_3e_local_srt_with_pivot(pos, rot_y, x_pitch, scale, pivot);
    let yaw = dir64_to_yaw_radians(dir);
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let dir_ry_m = [
        [cos_yaw, 0.0, sin_yaw, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_yaw, 0.0, cos_yaw, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let inv_elev = 1.0 / Z_ELEVATION_SCREEN_FACTOR;
    let basis_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, inv_elev, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [world_mps.0 as f32, world_mps.1 as f32, height as f32, 1.0],
    ];
    let rotated = mat4_mul(&local_srt, &dir_ry_m);
    mat4_mul(&rotated, &basis_m)
}

/// Builds the 4x4 world transform for a socket-bound `.3e` emitter (`local_srt * RotZ(-π/2) * socket_world`).
///
/// See `docs/evidence/skill-animation-and-3e-sfx-rendering.md` (`represent3.dll 0x1001f780..0x1001f886`).
#[must_use]
pub fn build_3e_socket_world_transform(
    socket_world: [[f32; 4]; 4],
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
) -> [[f32; 4]; 4] {
    build_3e_socket_world_transform_with_pivot(
        socket_world,
        pos,
        rot_y,
        x_pitch,
        scale,
        [0.0, 0.0, 0.0],
    )
}

fn build_3e_socket_world_transform_with_pivot(
    socket_world: [[f32; 4]; 4],
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let local_srt = build_3e_local_srt_with_pivot(pos, rot_y, x_pitch, scale, pivot);
    let (sin_z, cos_z) = (-FRAC_PI_2).sin_cos();
    let rz_m = [
        [cos_z, sin_z, 0.0, 0.0],
        [-sin_z, cos_z, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let aligned = mat4_mul(&local_srt, &rz_m);
    mat4_mul(&aligned, &socket_world)
}

fn sample_scalar_track(times: &[u32], values: &[f32], t_ms: f32, default: f32) -> f32 {
    let len = times.len().min(values.len());
    if len == 0 {
        return default;
    }
    let (i0, i1, frac) = find_keyframe_segment(times, len, t_ms);
    let a = values[i0];
    let b = values[i1];
    a + (b - a) * frac
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn push_centered_sprite_quad(
    scene: &mut SceneQueue,
    layer: SceneLayer,
    sort_key: f64,
    entity_id: u64,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
    tex_key: u32,
    blend_mode: BlendMode,
    depth_test: bool,
    depth_z: f32,
) {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let quad = SpriteQuad {
        x0: cx - half_w,
        y0: cy - half_h,
        x1: cx + half_w,
        y1: cy + half_h,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color,
    };
    scene.push_sprite_with_depth_z(
        layer,
        sort_key,
        entity_id,
        quad,
        blend_mode,
        u64::from(tex_key),
        depth_test,
        depth_z,
    );
}

#[inline]
fn spr_frame_tex_key(spr_hash: u32, frame_idx: usize) -> u32 {
    if frame_idx == 0 {
        return spr_hash;
    }
    let mut x = spr_hash ^ ((frame_idx as u32).wrapping_mul(0x9e37_79b9));
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    if x == 0 {
        1
    } else {
        x
    }
}

#[inline]
fn evaluate_track_time_ms(elapsed_ms: f32, duration_ms: u32, looping: bool) -> f32 {
    if duration_ms == 0 {
        return 0.0;
    }
    let dur = duration_ms as f32;
    if looping {
        elapsed_ms.max(0.0) % dur
    } else {
        elapsed_ms.clamp(0.0, dur)
    }
}

fn find_keyframe_segment(times: &[u32], len: usize, t_ms: f32) -> (usize, usize, f32) {
    if len <= 1 || t_ms <= times[0] as f32 {
        return (0, 0, 0.0);
    }
    if t_ms >= times[len - 1] as f32 {
        return (len - 1, len - 1, 0.0);
    }
    for i in 0..len - 1 {
        let t0 = times[i] as f32;
        let t1 = times[i + 1] as f32;
        if t_ms <= t1 {
            let span = t1 - t0;
            let frac = if span > 0.0 {
                ((t_ms - t0) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, frac);
        }
    }
    (len - 1, len - 1, 0.0)
}

fn find_step_keyframe_index(times: &[u32], len: usize, t_ms: f32) -> usize {
    if len <= 1 || t_ms < times[0] as f32 {
        return 0;
    }
    let mut active = 0usize;
    for (i, &t) in times[..len].iter().enumerate() {
        if t_ms >= t as f32 {
            active = i;
        } else {
            break;
        }
    }
    active
}

fn sample_vec3_track(times: &[u32], values: &[[f32; 3]], t_ms: f32, default: [f32; 3]) -> [f32; 3] {
    let len = times.len().min(values.len());
    if len == 0 {
        return default;
    }
    let (i0, i1, frac) = find_keyframe_segment(times, len, t_ms);
    let a = values[i0];
    let b = values[i1];
    [
        a[0] + (b[0] - a[0]) * frac,
        a[1] + (b[1] - a[1]) * frac,
        a[2] + (b[2] - a[2]) * frac,
    ]
}

fn evaluate_emitter_color(tracks: &EffectKeyTracks, color_bias: i8, t_ms: f32) -> [f32; 4] {
    let color_len = tracks.color_times.len().min(tracks.color_values.len());
    let (rgb, color_a, has_nonzero_color_alpha) = if color_len == 0 {
        ([1.0, 1.0, 1.0], 1.0, true)
    } else {
        let (i0, i1, frac) = find_keyframe_segment(&tracks.color_times, color_len, t_ms);
        let c0 = tracks.color_values[i0];
        let c1 = tracks.color_values[i1];
        let lerp_u8 = |a: u8, b: u8| -> f32 {
            let fa = f32::from(a) / 255.0;
            let fb = f32::from(b) / 255.0;
            (fa + (fb - fa) * frac).clamp(0.0, 1.0)
        };
        let has_nonzero_a = tracks.color_values[..color_len].iter().any(|c| c[3] != 0);
        // Track 2 stores D3DCOLOR `[b, g, r, a]`.
        (
            [
                lerp_u8(c0[2], c1[2]),
                lerp_u8(c0[1], c1[1]),
                lerp_u8(c0[0], c1[0]),
            ],
            lerp_u8(c0[3], c1[3]),
            has_nonzero_a,
        )
    };

    let alpha_len = tracks
        .visibility_times
        .len()
        .min(tracks.visibility_values.len());
    let base_a = if has_nonzero_color_alpha {
        color_a
    } else {
        1.0
    };
    let final_a = if alpha_len == 0 {
        base_a
    } else {
        // Track 4 is a step-function boolean (`u32 != 0`, no interpolation).
        let idx = find_step_keyframe_index(&tracks.visibility_times, alpha_len, t_ms);
        if tracks.visibility_values[idx].to_bits() != 0 {
            base_a.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };

    let bias = f32::from(color_bias) / 256.0;
    [
        (rgb[0] + bias).clamp(0.0, 1.0),
        (rgb[1] + bias).clamp(0.0, 1.0),
        (rgb[2] + bias).clamp(0.0, 1.0),
        final_a,
    ]
}

/// Resolves a raw `missle_res.txt` / `skill_res.txt` SFX path (`z_unpacked.exe 0x0045d021..0x0045d3b5`).
///
/// Trims ASCII whitespace, splits on `,` (selecting token `1` if `crit_variant` and non-empty,
/// else token `0`), and prepends `\image\effect\sfx\` unless already rooted with `\` or `/`.
#[must_use]
pub fn resolve_sfx_virtual_path(raw: &[u8], crit_variant: bool) -> Option<Vec<u8>> {
    const SFX_PREFIX: &[u8] = b"\\image\\effect\\sfx\\";
    let trimmed = trim_ascii_ws(raw);
    if trimmed.is_empty() {
        return None;
    }

    let mut tokens = trimmed.split(|&b| b == b',');
    let tok0 = trim_ascii_ws(tokens.next().unwrap_or(&[]));
    let tok1 = tokens.next().map(trim_ascii_ws).unwrap_or(&[]);
    let selected = if crit_variant && !tok1.is_empty() {
        tok1
    } else {
        tok0
    };
    if selected.is_empty() {
        return None;
    }

    if selected.starts_with(b"\\") || selected.starts_with(b"/") {
        Some(selected.to_vec())
    } else {
        let mut out = Vec::with_capacity(SFX_PREFIX.len() + selected.len());
        out.extend_from_slice(SFX_PREFIX);
        out.extend_from_slice(selected);
        Some(out)
    }
}

#[inline]
fn trim_ascii_ws(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(start, |idx| idx + 1);
    &bytes[start..end]
}

#[inline]
fn raw_ends_with_ascii_ci(raw: &[u8], suffix: &[u8]) -> bool {
    raw.len() >= suffix.len() && raw[raw.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn read_raw_vfs_bytes(vfs: &VirtualFileSystem, raw: &[u8], direct_hash: u32) -> Option<Vec<u8>> {
    if let Ok(bytes) = vfs.read_file_by_hash(direct_hash) {
        return Some(bytes);
    }
    if !raw.starts_with(b"\\") && !raw.starts_with(b"/") {
        let mut prefixed = Vec::with_capacity(raw.len() + 1);
        prefixed.push(b'\\');
        prefixed.extend_from_slice(raw);
        if let Ok(bytes) = vfs.read_file_by_hash(jx2_vfs::hash_bytes(&prefixed)) {
            return Some(bytes);
        }
    }
    let decoded = decode_gbk_text(raw);
    read_vfs_gbk(vfs, &decoded).ok()
}

#[inline]
fn missile_phase_fallback_color(phase: MissilePhase) -> Option<[f32; 4]> {
    match phase {
        MissilePhase::Wait => None,
        MissilePhase::Fly => Some([1.0, 0.85, 0.25, 0.9]),
        MissilePhase::Collision => Some([1.0, 0.35, 0.15, 0.95]),
        MissilePhase::Vanish => Some([0.7, 0.9, 1.0, 0.6]),
    }
}

/// Returns `(ambient_color, diffuse_color)` matching `represent3.dll 0x1001dcf0` (`light_enable == 0`).
/// See docs/evidence/3d-model-lighting-clamp-and-texture-sharpness.md.
pub(crate) fn world_entity_lighting(ambient: Option<[f32; 4]>) -> ([f32; 4], [f32; 4]) {
    let ambient_color = ambient.map_or([1.0, 1.0, 1.0, 1.0], |a| {
        [
            a[0].clamp(0.0, 1.0),
            a[1].clamp(0.0, 1.0),
            a[2].clamp(0.0, 1.0),
            1.0,
        ]
    });
    (ambient_color, [0.0, 0.0, 0.0, 1.0])
}

#[cfg(test)]
mod tests {
    use super::{world_entity_lighting, GraphicsContext, LruCacheMap};

    #[test]
    fn lru_cache_map_evicts_oldest_frame_and_respects_hit_refresh() {
        let mut cache = LruCacheMap::new(2);
        cache.insert(1u32, "a", 1);
        cache.insert(2u32, "b", 2);
        assert_eq!(cache.len(), 2);

        // Refresh key 1 on frame 3 so key 2 (frame 2) becomes the LRU entry.
        assert_eq!(cache.get(&1, 3), Some(&"a"));
        assert!(cache.contains_key(&1, 3));

        // Overwriting an existing key at capacity must not evict any other entry.
        cache.insert(1, "a2", 3);
        assert_eq!(cache.len(), 2);

        // Inserting a new key past capacity evicts key 2 (oldest frame), keeping key 1 and key 3.
        cache.insert(3, "c", 4);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&2, 4), None);
        assert_eq!(cache.get(&1, 4), Some(&"a2"));
        assert_eq!(cache.get(&3, 4), Some(&"c"));

        // Touching key 1 on frame 5 and pruning `< 5` drops key 3 (frame 4).
        assert_eq!(cache.get_mut(&1, 5), Some(&mut "a2"));
        cache.evict_unused_before(5);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&1, 5), Some(&"a2"));
        assert_eq!(cache.get(&3, 5), None);
    }

    #[test]
    fn world_entity_lighting_does_not_exceed_unit_intensity() {
        let cases = [
            None,
            Some([0.0; 4]),
            Some([0.5; 4]),
            Some([1.0; 4]),
            Some([1.5; 4]),
        ];
        for ambient_in in cases {
            let (ambient_color, diffuse_color) = world_entity_lighting(ambient_in);
            for c in 0..3 {
                assert!(
                    ambient_color[c] >= 0.0 && diffuse_color[c] >= 0.0,
                    "input {ambient_in:?} channel {c} must be non-negative"
                );
                assert!(
                    ambient_color[c] + diffuse_color[c] <= 1.0,
                    "input {ambient_in:?} channel {c} peak lighting {} + {} exceeds 1.0",
                    ambient_color[c],
                    diffuse_color[c]
                );
            }
        }
        // Over-bright map ambient clamps at 1.0 with zero diffuse so ambient + diffuse == 1.0.
        let (clamped_ambient, diffuse) = world_entity_lighting(Some([1.5; 4]));
        assert!((clamped_ambient[0] - 1.0).abs() <= 1e-6);
        assert!((diffuse[0] - 0.0).abs() <= 1e-6);
        assert!((clamped_ambient[0] + diffuse[0] - 1.0).abs() <= 1e-6);
    }

    #[test]
    fn world_entity_lighting_matches_legacy_unlit_ambient_parity() {
        assert_eq!(
            world_entity_lighting(None),
            ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(
            world_entity_lighting(Some([1.0, 1.0, 1.0, 1.0])),
            ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(
            world_entity_lighting(Some([0.4, 0.5, 0.6, 1.0])),
            ([0.4, 0.5, 0.6, 1.0], [0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(
            world_entity_lighting(Some([1.5, -0.2, 0.8, 1.0])),
            ([1.0, 0.0, 0.8, 1.0], [0.0, 0.0, 0.0, 1.0])
        );
    }

    #[test]
    fn resolve_world_hour_and_point_light_color_helpers_work() {
        assert!((super::resolve_world_hour_of_day(0) - 12.0).abs() < 1e-6);
        let tick1_hour = super::resolve_world_hour_of_day(1);
        assert!(tick1_hour > 12.0 && tick1_hour < 12.01);
        assert!((super::resolve_world_hour_of_day(36_000) - 18.0).abs() < 1e-6);
        assert!((super::resolve_world_hour_of_day(72_000) - 0.0).abs() < 1e-6);
        assert!((super::resolve_world_hour_of_day(144_000) - 12.0).abs() < 1e-6);

        let hex_rgb = super::parse_missile_light_color(b"0xFF804020");
        assert!((hex_rgb[0] - 128.0 / 255.0).abs() < 1e-4);
        assert!((hex_rgb[1] - 64.0 / 255.0).abs() < 1e-4);
        assert!((hex_rgb[2] - 32.0 / 255.0).abs() < 1e-4);

        let csv_rgb = super::parse_missile_light_color(b"255,0,128");
        assert!((csv_rgb[0] - 1.0).abs() < 1e-4);
        assert!((csv_rgb[1] - 0.0).abs() < 1e-4);
        assert!((csv_rgb[2] - 128.0 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn append_entity_afterimages_renders_translucent_alphablend_and_prunes_on_cast_end() {
        use jx2_render::{
            D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags, MeshId, RenderConfig,
            TextureWrapMode,
        };

        let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));

        let tex_hash = 0x1234_5678u32;
        let red_rgba = [255u8, 20, 20, 255].repeat(4 * 4);
        renderer
            .tex_cache
            .upload_rgba8(ctx.device(), ctx.queue(), tex_hash, 4, 4, &red_rgba);

        let quad = std::sync::Arc::new(super::make_static_mesh(
            MeshId::next(),
            vec![
                super::static_vertex([470.0, 390.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
                super::static_vertex([530.0, 390.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
                super::static_vertex([530.0, 450.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
                super::static_vertex([470.0, 450.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0]),
            ],
            vec![0, 1, 2, 0, 2, 3],
        ));
        let opaque_mtl = std::sync::Arc::new(MaterialFile {
            subsets: vec![MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            }],
        });

        let mut main_scene = super::SceneQueue::new();
        main_scene.push(
            super::SceneLayer::WorldEntity,
            500.0,
            42,
            super::SceneItem::Mesh(super::SceneMeshItem {
                mesh: quad,
                pose: super::empty_pose(),
                morph_overrides: Vec::new(),
                material: Some(opaque_mtl),
                texture_hash: Some(tex_hash),
                subset_texture_hashes: std::sync::Arc::from([Some(tex_hash)]),
                world_transform: jx2_render::MAT4_IDENTITY,
                blend_mode: super::BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: true,
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );

        let targets = [super::AfterimageTargetDescriptor {
            entity_dw_id: 42,
            blur_num: 3,
            blur_interval_ms: 50,
        }];
        let mut vfx_scene = super::SceneQueue::new();
        renderer.append_entity_afterimages(&main_scene, &targets, 100, &mut vfx_scene);

        assert_eq!(renderer.entity_afterimages.len(), 1);
        assert_eq!(vfx_scene.items().len(), 1);
        let super::SceneItem::Mesh(ghost) = &vfx_scene.items()[0].item else {
            panic!("expected ghost SceneItem::Mesh");
        };
        assert!(
            ghost.material.is_some(),
            "ghost mesh must preserve .mtl while overriding opaque subsets via AlphaBlend"
        );
        assert_eq!(ghost.blend_mode, super::BlendMode::AlphaBlend);
        assert_eq!(ghost.subset_texture_hashes.as_ref(), &[Some(tex_hash)]);
        assert!(ghost.tint[3] > 0.0 && ghost.tint[3] < 1.0);

        let tex = ctx.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("afterimage_test_target"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ctx.texture_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bg = wgpu::Color {
            r: 0.05,
            g: 0.10,
            b: 0.60,
            a: 1.0,
        };
        let mut camera = super::IsometricCamera::new(64, 64);
        camera.look_at(500, 500, Some(5500));
        let uniforms = super::SkinnedSceneUniforms {
            view_proj: camera.build_isometric_view_proj(super::ISOMETRIC_DEPTH_RANGE),
            ..Default::default()
        };
        let mut clear_and_draw_enc =
            ctx.device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("afterimage_test_encoder"),
                });
        renderer.entity_pipeline.record_scene_queue(
            ctx.device(),
            ctx.queue(),
            &mut clear_and_draw_enc,
            &view,
            Some(&renderer.depth_view),
            wgpu::LoadOp::Clear(bg),
            (64, 64),
            &uniforms,
            &renderer.tex_cache,
            &vfx_scene,
            &[],
        );
        ctx.queue()
            .submit(std::iter::once(clear_and_draw_enc.finish()));

        let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("afterimage_test_readback"),
            size: 256 * 64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        ctx.queue().submit(std::iter::once(enc.finish()));
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = ctx.device().poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        rx.recv().unwrap().unwrap();
        let mapped = slice.get_mapped_range().unwrap();
        let center_idx = 32 * 256 + 32 * 4;
        let px = [
            mapped[center_idx],
            mapped[center_idx + 1],
            mapped[center_idx + 2],
            mapped[center_idx + 3],
        ];
        drop(mapped);
        staging.unmap();

        assert!(
            px[0] > 30 && px[0] < 230 && px[2] > 20,
            "afterimage must blend translucently over blue background (not opaque red), got {px:?}"
        );

        let mut pruned_vfx = super::SceneQueue::new();
        renderer.append_entity_afterimages(&main_scene, &[], 200, &mut pruned_vfx);
        assert!(
            renderer.entity_afterimages.is_empty(),
            "afterimages must prune when cast ends"
        );
        assert!(pruned_vfx.is_empty());
    }

    #[test]
    fn append_missile_afterimages_resolves_spr_and_radial_fallback_and_prunes() {
        use jx2_combat::MissileKey;
        use jx2_render::{RenderConfig, SPR_MAGIC};
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
        let mut camera = super::IsometricCamera::new(64, 64);
        camera.look_at(500, 500, Some(5500));

        let temp_dir =
            std::env::temp_dir().join(format!("jx2_missile_blur_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

        let mut spr = Vec::new();
        spr.extend_from_slice(&SPR_MAGIC);
        spr.extend_from_slice(&4u16.to_le_bytes());
        spr.extend_from_slice(&4u16.to_le_bytes());
        spr.extend_from_slice(&0u16.to_le_bytes());
        spr.extend_from_slice(&0u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&256u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&[0u8; 12]);
        let mut palette = vec![0u8; 256 * 3];
        palette[3] = 250;
        palette[4] = 180;
        palette[5] = 40;
        spr.extend_from_slice(&palette);
        let mut frame_data = Vec::new();
        frame_data.extend_from_slice(&4u16.to_le_bytes());
        frame_data.extend_from_slice(&4u16.to_le_bytes());
        frame_data.extend_from_slice(&0i16.to_le_bytes());
        frame_data.extend_from_slice(&0i16.to_le_bytes());
        for _ in 0..4 {
            frame_data.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
        }
        spr.extend_from_slice(&0u32.to_le_bytes());
        spr.extend_from_slice(&(frame_data.len() as u32).to_le_bytes());
        spr.extend_from_slice(&frame_data);
        std::fs::write(temp_dir.join("spr/missile/blur.spr"), &spr).expect("write blur.spr");

        let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
        let expected_spr_hash = jx2_vfs::hash_bytes(br"\spr\missile\blur.spr");

        let blurs = [
            super::MissileBlurDescriptor {
                missile_key: MissileKey::default(),
                def_id: 1,
                world_mps: (500, 500),
                height: 0,
                dir: 0,
                blur_num: 2,
                blur_interval_ms: 40,
                sfx_raw: br"\spr\missile\blur.spr".to_vec(),
                elapsed_ms: 0.0,
            },
            super::MissileBlurDescriptor {
                missile_key: unsafe { std::mem::transmute::<u64, MissileKey>(1u64 << 32 | 2) },
                def_id: 2,
                world_mps: (510, 500),
                height: 0,
                dir: 0,
                blur_num: 2,
                blur_interval_ms: 40,
                sfx_raw: br"\spr\missile\missing.spr".to_vec(),
                elapsed_ms: 0.0,
            },
        ];

        let mut vfx_scene = super::SceneQueue::new();
        renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &blurs, 100, &mut vfx_scene);
        assert_eq!(renderer.missile_afterimages.len(), 2);
        assert_eq!(vfx_scene.items().len(), 2);

        let tex_ids: Vec<u64> = vfx_scene
            .items()
            .iter()
            .filter_map(|e| match &e.item {
                super::SceneItem::Sprite(s) => {
                    assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
                    assert_ne!(s.texture_id, 0, "missile blur must never use texture_id 0");
                    Some(s.texture_id)
                }
                _ => None,
            })
            .collect();
        assert!(tex_ids.contains(&u64::from(expected_spr_hash)));
        assert!(tex_ids.contains(&u64::from(super::MISSILE_BLUR_FALLBACK_TEX_KEY)));

        let mut empty_vfx = super::SceneQueue::new();
        renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &[], 200, &mut empty_vfx);
        assert!(renderer.missile_afterimages.is_empty());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn update_blade_trails_tracks_sockets_resets_on_cast_seq_and_expires() {
        use jx2_render::RenderConfig;

        let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));

        let make_sock = |x: f32| -> [[f32; 4]; 4] {
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [x, 500.0, 0.0, 1.0],
            ]
        };

        let desc1 = [super::BladeTrailRenderDescriptor {
            entity_dw_id: 7,
            cast_seq: 1,
            blade: String::new(),
            blade_ani: String::new(),
            blade_mtl: String::new(),
            elapsed_ms: 0.0,
            weapon_hand_mode: 2,
            socket_hr: Some(make_sock(500.0)),
            socket_hl: Some(make_sock(490.0)),
            screen_blend: true,
        }];
        renderer.update_blade_trails(&ctx, None, &desc1, 100);
        assert_eq!(renderer.active_blade_trails.len(), 2);

        let desc2 = [super::BladeTrailRenderDescriptor {
            entity_dw_id: 7,
            cast_seq: 1,
            blade: String::new(),
            blade_ani: String::new(),
            blade_mtl: String::new(),
            elapsed_ms: 30.0,
            weapon_hand_mode: 2,
            socket_hr: Some(make_sock(520.0)),
            socket_hl: Some(make_sock(510.0)),
            screen_blend: true,
        }];
        renderer.update_blade_trails(&ctx, None, &desc2, 130);
        assert!(
            !renderer.trail_vertices_scratch.is_empty(),
            "two samples must generate ribbon triangles"
        );

        // New cast_seq clears prior samples for that key until a second sample arrives.
        let desc_new_cast = [super::BladeTrailRenderDescriptor {
            entity_dw_id: 7,
            cast_seq: 2,
            blade: String::new(),
            blade_ani: String::new(),
            blade_mtl: String::new(),
            elapsed_ms: 0.0,
            weapon_hand_mode: 0,
            socket_hr: Some(make_sock(540.0)),
            socket_hl: None,
            screen_blend: true,
        }];
        renderer.update_blade_trails(&ctx, None, &desc_new_cast, 160);
        assert_eq!(renderer.active_blade_trails[&(7, 0)].cast_seq, 2);
        assert_eq!(
            renderer.active_blade_trails[&(7, 0)].trail.samples().len(),
            1
        );

        // Advancing past default 200ms lifetime prunes all expired blade trails.
        renderer.update_blade_trails(&ctx, None, &[], 500);
        assert!(renderer.active_blade_trails.is_empty());
        assert!(renderer.trail_vertices_scratch.is_empty());
        assert!(renderer.trail_batches_scratch.is_empty());
    }

    #[test]
    fn update_blade_trails_uses_blade_binary_frames_and_blade_mtl_texture() {
        use jx2_render::{RenderConfig, BLADE_BINARY_MAGIC, MTL_MAGIC};
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));

        let temp_dir = std::env::temp_dir().join(format!(
            "jx2_blade_trail_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let ani_dir = temp_dir.join("image/effect/blade/ani");
        let mtl_dir = temp_dir.join("image/effect/blade/mtl");
        std::fs::create_dir_all(&ani_dir).expect("create ani dir");
        std::fs::create_dir_all(&mtl_dir).expect("create mtl dir");

        let mut blade_bin = Vec::new();
        blade_bin.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
        blade_bin.extend_from_slice(&0u32.to_le_bytes());
        blade_bin.extend_from_slice(&2u32.to_le_bytes());
        blade_bin.extend_from_slice(&0x10u32.to_le_bytes());
        let write_frame = |buf: &mut Vec<u8>, time_or_flag: u32, tip: [f32; 3], base: [f32; 3]| {
            let mut rec = [0u8; 0x94];
            rec[0..4].copy_from_slice(&time_or_flag.to_le_bytes());
            for (i, v) in tip.iter().enumerate() {
                rec[0x28 + i * 4..0x2c + i * 4].copy_from_slice(&v.to_le_bytes());
            }
            for (i, v) in base.iter().enumerate() {
                rec[0x34 + i * 4..0x38 + i * 4].copy_from_slice(&v.to_le_bytes());
            }
            buf.extend_from_slice(&rec);
        };
        write_frame(&mut blade_bin, 0, [0.0, 10.0, 0.0], [0.0, 0.0, 0.0]);
        write_frame(&mut blade_bin, 100, [0.0, 200.0, 0.0], [0.0, 25.0, 0.0]);
        std::fs::write(ani_dir.join("test.blade"), &blade_bin).expect("write test.blade");

        let mut tga = Vec::new();
        tga.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        tga.extend_from_slice(&2u16.to_le_bytes());
        tga.extend_from_slice(&2u16.to_le_bytes());
        tga.extend_from_slice(&[32, 8]);
        for _ in 0..4 {
            tga.extend_from_slice(&[255, 255, 255, 255]);
        }
        std::fs::write(mtl_dir.join("trail_tex.tga"), &tga).expect("write trail_tex.tga");

        let mut mtl = Vec::new();
        mtl.extend_from_slice(&MTL_MAGIC.to_le_bytes());
        mtl.extend_from_slice(&0u32.to_le_bytes());
        mtl.extend_from_slice(&1u32.to_le_bytes());
        mtl.extend_from_slice(&[0u8; 68]); // D3dMaterial
        mtl.extend_from_slice(&0u32.to_le_bytes()); // flags
        mtl.extend_from_slice(&0u32.to_le_bytes()); // num_ops
        mtl.extend_from_slice(&1u32.to_le_bytes()); // num_stages
        mtl.extend_from_slice(&1.0f32.to_le_bytes()); // blend_weight
        let mut tex_type = [0u8; 20];
        tex_type[..11].copy_from_slice(b"MAP_DIFFUSE");
        mtl.extend_from_slice(&tex_type);
        let mut tex_name = [0u8; 256];
        tex_name[..13].copy_from_slice(b"trail_tex.tga");
        mtl.extend_from_slice(&tex_name);
        mtl.extend_from_slice(&0u32.to_le_bytes()); // num_stage_ops
        std::fs::write(mtl_dir.join("test.mtl"), &mtl).expect("write test.mtl");

        let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
        let sock = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [500.0, 500.0, 0.0, 1.0],
        ];
        let desc_frame1 = [super::BladeTrailRenderDescriptor {
            entity_dw_id: 9,
            cast_seq: 1,
            blade: String::new(),
            blade_ani: "test.blade".to_string(),
            blade_mtl: "test.mtl".to_string(),
            elapsed_ms: 100.0,
            weapon_hand_mode: 0,
            socket_hr: Some(sock),
            socket_hl: None,
            screen_blend: true,
        }];
        renderer.update_blade_trails(&ctx, Some(&vfs), &desc_frame1, 100);
        let state = &renderer.active_blade_trails[&(9, 0)];
        let s0 = state.trail.samples()[0];
        assert_eq!(s0.base, [500.0, 525.0, 0.0]);
        assert_eq!(s0.tip, [500.0, 700.0, 0.0]);
        let tex_key = state
            .texture_key
            .expect("blade_mtl must resolve a texture key");
        assert!(renderer.tex_cache.get_view(tex_key).is_some());
        assert!(state.screen_blend);

        let desc_frame0 = [super::BladeTrailRenderDescriptor {
            elapsed_ms: 0.0,
            ..desc_frame1[0].clone()
        }];
        renderer.update_blade_trails(&ctx, Some(&vfs), &desc_frame0, 130);
        let s1 = renderer.active_blade_trails[&(9, 0)].trail.samples()[1];
        assert_eq!(s1.base, [500.0, 500.0, 0.0]);
        assert_eq!(s1.tip, [500.0, 510.0, 0.0]);
        assert_eq!(renderer.trail_batches_scratch.len(), 1);
        assert_eq!(renderer.trail_batches_scratch[0].1, Some(tex_key));
        assert!(renderer.trail_batches_scratch[0].2);
        assert!(!renderer.trail_vertices_scratch.is_empty());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn append_entity_shadows_emits_ground_alphablend_quads_and_uploads_texture() {
        use jx2_render::RenderConfig;

        let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
        let mut camera = super::IsometricCamera::new(64, 64);
        camera.look_at(500, 500, Some(5500));

        let shadows = [
            super::EntityShadowDescriptor {
                entity_dw_id: 11,
                world_mps: (500, 500),
                map_z: 0,
                shadow_size: 1,
                sort_key: 500.0,
                config: super::ShadowConfig::default_for_size(1).unwrap(),
            },
            super::EntityShadowDescriptor {
                entity_dw_id: 12,
                world_mps: (520, 510),
                map_z: 0,
                shadow_size: 2,
                sort_key: 510.0,
                config: super::ShadowConfig::default_for_size(2).unwrap(),
            },
        ];
        let mut vfx_scene = super::SceneQueue::new();
        renderer.append_entity_shadows(&ctx, &camera, None, &shadows, &mut vfx_scene);

        assert_eq!(vfx_scene.items().len(), 2);
        for (item, sh) in vfx_scene.items().iter().zip(shadows.iter()) {
            assert_eq!(item.layer, super::SceneLayer::Ground);
            let super::SceneItem::Sprite(s) = &item.item else {
                panic!("expected shadow sprite item");
            };
            assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
            let expected_key = super::SHADOW_TEX_KEY_BASE | sh.shadow_size;
            assert_eq!(s.texture_id, u64::from(expected_key));
            assert!(renderer.tex_cache.get_view(expected_key).is_some());
        }
    }

    #[test]
    fn ensure_shadow_texture_decodes_png_and_applies_rotation_and_type() {
        use jx2_render::RenderConfig;
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        fn crc32(data: &[u8]) -> u32 {
            let mut crc: u32 = 0xFFFF_FFFF;
            for &b in data {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
            !crc
        }

        fn adler32(data: &[u8]) -> u32 {
            let (mut s1, mut s2) = (1u32, 0u32);
            for &b in data {
                s1 = (s1 + u32::from(b)) % 65521;
                s2 = (s2 + s1) % 65521;
            }
            (s2 << 16) | s1
        }

        fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut body = Vec::with_capacity(4 + data.len());
            body.extend_from_slice(tag);
            body.extend_from_slice(data);
            out.extend_from_slice(&body);
            out.extend_from_slice(&crc32(&body).to_be_bytes());
        }

        fn encode_rgba_png_uncompressed(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
            let mut raw = Vec::with_capacity((width as usize * 4 + 1) * height as usize);
            for row in rgba.chunks_exact(width as usize * 4) {
                raw.push(0);
                raw.extend_from_slice(row);
            }
            let len = raw.len() as u16;
            let mut zlib = vec![0x78, 0x01, 0x01];
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&(!len).to_le_bytes());
            zlib.extend_from_slice(&raw);
            zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

            let mut ihdr = Vec::with_capacity(13);
            ihdr.extend_from_slice(&width.to_be_bytes());
            ihdr.extend_from_slice(&height.to_be_bytes());
            ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);

            let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
            push_chunk(&mut png, b"IHDR", &ihdr);
            push_chunk(&mut png, b"IDAT", &zlib);
            push_chunk(&mut png, b"IEND", &[]);
            png
        }

        let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
        let mut camera = super::IsometricCamera::new(64, 64);
        camera.look_at(500, 500, Some(5500));

        let pixels: Vec<u8> = (0..16u8)
            .flat_map(|i| [i * 10, 128, 255 - i * 10, 200])
            .collect();
        let png_bytes = encode_rgba_png_uncompressed(4, 4, &pixels);
        let decoded = jx2_render::decode_png(&png_bytes).expect("decode synthetic 4x4 PNG");
        assert_eq!((decoded.width, decoded.height), (4, 4));
        assert_eq!(decoded.rgba, pixels);

        let temp_dir = std::env::temp_dir().join(format!(
            "jx2_shadow_png_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let rel = temp_dir.join("image").join("player").join("Texture");
        std::fs::create_dir_all(&rel).expect("create temp shadow dir");
        std::fs::write(rel.join("CustomShadow.png"), &png_bytes).expect("write shadow png");
        let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));

        let custom_path = r"\image\player\Texture\CustomShadow.png".to_string();
        let cfg_hidden = super::ShadowConfig {
            shadow_type: 0,
            size: 50.0,
            rotation: 0.0,
            color: [150, 0, 0, 0],
            file_name: custom_path.clone(),
        };
        let cfg_sprite = super::ShadowConfig {
            shadow_type: 1,
            size: 50.0,
            rotation: 0.0,
            color: [150, 0, 0, 0],
            file_name: custom_path.clone(),
        };
        let cfg_rotated = super::ShadowConfig {
            shadow_type: 1,
            size: 50.0,
            rotation: 45.0,
            color: [150, 0, 0, 0],
            file_name: custom_path,
        };

        let expected_key = super::SHADOW_TEX_KEY_BASE
            | (super::hash_gbk_path(&cfg_sprite.file_name) & 0x00FF_FFFF);
        let tex_key = renderer.ensure_shadow_texture(&ctx, Some(&vfs), 2, &cfg_sprite);
        assert_eq!(tex_key, expected_key);
        let uploaded_size = renderer
            .tex_cache
            .get_view(tex_key)
            .expect("uploaded shadow texture")
            .texture()
            .size();
        assert_eq!(uploaded_size.width, 4);
        assert_eq!(uploaded_size.height, 4);

        let shadows = [
            super::EntityShadowDescriptor {
                entity_dw_id: 20,
                world_mps: (500, 500),
                map_z: 0,
                shadow_size: 2,
                sort_key: 500.0,
                config: cfg_hidden,
            },
            super::EntityShadowDescriptor {
                entity_dw_id: 21,
                world_mps: (500, 500),
                map_z: 0,
                shadow_size: 2,
                sort_key: 501.0,
                config: cfg_sprite,
            },
            super::EntityShadowDescriptor {
                entity_dw_id: 22,
                world_mps: (500, 500),
                map_z: 0,
                shadow_size: 2,
                sort_key: 502.0,
                config: cfg_rotated,
            },
        ];

        let mut scene = super::SceneQueue::new();
        renderer.append_entity_shadows(&ctx, &camera, Some(&vfs), &shadows, &mut scene);
        assert_eq!(scene.items().len(), 2, "shadow_type == 0 must emit 0 items");

        let super::SceneItem::Sprite(sprite) = &scene.items()[0].item else {
            panic!("expected SceneItem::Sprite for rotation == 0.0");
        };
        assert_eq!(sprite.texture_id, u64::from(expected_key));
        assert_eq!(sprite.blend_mode, super::BlendMode::AlphaBlend);

        let super::SceneItem::Mesh(mesh) = &scene.items()[1].item else {
            panic!("expected SceneItem::Mesh for rotation == 45.0");
        };
        assert_eq!(mesh.texture_hash, Some(expected_key));
        assert_eq!(mesh.blend_mode, super::BlendMode::AlphaBlend);
        assert!(mesh.unlit);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn append_weather_particles_emits_sky_overlay_streaks_and_advances_over_time() {
        use jx2_render::RenderConfig;

        let Ok(ctx) = GraphicsContext::new_headless(128, 128, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (128, 128));
        let camera = super::IsometricCamera::new(128, 128);
        let cfg = super::WeatherConfig {
            particle_num: 10,
            down_speed: 120.0,
            wind_speed: 40.0,
            len_rate: 2.0,
            ..Default::default()
        };

        let mut scene_t0 = super::SceneQueue::new();
        renderer.append_weather_particles(&ctx, &camera, &cfg, 0, &mut scene_t0);
        assert!(renderer.weather_tex_uploaded);
        assert!(renderer
            .tex_cache
            .get_view(super::WEATHER_TEX_KEY)
            .is_some());
        assert_eq!(scene_t0.items().len(), 10);

        let mut scene_t1 = super::SceneQueue::new();
        renderer.append_weather_particles(&ctx, &camera, &cfg, 250, &mut scene_t1);
        assert_eq!(scene_t1.items().len(), 10);

        let first_t0 = match &scene_t0.items()[0].item {
            super::SceneItem::Sprite(s) => {
                assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
                assert_eq!(s.texture_id, u64::from(super::WEATHER_TEX_KEY));
                (s.quad.x0, s.quad.y0)
            }
            _ => panic!("expected weather sprite"),
        };
        let first_t1 = match &scene_t1.items()[0].item {
            super::SceneItem::Sprite(s) => (s.quad.x0, s.quad.y0),
            _ => panic!("expected weather sprite"),
        };
        assert_ne!(first_t0, first_t1, "weather streaks must move over time");
    }

    #[test]
    fn append_weather_particles_supports_snow_none_and_rain_lightning_flash() {
        use jx2_render::{RenderConfig, WeatherKind};

        let Ok(ctx) = GraphicsContext::new_headless(128, 128, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (128, 128));
        let camera = super::IsometricCamera::new(128, 128);

        let none_cfg = super::WeatherConfig {
            kind: WeatherKind::None,
            particle_num: 16,
            ..Default::default()
        };
        let mut none_scene = super::SceneQueue::new();
        renderer.append_weather_particles(&ctx, &camera, &none_cfg, 0, &mut none_scene);
        assert!(none_scene.items().is_empty());

        let snow_cfg = super::WeatherConfig {
            kind: WeatherKind::Snow,
            particle_num: 8,
            life_time_min: 3000.0,
            life_time_max: 3000.0,
            down_speed: 45.0,
            wind_speed: 12.0,
            ..Default::default()
        };
        let mut snow_t0 = super::SceneQueue::new();
        renderer.append_weather_particles(&ctx, &camera, &snow_cfg, 0, &mut snow_t0);
        assert!(renderer.weather_snow_tex_uploaded);
        assert!(renderer
            .tex_cache
            .get_view(super::WEATHER_SNOW_TEX_KEY)
            .is_some());
        assert_eq!(snow_t0.items().len(), 8);

        let first_t0 = match &snow_t0.items()[0].item {
            super::SceneItem::Sprite(s) => {
                assert_eq!(s.texture_id, u64::from(super::WEATHER_SNOW_TEX_KEY));
                assert!((s.quad.x1 - s.quad.x0 - 4.0).abs() < 1e-4);
                assert!((s.quad.y1 - s.quad.y0 - 4.0).abs() < 1e-4);
                (s.quad.x0, s.quad.y0)
            }
            _ => panic!("expected snow sprite"),
        };

        let mut snow_t1 = super::SceneQueue::new();
        renderer.append_weather_particles(&ctx, &camera, &snow_cfg, 500, &mut snow_t1);
        let first_t1 = match &snow_t1.items()[0].item {
            super::SceneItem::Sprite(s) => (s.quad.x0, s.quad.y0),
            _ => panic!("expected snow sprite"),
        };
        assert_ne!(first_t0, first_t1, "snowflakes must drift over time");

        let rain_flash_cfg = super::WeatherConfig {
            kind: WeatherKind::Rain,
            flare_time: 2.5,
            ..Default::default()
        };
        assert!(super::weather_lightning_flash_boost(&rain_flash_cfg, 0) > 0.0);
        assert!(super::weather_lightning_flash_boost(&rain_flash_cfg, 2500) > 0.0);
        assert_eq!(
            super::weather_lightning_flash_boost(&rain_flash_cfg, 500),
            0.0
        );

        let rain_no_flash = super::WeatherConfig {
            kind: WeatherKind::Rain,
            flare_time: 0.0,
            ..Default::default()
        };
        assert_eq!(super::weather_lightning_flash_boost(&rain_no_flash, 0), 0.0);
        assert_eq!(super::weather_lightning_flash_boost(&snow_cfg, 0), 0.0);
    }

    #[test]
    fn append_entity_afterimages_preserves_ghost_material_with_alphablend() {
        use jx2_render::{
            D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags, MeshId, RenderConfig,
            TextureWrapMode,
        };

        let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));
        let quad = std::sync::Arc::new(super::make_static_mesh(
            MeshId::next(),
            vec![
                super::static_vertex([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
                super::static_vertex([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
                super::static_vertex([1.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
            ],
            vec![0, 1, 2],
        ));
        let mtl = std::sync::Arc::new(MaterialFile {
            subsets: vec![MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            }],
        });

        let mut main_scene = super::SceneQueue::new();
        main_scene.push(
            super::SceneLayer::WorldEntity,
            100.0,
            77,
            super::SceneItem::Mesh(super::SceneMeshItem {
                mesh: quad,
                pose: super::empty_pose(),
                morph_overrides: Vec::new(),
                material: Some(mtl),
                texture_hash: Some(0xABCD),
                subset_texture_hashes: std::sync::Arc::from([Some(0xABCD)]),
                world_transform: jx2_render::MAT4_IDENTITY,
                blend_mode: super::BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: true,
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );

        let targets = [super::AfterimageTargetDescriptor {
            entity_dw_id: 77,
            blur_num: 2,
            blur_interval_ms: 40,
        }];
        let mut vfx_scene = super::SceneQueue::new();
        renderer.append_entity_afterimages(&main_scene, &targets, 100, &mut vfx_scene);

        assert_eq!(vfx_scene.items().len(), 1);
        let super::SceneItem::Mesh(ghost) = &vfx_scene.items()[0].item else {
            panic!("expected ghost SceneItem::Mesh");
        };
        assert!(ghost.material.is_some());
        assert_eq!(ghost.blend_mode, super::BlendMode::AlphaBlend);
    }

    #[test]
    fn append_missile_afterimages_samples_all_3e_emitters() {
        use jx2_combat::MissileKey;
        use jx2_render::{
            Effect3eFile, EffectEmitterDef, EffectKeyTracks, RenderConfig, SPR_MAGIC,
        };
        use jx2_vfs::{FindFileMode, VirtualFileSystem};

        let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
            return;
        };
        let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
        let mut camera = super::IsometricCamera::new(64, 64);
        camera.look_at(500, 500, Some(5500));

        let temp_dir = std::env::temp_dir().join(format!(
            "jx2_missile_3e_multi_emitter_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

        let write_spr = |name: &str, r: u8, g: u8, b: u8| {
            let mut spr = Vec::new();
            spr.extend_from_slice(&SPR_MAGIC);
            spr.extend_from_slice(&4u16.to_le_bytes());
            spr.extend_from_slice(&4u16.to_le_bytes());
            spr.extend_from_slice(&0u16.to_le_bytes());
            spr.extend_from_slice(&0u16.to_le_bytes());
            spr.extend_from_slice(&1u16.to_le_bytes());
            spr.extend_from_slice(&256u16.to_le_bytes());
            spr.extend_from_slice(&1u16.to_le_bytes());
            spr.extend_from_slice(&1u16.to_le_bytes());
            spr.extend_from_slice(&[0u8; 12]);
            let mut palette = vec![0u8; 256 * 3];
            palette[3] = r;
            palette[4] = g;
            palette[5] = b;
            spr.extend_from_slice(&palette);
            let mut frame_data = Vec::new();
            frame_data.extend_from_slice(&4u16.to_le_bytes());
            frame_data.extend_from_slice(&4u16.to_le_bytes());
            frame_data.extend_from_slice(&0i16.to_le_bytes());
            frame_data.extend_from_slice(&0i16.to_le_bytes());
            for _ in 0..4 {
                frame_data.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
            }
            spr.extend_from_slice(&0u32.to_le_bytes());
            spr.extend_from_slice(&(frame_data.len() as u32).to_le_bytes());
            spr.extend_from_slice(&frame_data);
            std::fs::write(temp_dir.join("spr/missile").join(name), &spr).expect("write spr");
        };

        write_spr("em_a.spr", 255, 0, 0);
        write_spr("em_b.spr", 0, 255, 0);

        let effect_path = br"\effect\multi_blur.3e";
        let effect_hash = jx2_vfs::hash_bytes(effect_path);
        let effect = Effect3eFile {
            version: 0,
            duration_ms: 500,
            frame_rate: 30.0,
            emitters: vec![
                EffectEmitterDef {
                    emitter_type: 1,
                    color_bias: 0,
                    name: "a".to_string(),
                    base_offset: [0.0; 3],
                    base_size: [16.0, 16.0],
                    base_height: 0.0,
                    seg_u: 0,
                    seg_v: 0,
                    spr_path: Some(r"\spr\missile\em_a.spr".to_string()),
                    flags: 0,
                    tex_fps: 10.0,
                    tex_loop: 1,
                    mesh_path: None,
                    ani_path: None,
                    tracks: EffectKeyTracks::default(),
                },
                EffectEmitterDef {
                    emitter_type: 1,
                    color_bias: 0,
                    name: "b".to_string(),
                    base_offset: [0.0; 3],
                    base_size: [20.0, 20.0],
                    base_height: 0.0,
                    seg_u: 0,
                    seg_v: 0,
                    spr_path: Some(r"\spr\missile\em_b.spr".to_string()),
                    flags: 1 << 8,
                    tex_fps: 10.0,
                    tex_loop: 1,
                    mesh_path: None,
                    ani_path: None,
                    tracks: EffectKeyTracks::default(),
                },
            ],
        };
        renderer.effect_3e_cache.insert(
            effect_hash,
            std::sync::Arc::new(effect),
            renderer.frame_counter,
        );

        let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
        let blurs = [super::MissileBlurDescriptor {
            missile_key: MissileKey::default(),
            def_id: 9,
            world_mps: (500, 500),
            height: 0,
            dir: 0,
            blur_num: 1,
            blur_interval_ms: 40,
            sfx_raw: effect_path.to_vec(),
            elapsed_ms: 0.0,
        }];

        let mut vfx_scene = super::SceneQueue::new();
        renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &blurs, 100, &mut vfx_scene);

        let hash_a = u64::from(jx2_render::hash_gbk_path(r"\spr\missile\em_a.spr"));
        let hash_b = u64::from(jx2_render::hash_gbk_path(r"\spr\missile\em_b.spr"));
        assert_eq!(vfx_scene.items().len(), 2);

        let emitted: Vec<(u64, super::BlendMode)> = vfx_scene
            .items()
            .iter()
            .filter_map(|entry| match &entry.item {
                super::SceneItem::Sprite(s) => Some((s.texture_id, s.blend_mode)),
                _ => None,
            })
            .collect();
        assert!(emitted.contains(&(hash_a, super::BlendMode::AlphaBlend)));
        assert!(emitted.contains(&(hash_b, super::BlendMode::Additive)));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
