//! Renderer văn bản WGPU: atlas glyph `R8Unorm` + pipeline alpha-blend.
//!
//! Nhận [`RichText`] + [`TextLayout`] từ `jx2-text`, sinh quad cho từng glyph theo
//! style của span (màu, nền `<bclr>`, viền `<border>`, gạch chân URL) rồi vẽ trong một
//! draw call duy nhất.

use bytemuck::{Pod, Zeroable};
use jx2_text::{FallbackFont, FontSet, Rgba8, RichText, SystemFallbackFont, TextLayout, TextSpan};

use crate::context::GraphicsContext;
use crate::error::RenderError;
use crate::text::atlas::{build_glyph_atlas, GlyphAtlas};

/// Vertex cho một góc quad văn bản.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct GpuTextVertex {
    /// Vị trí pixel `[X, Y]`.
    pub pos: [f32; 2],
    /// UV trong atlas.
    pub uv: [f32; 2],
    /// Màu tint `[R, G, B, A]` (0..1).
    pub color: [f32; 4],
}

impl GpuTextVertex {
    /// Layout vertex cho pipeline.
    #[must_use]
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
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
        }
    }
}

/// Chuyển màu 8-bit sang `[f32; 4]`.
fn rgba(color: Rgba8) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    ]
}

#[allow(clippy::too_many_arguments)]
fn push_quad<F: FnMut(GpuTextVertex)>(
    emit: &mut F,
    origin: [f32; 2],
    width: f32,
    height: f32,
    uv: [f32; 4],
    color: [f32; 4],
) {
    let x0 = origin[0];
    let y0 = origin[1];
    let x1 = x0 + width;
    let y1 = y0 + height;

    let corners = [
        ([x0, y0], [uv[0], uv[1]]),
        ([x1, y0], [uv[2], uv[1]]),
        ([x1, y1], [uv[2], uv[3]]),
        ([x0, y1], [uv[0], uv[3]]),
    ];
    for index in [0usize, 1, 2, 0, 2, 3] {
        emit(GpuTextVertex {
            pos: corners[index].0,
            uv: corners[index].1,
            color,
        });
    }
}

/// Streams text vertices for `rich` + `layout` into `emit` without allocating a temporary buffer.
///
/// Returns the number of glyphs skipped because they were absent from `atlas` (whitespace is not counted).
pub fn emit_text_vertices<F: FnMut(GpuTextVertex)>(
    atlas: &GlyphAtlas,
    rich: &RichText,
    layout: &TextLayout,
    origin: [f32; 2],
    font_height: u16,
    mut emit: F,
) -> u32 {
    let mut missing = 0u32;
    let white_uv = atlas.white_uv();
    let pad = jx2_text::rich_text::KEY_HINT_PADDING;

    let default_span = TextSpan {
        text: String::new(),
        style: jx2_text::TextStyle::new(Rgba8::WHITE),
        kind: jx2_text::SpanKind::Text,
        clickable: false,
    };

    for line in &layout.lines {
        let glyphs = &line.glyphs;
        let mut index = 0usize;

        while index < glyphs.len() {
            let span = rich
                .spans
                .get(glyphs[index].span_index)
                .unwrap_or(&default_span);

            if matches!(span.kind, jx2_text::SpanKind::KeyHint { .. }) {
                let span_index = glyphs[index].span_index;
                let mut end = index + 1;
                while end < glyphs.len() && glyphs[end].span_index == span_index {
                    end += 1;
                }

                // Khung "key cap" bao trọn cụm nhãn.
                let last = &glyphs[end - 1];
                if let Some(last_slot) = glyph_slot(atlas, font_height, last.code) {
                    let x0 = origin[0] + glyphs[index].x - pad;
                    let x1 = origin[0] + last.x + last_slot.advance + pad;
                    let y0 = origin[1] + line.y - pad;
                    let cap_height = f32::from(font_height) + pad * 2.0;
                    let width = (x1 - x0).max(1.0);

                    if let Some(background) = span.style.background {
                        push_quad(
                            &mut emit,
                            [x0, y0],
                            width,
                            cap_height,
                            white_uv,
                            rgba(background),
                        );
                    }
                    if let Some(border) = span.style.border {
                        let color = rgba(border);
                        push_quad(&mut emit, [x0, y0], width, 1.0, white_uv, color);
                        push_quad(
                            &mut emit,
                            [x0, y0 + cap_height - 1.0],
                            width,
                            1.0,
                            white_uv,
                            color,
                        );
                        push_quad(&mut emit, [x0, y0], 1.0, cap_height, white_uv, color);
                        push_quad(&mut emit, [x1 - 1.0, y0], 1.0, cap_height, white_uv, color);
                    }
                }

                for glyph in &glyphs[index..end] {
                    emit_glyph(
                        &mut emit,
                        atlas,
                        rich,
                        &default_span,
                        glyph,
                        line,
                        origin,
                        font_height,
                        white_uv,
                        &mut missing,
                        true,
                    );
                }
                index = end;
                continue;
            }

            emit_glyph(
                &mut emit,
                atlas,
                rich,
                &default_span,
                &glyphs[index],
                line,
                origin,
                font_height,
                white_uv,
                &mut missing,
                false,
            );
            index += 1;
        }
    }

    missing
}

