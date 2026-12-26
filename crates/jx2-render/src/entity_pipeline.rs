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

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::util::DeviceExt;

use crate::fx::BladeRibbonVertex;
use crate::material::{MaterialFile, MaterialSubset, MaterialSubsetFlags};
use crate::mesh::{MeshFile, MeshId, MeshVertex};
use crate::model::{Model3D, SkeletalPose, MAT4_IDENTITY};
use crate::scene_queue::{BlendMode, SceneItem, SceneLayer, SceneQueue, TextureWrapMode};
use crate::spr_anim::SpriteQuad;
use crate::terrain::CameraUniform;

/// WGSL shader source for 2D batched sprite quads.
pub const SPRITE_SHADER_WGSL: &str = include_str!("shaders/sprite.wgsl");

/// WGSL shader source for hardware-skinned 3D character/NPC models.
pub const SKINNED_MESH_SHADER_WGSL: &str = include_str!("shaders/skinned_mesh.wgsl");

/// WGSL shader source for unlit textured 3D weapon blade trail ribbons.
pub const BLADE_TRAIL_SHADER_WGSL: &str = include_str!("shaders/blade_trail.wgsl");

/// One textured blade-trail ribbon draw submitted to `EntityRenderPipeline::record_scene_queues_with_trails`.
#[derive(Debug, Clone, Copy)]
pub struct BladeTrailDraw<'a> {
    pub vertices: &'a [BladeRibbonVertex],
    pub texture_key: Option<u32>,
    pub screen_blend: bool,
}

/// Legacy per-palette bone count reference (`192`); GPU bone palettes now grow dynamically in a read-only storage buffer.
pub const MAX_BONES_PER_PALETTE: usize = 192;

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

/// Default maximum number of static meshes retained in `MeshGpuCache`.
pub const DEFAULT_MESH_GPU_CACHE_CAPACITY: usize = 512;

const INITIAL_MODEL_SLAB_SLOTS: usize = 64;
const INITIAL_BONE_STORAGE_MATRICES: usize = 16;
const INITIAL_SPRITE_VERTEX_QUADS: usize = 64;
const INITIAL_SPRITE_INDEX_QUADS: usize = 256;
const INITIAL_MORPH_VERTICES: usize = 256;
const INITIAL_TRAIL_VERTICES: usize = 64;

#[inline]
const fn align_up(size: usize, align: usize) -> usize {
    let rem = size % align;
    if rem == 0 {
        size
    } else {
        size + (align - rem)
    }
}

fn upload_mesh_buffers(
    device: &wgpu::Device,
    mesh: &MeshFile,
    label: &'static str,
) -> (wgpu::Buffer, wgpu::Buffer) {
    let gpu_vertices: Vec<GpuSkinnedVertex> = mesh
        .vertices
        .iter()
        .map(GpuSkinnedVertex::from_mesh_vertex)
        .collect();
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&gpu_vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    (vertex_buffer, index_buffer)
}

fn build_sprite_quad_indices(quad_count: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(quad_count * 6);
    for q in 0..quad_count as u32 {
        let base = q * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    indices
}

struct CachedMeshBuffers {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    last_used_frame: u64,
}

/// Bounded LRU cache of immutable GPU vertex/index buffers keyed by `MeshId`.
pub struct MeshGpuCache {
    entries: HashMap<MeshId, CachedMeshBuffers>,
    capacity: usize,
    frame_counter: u64,
    total_uploads: u64,
}

impl MeshGpuCache {
    /// Creates a new cache with the given maximum entry count (clamped to at least `1`).
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(1),
            frame_counter: 0,
            total_uploads: 0,
        }
    }

    fn begin_frame(&mut self) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
    }

    /// Returns cached `(vertex_buffer, index_buffer)` for `mesh.id`, uploading on miss.
    /// Meshes with `MeshId::UNCACHED` bypass the cache and return transient buffers.
    pub fn get_or_upload(
        &mut self,
        device: &wgpu::Device,
        mesh: &MeshFile,
    ) -> (wgpu::Buffer, wgpu::Buffer) {
        if !mesh.id.is_cacheable() {
            return upload_mesh_buffers(device, mesh, "jx2_transient_mesh");
        }
        let frame = self.frame_counter;
        if let Some(entry) = self.entries.get_mut(&mesh.id) {
            entry.last_used_frame = frame;
            return (entry.vertex_buffer.clone(), entry.index_buffer.clone());
        }
        if self.entries.len() >= self.capacity {
            if let Some(evict_id) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(&id, _)| id)
            {
                self.entries.remove(&evict_id);
            }
        }
        let (vertex_buffer, index_buffer) = upload_mesh_buffers(device, mesh, "jx2_cached_mesh");
        self.total_uploads += 1;
        self.entries.insert(
            mesh.id,
            CachedMeshBuffers {
                vertex_buffer: vertex_buffer.clone(),
                index_buffer: index_buffer.clone(),
                last_used_frame: frame,
            },
        );
        (vertex_buffer, index_buffer)
    }

    /// Number of meshes currently cached on the GPU.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no meshes are cached.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Total number of GPU mesh uploads performed since creation.
    #[inline]
    pub fn total_uploads(&self) -> u64 {
        self.total_uploads
    }

    /// Updates the maximum cached mesh capacity, immediately evicting LRU entries if needed.
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity.max(1);
        while self.entries.len() > self.capacity {
            if let Some(evict_id) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(&id, _)| id)
            {
                self.entries.remove(&evict_id);
            } else {
                break;
            }
        }
    }
}

struct DynamicUniformSlab {
    label: &'static str,
    buffer: wgpu::Buffer,
    stride: usize,
    capacity_slots: usize,
    generation: u64,
    staging: Vec<u8>,
    used_slots: usize,
}

impl DynamicUniformSlab {
    fn new_model(device: &wgpu::Device, align: usize, initial_slots: usize) -> Self {
        let stride = align_up(std::mem::size_of::<ModelUniforms>(), align);
        let capacity_slots = initial_slots.max(1);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_model_uniform_slab"),
            size: (capacity_slots * stride) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            label: "jx2_model_uniform_slab",
            buffer,
            stride,
            capacity_slots,
            generation: 1,
            staging: Vec::with_capacity(capacity_slots * stride),
            used_slots: 0,
        }
    }

    fn begin_frame(&mut self) {
        self.staging.clear();
        self.used_slots = 0;
    }

    fn push_bytes(&mut self, data: &[u8]) -> u32 {
        let slot = self.used_slots;
        let start = self.staging.len();
        self.staging.resize(start + self.stride, 0);
        self.staging[start..start + data.len()].copy_from_slice(data);
        self.used_slots += 1;
        (slot * self.stride) as u32
    }

    fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.used_slots > self.capacity_slots {
            while self.capacity_slots < self.used_slots {
                self.capacity_slots = self.capacity_slots.saturating_mul(2).max(1);
            }
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: (self.capacity_slots * self.stride) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.generation += 1;
        }
        if !self.staging.is_empty() {
            queue.write_buffer(&self.buffer, 0, &self.staging);
        }
    }
}

struct BoneStorageBuffer {
    buffer: wgpu::Buffer,
    capacity_matrices: usize,
    generation: u64,
    staging: Vec<[[f32; 4]; 4]>,
    last_uploaded_matrices: usize,
}

impl BoneStorageBuffer {
    fn new(device: &wgpu::Device, initial_matrices: usize) -> Self {
        let capacity_matrices = initial_matrices.max(1);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_bone_storage_buf"),
            size: (capacity_matrices * std::mem::size_of::<[[f32; 4]; 4]>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity_matrices,
            generation: 1,
            staging: Vec::with_capacity(capacity_matrices),
            last_uploaded_matrices: 0,
        }
    }

    fn begin_frame(&mut self) {
        self.staging.clear();
        self.last_uploaded_matrices = 0;
    }

    fn push_pose(&mut self, pose: &SkeletalPose) -> (u32, u32) {
        if pose.bone_palette.is_empty() {
            return (0, 0);
        }
        let offset = self.staging.len() as u32;
        let count = pose.bone_palette.len() as u32;
        self.staging.extend_from_slice(&pose.bone_palette);
        (offset, count)
    }

    fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.last_uploaded_matrices = self.staging.len();
        if self.staging.len() > self.capacity_matrices {
            while self.capacity_matrices < self.staging.len() {
                self.capacity_matrices = self.capacity_matrices.saturating_mul(2).max(1);
            }
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_bone_storage_buf"),
                size: (self.capacity_matrices * std::mem::size_of::<[[f32; 4]; 4]>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.generation += 1;
        }
        if !self.staging.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.staging));
        }
    }
}

/// Snapshot of `EntityRenderPipeline` GPU cache, slab, and sprite batching state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityPipelineCacheStats {
    pub mesh_cache_len: usize,
    pub mesh_cache_uploads: u64,
    pub model_bind_group_cache_len: usize,
    pub model_bind_group_creates: u64,
    pub sprite_bind_group_cache_len: usize,
    pub model_slab_capacity: usize,
    pub model_slab_generation: u64,
    pub bone_slab_capacity: usize,
    pub bone_slab_generation: u64,
    pub last_bone_matrices_uploaded: usize,
    pub morph_slab_capacity: usize,
    pub morph_slab_generation: u64,
    pub last_morph_vertices_uploaded: usize,
    pub last_sprite_batch_count: usize,
    pub last_sprite_quad_count: usize,
    pub last_frame_phase_classifications: usize,
    pub last_frame_pipeline_binds: usize,
    pub last_frame_group0_binds: usize,
    pub last_frame_group1_binds: usize,
    pub last_frame_vb_binds: usize,
    pub last_frame_ib_binds: usize,
}

#[inline]
const fn is_transparent_blend(mode: BlendMode) -> bool {
    matches!(mode, BlendMode::AlphaBlend | BlendMode::Additive)
}

enum PreparedSceneDraw {
    Skinned {
        vertex_buffer: Option<wgpu::Buffer>,
        index_buffer: wgpu::Buffer,
        base_vertex: i32,
        subset_start: usize,
        subset_end: usize,
        depth_test: bool,
        unlit: bool,
        layer: SceneLayer,
        is_transparent: bool,
    },
    SpriteBatch {
        first_quad: u32,
        quad_count: u32,
        effective_tex_key: Option<u32>,
        blend_mode: BlendMode,
        depth_test: bool,
        layer: SceneLayer,
    },
    Trail {
        vertex_start: u32,
        vertex_end: u32,
        effective_tex_key: Option<u32>,
        screen_blend: bool,
    },
}

impl PreparedSceneDraw {
    #[inline]
    fn depth_test(&self) -> bool {
        match self {
            Self::Skinned { depth_test, .. } | Self::SpriteBatch { depth_test, .. } => *depth_test,
            Self::Trail { .. } => true,
        }
    }

