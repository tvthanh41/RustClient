//! Headless GPU shader parity tests for alpha-test discard thresholds and zero-normal fallback.

use std::sync::Arc;

use jx2_render::{
    clear_color_target, BlendMode, EntityRenderPipeline, EntityTextureCache, GpuPointLight,
    GraphicsContext, IsometricCamera, MeshFile, MeshSubset, MeshVertex, Model3D, RenderConfig,
    SceneLayer, SceneQueue, SkeletalPose, SkinnedSceneUniforms, SpriteQuad, MAT4_IDENTITY,
    Z_ELEVATION_SCREEN_FACTOR,
};

fn create_depth_24_plus(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shader_parity_depth_24_plus"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    depth_tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn readback_offscreen_rgba8(ctx: &GraphicsContext) -> Vec<u8> {
    let (width, height) = ctx.viewport_size;
    let target = ctx
        .offscreen_target
        .as_ref()
        .expect("headless context must own offscreen_target");

    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("shader_parity_readback_staging"),
        size: (padded_bytes_per_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("shader_parity_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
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

fn make_ndc_rect_mesh(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z: f32,
    normal: [f32; 3],
) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [x0, y1, z],
            normal,
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y1, z],
            normal,
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y0, z],
            normal,
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x0, y0, z],
            normal,
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    let indices = vec![0, 2, 1, 0, 3, 2];
    Arc::new(MeshFile {
        id: jx2_render::MeshId::next(),
        vertices,
        indices,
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
fn test_skinned_mesh_fs_alpha_test_threshold_keeps_64_and_discards_0_and_5() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_keep_64 = 0xAA01_0040;
    let tex_discard_0 = 0xAA01_0000;
    let tex_discard_5 = 0xAA01_0005;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_keep_64,
        4,
        4,
        &[255u8, 0, 0, 64].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_discard_0,
        4,
        4,
        &[0u8, 255, 0, 0].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_discard_5,
        4,
        4,
        &[0u8, 0, 255, 5].repeat(16),
    );

    let clear_color = wgpu::Color {
        r: 10.0 / 255.0,
        g: 20.0 / 255.0,
        b: 80.0 / 255.0,
        a: 1.0,
    };
    clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

    let mut scene = SceneQueue::new();
    // Left third: x in [-0.9, -0.4] -> screen x in [6, 38]
    let mesh_keep = make_ndc_rect_mesh(-0.9, -0.5, -0.4, 0.5, 0.25, [0.0, 0.0, 1.0]);
    let model_keep = Model3D::new(mesh_keep, None, None).with_texture_hash(Some(tex_keep_64));
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model_keep,
        BlendMode::AlphaTest,
        [1.0; 4],
    );

    // Middle third: x in [-0.25, 0.25] -> screen x in [48, 80]
    let mesh_disc0 = make_ndc_rect_mesh(-0.25, -0.5, 0.25, 0.5, 0.25, [0.0, 0.0, 1.0]);
    let model_disc0 = Model3D::new(mesh_disc0, None, None).with_texture_hash(Some(tex_discard_0));
    scene.push_model(
        SceneLayer::WorldEntity,
        20.0,
        2,
        &model_disc0,
        BlendMode::AlphaTest,
        [1.0; 4],
    );

    // Right third: x in [0.4, 0.9] -> screen x in [89, 121]
    let mesh_disc5 = make_ndc_rect_mesh(0.4, -0.5, 0.9, 0.5, 0.25, [0.0, 0.0, 1.0]);
    let model_disc5 = Model3D::new(mesh_disc5, None, None).with_texture_hash(Some(tex_discard_5));
    scene.push_model(
        SceneLayer::WorldEntity,
        30.0,
        3,
        &model_disc5,
        BlendMode::AlphaTest,
        [1.0; 4],
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);

    let px_keep = pixel_at(&pixels, 128, 22, 64);
    assert!(
        px_keep[0] >= 245 && px_keep[1] <= 10 && px_keep[2] <= 10,
        "skinned fs_alpha_test must keep alpha=64/255 pixel, got {px_keep:?}"
    );

    let px_disc0 = pixel_at(&pixels, 128, 64, 64);
    assert!(
        px_disc0[0].abs_diff(10) <= 2
            && px_disc0[1].abs_diff(20) <= 2
            && px_disc0[2].abs_diff(80) <= 2
            && px_disc0[3] == 255,
        "skinned fs_alpha_test must discard alpha=0 pixel, got {px_disc0:?}"
    );

    let px_disc5 = pixel_at(&pixels, 128, 105, 64);
    assert!(
        px_disc5[0].abs_diff(10) <= 2
            && px_disc5[1].abs_diff(20) <= 2
            && px_disc5[2].abs_diff(80) <= 2
            && px_disc5[3] == 255,
        "skinned fs_alpha_test must discard alpha=5/255 pixel, got {px_disc5:?}"
    );
}

