//! WGSL-based batched 2.5D terrain renderer, time-of-day ambient lighting, and 2D frustum culling.
//!
//! In Kingsoft's original DirectX 9 client (`represent3.dll`), ground rendering was split
//! between fixed-function vertex pipelines and surface prerendering (`PrerenderGround=1`),
//! creating thousands of state switches and CPU-GPU synchronization stalls.
//!
//! Here, up to 4096 quads (`max_batched_quad_count = 4096`) covering the active 9-region
//! window are culled against the 2D viewport, batched into contiguous vertex arrays,
//! and rendered in a single GPU draw call using `terrain.wgsl` with dynamic time-of-day ambient light.

use crate::atlas::TerrainTextureAtlas;
use crate::context::GraphicsContext;
use crate::coords::{IsometricCamera, ScreenCoord, WorldMpsCoord};
use crate::error::RenderError;
use crate::map_data::WorFile;
use crate::region_grid::ActiveRegionGrid;

/// Default maximum number of quads per GPU draw batch (`VA 0x10001709` in `represent3.dll`).
pub const DEFAULT_MAX_BATCHED_QUAD_COUNT: usize = 4096;

/// Time-of-day ambient lighting color table parsed from `config.ini` section `[TIMEAMBIENT]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeAmbientTable {
    /// 00:00 (Midnight) - Cold blue moonlight: default `(120, 150, 180)`.
    pub midnight: [u8; 4],
    /// 05:00 (Dawn) - Early morning bluish glow: default `(150, 160, 190)`.
    pub dawn: [u8; 4],
    /// 07:00 (Morning) - Warm dawn light: default `(225, 225, 225)`.
    pub morning: [u8; 4],
    /// 10:00 (Forenoon) - Bright sun: default `(255, 255, 255)`.
    pub forenoon: [u8; 4],
    /// 12:00 (Noon) - Full daylight: default `(255, 255, 255)`.
    pub noon: [u8; 4],
    /// 17:00 (Dusk) - Sunset tint: default `(215, 215, 215)`.
    pub dusk: [u8; 4],
    /// 20:00 (Evening) - Nightfall: default `(120, 120, 120)`.
    pub evening: [u8; 4],
}

impl Default for TimeAmbientTable {
    fn default() -> Self {
        Self {
            midnight: [0, 120, 150, 180],
            dawn: [0, 150, 160, 190],
            morning: [0, 225, 225, 225],
            forenoon: [0, 255, 255, 255],
            noon: [0, 255, 255, 255],
            dusk: [0, 215, 215, 215],
            evening: [0, 120, 120, 120],
        }
    }
}

impl TimeAmbientTable {
    /// Parses the `[TIMEAMBIENT]` section from raw INI bytes (such as `config.ini`).
    pub fn from_ini_bytes(bytes: &[u8]) -> Self {
        let mut table = Self::default();
        let mut in_timeambient = false;

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_ascii(raw_line);
            if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
                continue;
            }

            if line.starts_with(b"[") {
                if let Some(close_idx) = line.iter().position(|&b| b == b']') {
                    let section = trim_ascii(&line[1..close_idx]);
                    in_timeambient = section.eq_ignore_ascii_case(b"TIMEAMBIENT");
                }
                continue;
            }

            if !in_timeambient {
                continue;
            }

            let eq_pos = match line.iter().position(|&b| b == b'=') {
                Some(pos) => pos,
                None => continue,
            };

            let key = trim_ascii(&line[..eq_pos]);
            let val = trim_ascii(&line[eq_pos + 1..]);