    #[inline]
    fn layer(&self) -> SceneLayer {
        match self {
            Self::Skinned { layer, .. } | Self::SpriteBatch { layer, .. } => *layer,
            Self::Trail { .. } => SceneLayer::WorldEntity,
        }
    }

    #[inline]
    fn is_transparent(&self) -> bool {
        match self {
            Self::Skinned { is_transparent, .. } => *is_transparent,
            Self::SpriteBatch { blend_mode, .. } => is_transparent_blend(*blend_mode),
            Self::Trail { .. } => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoundPipelineKey {
    Skinned {
        blend_mode: BlendMode,
        depth_test: bool,
    },
    Sprite {
        blend_mode: BlendMode,
        depth_test: bool,
    },
    Trail {
        screen_blend: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoundGroup0Key {
    SceneLit,
    SceneUnlit,
    SpriteTex(Option<u32>),
}

#[derive(PartialEq, Eq)]
enum BoundVertexBuffer {
    Sprite,
    Morph,
    Trail,
    Static(wgpu::Buffer),
}

#[derive(PartialEq, Eq)]
enum BoundIndexBuffer {
    Sprite,
    Static(wgpu::Buffer),
}

struct SubsetDraw {
    index_start: u32,
    index_count: u32,
    effective_tex_key: Option<u32>,
    blend_mode: BlendMode,
    model_offset: u32,
    wrap_mode: TextureWrapMode,
}

struct SubsetDrawInputs<'a> {
    mesh: &'a MeshFile,
    material: Option<&'a MaterialFile>,
    subset_texture_hashes: &'a [Option<u32>],
    fallback_hash: Option<u32>,
    fallback_blend: BlendMode,
    model_offset: u32,
    wrap_mode: TextureWrapMode,
}

/// GPU vertex format for 2D batched sprite rendering (36 bytes, 4-byte aligned).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSpriteVertex {
    /// Screen pixel position `[X, Y]`.
    pub pos: [f32; 2],
    /// Texture coordinate `[U, V]`.
    pub uv: [f32; 2],
    /// Vertex color tint multiplier `[R, G, B, A]`.
    pub color: [f32; 4],
    /// Projected NDC depth Z (`[0.0, 1.0]`).
    pub depth_z: f32,
}

impl GpuSpriteVertex {
    /// Creates a new sprite vertex with default `depth_z = 0.0`.
    #[inline]
    pub const fn new(pos: [f32; 2], uv: [f32; 2], color: [f32; 4]) -> Self {
        Self {
            pos,
            uv,
            color,
            depth_z: 0.0,
        }
    }

    /// Converts a calculated `SpriteQuad` into 4 quad corner vertices with `depth_z = 0.0`:
    /// `[Top-Left, Top-Right, Bottom-Right, Bottom-Left]`.
    pub fn from_sprite_quad(quad: &SpriteQuad) -> [Self; 4] {
        Self::from_sprite_quad_with_depth(quad, 0.0)
    }

    /// Converts a calculated `SpriteQuad` into 4 quad corner vertices with explicit `depth_z`:
    /// `[Top-Left, Top-Right, Bottom-Right, Bottom-Left]`.
    pub fn from_sprite_quad_with_depth(quad: &SpriteQuad, depth_z: f32) -> [Self; 4] {
        [
            Self {
                pos: [quad.x0, quad.y0],
                uv: [quad.u0, quad.v0],
                color: quad.color,
                depth_z,
            },
            Self {
                pos: [quad.x1, quad.y0],
                uv: [quad.u1, quad.v0],
                color: quad.color,
                depth_z,
            },
            Self {
                pos: [quad.x1, quad.y1],
                uv: [quad.u1, quad.v1],
                color: quad.color,
                depth_z,
            },
            Self {
                pos: [quad.x0, quad.y1],
                uv: [quad.u0, quad.v1],
                color: quad.color,
                depth_z,
            },
        ]
    }

    /// Vertex buffer layout descriptor for `wgpu::RenderPipeline`.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // location 0: position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location 1: uv
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location 2: color
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location 3: depth_z
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// GPU vertex format for 3D hardware-skinned mesh rendering (64 bytes, 64-byte aligned).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSkinnedVertex {
    /// Model-space vertex position `[X, Y, Z]`.
    pub pos: [f32; 3],
    /// Model-space surface normal `[NX, NY, NZ]`.
    pub normal: [f32; 3],
    /// Texture coordinate `[U, V]`.
    pub uv: [f32; 2],
    /// Up to 4 bone palette indices.
    pub bone_indices: [u32; 4],
    /// Normalized blend weights corresponding to `bone_indices` (sum = 1.0).
    pub bone_weights: [f32; 4],
}

impl GpuSkinnedVertex {
    /// Creates a new skinned vertex with explicit components.
    #[inline]
    pub const fn new(
        pos: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        bone_indices: [u32; 4],
        bone_weights: [f32; 4],
    ) -> Self {
        Self {
            pos,
            normal,
            uv,
            bone_indices,
            bone_weights,
        }
    }

    /// Converts a parsed `MeshVertex` from `.mesh` asset to GPU format.
    pub fn from_mesh_vertex(v: &MeshVertex) -> Self {
        Self {
            pos: v.position,
            normal: v.normal,
            uv: v.uv,
            bone_indices: [
                v.bone_indices[0] as u32,
                v.bone_indices[1] as u32,
                v.bone_indices[2] as u32,
                v.bone_indices[3] as u32,
            ],
            bone_weights: v.bone_weights,
        }
    }

    /// Vertex buffer layout descriptor for `wgpu::RenderPipeline`.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // location 0: pos (vec3<f32>)
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // location 1: normal (vec3<f32>)
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // location 2: uv (vec2<f32>)
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location 3: bone_indices (vec4<u32>)
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint32x4,
                },
                // location 4: bone_weights (vec4<f32>)
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Maximum number of dynamic point lights supported in `skinned_mesh.wgsl` (`@group(0) @binding(1)`).
pub const MAX_POINT_LIGHTS: usize = 8;

/// Single dynamic point light entry passed inside [`PointLightsUniform`].
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuPointLight {
    /// World-space position `[x, y, z]` and attenuation radius `[w]`.
    pub pos_radius: [f32; 4],
    /// Linear RGB color `[r, g, b]` and intensity multiplier `[w]`.
    pub color_intensity: [f32; 4],
}

impl Default for GpuPointLight {
    fn default() -> Self {
        Self {
            pos_radius: [0.0; 4],
            color_intensity: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

/// Dynamic point-light array uniform bound at `@group(0) @binding(1)` in `skinned_mesh.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PointLightsUniform {
    /// Active light count in `count[0]` (`0..=8`), padded to 16 bytes for WGSL std140.
    pub count: [u32; 4],
    /// Fixed array of up to 8 dynamic point lights.
    pub lights: [GpuPointLight; MAX_POINT_LIGHTS],
}

impl Default for PointLightsUniform {
    fn default() -> Self {
        Self {
            count: [0; 4],
            lights: [GpuPointLight::default(); MAX_POINT_LIGHTS],
        }
    }
}

impl PointLightsUniform {
    /// Builds a uniform payload from up to [`MAX_POINT_LIGHTS`] active point lights.
    #[must_use]
    pub fn from_lights(lights: &[GpuPointLight]) -> Self {
        let mut out = Self::default();
        let active = lights.len().min(MAX_POINT_LIGHTS);
        out.count[0] = active as u32;
        out.lights[..active].copy_from_slice(&lights[..active]);
        out
    }
}

/// Global scene uniforms passed to `skinned_mesh.wgsl` at `@group(0) @binding(0)`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkinnedSceneUniforms {
    /// 4x4 View-Projection matrix (WGSL column-major format).
    pub view_proj: [[f32; 4]; 4],
    /// Directional sunlight vector `[X, Y, Z, 0.0]` (normalized).
    pub light_dir: [f32; 4],
    /// Ambient lighting color `[R, G, B, A]` in `[0.0, 1.0]`.
    pub ambient_color: [f32; 4],
    /// Diffuse lighting color `[R, G, B, A]` in `[0.0, 1.0]`.
    pub diffuse_color: [f32; 4],
}

impl Default for SkinnedSceneUniforms {
    fn default() -> Self {
        Self {
            view_proj: MAT4_IDENTITY,
            light_dir: [0.577_350_26, -0.577_350_26, 0.577_350_26, 0.0],
            ambient_color: [0.68, 0.68, 0.68, 1.0],
            diffuse_color: [0.32, 0.32, 0.32, 1.0],
        }
    }
}

/// Per-model transformation, tint, and bone slice uniforms passed at `@group(1) @binding(0)`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelUniforms {
    /// 4x4 Model-to-World transformation matrix.
    pub world_transform: [[f32; 4]; 4],
    /// Vertex color tint multiplier `[R, G, B, A]`.
    pub tint_color: [f32; 4],
    /// Starting matrix index in the bone storage buffer for this draw.
    pub bone_offset: u32,
    /// Number of bone matrices uploaded for this draw (`0` for static unskinned meshes).
    pub bone_count: u32,
    /// Explicit padding for 16-byte WGSL struct alignment (96 bytes total).
    pub _pad: [u32; 2],
}

impl Default for ModelUniforms {
    fn default() -> Self {
        Self {
            world_transform: MAT4_IDENTITY,
            tint_color: [1.0, 1.0, 1.0, 1.0],
            bone_offset: 0,
            bone_count: 0,
            _pad: [0; 2],
        }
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
    /// Initializes all 2D sprite and 3D skinned mesh render pipelines on the given GPU device.
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        // 1. Shaders
        let sprite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_sprite_shader"),
            source: wgpu::ShaderSource::Wgsl(SPRITE_SHADER_WGSL.into()),
        });

        let skinned_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_skinned_mesh_shader"),
            source: wgpu::ShaderSource::Wgsl(SKINNED_MESH_SHADER_WGSL.into()),
        });