#[test]
fn test_sprite_fs_alpha_test_threshold_keeps_64_and_discards_0_and_5() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_keep_64 = 0xBB01_0040;
    let tex_discard_0 = 0xBB01_0000;
    let tex_discard_5 = 0xBB01_0005;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_keep_64,
        4,
        4,
        &[255u8, 0, 0, 64].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_discard_0,
        4,
        4,
        &[0u8, 255, 0, 0].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_discard_5,
        4,
        4,
        &[0u8, 0, 255, 5].repeat(16),
    );

    let clear_color = wgpu::Color {
        r: 10.0 / 255.0,
        g: 20.0 / 255.0,
        b: 80.0 / 255.0,
        a: 1.0,
    };
    clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

    let mut scene = SceneQueue::new();
    let quad_for = |x0: f32, x1: f32| SpriteQuad {
        x0,
        y0: 32.0,
        x1,
        y1: 96.0,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color: [1.0; 4],
    };
    scene.push_sprite(
        SceneLayer::WorldEntity,
        10.0,
        1,
        quad_for(8.0, 40.0),
        BlendMode::AlphaTest,
        tex_keep_64 as u64,
    );
    scene.push_sprite(
        SceneLayer::WorldEntity,
        20.0,
        2,
        quad_for(48.0, 80.0),
        BlendMode::AlphaTest,
        tex_discard_0 as u64,
    );
    scene.push_sprite(
        SceneLayer::WorldEntity,
        30.0,
        3,
        quad_for(88.0, 120.0),
        BlendMode::AlphaTest,
        tex_discard_5 as u64,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);

    let px_keep = pixel_at(&pixels, 128, 24, 64);
    assert!(
        px_keep[0] >= 245 && px_keep[1] <= 10 && px_keep[2] <= 10,
        "sprite fs_alpha_test must keep alpha=64/255 pixel, got {px_keep:?}"
    );

    let px_disc0 = pixel_at(&pixels, 128, 64, 64);
    assert!(
        px_disc0[0].abs_diff(10) <= 2
            && px_disc0[1].abs_diff(20) <= 2
            && px_disc0[2].abs_diff(80) <= 2
            && px_disc0[3] == 255,
        "sprite fs_alpha_test must discard alpha=0 pixel, got {px_disc0:?}"
    );

    let px_disc5 = pixel_at(&pixels, 128, 104, 64);
    assert!(
        px_disc5[0].abs_diff(10) <= 2
            && px_disc5[1].abs_diff(20) <= 2
            && px_disc5[2].abs_diff(80) <= 2
            && px_disc5[3] == 255,
        "sprite fs_alpha_test must discard alpha=5/255 pixel, got {px_disc5:?}"
    );
}

#[test]
fn test_skinned_mesh_zero_normal_renders_finite_lit_pixels() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_hash = 0xCC01_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_hash,
        4,
        4,
        &[200u8, 100, 50, 255].repeat(16),
    );

    let clear_color = wgpu::Color {
        r: 10.0 / 255.0,
        g: 20.0 / 255.0,
        b: 80.0 / 255.0,
        a: 1.0,
    };
    clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

    let mut scene = SceneQueue::new();
    let mesh = make_ndc_rect_mesh(-0.5, -0.5, 0.5, 0.5, 0.25, [0.0, 0.0, 0.0]);
    let model = Model3D::new(mesh, None, None).with_texture_hash(Some(tex_hash));
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0; 4],
    );

    // Fallback normal for zero-length normal is (0.0, 1.0, 0.0).
    // With light_dir = (0, -1, 0), n_dot_l = 1.0, lighting = 0.25 + 0.5 = 0.75.
    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, -1.0, 0.0, 0.0],
        ambient_color: [0.25, 0.25, 0.25, 1.0],
        diffuse_color: [0.5, 0.5, 0.5, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    let px = pixel_at(&pixels, 128, 64, 64);
    assert!(
        px[0].abs_diff(150) <= 4
            && px[1].abs_diff(75) <= 4
            && px[2].abs_diff(37) <= 4
            && px[3] == 255,
        "zero-length normal must fall back to finite (0,1,0) lit pixel (~150,75,37,255), got {px:?}"
    );
}

