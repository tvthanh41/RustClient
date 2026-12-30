use super::{world_entity_lighting, GraphicsContext, LruCacheMap};

#[test]
fn lru_cache_map_evicts_oldest_frame_and_respects_hit_refresh() {
    let mut cache = LruCacheMap::new(2);
    cache.insert(1u32, "a", 1);
    cache.insert(2u32, "b", 2);
    assert_eq!(cache.len(), 2);

    // Refresh key 1 on frame 3 so key 2 (frame 2) becomes the LRU entry.
    assert_eq!(cache.get(&1, 3), Some(&"a"));
    assert!(cache.contains_key(&1, 3));

    // Overwriting an existing key at capacity must not evict any other entry.
    cache.insert(1, "a2", 3);
    assert_eq!(cache.len(), 2);

    // Inserting a new key past capacity evicts key 2 (oldest frame), keeping key 1 and key 3.
    cache.insert(3, "c", 4);
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get(&2, 4), None);
    assert_eq!(cache.get(&1, 4), Some(&"a2"));
    assert_eq!(cache.get(&3, 4), Some(&"c"));

    // Touching key 1 on frame 5 and pruning `< 5` drops key 3 (frame 4).
    assert_eq!(cache.get_mut(&1, 5), Some(&mut "a2"));
    cache.evict_unused_before(5);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&1, 5), Some(&"a2"));
    assert_eq!(cache.get(&3, 5), None);
}

#[test]
fn world_entity_lighting_does_not_exceed_unit_intensity() {
    let cases = [
        None,
        Some([0.0; 4]),
        Some([0.5; 4]),
        Some([1.0; 4]),
        Some([1.5; 4]),
    ];
    for ambient_in in cases {
        let (ambient_color, diffuse_color) = world_entity_lighting(ambient_in);
        for c in 0..3 {
            assert!(
                ambient_color[c] >= 0.0 && diffuse_color[c] >= 0.0,
                "input {ambient_in:?} channel {c} must be non-negative"
            );
            assert!(
                ambient_color[c] + diffuse_color[c] <= 1.0,
                "input {ambient_in:?} channel {c} peak lighting {} + {} exceeds 1.0",
                ambient_color[c],
                diffuse_color[c]
            );
        }
    }
    // Over-bright map ambient clamps at 1.0 with zero diffuse so ambient + diffuse == 1.0.
    let (clamped_ambient, diffuse) = world_entity_lighting(Some([1.5; 4]));
    assert!((clamped_ambient[0] - 1.0).abs() <= 1e-6);
    assert!((diffuse[0] - 0.0).abs() <= 1e-6);
    assert!((clamped_ambient[0] + diffuse[0] - 1.0).abs() <= 1e-6);
}

#[test]
fn world_entity_lighting_matches_legacy_unlit_ambient_parity() {
    assert_eq!(
        world_entity_lighting(None),
        ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0])
    );
    assert_eq!(
        world_entity_lighting(Some([1.0, 1.0, 1.0, 1.0])),
        ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0])
    );
    assert_eq!(
        world_entity_lighting(Some([0.4, 0.5, 0.6, 1.0])),
        ([0.4, 0.5, 0.6, 1.0], [0.0, 0.0, 0.0, 1.0])
    );
    assert_eq!(
        world_entity_lighting(Some([1.5, -0.2, 0.8, 1.0])),
        ([1.0, 0.0, 0.8, 1.0], [0.0, 0.0, 0.0, 1.0])
    );
}

#[test]
fn resolve_world_hour_and_point_light_color_helpers_work() {
    assert!((super::resolve_world_hour_of_day(0) - 12.0).abs() < 1e-6);
    let tick1_hour = super::resolve_world_hour_of_day(1);
    assert!(tick1_hour > 12.0 && tick1_hour < 12.01);
    assert!((super::resolve_world_hour_of_day(36_000) - 18.0).abs() < 1e-6);
    assert!((super::resolve_world_hour_of_day(72_000) - 0.0).abs() < 1e-6);
    assert!((super::resolve_world_hour_of_day(144_000) - 12.0).abs() < 1e-6);

    let hex_rgb = super::parse_missile_light_color(b"0xFF804020");
    assert!((hex_rgb[0] - 128.0 / 255.0).abs() < 1e-4);
    assert!((hex_rgb[1] - 64.0 / 255.0).abs() < 1e-4);
    assert!((hex_rgb[2] - 32.0 / 255.0).abs() < 1e-4);

    let csv_rgb = super::parse_missile_light_color(b"255,0,128");
    assert!((csv_rgb[0] - 1.0).abs() < 1e-4);
    assert!((csv_rgb[1] - 0.0).abs() < 1e-4);
    assert!((csv_rgb[2] - 128.0 / 255.0).abs() < 1e-4);
}

