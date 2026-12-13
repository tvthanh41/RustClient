//! Headless GPU verification for `EntityTextureCache` LRU eviction and
//! paired `EntityRenderPipeline` BindGroup invalidation.

use std::sync::Arc;

use jx2_render::{
    clear_color_target, BlendMode, EntityRenderPipeline, EntityTextureCache, GraphicsContext,
    MeshFile, MeshId, MeshSubset, MeshVertex, RenderConfig, SceneItem, SceneLayer, SceneMeshItem,
    SceneQueue, SceneSpriteItem, SkeletalPose, SkinnedSceneUniforms, SpriteQuad, TextureWrapMode,
    MAT4_IDENTITY,
};

fn empty_pose() -> SkeletalPose {
    SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    }
}

fn make_unit_quad_mesh(id: u64) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [-0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.5, 0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [-0.5, 0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    Arc::new(MeshFile {
        id: MeshId(id),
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

fn create_depth_24_plus(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eviction_test_depth"),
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
        label: Some("eviction_test_readback"),
        size: buf_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("eviction_test_readback_enc"),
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

fn solid_2x2(rgba: [u8; 4]) -> Vec<u8> {
    rgba.into_iter().cycle().take(2 * 2 * 4).collect()
}

#[test]
fn entity_texture_cache_evict_unused_before_pins_current_frame_and_caps_max_entries() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GPU context");
    let mut cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    cache.touch_frame(1);
    cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        10,
        2,
        2,
        &solid_2x2([255, 0, 0, 255]),
    );
    cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        20,
        2,
        2,
        &solid_2x2([0, 255, 0, 255]),
    );

    cache.touch_frame(2);
    cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        30,
        2,
        2,
        &solid_2x2([0, 0, 255, 255]),
    );

    // Frame 3: refresh key 20 via get_view so 30 (frame 2) becomes older than 20 (frame 3).
    // Removing get_view(20) would leave 20 at frame 1 and cause 20 to be evicted instead of 30.
    cache.touch_frame(3);
    assert!(cache.get_view(20).is_some());
    cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        40,
        2,
        2,
        &solid_2x2([255, 255, 0, 255]),
    );

    let evicted = cache.evict_unused_before(2, 2);
    assert_eq!(cache.len(), 2);
    assert_eq!(evicted.len(), 2);
    assert!(evicted.contains(&10));
    assert!(evicted.contains(&30));
    assert!(cache.get_view(10).is_none());
    assert!(cache.get_view(30).is_none());
    assert!(cache.get_view(20).is_some());
    assert!(cache.get_view(40).is_some());
}

#[test]
fn entity_pipeline_invalidate_texture_bind_groups_drops_stale_and_rebinds_new_texture() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GPU context");
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let depth_view = create_depth_24_plus(ctx.device(), 64, 64);

    tex_cache.touch_frame(1);
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        101,
        2,
        2,
        &solid_2x2([255, 0, 0, 255]),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        102,
        2,
        2,
        &solid_2x2([0, 255, 0, 255]),
    );

    let mesh = make_unit_quad_mesh(9001);
    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, 1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    let render_both = |pipeline: &mut EntityRenderPipeline,
                       tex_cache: &EntityTextureCache,
                       tex_a: u32,
                       tex_b: u32| {
        let mut queue = SceneQueue::new();
        queue.push(
            SceneLayer::WorldEntity,
            0.0,
            1,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::clone(&mesh),
                pose: empty_pose(),
                material: None,
                texture_hash: Some(tex_a),
                subset_texture_hashes: Arc::from([Some(tex_a)]),
                world_transform: MAT4_IDENTITY,
                blend_mode: BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: true,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        queue.push(
            SceneLayer::WorldEntity,
            1.0,
            2,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::clone(&mesh),
                pose: empty_pose(),
                material: None,
                texture_hash: Some(tex_b),
                subset_texture_hashes: Arc::from([Some(tex_b)]),
                world_transform: [
                    [0.25, 0.0, 0.0, 0.0],
                    [0.0, 0.25, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.75, 0.75, 0.0, 1.0],
                ],
                blend_mode: BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: true,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        queue.push(
            SceneLayer::WorldEntity,
            2.0,
            3,
            SceneItem::Sprite(SceneSpriteItem {
                quad: SpriteQuad {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 64.0,
                    y1: 64.0,
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    color: [1.0; 4],
                },
                blend_mode: BlendMode::AlphaBlend,
                texture_id: u64::from(tex_a),
                depth_test: false,
                depth_z: 0.0,
            }),
        );
        queue.push(
            SceneLayer::WorldEntity,
            3.0,
            4,
            SceneItem::Sprite(SceneSpriteItem {
                quad: SpriteQuad {
                    x0: 48.0,
                    y0: 48.0,
                    x1: 64.0,
                    y1: 64.0,
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    color: [1.0; 4],
                },
                blend_mode: BlendMode::AlphaBlend,
                texture_id: u64::from(tex_b),
                depth_test: false,
                depth_z: 0.0,
            }),
        );
        let mut encoder = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("eviction_test_enc"),
            });
        let target_view = ctx.offscreen_view.as_ref().expect("offscreen_view");
        clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
        pipeline.record_scene_queue(
            ctx.device(),
            ctx.queue(),
            &mut encoder,
            target_view,
            Some(&depth_view),
            wgpu::LoadOp::Load,
            ctx.viewport_size,
            &scene_uniforms,
            tex_cache,
            &queue,
            &[],
        );
        ctx.queue().submit(std::iter::once(encoder.finish()));
    };

    render_both(&mut pipeline, &tex_cache, 101, 102);
    let stats_before = pipeline.cache_stats();
    assert_eq!(stats_before.model_bind_group_cache_len, 2);
    assert_eq!(stats_before.sprite_bind_group_cache_len, 2);

    // Frame 2: only 102 is touched, 101 is stale.
    tex_cache.touch_frame(2);
    assert!(tex_cache.get_view(102).is_some());
    let evicted = tex_cache.evict_unused_before(2, 16);
    assert_eq!(evicted, vec![101]);
    pipeline.invalidate_texture_bind_groups(tex_cache.cache_id(), &evicted);

    let stats_after = pipeline.cache_stats();
    assert_eq!(stats_after.model_bind_group_cache_len, 1);
    assert_eq!(stats_after.sprite_bind_group_cache_len, 1);

    // Re-upload key 101 as solid blue and verify the invalidated BindGroup rebinds to blue.
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        101,
        2,
        2,
        &solid_2x2([0, 0, 255, 255]),
    );
    render_both(&mut pipeline, &tex_cache, 101, 102);
    let stats_rebound = pipeline.cache_stats();
    assert_eq!(stats_rebound.model_bind_group_cache_len, 2);
    assert_eq!(stats_rebound.sprite_bind_group_cache_len, 2);

    let pixels = readback_offscreen_rgba8(&ctx);
    let center_idx = (32 * 64 + 32) * 4;
    assert!(
        pixels[center_idx + 2] > 200 && pixels[center_idx] < 30,
        "expected re-uploaded blue pixel at center, got {:?}",
        &pixels[center_idx..center_idx + 4]
    );
}
