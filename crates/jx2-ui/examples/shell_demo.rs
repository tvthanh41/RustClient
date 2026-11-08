//! Demo shell: mở 3 màn hình thật, render PNG + đo FPS.
//!
//! ```powershell
//! cargo run -p jx2-ui --example shell_demo
//! cargo run -p jx2-ui --example shell_demo -- --out docs/assets/FEAT-10
//! ```
//!
//! Xuất: `shell_<hash>.png` cho từng màn hình trong `SCREENS`.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    collect_sprite_keys, FontMetrics, PakSpriteSource, UiRenderer, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader, PointI, UiEvent};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

/// Ba màn hình nghiệm thu: két đồ (lưới ô), bảng xếp hạng (Dock + cuộn), hộp thoại nhập.
const SCREENS: [(u32, &str); 3] = [
    (0x2B54_2C79, "inventory"),
    (0x76CB_E8C8, "ranking"),
    (0xEDFA_442B, "otp_input"),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = PathBuf::from(DEFAULT_CLIENT);
    let mut out_dir = PathBuf::from("target/ui_probe");
    let mut size = (1280u32, 720u32);

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--client" => {
                if let Some(value) = iter.next() {
                    client = PathBuf::from(value);
                }
            }
            "--out" => {
                if let Some(value) = iter.next() {
                    out_dir = PathBuf::from(value);
                }
            }
            "--size" => {
                if let Some(value) = iter.next() {
                    if let Some((w, h)) = value.split_once('x') {
                        size = (w.parse().unwrap_or(1280), h.parse().unwrap_or(720));
                    }
                }
            }
            _ => {}
        }
    }

    let data_dir = if client.join("data").exists() {
        client.join("data")
    } else {
        client.clone()
    };
    let ui_pak = jx2_vfs::PakArchive::open(data_dir.join("ui.pak"))?;
    let loader = LayoutLoader::from_pak(&ui_pak);
    println!(
        "loader: {} layout, bỏ qua {}, thống kê {:?}",
        loader.len(),
        loader.skipped(),
        loader.stats()
    );

    let mut shell = DawnUiShell::new(
        loader,
        (size.0 as i32, size.1 as i32),
        Box::new(MemoryClipboard::default()),
    );

    // Một nguồn sprite dùng chung: shell tra kích thước `.spr` (điền `Width=0`/`Height=0`
    // trên CPU) và tầng vẽ nạp khung vào atlas — không có hai nguồn sự thật.
    let source = Rc::new(RefCell::new(PakSpriteSource::from_data_dir(&data_dir)?));
    shell.set_sprite_dimensions(Box::new(Rc::clone(&source)));

    for (hash, name) in SCREENS {
        let opened = shell.open(hash);
        println!("mở {name} 0x{hash:08X}: {opened}");
    }
    if shell.screens().is_empty() {
        return Err("không mở được màn hình nào".into());
    }

    // Nạp tài nguyên trước vòng lặp để đo chữ bằng font thật (không dùng metrics giả).
    let fonts = FontSet::load_from_dir(&data_dir, AsfAlphaMode::Exact)?;
    let context = GraphicsContext::new_headless(size.0, size.1, RenderConfig::default())?;
    std::fs::create_dir_all(&out_dir)?;
    let metrics = FontMetrics::new(&fonts);

    // Đo FPS của vòng handle + tick + draw_list (không tính GPU).
    let frames = 240u32;
    let started = std::time::Instant::now();
    for frame in 0..frames {
        let now = frame * 16;
        let point = PointI::new(120 + (frame as i32 % 300), 140);
        shell.handle_with(&UiEvent::MouseMove { pos: point }, now, &metrics);
        shell.tick(now);
        let list = shell.draw_list_with(now, &metrics);
        std::hint::black_box(&list);
    }
    let elapsed = started.elapsed();
    let per_frame = elapsed / frames;
    println!(
        "CPU: {frames} frame (handle+tick+draw_list, {} màn hình) trong {:?} \
         ({:?}/frame ≈ {:.0} FPS), con trỏ {:?}",
        shell.screens().len(),
        elapsed,
        per_frame,
        1.0 / per_frame.as_secs_f64(),
        shell.cursor().as_str()
    );

    // Ảnh gộp: vẽ **tất cả** màn hình cùng lúc theo z-order (chứng minh đa màn hình).
    {
        let mut keys = Vec::new();
        for screen in shell.screens() {
            keys.extend(collect_sprite_keys(&screen.tree));
        }
        keys.sort_unstable();
        keys.dedup();
        let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
        atlas.fill_from(&mut *source.borrow_mut(), &keys);
        let draw_list = shell.draw_list_with(1000, &metrics);
        let stats = render_into(&context, &fonts, &atlas, &draw_list, (size.0, size.1))?;
        println!(
            "multi ({} màn hình): {} mục vẽ, {} quad (thiếu {}), {} chữ, {} batch",
            shell.screens().len(),
            draw_list.len(),
            stats.quads_drawn,
            stats.quads_missing,
            stats.texts_drawn,
            stats.batches
        );
        let pixels = readback(&context, size.0, size.1)?;
        let out = out_dir.join("shell_multi.png");
        write_png(&out, &pixels, size.0, size.1)?;
        println!("        → {}", out.display());
    }

    // Ảnh từng màn hình (đối soát riêng).
    for (hash, name) in SCREENS {
        while shell.close_top().is_some() {}
        if !shell.open(hash) {
            continue;
        }
        let Some(screen) = shell.screens().last() else {
            continue;
        };

        let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
        atlas.fill_from(
            &mut *source.borrow_mut(),
            &collect_sprite_keys(&screen.tree),
        );
        let draw_list = shell.draw_list_with(1000, &metrics);

        let stats = render_into(&context, &fonts, &atlas, &draw_list, (size.0, size.1))?;
        println!(
            "{name} 0x{hash:08X}: {} widget, {} mục vẽ, {} quad (thiếu {}), {} chữ, {} batch",
            screen.tree.len(),
            draw_list.len(),
            stats.quads_drawn,
            stats.quads_missing,
            stats.texts_drawn,
            stats.batches
        );

        let pixels = readback(&context, size.0, size.1)?;
        let out = out_dir.join(format!("shell_{hash:08X}.png"));
        write_png(&out, &pixels, size.0, size.1)?;
        println!("        → {}", out.display());
    }

    println!("màn hình còn mở: {}", shell.screens().len());
    Ok(())
}

