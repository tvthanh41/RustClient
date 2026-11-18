//! Demo/kiểm chứng trực quan FEAT-08: 5 trang văn bản dựng từ **dữ liệu client thật**.
//!
//! # Cách chạy
//!
//! ```powershell
//! # Cửa sổ tương tác (phím 1..5 đổi trang, F12 lưu ảnh trang hiện tại, ESC thoát)
//! cargo run -p jx2-render --example text_demo --release -- --client "D:\Games\Volam\Client-2021-Offline-Original"
//!
//! # Xuất toàn bộ 5 trang ra PNG (headless, không cần cửa sổ)
//! cargo run -p jx2-render --example text_demo -- --export
//! ```
//!
//! Trang:
//! 1. Bảng chữ TCVN3 (ASCII + 0x80–0xFF) ở 3 cỡ font.
//! 2. Chuỗi thật trích từ `ui.pak` (`[txtTitle]`, `[txtContent]`, nhãn UI).
//! 3. Rich-text: mọi loại thẻ (`<color>`, `<enter/>`, `<URL>`, `<border>`, `<item>`,
//!    `<ActionPoint>`, `<bclr>`, `<embedpic>`, phím, `<sex>`, CJK).
//! 4. Layout gallery: 3 kiểu căn lề, RowSpace, wrap, ellipsis.
//! 5. Bảng 44 màu chuẩn `Shiina.dll`.
//!
//! Ảnh xuất vào `target/text_demo/page_<n>.png`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jx2_render::text::TextRenderer;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{
    layout, tcvn3_byte_to_char, AdvanceMode, AsfAlphaMode, AsfMeasurer, FontSet, HAlign,
    LayoutOptions, RichText, Sex, SexText, TextContext, TextLayout, KINGSOFT_PALETTE,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const WIDTH: u32 = 1000;
const HEIGHT: u32 = 640;

// ---------------------------------------------------------------------------
// Tham số dòng lệnh
// ---------------------------------------------------------------------------

struct Args {
    client: PathBuf,
    export: bool,
    page: Option<usize>,
}

fn parse_args() -> Args {
    let mut client = std::env::var("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_CLIENT));

    let mut export = false;
    let mut page = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--client" => {
                if let Some(value) = args.next() {
                    client = PathBuf::from(value);
                }
            }
            "--export" | "--smoke-test" => export = true,
            "--page" => {
                if let Some(value) = args.next() {
                    page = value.parse::<usize>().ok();
                }
            }
            _ => {}
        }
    }

    Args {
        client,
        export,
        page,
    }
}

fn data_dir(client: &Path) -> PathBuf {
    if client.join("data").exists() {
        client.join("data")
    } else {
        client.to_path_buf()
    }
}

fn text_context() -> TextContext {
    TextContext {
        sex: Sex::Male,
        sex_text: SexText {
            male: "công tử".to_string(),
            female: "cô nương".to_string(),
        },
        ..TextContext::default()
    }
}

// ---------------------------------------------------------------------------
// Đọc dữ liệu thật từ .pak
// ---------------------------------------------------------------------------

fn read_pak_entry(data_dir: &Path, pak: &str, hash: u32) -> Option<String> {
    let path = data_dir.join(pak);
    if !path.exists() {
        return None;
    }
    let archive = jx2_vfs::PakArchive::open(&path).ok()?;
    let bytes = archive.read_file_by_hash(hash).ok()?;
    Some(jx2_text::decode_mixed(&bytes, jx2_text::MixedPolicy::LineLevel).text)
}