#[test]
fn test_ground_layer_stays_under_world_entity_characters() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_white = 0xDD01_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_white,
        4,
        4,
        &[255u8; 4 * 4 * 4],
    );

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

    let mut scene = SceneQueue::new();
    // Ground Opaque sprite with high sort_key and shallower depth_z=0.1 must still render before
    // WorldEntity and never occlude WorldEntity characters.
    scene.push_sprite_with_depth_z(
        SceneLayer::Ground,
        9999.0,
        1,
        SpriteQuad {
            x0: 16.0,
            y0: 16.0,
            x1: 112.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 1.0, 0.0, 1.0],
        },
        BlendMode::Opaque,
        u64::from(tex_white),
        true,
        0.1,
    );

    let mesh_char = make_ndc_rect_mesh(-0.6, -0.5, 0.0, 0.5, 0.5, [0.0, 0.0, 1.0]);
    let model_char = Model3D::new(mesh_char, None, None).with_texture_hash(Some(tex_white));
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        2,
        &model_char,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );

    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        20.0,
        3,
        SpriteQuad {
            x0: 64.0,
            y0: 32.0,
            x1: 104.0,
            y1: 96.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 0.0, 1.0, 1.0],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        0.4,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    let ground_px = pixel_at(&pixels, 128, 20, 24);
    assert!(
        ground_px[1] >= 245 && ground_px[0] <= 10 && ground_px[2] <= 10,
        "Ground-only pixel must be green, got {ground_px:?}"
    );
    let char_px = pixel_at(&pixels, 128, 44, 64);
    assert!(
        char_px[0] >= 245 && char_px[1] <= 10 && char_px[2] <= 10,
        "WorldEntity character must draw over Ground sprite, got {char_px:?}"
    );
    let sprite_px = pixel_at(&pixels, 128, 84, 64);
    assert!(
        sprite_px[2] >= 245 && sprite_px[0] <= 10 && sprite_px[1] <= 10,
        "WorldEntity transparent sprite must draw over Ground sprite, got {sprite_px:?}"
    );
}

#[test]
fn test_world_entity_opaque_precedes_transparent_in_back_to_front_order() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_white = 0xDD02_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_white,
        4,
        4,
        &[255u8; 4 * 4 * 4],
    );

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

    let mut scene = SceneQueue::new();

    // Left half [8..56, 16..112]: transparent sprite has lower sort_key (10.0) than opaque mesh (50.0),
    // yet opaque mesh must draw first so half-alpha blue blends over red.
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        10.0,
        1,
        SpriteQuad {
            x0: 8.0,
            y0: 16.0,
            x1: 56.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 0.0, 1.0, 0.5],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        0.2,
    );
    let left_opaque = make_ndc_rect_mesh(-0.875, -0.75, -0.125, 0.75, 0.5, [0.0, 0.0, 1.0]);
    let left_model = Model3D::new(left_opaque, None, None).with_texture_hash(Some(tex_white));
    scene.push_model(
        SceneLayer::WorldEntity,
        50.0,
        2,
        &left_model,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );

    // Right half [72..120, 16..112]: opaque mesh (sort_key=30.0) sits between two transparent
    // sprites (sort_key=20.0 and 40.0); opaque must draw first, then back-to-front transparent.
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        20.0,
        3,
        SpriteQuad {
            x0: 72.0,
            y0: 16.0,
            x1: 120.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 0.0, 0.0, 1.0],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        0.2,
    );
    let right_opaque = make_ndc_rect_mesh(0.125, -0.75, 0.875, 0.75, 0.5, [0.0, 0.0, 1.0]);
    let right_model = Model3D::new(right_opaque, None, None).with_texture_hash(Some(tex_white));
    scene.push_model(
        SceneLayer::WorldEntity,
        30.0,
        4,
        &right_model,
        BlendMode::Opaque,
        [0.5, 0.5, 0.5, 1.0],
    );
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        40.0,
        5,
        SpriteQuad {
            x0: 72.0,
            y0: 16.0,
            x1: 120.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 1.0, 0.0, 0.5],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        0.2,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    let left_px = pixel_at(&pixels, 128, 32, 64);
    assert!(
        left_px[0].abs_diff(127) <= 8 && left_px[1] <= 8 && left_px[2].abs_diff(128) <= 8,
        "Opaque mesh must precede lower-sort_key AlphaBlend sprite (expected purple ~127,0,128), got {left_px:?}"
    );
    let right_px = pixel_at(&pixels, 128, 96, 64);
    assert!(
        right_px[0].abs_diff(127) <= 8 && right_px[1].abs_diff(128) <= 8 && right_px[2] <= 8,
        "Transparent draws must stay back-to-front after opaque (expected ~127,128,0), got {right_px:?}"
    );
}

