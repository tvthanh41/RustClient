//! Tests for `UiSpriteAtlas` dirty sub-rect tracking/upload, bounded `UiRenderer` `text_cache`,
//! and `DawnUiShell::tree_revision` monotonicity.

mod common;

use std::path::Path;
use std::sync::Arc;

use common::CLIENT_DATA_DIR;
use jx2_render::spr::DecodedSprFrame;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_text::{AsfAlphaMode, FontSet};
use jx2_ui::render::{
    AtlasDirtyRect, DrawItem, DrawList, SpriteKey, UiQuad, UiRenderer, UiSpriteAtlas, UiTextCmd,
    MAX_TEXT_CACHE_ENTRIES,
};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader, PointI, RectI, UiEvent, WidgetId};

fn solid_frame(width: u16, height: u16, rgba: [u8; 4]) -> DecodedSprFrame {
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for _ in 0..(width as usize * height as usize) {
        pixels.extend_from_slice(&rgba);
    }
    DecodedSprFrame {
        width,
        height,
        offset_x: 0,
        offset_y: 0,
        rgba: pixels,
    }
}

fn readback(context: &GraphicsContext, width: u32, height: u32) -> Vec<u8> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprite_atlas_dirty_rect_readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = context
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sprite_atlas_dirty_rect_readback_enc"),
        });
    encoder.copy_texture_to_buffer(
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
    context.queue().submit(std::iter::once(encoder.finish()));

    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = context.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    rx.recv().unwrap().unwrap();

    let view = slice.get_mapped_range().unwrap();
    let mut out = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        out.extend_from_slice(&view[start..start + unpadded as usize]);
    }
    drop(view);
    buffer.unmap();
    out
}

fn pixel_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * width + x) * 4) as usize;
    [
        pixels[idx],
        pixels[idx + 1],
        pixels[idx + 2],
        pixels[idx + 3],
    ]
}

#[test]
fn insert_records_exact_dirty_subrects_and_drain_clears_them() {
    let mut atlas = UiSpriteAtlas::new(256);
    assert!(atlas.needs_full_upload());
    assert_eq!(
        atlas.dirty_rects(),
        &[AtlasDirtyRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }]
    );

    atlas.clear_dirty();
    assert!(!atlas.needs_full_upload());
    assert!(atlas.dirty_rects().is_empty());

    let key_a = SpriteKey::new(101, 0);
    let key_b = SpriteKey::new(102, 0);
    let entry_a = atlas
        .insert(key_a, &solid_frame(13, 17, [220, 40, 40, 255]))
        .expect("sprite A fits");
    let entry_b = atlas
        .insert(key_b, &solid_frame(7, 9, [40, 200, 60, 255]))
        .expect("sprite B fits");

    // Duplicate insert and overflow must not record spurious dirty rects.
    assert_eq!(
        atlas.insert(key_a, &solid_frame(13, 17, [220, 40, 40, 255])),
        Some(entry_a)
    );
    assert!(atlas
        .insert(
            SpriteKey::new(999, 0),
            &solid_frame(300, 300, [1, 2, 3, 255])
        )
        .is_none());

    let expected = vec![
        AtlasDirtyRect {
            x: (entry_a.uv[0] * 256.0).round() as u32,
            y: (entry_a.uv[1] * 256.0).round() as u32,
            width: 13,
            height: 17,
        },
        AtlasDirtyRect {
            x: (entry_b.uv[0] * 256.0).round() as u32,
            y: (entry_b.uv[1] * 256.0).round() as u32,
            width: 7,
            height: 9,
        },
    ];
    assert_eq!(atlas.dirty_rects(), expected.as_slice());

    let drained = atlas.drain_dirty_rects();
    assert_eq!(drained, expected);
    assert!(atlas.dirty_rects().is_empty());
    assert!(atlas.drain_dirty_rects().is_empty());
}