/// Lấy giá trị `key=` trong section `[section]` (parser ini tối giản, đủ cho demo).
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_section = name.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some(value) = trimmed.strip_prefix(key) {
            if let Some(value) = value.strip_prefix('=') {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Trang
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Alphabet = 0,
    RealStrings = 1,
    Tags = 2,
    LayoutGallery = 3,
    Palette = 4,
}

impl Page {
    const COUNT: usize = 5;

    fn from_index(index: usize) -> Self {
        match index % Self::COUNT {
            0 => Page::Alphabet,
            1 => Page::RealStrings,
            2 => Page::Tags,
            3 => Page::LayoutGallery,
            _ => Page::Palette,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Page::Alphabet => "1/5 — Bảng chữ TCVN3 (ASCII + 0x80–0xFF) × 3 cỡ",
            Page::RealStrings => "2/5 — Chuỗi thật trong ui.pak",
            Page::Tags => "3/5 — Rich-text: mọi loại thẻ",
            Page::LayoutGallery => "4/5 — Layout: căn lề, RowSpace, wrap, ellipsis",
            Page::Palette => "5/5 — Bảng 44 màu chuẩn Kingsoft",
        }
    }

    fn file_name(self) -> String {
        let name = match self {
            Page::Alphabet => "alphabet",
            Page::RealStrings => "real_strings",
            Page::Tags => "tags",
            Page::LayoutGallery => "layout",
            Page::Palette => "palette",
        };
        format!("page_{}_{name}.png", self as usize + 1)
    }
}

/// Một khối chữ đã dàn trang, sẵn sàng vẽ.
struct Block {
    rich: RichText,
    laid_out: TextLayout,
    origin: [f32; 2],
    font_height: u16,
}

struct PageBuilder<'a> {
    fonts: &'a FontSet,
    ctx: TextContext,
    blocks: Vec<Block>,
    y: f32,
    width: f32,
}

impl<'a> PageBuilder<'a> {
    fn new(fonts: &'a FontSet, width: f32) -> Self {
        Self {
            fonts,
            ctx: text_context(),
            blocks: Vec::new(),
            y: 12.0,
            width,
        }
    }

    fn push(&mut self, text: &str, font_height: u16, options: LayoutOptions) {
        let Some(font) = self.fonts.by_height(font_height) else {
            return;
        };
        let rich = RichText::parse(text, &self.ctx);
        let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
        let laid_out = layout(&rich, &measurer, &options);
        let height = laid_out.height;
        self.blocks.push(Block {
            rich,
            laid_out,
            origin: [16.0, self.y],
            font_height,
        });
        self.y += height + 6.0;
    }

    fn push_simple(&mut self, text: &str, font_height: u16) {
        self.push(
            text,
            font_height,
            LayoutOptions {
                max_width: Some(self.width),
                row_space: 2.0,
                ..LayoutOptions::default()
            },
        );
    }

    fn spacer(&mut self, height: f32) {
        self.y += height;
    }

    fn finish(self) -> Vec<Block> {
        self.blocks
    }
}

