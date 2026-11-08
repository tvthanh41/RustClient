//! Xuất một màn hình DawnUI thật ra PNG (headless, không cần cửa sổ).
//!
//! ```powershell
//! cargo run -p jx2-ui --example render_probe -- `
//!   --client "D:\Games\Volam\Client-2021-Offline-Original" `
//!   --hash 0x002F184F --out target/ui_probe/window.png
//! ```
//!
//! Tham số:
//! - `--client <dir>` thư mục client (mặc định đường dẫn chuẩn của dự án)
//! - `--hash <0x…>` mã băm entry `ui.pak` (mặc định `0x002F184F` — cửa sổ "Lucky enhance")
//! - `--out <path>` đường dẫn PNG (mặc định `target/ui_probe/<hash>.png`)
//! - `--size <WxH>` kích thước ảnh (mặc định `1280x720`)
//! - `--list` liệt kê 20 layout có nhiều widget nhất rồi thoát

use std::io::Write;
use std::path::{Path, PathBuf};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{collect_sprite_keys, PakSpriteSource, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_ui::{build_draw_list_at, RectI, UiRenderer, UiTree};
use jx2_vfs::PakArchive;
use wgpu::util::DeviceExt as _;

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const DEFAULT_HASH: u32 = 0x002F_184F;

struct Args {
    client: PathBuf,
    hash: u32,
    out: Option<PathBuf>,
    width: u32,
    height: u32,
    list: bool,
    time_ms: u32,
}

fn parse_args() -> Args {
    let mut args = Args {
        client: PathBuf::from(DEFAULT_CLIENT),
        hash: DEFAULT_HASH,
        out: None,
        width: 1280,
        height: 720,
        list: false,
        time_ms: 0,
    };
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--client" => {
                if let Some(value) = iter.next() {
                    args.client = PathBuf::from(value);
                }
            }
            "--hash" => {
                if let Some(value) = iter.next() {
                    args.hash = parse_hash(&value);
                }
            }
            "--out" => args.out = iter.next().map(PathBuf::from),
            "--size" => {
                if let Some(value) = iter.next() {
                    if let Some((w, h)) = parse_size(&value) {
                        args.width = w;
                        args.height = h;
                    }
                }
            }
            "--list" => args.list = true,
            _ => {}
        }
    }
    args
}

