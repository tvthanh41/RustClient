use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_render::{
    read_vfs_gbk, ActiveRegionGrid, BlendMode, Effect3eFile, GraphicsContext, GroundTileRef,
    IsometricCamera, MeshFile, MeshId, MeshSubset, MeshVertex, Model3D, RegionCoord, RegionData,
    RenderConfig, SceneItem, SceneLayer, WorFile, WorldMpsCoord, EFFECT_3E_MAGIC_3DE,
    MAT4_IDENTITY, SPR_MAGIC,
};
use jx2_screens::host::startup_fonts;
use jx2_screens::world_renderer::resolve_sfx_virtual_path;
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_ui::render::{append_solid_box, UiRenderer, UiSpriteAtlas};
use jx2_ui::{DrawList, RectI, WidgetId};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, FLAG_TYPE_NONE, MAGIC_PACK,
    PAK_HEADER_SIZE,
};
use jx2_world::{
    RenderFrame, SkillEffectRenderDescriptor, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn base_client_vfs() -> Arc<VirtualFileSystem> {
    static VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(VFS.get_or_init(|| {
        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
        assert!(
            client_path.exists(),
            "real client folder missing: {}",
            client_path.display()
        );
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

const SENTINEL_COLOR: wgpu::Color = wgpu::Color {
    r: 0.90,
    g: 0.10,
    b: 0.80,
    a: 1.0,
};

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("render_frame_perf_offscreen_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn fill_target_with_sentinel(ctx: &GraphicsContext, view: &wgpu::TextureView) {
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("render_frame_perf_sentinel_encoder"),
        });
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("render_frame_perf_sentinel_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(SENTINEL_COLOR),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    ctx.queue().submit(Some(encoder.finish()));
}

fn readback_rgba8(
    ctx: &GraphicsContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("render_frame_perf_readback_staging"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("render_frame_perf_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(Some(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    rx.recv()
        .expect("readback channel closed")
        .expect("staging buffer map failed");

    let mapped = slice
        .get_mapped_range()
        .expect("mapped staging buffer range");
    let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        pixels.extend_from_slice(&mapped[start..end]);
    }
    drop(mapped);
    staging.unmap();
    pixels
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

fn build_solid_spr(width: u16, height: u16, rgb: [u8; 3]) -> Vec<u8> {
    assert!(width <= 255, "single RLE run supports width <= 255");
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&width.to_le_bytes());
    frame_bytes.extend_from_slice(&height.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    for _ in 0..height {
        frame_bytes.push(width as u8);
        frame_bytes.push(255);
        frame_bytes.extend(std::iter::repeat_n(1u8, width as usize));
    }

    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_in_memory_pak(files: &[(&[u8], Vec<u8>)]) -> PakArchive {
    let mut entries: Vec<(u32, u32, u32)> = Vec::with_capacity(files.len());
    let mut data_section = Vec::new();
    for (path, payload) in files {
        let offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
        let len = payload.len() as u32;
        entries.push((hash_bytes(path), offset, len));
        data_section.extend_from_slice(payload);
    }
    entries.sort_by_key(|e| e.0);

    let index_offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
    let mut pak = Vec::with_capacity(index_offset as usize + entries.len() * 16);
    pak.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    pak.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    pak.extend_from_slice(&index_offset.to_le_bytes());
    pak.extend_from_slice(&(PAK_HEADER_SIZE as u32).to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(&[0u8; 12]);
    pak.extend_from_slice(&data_section);
    for (hash, offset, len) in entries {
        pak.extend_from_slice(&hash.to_le_bytes());
        pak.extend_from_slice(&offset.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
        pak.extend_from_slice(&(len | FLAG_TYPE_NONE).to_le_bytes());
    }
    PakArchive::from_bytes(pak).expect("synthetic in-memory PAK must parse")
}

fn build_single_tile_grid(
    map_id: u32,
    tile_path: &[u8],
    vfs: &VirtualFileSystem,
) -> ActiveRegionGrid {
    let wor = WorFile {
        rect_left: 0,
        rect_top: 0,
        rect_right: 0,
        rect_bottom: 0,
        is_indoor: false,
        ambient_color: [255, 255, 255, 255],
        wind_speed: [0.0, 0.0, 0.0],
    };
    let mut grid = ActiveRegionGrid::with_wor(map_id, b"perf_test_map".to_vec(), wor);
    let coord = RegionCoord::new(0, 0);
    let mut region = RegionData::empty(coord);
    region.is_empty = false;
    region
        .ground_tiles
        .push(GroundTileRef::new(0, 0, 0, tile_path.to_vec()));
    grid.insert_region_for_testing(region);
    grid.update_focus(vfs, WorldMpsCoord::new(32, 32, 0))
        .expect("update_focus must activate synthetic region (0, 0)");
    grid
}

fn make_world_quad_mesh(x_min: f32, x_max: f32, y_min: f32, y_max: f32) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [x_min, y_min, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x_max, y_min, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x_max, y_max, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x_min, y_max, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    Arc::new(MeshFile {
        id: MeshId::next(),
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3],
        subsets: vec![MeshSubset {
            index_start: 0,
            index_count: 6,
            material_id: 0,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    })
}

fn expected_clear_rgba() -> [u8; 4] {
    [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ]
}

#[test]
fn single_encoder_world_and_ui_matches_legacy_multi_submit_pixel_for_pixel() {
    let (width, height) = (128u32, 128u32);
    let ctx = GraphicsContext::new_headless(width, height, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");

    let tile_path = br"\maps\perf\blue_tile.spr";
    let pak = build_in_memory_pak(&[(tile_path, build_solid_spr(64, 64, [20, 90, 230]))]);
    let mut mem_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    mem_vfs.add_package(pak);
    let mem_vfs = Arc::new(mem_vfs);

    let grid = build_single_tile_grid(100, tile_path, &mem_vfs);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    // Camera center (64, 64) maps to MPS (0, 0, 0); 64x64 tile at (0, 0) covers screen [64..128, 64..128].
    let mut camera = IsometricCamera::new(width, height);
    camera.look_at(0, 80, Some(5500));

    // Red entity quad covers screen [32..96, 32..96] (overlapping background and terrain).
    let mut frame = RenderFrame::default();
    let mesh = make_world_quad_mesh(-32.0, 32.0, -64.0, 64.0);
    let pose = Model3D::new(Arc::clone(&mesh), None, None).default_bind_pose();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        0.0,
        1,
        mesh,
        pose,
        None,
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );
    frame.scene.sort();

    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid),
        render_frame: Some(&frame),
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: Some((0.0, 0.0)),
        local_attacking: false,
    };

    // Green UI overlay covers screen [52..84, 52..84] (overlapping entity and terrain).
    let ui_color = [20u8, 220, 40, 255];
    let mut draw_list = DrawList::default();
    append_solid_box(
        &mut draw_list,
        WidgetId::new(1, 0),
        RectI::new(52, 52, 32, 32),
        ui_color,
        ui_color,
        RectI::new(0, 0, width as i32, height as i32),
    );

    let atlas = UiSpriteAtlas::new(64);
    let fonts = startup_fonts().expect("startup fonts must load");

    // 1. Single-encoder, single-submit path (mirrors main.rs RedrawRequested).
    let (single_tex, single_view) = create_offscreen_target(&ctx, width, height);
    fill_target_with_sentinel(&ctx, &single_view);

    let mut world_single = WorldGpuRenderer::new(&ctx, (width, height));
    let mut ui_single = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (width, height),
    )
    .expect("UiRenderer initialization failed");

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test_single_frame_encoder"),
        });
    world_single.record_world(&ctx, &mut encoder, &single_view, CLEAR_COLOR, &inputs, 100);
    let single_stats = ui_single.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        &single_view,
        &draw_list,
        &atlas,
        None,
    );
    ctx.queue().submit(Some(encoder.finish()));
    assert!(single_stats.quads_drawn > 0, "UI pass must draw quads");

    // 2. Legacy multi-submit wrapper path.
    let (legacy_tex, legacy_view) = create_offscreen_target(&ctx, width, height);
    fill_target_with_sentinel(&ctx, &legacy_view);

    let mut world_legacy = WorldGpuRenderer::new(&ctx, (width, height));
    let mut ui_legacy = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (width, height),
    )
    .expect("UiRenderer initialization failed");

    world_legacy.render_world(&ctx, &legacy_view, CLEAR_COLOR, &inputs, 100);
    let legacy_stats = ui_legacy.draw(
        ctx.device(),
        ctx.queue(),
        &legacy_view,
        &draw_list,
        &atlas,
        None,
    );
    assert_eq!(single_stats.quads_drawn, legacy_stats.quads_drawn);

    let single_pixels = readback_rgba8(&ctx, &single_tex, width, height);
    let legacy_pixels = readback_rgba8(&ctx, &legacy_tex, width, height);
    assert_eq!(
        single_pixels, legacy_pixels,
        "single-encoder record_world + record_draw output must match multi-submit output pixel-for-pixel"
    );

    // Verify all four visible regions (clear, terrain, entity, UI) rendered real pixels.
    let expected_clear = expected_clear_rgba();
    let clear_px = pixel_at(&single_pixels, width, 4, 4);
    assert!(
        clear_px[0].abs_diff(expected_clear[0]) <= 2
            && clear_px[1].abs_diff(expected_clear[1]) <= 2
            && clear_px[2].abs_diff(expected_clear[2]) <= 2
            && clear_px[3] == 255,
        "clear corner (4, 4) must match CLEAR_COLOR {expected_clear:?}, got {clear_px:?}"
    );

    let terrain_px = pixel_at(&single_pixels, width, 110, 110);
    assert!(
        terrain_px[2] >= 200 && terrain_px[0] <= 40 && terrain_px[3] == 255,
        "terrain-only pixel (110, 110) must show blue terrain tile, got {terrain_px:?}"
    );

    let entity_px = pixel_at(&single_pixels, width, 40, 40);
    assert!(
        entity_px[0] >= 170 && entity_px[1] <= 20 && entity_px[2] <= 20 && entity_px[3] >= 200,
        "entity-only pixel (40, 40) must show red entity mesh, got {entity_px:?}"
    );

    let ui_px = pixel_at(&single_pixels, width, 68, 68);
    assert!(
        ui_px[0].abs_diff(ui_color[0]) <= 2
            && ui_px[1].abs_diff(ui_color[1]) <= 2
            && ui_px[2].abs_diff(ui_color[2]) <= 2
            && ui_px[3] == 255,
        "UI overlay pixel (68, 68) must match UI color {ui_color:?}, got {ui_px:?}"
    );
}

#[test]
fn single_encoder_clears_target_when_terrain_is_skipped_or_empty() {
    let (width, height) = (128u32, 128u32);
    let ctx = GraphicsContext::new_headless(width, height, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, width, height);

    let mem_vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(width, height);
    camera.look_at(0, 80, Some(5500));

    let mut frame = RenderFrame::default();
    let mesh = make_world_quad_mesh(-32.0, 32.0, -64.0, 64.0);
    let pose = Model3D::new(Arc::clone(&mesh), None, None).default_bind_pose();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        0.0,
        1,
        mesh,
        pose,
        None,
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );
    frame.scene.sort();

    let ui_color = [20u8, 220, 40, 255];
    let mut draw_list = DrawList::default();
    append_solid_box(
        &mut draw_list,
        WidgetId::new(2, 0),
        RectI::new(52, 52, 32, 32),
        ui_color,
        ui_color,
        RectI::new(0, 0, width as i32, height as i32),
    );

    let atlas = UiSpriteAtlas::new(64);
    let fonts = startup_fonts().expect("startup fonts must load");
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (width, height));
    let mut ui_renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (width, height),
    )
    .expect("UiRenderer initialization failed");

    let expected_clear = expected_clear_rgba();

    // Case 1: Terrain absent (`region_grid: None`), entity present -> entity pass must carry LoadOp::Clear.
    fill_target_with_sentinel(&ctx, &target_view);
    let entity_only_inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: Some((0.0, 0.0)),
        local_attacking: false,
    };
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test_no_terrain_encoder"),
        });
    world_renderer.record_world(
        &ctx,
        &mut encoder,
        &target_view,
        CLEAR_COLOR,
        &entity_only_inputs,
        100,
    );
    ui_renderer.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        &target_view,
        &draw_list,
        &atlas,
        None,
    );
    ctx.queue().submit(Some(encoder.finish()));

    let pixels_no_terrain = readback_rgba8(&ctx, &target_tex, width, height);
    let bg = pixel_at(&pixels_no_terrain, width, 4, 4);
    assert!(
        bg[0].abs_diff(expected_clear[0]) <= 2
            && bg[1].abs_diff(expected_clear[1]) <= 2
            && bg[2].abs_diff(expected_clear[2]) <= 2
            && bg[3] == 255,
        "background must clear to CLEAR_COLOR when terrain is skipped, got {bg:?}"
    );
    let entity_px = pixel_at(&pixels_no_terrain, width, 40, 40);
    assert!(
        entity_px[0] >= 170 && entity_px[1] <= 20 && entity_px[2] <= 20 && entity_px[3] >= 200,
        "entity pixel (40, 40) must render when terrain is skipped, got {entity_px:?}"
    );

    // Case 2: Both terrain and render_frame absent -> fallback clear pass must still clear sentinel.
    fill_target_with_sentinel(&ctx, &target_view);
    let empty_inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: None,
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test_empty_world_encoder"),
        });
    world_renderer.record_world(
        &ctx,
        &mut encoder,
        &target_view,
        CLEAR_COLOR,
        &empty_inputs,
        116,
    );
    ui_renderer.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        &target_view,
        &draw_list,
        &atlas,
        None,
    );
    ctx.queue().submit(Some(encoder.finish()));

    let pixels_empty = readback_rgba8(&ctx, &target_tex, width, height);
    let bg_empty = pixel_at(&pixels_empty, width, 4, 4);
    assert!(
        bg_empty[0].abs_diff(expected_clear[0]) <= 2
            && bg_empty[1].abs_diff(expected_clear[1]) <= 2
            && bg_empty[2].abs_diff(expected_clear[2]) <= 2
            && bg_empty[3] == 255,
        "background must clear to CLEAR_COLOR when both terrain and frame are absent, got {bg_empty:?}"
    );
    let ui_px = pixel_at(&pixels_empty, width, 68, 68);
    assert!(
        ui_px[0].abs_diff(ui_color[0]) <= 2
            && ui_px[1].abs_diff(ui_color[1]) <= 2
            && ui_px[2].abs_diff(ui_color[2]) <= 2
            && ui_px[3] == 255,
        "UI overlay pixel (68, 68) must render over empty cleared world, got {ui_px:?}"
    );
}

