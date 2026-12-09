//! Comprehensive integration tests for 3D Material (`.mtl`) & Animation (`.ani`) parsers.

use jx2_render::{
    candidate_texture_virtual_paths, extract_filename, resolve_texture_virtual_path,
    AnimationSetFile, D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags,
    MaterialTextureStage, RenderError, ANI_EOF_SENTINEL, ANI_MAGIC, MTL_MAGIC,
};
use jx2_vfs::PakArchive;
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

// ---------------------------------------------------------------------------
// Unit tests / Synthetic tests (Run in any environment without real files)
// ---------------------------------------------------------------------------

#[test]
fn test_synthetic_material_parse_success() {
    let mut data = Vec::new();
    let magic = MTL_MAGIC;
    let num_subsets = 1u32;

    // Build subset 0
    let mut subset_bytes = Vec::new();
    // Material: 68 bytes
    // diffuse [1.0, 0.5, 0.25, 1.0]
    for val in [1.0f32, 0.5, 0.25, 1.0] {
        subset_bytes.extend_from_slice(&val.to_le_bytes());
    }
    // ambient [0.2, 0.2, 0.2, 1.0]
    for val in [0.2f32, 0.2, 0.2, 1.0] {
        subset_bytes.extend_from_slice(&val.to_le_bytes());
    }
    // specular [0.0, 0.0, 0.0, 1.0]
    for val in [0.0f32, 0.0, 0.0, 1.0] {
        subset_bytes.extend_from_slice(&val.to_le_bytes());
    }
    // emissive [0.0, 0.0, 0.0, 1.0]
    for val in [0.0f32, 0.0, 0.0, 1.0] {
        subset_bytes.extend_from_slice(&val.to_le_bytes());
    }
    // power: 32.0
    subset_bytes.extend_from_slice(&32.0f32.to_le_bytes());

    // flags: TWO_SIDED | 0x0004 (legacy bit 0x0004 ignored by blend mode)
    let flags_val = MaterialSubsetFlags::TWO_SIDED | 0x0004;
    subset_bytes.extend_from_slice(&flags_val.to_le_bytes());

    // num_subset_ops = 0
    subset_bytes.extend_from_slice(&0u32.to_le_bytes());

    // num_stages = 1
    subset_bytes.extend_from_slice(&1u32.to_le_bytes());

    // stage 0:
    // blend_weight = 1.0
    subset_bytes.extend_from_slice(&1.0f32.to_le_bytes());
    // map_type: 20 bytes "*MAP_DIFFUSE\0"
    let mut map_type_buf = [0u8; 20];
    map_type_buf[..12].copy_from_slice(b"*MAP_DIFFUSE");
    subset_bytes.extend_from_slice(&map_type_buf);
    // raw_texture_path: 256 bytes "D:\\Work\\model\\Tex\\diffuse.tga\0"
    let mut path_buf = [0u8; 256];
    let path_str = b"D:\\Work\\model\\Tex\\diffuse.tga";
    path_buf[..path_str.len()].copy_from_slice(path_str);
    subset_bytes.extend_from_slice(&path_buf);
    // num_stage_ops = 0
    subset_bytes.extend_from_slice(&0u32.to_le_bytes());

    let total_len = 12 + subset_bytes.len() as u32;

    data.extend_from_slice(&magic.to_le_bytes());
    data.extend_from_slice(&total_len.to_le_bytes());
    data.extend_from_slice(&num_subsets.to_le_bytes());
    data.extend_from_slice(&subset_bytes);

    let mtl = MaterialFile::parse(&data).expect("Synthetic material parse must succeed");
    assert_eq!(mtl.subset_count(), 1);

    let subset = &mtl.subsets[0];
    assert!(subset.is_two_sided());
    assert_eq!(subset.flags.0, flags_val);
    assert!(!subset.is_lighting_enabled());
    assert!(!subset.is_additive_blend());
    assert_eq!(subset.material.diffuse, [1.0, 0.5, 0.25, 1.0]);
    assert_eq!(subset.material.power, 32.0);

    assert_eq!(subset.stages.len(), 1);
    let stage = &subset.stages[0];
    assert_eq!(stage.blend_weight, 1.0);
    assert_eq!(stage.map_type, "*MAP_DIFFUSE");
    assert_eq!(stage.raw_texture_path, r"D:\Work\model\Tex\diffuse.tga");
    assert_eq!(stage.texture_filename, "diffuse.tga");
}

