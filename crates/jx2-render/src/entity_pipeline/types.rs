use super::*;

/// WGSL shader source for 2D batched sprite quads.
pub const SPRITE_SHADER_WGSL: &str = include_str!("../shaders/sprite.wgsl");

/// WGSL shader source for hardware-skinned 3D character/NPC models.
pub const SKINNED_MESH_SHADER_WGSL: &str = include_str!("../shaders/skinned_mesh.wgsl");

/// WGSL shader source for unlit textured 3D weapon blade trail ribbons.
pub const BLADE_TRAIL_SHADER_WGSL: &str = include_str!("../shaders/blade_trail.wgsl");

/// One textured blade-trail ribbon draw submitted to `EntityRenderPipeline::record_scene_queues_with_trails`.
#[derive(Debug, Clone, Copy)]
pub struct BladeTrailDraw<'a> {
    pub vertices: &'a [BladeRibbonVertex],
    pub texture_key: Option<u32>,
    pub screen_blend: bool,
}

/// Legacy per-palette bone count reference (`192`); GPU bone palettes now grow dynamically in a read-only storage buffer.
pub const MAX_BONES_PER_PALETTE: usize = 192;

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
pub(super) const fn is_transparent_blend(mode: BlendMode) -> bool {
    matches!(mode, BlendMode::AlphaBlend | BlendMode::Additive)
}

pub(super) enum PreparedSceneDraw {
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
    pub(super) fn depth_test(&self) -> bool {
        match self {
            Self::Skinned { depth_test, .. } | Self::SpriteBatch { depth_test, .. } => *depth_test,
            Self::Trail { .. } => true,
        }
    }

    #[inline]
    pub(super) fn layer(&self) -> SceneLayer {
        match self {
            Self::Skinned { layer, .. } | Self::SpriteBatch { layer, .. } => *layer,
            Self::Trail { .. } => SceneLayer::WorldEntity,
        }
    }

    #[inline]
    pub(super) fn is_transparent(&self) -> bool {
        match self {
            Self::Skinned { is_transparent, .. } => *is_transparent,
            Self::SpriteBatch { blend_mode, .. } => is_transparent_blend(*blend_mode),
            Self::Trail { .. } => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BoundPipelineKey {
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
pub(super) enum BoundGroup0Key {
    SceneLit,
    SceneUnlit,
    SpriteTex(Option<u32>),
}

#[derive(PartialEq, Eq)]
pub(super) enum BoundVertexBuffer {
    Sprite,
    Morph,
    Trail,
    Static(wgpu::Buffer),
}

#[derive(PartialEq, Eq)]
pub(super) enum BoundIndexBuffer {
    Sprite,
    Static(wgpu::Buffer),
}

pub(super) struct SubsetDraw {
    pub(super) index_start: u32,
    pub(super) index_count: u32,
    pub(super) effective_tex_key: Option<u32>,
    pub(super) blend_mode: BlendMode,
    pub(super) model_offset: u32,
    pub(super) wrap_mode: TextureWrapMode,
}

pub(super) struct SubsetDrawInputs<'a> {
    pub(super) mesh: &'a MeshFile,
    pub(super) material: Option<&'a MaterialFile>,
    pub(super) subset_texture_hashes: &'a [Option<u32>],
    pub(super) fallback_hash: Option<u32>,
    pub(super) fallback_blend: BlendMode,
    pub(super) model_offset: u32,
    pub(super) wrap_mode: TextureWrapMode,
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
