//! Integration tests for terrain batching, 2D frustum culling, and time-of-day ambient lighting.

use jx2_render::{
    ActiveRegionGrid, CameraUniform, GraphicsContext, IsometricCamera, MapList, RenderConfig,
    TerrainBatchBuilder, TerrainRenderer, TerrainTextureAtlas, TileAtlasKey, TimeAmbientTable,
    WorldMpsCoord,
};
use jx2_vfs::{PakArchive, VirtualFileSystem};
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_real_quanzhou_9_regions_terrain_batch_and_culling() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    }

    let maps_pak = client_path.join("data").join("maps.pak");
    assert!(maps_pak.exists());
    let pak = PakArchive::open(&maps_pak).expect("Must open maps.pak");

    let raw_map_list = pak
        .read_file(r"\maps\map_list.ini")
        .expect("Read map_list.ini");
    let map_list = MapList::parse(&raw_map_list).expect("Parse map_list.ini");
    let qz = map_list.get(100).expect("Map 100 Quanzhou");

    let mut vfs = VirtualFileSystem::default();
    vfs.add_package(pak);

    let mut grid = ActiveRegionGrid::open_map(&vfs, qz).expect("Open Quanzhou grid");

    // Center on Quanzhou region (90, 92)
    let center_mps = WorldMpsCoord::new(90 * 512 + 256, 92 * 1024 + 512, 0);
    grid.update_focus(&vfs, center_mps).expect("Update focus");

    assert_eq!(grid.active_coords().len(), 9, "Must have 9 active regions");

    // Prepare Atlas with fallback tiles for all unique tile keys in the 9 regions
    let ctx = GraphicsContext::new_headless(800, 600, RenderConfig::default())
        .expect("Init headless context");
    let mut atlas = TerrainTextureAtlas::new(2048, 2048, Some(ctx.device()));
    let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);

    for region in grid.active_regions() {
        for tile in &region.ground_tiles {
            let key = TileAtlasKey::from_path_bytes(&tile.spr_path_bytes, tile.frame_index);
            let _ = atlas.upload_tile(Some(ctx.queue()), key, 64, 64, &fallback_rgba);
        }
    }

    // Camera 800x600 centered on center_mps
    let mut camera_800 = IsometricCamera::new(800, 600);
    camera_800.look_at(center_mps.x, center_mps.y, None);

    let mut builder = TerrainBatchBuilder::new();
    let vertices_800 = builder
        .build_visible_quads(&grid, &camera_800, &atlas)
        .to_vec();
    let quads_800 = vertices_800.len() / 4;

    // Total possible tiles across 9 regions is 9 * 64 = 576.
    // In 800x600 viewport, Frustum Culling should cull more than half of the 576 tiles.
    assert!(
        quads_800 > 0 && quads_800 < 576,
        "Visible quads in 800x600 must be culled (got {quads_800} of 576)"
    );

    // Verify all generated quad vertices intersect 800x600 viewport
    for q in 0..quads_800 {
        let base = q * 4;
        let v0 = vertices_800[base];
        let v2 = vertices_800[base + 2];
        let x0 = v0.pos[0];
        let y0 = v0.pos[1];
        let x1 = v2.pos[0];
        let y1 = v2.pos[1];

        assert!(
            x1 >= 0.0 && x0 <= 800.0 && y1 >= 0.0 && y0 <= 600.0,
            "Quad {q} at ({x0}, {y0}, {x1}, {y1}) must intersect 800x600 viewport"
        );
    }

    // Now test 1024x768 viewport: larger area must include strictly more visible quads!
    let mut camera_1024 = IsometricCamera::new(1024, 768);
    camera_1024.look_at(center_mps.x, center_mps.y, None);

    let vertices_1024 = builder.build_visible_quads(&grid, &camera_1024, &atlas);
    let quads_1024 = vertices_1024.len() / 4;

    assert!(
        quads_1024 > quads_800,
        "1024x768 viewport must contain more visible quads than 800x600 (got {quads_1024} vs {quads_800})"
    );
    assert!(
        quads_1024 <= 576,
        "1024x768 cannot exceed total active tiles 576"
    );

    // Test GPU Render Pipeline with the culled batch
    let mut renderer = TerrainRenderer::new(&ctx, 4096);
    let table = TimeAmbientTable::default();
    let ambient = table.sample_ambient_color(12.0, grid.wor());

    let uniform = CameraUniform {
        viewport_size: [800.0, 600.0],
        _padding: [0.0; 2],
        ambient_rgba: ambient,
    };

    let target_view = ctx.offscreen_view.as_ref().unwrap();
    renderer
        .render_batch(&ctx, target_view, &atlas, uniform, &vertices_800)
        .expect("Render batch of 9-region terrain must succeed on GPU");

    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
}

