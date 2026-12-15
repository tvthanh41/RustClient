//! Renderer GPU cho DawnUI: batch quad trên WGPU, cắt theo `scissor`, vẽ chữ từ
//! atlas glyph — **giữ đúng thứ tự z-order** giữa ảnh và chữ.
//!
//! ## Thiết kế
//! - **Một định dạng vertex** cho cả sprite và glyph: `{ pos, uv, color }` (32 byte),
//!   đúng bằng `jx2_render::text::GpuTextVertex` nên vertex chữ dùng lại trực tiếp.
//! - **Một pipeline, hai bind group texture**: atlas sprite (RGBA) và atlas glyph
//!   (R8 mở rộng thành `(255,255,255,alpha)`), nên cùng một shader
//!   `tex * color` cho ra đúng màu cho cả hai.
//! - **Batch** = dãy mục liên tiếp cùng `(texture, scissor)`; mỗi batch là **một**
//!   `draw` với một `set_scissor_rect`. Vì thế thứ tự vẽ tuyệt đối giữ nguyên và số
//!   draw call tỉ lệ với số lần đổi vùng cắt, không phải số widget.
//! - Texture dùng `Rgba8Unorm` (**không phải** `*Srgb`) để byte palette giữ nguyên
//!   giá trị như client gốc (DirectX 8 không chuyển đổi không gian màu).
//! - Lọc `Nearest` để giữ nét pixel-art; blend alpha chuẩn.
//!
//! ## Đã biết
//! - Quad tint applies per-widget alpha from `Alpha` / `Trans` (`2..=255`) via `tint_of`.
//! - Sprite định dạng DDS (`is_dds_spr`) chưa hỗ trợ (cần texture ngoài) — ghi vào
//!   [`RenderStats::quads_missing`].
//! - Khung không lọt atlas sprite cũng bị đếm là `quads_missing`.

use std::collections::HashMap;
use std::sync::Arc;

use jx2_render::text::{build_glyph_atlas, emit_text_vertices, GlyphAtlas};
use jx2_text::{
    layout, AdvanceMode, AsfMeasurer, FontSet, HAlign, LayoutOptions, Rgba8, RichText, TextContext,
    TextLayout, VAlign, WrapMode,
};

use crate::geometry::RectI;
use crate::render::atlas::{AtlasDirtyRect, AtlasEntry, UiSpriteAtlas};
use crate::render::draw_list::{
    cooldown_sweep_fan_points, DrawItem, DrawList, ExternalTextureId, SpriteKey, UiTextCmd,
};

/// Maximum number of cached text layouts retained in [`UiRenderer`].
pub const MAX_TEXT_CACHE_ENTRIES: usize = 2048;

/// Một vertex của UI (sprite hoặc glyph).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVertex {
    /// Vị trí pixel (gốc trên-trái).
    pub pos: [f32; 2],
    /// UV trong atlas.
    pub uv: [f32; 2],
    /// Màu nhân RGBA.
    pub color: [f32; 4],
}

const SHADER: &str = r#"
struct Uniforms {
    viewport: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(1) @binding(0) var ui_texture: texture_2d<f32>;
@group(1) @binding(1) var ui_sampler: sampler;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(input: VsIn) -> VsOut {
    var out: VsOut;
    let width = max(uniforms.viewport.x, 1.0);
    let height = max(uniforms.viewport.y, 1.0);
    let ndc_x = input.pos.x / width * 2.0 - 1.0;
    let ndc_y = 1.0 - input.pos.y / height * 2.0;
    out.clip = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = input.uv;
    out.color = input.color;
    return out;
}

@fragment
fn fs_main(input: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(ui_texture, ui_sampler, input.uv);
    return texel * input.color;
}
"#;

/// Thống kê một lượt vẽ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Số quad đã vẽ.
    pub quads_drawn: usize,
    /// Số quad thiếu sprite (DDS/atlas đầy/không tìm thấy).
    pub quads_missing: usize,
    /// Số lệnh chữ đã vẽ.
    pub texts_drawn: usize,
    /// Số glyph thiếu trong atlas.
    pub glyphs_missing: u32,
    /// Số batch (≈ số draw call).
    pub batches: usize,
    /// Số vertex đã nạp.
    pub vertices: usize,
}

/// Texture source bound at group 1 for a [`Batch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchSource {
    SpriteAtlas,
    GlyphAtlas,
    External(ExternalTextureId),
}

/// Một batch vẽ: dãy vertex liên tiếp cùng texture + vùng cắt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    /// Texture bind group source for this batch.
    pub source: BatchSource,
    /// Vùng cắt (pixel).
    pub scissor: RectI,
    /// Vertex bắt đầu.
    pub start: u32,
    /// Vertex kết thúc (không gồm).
    pub end: u32,
}

