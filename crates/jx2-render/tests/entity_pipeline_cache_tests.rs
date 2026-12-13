//! Headless GPU verification for `EntityRenderPipeline` caching, dynamic uniform slabs,
//! BindGroup reuse, LRU mesh eviction, and consecutive sprite batching.

use std::sync::Arc;

use jx2_render::{
    clear_color_target, BlendMode, BoneKind, EntityRenderPipeline, EntityTextureCache,
    GraphicsContext, MeshBone, MeshFile, MeshId, MeshSubset, MeshVertex, Model3D, RenderConfig,
    SceneItem, SceneLayer, SceneMeshItem, SceneQueue, SkeletalPose, SkinnedSceneUniforms,
    SpriteQuad, TextureWrapMode, MAT4_IDENTITY,
};

fn empty_pose() -> SkeletalPose {
    SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    }
}

fn create_depth_24_plus(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cache_test_depth"),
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
        label: Some("cache_test_readback"),
        size: buf_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cache_test_readback_enc"),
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

fn pixel_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * width + x) * 4) as usize;
    [
        pixels[off],
        pixels[off + 1],
        pixels[off + 2],
        pixels[off + 3],
    ]
}

fn make_ndc_rect_mesh(
    x_range: (f32, f32),
    y_range: (f32, f32),
    z: f32,
    skinned: bool,
) -> Arc<MeshFile> {
    let bone_weights = if skinned {
        [1.0, 0.0, 0.0, 0.0]
    } else {
        [0.0; 4]
    };
    let vertices = vec![
        MeshVertex {
            position: [x_range.0, y_range.1, z],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights,
        },
        MeshVertex {
            position: [x_range.1, y_range.1, z],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights,
        },
        MeshVertex {
            position: [x_range.1, y_range.0, z],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights,
        },
        MeshVertex {
            position: [x_range.0, y_range.0, z],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights,
        },
    ];
    let bones = if skinned {
        vec![MeshBone {
            name: "Bone_0".to_string(),
            parent_name: String::new(),
            parent_index: None,
            kind: BoneKind::Standard,
            offset_matrix: MAT4_IDENTITY,
            local_bind_matrix: MAT4_IDENTITY,
        }]
    } else {
        Vec::new()
    };
    Arc::new(MeshFile {
        id: MeshId::next(),
        vertices,
        indices: vec![0, 2, 1, 0, 3, 2],
        subsets: vec![MeshSubset {
            material_id: 0,
            index_start: 0,
            index_count: 6,
        }],
        bones,
        sockets: Vec::new(),
        max_blend_weights_per_vertex: u32::from(skinned),
    })
}

fn identity_scene_uniforms() -> SkinnedSceneUniforms {
    SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, 1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    }
}

fn translation_mat4(tx: f32, ty: f32, tz: f32) -> [[f32; 4]; 4] {
    let mut m = MAT4_IDENTITY;
    m[3][0] = tx;
    m[3][1] = ty;
    m[3][2] = tz;
    m
}

#[test]
fn repeated_render_scene_queue_reuses_mesh_cache_and_bind_groups_with_zero_growth() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_red = 0xAA00_0001;
    let tex_green = 0xAA00_0002;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_red,
        4,
        4,
        &[255, 0, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_green,
        4,
        4,
        &[0, 255, 0, 255].repeat(16),
    );

    let mesh_static = make_ndc_rect_mesh((-0.8, -0.2), (-0.4, 0.4), 0.5, false);
    let mesh_skinned = make_ndc_rect_mesh((0.2, 0.8), (-0.4, 0.4), 0.5, true);
    let model_static =
        Model3D::new(Arc::clone(&mesh_static), None, None).with_texture_hash(Some(tex_red));
    let model_skinned =
        Model3D::new(Arc::clone(&mesh_skinned), None, None).with_texture_hash(Some(tex_green));

    let mut scene = SceneQueue::new();
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model_static,
        BlendMode::Opaque,
        [1.0; 4],
    );
    scene.push_model(
        SceneLayer::WorldEntity,
        20.0,
        2,
        &model_skinned,
        BlendMode::Opaque,
        [1.0; 4],
    );
    scene.push_sprite(
        SceneLayer::Ground,
        5.0,
        3,
        SpriteQuad {
            x0: 8.0,
            y0: 8.0,
            x1: 24.0,
            y1: 24.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0; 4],
        },
        BlendMode::AlphaBlend,
        tex_green as u64,
    );
    scene.sort();

    let uniforms = identity_scene_uniforms();

    // Frame 1 (warmup)
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene,
        &[],
    );
    let after_warmup = pipeline.cache_stats();
    assert_eq!(after_warmup.mesh_cache_len, 2);
    assert_eq!(after_warmup.mesh_cache_uploads, 2);
    assert_eq!(after_warmup.model_bind_group_cache_len, 2);
    assert_eq!(after_warmup.model_bind_group_creates, 2);
    assert_eq!(after_warmup.sprite_bind_group_cache_len, 1);

    // Frames 2..=5: repeated rendering must not upload meshes or recreate BindGroups.
    for _ in 0..4 {
        clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
        pipeline.render_scene_queue(
            ctx.device(),
            ctx.queue(),
            target_view,
            Some(&depth_view),
            (128, 128),
            &uniforms,
            &tex_cache,
            &scene,
            &[],
        );
    }
    let after_steady = pipeline.cache_stats();
    assert_eq!(after_steady, after_warmup);
}