            if let Some(rgba) = parse_argb_triplet(val) {
                if key.eq_ignore_ascii_case(b"MIDNIGHT") {
                    table.midnight = rgba;
                } else if key.eq_ignore_ascii_case(b"DAWN") {
                    table.dawn = rgba;
                } else if key.eq_ignore_ascii_case(b"MORNING") {
                    table.morning = rgba;
                } else if key.eq_ignore_ascii_case(b"FORENOON") {
                    table.forenoon = rgba;
                } else if key.eq_ignore_ascii_case(b"NOON") {
                    table.noon = rgba;
                } else if key.eq_ignore_ascii_case(b"DUSK") {
                    table.dusk = rgba;
                } else if key.eq_ignore_ascii_case(b"EVENING") {
                    table.evening = rgba;
                }
            }
        }

        table
    }

    /// Samples the normalized ambient color `[R, G, B, A]` in `[0.0, 1.0]` at a specific hour of day.
    ///
    /// If `wor.is_indoor` is `true`, uses the constant `WorFile::ambient_color`.
    /// Otherwise, smoothly interpolates linearly (`lerp`) across the 7 time periods.
    pub fn sample_ambient_color(&self, hour_of_day: f32, wor: &WorFile) -> [f32; 4] {
        if wor.is_indoor {
            return [
                wor.ambient_color[0] as f32 / 255.0,
                wor.ambient_color[1] as f32 / 255.0,
                wor.ambient_color[2] as f32 / 255.0,
                1.0,
            ];
        }

        // Wrap hour within [0.0, 24.0)
        let h = hour_of_day.rem_euclid(24.0);

        // Keypoints: (0.0: midnight, 5.0: dawn, 7.0: morning, 10.0: forenoon, 12.0: noon, 17.0: dusk, 20.0: evening, 24.0: midnight)
        let (c0, c1, t) = if h < 5.0 {
            (self.midnight, self.dawn, h / 5.0)
        } else if h < 7.0 {
            (self.dawn, self.morning, (h - 5.0) / 2.0)
        } else if h < 10.0 {
            (self.morning, self.forenoon, (h - 7.0) / 3.0)
        } else if h < 12.0 {
            (self.forenoon, self.noon, (h - 10.0) / 2.0)
        } else if h < 17.0 {
            (self.noon, self.dusk, (h - 12.0) / 5.0)
        } else if h < 20.0 {
            (self.dusk, self.evening, (h - 17.0) / 3.0)
        } else {
            (self.evening, self.midnight, (h - 20.0) / 4.0)
        };

        // Note: INI format is 0,R,G,B so R=c[1], G=c[2], B=c[3]
        let r0 = c0[1] as f32 / 255.0;
        let g0 = c0[2] as f32 / 255.0;
        let b0 = c0[3] as f32 / 255.0;

        let r1 = c1[1] as f32 / 255.0;
        let g1 = c1[2] as f32 / 255.0;
        let b1 = c1[3] as f32 / 255.0;

        [
            r0 * (1.0 - t) + r1 * t,
            g0 * (1.0 - t) + g1 * t,
            b0 * (1.0 - t) + b1 * t,
            1.0,
        ]
    }
}

/// Uniform structure passed to `terrain.wgsl` at `@group(0) @binding(0)`.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    /// Screen viewport resolution `(width, height)`.
    pub viewport_size: [f32; 2],
    /// Alignment padding for std140/WGSL layout (8 bytes).
    pub _padding: [f32; 2],
    /// Global ambient lighting color `[R, G, B, A]` in `[0.0, 1.0]`.
    pub ambient_rgba: [f32; 4],
}

/// Vertex format for 2D batched terrain quads.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TerrainQuadVertex {
    /// Screen space coordinate `[x, y]`.
    pub pos: [f32; 2],
    /// Texture atlas UV coordinate `[u, v]`.
    pub uv: [f32; 2],
    /// Per-vertex tint color `[R, G, B, A]`.
    pub color: [f32; 4],
}

impl TerrainQuadVertex {
    /// Creates a new vertex with position, UV, and tint color.
    #[inline]
    pub const fn new(pos: [f32; 2], uv: [f32; 2], color: [f32; 4]) -> Self {
        Self { pos, uv, color }
    }

    /// WGPU Vertex Buffer Layout descriptor matching `TerrainQuadVertex`.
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
            ],
        }
    }
}

/// High-performance CPU batch builder with 2D Viewport Frustum Culling.
#[derive(Debug, Default)]
pub struct TerrainBatchBuilder {
    vertices: Vec<TerrainQuadVertex>,
}

