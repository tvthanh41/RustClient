//! Integration tests for Task-07-07: SceneQueue Isometric Depth Sorting & WGPU Skinned/Sprite Pipeline.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{
    apply_opacity_mask_if_opaque, calculate_isometric_sort_key, clear_color_target,
    resolve_material_slot, resolve_subset_blend_mode, BlendMode, BoneKind, D3dMaterial,
    EntityRenderPipeline, EntityTextureCache, GpuSkinnedVertex, GpuSpriteVertex, GraphicsContext,
    MaterialFile, MaterialSubset, MaterialSubsetFlags, MaterialTextureStage, MeshBone, MeshFile,
    MeshId, MeshSubset, MeshVertex, Model3D, ModelUniforms, PaperdollCharacter, PoseEvalScratch,
    RenderConfig, SceneItem, SceneLayer, SceneQueue, SkeletalPose, SkinnedSceneUniforms,
    SpriteQuad, MAT4_IDENTITY, SKINNED_MESH_SHADER_WGSL, SPRITE_SHADER_WGSL,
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
    assert_eq!(std::mem::size_of::<GpuSpriteVertex>(), 36);
    assert_eq!(std::mem::size_of::<GpuSkinnedVertex>(), 64);
    assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>(), 112);
    assert_eq!(std::mem::size_of::<ModelUniforms>(), 96);

    // 2. CPU simulation of 4-bone vertex skinning:
    // M_final = sum(weight_i * M_bone_i)
    // If all bones are identity, skinned position must equal original position!
    let mut palette = [MAT4_IDENTITY; 4];
    let original_pos = [15.5f32, -22.3, 104.8];
    let _original_norm = [0.0f32, 1.0, 0.0];

    let weights = [0.4f32, 0.3, 0.2, 0.1];
    let indices = [0usize, 1, 2, 3];

    // Compute skinned pos
    let mut skinned_pos = [0.0f32; 3];
    for i in 0..4 {
        let b = &palette[indices[i]];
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
    palette[1][3][0] = 10.0;
    let mut displaced_pos = [0.0f32; 3];
    for i in 0..4 {
        let b = &palette[indices[i]];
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
        assert_eq!(mesh_item.pose.bone_palette.len(), 50);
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

    let mut pipeline = EntityRenderPipeline::new(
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

    let mut pipeline = EntityRenderPipeline::new(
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

fn push_ndc_rect_subset(
    vertices: &mut Vec<MeshVertex>,
    indices: &mut Vec<u32>,
    subsets: &mut Vec<MeshSubset>,
    material_id: u32,
    x_range: (f32, f32),
    y_range: (f32, f32),
    z: f32,
) {
    let base = vertices.len() as u32;
    let index_start = indices.len() as u32;
    let (x0, x1) = x_range;
    let (y0, y1) = y_range;
    vertices.extend_from_slice(&[
        MeshVertex {
            position: [x0, y1, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y1, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y0, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x0, y0, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ]);
    indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    subsets.push(MeshSubset {
        material_id,
        index_start,
        index_count: 6,
    });
}

#[test]
fn two_subset_model_draws_two_ranges_with_distinct_textures() {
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

    let red_hash = 0x1001_0001;
    let blue_hash = 0x1001_0002;
    let red_4x4 = [255u8, 0, 0, 255].repeat(16);
    let blue_4x4 = [0u8, 0, 255, 255].repeat(16);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), red_hash, 4, 4, &red_4x4);
    tex_cache.upload_rgba8(ctx.device(), ctx.queue(), blue_hash, 4, 4, &blue_4x4);

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut subsets = Vec::new();
    push_ndc_rect_subset(
        &mut vertices,
        &mut indices,
        &mut subsets,
        0,
        (-0.75, -0.05),
        (-0.5, 0.5),
        0.5,
    );
    push_ndc_rect_subset(
        &mut vertices,
        &mut indices,
        &mut subsets,
        1,
        (0.05, 0.75),
        (-0.5, 0.5),
        0.5,
    );
    let mesh = Arc::new(MeshFile {
        id: jx2_render::MeshId::next(),
        vertices,
        indices,
        subsets,
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    });
    let material = Arc::new(MaterialFile {
        subsets: vec![
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            },
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            },
        ],
    });
    let model = Model3D::new(mesh, Some(material), None)
        .with_subset_texture_hashes(vec![Some(red_hash), Some(blue_hash)]);

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    // 1. Direct model viewport path (`render_models_inner`).
    pipeline.render_models_in_viewport(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        &scene_uniforms,
        &tex_cache,
        &[(&model, None, [1.0, 1.0, 1.0, 1.0])],
        None,
        None,
        Some(wgpu::Color::BLACK),
    );
    let pixels = readback_offscreen_rgba8(&ctx);
    let left_px = pixel_at(&pixels, 128, 38, 64);
    let right_px = pixel_at(&pixels, 128, 90, 64);
    assert!(
        left_px[0] >= 245 && left_px[1] <= 10 && left_px[2] <= 10,
        "subset 0 must sample red texture in render_models_in_viewport, got {left_px:?}"
    );
    assert!(
        right_px[0] <= 10 && right_px[1] <= 10 && right_px[2] >= 245,
        "subset 1 must sample blue texture in render_models_in_viewport, got {right_px:?}"
    );

    // 2. SceneQueue path (`push_model` -> `render_scene_queue`).
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    let mut scene = SceneQueue::new();
    scene.push_model(
        SceneLayer::WorldEntity,
        50.0,
        1,
        &model,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );
    let SceneItem::Mesh(queued_mesh) = &scene.items()[0].item else {
        panic!("expected SceneItem::Mesh");
    };
    assert_eq!(
        queued_mesh.subset_texture_hashes.as_ref(),
        &[Some(red_hash), Some(blue_hash)]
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
    let queue_pixels = readback_offscreen_rgba8(&ctx);
    let q_left = pixel_at(&queue_pixels, 128, 38, 64);
    let q_right = pixel_at(&queue_pixels, 128, 90, 64);
    assert!(
        q_left[0] >= 245 && q_left[1] <= 10 && q_left[2] <= 10,
        "subset 0 must sample red texture in render_scene_queue, got {q_left:?}"
    );
    assert!(
        q_right[0] <= 10 && q_right[1] <= 10 && q_right[2] >= 245,
        "subset 1 must sample blue texture in render_scene_queue, got {q_right:?}"
    );
}

#[test]
fn opacity_mask_zero_alpha_cuts_out_pixels() {
    // Opaque diffuse (all alpha == 255) receives opacity red channel in alpha.
    let mut diffuse = vec![
        200, 100, 50, 255, // pixel 0 -> cut out (opacity red = 0)
        10, 20, 30, 255, // pixel 1 -> kept (opacity red = 220)
    ];
    let opacity = vec![
        0, 255, 255, 255, // red = 0
        220, 0, 0, 255, // red = 220
    ];
    apply_opacity_mask_if_opaque(&mut diffuse, (2, 1), &opacity, (2, 1));
    assert_eq!(diffuse, vec![200, 100, 50, 0, 10, 20, 30, 220]);

    // Diffuse with existing non-255 alpha is left untouched.
    let mut with_alpha = vec![200, 100, 50, 128, 10, 20, 30, 255];
    let original = with_alpha.clone();
    apply_opacity_mask_if_opaque(&mut with_alpha, (2, 1), &opacity, (2, 1));
    assert_eq!(with_alpha, original);

    // Dimension or length mismatch leaves diffuse untouched.
    let mut mismatched = vec![200, 100, 50, 255, 10, 20, 30, 255];
    let mismatched_orig = mismatched.clone();
    apply_opacity_mask_if_opaque(&mut mismatched, (2, 1), &opacity, (1, 2));
    assert_eq!(mismatched, mismatched_orig);
    apply_opacity_mask_if_opaque(&mut mismatched, (2, 1), &opacity[..4], (2, 1));
    assert_eq!(mismatched, mismatched_orig);

    // Blend mode resolution: Additive > AlphaBlend > AlphaTest/*MAP_OPACITY > Opaque.
    let opacity_stage = MaterialTextureStage {
        blend_weight: 1.0,
        map_type: "*map_opacity".to_string(),
        raw_texture_path: String::new(),
        texture_filename: "mask.tga".to_string(),
    };
    let diffuse_stage = MaterialTextureStage {
        blend_weight: 1.0,
        map_type: "*MAP_DIFFUSE".to_string(),
        raw_texture_path: String::new(),
        texture_filename: "diff.tga".to_string(),
    };
    let opaque_sub = MaterialSubset {
        material: D3dMaterial::default(),
        flags: MaterialSubsetFlags(0),
        stages: vec![diffuse_stage.clone()],
    };
    assert!(!opaque_sub.has_opacity_stage());
    assert_eq!(resolve_subset_blend_mode(&opaque_sub), BlendMode::Opaque);

    let opacity_sub = MaterialSubset {
        material: D3dMaterial::default(),
        flags: MaterialSubsetFlags(0),
        stages: vec![diffuse_stage, opacity_stage],
    };
    assert!(opacity_sub.has_opacity_stage());
    assert_eq!(
        resolve_subset_blend_mode(&opacity_sub),
        BlendMode::AlphaTest
    );

    let legacy_flags_sub = MaterialSubset {
        material: D3dMaterial::default(),
        flags: MaterialSubsetFlags(0x6944),
        stages: Vec::new(),
    };
    assert_eq!(
        resolve_subset_blend_mode(&legacy_flags_sub),
        BlendMode::Opaque
    );

    let additive_sub = MaterialSubset {
        material: D3dMaterial::default(),
        flags: MaterialSubsetFlags(MaterialSubsetFlags::ADDITIVE_BLEND),
        stages: Vec::new(),
    };
    assert_eq!(
        resolve_subset_blend_mode(&additive_sub),
        BlendMode::Additive
    );
}

#[test]
fn opacity_stage_subset_cuts_out_and_opaque_draws_before_transparent() {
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

    let blend_green_hash = 0x2002_0001;
    let opaque_red_hash = 0x2002_0002;
    let cutout_white_hash = 0x2002_0003;

    let blend_green_4x4 = [0u8, 255, 0, 128].repeat(16);
    let opaque_red_4x4 = [255u8, 0, 0, 255].repeat(16);
    let mut cutout_white_4x4 = [255u8, 255, 255, 255].repeat(16);
    let zero_opacity_4x4 = [0u8, 0, 0, 255].repeat(16);
    apply_opacity_mask_if_opaque(&mut cutout_white_4x4, (4, 4), &zero_opacity_4x4, (4, 4));

    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        blend_green_hash,
        4,
        4,
        &blend_green_4x4,
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        opaque_red_hash,
        4,
        4,
        &opaque_red_4x4,
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        cutout_white_hash,
        4,
        4,
        &cutout_white_4x4,
    );

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut subsets = Vec::new();
    // Subset 0 (listed first): transparent green in front of subset 1.
    push_ndc_rect_subset(
        &mut vertices,
        &mut indices,
        &mut subsets,
        0,
        (-0.75, -0.05),
        (-0.5, 0.5),
        0.25,
    );
    // Subset 1 (listed second): opaque red behind subset 0; must sort and draw before subset 0.
    push_ndc_rect_subset(
        &mut vertices,
        &mut indices,
        &mut subsets,
        1,
        (-0.75, -0.05),
        (-0.5, 0.5),
        0.5,
    );
    // Subset 2: *MAP_OPACITY cutout with zero alpha; must discard fragments leaving clear color.
    push_ndc_rect_subset(
        &mut vertices,
        &mut indices,
        &mut subsets,
        2,
        (0.05, 0.75),
        (-0.5, 0.5),
        0.5,
    );

    let mesh = Arc::new(MeshFile {
        id: jx2_render::MeshId::next(),
        vertices,
        indices,
        subsets,
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    });
    let material = Arc::new(MaterialFile {
        subsets: vec![
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(MaterialSubsetFlags::ADDITIVE_BLEND),
                stages: Vec::new(),
            },
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            },
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: vec![MaterialTextureStage {
                    blend_weight: 1.0,
                    map_type: "*MAP_OPACITY".to_string(),
                    raw_texture_path: String::new(),
                    texture_filename: "cutout.tga".to_string(),
                }],
            },
        ],
    });
    let model = Model3D::new(mesh, Some(material), None).with_subset_texture_hashes(vec![
        Some(blend_green_hash),
        Some(opaque_red_hash),
        Some(cutout_white_hash),
    ]);

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, -1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    pipeline.render_models_in_viewport(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        &scene_uniforms,
        &tex_cache,
        &[(&model, None, [1.0, 1.0, 1.0, 1.0])],
        None,
        None,
        Some(wgpu::Color {
            r: 10.0 / 255.0,
            g: 20.0 / 255.0,
            b: 80.0 / 255.0,
            a: 1.0,
        }),
    );

    let pixels = readback_offscreen_rgba8(&ctx);
    let blended_px = pixel_at(&pixels, 128, 38, 64);
    assert!(
        blended_px[0] >= 100 && blended_px[1] >= 100 && blended_px[2] <= 15,
        "opaque subset must draw before transparent subset so green blends over red, got {blended_px:?}"
    );

    let cutout_px = pixel_at(&pixels, 128, 90, 64);
    assert!(
        cutout_px[0].abs_diff(10) <= 2
            && cutout_px[1].abs_diff(20) <= 2
            && cutout_px[2].abs_diff(80) <= 2,
        "*MAP_OPACITY subset with alpha=0 must be discarded by AlphaTest, got {cutout_px:?}"
    );
}