        let blade_trail_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_blade_trail_shader"),
            source: wgpu::ShaderSource::Wgsl(BLADE_TRAIL_SHADER_WGSL.into()),
        });

        // 2. Sprite Bind Group Layout (group 0)
        let sprite_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("jx2_sprite_bind_group_layout"),
                entries: &[
                    // binding 0: CameraUniform
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // binding 1: Texture
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 2: Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // 3. Skinned Mesh Bind Group Layout 0 (Scene Uniforms + Point Lights)
        let scene_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("jx2_skinned_scene_bind_group_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        // 4. Skinned Mesh Bind Group Layout 1 (Model Uniforms, Bone Palette, Texture, Sampler)
        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("jx2_skinned_model_bind_group_layout"),
                entries: &[
                    // binding 0: ModelUniforms (dynamic offset)
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<ModelUniforms>() as u64
                            ),
                        },
                        count: None,
                    },
                    // binding 1: Bone matrices storage buffer
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<[[f32; 4]; 4]>() as u64
                            ),
                        },
                        count: None,
                    },
                    // binding 2: Texture
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 3: Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // 4b. Blade Trail Bind Group Layout 1 (Texture, Sampler)
        let trail_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("jx2_trail_bind_group_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // 5. Pipeline Layouts
        let sprite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_sprite_pipeline_layout"),
                bind_group_layouts: &[Some(&sprite_bind_group_layout)],
                immediate_size: 0,
            });

        let skinned_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_skinned_pipeline_layout"),
                bind_group_layouts: &[
                    Some(&scene_bind_group_layout),
                    Some(&model_bind_group_layout),
                ],
                immediate_size: 0,
            });

        let trail_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_trail_pipeline_layout"),
                bind_group_layouts: &[
                    Some(&scene_bind_group_layout),
                    Some(&trail_bind_group_layout),
                ],
                immediate_size: 0,
            });

        // Helper to construct sprite pipelines
        let build_sprite_pipeline = |label: &'static str,
                                     entry_point: &'static str,
                                     blend: Option<wgpu::BlendState>,
                                     depth_write: bool,
                                     depth_compare: wgpu::CompareFunction|
         -> wgpu::RenderPipeline {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&sprite_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &sprite_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(GpuSpriteVertex::desc())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &sprite_shader,
                    entry_point: Some(entry_point),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                    format: fmt,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(depth_compare),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        // Helper to construct skinned mesh pipelines
        let build_skinned_pipeline = |label: &'static str,
                                      entry_point: &'static str,
                                      blend: Option<wgpu::BlendState>,
                                      depth_write: bool,
                                      depth_compare: wgpu::CompareFunction|
         -> wgpu::RenderPipeline {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&skinned_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &skinned_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(GpuSkinnedVertex::desc())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &skinned_shader,
                    entry_point: Some(entry_point),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                    format: fmt,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(depth_compare),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        let additive_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };

        let le = wgpu::CompareFunction::LessEqual;
        let always = wgpu::CompareFunction::Always;

        // 2D billboard sprites never write depth so closer 3D meshes occlude behind-entity sprites.
        let sprite_opaque = build_sprite_pipeline("jx2_sprite_opaque", "fs_main", None, false, le);
        let sprite_alpha_test =
            build_sprite_pipeline("jx2_sprite_alpha_test", "fs_alpha_test", None, false, le);
        let sprite_alpha_blend = build_sprite_pipeline(
            "jx2_sprite_alpha_blend",
            "fs_main",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            le,
        );
        let sprite_additive = build_sprite_pipeline(
            "jx2_sprite_additive",
            "fs_main",
            Some(additive_blend),
            false,
            le,
        );

        let sprite_no_depth = [
            build_sprite_pipeline("jx2_sprite_no_depth_opaque", "fs_main", None, false, always),
            build_sprite_pipeline(
                "jx2_sprite_no_depth_alpha_test",
                "fs_alpha_test",
                None,
                false,
                always,
            ),
            build_sprite_pipeline(
                "jx2_sprite_no_depth_alpha_blend",
                "fs_main",
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
                always,
            ),
            build_sprite_pipeline(
                "jx2_sprite_no_depth_additive",
                "fs_main",
                Some(additive_blend),
                false,
                always,
            ),
        ];

        let skinned_opaque =
            build_skinned_pipeline("jx2_skinned_opaque", "fs_main", None, true, le);
        let skinned_alpha_test =
            build_skinned_pipeline("jx2_skinned_alpha_test", "fs_alpha_test", None, true, le);
        let skinned_alpha_blend = build_skinned_pipeline(
            "jx2_skinned_alpha_blend",
            "fs_main",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            le,
        );
        let skinned_additive = build_skinned_pipeline(
            "jx2_skinned_additive",
            "fs_main",
            Some(additive_blend),
            false,
            le,
        );

        let build_trail_pipeline =
            |label: &'static str, blend: wgpu::BlendState| -> wgpu::RenderPipeline {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&trail_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &blade_trail_shader,
                        entry_point: Some("vs_main"),
                        buffers: &[Some(BladeRibbonVertex::desc())],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &blade_trail_shader,
                        entry_point: Some("fs_main"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: surface_format,
                            blend: Some(blend),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        unclipped_depth: false,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        conservative: false,
                    },
                    depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                        format: fmt,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };

        let screen_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let trail_alpha_blend =
            build_trail_pipeline("jx2_trail_alpha_blend", wgpu::BlendState::ALPHA_BLENDING);
        let trail_screen_blend = build_trail_pipeline("jx2_trail_screen_blend", screen_blend);

        let skinned_no_depth = [
            build_skinned_pipeline(
                "jx2_skinned_no_depth_opaque",
                "fs_main",
                None,
                false,
                always,
            ),
            build_skinned_pipeline(
                "jx2_skinned_no_depth_alpha_test",
                "fs_alpha_test",
                None,
                false,
                always,
            ),
            build_skinned_pipeline(
                "jx2_skinned_no_depth_alpha_blend",
                "fs_main",
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
                always,
            ),
            build_skinned_pipeline(
                "jx2_skinned_no_depth_additive",
                "fs_main",
                Some(additive_blend),
                false,
                always,
            ),
        ];

        let uniform_align = (device.limits().min_uniform_buffer_offset_alignment as usize).max(256);
        let model_slab =
            DynamicUniformSlab::new_model(device, uniform_align, INITIAL_MODEL_SLAB_SLOTS);
        let bone_storage = BoneStorageBuffer::new(device, INITIAL_BONE_STORAGE_MATRICES);
        let cached_slab_generations = (model_slab.generation, bone_storage.generation);

        let default_scene = SkinnedSceneUniforms::default();
        let default_lights = PointLightsUniform::default();
        let scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("jx2_skinned_scene_uniform_buf"),
            contents: bytemuck::bytes_of(&default_scene),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let point_lights_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("jx2_skinned_point_lights_uniform_buf"),
            contents: bytemuck::bytes_of(&default_lights),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_skinned_scene_bg"),
            layout: &scene_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: point_lights_buffer.as_entire_binding(),
                },
            ],
        });

        let unlit_scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("jx2_skinned_unlit_scene_uniform_buf"),
            contents: bytemuck::bytes_of(&default_scene),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let unlit_point_lights_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("jx2_skinned_unlit_point_lights_uniform_buf"),
                contents: bytemuck::bytes_of(&default_lights),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let unlit_scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_skinned_unlit_scene_bg"),
            layout: &scene_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: unlit_scene_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: unlit_point_lights_buffer.as_entire_binding(),
                },
            ],
        });

        let default_camera = CameraUniform {
            viewport_size: [1.0, 1.0],
            _padding: [0.0, 0.0],
            ambient_rgba: [1.0, 1.0, 1.0, 1.0],
        };
        let sprite_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("jx2_sprite_camera_uniform_buf"),
            contents: bytemuck::bytes_of(&default_camera),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let sprite_quad_indices = build_sprite_quad_indices(INITIAL_SPRITE_INDEX_QUADS);
        let sprite_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("jx2_sprite_quad_ib"),
            contents: bytemuck::cast_slice(&sprite_quad_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let sprite_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_sprite_quad_vb"),
            size: (INITIAL_SPRITE_VERTEX_QUADS * 4 * std::mem::size_of::<GpuSpriteVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let morph_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_morph_slab_vb"),
            size: (INITIAL_MORPH_VERTICES * std::mem::size_of::<GpuSkinnedVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let trail_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_trail_persistent_vb"),
            size: std::mem::size_of::<BladeRibbonVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            sprite_bind_group_layout,
            scene_bind_group_layout,
            model_bind_group_layout,
            trail_bind_group_layout,
            sprite_opaque,
            sprite_alpha_test,
            sprite_alpha_blend,
            sprite_additive,
            skinned_opaque,
            skinned_alpha_test,
            skinned_alpha_blend,
            skinned_additive,
            trail_alpha_blend,
            trail_screen_blend,
            sprite_no_depth,
            skinned_no_depth,
            mesh_cache: MeshGpuCache::new(DEFAULT_MESH_GPU_CACHE_CAPACITY),
            model_slab,
            bone_storage,
            model_bind_groups: HashMap::new(),
            cached_slab_generations,
            model_bind_group_creates: 0,
            scene_buffer,
            point_lights_buffer,
            scene_bind_group,
            unlit_scene_buffer,
            unlit_scene_bind_group,
            sprite_camera_buffer,
            sprite_index_buffer,
            sprite_index_quad_capacity: INITIAL_SPRITE_INDEX_QUADS,
            sprite_vertex_buffer,
            sprite_vertex_quad_capacity: INITIAL_SPRITE_VERTEX_QUADS,
            sprite_vertices_staging: Vec::with_capacity(INITIAL_SPRITE_VERTEX_QUADS * 4),
            sprite_bind_groups: HashMap::new(),
            last_sprite_batch_count: 0,
            last_sprite_quad_count: 0,
            morph_vertex_buffer,
            morph_vertex_capacity: INITIAL_MORPH_VERTICES,
            morph_slab_generation: 1,
            morph_vertices_staging: Vec::with_capacity(INITIAL_MORPH_VERTICES),
            last_morph_vertices_uploaded: 0,
            trail_vertex_buffer,
            trail_vertex_capacity: 0,
            trail_vertex_allocs: 0,
            trail_vertices_staging: Vec::new(),
            trail_bind_groups: HashMap::new(),
            sorted_indices_scratch: Vec::new(),
            prepared_draws_scratch: Vec::new(),
            prepared_subsets_scratch: Vec::new(),
            phase_draws_scratch: std::array::from_fn(|_| Vec::new()),
            resolved_subset_bind_groups_scratch: Vec::new(),
            last_frame_phase_classifications: 0,
            last_frame_pipeline_binds: 0,
            last_frame_group0_binds: 0,
            last_frame_group1_binds: 0,
            last_frame_vb_binds: 0,
            last_frame_ib_binds: 0,
        }
    }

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

    /// Executes a GPU render pass drawing 3D hardware-skinned models (Paperdoll parts & NPCs)
    /// and an optional 3D weapon `BladeTrail` ribbon over an already-rendered terrain target view.
    #[allow(clippy::too_many_arguments)]
    pub fn render_models_and_trail(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        trail_vertices: &[BladeRibbonVertex],
    ) {
        self.render_models_inner(
            device,
            queue,
            target_view,
            depth_view,
            scene_uniforms,
            tex_cache,
            models,
            trail_vertices,
            None,
            None,
            None,
        );
    }

    /// Executes a GPU render pass drawing 3D hardware-skinned models scoped to an optional
    /// viewport (`[x, y, w, h]`), scissor rect (`[x, y, w, h]`), and color clear value.
    #[allow(clippy::too_many_arguments)]
    pub fn render_models_in_viewport(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        viewport: Option<[f32; 4]>,
        scissor: Option<[u32; 4]>,
        clear_color: Option<wgpu::Color>,
    ) {
        self.render_models_inner(
            device,
            queue,
            target_view,
            depth_view,
            scene_uniforms,
            tex_cache,
            models,
            &[],
            viewport,
            scissor,
            clear_color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_models_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        trail_vertices: &[BladeRibbonVertex],
        viewport: Option<[f32; 4]>,
        scissor: Option<[u32; 4]>,
        clear_color: Option<wgpu::Color>,
    ) {
        if models.is_empty() && trail_vertices.is_empty() && clear_color.is_none() {
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            return;
        }

        self.mesh_cache.begin_frame();
        self.model_slab.begin_frame();
        self.bone_storage.begin_frame();
        self.morph_vertices_staging.clear();
        self.trail_vertices_staging.clear();
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();

        for &(model, tex_hash, tint_color) in models {
            if model.mesh.vertices.is_empty() || model.mesh.indices.is_empty() {
                continue;
            }

            let pose = model.evaluate_pose();
            let (bone_offset, bone_count) = self.bone_storage.push_pose(&pose);
            let model_uniform = ModelUniforms {
                world_transform: model.world_transform,
                tint_color,
                bone_offset,
                bone_count,
                _pad: [0; 2],
            };
            let model_offset = self
                .model_slab
                .push_bytes(bytemuck::bytes_of(&model_uniform));

            let (subset_start, subset_end) = Self::push_subset_draws(
                &mut self.prepared_subsets_scratch,
                tex_cache,
                SubsetDrawInputs {
                    mesh: &model.mesh,
                    material: model.material.as_deref(),
                    subset_texture_hashes: &model.subset_texture_hashes,
                    fallback_hash: tex_hash.or(model.texture_hash),
                    fallback_blend: BlendMode::Opaque,
                    model_offset,
                    wrap_mode: TextureWrapMode::Repeat,
                },
            );
            if subset_start == subset_end {
                continue;
            }

            let (static_vb, index_buffer) = self.mesh_cache.get_or_upload(device, &model.mesh);
            let (vertex_buffer, base_vertex) =
                if let Some(morph_overrides) = model.evaluate_morph_overrides() {
                    let base = self.append_morph_vertices(&model.mesh, &morph_overrides);
                    (None, base)
                } else {
                    (Some(static_vb), 0)
                };

            self.prepared_draws_scratch
                .push(PreparedSceneDraw::Skinned {
                    vertex_buffer,
                    index_buffer,
                    base_vertex,
                    subset_start,
                    subset_end,
                    depth_test: true,
                    unlit: false,
                    layer: SceneLayer::WorldEntity,
                    is_transparent: false,
                });
        }

        // Optional 3D BladeTrail ribbon draw
        let single_trail = (!trail_vertices.is_empty()).then_some(BladeTrailDraw {
            vertices: trail_vertices,
            texture_key: None,
            screen_blend: false,
        });
        let has_trail = self.stage_trail_draws(tex_cache, single_trail.as_slice()) > 0;

        if self.prepared_draws_scratch.is_empty() && clear_color.is_none() {
            self.last_morph_vertices_uploaded = 0;
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            return;
        }

        if !self.prepared_draws_scratch.is_empty() {
            queue.write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(scene_uniforms));
            self.model_slab.flush(device, queue);
            self.bone_storage.flush(device, queue);
            self.flush_morph_vertex_slab(device, queue);
            if has_trail {
                self.flush_trail_vertex_buffer(device, queue);
            }
            self.sync_model_bind_group_cache_generations();
            for i in 0..self.prepared_subsets_scratch.len() {
                let effective_tex_key = self.prepared_subsets_scratch[i].effective_tex_key;
                let wrap_mode = self.prepared_subsets_scratch[i].wrap_mode;
                self.ensure_model_bind_group(device, tex_cache, effective_tex_key, wrap_mode);
            }
            for i in 0..self.prepared_draws_scratch.len() {
                if let PreparedSceneDraw::Trail {
                    effective_tex_key, ..
                } = self.prepared_draws_scratch[i]
                {
                    self.ensure_trail_bind_group(device, tex_cache, effective_tex_key);
                }
            }
        } else {
            self.last_morph_vertices_uploaded = 0;
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_entity_render_encoder"),
        });

        {
            let depth_stencil_attachment =
                depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                    view: dv,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                });

            let color_load = match clear_color {
                Some(color) => wgpu::LoadOp::Clear(color),
                None => wgpu::LoadOp::Load,
            };

            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("jx2_entity_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: color_load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            let degenerate_rect = viewport.is_some_and(|[_, _, w, h]| w <= 0.0 || h <= 0.0)
                || scissor.is_some_and(|[_, _, w, h]| w == 0 || h == 0);
            if !degenerate_rect {
                if let Some([x, y, w, h]) = viewport {
                    rpass.set_viewport(x, y, w, h, 0.0, 1.0);
                }
                if let Some([x, y, w, h]) = scissor {
                    rpass.set_scissor_rect(x, y, w, h);
                }

                let mut last_pipeline: Option<BoundPipelineKey> = None;
                let mut scene_bg_bound = false;
                for draw in &self.prepared_draws_scratch {
                    match draw {
                        PreparedSceneDraw::Skinned {
                            vertex_buffer,
                            index_buffer,
                            base_vertex,
                            subset_start,
                            subset_end,
                            ..
                        } => {
                            let vb = vertex_buffer.as_ref().unwrap_or(&self.morph_vertex_buffer);
                            rpass.set_vertex_buffer(0, vb.slice(..));
                            rpass.set_index_buffer(
                                index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            for subset in &self.prepared_subsets_scratch[*subset_start..*subset_end]
                            {
                                let pipe_key = BoundPipelineKey::Skinned {
                                    blend_mode: subset.blend_mode,
                                    depth_test: true,
                                };
                                if last_pipeline != Some(pipe_key) {
                                    rpass
                                        .set_pipeline(self.get_skinned_pipeline(subset.blend_mode));
                                    last_pipeline = Some(pipe_key);
                                }
                                if !scene_bg_bound {
                                    rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                                    scene_bg_bound = true;
                                }
                                let bg = &self.model_bind_groups[&(
                                    tex_cache.cache_id,
                                    subset.effective_tex_key,
                                    subset.wrap_mode,
                                )];
                                rpass.set_bind_group(1, bg, &[subset.model_offset]);
                                rpass.draw_indexed(
                                    subset.index_start..subset.index_start + subset.index_count,
                                    *base_vertex,
                                    0..1,
                                );
                            }
                        }
                        PreparedSceneDraw::Trail {
                            vertex_start,
                            vertex_end,
                            effective_tex_key,
                            screen_blend,
                        } => {
                            let pipe_key = BoundPipelineKey::Trail {
                                screen_blend: *screen_blend,
                            };
                            if last_pipeline != Some(pipe_key) {
                                let pipe = if *screen_blend {
                                    &self.trail_screen_blend
                                } else {
                                    &self.trail_alpha_blend
                                };
                                rpass.set_pipeline(pipe);
                                last_pipeline = Some(pipe_key);
                            }
                            if !scene_bg_bound {
                                rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                                scene_bg_bound = true;
                            }
                            let bg =
                                &self.trail_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                            rpass.set_bind_group(1, bg, &[]);
                            rpass.set_vertex_buffer(0, self.trail_vertex_buffer.slice(..));
                            rpass.draw(*vertex_start..*vertex_end, 0..1);
                        }
                        PreparedSceneDraw::SpriteBatch { .. } => {}
                    }
                }
            }
        }

        queue.submit(std::iter::once(encoder.finish()));
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
    }

    fn record_scene_clear_only_pass(
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
    ) {
        if !matches!(color_load_op, wgpu::LoadOp::Clear(_)) {
            return;
        }
        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });
        let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_scene_queue_clear_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color_load_op,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// Stages per-frame GPU buffer writes and records the sorted `SceneQueue` + optional
    /// 3D weapon `BladeTrail` render pass onto a caller-supplied `CommandEncoder` without submitting.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queue(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scene: &SceneQueue,
        trail_vertices: &[BladeRibbonVertex],
    ) {
        self.record_scene_queues(
            device,
            queue,
            encoder,
            target_view,
            depth_view,
            color_load_op,
            viewport_size,
            scene_uniforms,
            tex_cache,
            &[scene],
            trail_vertices,
        );
    }

    /// Stages per-frame GPU buffer writes and records one or more `SceneQueue`s merged in
    /// deterministic draw order (plus optional 3D weapon `BladeTrail`) onto `encoder` without
    /// cloning queue items or `SkeletalPose`s.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queues(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trail_vertices: &[BladeRibbonVertex],
    ) {
        let single_trail = (!trail_vertices.is_empty()).then_some(BladeTrailDraw {
            vertices: trail_vertices,
            texture_key: None,
            screen_blend: false,
        });
        self.record_scene_queues_with_trails(
            device,
            queue,
            encoder,
            target_view,
            depth_view,
            color_load_op,
            viewport_size,
            scene_uniforms,
            tex_cache,
            scenes,
            single_trail.as_slice(),
        );
    }

    /// Stages per-frame GPU buffer writes and records one or more `SceneQueue`s together with
    /// textured, unlit double-sided `BladeTrailDraw` ribbons using persistent growable buffers.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queues_with_trails(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trails: &[BladeTrailDraw<'_>],
    ) {
        if scenes.iter().all(|s| s.is_empty()) && trails.iter().all(|t| t.vertices.is_empty()) {
            self.last_sprite_batch_count = 0;
            self.last_sprite_quad_count = 0;
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            self.resolved_subset_bind_groups_scratch.clear();
            for bucket in &mut self.phase_draws_scratch {
                bucket.clear();
            }
            Self::record_scene_clear_only_pass(encoder, target_view, depth_view, color_load_op);
            return;
        }

        let mut non_empty_count = 0usize;
        let mut single_non_empty_sorted = true;
        self.sorted_indices_scratch.clear();
        for (q_idx, scene) in scenes.iter().enumerate() {
            if !scene.is_empty() {
                non_empty_count += 1;
                if !scene.is_sorted() {
                    single_non_empty_sorted = false;
                }
                for item_idx in 0..scene.items().len() {
                    self.sorted_indices_scratch.push((q_idx, item_idx));
                }
            }
        }
        if !(non_empty_count <= 1 && single_non_empty_sorted) {
            // Break equal-entity ties by queue index before per-queue insert_order to match compose_scene_queue.
            self.sorted_indices_scratch.sort_by(|&(qa, ia), &(qb, ib)| {
                let a = &scenes[qa].items()[ia];
                let b = &scenes[qb].items()[ib];
                a.layer
                    .cmp(&b.layer)
                    .then_with(|| a.sort_key.total_cmp(&b.sort_key))
                    .then_with(|| a.entity_id.cmp(&b.entity_id))
                    .then_with(|| qa.cmp(&qb))
                    .then_with(|| a.insert_order.cmp(&b.insert_order))
            });
        }

        self.mesh_cache.begin_frame();
        self.model_slab.begin_frame();
        self.bone_storage.begin_frame();
        self.sprite_vertices_staging.clear();
        self.morph_vertices_staging.clear();
        self.trail_vertices_staging.clear();
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();

        let mut has_lit_mesh = false;
        let mut has_unlit_mesh = false;
        let mut max_sprite_batch_quads: usize = 0;
        let mut sprite_batch_count: usize = 0;
        let mut sprite_quad_count: usize = 0;

        for idx in 0..self.sorted_indices_scratch.len() {
            let (q_idx, item_idx) = self.sorted_indices_scratch[idx];
            let sort_item = &scenes[q_idx].items()[item_idx];
            match &sort_item.item {
                SceneItem::Mesh(m) => {
                    if m.mesh.vertices.is_empty() || m.mesh.indices.is_empty() {
                        continue;
                    }

                    let (bone_offset, bone_count) = self.bone_storage.push_pose(&m.pose);
                    let model_uniform = ModelUniforms {
                        world_transform: m.world_transform,
                        tint_color: m.tint,
                        bone_offset,
                        bone_count,
                        _pad: [0; 2],
                    };
                    let model_offset = self
                        .model_slab
                        .push_bytes(bytemuck::bytes_of(&model_uniform));

                    let (subset_start, subset_end) = Self::push_subset_draws(
                        &mut self.prepared_subsets_scratch,
                        tex_cache,
                        SubsetDrawInputs {
                            mesh: &m.mesh,
                            material: m.material.as_deref(),
                            subset_texture_hashes: &m.subset_texture_hashes,
                            fallback_hash: m.texture_hash,
                            fallback_blend: m.blend_mode,
                            model_offset,
                            wrap_mode: m.wrap_mode,
                        },
                    );
                    if subset_start == subset_end {
                        continue;
                    }

                    let (static_vb, index_buffer) = self.mesh_cache.get_or_upload(device, &m.mesh);
                    let (vertex_buffer, base_vertex) = if m.morph_overrides.is_empty() {
                        (Some(static_vb), 0)
                    } else {
                        let base = self.append_morph_vertices(&m.mesh, &m.morph_overrides);
                        (None, base)
                    };

                    if m.unlit {
                        has_unlit_mesh = true;
                    } else {
                        has_lit_mesh = true;
                    }

                    let split = subset_start
                        + self.prepared_subsets_scratch[subset_start..subset_end]
                            .partition_point(|s| !is_transparent_blend(s.blend_mode));
                    if subset_start < split {
                        self.prepared_draws_scratch
                            .push(PreparedSceneDraw::Skinned {
                                vertex_buffer: vertex_buffer.clone(),
                                index_buffer: index_buffer.clone(),
                                base_vertex,
                                subset_start,
                                subset_end: split,
                                depth_test: m.depth_test,
                                unlit: m.unlit,
                                layer: sort_item.layer,
                                is_transparent: false,
                            });
                    }
                    if split < subset_end {
                        self.prepared_draws_scratch
                            .push(PreparedSceneDraw::Skinned {
                                vertex_buffer,
                                index_buffer,
                                base_vertex,
                                subset_start: split,
                                subset_end,
                                depth_test: m.depth_test,
                                unlit: m.unlit,
                                layer: sort_item.layer,
                                is_transparent: true,
                            });
                    }
                }
                SceneItem::Sprite(s) => {
                    let quad_verts =
                        GpuSpriteVertex::from_sprite_quad_with_depth(&s.quad, s.depth_z);
                    let first_quad = (self.sprite_vertices_staging.len() / 4) as u32;
                    self.sprite_vertices_staging.extend_from_slice(&quad_verts);
                    sprite_quad_count += 1;

                    let effective_tex_key = u32::try_from(s.texture_id)
                        .ok()
                        .filter(|&h| h != 0 && tex_cache.get_view(h).is_some());

                    let blend_mode = s.blend_mode;

                    if let Some(PreparedSceneDraw::SpriteBatch {
                        quad_count,
                        effective_tex_key: prev_tex,
                        blend_mode: prev_blend,
                        depth_test: prev_depth,
                        layer: prev_layer,
                        ..
                    }) = self.prepared_draws_scratch.last_mut()
                    {
                        if *prev_tex == effective_tex_key
                            && *prev_blend == blend_mode
                            && *prev_depth == s.depth_test
                            && *prev_layer == sort_item.layer
                        {
                            *quad_count += 1;
                            max_sprite_batch_quads =
                                max_sprite_batch_quads.max(*quad_count as usize);
                            continue;
                        }
                    }

                    sprite_batch_count += 1;
                    max_sprite_batch_quads = max_sprite_batch_quads.max(1);
                    self.prepared_draws_scratch
                        .push(PreparedSceneDraw::SpriteBatch {
                            first_quad,
                            quad_count: 1,
                            effective_tex_key,
                            blend_mode,
                            depth_test: s.depth_test,
                            layer: sort_item.layer,
                        });
                }
            }
        }

        let staged_trail_count = self.stage_trail_draws(tex_cache, trails);
        let has_trail = staged_trail_count > 0;

        self.last_sprite_batch_count = sprite_batch_count;
        self.last_sprite_quad_count = sprite_quad_count;

        if self.prepared_draws_scratch.is_empty() && staged_trail_count == 0 {
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            self.resolved_subset_bind_groups_scratch.clear();
            for bucket in &mut self.phase_draws_scratch {
                bucket.clear();
            }
            Self::record_scene_clear_only_pass(encoder, target_view, depth_view, color_load_op);
            return;
        }

        if has_lit_mesh || has_trail {
            queue.write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(scene_uniforms));
        }
        if has_trail {
            self.flush_trail_vertex_buffer(device, queue);
        }
        if has_unlit_mesh {
            let unlit_scene_uniforms = SkinnedSceneUniforms {
                view_proj: scene_uniforms.view_proj,
                light_dir: [0.0; 4],
                ambient_color: [1.0, 1.0, 1.0, 1.0],
                diffuse_color: [0.0, 0.0, 0.0, 1.0],
            };
            queue.write_buffer(
                &self.unlit_scene_buffer,
                0,
                bytemuck::bytes_of(&unlit_scene_uniforms),
            );
        }

        if has_lit_mesh || has_unlit_mesh {
            self.model_slab.flush(device, queue);
            self.bone_storage.flush(device, queue);
            self.flush_morph_vertex_slab(device, queue);
            self.sync_model_bind_group_cache_generations();
        } else {
            self.last_morph_vertices_uploaded = 0;
        }

        if sprite_quad_count > 0 {
            let sprite_camera = CameraUniform {
                viewport_size: [viewport_size.0.max(1) as f32, viewport_size.1.max(1) as f32],
                _padding: [0.0, 0.0],
                ambient_rgba: [1.0, 1.0, 1.0, 1.0],
            };
            queue.write_buffer(
                &self.sprite_camera_buffer,
                0,
                bytemuck::bytes_of(&sprite_camera),
            );

            if sprite_quad_count > self.sprite_vertex_quad_capacity {
                while self.sprite_vertex_quad_capacity < sprite_quad_count {
                    self.sprite_vertex_quad_capacity =
                        self.sprite_vertex_quad_capacity.saturating_mul(2).max(1);
                }
                self.sprite_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("jx2_sprite_quad_vb"),
                    size: (self.sprite_vertex_quad_capacity
                        * 4
                        * std::mem::size_of::<GpuSpriteVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            queue.write_buffer(
                &self.sprite_vertex_buffer,
                0,
                bytemuck::cast_slice(&self.sprite_vertices_staging),
            );

            if max_sprite_batch_quads > self.sprite_index_quad_capacity {
                while self.sprite_index_quad_capacity < max_sprite_batch_quads {
                    self.sprite_index_quad_capacity =
                        self.sprite_index_quad_capacity.saturating_mul(2).max(1);
                }
                let quad_indices = build_sprite_quad_indices(self.sprite_index_quad_capacity);
                self.sprite_index_buffer =
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("jx2_sprite_quad_ib"),
                        contents: bytemuck::cast_slice(&quad_indices),
                        usage: wgpu::BufferUsages::INDEX,
                    });
            }
        }

        self.resolved_subset_bind_groups_scratch.clear();
        self.resolved_subset_bind_groups_scratch
            .reserve(self.prepared_subsets_scratch.len());
        for i in 0..self.prepared_subsets_scratch.len() {
            let effective_tex_key = self.prepared_subsets_scratch[i].effective_tex_key;
            let wrap_mode = self.prepared_subsets_scratch[i].wrap_mode;
            self.ensure_model_bind_group(device, tex_cache, effective_tex_key, wrap_mode);
            let bg = self
                .model_bind_groups
                .get(&(tex_cache.cache_id, effective_tex_key, wrap_mode))
                .expect("ensure_model_bind_group must populate key")
                .clone();
            self.resolved_subset_bind_groups_scratch.push(bg);
        }

        // Partition draws once into [Ground, WorldEntity(opaque), WorldEntity(transparent), SkyOverlay, NoDepth].
        for bucket in &mut self.phase_draws_scratch {
            bucket.clear();
        }
        let mut phase_classifications = 0usize;
        for (draw_idx, draw) in self.prepared_draws_scratch.iter().enumerate() {
            let phase_idx = if !draw.depth_test() {
                4
            } else {
                match draw.layer() {
                    SceneLayer::Ground => 0,
                    SceneLayer::WorldEntity => {
                        if draw.is_transparent() {
                            2
                        } else {
                            1
                        }
                    }
                    SceneLayer::SkyOverlay => 3,
                }
            };
            self.phase_draws_scratch[phase_idx].push(draw_idx);
            phase_classifications += 1;
        }

        for i in 0..self.prepared_draws_scratch.len() {
            match self.prepared_draws_scratch[i] {
                PreparedSceneDraw::SpriteBatch {
                    effective_tex_key, ..
                } => {
                    self.ensure_sprite_bind_group(device, tex_cache, effective_tex_key);
                }
                PreparedSceneDraw::Trail {
                    effective_tex_key, ..
                } => {
                    self.ensure_trail_bind_group(device, tex_cache, effective_tex_key);
                }
                PreparedSceneDraw::Skinned { .. } => {}
            }
        }

        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });

        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_scene_queue_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color_load_op,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        let mut last_pipeline: Option<BoundPipelineKey> = None;
        let mut last_group0: Option<BoundGroup0Key> = None;
        let mut last_group1: Option<(u64, Option<u32>, TextureWrapMode, u32)> = None;
        let mut last_vb: Option<BoundVertexBuffer> = None;
        let mut last_ib: Option<BoundIndexBuffer> = None;
        let mut pipeline_binds = 0usize;
        let mut group0_binds = 0usize;
        let mut group1_binds = 0usize;
        let mut vb_binds = 0usize;
        let mut ib_binds = 0usize;

        for phase_bucket in &self.phase_draws_scratch {
            for &draw_idx in phase_bucket {
                match &self.prepared_draws_scratch[draw_idx] {
                    PreparedSceneDraw::Skinned {
                        vertex_buffer,
                        index_buffer,
                        base_vertex,
                        subset_start,
                        subset_end,
                        depth_test,
                        unlit,
                        ..
                    } => {
                        match vertex_buffer {
                            Some(static_vb) => {
                                if !matches!(
                                    &last_vb,
                                    Some(BoundVertexBuffer::Static(bound)) if bound == static_vb
                                ) {
                                    rpass.set_vertex_buffer(0, static_vb.slice(..));
                                    last_vb = Some(BoundVertexBuffer::Static(static_vb.clone()));
                                    vb_binds += 1;
                                }
                            }
                            None => {
                                if !matches!(&last_vb, Some(BoundVertexBuffer::Morph)) {
                                    rpass.set_vertex_buffer(0, self.morph_vertex_buffer.slice(..));
                                    last_vb = Some(BoundVertexBuffer::Morph);
                                    vb_binds += 1;
                                }
                            }
                        }
                        if !matches!(
                            &last_ib,
                            Some(BoundIndexBuffer::Static(bound)) if bound == index_buffer
                        ) {
                            rpass.set_index_buffer(
                                index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            last_ib = Some(BoundIndexBuffer::Static(index_buffer.clone()));
                            ib_binds += 1;
                        }
                        let g0_key = if *unlit {
                            BoundGroup0Key::SceneUnlit
                        } else {
                            BoundGroup0Key::SceneLit
                        };
                        for subset_idx in *subset_start..*subset_end {
                            let subset = &self.prepared_subsets_scratch[subset_idx];
                            let pipe_key = BoundPipelineKey::Skinned {
                                blend_mode: subset.blend_mode,
                                depth_test: *depth_test,
                            };
                            if last_pipeline != Some(pipe_key) {
                                rpass.set_pipeline(self.get_skinned_pipeline_with_depth(
                                    subset.blend_mode,
                                    *depth_test,
                                ));
                                last_pipeline = Some(pipe_key);
                                pipeline_binds += 1;
                            }
                            if last_group0 != Some(g0_key) {
                                let bg = if *unlit {
                                    &self.unlit_scene_bind_group
                                } else {
                                    &self.scene_bind_group
                                };
                                rpass.set_bind_group(0, bg, &[]);
                                last_group0 = Some(g0_key);
                                group0_binds += 1;
                            }
                            let g1_key = (
                                tex_cache.cache_id,
                                subset.effective_tex_key,
                                subset.wrap_mode,
                                subset.model_offset,
                            );
                            if last_group1 != Some(g1_key) {
                                let bg = &self.resolved_subset_bind_groups_scratch[subset_idx];
                                rpass.set_bind_group(1, bg, &[subset.model_offset]);
                                last_group1 = Some(g1_key);
                                group1_binds += 1;
                            }
                            rpass.draw_indexed(
                                subset.index_start..subset.index_start + subset.index_count,
                                *base_vertex,
                                0..1,
                            );
                        }
                    }
                    PreparedSceneDraw::SpriteBatch {
                        first_quad,
                        quad_count,
                        effective_tex_key,
                        blend_mode,
                        depth_test,
                        ..
                    } => {
                        let pipe_key = BoundPipelineKey::Sprite {
                            blend_mode: *blend_mode,
                            depth_test: *depth_test,
                        };
                        if last_pipeline != Some(pipe_key) {
                            rpass.set_pipeline(
                                self.get_sprite_pipeline_with_depth(*blend_mode, *depth_test),
                            );
                            last_pipeline = Some(pipe_key);
                            pipeline_binds += 1;
                        }
                        // Sprite group 0 layout is incompatible with skinned group 0 and disturbs group 1.
                        last_group1 = None;
                        let g0_key = BoundGroup0Key::SpriteTex(*effective_tex_key);
                        if last_group0 != Some(g0_key) {
                            let bg =
                                &self.sprite_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                            rpass.set_bind_group(0, bg, &[]);
                            last_group0 = Some(g0_key);
                            group0_binds += 1;
                        }
                        if !matches!(&last_vb, Some(BoundVertexBuffer::Sprite)) {
                            rpass.set_vertex_buffer(0, self.sprite_vertex_buffer.slice(..));
                            last_vb = Some(BoundVertexBuffer::Sprite);
                            vb_binds += 1;
                        }
                        if !matches!(&last_ib, Some(BoundIndexBuffer::Sprite)) {
                            rpass.set_index_buffer(
                                self.sprite_index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            last_ib = Some(BoundIndexBuffer::Sprite);
                            ib_binds += 1;
                        }
                        rpass.draw_indexed(0..(*quad_count * 6), (*first_quad * 4) as i32, 0..1);
                    }
                    PreparedSceneDraw::Trail {
                        vertex_start,
                        vertex_end,
                        effective_tex_key,
                        screen_blend,
                    } => {
                        let pipe_key = BoundPipelineKey::Trail {
                            screen_blend: *screen_blend,
                        };
                        if last_pipeline != Some(pipe_key) {
                            let pipe = if *screen_blend {
                                &self.trail_screen_blend
                            } else {
                                &self.trail_alpha_blend
                            };
                            rpass.set_pipeline(pipe);
                            last_pipeline = Some(pipe_key);
                            pipeline_binds += 1;
                        }
                        if last_group0 != Some(BoundGroup0Key::SceneLit) {
                            rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                            last_group0 = Some(BoundGroup0Key::SceneLit);
                            group0_binds += 1;
                        }
                        // Trail group 1 layout differs from skinned model group 1.
                        last_group1 = None;
                        let bg = &self.trail_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                        rpass.set_bind_group(1, bg, &[]);
                        group1_binds += 1;
                        if !matches!(&last_vb, Some(BoundVertexBuffer::Trail)) {
                            rpass.set_vertex_buffer(0, self.trail_vertex_buffer.slice(..));
                            last_vb = Some(BoundVertexBuffer::Trail);
                            vb_binds += 1;
                        }
                        rpass.draw(*vertex_start..*vertex_end, 0..1);
                    }
                }
            }
        }
        drop(rpass);
        self.resolved_subset_bind_groups_scratch.clear();
        for bucket in &mut self.phase_draws_scratch {
            bucket.clear();
        }
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
        self.last_frame_phase_classifications = phase_classifications;
        self.last_frame_pipeline_binds = pipeline_binds;
        self.last_frame_group0_binds = group0_binds;
        self.last_frame_group1_binds = group1_binds;
        self.last_frame_vb_binds = vb_binds;
        self.last_frame_ib_binds = ib_binds;
    }

    /// Executes a GPU render pass drawing all sorted `SceneQueue` meshes/sprites and an optional
    /// 3D weapon `BladeTrail` ribbon over an already-rendered color target (`LoadOp::Load`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene_queue(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scene: &SceneQueue,
        trail_vertices: &[BladeRibbonVertex],
    ) {
        if scene.is_empty() && trail_vertices.is_empty() {
            self.last_sprite_batch_count = 0;
            self.last_sprite_quad_count = 0;
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            return;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_scene_queue_render_encoder"),
        });
        self.record_scene_queue(
            device,
            queue,
            &mut encoder,
            target_view,
            depth_view,
            wgpu::LoadOp::Load,
            viewport_size,
            scene_uniforms,
            tex_cache,
            scene,
            trail_vertices,
        );
        queue.submit(std::iter::once(encoder.finish()));
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
    }

    fn append_morph_vertices(&mut self, mesh: &MeshFile, overrides: &[(u32, [f32; 3])]) -> i32 {
        let base = self.morph_vertices_staging.len();
        self.morph_vertices_staging
            .extend(mesh.vertices.iter().map(GpuSkinnedVertex::from_mesh_vertex));
        for &(vert_idx, new_pos) in overrides {
            if let Some(gv) = self
                .morph_vertices_staging
                .get_mut(base + vert_idx as usize)
            {
                gv.pos = new_pos;
                gv.bone_weights = [0.0; 4];
            }
        }
        base as i32
    }

    fn flush_morph_vertex_slab(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let count = self.morph_vertices_staging.len();
        self.last_morph_vertices_uploaded = count;
        if count == 0 {
            return;
        }
        if count > self.morph_vertex_capacity {
            while self.morph_vertex_capacity < count {
                self.morph_vertex_capacity = self.morph_vertex_capacity.saturating_mul(2).max(1);
            }
            self.morph_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_morph_slab_vb"),
                size: (self.morph_vertex_capacity * std::mem::size_of::<GpuSkinnedVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.morph_slab_generation = self.morph_slab_generation.wrapping_add(1);
        }
        queue.write_buffer(
            &self.morph_vertex_buffer,
            0,
            bytemuck::cast_slice(&self.morph_vertices_staging),
        );
    }

    fn push_subset_draws(
        out: &mut Vec<SubsetDraw>,
        tex_cache: &EntityTextureCache,
        inputs: SubsetDrawInputs<'_>,
    ) -> (usize, usize) {
        let start = out.len();
        let total_indices = inputs.mesh.indices.len() as u32;
        let slot_count = inputs
            .subset_texture_hashes
            .len()
            .max(inputs.material.map_or(0, |m| m.subsets.len()));

        let push_entry =
            |out: &mut Vec<SubsetDraw>, index_start: u32, index_count: u32, mat_idx: usize| {
                let tex_hash = inputs
                    .subset_texture_hashes
                    .get(mat_idx)
                    .copied()
                    .flatten()
                    .or(inputs.fallback_hash);
                let effective_tex_key = tex_hash.filter(|&h| tex_cache.get_view(h).is_some());
                let blend_mode = if inputs.fallback_blend == BlendMode::AlphaBlend {
                    BlendMode::AlphaBlend
                } else {
                    inputs
                        .material
                        .and_then(|m| m.subsets.get(mat_idx))
                        .map(resolve_subset_blend_mode)
                        .unwrap_or(inputs.fallback_blend)
                };
                out.push(SubsetDraw {
                    index_start,
                    index_count,
                    effective_tex_key,
                    blend_mode,
                    model_offset: inputs.model_offset,
                    wrap_mode: inputs.wrap_mode,
                });
            };

        if inputs.mesh.subsets.is_empty() {
            if total_indices > 0 {
                push_entry(out, 0, total_indices, 0);
            }
        } else {
            for (mat_idx, subset) in inputs.mesh.subsets.iter().enumerate() {
                if subset.index_count == 0 || subset.index_start >= total_indices {
                    continue;
                }
                let end = subset
                    .index_start
                    .saturating_add(subset.index_count)
                    .min(total_indices);
                let count = end - subset.index_start;
                if count > 0 {
                    let slot = resolve_material_slot(subset.material_id, mat_idx, slot_count);
                    push_entry(out, subset.index_start, count, slot);
                }
            }
        }

        let end = out.len();
        // Draw opaque and alpha-tested subsets before transparent ones so depth writes settle first.
        out[start..end].sort_by_key(|s| match s.blend_mode {
            BlendMode::Opaque | BlendMode::AlphaTest => 0u8,
            BlendMode::AlphaBlend | BlendMode::Additive => 1u8,
        });
        (start, end)
    }

    fn stage_trail_draws(
        &mut self,
        tex_cache: &EntityTextureCache,
        trails: &[BladeTrailDraw<'_>],
    ) -> usize {
        let mut count = 0usize;
        for trail in trails {
            if trail.vertices.is_empty() {
                continue;
            }
            let vertex_start = self.trail_vertices_staging.len() as u32;
            self.trail_vertices_staging
                .extend_from_slice(trail.vertices);
            let vertex_end = self.trail_vertices_staging.len() as u32;
            let effective_tex_key = trail
                .texture_key
                .filter(|&h| h != 0 && tex_cache.get_view(h).is_some());
            self.prepared_draws_scratch.push(PreparedSceneDraw::Trail {
                vertex_start,
                vertex_end,
                effective_tex_key,
                screen_blend: trail.screen_blend,
            });
            count += 1;
        }
        count
    }

    fn flush_trail_vertex_buffer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let needed = self.trail_vertices_staging.len();
        if needed == 0 {
            return;
        }
        if needed > self.trail_vertex_capacity {
            let new_capacity = needed.max(INITIAL_TRAIL_VERTICES).next_power_of_two();
            self.trail_vertex_capacity = new_capacity;
            self.trail_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_trail_persistent_vb"),
                size: (new_capacity * std::mem::size_of::<BladeRibbonVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.trail_vertex_allocs = self.trail_vertex_allocs.wrapping_add(1);
        }
        queue.write_buffer(
            &self.trail_vertex_buffer,
            0,
            bytemuck::cast_slice(&self.trail_vertices_staging),
        );
    }
}

fn build_look_at_lh_view(eye: [f32; 3], target: [f32; 3]) -> [[f32; 4]; 4] {
    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }
    fn norm3(v: [f32; 3]) -> [f32; 3] {
        let len = dot3(v, v).sqrt();
        if len > 1e-6 {
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        }
    }

    let z_axis = norm3(sub3(target, eye));
    let raw_x = cross3([0.0, 1.0, 0.0], z_axis);
    let x_axis = if dot3(raw_x, raw_x) > 1e-12 {
        norm3(raw_x)
    } else {
        norm3(cross3([0.0, 0.0, 1.0], z_axis))
    };
    let y_axis = cross3(z_axis, x_axis);

    [
        [x_axis[0], y_axis[0], z_axis[0], 0.0],
        [x_axis[1], y_axis[1], z_axis[1], 0.0],
        [x_axis[2], y_axis[2], z_axis[2], 0.0],
        [
            -dot3(x_axis, eye),
            -dot3(y_axis, eye),
            -dot3(z_axis, eye),
            1.0,
        ],
    ]
}