#[test]
fn test_closer_3d_mesh_depth_occludes_behind_entity_sprite() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_white = 0xDD03_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_white,
        4,
        4,
        &[255u8; 4 * 4 * 4],
    );

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));
    const DEPTH_RANGE: f32 = 50000.0;

    // Closer 3D opaque mesh projecting onto screen [40..88, 40..88] at world_y in [452..548],
    // canceling LOOKAT_Y_OFFSET * 0.5 = 40 px via z = 40.0 / Z_ELEVATION_SCREEN_FACTOR.
    let mesh_world_z = 40.0 / Z_ELEVATION_SCREEN_FACTOR;
    let mesh_vertices = vec![
        MeshVertex {
            position: [476.0, 452.0, mesh_world_z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [524.0, 452.0, mesh_world_z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [524.0, 548.0, mesh_world_z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [476.0, 548.0, mesh_world_z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    let closer_mesh = Arc::new(MeshFile {
        id: jx2_render::MeshId::next(),
        vertices: mesh_vertices,
        indices: vec![0, 1, 2, 0, 2, 3],
        subsets: vec![MeshSubset {
            index_start: 0,
            index_count: 6,
            material_id: 0,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    });
    let mesh_z = camera.project_isometric_depth(452.0, mesh_world_z, DEPTH_RANGE);
    let behind_depth_z = camera.project_isometric_depth(380.0, 0.0, DEPTH_RANGE);
    let front_depth_z = camera.project_isometric_depth(600.0, 0.0, DEPTH_RANGE);
    assert!(
        behind_depth_z > mesh_z && front_depth_z < mesh_z,
        "expected behind_depth_z ({behind_depth_z}) > mesh_z ({mesh_z}) > front_depth_z ({front_depth_z})"
    );

    let mut scene = SceneQueue::new();
    let closer_model = Model3D::new(closer_mesh, None, None).with_texture_hash(Some(tex_white));
    scene.push_model(
        SceneLayer::WorldEntity,
        500.0,
        1,
        &closer_model,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
    );
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        380.0,
        2,
        SpriteQuad {
            x0: 16.0,
            y0: 16.0,
            x1: 112.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 1.0, 0.0, 1.0],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        behind_depth_z,
    );
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        600.0,
        3,
        SpriteQuad {
            x0: 64.0,
            y0: 64.0,
            x1: 104.0,
            y1: 104.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [0.0, 0.0, 1.0, 1.0],
        },
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        true,
        front_depth_z,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: camera.build_isometric_view_proj(DEPTH_RANGE),
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    let occluded_px = pixel_at(&pixels, 128, 50, 50);
    assert!(
        occluded_px[0] >= 245 && occluded_px[1] <= 10 && occluded_px[2] <= 10,
        "closer 3D mesh must occlude behind-entity 2D sprite (expected red), got {occluded_px:?}"
    );
    let unoccluded_px = pixel_at(&pixels, 128, 24, 24);
    assert!(
        unoccluded_px[1] >= 245 && unoccluded_px[0] <= 10 && unoccluded_px[2] <= 10,
        "behind-entity 2D sprite outside 3D mesh must remain green, got {unoccluded_px:?}"
    );
    let front_px = pixel_at(&pixels, 128, 76, 76);
    assert!(
        front_px[2] >= 245 && front_px[0] <= 10 && front_px[1] <= 10,
        "in-front 2D sprite (depth_z < mesh_z) must draw over 3D mesh (expected blue), got {front_px:?}"
    );
}

fn make_ndc_uv_quad_mesh(x0: f32, y0: f32, x1: f32, y1: f32, u0: f32, u1: f32) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [x0, y0, 0.5],
            normal: [0.0, 0.0, -1.0],
            uv: [u0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y0, 0.5],
            normal: [0.0, 0.0, -1.0],
            uv: [u1, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y1, 0.5],
            normal: [0.0, 0.0, -1.0],
            uv: [u1, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x0, y1, 0.5],
            normal: [0.0, 0.0, -1.0],
            uv: [u0, 0.0],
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
fn test_wrap_mode_bind_groups_cached_distinctly_and_invalidated() {
    let ctx = GraphicsContext::new_headless(128, 64, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 64);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    // 4x1 strip: left texel = red, middle = black, right texel = blue.
    let tex_key = 0xEE01_0001;
    let strip_pixels: [u8; 4 * 4] = [
        255, 0, 0, 255, // u = 0.125 (left edge)
        0, 0, 0, 255, // u = 0.375
        0, 0, 0, 255, // u = 0.625
        0, 0, 255, 255, // u = 0.875 (right edge)
    ];
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), tex_key, 4, 1, &strip_pixels);

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

    let mut scene = SceneQueue::new();
    let empty_pose = SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    };
    // Left half: Repeat mesh with UV [-0.125, 1.125] wraps left edge to right-edge blue.
    let repeat_mesh = make_ndc_uv_quad_mesh(-1.0, -1.0, 0.0, 1.0, -0.125, 1.125);
    scene.push_mesh_textured(
        SceneLayer::WorldEntity,
        10.0,
        1,
        repeat_mesh,
        empty_pose.clone(),
        None,
        Some(tex_key),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0; 4],
    );
    // Right half: ClampToEdge VFX mesh with identical tex_key and UV [-0.125, 1.125] clamps to left-edge red.
    let clamp_mesh = make_ndc_uv_quad_mesh(0.0, -1.0, 1.0, 1.0, -0.125, 1.125);
    scene.push_vfx_mesh(
        SceneLayer::WorldEntity,
        20.0,
        2,
        clamp_mesh,
        empty_pose,
        Some(tex_key),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0; 4],
        true,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 64),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let stats_first = pipeline.cache_stats();
    assert_eq!(stats_first.model_bind_group_cache_len, 2);
    assert_eq!(stats_first.model_bind_group_creates, 2);

    // Second render reuses both cached BindGroups without extra creations.
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 64),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );
    let stats_second = pipeline.cache_stats();
    assert_eq!(stats_second.model_bind_group_cache_len, 2);
    assert_eq!(stats_second.model_bind_group_creates, 2);

    let pixels = readback_offscreen_rgba8(&ctx);
    // At x=0 of Repeat quad (u = -0.125 -> wraps to 0.875), pixel must be blue.
    let repeat_left_px = pixel_at(&pixels, 128, 0, 32);
    assert!(
        repeat_left_px[2] >= 245 && repeat_left_px[0] <= 10,
        "Repeat mesh at u=-0.125 must wrap to right-edge blue, got {repeat_left_px:?}"
    );
    // At x=64 of ClampToEdge quad (u = -0.125 -> clamps to 0.0), pixel must be red.
    let clamp_left_px = pixel_at(&pixels, 128, 64, 32);
    assert!(
        clamp_left_px[0] >= 245 && clamp_left_px[2] <= 10,
        "ClampToEdge VFX mesh at u=-0.125 must clamp to left-edge red, got {clamp_left_px:?}"
    );

    // Invalidating tex_key must evict both Repeat and ClampToEdge BindGroups.
    pipeline.invalidate_texture_bind_groups(tex_cache.cache_id(), &[tex_key]);
    assert_eq!(pipeline.cache_stats().model_bind_group_cache_len, 0);
}

