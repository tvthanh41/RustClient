//! Live 2.5D/3D GPU world renderer bridging `ScreenHost::world_render_inputs` to `jx2-render`.
//!
//! Owns GPU-side terrain atlas/renderer, `EntityRenderPipeline`, `EntityTextureCache`,
//! and `Depth24Plus` depth buffer without duplicating `ActiveRegionGrid` or
//! `IsometricCamera` (see `docs/evidence/live-world-render-and-tick-seam.md`).

use std::collections::{HashMap, HashSet};

use jx2_combat::MissilePhase;
use jx2_render::{
    apply_opacity_mask_if_opaque, calculate_isometric_sort_key, clear_color_target,
    decode_gbk_text, decode_tga, hash_gbk_path, read_vfs_gbk, sync_region_textures_to_atlas,
    BlendMode, CameraUniform, Effect3eFile, EntityRenderPipeline, EntityTextureCache,
    GraphicsContext, SceneItem, SceneLayer, SceneQueue, SkinnedSceneUniforms, SprFile, SpriteQuad,
    TerrainBatchBuilder, TerrainRenderer, TerrainTextureAtlas, TimeAmbientTable, WorldMpsCoord,
};
use jx2_vfs::VirtualFileSystem;
use jx2_world::MissileRenderDescriptor;

