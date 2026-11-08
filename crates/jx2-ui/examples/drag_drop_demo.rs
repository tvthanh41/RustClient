//! Demo lưới ô + kéo–thả: render một `WndObjectMatrix` thật, vẽ nền/viền ô và ghost icon.
//!
//! ```powershell
//! cargo run -p jx2-ui --example drag_drop_demo
//! ```
//!
//! Ảnh: `target/ui_probe/matrix_<hash>.png`. Ngoài ra in ra: hình học lưới, kịch bản
//! kéo–thả (dưới ngưỡng = click; vượt ngưỡng = dragging; thả ngoài = Cancelled).

use std::io::Write;
use std::path::{Path, PathBuf};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    append_matrix_cells, build_draw_list, collect_sprite_keys, PakSpriteSource, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::object_matrix::{matrix_cells, matrix_spec, MatrixGeometry};
use jx2_ui::{load_all_layouts_from_pak, DragIcon, DragManager, PointI, RectI, UiTree, WidgetId};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = PathBuf::from(DEFAULT_CLIENT);
    let mut size = (640u32, 480u32);

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--client" => {
                if let Some(value) = iter.next() {
                    client = PathBuf::from(value);
                }
            }
            "--size" => {
                if let Some(value) = iter.next() {
                    if let Some((w, h)) = value.split_once('x') {
                        size = (w.parse().unwrap_or(640), h.parse().unwrap_or(480));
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

    // Tìm layout có matrix lớn nhất để demo.
    let mut best: Option<(u32, WidgetId, usize)> = None;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = matrix_spec(widget) else {
                continue;
            };
            let Some(geometry) = MatrixGeometry::new(widget.absolute, &spec) else {
                continue;
            };
            let count = geometry.slot_count();
            if best
                .map(|(_, _, best_count)| count > best_count)
                .unwrap_or(true)
            {
                best = Some((doc.hash, widget.id, count));
            }
        }
    }
    let Some((hash, matrix_id, _)) = best else {
        return Err("không tìm được WndObjectMatrix".into());
    };
    let doc = layouts.iter().find(|doc| doc.hash == hash).unwrap();
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().ok_or("no root")?;
    tree.set_local_rect(root, RectI::new(10, 10, 610, 440));
    tree.apply_layout(jx2_ui::LayoutViewport::new(size.0 as i32, size.1 as i32));

    let widget = tree.widget(matrix_id).ok_or("no matrix")?;
    let spec = matrix_spec(widget).ok_or("not matrix")?;
    let geometry = MatrixGeometry::new(widget.absolute, &spec).ok_or("bad geometry")?;
    let cells = matrix_cells(&geometry);
    let (cell_w, cell_h) = geometry.cell_size();
    println!(
        "layout 0x{hash:08X} [{}]: {}×{} ô, {}×{} px/ô, border {}, nền {:?}, moveable {}",
        widget.name,
        spec.h_units,
        spec.v_units,
        cell_w,
        cell_h,
        spec.unit_border,
        spec.background,
        spec.moveable
    );

    // Kịch bản kéo–thả trên chính lưới này.
    let first = jx2_ui::SlotRef::new(matrix_id, 0, 0);
    let second = jx2_ui::SlotRef::new(matrix_id, (spec.h_units - 1).min(2), 0);
    let mut drag = DragManager::default();
    drag.begin(
        first,
        PointI::new(10, 10),
        DragIcon::new("item.spr", (24, 24)),
    );
    println!("armed: {}", drag.is_armed());
    println!(
        "dưới ngưỡng (2 px): vượt = {}",
        drag.update(PointI::new(12, 10))
    );
    println!(
        "vượt ngưỡng (10 px): vượt = {}",
        drag.update(PointI::new(20, 10))
    );
    println!(
        "dragging = {}, ghost {:?}",
        drag.is_dragging(),
        drag.phase()
    );
    drag.set_hover(Some(second));
    match drag.release(None) {
        Some(result) => println!("thả không có đích ⇒ {result:?}"),
        None => println!("coi như click"),
    }

    let mut source = PakSpriteSource::from_data_dir(&data_dir)?;
    let fonts = FontSet::load_from_dir(&data_dir, AsfAlphaMode::Exact)?;
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    let context = GraphicsContext::new_headless(size.0, size.1, RenderConfig::default())?;

    let mut draw_list = build_draw_list(&tree);
    append_matrix_cells(
        &mut draw_list,
        matrix_id,
        &cells,
        spec.background,
        [20, 40, 60, 255],
        widget.clip,
    );
    // Ghost icon của ô đang kéo (dùng pixel SOLID để minh hoạ vị trí).
    let ghost_rect = DragIcon::new("item.spr", (cell_w, cell_h)).ghost_rect(PointI::new(
        widget.absolute.x + cell_w + 20,
        widget.absolute.y + 20,
    ));
    draw_list.items.push(jx2_ui::DrawItem::Quad(jx2_ui::UiQuad {
        widget: matrix_id,
        key: jx2_ui::SpriteKey::SOLID,
        dst: ghost_rect,
        tint: [255, 230, 120, 200],
        scissor: widget.clip,
        stretch: true,
        src: None,
    }));
    println!("ghost rect: {ghost_rect:?}");

    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (size.0, size.1),
    )?;
    let view = context.offscreen_view.as_ref().ok_or("no view")?;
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
        "render: {} quad (thiếu {}), {} chữ, {} batch",
        stats.quads_drawn, stats.quads_missing, stats.texts_drawn, stats.batches
    );

    let pixels = readback(&context, size.0, size.1)?;
    let out = PathBuf::from(format!("target/ui_probe/matrix_{hash:08X}.png"));
    write_png(&out, &pixels, size.0, size.1)?;
    println!("→ {}", out.display());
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
        label: Some("drag_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("drag_demo_copy"),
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
