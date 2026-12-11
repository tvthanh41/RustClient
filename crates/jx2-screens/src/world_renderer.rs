//! Live 2.5D/3D GPU world renderer bridging `ScreenHost::world_render_inputs` to `jx2-render`.
//!
//! Owns GPU-side terrain atlas/renderer, `EntityRenderPipeline`, `EntityTextureCache`,
//! and `Depth24Plus` depth buffer without duplicating `ActiveRegionGrid` or
//! `IsometricCamera` (see `docs/evidence/live-world-render-and-tick-seam.md`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_render::{
    apply_opacity_mask_if_opaque, calculate_isometric_sort_key, clear_color_target,
    decode_gbk_text, decode_tga, hash_gbk_path, read_vfs_gbk, sync_region_textures_to_atlas,
    BlendMode, CameraUniform, Effect3eFile, EffectKeyTracks, EntityRenderPipeline,
    EntityTextureCache, GraphicsContext, IsometricCamera, SceneItem, SceneLayer, SceneQueue,
    SkinnedSceneUniforms, SprFile, SpriteQuad, TerrainBatchBuilder, TerrainRenderer,
    TerrainTextureAtlas, TimeAmbientTable, WorldMpsCoord, DEFAULT_TICK_MS, Z_ELEVATION_FACTOR,
    Z_ELEVATION_SHIFT,
};
use jx2_vfs::VirtualFileSystem;
use jx2_world::{MissileRenderDescriptor, SkillEffectRenderDescriptor};

use crate::host::WorldRenderInputs;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const ISOMETRIC_DEPTH_RANGE: f32 = 50000.0;
const MAX_TERRAIN_ATLAS_DIM: u32 = 8192;
const MIN_MISSILE_SPRITE_DIM_PX: f32 = 24.0;
// Offset above 32-bit entity dw_ids so additive missiles sort after entities at equal depth.
const MISSILE_ENTITY_ID_BASE: u64 = 1 << 40;
const SKILL_EFFECT_ENTITY_ID_BASE: u64 = 2 << 40;

