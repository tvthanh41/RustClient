use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_combat::MissilePhase;
use jx2_render::{
    clear_color_target, ActiveRegionGrid, BlendMode, GraphicsContext, GroundTileRef,
    IsometricCamera, MeshFile, MeshSubset, MeshVertex, Model3D, RegionCoord, RegionData,
    RenderConfig, SceneLayer, WorFile, WorldMpsCoord, EFFECT_3E_MAGIC_3DE, MAT4_IDENTITY,
    SPR_MAGIC,
};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_ui::render::{
    append_solid_box, FontMetrics, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{DrawList, RectI, WidgetId};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, FLAG_TYPE_NONE, MAGIC_PACK,
    PAK_HEADER_SIZE,
};
use jx2_world::{
    MissileRenderDescriptor, RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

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

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("world_gpu_composite_offscreen_target"),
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
        label: Some("world_gpu_composite_readback_staging"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("world_gpu_composite_readback_encoder"),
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
    ctx.queue().submit(std::iter::once(encoder.finish()));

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

#[test]
fn headless_world_renders_before_ui_overlay() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);

    let vfs = base_client_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    // Focus camera at (500, 500) with zoom 5500 (scale = 1.0); camera center maps to MPS (500, 420).
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    // World quad projects to screen [32..96, 32..96] with bright red tint.
    let mut frame = RenderFrame::default();
    let mesh = make_world_quad_mesh(468.0, 532.0, 356.0, 484.0);
    let pose = Model3D::new(Arc::clone(&mesh), None, None).default_bind_pose();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        420.0,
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
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);

    // Draw a partial green UI panel at [48..88, 48..88] with clear = None (LoadOp::Load).
    let atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let fonts = startup_fonts().expect("startup fonts must load");
    let mut ui_renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (128, 128),
    )
    .expect("UiRenderer initialization failed");

    let ui_color = [20u8, 220, 40, 255];
    let mut draw_list = DrawList::default();
    append_solid_box(
        &mut draw_list,
        WidgetId::new(1, 0),
        RectI::new(48, 48, 40, 40),
        ui_color,
        ui_color,
        RectI::new(0, 0, 128, 128),
    );
    let stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &target_view,
        &draw_list,
        &atlas,
        None,
    );
    assert!(
        stats.quads_drawn > 0,
        "UI panel must draw at least one quad"
    );

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);

    let expected_clear = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    for (x, y) in [(4, 4), (120, 120)] {
        let bg = pixel_at(&pixels, 128, x, y);
        assert!(
            bg[0].abs_diff(expected_clear[0]) <= 2
                && bg[1].abs_diff(expected_clear[1]) <= 2
                && bg[2].abs_diff(expected_clear[2]) <= 2
                && bg[3] == 255,
            "background pixel ({x}, {y}) must match CLEAR_COLOR {expected_clear:?}, got {bg:?}"
        );
    }

    for (x, y) in [(36, 36), (92, 92)] {
        let world_px = pixel_at(&pixels, 128, x, y);
        assert!(
            world_px[0] >= 170 && world_px[1] <= 20 && world_px[2] <= 20 && world_px[3] >= 200,
            "world pixel ({x}, {y}) outside UI rect must preserve non-clear red world color, got {world_px:?}"
        );
    }

    let ui_px = pixel_at(&pixels, 128, 64, 64);
    assert!(
        ui_px[0].abs_diff(ui_color[0]) <= 2
            && ui_px[1].abs_diff(ui_color[1]) <= 2
            && ui_px[2].abs_diff(ui_color[2]) <= 2
            && ui_px[3] == 255,
        "UI rect pixel (64, 64) must match UI color {ui_color:?}, got {ui_px:?}"
    );
}

