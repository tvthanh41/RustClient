//! Demo GPU text: dựng atlas `ASF`, dàn trang rich-text và vẽ bằng WGPU.
//!
//! # Chạy
//!
//! ```powershell
//! # Headless: render ra ảnh PNG + in thống kê (dùng cho CI/nghiệm thu)
//! cargo run -p jx2-render --example text_demo -- --smoke-test
//!
//! # Cửa sổ tương tác
//! cargo run -p jx2-render --example text_demo --release
//! ```
//!
//! Ảnh smoke test được ghi vào `target/text_demo.png`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jx2_render::text::TextRenderer;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{
    layout, AdvanceMode, AsfAlphaMode, AsfMeasurer, FontSet, LayoutOptions, RichText, Sex,
    SexText, TextContext,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const WIDTH: u32 = 900;
const HEIGHT: u32 = 500;

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        return PathBuf::from(dir);
    }
    Path::new(CLIENT_DIR).join("data")
}

fn load_fonts() -> FontSet {
    let dir = data_dir();
    FontSet::load_from_dir(&dir, AsfAlphaMode::Exact)
        .unwrap_or_else(|err| panic!("Không nạp được font từ {}: {err}", dir.display()))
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

/// Ba cỡ font demo.
fn sample_blocks() -> [u16; 3] {
    [16, 14, 12]
}

fn sample_text() -> String {
    [
        "<color=Gold>Chào mừng đến với Võ Lâm Truyền Kỳ 2!</color>",
        "<enter/>Đây là dòng chữ <color=Green>màu xanh lá</color> và <color=Red>màu đỏ</color>.",
        "<enter/><bclr=Blue3>Nền xanh đậm (bclr)</bclr> — <border=255,255,0>chữ có viền vàng</border>.",
        "<enter/><URL=www.xoyo.com>www.xoyo.com</URL> — <ActionPoint=Dã Tẩu,talk>Dã Tẩu</ActionPoint>",
        "<enter/><sex> hãy nhấn <F3> để mở hành trang, <F5> để xem kỹ năng.",
        "<enter/>Đường dẫn GBK: \\UImage\\第三版\\t通用\\t图素\\x小面板底图_任务.spr",
        "<enter/>Hoàn thành chuỗi nhiệm vụ: hãy đến gặp trưởng lão ở Long Môn Trấn để nhận thưởng.",
    ]
    .join("")
}

fn layout_options() -> LayoutOptions {
    LayoutOptions {
        max_width: Some(f32::from((WIDTH - 40) as u16)),
        row_space: 4.0,
        ..LayoutOptions::default()
    }
}

// ---------------------------------------------------------------------------
// Headless: render + đọc pixel + ghi PNG
// ---------------------------------------------------------------------------

fn render_headless(fonts: &FontSet) -> (Vec<u8>, u32) {
    let context = GraphicsContext::new_headless(WIDTH, HEIGHT, RenderConfig::default())
        .expect("tạo headless context");
    let mut renderer = TextRenderer::new(&context, fonts).expect("tạo TextRenderer");

    let ctx = text_context();
    let rich = RichText::parse(&sample_text(), &ctx);
    let options = layout_options();

    let target_view = context.offscreen_view.as_ref().expect("offscreen view");

    // 1. Xoá nền (submit ngay để các draw sau vẽ chồng lên).
    let mut clear_encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("text_demo_clear"),
        });
    {
        let _pass = clear_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("text_demo_clear_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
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
    context
        .queue()
        .submit(std::iter::once(clear_encoder.finish()));

    // 2. Vẽ 3 khối font.
    let mut y = 12.0f32;
    let mut total_glyphs = 0u32;
    let mut total_missing = 0u32;

    for height in sample_blocks() {
        let Some(font) = fonts.by_height(height) else {
            continue;
        };
        let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
        let laid_out = layout(&rich, &measurer, &options);

        let glyphs = laid_out
            .lines
            .iter()
            .map(|line| line.glyphs.len() as u32)
            .sum::<u32>();
        total_glyphs += glyphs;
        let missing = renderer.draw(
            context.device(),
            context.queue(),
            target_view,
            &rich,
            &laid_out,
            [20.0, y],
            height,
        );
        total_missing += missing;
        println!("  font {height}px: glyphs={glyphs} missing={missing}");
        y += laid_out.height + 10.0;
    }

    let (width, height) = context.viewport_size;

    // 3. Đọc lại pixel.
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("text_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut copy_encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("text_demo_copy"),
        });
    copy_encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().expect("offscreen texture"),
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
    context
        .queue()
        .submit(std::iter::once(copy_encoder.finish()));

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

    println!(
        "headless render {width}x{height}: glyphs={total_glyphs} missing={total_missing} atlas={}x{} slots={}",
        renderer.atlas().width(),
        renderer.atlas().height(),
        renderer.atlas().len()
    );

    (rgba, total_missing)
}