#[test]
fn test_clamp_to_edge_sprite_quad_does_not_bleed_opposite_edge() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 64, 64);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    // 2x1 texture: left texel = green, right texel = red.
    let tex_key = 0xEE02_0001;
    let pixels_2x1: [u8; 2 * 4] = [0, 255, 0, 255, 255, 0, 0, 255];
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), tex_key, 2, 1, &pixels_2x1);

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

    let mut scene = SceneQueue::new();
    scene.push_sprite_with_depth_z(
        SceneLayer::WorldEntity,
        10.0,
        1,
        SpriteQuad {
            x0: 0.0,
            y0: 0.0,
            x1: 64.0,
            y1: 64.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
        BlendMode::Opaque,
        u64::from(tex_key),
        true,
        0.5,
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (64, 64),
        &scene_uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    // At x=0 (u = 0.5/64), Repeat would blend ~48% red from the right edge; ClampToEdge stays pure green.
    let left_edge = pixel_at(&pixels, 64, 0, 32);
    assert!(
        left_edge[0] <= 2 && left_edge[1] >= 250,
        "ClampToEdge sprite left edge must not bleed right-edge red, got {left_edge:?}"
    );
    let right_edge = pixel_at(&pixels, 64, 63, 32);
    assert!(
        right_edge[0] >= 250 && right_edge[1] <= 2,
        "ClampToEdge sprite right edge must not bleed left-edge green, got {right_edge:?}"
    );
}

#[test]
fn test_skinned_mesh_lighting_clamps_at_one_in_opaque_and_alpha_test() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let tex_key = 0xCC01_0001;
    let texel = [205u8, 174, 157, 255];
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), tex_key, 4, 4, &texel.repeat(16));

    let mesh_lit = make_ndc_rect_mesh(-0.9, -0.5, -0.1, 0.5, 0.25, [0.0, 0.0, 1.0]);
    let mesh_shadow = make_ndc_rect_mesh(0.1, -0.5, 0.9, 0.5, 0.25, [0.0, 0.0, -1.0]);
    let model_lit = Model3D::new(mesh_lit, None, None).with_texture_hash(Some(tex_key));
    let model_shadow = Model3D::new(mesh_shadow, None, None).with_texture_hash(Some(tex_key));

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [0.7, 0.7, 0.7, 1.0],
        diffuse_color: [0.7, 0.7, 0.7, 1.0],
    };

    for blend_mode in [BlendMode::Opaque, BlendMode::AlphaTest] {
        clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);

        let mut scene = SceneQueue::new();
        scene.push_model(
            SceneLayer::WorldEntity,
            10.0,
            1,
            &model_lit,
            blend_mode,
            [1.0; 4],
        );
        scene.push_model(
            SceneLayer::WorldEntity,
            20.0,
            2,
            &model_shadow,
            blend_mode,
            [1.0; 4],
        );

        pipeline.render_scene_queue(
            ctx.device(),
            ctx.queue(),
            target_view,
            Some(&depth_view),
            (128, 128),
            &scene_uniforms,
            &tex_cache,
            &scene,
            &[],
        );

        let pixels = readback_offscreen_rgba8(&ctx);
        let px_lit = pixel_at(&pixels, 128, 32, 64);
        assert!(
            px_lit[0].abs_diff(205) <= 1
                && px_lit[1].abs_diff(174) <= 1
                && px_lit[2].abs_diff(157) <= 1,
            "{blend_mode:?} front-facing lighting must clamp at 1.0 (~(205, 174, 157)), got {px_lit:?}"
        );

        let px_shadow = pixel_at(&pixels, 128, 96, 64);
        assert!(
            px_shadow[0].abs_diff(144) <= 2
                && px_shadow[1].abs_diff(122) <= 2
                && px_shadow[2].abs_diff(110) <= 2,
            "{blend_mode:?} shadowed lighting must scale by 0.7 (~(144, 122, 110)), got {px_shadow:?}"
        );
    }
}