fn build_page(page: Page, fonts: &FontSet, data_dir: &Path) -> Vec<Block> {
    let width = f32::from((WIDTH - 32) as u16);
    let mut builder = PageBuilder::new(fonts, width);

    match page {
        Page::Alphabet => {
            builder.push_simple("<color=Gold>Bảng chữ TCVN3 - so sánh 3 cỡ font</color>", 16);
            builder.push_simple(
                "<color=Gray>63 mã blank (nguyên âm HOA có dấu, dấu tổ hợp) hiển thị rỗng - đúng thiết kế font gốc</color>",
                12,
            );
            for size in [16u16, 14, 12] {
                let ascii: String = (0x20u8..=0x7E).map(char::from).collect();
                let high_low: String = (0x80u8..=0xBF).map(tcvn3_byte_to_char).collect();
                let high_high: String = (0xC0u8..=0xFF).map(tcvn3_byte_to_char).collect();

                builder.push_simple(
                    &format!("<color=Green1>{size}px ASCII</color> {ascii}"),
                    size,
                );
                builder.push_simple(
                    &format!("<color=Blue1>{size}px 0x80-0xBF</color> {high_low}"),
                    size,
                );
                builder.push_simple(
                    &format!("<color=Blue1>{size}px 0xC0-0xFF</color> {high_high}"),
                    size,
                );
                builder.spacer(4.0);
            }
        }
        Page::RealStrings => {
            builder.push_simple(
                "<color=Gold>Chuỗi thật trích từ ui.pak (giữ nguyên thẻ gốc)</color>",
                16,
            );

            let ui = read_pak_entry(data_dir, "ui.pak", 0x3fe8_b771);
            if let Some(text) = ui {
                for (section, key) in [
                    ("txtTitle", "$Text"),
                    ("txtSubTitle", "$Text"),
                    ("txtContent", "$Text"),
                ] {
                    if let Some(value) = ini_value(&text, section, key) {
                        builder.push_simple(&format!("<color=Gray>[{section}]</color>"), 12);
                        builder.push_simple(&value, 14);
                    }
                }
            } else {
                builder.push_simple("<color=Red>Không đọc được ui.pak[112]</color>", 14);
            }

            if let Some(text) = read_pak_entry(data_dir, "ui.pak", 0x9ccc_5641) {
                if let Some(value) = ini_value(&text, "Main", "$Text")
                    .or_else(|| ini_value(&text, "txtTitle", "$Text"))
                {
                    builder.push_simple("<color=Gray>[ui.pak[216] $Text]</color>", 12);
                    builder.push_simple(&value, 16);
                }
            }

            builder.push_simple(
                "<color=Gray>Chuỗi tiếng Việt dài để kiểm tra ngắt dòng:</color>",
                12,
            );
            builder.push_simple(
                "Hoàn thành chuỗi nhiệm vụ: hãy đến gặp trưởng lão ở Long Môn Trấn để nhận thưởng và mở hành trang bằng phím tắt.",
                16,
            );
        }
        Page::Tags => {
            builder.push_simple("<color=Gold>Mọi loại thẻ rich-text (nhãn thẻ trong [ ] vì engine hiển thị văn bản nguyên văn)</color>", 16);
            builder.push_simple("<color=Gray>[color]</color> <color=Gold>Gold</color> <color=Green1>Green1</color> <color=Red2>Red2</color> <color=Blue1>Blue1</color> <color=Metal>Metal</color>", 16);
            builder.push_simple(
                "<color=Gray>[enter/]</color> Dòng một<enter/>Dòng hai<enter/>Dòng ba",
                14,
            );
            builder.push_simple(
                "<color=Gray>[URL]</color> <URL=www.xoyo.com>www.xoyo.com</URL>",
                14,
            );
            builder.push_simple(
                "<color=Gray>[ActionPoint]</color> <ActionPoint=Dã Tẩu,talk>Dã Tẩu</ActionPoint>",
                14,
            );
            builder.push_simple(
                "<color=Gray>[item]</color> <item=2,2,2>Vật phẩm 2,2,2</item>",
                14,
            );
            builder.push_simple(
                "<color=Gray>[border]</color> <border=255,255,0>chữ có viền vàng</border>",
                14,
            );
            builder.push_simple(
                "<color=Gray>[bclr]</color> <bclr=Blue3>nền xanh đậm</bclr>",
                14,
            );
            builder.push_simple(
                "<color=Gray>[embedpic]</color> (khung chờ ảnh) <embedpic=0/><embedpic=1/>",
                14,
            );
            builder.push_simple(
                "<color=Gray>phím</color> nhấn <F3> mở hành trang, <F5> xem kỹ năng",
                14,
            );
            builder.push_simple(
                "<color=Gray>[sex]</color> Xin chào <sex>, ngươi khỏe không?",
                14,
            );
            builder.push_simple("<color=Gray>CJK - D+: không có glyph, hiển thị trống, advance = cell</color> 第三版通用图素", 14);
        }
        Page::LayoutGallery => {
            builder.push_simple(
                "<color=Gold>Layout gallery - cùng một câu, cấu hình khác nhau</color>",
                16,
            );
            let sentence = "Ngươi hãy đến Long Môn Trấn gặp trưởng lão để nhận nhiệm vụ mới.";
            for (label, align) in [
                ("HAlign=Left", HAlign::Left),
                ("HAlign=Center", HAlign::Center),
                ("HAlign=Right", HAlign::Right),
            ] {
                builder.push_simple(&format!("<color=Gray>{label}</color>"), 12);
                builder.push(
                    sentence,
                    14,
                    LayoutOptions {
                        max_width: Some(520.0),
                        h_align: align,
                        ..LayoutOptions::default()
                    },
                );
            }
            builder.push_simple("<color=Gray>RowSpace=0 (3 dòng sát)</color>", 12);
            builder.push(
                "Dòng 1<enter/>Dòng 2<enter/>Dòng 3",
                14,
                LayoutOptions {
                    max_width: Some(400.0),
                    row_space: 0.0,
                    ..LayoutOptions::default()
                },
            );
            builder.push_simple("<color=Gray>RowSpace=6</color>", 12);
            builder.push(
                "Dòng 1<enter/>Dòng 2<enter/>Dòng 3",
                14,
                LayoutOptions {
                    max_width: Some(400.0),
                    row_space: 6.0,
                    ..LayoutOptions::default()
                },
            );
            builder.push_simple("<color=Gray>max_lines=2 + ellipsis</color>", 12);
            builder.push(
                "Đây là đoạn văn bản rất dài để kiểm tra cắt dòng bằng dấu ba chấm khi vượt quá số dòng cho phép trong khung.",
                14,
                LayoutOptions {
                    max_width: Some(360.0),
                    max_lines: Some(2),
                    ellipsis: true,
                    ..LayoutOptions::default()
                },
            );
        }
        Page::Palette => {
            builder.push_simple(
                "<color=Gold>44 màu chuẩn Kingsoft - trích từ Shiina.dll</color>",
                16,
            );
            let mut line = String::new();
            for (index, (name, color)) in KINGSOFT_PALETTE.iter().enumerate() {
                line.push_str(&format!(
                    "<color={name}>{index:02} {name} #{:02X}{:02X}{:02X}</color>  ",
                    color.r, color.g, color.b
                ));
                if index % 3 == 2 {
                    builder.push_simple(&line, 12);
                    line.clear();
                }
            }
            if !line.is_empty() {
                builder.push_simple(&line, 12);
            }
        }
    }

    builder.finish()
}

