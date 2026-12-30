use super::*;
use crate::coords::{IsometricCamera, WorldMpsCoord};

#[test]
fn test_gpu_struct_alignments_and_sizes() {
    // GpuSpriteVertex: 2x f32 + 2x f32 + 4x f32 + 1x f32 = 9 floats = 36 bytes
    assert_eq!(std::mem::size_of::<GpuSpriteVertex>(), 36);
    // GpuSkinnedVertex: 3x f32 + 3x f32 + 2x f32 + 4x u32 + 4x f32 = 16 elements = 64 bytes
    assert_eq!(std::mem::size_of::<GpuSkinnedVertex>(), 64);

    // SkinnedSceneUniforms: 16 + 4 + 4 + 4 floats = 28 floats = 112 bytes
    assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>(), 112);
    assert_eq!(std::mem::size_of::<SkinnedSceneUniforms>() % 16, 0);

    // ModelUniforms: 16 + 4 floats + 4 u32 = 24 words = 96 bytes
    assert_eq!(std::mem::size_of::<ModelUniforms>(), 96);
    assert_eq!(std::mem::size_of::<ModelUniforms>() % 16, 0);

    // Validate bytemuck cast_slice and bytes_of operations
    let vertex = GpuSkinnedVertex::new(
        [1.0, 2.0, 3.0],
        [0.0, 1.0, 0.0],
        [0.5, 0.5],
        [0, 1, 2, 3],
        [0.7, 0.3, 0.0, 0.0],
    );
    let bytes: &[u8] = bytemuck::bytes_of(&vertex);
    assert_eq!(bytes.len(), 64);

    let scene_uniform = SkinnedSceneUniforms::default();
    let scene_bytes: &[u8] = bytemuck::bytes_of(&scene_uniform);
    assert_eq!(scene_bytes.len(), 112);
}

#[test]
fn test_mesh_vertex_conversion_to_gpu() {
    let mv = MeshVertex {
        position: [10.0, 20.0, 30.0],
        normal: [0.0, 1.0, 0.0],
        uv: [0.25, 0.75],
        bone_indices: [2, 5, 8, 12],
        bone_weights: [0.5, 0.3, 0.15, 0.05],
    };

    let gv = GpuSkinnedVertex::from_mesh_vertex(&mv);
    assert_eq!(gv.pos, [10.0, 20.0, 30.0]);
    assert_eq!(gv.normal, [0.0, 1.0, 0.0]);
    assert_eq!(gv.uv, [0.25, 0.75]);
    assert_eq!(gv.bone_indices, [2, 5, 8, 12]);
    assert_eq!(gv.bone_weights, [0.5, 0.3, 0.15, 0.05]);
}

#[test]
fn test_model_uniforms_default_is_identity_zero_bones() {
    let model = ModelUniforms::default();
    assert_eq!(model.world_transform, MAT4_IDENTITY);
    assert_eq!(model.tint_color, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(model.bone_offset, 0);
    assert_eq!(model.bone_count, 0);
}

#[test]
fn test_isometric_view_proj_matches_world_to_screen() {
    let mut camera = IsometricCamera::new(800, 600);
    camera.look_at(5000, 6000, Some(6000));

    let view_proj = camera.build_isometric_view_proj(50000.0);

    let test_points = [
        (5000, 6000, 0),
        (5200, 6300, 50),
        (4800, 5700, -20),
        (5000, 6000, 100),
        (4500, 6500, 0),
    ];

    let w = camera.viewport_width as f32;
    let h = camera.viewport_height as f32;

    for (x, y, z) in test_points {
        let mps = WorldMpsCoord::new(x, y, z);
        let expected_screen = camera.world_to_screen(mps);

        // Compute WGSL column-major matrix multiplication:
        // clip = view_proj * vec4(x, y, z, 1.0)
        let fx = x as f32;
        let fy = y as f32;
        let fz = z as f32;

        let clip_x =
            view_proj[0][0] * fx + view_proj[1][0] * fy + view_proj[2][0] * fz + view_proj[3][0];
        let clip_y =
            view_proj[0][1] * fx + view_proj[1][1] * fy + view_proj[2][1] * fz + view_proj[3][1];
        let clip_z =
            view_proj[0][2] * fx + view_proj[1][2] * fy + view_proj[2][2] * fz + view_proj[3][2];
        let expected_depth_z = camera.project_isometric_depth(fy, fz, 50000.0);
        assert!(
            (clip_z - expected_depth_z).abs() < 1e-6,
            "Clip Z mismatch at ({}, {}, {}): matrix={} vs project_isometric_depth={}",
            x,
            y,
            z,
            clip_z,
            expected_depth_z
        );

        // Convert NDC [-1, 1] to screen pixel space
        let screen_x = (clip_x + 1.0) * 0.5 * w;
        let screen_y = (1.0 - clip_y) * 0.5 * h;

        assert!(
            (screen_x - expected_screen.x).abs() < 0.05,
            "Screen X mismatch at ({}, {}, {}): matrix={} vs camera={}",
            x,
            y,
            z,
            screen_x,
            expected_screen.x
        );
        // Elevation uses discrete integer bit shift `0.5 * ((z * 887) >> 9)` on CPU
        // while GPU matrix performs continuous floating-point evaluation `z * Z_ELEVATION_SCREEN_FACTOR` (`887.0 / 1024.0`).
        // The maximum sub-pixel truncation difference is 0.5 * (511 / 512) * scale < 1.0 pixel.
        assert!(
            (screen_y - expected_screen.y).abs() < 1.0,
            "Screen Y mismatch at ({}, {}, {}): matrix={} vs camera={}",
            x,
            y,
            z,
            screen_y,
            expected_screen.y
        );
    }
}

#[test]
fn push_subset_draws_honors_alpha_blend_override_over_opaque_material() {
    use crate::material::{D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags};
    use crate::mesh::{MeshId, MeshSubset, MeshVertex};

    let mesh = MeshFile {
        id: MeshId(1),
        vertices: vec![
            MeshVertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 1.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
        ],
        indices: vec![0, 1, 2],
        subsets: vec![MeshSubset {
            material_id: 0,
            index_start: 0,
            index_count: 3,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    };
    let material = MaterialFile {
        subsets: vec![MaterialSubset {
            material: D3dMaterial::default(),
            flags: MaterialSubsetFlags(0),
            stages: Vec::new(),
        }],
    };
    let ctx = match crate::GraphicsContext::new_headless(32, 32, crate::RenderConfig::default()) {
        Ok(c) => c,
        Err(_) => return,
    };
    let tex_cache = EntityTextureCache::new(ctx.device(), ctx.queue());
    let mut out = Vec::new();
    let (_start, _end) = EntityRenderPipeline::push_subset_draws(
        &mut out,
        &tex_cache,
        SubsetDrawInputs {
            mesh: &mesh,
            material: Some(&material),
            subset_texture_hashes: &[None],
            fallback_hash: None,
            fallback_blend: BlendMode::AlphaBlend,
            model_offset: 0,
            wrap_mode: TextureWrapMode::Repeat,
        },
    );
    drop(ctx);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].blend_mode, BlendMode::AlphaBlend);
}