#[test]
fn material_slot_prefers_material_id_with_enumeration_fallback() {
    assert_eq!(resolve_material_slot(1, 0, 2), 1);
    assert_eq!(resolve_material_slot(5, 0, 2), 0);
    assert_eq!(resolve_material_slot(0, 1, 2), 0);
}

#[test]
fn test_headless_depth_disabled_mesh_renders_over_closer_opaque_mesh() {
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

    let red_hash = 0xEE11_0001;
    let blue_hash = 0xEE11_0002;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        red_hash,
        4,
        4,
        &[255u8, 0, 0, 255].repeat(16),
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        blue_hash,
        4,
        4,
        &[0u8, 0, 255, 255].repeat(16),
    );

    clear_color_target(
        ctx.device(),
        ctx.queue(),
        target_view,
        wgpu::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        },
    );

    let mut scene = SceneQueue::new();
    // Closer opaque red quad at z = 0.2.
    let near_mesh = make_ndc_quad_mesh(0.5, 0.2);
    let near_pose = Model3D::new(Arc::clone(&near_mesh), None, None).default_bind_pose();
    scene.push_mesh_textured(
        SceneLayer::WorldEntity,
        200.0,
        1,
        near_mesh,
        near_pose,
        None,
        Some(red_hash),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );

    // Farther blue overlay quad at z = 0.8 with depth_test = false and smaller sort_key:
    // must still draw over the closer opaque red mesh without writing depth.
    let far_mesh = make_ndc_quad_mesh(0.25, 0.8);
    let far_pose = Model3D::new(Arc::clone(&far_mesh), None, None).default_bind_pose();
    scene.push_mesh_textured_with_depth(
        SceneLayer::WorldEntity,
        50.0,
        2,
        far_mesh,
        far_pose,
        None,
        Some(blue_hash),
        MAT4_IDENTITY,
        BlendMode::AlphaBlend,
        [1.0, 1.0, 1.0, 1.0],
        false,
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
    let center = pixel_at(&pixels, 128, 64, 64);
    assert!(
        center[2] >= 245 && center[0] <= 10,
        "depth_test=false overlay mesh at z=0.8 must draw on top of z=0.2 opaque mesh, got {center:?}"
    );
    let outer = pixel_at(&pixels, 128, 40, 64);
    assert!(
        outer[0] >= 245 && outer[2] <= 10,
        "outer region must retain opaque red mesh, got {outer:?}"
    );
}

