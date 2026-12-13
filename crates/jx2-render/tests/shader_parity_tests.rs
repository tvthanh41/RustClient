//! Headless GPU shader parity tests for alpha-test discard thresholds and zero-normal fallback.

use std::sync::Arc;

use jx2_render::{
    clear_color_target, BlendMode, EntityRenderPipeline, EntityTextureCache, GraphicsContext,
    MeshFile, MeshSubset, MeshVertex, Model3D, RenderConfig, SceneLayer, SceneQueue,
    SkinnedSceneUniforms, SpriteQuad, MAT4_IDENTITY,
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
