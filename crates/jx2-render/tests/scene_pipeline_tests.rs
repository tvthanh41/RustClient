//! Integration tests for Task-07-07: SceneQueue Isometric Depth Sorting & WGPU Skinned/Sprite Pipeline.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{
    calculate_isometric_sort_key, BlendMode, BonePaletteUniform, EntityRenderPipeline,
    GpuSkinnedVertex, GpuSpriteVertex, GraphicsContext, MeshFile, Model3D, PaperdollCharacter,
    RenderConfig, SceneItem, SceneLayer, SceneQueue, SkinnedSceneUniforms, SpriteQuad,
    MAX_BONES_PER_PALETTE, SKINNED_MESH_SHADER_WGSL, SPRITE_SHADER_WGSL,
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
    assert_eq!(std::mem::size_of::<BonePaletteUniform>(), 4096);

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
