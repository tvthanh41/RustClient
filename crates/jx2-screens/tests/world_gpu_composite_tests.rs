use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_combat::MissilePhase;
use jx2_nav::VisualPositionReconciler;
use jx2_render::{
    clear_color_target, hash_gbk_path, ActiveRegionGrid, BlendMode, GraphicsContext, GroundTileRef,
    IsometricCamera, MaterialSubsetFlags, MeshFile, MeshId, MeshSubset, MeshVertex, Model3D,
    RegionCoord, RegionData, RenderConfig, SceneItem, SceneLayer, WorFile, WorldMpsCoord,
    ANI_EOF_SENTINEL, ANI_MAGIC, EFFECT_3E_MAGIC_3DE, MAT4_IDENTITY, MESH_MAGIC,
    MIN_MESH_HEADER_SIZE, MTL_MAGIC, SPR_MAGIC,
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
    MissileRenderDescriptor, NpcKind, RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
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

#[test]
fn dynamic_light_and_light_switch_gate_missile_point_lights() {
    use jx2_combat::{MissileSpawnParams, MissileTable};

    let vfs = base_client_vfs();
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let defs_bytes = b"ID\tName\tType\tLifeTime\r\n1\tTestLightMissile\t0\t100\r\n";
    let res_bytes = b"ID\tLightRadius\tLightColor\r\n1\t128\t255,128,64\r\n";
    let table = MissileTable::parse(defs_bytes, res_bytes).expect("synthetic MissileTable");
    let def = table.get_def(1).expect("missile def 1").clone();
    sim.world.missile_table = table;
    sim.world
        .missiles
        .spawn(&def, MissileSpawnParams::default());

    let camera = IsometricCamera::new(64, 64);
    let frame = RenderFrame::default();
    let inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: None,
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };

    for (dynamic_light, light_switch, expected_count) in [
        (true, true, 1usize),
        (true, false, 0usize),
        (false, true, 0usize),
        (false, false, 0usize),
    ] {
        let ctx = GraphicsContext::new_headless(
            64,
            64,
            RenderConfig {
                dynamic_light,
                ..RenderConfig::default()
            },
        )
        .expect("headless GraphicsContext initialization failed");
        let (_target_tex, target_view) = create_offscreen_target(&ctx, 64, 64);
        let mut renderer = WorldGpuRenderer::new(&ctx, (64, 64));
        renderer.set_light_switch(light_switch);
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 0);
        assert_eq!(
            renderer.last_point_light_count(),
            expected_count,
            "dynamic_light={dynamic_light}, light_switch={light_switch}"
        );
    }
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
        id: jx2_render::MeshId::next(),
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

    let mut emitter = vec![0u8; 144];
    emitter[0] = 5; // billboard/sprite emitter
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
        sfx_raw: br"\effect\missile\missing_fly_fallback.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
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
        elapsed_ms: 0.0,
        crit: false,
    });
    // .3e referencing magenta.spr at center (screen x = 96, y = 64)
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 2,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\bolt.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
    });
    // Missing asset in Collision phase at right (screen x = 144, y = 64)
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 3,
        phase: MissilePhase::Collision,
        world_mps: (548, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\missing.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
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
    region
        .ground_tiles
        .push(GroundTileRef::new(0, 0, 0, tile_path.to_vec()));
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

fn build_solid_tga_rgba(width: u16, height: u16, rgba: [u8; 4]) -> Vec<u8> {
    let mut tga = vec![0u8; 18];
    tga[2] = 2; // uncompressed true-color
    tga[12..14].copy_from_slice(&width.to_le_bytes());
    tga[14..16].copy_from_slice(&height.to_le_bytes());
    tga[16] = 32; // 32-bit BGRA
    tga[17] = 8; // 8 alpha bits
    for _ in 0..(usize::from(width) * usize::from(height)) {
        tga.extend_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
    }
    tga
}

fn build_two_subset_world_npc_mesh() -> Vec<u8> {
    // Two side-by-side quads centered around local origin so scale_pct=100 projects onto the 128x128 target:
    // Subset 0 covers local X in [-60..-4], Subset 1 covers local X in [4..60].
    let vertices: &[([f32; 3], [f32; 3], [f32; 2])] = &[
        // Subset 0 (left half)
        ([-60.0, -60.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
        ([-4.0, -60.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
        ([-4.0, 60.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
        ([-60.0, 60.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0]),
        // Subset 1 (right half)
        ([4.0, -60.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
        ([60.0, -60.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
        ([60.0, 60.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
        ([4.0, 60.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0]),
    ];
    let indices: &[u32] = &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
    // 4 faces: faces 0..2 -> subset 0, faces 2..4 -> subset 1.
    let subset_ids: &[u32] = &[0, 0, 1, 1];

    let num_verts = vertices.len() as u32;
    let num_faces = (indices.len() / 3) as u32;
    let num_subsets = 2u32;

    let pos_offset = MIN_MESH_HEADER_SIZE as u32;
    let normal_offset = pos_offset + num_verts * 12;
    let uv_offset = normal_offset + num_verts * 12;
    let index_offset = uv_offset + num_verts * 12;
    let subset_id_offset = index_offset + (indices.len() as u32) * 4;

    let mut bytes = vec![0u8; MIN_MESH_HEADER_SIZE];
    bytes[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    bytes[0x90..0x94].copy_from_slice(&num_verts.to_le_bytes());
    bytes[0x94..0x98].copy_from_slice(&num_faces.to_le_bytes());
    bytes[0x98..0x9c].copy_from_slice(&num_subsets.to_le_bytes());
    bytes[0x9c..0xa0].copy_from_slice(&pos_offset.to_le_bytes());
    bytes[0xa0..0xa4].copy_from_slice(&normal_offset.to_le_bytes());
    bytes[0xa8..0xac].copy_from_slice(&uv_offset.to_le_bytes());
    bytes[0xb4..0xb8].copy_from_slice(&index_offset.to_le_bytes());
    bytes[0xb8..0xbc].copy_from_slice(&subset_id_offset.to_le_bytes());

    for (pos, _, _) in vertices {
        for c in pos {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    for (_, norm, _) in vertices {
        for c in norm {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    for (_, _, uv) in vertices {
        bytes.extend_from_slice(&uv[0].to_le_bytes());
        bytes.extend_from_slice(&uv[1].to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
    }
    for idx in indices {
        bytes.extend_from_slice(&idx.to_le_bytes());
    }
    for sid in subset_ids {
        bytes.extend_from_slice(&sid.to_le_bytes());
    }
    bytes
}

fn build_multi_subset_mtl(subsets: &[(u32, &[(&str, &str)])]) -> Vec<u8> {
    let mut subsets_bytes = Vec::new();
    for (flags, stages) in subsets {
        for val in [1.0f32; 4] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [1.0f32; 4] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subsets_bytes.extend_from_slice(&val.to_le_bytes());
        }
        subsets_bytes.extend_from_slice(&0.0f32.to_le_bytes());
        subsets_bytes.extend_from_slice(&flags.to_le_bytes());
        subsets_bytes.extend_from_slice(&0u32.to_le_bytes());
        subsets_bytes.extend_from_slice(&(stages.len() as u32).to_le_bytes());
        for (map_type, raw_path) in *stages {
            subsets_bytes.extend_from_slice(&1.0f32.to_le_bytes());
            let mut mt_buf = [0u8; 20];
            mt_buf[..map_type.len()].copy_from_slice(map_type.as_bytes());
            subsets_bytes.extend_from_slice(&mt_buf);
            let mut path_buf = [0u8; 256];
            path_buf[..raw_path.len()].copy_from_slice(raw_path.as_bytes());
            subsets_bytes.extend_from_slice(&path_buf);
            subsets_bytes.extend_from_slice(&0u32.to_le_bytes());
        }
    }
    let total_len = 12 + subsets_bytes.len() as u32;
    let mut data = Vec::with_capacity(total_len as usize);
    data.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    data.extend_from_slice(&total_len.to_le_bytes());
    data.extend_from_slice(&(subsets.len() as u32).to_le_bytes());
    data.extend_from_slice(&subsets_bytes);
    data
}

fn build_synthetic_npc_ani(clip_name: &str) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&ANI_MAGIC.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(&10u32.to_le_bytes());
    let mut name_buf = [0u8; 30];
    let name_gbk = jx2_text::utf8_to_gbk(clip_name).expect("encode clip name");
    name_buf[..name_gbk.len()].copy_from_slice(&name_gbk);
    data.extend_from_slice(&name_buf);
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&100.0f32.to_le_bytes());
    let mut bone_name = [0u8; 30];
    bone_name[..4].copy_from_slice(b"Root");
    data.extend_from_slice(&bone_name);
    for _ in 0..2 {
        for row in &MAT4_IDENTITY {
            for val in row {
                data.extend_from_slice(&val.to_le_bytes());
            }
        }
    }
    data.extend_from_slice(&ANI_EOF_SENTINEL.to_le_bytes());
    data
}

fn build_gbk_pak(entries: Vec<(&str, Vec<u8>)>) -> PakArchive {
    let mut hashed: Vec<(u32, Vec<u8>)> = entries
        .into_iter()
        .map(|(path, bytes)| (hash_gbk_path(path), bytes))
        .collect();
    hashed.sort_by_key(|(h, _)| *h);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut payload = Vec::new();
    let mut index = Vec::with_capacity(hashed.len());
    for (hash, bytes) in hashed {
        let offset = data_offset + payload.len() as u32;
        let len = bytes.len() as u32;
        payload.extend_from_slice(&bytes);
        index.push((hash, offset, len));
    }
    let index_offset = data_offset + payload.len() as u32;
    let mut pak = Vec::with_capacity(index_offset as usize + index.len() * 16);
    pak.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    pak.extend_from_slice(&(index.len() as u32).to_le_bytes());
    pak.extend_from_slice(&index_offset.to_le_bytes());
    pak.extend_from_slice(&data_offset.to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(&[0u8; 12]);
    pak.extend_from_slice(&payload);
    for (hash, offset, len) in index {
        pak.extend_from_slice(&hash.to_le_bytes());
        pak.extend_from_slice(&offset.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
        pak.extend_from_slice(&(len | FLAG_TYPE_NONE).to_le_bytes());
    }
    PakArchive::from_bytes(pak).expect("synthetic gbk PAK must parse")
}

#[test]
fn second_subset_is_not_flat_white() {
    let enc = |s: &str| jx2_text::utf8_to_gbk(s).expect("encode gbk");
    let mesh = build_two_subset_world_npc_mesh();
    let mtl = build_multi_subset_mtl(&[
        (
            MaterialSubsetFlags::LIGHTING,
            &[("*MAP_DIFFUSE", r"D:\Work\passby\029\texture\sub0_red.tga")],
        ),
        (
            MaterialSubsetFlags::LIGHTING,
            &[("*MAP_DIFFUSE", r"D:\Work\passby\029\texture\sub1_blue.tga")],
        ),
    ]);
    let ani = build_synthetic_npc_ani("stand01");
    let red_tga = build_solid_tga_rgba(4, 4, [230, 20, 20, 255]);
    let blue_tga = build_solid_tga_rgba(4, 4, [20, 40, 230, 255]);

    let npcs_txt = "Name\tKind\tNpcResType\nPlayer\t0\tSTR_G_MAN_STD\nTwoSubNpc\t0\ttwo_sub_npc\n";
    let char_types_txt = concat!(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n",
        "two_sub_npc\t普通\t\\image\\passby\\029\t2\t130\t100\t\t\t\t\t\t\n",
    );
    let normal_npcs_txt =
        "Npc显示类型\t模型\t贴图\t动画\ntwo_sub_npc\t029.mesh\t029a.Mtl\t029a.Ani\n";
    let basic_actions_txt = "Doing\t动画名\n普通站立\tstand01\n";

    let pak = build_gbk_pak(vec![
        (r"\settings\npcs.txt", enc(npcs_txt)),
        (
            r"\settings\skill\skills.txt",
            b"SkillName\tSkillId\n".to_vec(),
        ),
        (
            r"\settings\player\player_setting.ini",
            b"[Main]\nWalk=6\nRun=12\n".to_vec(),
        ),
        (
            r"\settings\npcres\character_name_color.ini",
            b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n".to_vec(),
        ),
        (r"\settings\npcres\人物类型.txt", enc(char_types_txt)),
        (r"\settings\npcres\普通npc资源.txt", enc(normal_npcs_txt)),
        (r"\settings\npcres\普通npc资源信息.txt", b"ID\n".to_vec()),
        (r"\settings\npcres\基本动作表.txt", enc(basic_actions_txt)),
        (r"\settings\npcres\武器图形类型表.txt", b"Weapon\n".to_vec()),
        (
            r"\settings\npcres\无坐骑行为关联表.txt",
            enc("武器显示类型\n"),
        ),
        (
            r"\settings\npcres\有坐骑行为关联表.txt",
            enc("武器显示类型\n"),
        ),
        (r"\image\passby\029\029.mesh", mesh),
        (r"\image\passby\029\029a.Mtl", mtl),
        (r"\image\passby\029\029a.Ani", ani),
        (r"\image\passby\029\texture\sub0_red.tga", red_tga),
        (r"\image\passby\029\texture\sub1_blue.tga", blue_tga),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);

    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let center_region = RegionCoord::new(3, 3);
    let npc_mps = (3 * 512 + 256, 3 * 1024 + 512);
    sim.world.recenter_region_window(center_region);
    let player_key = sim
        .world
        .spawn_from_setting_idx(
            900,
            (1u32 << 16) | 1,
            Some((npc_mps.0 + 400, npc_mps.1 + 400)),
        )
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(player_key, 900));
    sim.world
        .spawn_from_setting_idx(901, (1u32 << 16) | 1, Some(npc_mps))
        .expect("spawn 2-subset NPC");

    let mut camera = IsometricCamera::new(128, 128);
    // Focus camera so npc_mps projects to the center (64, 64) of the 128x128 target.
    camera.look_at(npc_mps.0, npc_mps.1 + 80, Some(5500));
    let reconciler = VisualPositionReconciler::new();
    let frame = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let mut red_subset_pixels = 0usize;
    let mut blue_subset_pixels = 0usize;
    let mut right_half_non_clear_pixels = 0usize;
    for y in 0..128u32 {
        for x in 0..128u32 {
            let px = pixel_at(&pixels, 128, x, y);
            let is_clear = px[0] <= 18 && px[1] <= 26 && px[2] <= 34;
            if is_clear {
                continue;
            }
            if px[0] > px[2].saturating_add(60) {
                red_subset_pixels += 1;
            }
            if x >= 64 {
                right_half_non_clear_pixels += 1;
                assert_ne!(
                    [px[0], px[1], px[2]],
                    [255, 255, 255],
                    "subset 2 pixel at ({x}, {y}) must not be flat white"
                );
                if px[2] > px[0].saturating_add(60) {
                    blue_subset_pixels += 1;
                }
            }
        }
    }
    assert!(
        red_subset_pixels >= 50,
        "subset 0 must render red-textured pixels, got {red_subset_pixels}"
    );
    assert!(
        right_half_non_clear_pixels >= 50 && blue_subset_pixels >= 50,
        "subset 1 must render blue-textured pixels (not flat white fallback): non_clear={right_half_non_clear_pixels}, blue={blue_subset_pixels}"
    );
}

#[test]
fn separate_opacity_tga_masks_opaque_diffuse_in_world_renderer() {
    let enc = |s: &str| jx2_text::utf8_to_gbk(s).expect("encode gbk");
    let mesh = build_two_subset_world_npc_mesh();
    // Subset 0 is solid opaque red; subset 1 is bright opaque green masked by a zero-red opacity TGA.
    let mtl = build_multi_subset_mtl(&[
        (
            MaterialSubsetFlags::LIGHTING,
            &[("*MAP_DIFFUSE", r"D:\Work\passby\029\texture\sub0_red.tga")],
        ),
        (
            MaterialSubsetFlags::LIGHTING | MaterialSubsetFlags::ALPHA_TEST,
            &[
                ("*MAP_DIFFUSE", r"D:\Work\passby\029\texture\sub1_green.tga"),
                (
                    "*MAP_OPACITY",
                    r"D:\Work\passby\029\texture\sub1_zero_mask.tga",
                ),
            ],
        ),
    ]);
    let ani = build_synthetic_npc_ani("stand01");
    let red_tga = build_solid_tga_rgba(4, 4, [230, 20, 20, 255]);
    let green_tga = build_solid_tga_rgba(4, 4, [20, 230, 20, 255]);
    let zero_mask_tga = build_solid_tga_rgba(4, 4, [0, 0, 0, 255]);

    let npcs_txt = "Name\tKind\tNpcResType\nPlayer\t0\tSTR_G_MAN_STD\nMaskedNpc\t0\tmasked_npc\n";
    let char_types_txt = concat!(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n",
        "masked_npc\t普通\t\\image\\passby\\029\t2\t130\t100\t\t\t\t\t\t\n",
    );
    let normal_npcs_txt =
        "Npc显示类型\t模型\t贴图\t动画\nmasked_npc\t029.mesh\t029a.Mtl\t029a.Ani\n";
    let basic_actions_txt = "Doing\t动画名\n普通站立\tstand01\n";

    let pak = build_gbk_pak(vec![
        (r"\settings\npcs.txt", enc(npcs_txt)),
        (
            r"\settings\skill\skills.txt",
            b"SkillName\tSkillId\n".to_vec(),
        ),
        (
            r"\settings\player\player_setting.ini",
            b"[Main]\nWalk=6\nRun=12\n".to_vec(),
        ),
        (
            r"\settings\npcres\character_name_color.ini",
            b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n".to_vec(),
        ),
        (r"\settings\npcres\人物类型.txt", enc(char_types_txt)),
        (r"\settings\npcres\普通npc资源.txt", enc(normal_npcs_txt)),
        (r"\settings\npcres\普通npc资源信息.txt", b"ID\n".to_vec()),
        (r"\settings\npcres\基本动作表.txt", enc(basic_actions_txt)),
        (r"\settings\npcres\武器图形类型表.txt", b"Weapon\n".to_vec()),
        (
            r"\settings\npcres\无坐骑行为关联表.txt",
            enc("武器显示类型\n"),
        ),
        (
            r"\settings\npcres\有坐骑行为关联表.txt",
            enc("武器显示类型\n"),
        ),
        (r"\image\passby\029\029.mesh", mesh),
        (r"\image\passby\029\029a.Mtl", mtl),
        (r"\image\passby\029\029a.Ani", ani),
        (r"\image\passby\029\texture\sub0_red.tga", red_tga),
        (r"\image\passby\029\texture\sub1_green.tga", green_tga),
        (
            r"\image\passby\029\texture\sub1_zero_mask.tga",
            zero_mask_tga,
        ),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);

    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let center_region = RegionCoord::new(3, 3);
    let npc_mps = (3 * 512 + 256, 3 * 1024 + 512);
    sim.world.recenter_region_window(center_region);
    let player_key = sim
        .world
        .spawn_from_setting_idx(
            900,
            (1u32 << 16) | 1,
            Some((npc_mps.0 + 400, npc_mps.1 + 400)),
        )
        .expect("spawn local player");
    {
        let player = sim.world.get_mut(player_key).expect("player exists");
        player.kind = NpcKind::Player;
        player.figure = 0;
        player.sex = 1;
        player.npc_res_type.clear();
    }
    assert!(sim.world.bind_local_player_counterpart(player_key, 900));
    sim.world
        .spawn_from_setting_idx(902, (1u32 << 16) | 1, Some(npc_mps))
        .expect("spawn masked NPC");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(npc_mps.0, npc_mps.1 + 80, Some(5500));
    let reconciler = VisualPositionReconciler::new();
    let frame = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let mut red_pixels = 0usize;
    let mut green_pixels = 0usize;
    let mut right_half_non_clear_pixels = 0usize;
    for y in 0..128u32 {
        for x in 0..128u32 {
            let px = pixel_at(&pixels, 128, x, y);
            let is_clear = px[0] <= 18 && px[1] <= 26 && px[2] <= 34;
            if is_clear {
                continue;
            }
            if px[0] > px[2].saturating_add(60) {
                red_pixels += 1;
            }
            if px[1] > px[0].saturating_add(60) && px[1] > px[2].saturating_add(60) {
                green_pixels += 1;
            }
            if x >= 64 {
                right_half_non_clear_pixels += 1;
            }
        }
    }
    assert!(
        red_pixels >= 50,
        "unmasked subset 0 must still draw red pixels, got {red_pixels}"
    );
    assert_eq!(
        green_pixels, 0,
        "separate zero-alpha opacity TGA must discard subset 1 green pixels, got {green_pixels}"
    );
    assert_eq!(
        right_half_non_clear_pixels, 0,
        "masked subset 1 right half (x >= 64) must remain CLEAR_COLOR (not fallback white or opaque diffuse), got {right_half_non_clear_pixels} non-clear pixels"
    );
}

fn build_single_emitter_3e(
    emitter_type: u8,
    base_size: [f32; 2],
    base_height: f32,
    seg_u: u32,
    seg_v: u32,
    spr_path: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes()); // version
    out.extend_from_slice(&1u32.to_le_bytes()); // num_emitters
    out.extend_from_slice(&1000u32.to_le_bytes()); // duration_ms
    out.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    out.extend_from_slice(&[0u8; 12]); // header padding to 32 bytes

    let mut emitter = vec![0u8; 144];
    emitter[0] = emitter_type;
    emitter[4..7].copy_from_slice(b"vfx");
    emitter[0x30..0x34].copy_from_slice(&base_size[0].to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&base_size[1].to_le_bytes());
    emitter[0x38..0x3c].copy_from_slice(&base_height.to_le_bytes());
    emitter[0x3c..0x40].copy_from_slice(&seg_u.to_le_bytes());
    emitter[0x40..0x44].copy_from_slice(&seg_v.to_le_bytes());
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    out.extend_from_slice(&emitter);

    // 6 empty keyframe track counts
    out.extend_from_slice(&[0u8; 24]);
    out
}

#[test]
fn headless_type3_and_type4_3e_meshes_cache_with_stable_ids_without_eviction() {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_3e_mesh_cache_test_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");
    std::fs::create_dir_all(temp_dir.join("effect/missile")).expect("create effect dir");

    std::fs::write(
        temp_dir.join("spr/missile/vfx.spr"),
        build_solid_4x4_spr([240, 120, 40]),
    )
    .expect("write vfx.spr");
    std::fs::write(
        temp_dir.join("effect/missile/quad.3e"),
        build_single_emitter_3e(1, [48.0, 48.0], 0.0, 0, 0, br"\spr\missile\vfx.spr"),
    )
    .expect("write quad.3e");
    std::fs::write(
        temp_dir.join("effect/missile/sphere.3e"),
        build_single_emitter_3e(3, [32.0, 32.0], 0.0, 6, 8, br"\spr\missile\vfx.spr"),
    )
    .expect("write sphere.3e");
    std::fs::write(
        temp_dir.join("effect/missile/cylinder.3e"),
        build_single_emitter_3e(4, [24.0, 24.0], 48.0, 8, 0, br"\spr\missile\vfx.spr"),
    )
    .expect("write cylinder.3e");

    let disk_vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(base_client_vfs()).expect("WorldSimulation must initialize");

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    // Capacity 3 fits unit quad + unit sphere + unit cylinder with zero room for duplicate MeshIds.
    world_renderer.set_entity_mesh_cache_capacity(3);

    let mut frame = RenderFrame::default();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 1,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\quad.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
    });
    let warmup_inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&disk_vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &warmup_inputs, 100);
    let after_warmup = world_renderer.entity_pipeline_cache_stats();
    assert_eq!(
        after_warmup.mesh_cache_len, 1,
        "persistent unit_quad_mesh from Type 1 .3e must populate MeshGpuCache"
    );
    assert_eq!(
        after_warmup.mesh_cache_uploads, 1,
        "warmup frame must perform exactly 1 cached mesh upload"
    );

    frame.missiles.push(MissileRenderDescriptor {
        def_id: 2,
        phase: MissilePhase::Fly,
        world_mps: (480, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\sphere.3e".to_vec(),
        elapsed_ms: 16.0,
        crit: false,
    });
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 3,
        phase: MissilePhase::Fly,
        world_mps: (520, 420),
        height: 0,
        dir: 0,
        sfx_raw: br"\effect\missile\cylinder.3e".to_vec(),
        elapsed_ms: 16.0,
        crit: false,
    });
    let active_inputs = WorldRenderInputs {
        map_generation: 0,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&disk_vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };

    let collect_vfx_mesh_ids = |renderer: &mut WorldGpuRenderer| -> Vec<MeshId> {
        renderer
            .compose_scene_queue(&ctx, &active_inputs, &frame)
            .items()
            .iter()
            .filter_map(|sort_item| match &sort_item.item {
                SceneItem::Mesh(mesh_item) => Some(mesh_item.mesh.id),
                SceneItem::Sprite(_) => None,
            })
            .collect()
    };
    let vfx_mesh_ids_first = collect_vfx_mesh_ids(&mut world_renderer);
    let vfx_mesh_ids_second = collect_vfx_mesh_ids(&mut world_renderer);
    assert_eq!(
        vfx_mesh_ids_first.len(),
        3,
        "Type 1 quad + Type 3 sphere + Type 4 cylinder must all emit VfxMesh items"
    );
    assert!(
        vfx_mesh_ids_first.iter().all(|id| id.is_cacheable()),
        "Type 1/3/4 unit meshes must all have cacheable MeshIds, got {vfx_mesh_ids_first:?}"
    );
    let unique_ids: std::collections::HashSet<MeshId> =
        vfx_mesh_ids_first.iter().copied().collect();
    assert_eq!(
        unique_ids.len(),
        3,
        "Type 1 quad, Type 3 unit sphere, and Type 4 unit cylinder must have distinct MeshIds, got {vfx_mesh_ids_first:?}"
    );
    assert_eq!(
        vfx_mesh_ids_second, vfx_mesh_ids_first,
        "repeated Type 1/3/4 evaluation must reuse identical MeshIds"
    );

    // First active frame uploads the cached unit sphere and unit cylinder alongside the unit quad.
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &active_inputs, 116);
    let after_active_warmup = world_renderer.entity_pipeline_cache_stats();
    assert_eq!(
        after_active_warmup.mesh_cache_len, 3,
        "Type 1/3/4 unit meshes must occupy all 3 MeshGpuCache slots"
    );
    assert_eq!(
        after_active_warmup.mesh_cache_uploads, 3,
        "Type 1/3/4 warmup must upload exactly 3 meshes total"
    );

    for frame_idx in 1..5u32 {
        world_renderer.render_world(
            &ctx,
            &target_view,
            CLEAR_COLOR,
            &active_inputs,
            116 + frame_idx * 16,
        );
    }

    let after_repeated = world_renderer.entity_pipeline_cache_stats();
    assert_eq!(
        after_repeated.mesh_cache_len, 3,
        "cached Type 1/3/4 unit meshes must remain resident in MeshGpuCache without eviction"
    );
    assert_eq!(
        after_repeated.mesh_cache_uploads, 3,
        "repeated Type 1/3/4 frames must incur 0 re-uploads and 0 evictions after warmup"
    );

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let lit_pixels = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] > 30 || px[1] > 30 || px[2] > 40)
        .count();
    assert!(
        lit_pixels > 0,
        "rendered Type 1/3/4 .3e frame must still produce visible pixels"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn record_world_keeps_neutral_unit_ambient_across_ticks_and_indoor_wor() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 64, 64);

    let vfs = base_client_vfs();
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let camera = IsometricCamera::new(64, 64);
    let mut renderer = WorldGpuRenderer::new(&ctx, (64, 64));

    let unit_ambient = Some([1.0, 1.0, 1.0, 1.0]);

    let outdoor_grid = ActiveRegionGrid::with_wor(
        100,
        b"test_outdoor".to_vec(),
        WorFile {
            rect_left: 0,
            rect_top: 0,
            rect_right: 0,
            rect_bottom: 0,
            is_indoor: false,
            ambient_color: [255, 255, 255, 255],
            wind_speed: [0.0, 0.0, 0.0],
        },
    );

    sim.world.current_tick = 0;
    {
        let outdoor_inputs = WorldRenderInputs {
            map_generation: 0,
            camera: &camera,
            region_grid: Some(&outdoor_grid),
            render_frame: None,
            vfs: None,
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &outdoor_inputs, 0);
    }
    assert_eq!(renderer.last_ambient_rgba(), unit_ambient);

    sim.world.current_tick = 72_000;
    {
        let outdoor_inputs = WorldRenderInputs {
            map_generation: 0,
            camera: &camera,
            region_grid: Some(&outdoor_grid),
            render_frame: None,
            vfs: None,
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &outdoor_inputs, 0);
    }
    assert_eq!(renderer.last_ambient_rgba(), unit_ambient);

    let indoor_grid = ActiveRegionGrid::with_wor(
        101,
        b"test_indoor".to_vec(),
        WorFile {
            rect_left: 0,
            rect_top: 0,
            rect_right: 0,
            rect_bottom: 0,
            is_indoor: true,
            ambient_color: [64, 128, 192, 255],
            wind_speed: [0.0, 0.0, 0.0],
        },
    );
    {
        let indoor_inputs = WorldRenderInputs {
            map_generation: 1,
            camera: &camera,
            region_grid: Some(&indoor_grid),
            render_frame: None,
            vfs: None,
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &indoor_inputs, 0);
    }
    assert_eq!(renderer.last_ambient_rgba(), unit_ambient);

    {
        let no_grid_inputs = WorldRenderInputs {
            map_generation: 1,
            camera: &camera,
            region_grid: None,
            render_frame: None,
            vfs: None,
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &no_grid_inputs, 0);
    }
    assert_eq!(
        renderer.last_ambient_rgba(),
        None,
        "absent region_grid must leave ambient unset so downstream defaults to unit white"
    );

    // Render a real terrain tile at midnight tick (72_000): with legacy unit ambient the
    // near-white tile must not be darkened by TimeAmbientTable midnight colors.
    let tile_path = br"\maps\test\neutral_tile.spr";
    let pak = build_in_memory_pak(&[(tile_path, build_solid_spr(64, 64, [240, 240, 240]))]);
    let mut mem_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    mem_vfs.add_package(pak);
    let mem_vfs = Arc::new(mem_vfs);
    let terrain_grid = build_single_tile_grid(200, tile_path, &mem_vfs);
    let mut terrain_camera = IsometricCamera::new(64, 64);
    terrain_camera.look_at(0, 80, Some(5500));

    sim.world.current_tick = 72_000;
    {
        let terrain_inputs = WorldRenderInputs {
            map_generation: 1,
            camera: &terrain_camera,
            region_grid: Some(&terrain_grid),
            render_frame: None,
            vfs: Some(&mem_vfs),
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        };
        renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &terrain_inputs, 0);
    }
    assert_eq!(renderer.last_ambient_rgba(), unit_ambient);
    assert_eq!(renderer.terrain_atlas_allocations(), 1);
    let pixels = readback_rgba8(&ctx, &target_tex, 64, 64);
    let tile_px = pixel_at(&pixels, 64, 48, 48);
    assert!(
        tile_px[0] >= 220 && tile_px[1] >= 220 && tile_px[2] >= 220 && tile_px[3] == 255,
        "terrain tile at midnight tick must render at unit brightness, got {tile_px:?}"
    );
}