#[test]
fn append_entity_afterimages_renders_translucent_alphablend_and_prunes_on_cast_end() {
    use jx2_render::{
        D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags, MeshId, RenderConfig,
        TextureWrapMode,
    };

    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));

    let tex_hash = 0x1234_5678u32;
    let red_rgba = [255u8, 20, 20, 255].repeat(4 * 4);
    renderer
        .tex_cache
        .upload_rgba8(ctx.device(), ctx.queue(), tex_hash, 4, 4, &red_rgba);

    let quad = std::sync::Arc::new(super::make_static_mesh(
        MeshId::next(),
        vec![
            super::static_vertex([470.0, 390.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
            super::static_vertex([530.0, 390.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
            super::static_vertex([530.0, 450.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
            super::static_vertex([470.0, 450.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0]),
        ],
        vec![0, 1, 2, 0, 2, 3],
    ));
    let opaque_mtl = std::sync::Arc::new(MaterialFile {
        subsets: vec![MaterialSubset {
            material: D3dMaterial::default(),
            flags: MaterialSubsetFlags(0),
            stages: Vec::new(),
        }],
    });

    let mut main_scene = super::SceneQueue::new();
    main_scene.push(
        super::SceneLayer::WorldEntity,
        500.0,
        42,
        super::SceneItem::Mesh(super::SceneMeshItem {
            mesh: quad,
            pose: super::empty_pose(),
            morph_overrides: Vec::new(),
            material: Some(opaque_mtl),
            texture_hash: Some(tex_hash),
            subset_texture_hashes: std::sync::Arc::from([Some(tex_hash)]),
            world_transform: jx2_render::MAT4_IDENTITY,
            blend_mode: super::BlendMode::Opaque,
            tint: [1.0, 1.0, 1.0, 1.0],
            depth_test: true,
            unlit: true,
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );

    let targets = [super::AfterimageTargetDescriptor {
        entity_dw_id: 42,
        blur_num: 3,
        blur_interval_ms: 50,
    }];
    let mut vfx_scene = super::SceneQueue::new();
    renderer.append_entity_afterimages(&main_scene, &targets, 100, &mut vfx_scene);

    assert_eq!(renderer.entity_afterimages.len(), 1);
    assert_eq!(vfx_scene.items().len(), 1);
    let super::SceneItem::Mesh(ghost) = &vfx_scene.items()[0].item else {
        panic!("expected ghost SceneItem::Mesh");
    };
    assert!(
        ghost.material.is_some(),
        "ghost mesh must preserve .mtl while overriding opaque subsets via AlphaBlend"
    );
    assert_eq!(ghost.blend_mode, super::BlendMode::AlphaBlend);
    assert_eq!(ghost.subset_texture_hashes.as_ref(), &[Some(tex_hash)]);
    assert!(ghost.tint[3] > 0.0 && ghost.tint[3] < 1.0);

    let tex = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("afterimage_test_target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let bg = wgpu::Color {
        r: 0.05,
        g: 0.10,
        b: 0.60,
        a: 1.0,
    };
    let mut camera = super::IsometricCamera::new(64, 64);
    camera.look_at(500, 500, Some(5500));
    let uniforms = super::SkinnedSceneUniforms {
        view_proj: camera.build_isometric_view_proj(super::ISOMETRIC_DEPTH_RANGE),
        ..Default::default()
    };
    let mut clear_and_draw_enc =
        ctx.device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("afterimage_test_encoder"),
            });
    renderer.entity_pipeline.record_scene_queue(
        ctx.device(),
        ctx.queue(),
        &mut clear_and_draw_enc,
        &view,
        Some(&renderer.depth_view),
        wgpu::LoadOp::Clear(bg),
        (64, 64),
        &uniforms,
        &renderer.tex_cache,
        &vfx_scene,
        &[],
    );
    ctx.queue()
        .submit(std::iter::once(clear_and_draw_enc.finish()));

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("afterimage_test_readback"),
        size: 256 * 64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(64),
            },
        },
        wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(std::iter::once(enc.finish()));
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    rx.recv().unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    let center_idx = 32 * 256 + 32 * 4;
    let px = [
        mapped[center_idx],
        mapped[center_idx + 1],
        mapped[center_idx + 2],
        mapped[center_idx + 3],
    ];
    drop(mapped);
    staging.unmap();

    assert!(
        px[0] > 30 && px[0] < 230 && px[2] > 20,
        "afterimage must blend translucently over blue background (not opaque red), got {px:?}"
    );

    let mut pruned_vfx = super::SceneQueue::new();
    renderer.append_entity_afterimages(&main_scene, &[], 200, &mut pruned_vfx);
    assert!(
        renderer.entity_afterimages.is_empty(),
        "afterimages must prune when cast ends"
    );
    assert!(pruned_vfx.is_empty());
}

#[test]
fn append_missile_afterimages_resolves_spr_and_radial_fallback_and_prunes() {
    use jx2_combat::MissileKey;
    use jx2_render::{RenderConfig, SPR_MAGIC};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
    let mut camera = super::IsometricCamera::new(64, 64);
    camera.look_at(500, 500, Some(5500));

    let temp_dir =
        std::env::temp_dir().join(format!("jx2_missile_blur_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

    let mut spr = Vec::new();
    spr.extend_from_slice(&SPR_MAGIC);
    spr.extend_from_slice(&4u16.to_le_bytes());
    spr.extend_from_slice(&4u16.to_le_bytes());
    spr.extend_from_slice(&0u16.to_le_bytes());
    spr.extend_from_slice(&0u16.to_le_bytes());
    spr.extend_from_slice(&1u16.to_le_bytes());
    spr.extend_from_slice(&256u16.to_le_bytes());
    spr.extend_from_slice(&1u16.to_le_bytes());
    spr.extend_from_slice(&1u16.to_le_bytes());
    spr.extend_from_slice(&[0u8; 12]);
    let mut palette = vec![0u8; 256 * 3];
    palette[3] = 250;
    palette[4] = 180;
    palette[5] = 40;
    spr.extend_from_slice(&palette);
    let mut frame_data = Vec::new();
    frame_data.extend_from_slice(&4u16.to_le_bytes());
    frame_data.extend_from_slice(&4u16.to_le_bytes());
    frame_data.extend_from_slice(&0i16.to_le_bytes());
    frame_data.extend_from_slice(&0i16.to_le_bytes());
    for _ in 0..4 {
        frame_data.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }
    spr.extend_from_slice(&0u32.to_le_bytes());
    spr.extend_from_slice(&(frame_data.len() as u32).to_le_bytes());
    spr.extend_from_slice(&frame_data);
    std::fs::write(temp_dir.join("spr/missile/blur.spr"), &spr).expect("write blur.spr");

    let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let expected_spr_hash = jx2_vfs::hash_bytes(br"\spr\missile\blur.spr");

    let blurs = [
        super::MissileBlurDescriptor {
            missile_key: MissileKey::default(),
            def_id: 1,
            world_mps: (500, 500),
            height: 0,
            dir: 0,
            blur_num: 2,
            blur_interval_ms: 40,
            sfx_raw: br"\spr\missile\blur.spr".to_vec(),
            elapsed_ms: 0.0,
        },
        super::MissileBlurDescriptor {
            missile_key: unsafe { std::mem::transmute::<u64, MissileKey>(1u64 << 32 | 2) },
            def_id: 2,
            world_mps: (510, 500),
            height: 0,
            dir: 0,
            blur_num: 2,
            blur_interval_ms: 40,
            sfx_raw: br"\spr\missile\missing.spr".to_vec(),
            elapsed_ms: 0.0,
        },
    ];

    let mut vfx_scene = super::SceneQueue::new();
    renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &blurs, 100, &mut vfx_scene);
    assert_eq!(renderer.missile_afterimages.len(), 2);
    assert_eq!(vfx_scene.items().len(), 2);

    let tex_ids: Vec<u64> = vfx_scene
        .items()
        .iter()
        .filter_map(|e| match &e.item {
            super::SceneItem::Sprite(s) => {
                assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
                assert_ne!(s.texture_id, 0, "missile blur must never use texture_id 0");
                Some(s.texture_id)
            }
            _ => None,
        })
        .collect();
    assert!(tex_ids.contains(&u64::from(expected_spr_hash)));
    assert!(tex_ids.contains(&u64::from(super::MISSILE_BLUR_FALLBACK_TEX_KEY)));

    let mut empty_vfx = super::SceneQueue::new();
    renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &[], 200, &mut empty_vfx);
    assert!(renderer.missile_afterimages.is_empty());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn update_blade_trails_tracks_sockets_resets_on_cast_seq_and_expires() {
    use jx2_render::RenderConfig;

    let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));

    let make_sock = |x: f32| -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, 500.0, 0.0, 1.0],
        ]
    };

    let desc1 = [super::BladeTrailRenderDescriptor {
        entity_dw_id: 7,
        cast_seq: 1,
        blade: String::new(),
        blade_ani: String::new(),
        blade_mtl: String::new(),
        elapsed_ms: 0.0,
        weapon_hand_mode: 2,
        socket_hr: Some(make_sock(500.0)),
        socket_hl: Some(make_sock(490.0)),
        screen_blend: true,
    }];
    renderer.update_blade_trails(&ctx, None, &desc1, 100);
    assert_eq!(renderer.active_blade_trails.len(), 2);

    let desc2 = [super::BladeTrailRenderDescriptor {
        entity_dw_id: 7,
        cast_seq: 1,
        blade: String::new(),
        blade_ani: String::new(),
        blade_mtl: String::new(),
        elapsed_ms: 30.0,
        weapon_hand_mode: 2,
        socket_hr: Some(make_sock(520.0)),
        socket_hl: Some(make_sock(510.0)),
        screen_blend: true,
    }];
    renderer.update_blade_trails(&ctx, None, &desc2, 130);
    assert!(
        !renderer.trail_vertices_scratch.is_empty(),
        "two samples must generate ribbon triangles"
    );

    // New cast_seq clears prior samples for that key until a second sample arrives.
    let desc_new_cast = [super::BladeTrailRenderDescriptor {
        entity_dw_id: 7,
        cast_seq: 2,
        blade: String::new(),
        blade_ani: String::new(),
        blade_mtl: String::new(),
        elapsed_ms: 0.0,
        weapon_hand_mode: 0,
        socket_hr: Some(make_sock(540.0)),
        socket_hl: None,
        screen_blend: true,
    }];
    renderer.update_blade_trails(&ctx, None, &desc_new_cast, 160);
    assert_eq!(renderer.active_blade_trails[&(7, 0)].cast_seq, 2);
    assert_eq!(
        renderer.active_blade_trails[&(7, 0)].trail.samples().len(),
        1
    );

    // Advancing past default 200ms lifetime prunes all expired blade trails.
    renderer.update_blade_trails(&ctx, None, &[], 500);
    assert!(renderer.active_blade_trails.is_empty());
    assert!(renderer.trail_vertices_scratch.is_empty());
    assert!(renderer.trail_batches_scratch.is_empty());
}

