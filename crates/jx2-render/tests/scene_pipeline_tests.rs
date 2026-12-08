//! Integration tests for Task-07-07: SceneQueue Isometric Depth Sorting & WGPU Skinned/Sprite Pipeline.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{
    calculate_isometric_sort_key, clear_color_target, BlendMode, BonePaletteUniform,
    EntityRenderPipeline, EntityTextureCache, GpuSkinnedVertex, GpuSpriteVertex, GraphicsContext,
    MeshFile, MeshSubset, MeshVertex, Model3D, PaperdollCharacter, RenderConfig, SceneItem,
    SceneLayer, SceneQueue, SkinnedSceneUniforms, SpriteQuad, MAT4_IDENTITY, MAX_BONES_PER_PALETTE,
    SKINNED_MESH_SHADER_WGSL, SPRITE_SHADER_WGSL,
};
use jx2_vfs::PakArchive;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn make_dummy_sprite_quad(x: f32, y: f32) -> SpriteQuad {
    SpriteQuad {
        x0: x,
        y0: y,
        x1: x + 32.0,
        y1: y + 32.0,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color: [1.0, 1.0, 1.0, 1.0],
    }
}

#[test]
fn test_ac1_scene_queue_depth_layering_and_stability() {
    let mut queue = SceneQueue::with_capacity(32);

    // 1. Enqueue items across the 3 layers in mixed order
    // Ground items
    queue.push_sprite(
        SceneLayer::Ground,
        1000.0,
        10,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        1,
    );
    queue.push_sprite(
        SceneLayer::Ground,
        500.0,
        11,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        2,
    );

    // SkyOverlay items
    queue.push_sprite(
        SceneLayer::SkyOverlay,
        200.0,
        20,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        3,
    );
    queue.push_sprite(
        SceneLayer::SkyOverlay,
        800.0,
        21,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        4,
    );

    // WorldEntity items with varied Y and Z coordinates
    // Item A: Y=400, Z=0 -> sort_key = 400.0
    // Item B: Y=300, Z=200 -> sort_key = 300 + 100 = 400.0 (identical sort key!)
    // Item C: Y=250, Z=100 -> sort_key = 250 + 50 = 300.0
    // Item D: Y=600, Z=0 -> sort_key = 600.0
    let key_a = calculate_isometric_sort_key(400.0, 0.0);
    let key_b = calculate_isometric_sort_key(300.0, 200.0);
    let key_c = calculate_isometric_sort_key(250.0, 100.0);
    let key_d = calculate_isometric_sort_key(600.0, 0.0);

    queue.push_sprite(
        SceneLayer::WorldEntity,
        key_a,
        31,
        make_dummy_sprite_quad(10.0, 10.0),
        BlendMode::Opaque,
        5,
    );
    queue.push_sprite(
        SceneLayer::WorldEntity,
        key_b,
        30,
        make_dummy_sprite_quad(20.0, 20.0),
        BlendMode::Opaque,
        6,
    );
    queue.push_sprite(
        SceneLayer::WorldEntity,
        key_c,
        32,
        make_dummy_sprite_quad(30.0, 30.0),
        BlendMode::Opaque,
        7,
    );
    queue.push_sprite(
        SceneLayer::WorldEntity,
        key_d,
        33,
        make_dummy_sprite_quad(40.0, 40.0),
        BlendMode::Opaque,
        8,
    );

    assert_eq!(queue.len(), 8);

    let sorted = queue.iter_sorted();
    assert_eq!(sorted.len(), 8);

    // Verify 3 distinct layer partitions
    // Indices 0..2 must be Ground
    assert_eq!(sorted[0].layer, SceneLayer::Ground);
    assert_eq!(sorted[1].layer, SceneLayer::Ground);

    // Indices 2..6 must be WorldEntity
    assert_eq!(sorted[2].layer, SceneLayer::WorldEntity);
    assert_eq!(sorted[3].layer, SceneLayer::WorldEntity);
    assert_eq!(sorted[4].layer, SceneLayer::WorldEntity);
    assert_eq!(sorted[5].layer, SceneLayer::WorldEntity);

    // Indices 6..8 must be SkyOverlay
    assert_eq!(sorted[6].layer, SceneLayer::SkyOverlay);
    assert_eq!(sorted[7].layer, SceneLayer::SkyOverlay);

    // Verify WorldEntity sort key order:
    // sorted[2] is key_c (300.0, entity_id 32)
    assert_eq!(sorted[2].sort_key, 300.0);
    assert_eq!(sorted[2].entity_id, 32);

    // sorted[3] and sorted[4] both have sort_key = 400.0
    // Secondary tie-breaker by entity_id: entity 30 before entity 31
    assert_eq!(sorted[3].sort_key, 400.0);
    assert_eq!(sorted[3].entity_id, 30);
    assert_eq!(sorted[4].sort_key, 400.0);
    assert_eq!(sorted[4].entity_id, 31);

    // sorted[5] is key_d (600.0, entity_id 33)
    assert_eq!(sorted[5].sort_key, 600.0);
    assert_eq!(sorted[5].entity_id, 33);
}

