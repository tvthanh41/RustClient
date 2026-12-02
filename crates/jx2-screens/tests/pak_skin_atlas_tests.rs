use std::{cell::RefCell, path::Path, rc::Rc};

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_ui::render::{
    FontMetrics, PakSpriteSource, SpriteKey, SpriteSource, UiRenderer, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{LayoutLoader, RectI, UiError};
use jx2_vfs::{hash_virtual_path, PakArchive, MAGIC_PACK, PAK_HEADER_SIZE};
use winit::{dpi::PhysicalSize, event::WindowEvent};

const LAYOUT: &str = "/observatory/main.ini";
const BASE_IMAGE: &str = r"\observatory\compact.jpg";
const WIDE_IMAGE: &str = r"\observatory\summit.jpg";
const TITLE: &str = r"\observatory\title.spr";

fn observatory_path() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/observatory.pak"
    ))
}

fn patch_archive(hash: u32, payload: &[u8]) -> PakArchive {
    let data_offset = PAK_HEADER_SIZE as u32;
    let size = payload.len() as u32;
    let mut pak = Vec::new();
    for value in [MAGIC_PACK, 1, data_offset + size, data_offset] {
        pak.extend(value.to_le_bytes());
    }
    pak.resize(PAK_HEADER_SIZE, 0);
    pak.extend(payload);
    for value in [hash, data_offset, size, size] {
        pak.extend(value.to_le_bytes());
    }
    PakArchive::from_bytes(pak).unwrap()
}

#[test]
fn selected_layouts_follow_archive_order_and_admit_untyped_sections() {
    let hash = hash_virtual_path(LAYOUT);
    let base = PakArchive::open(observatory_path()).unwrap();
    let patch = patch_archive(
        hash,
        b"[Main]\nWidth=64\nHeight=32\nLeft=4\nLeft_1024=11\nLeft_1280=21\nLeft_1920=31\n",
    );
    let patched = LayoutLoader::from_archive_hashes(&[hash], [&patch, &base]).unwrap();
    let doc = patched.by_hash(hash).unwrap();
    assert_eq!(doc.stats().typed, 0);
    assert_eq!(doc.section("Main").unwrap().get_i32("Width"), Some(64));

    let unrelated = patch_archive(hash_virtual_path("/unrelated.ini"), b"[Other]\n");
    let fallback = LayoutLoader::from_archive_hashes(&[hash], [&unrelated, &base]).unwrap();
    assert!(fallback.by_hash(hash).unwrap().section("Photo").is_some());

    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(vec![
        ("patch", patch),
        ("base", base),
    ])));
    let mut host = ScreenHost::with_archived_layout((800, 600), source.clone(), hash).unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    for (width, expected_x) in [(800, 4), (1024, 11), (1280, 21), (1920, 31), (800, 4)] {
        host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(width, 600)),
            0,
            &metrics,
        );
        let screen = &host.shell().screens()[0];
        assert_eq!(
            screen.tree.widget(screen.root).unwrap().absolute,
            RectI::new(expected_x, 0, 64, 32)
        );
    }
    assert!(source.borrow().contains(hash_virtual_path(BASE_IMAGE)));

    let invalid = patch_archive(hash, b"not an INI layout");
    assert!(matches!(
        LayoutLoader::from_archive_hashes(&[hash], [&invalid]),
        Err(UiError::EmptyLayout { hash: invalid }) if invalid == hash
    ));
    assert!(matches!(
        LayoutLoader::from_archive_hashes(&[hash], []),
        Err(UiError::EntryNotFound { hash: missing }) if missing == hash
    ));
}