#[test]
fn parse_accepts_header_larger_than_remaining_bytes() {
    let build_subset = |diffuse: [f32; 4], flags_val: u32, raw_path: &[u8]| -> Vec<u8> {
        let mut subset_bytes = Vec::new();
        for val in diffuse {
            subset_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.2f32, 0.2, 0.2, 1.0] {
            subset_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subset_bytes.extend_from_slice(&val.to_le_bytes());
        }
        for val in [0.0f32, 0.0, 0.0, 1.0] {
            subset_bytes.extend_from_slice(&val.to_le_bytes());
        }
        subset_bytes.extend_from_slice(&16.0f32.to_le_bytes());
        subset_bytes.extend_from_slice(&flags_val.to_le_bytes());
        subset_bytes.extend_from_slice(&0u32.to_le_bytes()); // num_subset_ops = 0
        subset_bytes.extend_from_slice(&1u32.to_le_bytes()); // num_stages = 1
        subset_bytes.extend_from_slice(&1.0f32.to_le_bytes()); // blend_weight
        let mut map_type_buf = [0u8; 20];
        map_type_buf[..12].copy_from_slice(b"*MAP_DIFFUSE");
        subset_bytes.extend_from_slice(&map_type_buf);
        let mut path_buf = [0u8; 256];
        path_buf[..raw_path.len()].copy_from_slice(raw_path);
        subset_bytes.extend_from_slice(&path_buf);
        subset_bytes.extend_from_slice(&0u32.to_le_bytes()); // num_stage_ops = 0
        subset_bytes
    };

    let subset0 = build_subset(
        [1.0, 0.5, 0.25, 1.0],
        MaterialSubsetFlags::TWO_SIDED,
        br"D:\Work\player\texture\coat_body.tga",
    );
    let subset1 = build_subset(
        [0.8, 0.8, 0.8, 1.0],
        MaterialSubsetFlags::ALPHA_TEST,
        br"D:\Work\player\texture\coat_trim.tga",
    );

    // Header bytes[4..8] stores an in-memory block size (4632) larger than the serialized buffer.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    bytes.extend_from_slice(&4632u32.to_le_bytes());
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&subset0);
    bytes.extend_from_slice(&subset1);
    assert!(bytes.len() < 4632);

    let mtl = MaterialFile::parse(&bytes)
        .expect("valid 2-subset .mtl with oversized header length must parse");
    assert_eq!(mtl.subsets.len(), 2);
    assert!(mtl.subsets[0].is_two_sided());
    assert_eq!(mtl.subsets[0].stages[0].texture_filename, "coat_body.tga");
    assert!(mtl.subsets[1].is_alpha_test());
    assert_eq!(mtl.subsets[1].stages[0].texture_filename, "coat_trim.tga");
}