fn write_png(path: &Path, rgba: &[u8], width: u32, height: u32) {
    let file = std::fs::File::create(path).expect("tạo file PNG");
    let writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header().expect("png header");
    png_writer.write_image_data(rgba).expect("png data");
}

// ---------------------------------------------------------------------------
// Windowed
// ---------------------------------------------------------------------------

struct App {
    context: Option<GraphicsContext>,
    renderer: Option<TextRenderer>,
    fonts: FontSet,
    rich: RichText,
    options: LayoutOptions,
    window: Option<Arc<Window>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("JX2 Text Demo — FEAT-08 Task-08-06")
                        .with_inner_size(LogicalSize::new(f64::from(WIDTH), f64::from(HEIGHT))),
                )
                .expect("tạo cửa sổ"),
        );
        let context = GraphicsContext::new_windowed(window.clone(), RenderConfig::default())
            .expect("tạo graphics context");
        let renderer = TextRenderer::new(&context, &self.fonts).expect("tạo TextRenderer");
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
            WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.logical_key
                        == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) =>
            {
                event_loop.exit();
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
        let (Some(context), Some(renderer)) = (&mut self.context, &mut self.renderer) else {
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

        let mut encoder = context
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
        context
            .queue()
            .submit(std::iter::once(encoder.finish()));

        let mut y = 12.0f32;
        for height in sample_blocks() {
            let Some(font) = self.fonts.by_height(height) else {
                continue;
            };
            let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);
            let laid_out = layout(&self.rich, &measurer, &self.options);
            renderer.draw(
                context.device(),
                context.queue(),
                &view,
                &self.rich,
                &laid_out,
                [20.0, y],
                height,
            );
            y += laid_out.height + 10.0;
        }

        context.queue().present(frame);
    }
}

fn main() {
    let smoke_test = std::env::args().any(|arg| arg == "--smoke-test");
    let fonts = load_fonts();

    if smoke_test {
        let (rgba, missing) = render_headless(&fonts);
        let path = Path::new("target").join("text_demo.png");
        write_png(&path, &rgba, WIDTH, HEIGHT);
        println!("Đã ghi ảnh: {}", path.display());

        // Chỉ chữ Hán (đường dẫn GBK) là không có glyph; 3 khối được vẽ 3 lần.
        let ctx = text_context();
        let rich = RichText::parse(&sample_text(), &ctx);
        let cjk = rich
            .spans
            .iter()
            .flat_map(|span| span.text.chars())
            .filter(|ch| !ch.is_whitespace() && jx2_text::char_to_tcvn3(*ch).is_none())
            .count() as u32;
        assert_eq!(
            missing,
            cjk * sample_blocks().len() as u32,
            "chỉ chữ Hán ({cjk} ký tự) là thiếu glyph, phần còn lại phải vẽ được"
        );
        return;
    }

    let ctx = text_context();
    let rich = RichText::parse(&sample_text(), &ctx);

    let event_loop = EventLoop::new().expect("tạo event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        context: None,
        renderer: None,
        fonts,
        rich,
        options: layout_options(),
        window: None,
    };
    event_loop.run_app(&mut app).expect("chạy event loop");
}