/// Streams text vertices for `rich` + `layout` into `emit`, caching missing Unicode glyphs
/// into `atlas` via `fallback` on first use.
///
/// Returns the number of glyphs skipped because neither `atlas` nor `fallback` provided a slot
/// (whitespace is not counted).
pub fn emit_text_vertices_with_fallback<F: FnMut(GpuTextVertex)>(
    atlas: &mut GlyphAtlas,
    rich: &RichText,
    layout: &TextLayout,
    origin: [f32; 2],
    font_height: u16,
    fallback: &dyn FallbackFont,
    mut emit: F,
) -> u32 {
    let mut missing = 0u32;
    let white_uv = atlas.white_uv();
    let pad = jx2_text::rich_text::KEY_HINT_PADDING;

    let default_span = TextSpan {
        text: String::new(),
        style: jx2_text::TextStyle::new(Rgba8::WHITE),
        kind: jx2_text::SpanKind::Text,
        clickable: false,
    };

    for line in &layout.lines {
        let glyphs = &line.glyphs;
        let mut index = 0usize;

        while index < glyphs.len() {
            let span = rich
                .spans
                .get(glyphs[index].span_index)
                .unwrap_or(&default_span);

            if matches!(span.kind, jx2_text::SpanKind::KeyHint { .. }) {
                let span_index = glyphs[index].span_index;
                let mut end = index + 1;
                while end < glyphs.len() && glyphs[end].span_index == span_index {
                    end += 1;
                }

                let last = &glyphs[end - 1];
                if let Some((last_slot, _)) =
                    resolve_glyph_slot_with_fallback(atlas, font_height, last.code, fallback)
                {
                    let x0 = origin[0] + glyphs[index].x - pad;
                    let x1 = origin[0] + last.x + last_slot.advance + pad;
                    let y0 = origin[1] + line.y - pad;
                    let cap_height = f32::from(font_height) + pad * 2.0;
                    let width = (x1 - x0).max(1.0);

                    if let Some(background) = span.style.background {
                        push_quad(
                            &mut emit,
                            [x0, y0],
                            width,
                            cap_height,
                            white_uv,
                            rgba(background),
                        );
                    }
                    if let Some(border) = span.style.border {
                        let color = rgba(border);
                        push_quad(&mut emit, [x0, y0], width, 1.0, white_uv, color);
                        push_quad(
                            &mut emit,
                            [x0, y0 + cap_height - 1.0],
                            width,
                            1.0,
                            white_uv,
                            color,
                        );
                        push_quad(&mut emit, [x0, y0], 1.0, cap_height, white_uv, color);
                        push_quad(&mut emit, [x1 - 1.0, y0], 1.0, cap_height, white_uv, color);
                    }
                }

                for glyph in &glyphs[index..end] {
                    emit_glyph_with_fallback(
                        &mut emit,
                        atlas,
                        rich,
                        &default_span,
                        glyph,
                        line,
                        origin,
                        font_height,
                        white_uv,
                        fallback,
                        &mut missing,
                        true,
                    );
                }
                index = end;
                continue;
            }

            emit_glyph_with_fallback(
                &mut emit,
                atlas,
                rich,
                &default_span,
                &glyphs[index],
                line,
                origin,
                font_height,
                white_uv,
                fallback,
                &mut missing,
                false,
            );
            index += 1;
        }
    }

    missing
}

/// Builds text vertices for `rich` + `layout`, dynamically caching missing Unicode glyphs
/// into `atlas` via `fallback`.
#[must_use]
pub fn build_text_vertices_with_fallback(
    atlas: &mut GlyphAtlas,
    rich: &RichText,
    layout: &TextLayout,
    origin: [f32; 2],
    font_height: u16,
    fallback: &dyn FallbackFont,
) -> (Vec<GpuTextVertex>, u32) {
    let mut vertices = Vec::new();
    let missing = emit_text_vertices_with_fallback(
        atlas,
        rich,
        layout,
        origin,
        font_height,
        fallback,
        |vertex| {
            vertices.push(vertex);
        },
    );
    (vertices, missing)
}

