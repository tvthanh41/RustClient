//! Kiểm thử atlas glyph, sinh vertex và render headless (Task-08-06).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use jx2_render::text::{
    build_glyph_atlas, build_text_vertices, build_text_vertices_with_fallback, GlyphAtlas,
    TextRenderer,
};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{
    layout, AdvanceMode, AsfAlphaMode, AsfMeasurer, FallbackFont, FontSet, GlyphBitmap,
    LayoutOptions, Rgba8, RichText, TextContext, TextMeasurer,
};

fn client_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        let dir = PathBuf::from(dir);
        if dir.exists() {
            return Some(dir);
        }
    }
    let default = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    default.exists().then_some(default)
}

fn load_fonts() -> Option<FontSet> {
    let dir = client_data_dir()?;
    FontSet::load_from_dir(&dir, AsfAlphaMode::Exact).ok()
}

fn parse_rich(text: &str) -> RichText {
    RichText::parse(text, &TextContext::default())
}

fn layout_for<'a>(
    rich: &RichText,
    fonts: &'a FontSet,
    height: u16,
) -> (jx2_text::TextLayout, AsfMeasurer<'a>) {
    let font = fonts.by_height(height).expect("font");
    let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
    let laid_out = layout(rich, &measurer, &LayoutOptions::default());
    (laid_out, measurer)
}

// ---------------------------------------------------------------------------
// Atlas
// ---------------------------------------------------------------------------