fn mul_mat4_col_major(proj: &[[f32; 4]; 4], view: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for col in 0..4 {
        for row in 0..4 {
            out[col][row] = proj[0][row] * view[col][0]
                + proj[1][row] * view[col][1]
                + proj[2][row] * view[col][2]
                + proj[3][row] * view[col][3];
        }
    }
    out
}

/// Builds a left-handed perspective View-Projection matrix (`z` in `[0, 1]` for `wgpu`)
/// in WGSL column-major layout (`m[col][row]`), matching `skinned_mesh.wgsl`.
pub fn build_preview_view_proj(
    eye: [f32; 3],
    target: [f32; 3],
    aspect: f32,
    fov_y_rad: f32,
    near: f32,
    far: f32,
) -> [[f32; 4]; 4] {
    let view = build_look_at_lh_view(eye, target);

    let y_scale = 1.0 / (fov_y_rad * 0.5).tan().max(1e-6);
    let x_scale = y_scale / aspect.max(1e-6);
    let depth_span = (far - near).max(1e-6);
    let zf_zn = far / depth_span;

    let proj: [[f32; 4]; 4] = [
        [x_scale, 0.0, 0.0, 0.0],
        [0.0, y_scale, 0.0, 0.0],
        [0.0, 0.0, zf_zn, 1.0],
        [0.0, 0.0, -near * zf_zn, 0.0],
    ];

    mul_mat4_col_major(&proj, &view)
}