#[test]
fn update_blade_trails_uses_blade_binary_frames_and_blade_mtl_texture() {
    use jx2_render::{RenderConfig, BLADE_BINARY_MAGIC, MTL_MAGIC};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));

    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_blade_trail_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let ani_dir = temp_dir.join("image/effect/blade/ani");
    let mtl_dir = temp_dir.join("image/effect/blade/mtl");
    std::fs::create_dir_all(&ani_dir).expect("create ani dir");
    std::fs::create_dir_all(&mtl_dir).expect("create mtl dir");

    let mut blade_bin = Vec::new();
    blade_bin.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
    blade_bin.extend_from_slice(&0u32.to_le_bytes());
    blade_bin.extend_from_slice(&2u32.to_le_bytes());
    blade_bin.extend_from_slice(&0x10u32.to_le_bytes());
    let write_frame = |buf: &mut Vec<u8>, time_or_flag: u32, tip: [f32; 3], base: [f32; 3]| {
        let mut rec = [0u8; 0x94];
        rec[0..4].copy_from_slice(&time_or_flag.to_le_bytes());
        for (i, v) in tip.iter().enumerate() {
            rec[0x28 + i * 4..0x2c + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in base.iter().enumerate() {
            rec[0x34 + i * 4..0x38 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        buf.extend_from_slice(&rec);
    };
    write_frame(&mut blade_bin, 0, [0.0, 10.0, 0.0], [0.0, 0.0, 0.0]);
    write_frame(&mut blade_bin, 100, [0.0, 200.0, 0.0], [0.0, 25.0, 0.0]);
    std::fs::write(ani_dir.join("test.blade"), &blade_bin).expect("write test.blade");

    let mut tga = Vec::new();
    tga.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    tga.extend_from_slice(&2u16.to_le_bytes());
    tga.extend_from_slice(&2u16.to_le_bytes());
    tga.extend_from_slice(&[32, 8]);
    for _ in 0..4 {
        tga.extend_from_slice(&[255, 255, 255, 255]);
    }
    std::fs::write(mtl_dir.join("trail_tex.tga"), &tga).expect("write trail_tex.tga");

    let mut mtl = Vec::new();
    mtl.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    mtl.extend_from_slice(&0u32.to_le_bytes());
    mtl.extend_from_slice(&1u32.to_le_bytes());
    mtl.extend_from_slice(&[0u8; 68]); // D3dMaterial
    mtl.extend_from_slice(&0u32.to_le_bytes()); // flags
    mtl.extend_from_slice(&0u32.to_le_bytes()); // num_ops
    mtl.extend_from_slice(&1u32.to_le_bytes()); // num_stages
    mtl.extend_from_slice(&1.0f32.to_le_bytes()); // blend_weight
    let mut tex_type = [0u8; 20];
    tex_type[..11].copy_from_slice(b"MAP_DIFFUSE");
    mtl.extend_from_slice(&tex_type);
    let mut tex_name = [0u8; 256];
    tex_name[..13].copy_from_slice(b"trail_tex.tga");
    mtl.extend_from_slice(&tex_name);
    mtl.extend_from_slice(&0u32.to_le_bytes()); // num_stage_ops
    std::fs::write(mtl_dir.join("test.mtl"), &mtl).expect("write test.mtl");

    let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sock = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [500.0, 500.0, 0.0, 1.0],
    ];
    let desc_frame1 = [super::BladeTrailRenderDescriptor {
        entity_dw_id: 9,
        cast_seq: 1,
        blade: String::new(),
        blade_ani: "test.blade".to_string(),
        blade_mtl: "test.mtl".to_string(),
        elapsed_ms: 100.0,
        weapon_hand_mode: 0,
        socket_hr: Some(sock),
        socket_hl: None,
        screen_blend: true,
    }];
    renderer.update_blade_trails(&ctx, Some(&vfs), &desc_frame1, 100);
    let state = &renderer.active_blade_trails[&(9, 0)];
    let s0 = state.trail.samples()[0];
    assert_eq!(s0.base, [500.0, 525.0, 0.0]);
    assert_eq!(s0.tip, [500.0, 700.0, 0.0]);
    let tex_key = state
        .texture_key
        .expect("blade_mtl must resolve a texture key");
    assert!(renderer.tex_cache.get_view(tex_key).is_some());
    assert!(state.screen_blend);

    let desc_frame0 = [super::BladeTrailRenderDescriptor {
        elapsed_ms: 0.0,
        ..desc_frame1[0].clone()
    }];
    renderer.update_blade_trails(&ctx, Some(&vfs), &desc_frame0, 130);
    let s1 = renderer.active_blade_trails[&(9, 0)].trail.samples()[1];
    assert_eq!(s1.base, [500.0, 500.0, 0.0]);
    assert_eq!(s1.tip, [500.0, 510.0, 0.0]);
    assert_eq!(renderer.trail_batches_scratch.len(), 1);
    assert_eq!(renderer.trail_batches_scratch[0].1, Some(tex_key));
    assert!(renderer.trail_batches_scratch[0].2);
    assert!(!renderer.trail_vertices_scratch.is_empty());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn append_entity_shadows_emits_ground_alphablend_quads_and_uploads_texture() {
    use jx2_render::RenderConfig;

    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
    let mut camera = super::IsometricCamera::new(64, 64);
    camera.look_at(500, 500, Some(5500));

    let shadows = [
        super::EntityShadowDescriptor {
            entity_dw_id: 11,
            world_mps: (500, 500),
            map_z: 0,
            shadow_size: 1,
            sort_key: 500.0,
            config: super::ShadowConfig::default_for_size(1).unwrap(),
        },
        super::EntityShadowDescriptor {
            entity_dw_id: 12,
            world_mps: (520, 510),
            map_z: 0,
            shadow_size: 2,
            sort_key: 510.0,
            config: super::ShadowConfig::default_for_size(2).unwrap(),
        },
    ];
    let mut vfx_scene = super::SceneQueue::new();
    renderer.append_entity_shadows(&ctx, &camera, None, &shadows, &mut vfx_scene);

    assert_eq!(vfx_scene.items().len(), 2);
    for (item, sh) in vfx_scene.items().iter().zip(shadows.iter()) {
        assert_eq!(item.layer, super::SceneLayer::Ground);
        let super::SceneItem::Sprite(s) = &item.item else {
            panic!("expected shadow sprite item");
        };
        assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
        let expected_key = super::SHADOW_TEX_KEY_BASE | sh.shadow_size;
        assert_eq!(s.texture_id, u64::from(expected_key));
        assert!(renderer.tex_cache.get_view(expected_key).is_some());
    }
}

#[test]
fn ensure_shadow_texture_decodes_png_and_applies_rotation_and_type() {
    use jx2_render::RenderConfig;
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    fn crc32(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn adler32(data: &[u8]) -> u32 {
        let (mut s1, mut s2) = (1u32, 0u32);
        for &b in data {
            s1 = (s1 + u32::from(b)) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        (s2 << 16) | s1
    }

    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = Vec::with_capacity(4 + data.len());
        body.extend_from_slice(tag);
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }

    fn encode_rgba_png_uncompressed(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width as usize * 4 + 1) * height as usize);
        for row in rgba.chunks_exact(width as usize * 4) {
            raw.push(0);
            raw.extend_from_slice(row);
        }
        let len = raw.len() as u16;
        let mut zlib = vec![0x78, 0x01, 0x01];
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);

        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &zlib);
        push_chunk(&mut png, b"IEND", &[]);
        png
    }

    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
    let mut camera = super::IsometricCamera::new(64, 64);
    camera.look_at(500, 500, Some(5500));

    let pixels: Vec<u8> = (0..16u8)
        .flat_map(|i| [i * 10, 128, 255 - i * 10, 200])
        .collect();
    let png_bytes = encode_rgba_png_uncompressed(4, 4, &pixels);
    let decoded = jx2_render::decode_png(&png_bytes).expect("decode synthetic 4x4 PNG");
    assert_eq!((decoded.width, decoded.height), (4, 4));
    assert_eq!(decoded.rgba, pixels);

    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_shadow_png_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let rel = temp_dir.join("image").join("player").join("Texture");
    std::fs::create_dir_all(&rel).expect("create temp shadow dir");
    std::fs::write(rel.join("CustomShadow.png"), &png_bytes).expect("write shadow png");
    let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));

    let custom_path = r"\image\player\Texture\CustomShadow.png".to_string();
    let cfg_hidden = super::ShadowConfig {
        shadow_type: 0,
        size: 50.0,
        rotation: 0.0,
        color: [150, 0, 0, 0],
        file_name: custom_path.clone(),
    };
    let cfg_sprite = super::ShadowConfig {
        shadow_type: 1,
        size: 50.0,
        rotation: 0.0,
        color: [150, 0, 0, 0],
        file_name: custom_path.clone(),
    };
    let cfg_rotated = super::ShadowConfig {
        shadow_type: 1,
        size: 50.0,
        rotation: 45.0,
        color: [150, 0, 0, 0],
        file_name: custom_path,
    };

    let expected_key =
        super::SHADOW_TEX_KEY_BASE | (super::hash_gbk_path(&cfg_sprite.file_name) & 0x00FF_FFFF);
    let tex_key = renderer.ensure_shadow_texture(&ctx, Some(&vfs), 2, &cfg_sprite);
    assert_eq!(tex_key, expected_key);
    let uploaded_size = renderer
        .tex_cache
        .get_view(tex_key)
        .expect("uploaded shadow texture")
        .texture()
        .size();
    assert_eq!(uploaded_size.width, 4);
    assert_eq!(uploaded_size.height, 4);

    let shadows = [
        super::EntityShadowDescriptor {
            entity_dw_id: 20,
            world_mps: (500, 500),
            map_z: 0,
            shadow_size: 2,
            sort_key: 500.0,
            config: cfg_hidden,
        },
        super::EntityShadowDescriptor {
            entity_dw_id: 21,
            world_mps: (500, 500),
            map_z: 0,
            shadow_size: 2,
            sort_key: 501.0,
            config: cfg_sprite,
        },
        super::EntityShadowDescriptor {
            entity_dw_id: 22,
            world_mps: (500, 500),
            map_z: 0,
            shadow_size: 2,
            sort_key: 502.0,
            config: cfg_rotated,
        },
    ];

    let mut scene = super::SceneQueue::new();
    renderer.append_entity_shadows(&ctx, &camera, Some(&vfs), &shadows, &mut scene);
    assert_eq!(scene.items().len(), 2, "shadow_type == 0 must emit 0 items");

    let super::SceneItem::Sprite(sprite) = &scene.items()[0].item else {
        panic!("expected SceneItem::Sprite for rotation == 0.0");
    };
    assert_eq!(sprite.texture_id, u64::from(expected_key));
    assert_eq!(sprite.blend_mode, super::BlendMode::AlphaBlend);

    let super::SceneItem::Mesh(mesh) = &scene.items()[1].item else {
        panic!("expected SceneItem::Mesh for rotation == 45.0");
    };
    assert_eq!(mesh.texture_hash, Some(expected_key));
    assert_eq!(mesh.blend_mode, super::BlendMode::AlphaBlend);
    assert!(mesh.unlit);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn append_weather_particles_emits_sky_overlay_streaks_and_advances_over_time() {
    use jx2_render::RenderConfig;

    let Ok(ctx) = GraphicsContext::new_headless(128, 128, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (128, 128));
    let camera = super::IsometricCamera::new(128, 128);
    let cfg = super::WeatherConfig {
        particle_num: 10,
        down_speed: 120.0,
        wind_speed: 40.0,
        len_rate: 2.0,
        ..Default::default()
    };

    let mut scene_t0 = super::SceneQueue::new();
    renderer.append_weather_particles(&ctx, &camera, &cfg, 0, &mut scene_t0);
    assert!(renderer.weather_tex_uploaded);
    assert!(renderer
        .tex_cache
        .get_view(super::WEATHER_TEX_KEY)
        .is_some());
    assert_eq!(scene_t0.items().len(), 10);

    let mut scene_t1 = super::SceneQueue::new();
    renderer.append_weather_particles(&ctx, &camera, &cfg, 250, &mut scene_t1);
    assert_eq!(scene_t1.items().len(), 10);

    let first_t0 = match &scene_t0.items()[0].item {
        super::SceneItem::Sprite(s) => {
            assert_eq!(s.blend_mode, super::BlendMode::AlphaBlend);
            assert_eq!(s.texture_id, u64::from(super::WEATHER_TEX_KEY));
            (s.quad.x0, s.quad.y0)
        }
        _ => panic!("expected weather sprite"),
    };
    let first_t1 = match &scene_t1.items()[0].item {
        super::SceneItem::Sprite(s) => (s.quad.x0, s.quad.y0),
        _ => panic!("expected weather sprite"),
    };
    assert_ne!(first_t0, first_t1, "weather streaks must move over time");
}