#[test]
fn test_synthetic_animation_skeletal_and_morph() {
    let mut data = Vec::new();
    let magic = ANI_MAGIC;
    let mask = 0u32;
    let num_anims = 2u32;

    data.extend_from_slice(&magic.to_le_bytes());
    data.extend_from_slice(&mask.to_le_bytes());
    data.extend_from_slice(&num_anims.to_le_bytes());

    // Clip 0: Skeletal (anim_type = 10)
    data.extend_from_slice(&10u32.to_le_bytes());
    let mut name0 = [0u8; 30];
    name0[..5].copy_from_slice(b"stand");
    data.extend_from_slice(&name0);

    let num_bones = 2u32;
    let num_frames = 3u32;
    let interval = 100.0f32;
    data.extend_from_slice(&num_bones.to_le_bytes());
    data.extend_from_slice(&num_frames.to_le_bytes());
    data.extend_from_slice(&interval.to_le_bytes());

    // 2 bone names
    let mut b0 = [0u8; 30];
    b0[..4].copy_from_slice(b"Root");
    data.extend_from_slice(&b0);
    let mut b1 = [0u8; 30];
    b1[..4].copy_from_slice(b"Head");
    data.extend_from_slice(&b1);

    // 2 * 3 = 6 matrices (each 64 bytes)
    for bone_i in 0..2 {
        for frame_i in 0..3 {
            let mut m = [[0.0f32; 4]; 4];
            m[0][0] = 1.0;
            m[1][1] = 1.0;
            m[2][2] = 1.0;
            m[3][3] = 1.0;
            m[3][0] = bone_i as f32;
            m[3][1] = frame_i as f32;
            for row in &m {
                for val in row {
                    data.extend_from_slice(&val.to_le_bytes());
                }
            }
        }
    }

    // Clip 1: Vertex Morph (anim_type = 1)
    data.extend_from_slice(&1u32.to_le_bytes());
    let mut name1 = [0u8; 30];
    name1[..5].copy_from_slice(b"morph");
    data.extend_from_slice(&name1);
    data.extend_from_slice(&0u32.to_le_bytes()); // padding

    let num_verts = 1u32;
    let morph_frames = 2u32;
    let morph_interval = 50.0f32;
    data.extend_from_slice(&num_verts.to_le_bytes());
    data.extend_from_slice(&morph_frames.to_le_bytes());
    data.extend_from_slice(&morph_interval.to_le_bytes());
    // vertex index = 42
    data.extend_from_slice(&42u32.to_le_bytes());
    // 1 vert * 2 frames = 2 positions ([f32; 3])
    data.extend_from_slice(&0.0f32.to_le_bytes());
    data.extend_from_slice(&1.0f32.to_le_bytes());
    data.extend_from_slice(&2.0f32.to_le_bytes());
    data.extend_from_slice(&3.0f32.to_le_bytes());
    data.extend_from_slice(&4.0f32.to_le_bytes());
    data.extend_from_slice(&5.0f32.to_le_bytes());

    // EOF sentinel
    data.extend_from_slice(&ANI_EOF_SENTINEL.to_le_bytes());

    let ani_file = AnimationSetFile::parse(&data).expect("Synthetic animation parse must succeed");
    assert_eq!(ani_file.clip_count(), 2);

    let clip0 = ani_file
        .find_clip("stand")
        .expect("Clip 'stand' must exist");
    assert!(clip0.is_skeletal());
    assert_eq!(clip0.total_duration_ms(), 300.0);

    let skel = clip0.as_skeletal().expect("Must have skeletal track");
    assert_eq!(skel.bone_names, vec!["Root", "Head"]);
    assert_eq!(skel.find_bone_index("Head"), Some(1));
    assert_eq!(skel.find_bone_index("Unknown"), None);

    // Test matrix retrieval
    let m_b1_f2 = skel.get_bone_matrix(1, 2).expect("Bone 1 Frame 2 exists");
    assert_eq!(m_b1_f2[3][0], 1.0);
    assert_eq!(m_b1_f2[3][1], 2.0);
    assert_eq!(skel.get_bone_matrix(2, 0), None);

    let clip1 = ani_file
        .find_clip("morph")
        .expect("Clip 'morph' must exist");
    assert!(clip1.is_morph());
    assert_eq!(clip1.total_duration_ms(), 100.0);

    let morph = clip1.as_morph().expect("Must have morph track");
    assert_eq!(morph.vertex_indices, vec![42]);
    let pos0 = morph.get_vertex_position(0, 0).expect("Vertex 0 frame 0");
    assert_eq!(pos0, [0.0, 1.0, 2.0]);
    let pos1 = morph.get_vertex_position(0, 1).expect("Vertex 0 frame 1");
    assert_eq!(pos1, [3.0, 4.0, 5.0]);
}

#[test]
fn test_error_handling_mtl_and_ani() {
    // Too short MTL
    assert!(matches!(
        MaterialFile::parse(&[0u8; 8]),
        Err(RenderError::InvalidMtlHeader(_))
    ));

    // Bad magic MTL
    let bad_magic_mtl = [0x58, 0x58, 0x58, 0x58, 12, 0, 0, 0, 0, 0, 0, 0];
    assert!(matches!(
        MaterialFile::parse(&bad_magic_mtl),
        Err(RenderError::InvalidMtlHeader(_))
    ));

    // Fails on truncated/missing subset data (num_subsets = 1 with 0 subset bytes)
    let mut length_overflow = Vec::new();
    length_overflow.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    length_overflow.extend_from_slice(&9999u32.to_le_bytes());
    length_overflow.extend_from_slice(&1u32.to_le_bytes());
    assert!(matches!(
        MaterialFile::parse(&length_overflow),
        Err(RenderError::CorruptedMtl(_))
    ));

    // Too short ANI
    assert!(matches!(
        AnimationSetFile::parse(&[0u8; 8]),
        Err(RenderError::InvalidAniHeader(_))
    ));

    // Bad magic ANI
    let bad_magic_ani = [0x11, 0x22, 0x33, 0x44, 0, 0, 0, 0, 0, 0, 0, 0];
    assert!(matches!(
        AnimationSetFile::parse(&bad_magic_ani),
        Err(RenderError::InvalidAniHeader(_))
    ));
}

