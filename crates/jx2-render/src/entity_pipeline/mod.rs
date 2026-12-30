//! WGPU Render Pipelines & WGSL Shaders for 2D Sprites & Hardware-Skinned 3D Meshes.
//!
//! Modern replacement for Kingsoft's 10 fixed Direct3D 9 `vs.1.1` shaders
//! (`VA 0x10117a90..0x1011bf10` in `represent3.dll`).
//!
//! Supports:
//! - Unified hardware skeletal skinning (up to 4 weighted bone influences per vertex).
//! - Compact GPU storage buffer bone palette rendering player and high-bone NPC meshes in a single draw call.
//! - 4 Alpha Blending modes: `Opaque`, `AlphaTest` (alpha <= 5/255 discard), `AlphaBlend`, and `Additive`.
//! - Seamless depth testing and 2.5D Isometric projection matching `world_to_screen`.

mod buffers;
mod init;
mod model_pass;
mod preview_math;
mod scene_pass;
#[cfg(test)]
mod tests;
mod texture_cache;
mod types;

use buffers::*;
pub use buffers::{MeshGpuCache, DEFAULT_MESH_GPU_CACHE_CAPACITY};
pub use preview_math::{
    build_preview_ortho_view_proj, build_preview_view_proj, build_preview_world_transform,
};
use std::collections::HashMap;
use std::num::NonZeroU64;
pub use texture_cache::{downsample_rgba8_2x2, EntityTextureCache};
pub use types::*;
use wgpu::util::DeviceExt;

use crate::fx::BladeRibbonVertex;
use crate::material::{MaterialFile, MaterialSubset, MaterialSubsetFlags};
use crate::mesh::{MeshFile, MeshId, MeshVertex};
use crate::model::{Model3D, SkeletalPose, MAT4_IDENTITY};
use crate::scene_queue::{BlendMode, SceneItem, SceneLayer, SceneQueue, TextureWrapMode};
use crate::spr_anim::SpriteQuad;
use crate::terrain::CameraUniform;

/// Picks the draw blend mode for one subset; legacy default is `ZWRITE=1`, `ALPHABLEND=0` (represent3.dll `0x1000451f..0x10004606`).
#[must_use]
pub fn resolve_subset_blend_mode(subset: &MaterialSubset) -> BlendMode {
    if subset.flags.0 & MaterialSubsetFlags::ADDITIVE_BLEND != 0 {
        BlendMode::Additive
    } else if subset.flags.0 & MaterialSubsetFlags::ALPHA_TEST != 0 || subset.has_opacity_stage() {
        BlendMode::AlphaTest
    } else {
        BlendMode::Opaque
    }
}

/// Material slot for one mesh subset: `material_id`, or the enumeration index when `material_id` is out of range.
#[must_use]
pub fn resolve_material_slot(
    material_id: u32,
    enumeration_index: usize,
    slot_count: usize,
) -> usize {
    let id = material_id as usize;
    if id < slot_count {
        id
    } else {
        enumeration_index
    }
}

/// Complete GPU pipeline state manager coordinating 2D Sprite and 3D Skinned Mesh pipelines.
pub struct EntityRenderPipeline {
    /// Bind group layout for 2D sprites (Camera uniform, texture, sampler).
    pub sprite_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout 0 for 3D skinned meshes (Scene uniforms).
    pub scene_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout 1 for 3D skinned meshes (Model uniforms, Bone palette, texture, sampler).
    pub model_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout 1 for unlit blade trails (texture, sampler).
    pub trail_bind_group_layout: wgpu::BindGroupLayout,

    /// 2D Sprite RenderPipelines per blend mode.
    pub sprite_opaque: wgpu::RenderPipeline,
    pub sprite_alpha_test: wgpu::RenderPipeline,
    pub sprite_alpha_blend: wgpu::RenderPipeline,
    pub sprite_additive: wgpu::RenderPipeline,

    /// 3D Skinned Mesh RenderPipelines per blend mode.
    pub skinned_opaque: wgpu::RenderPipeline,
    pub skinned_alpha_test: wgpu::RenderPipeline,
    pub skinned_alpha_blend: wgpu::RenderPipeline,
    pub skinned_additive: wgpu::RenderPipeline,