/// Sinh danh sách vertex cho `rich` + `layout`.
///
/// `origin` là góc trên-trái của khối văn bản (pixel). Trả kèm số glyph bị bỏ vì
/// không có trong atlas (chữ Hán, glyph blank). Khoảng trắng không tính là thiếu.
///
/// Các span `KeyHint` (`<F3>`, `<PageUp>`…) được vẽ thêm **nền + viền 1 px** quanh
/// cả cụm nhãn (hình "key cap"), dùng [`jx2_text::rich_text::KEY_HINT_PADDING`].
#[must_use]
pub fn build_text_vertices(
    atlas: &GlyphAtlas,
    rich: &RichText,
    layout: &TextLayout,
    origin: [f32; 2],
    font_height: u16,
) -> (Vec<GpuTextVertex>, u32) {
    let mut vertices = Vec::new();
    let missing = emit_text_vertices(atlas, rich, layout, origin, font_height, |vertex| {
        vertices.push(vertex);
    });
    (vertices, missing)
}

/// Tra slot atlas cho codepoint (đi qua bảng TCVN3); `None` nếu thiếu glyph.
fn glyph_slot(atlas: &GlyphAtlas, font_height: u16, code: u32) -> Option<crate::text::GlyphSlot> {
    let ch = char::from_u32(code)?;
    if ch.is_whitespace() {
        return None;
    }
    let byte = jx2_text::char_to_tcvn3(ch)?;
    atlas.slot(font_height, u16::from(byte))
}

fn resolve_glyph_slot_with_fallback(
    atlas: &mut GlyphAtlas,
    font_height: u16,
    code: u32,
    fallback: &dyn FallbackFont,
) -> Option<(crate::text::GlyphSlot, Option<u16>)> {
    let ch = char::from_u32(code)?;
    if ch.is_whitespace() {
        return None;
    }
    if let Some(byte) = jx2_text::char_to_tcvn3(ch) {
        let key_code = u16::from(byte);
        if let Some(slot) = atlas.slot(font_height, key_code) {
            return Some((slot, Some(key_code)));
        }
    }
    let slot = atlas.ensure_fallback_glyph(font_height, code, fallback)?;
    Some((slot, None))
}

#[allow(clippy::too_many_arguments)]
fn emit_glyph_with_fallback<F: FnMut(GpuTextVertex)>(
    emit: &mut F,
    atlas: &mut GlyphAtlas,
    rich: &RichText,
    default_span: &TextSpan,
    glyph: &jx2_text::LaidOutGlyph,
    line: &jx2_text::LayoutLine,
    origin: [f32; 2],
    font_height: u16,
    white_uv: [f32; 4],
    fallback: &dyn FallbackFont,
    missing: &mut u32,
    ignore_decorations: bool,
) {
    let Some(ch) = char::from_u32(glyph.code) else {
        *missing += 1;
        return;
    };
    if ch.is_whitespace() {
        return;
    }
    let Some((slot, tcvn3_code)) =
        resolve_glyph_slot_with_fallback(atlas, font_height, glyph.code, fallback)
    else {
        *missing += 1;
        return;
    };
    let ring_uv = tcvn3_code
        .and_then(|code| atlas.ring_slot(font_height, code))
        .map(|ring| ring.uv);
    let span = rich.spans.get(glyph.span_index).unwrap_or(default_span);
    let style = &span.style;

    let base = [origin[0] + glyph.x, origin[1] + line.y];
    let width = slot.width as f32;
    let height = slot.height as f32;

    if !ignore_decorations {
        if let Some(background) = style.background {
            push_quad(emit, base, width, height, white_uv, rgba(background));
        }

        if let Some(border) = style.border {
            if let Some(ring_uv) = ring_uv {
                push_quad(emit, base, width, height, ring_uv, rgba(border));
            }
        }
    }

    push_quad(emit, base, width, height, slot.uv, rgba(style.color));

    if style.underlined {
        push_quad(
            emit,
            [base[0], base[1] + height - 1.0],
            slot.advance.max(1.0),
            1.0,
            white_uv,
            rgba(style.color),
        );
    }
}