#[test]
fn dirty_subrect_upload_renders_identically_to_full_atlas_upload() {
    let Ok(context) = GraphicsContext::new_headless(128, 128, RenderConfig::default()) else {
        return;
    };
    let fonts = FontSet::default();

    let mut atlas = UiSpriteAtlas::new(256);
    let mut renderer_dirty = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (128, 128),
    )
    .expect("UiRenderer::new");
    atlas.clear_dirty();

    // Non-256-byte-aligned widths across multiple shelves exercise row-stride sub-rect uploads.
    let key_red = SpriteKey::new(1, 0);
    let key_green = SpriteKey::new(2, 0);
    let key_blue = SpriteKey::new(3, 0);
    assert!(atlas
        .insert(key_red, &solid_frame(13, 17, [230, 30, 40, 255]))
        .is_some());
    assert!(atlas
        .insert(key_green, &solid_frame(7, 9, [30, 210, 50, 255]))
        .is_some());
    assert!(atlas
        .insert(key_blue, &solid_frame(29, 11, [40, 90, 240, 255]))
        .is_some());

    assert!(!atlas.needs_full_upload());
    assert_eq!(atlas.dirty_rects().len(), 3);

    renderer_dirty.update_sprite_atlas(context.queue(), &mut atlas);
    assert!(atlas.dirty_rects().is_empty());

    let mut draw_list = DrawList::default();
    let full_scissor = RectI::new(0, 0, 128, 128);
    for (idx, (key, dst)) in [
        (key_red, RectI::new(4, 4, 13, 17)),
        (key_green, RectI::new(32, 8, 7, 9)),
        (key_blue, RectI::new(60, 24, 29, 11)),
        (SpriteKey::SOLID, RectI::new(10, 80, 16, 16)),
    ]
    .into_iter()
    .enumerate()
    {
        draw_list.items.push(DrawItem::Quad(UiQuad {
            widget: WidgetId::new(idx as u32 + 1, 0),
            key,
            dst,
            tint: [255, 255, 255, 255],
            scissor: full_scissor,
            stretch: true,
            src: None,
        }));
    }

    let view = context.offscreen_view.as_ref().unwrap();
    let stats_dirty = renderer_dirty.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let pixels_dirty = readback(&context, 128, 128);

    // Compare byte-for-byte against a fresh renderer performing a full-atlas upload.
    let mut renderer_full = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (128, 128),
    )
    .expect("UiRenderer::new full");
    let stats_full = renderer_full.draw(
        context.device(),
        context.queue(),
        view,
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let pixels_full = readback(&context, 128, 128);

    assert_eq!(stats_dirty, stats_full);
    assert_eq!(stats_dirty.quads_drawn, 4);
    assert_eq!(stats_dirty.quads_missing, 0);
    assert_eq!(pixels_dirty, pixels_full);

    // Spot-check rendered colors so the comparison cannot pass on an all-black image.
    assert_eq!(pixel_at(&pixels_dirty, 128, 8, 10), [230, 30, 40, 255]);
    assert_eq!(pixel_at(&pixels_dirty, 128, 35, 12), [30, 210, 50, 255]);
    assert_eq!(pixel_at(&pixels_dirty, 128, 70, 28), [40, 90, 240, 255]);
    assert_eq!(pixel_at(&pixels_dirty, 128, 15, 85), [255, 255, 255, 255]);

    // Verify full-upload rebuild path clears prior GPU pixels and resets `needs_full_upload`.
    let mut rebuilt = UiSpriteAtlas::new(256);
    assert!(rebuilt.needs_full_upload());
    let key_yellow = SpriteKey::new(4, 0);
    assert!(rebuilt
        .insert(key_yellow, &solid_frame(15, 15, [240, 220, 20, 255]))
        .is_some());
    renderer_dirty.update_sprite_atlas(context.queue(), &mut rebuilt);
    assert!(!rebuilt.needs_full_upload());
    assert!(rebuilt.dirty_rects().is_empty());

    let mut rebuild_list = DrawList::default();
    rebuild_list.items.push(DrawItem::Quad(UiQuad {
        widget: WidgetId::new(10, 0),
        key: key_yellow,
        dst: RectI::new(4, 4, 15, 15),
        tint: [255, 255, 255, 255],
        scissor: full_scissor,
        stretch: true,
        src: None,
    }));
    renderer_dirty.draw(
        context.device(),
        context.queue(),
        view,
        &rebuild_list,
        &rebuilt,
        Some(wgpu::Color::BLACK),
    );
    let pixels_rebuilt = readback(&context, 128, 128);
    assert_eq!(pixel_at(&pixels_rebuilt, 128, 8, 10), [240, 220, 20, 255]);
}