#[test]
fn mesh_gpu_cache_lru_eviction_and_uncached_id_bypass() {
    let ctx = GraphicsContext::new_headless(64, 64, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 64, 64);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    pipeline.set_mesh_cache_capacity(2);

    let tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let uniforms = identity_scene_uniforms();

    let mesh_a = make_ndc_rect_mesh((-0.5, 0.5), (-0.5, 0.5), 0.5, false);
    let mesh_b = make_ndc_rect_mesh((-0.5, 0.5), (-0.5, 0.5), 0.5, false);
    let mesh_c = make_ndc_rect_mesh((-0.5, 0.5), (-0.5, 0.5), 0.5, false);

    let render_meshes = |pipeline: &mut EntityRenderPipeline, meshes: &[&Arc<MeshFile>]| {
        let mut q = SceneQueue::new();
        for (i, m) in meshes.iter().enumerate() {
            let model = Model3D::new(Arc::clone(m), None, None);
            q.push_model(
                SceneLayer::WorldEntity,
                i as f64,
                i as u64,
                &model,
                BlendMode::Opaque,
                [1.0; 4],
            );
        }
        pipeline.render_scene_queue(
            ctx.device(),
            ctx.queue(),
            target_view,
            Some(&depth_view),
            (64, 64),
            &uniforms,
            &tex_cache,
            &q,
            &[],
        );
    };

    // Frame 1: A and B fill capacity 2.
    render_meshes(&mut pipeline, &[&mesh_a, &mesh_b]);
    assert_eq!(pipeline.cache_stats().mesh_cache_len, 2);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 2);

    // Frame 2: Touch A so B becomes least-recently used.
    render_meshes(&mut pipeline, &[&mesh_a]);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 2);

    // Frame 3: Insert C -> evicts B, keeps A.
    render_meshes(&mut pipeline, &[&mesh_c]);
    assert_eq!(pipeline.cache_stats().mesh_cache_len, 2);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 3);

    // Frame 4: A is still cached (no upload).
    render_meshes(&mut pipeline, &[&mesh_a]);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 3);

    // Frame 5: B was evicted -> re-uploading increments upload count to 4.
    render_meshes(&mut pipeline, &[&mesh_b]);
    assert_eq!(pipeline.cache_stats().mesh_cache_len, 2);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 4);

    // Frame 6: Mutated/invalidated mesh bypasses MeshGpuCache completely.
    let mut transient = (*mesh_a).clone();
    transient.invalidate_id();
    assert_eq!(transient.id, MeshId::UNCACHED);
    let transient = Arc::new(transient);
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    render_meshes(&mut pipeline, &[&transient]);
    assert_eq!(pipeline.cache_stats().mesh_cache_len, 2);
    assert_eq!(pipeline.cache_stats().mesh_cache_uploads, 4);
    let pixels = readback_offscreen_rgba8(&ctx);
    let center = pixel_at(&pixels, 64, 32, 32);
    assert!(
        center[0] >= 220 && center[1] >= 220 && center[2] >= 220,
        "uncached mesh must still render white fallback pixels, got {center:?}"
    );
}