#[test]
fn test_texture_path_helpers() {
    let stage = MaterialTextureStage {
        blend_weight: 1.0,
        map_type: "*MAP_DIFFUSE".into(),
        raw_texture_path: r"D:\Work\enemy\001\Texture\mon_tex001a.tga".into(),
        texture_filename: "mon_tex001a.tga".into(),
    };

    assert_eq!(
        extract_filename(r"D:\Work\enemy\001\Texture\mon_tex001a.tga"),
        "mon_tex001a.tga"
    );
    assert_eq!(extract_filename("刀/Texture//贴图.tga"), "贴图.tga");

    let mtl_virtual_path = r"\image\enemy\001\001a.mtl";
    let candidates = candidate_texture_virtual_paths(mtl_virtual_path, &stage);
    assert_eq!(
        candidates,
        vec![
            r"\image\enemy\001\texture\mon_tex001a.tga",
            r"\image\enemy\001\mon_tex001a.tga",
            r"\image\enemy\001\tex\mon_tex001a.tga",
        ]
    );

    let default_resolved = resolve_texture_virtual_path(mtl_virtual_path, &stage);
    assert_eq!(
        default_resolved,
        r"\image\enemy\001\texture\mon_tex001a.tga"
    );
}

// ---------------------------------------------------------------------------
// Real Archive Tests (Run against D:\Games\Volam\Client-2021-Offline-Original)
// ---------------------------------------------------------------------------

#[test]
fn test_real_pak_mtl_parsing_and_texture_resolution() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = PakArchive::open(&image_pak_path).expect("image.pak must open");

    // Test 1: 001a.mtl (Enemy monster 001)
    let mtl001_entry = pak.find_entry(0x2479f669).expect("001a.mtl entry");
    let mtl001_data = pak.read_entry(mtl001_entry).expect("read 001a.mtl");
    let mtl001 = MaterialFile::parse(&mtl001_data).expect("Parse 001a.mtl");

    assert!(mtl001.subset_count() >= 1);
    let sub0 = &mtl001.subsets[0];
    assert_eq!(sub0.stages.len(), 1);
    let stage0 = &sub0.stages[0];
    assert_eq!(stage0.texture_filename, "mon_tex001a.tga");

    let resolved_001 = resolve_texture_virtual_path(r"\image\enemy\001\001a.mtl", stage0);
    assert_eq!(resolved_001, r"\image\enemy\001\texture\mon_tex001a.tga");
    assert!(
        pak.contains_file(&resolved_001),
        "Resolved texture {} must exist in image.pak",
        resolved_001
    );

    // Test 2: m2_bd_mod001a.mtl (Male body armor)
    let mtl_m2_entry = pak.find_entry(0xfe65af12).expect("m2_bd_mod001a.mtl entry");
    let mtl_m2_data = pak
        .read_entry(mtl_m2_entry)
        .expect("read m2_bd_mod001a.mtl");
    let mtl_m2 = MaterialFile::parse(&mtl_m2_data).expect("Parse m2_bd_mod001a.mtl");

    assert!(mtl_m2.subset_count() >= 1);
    let sub_m2 = &mtl_m2.subsets[0];
    assert_eq!(sub_m2.stages.len(), 1);
    let stage_m2 = &sub_m2.stages[0];
    assert_eq!(stage_m2.texture_filename, "m2_bd_tex001a.tga");

    let resolved_m2 = resolve_texture_virtual_path(r"\image\player\m2_bd_mod001a.mtl", stage_m2);
    assert_eq!(resolved_m2, r"\image\player\texture\m2_bd_tex001a.tga");
    assert!(
        pak.contains_file(&resolved_m2),
        "Resolved texture {} must exist in image.pak",
        resolved_m2
    );

    // Test 3: wea_bla_003.mtl (Weapon blade)
    let mtl_wea_entry = pak.find_entry(0x219d891f).expect("wea_bla_003.mtl entry");
    let mtl_wea_data = pak.read_entry(mtl_wea_entry).expect("read wea_bla_003.mtl");
    let mtl_wea = MaterialFile::parse(&mtl_wea_data).expect("Parse wea_bla_003.mtl");

    assert!(mtl_wea.subset_count() >= 1);
    let sub_wea = &mtl_wea.subsets[0];
    eprintln!("wea_bla_003 stages count: {}", sub_wea.stages.len());
    for (i, stage) in sub_wea.stages.iter().enumerate() {
        eprintln!(
            "  Stage {}: map_type='{}', weight={}, file='{}', raw='{}'",
            i, stage.map_type, stage.blend_weight, stage.texture_filename, stage.raw_texture_path
        );
    }
    assert_eq!(sub_wea.stages.len(), 2);
    assert_eq!(sub_wea.stages[0].texture_filename, "贴图.tga");
}

