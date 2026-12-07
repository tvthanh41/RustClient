//! Live 2.5D/3D GPU world renderer bridging `ScreenHost::world_render_inputs` to `jx2-render`.
//!
//! Owns GPU-side terrain atlas/renderer, `EntityRenderPipeline`, `EntityTextureCache`,
//! `Depth24Plus` depth buffer, and `BladeTrail` without duplicating `ActiveRegionGrid` or
//! `IsometricCamera` (see `docs/evidence/live-world-render-and-tick-seam.md`).

use std::collections::HashSet;

use jx2_render::{
    clear_color_target, decode_tga, read_vfs_gbk, sync_region_textures_to_atlas, BladeTrail,
    BladeTrailConfig, CameraUniform, EntityRenderPipeline, EntityTextureCache, GraphicsContext,
    SceneItem, SkinnedSceneUniforms, TerrainBatchBuilder, TerrainRenderer, TerrainTextureAtlas,
    TimeAmbientTable,
};

use crate::host::WorldRenderInputs;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const ISOMETRIC_DEPTH_RANGE: f32 = 50000.0;
const MAX_TERRAIN_ATLAS_DIM: u32 = 8192;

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

/// GPU-side world renderer executing Clear -> Terrain -> Skinned Entities & BladeTrail.
pub struct WorldGpuRenderer {
    atlas: TerrainTextureAtlas,
    batch_builder: TerrainBatchBuilder,
    terrain: TerrainRenderer,
    entity_pipeline: EntityRenderPipeline,
    tex_cache: EntityTextureCache,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    viewport: (u32, u32),
    blade_trail: BladeTrail,
    uploaded_map_generation: u64,
    missing_textures: HashSet<u32>,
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
        let blade_trail = BladeTrail::new(BladeTrailConfig {
            lifetime_ms: 300.0,
            texture_path: String::new(),
            color: [0.4, 0.85, 1.0, 0.9],
        });

        Self {
            atlas,
            batch_builder,
            terrain,
            entity_pipeline,
            tex_cache,
            depth_texture,
            depth_view,
            viewport: (width, height),
            blade_trail,
            uploaded_map_generation: 0,
            missing_textures: HashSet::new(),
        }
    }

    #[must_use]
    pub const fn viewport(&self) -> (u32, u32) {
        self.viewport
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

    pub fn clear_map_cache(&mut self) {
        self.uploaded_map_generation = 0;
        self.missing_textures.clear();
        self.blade_trail.clear();
    }

    pub fn render_world(
        &mut self,
        ctx: &GraphicsContext,
        target_view: &wgpu::TextureView,
        clear_color: wgpu::Color,
        inputs: &WorldRenderInputs<'_>,
        now_ms: u32,
    ) {
        clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

        let ambient = inputs
            .region_grid
            .map(|grid| TimeAmbientTable::default().sample_ambient_color(12.0, grid.wor()));

        if let (Some(grid), Some(vfs)) = (inputs.region_grid, inputs.vfs) {
            if self.uploaded_map_generation != inputs.map_generation {
                let _ = sync_region_textures_to_atlas(grid, vfs, &mut self.atlas, ctx.queue());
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
                    let Some(hash) = mesh_item.texture_hash else {
                        continue;
                    };
                    if self.tex_cache.get_view(hash).is_some()
                        || self.missing_textures.contains(&hash)
                    {
                        continue;
                    }
                    let uploaded = inputs
                        .sim
                        .resolved_texture_path(hash)
                        .and_then(|path| read_vfs_gbk(vfs, path).ok())
                        .and_then(|bytes| decode_tga(&bytes).ok())
                        .is_some_and(|img| {
                            if img.width > 0 && img.height > 0 && !img.rgba.is_empty() {
                                self.tex_cache.upload_rgba8(
                                    ctx.device(),
                                    ctx.queue(),
                                    hash,
                                    img.width,
                                    img.height,
                                    &img.rgba,
                                );
                                true
                            } else {
                                false
                            }
                        });
                    if !uploaded {
                        self.missing_textures.insert(hash);
                    }
                }
            }

            let now_f32 = now_ms as f32;
            if inputs.local_attacking {
                if let Some((px, py)) = inputs.local_pos_mps {
                    let angle = now_f32 * 0.014;
                    let (sa, ca) = angle.sin_cos();
                    self.blade_trail.push_sample(
                        [px + ca * 55.0, py + sa * 55.0, 45.0],
                        [px + ca * 15.0, py + sa * 15.0, 35.0],
                        now_f32,
                    );
                }
            }
            self.blade_trail.update(now_f32);
            let trail_verts = self.blade_trail.generate_ribbon_mesh(now_f32);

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

            self.entity_pipeline.render_scene_queue(
                ctx.device(),
                ctx.queue(),
                target_view,
                Some(&self.depth_view),
                self.viewport,
                &scene_uniforms,
                &self.tex_cache,
                &frame.scene,
                &trail_verts,
            );
        }
    }
}