impl TerrainBatchBuilder {
    /// Constructs a new empty batch builder.
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(DEFAULT_MAX_BATCHED_QUAD_COUNT * 4),
        }
    }

    /// Clears all vertices currently held in the batch.
    #[inline]
    pub fn clear(&mut self) {
        self.vertices.clear();
    }

    /// Returns a slice of generated quad vertices.
    #[inline]
    pub fn vertices(&self) -> &[TerrainQuadVertex] {
        &self.vertices
    }

    /// Number of quads currently batched (`vertices.len() / 4`).
    #[inline]
    pub fn quad_count(&self) -> usize {
        self.vertices.len() / 4
    }

    /// Builds a culled vertex list for all visible ground tiles, ground objects, and buildin scene objects in the active grid.
    ///
    /// Employs 3-pass layered ordering so overhanging road slabs and scene objects are never overwritten by neighboring regions' base tiles:
    /// - Pass 1: All `8x8` base `GroundTileRef` across all active regions.
    /// - Pass 2: All `GroundObjectRef` across all active regions, sorted by `(sort_order, world_mps_y, world_mps_x)`.
    /// - Pass 3: All Section 5 `BuildinObjectRef` across all active regions, sorted back-to-front by `(sort_mps_y(), sort_mps_x())`.
    pub fn build_visible_quads(
        &mut self,
        grid: &ActiveRegionGrid,
        camera: &IsometricCamera,
        atlas: &TerrainTextureAtlas,
    ) -> &[TerrainQuadVertex] {
        self.vertices.clear();

        let vp_w = camera.viewport_width as f32;
        let vp_h = camera.viewport_height as f32;
        let scale = camera.zoom_scale();
        let white_tint = [1.0f32, 1.0f32, 1.0f32, 1.0f32];

        // Pass 1: Process 8x8 Base Ground Tiles across ALL active regions first
        for region in grid.active_regions() {
            if region.is_empty {
                continue;
            }

            for tile in &region.ground_tiles {
                let mps_x = region.coord.rx * 512 + (tile.tile_x as i32) * 32;
                // Each tile_y step (0, 2, 4, .., 14) is 2 cells = 64 screen pixels = 128 MPS Y (tile_y * 64 MPS Y)
                let mps_y = region.coord.ry * 1024 + (tile.tile_y as i32) * 64;

                let screen: ScreenCoord =
                    camera.world_to_screen(WorldMpsCoord::new(mps_x, mps_y, 0));

                let key = crate::atlas::TileAtlasKey::from_path_bytes(
                    &tile.spr_path_bytes,
                    tile.frame_index,
                );

                if let Some(alloc) = atlas.packer().get(&key) {
                    let x0 = screen.x;
                    let y0 = screen.y;
                    // Add 0.5px subpixel overlap to ensure adjacent rasterized quads
                    // seamlessly join without any 1px background gaps.
                    let x1 = x0 + (alloc.width as f32) * scale + 0.5;
                    let y1 = y0 + (alloc.height as f32) * scale + 0.5;

                    // 2D Viewport Frustum Culling
                    if x1 < 0.0 || x0 > vp_w || y1 < 0.0 || y0 > vp_h {
                        continue;
                    }

                    // Push 4 quad vertices (0: TL, 1: TR, 2: BR, 3: BL)
                    self.vertices.push(TerrainQuadVertex::new(
                        [x0, y0],
                        [alloc.uv.u0, alloc.uv.v0],
                        white_tint,
                    ));
                    self.vertices.push(TerrainQuadVertex::new(
                        [x1, y0],
                        [alloc.uv.u1, alloc.uv.v0],
                        white_tint,
                    ));
                    self.vertices.push(TerrainQuadVertex::new(
                        [x1, y1],
                        [alloc.uv.u1, alloc.uv.v1],
                        white_tint,
                    ));
                    self.vertices.push(TerrainQuadVertex::new(
                        [x0, y1],
                        [alloc.uv.u0, alloc.uv.v1],
                        white_tint,
                    ));
                }
            }
        }

        // Pass 2: Process Ground Overlay Objects across ALL active regions sorted by (sort_order, world_mps_y, world_mps_x)
        let mut all_ground_objs = Vec::new();
        for region in grid.active_regions() {
            if !region.is_empty {
                all_ground_objs.extend(region.ground_objects.iter());
            }
        }
        all_ground_objs.sort_by_key(|o| (o.sort_order, o.world_mps_y, o.world_mps_x));

        for obj in all_ground_objs {
            let screen = camera.world_to_screen(WorldMpsCoord::new(
                obj.world_mps_x as i32,
                obj.world_mps_y as i32,
                0,
            ));

            let key =
                crate::atlas::TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index);

            if let Some(alloc) = atlas.packer().get(&key) {
                let w = if obj.width > 0 {
                    obj.width as f32
                } else {
                    alloc.width as f32
                };
                let h = if obj.height > 0 {
                    obj.height as f32
                } else {
                    alloc.height as f32
                };
                let x0 = screen.x;
                let y0 = screen.y;
                let x1 = x0 + w * scale;
                let y1 = y0 + h * scale;

                if x1 < 0.0 || x0 > vp_w || y1 < 0.0 || y0 > vp_h {
                    continue;
                }

                self.vertices.push(TerrainQuadVertex::new(
                    [x0, y0],
                    [alloc.uv.u0, alloc.uv.v0],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x1, y0],
                    [alloc.uv.u1, alloc.uv.v0],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x1, y1],
                    [alloc.uv.u1, alloc.uv.v1],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x0, y1],
                    [alloc.uv.u0, alloc.uv.v1],
                    white_tint,
                ));
            }
        }

        // Pass 3: Process Section 5 Buildin Scene Objects (trees, shops, houses, walls) sorted back-to-front
        let mut all_buildin_objs = Vec::new();
        for region in grid.active_regions() {
            if !region.is_empty {
                all_buildin_objs.extend(region.buildin_objects.iter());
            }
        }
        all_buildin_objs.sort_by_key(|o| (o.sort_mps_y(), o.sort_mps_x()));

        for obj in all_buildin_objs {
            let screen = camera.world_to_screen(obj.top_left_mps());

            let key =
                crate::atlas::TileAtlasKey::from_path_bytes(&obj.spr_path_bytes, obj.frame_index);

            if let Some(alloc) = atlas.packer().get(&key) {
                let w = if obj.width > 0 {
                    obj.width as f32
                } else {
                    alloc.width as f32
                };
                let h = if obj.height > 0 {
                    obj.height as f32
                } else {
                    alloc.height as f32
                };
                let x0 = screen.x;
                let y0 = screen.y;
                let x1 = x0 + w * scale;
                let y1 = y0 + h * scale;

                if x1 < 0.0 || x0 > vp_w || y1 < 0.0 || y0 > vp_h {
                    continue;
                }

                self.vertices.push(TerrainQuadVertex::new(
                    [x0, y0],
                    [alloc.uv.u0, alloc.uv.v0],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x1, y0],
                    [alloc.uv.u1, alloc.uv.v0],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x1, y1],
                    [alloc.uv.u1, alloc.uv.v1],
                    white_tint,
                ));
                self.vertices.push(TerrainQuadVertex::new(
                    [x0, y1],
                    [alloc.uv.u0, alloc.uv.v1],
                    white_tint,
                ));
            }
        }

        &self.vertices
    }
}