    /// Unlit double-sided `ZWRITE=false` blade-trail pipelines (`SrcAlpha/InvSrcAlpha`, `One/OneMinusSrcColor`).
    pub trail_alpha_blend: wgpu::RenderPipeline,
    pub trail_screen_blend: wgpu::RenderPipeline,

    /// Depth-disabled (`Always`, `depth_write = false`) 2D Sprite and 3D Skinned Mesh pipelines.
    sprite_no_depth: [wgpu::RenderPipeline; 4],
    skinned_no_depth: [wgpu::RenderPipeline; 4],

    /// Persistent GPU cache for immutable static/skinned mesh VBs and IBs.
    mesh_cache: MeshGpuCache,
    /// Growable dynamic-offset model uniform slab and bone matrix storage buffer.
    model_slab: DynamicUniformSlab,
    bone_storage: BoneStorageBuffer,
    /// Cached group-1 BindGroups keyed by `(tex_cache_id, effective_tex_key, wrap_mode)`.
    model_bind_groups: HashMap<(u64, Option<u32>, TextureWrapMode), wgpu::BindGroup>,
    cached_slab_generations: (u64, u64),
    model_bind_group_creates: u64,

    /// Persistent scene-level uniform buffers and group-0 BindGroups.
    scene_buffer: wgpu::Buffer,
    point_lights_buffer: wgpu::Buffer,
    scene_bind_group: wgpu::BindGroup,
    unlit_scene_buffer: wgpu::Buffer,
    unlit_scene_bind_group: wgpu::BindGroup,

    /// Persistent 2D sprite camera uniform, static quad index buffer, growable VB, and BG cache.
    sprite_camera_buffer: wgpu::Buffer,
    sprite_index_buffer: wgpu::Buffer,
    sprite_index_quad_capacity: usize,
    sprite_vertex_buffer: wgpu::Buffer,
    sprite_vertex_quad_capacity: usize,
    sprite_vertices_staging: Vec<GpuSpriteVertex>,
    sprite_bind_groups: HashMap<(u64, Option<u32>), wgpu::BindGroup>,
    last_sprite_batch_count: usize,
    last_sprite_quad_count: usize,

    /// Per-frame growable dynamic vertex slab for Type-6 morph-animated `.3e` meshes.
    morph_vertex_buffer: wgpu::Buffer,
    morph_vertex_capacity: usize,
    morph_slab_generation: u64,
    morph_vertices_staging: Vec<GpuSkinnedVertex>,
    last_morph_vertices_uploaded: usize,

    /// Persistent growable vertex buffer and texture bind groups for weapon blade trails.
    trail_vertex_buffer: wgpu::Buffer,
    trail_vertex_capacity: usize,
    trail_vertex_allocs: u64,
    trail_vertices_staging: Vec<BladeRibbonVertex>,
    trail_bind_groups: HashMap<(u64, Option<u32>), wgpu::BindGroup>,

    /// Reusable per-frame scratch buffers for `record_scene_queues` / `render_models_inner`.
    sorted_indices_scratch: Vec<(usize, usize)>,
    prepared_draws_scratch: Vec<PreparedSceneDraw>,
    prepared_subsets_scratch: Vec<SubsetDraw>,
    phase_draws_scratch: [Vec<usize>; 5],
    resolved_subset_bind_groups_scratch: Vec<wgpu::BindGroup>,

    /// Per-frame draw-dispatch telemetry from the most recent `record_scene_queues` pass.
    last_frame_phase_classifications: usize,
    last_frame_pipeline_binds: usize,
    last_frame_group0_binds: usize,
    last_frame_group1_binds: usize,
    last_frame_vb_binds: usize,
    last_frame_ib_binds: usize,
}