fn build_synthetic_emitter_3e(
    emitter_type: u8,
    base_size: [f32; 2],
    base_height: f32,
    seg_u: u32,
    seg_v: u32,
    spr_path: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut emitter = vec![0u8; 144];
    emitter[0] = emitter_type;
    emitter[4..9].copy_from_slice(b"emit0");
    emitter[0x30..0x34].copy_from_slice(&base_size[0].to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&base_size[1].to_le_bytes());
    emitter[0x38..0x3c].copy_from_slice(&base_height.to_le_bytes());
    emitter[0x3c..0x40].copy_from_slice(&seg_u.to_le_bytes());
    emitter[0x40..0x44].copy_from_slice(&seg_v.to_le_bytes());
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    emitter[0x84..0x88].copy_from_slice(&0x0001_0001u32.to_le_bytes());
    out.extend_from_slice(&emitter);
    out.extend_from_slice(&[0u8; 24]);
    out
}

#[test]
fn repeated_type3_and_type4_3e_vfx_reuse_cached_mesh_ids_and_vfx_scene() {
    let (width, height) = (128u32, 128u32);
    let ctx = GraphicsContext::new_headless(width, height, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, width, height);

    let spr_path = br"\image\effect\sfx\perf_white.spr";
    let sphere_a_path = br"\image\effect\sfx\perf_sphere_a.3e";
    let sphere_b_path = br"\image\effect\sfx\perf_sphere_b.3e";
    let cyl_a_path = br"\image\effect\sfx\perf_cyl_a.3e";
    let cyl_b_path = br"\image\effect\sfx\perf_cyl_b.3e";
    let cyl_c_path = br"\image\effect\sfx\perf_cyl_c.3e";

    let pak = build_in_memory_pak(&[
        (spr_path, build_solid_spr(8, 8, [255, 255, 255])),
        (
            sphere_a_path,
            build_synthetic_emitter_3e(3, [40.0, 0.0], 0.0, 8, 12, spr_path),
        ),
        (
            sphere_b_path,
            build_synthetic_emitter_3e(3, [80.0, 0.0], 0.0, 8, 12, spr_path),
        ),
        (
            cyl_a_path,
            build_synthetic_emitter_3e(4, [20.0, 40.0], 60.0, 12, 0, spr_path),
        ),
        (
            cyl_b_path,
            build_synthetic_emitter_3e(4, [30.0, 60.0], 90.0, 12, 0, spr_path),
        ),
        (
            cyl_c_path,
            build_synthetic_emitter_3e(4, [40.0, 40.0], 60.0, 12, 0, spr_path),
        ),
    ]);
    let mut mem_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    mem_vfs.add_package(pak);
    let mem_vfs = Arc::new(mem_vfs);
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(width, height);
    camera.look_at(0, 80, Some(5500));

    let make_effect = |path: &[u8], elapsed_ms: f32| SkillEffectRenderDescriptor {
        raw_sfx_path: path.to_vec(),
        world_mps: (0, 0),
        height: 0,
        elapsed_ms,
        looping: true,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    };

    let mut renderer = WorldGpuRenderer::new(&ctx, (width, height));

    let eval_single_mesh = |renderer: &mut WorldGpuRenderer,
                            path: &[u8],
                            elapsed_ms: f32|
     -> (Arc<MeshFile>, [[f32; 4]; 4]) {
        let mut frame = RenderFrame::default();
        frame.skill_effects.push(make_effect(path, elapsed_ms));
        let inputs = WorldRenderInputs {
            map_generation: 1,
            camera: &camera,
            region_grid: None,
            render_frame: Some(&frame),
            vfs: Some(&mem_vfs),
            sim: &sim,
            local_pos_mps: Some((0.0, 0.0)),
            local_attacking: false,
        };
        let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);
        assert_eq!(scene.len(), 1, "expected 1 emitted VFX mesh");
        match &scene.items()[0].item {
            SceneItem::Mesh(m) => (Arc::clone(&m.mesh), m.world_transform),
            other => panic!("expected Mesh item, got {other:?}"),
        }
    };

    // Type-3 spheres with different radii but identical (seg_u, seg_v) must share one cached MeshId.
    let (sphere_a0, tf_a0) = eval_single_mesh(&mut renderer, sphere_a_path, 50.0);
    let (sphere_a1, _) = eval_single_mesh(&mut renderer, sphere_a_path, 250.0);
    let (sphere_b, tf_b) = eval_single_mesh(&mut renderer, sphere_b_path, 50.0);
    assert_ne!(sphere_a0.id, MeshId::UNCACHED);
    assert_eq!(sphere_a0.id, sphere_a1.id);
    assert!(Arc::ptr_eq(&sphere_a0, &sphere_a1));
    assert_eq!(sphere_a0.id, sphere_b.id);
    assert!(Arc::ptr_eq(&sphere_a0, &sphere_b));
    assert!(
        (tf_b[0][0] - tf_a0[0][0] * 2.0).abs() < 1e-4,
        "radius 80 sphere transform must scale 2x radius 40"
    );

    // Type-4 frustums with identical (seg_u, ratio) must share one cached MeshId; distinct ratio gets a distinct MeshId.
    let (cyl_a0, _) = eval_single_mesh(&mut renderer, cyl_a_path, 50.0);
    let (cyl_a1, _) = eval_single_mesh(&mut renderer, cyl_a_path, 300.0);
    let (cyl_b, _) = eval_single_mesh(&mut renderer, cyl_b_path, 50.0);
    let (cyl_c, _) = eval_single_mesh(&mut renderer, cyl_c_path, 50.0);
    assert_ne!(cyl_a0.id, MeshId::UNCACHED);
    assert_eq!(cyl_a0.id, cyl_a1.id);
    assert!(Arc::ptr_eq(&cyl_a0, &cyl_a1));
    assert_eq!(cyl_a0.id, cyl_b.id);
    assert!(Arc::ptr_eq(&cyl_a0, &cyl_b));
    assert_ne!(cyl_c.id, MeshId::UNCACHED);
    assert_ne!(cyl_a0.id, cyl_c.id);

    // Live render_world path with base frame.scene entity + active Type-3 & Type-4 VFX:
    // GPU MeshGpuCache must warm on frame 1 and perform 0 uploads on frames 2..=4.
    let mut frame = RenderFrame::default();
    let entity_mesh = make_world_quad_mesh(-32.0, 32.0, -64.0, 64.0);
    let pose = Model3D::new(Arc::clone(&entity_mesh), None, None).default_bind_pose();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        0.0,
        1,
        entity_mesh,
        pose,
        None,
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );
    frame.scene.sort();
    frame.skill_effects.push(make_effect(sphere_a_path, 100.0));
    frame.skill_effects.push(make_effect(cyl_a_path, 100.0));

    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: Some((0.0, 0.0)),
        local_attacking: false,
    };

    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);
    let stats_frame1 = renderer.entity_pipeline_cache_stats();
    assert_eq!(stats_frame1.mesh_cache_len, 3);
    assert_eq!(stats_frame1.mesh_cache_uploads, 3);

    for tick in 1..4u32 {
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100 + tick * 16);
    }
    let stats_steady = renderer.entity_pipeline_cache_stats();
    assert_eq!(
        stats_steady.mesh_cache_uploads, stats_frame1.mesh_cache_uploads,
        "repeated Type-3/4 VFX frames must reuse cached GPU meshes with zero re-uploads"
    );

    let pixels = readback_rgba8(&ctx, &target_tex, width, height);
    let center = pixel_at(&pixels, width, width / 2, height / 2);
    assert_ne!(
        center,
        expected_clear_rgba(),
        "live record_world with vfx_scene must draw visible entity + VFX pixels"
    );
}