#[test]
fn headless_world_renderer_resize_and_teardown_are_safe() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");

    let vfs = base_client_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    assert_eq!(world_renderer.viewport(), (128, 128));

    // Zero-dimension resize (window minimized) must be a no-op and never allocate a 0x0 depth texture.
    world_renderer.resize(ctx.device(), 0, 0);
    assert_eq!(world_renderer.viewport(), (128, 128));

    world_renderer.resize(ctx.device(), 256, 192);
    assert_eq!(world_renderer.viewport(), (256, 192));

    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 192);

    let mut camera = IsometricCamera::new(256, 192);
    camera.look_at(500, 500, Some(5500));

    let mut frame = RenderFrame::default();
    let mesh = make_world_quad_mesh(468.0, 532.0, 356.0, 484.0);
    let pose = Model3D::new(Arc::clone(&mesh), None, None).default_bind_pose();
    frame.scene.push_mesh(
        SceneLayer::WorldEntity,
        420.0,
        1,
        mesh,
        pose,
        None,
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [0.2, 0.6, 1.0, 1.0],
    );
    frame.scene.sort();

    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: true,
    };

    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 132);

    let pixels = readback_rgba8(&ctx, &target_tex, 256, 192);
    let center = pixel_at(&pixels, 256, 128, 96);
    assert!(
        center[2] >= 170 && center[3] >= 200,
        "resized (256, 192) render must draw mesh at viewport center, got {center:?}"
    );

    world_renderer.clear_map_cache();
    drop(world_renderer);
}

#[test]
fn headless_login_and_preview_preserve_clear_pass() {
    let (width, height) = (800, 600);
    let ctx = GraphicsContext::new_headless(width, height, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, width, height);

    let atlas = UiSpriteAtlas::new(64);
    let fonts = startup_fonts().expect("startup fonts must load");
    let mut ui_renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (width, height),
    )
    .expect("UiRenderer initialization failed");

    let expected_clear = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    let sentinel = wgpu::Color {
        r: 0.9,
        g: 0.1,
        b: 0.8,
        a: 1.0,
    };

    // Login screen: world_render_inputs() is None and UiRenderer clears to CLEAR_COLOR without WorldGpuRenderer.
    clear_color_target(ctx.device(), ctx.queue(), &target_view, sentinel);
    let login_host = ScreenHost::with_login((width, height), Vec::new(), None)
        .expect("Login ScreenHost initialization failed");
    assert!(
        login_host.world_render_inputs().is_none(),
        "Login screen must not emit WorldRenderInputs"
    );
    let metrics = FontMetrics::new(&fonts);
    let login_draw_list = login_host.draw_list(0, &metrics);
    let login_stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &target_view,
        &login_draw_list,
        &atlas,
        Some(CLEAR_COLOR),
    );
    assert!(
        login_stats.quads_drawn > 0,
        "Login DrawList must render at least one quad"
    );
    let login_pixels = readback_rgba8(&ctx, &target_tex, width, height);
    for (x, y) in [(4, 4), (width - 5, height - 5)] {
        let px = pixel_at(&login_pixels, width, x, y);
        assert!(
            px[0].abs_diff(expected_clear[0]) <= 2
                && px[1].abs_diff(expected_clear[1]) <= 2
                && px[2].abs_diff(expected_clear[2]) <= 2
                && px[3] == 255,
            "Login non-UI pixel ({x}, {y}) must match CLEAR_COLOR {expected_clear:?}, got {px:?}"
        );
    }

    // Preview-UI pass: partial DrawList rendered with Some(CLEAR_COLOR) and no WorldGpuRenderer.
    clear_color_target(ctx.device(), ctx.queue(), &target_view, sentinel);
    let preview_color = [40u8, 180, 220, 255];
    let mut preview_draw_list = DrawList::default();
    append_solid_box(
        &mut preview_draw_list,
        WidgetId::new(2, 0),
        RectI::new(100, 100, 160, 120),
        preview_color,
        preview_color,
        RectI::new(0, 0, width as i32, height as i32),
    );
    let preview_stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &target_view,
        &preview_draw_list,
        &atlas,
        Some(CLEAR_COLOR),
    );
    assert!(
        preview_stats.quads_drawn > 0,
        "Preview DrawList must render at least one quad"
    );
    let preview_pixels = readback_rgba8(&ctx, &target_tex, width, height);
    for (x, y) in [(4, 4), (width - 5, height - 5)] {
        let px = pixel_at(&preview_pixels, width, x, y);
        assert!(
            px[0].abs_diff(expected_clear[0]) <= 2
                && px[1].abs_diff(expected_clear[1]) <= 2
                && px[2].abs_diff(expected_clear[2]) <= 2
                && px[3] == 255,
            "Preview non-UI pixel ({x}, {y}) must match CLEAR_COLOR {expected_clear:?}, got {px:?}"
        );
    }
    let ui_px = pixel_at(&preview_pixels, width, 180, 160);
    assert!(
        ui_px[0].abs_diff(preview_color[0]) <= 2
            && ui_px[1].abs_diff(preview_color[1]) <= 2
            && ui_px[2].abs_diff(preview_color[2]) <= 2
            && ui_px[3] == 255,
        "Preview UI pixel (180, 160) must match preview color {preview_color:?}, got {ui_px:?}"
    );
}