impl EntityRenderPipeline {
    /// Updates dynamic point lights (`@group(0) @binding(1)`) for lit skinned/static meshes.
    pub fn set_point_lights(&self, queue: &wgpu::Queue, lights: &[GpuPointLight]) {
        let uniform = PointLightsUniform::from_lights(lights);
        queue.write_buffer(&self.point_lights_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    /// Clears dynamic point lights (`count = 0`).
    pub fn clear_point_lights(&self, queue: &wgpu::Queue) {
        let uniform = PointLightsUniform::default();
        queue.write_buffer(&self.point_lights_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    /// Returns a snapshot of internal GPU cache, uniform slab, and sprite batch metrics.
    #[inline]
    pub fn cache_stats(&self) -> EntityPipelineCacheStats {
        EntityPipelineCacheStats {
            mesh_cache_len: self.mesh_cache.len(),
            mesh_cache_uploads: self.mesh_cache.total_uploads(),
            model_bind_group_cache_len: self.model_bind_groups.len(),
            model_bind_group_creates: self.model_bind_group_creates,
            sprite_bind_group_cache_len: self.sprite_bind_groups.len(),
            model_slab_capacity: self.model_slab.capacity_slots,
            model_slab_generation: self.model_slab.generation,
            bone_slab_capacity: self.bone_storage.capacity_matrices,
            bone_slab_generation: self.bone_storage.generation,
            last_bone_matrices_uploaded: self.bone_storage.last_uploaded_matrices,
            morph_slab_capacity: self.morph_vertex_capacity,
            morph_slab_generation: self.morph_slab_generation,
            last_morph_vertices_uploaded: self.last_morph_vertices_uploaded,
            last_sprite_batch_count: self.last_sprite_batch_count,
            last_sprite_quad_count: self.last_sprite_quad_count,
            last_frame_phase_classifications: self.last_frame_phase_classifications,
            last_frame_pipeline_binds: self.last_frame_pipeline_binds,
            last_frame_group0_binds: self.last_frame_group0_binds,
            last_frame_group1_binds: self.last_frame_group1_binds,
            last_frame_vb_binds: self.last_frame_vb_binds,
            last_frame_ib_binds: self.last_frame_ib_binds,
        }
    }

    #[inline]
    fn reset_last_frame_dispatch_stats(&mut self) {
        self.last_frame_phase_classifications = 0;
        self.last_frame_pipeline_binds = 0;
        self.last_frame_group0_binds = 0;
        self.last_frame_group1_binds = 0;
        self.last_frame_vb_binds = 0;
        self.last_frame_ib_binds = 0;
    }

    /// Configures the maximum number of cached static meshes in `MeshGpuCache`.
    pub fn set_mesh_cache_capacity(&mut self, capacity: usize) {
        self.mesh_cache.set_capacity(capacity);
    }

    /// Returns the number of times the persistent blade-trail vertex buffer has been allocated.
    #[inline]
    pub const fn trail_vertex_alloc_count(&self) -> u64 {
        self.trail_vertex_allocs
    }

    /// Removes cached model, sprite, and trail bind groups referencing evicted texture keys.
    pub fn invalidate_texture_bind_groups(&mut self, tex_cache_id: u64, evicted_keys: &[u32]) {
        for &tex_key in evicted_keys {
            self.model_bind_groups
                .remove(&(tex_cache_id, Some(tex_key), TextureWrapMode::Repeat));
            self.model_bind_groups.remove(&(
                tex_cache_id,
                Some(tex_key),
                TextureWrapMode::ClampToEdge,
            ));
            self.sprite_bind_groups
                .remove(&(tex_cache_id, Some(tex_key)));
            self.trail_bind_groups
                .remove(&(tex_cache_id, Some(tex_key)));
        }
    }

    fn sync_model_bind_group_cache_generations(&mut self) {
        let gens = (self.model_slab.generation, self.bone_storage.generation);
        if self.cached_slab_generations != gens {
            self.model_bind_groups.clear();
            self.cached_slab_generations = gens;
        }
    }

    fn ensure_model_bind_group(
        &mut self,
        device: &wgpu::Device,
        tex_cache: &EntityTextureCache,
        effective_tex_key: Option<u32>,
        wrap_mode: TextureWrapMode,
    ) {
        let key = (tex_cache.cache_id, effective_tex_key, wrap_mode);
        if self.model_bind_groups.contains_key(&key) {
            return;
        }
        let tex_view = effective_tex_key
            .and_then(|h| tex_cache.get_view(h))
            .unwrap_or(&tex_cache.fallback_view);
        let sampler = match wrap_mode {
            TextureWrapMode::Repeat => &tex_cache.sampler,
            TextureWrapMode::ClampToEdge => &tex_cache.clamp_sampler,
        };
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_model_cached_bg"),
            layout: &self.model_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.model_slab.buffer,
                        offset: 0,
                        size: NonZeroU64::new(std::mem::size_of::<ModelUniforms>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.bone_storage.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        self.model_bind_group_creates += 1;
        self.model_bind_groups.insert(key, bg);
    }

    fn ensure_sprite_bind_group(
        &mut self,
        device: &wgpu::Device,
        tex_cache: &EntityTextureCache,
        effective_tex_key: Option<u32>,
    ) {
        let key = (tex_cache.cache_id, effective_tex_key);
        if self.sprite_bind_groups.contains_key(&key) {
            return;
        }
        let tex_view = effective_tex_key
            .and_then(|h| tex_cache.get_view(h))
            .unwrap_or(&tex_cache.fallback_view);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_sprite_cached_bg"),
            layout: &self.sprite_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.sprite_camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&tex_cache.clamp_sampler),
                },
            ],
        });
        self.sprite_bind_groups.insert(key, bg);
    }