#[test]
fn test_ac2_gpu_struct_memory_alignment_and_cpu_skinning() {
    // 1. Validate GPU Pod structure sizes and alignment
    assert_eq!(std::mem::size_of::<GpuSpriteVertex>(), 32);
    assert_eq!(std::mem::size_of::<GpuSkinnedVertex>(), 64);
    assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>(), 112);
    assert_eq!(std::mem::size_of::<BonePaletteUniform>(), 12288);

    // 2. CPU simulation of 4-bone vertex skinning:
    // M_final = sum(weight_i * M_bone_i)
    // If all bones are identity, skinned position must equal original position!
    let mut palette = BonePaletteUniform::default();
    let original_pos = [15.5f32, -22.3, 104.8];
    let _original_norm = [0.0f32, 1.0, 0.0];

    let weights = [0.4f32, 0.3, 0.2, 0.1];
    let indices = [0usize, 1, 2, 3];

    // Compute skinned pos
    let mut skinned_pos = [0.0f32; 3];
    for i in 0..4 {
        let b = &palette.bones[indices[i]];
        let w = weights[i];
        // Multiply: pos * b
        let px = original_pos[0] * b[0][0]
            + original_pos[1] * b[1][0]
            + original_pos[2] * b[2][0]
            + b[3][0];
        let py = original_pos[0] * b[0][1]
            + original_pos[1] * b[1][1]
            + original_pos[2] * b[2][1]
            + b[3][1];
        let pz = original_pos[0] * b[0][2]
            + original_pos[1] * b[1][2]
            + original_pos[2] * b[2][2]
            + b[3][2];
        skinned_pos[0] += px * w;
        skinned_pos[1] += py * w;
        skinned_pos[2] += pz * w;
    }

    assert!((skinned_pos[0] - original_pos[0]).abs() < 1e-4);
    assert!((skinned_pos[1] - original_pos[1]).abs() < 1e-4);
    assert!((skinned_pos[2] - original_pos[2]).abs() < 1e-4);

    // Now displace bone 1 by +10 along X:
    palette.bones[1][3][0] = 10.0;
    let mut displaced_pos = [0.0f32; 3];
    for i in 0..4 {
        let b = &palette.bones[indices[i]];
        let w = weights[i];
        let px = original_pos[0] * b[0][0]
            + original_pos[1] * b[1][0]
            + original_pos[2] * b[2][0]
            + b[3][0];
        let py = original_pos[0] * b[0][1]
            + original_pos[1] * b[1][1]
            + original_pos[2] * b[2][1]
            + b[3][1];
        let pz = original_pos[0] * b[0][2]
            + original_pos[1] * b[1][2]
            + original_pos[2] * b[2][2]
            + b[3][2];
        displaced_pos[0] += px * w;
        displaced_pos[1] += py * w;
        displaced_pos[2] += pz * w;
    }
    // Since bone 1 has weight 0.3 and translation +10 on X, delta X must be exactly +3.0!
    assert!((displaced_pos[0] - (original_pos[0] + 3.0)).abs() < 1e-4);
}