/// Left-handed orthographic View-Projection (`D3DXMatrixLookAtLH` + `D3DXMatrixOrthoLH`, `represent3.dll 0x10027929..0x10027b29`).
pub fn build_preview_ortho_view_proj(
    eye: [f32; 3],
    target: [f32; 3],
    ortho_width: f32,
    ortho_height: f32,
    near: f32,
    far: f32,
) -> [[f32; 4]; 4] {
    let view = build_look_at_lh_view(eye, target);

    let x_scale = 2.0 / ortho_width.max(1e-3);
    let y_scale = 2.0 / ortho_height.max(1e-3);
    let z_scale = 1.0 / (far - near).max(1e-3);

    let proj: [[f32; 4]; 4] = [
        [x_scale, 0.0, 0.0, 0.0],
        [0.0, y_scale, 0.0, 0.0],
        [0.0, 0.0, z_scale, 0.0],
        [0.0, 0.0, -near * z_scale, 1.0],
    ];

    mul_mat4_col_major(&proj, &view)
}

/// Builds a column-major model-to-world matrix (`T_y(offset_y) * R_y(yaw_rad) * S(scale)`)
/// matching `skinned_mesh.wgsl` (`model_uniforms.world_transform * pos`).
pub fn build_preview_world_transform(yaw_rad: f32, scale: f32, offset_y: f32) -> [[f32; 4]; 4] {
    let (sin_y, cos_y) = yaw_rad.sin_cos();
    [
        [scale * cos_y, 0.0, -scale * sin_y, 0.0],
        [0.0, scale, 0.0, 0.0],
        [scale * sin_y, 0.0, scale * cos_y, 0.0],
        [0.0, offset_y, 0.0, 1.0],
    ]
}