#[test]
fn game_minute_and_hour_from_server_frame_wrap_at_144000() {
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(0), 0);
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(99), 0);
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(100), 1);
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(72_000), 720);
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(144_000), 0);
    assert_eq!(TimeAmbientTable::game_minute_from_server_frame(144_100), 1);

    assert!((TimeAmbientTable::hour_of_day_from_server_frame(0) - 0.0).abs() < 1e-6);
    assert!((TimeAmbientTable::hour_of_day_from_server_frame(72_000) - 12.0).abs() < 1e-6);
    assert!((TimeAmbientTable::hour_of_day_from_server_frame(144_000) - 0.0).abs() < 1e-6);
}

fn readback_offscreen_rgba8(ctx: &GraphicsContext) -> Vec<u8> {
    let (width, height) = ctx.viewport_size;
    let target = ctx
        .offscreen_target
        .as_ref()
        .expect("headless context must own offscreen_target");
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;

    let readback = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("terrain_test_readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("terrain_test_readback_enc"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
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
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());

    let mapped = slice.get_mapped_range().expect("mapped readback buffer");
    let mut out = vec![0u8; (unpadded * height) as usize];
    for y in 0..height as usize {
        let src = y * padded as usize;
        let dst = y * unpadded as usize;
        out[dst..dst + unpadded as usize].copy_from_slice(&mapped[src..src + unpadded as usize]);
    }
    drop(mapped);
    readback.unmap();
    out
}

fn pixel_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * width + x) * 4) as usize;
    [
        pixels[off],
        pixels[off + 1],
        pixels[off + 2],
        pixels[off + 3],
    ]
}

fn make_quad(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    uv: jx2_render::UvRect,
) -> [jx2_render::TerrainQuadVertex; 4] {
    use jx2_render::TerrainQuadVertex;
    [
        TerrainQuadVertex::new([x0, y0], [uv.u0, uv.v0], [1.0; 4]),
        TerrainQuadVertex::new([x1, y0], [uv.u1, uv.v0], [1.0; 4]),
        TerrainQuadVertex::new([x1, y1], [uv.u1, uv.v1], [1.0; 4]),
        TerrainQuadVertex::new([x0, y1], [uv.u0, uv.v1], [1.0; 4]),
    ]
}