#[test]
fn dynamic_uniform_slabs_reallocate_and_refresh_bind_groups_cleanly() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_blue = 0xBB00_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_blue,
        4,
        4,
        &[0, 0, 255, 255].repeat(16),
    );

    let initial_stats = pipeline.cache_stats();
    let static_mesh = make_ndc_rect_mesh((-0.9, -0.8), (-0.9, -0.8), 0.7, false);
    let skinned_mesh = make_ndc_rect_mesh((-0.2, 0.2), (-0.2, 0.2), 0.3, true);

    let mut scene = SceneQueue::new();
    // 70 static models exceed initial model_slab capacity (64) without growing bone_slab.
    for i in 0..70u64 {
        let model =
            Model3D::new(Arc::clone(&static_mesh), None, None).with_texture_hash(Some(tex_blue));
        scene.push_model(
            SceneLayer::WorldEntity,
            i as f64,
            i,
            &model,
            BlendMode::Opaque,
            [1.0; 4],
        );
    }
    // 20 skinned items exceed initial bone_slab capacity (16); last one shifts right to x = +0.5.
    for i in 0..20u64 {
        let shift_x = if i == 19 { 0.5 } else { -0.5 };
        scene.push(
            SceneLayer::WorldEntity,
            100.0 + i as f64,
            100 + i,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::clone(&skinned_mesh),
                pose: SkeletalPose {
                    bone_palette: vec![translation_mat4(shift_x, 0.0, 0.0)],
                    socket_matrices: Vec::new(),
                },
                material: None,
                texture_hash: Some(tex_blue),
                subset_texture_hashes: Arc::from([]),
                world_transform: MAT4_IDENTITY,
                blend_mode: BlendMode::Opaque,
                tint: [1.0; 4],
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
    }
    scene.sort();

    let uniforms = identity_scene_uniforms();
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let grown = pipeline.cache_stats();
    assert!(grown.model_slab_capacity >= 90);
    assert!(grown.model_slab_generation > initial_stats.model_slab_generation);
    assert!(grown.bone_slab_capacity >= 20);
    assert!(grown.bone_slab_generation > initial_stats.bone_slab_generation);
    assert_eq!(grown.last_bone_matrices_uploaded, 20);
    assert_eq!(grown.mesh_cache_len, 2);

    // Pixel at NDC (+0.5, 0.0) -> screen (96, 64) must be blue from the 20th skinned mesh.
    let pixels = readback_offscreen_rgba8(&ctx);
    let right_px = pixel_at(&pixels, 128, 96, 64);
    assert!(
        right_px[0] <= 10 && right_px[1] <= 10 && right_px[2] >= 245,
        "20th skinned mesh after slab growth must render blue at (96, 64), got {right_px:?}"
    );

    // Next frame with the same queue must not grow slabs or recreate BindGroups again.
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene,
        &[],
    );
    assert_eq!(pipeline.cache_stats(), grown);
}

#[test]
fn consecutive_identical_sprites_batch_and_split_on_state_change() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_green = 0xCC00_0001;
    let tex_red = 0xCC00_0002;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_green,
        4,
        4,
        &[0, 255, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_red,
        4,
        4,
        &[255, 0, 0, 255].repeat(16),
    );

    let quad = |x0: f32, y0: f32, x1: f32, y1: f32| SpriteQuad {
        x0,
        y0,
        x1,
        y1,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color: [1.0; 4],
    };

    // 1. Four consecutive identical-state sprites merge into 1 batch.
    let mut batched = SceneQueue::new();
    let boxes = [
        (8.0, 8.0, 32.0, 32.0),
        (96.0, 8.0, 120.0, 32.0),
        (8.0, 96.0, 32.0, 120.0),
        (96.0, 96.0, 120.0, 120.0),
    ];
    for (i, &(x0, y0, x1, y1)) in boxes.iter().enumerate() {
        batched.push_sprite(
            SceneLayer::Ground,
            i as f64,
            i as u64,
            quad(x0, y0, x1, y1),
            BlendMode::AlphaBlend,
            tex_green as u64,
        );
    }
    batched.sort();

    let uniforms = identity_scene_uniforms();
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &batched,
        &[],
    );
    let stats = pipeline.cache_stats();
    assert_eq!(stats.last_sprite_batch_count, 1);
    assert_eq!(stats.last_sprite_quad_count, 4);

    let pixels = readback_offscreen_rgba8(&ctx);
    for (cx, cy) in [(20, 20), (108, 20), (20, 108), (108, 108)] {
        let px = pixel_at(&pixels, 128, cx, cy);
        assert!(
            px[0] <= 10 && px[1] >= 245 && px[2] <= 10,
            "batched quad at ({cx}, {cy}) must be green, got {px:?}"
        );
    }

    // 2. State changes (texture, blend mode, depth_test) split batches cleanly.
    let mut mixed = SceneQueue::new();
    mixed.push_sprite(
        SceneLayer::Ground,
        1.0,
        1,
        quad(8.0, 8.0, 24.0, 24.0),
        BlendMode::AlphaBlend,
        tex_green as u64,
    );
    mixed.push_sprite(
        SceneLayer::Ground,
        2.0,
        2,
        quad(28.0, 8.0, 44.0, 24.0),
        BlendMode::AlphaBlend,
        tex_green as u64,
    );
    mixed.push_sprite(
        SceneLayer::Ground,
        3.0,
        3,
        quad(56.0, 8.0, 72.0, 24.0),
        BlendMode::AlphaBlend,
        tex_red as u64,
    );
    mixed.push_sprite(
        SceneLayer::Ground,
        4.0,
        4,
        quad(80.0, 8.0, 96.0, 24.0),
        BlendMode::Additive,
        tex_red as u64,
    );
    mixed.push_sprite_with_depth(
        SceneLayer::Ground,
        5.0,
        5,
        quad(104.0, 8.0, 120.0, 24.0),
        BlendMode::Additive,
        tex_red as u64,
        false,
    );
    mixed.sort();

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &mixed,
        &[],
    );
    let mixed_stats = pipeline.cache_stats();
    assert_eq!(mixed_stats.last_sprite_batch_count, 4);
    assert_eq!(mixed_stats.last_sprite_quad_count, 5);
}