// ---------------------------------------------------------------------------
// Render headless: xuất toàn bộ trang
// ---------------------------------------------------------------------------

fn render_page_headless(
    context: &GraphicsContext,
    renderer: &mut TextRenderer,
    blocks: &[Block],
) -> Vec<u8> {
    let (width, height) = context.viewport_size;
    let view = context.offscreen_view.as_ref().expect("offscreen view");

    let mut encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("text_demo_clear"),
        });
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("text_demo_clear_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.06,
                        g: 0.07,
                        b: 0.10,
                        a: 1.0,
                    }),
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

    for block in blocks {
        renderer.draw(
            context.device(),
            context.queue(),
            view,
            &block.rich,
            &block.laid_out,
            block.origin,
            block.font_height,
        );
    }

    // Đọc pixel
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("text_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("text_demo_copy"),
        });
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
    rx.recv().expect("map callback").expect("map ok");

    let data = slice.get_mapped_range().expect("mapped range");
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        rgba.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();

    rgba
}

fn write_png(path: &Path, rgba: &[u8], width: u32, height: u32) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(path).expect("tạo file PNG");
    let writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header().expect("png header");
    png_writer.write_image_data(rgba).expect("png data");
}

fn export_all(fonts: &FontSet, data_dir: &Path) -> i32 {
    let context = match GraphicsContext::new_headless(WIDTH, HEIGHT, RenderConfig::default()) {
        Ok(context) => context,
        Err(err) => {
            eprintln!("Không tạo được GPU context ({err}); bỏ qua xuất ảnh.");
            return 0;
        }
    };
    let mut renderer = match TextRenderer::new(&context, fonts) {
        Ok(renderer) => renderer,
        Err(err) => {
            eprintln!("Không tạo được TextRenderer ({err})");
            return 1;
        }
    };

    let out_dir = Path::new("target").join("text_demo");
    let mut pages = 0;

    for index in 0..Page::COUNT {
        let page = Page::from_index(index);
        let blocks = build_page(page, fonts, data_dir);
        let glyphs: usize = blocks
            .iter()
            .map(|block| {
                block
                    .laid_out
                    .lines
                    .iter()
                    .map(|line| line.glyphs.len())
                    .sum::<usize>()
            })
            .sum();
        let rgba = render_page_headless(&context, &mut renderer, &blocks);
        let path = out_dir.join(page.file_name());
        write_png(&path, &rgba, WIDTH, HEIGHT);
        println!(
            "{} — {} khối, {} glyph → {}",
            page.title(),
            blocks.len(),
            glyphs,
            path.display()
        );
        pages += 1;
    }

    println!(
        "Đã xuất {pages} trang; atlas {}x{} ({} slot)",
        renderer.atlas().width(),
        renderer.atlas().height(),
        renderer.atlas().len()
    );
    0
}

// ---------------------------------------------------------------------------
// Cửa sổ tương tác
// ---------------------------------------------------------------------------

