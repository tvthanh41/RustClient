//! Demo ô nhập `WndEdit`: gõ chữ thật rồi xuất PNG ở hai pha nháy caret.
//!
//! ```powershell
//! cargo run -p jx2-ui --example edit_demo
//! cargo run -p jx2-ui --example edit_demo -- --hash 0xEDFA442B --text "Võ Lâm"
//! ```
//!
//! Ảnh ra: `target/ui_probe/edit_<hash>_caret_on.png` và `..._caret_off.png`.
//! Ngoài ra in ra nội dung sau khi gõ, vị trí caret, và kết quả chọn khối.

use std::io::Write;
use std::path::{Path, PathBuf};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::event::UiEvent;
use jx2_ui::render::{
    append_edit_overlay, build_draw_list, collect_sprite_keys, FontMetrics, PakSpriteSource,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::clipboard::MemoryClipboard;
use jx2_ui::widgets::edit::{edit_spec, EditInteraction};
use jx2_ui::{load_all_layouts_from_pak, RectI, UiRenderer, UiTree, WidgetId};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const DEFAULT_HASH: u32 = 0xEDFA_442B;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = PathBuf::from(DEFAULT_CLIENT);
    let mut hash = DEFAULT_HASH;
    let mut typed = String::from("Võ Lâm");
    let mut size = (320u32, 260u32);

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--client" => {
                if let Some(value) = iter.next() {
                    client = PathBuf::from(value);
                }
            }
            "--hash" => {
                if let Some(value) = iter.next() {
                    hash = u32::from_str_radix(value.trim_start_matches("0x"), 16).unwrap_or(hash);
                }
            }
            "--text" => {
                if let Some(value) = iter.next() {
                    typed = value;
                }
            }
            "--size" => {
                if let Some(value) = iter.next() {
                    if let Some((w, h)) = value.split_once('x') {
                        size = (w.parse().unwrap_or(320), h.parse().unwrap_or(260));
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
    let layouts = load_all_layouts_from_pak(&ui_pak);
    let Some(doc) = layouts.iter().find(|doc| doc.hash == hash) else {
        eprintln!("không có layout 0x{hash:08X}");
        return Ok(());
    };

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().ok_or("layout không có gốc")?;
    // Chọn kích thước cửa sổ theo bao lồi của widget con để bố cục không bị chồng.
    let bounds = content_bounds(&tree, root);
    tree.set_local_rect(
        root,
        RectI::new(
            10,
            10,
            bounds.width.max(200) + 20,
            bounds.height.max(120) + 20,
        ),
    );
    tree.apply_layout(jx2_ui::LayoutViewport::new(size.0 as i32, size.1 as i32));

    // Tìm ô nhập đầu tiên.
    let edit_id: WidgetId = tree
        .arena()
        .iter()
        .find(|widget| edit_spec(widget).is_some())
        .map(|widget| widget.id)
        .ok_or("layout này không có WndEdit")?;
    let spec = edit_spec(tree.widget(edit_id).unwrap()).expect("spec");
    println!(
        "ô nhập [{}]: font {} max_len {:?} password {} type {:?} ban đầu {:?}",
        tree.widget(edit_id).unwrap().name,
        spec.font,
        spec.max_len,
        spec.password,
        spec.edit_type,
        spec.initial
    );

    let fonts = FontSet::load_from_dir(&data_dir, AsfAlphaMode::Exact)?;
    let metrics = FontMetrics::new(&fonts);
    let mut clipboard = MemoryClipboard::default();
    let mut edit = EditInteraction::new();
    edit.focus(&mut tree, edit_id, 0);

    for ch in typed.chars() {
        edit.handle(
            &mut tree,
            &UiEvent::TextInput(ch.to_string()),
            0,
            &metrics,
            &mut clipboard,
        );
    }
    println!(
        "sau khi gõ {:?}: nội dung {:?} ({} ký tự), caret {}",
        typed,
        edit.state().text(),
        edit.state().len(),
        edit.state().caret()
    );

    // Chọn khối thử để thấy nền vùng chọn.
    edit.state_mut().set_caret(0, false);
    edit.state_mut().set_caret(3, true);
    println!("chọn khối: {:?}", edit.state().selection());

    let mut source = PakSpriteSource::from_data_dir(&data_dir)?;
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    let context = GraphicsContext::new_headless(size.0, size.1, RenderConfig::default())?;

    for (label, now_ms) in [("caret_on", 0u32), ("caret_off", 700u32)] {
        let mut draw_list = build_draw_list(&tree);
        if let Some(overlay) = edit.overlay(&tree, now_ms, &metrics) {
            println!(
                "{label}: caret_x {} hiện {} vùng chọn {:?}",
                overlay.caret_x, overlay.caret_visible, overlay.selection
            );
            append_edit_overlay(&mut draw_list, edit_id, &overlay);
        }

        let mut renderer = UiRenderer::new(
            context.device(),
            context.queue(),
            context.texture_format,
            &atlas,
            &fonts,
            (size.0, size.1),
        )?;
        let view = context.offscreen_view.as_ref().ok_or("no offscreen view")?;
        let stats = renderer.draw(
            context.device(),
            context.queue(),
            view,
            &draw_list,
            &atlas,
            Some(wgpu::Color {
                r: 0.06,
                g: 0.07,
                b: 0.10,
                a: 1.0,
            }),
        );
        println!(
            "{label}: {} quad (thiếu {}), {} chữ, {} batch",
            stats.quads_drawn, stats.quads_missing, stats.texts_drawn, stats.batches
        );

        let pixels = readback(&context, size.0, size.1)?;
        let out = PathBuf::from(format!("target/ui_probe/edit_{hash:08X}_{label}.png"));
        write_png(&out, &pixels, size.0, size.1)?;
        println!("        → {}", out.display());
    }

    Ok(())
}

/// Bao lồi (toạ độ tương đối) của widget con — để chọn kích thước cửa sổ.
fn content_bounds(tree: &UiTree, root: WidgetId) -> RectI {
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
        return RectI::new(0, 0, 200, 120);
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
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("edit_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("edit_demo_copy"),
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