#[test]
fn cached_rendering_matches_uncached_pixel_output_identically() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_red = 0xDD00_0001;
    let tex_green = 0xDD00_0002;
    let tex_blue = 0xDD00_0003;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_red,
        4,
        4,
        &[255, 0, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_green,
        4,
        4,
        &[0, 255, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_blue,
        4,
        4,
        &[0, 0, 255, 255].repeat(16),
    );

    let build_scene = |uncached: bool| {
        let mut static_mesh = (*make_ndc_rect_mesh((-0.8, -0.1), (-0.5, 0.5), 0.5, false)).clone();
        let mut skinned_mesh = (*make_ndc_rect_mesh((-0.2, 0.2), (-0.3, 0.3), 0.4, true)).clone();
        let mut overlay_mesh = (*make_ndc_rect_mesh((-0.2, 0.2), (-0.2, 0.2), 0.9, false)).clone();
        if uncached {
            static_mesh.invalidate_id();
            skinned_mesh.invalidate_id();
            overlay_mesh.invalidate_id();
        }
        let mut q = SceneQueue::new();
        q.push_sprite(
            SceneLayer::Ground,
            1.0,
            1,
            SpriteQuad {
                x0: 10.0,
                y0: 10.0,
                x1: 50.0,
                y1: 50.0,
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                color: [1.0, 1.0, 1.0, 1.0],
            },
            BlendMode::AlphaBlend,
            tex_green as u64,
        );
        q.push_sprite(
            SceneLayer::Ground,
            2.0,
            2,
            SpriteQuad {
                x0: 70.0,
                y0: 10.0,
                x1: 110.0,
                y1: 50.0,
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                color: [1.0, 1.0, 1.0, 1.0],
            },
            BlendMode::AlphaBlend,
            tex_green as u64,
        );
        q.push(
            SceneLayer::WorldEntity,
            10.0,
            10,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::new(static_mesh),
                pose: empty_pose(),
                material: None,
                texture_hash: Some(tex_red),
                subset_texture_hashes: Arc::from([]),
                world_transform: MAT4_IDENTITY,
                blend_mode: BlendMode::Opaque,
                tint: [1.0; 4],
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        q.push(
            SceneLayer::WorldEntity,
            20.0,
            20,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::new(skinned_mesh),
                pose: SkeletalPose {
                    bone_palette: vec![translation_mat4(0.45, -0.25, 0.0)],
                    socket_matrices: Vec::new(),
                },
                material: None,
                texture_hash: Some(tex_blue),
                subset_texture_hashes: Arc::from([]),
                world_transform: MAT4_IDENTITY,
                blend_mode: BlendMode::Opaque,
                tint: [1.0; 4],
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        q.push(
            SceneLayer::SkyOverlay,
            30.0,
            30,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::new(overlay_mesh),
                pose: empty_pose(),
                material: None,
                texture_hash: Some(tex_green),
                subset_texture_hashes: Arc::from([]),
                world_transform: MAT4_IDENTITY,
                blend_mode: BlendMode::Additive,
                tint: [0.5, 0.5, 0.5, 1.0],
                depth_test: false,
                unlit: true,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        q.sort();
        q
    };

    let uniforms = identity_scene_uniforms();

    // Uncached baseline: fresh pipeline + MeshId::UNCACHED meshes.
    let mut uncached_pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let uncached_scene = build_scene(true);
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    uncached_pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &uncached_scene,
        &[],
    );
    assert_eq!(uncached_pipeline.cache_stats().mesh_cache_len, 0);
    let pixels_uncached = readback_offscreen_rgba8(&ctx);

    // Cached warm pipeline: render 3 frames with cacheable meshes and compare frame 3.
    let mut cached_pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let cached_scene = build_scene(false);
    for _ in 0..3 {
        clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
        cached_pipeline.render_scene_queue(
            ctx.device(),
            ctx.queue(),
            target_view,
            Some(&depth_view),
            (128, 128),
            &uniforms,
            &tex_cache,
            &cached_scene,
            &[],
        );
    }
    assert_eq!(cached_pipeline.cache_stats().mesh_cache_len, 3);
    assert_eq!(cached_pipeline.cache_stats().mesh_cache_uploads, 3);
    let pixels_cached = readback_offscreen_rgba8(&ctx);

    assert_eq!(
        pixels_cached, pixels_uncached,
        "warm cached render_scene_queue output must match uncached rendering pixel-for-pixel"
    );
}

#[test]
fn record_scene_queue_shares_encoder_with_terrain_and_handles_clear_on_empty() {
    use jx2_render::{
        CameraUniform, TerrainQuadVertex, TerrainRenderer, TerrainTextureAtlas, TileAtlasKey,
    };

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut terrain = TerrainRenderer::new(&ctx, 16);
    let mut atlas = TerrainTextureAtlas::new(128, 128, Some(ctx.device()));
    let red_alloc = atlas
        .upload_tile(
            Some(ctx.queue()),
            TileAtlasKey::new(7, 0),
            16,
            16,
            &[255, 0, 0, 255].repeat(16 * 16),
        )
        .expect("upload red tile");
    let terrain_quad = [
        TerrainQuadVertex::new([8.0, 32.0], [red_alloc.uv.u0, red_alloc.uv.v0], [1.0; 4]),
        TerrainQuadVertex::new([56.0, 32.0], [red_alloc.uv.u1, red_alloc.uv.v0], [1.0; 4]),
        TerrainQuadVertex::new([56.0, 96.0], [red_alloc.uv.u1, red_alloc.uv.v1], [1.0; 4]),
        TerrainQuadVertex::new([8.0, 96.0], [red_alloc.uv.u0, red_alloc.uv.v1], [1.0; 4]),
    ];
    let terrain_uniform = CameraUniform {
        viewport_size: [128.0, 128.0],
        _padding: [0.0; 2],
        ambient_rgba: [1.0; 4],
    };

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_green = 0xBB00_0001;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_green,
        4,
        4,
        &[0, 255, 0, 255].repeat(16),
    );
    let mesh = make_ndc_rect_mesh((0.2, 0.8), (-0.5, 0.5), 0.5, false);
    let model = Model3D::new(mesh, None, None).with_texture_hash(Some(tex_green));
    let mut scene = SceneQueue::new();
    scene.push_model(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0; 4],
    );
    scene.sort();
    let uniforms = identity_scene_uniforms();

    // Record both terrain (LoadOp::Clear) and entity scene (LoadOp::Load) into ONE encoder + ONE submit.
    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("shared_terrain_and_entity_encoder"),
        });
    terrain
        .record_batch(
            &ctx,
            &mut encoder,
            target_view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &atlas,
            terrain_uniform,
            &terrain_quad,
        )
        .expect("record terrain batch");
    pipeline.record_scene_queue(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Load,
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene,
        &[],
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let composite = readback_offscreen_rgba8(&ctx);
    let left_px = pixel_at(&composite, 128, 32, 64);
    let right_px = pixel_at(&composite, 128, 96, 64);
    let corner_px = pixel_at(&composite, 128, 2, 2);
    assert!(
        left_px[0] > 200 && left_px[1] < 20 && left_px[2] < 20,
        "left terrain quad must be red, got {left_px:?}"
    );
    assert!(
        right_px[0] < 20 && right_px[1] > 200 && right_px[2] < 20,
        "right entity mesh must be green, got {right_px:?}"
    );
    assert_eq!(
        corner_px,
        [0, 0, 0, 255],
        "background must be cleared black"
    );

    // Empty SceneQueue with LoadOp::Clear must still clear the color target.
    let empty_scene = SceneQueue::new();
    let mut clear_encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipeline.record_scene_queue(
        ctx.device(),
        ctx.queue(),
        &mut clear_encoder,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Clear(wgpu::Color::BLUE),
        (128, 128),
        &uniforms,
        &tex_cache,
        &empty_scene,
        &[],
    );
    ctx.queue().submit(std::iter::once(clear_encoder.finish()));

    let cleared = readback_offscreen_rgba8(&ctx);
    assert_eq!(
        pixel_at(&cleared, 128, 32, 64),
        [0, 0, 255, 255],
        "empty record_scene_queue with LoadOp::Clear must clear target to blue"
    );
}