#[test]
fn repeated_type6_3e_vfx_reuses_cached_mesh_id_and_bone_map() {
    let vfs = base_client_vfs();
    // Locate a real PAK Type-6 .3e emitter backed by a skeletal (non-morph) .Mesh + .Ani pair.
    let mut found_sfx: Option<Vec<u8>> = None;
    'outer: for res_file in [
        r"\settings\skill\skill_res.txt",
        r"\settings\skill\missle_res.txt",
    ] {
        let Ok(bytes) = vfs.read_file_by_hash(hash_bytes(res_file.as_bytes())) else {
            continue;
        };
        for line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            for cell in line.split(|&b| b == b'\t') {
                let Some(path) = resolve_sfx_virtual_path(cell, false) else {
                    continue;
                };
                if path.len() < 3 || !path[path.len() - 3..].eq_ignore_ascii_case(b".3e") {
                    continue;
                }
                let Ok(fx_bytes) = vfs.read_file_by_hash(hash_bytes(&path)) else {
                    continue;
                };
                let Ok(fx) = Effect3eFile::parse(&fx_bytes) else {
                    continue;
                };
                let has_skeletal_type6 = fx.emitters.iter().any(|e| {
                    if e.emitter_type != 6 {
                        return false;
                    }
                    let Some(mp) = e
                        .mesh_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        return false;
                    };
                    let Some(ap) = e
                        .ani_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        return false;
                    };
                    let Ok(mb) = read_vfs_gbk(&vfs, mp) else {
                        return false;
                    };
                    let Ok(ab) = read_vfs_gbk(&vfs, ap) else {
                        return false;
                    };
                    let Ok(mesh) = MeshFile::parse(&mb) else {
                        return false;
                    };
                    let Ok(ani) = jx2_render::AnimationSetFile::parse(&ab) else {
                        return false;
                    };
                    !mesh.bones.is_empty()
                        && ani.clips.first().is_some_and(|c| c.as_skeletal().is_some())
                });
                if has_skeletal_type6 {
                    found_sfx = Some(path);
                    break 'outer;
                }
            }
        }
    }
    let sfx_path = found_sfx.expect("real client PAK must contain a skeletal Type-6 .3e effect");

    let (width, height) = (128u32, 128u32);
    let ctx = GraphicsContext::new_headless(width, height, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (_target_tex, target_view) = create_offscreen_target(&ctx, width, height);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut camera = IsometricCamera::new(width, height);
    camera.look_at(0, 80, Some(5500));

    let mut renderer = WorldGpuRenderer::new(&ctx, (width, height));

    let make_frame = |elapsed_ms: f32| {
        let mut frame = RenderFrame::default();
        frame.skill_effects.push(SkillEffectRenderDescriptor {
            raw_sfx_path: sfx_path.clone(),
            world_mps: (0, 0),
            height: 0,
            elapsed_ms,
            looping: true,
            crit: false,
            socket_world_transform: None,
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
        frame
    };

    let frame_a = make_frame(100.0);
    let inputs_a = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_a),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((0.0, 0.0)),
        local_attacking: false,
    };
    let scene_a = renderer.compose_scene_queue(&ctx, &inputs_a, &frame_a);
    let meshes_a: Vec<Arc<MeshFile>> = scene_a
        .items()
        .iter()
        .filter_map(|e| match &e.item {
            SceneItem::Mesh(m) if !m.mesh.bones.is_empty() => Some(Arc::clone(&m.mesh)),
            _ => None,
        })
        .collect();
    assert!(!meshes_a.is_empty(), "expected skeletal Type-6 mesh items");

    let frame_b = make_frame(250.0);
    let inputs_b = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_b),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((0.0, 0.0)),
        local_attacking: false,
    };
    let scene_b = renderer.compose_scene_queue(&ctx, &inputs_b, &frame_b);
    let meshes_b: Vec<Arc<MeshFile>> = scene_b
        .items()
        .iter()
        .filter_map(|e| match &e.item {
            SceneItem::Mesh(m) if !m.mesh.bones.is_empty() => Some(Arc::clone(&m.mesh)),
            _ => None,
        })
        .collect();
    assert_eq!(meshes_a.len(), meshes_b.len());
    for (a, b) in meshes_a.iter().zip(meshes_b.iter()) {
        assert_ne!(a.id, MeshId::UNCACHED);
        assert_eq!(a.id, b.id);
        assert!(Arc::ptr_eq(a, b));
    }

    // Live render_world across multiple frames must keep MeshGpuCache warm with zero re-uploads.
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_a, 100);
    let stats_after_first = renderer.entity_pipeline_cache_stats();
    assert!(stats_after_first.mesh_cache_uploads >= meshes_a.len() as u64);

    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_b, 250);
    let stats_after_second = renderer.entity_pipeline_cache_stats();
    assert_eq!(
        stats_after_second.mesh_cache_uploads, stats_after_first.mesh_cache_uploads,
        "repeated Type-6 skeletal VFX frames must not re-upload cached meshes"
    );
}