#[test]
fn ac1_atlas_contains_all_glyphs_without_overlap() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    assert_eq!(atlas.width(), 1024);
    assert_eq!(atlas.height(), 1024);
    assert_eq!(atlas.len(), 1158, "386 glyph × 3 font");
    assert_eq!(atlas.ring_len(), 1158, "mỗi glyph có một ô viền 1 px");

    // Pixel trắng ở (0,0)
    assert_eq!(atlas.pixel(0, 0), Some(255));
    let white_uv = atlas.white_uv();
    assert!(white_uv[0] > 0.0 && white_uv[0] < 1.0);

    // Không chồng lấn giữa các ô glyph
    let mut coverage = vec![0u8; (atlas.width() * atlas.height()) as usize];
    for font in fonts.fonts() {
        let height = font.header().cell_height;
        for code in 0..512u16 {
            for slot in [atlas.slot(height, code), atlas.ring_slot(height, code)]
                .into_iter()
                .flatten()
            {
                assert!(slot.uv[0] < slot.uv[2] && slot.uv[1] < slot.uv[3]);
                assert!((0.0..=1.0).contains(&slot.uv[0]) && (0.0..=1.0).contains(&slot.uv[3]));
                for y in slot.y..slot.y + slot.height {
                    for x in slot.x..slot.x + slot.width {
                        let index = (y * atlas.width() + x) as usize;
                        coverage[index] += 1;
                        assert_eq!(
                            coverage[index], 1,
                            "ô glyph chồng lấn tại ({x},{y}) font {height} code 0x{code:02X}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ac2_atlas_pixels_match_glyph_bitmaps() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    for height in [12u16, 14, 16] {
        let font = fonts.by_height(height).expect("font");
        for code in [b'A' as u16, b'g' as u16, 0xA9, 0xD6, 0xE2] {
            let bitmap = font.glyph(code).expect("giải mã").expect("có glyph");
            let slot = atlas.slot(height, code).expect("có slot");
            assert_eq!(slot.width, bitmap.width as u32);
            assert_eq!(slot.height, bitmap.height as u32);

            for row in 0..bitmap.height as u32 {
                for col in 0..bitmap.width as u32 {
                    let expected = bitmap.alpha[(row * bitmap.width as u32 + col) as usize];
                    let actual = atlas
                        .pixel(slot.x + col, slot.y + row)
                        .expect("pixel trong atlas");
                    assert_eq!(
                        actual, expected,
                        "pixel lệch: font {height} code 0x{code:02X} ({col},{row})"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Vertex
// ---------------------------------------------------------------------------

#[test]
fn ac3_vertices_follow_span_style() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");
    let rich = parse_rich("<color=Red>A</color>B");
    let (laid_out, _measurer) = layout_for(&rich, &fonts, 16);

    let (vertices, missing) = build_text_vertices(&atlas, &rich, &laid_out, [0.0, 0.0], 16);
    assert_eq!(missing, 0);
    assert_eq!(vertices.len(), 2 * 6, "2 glyph × 6 vertex");

    // 6 vertex đầu là 'A' màu đỏ
    for vertex in &vertices[..6] {
        assert!((vertex.color[0] - 1.0).abs() < 0.01, "đỏ");
        assert!(vertex.color[1] < 0.01 && vertex.color[2] < 0.01);
    }
    // 6 vertex sau là 'B' màu trắng
    for vertex in &vertices[6..] {
        assert!(vertex.color.iter().take(3).all(|c| (*c - 1.0).abs() < 0.01));
    }

    // Vị trí: glyph thứ hai lệch theo advance của 'A'
    let a_advance = vertices[6].pos[0] - vertices[0].pos[0];
    assert!((5.0..=16.0).contains(&a_advance), "advance A = {a_advance}");
}

#[test]
fn ac4_cjk_and_whitespace_missing_accounting() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    // CJK: không có glyph → missing = 3, không sinh vertex
    let rich = parse_rich("第三版");
    let (laid_out, _measurer) = layout_for(&rich, &fonts, 16);
    let (vertices, missing) = build_text_vertices(&atlas, &rich, &laid_out, [0.0, 0.0], 16);
    assert_eq!(missing, 3);
    assert!(vertices.is_empty());

    // Khoảng trắng không tính missing
    let rich = parse_rich("A B");
    let (laid_out, _measurer) = layout_for(&rich, &fonts, 16);
    let (vertices, missing) = build_text_vertices(&atlas, &rich, &laid_out, [0.0, 0.0], 16);
    assert_eq!(missing, 0);
    assert_eq!(vertices.len(), 2 * 6);
}

#[test]
fn ac5_background_border_underline_extra_quads() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    let plain = parse_rich("A");
    let (laid_plain, _m) = layout_for(&plain, &fonts, 16);
    let (plain_vertices, _) = build_text_vertices(&atlas, &plain, &laid_plain, [0.0, 0.0], 16);

    let decorated =
        parse_rich("<bclr=Blue3><border=255,0,0><URL=www.xoyo.com>A</URL></border></bclr>");
    let (laid_dec, _m) = layout_for(&decorated, &fonts, 16);
    let (dec_vertices, _) = build_text_vertices(&atlas, &decorated, &laid_dec, [0.0, 0.0], 16);

    // 1 nền (quad đặc) + 1 viền (bitmap ring) + 1 glyph + 1 gạch chân = 4 quad
    assert_eq!(dec_vertices.len(), 4 * 6);
    assert!(dec_vertices.len() > plain_vertices.len());
    let _ = Rgba8::WHITE;
}

// ---------------------------------------------------------------------------
// Render headless
// ---------------------------------------------------------------------------

struct HeadlessRender {
    rgba: Vec<u8>,
    width: u32,
    height: u32,
}

fn render_text_headless(text: &str) -> Option<HeadlessRender> {
    let fonts = load_fonts()?;
    let width = 320u32;
    let height = 96u32;
    let context = GraphicsContext::new_headless(width, height, RenderConfig::default()).ok()?;
    let mut renderer = TextRenderer::new(&context, &fonts).expect("renderer");

    let rich = parse_rich(text);
    let (laid_out, _measurer) = layout_for(&rich, &fonts, 16);
    let view = context.offscreen_view.as_ref().expect("view");

    let mut encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test_clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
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
    context.queue().submit(std::iter::once(encoder.finish()));

    renderer.draw(
        context.device(),
        context.queue(),
        view,
        &rich,
        &laid_out,
        [8.0, 8.0],
        16,
    );

    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("test_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().expect("texture"),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit(std::iter::once(copy.finish()));

    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    context.instance.poll_all(true);
    rx.recv().ok()?.ok()?;

    let data = slice.get_mapped_range().ok()?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        rgba.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();

    Some(HeadlessRender {
        rgba,
        width,
        height,
    })
}

#[test]
#[allow(clippy::chunks_exact_to_as_chunks)]
fn ac6_render_headless_produces_expected_pixels() {
    let Some(rendered) = render_text_headless("<color=Red>HHHH</color>") else {
        return;
    };

    let mut red_pixels = 0usize;
    let mut lit_pixels = 0usize;
    for pixel in rendered.rgba.chunks_exact(4) {
        let (r, g, b) = (pixel[0], pixel[1], pixel[2]);
        if r > 200 && g < 100 && b < 100 {
            red_pixels += 1;
        }
        if r > 10 || g > 10 || b > 10 {
            lit_pixels += 1;
        }
    }
    assert!(lit_pixels > 20, "phải có pixel chữ được vẽ ({lit_pixels})");
    assert!(red_pixels > 10, "chữ đỏ phải cho pixel đỏ ({red_pixels})");

    // Ghi ảnh bằng chứng vào `target/` ở gốc workspace (không commit).
    let target_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    {
        let _ = std::fs::create_dir_all(&target_dir);
        let path = target_dir.join("text_render_test.png");
        let file = std::fs::File::create(&path).expect("tạo png");
        let writer = std::io::BufWriter::new(file);
        let mut encoder = png::Encoder::new(writer, rendered.width, rendered.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut png_writer = encoder.write_header().expect("png header");
        png_writer
            .write_image_data(&rendered.rgba)
            .expect("png data");
        println!("Ảnh bằng chứng: {}", path.display());
    }
}

#[test]
#[allow(clippy::chunks_exact_to_as_chunks)]
fn ac7_render_no_text_leaves_background() {
    let Some(rendered) = render_text_headless("<color=Gold>   </color>") else {
        return;
    };
    let lit = rendered
        .rgba
        .chunks_exact(4)
        .filter(|p| p[0] > 10 || p[1] > 10 || p[2] > 10)
        .count();
    assert_eq!(lit, 0, "không có glyph nào được vẽ");
}

#[test]
fn ac8_atlas_is_used_with_font_height_key() {
    let Some(fonts) = load_fonts() else { return };
    let atlas: GlyphAtlas = build_glyph_atlas(&fonts).expect("atlas");

    // Cùng mã ký tự nhưng khác cỡ font → slot khác nhau
    let small = atlas.slot(12, b'A' as u16).expect("slot 12");
    let large = atlas.slot(16, b'A' as u16).expect("slot 16");
    assert_ne!((small.x, small.y), (large.x, large.y));
    assert_eq!(small.width, 12);
    assert_eq!(large.width, 16);
    assert!(small.advance < large.advance);
}

#[test]
fn ac9_key_hint_draws_key_cap() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    let rich = parse_rich("A<F3>B");
    let (laid_out, _m) = layout_for(&rich, &fonts, 16);
    let (vertices, missing) = build_text_vertices(&atlas, &rich, &laid_out, [0.0, 0.0], 16);

    assert_eq!(missing, 0);
    assert_eq!(
        laid_out.plain_text(),
        "AF3B",
        "nhãn phím phải nằm trong text"
    );

    // A (1 quad) + key cap [nền 1 + viền 4 + glyph 'F' + glyph '3'] + B (1 quad)
    assert_eq!(vertices.len(), 9 * 6, "9 quad cho A + key cap + B");

    // Có màu nền key cap (45,48,60) trong danh sách vertex
    let cap_bg = [45.0 / 255.0, 48.0 / 255.0, 60.0 / 255.0, 1.0];
    assert!(
        vertices.iter().any(|v| {
            (v.color[0] - cap_bg[0]).abs() < 0.001
                && (v.color[1] - cap_bg[1]).abs() < 0.001
                && (v.color[2] - cap_bg[2]).abs() < 0.001
        }),
        "phải có quad nền key cap"
    );

    // Layout rộng hơn khi có nhãn phím
    let without = parse_rich("AB");
    let (laid_without, _m) = layout_for(&without, &fonts, 16);
    assert!(laid_out.width > laid_without.width + 8.0);
}

#[test]
fn ring_atlas_uses_baked_border_disjoint_from_foreground() {
    let Some(fonts) = load_fonts() else { return };
    let atlas = build_glyph_atlas(&fonts).expect("dựng atlas");

    for height in [12u16, 14, 16] {
        let font = fonts.by_height(height).expect("font");
        for code in [b'A' as u16, b'g' as u16, b'0' as u16, 0xA9, 0xD6, 0xE2] {
            let bitmap = font.glyph(code).expect("giải mã").expect("có glyph");
            let fg_slot = atlas.slot(height, code).expect("có fg slot");
            let ring_slot = atlas.ring_slot(height, code).expect("có ring slot");
            assert_eq!(ring_slot.width, bitmap.width as u32);
            assert_eq!(ring_slot.height, bitmap.height as u32);

            let mut border_pixels = 0usize;
            for row in 0..bitmap.height as u32 {
                for col in 0..bitmap.width as u32 {
                    let idx = (row * bitmap.width as u32 + col) as usize;
                    let fg_px = atlas
                        .pixel(fg_slot.x + col, fg_slot.y + row)
                        .expect("fg pixel");
                    let ring_px = atlas
                        .pixel(ring_slot.x + col, ring_slot.y + row)
                        .expect("ring pixel");
                    assert_eq!(
                        ring_px, bitmap.border[idx],
                        "ring pixel must equal baked bitmap.border: font {height} code 0x{code:02X} ({col},{row})"
                    );
                    assert_eq!(
                        fg_px & ring_px,
                        0,
                        "ring pixel must never overlap foreground: font {height} code 0x{code:02X} ({col},{row})"
                    );
                    if ring_px != 0 {
                        border_pixels += 1;
                    }
                }
            }
            assert!(
                border_pixels > 0,
                "font {height} code 0x{code:02X} must have baked border pixels"
            );
        }
    }
}

struct FakeFallback {
    calls: Arc<AtomicUsize>,
}

impl FakeFallback {
    fn new() -> (Self, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        (
            Self {
                calls: Arc::clone(&calls),
            },
            calls,
        )
    }
}

impl FallbackFont for FakeFallback {
    fn glyph(&self, code: u32) -> Option<GlyphBitmap> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if code == '经' as u32 {
            Some(GlyphBitmap {
                width: 4,
                height: 4,
                alpha: vec![255; 16],
                border: Vec::new(),
            })
        } else {
            None
        }
    }

    fn advance(&self, code: u32) -> Option<f32> {
        (code == '经' as u32).then_some(16.0)
    }

    fn name(&self) -> &str {
        "fake-cjk"
    }
}

struct FixedMeasurer(f32);

impl TextMeasurer for FixedMeasurer {
    fn advance(&self, _code: u32) -> f32 {
        self.0
    }

    fn line_height(&self) -> f32 {
        self.0
    }

    fn glyph_present(&self, _code: u32) -> bool {
        true
    }
}

#[test]
fn fallback_glyph_caches_dynamically_in_atlas_and_emits_vertices() {
    let fonts = load_fonts().unwrap_or_default();
    let mut atlas = build_glyph_atlas(&fonts).expect("build atlas");
    let (fake, calls) = FakeFallback::new();
    let code = '经' as u32;

    let first = atlas
        .ensure_fallback_glyph(16, code, &fake)
        .expect("fallback slot");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(atlas.take_fallback_dirty());

    let second = atlas
        .ensure_fallback_glyph(16, code, &fake)
        .expect("cached fallback slot");
    assert_eq!(first, second);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(!atlas.take_fallback_dirty());

    let rich = parse_rich("经");
    let laid_out = layout(&rich, &FixedMeasurer(16.0), &LayoutOptions::default());

    let (no_fb_vertices, no_fb_missing) =
        build_text_vertices(&atlas, &rich, &laid_out, [0.0, 0.0], 16);
    assert_eq!(no_fb_missing, 1);
    assert!(no_fb_vertices.is_empty());

    let (fb_vertices, fb_missing) =
        build_text_vertices_with_fallback(&mut atlas, &rich, &laid_out, [0.0, 0.0], 16, &fake);
    assert_eq!(fb_missing, 0);
    assert_eq!(fb_vertices.len(), 6);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn text_renderer_with_fallback_uploads_dirty_atlas_on_draw() {
    let width = 64u32;
    let height = 32u32;
    let Ok(context) = GraphicsContext::new_headless(width, height, RenderConfig::default()) else {
        return;
    };
    let fonts = load_fonts().unwrap_or_default();
    let atlas = build_glyph_atlas(&fonts).expect("build atlas");
    let (fake, _calls) = FakeFallback::new();
    let mut renderer = TextRenderer::with_atlas(
        context.device(),
        context.queue(),
        context.texture_format,
        atlas,
        context.viewport_size,
    )
    .expect("renderer")
    .with_fallback(Box::new(fake));

    let rich = parse_rich("经");
    let laid_out = layout(&rich, &FixedMeasurer(16.0), &LayoutOptions::default());
    let view = context.offscreen_view.as_ref().expect("view");
    let missing = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &rich,
        &laid_out,
        [4.0, 4.0],
        16,
    );
    assert_eq!(missing, 0);
    assert!(renderer.atlas().fallback_slot(16, '经' as u32).is_some());
}