/// Render một draw list vào texture offscreen và trả thống kê.
fn render_into(
    context: &GraphicsContext,
    fonts: &FontSet,
    atlas: &UiSpriteAtlas,
    draw_list: &jx2_ui::DrawList,
    size: (u32, u32),
) -> Result<jx2_ui::RenderStats, Box<dyn std::error::Error>> {
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        atlas,
        fonts,
        size,
    )?;
    let view = context.offscreen_view.as_ref().ok_or("no offscreen view")?;
    Ok(renderer.draw(
        context.device(),
        context.queue(),
        view,
        draw_list,
        atlas,
        Some(wgpu::Color {
            r: 0.05,
            g: 0.06,
            b: 0.09,
            a: 1.0,
        }),
    ))
}

fn readback(
    context: &GraphicsContext,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("shell_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("shell_demo_copy"),
        });
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().ok_or("no texture")?,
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
    rx.recv()?.map_err(|err| format!("map failed: {err}"))?;

    let data = slice
        .get_mapped_range()
        .map_err(|err| format!("mapped range: {err}"))?;
    let mut rgba = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        rgba.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    Ok(rgba)
}

fn write_png(path: &Path, rgba: &[u8], width: u32, height: u32) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(&mut writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(rgba)?;
    png_writer.finish()?;
    writer.flush()
}
