//! Integration demo render giao diện F3, F4, F5 (Task-10-13).
//!
//! Kiểm chứng tầng render hiển thị hoàn chỉnh visual shell của 3 màn hình cốt lõi:
//! - F3 (Thuộc tính & Trang bị nhân vật): Layout `0x3C652479`
//! - F4 (Hành trang / Túi đồ): Layout `0x2B542C79`
//! - F5 (Kỹ năng võ công): Layout `0x0A535919`
//!
//! Xuất ảnh chụp PNG vào thư mục `docs/assets/FEAT-10/` để đối soát trực quan.

mod common;

use std::path::Path;

use common::{open_ui_pak, CLIENT_DATA_DIR};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    build_draw_list, collect_sprite_keys, DrawList, PakSpriteSource, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{load_all_layouts_from_pak, DawnUiShell, LayoutViewport, RectI, UiRenderer, UiTree};

const F3_ROLE_EQUIP: u32 = 0x3C65_2479;
const F4_BAG: u32 = 0x2B54_2C79;
const F5_SKILLS: u32 = 0x0A53_5919;

fn data_dir() -> &'static Path {
    Path::new(CLIENT_DATA_DIR)
}

fn output_asset_path(filename: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/assets/FEAT-10")
        .join(filename)
}

fn has_fonts() -> bool {
    data_dir().join("font.pak").exists()
}

fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(path).expect("tạo file PNG");
    let mut w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(&mut w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("ghi header PNG");
    writer.write_image_data(rgba).expect("ghi pixel PNG");
}

fn readback(context: &GraphicsContext, width: u32, height: u32) -> Vec<u8> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui_render_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_render_copy"),
        });
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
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
    rx.recv().unwrap().unwrap();

    let data = slice.get_mapped_range().unwrap();
    let mut rgba = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        rgba.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    rgba
}

fn render_draw_list_to_png(
    draw_list: &DrawList,
    sprite_keys: &[jx2_ui::SpriteKey],
    width: u32,
    height: u32,
    output_path: &Path,
) -> usize {
    let mut source = match PakSpriteSource::from_data_dir(data_dir()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("bỏ qua: không mở được sprite source ({e})");
            return 0;
        }
    };
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, sprite_keys);

    let fonts = match FontSet::load_from_dir(data_dir(), AsfAlphaMode::Exact) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("bỏ qua: không tải được font ({e})");
            return 0;
        }
    };

    let context = match GraphicsContext::new_headless(width, height, RenderConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("bỏ qua: không tạo được WGPU headless context ({e})");
            return 0;
        }
    };

    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (width, height),
    )
    .expect("tạo UiRenderer");

    let view = context.offscreen_view.as_ref().unwrap();
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        view,
        draw_list,
        &atlas,
        Some(wgpu::Color {
            r: 0.05,
            g: 0.05,
            b: 0.08,
            a: 1.0,
        }),
    );

    println!(
        "Rendered [{:?}]: quads={}, texts={}, batches={}, vertices={}",
        output_path.file_name().unwrap_or_default(),
        stats.quads_drawn,
        stats.texts_drawn,
        stats.batches,
        stats.vertices
    );

    let pixels = readback(&context, width, height);
    save_png(output_path, width, height, &pixels);

    stats.quads_drawn
}

#[test]
fn render_f3_role_equip_demo() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == F3_ROLE_EQUIP)
        .expect("layout F3 0x3C652479");

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    let root_w = tree.widget(root).unwrap().local.width.max(380);
    let root_h = tree.widget(root).unwrap().local.height.max(450);
    tree.set_local_rect(root, RectI::new(20, 20, root_w, root_h));
    tree.apply_layout(LayoutViewport::new(root_w + 40, root_h + 40));

    let sprite_keys = collect_sprite_keys(&tree);
    let draw_list = build_draw_list(&tree);

    let out = output_asset_path("render_f3_role_equip_0x3C652479.png");
    let quads = render_draw_list_to_png(
        &draw_list,
        &sprite_keys,
        (root_w + 40) as u32,
        (root_h + 40) as u32,
        &out,
    );

    assert!(quads > 0, "F3 phải vẽ được sprite nền và trang bị");
    assert!(out.exists(), "phải xuất file PNG F3");
}

#[test]
fn render_f4_bag_demo() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == F4_BAG)
        .expect("layout F4 0x2B542C79");

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    let root_w = tree.widget(root).unwrap().local.width.max(360);
    let root_h = tree.widget(root).unwrap().local.height.max(440);
    tree.set_local_rect(root, RectI::new(20, 20, root_w, root_h));
    tree.apply_layout(LayoutViewport::new(root_w + 40, root_h + 40));

    let sprite_keys = collect_sprite_keys(&tree);
    let draw_list = build_draw_list(&tree);

    let out = output_asset_path("render_f4_bag_0x2B542C79.png");
    let quads = render_draw_list_to_png(
        &draw_list,
        &sprite_keys,
        (root_w + 40) as u32,
        (root_h + 40) as u32,
        &out,
    );

    assert!(quads > 0, "F4 phải vẽ được khung túi đồ và lưới item");
    assert!(out.exists(), "phải xuất file PNG F4");
}

#[test]
fn render_f5_skills_demo() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == F5_SKILLS)
        .expect("layout F5 0x0A535919");

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    let root_w = tree.widget(root).unwrap().local.width.max(380);
    let root_h = tree.widget(root).unwrap().local.height.max(450);
    tree.set_local_rect(root, RectI::new(20, 20, root_w, root_h));
    tree.apply_layout(LayoutViewport::new(root_w + 40, root_h + 40));

    let sprite_keys = collect_sprite_keys(&tree);
    let draw_list = build_draw_list(&tree);

    let out = output_asset_path("render_f5_skills_0x0A535919.png");
    let quads = render_draw_list_to_png(
        &draw_list,
        &sprite_keys,
        (root_w + 40) as u32,
        (root_h + 40) as u32,
        &out,
    );

    assert!(quads > 0, "F5 phải vẽ được khung kỹ năng");
    assert!(out.exists(), "phải xuất file PNG F5");
}

#[test]
fn render_f3_f4_combined_shell_demo() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let loader = LayoutLoader::from_pak(&pak);
    let mut shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));

    // Mở đồng thời F3 và F4 như trong gameplay
    assert!(shell.open(F3_ROLE_EQUIP), "mở F3 Role Equip");
    assert!(shell.open(F4_BAG), "mở F4 Bag");

    // Đặt vị trí 2 cửa sổ cạnh nhau
    shell.set_screen_position(F3_ROLE_EQUIP, jx2_ui::PointI::new(40, 60));
    shell.set_screen_position(F4_BAG, jx2_ui::PointI::new(460, 60));

    let draw_list = shell.draw_list(0);
    assert!(!draw_list.is_empty(), "DrawList của shell phải có phần tử");

    // Thu thập toàn bộ sprite keys từ tất cả các cây đang mở trong shell
    let mut sprite_keys = Vec::new();
    for screen in shell.screens() {
        sprite_keys.extend(collect_sprite_keys(&screen.tree));
    }
    sprite_keys.sort_unstable_by_key(|k| (k.hash, k.frame));
    sprite_keys.dedup();

    let out = output_asset_path("render_f3_f4_combined_1024x768.png");
    let quads = render_draw_list_to_png(&draw_list, &sprite_keys, 1024, 768, &out);

    assert!(quads > 0, "Phải vẽ được cả 2 cửa sổ F3 và F4 trên màn hình");
    assert!(out.exists(), "phải xuất file PNG kết hợp F3 và F4");
}