fn make_boned_test_mesh(bone_count: usize) -> Arc<MeshFile> {
    let bones = (0..bone_count)
        .map(|i| MeshBone {
            name: format!("Bone_{i}"),
            parent_name: if i > 0 {
                format!("Bone_{}", i - 1)
            } else {
                String::new()
            },
            parent_index: i.checked_sub(1),
            kind: BoneKind::Standard,
            local_bind_matrix: MAT4_IDENTITY,
            offset_matrix: MAT4_IDENTITY,
        })
        .collect();
    Arc::new(MeshFile {
        id: MeshId::next(),
        vertices: vec![MeshVertex::default()],
        indices: vec![0, 0, 0],
        subsets: vec![MeshSubset {
            index_start: 0,
            index_count: 3,
            material_id: 0,
        }],
        bones,
        sockets: Vec::new(),
        max_blend_weights_per_vertex: if bone_count > 0 { 1 } else { 0 },
    })
}

#[test]
fn scene_queue_drain_poses_preserves_capacity_and_order() {
    let model_a = Model3D::new(make_boned_test_mesh(6), None, None)
        .with_subset_texture_hashes([Some(0x1111_0001), Some(0x1111_0002)]);
    let model_b = Model3D::new(make_boned_test_mesh(2), None, None)
        .with_subset_texture_hashes([Some(0x2222_0001)]);

    let mut queue = SceneQueue::new();
    let mut scratch = PoseEvalScratch::default();
    let mut pool: Vec<SkeletalPose> = Vec::new();
    let style = (BlendMode::Opaque, [1.0, 1.0, 1.0, 1.0]);

    // Frame 1: push mesh A (6 bones), a sprite, and mesh B (2 bones).
    queue.push_model_pooled(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model_a,
        style,
        (&mut scratch, &mut pool),
    );
    queue.push_sprite(
        SceneLayer::WorldEntity,
        15.0,
        2,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        99,
    );
    queue.push_model_pooled(
        SceneLayer::WorldEntity,
        20.0,
        3,
        &model_b,
        style,
        (&mut scratch, &mut pool),
    );
    assert!(!queue.is_sorted());

    let (cap_a, ptr_a, cap_b, ptr_b) = {
        let items = queue.items();
        assert_eq!(items.len(), 3);
        let SceneItem::Mesh(item_a) = &items[0].item else {
            panic!("expected mesh item A");
        };
        let SceneItem::Mesh(item_b) = &items[2].item else {
            panic!("expected mesh item B");
        };
        assert!(Arc::ptr_eq(
            &item_a.subset_texture_hashes,
            &model_a.subset_texture_hashes
        ));
        assert!(Arc::ptr_eq(
            &item_b.subset_texture_hashes,
            &model_b.subset_texture_hashes
        ));
        (
            item_a.pose.bone_palette.capacity(),
            item_a.pose.bone_palette.as_ptr(),
            item_b.pose.bone_palette.capacity(),
            item_b.pose.bone_palette.as_ptr(),
        )
    };
    assert!(cap_a >= 6);
    assert!(cap_b >= 2);

    // Drain in reverse so pool.pop() hands back A then B in FIFO order.
    queue.drain_poses_into(&mut pool);
    assert!(queue.is_empty());
    assert_eq!(queue.len(), 0);
    assert!(queue.is_sorted());
    assert_eq!(pool.len(), 2);
    assert_eq!(pool[0].bone_palette.as_ptr(), ptr_b);
    assert_eq!(pool[1].bone_palette.as_ptr(), ptr_a);

    // Frame 2: re-push A, sprite, B; poses are reused in FIFO order with zero reallocation.
    queue.push_model_pooled(
        SceneLayer::WorldEntity,
        10.0,
        1,
        &model_a,
        style,
        (&mut scratch, &mut pool),
    );
    queue.push_sprite(
        SceneLayer::WorldEntity,
        15.0,
        2,
        make_dummy_sprite_quad(0.0, 0.0),
        BlendMode::AlphaBlend,
        99,
    );
    queue.push_model_pooled(
        SceneLayer::WorldEntity,
        20.0,
        3,
        &model_b,
        style,
        (&mut scratch, &mut pool),
    );
    assert!(pool.is_empty());

    let items = queue.items();
    assert_eq!(items[0].insert_order, 0);
    assert_eq!(items[1].insert_order, 1);
    assert_eq!(items[2].insert_order, 2);
    let SceneItem::Mesh(item_a2) = &items[0].item else {
        panic!("expected mesh item A on frame 2");
    };
    let SceneItem::Mesh(item_b2) = &items[2].item else {
        panic!("expected mesh item B on frame 2");
    };
    assert_eq!(item_a2.pose.bone_palette.capacity(), cap_a);
    assert_eq!(item_a2.pose.bone_palette.as_ptr(), ptr_a);
    assert_eq!(item_b2.pose.bone_palette.capacity(), cap_b);
    assert_eq!(item_b2.pose.bone_palette.as_ptr(), ptr_b);
    assert!(Arc::ptr_eq(
        &item_a2.subset_texture_hashes,
        &model_a.subset_texture_hashes
    ));
    assert!(Arc::ptr_eq(
        &item_b2.subset_texture_hashes,
        &model_b.subset_texture_hashes
    ));

    // Paperdoll pooled push also reuses drained poses and shares subset_texture_hashes Arc.
    queue.drain_poses_into(&mut pool);
    assert_eq!(pool.len(), 2);

    let mut pd = PaperdollCharacter::new();
    pd.body = Some(model_a.clone());
    pd.head = Some(model_b.clone());
    let mut pre_body = pool.pop().unwrap();
    pd.body
        .as_ref()
        .unwrap()
        .default_bind_pose_into(&mut pre_body);
    queue.push_paperdoll_with_poses_pooled(
        (SceneLayer::WorldEntity, 30.0, 7),
        &pd,
        (None, Some(pre_body)),
        style,
        (&mut scratch, &mut pool),
    );
    assert!(pool.is_empty());
    assert_eq!(queue.len(), 2);
    let SceneItem::Mesh(pd_body) = &queue.items()[0].item else {
        panic!("expected paperdoll body mesh");
    };
    let SceneItem::Mesh(pd_head) = &queue.items()[1].item else {
        panic!("expected paperdoll head mesh");
    };
    assert_eq!(pd_body.pose.bone_palette.as_ptr(), ptr_a);
    assert_eq!(pd_head.pose.bone_palette.as_ptr(), ptr_b);
    assert!(Arc::ptr_eq(
        &pd_body.subset_texture_hashes,
        &model_a.subset_texture_hashes
    ));
    assert!(Arc::ptr_eq(
        &pd_head.subset_texture_hashes,
        &model_b.subset_texture_hashes
    ));

    // Empty subset_texture_hashes share one static Arc across Model3D::new and push_mesh_with_flags.
    let empty_model_1 = Model3D::new(make_boned_test_mesh(1), None, None);
    let empty_model_2 = Model3D::new(make_boned_test_mesh(1), None, None);
    assert!(Arc::ptr_eq(
        &empty_model_1.subset_texture_hashes,
        &empty_model_2.subset_texture_hashes
    ));
    queue.push_vfx_mesh(
        SceneLayer::SkyOverlay,
        40.0,
        9,
        make_boned_test_mesh(1),
        SkeletalPose::default(),
        None,
        jx2_render::MAT4_IDENTITY,
        BlendMode::Additive,
        [1.0, 1.0, 1.0, 1.0],
        true,
    );
    let SceneItem::Mesh(vfx_item) = &queue.items()[2].item else {
        panic!("expected vfx mesh item");
    };
    assert!(Arc::ptr_eq(
        &vfx_item.subset_texture_hashes,
        &empty_model_1.subset_texture_hashes
    ));
}