fn build_solid_4x4_spr(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes()); // width
    out.extend_from_slice(&4u16.to_le_bytes()); // height
    out.extend_from_slice(&0u16.to_le_bytes()); // center_x
    out.extend_from_slice(&0u16.to_le_bytes()); // center_y
    out.extend_from_slice(&1u16.to_le_bytes()); // frame_count
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&1u16.to_le_bytes()); // interval
    out.extend_from_slice(&[0u8; 12]); // reserved

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&4u16.to_le_bytes()); // fw
    frame_bytes.extend_from_slice(&4u16.to_le_bytes()); // fh
    frame_bytes.extend_from_slice(&0i16.to_le_bytes()); // ox
    frame_bytes.extend_from_slice(&0i16.to_le_bytes()); // oy
    for _ in 0..4 {
        frame_bytes.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }

    out.extend_from_slice(&0u32.to_le_bytes()); // SPROFFS offset
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes()); // SPROFFS length
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_single_billboard_3e(spr_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes()); // version
    out.extend_from_slice(&1u32.to_le_bytes()); // num_emitters
    out.extend_from_slice(&1000u32.to_le_bytes()); // duration_ms
    out.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    out.extend_from_slice(&[0u8; 12]); // header padding to 32 bytes

    let mut emitter = vec![0u8; 440];
    emitter[0] = 6; // billboard/sprite emitter
    emitter[4..9].copy_from_slice(b"flare");
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    out.extend_from_slice(&emitter);

    // 6 empty keyframe track counts
    out.extend_from_slice(&[0u8; 24]);
    out
}

#[test]
fn headless_active_missile_renders_between_clear_and_ui() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);

    let vfs = base_client_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    // Focus camera at (500, 500) with zoom 5500 (scale = 1.0); MPS (500, 420, 0) projects to (64, 64).
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let mut frame = RenderFrame::default();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 42,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: Vec::new(),
    });

    let inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);

    // Smaller UI panel centered inside the 24x24 missile rect [52..76, 52..76].
    let atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let fonts = startup_fonts().expect("startup fonts must load");
    let mut ui_renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (128, 128),
    )
    .expect("UiRenderer initialization failed");

    let ui_color = [20u8, 80, 230, 255];
    let mut draw_list = DrawList::default();
    append_solid_box(
        &mut draw_list,
        WidgetId::new(10, 0),
        RectI::new(60, 60, 12, 12),
        ui_color,
        ui_color,
        RectI::new(0, 0, 128, 128),
    );
    let stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &target_view,
        &draw_list,
        &atlas,
        None,
    );
    assert!(
        stats.quads_drawn > 0,
        "UI panel must draw at least one quad"
    );

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let expected_clear = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];

    // Background outside missile rect remains CLEAR_COLOR.
    for (x, y) in [(4, 4), (120, 120)] {
        let bg = pixel_at(&pixels, 128, x, y);
        assert!(
            bg[0].abs_diff(expected_clear[0]) <= 2
                && bg[1].abs_diff(expected_clear[1]) <= 2
                && bg[2].abs_diff(expected_clear[2]) <= 2
                && bg[3] == 255,
            "background pixel ({x}, {y}) must match CLEAR_COLOR {expected_clear:?}, got {bg:?}"
        );
    }

    // Missile projection outside the smaller UI panel has bright non-clear Fly additive color.
    for (x, y) in [(55, 55), (73, 73)] {
        let px = pixel_at(&pixels, 128, x, y);
        assert!(
            px[0] >= 170 && px[1] >= 140 && px[2] <= 100 && px[3] == 255,
            "missile pixel ({x}, {y}) outside UI rect must show golden Fly color, got {px:?}"
        );
    }

    // UI panel overwrites the missile pixels beneath it.
    let ui_px = pixel_at(&pixels, 128, 66, 66);
    assert!(
        ui_px[0].abs_diff(ui_color[0]) <= 2
            && ui_px[1].abs_diff(ui_color[1]) <= 2
            && ui_px[2].abs_diff(ui_color[2]) <= 2
            && ui_px[3] == 255,
        "UI pixel (66, 66) must match UI panel color {ui_color:?}, got {ui_px:?}"
    );

    // Empty-missile frame with empty scene remains CLEAR_COLOR everywhere.
    let empty_frame = RenderFrame::default();
    let empty_inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&empty_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &empty_inputs, 132);

    let empty_pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    for (x, y) in [(4, 4), (55, 55), (64, 64), (73, 73)] {
        let px = pixel_at(&empty_pixels, 128, x, y);
        assert!(
            px[0].abs_diff(expected_clear[0]) <= 2
                && px[1].abs_diff(expected_clear[1]) <= 2
                && px[2].abs_diff(expected_clear[2]) <= 2
                && px[3] == 255,
            "empty-missile pixel ({x}, {y}) must remain CLEAR_COLOR {expected_clear:?}, got {px:?}"
        );
    }
}