#[test]
fn terrain_renderer_caches_bind_group_grows_u32_buffers_and_records_into_shared_encoder() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext must initialize");
    let view = ctx.offscreen_view.as_ref().unwrap();
    let mut renderer = TerrainRenderer::new(&ctx, 2);
    assert_eq!(renderer.quad_capacity(), 2);
    assert_eq!(renderer.bind_group_creates(), 0);

    let mut atlas_red = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    let red_alloc = atlas_red
        .upload_tile(
            Some(ctx.queue()),
            TileAtlasKey::new(1, 0),
            16,
            16,
            &[255, 0, 0, 255].repeat(16 * 16),
        )
        .expect("upload red tile");

    let mut atlas_blue = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    let blue_alloc = atlas_blue
        .upload_tile(
            Some(ctx.queue()),
            TileAtlasKey::new(2, 0),
            16,
            16,
            &[0, 0, 255, 255].repeat(16 * 16),
        )
        .expect("upload blue tile");

    let uniform = CameraUniform {
        viewport_size: [128.0, 128.0],
        _padding: [0.0; 2],
        ambient_rgba: [1.0; 4],
    };

    // 1. Repeated record_batch with same atlas must reuse the cached BindGroup.
    let quad_red = make_quad(16.0, 16.0, 48.0, 48.0, red_alloc.uv);
    for _ in 0..2 {
        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        renderer
            .record_batch(
                &ctx,
                &mut encoder,
                view,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                &atlas_red,
                uniform,
                &quad_red,
            )
            .expect("record_batch red must succeed");
        ctx.queue().submit(std::iter::once(encoder.finish()));
    }
    assert_eq!(renderer.bind_group_creates(), 1);
    let px = pixel_at(&readback_offscreen_rgba8(&ctx), 128, 32, 32);
    assert!(
        px[0] > 200 && px[1] < 20 && px[2] < 20,
        "expected red, got {px:?}"
    );

    // 2. Switching to a different TerrainTextureAtlas must invalidate and recreate BindGroup.
    let quad_blue = make_quad(16.0, 16.0, 48.0, 48.0, blue_alloc.uv);
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer
        .record_batch(
            &ctx,
            &mut encoder,
            view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &atlas_blue,
            uniform,
            &quad_blue,
        )
        .expect("record_batch blue must succeed");
    ctx.queue().submit(std::iter::once(encoder.finish()));
    assert_eq!(renderer.bind_group_creates(), 2);
    let px = pixel_at(&readback_offscreen_rgba8(&ctx), 128, 32, 32);
    assert!(
        px[0] < 20 && px[1] < 20 && px[2] > 200,
        "expected blue, got {px:?}"
    );

    // 3. Grow beyond u16 vertex index boundary (17,000 quads = 68,000 vertices > 65,535) in one pass.
    let total_quads = 17_000usize;
    let mut big_batch = Vec::with_capacity(total_quads * 4);
    let offscreen_quad = make_quad(-10.0, -10.0, -2.0, -2.0, red_alloc.uv);
    for _ in 0..(total_quads - 1) {
        big_batch.extend_from_slice(&offscreen_quad);
    }
    big_batch.extend_from_slice(&make_quad(64.0, 64.0, 96.0, 96.0, red_alloc.uv));

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer
        .record_batch(
            &ctx,
            &mut encoder,
            view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &atlas_red,
            uniform,
            &big_batch,
        )
        .expect("record_batch >16384 quads must grow u32 VB/IB cleanly");
    ctx.queue().submit(std::iter::once(encoder.finish()));
    assert!(renderer.quad_capacity() >= total_quads);
    assert_eq!(renderer.bind_group_creates(), 3);
    let big_pixels = readback_offscreen_rgba8(&ctx);
    let last_quad_px = pixel_at(&big_pixels, 128, 80, 80);
    assert!(
        last_quad_px[0] > 200 && last_quad_px[1] < 20 && last_quad_px[2] < 20,
        "17,000th quad (u32 vertex index > 65535) must render red, got {last_quad_px:?}"
    );
    assert_eq!(pixel_at(&big_pixels, 128, 4, 4), [0, 0, 0, 255]);

    // 4. Empty batch with LoadOp::Clear clears target; empty batch with LoadOp::Load preserves it.
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer
        .record_batch(
            &ctx,
            &mut encoder,
            view,
            wgpu::LoadOp::Clear(wgpu::Color::GREEN),
            &atlas_red,
            uniform,
            &[],
        )
        .expect("empty Clear batch must succeed");
    ctx.queue().submit(std::iter::once(encoder.finish()));
    assert_eq!(
        pixel_at(&readback_offscreen_rgba8(&ctx), 128, 80, 80),
        [0, 255, 0, 255]
    );

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer
        .record_batch(
            &ctx,
            &mut encoder,
            view,
            wgpu::LoadOp::Load,
            &atlas_red,
            uniform,
            &[],
        )
        .expect("empty Load batch must succeed");
    ctx.queue().submit(std::iter::once(encoder.finish()));
    assert_eq!(
        pixel_at(&readback_offscreen_rgba8(&ctx), 128, 80, 80),
        [0, 255, 0, 255]
    );

    // 5. CPU-only atlas without GPU texture view must return Err on non-empty batch.
    let cpu_only_atlas = TerrainTextureAtlas::new(64, 64, None);
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let err = renderer.record_batch(
        &ctx,
        &mut encoder,
        view,
        wgpu::LoadOp::Load,
        &cpu_only_atlas,
        uniform,
        &quad_red,
    );
    assert!(err.is_err(), "CPU-only atlas must fail record_batch");
}