fn make_ndc_rect_mesh_with_id(
    id: MeshId,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    z: f32,
) -> Arc<MeshFile> {
    let vertices = vec![
        MeshVertex {
            position: [x0, y1, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y1, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x1, y0, z],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
        MeshVertex {
            position: [x0, y0, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            bone_indices: [0; 4],
            bone_weights: [0.0; 4],
        },
    ];
    Arc::new(MeshFile {
        id,
        vertices,
        indices: vec![0, 2, 1, 0, 3, 2],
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

fn make_three_subset_strip_mesh(id: MeshId, z: f32) -> Arc<MeshFile> {
    let strips = [(-0.95f32, -0.65f32), (-0.65, -0.35), (-0.35, -0.10)];
    let mut vertices = Vec::with_capacity(12);
    let mut indices = Vec::with_capacity(18);
    let mut subsets = Vec::with_capacity(3);
    for (idx, &(x0, x1)) in strips.iter().enumerate() {
        let base = (idx * 4) as u32;
        vertices.extend_from_slice(&[
            MeshVertex {
                position: [x0, 0.95, z],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [x1, 0.95, z],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [x1, 0.10, z],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 1.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [x0, 0.10, z],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 1.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
        ]);
        let index_start = indices.len() as u32;
        indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        subsets.push(MeshSubset {
            index_start,
            index_count: 6,
            material_id: idx as u32,
        });
    }
    Arc::new(MeshFile {
        id,
        vertices,
        indices,
        subsets,
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    })
}

fn translate_x(tx: f32) -> [[f32; 4]; 4] {
    let mut m = MAT4_IDENTITY;
    m[3][0] = tx;
    m
}

#[test]
fn phase_dispatch_preserves_pixels_and_reuses_bindings() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let target_view = ctx
        .offscreen_view
        .as_ref()
        .expect("headless context must own offscreen_view");
    let depth_view = create_depth_24_plus(ctx.device(), 128, 128);

    let mut tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    const TEX_WHITE: u32 = 101;
    const TEX_SPRITE: u32 = 102;
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        TEX_WHITE,
        1,
        1,
        &[255, 255, 255, 255],
    );
    tex_cache.upload_rgba8(
        ctx.device(),
        ctx.queue(),
        TEX_SPRITE,
        1,
        1,
        &[0, 255, 255, 255],
    );

    let scene_uniforms = SkinnedSceneUniforms {
        view_proj: MAT4_IDENTITY,
        light_dir: [0.0, 0.0, 1.0, 0.0],
        ambient_color: [1.0, 1.0, 1.0, 1.0],
        diffuse_color: [0.0, 0.0, 0.0, 1.0],
    };

    let build_scene = |cached: bool| -> SceneQueue {
        let id = || {
            if cached {
                MeshId::next()
            } else {
                MeshId::UNCACHED
            }
        };
        let mesh_ground = make_ndc_rect_mesh_with_id(id(), -0.95, -0.70, -0.95, -0.55, 0.6);
        let mesh_3sub = make_three_subset_strip_mesh(id(), 0.5);
        let mesh_tr = make_ndc_rect_mesh_with_id(id(), 0.10, 0.90, 0.10, 0.90, 0.4);
        let mesh_br = make_ndc_rect_mesh_with_id(id(), 0.10, 0.90, -0.90, -0.10, 0.2);

        let mut scene = SceneQueue::new();

        // Phase 0 (Ground): Skinned -> Sprite -> Skinned forces group-1 reset across Sprite layout.
        scene.push_mesh_textured(
            SceneLayer::Ground,
            1.0,
            10,
            Arc::clone(&mesh_ground),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [0.0, 0.0, 1.0, 1.0],
        );
        scene.push_sprite(
            SceneLayer::Ground,
            2.0,
            11,
            SpriteQuad {
                x0: 24.0,
                y0: 99.0,
                x1: 40.0,
                y1: 124.0,
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                color: [1.0, 1.0, 1.0, 1.0],
            },
            BlendMode::Opaque,
            u64::from(TEX_SPRITE),
        );
        scene.push_mesh_textured(
            SceneLayer::Ground,
            3.0,
            12,
            Arc::clone(&mesh_ground),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            translate_x(0.60),
            BlendMode::Opaque,
            [1.0, 1.0, 0.0, 1.0],
        );

        // Phase 1 (WorldEntity opaque): 3 matching subsets reuse group 1; coplanar draw at same z=0.5
        // shares cached VB/IB via `==` while binding distinct `model_offset` and overwriting red with green.
        scene.push_mesh_textured(
            SceneLayer::WorldEntity,
            10.0,
            1,
            Arc::clone(&mesh_3sub),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [1.0, 0.0, 0.0, 1.0],
        );
        scene.push_mesh_textured(
            SceneLayer::WorldEntity,
            20.0,
            2,
            Arc::clone(&mesh_3sub),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [0.0, 1.0, 0.0, 1.0],
        );

        // Phase 2 (WorldEntity transparent): equal sort_key tie broken by entity_id (20 red before 21 blue).
        scene.push_mesh_textured(
            SceneLayer::WorldEntity,
            50.0,
            20,
            Arc::clone(&mesh_tr),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::AlphaBlend,
            [1.0, 0.0, 0.0, 0.5],
        );
        scene.push_mesh_textured(
            SceneLayer::WorldEntity,
            50.0,
            21,
            Arc::clone(&mesh_tr),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::AlphaBlend,
            [0.0, 0.0, 1.0, 0.5],
        );

        // Phase 3 (SkyOverlay, z=0.2) and Phase 4 (NoDepth, z=0.8 overwrites closer SkyOverlay).
        scene.push_mesh_textured(
            SceneLayer::SkyOverlay,
            1.0,
            30,
            Arc::clone(&mesh_br),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [1.0, 0.0, 0.0, 1.0],
        );
        scene.push_mesh_textured_with_depth(
            SceneLayer::WorldEntity,
            5.0,
            31,
            Arc::clone(&mesh_br),
            SkeletalPose::default(),
            None,
            Some(TEX_WHITE),
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [1.0, 0.0, 1.0, 1.0],
            false,
        );

        scene
    };

    let cached_scene = build_scene(true);
    let mut pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );

    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &cached_scene,
        &[],
    );
    let cached_stats = pipeline.cache_stats();
    let cached_pixels = readback_offscreen_rgba8(&ctx);

    // 9 prepared draws classified exactly once each (not 9 * 5 = 45).
    assert_eq!(cached_stats.last_frame_phase_classifications, 9);
    // 12 total skinned subsets -> 8 group-1 binds (4 elided across the two 3-subset draws; distinct model_offsets & post-Sprite bind preserved).
    assert_eq!(cached_stats.last_frame_group1_binds, 8);
    // 9 draws -> 6 VB binds & 6 IB binds (3 elided where consecutive draws share cached MeshId buffers via `==`).
    assert_eq!(cached_stats.last_frame_vb_binds, 6);
    assert_eq!(cached_stats.last_frame_ib_binds, 6);
    assert_eq!(cached_stats.last_frame_pipeline_binds, 6);
    assert_eq!(cached_stats.last_frame_group0_binds, 3);

    // Observable pixel checks across all 5 phases and tie/order invariants.
    // Ground: Blue skinned (11, 112), Cyan sprite (32, 112), Yellow skinned after Sprite reset (49, 112).
    assert_eq!(pixel_at(&cached_pixels, 128, 11, 112), [0, 0, 255, 255]);
    assert_eq!(pixel_at(&cached_pixels, 128, 32, 112), [0, 255, 255, 255]);
    assert_eq!(pixel_at(&cached_pixels, 128, 49, 112), [255, 255, 0, 255]);

    // Coplanar opaque WorldEntity (3 subsets, same z=0.5): later green draw overwrites red across all 3 strips.
    for x in [12, 32, 48] {
        assert_eq!(
            pixel_at(&cached_pixels, 128, x, 30),
            [0, 255, 0, 255],
            "coplanar opaque strip at x={x} must keep later green draw"
        );
    }

    // Transparent tie (sort_key=50.0, entity 20 red 0.5 then entity 21 blue 0.5): R ~= 64, B ~= 128.
    let tie_px = pixel_at(&cached_pixels, 128, 96, 32);
    assert!(
        tie_px[2] > tie_px[0] + 40 && tie_px[0] >= 50 && tie_px[2] >= 115,
        "transparent tie must blend red then blue (B > R), got {tie_px:?}"
    );

    // NoDepth (Phase 4) overwrites closer SkyOverlay (Phase 3) with magenta.
    assert_eq!(pixel_at(&cached_pixels, 128, 96, 96), [255, 0, 255, 255]);

    // Exact byte-for-byte pixel parity against uncached meshes (forces distinct VBs/IBs on every draw).
    let uncached_scene = build_scene(false);
    let mut ref_pipeline = EntityRenderPipeline::new(
        ctx.device(),
        ctx.texture_format,
        Some(wgpu::TextureFormat::Depth24Plus),
    );
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    ref_pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &uncached_scene,
        &[],
    );
    let ref_stats = ref_pipeline.cache_stats();
    let ref_pixels = readback_offscreen_rgba8(&ctx);
    assert_eq!(ref_stats.last_frame_vb_binds, 9);
    assert_eq!(ref_stats.last_frame_ib_binds, 9);
    assert_eq!(cached_pixels, ref_pixels);

    // Morph draws share BoundVertexBuffer::Morph (1 VB bind) while preserving distinct `*base_vertex`.
    let morph_base = make_ndc_rect_mesh_with_id(MeshId::next(), -0.1, 0.1, -0.1, 0.1, 0.5);
    let left_overrides = vec![
        (0, [-0.8, 0.4, 0.5]),
        (1, [-0.3, 0.4, 0.5]),
        (2, [-0.3, -0.4, 0.5]),
        (3, [-0.8, -0.4, 0.5]),
    ];
    let right_overrides = vec![
        (0, [0.3, 0.4, 0.5]),
        (1, [0.8, 0.4, 0.5]),
        (2, [0.8, -0.4, 0.5]),
        (3, [0.3, -0.4, 0.5]),
    ];
    let mut morph_scene = SceneQueue::new();
    morph_scene.push_vfx_morphed_mesh(
        SceneLayer::WorldEntity,
        1.0,
        100,
        Arc::clone(&morph_base),
        SkeletalPose::default(),
        left_overrides,
        Some(TEX_WHITE),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 0.0, 0.0, 1.0],
        true,
    );
    morph_scene.push_vfx_morphed_mesh(
        SceneLayer::WorldEntity,
        2.0,
        101,
        Arc::clone(&morph_base),
        SkeletalPose::default(),
        right_overrides,
        Some(TEX_WHITE),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [0.0, 1.0, 0.0, 1.0],
        true,
    );
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &morph_scene,
        &[],
    );
    let morph_stats = pipeline.cache_stats();
    let morph_pixels = readback_offscreen_rgba8(&ctx);
    assert_eq!(morph_stats.last_frame_phase_classifications, 2);
    assert_eq!(morph_stats.last_frame_vb_binds, 1);
    assert_eq!(morph_stats.last_frame_ib_binds, 1);
    assert_eq!(pixel_at(&morph_pixels, 128, 28, 64), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&morph_pixels, 128, 100, 64), [0, 255, 0, 255]);

    // Sprite->Skinned layout reset: a single mesh split across opaque (Phase 1) and additive (Phase 2)
    // shares an identical group-1 key (cache_id, tex, wrap, model_offset). Without an intervening sprite
    // group 1 is bound once; with an intervening opaque sprite it must be rebound (2 binds) and render cleanly.
    let split_mesh = make_three_subset_strip_mesh(MeshId::next(), 0.5);
    let split_mat = Arc::new(MaterialFile {
        subsets: vec![
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            },
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(MaterialSubsetFlags::ADDITIVE_BLEND),
                stages: Vec::new(),
            },
            MaterialSubset {
                material: D3dMaterial::default(),
                flags: MaterialSubsetFlags(0),
                stages: Vec::new(),
            },
        ],
    });
    let mut split_no_sprite = SceneQueue::new();
    split_no_sprite.push_mesh_textured(
        SceneLayer::WorldEntity,
        1.0,
        200,
        Arc::clone(&split_mesh),
        SkeletalPose::default(),
        Some(Arc::clone(&split_mat)),
        Some(TEX_WHITE),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &split_no_sprite,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_frame_group1_binds, 1);

    let mut split_with_sprite = SceneQueue::new();
    split_with_sprite.push_mesh_textured(
        SceneLayer::WorldEntity,
        1.0,
        200,
        Arc::clone(&split_mesh),
        SkeletalPose::default(),
        Some(split_mat),
        Some(TEX_WHITE),
        MAT4_IDENTITY,
        BlendMode::Opaque,
        [1.0, 1.0, 1.0, 1.0],
    );
    split_with_sprite.push_sprite(
        SceneLayer::WorldEntity,
        2.0,
        201,
        SpriteQuad {
            x0: 80.0,
            y0: 80.0,
            x1: 112.0,
            y1: 112.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
        BlendMode::Opaque,
        u64::from(TEX_SPRITE),
    );
    clear_color_target(ctx.device(), ctx.queue(), target_view, wgpu::Color::BLACK);
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &split_with_sprite,
        &[],
    );
    assert_eq!(pipeline.cache_stats().last_frame_group1_binds, 2);
    let split_pixels = readback_offscreen_rgba8(&ctx);
    assert_eq!(pixel_at(&split_pixels, 128, 12, 30), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&split_pixels, 128, 32, 30), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&split_pixels, 128, 96, 96), [0, 255, 255, 255]);

    // Empty scene resets all per-frame dispatch counters to zero.
    let empty_scene = SceneQueue::new();
    pipeline.render_scene_queue(
        ctx.device(),
        ctx.queue(),
        target_view,
        Some(&depth_view),
        (128, 128),
        &scene_uniforms,
        &tex_cache,
        &empty_scene,
        &[],
    );
    let empty_stats = pipeline.cache_stats();
    assert_eq!(empty_stats.last_frame_phase_classifications, 0);
    assert_eq!(empty_stats.last_frame_pipeline_binds, 0);
    assert_eq!(empty_stats.last_frame_group0_binds, 0);
    assert_eq!(empty_stats.last_frame_group1_binds, 0);
    assert_eq!(empty_stats.last_frame_vb_binds, 0);
    assert_eq!(empty_stats.last_frame_ib_binds, 0);
}