/// Kết quả [`UiRenderer::build_batches`]: vertex + batch + thống kê.
#[derive(Debug, Clone, Default)]
pub struct PreparedDraw {
    /// Vertex theo thứ tự vẽ.
    pub vertices: Vec<UiVertex>,
    /// Batch (mỗi batch = 1 draw + 1 scissor).
    pub batches: Vec<Batch>,
    /// Thống kê.
    pub stats: RenderStats,
}

/// Renderer giao diện dùng chung một pipeline cho sprite và chữ.
pub struct UiRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sprite_texture: wgpu::Texture,
    sprite_bind_group: wgpu::BindGroup,
    glyph_bind_group: wgpu::BindGroup,
    external_bind_groups: HashMap<ExternalTextureId, wgpu::BindGroup>,
    glyph_atlas: GlyphAtlas,
    fonts: FontSet,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    resolution: [f32; 2],
    text_context: TextContext,
    text_cache: HashMap<u64, Arc<(RichText, TextLayout)>>,
    layout_cache_hits: usize,
    layout_cache_misses: usize,
    scratch_vertices: Vec<UiVertex>,
    scratch_batches: Vec<Batch>,
}

impl UiRenderer {
    /// Tạo renderer.
    ///
    /// # Lỗi
    /// Trả [`jx2_render::RenderError`] nếu đóng gói atlas glyph thất bại.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
        sprite_atlas: &UiSpriteAtlas,
        fonts: &FontSet,
        resolution: (u32, u32),
    ) -> Result<Self, jx2_render::RenderError> {
        let glyph_atlas = build_glyph_atlas(fonts)?;

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_ui_uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_ui_uniform_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_ui_uniform_bg"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_ui_texture_layout"),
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

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_ui_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let sprite_texture = upload_rgba(device, queue, "jx2_ui_sprite_atlas", sprite_atlas);
        let sprite_bind_group = make_texture_bind_group(
            device,
            &texture_layout,
            &sampler,
            &sprite_texture,
            "jx2_ui_sprite_bg",
        );

        let glyph_bind_group = {
            let glyph_texture = upload_glyph_rgba(device, queue, &glyph_atlas);
            make_texture_bind_group(
                device,
                &texture_layout,
                &sampler,
                &glyph_texture,
                "jx2_ui_glyph_bg",
            )
        };

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jx2_ui_pipeline_layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_ui_shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("jx2_ui_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<UiVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 16,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let vertex_capacity = 4096;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_ui_vertex_buffer"),
            size: (vertex_capacity * std::mem::size_of::<UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let renderer = Self {
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            texture_layout,
            sampler,
            sprite_texture,
            sprite_bind_group,
            glyph_bind_group,
            external_bind_groups: HashMap::new(),
            glyph_atlas,
            fonts: fonts.clone(),
            vertex_buffer,
            vertex_capacity,
            resolution: [resolution.0.max(1) as f32, resolution.1.max(1) as f32],
            text_context: TextContext::default(),
            text_cache: HashMap::new(),
            layout_cache_hits: 0,
            layout_cache_misses: 0,
            scratch_vertices: Vec::new(),
            scratch_batches: Vec::new(),
        };
        renderer.update_resolution(queue);
        Ok(renderer)
    }

    /// Atlas glyph (dùng cho test/đối soát).
    pub fn glyph_atlas(&self) -> &GlyphAtlas {
        &self.glyph_atlas
    }

    /// Số lần layout chữ lấy từ cache / phải tính mới.
    pub fn layout_cache_stats(&self) -> (usize, usize) {
        (self.layout_cache_hits, self.layout_cache_misses)
    }

    /// Current `(vertices_capacity, batches_capacity)` retained in `UiRenderer` scratch buffers.
    pub fn scratch_capacities(&self) -> (usize, usize) {
        (
            self.scratch_vertices.capacity(),
            self.scratch_batches.capacity(),
        )
    }

    /// Cập nhật kích thước viewport (pixel).
    pub fn set_resolution(&mut self, queue: &wgpu::Queue, width: u32, height: u32) {
        self.resolution = [width.max(1) as f32, height.max(1) as f32];
        self.update_resolution(queue);
    }

    fn update_resolution(&self, queue: &wgpu::Queue) {
        let data = [self.resolution[0], self.resolution[1], 0.0, 0.0];
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&data));
    }

    /// Thay atlas sprite (khi mở màn hình khác) — upload lại texture.
    pub fn set_sprite_atlas(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &UiSpriteAtlas,
        sampler: &wgpu::Sampler,
    ) {
        let layout = self.pipeline.get_bind_group_layout(1);
        self.sprite_texture = upload_rgba(device, queue, "jx2_ui_sprite_atlas", atlas);
        self.sprite_bind_group = make_texture_bind_group(
            device,
            &layout,
            sampler,
            &self.sprite_texture,
            "jx2_ui_sprite_bg",
        );
    }

    /// Uploads pending dirty sub-rects (or the full texture on initial upload / rebuild)
    /// into the bound atlas texture. The atlas size must match that texture.
    pub fn update_sprite_atlas(&self, queue: &wgpu::Queue, atlas: &mut UiSpriteAtlas) {
        assert_eq!(atlas.size(), self.sprite_texture.width());
        if atlas.needs_full_upload() {
            write_sprite_pixels(queue, &self.sprite_texture, atlas);
            atlas.clear_dirty();
            return;
        }
        if atlas.dirty_rects().is_empty() {
            return;
        }
        for rect in atlas.drain_dirty_rects() {
            write_sprite_subrect(queue, &self.sprite_texture, atlas, rect);
        }
    }

    /// Binds an externally rendered `Rgba8Unorm` texture view under `id` for `DrawItem::ExternalQuad`.
    pub fn set_external_texture(
        &mut self,
        device: &wgpu::Device,
        id: ExternalTextureId,
        view: &wgpu::TextureView,
    ) {
        let bind_group = make_texture_view_bind_group(
            device,
            &self.texture_layout,
            &self.sampler,
            view,
            "jx2_ui_external_bg",
        );
        self.external_bind_groups.insert(id, bind_group);
    }

    /// Removes the external texture binding for `id`.
    pub fn remove_external_texture(&mut self, id: ExternalTextureId) {
        self.external_bind_groups.remove(&id);
    }

    /// Sinh vertex cho một lệnh chữ (có cache layout).
    ///
    /// Áp **đúng** `cmd.color` (màu theo trạng thái nút) làm màu mặc định của
    /// [`TextContext`], và `cmd.border` làm `span.style.border` để `jx2-render` vẽ
    /// vòng viền 8 hướng. Màu inline `<color=...>` vẫn thắng màu mặc định.
    fn text_vertices(&mut self, cmd: &UiTextCmd, vertices: &mut Vec<UiVertex>) -> u32 {
        let font_height = self.resolve_font_height(cmd.font);
        let Some(font) = self.fonts.by_height(font_height) else {
            return cmd.text.chars().count() as u32;
        };

        let key = text_cache_key(cmd, font_height);
        let cached = if let Some(cached) = self.text_cache.get(&key) {
            self.layout_cache_hits += 1;
            Arc::clone(cached)
        } else {
            self.layout_cache_misses += 1;
            let rich = styled_rich_text(cmd, &self.text_context);
            let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
            let options = LayoutOptions {
                max_width: if cmd.multiline || cmd.rect.width > 0 {
                    Some(cmd.rect.width.max(1) as f32)
                } else {
                    None
                },
                word_wrap: cmd.multiline,
                h_align: match cmd.h_align {
                    1 => HAlign::Center,
                    2 => HAlign::Right,
                    _ => HAlign::Left,
                },
                // `VAlign` của `jx2-text` chỉ có Top/Middle ⇒ tự canh dọc theo khung.
                v_align: VAlign::Top,
                box_height: Some(cmd.rect.height.max(0) as f32),
                row_space: cmd.row_space as f32,
                ellipsis: true,
                wrap_mode: WrapMode::Pixels,
                ..LayoutOptions::default()
            };
            let laid_out = layout(&rich, &measurer, &options);
            let value = Arc::new((rich, laid_out));
            if self.text_cache.len() >= MAX_TEXT_CACHE_ENTRIES {
                self.text_cache.clear();
            }
            self.text_cache.insert(key, Arc::clone(&value));
            value
        };
        let (rich, laid_out) = cached.as_ref();

        // Canh dọc: 0 = trên, 1 = giữa, 2 = dưới (theo chiều cao khung).
        let dy = match cmd.v_align {
            1 => ((cmd.rect.height as f32 - laid_out.height) / 2.0).max(0.0),
            2 => (cmd.rect.height as f32 - laid_out.height).max(0.0),
            _ => 0.0,
        };

        emit_text_vertices(
            &self.glyph_atlas,
            rich,
            laid_out,
            [cmd.rect.x as f32, cmd.rect.y as f32 + dy],
            font_height,
            |vertex| {
                vertices.push(UiVertex {
                    pos: vertex.pos,
                    uv: vertex.uv,
                    color: vertex.color,
                });
            },
        )
    }

    fn resolve_font_height(&self, requested: u16) -> u16 {
        if self.fonts.by_height(requested).is_some() {
            return requested;
        }
        // Cỡ gần nhất không lớn hơn; nếu không có thì cỡ nhỏ nhất.
        [12u16, 14, 16]
            .into_iter()
            .filter(|height| *height <= requested)
            .max()
            .or_else(|| [12u16, 14, 16].into_iter().min())
            .unwrap_or(12)
    }

    /// Dựng draw list thành vertex + batch, không submit.
    pub fn build_batches(&mut self, draw_list: &DrawList, atlas: &UiSpriteAtlas) -> PreparedDraw {
        let mut prepared = PreparedDraw::default();
        prepared.stats = self.build_batches_into(
            draw_list,
            atlas,
            &mut prepared.vertices,
            &mut prepared.batches,
        );
        prepared
    }

    fn build_batches_into(
        &mut self,
        draw_list: &DrawList,
        atlas: &UiSpriteAtlas,
        vertices: &mut Vec<UiVertex>,
        batches: &mut Vec<Batch>,
    ) -> RenderStats {
        vertices.clear();
        batches.clear();
        let mut stats = RenderStats::default();

        for item in &draw_list.items {
            match item {
                DrawItem::Quad(quad) => {
                    let Some(entry) = atlas.entry(quad.key) else {
                        stats.quads_missing += 1;
                        continue;
                    };
                    let scissor = clamp_scissor(quad.scissor, self.resolution);
                    if scissor.is_empty() {
                        stats.quads_missing += 1;
                        continue;
                    }
                    // Vùng nguồn con (`Jigsaw2 Segment`) ⇒ co UV theo tỉ lệ.
                    let uv = match quad.src {
                        Some(src) => sub_uv(entry.uv, src, entry.width, entry.height),
                        None => entry.uv,
                    };
                    let dst = quad_destination(quad, &entry);
                    let start = vertices.len() as u32;
                    push_sprite_quad(vertices, dst, uv, quad.tint);
                    let end = vertices.len() as u32;
                    extend_batch(batches, BatchSource::SpriteAtlas, scissor, start, end);
                    stats.quads_drawn += 1;
                }
                DrawItem::Text(cmd) => {
                    let scissor = clamp_scissor(cmd.scissor, self.resolution);
                    if scissor.is_empty() {
                        continue;
                    }
                    let start = vertices.len() as u32;
                    let missing = self.text_vertices(cmd, vertices);
                    let end = vertices.len() as u32;
                    stats.glyphs_missing += missing;
                    if end == start {
                        continue;
                    }
                    stats.texts_drawn += 1;
                    extend_batch(batches, BatchSource::GlyphAtlas, scissor, start, end);
                }
                DrawItem::ExternalQuad {
                    texture,
                    dst,
                    uv,
                    tint,
                    scissor,
                    ..
                } => {
                    if !self.external_bind_groups.contains_key(texture) {
                        stats.quads_missing += 1;
                        continue;
                    }
                    let scissor = clamp_scissor(*scissor, self.resolution);
                    if scissor.is_empty() || dst.is_empty() {
                        stats.quads_missing += 1;
                        continue;
                    }
                    let start = vertices.len() as u32;
                    push_sprite_quad(vertices, *dst, *uv, *tint);
                    let end = vertices.len() as u32;
                    extend_batch(
                        batches,
                        BatchSource::External(*texture),
                        scissor,
                        start,
                        end,
                    );
                    stats.quads_drawn += 1;
                }
                DrawItem::CooldownSweep(sweep) => {
                    let fan = cooldown_sweep_fan_points(sweep.dst, sweep.progress);
                    if fan.len() < 3 {
                        continue;
                    }
                    let scissor = clamp_scissor(sweep.scissor, self.resolution);
                    if scissor.is_empty() {
                        continue;
                    }
                    let Some(entry) = atlas.entry(SpriteKey::SOLID) else {
                        continue;
                    };
                    let uv = [
                        (entry.uv[0] + entry.uv[2]) * 0.5,
                        (entry.uv[1] + entry.uv[3]) * 0.5,
                    ];
                    let color = [
                        sweep.tint[0] as f32 / 255.0,
                        sweep.tint[1] as f32 / 255.0,
                        sweep.tint[2] as f32 / 255.0,
                        sweep.tint[3] as f32 / 255.0,
                    ];
                    let start = vertices.len() as u32;
                    for i in 1..(fan.len() - 1) {
                        for pos in [fan[0], fan[i], fan[i + 1]] {
                            vertices.push(UiVertex { pos, uv, color });
                        }
                    }
                    let end = vertices.len() as u32;
                    extend_batch(batches, BatchSource::SpriteAtlas, scissor, start, end);
                }
            }
        }

        stats.batches = batches.len();
        stats.vertices = vertices.len();
        stats
    }

    /// Stages vertex writes and records the UI render pass onto a caller-supplied
    /// `CommandEncoder` without submitting.
    ///
    /// `clear = Some(color)` clears `view` before drawing; `None` preserves existing contents (`LoadOp::Load`).
    #[allow(clippy::too_many_arguments)]
    pub fn record_draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        draw_list: &DrawList,
        atlas: &UiSpriteAtlas,
        clear: Option<wgpu::Color>,
    ) -> RenderStats {
        let mut vertices = std::mem::take(&mut self.scratch_vertices);
        let mut batches = std::mem::take(&mut self.scratch_batches);
        let mut stats = self.build_batches_into(draw_list, atlas, &mut vertices, &mut batches);

        if vertices.is_empty() {
            if let Some(color) = clear {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("jx2_ui_clear_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(color),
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
            self.scratch_vertices = vertices;
            self.scratch_batches = batches;
            return stats;
        }

        if vertices.len() > self.vertex_capacity {
            self.vertex_capacity = vertices.len().next_power_of_two();
            self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_ui_vertex_buffer"),
                size: (self.vertex_capacity * std::mem::size_of::<UiVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("jx2_ui_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match clear {
                            Some(color) => wgpu::LoadOp::Clear(color),
                            None => wgpu::LoadOp::Load,
                        },
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.uniform_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));

            let mut current_source: Option<BatchSource> = None;
            for batch in &batches {
                if current_source != Some(batch.source) {
                    let bind_group = match batch.source {
                        BatchSource::SpriteAtlas => &self.sprite_bind_group,
                        BatchSource::GlyphAtlas => &self.glyph_bind_group,
                        BatchSource::External(id) => match self.external_bind_groups.get(&id) {
                            Some(bg) => bg,
                            None => {
                                stats.quads_missing +=
                                    ((batch.end - batch.start) / 6).max(1) as usize;
                                continue;
                            }
                        },
                    };
                    pass.set_bind_group(1, bind_group, &[]);
                    current_source = Some(batch.source);
                }
                let scissor = batch.scissor;
                pass.set_scissor_rect(
                    scissor.x.max(0) as u32,
                    scissor.y.max(0) as u32,
                    scissor.width.max(0) as u32,
                    scissor.height.max(0) as u32,
                );
                pass.draw(batch.start..batch.end, 0..1);
            }
        }
        stats.batches = batches.len();
        stats.vertices = vertices.len();
        self.scratch_vertices = vertices;
        self.scratch_batches = batches;
        stats
    }

    /// Vẽ draw list lên `view`.
    ///
    /// `clear = Some(color)` xoá nền trước khi vẽ; `None` vẽ đè (Load).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        draw_list: &DrawList,
        atlas: &UiSpriteAtlas,
        clear: Option<wgpu::Color>,
    ) -> RenderStats {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_ui_encoder"),
        });
        let stats = self.record_draw(device, queue, &mut encoder, view, draw_list, atlas, clear);
        if stats.vertices > 0 || clear.is_some() {
            queue.submit(std::iter::once(encoder.finish()));
        }
        stats
    }
}

