//! Headless GPU verification for persistent `BladeTrail` buffers, unlit double-sided
//! `SrcAlpha/OneMinusSrcAlpha` & Screen (`One/OneMinusSrcColor`) blending, and per-vertex RGBA.

use jx2_render::{
    BladeRibbonVertex, BladeTrailDraw, EntityRenderPipeline, EntityTextureCache, GraphicsContext,
    RenderConfig, SceneQueue, SkinnedSceneUniforms, MAT4_IDENTITY,
};

fn create_depth_24_plus(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("blade_trail_test_depth"),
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
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn readback_offscreen_rgba8(ctx: &GraphicsContext) -> Vec<u8> {
    let (width, height) = ctx.viewport_size;
    let target = ctx
        .offscreen_target
        .as_ref()
        .expect("headless context must own offscreen_target");
    let unpadded_bpr = width * 4;
    let padded_bpr = (unpadded_bpr + 255) & !255;
    let buf_size = (padded_bpr * height) as u64;

    let readback = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("blade_trail_test_readback"),
        size: buf_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("blade_trail_test_readback_enc"),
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
                bytes_per_row: Some(padded_bpr),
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
    let mut out = vec![0u8; (width * height * 4) as usize];
    for y in 0..height as usize {
        let src_off = y * padded_bpr as usize;
        let dst_off = y * unpadded_bpr as usize;
        out[dst_off..dst_off + unpadded_bpr as usize]
            .copy_from_slice(&mapped[src_off..src_off + unpadded_bpr as usize]);
    }
    drop(mapped);
    readback.unmap();
    out
}

fn fullscreen_trail_quad(color: [f32; 4]) -> Vec<BladeRibbonVertex> {
    let tl = BladeRibbonVertex::new([-1.0, 1.0, 0.5], [0.0, 0.0], color);
    let bl = BladeRibbonVertex::new([-1.0, -1.0, 0.5], [0.0, 1.0], color);
    let tr = BladeRibbonVertex::new([1.0, 1.0, 0.5], [1.0, 0.0], color);
    let br = BladeRibbonVertex::new([1.0, -1.0, 0.5], [1.0, 1.0], color);
    vec![tl, bl, tr, tr, bl, br]
}

fn render_trail_only(
    ctx: &GraphicsContext,
    pipeline: &mut EntityRenderPipeline,
    tex_cache: &EntityTextureCache,
    depth_view: &wgpu::TextureView,
    clear_color: wgpu::Color,
    trails: &[BladeTrailDraw<'_>],
) -> Vec<u8> {
    let empty_scene = SceneQueue::new();
    let scenes = [&empty_scene];
    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        ..Default::default()
    };
    let target_view = ctx
        .offscreen_target
        .as_ref()
        .expect("offscreen target")
        .create_view(&wgpu::TextureViewDescriptor::default());

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("blade_trail_test_enc"),
        });
    pipeline.record_scene_queues_with_trails(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        &target_view,
        Some(depth_view),
        wgpu::LoadOp::Clear(clear_color),
        ctx.viewport_size,
        &scene_uniforms,
        tex_cache,
        &scenes,
        trails,
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));
    readback_offscreen_rgba8(ctx)
}

#[test]
fn blade_trail_reuses_persistent_vertex_buffer_across_frames() {
    let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
        return;
    };
    let depth_view = create_depth_24_plus(ctx.device(), 32, 32);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let verts = fullscreen_trail_quad([1.0, 0.0, 0.0, 0.5]);
    let draws = [BladeTrailDraw {
        vertices: &verts,
        texture_key: None,
        screen_blend: false,
    }];

    for _ in 0..3 {
        let _ = render_trail_only(
            &ctx,
            &mut pipeline,
            &tex_cache,
            &depth_view,
            wgpu::Color::BLACK,
            &draws,
        );
    }

    assert_eq!(pipeline.trail_vertex_alloc_count(), 1);
}

#[test]
fn blade_trail_preserves_vertex_alpha_and_supports_screen_and_alpha_blend() {
    let Ok(ctx) = GraphicsContext::new_headless(16, 16, RenderConfig::default()) else {
        return;
    };
    let depth_view = create_depth_24_plus(ctx.device(), 16, 16);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_key = 0xBEEFu32;
    let white = [255u8; 4 * 4];
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), tex_key, 2, 2, &white);

    let verts = fullscreen_trail_quad([1.0, 0.0, 0.0, 0.5]);
    let clear = wgpu::Color {
        r: 0.0,
        g: 0.25,
        b: 0.5,
        a: 1.0,
    };

    let alpha_pixels = render_trail_only(
        &ctx,
        &mut pipeline,
        &tex_cache,
        &depth_view,
        clear,
        &[BladeTrailDraw {
            vertices: &verts,
            texture_key: Some(tex_key),
            screen_blend: false,
        }],
    );
    let screen_pixels = render_trail_only(
        &ctx,
        &mut pipeline,
        &tex_cache,
        &depth_view,
        clear,
        &[BladeTrailDraw {
            vertices: &verts,
            texture_key: Some(tex_key),
            screen_blend: true,
        }],
    );

    let center_idx = ((8 * 16 + 8) * 4) as usize;
    let ap = &alpha_pixels[center_idx..center_idx + 4];
    let sp = &screen_pixels[center_idx..center_idx + 4];

    assert!(
        ap[0] > ap[1] && ap[0] > ap[2],
        "alpha blend must stay red-tinted, got {ap:?}"
    );
    assert!(
        sp[0] > sp[1] && sp[0] > sp[2],
        "screen blend must stay red-tinted, got {sp:?}"
    );
    assert_ne!(
        ap, sp,
        "alpha blend and screen blend must produce distinct output pixels"
    );
}