fn parse_hash(text: &str) -> u32 {
    let trimmed = text.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    u32::from_str_radix(hex, 16).unwrap_or(DEFAULT_HASH)
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.split_once('x').or_else(|| text.split_once('X'))?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn data_dir(client: &Path) -> PathBuf {
    if client.join("data").exists() {
        client.join("data")
    } else {
        client.to_path_buf()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args();
    let dir = data_dir(&args.client);
    let ui_path = dir.join("ui.pak");
    if !ui_path.exists() {
        eprintln!("không thấy {}", ui_path.display());
        return Ok(());
    }

    let ui_pak = PakArchive::open(&ui_path)?;
    let layouts = jx2_ui::load_all_layouts_from_pak(&ui_pak);
    println!(
        "ui.pak: {} entry, {} layout",
        ui_pak.entries().len(),
        layouts.len()
    );

    if args.list {
        let mut ranked: Vec<(usize, u32)> = layouts
            .iter()
            .map(|doc| (doc.sections.len(), doc.hash))
            .collect();
        ranked.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.0));
        for (count, hash) in ranked.iter().take(20) {
            println!("  0x{hash:08X}  {count} widget");
        }
        return Ok(());
    }

    let Some(doc) = layouts.iter().find(|doc| doc.hash == args.hash) else {
        eprintln!("không có layout 0x{:08X}", args.hash);
        return Ok(());
    };

    let mut tree = UiTree::from_layout(doc);
    // Cửa sổ gốc thường không khai báo kích thước (shell cấp) — đặt theo nội dung.
    let root = tree.root().ok_or("layout không có section gốc")?;
    let bounds = content_bounds(&tree, root);
    let margin = 20;
    let window_rect = RectI::new(
        margin,
        margin,
        bounds.width.max(200) + margin,
        bounds.height.max(120) + margin,
    );
    tree.set_local_rect(root, window_rect);
    let report = tree.apply_layout(jx2_ui::LayoutViewport::new(
        args.width as i32,
        args.height as i32,
    ));
    println!(
        "layout 0x{:08X}: {} widget, {} container, {} ghi đè độ phân giải",
        args.hash,
        tree.len(),
        report.containers,
        report.resolution_overrides
    );

    let mut source = PakSpriteSource::from_data_dir(&dir)?;
    let keys = collect_sprite_keys(&tree);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let added = atlas.fill_from(&mut source, &keys);
    let (hits, misses) = source.hit_miss();
    println!(
        "atlas: {added}/{} khung nạp được (sprite hit={hits} miss={misses}, overflow={})",
        keys.len(),
        atlas.overflow().len()
    );

    let logos = FontSet::load_from_dir(&dir, AsfAlphaMode::Exact)?;
    let draw_list = build_draw_list_at(&tree, args.time_ms);
    println!(
        "draw list: {} mục ({} quad, {} chữ), bỏ {} ẩn / {} cắt / {} rỗng",
        draw_list.len(),
        draw_list.stats.quads,
        draw_list.stats.texts,
        draw_list.stats.skipped_hidden,
        draw_list.stats.skipped_clipped,
        draw_list.stats.skipped_empty
    );

    let context = GraphicsContext::new_headless(args.width, args.height, RenderConfig::default())?;
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &logos,
        (args.width, args.height),
    )?;

    let view = context
        .offscreen_view
        .as_ref()
        .ok_or("không có offscreen view")?;
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color {
            r: 0.05,
            g: 0.06,
            b: 0.09,
            a: 1.0,
        }),
    );
    println!(
        "render: {} quad (thiếu {}), {} chữ (thiếu {} glyph), {} batch, {} vertex",
        stats.quads_drawn,
        stats.quads_missing,
        stats.texts_drawn,
        stats.glyphs_missing,
        stats.batches,
        stats.vertices
    );
    let (cache_hits, cache_misses) = renderer.layout_cache_stats();
    println!("text layout cache: hit={cache_hits} miss={cache_misses}");

    let rgba = readback(&context, args.width, args.height)?;
    let out = args
        .out
        .unwrap_or_else(|| PathBuf::from(format!("target/ui_probe/0x{:08X}.png", args.hash)));
    write_png(&out, &rgba, args.width, args.height)?;
    println!("đã xuất {}", out.display());

    // Đếm pixel không phải nền để chứng minh có vẽ thật.
    let lit = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 20 || pixel[1] > 20 || pixel[2] > 20)
        .count();
    println!("pixel không phải nền: {lit}");
    Ok(())
}

/// Bao lồi (theo toạ độ tương đối) của widget con để chọn kích thước cửa sổ.
fn content_bounds(tree: &UiTree, root: jx2_ui::WidgetId) -> RectI {
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for widget in tree.arena().iter() {
        if widget.id == root {
            continue;
        }
        min_x = min_x.min(widget.local.x);
        min_y = min_y.min(widget.local.y);
        max_x = max_x.max(widget.local.x + widget.local.width);
        max_y = max_y.max(widget.local.y + widget.local.height);
    }
    if min_x == i32::MAX {
        return RectI::new(0, 0, 320, 240);
    }
    RectI::new(
        min_x.max(0),
        min_y.max(0),
        (max_x - min_x).max(0),
        (max_y - min_y).max(0),
    )
}

fn readback(
    context: &GraphicsContext,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context
        .device()
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ui_probe_readback"),
            contents: &vec![0u8; (padded * height) as usize],
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        });

    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_probe_copy"),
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