/// Phát quad cho một glyph (nền `<bclr>`, viền `<border>`, glyph, gạch chân URL).
#[allow(clippy::too_many_arguments)]
fn emit_glyph<F: FnMut(GpuTextVertex)>(
    emit: &mut F,
    atlas: &GlyphAtlas,
    rich: &RichText,
    default_span: &TextSpan,
    glyph: &jx2_text::LaidOutGlyph,
    line: &jx2_text::LayoutLine,
    origin: [f32; 2],
    font_height: u16,
    white_uv: [f32; 4],
    missing: &mut u32,
    ignore_decorations: bool,
) {
    let Some(ch) = char::from_u32(glyph.code) else {
        *missing += 1;
        return;
    };
    if ch.is_whitespace() {
        return;
    }
    let Some(byte) = jx2_text::char_to_tcvn3(ch) else {
        *missing += 1;
        return;
    };
    let Some(slot) = atlas.slot(font_height, u16::from(byte)) else {
        *missing += 1;
        return;
    };
    let span = rich.spans.get(glyph.span_index).unwrap_or(default_span);
    let style = &span.style;

    let base = [origin[0] + glyph.x, origin[1] + line.y];
    let width = slot.width as f32;
    let height = slot.height as f32;

    // Nền `<bclr>` (quad đặc từ pixel trắng). Trong "key cap", nền/viền đã được vẽ
    // một lần cho cả cụm nên bỏ qua ở từng glyph để không vẽ chồng.
    if !ignore_decorations {
        if let Some(background) = style.background {
            push_quad(emit, base, width, height, white_uv, rgba(background));
        }

        // Viền `<border>`: dùng bitmap ring đã tính sẵn trong atlas (chỉ pixel
        // ngoài nét chữ, không đổ đặc cả ô).
        if let Some(border) = style.border {
            if let Some(ring) = atlas.ring_slot(font_height, u16::from(byte)) {
                push_quad(emit, base, width, height, ring.uv, rgba(border));
            }
        }
    }

    push_quad(emit, base, width, height, slot.uv, rgba(style.color));

    // Gạch chân URL.
    if style.underlined {
        push_quad(
            emit,
            [base[0], base[1] + height - 1.0],
            slot.advance.max(1.0),
            1.0,
            white_uv,
            rgba(style.color),
        );
    }
}

/// Renderer văn bản: giữ atlas + pipeline + buffer vertex.
pub struct TextRenderer {
    atlas: GlyphAtlas,
    atlas_texture: wgpu::Texture,
    fallback: Box<dyn FallbackFont>,
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    texture_bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    resolution: [f32; 2],
}

fn upload_atlas_texture(queue: &wgpu::Queue, texture: &wgpu::Texture, atlas: &GlyphAtlas) {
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
            bytes_per_row: Some(atlas.width()),
            rows_per_image: Some(atlas.height()),
        },
        wgpu::Extent3d {
            width: atlas.width(),
            height: atlas.height(),
            depth_or_array_layers: 1,
        },
    );
}

impl TextRenderer {
    /// Nạp font từ `FontSet`, đóng gói atlas và tạo pipeline.
    ///
    /// # Lỗi
    ///
    /// Trả [`RenderError::AtlasFull`] nếu atlas không đủ chỗ, hoặc
    /// [`RenderError::TextFont`] khi giải mã font hỏng.
    pub fn new(context: &GraphicsContext, fonts: &FontSet) -> Result<Self, RenderError> {
        let atlas = build_glyph_atlas(fonts)?;
        Self::with_atlas(
            &context.device,
            &context.queue,
            context.texture_format,
            atlas,
            context.viewport_size,
        )
    }