fn make_texture_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
    label: &str,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    make_texture_view_bind_group(device, layout, sampler, &view, label)
}

fn make_texture_view_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn upload_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    atlas: &UiSpriteAtlas,
) -> wgpu::Texture {
    let size = atlas.size().max(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_sprite_pixels(queue, &texture, atlas);
    texture
}

fn write_sprite_pixels(queue: &wgpu::Queue, texture: &wgpu::Texture, atlas: &UiSpriteAtlas) {
    let size = atlas.size();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        atlas.pixels(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
    );
}

fn write_sprite_subrect(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    atlas: &UiSpriteAtlas,
    rect: AtlasDirtyRect,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let size = atlas.size();
    debug_assert!(rect.x + rect.width <= size && rect.y + rect.height <= size);
    let stride = size as usize;
    let start_byte = ((rect.y as usize) * stride + (rect.x as usize)) * 4;
    let end_byte = start_byte + (((rect.height as usize - 1) * stride) + rect.width as usize) * 4;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: rect.x,
                y: rect.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        &atlas.pixels()[start_byte..end_byte],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(rect.height),
        },
        wgpu::Extent3d {
            width: rect.width,
            height: rect.height,
            depth_or_array_layers: 1,
        },
    );
}

fn upload_glyph_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    glyph_atlas: &GlyphAtlas,
) -> wgpu::Texture {
    let width = glyph_atlas.width().max(1);
    let height = glyph_atlas.height().max(1);
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
    for (index, alpha) in glyph_atlas.pixels().iter().enumerate() {
        let base = index * 4;
        pixels[base] = 255;
        pixels[base + 1] = 255;
        pixels[base + 2] = 255;
        pixels[base + 3] = *alpha;
    }

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("jx2_ui_glyph_atlas"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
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
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture
}

/// Co UV của khung đầy đủ theo một vùng nguồn con (px trong sprite).
fn sub_uv(full: [f32; 4], src: RectI, sprite_w: u32, sprite_h: u32) -> [f32; 4] {
    if sprite_w == 0 || sprite_h == 0 {
        return full;
    }
    let span_u = full[2] - full[0];
    let span_v = full[3] - full[1];
    let u0 = full[0] + span_u * (src.x as f32 / sprite_w as f32);
    let v0 = full[1] + span_v * (src.y as f32 / sprite_h as f32);
    let u1 = full[0] + span_u * ((src.x + src.width) as f32 / sprite_w as f32);
    let v1 = full[1] + span_v * ((src.y + src.height) as f32 / sprite_h as f32);
    [u0, v0, u1, v1]
}

fn extend_batch(
    batches: &mut Vec<Batch>,
    source: BatchSource,
    scissor: RectI,
    start: u32,
    end: u32,
) {
    if end <= start {
        return;
    }
    if let Some(last) = batches.last_mut() {
        if last.source == source && last.scissor == scissor && last.end == start {
            last.end = end;
            return;
        }
    }
    batches.push(Batch {
        source,
        scissor,
        start,
        end,
    });
}

/// Phân tích chữ của một lệnh vẽ thành [`RichText`] đã áp **màu widget** và **viền**.
///
/// Hàm thuần (không GPU, không font) nên kiểm thử được trực tiếp đúng thứ bug #2 làm
/// mất: màu theo trạng thái (`Color`/`OverColor`/`CheckedColor`/`DisableColor`) và
/// `BorderColor`/`OverBorderColor`.
///
/// - `cmd.color` trở thành `TextContext::default_color` ⇒ mọi span **không** có thẻ
///   `<color=...>` lấy màu này; span có thẻ giữ màu thẻ (đúng ưu tiên của bản gốc).
/// - `cmd.border` được gán vào `span.style.border` khi span chưa có viền riêng; nhờ
///   vậy `jx2-render` mới vẽ vòng viền 8 hướng.
pub fn styled_rich_text(cmd: &UiTextCmd, context: &TextContext) -> RichText {
    let mut context = context.clone();
    context.default_color = Rgba8::rgb(cmd.color[0], cmd.color[1], cmd.color[2]);
    let mut rich = RichText::parse(&cmd.text, &context);
    if let Some([r, g, b]) = cmd.border {
        let border = Rgba8::rgb(r, g, b);
        for span in &mut rich.spans {
            span.style.border.get_or_insert(border);
        }
    }
    rich
}

/// Khung đích của một quad sprite, xét cờ co giãn và khung đã cắt rìa.
///
/// Quy tắc đối chiếu `KWndImage::PaintWindow` (`z_unpacked.exe`
/// `VA 0x00691370..0x00691469`):
/// - `Strentch != 0` ⇒ `RU_T_IMAGE_STRETCH`: kéo theo `(Width, Height)` của widget.
///   Khi `Width == 0` hoặc `Height == 0`, `KWndImage::Init` tự điền kích thước gốc
///   của `.spr` vào trục đó (64 widget thật trong `ui.pak`).
/// - `Strentch == 0` ⇒ `RU_T_IMAGE`: vẽ **kích thước gốc** của khung tại `(abs_x,
///   abs_y)`, cộng bù `(offset_x, offset_y)` của phần đã cắt rìa trong suốt.
/// - `Jigsaw2` có `Segment` (`src.is_some()`) và quad đặc (`SOLID`) luôn dùng
///   nguyên `dst`: ép kích thước toàn bộ `.spr` sẽ làm hỏng khung `470×400`.
pub fn quad_destination(quad: &crate::render::draw_list::UiQuad, entry: &AtlasEntry) -> RectI {
    use crate::render::draw_list::SpriteKey;

    if quad.src.is_some() || quad.key == SpriteKey::SOLID {
        return quad.dst;
    }
    if quad.stretch {
        let width = if quad.dst.width == 0 {
            entry.width as i32
        } else {
            quad.dst.width
        };
        let height = if quad.dst.height == 0 {
            entry.height as i32
        } else {
            quad.dst.height
        };
        return RectI::new(quad.dst.x, quad.dst.y, width, height);
    }
    RectI::new(
        quad.dst.x.saturating_add(i32::from(entry.offset_x)),
        quad.dst.y.saturating_add(i32::from(entry.offset_y)),
        entry.width as i32,
        entry.height as i32,
    )
}

fn push_sprite_quad(vertices: &mut Vec<UiVertex>, dst: RectI, uv: [f32; 4], tint: [u8; 4]) {
    let x0 = dst.x as f32;
    let y0 = dst.y as f32;
    let x1 = (dst.x + dst.width) as f32;
    let y1 = (dst.y + dst.height) as f32;
    let color = [
        tint[0] as f32 / 255.0,
        tint[1] as f32 / 255.0,
        tint[2] as f32 / 255.0,
        tint[3] as f32 / 255.0,
    ];
    let corners = [
        ([x0, y0], [uv[0], uv[1]]),
        ([x1, y0], [uv[2], uv[1]]),
        ([x1, y1], [uv[2], uv[3]]),
        ([x0, y1], [uv[0], uv[3]]),
    ];
    for index in [0usize, 1, 2, 0, 2, 3] {
        vertices.push(UiVertex {
            pos: corners[index].0,
            uv: corners[index].1,
            color,
        });
    }
}

fn clamp_scissor(scissor: RectI, resolution: [f32; 2]) -> RectI {
    let max_w = resolution[0].max(1.0) as i32;
    let max_h = resolution[1].max(1.0) as i32;
    let x = scissor.x.clamp(0, max_w);
    let y = scissor.y.clamp(0, max_h);
    let right = (scissor.x + scissor.width).clamp(0, max_w);
    let bottom = (scissor.y + scissor.height).clamp(0, max_h);
    RectI::new(x, y, (right - x).max(0), (bottom - y).max(0))
}

fn text_cache_key(cmd: &UiTextCmd, font: u16) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cmd.text.hash(&mut hasher);
    font.hash(&mut hasher);
    cmd.rect.width.hash(&mut hasher);
    cmd.rect.height.hash(&mut hasher);
    cmd.h_align.hash(&mut hasher);
    cmd.v_align.hash(&mut hasher);
    cmd.multiline.hash(&mut hasher);
    cmd.row_space.hash(&mut hasher);
    // `color` và `border` đều là **đầu vào của giá trị được cache** (màu span và
    // `span.style.border`), nên phải nằm trong khoá: cùng một chuỗi ở hai màu khác
    // nhau (hover vs thường) không được trả nhầm kết quả.
    cmd.color.hash(&mut hasher);
    cmd.border.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::draw_list::SpriteKey;

    fn text_cmd(text: &str, color: [u8; 3], border: Option<[u8; 3]>) -> UiTextCmd {
        UiTextCmd {
            widget: crate::tree::WidgetId::new(1, 0),
            text: Arc::from(text),
            font: 12,
            color,
            border,
            rect: RectI::new(0, 0, 200, 20),
            h_align: 0,
            v_align: 0,
            multiline: false,
            row_space: 0,
            scissor: RectI::UNBOUNDED,
        }
    }

    #[test]
    fn text_color_reaches_every_span_without_inline_tag() {
        // Bug #2: trước đây renderer luôn dùng `TextContext::default()` (trắng) và
        // phớt lờ `cmd.color` ⇒ nhãn hover/checked/disable mất màu.
        let cmd = text_cmd("Mở", [255, 255, 0], None);
        let rich = styled_rich_text(&cmd, &TextContext::default());
        assert!(!rich.spans.is_empty());
        for span in &rich.spans {
            assert_eq!(
                span.style.color,
                Rgba8::rgb(255, 255, 0),
                "màu widget phải tới span dù span không có thẻ <color>"
            );
            assert_eq!(span.style.border, None, "không có BorderColor ⇒ không viền");
        }
    }

    #[test]
    fn border_color_becomes_span_border_so_gpu_draws_the_ring() {
        let cmd = text_cmd("Mở", [200, 200, 200], Some([0, 0, 0]));
        let rich = styled_rich_text(&cmd, &TextContext::default());
        assert_eq!(rich.spans[0].style.border, Some(Rgba8::rgb(0, 0, 0)));
        assert_eq!(rich.spans[0].style.color, Rgba8::rgb(200, 200, 200));
    }

    #[test]
    fn inline_color_tag_wins_over_widget_color() {
        let cmd = text_cmd("<color=red>đỏ<color>", [10, 20, 30], None);
        let rich = styled_rich_text(&cmd, &TextContext::default());
        let colored = rich
            .spans
            .iter()
            .find(|span| span.text.contains('đ'))
            .expect("span chứa chữ đỏ");
        assert_ne!(
            colored.style.color,
            Rgba8::rgb(10, 20, 30),
            "thẻ <color> phải thắng màu widget"
        );
    }

    #[test]
    fn cache_key_separates_colors_and_borders() {
        let base = text_cmd("OK", [255, 255, 255], None);
        let hover = text_cmd("OK", [255, 255, 0], None);
        let bordered = text_cmd("OK", [255, 255, 255], Some([0, 0, 0]));
        assert_ne!(
            text_cache_key(&base, 12),
            text_cache_key(&hover, 12),
            "đổi màu hover không được dùng lại cache màu thường"
        );
        assert_ne!(
            text_cache_key(&base, 12),
            text_cache_key(&bordered, 12),
            "đổi viền phải có entry cache riêng"
        );
        assert_eq!(
            text_cache_key(&base, 12),
            text_cache_key(&text_cmd("OK", [255, 255, 255], None), 12),
            "cùng đầu vào ⇒ cùng khoá"
        );
    }

    fn quad(
        dst: RectI,
        stretch: bool,
        src: Option<RectI>,
        key: SpriteKey,
    ) -> crate::render::UiQuad {
        crate::render::UiQuad {
            widget: crate::tree::WidgetId::new(1, 0),
            key,
            dst,
            tint: [255; 4],
            scissor: RectI::UNBOUNDED,
            stretch,
            src,
        }
    }

    fn entry(width: u32, height: u32, offset_x: i16, offset_y: i16) -> AtlasEntry {
        AtlasEntry {
            uv: [0.0, 0.0, 1.0, 1.0],
            width,
            height,
            offset_x,
            offset_y,
        }
    }

    #[test]
    fn unstretched_quad_uses_frame_size_and_trim_offset() {
        // Frame 20×14, lệch (5,3), đặt tại (100,200) ⇒ (105,203,20,14).
        let q = quad(
            RectI::new(100, 200, 100, 60),
            false,
            None,
            SpriteKey::from_path("a.spr", 0),
        );
        assert_eq!(
            quad_destination(&q, &entry(20, 14, 5, 3)),
            RectI::new(105, 203, 20, 14)
        );
    }

    #[test]
    fn jigsaw_segment_wins_over_frame_size() {
        let q = quad(
            RectI::new(0, 0, 470, 400),
            false,
            Some(RectI::new(30, 30, 480, 300)),
            SpriteKey::from_path("main.spr", 0),
        );
        assert_eq!(
            quad_destination(&q, &entry(525, 351, 0, 0)),
            RectI::new(0, 0, 470, 400),
            "Jigsaw2 phải giữ khung widget, không bị ép theo kích thước .spr"
        );
    }

    #[test]
    fn zero_size_widget_takes_natural_frame_size_when_stretched() {
        // `KWndImage::Init`: Width/Height = 0 ⇒ lấy kích thước gốc của .spr.
        let q = quad(
            RectI::new(40, 50, 0, 0),
            true,
            None,
            SpriteKey::from_path("z.spr", 0),
        );
        assert_eq!(
            quad_destination(&q, &entry(64, 32, 0, 0)),
            RectI::new(40, 50, 64, 32)
        );
        // Chỉ một trục bằng 0 ⇒ chỉ trục đó lấy kích thước gốc.
        let q = quad(
            RectI::new(40, 50, 80, 0),
            true,
            None,
            SpriteKey::from_path("z.spr", 0),
        );
        assert_eq!(
            quad_destination(&q, &entry(64, 32, 0, 0)),
            RectI::new(40, 50, 80, 32)
        );
    }

    #[test]
    fn stretched_quad_keeps_widget_rect_and_solid_keeps_dst() {
        let q = quad(
            RectI::new(10, 20, 80, 30),
            true,
            None,
            SpriteKey::from_path("b.spr", 0),
        );
        assert_eq!(
            quad_destination(&q, &entry(200, 200, 9, 9)),
            RectI::new(10, 20, 80, 30)
        );
        let solid = quad(RectI::new(5, 5, 1, 9), true, None, SpriteKey::SOLID);
        assert_eq!(
            quad_destination(&solid, &entry(1, 1, 0, 0)),
            RectI::new(5, 5, 1, 9)
        );
    }
}
