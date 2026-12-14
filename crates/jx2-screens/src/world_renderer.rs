//! Live 2.5D/3D GPU world renderer bridging `ScreenHost::world_render_inputs` to `jx2-render`.
//!
//! Owns GPU-side terrain atlas/renderer, `EntityRenderPipeline`, `EntityTextureCache`,
//! and `Depth24Plus` depth buffer without duplicating `ActiveRegionGrid` or
//! `IsometricCamera` (see `docs/evidence/live-world-render-and-tick-seam.md`).

use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::Duration;

use jx2_combat::MissilePhase;
use jx2_render::{
    apply_opacity_mask_if_opaque, calculate_isometric_sort_key, decode_gbk_text, decode_tga,
    hash_gbk_path, mat4_mul, read_vfs_gbk, sync_region_textures_to_atlas, AnimationSetFile,
    BlendMode, CameraUniform, Effect3eFile, EffectKeyTracks, EntityPipelineCacheStats,
    EntityRenderPipeline, EntityTextureCache, GraphicsContext, IsometricCamera, MeshFile, MeshId,
    MeshSubset, MeshVertex, Model3D, SceneItem, SceneLayer, SceneQueue, SkeletalPose,
    SkinnedSceneUniforms, SprFile, SpriteQuad, TerrainBatchBuilder, TerrainDecodeWorker,
    TerrainRenderer, TerrainTextureAtlas, TimeAmbientTable, WorldMpsCoord, DEFAULT_TICK_MS,
    Z_ELEVATION_SCREEN_FACTOR,
};
use jx2_vfs::VirtualFileSystem;
use jx2_world::{
    dir64_to_yaw_radians, MissileRenderDescriptor, RenderFrame, SkillEffectRenderDescriptor,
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
    spr_cache: LruCacheMap<u32, SprFile>,
    spr_frame_cache: LruCacheMap<(u32, usize), CachedSprFrame>,
    mesh_cache: LruCacheMap<u32, Option<Arc<MeshFile>>>,
    ani_cache: LruCacheMap<u32, Option<Arc<AnimationSetFile>>>,
    unit_quad_mesh: Arc<MeshFile>,
    unit_sphere_cache: HashMap<(u32, u32), Arc<MeshFile>>,
    unit_cylinder_cache: HashMap<(u32, i16, i16), Arc<MeshFile>>,
    type6_model_cache: LruCacheMap<(u32, u32), Model3D>,
    vfx_scene: SceneQueue,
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
    }

    pub fn clear_map_cache(&mut self) {
        self.clear_terrain_atlas_if_nonempty();
        self.terrain_worker.reset_generation();
        self.uploaded_map_id = None;
        self.uploaded_map_generation = 0;
        self.missing_textures.clear();
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.tex_cache.touch_frame(self.frame_counter);
        self.prune_map_caches();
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
        _now_ms: u32,
    ) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.tex_cache.touch_frame(self.frame_counter);
        let mut target_cleared = false;

        let ambient = inputs
            .region_grid
            .map(|grid| TimeAmbientTable::default().sample_ambient_color(12.0, grid.wor()));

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
                                let diffuse_bytes = read_vfs_gbk(vfs, diffuse_path).ok()?;
                                let mut diffuse_img = decode_tga(&diffuse_bytes).ok()?;
                                if diffuse_img.width == 0
                                    || diffuse_img.height == 0
                                    || diffuse_img.rgba.is_empty()
                                {
                                    return None;
                                }
                                if let Some(opacity_path) = opacity_path {
                                    if let Some(opacity_img) = read_vfs_gbk(vfs, opacity_path)
                                        .ok()
                                        .and_then(|bytes| decode_tga(&bytes).ok())
                                    {
                                        apply_opacity_mask_if_opaque(
                                            &mut diffuse_img.rgba,
                                            (diffuse_img.width, diffuse_img.height),
                                            &opacity_img.rgba,
                                            (opacity_img.width, opacity_img.height),
                                        );
                                    }
                                }
                                Some(diffuse_img)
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

            let (ambient_color, diffuse_color) = world_entity_lighting(ambient);
            let scene_uniforms = SkinnedSceneUniforms {
                view_proj: inputs
                    .camera
                    .build_isometric_view_proj(ISOMETRIC_DEPTH_RANGE),
                light_dir: [-0.35, 0.45, -0.82, 0.0],
                ambient_color,
                diffuse_color,
            };

            let has_vfx = !frame.missiles.is_empty() || !frame.skill_effects.is_empty();
            if has_vfx {
                let mut vfx_scene = std::mem::take(&mut self.vfx_scene);
                vfx_scene.clear();
                if !frame.missiles.is_empty() {
                    self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut vfx_scene);
                }
                if !frame.skill_effects.is_empty() {
                    self.append_skill_effects(ctx, inputs, &frame.skill_effects, &mut vfx_scene);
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
            if has_vfx && !self.vfx_scene.is_empty() {
                let scenes = [&frame.scene, &self.vfx_scene];
                self.entity_pipeline.record_scene_queues(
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
                    &[],
                );
            } else {
                self.entity_pipeline.record_scene_queue(
                    ctx.device(),
                    ctx.queue(),
                    encoder,
                    target_view,
                    Some(&self.depth_view),
                    entity_load_op,
                    self.viewport,
                    &scene_uniforms,
                    &self.tex_cache,
                    &frame.scene,
                    &[],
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
            let raw_hash = jx2_vfs::hash_bytes(path);
            if raw_hash == 0 || self.missing_textures.contains(&raw_hash) {
                return None;
            }
            let effect =
                if let Some(cached) = self.effect_3e_cache.get(&raw_hash, self.frame_counter) {
                    Arc::clone(cached)
                } else {
                    let parsed = read_raw_vfs_bytes(vfs, path, raw_hash)
                        .and_then(|bytes| Effect3eFile::parse(&bytes).ok());
                    let Some(parsed) = parsed else {
                        self.note_missing_texture(raw_hash, ".3e missing or parse failed");
                        return None;
                    };
                    let arc = Arc::new(parsed);
                    self.effect_3e_cache
                        .insert(raw_hash, Arc::clone(&arc), self.frame_counter);
                    arc
                };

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
                    &emitter.tracks.scale_times,
                    &emitter.tracks.scale_values,
                    track_time_ms,
                    0.0,
                );
                let scale_xyz = sample_vec3_track(
                    &emitter.tracks.velocity_times,
                    &emitter.tracks.velocity_values,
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
                            &emitter.tracks.param_times,
                            &emitter.tracks.param_values,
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
                .filter(|s| s.frame_count() > 0 && !s.is_dds_spr());
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(spr_hash, spr, self.frame_counter);
        }
        self.decode_cached_spr_frame(ctx, spr_hash, elapsed_ms, None, 0, 0)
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
                .filter(|s| s.frame_count() > 0 && !s.is_dds_spr());
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".3e spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(spr_hash, spr, self.frame_counter);
        }
        self.decode_cached_spr_frame(
            ctx,
            spr_hash,
            elapsed_ms,
            Some(tex_fps),
            tex_loop,
            effect_duration_ms,
        )
    }

    fn decode_cached_spr_frame(
        &mut self,
        ctx: &GraphicsContext,
        spr_hash: u32,
        elapsed_ms: f32,
        tex_fps: Option<f32>,
        tex_loop: u32,
        effect_duration_ms: u32,
    ) -> Option<CachedSprFrame> {
        let spr = self.spr_cache.get(&spr_hash, self.frame_counter)?;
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

        let Ok(decoded) = spr.decode_frame(frame_idx) else {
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

    let alpha_len = tracks.alpha_times.len().min(tracks.alpha_values.len());
    let base_a = if has_nonzero_color_alpha {
        color_a
    } else {
        1.0
    };
    let final_a = if alpha_len == 0 {
        base_a
    } else {
        // Track 4 is a step-function boolean (`u32 != 0`, no interpolation).
        let idx = find_step_keyframe_index(&tracks.alpha_times, alpha_len, t_ms);
        if tracks.alpha_values[idx].to_bits() != 0 {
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
    use super::{world_entity_lighting, LruCacheMap};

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
}