#[test]
fn record_scene_queues_merges_sorted_queues_and_preserves_queue_idx_tie_break() {
    let ctx = GraphicsContext::new_headless(128, 64, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 64);

    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_white = 0xCC00_0001u32;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_white,
        4,
        4,
        &[255, 255, 255, 255].repeat(16),
    );
    let uniforms = identity_scene_uniforms();

    let make_quad = |x0: f32, x1: f32, color: [f32; 4]| SpriteQuad {
        x0,
        y0: 8.0,
        x1,
        y1: 56.0,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color,
    };

    let red = [1.0, 0.0, 0.0, 1.0];
    let green = [0.0, 1.0, 0.0, 1.0];
    let blue = [0.0, 0.0, 1.0, 1.0];
    let yellow = [1.0, 1.0, 0.0, 1.0];

    let mut q0 = SceneQueue::new();
    let mut q1 = SceneQueue::new();

    // Region A [4..36]: q1 (sort_key=10) must draw before q0 (sort_key=20) -> red on top.
    q0.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        20.0,
        10,
        make_quad(4.0, 36.0, red),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );
    q1.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        10.0,
        11,
        make_quad(4.0, 36.0, green),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );

    // Region B [46..78]: q0 (sort_key=10) must draw before q1 (sort_key=20) -> yellow on top.
    q0.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        10.0,
        20,
        make_quad(46.0, 78.0, blue),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );
    q1.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        20.0,
        21,
        make_quad(46.0, 78.0, yellow),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );

    // Region C [88..120]: equal (layer, sort_key=15, entity_id=42), with q0.insert_order (2) > q1.insert_order (0).
    // Queue index (0 < 1) must win over per-queue insert_order so q1 (green) draws on top of q0 (red).
    q0.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        15.0,
        42,
        make_quad(88.0, 120.0, red),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );
    let mut q1_tie = SceneQueue::new();
    q1_tie.push_sprite_with_depth(
        SceneLayer::WorldEntity,
        15.0,
        42,
        make_quad(88.0, 120.0, green),
        BlendMode::AlphaBlend,
        u64::from(tex_white),
        false,
    );

    // Individually sort all queues to verify cross-queue merge is never skipped when each is sorted.
    q0.sort();
    q1.sort();
    q1_tie.sort();
    assert!(q0.is_sorted() && q1.is_sorted() && q1_tie.is_sorted());

    // Reference: single merged queue appending q0, then q1, then q1_tie.
    let mut merged = q0.clone();
    for item in q1.items().iter().chain(q1_tie.items().iter()) {
        merged.push(item.layer, item.sort_key, item.entity_id, item.item.clone());
    }
    merged.sort();

    let mut enc_multi = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipeline.record_scene_queues(
        ctx.device(),
        ctx.queue(),
        &mut enc_multi,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        (128, 64),
        &uniforms,
        &tex_cache,
        &[&q0, &q1, &q1_tie],
        &[],
    );
    ctx.queue().submit(std::iter::once(enc_multi.finish()));
    let multi_pixels = readback_offscreen_rgba8(&ctx);

    let mut enc_single = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipeline.record_scene_queue(
        ctx.device(),
        ctx.queue(),
        &mut enc_single,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        (128, 64),
        &uniforms,
        &tex_cache,
        &merged,
        &[],
    );
    ctx.queue().submit(std::iter::once(enc_single.finish()));
    let single_pixels = readback_offscreen_rgba8(&ctx);

    assert_eq!(
        multi_pixels, single_pixels,
        "record_scene_queues output must match single merged SceneQueue pixel-for-pixel"
    );
    assert_eq!(pixel_at(&multi_pixels, 128, 20, 32), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&multi_pixels, 128, 62, 32), [255, 255, 0, 255]);
    assert_eq!(pixel_at(&multi_pixels, 128, 104, 32), [0, 255, 0, 255]);

    // All-empty multi-queue slice with LoadOp::Clear must still clear target.
    let empty_a = SceneQueue::new();
    let empty_b = SceneQueue::new();
    let mut enc_empty = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipeline.record_scene_queues(
        ctx.device(),
        ctx.queue(),
        &mut enc_empty,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Clear(wgpu::Color::BLUE),
        (128, 64),
        &uniforms,
        &tex_cache,
        &[&empty_a, &empty_b],
        &[],
    );
    ctx.queue().submit(std::iter::once(enc_empty.finish()));
    let cleared = readback_offscreen_rgba8(&ctx);
    assert_eq!(pixel_at(&cleared, 128, 20, 32), [0, 0, 255, 255]);
}