struct App {
    data_dir: PathBuf,
    page: Page,
    context: Option<GraphicsContext>,
    renderer: Option<TextRenderer>,
    fonts: FontSet,
    window: Option<Arc<Window>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("JX2 Text Demo — FEAT-08")
                        .with_inner_size(LogicalSize::new(f64::from(WIDTH), f64::from(HEIGHT))),
                )
                .expect("tạo cửa sổ"),
        );
        let context = GraphicsContext::new_windowed(window.clone(), RenderConfig::default())
            .expect("tạo context");
        let renderer = TextRenderer::new(&context, &self.fonts).expect("tạo renderer");
        self.window = Some(window);
        self.context = Some(context);
        self.renderer = Some(renderer);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != winit::event::ElementState::Pressed {
                    return;
                }
                match event.logical_key.as_ref() {
                    winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) => {
                        event_loop.exit();
                    }
                    winit::keyboard::Key::Named(winit::keyboard::NamedKey::F12) => {
                        self.export_current();
                    }
                    winit::keyboard::Key::Character(ch) => {
                        if let Ok(index) = ch.parse::<usize>() {
                            if (1..=Page::COUNT).contains(&index) {
                                self.page = Page::from_index(index - 1);
                                if let Some(window) = &self.window {
                                    window.request_redraw();
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(context) = &mut self.context {
                    context.resize(size.width, size.height);
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_resolution(context.queue(), size.width, size.height);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.redraw();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

impl App {
    fn redraw(&mut self) {
        let Some(context) = &mut self.context else {
            return;
        };
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let Some(surface) = &context.surface else {
            return;
        };

        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            other => {
                tracing::warn!("bỏ frame: {other:?}");
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder =
            context
                .device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("text_demo_frame"),
                });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("text_demo_clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.06,
                            g: 0.07,
                            b: 0.10,
                            a: 1.0,
                        }),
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

        let blocks = build_page(self.page, &self.fonts, &self.data_dir);
        for block in &blocks {
            renderer.draw(
                context.device(),
                context.queue(),
                &view,
                &block.rich,
                &block.laid_out,
                block.origin,
                block.font_height,
            );
        }

        if let Some(window) = &self.window {
            window.set_title(&format!("JX2 Text Demo — {}", self.page.title()));
        }

        context.queue().present(frame);
    }

    /// `F12`: render lại trang hiện tại vào offscreen rồi ghi PNG (không đọc surface).
    fn export_current(&mut self) {
        let Some(context) =
            GraphicsContext::new_headless(WIDTH, HEIGHT, RenderConfig::default()).ok()
        else {
            eprintln!("Không tạo được context headless để chụp ảnh.");
            return;
        };
        let Ok(mut renderer) = TextRenderer::new(&context, &self.fonts) else {
            return;
        };
        let blocks = build_page(self.page, &self.fonts, &self.data_dir);
        let rgba = render_page_headless(&context, &mut renderer, &blocks);
        let path = Path::new("target")
            .join("text_demo")
            .join(self.page.file_name());
        write_png(&path, &rgba, WIDTH, HEIGHT);
        println!("Đã lưu ảnh: {}", path.display());
    }
}

fn main() {
    let args = parse_args();
    let dir = data_dir(&args.client);

    if !dir.exists() {
        eprintln!(
            "Không tìm thấy dữ liệu client tại '{}'.\n\
             Dùng --client <thư mục cài đặt> hoặc đặt biến môi trường JX2_CLIENT_DIR.",
            dir.display()
        );
        return;
    }

    let fonts = match FontSet::load_from_dir(&dir, AsfAlphaMode::Exact) {
        Ok(fonts) => fonts,
        Err(err) => {
            eprintln!("Không nạp được font.pak trong '{}': {err}", dir.display());
            return;
        }
    };

    if args.export {
        let code = export_all(&fonts, &dir);
        std::process::exit(code);
    }

    let page = args
        .page
        .map(|index| Page::from_index(index.saturating_sub(1)))
        .unwrap_or(Page::Alphabet);

    let event_loop = EventLoop::new().expect("tạo event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        data_dir: dir,
        page,
        context: None,
        renderer: None,
        fonts,
        window: None,
    };
    event_loop.run_app(&mut app).expect("chạy event loop");
}