fn build_terrain_quad_indices(quad_count: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(quad_count * 6);
    for q in 0..quad_count as u32 {
        let base = q * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    indices
}

/// GPU Terrain Pipeline Renderer executing batched quad draws.
pub struct TerrainRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    camera_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    cached_bind_group: Option<(u64, wgpu::BindGroup)>,
    bind_group_creates: u64,
    quad_capacity: usize,
}

impl TerrainRenderer {
    /// Initializes a new terrain renderer with preallocated growable GPU buffers.
    pub fn new(ctx: &GraphicsContext, max_batched_quad_count: usize) -> Self {
        let device = ctx.device();
        let quad_capacity = max_batched_quad_count.max(1);

        // 1. Compile WGSL Shader
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/terrain.wgsl"));

        // 2. Preallocate growable Vertex Buffer (quad_capacity * 4 vertices * 32 bytes)
        let vertex_buffer_size =
            (quad_capacity * 4 * std::mem::size_of::<TerrainQuadVertex>()) as u64;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_terrain_vertex_buffer"),
            size: vertex_buffer_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 3. Precalculate growable u32 Index Buffer for quads: 0,1,2, 0,2,3
        let indices = build_terrain_quad_indices(quad_capacity);
        let index_buffer_bytes: &[u8] = bytemuck::cast_slice(&indices);
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_terrain_index_buffer"),
            size: index_buffer_bytes.len() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ctx.queue()
            .write_buffer(&index_buffer, 0, index_buffer_bytes);

        // 4. Uniform Buffer for Camera Uniform
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_terrain_camera_uniform_buffer"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 5. Bind Group Layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_terrain_bind_group_layout"),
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
                // binding 1: Texture Atlas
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
                // binding 2: Nearest Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // 6. Pipeline Layout & Render Pipeline
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jx2_terrain_pipeline_layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("jx2_terrain_render_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(TerrainQuadVertex::desc())],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: ctx.texture_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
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
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            vertex_buffer,
            index_buffer,
            camera_buffer,
            bind_group_layout,
            cached_bind_group: None,
            bind_group_creates: 0,
            quad_capacity,
        }
    }

    /// Current quad capacity of the growable terrain vertex and `u32` index buffers.
    #[inline]
    pub const fn quad_capacity(&self) -> usize {
        self.quad_capacity
    }

    /// Total number of terrain texture BindGroups created since initialization.
    #[inline]
    pub const fn bind_group_creates(&self) -> u64 {
        self.bind_group_creates
    }

    fn ensure_buffer_capacity(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        required_quads: usize,
    ) {
        if required_quads <= self.quad_capacity {
            return;
        }
        let mut new_capacity = self.quad_capacity.max(1);
        while new_capacity < required_quads {
            new_capacity = new_capacity.saturating_mul(2);
        }
        self.quad_capacity = new_capacity;
        let vertex_buffer_size =
            (new_capacity * 4 * std::mem::size_of::<TerrainQuadVertex>()) as u64;
        self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_terrain_vertex_buffer"),
            size: vertex_buffer_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let indices = build_terrain_quad_indices(new_capacity);
        let index_bytes: &[u8] = bytemuck::cast_slice(&indices);
        self.index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_terrain_index_buffer"),
            size: index_bytes.len() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&self.index_buffer, 0, index_bytes);
    }

    fn ensure_bind_group(
        &mut self,
        device: &wgpu::Device,
        atlas: &TerrainTextureAtlas,
    ) -> Result<(), RenderError> {
        let atlas_view = atlas
            .view()
            .ok_or_else(|| RenderError::Surface("Atlas GPU view is missing".into()))?;
        let atlas_sampler = atlas
            .sampler()
            .ok_or_else(|| RenderError::Surface("Atlas GPU sampler is missing".into()))?;
        let generation = atlas.gpu_generation();
        if let Some((cached_gen, _)) = &self.cached_bind_group {
            if *cached_gen == generation {
                return Ok(());
            }
        }
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_terrain_bind_group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(atlas_sampler),
                },
            ],
        });
        self.cached_bind_group = Some((generation, bind_group));
        self.bind_group_creates += 1;
        Ok(())
    }

    /// Stages vertex/uniform writes and records the terrain render pass onto a caller-supplied
    /// `CommandEncoder` without submitting.
    ///
    /// Grows the `u32`-indexed vertex/index buffers dynamically so large visible batches draw in
    /// one pass, and reuses the cached atlas `BindGroup` while `atlas.gpu_generation()` is unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn record_batch(
        &mut self,
        ctx: &GraphicsContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load_op: wgpu::LoadOp<wgpu::Color>,
        atlas: &TerrainTextureAtlas,
        uniform: CameraUniform,
        vertices: &[TerrainQuadVertex],
    ) -> Result<(), RenderError> {
        let quad_count = vertices.len() / 4;
        if quad_count == 0 {
            if matches!(load_op, wgpu::LoadOp::Clear(_)) {
                let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("jx2_terrain_clear_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: load_op,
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
            return Ok(());
        }

        self.ensure_bind_group(ctx.device(), atlas)?;
        self.ensure_buffer_capacity(ctx.device(), ctx.queue(), quad_count);

        ctx.queue()
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        ctx.queue().write_buffer(
            &self.vertex_buffer,
            0,
            bytemuck::cast_slice(&vertices[..quad_count * 4]),
        );

        let bind_group = &self
            .cached_bind_group
            .as_ref()
            .expect("ensure_bind_group populates cached_bind_group")
            .1;

        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_terrain_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: load_op,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(0, bind_group, &[]);
        rpass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        rpass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        rpass.draw_indexed(0..((quad_count as u32) * 6), 0, 0..1);

        Ok(())
    }

    /// Renders a batch of vertices to the specified target texture view (`LoadOp::Load`)
    /// by recording onto a single `CommandEncoder` and submitting once.
    pub fn render_batch(
        &mut self,
        ctx: &GraphicsContext,
        target_view: &wgpu::TextureView,
        atlas: &TerrainTextureAtlas,
        uniform: CameraUniform,
        vertices: &[TerrainQuadVertex],
    ) -> Result<(), RenderError> {
        if vertices.len() < 4 {
            return Ok(());
        }

        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("jx2_terrain_render_encoder"),
            });

        self.record_batch(
            ctx,
            &mut encoder,
            target_view,
            wgpu::LoadOp::Load,
            atlas,
            uniform,
            vertices,
        )?;

        ctx.queue().submit(std::iter::once(encoder.finish()));
        Ok(())
    }
}