fn make_skinned_bone_rect_mesh(
    x_range: (f32, f32),
    y_range: (f32, f32),
    z: f32,
    bone_index: u8,
) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [x_range.0, y_range.1, z],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 0.0],
            bone_indices: [bone_index, 0, 0, 0],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
        },
        MeshVertex {
            position: [x_range.1, y_range.1, z],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 0.0],
            bone_indices: [bone_index, 0, 0, 0],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
        },
        MeshVertex {
            position: [x_range.1, y_range.0, z],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 1.0],
            bone_indices: [bone_index, 0, 0, 0],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
        },
        MeshVertex {
            position: [x_range.0, y_range.0, z],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 1.0],
            bone_indices: [bone_index, 0, 0, 0],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
        },
    ];
    Arc::new(MeshFile {
        id: MeshId::next(),
        vertices,
        indices: vec![0, 2, 1, 0, 3, 2],
        subsets: vec![MeshSubset {
            material_id: 0,
            index_start: 0,
            index_count: 6,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 1,
    })
}

#[test]
fn static_unskinned_mesh_uploads_zero_bone_matrices() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_green = 201u32;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_green,
        4,
        4,
        &[0, 255, 0, 255].repeat(16),
    );

    let static_mesh = make_ndc_rect_mesh((-0.25, 0.25), (-0.25, 0.25), 0.5, false);
    let mut scene = SceneQueue::new();
    let model = Model3D::new(static_mesh, None, None).with_texture_hash(Some(tex_green));
    scene.push_model(
        SceneLayer::WorldEntity,
        1.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0; 4],
    );
    scene.sort();

    let uniforms = identity_scene_uniforms();
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene,
        &[],
    );

    let stats = pipeline.cache_stats();
    assert_eq!(stats.last_bone_matrices_uploaded, 0);

    let pixels = readback_offscreen_rgba8(&ctx);
    let center_px = pixel_at(&pixels, 128, 64, 64);
    assert!(
        center_px[1] >= 245 && center_px[0] <= 10 && center_px[2] <= 10,
        "static unskinned mesh must render green at center (64, 64), got {center_px:?}"
    );
}