#[test]
fn headless_missile_spr_and_3e_textures_render_and_missing_falls_back() {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_missile_gpu_test_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");
    std::fs::create_dir_all(temp_dir.join("effect/missile")).expect("create effect dir");

    std::fs::write(
        temp_dir.join("spr/missile/cyan.spr"),
        build_solid_4x4_spr([0, 240, 240]),
    )
    .expect("write cyan.spr");
    std::fs::write(
        temp_dir.join("spr/missile/magenta.spr"),
        build_solid_4x4_spr([240, 0, 240]),
    )
    .expect("write magenta.spr");
    std::fs::write(
        temp_dir.join("effect/missile/bolt.3e"),
        build_single_billboard_3e(br"\spr\missile\magenta.spr"),
    )
    .expect("write bolt.3e");

    let disk_vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let ctx = GraphicsContext::new_headless(192, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 192, 128);

    // Camera center is (96, 64) for MPS (500, 420, 0) at zoom 5500 (scale = 1.0).
    let mut camera = IsometricCamera::new(192, 128);
    camera.look_at(500, 500, Some(5500));

    let mut frame = RenderFrame::default();
    // Direct .spr at left (screen x = 48, y = 64)
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 1,
        phase: MissilePhase::Fly,
        world_mps: (452, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\spr\missile\cyan.spr".to_vec(),
    });
    // .3e referencing magenta.spr at center (screen x = 96, y = 64)
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 2,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\bolt.3e".to_vec(),
    });
    // Missing asset in Collision phase at right (screen x = 144, y = 64)
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 3,
        phase: MissilePhase::Collision,
        world_mps: (548, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\missing.3e".to_vec(),
    });

    let inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&disk_vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (192, 128));
    // Render twice to exercise cached texture + missing_textures fast paths as well.
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 116);

    let pixels = readback_rgba8(&ctx, &target_tex, 192, 128);

    let cyan_px = pixel_at(&pixels, 192, 48, 64);
    assert!(
        cyan_px[0] <= 25 && cyan_px[1] >= 220 && cyan_px[2] >= 220 && cyan_px[3] == 255,
        "direct .spr missile at (48, 64) must render cyan texture, got {cyan_px:?}"
    );

    let magenta_px = pixel_at(&pixels, 192, 96, 64);
    assert!(
        magenta_px[0] >= 220 && magenta_px[1] <= 30 && magenta_px[2] >= 220 && magenta_px[3] == 255,
        ".3e missile at (96, 64) must render magenta texture from emitter spr_path, got {magenta_px:?}"
    );

    let collision_px = pixel_at(&pixels, 192, 144, 64);
    assert!(
        collision_px[0] >= 180
            && collision_px[1] >= 60
            && collision_px[1] <= 140
            && collision_px[2] <= 80
            && collision_px[3] == 255,
        "missing .3e Collision missile at (144, 64) must render red-orange fallback, got {collision_px:?}"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

fn build_solid_spr(width: u16, height: u16, rgb: [u8; 3]) -> Vec<u8> {
    assert!(width <= 255, "single RLE run supports width <= 255");
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // center_x
    out.extend_from_slice(&0u16.to_le_bytes()); // center_y
    out.extend_from_slice(&1u16.to_le_bytes()); // frame_count
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&1u16.to_le_bytes()); // interval
    out.extend_from_slice(&[0u8; 12]); // reserved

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
    let mut grid = ActiveRegionGrid::with_wor(map_id, b"test_map".to_vec(), wor);
    let coord = RegionCoord::new(0, 0);
    let mut region = RegionData::empty(coord);
    region.is_empty = false;
    region.ground_tiles.push(GroundTileRef {
        tile_x: 0,
        tile_y: 0,
        frame_index: 0,
        spr_path_bytes: tile_path.to_vec(),
    });
    grid.insert_region_for_testing(region);
    grid.update_focus(vfs, WorldMpsCoord::new(32, 32, 0))
        .expect("update_focus must activate synthetic region (0, 0)");
    grid
}