    fn ensure_trail_bind_group(
        &mut self,
        device: &wgpu::Device,
        tex_cache: &EntityTextureCache,
        effective_tex_key: Option<u32>,
    ) {
        let key = (tex_cache.cache_id, effective_tex_key);
        if self.trail_bind_groups.contains_key(&key) {
            return;
        }
        let tex_view = effective_tex_key
            .and_then(|h| tex_cache.get_view(h))
            .unwrap_or(&tex_cache.fallback_view);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_trail_cached_bg"),
            layout: &self.trail_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&tex_cache.clamp_sampler),
                },
            ],
        });
        self.trail_bind_groups.insert(key, bg);
    }

    /// Returns the appropriate sprite pipeline for the given blend mode.
    #[inline]
    pub fn get_sprite_pipeline(&self, mode: BlendMode) -> &wgpu::RenderPipeline {
        self.get_sprite_pipeline_with_depth(mode, true)
    }

    /// Returns the sprite pipeline for the given blend mode and `depth_test` toggle.
    #[inline]
    pub fn get_sprite_pipeline_with_depth(
        &self,
        mode: BlendMode,
        depth_test: bool,
    ) -> &wgpu::RenderPipeline {
        if !depth_test {
            return &self.sprite_no_depth[mode as usize];
        }
        match mode {
            BlendMode::Opaque => &self.sprite_opaque,
            BlendMode::AlphaTest => &self.sprite_alpha_test,
            BlendMode::AlphaBlend => &self.sprite_alpha_blend,
            BlendMode::Additive => &self.sprite_additive,
        }
    }

    /// Returns the appropriate skinned mesh pipeline for the given blend mode.
    #[inline]
    pub fn get_skinned_pipeline(&self, mode: BlendMode) -> &wgpu::RenderPipeline {
        self.get_skinned_pipeline_with_depth(mode, true)
    }

    /// Returns the skinned mesh pipeline for the given blend mode and `depth_test` toggle.
    #[inline]
    pub fn get_skinned_pipeline_with_depth(
        &self,
        mode: BlendMode,
        depth_test: bool,
    ) -> &wgpu::RenderPipeline {
        if !depth_test {
            return &self.skinned_no_depth[mode as usize];
        }
        match mode {
            BlendMode::Opaque => &self.skinned_opaque,
            BlendMode::AlphaTest => &self.skinned_alpha_test,
            BlendMode::AlphaBlend => &self.skinned_alpha_blend,
            BlendMode::Additive => &self.skinned_additive,
        }
    }
}
