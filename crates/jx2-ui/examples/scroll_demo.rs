//! Demo cuộn: render thanh cuộn thật ở hai vị trí (đầu / cuối) + danh sách dòng mẫu.
//!
//! ```powershell
//! cargo run -p jx2-ui --example scroll_demo
//! cargo run -p jx2-ui --example scroll_demo -- --hash 0x76CBE8C8
//! ```
//!
//! Ảnh: `target/ui_probe/scroll_<hash>_top.png` và `..._bottom.png`.

use std::io::Write;
use std::path::{Path, PathBuf};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    append_scroll_thumb, build_draw_list, collect_sprite_keys, PakSpriteSource, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::scroll::scroll_bar_spec;
use jx2_ui::{load_all_layouts_from_pak, RectI, UiRenderer, UiTree, WidgetId};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const DEFAULT_HASH: u32 = 0x76CB_E8C8;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = PathBuf::from(DEFAULT_CLIENT);
    let mut hash = DEFAULT_HASH;
    let mut size = (640u32, 400u32);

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
            "--size" => {
                if let Some(value) = iter.next() {
                    if let Some((w, h)) = value.split_once('x') {
                        size = (w.parse().unwrap_or(640), h.parse().unwrap_or(400));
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

    // Tìm layout có `WndScrollBar` (ưu tiên layout được chỉ định).
    let find_bar = |preferred: Option<u32>| -> Option<(u32, WidgetId)> {
        let mut order: Vec<&jx2_ui::LayoutDoc> = Vec::new();
        if let Some(hash) = preferred {
            if let Some(doc) = layouts.iter().find(|doc| doc.hash == hash) {
                order.push(doc);
            }
        }
        for doc in &layouts {
            if preferred != Some(doc.hash) {
                order.push(doc);
            }
        }
        for doc in order {
            let tree = UiTree::from_layout(doc);
            let found = tree
                .arena()
                .iter()
                .find(|widget| scroll_bar_spec(&tree, widget.id).is_some())
                .map(|widget| widget.id);
            if let Some(id) = found {
                return Some((doc.hash, id));
            }
        }
        None
    };
    let (hash, bar_id) = find_bar(Some(hash)).ok_or("không tìm được layout có WndScrollBar")?;

    let doc = layouts.iter().find(|doc| doc.hash == hash).unwrap();
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().ok_or("layout không có gốc")?;
    tree.set_local_rect(root, RectI::new(10, 10, 610, 350));
    tree.apply_layout(jx2_ui::LayoutViewport::new(size.0 as i32, size.1 as i32));

    let spec = scroll_bar_spec(&tree, bar_id).ok_or("không phải scrollbar")?;
    let bar_widget = tree.widget(bar_id).ok_or("không có bar")?;
    let bar_rect = bar_widget.absolute;
    let scissor = bar_widget.clip;
    println!(
        "layout 0x{hash:08X}, scrollbar [{}] rect={:?} min={} max={} page={} slide=({}, {}) axis={:?}",
        bar_widget.name,
        bar_rect,
        spec.min,
        spec.max,
        spec.page,
        spec.slide_begin,
        spec.slide_end,
        spec.axis
    );

    let mut scroll = spec.model();
    println!(
        "model: active={} thumb_len={} wheel_delta={}",
        scroll.is_active(),
        scroll.thumb_len(),
        scroll.wheel_delta
    );

    let mut source = PakSpriteSource::from_data_dir(&data_dir)?;
    let fonts = FontSet::load_from_dir(&data_dir, AsfAlphaMode::Exact)?;
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    let context = GraphicsContext::new_headless(size.0, size.1, RenderConfig::default())?;

    for (label, pos) in [("top", spec.min), ("bottom", i32::MAX)] {
        scroll.set_pos(pos);
        println!(
            "{label}: pos={} thumb={:?}",
            scroll.pos,
            scroll.thumb_range()
        );

        let mut draw_list = build_draw_list(&tree);
        append_scroll_thumb(
            &mut draw_list,
            bar_id,
            bar_rect,
            scroll.axis,
            scroll.thumb_range(),
            [230, 230, 230, 255],
            scissor,
        );

        let mut renderer = UiRenderer::new(
            context.device(),
            context.queue(),
            context.texture_format,
            &atlas,
            &fonts,
            (size.0, size.1),
        )?;
        let view = context.offscreen_view.as_ref().ok_or("no offscreen view")?;
        renderer.draw(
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

        let pixels = readback(&context, size.0, size.1)?;
        let out = PathBuf::from(format!("target/ui_probe/scroll_{hash:08X}_{label}.png"));
        write_png(&out, &pixels, size.0, size.1)?;
        println!("        → {}", out.display());
    }

    // Danh sách 10.000 dòng: chứng minh virtualized.
    let items: Vec<String> = (0..10_000).map(|index| format!("dòng {index}")).collect();
    let list_spec = jx2_ui::widgets::list::ListSpec::default();
    let mut list = jx2_ui::widgets::list::ListModel::new(list_spec, items, 120);
    list.select(9_000);
    let rows = list.visible_rows(RectI::new(0, 0, 200, 120));
    println!(
        "list 10.000 dòng: selected={:?} scroll.pos={} dựng {} dòng",
        list.selected,
        list.scroll.pos,
        rows.len()
    );

    Ok(())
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
        label: Some("scroll_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("scroll_demo_copy"),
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