#[test]
fn headless_map_switch_and_clear_map_cache_reset_terrain_atlas() {
    let tile_a_path = br"\maps\test\tile_a.spr";
    let tile_b_path = br"\maps\test\tile_b.spr";
    let pak = build_in_memory_pak(&[
        (tile_a_path, build_solid_spr(64, 64, [240, 40, 20])),
        (tile_b_path, build_solid_spr(64, 64, [20, 100, 240])),
    ]);
    let mut mem_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    mem_vfs.add_package(pak);
    let mem_vfs = Arc::new(mem_vfs);

    let grid_100 = build_single_tile_grid(100, tile_a_path, &mem_vfs);
    let grid_200 = build_single_tile_grid(200, tile_b_path, &mem_vfs);

    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);

    // Camera center (64, 64) maps to MPS (0, 0, 0); the 64x64 tile at (0, 0) covers [64..128, 64..128].
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(0, 80, Some(5500));

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    assert_eq!(world_renderer.terrain_atlas_allocations(), 0);

    // 1. Render Map 100 -> atlas allocates tile A and readback shows tile A's red-orange color.
    let inputs_100 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_100),
        render_frame: None,
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_100, 100);
    assert_eq!(
        world_renderer.terrain_atlas_allocations(),
        1,
        "Map 100 must allocate exactly tile A in the terrain atlas"
    );
    let pixels_100 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let px_a = pixel_at(&pixels_100, 128, 96, 96);
    assert!(
        px_a[0] >= 220 && px_a[1] <= 60 && px_a[2] <= 40 && px_a[3] == 255,
        "Map 100 tile A pixel at (96, 96) must show red-orange color, got {px_a:?}"
    );

    // 2. Render Map 200 (even with the same map_generation) -> evicts Map 100's tile A and renders tile B.
    let inputs_200 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: Some(&grid_200),
        render_frame: None,
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_200, 116);
    assert_eq!(
        world_renderer.terrain_atlas_allocations(),
        1,
        "switching to Map 200 must evict Map 100's stale tile and keep only Map 200's tile B"
    );
    let pixels_200 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let px_b = pixel_at(&pixels_200, 128, 96, 96);
    assert!(
        px_b[0] <= 40 && px_b[1] >= 80 && px_b[1] <= 120 && px_b[2] >= 220 && px_b[3] == 255,
        "Map 200 tile B pixel at (96, 96) must show blue color, got {px_b:?}"
    );

    // 3. clear_map_cache() must reset terrain atlas allocations to 0 and stay idempotent when empty.
    world_renderer.clear_map_cache();
    assert_eq!(
        world_renderer.terrain_atlas_allocations(),
        0,
        "clear_map_cache() must clear TerrainTextureAtlas allocations"
    );
    world_renderer.clear_map_cache();
    assert_eq!(
        world_renderer.terrain_atlas_allocations(),
        0,
        "repeated clear_map_cache() on an empty atlas must remain a safe no-op"
    );

    // 4. Re-rendering Map 200 with map_generation: 0 proves uploaded_map_id was reset to None.
    let inputs_200_reenter = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: Some(&grid_200),
        render_frame: None,
        vfs: Some(&mem_vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_200_reenter, 132);
    assert_eq!(
        world_renderer.terrain_atlas_allocations(),
        1,
        "re-entering Map 200 with map_generation 0 after clear_map_cache() must re-upload tile B"
    );
    let pixels_200_reenter = readback_rgba8(&ctx, &target_tex, 128, 128);
    let px_b_reenter = pixel_at(&pixels_200_reenter, 128, 96, 96);
    assert!(
        px_b_reenter[0] <= 40
            && px_b_reenter[1] >= 80
            && px_b_reenter[1] <= 120
            && px_b_reenter[2] >= 220
            && px_b_reenter[3] == 255,
        "re-entered Map 200 tile B pixel at (96, 96) must show blue color, got {px_b_reenter:?}"
    );
}