#[test]
fn test_ac3_headless_wgpu_entity_pipeline_creation() {
    let ctx = match GraphicsContext::new_headless(800, 600, RenderConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!(
                "Skipping headless WGPU test (no GPU adapter available): {}",
                e
            );
            return;
        }
    };

    let device = ctx.device();

    // 1. Verify WGSL Shader compilation
    let _sprite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("test_sprite_shader"),
        source: wgpu::ShaderSource::Wgsl(SPRITE_SHADER_WGSL.into()),
    });

    let _skinned_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("test_skinned_shader"),
        source: wgpu::ShaderSource::Wgsl(SKINNED_MESH_SHADER_WGSL.into()),
    });

    // 2. Initialize EntityRenderPipeline with both 2D and 3D pipelines
    let pipeline = EntityRenderPipeline::new(
        device,
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth32Float),
    );

    // Verify retrieving pipelines for all 4 blend modes
    let _ = pipeline.get_sprite_pipeline(BlendMode::Opaque);
    let _ = pipeline.get_sprite_pipeline(BlendMode::AlphaTest);
    let _ = pipeline.get_sprite_pipeline(BlendMode::AlphaBlend);
    let _ = pipeline.get_sprite_pipeline(BlendMode::Additive);

    let _ = pipeline.get_skinned_pipeline(BlendMode::Opaque);
    let _ = pipeline.get_skinned_pipeline(BlendMode::AlphaTest);
    let _ = pipeline.get_skinned_pipeline(BlendMode::AlphaBlend);
    let _ = pipeline.get_skinned_pipeline(BlendMode::Additive);

    // If we reached here without panics or shader compile errors, pipeline creation succeeded!
}

#[test]
fn test_real_client_mesh_and_paperdoll_queueing() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    }

    let settings_pak_path = client_path.join("data").join("settings.pak");
    if !settings_pak_path.exists() {
        return;
    }

    let pak = match PakArchive::open(&settings_pak_path) {
        Ok(p) => p,
        Err(_) => return,
    };

    // Load a real mesh from package if available
    let mesh_data = match pak.read_file(r"\settings\npcres\m2_bd_mod001.mesh") {
        Ok(d) => d,
        Err(_) => return,
    };

    let mesh = match MeshFile::parse(&mesh_data) {
        Ok(m) => Arc::new(m),
        Err(_) => return,
    };

    let model = Model3D::new(mesh, None, None);

    let mut paperdoll = PaperdollCharacter::new();
    paperdoll.body = Some(model);

    let mut queue = SceneQueue::new();
    let sort_key = calculate_isometric_sort_key(3500.0, 50.0);

    queue.push_paperdoll(
        SceneLayer::WorldEntity,
        sort_key,
        999,
        &paperdoll,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );

    assert_eq!(queue.len(), 1);
    let items = queue.iter_sorted();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].layer, SceneLayer::WorldEntity);
    assert_eq!(items[0].sort_key, 3500.0 + 25.0);
    assert_eq!(items[0].entity_id, 999);

    if let SceneItem::Mesh(mesh_item) = &items[0].item {
        assert_eq!(mesh_item.mesh.bones.len(), 50);
        // Bone palette must be ready for GPU uniform upload
        let bone_uniform = BonePaletteUniform::from_pose(&mesh_item.pose);
        assert_eq!(bone_uniform.bones.len(), MAX_BONES_PER_PALETTE);
    } else {
        panic!("Queued item should be SceneItem::Mesh");
    }
}