#[test]
fn append_weather_particles_supports_snow_none_and_rain_lightning_flash() {
    use jx2_render::{RenderConfig, WeatherKind};

    let Ok(ctx) = GraphicsContext::new_headless(128, 128, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (128, 128));
    let camera = super::IsometricCamera::new(128, 128);

    let none_cfg = super::WeatherConfig {
        kind: WeatherKind::None,
        particle_num: 16,
        ..Default::default()
    };
    let mut none_scene = super::SceneQueue::new();
    renderer.append_weather_particles(&ctx, &camera, &none_cfg, 0, &mut none_scene);
    assert!(none_scene.items().is_empty());

    let snow_cfg = super::WeatherConfig {
        kind: WeatherKind::Snow,
        particle_num: 8,
        life_time_min: 3000.0,
        life_time_max: 3000.0,
        down_speed: 45.0,
        wind_speed: 12.0,
        ..Default::default()
    };
    let mut snow_t0 = super::SceneQueue::new();
    renderer.append_weather_particles(&ctx, &camera, &snow_cfg, 0, &mut snow_t0);
    assert!(renderer.weather_snow_tex_uploaded);
    assert!(renderer
        .tex_cache
        .get_view(super::WEATHER_SNOW_TEX_KEY)
        .is_some());
    assert_eq!(snow_t0.items().len(), 8);

    let first_t0 = match &snow_t0.items()[0].item {
        super::SceneItem::Sprite(s) => {
            assert_eq!(s.texture_id, u64::from(super::WEATHER_SNOW_TEX_KEY));
            assert!((s.quad.x1 - s.quad.x0 - 4.0).abs() < 1e-4);
            assert!((s.quad.y1 - s.quad.y0 - 4.0).abs() < 1e-4);
            (s.quad.x0, s.quad.y0)
        }
        _ => panic!("expected snow sprite"),
    };

    let mut snow_t1 = super::SceneQueue::new();
    renderer.append_weather_particles(&ctx, &camera, &snow_cfg, 500, &mut snow_t1);
    let first_t1 = match &snow_t1.items()[0].item {
        super::SceneItem::Sprite(s) => (s.quad.x0, s.quad.y0),
        _ => panic!("expected snow sprite"),
    };
    assert_ne!(first_t0, first_t1, "snowflakes must drift over time");

    let rain_flash_cfg = super::WeatherConfig {
        kind: WeatherKind::Rain,
        flare_time: 2.5,
        ..Default::default()
    };
    assert!(super::weather_lightning_flash_boost(&rain_flash_cfg, 0) > 0.0);
    assert!(super::weather_lightning_flash_boost(&rain_flash_cfg, 2500) > 0.0);
    assert_eq!(
        super::weather_lightning_flash_boost(&rain_flash_cfg, 500),
        0.0
    );

    let rain_no_flash = super::WeatherConfig {
        kind: WeatherKind::Rain,
        flare_time: 0.0,
        ..Default::default()
    };
    assert_eq!(super::weather_lightning_flash_boost(&rain_no_flash, 0), 0.0);
    assert_eq!(super::weather_lightning_flash_boost(&snow_cfg, 0), 0.0);
}