#[test]
fn test_skinned_mesh_dynamic_point_lights_illuminate_with_radial_falloff() {
    let ctx = match GraphicsContext::new_headless(64, 64, RenderConfig::default()) {
        Ok(ctx) => ctx,
        Err(e) => {
            eprintln!("Skipping headless point light test: {e}");
            return;
        }
    };
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must have offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 64, 64);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_key = 9001u32;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_key,
        1,
        1,
        &[255, 255, 255, 255],
    );

    let mesh = make_ndc_rect_mesh(-0.8, -0.8, 0.8, 0.8, 0.25, [0.0, 0.0, 1.0]);
    let model = Model3D::new(mesh, None, None).with_texture_hash(Some(tex_key));
    let mut scene = SceneQueue::new();
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0; 4],
    );

    let dark_scene = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [0.0, 0.0, 0.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    // Without point lights, unlit dark scene renders black at center.
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (64, 64),
        &dark_scene,
        &tex_cache,
        &scene,
        &[],
    );
    let dark_px = pixel_at(&readback_offscreen_rgba8(&ctx), 64, 32, 32);
    assert_eq!(dark_px, [0, 0, 0, 255]);

    // With a red point light centered at (0, 0, 0.25), center pixel illuminates brightly.
    pipeline.set_point_lights(
        ctx.queue(),
        &[GpuPointLight {
            pos_radius: [0.0, 0.0, 0.25, 2.0],
            color_intensity: [1.0, 0.2, 0.1, 1.0],
        }],
    );
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (64, 64),
        &dark_scene,
        &tex_cache,
        &scene,
        &[],
    );
    let lit_px = pixel_at(&readback_offscreen_rgba8(&ctx), 64, 32, 32);
    assert!(
        lit_px[0] > 200 && lit_px[1] < 80 && lit_px[2] < 50,
        "point light must illuminate center pixel red, got {lit_px:?}"
    );
}