use crate::host::WorldRenderInputs;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const ISOMETRIC_DEPTH_RANGE: f32 = 50000.0;
const MAX_TERRAIN_ATLAS_DIM: u32 = 8192;
const MIN_MISSILE_SPRITE_DIM_PX: f32 = 24.0;
// Offset above 32-bit entity dw_ids so additive missiles sort after entities at equal depth.
const MISSILE_ENTITY_ID_BASE: u64 = 1 << 40;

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
    missile_tex_dims: HashMap<u32, (f32, f32)>,
    missile_3e_spr_hashes: HashMap<u32, u32>,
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
            missile_tex_dims: HashMap::new(),
            missile_3e_spr_hashes: HashMap::new(),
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
            let scene_to_render = if frame.missiles.is_empty() {
                &frame.scene
            } else {
                let mut merged = frame.scene.clone();
                self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut merged);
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
            let Some(fallback_color) = missile_phase_fallback_color(missile.phase) else {
                continue;
            };
            let resolved = inputs
                .vfs
                .and_then(|vfs| self.resolve_missile_texture(ctx, vfs, &missile.sfx_raw));
            let ((sprite_w, sprite_h), color, texture_id) = match resolved {
                Some((tex_hash, dims)) => (dims, [1.0, 1.0, 1.0, 1.0], u64::from(tex_hash)),
                None => ((0.0, 0.0), fallback_color, 0),
            };

            let screen = inputs.camera.world_to_screen(WorldMpsCoord::new(
                missile.world_mps.0,
                missile.world_mps.1,
                missile.height,
            ));
            let w = sprite_w.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let h = sprite_h.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let half_w = w * 0.5;
            let half_h = h * 0.5;

            let quad = SpriteQuad {
                x0: screen.x - half_w,
                y0: screen.y - half_h,
                x1: screen.x + half_w,
                y1: screen.y + half_h,
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                color,
            };
            let sort_key = calculate_isometric_sort_key(
                f64::from(missile.world_mps.1),
                f64::from(missile.height),
            );
            scene.push_sprite(
                SceneLayer::WorldEntity,
                sort_key,
                MISSILE_ENTITY_ID_BASE | u64::from(missile.def_id),
                quad,
                BlendMode::Additive,
                texture_id,
            );
        }
    }

    fn resolve_missile_texture(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        sfx_raw: &[u8],
    ) -> Option<(u32, (f32, f32))> {
        let resolved_path = resolve_sfx_virtual_path(sfx_raw, false)?;
        let path = resolved_path.as_slice();

        if raw_ends_with_ascii_ci(path, b".spr") {
            let tex_hash = jx2_vfs::hash_bytes(path);
            if tex_hash == 0 {
                return None;
            }
            if self.tex_cache.get_view(tex_hash).is_some() {
                let dims = self
                    .missile_tex_dims
                    .get(&tex_hash)
                    .copied()
                    .unwrap_or((0.0, 0.0));
                return Some((tex_hash, dims));
            }
            if self.missing_textures.contains(&tex_hash) {
                return None;
            }
            let uploaded = read_raw_vfs_bytes(vfs, path, tex_hash)
                .and_then(|bytes| self.upload_spr_frame0(ctx, tex_hash, &bytes));
            if let Some(dims) = uploaded {
                return Some((tex_hash, dims));
            }
            self.note_missing_texture(tex_hash, ".spr frame 0 upload failed");
            return None;
        }

        if raw_ends_with_ascii_ci(path, b".3e") {
            let raw_hash = jx2_vfs::hash_bytes(path);
            if let Some(&tex_hash) = self.missile_3e_spr_hashes.get(&raw_hash) {
                if tex_hash != 0 && self.tex_cache.get_view(tex_hash).is_some() {
                    let dims = self
                        .missile_tex_dims
                        .get(&tex_hash)
                        .copied()
                        .unwrap_or((0.0, 0.0));
                    return Some((tex_hash, dims));
                }
            }
            if self.missing_textures.contains(&raw_hash) {
                return None;
            }

            let spr_path = read_raw_vfs_bytes(vfs, path, raw_hash)
                .and_then(|bytes| Effect3eFile::parse(&bytes).ok())
                .and_then(|effect| {
                    effect
                        .emitters
                        .into_iter()
                        .find_map(|emitter| emitter.spr_path.filter(|p| !p.is_empty()))
                });
            let Some(spr_path) = spr_path else {
                self.note_missing_texture(raw_hash, ".3e has no emitter spr");
                return None;
            };

            let tex_hash = hash_gbk_path(&spr_path);
            if tex_hash == 0 {
                self.note_missing_texture(raw_hash, ".3e spr hash is 0");
                return None;
            }
            if self.tex_cache.get_view(tex_hash).is_some() {
                self.missile_3e_spr_hashes.insert(raw_hash, tex_hash);
                let dims = self
                    .missile_tex_dims
                    .get(&tex_hash)
                    .copied()
                    .unwrap_or((0.0, 0.0));
                return Some((tex_hash, dims));
            }
            if self.missing_textures.contains(&tex_hash) {
                self.missing_textures.insert(raw_hash);
                return None;
            }

            let uploaded = read_vfs_gbk(vfs, &spr_path)
                .ok()
                .and_then(|bytes| self.upload_spr_frame0(ctx, tex_hash, &bytes));
            if let Some(dims) = uploaded {
                self.missile_3e_spr_hashes.insert(raw_hash, tex_hash);
                return Some((tex_hash, dims));
            }
            self.note_missing_texture(tex_hash, ".3e spr upload failed");
            self.missing_textures.insert(raw_hash);
            return None;
        }

        self.note_missing_texture(
            jx2_vfs::hash_bytes(path),
            "unsupported missile sfx extension",
        );
        None
    }

    fn upload_spr_frame0(
        &mut self,
        ctx: &GraphicsContext,
        tex_hash: u32,
        spr_bytes: &[u8],
    ) -> Option<(f32, f32)> {
        let spr = SprFile::parse(spr_bytes).ok()?;
        let frame0 = spr.decode_frame(0).ok()?;
        if frame0.width == 0 || frame0.height == 0 || frame0.rgba.is_empty() {
            return None;
        }
        self.tex_cache.upload_rgba8(
            ctx.device(),
            ctx.queue(),
            tex_hash,
            u32::from(frame0.width),
            u32::from(frame0.height),
            &frame0.rgba,
        );
        let dims = (f32::from(frame0.width), f32::from(frame0.height));
        self.missile_tex_dims.insert(tex_hash, dims);
        Some(dims)
    }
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