#[test]
fn append_entity_afterimages_preserves_ghost_material_with_alphablend() {
    use jx2_render::{
        D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags, MeshId, RenderConfig,
        TextureWrapMode,
    };

    let Ok(ctx) = GraphicsContext::new_headless(32, 32, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (32, 32));
    let quad = std::sync::Arc::new(super::make_static_mesh(
        MeshId::next(),
        vec![
            super::static_vertex([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0]),
            super::static_vertex([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0]),
            super::static_vertex([1.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0]),
        ],
        vec![0, 1, 2],
    ));
    let mtl = std::sync::Arc::new(MaterialFile {
        subsets: vec![MaterialSubset {
            material: D3dMaterial::default(),
            flags: MaterialSubsetFlags(0),
            stages: Vec::new(),
        }],
    });

    let mut main_scene = super::SceneQueue::new();
    main_scene.push(
        super::SceneLayer::WorldEntity,
        100.0,
        77,
        super::SceneItem::Mesh(super::SceneMeshItem {
            mesh: quad,
            pose: super::empty_pose(),
            morph_overrides: Vec::new(),
            material: Some(mtl),
            texture_hash: Some(0xABCD),
            subset_texture_hashes: std::sync::Arc::from([Some(0xABCD)]),
            world_transform: jx2_render::MAT4_IDENTITY,
            blend_mode: super::BlendMode::Opaque,
            tint: [1.0, 1.0, 1.0, 1.0],
            depth_test: true,
            unlit: true,
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );

    let targets = [super::AfterimageTargetDescriptor {
        entity_dw_id: 77,
        blur_num: 2,
        blur_interval_ms: 40,
    }];
    let mut vfx_scene = super::SceneQueue::new();
    renderer.append_entity_afterimages(&main_scene, &targets, 100, &mut vfx_scene);

    assert_eq!(vfx_scene.items().len(), 1);
    let super::SceneItem::Mesh(ghost) = &vfx_scene.items()[0].item else {
        panic!("expected ghost SceneItem::Mesh");
    };
    assert!(ghost.material.is_some());
    assert_eq!(ghost.blend_mode, super::BlendMode::AlphaBlend);
}

#[test]
fn append_missile_afterimages_samples_all_3e_emitters() {
    use jx2_combat::MissileKey;
    use jx2_render::{Effect3eFile, EffectEmitterDef, EffectKeyTracks, RenderConfig, SPR_MAGIC};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        return;
    };
    let mut renderer = super::WorldGpuRenderer::new(&ctx, (64, 64));
    let mut camera = super::IsometricCamera::new(64, 64);
    camera.look_at(500, 500, Some(5500));

    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_missile_3e_multi_emitter_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

    let write_spr = |name: &str, r: u8, g: u8, b: u8| {
        let mut spr = Vec::new();
        spr.extend_from_slice(&SPR_MAGIC);
        spr.extend_from_slice(&4u16.to_le_bytes());
        spr.extend_from_slice(&4u16.to_le_bytes());
        spr.extend_from_slice(&0u16.to_le_bytes());
        spr.extend_from_slice(&0u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&256u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&1u16.to_le_bytes());
        spr.extend_from_slice(&[0u8; 12]);
        let mut palette = vec![0u8; 256 * 3];
        palette[3] = r;
        palette[4] = g;
        palette[5] = b;
        spr.extend_from_slice(&palette);
        let mut frame_data = Vec::new();
        frame_data.extend_from_slice(&4u16.to_le_bytes());
        frame_data.extend_from_slice(&4u16.to_le_bytes());
        frame_data.extend_from_slice(&0i16.to_le_bytes());
        frame_data.extend_from_slice(&0i16.to_le_bytes());
        for _ in 0..4 {
            frame_data.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
        }
        spr.extend_from_slice(&0u32.to_le_bytes());
        spr.extend_from_slice(&(frame_data.len() as u32).to_le_bytes());
        spr.extend_from_slice(&frame_data);
        std::fs::write(temp_dir.join("spr/missile").join(name), &spr).expect("write spr");
    };

    write_spr("em_a.spr", 255, 0, 0);
    write_spr("em_b.spr", 0, 255, 0);

    let effect_path = br"\effect\multi_blur.3e";
    let effect_hash = jx2_vfs::hash_bytes(effect_path);
    let effect = Effect3eFile {
        version: 0,
        duration_ms: 500,
        frame_rate: 30.0,
        emitters: vec![
            EffectEmitterDef {
                emitter_type: 1,
                color_bias: 0,
                name: "a".to_string(),
                base_offset: [0.0; 3],
                base_size: [16.0, 16.0],
                base_height: 0.0,
                seg_u: 0,
                seg_v: 0,
                spr_path: Some(r"\spr\missile\em_a.spr".to_string()),
                flags: 0,
                tex_fps: 10.0,
                tex_loop: 1,
                mesh_path: None,
                ani_path: None,
                tracks: EffectKeyTracks::default(),
            },
            EffectEmitterDef {
                emitter_type: 1,
                color_bias: 0,
                name: "b".to_string(),
                base_offset: [0.0; 3],
                base_size: [20.0, 20.0],
                base_height: 0.0,
                seg_u: 0,
                seg_v: 0,
                spr_path: Some(r"\spr\missile\em_b.spr".to_string()),
                flags: 1 << 8,
                tex_fps: 10.0,
                tex_loop: 1,
                mesh_path: None,
                ani_path: None,
                tracks: EffectKeyTracks::default(),
            },
        ],
    };
    renderer.effect_3e_cache.insert(
        effect_hash,
        std::sync::Arc::new(effect),
        renderer.frame_counter,
    );

    let vfs = std::sync::Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let blurs = [super::MissileBlurDescriptor {
        missile_key: MissileKey::default(),
        def_id: 9,
        world_mps: (500, 500),
        height: 0,
        dir: 0,
        blur_num: 1,
        blur_interval_ms: 40,
        sfx_raw: effect_path.to_vec(),
        elapsed_ms: 0.0,
    }];

    let mut vfx_scene = super::SceneQueue::new();
    renderer.append_missile_afterimages(&ctx, &camera, Some(&vfs), &blurs, 100, &mut vfx_scene);

    let hash_a = u64::from(jx2_render::hash_gbk_path(r"\spr\missile\em_a.spr"));
    let hash_b = u64::from(jx2_render::hash_gbk_path(r"\spr\missile\em_b.spr"));
    assert_eq!(vfx_scene.items().len(), 2);

    let emitted: Vec<(u64, super::BlendMode)> = vfx_scene
        .items()
        .iter()
        .filter_map(|entry| match &entry.item {
            super::SceneItem::Sprite(s) => Some((s.texture_id, s.blend_mode)),
            _ => None,
        })
        .collect();
    assert!(emitted.contains(&(hash_a, super::BlendMode::AlphaBlend)));
    assert!(emitted.contains(&(hash_b, super::BlendMode::Additive)));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
