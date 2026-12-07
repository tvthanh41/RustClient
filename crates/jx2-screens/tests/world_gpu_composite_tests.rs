use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_render::{
    clear_color_target, BlendMode, GraphicsContext, IsometricCamera, MeshFile, MeshSubset,
    MeshVertex, Model3D, RenderConfig, SceneLayer, MAT4_IDENTITY,
};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_ui::render::{
    append_solid_box, FontMetrics, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::{DrawList, RectI, WidgetId};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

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