#[test]
fn compact_bone_storage_uploads_exact_palette_advances_offsets_and_guards_oob_indices() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx.offscreen_view.as_ref().unwrap();
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let tex_red = 301u32;
    let tex_blue = 302u32;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_red,
        4,
        4,
        &[255, 0, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        tex_blue,
        4,
        4,
        &[0, 0, 255, 255].repeat(16),
    );

    let uniforms = identity_scene_uniforms();

    // 1. 32-bone mesh uploads exactly 32 matrices (2048 bytes), using bone 31 at (+0.5, 0).
    let mesh_32 = make_skinned_bone_rect_mesh((-0.2, 0.2), (-0.2, 0.2), 0.5, 31);
    let mut palette_32 = vec![MAT4_IDENTITY; 32];
    palette_32[31] = translation_mat4(0.5, 0.0, 0.0);
    let mut scene_32 = SceneQueue::new();
    scene_32.push(
        SceneLayer::WorldEntity,
        1.0,
        1,
        SceneItem::Mesh(SceneMeshItem {
            mesh: mesh_32,
            pose: SkeletalPose {
                bone_palette: palette_32,
                socket_matrices: Vec::new(),
            },
            material: None,
            texture_hash: Some(tex_red),
            subset_texture_hashes: Arc::from([]),
            world_transform: MAT4_IDENTITY,
            blend_mode: BlendMode::Opaque,
            tint: [1.0; 4],
            depth_test: true,
            unlit: false,
            morph_overrides: Vec::new(),
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );
    scene_32.sort();

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene_32,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 32);
    let px_32 = readback_offscreen_rgba8(&ctx);
    let right_px = pixel_at(&px_32, 128, 96, 64);
    assert!(
        right_px[0] >= 245 && right_px[1] <= 10 && right_px[2] <= 10,
        "32-bone mesh must render red at (96, 64), got {right_px:?}"
    );

    // 2. Sequential draws (3 bones + 5 bones = 8 matrices) get advancing bone_offset.
    let mesh_draw_a = make_skinned_bone_rect_mesh((-0.15, 0.15), (-0.15, 0.15), 0.5, 1);
    let mesh_draw_b = make_skinned_bone_rect_mesh((-0.15, 0.15), (-0.15, 0.15), 0.5, 4);
    let mut palette_a = vec![MAT4_IDENTITY; 3];
    palette_a[1] = translation_mat4(0.5, 0.0, 0.0);
    let mut palette_b = vec![MAT4_IDENTITY; 5];
    palette_b[4] = translation_mat4(-0.5, 0.0, 0.0);

    let mut scene_seq = SceneQueue::new();
    scene_seq.push(
        SceneLayer::WorldEntity,
        1.0,
        10,
        SceneItem::Mesh(SceneMeshItem {
            mesh: mesh_draw_a,
            pose: SkeletalPose {
                bone_palette: palette_a,
                socket_matrices: Vec::new(),
            },
            material: None,
            texture_hash: Some(tex_red),
            subset_texture_hashes: Arc::from([]),
            world_transform: MAT4_IDENTITY,
            blend_mode: BlendMode::Opaque,
            tint: [1.0; 4],
            depth_test: true,
            unlit: false,
            morph_overrides: Vec::new(),
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );
    scene_seq.push(
        SceneLayer::WorldEntity,
        2.0,
        11,
        SceneItem::Mesh(SceneMeshItem {
            mesh: mesh_draw_b,
            pose: SkeletalPose {
                bone_palette: palette_b,
                socket_matrices: Vec::new(),
            },
            material: None,
            texture_hash: Some(tex_blue),
            subset_texture_hashes: Arc::from([]),
            world_transform: MAT4_IDENTITY,
            blend_mode: BlendMode::Opaque,
            tint: [1.0; 4],
            depth_test: true,
            unlit: false,
            morph_overrides: Vec::new(),
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );
    scene_seq.sort();

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene_seq,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 8);
    let px_seq = readback_offscreen_rgba8(&ctx);
    let seq_right = pixel_at(&px_seq, 128, 96, 64);
    let seq_left = pixel_at(&px_seq, 128, 32, 64);
    assert!(
        seq_right[0] >= 245 && seq_right[2] <= 10,
        "first draw (bone_offset=0) must render red at (96, 64), got {seq_right:?}"
    );
    assert!(
        seq_left[2] >= 245 && seq_left[0] <= 10,
        "second draw (bone_offset=3) must render blue at (32, 64), got {seq_left:?}"
    );

    // 3. Out-of-range vertex bone index (99 >= bone_count 2) safely uses identity matrix.
    let mesh_oob = make_skinned_bone_rect_mesh((-0.2, 0.2), (-0.2, 0.2), 0.5, 99);
    let palette_oob = vec![
        translation_mat4(0.7, 0.0, 0.0),
        translation_mat4(-0.7, 0.0, 0.0),
    ];
    let mut scene_oob = SceneQueue::new();
    scene_oob.push(
        SceneLayer::WorldEntity,
        1.0,
        20,
        SceneItem::Mesh(SceneMeshItem {
            mesh: mesh_oob,
            pose: SkeletalPose {
                bone_palette: palette_oob,
                socket_matrices: Vec::new(),
            },
            material: None,
            texture_hash: Some(tex_blue),
            subset_texture_hashes: Arc::from([]),
            world_transform: MAT4_IDENTITY,
            blend_mode: BlendMode::Opaque,
            tint: [1.0; 4],
            depth_test: true,
            unlit: false,
            morph_overrides: Vec::new(),
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );
    scene_oob.sort();

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene_oob,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 2);
    let px_oob = readback_offscreen_rgba8(&ctx);
    let center_oob = pixel_at(&px_oob, 128, 64, 64);
    assert!(
        center_oob[2] >= 245 && center_oob[0] <= 10 && center_oob[1] <= 10,
        "OOB bone index must fall back to identity and render blue at center (64, 64), got {center_oob:?}"
    );

    // Empty scene/model draws must reset last_bone_matrices_uploaded to 0 instead of leaving stale stats.
    let empty_scene = SceneQueue::default();
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &empty_scene,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 0);

    // Re-upload 2 matrices via scene_oob, then verify record_scene_queues + render_models empty early returns also reset.
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene_oob,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 2);

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("empty_scene_queues_reset_test"),
        });
    pipeline.record_scene_queues(
        ctx.device(),
        ctx.queue(),
        &mut encoder,
        target_view,
        Some(&depth_view),
        wgpu::LoadOp::Load,
        (128, 128),
        &uniforms,
        &tex_cache,
        &[&empty_scene],
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 0);

    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &uniforms,
        &tex_cache,
        &scene_oob,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 2);

    pipeline.render_models_in_viewport(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        &uniforms,
        &tex_cache,
        &[],
        None,
        None,
        None,
    );
    assert_eq!(pipeline.cache_stats().last_bone_matrices_uploaded, 0);
}