#[test]
fn viewport_selects_the_same_image_for_bounds_draw_commands_and_atlas() {
    let mut source = Rc::new(RefCell::new(
        PakSpriteSource::from_pak_paths(&[observatory_path()]).unwrap(),
    ));
    let mut host =
        ScreenHost::with_archived_layout((800, 600), source.clone(), hash_virtual_path(LAYOUT))
            .unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let base = SpriteKey::from_path(BASE_IMAGE, 0);
    let wide = SpriteKey::from_path(WIDE_IMAGE, 0);
    let title = SpriteKey::from_path(TITLE, 0);

    for (viewport, image, bounds) in [
        ((800, 600), base, RectI::new(342, 124, 414, 276)),
        ((1024, 768), wide, RectI::new(408, 124, 568, 379)),
        ((1280, 800), wide, RectI::new(424, 124, 568, 379)),
        ((1920, 1080), wide, RectI::new(440, 124, 568, 379)),
        ((1024, 700), base, RectI::new(400, 115, 414, 276)),
        ((800, 600), base, RectI::new(342, 124, 414, 276)),
    ] {
        host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(viewport.0, viewport.1)),
            0,
            &metrics,
        );
        let tree = &host.shell().screens()[0].tree;
        assert!(tree.find("Photo_01").is_none());
        let photo = tree.find("Photo").unwrap();
        assert_eq!(tree.widget(photo).unwrap().absolute, bounds);

        let draw = host.draw_list(0, &metrics);
        let quad = draw.quads().find(|quad| quad.widget == photo).unwrap();
        assert_eq!((quad.key, quad.dst), (image, bounds));
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(keys.contains(&image));
        assert!(!keys.contains(&if image == base { wide } else { base }));
        atlas.fill_from(&mut source, &keys);
        assert!(atlas.overflow().is_empty());
        let entry = atlas.entry(image).unwrap();
        assert_eq!(
            (entry.width, entry.height),
            (bounds.width as u32, bounds.height as u32)
        );
        assert_eq!(atlas.entry(title).unwrap().width, 290);
    }
    assert!(source.borrow().hit_miss().0 >= 6);
}

#[test]
fn viewport_jpeg_added_after_renderer_creation_reaches_the_gpu() {
    let context = match GraphicsContext::new_headless(1024, 768, RenderConfig::default()) {
        Ok(context) => context,
        Err(error) => {
            eprintln!("Skipping GPU readback because no graphics adapter is available: {error}");
            return;
        }
    };
    let mut source = Rc::new(RefCell::new(
        PakSpriteSource::from_pak_paths(&[observatory_path()]).unwrap(),
    ));
    let mut host =
        ScreenHost::with_archived_layout((800, 600), source.clone(), hash_virtual_path(LAYOUT))
            .unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let draw = host.draw_list(0, &metrics);
    let keys = host.collect_active_sprite_keys(&draw);
    assert!(atlas.fill_from(&mut source, &keys) >= 5);
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (1024, 768),
    )
    .unwrap();
    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1024, 768)),
        0,
        &metrics,
    );
    let draw = host.draw_list(0, &metrics);
    let keys = host.collect_active_sprite_keys(&draw);
    assert_eq!(atlas.fill_from(&mut source, &keys), 1);
    renderer.update_sprite_atlas(context.queue(), &atlas);
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        context.offscreen_view.as_ref().unwrap(),
        &draw,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    assert_eq!(stats.quads_missing, 0);
    let pixel = read_pixel(&context, 678, 330);
    let frame = source.frame(SpriteKey::from_path(WIDE_IMAGE, 0)).unwrap();
    let offset = (206 * usize::from(frame.width) + 270) * 4;
    assert_eq!(frame.rgba[offset + 3], 255);
    assert_ne!(pixel, [0, 0, 0, 255]);
    for (actual, expected) in pixel.iter().zip(&frame.rgba[offset..offset + 4]) {
        assert!(
            actual.abs_diff(*expected) <= 2,
            "{pixel:?} differs from the decoded JPEG"
        );
    }
}

fn read_pixel(context: &GraphicsContext, x: u32, y: u32) -> [u8; 4] {
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("Archive UI pixel readback"),
        size: 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = context.device().create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: Default::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    context.instance.poll_all(true);
    rx.recv().unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    mapped[..4].try_into().unwrap()
}