#[derive(Debug, Clone, Copy)]
struct CachedSprFrame {
    tex_key: u32,
    width: f32,
    height: f32,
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

/// GPU-side world renderer executing Clear -> Terrain -> Skinned Entities.
pub struct WorldGpuRenderer {
    atlas: TerrainTextureAtlas,
    batch_builder: TerrainBatchBuilder,
    terrain: TerrainRenderer,
    entity_pipeline: EntityRenderPipeline,
    tex_cache: EntityTextureCache,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    viewport: (u32, u32),
    uploaded_map_id: Option<u32>,
    uploaded_map_generation: u64,
    missing_textures: HashSet<u32>,
    effect_3e_cache: HashMap<u32, Arc<Effect3eFile>>,
    spr_cache: HashMap<u32, SprFile>,
    spr_frame_cache: HashMap<(u32, usize), CachedSprFrame>,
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
            entity_pipeline,
            tex_cache,
            depth_texture,
            depth_view,
            viewport: (width, height),
            uploaded_map_id: None,
            uploaded_map_generation: 0,
            missing_textures: HashSet::new(),
            effect_3e_cache: HashMap::new(),
            spr_cache: HashMap::new(),
            spr_frame_cache: HashMap::new(),
        }
    }

    #[must_use]
    pub const fn viewport(&self) -> (u32, u32) {
        self.viewport
    }

    #[must_use]
    pub fn terrain_atlas_allocations(&self) -> usize {
        self.atlas.packer().allocation_count()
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
        // Skip zero-filling the up to 256 MiB CPU atlas backing buffer when already empty.
        if self.atlas.packer().allocation_count() > 0 {
            self.atlas.clear();
        }
    }

    pub fn clear_map_cache(&mut self) {
        self.clear_terrain_atlas_if_nonempty();
        self.uploaded_map_id = None;
        self.uploaded_map_generation = 0;
        self.missing_textures.clear();
    }

    pub fn render_world(
        &mut self,
        ctx: &GraphicsContext,
        target_view: &wgpu::TextureView,
        clear_color: wgpu::Color,
        inputs: &WorldRenderInputs<'_>,
        _now_ms: u32,
    ) {
        clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

        let ambient = inputs
            .region_grid
            .map(|grid| TimeAmbientTable::default().sample_ambient_color(12.0, grid.wor()));

        if let (Some(grid), Some(vfs)) = (inputs.region_grid, inputs.vfs) {
            let map_changed = self.uploaded_map_id != Some(grid.map_id());
            if map_changed {
                self.clear_terrain_atlas_if_nonempty();
                self.uploaded_map_id = Some(grid.map_id());
            }
            if map_changed || self.uploaded_map_generation != inputs.map_generation {
                let uploaded =
                    sync_region_textures_to_atlas(grid, vfs, &mut self.atlas, ctx.queue());
                tracing::info!(map_id = ?grid.map_id(), uploaded, "terrain textures uploaded");
                self.uploaded_map_generation = inputs.map_generation;
            }
            let quads = self
                .batch_builder
                .build_visible_quads(grid, inputs.camera, &self.atlas);
            let camera_uniform = CameraUniform {
                viewport_size: [
                    inputs.camera.viewport_width.max(1) as f32,
                    inputs.camera.viewport_height.max(1) as f32,
                ],
                _padding: [0.0; 2],
                ambient_rgba: ambient.unwrap_or([1.0, 1.0, 1.0, 1.0]),
            };
            if let Err(err) =
                self.terrain
                    .render_batch(ctx, target_view, &self.atlas, camera_uniform, quads)
            {
                tracing::warn!(%err, "WorldGpuRenderer: terrain render_batch failed");
            }
        }

        if let Some(frame) = inputs.render_frame {
            if let Some(vfs) = inputs.vfs {
                for entry in frame.scene.items() {
                    let SceneItem::Mesh(mesh_item) = &entry.item else {
                        continue;
                    };
                    let fallback = if mesh_item.subset_texture_hashes.is_empty() {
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
                                self.tex_cache.upload_rgba8(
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

            let ambient_color = ambient.map_or([0.75, 0.75, 0.75, 1.0], |a| {
                [
                    (a[0] * 0.65 + 0.25).min(1.0),
                    (a[1] * 0.65 + 0.25).min(1.0),
                    (a[2] * 0.65 + 0.25).min(1.0),
                    1.0,
                ]
            });
            let scene_uniforms = SkinnedSceneUniforms {
                view_proj: inputs
                    .camera
                    .build_isometric_view_proj(ISOMETRIC_DEPTH_RANGE),
                light_dir: [0.35, -0.45, 0.82, 0.0],
                ambient_color,
                diffuse_color: [0.65, 0.65, 0.65, 1.0],
            };

            let merged_scene_storage;
            let scene_to_render = if frame.missiles.is_empty() && frame.skill_effects.is_empty() {
                &frame.scene
            } else {
                let mut merged = frame.scene.clone();
                if !frame.missiles.is_empty() {
                    self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut merged);
                }
                if !frame.skill_effects.is_empty() {
                    self.append_skill_effects(ctx, inputs, &frame.skill_effects, &mut merged);
                }
                merged.sort();
                merged_scene_storage = merged;
                &merged_scene_storage
            };

            self.entity_pipeline.render_scene_queue(
                ctx.device(),
                ctx.queue(),
                target_view,
                Some(&self.depth_view),
                self.viewport,
                &scene_uniforms,
                &self.tex_cache,
                scene_to_render,
                &[],
            );
        }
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
            push_centered_sprite_quad(
                scene,
                sort_key,
                entity_id,
                screen.x,
                screen.y,
                w,
                h,
                fallback_color,
                0,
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
        elapsed_ms: f32,
        looping: bool,
        crit: bool,
        entity_id: u64,
        scene: &mut SceneQueue,
    ) -> Option<usize> {
        let resolved_path = resolve_sfx_virtual_path(sfx_raw, crit)?;
        let path = resolved_path.as_slice();
        let zoom_scale = camera.zoom_scale().max(0.01);
        let base_screen =
            camera.world_to_screen(WorldMpsCoord::new(world_mps.0, world_mps.1, height));

        if raw_ends_with_ascii_ci(path, b".spr") {
            let spr_hash = jx2_vfs::hash_bytes(path);
            if spr_hash == 0 {
                return None;
            }
            let frame = self.resolve_spr_frame_raw(ctx, vfs, spr_hash, path, elapsed_ms)?;
            let w = frame.width.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let h = frame.height.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let sort_key = calculate_isometric_sort_key(f64::from(world_mps.1), f64::from(height));
            push_centered_sprite_quad(
                scene,
                sort_key,
                entity_id,
                base_screen.x,
                base_screen.y,
                w,
                h,
                [1.0, 1.0, 1.0, 1.0],
                frame.tex_key,
            );
            return Some(1);
        }

        if raw_ends_with_ascii_ci(path, b".3e") {
            let raw_hash = jx2_vfs::hash_bytes(path);
            if raw_hash == 0 || self.missing_textures.contains(&raw_hash) {
                return None;
            }
            let effect = if let Some(cached) = self.effect_3e_cache.get(&raw_hash) {
                Arc::clone(cached)
            } else {
                let parsed = read_raw_vfs_bytes(vfs, path, raw_hash)
                    .and_then(|bytes| Effect3eFile::parse(&bytes).ok());
                let Some(parsed) = parsed else {
                    self.note_missing_texture(raw_hash, ".3e missing or parse failed");
                    return None;
                };
                let arc = Arc::new(parsed);
                self.effect_3e_cache.insert(raw_hash, Arc::clone(&arc));
                arc
            };

            if !looping && effect.duration_ms > 0 && elapsed_ms > effect.duration_ms as f32 {
                return Some(0);
            }
            let track_time_ms = evaluate_track_time_ms(elapsed_ms, effect.duration_ms, looping);
            let elevation_factor = Z_ELEVATION_FACTOR as f32 / (1 << Z_ELEVATION_SHIFT) as f32;
            let mut emitted = 0usize;
            let mut resolved_any_spr = false;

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
                let Some(frame) =
                    self.resolve_spr_frame_gbk(ctx, vfs, spr_hash, spr_path, elapsed_ms)
                else {
                    continue;
                };
                resolved_any_spr = true;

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
                // Track 3 (`velocity_values` in `EffectKeyTracks`) is 3D scale `[sx, sy, sz]` (default `[1.0, 1.0, 1.0]`);
                // Track 1 (`scale_values`, default `0.0`) is Y-axis rotation and must not scale or cull quads.
                // See `docs/evidence/skill-animation-and-3e-sfx-rendering.md` Addendum (2026-12-10).
                let scale_xyz = sample_vec3_track(
                    &emitter.tracks.velocity_times,
                    &emitter.tracks.velocity_values,
                    track_time_ms,
                    [1.0, 1.0, 1.0],
                );
                if !scale_xyz[0].is_finite()
                    || !scale_xyz[1].is_finite()
                    || scale_xyz[0] <= 0.0
                    || scale_xyz[1] <= 0.0
                {
                    continue;
                }

                let color = evaluate_emitter_color(&emitter.tracks, track_time_ms);
                if color[3] <= 0.0 {
                    continue;
                }

                let raw_w = if emitter.base_size[0].is_finite() && emitter.base_size[0] > 0.0 {
                    emitter.base_size[0]
                } else {
                    frame.width.max(MIN_MISSILE_SPRITE_DIM_PX)
                };
                let raw_h = if emitter.base_size[1].is_finite() && emitter.base_size[1] > 0.0 {
                    emitter.base_size[1]
                } else {
                    frame.height.max(MIN_MISSILE_SPRITE_DIM_PX)
                };
                let w = raw_w * scale_xyz[0] * zoom_scale;
                let h = raw_h * scale_xyz[1] * zoom_scale;
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }

                let cx = base_screen.x + pos[0] * zoom_scale;
                let cy = base_screen.y + (pos[2] * 0.5 - pos[1] * elevation_factor) * zoom_scale;
                let sort_key = calculate_isometric_sort_key(
                    f64::from(world_mps.1) + f64::from(pos[2]),
                    f64::from(height) + f64::from(pos[1]),
                );
                push_centered_sprite_quad(
                    scene,
                    sort_key,
                    entity_id,
                    cx,
                    cy,
                    w,
                    h,
                    color,
                    frame.tex_key,
                );
                emitted += 1;
            }

            return resolved_any_spr.then_some(emitted);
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
        if !self.spr_cache.contains_key(&spr_hash) {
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
            self.spr_cache.insert(spr_hash, spr);
        }
        self.decode_cached_spr_frame(ctx, spr_hash, elapsed_ms)
    }

    fn resolve_spr_frame_gbk(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        spr_path: &str,
        elapsed_ms: f32,
    ) -> Option<CachedSprFrame> {
        if !self.spr_cache.contains_key(&spr_hash) {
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
            self.spr_cache.insert(spr_hash, spr);
        }
        self.decode_cached_spr_frame(ctx, spr_hash, elapsed_ms)
    }

    fn decode_cached_spr_frame(
        &mut self,
        ctx: &GraphicsContext,
        spr_hash: u32,
        elapsed_ms: f32,
    ) -> Option<CachedSprFrame> {
        let spr = self.spr_cache.get(&spr_hash)?;
        let frame_count = spr.frame_count().max(1);
        let interval = spr.interval();
        let frame_interval_ms = if interval == 0 {
            DEFAULT_TICK_MS
        } else {
            f32::from(interval) * DEFAULT_TICK_MS
        };
        let frame_idx = if frame_count <= 1 {
            0
        } else {
            ((elapsed_ms.max(0.0) / frame_interval_ms.max(1.0)) as usize) % frame_count
        };

        if let Some(&cached) = self.spr_frame_cache.get(&(spr_hash, frame_idx)) {
            return Some(cached);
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
        self.spr_frame_cache.insert((spr_hash, frame_idx), cached);
        Some(cached)
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn push_centered_sprite_quad(
    scene: &mut SceneQueue,
    sort_key: f64,
    entity_id: u64,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
    tex_key: u32,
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
    scene.push_sprite(
        SceneLayer::WorldEntity,
        sort_key,
        entity_id,
        quad,
        BlendMode::Additive,
        u64::from(tex_key),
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

fn evaluate_emitter_color(tracks: &EffectKeyTracks, t_ms: f32) -> [f32; 4] {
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

    [rgb[0], rgb[1], rgb[2], final_a]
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