#[test]
fn text_cache_is_bounded_at_max_entries_and_evicts_on_overflow() {
    let data_dir = Path::new(CLIENT_DATA_DIR);
    if !data_dir.join("font.pak").exists() {
        eprintln!("skip: font.pak not found");
        return;
    }
    let Ok(fonts) = FontSet::load_from_dir(data_dir, AsfAlphaMode::Exact) else {
        return;
    };
    let Ok(context) = GraphicsContext::new_headless(256, 64, RenderConfig::default()) else {
        return;
    };
    let atlas = UiSpriteAtlas::new(64);
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (256, 64),
    )
    .expect("UiRenderer::new");

    let make_text_list = |label: &str| {
        let mut list = DrawList::default();
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: WidgetId::new(1, 0),
            text: Arc::from(label),
            font: 12,
            color: [255, 255, 255],
            border: None,
            rect: RectI::new(0, 0, 200, 20),
            h_align: 0,
            v_align: 0,
            multiline: false,
            row_space: 0,
            scissor: RectI::new(0, 0, 256, 64),
        }));
        list
    };

    // Fill cache to exact capacity (MAX_TEXT_CACHE_ENTRIES = 2048).
    for i in 0..MAX_TEXT_CACHE_ENTRIES {
        let list = make_text_list(&format!("entry_{i}"));
        let prepared = renderer.build_batches(&list, &atlas);
        assert_eq!(prepared.stats.texts_drawn, 1);
    }
    assert_eq!(renderer.layout_cache_stats(), (0, MAX_TEXT_CACHE_ENTRIES));

    // Re-querying entry_0 at exact capacity must be a cache hit.
    let list_zero = make_text_list("entry_0");
    let _ = renderer.build_batches(&list_zero, &atlas);
    assert_eq!(renderer.layout_cache_stats(), (1, MAX_TEXT_CACHE_ENTRIES));

    // Inserting the (MAX_TEXT_CACHE_ENTRIES + 1)-th unique entry evicts the cache.
    let list_overflow = make_text_list("entry_overflow");
    let _ = renderer.build_batches(&list_overflow, &atlas);
    assert_eq!(
        renderer.layout_cache_stats(),
        (1, MAX_TEXT_CACHE_ENTRIES + 1)
    );

    // entry_0 must now miss because the cache cleared upon exceeding 2048 entries.
    let _ = renderer.build_batches(&list_zero, &atlas);
    assert_eq!(
        renderer.layout_cache_stats(),
        (1, MAX_TEXT_CACHE_ENTRIES + 2)
    );

    // Querying entry_0 again hits the freshly cached Arc entry.
    let _ = renderer.build_batches(&list_zero, &atlas);
    assert_eq!(
        renderer.layout_cache_stats(),
        (2, MAX_TEXT_CACHE_ENTRIES + 2)
    );
}

#[test]
fn shell_tree_revision_bumps_only_on_tree_and_layout_mutations() {
    let doc_a = jx2_ui::parse_layout(b"[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=80\n", 0xA1);
    let doc_b = jx2_ui::parse_layout(b"[Main]\nLeft=10\nTop=10\nWidth=100\nHeight=80\n", 0xB2);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc_a, doc_b]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );

    assert_eq!(shell.tree_revision(), 0);

    // Opening a screen bumps revision.
    assert!(shell.open(0xA1));
    let rev_after_open = shell.tree_revision();
    assert_eq!(rev_after_open, 1);

    // Steady-state tick and pointer movement do not bump revision.
    let _ = shell.tick(16);
    let _ = shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(20, 20),
        },
        32,
    );
    assert_eq!(shell.tree_revision(), rev_after_open);

    // Layout mutations bump revision monotonically.
    assert!(shell.set_screen_position(0xA1, PointI::new(50, 50)));
    assert_eq!(shell.tree_revision(), rev_after_open + 1);

    shell.resize((1024, 768));
    assert_eq!(shell.tree_revision(), rev_after_open + 2);

    assert!(shell.reload_open_screen(0xA1));
    assert_eq!(shell.tree_revision(), rev_after_open + 3);

    // Opening and closing via close_top and smart_esc bump revision.
    assert!(shell.open(0xB2));
    assert_eq!(shell.tree_revision(), rev_after_open + 4);

    assert_eq!(shell.close_top(), Some(0xB2));
    assert_eq!(shell.tree_revision(), rev_after_open + 5);

    assert_eq!(shell.smart_esc(), Some(0xA1));
    assert_eq!(shell.tree_revision(), rev_after_open + 6);

    // Closing when empty is a no-op and does not bump revision.
    assert_eq!(shell.close_top(), None);
    assert_eq!(shell.tree_revision(), rev_after_open + 6);
}
