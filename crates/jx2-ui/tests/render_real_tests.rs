//! Kiểm thử tầng render trên **dữ liệu thật**: nạp sprite từ PAK, đóng gói atlas,
//! render headless và đối soát pixel.
//!
//! Test tự bỏ qua khi thiếu client hoặc khi máy không tạo được adapter WGPU.

mod common;

use std::path::Path;

use common::{open_ui_pak, CLIENT_DATA_DIR};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    build_draw_list, collect_sprite_keys, PakSpriteSource, SpriteSource, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{load_all_layouts_from_pak, RectI, UiRenderer, UiTree};

fn data_dir() -> &'static Path {
    Path::new(CLIENT_DATA_DIR)
}

fn has_fonts() -> bool {
    data_dir().join("font.pak").exists()
}

#[test]
fn real_sprites_decode_and_pack_into_atlas() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|doc| doc.hash == 0x002F_184F)
        .expect("layout 0x002F184F");

    let mut source = match PakSpriteSource::from_data_dir(data_dir()) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("bỏ qua: {err}");
            return;
        }
    };
    if source.pak_count() == 0 {
        eprintln!("bỏ qua: không có gói sprite");
        return;
    }

    let tree = UiTree::from_layout(doc);
    let keys = collect_sprite_keys(&tree);
    assert!(!keys.is_empty(), "layout phải có sprite");

    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let added = atlas.fill_from(&mut source, &keys);
    let (hits, misses) = source.hit_miss();
    println!(
        "atlas: {added}/{} khung, hit={hits} miss={misses}",
        keys.len()
    );

    assert!(added > 0, "phải đóng gói được ít nhất 1 khung");
    assert!(
        atlas.overflow().is_empty(),
        "atlas 4096² không được tràn với 1 cửa sổ"
    );
    for key in &keys {
        if let Some(entry) = atlas.entry(*key) {
            assert!(entry.width > 0 && entry.height > 0);
            assert!(entry.uv[2] > entry.uv[0] && entry.uv[3] > entry.uv[1]);
        }
    }
}

#[test]
fn draw_list_of_real_window_matches_widget_inventory() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x76CB_E8C8).unwrap();
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 610, 350));
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

    let list = build_draw_list(&tree);
    println!(
        "0x76CBE8C8: {} mục ({} quad, {} chữ) / {} widget",
        list.len(),
        list.stats.quads,
        list.stats.texts,
        tree.len()
    );
    assert!(list.stats.quads > 10, "phải có nhiều sprite");
    assert!(list.stats.texts > 0, "phải có chữ");
    assert!(list.len() < tree.len(), "không phải widget nào cũng vẽ");
}

#[test]
fn headless_render_of_real_window_produces_pixels() {
    if !has_fonts() {
        eprintln!("bỏ qua: không có font.pak");
        return;
    }
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x002F_184F).unwrap();

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(20, 20, 233, 400));
    tree.apply_layout(jx2_ui::LayoutViewport::new(640, 480));

    let mut source = match PakSpriteSource::from_data_dir(data_dir()) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("bỏ qua: {err}");
            return;
        }
    };
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    if atlas.is_empty() {
        eprintln!("bỏ qua: không nạp được sprite");
        return;
    }

    let fonts = match FontSet::load_from_dir(data_dir(), AsfAlphaMode::Exact) {
        Ok(fonts) => fonts,
        Err(err) => {
            eprintln!("bỏ qua: {err}");
            return;
        }
    };

    let context = match GraphicsContext::new_headless(640, 480, RenderConfig::default()) {
        Ok(context) => context,
        Err(err) => {
            eprintln!("bỏ qua: không có adapter WGPU ({err})");
            return;
        }
    };
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (640, 480),
    )
    .expect("tạo UiRenderer");

    let draw_list = build_draw_list(&tree);
    let view = context.offscreen_view.as_ref().unwrap();
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    println!(
        "render: quad {}/{} thiếu, chữ {}, batch {}, vertex {}",
        stats.quads_drawn, stats.quads_missing, stats.texts_drawn, stats.batches, stats.vertices
    );

    assert!(stats.quads_drawn > 0, "phải vẽ được sprite");
    assert_eq!(
        stats.quads_missing, 0,
        "mọi sprite của cửa sổ phải có trong atlas"
    );
    assert!(stats.texts_drawn > 0, "phải vẽ được chữ");
    assert!(stats.vertices > 0);
    assert!(stats.batches <= stats.quads_drawn + stats.texts_drawn);

    let pixels = readback(&context, 640, 480);
    let lit = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 12 || pixel[1] > 12 || pixel[2] > 12)
        .count();
    println!("pixel không phải nền: {lit}");
    assert!(lit > 2000, "phải có pixel được vẽ thật ({lit})");
}