    /// Tạo renderer với atlas có sẵn (dùng cho test/headless).
    ///
    /// # Lỗi
    ///
    /// Trả [`RenderError::TextPipeline`] nếu không tạo được tài nguyên GPU.
    pub fn with_atlas(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        atlas: GlyphAtlas,
        viewport_size: (u32, u32),
    ) -> Result<Self, RenderError> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_text_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/text.wgsl").into()),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_text_uniforms"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_text_uniform_layout"),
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
            label: Some("jx2_text_uniform_bind_group"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_text_texture_layout"),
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

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jx2_text_atlas_texture"),
            size: wgpu::Extent3d {
                width: atlas.width(),
                height: atlas.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        upload_atlas_texture(queue, &texture, &atlas);

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_text_atlas_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("jx2_text_texture_bind_group"),
            layout: &texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jx2_text_pipeline_layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("jx2_text_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(GpuTextVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let vertex_capacity = 4096;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_text_vertex_buffer"),
            size: (vertex_capacity * std::mem::size_of::<GpuTextVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let renderer = Self {
            atlas,
            atlas_texture: texture,
            fallback: SystemFallbackFont::default_or_none(),
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            texture_bind_group,
            vertex_buffer,
            vertex_capacity,
            resolution: [viewport_size.0.max(1) as f32, viewport_size.1.max(1) as f32],
        };
        renderer.update_resolution(queue);
        Ok(renderer)
    }

    /// Replaces the Unicode fallback font (builder form).
    #[must_use]
    pub fn with_fallback(mut self, fallback: Box<dyn FallbackFont>) -> Self {
        self.fallback = fallback;
        self
    }

    /// Replaces the Unicode fallback font in place.
    pub fn set_fallback(&mut self, fallback: Box<dyn FallbackFont>) {
        self.fallback = fallback;
    }

    /// Atlas đang dùng.
    #[must_use]
    pub fn atlas(&self) -> &GlyphAtlas {
        &self.atlas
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

    /// Sinh vertex cho văn bản (không upload).
    #[must_use]
    pub fn vertices(
        &self,
        rich: &RichText,
        layout: &TextLayout,
        origin: [f32; 2],
        font_height: u16,
    ) -> (Vec<GpuTextVertex>, u32) {
        build_text_vertices(&self.atlas, rich, layout, origin, font_height)
    }

    /// Vẽ văn bản vào `view` (giữ nguyên nội dung cũ — `LoadOp::Load`).
    ///
    /// Trả về số glyph bị bỏ vì thiếu trong atlas.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        rich: &RichText,
        layout: &TextLayout,
        origin: [f32; 2],
        font_height: u16,
    ) -> u32 {
        let (vertices, missing) = build_text_vertices_with_fallback(
            &mut self.atlas,
            rich,
            layout,
            origin,
            font_height,
            self.fallback.as_ref(),
        );
        if self.atlas.take_fallback_dirty() {
            upload_atlas_texture(queue, &self.atlas_texture, &self.atlas);
        }
        if vertices.is_empty() {
            return missing;
        }

        if vertices.len() > self.vertex_capacity {
            self.vertex_capacity = vertices.len().next_power_of_two();
            self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_text_vertex_buffer"),
                size: (self.vertex_capacity * std::mem::size_of::<GpuTextVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_text_draw_encoder"),
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_text_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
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
        pass.set_bind_group(1, &self.texture_bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.draw(0..vertices.len() as u32, 0..1);
        drop(pass);

        queue.submit(std::iter::once(encoder.finish()));

        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_text::{
        layout, AdvanceMode, AsfAlphaMode, AsfFont, AsfMeasurer, GlyphBitmap, LayoutOptions,
        TextContext,
    };

    struct VietnameseFallback;

    impl FallbackFont for VietnameseFallback {
        fn glyph(&self, code: u32) -> Option<GlyphBitmap> {
            (code == u32::from('ệ')).then(|| GlyphBitmap {
                width: 2,
                height: 2,
                alpha: vec![255; 4],
                border: Vec::new(),
            })
        }

        fn advance(&self, _code: u32) -> Option<f32> {
            None
        }

        fn name(&self) -> &str {
            "Vietnamese test fallback"
        }
    }

    #[test]
    fn emit_text_vertices_uses_fallback_for_missing_tcvn3_glyph() {
        const FONT_HEIGHT: u16 = 12;
        let tcvn3 = jx2_text::char_to_tcvn3('ệ').expect("Vietnamese TCVN3 byte");
        let glyph_count = u32::from(tcvn3) + 1;
        let mut asf = Vec::from(*b"ASF\0");
        asf.extend_from_slice(&0u32.to_le_bytes());
        asf.extend_from_slice(&glyph_count.to_le_bytes());
        asf.extend_from_slice(&FONT_HEIGHT.to_le_bytes());
        asf.extend_from_slice(&FONT_HEIGHT.to_le_bytes());
        asf.resize(asf.len() + glyph_count as usize * 4, 0);
        let fonts = FontSet::from_fonts(vec![AsfFont::parse(&asf, AsfAlphaMode::Exact).unwrap()]);
        let font = fonts.by_height(FONT_HEIGHT).unwrap();
        let mut atlas = build_glyph_atlas(&fonts).unwrap();
        assert!(atlas.slot(FONT_HEIGHT, u16::from(tcvn3)).is_none());

        let rich = RichText::parse("ệ", &TextContext::default());
        let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
        let laid_out = layout(&rich, &measurer, &LayoutOptions::default());
        let mut vertices = Vec::new();
        let missing = emit_text_vertices_with_fallback(
            &mut atlas,
            &rich,
            &laid_out,
            [0.0, 0.0],
            FONT_HEIGHT,
            &VietnameseFallback,
            |vertex| vertices.push(vertex),
        );

        assert_eq!(missing, 0);
        assert_eq!(vertices.len(), 6);
        assert!(atlas.take_fallback_dirty());
    }
}