static NEXT_TEXTURE_CACHE_ID: AtomicU64 = AtomicU64::new(1);

struct CachedEntityTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    last_used_frame: std::cell::Cell<u64>,
}

/// Downsamples an RGBA8 image by 2x in each dimension (clamped to >= 1) using
/// alpha-weighted 2x2 box filtering so transparent neighbors never bleed dark halos.
pub fn downsample_rgba8_2x2(src: &[u8], src_w: u32, src_h: u32, dst: &mut Vec<u8>) -> (u32, u32) {
    let dst_w = (src_w / 2).max(1);
    let dst_h = (src_h / 2).max(1);
    let dst_len = (dst_w as usize) * (dst_h as usize) * 4;
    dst.resize(dst_len, 0);

    let src_w_usize = src_w as usize;
    let src_max_x = src_w.saturating_sub(1) as usize;
    let src_max_y = src_h.saturating_sub(1) as usize;

    for dy in 0..(dst_h as usize) {
        let sy0 = (dy * 2).min(src_max_y);
        let sy1 = (sy0 + 1).min(src_max_y);
        let row0 = sy0 * src_w_usize;
        let row1 = sy1 * src_w_usize;

        for dx in 0..(dst_w as usize) {
            let sx0 = (dx * 2).min(src_max_x);
            let sx1 = (sx0 + 1).min(src_max_x);

            let i00 = (row0 + sx0) * 4;
            let i10 = (row0 + sx1) * 4;
            let i01 = (row1 + sx0) * 4;
            let i11 = (row1 + sx1) * 4;

            let a00 = u32::from(src[i00 + 3]);
            let a10 = u32::from(src[i10 + 3]);
            let a01 = u32::from(src[i01 + 3]);
            let a11 = u32::from(src[i11 + 3]);
            let sum_a = a00 + a10 + a01 + a11;

            let out_idx = (dy * (dst_w as usize) + dx) * 4;
            for c in 0..3 {
                let weighted = u32::from(src[i00 + c]) * a00
                    + u32::from(src[i10 + c]) * a10
                    + u32::from(src[i01 + c]) * a01
                    + u32::from(src[i11 + c]) * a11;
                let avg = (weighted + sum_a / 2)
                    .checked_div(sum_a)
                    .unwrap_or_else(|| {
                        (u32::from(src[i00 + c])
                            + u32::from(src[i10 + c])
                            + u32::from(src[i01 + c])
                            + u32::from(src[i11 + c])
                            + 2)
                            / 4
                    });
                dst[out_idx + c] = avg as u8;
            }
            dst[out_idx + 3] = ((sum_a + 2) / 4) as u8;
        }
    }

    (dst_w, dst_h)
}