#[test]
fn rendering_is_deterministic_and_batches_quads() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x002F_184F).unwrap();

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 233, 400));
    tree.apply_layout(jx2_ui::LayoutViewport::new(640, 480));

    let mut source = match PakSpriteSource::from_data_dir(data_dir()) {
        Ok(source) => source,
        Err(_) => return,
    };
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    if atlas.is_empty() {
        return;
    }
    let Ok(fonts) = FontSet::load_from_dir(data_dir(), AsfAlphaMode::Exact) else {
        return;
    };
    let Ok(context) = GraphicsContext::new_headless(640, 480, RenderConfig::default()) else {
        return;
    };
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (640, 480),
    )
    .unwrap();

    let draw_list = build_draw_list(&tree);
    let view = context.offscreen_view.as_ref().unwrap();
    let first = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let pixels_first = readback(&context, 640, 480);
    let second = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let pixels_second = readback(&context, 640, 480);

    assert_eq!(first, second, "hai lượt vẽ phải cho cùng thống kê");
    assert_eq!(pixels_first, pixels_second, "kết quả phải tất định");

    // Cache layout chữ: lượt 2 không được tính lại (hit > 0).
    let (hits, misses) = renderer.layout_cache_stats();
    println!("text cache: hit={hits} miss={misses}");
    assert!(hits > 0, "lượt vẽ thứ hai phải dùng cache layout chữ");
}

#[test]
fn missing_sprite_is_counted_not_panicking() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x002F_184F).unwrap();
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 233, 400));
    tree.apply_layout(jx2_ui::LayoutViewport::new(640, 480));

    let Ok(fonts) = FontSet::load_from_dir(data_dir(), AsfAlphaMode::Exact) else {
        return;
    };
    let Ok(context) = GraphicsContext::new_headless(640, 480, RenderConfig::default()) else {
        return;
    };
    // Atlas rỗng ⇒ mọi quad được tính là "thiếu", không panic.
    let atlas = UiSpriteAtlas::new(256);
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (640, 480),
    )
    .unwrap();

    let draw_list = build_draw_list(&tree);
    let view = context.offscreen_view.as_ref().unwrap();
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    assert_eq!(stats.quads_drawn, 0);
    assert!(stats.quads_missing > 0, "phải đếm số sprite thiếu");
}

#[test]
fn sprite_source_reports_missing_paths() {
    let Ok(source) = PakSpriteSource::from_data_dir(data_dir()) else {
        return;
    };
    if source.pak_count() == 0 {
        return;
    }
    let mut source = source;
    let mut missing = SpriteSource::frame(&mut source, jx2_ui::SpriteKey::new(0xDEAD_BEEF, 0));
    assert!(missing.is_none(), "mã băm rác phải trả None");
    missing = SpriteSource::frame(&mut source, jx2_ui::SpriteKey::new(0xDEAD_BEEF, 0));
    assert!(missing.is_none(), "gọi lần hai vẫn None (cache âm)");
    let (_, misses) = source.hit_miss();
    assert!(misses >= 1);
}

fn readback(context: &GraphicsContext, width: u32, height: u32) -> Vec<u8> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui_test_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut copy = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_test_copy"),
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

#[test]
fn record_draw_matches_draw_pixel_for_pixel_and_supports_clear_on_empty() {
    if !has_fonts() {
        return;
    }
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x002F_184F).unwrap();

    let mut tree = UiTree::from_layout(doc);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(20, 20, 233, 400));
    tree.apply_layout(jx2_ui::LayoutViewport::new(640, 480));

    let mut source = match PakSpriteSource::from_data_dir(data_dir()) {
        Ok(source) => source,
        Err(_) => return,
    };
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut source, &collect_sprite_keys(&tree));
    if atlas.is_empty() {
        return;
    }
    let Ok(fonts) = FontSet::load_from_dir(data_dir(), AsfAlphaMode::Exact) else {
        return;
    };
    let Ok(context) = GraphicsContext::new_headless(640, 480, RenderConfig::default()) else {
        return;
    };
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (640, 480),
    )
    .unwrap();

    let draw_list = build_draw_list(&tree);
    let view = context.offscreen_view.as_ref().unwrap();
    let stats_draw = renderer.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let pixels_draw = readback(&context, 640, 480);

    let mut encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_record_draw_test_enc"),
        });
    let stats_record = renderer.record_draw(
        context.device(),
        context.queue(),
        &mut encoder,
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    context.queue().submit(std::iter::once(encoder.finish()));
    let pixels_record = readback(&context, 640, 480);

    assert_eq!(stats_record, stats_draw);
    assert_eq!(
        pixels_record, pixels_draw,
        "UiRenderer::record_draw must match UiRenderer::draw pixel-for-pixel"
    );

    // Empty draw_list with clear = Some(BLUE) must clear the target; clear = None must preserve it.
    let empty_list = jx2_ui::render::DrawList::default();
    let mut clear_enc = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let empty_stats = renderer.record_draw(
        context.device(),
        context.queue(),
        &mut clear_enc,
        view,
        &empty_list,
        &atlas,
        Some(wgpu::Color::BLUE),
    );
    context.queue().submit(std::iter::once(clear_enc.finish()));
    assert_eq!(empty_stats.vertices, 0);
    let cleared = readback(&context, 640, 480);
    assert_eq!(&cleared[0..4], &[0, 0, 255, 255]);

    let mut noop_enc = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let noop_stats = renderer.record_draw(
        context.device(),
        context.queue(),
        &mut noop_enc,
        view,
        &empty_list,
        &atlas,
        None,
    );
    context.queue().submit(std::iter::once(noop_enc.finish()));
    assert_eq!(noop_stats.vertices, 0);
    let preserved = readback(&context, 640, 480);
    assert_eq!(&preserved[0..4], &[0, 0, 255, 255]);
}
