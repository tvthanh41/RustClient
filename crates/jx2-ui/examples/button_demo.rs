//! Demo nút bấm: xuất 3 trạng thái (thường / hover / nhấn) của nút thật ra PNG.
//!
//! ```powershell
//! cargo run -p jx2-ui --example button_demo
//! cargo run -p jx2-ui --example button_demo -- --hash 0x002F184F --size 400x300
//! ```
//!
//! Ảnh ra: `target/ui_probe/button_<hash>_<state>.png`. Mỗi lượt in ra khung sprite
//! và màu nhãn đang dùng để đối chiếu với bảng trạng thái ở Task-10-06 §2.1.

use std::io::Write;
use std::path::{Path, PathBuf};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    build_draw_list, collect_sprite_keys, PakSpriteSource, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::widgets::button::button_spec;
use jx2_ui::widgets::image::frame_for_state;
use jx2_ui::{load_all_layouts_from_pak, RectI, UiRenderer, UiTree, WidgetState};

const DEFAULT_CLIENT: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const DEFAULT_HASH: u32 = 0x002F_184F;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = PathBuf::from(DEFAULT_CLIENT);
    let mut hash = DEFAULT_HASH;
    let mut size = (300u32, 470u32);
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
                        size = (w.parse().unwrap_or(300), h.parse().unwrap_or(470));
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
    tree.set_local_rect(root, RectI::new(10, 10, size.0 as i32 - 20, size.1 as i32 - 20));
    tree.apply_layout(jx2_ui::LayoutViewport::new(
        size.0 as i32,
        size.1 as i32,
    ));

    // Liệt kê nút có nhãn.
    let buttons: Vec<(jx2_ui::WidgetId, String, String)> = tree
        .arena()
        .iter()
        .filter_map(|widget| {
            let spec = button_spec(widget)?;
            let label = spec.label?;
            Some((widget.id, widget.name.to_string(), label.text.to_string()))
        })
        .collect();
    if buttons.is_empty() {
        eprintln!("layout này không có nút có nhãn");
        return Ok(());
    }
    for (id, name, label) in &buttons {
        println!("nút [{name}] nhãn {label:?} (id {id})");
    }

    let mut source = PakSpriteSource::from_data_dir(&data_dir)?;
    let fonts = FontSet::load_from_dir(&data_dir, AsfAlphaMode::Exact)?;
    let context = GraphicsContext::new_headless(size.0, size.1, RenderConfig::default())?;

    for (state_name, state) in [
        ("normal", WidgetState::Normal),
        ("hover", WidgetState::Hover),
        ("pressed", WidgetState::Pressed),
    ] {
        // Đặt trạng thái cho **mọi** nút để ảnh thể hiện rõ bảng trạng thái.
        for (id, _, _) in &buttons {
            if let Some(widget) = tree.widget_mut(*id) {
                widget.state = state;
            }
        }

        let keys = collect_sprite_keys(&tree);
        let filtered: Vec<_> = keys
            .into_iter()
            .filter(|key| {
                // Chỉ nạp sprite của nút + nền cửa sổ để demo nhẹ hơn.
                true || key.frame == 0
            })
            .collect();
        let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
        atlas.fill_from(&mut source, &filtered);

        let draw_list = build_draw_list(&tree);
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

        let first = buttons.first().map(|(id, _, _)| *id);
        let (frame, color) = first
            .and_then(|id| tree.widget(id))
            .map(|widget| {
                (
                    frame_for_state(widget),
                    button_spec(widget)
                        .and_then(|spec| spec.label)
                        .map(|label| label.color),
                )
            })
            .unwrap_or((0, None));
        println!(
            "{state_name:7}: {} quad, {} chữ, {} batch; nút đầu dùng frame {frame}, màu {color:?}",
            stats.quads_drawn, stats.texts_drawn, stats.batches
        );

        let pixels = readback(&context, size.0, size.1)?;
        let out = PathBuf::from(format!(
            "target/ui_probe/button_{hash:08X}_{state_name}.png"
        ));
        write_png(&out, &pixels, size.0, size.1)?;
        println!("        → {}", out.display());
    }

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
        label: Some("button_demo_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("button_demo_copy"),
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