/// GPU 2D Texture Cache for 3D Entity `.tga` textures.
pub struct EntityTextureCache {
    /// Monotonic identity distinguishing separate `EntityTextureCache` instances for BindGroup caching.
    cache_id: u64,
    /// Default fallback 4x4 white/shaded texture when an entity lacks a `.tga` texture.
    pub fallback_texture: wgpu::Texture,
    /// View into `fallback_texture`.
    pub fallback_view: wgpu::TextureView,
    /// Linear filtering sampler with repeat wrap mode.
    pub sampler: wgpu::Sampler,
    /// Linear filtering sampler with clamp-to-edge wrap mode for `.spr` and `.3e` VFX quads.
    pub clamp_sampler: wgpu::Sampler,
    /// Uploaded textures keyed by 32-bit VFS path hash.
    textures: HashMap<u32, CachedEntityTexture>,
    current_frame: u64,
    mip_scratch_a: Vec<u8>,
    mip_scratch_b: Vec<u8>,
}

impl EntityTextureCache {
    /// Creates a new `EntityTextureCache` with an initialized fallback white texture and linear sampler.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let size = wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        };
        let fallback_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jx2_entity_fallback_tex"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let white_pixels = [240u8; 4 * 4 * 4];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &fallback_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &white_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * 4),
                rows_per_image: Some(4),
            },
            size,
        );
        let fallback_view = fallback_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_entity_linear_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_entity_clamp_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        Self {
            cache_id: NEXT_TEXTURE_CACHE_ID.fetch_add(1, Ordering::Relaxed),
            fallback_texture,
            fallback_view,
            sampler,
            clamp_sampler,
            textures: HashMap::new(),
            current_frame: 0,
            mip_scratch_a: Vec::new(),
            mip_scratch_b: Vec::new(),
        }
    }

    /// Monotonic identifier of this cache instance for BindGroup keying.
    #[inline]
    pub fn cache_id(&self) -> u64 {
        self.cache_id
    }

    /// Updates the current frame counter used to stamp subsequent uploads and lookups.
    #[inline]
    pub fn touch_frame(&mut self, frame: u64) {
        self.current_frame = frame;
    }

    /// Uploads an RGBA8 image into the cache under `tex_hash` with a single mip level.
    pub fn upload_rgba8(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.upload_rgba8_inner(device, queue, tex_hash, width, height, rgba, false);
    }

    /// Uploads an RGBA8 image into the cache with a full alpha-weighted mipmap chain.
    pub fn upload_rgba8_with_mips(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.upload_rgba8_inner(device, queue, tex_hash, width, height, rgba, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_rgba8_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
        generate_mips: bool,
    ) {
        if let Some(entry) = self.textures.get(&tex_hash) {
            entry.last_used_frame.set(self.current_frame);
            return;
        }
        if width == 0 || height == 0 {
            return;
        }
        let expected_len = (width as usize) * (height as usize) * 4;
        if rgba.len() < expected_len {
            return;
        }

        let mip_level_count = if generate_mips {
            width.max(height).ilog2() + 1
        } else {
            1
        };

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jx2_entity_tga_tex"),
            size,
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..expected_len],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );

        if mip_level_count > 1 {
            let mut prev_w = width;
            let mut prev_h = height;
            let mut use_a_as_dst = true;
            for level in 1..mip_level_count {
                let (next_w, next_h) = if level == 1 {
                    downsample_rgba8_2x2(
                        &rgba[..expected_len],
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_a,
                    )
                } else if use_a_as_dst {
                    downsample_rgba8_2x2(
                        &self.mip_scratch_b,
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_a,
                    )
                } else {
                    downsample_rgba8_2x2(
                        &self.mip_scratch_a,
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_b,
                    )
                };
                let mip_bytes = if level == 1 || use_a_as_dst {
                    &self.mip_scratch_a
                } else {
                    &self.mip_scratch_b
                };
                let mip_len = (next_w as usize) * (next_h as usize) * 4;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &mip_bytes[..mip_len],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(next_w * 4),
                        rows_per_image: Some(next_h),
                    },
                    wgpu::Extent3d {
                        width: next_w,
                        height: next_h,
                        depth_or_array_layers: 1,
                    },
                );
                prev_w = next_w;
                prev_h = next_h;
                use_a_as_dst = !use_a_as_dst;
            }
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.insert(
            tex_hash,
            CachedEntityTexture {
                texture,
                view,
                last_used_frame: std::cell::Cell::new(self.current_frame),
            },
        );
    }

    /// Returns the allocated mip level count for a cached texture, if present.
    #[inline]
    pub fn texture_mip_level_count(&self, tex_hash: u32) -> Option<u32> {
        self.textures
            .get(&tex_hash)
            .map(|entry| entry.texture.mip_level_count())
    }

    /// Looks up a cached texture view by its 32-bit VFS path hash and updates its LRU frame.
    #[inline]
    pub fn get_view(&self, tex_hash: u32) -> Option<&wgpu::TextureView> {
        self.textures.get(&tex_hash).map(|entry| {
            entry.last_used_frame.set(self.current_frame);
            &entry.view
        })
    }

    /// Evicts entries unused since `min_frame` first, then oldest entries above `max_entries`.
    pub fn evict_unused_before(&mut self, min_frame: u64, max_entries: usize) -> Vec<u32> {
        let mut evicted: Vec<u32> = if min_frame > 0 {
            let stale: Vec<u32> = self
                .textures
                .iter()
                .filter_map(|(&key, entry)| {
                    (entry.last_used_frame.get() < min_frame).then_some(key)
                })
                .collect();
            for &key in &stale {
                self.textures.remove(&key);
            }
            stale
        } else {
            Vec::new()
        };
        if self.textures.len() > max_entries {
            let mut remaining: Vec<(u64, u32)> = self
                .textures
                .iter()
                .map(|(&key, entry)| (entry.last_used_frame.get(), key))
                .collect();
            remaining.sort_unstable();
            let excess = self.textures.len() - max_entries;
            for (_, key) in remaining.into_iter().take(excess) {
                self.textures.remove(&key);
                evicted.push(key);
            }
        }
        evicted
    }

    /// Returns the number of uploaded textures in the cache.
    #[inline]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Returns `true` if no textures have been uploaded.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::{IsometricCamera, WorldMpsCoord};

    #[test]
    fn test_gpu_struct_alignments_and_sizes() {
        // GpuSpriteVertex: 2x f32 + 2x f32 + 4x f32 + 1x f32 = 9 floats = 36 bytes
        assert_eq!(std::mem::size_of::<GpuSpriteVertex>(), 36);
        // GpuSkinnedVertex: 3x f32 + 3x f32 + 2x f32 + 4x u32 + 4x f32 = 16 elements = 64 bytes
        assert_eq!(std::mem::size_of::<GpuSkinnedVertex>(), 64);

        // SkinnedSceneUniforms: 16 + 4 + 4 + 4 floats = 28 floats = 112 bytes
        assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>(), 112);
        assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>() % 16, 0);

        // ModelUniforms: 16 + 4 floats + 4 u32 = 24 words = 96 bytes
        assert_eq!(std::mem::size_of::<ModelUniforms>(), 96);
        assert_eq!(std::mem::size_of::<ModelUniforms>() % 16, 0);

        // Validate bytemuck cast_slice and bytes_of operations
        let vertex = GpuSkinnedVertex::new(
            [1.0, 2.0, 3.0],
            [0.0, 1.0, 0.0],
            [0.5, 0.5],
            [0, 1, 2, 3],
            [0.7, 0.3, 0.0, 0.0],
        );
        let bytes: &[u8] = bytemuck::bytes_of(&vertex);
        assert_eq!(bytes.len(), 64);

        let scene_uniform = SkinnedSceneUniforms::default();
        let scene_bytes: &[u8] = bytemuck::bytes_of(&scene_uniform);
        assert_eq!(scene_bytes.len(), 112);
    }

    #[test]
    fn test_mesh_vertex_conversion_to_gpu() {
        let mv = MeshVertex {
            position: [10.0, 20.0, 30.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.25, 0.75],
            bone_indices: [2, 5, 8, 12],
            bone_weights: [0.5, 0.3, 0.15, 0.05],
        };

        let gv = GpuSkinnedVertex::from_mesh_vertex(&mv);
        assert_eq!(gv.pos, [10.0, 20.0, 30.0]);
        assert_eq!(gv.normal, [0.0, 1.0, 0.0]);
        assert_eq!(gv.uv, [0.25, 0.75]);
        assert_eq!(gv.bone_indices, [2, 5, 8, 12]);
        assert_eq!(gv.bone_weights, [0.5, 0.3, 0.15, 0.05]);
    }

    #[test]
    fn test_model_uniforms_default_is_identity_zero_bones() {
        let model = ModelUniforms::default();
        assert_eq!(model.world_transform, MAT4_IDENTITY);
        assert_eq!(model.tint_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(model.bone_offset, 0);
        assert_eq!(model.bone_count, 0);
    }

    #[test]
    fn test_isometric_view_proj_matches_world_to_screen() {
        let mut camera = IsometricCamera::new(800, 600);
        camera.look_at(5000, 6000, Some(6000));

        let view_proj = camera.build_isometric_view_proj(50000.0);

        let test_points = [
            (5000, 6000, 0),
            (5200, 6300, 50),
            (4800, 5700, -20),
            (5000, 6000, 100),
            (4500, 6500, 0),
        ];

        let w = camera.viewport_width as f32;
        let h = camera.viewport_height as f32;

        for (x, y, z) in test_points {
            let mps = WorldMpsCoord::new(x, y, z);
            let expected_screen = camera.world_to_screen(mps);

            // Compute WGSL column-major matrix multiplication:
            // clip = view_proj * vec4(x, y, z, 1.0)
            let fx = x as f32;
            let fy = y as f32;
            let fz = z as f32;

            let clip_x = view_proj[0][0] * fx
                + view_proj[1][0] * fy
                + view_proj[2][0] * fz
                + view_proj[3][0];
            let clip_y = view_proj[0][1] * fx
                + view_proj[1][1] * fy
                + view_proj[2][1] * fz
                + view_proj[3][1];
            let clip_z = view_proj[0][2] * fx
                + view_proj[1][2] * fy
                + view_proj[2][2] * fz
                + view_proj[3][2];
            let expected_depth_z = camera.project_isometric_depth(fy, fz, 50000.0);
            assert!(
                (clip_z - expected_depth_z).abs() < 1e-6,
                "Clip Z mismatch at ({}, {}, {}): matrix={} vs project_isometric_depth={}",
                x,
                y,
                z,
                clip_z,
                expected_depth_z
            );

            // Convert NDC [-1, 1] to screen pixel space
            let screen_x = (clip_x + 1.0) * 0.5 * w;
            let screen_y = (1.0 - clip_y) * 0.5 * h;

            assert!(
                (screen_x - expected_screen.x).abs() < 0.05,
                "Screen X mismatch at ({}, {}, {}): matrix={} vs camera={}",
                x,
                y,
                z,
                screen_x,
                expected_screen.x
            );
            // Elevation uses discrete integer bit shift `0.5 * ((z * 887) >> 9)` on CPU
            // while GPU matrix performs continuous floating-point evaluation `z * Z_ELEVATION_SCREEN_FACTOR` (`887.0 / 1024.0`).
            // The maximum sub-pixel truncation difference is 0.5 * (511 / 512) * scale < 1.0 pixel.
            assert!(
                (screen_y - expected_screen.y).abs() < 1.0,
                "Screen Y mismatch at ({}, {}, {}): matrix={} vs camera={}",
                x,
                y,
                z,
                screen_y,
                expected_screen.y
            );
        }
    }

    #[test]
    fn push_subset_draws_honors_alpha_blend_override_over_opaque_material() {
        use crate::material::{D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags};
        use crate::mesh::{MeshId, MeshSubset, MeshVertex};

        let mesh = MeshFile {
            id: MeshId(1),
            vertices: vec![
                MeshVertex {
                    position: [0.0, 0.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.0, 0.0],
                    bone_indices: [0; 4],
                    bone_weights: [0.0; 4],
                },
                MeshVertex {
                    position: [1.0, 0.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [1.0, 0.0],
                    bone_indices: [0; 4],
                    bone_weights: [0.0; 4],
                },
                MeshVertex {
                    position: [0.0, 1.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.0, 1.0],
                    bone_indices: [0; 4],
                    bone_weights: [0.0; 4],
                },
            ],
            indices: vec![0, 1, 2],
            subsets: vec![MeshSubset {
                material_id: 0,
                index_start: 0,
                index_count: 3,
            }],
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };
        let material = MaterialFile {
            subsets: vec![MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            }],
        };
        let ctx = match crate::GraphicsContext::new_headless(32, 32, crate::RenderConfig::default())
        {
            Ok(c) => c,
            Err(_) => return,
        };
        let tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
        let mut out = Vec::new();
        let (_start, _end) = EntityRenderPipeline::push_subset_draws(
            &mut out,
            &tex_cache,
            SubsetDrawInputs {
                mesh: &mesh,
                material: Some(&material),
                subset_texture_hashes: &[None],
                fallback_hash: None,
                fallback_blend: BlendMode::AlphaBlend,
                model_offset: 0,
                wrap_mode: TextureWrapMode::Repeat,
            },
        );
        drop(ctx);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].blend_mode, BlendMode::AlphaBlend);
    }
}