/// Helper function to trim ASCII whitespace.
#[inline]
fn trim_ascii(mut b: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = b.split_first() {
        if first == b' ' || first == b'\t' || first == b'\r' || first == b'\n' {
            b = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = b.split_last() {
        if last == b' ' || last == b'\t' || last == b'\r' || last == b'\n' {
            b = rest;
        } else {
            break;
        }
    }
    b
}

/// Helper to parse "0,120,150,180" or "120,150,180" into `[u8; 4]`.
fn parse_argb_triplet(val: &[u8]) -> Option<[u8; 4]> {
    let parts: Vec<&[u8]> = val.split(|&b| b == b',').map(trim_ascii).collect();
    if parts.len() == 4 {
        let a = std::str::from_utf8(parts[0]).ok()?.parse::<u8>().ok()?;
        let r = std::str::from_utf8(parts[1]).ok()?.parse::<u8>().ok()?;
        let g = std::str::from_utf8(parts[2]).ok()?.parse::<u8>().ok()?;
        let b = std::str::from_utf8(parts[3]).ok()?.parse::<u8>().ok()?;
        Some([a, r, g, b])
    } else if parts.len() == 3 {
        let r = std::str::from_utf8(parts[0]).ok()?.parse::<u8>().ok()?;
        let g = std::str::from_utf8(parts[1]).ok()?.parse::<u8>().ok()?;
        let b = std::str::from_utf8(parts[2]).ok()?.parse::<u8>().ok()?;
        Some([0, r, g, b])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_ambient_table_parse_synthetic() {
        let ini = b"[TIMEAMBIENT]\nMIDNIGHT=0,120,150,180\nNOON=0,255,255,255\n";
        let table = TimeAmbientTable::from_ini_bytes(ini);
        assert_eq!(table.midnight, [0, 120, 150, 180]);
        assert_eq!(table.noon, [0, 255, 255, 255]);
    }

    #[test]
    fn test_time_ambient_table_from_real_config_ini() {
        let path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\config.ini");
        if !path.exists() {
            return;
        }
        let bytes = std::fs::read(path).expect("Read config.ini");
        let table = TimeAmbientTable::from_ini_bytes(&bytes);

        assert_eq!(table.midnight, [0, 120, 150, 180]);
        assert_eq!(table.dawn, [0, 150, 160, 190]);
        assert_eq!(table.morning, [0, 225, 225, 225]);
        assert_eq!(table.forenoon, [0, 255, 255, 255]);
        assert_eq!(table.noon, [0, 255, 255, 255]);
        assert_eq!(table.dusk, [0, 215, 215, 215]);
        assert_eq!(table.evening, [0, 120, 120, 120]);

        // Sample at 00:00 (MIDNIGHT)
        let wor_outdoor = WorFile {
            rect_left: 0,
            rect_top: 0,
            rect_right: 10,
            rect_bottom: 10,
            is_indoor: false,
            ambient_color: [255, 255, 255, 255],
            wind_speed: [0.0; 3],
        };
        let c_00 = table.sample_ambient_color(0.0, &wor_outdoor);
        assert!((c_00[0] - 120.0 / 255.0).abs() < 1e-4);
        assert!((c_00[1] - 150.0 / 255.0).abs() < 1e-4);
        assert!((c_00[2] - 180.0 / 255.0).abs() < 1e-4);

        // Sample at 12:00 (NOON)
        let c_12 = table.sample_ambient_color(12.0, &wor_outdoor);
        assert!((c_12[0] - 1.0).abs() < 1e-4);
        assert!((c_12[1] - 1.0).abs() < 1e-4);
        assert!((c_12[2] - 1.0).abs() < 1e-4);

        // Sample at 06:00 (Midpoint between 05:00 DAWN and 07:00 MORNING)
        // DAWN: (150, 160, 190), MORNING: (225, 225, 225) -> Mid: (187.5, 192.5, 207.5)
        let c_06 = table.sample_ambient_color(6.0, &wor_outdoor);
        assert!((c_06[0] - 187.5 / 255.0).abs() < 1e-4);
        assert!((c_06[1] - 192.5 / 255.0).abs() < 1e-4);
        assert!((c_06[2] - 207.5 / 255.0).abs() < 1e-4);

        // Sample indoor map
        let wor_indoor = WorFile {
            rect_left: 0,
            rect_top: 0,
            rect_right: 10,
            rect_bottom: 10,
            is_indoor: true,
            ambient_color: [200, 100, 50, 255],
            wind_speed: [0.0; 3],
        };
        let c_in = table.sample_ambient_color(12.0, &wor_indoor);
        assert!((c_in[0] - 200.0 / 255.0).abs() < 1e-4);
        assert!((c_in[1] - 100.0 / 255.0).abs() < 1e-4);
        assert!((c_in[2] - 50.0 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn test_terrain_batch_builder_culling() {
        use crate::coords::RegionCoord;
        use crate::map_data::RegionData;

        let wor = WorFile {
            rect_left: 0,
            rect_top: 0,
            rect_right: 10,
            rect_bottom: 10,
            is_indoor: false,
            ambient_color: [255, 255, 255, 255],
            wind_speed: [0.0; 3],
        };
        let mut grid = ActiveRegionGrid::with_wor(100, b"test".to_vec(), wor);
        let region = RegionData::empty(RegionCoord::new(0, 0));
        grid.insert_region_for_testing(region);

        let camera = IsometricCamera::new(800, 600);
        let atlas = TerrainTextureAtlas::new(256, 256, None);

        let mut builder = TerrainBatchBuilder::new();
        let vertices = builder.build_visible_quads(&grid, &camera, &atlas);
        assert_eq!(vertices.len(), 0);
    }

    #[test]
    fn test_terrain_headless_render_draws_non_zero_pixels() {
        let ctx = GraphicsContext::new_headless(800, 600, crate::context::RenderConfig::default())
            .expect("Headless GraphicsContext must initialize");

        let mut renderer = TerrainRenderer::new(&ctx, 4096);
        let mut atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));

        let tile_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);
        let key = crate::atlas::TileAtlasKey::new(9999, 0);
        let alloc = atlas
            .upload_tile(Some(ctx.queue()), key, 64, 64, &tile_rgba)
            .expect("Upload must succeed");

        // Clear offscreen frame to black
        ctx.clear_frame(wgpu::Color::BLACK).expect("Clear frame");

        let quad = [
            TerrainQuadVertex::new([100.0, 100.0], [alloc.uv.u0, alloc.uv.v0], [1.0; 4]),
            TerrainQuadVertex::new([164.0, 100.0], [alloc.uv.u1, alloc.uv.v0], [1.0; 4]),
            TerrainQuadVertex::new([164.0, 164.0], [alloc.uv.u1, alloc.uv.v1], [1.0; 4]),
            TerrainQuadVertex::new([100.0, 164.0], [alloc.uv.u0, alloc.uv.v1], [1.0; 4]),
        ];

        let uniform = CameraUniform {
            viewport_size: [800.0, 600.0],
            _padding: [0.0; 2],
            ambient_rgba: [1.0, 1.0, 1.0, 1.0],
        };

        let target_view = ctx.offscreen_view.as_ref().unwrap();
        renderer
            .render_batch(&ctx, target_view, &atlas, uniform, &quad)
            .expect("Render batch must succeed");

        // Copy offscreen texture to staging buffer and inspect pixel
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let unpadded_bytes_per_row = 800u32 * 4;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let buffer_size = (padded_bytes_per_row * 600) as u64;

        let staging_buffer = ctx.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("staging_readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: ctx.offscreen_target.as_ref().unwrap(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(600),
                },
            },
            wgpu::Extent3d {
                width: 800,
                height: 600,
                depth_or_array_layers: 1,
            },
        );
        ctx.queue().submit(std::iter::once(encoder.finish()));

        let slice = staging_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| tx.send(res).unwrap());
        ctx.instance.poll_all(true);
        rx.recv().unwrap().expect("Buffer map must succeed");

        let data = slice
            .get_mapped_range()
            .expect("get_mapped_range must succeed");
        // Check pixel at (120, 120): should be inside the [100..164, 100..164] drawn quad
        let px_idx = (120 * padded_bytes_per_row + 120 * 4) as usize;
        let r = data[px_idx];
        let g = data[px_idx + 1];
        let b = data[px_idx + 2];
        let a = data[px_idx + 3];

        assert!(
            r > 0 || g > 0 || b > 0,
            "Pixel at (120, 120) inside drawn quad must be non-zero (got R:{r}, G:{g}, B:{b})"
        );
        assert_eq!(a, 255, "Alpha must be 255");
    }
}