#[test]
fn test_real_pak_ani_parsing_and_bone_hierarchy() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = PakArchive::open(&image_pak_path).expect("image.pak must open");

    // Test 1: 001a.ani (Enemy monster 001)
    let ani001_entry = pak.find_entry(0x2455e528).expect("001a.ani entry");
    let ani001_data = pak.read_entry(ani001_entry).expect("read 001a.ani");
    let ani001 = AnimationSetFile::parse(&ani001_data).expect("Parse 001a.ani");

    assert_eq!(ani001.clip_count(), 2);
    let clip0 = ani001
        .find_clip("站立01")
        .expect("Clip '站立01' must exist");
    assert!(clip0.is_skeletal());
    let skel0 = clip0.as_skeletal().expect("Skeletal track");
    assert_eq!(skel0.bone_names.len(), 4);
    assert_eq!(skel0.num_frames, 2);
    assert_eq!(skel0.frame_interval, 160.0);
    assert_eq!(skel0.total_duration_ms(), 320.0);

    // Verify matrix reads
    let m0_0 = skel0.get_bone_matrix(0, 0).expect("Bone 0 frame 0");
    let m0_1 = skel0.get_bone_matrix(0, 1).expect("Bone 0 frame 1");
    assert_eq!(m0_0[3][3], 1.0);
    assert_eq!(m0_1[3][3], 1.0);

    let clip1 = ani001
        .find_clip("被击01")
        .expect("Clip '被击01' must exist");
    assert!(clip1.is_skeletal());
    let skel1 = clip1.as_skeletal().expect("Skeletal track");
    assert_eq!(skel1.num_frames, 7);

    // Test 2: 002a.ani (Complex skeletal animation with 85 bones)
    let ani002_entry = pak.find_entry(0x6ef5ac3c).expect("002a.ani entry");
    let ani002_data = pak.read_entry(ani002_entry).expect("read 002a.ani");
    let ani002 = AnimationSetFile::parse(&ani002_data).expect("Parse 002a.ani");

    assert_eq!(ani002.clip_count(), 6);
    let clip_atk0 = ani002.find_clip("攻击00").expect("Clip '攻击00'");
    let skel_atk0 = clip_atk0.as_skeletal().expect("Skeletal track");
    assert_eq!(skel_atk0.bone_names.len(), 85);
    assert_eq!(skel_atk0.num_frames, 9);

    // Test 3: 空手普通站立.ani (Player unarmed idle stance, 53 bones, 19 frames)
    let ani_std_entry = pak.find_entry(0x266de36d).expect("空手普通站立.ani entry");
    let ani_std_data = pak
        .read_entry(ani_std_entry)
        .expect("read 空手普通站立.ani");
    let ani_std = AnimationSetFile::parse(&ani_std_data).expect("Parse 空手普通站立.ani");

    assert_eq!(ani_std.clip_count(), 1);
    let clip_std = ani_std
        .find_clip("空手普通站立")
        .expect("Clip '空手普通站立'");
    let skel_std = clip_std.as_skeletal().expect("Skeletal track");
    assert_eq!(skel_std.bone_names.len(), 53);
    assert_eq!(skel_std.num_frames, 19);
    assert_eq!(skel_std.frame_interval, 160.0);
}

#[test]
fn primary_texture_stage_prefers_diffuse_then_opacity_then_first() {
    let stage = |map_type: &str, filename: &str| MaterialTextureStage {
        blend_weight: 1.0,
        map_type: map_type.to_string(),
        raw_texture_path: String::new(),
        texture_filename: filename.to_string(),
    };
    let subset_with = |stages| MaterialSubset {
        material: D3dMaterial::default(),
        flags: MaterialSubsetFlags(0),
        stages,
    };

    let both = subset_with(vec![
        stage("*MAP_OPACITY", "a.tga"),
        stage("*MAP_DIFFUSE", "b.tga"),
    ]);
    assert_eq!(
        both.primary_texture_stage()
            .map(|s| s.texture_filename.as_str()),
        Some("b.tga")
    );

    let opacity_only = subset_with(vec![stage("*MAP_OPACITY", "a.tga")]);
    assert_eq!(
        opacity_only
            .primary_texture_stage()
            .map(|s| s.texture_filename.as_str()),
        Some("a.tga")
    );

    let bump_only = subset_with(vec![stage("*MAP_BUMP", "c.tga")]);
    assert_eq!(
        bump_only
            .primary_texture_stage()
            .map(|s| s.texture_filename.as_str()),
        Some("c.tga")
    );

    let empty = subset_with(Vec::new());
    assert!(empty.primary_texture_stage().is_none());
}