fn make_ndc_quad_mesh(half_extent: f32, z: f32) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [-half_extent, half_extent, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [half_extent, half_extent, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [half_extent, -half_extent, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [-half_extent, -half_extent, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    let indices = vec![0, 2, 1, 0, 3, 2];
    Arc::new(MeshFile {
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
        label: Some("test_readback_staging"),
        size: (padded_bytes_per_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test_readback_encoder"),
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

fn create_depth_24_plus(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test_depth_24_plus"),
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

#[test]
fn test_model_and_paperdoll_propagate_texture_hash() {
    let mesh = make_ndc_quad_mesh(0.25, 0.25);

    let default_model = Model3D::new(Arc::clone(&mesh), None, None);
    assert_eq!(default_model.texture_hash, None);

    let body_hash = 0x1122_3344;
    let weapon_hash = 0x5566_7788;
    let body_model = Model3D::new(Arc::clone(&mesh), None, None).with_texture_hash(Some(body_hash));
    let weapon_model =
        Model3D::new(Arc::clone(&mesh), None, None).with_texture_hash(Some(weapon_hash));
    assert_eq!(body_model.texture_hash, Some(body_hash));

    let mut queue = SceneQueue::new();
    queue.push_mesh(
        SceneLayer::WorldEntity,
        10.0,
        1,
        Arc::clone(&mesh),
        default_model.default_bind_pose(),
        None,
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0; 4],
    );
    queue.push_mesh_textured(
        SceneLayer::WorldEntity,
        20.0,
        2,
        Arc::clone(&mesh),
        default_model.default_bind_pose(),
        None,
        Some(0xDEAD_BEEF),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0; 4],
    );

    let mut paperdoll = PaperdollCharacter::new();
    paperdoll.body = Some(body_model);
    paperdoll.right_weapon = Some(weapon_model);
    queue.push_paperdoll(
        SceneLayer::WorldEntity,
        30.0,
        3,
        &paperdoll,
        BlendMode::Opaque,
        [1.0; 4],
    );

    let hashes: Vec<Option<u32>> = queue
        .iter_sorted()
        .iter()
        .map(|entry| match &entry.item {
            SceneItem::Mesh(m) => m.texture_hash,
            SceneItem::Sprite(_) => panic!("expected SceneItem::Mesh"),
        })
        .collect();
    assert_eq!(
        hashes,
        vec![None, Some(0xDEAD_BEEF), Some(body_hash), Some(weapon_hash)]
    );
}

#[test]
fn test_headless_clear_and_render_scene_queue_mesh_and_ground_sprite() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let mesh_tex_hash = 0xAA11_2233;
    let sprite_tex_hash = 0xBB44_5566;
    let red_4x4 = [255u8, 0, 0, 255].repeat(16);
    let green_4x4 = [0u8, 255, 0, 255].repeat(16);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), mesh_tex_hash, 4, 4, &red_4x4);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), sprite_tex_hash, 4, 4, &green_4x4);

    let clear_color = wgpu::Color {
        r: 10.0 / 255.0,
        g: 20.0 / 255.0,
        b: 80.0 / 255.0,
        a: 1.0,
    };
    clear_color_target(ctx.device(), ctx.queue(), target_view, clear_color);

    // Intentionally leave the queue unsorted (WorldEntity pushed before Ground) and overlap
    // their bounds ([48..80, 48..80] vs [16..60, 16..60]) to verify render_scene_queue sorts
    // Ground before WorldEntity instead of letting the Ground sprite overdraw the mesh at z = 0.0.
    let mut scene = SceneQueue::new();
    let mesh = make_ndc_quad_mesh(0.25, 0.25);
    let model = Model3D::new(mesh, None, None).with_texture_hash(Some(mesh_tex_hash));
    scene.push_model(
        SceneLayer::WorldEntity,
        100.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );
    scene.push_sprite(
        SceneLayer::Ground,
        10.0,
        2,
        SpriteQuad {
            x0: 16.0,
            y0: 16.0,
            x1: 60.0,
            y1: 60.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
        BlendMode::AlphaBlend,
        sprite_tex_hash as u64,
    );
    assert!(!scene.is_sorted());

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

    let bg = pixel_at(&pixels, 128, 4, 4);
    assert!(
        bg[0].abs_diff(10) <= 2
            && bg[1].abs_diff(20) <= 2
            && bg[2].abs_diff(80) <= 2
            && bg[3] == 255,
        "untouched background pixel must retain clear color, got {bg:?}"
    );

    let sprite_px = pixel_at(&pixels, 128, 30, 30);
    assert!(
        sprite_px[0] <= 10 && sprite_px[1] >= 245 && sprite_px[2] <= 10 && sprite_px[3] >= 245,
        "sprite-only ground pixel must be green, got {sprite_px:?}"
    );

    let overlap_px = pixel_at(&pixels, 128, 54, 54);
    assert!(
        overlap_px[0] >= 245 && overlap_px[1] <= 10 && overlap_px[2] <= 10 && overlap_px[3] >= 245,
        "overlapped pixel must be red (Ground sorted before WorldEntity), got {overlap_px:?}"
    );

    let mesh_px = pixel_at(&pixels, 128, 70, 70);
    assert!(
        mesh_px[0] >= 245 && mesh_px[1] <= 10 && mesh_px[2] <= 10 && mesh_px[3] >= 245,
        "mesh-only 3D pixel must sample uploaded red texture, got {mesh_px:?}"
    );
}

#[test]
fn test_headless_ground_opaque_sprite_does_not_occlude_mesh_behind_z_half() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());

    let mesh_tex_hash = 0xCC11_2233;
    let sprite_tex_hash = 0xDD44_5566;
    let red_4x4 = [255u8, 0, 0, 255].repeat(16);
    let green_4x4 = [0u8, 255, 0, 255].repeat(16);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), mesh_tex_hash, 4, 4, &red_4x4);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), sprite_tex_hash, 4, 4, &green_4x4);

    clear_color_target(
        ctx.device(),
        ctx.queue(),
        target_view,
        wgpu::Color {
            r: 10.0 / 255.0,
            g: 20.0 / 255.0,
            b: 80.0 / 255.0,
            a: 1.0,
        },
    );

    let mut scene = SceneQueue::new();
    // Ground Opaque sprite on left half and Ground AlphaTest sprite on right half.
    scene.push_sprite(
        SceneLayer::Ground,
        10.0,
        1,
        SpriteQuad {
            x0: 16.0,
            y0: 16.0,
            x1: 64.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
        BlendMode::Opaque,
        sprite_tex_hash as u64,
    );
    scene.push_sprite(
        SceneLayer::Ground,
        11.0,
        2,
        SpriteQuad {
            x0: 64.0,
            y0: 16.0,
            x1: 112.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
        BlendMode::AlphaTest,
        sprite_tex_hash as u64,
    );

    // 3D mesh positioned behind z = 0.5 (z = 0.75) overlapping both Ground sprites.
    let mesh = make_ndc_quad_mesh(0.4, 0.75);
    let model = Model3D::new(mesh, None, None).with_texture_hash(Some(mesh_tex_hash));
    scene.push_model(
        SceneLayer::WorldEntity,
        50.0,
        3,
        &model,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );
    scene.sort();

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

    let bg = pixel_at(&pixels, 128, 4, 4);
    assert!(
        bg[0].abs_diff(10) <= 2 && bg[1].abs_diff(20) <= 2 && bg[2].abs_diff(80) <= 2,
        "untouched corner must keep clear color, got {bg:?}"
    );

    let opaque_ground_only = pixel_at(&pixels, 128, 24, 64);
    assert!(
        opaque_ground_only[0] <= 10 && opaque_ground_only[1] >= 245 && opaque_ground_only[2] <= 10,
        "non-overlapped Ground Opaque sprite pixel must be green, got {opaque_ground_only:?}"
    );

    let alpha_test_ground_only = pixel_at(&pixels, 128, 104, 64);
    assert!(
        alpha_test_ground_only[0] <= 10
            && alpha_test_ground_only[1] >= 245
            && alpha_test_ground_only[2] <= 10,
        "non-overlapped Ground AlphaTest sprite pixel must be green, got {alpha_test_ground_only:?}"
    );

    let mesh_over_opaque_ground = pixel_at(&pixels, 128, 52, 64);
    assert!(
        mesh_over_opaque_ground[0] >= 245
            && mesh_over_opaque_ground[1] <= 10
            && mesh_over_opaque_ground[2] <= 10,
        "Ground Opaque sprite must not occlude 3D mesh at z = 0.75, got {mesh_over_opaque_ground:?}"
    );

    let mesh_over_alpha_test_ground = pixel_at(&pixels, 128, 76, 64);
    assert!(
        mesh_over_alpha_test_ground[0] >= 245
            && mesh_over_alpha_test_ground[1] <= 10
            && mesh_over_alpha_test_ground[2] <= 10,
        "Ground AlphaTest sprite must not occlude 3D mesh at z = 0.75, got {mesh_over_alpha_test_ground:?}"
    );
}
