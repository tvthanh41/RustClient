//! Comprehensive integration and unit tests for 3D Entity Model (`Model3D`),
//! Paperdoll assembly, bone hierarchy evaluation, and socket attachments.

use std::path::Path;
use std::sync::Arc;

use jx2_render::{
    derive_local_bind_matrices, hash_gbk_path, mat4_invert, mat4_mul, AnimationClip,
    AnimationSetFile, AnimationTrackData, MeshBone, MeshFile, MeshSocket, MeshSubset, MeshVertex,
    Model3D, PaperdollCharacter, PoseEvalScratch, SkeletalPose, SkeletalTrack, VertexMorphTrack,
    MAT4_IDENTITY,
};
use jx2_vfs::PakArchive;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

// ---------------------------------------------------------------------------
// Unit tests / Synthetic tests (Run in any environment without real files)
// ---------------------------------------------------------------------------

fn make_synthetic_mesh(num_bones: usize, has_sockets: bool) -> MeshFile {
    let mut bones = Vec::with_capacity(num_bones);
    for i in 0..num_bones {
        let mut base = MAT4_IDENTITY;
        base[3][0] = i as f32 * 10.0;
        let mut offset = MAT4_IDENTITY;
        offset[3][0] = -(i as f32 * 10.0);

        bones.push(MeshBone {
            name: format!("Bone_{}", i),
            parent_name: if i > 0 {
                format!("Bone_{}", i - 1)
            } else {
                String::new()
            },
            parent_index: if i > 0 { Some(i - 1) } else { None },
            kind: jx2_render::BoneKind::Standard,
            local_bind_matrix: base,
            offset_matrix: offset,
        });
    }

    let mut sockets = Vec::new();
    if has_sockets && num_bones > 0 {
        let mut local_socket = MAT4_IDENTITY;
        local_socket[3][1] = 5.0; // Y offset 5.0
        sockets.push(MeshSocket {
            name: "S_HR".to_string(),
            parent_bone_name: "Bone_0".to_string(),
            parent_bone_index: Some(0),
            local_matrix: local_socket,
        });
    }

    MeshFile {
        id: jx2_render::MeshId::next(),
        vertices: vec![MeshVertex::default()],
        indices: vec![0, 0, 0],
        subsets: vec![MeshSubset {
            index_start: 0,
            index_count: 3,
            material_id: 0,
        }],
        bones,
        sockets,
        max_blend_weights_per_vertex: if num_bones > 0 { 1 } else { 0 },
    }
}

fn make_synthetic_anim_set(num_bones: usize, num_frames: u32, interval: f32) -> AnimationSetFile {
    let bone_names: Vec<String> = (0..num_bones).map(|i| format!("Bone_{}", i)).collect();
    let total_matrices = num_bones * (num_frames as usize);
    let mut matrices = Vec::with_capacity(total_matrices);

    // Frame matrices: bone i at frame f
    for i in 0..num_bones {
        for f in 0..num_frames {
            let mut m = MAT4_IDENTITY;
            m[3][0] = (i as f32 * 10.0) + (f as f32); // translation changes with frame
            matrices.push(m);
        }
    }

    AnimationSetFile {
        mask: 0,
        clips: vec![AnimationClip {
            name: "stand".to_string(),
            anim_type: 10,
            track: AnimationTrackData::Skeletal(SkeletalTrack {
                bone_names,
                num_frames,
                frame_interval: interval,
                matrices,
            }),
        }],
    }
}

#[test]
fn test_synthetic_model_pose_evaluation_and_interpolation() {
    let mesh = Arc::new(make_synthetic_mesh(2, true));
    let anim_set = Arc::new(make_synthetic_anim_set(2, 3, 100.0));

    let mut model = Model3D::new(mesh, None, Some(anim_set));
    assert!(model.set_clip("stand"));

    // At t = 0.0ms (frame 0)
    // Bone 0: offset.x = 0, anim.x = 0 -> final.x = 0.0
    // Bone 1: offset.x = -10, anim.x = 10 -> final.x = 0.0
    let pose0 = model.evaluate_pose();
    assert_eq!(pose0.bone_palette[0][3][0], 0.0);
    assert_eq!(pose0.bone_palette[1][3][0], 0.0);

    // Socket S_HR: local.y = 5.0, parent bone 0 anim.x = 0 -> socket pos = [0.0, 5.0, 0.0]
    assert_eq!(pose0.socket_matrices[0][3][0], 0.0);
    assert_eq!(pose0.socket_matrices[0][3][1], 5.0);

    // Advance to t = 50.0ms (halfway between frame 0 and frame 1)
    model.update(50.0);
    let pose_half = model.evaluate_pose();
    // At frame 0: anim.x = 0. At frame 1: anim.x = 1. LERP at 0.5 = 0.5.
    // Bone 0 final.x = offset.x(0) + anim.x(0.5) = 0.5
    assert!((pose_half.bone_palette[0][3][0] - 0.5).abs() < 1e-4);
    assert!((pose_half.socket_matrices[0][3][0] - 0.5).abs() < 1e-4);

    // Advance to t = 100.0ms (exactly frame 1)
    model.update(50.0);
    let pose1 = model.evaluate_pose();
    assert!((pose1.bone_palette[0][3][0] - 1.0).abs() < 1e-4);
}

#[test]
fn test_synthetic_vertex_morph_interpolation() {
    let mesh = Arc::new(make_synthetic_mesh(0, false));
    let morph_track = VertexMorphTrack {
        vertex_indices: vec![0, 1],
        num_frames: 2,
        frame_interval: 100.0,
        positions: vec![
            [0.0, 0.0, 0.0],  // v0 f0
            [10.0, 0.0, 0.0], // v0 f1
            [0.0, 5.0, 0.0],  // v1 f0
            [0.0, 15.0, 0.0], // v1 f1
        ],
    };

    let anim_set = Arc::new(AnimationSetFile {
        mask: 0,
        clips: vec![AnimationClip {
            name: "morph_clip".to_string(),
            anim_type: 1,
            track: AnimationTrackData::VertexMorph(morph_track),
        }],
    });

    let mut model = Model3D::new(mesh, None, Some(anim_set));
    assert!(model.set_clip("morph_clip"));

    // t = 0
    let morph0 = model.evaluate_morph_positions().unwrap();
    assert_eq!(morph0[0], [0.0, 0.0, 0.0]);
    assert_eq!(morph0[1], [0.0, 5.0, 0.0]);

    // t = 50ms (LERP 0.5)
    model.update(50.0);
    let morph_half = model.evaluate_morph_positions().unwrap();
    assert!((morph_half[0][0] - 5.0).abs() < 1e-4);
    assert!((morph_half[1][1] - 10.0).abs() < 1e-4);
}

#[test]
fn test_synthetic_paperdoll_and_socket_attachment() {
    let body_mesh = Arc::new(make_synthetic_mesh(2, true)); // has S_HR socket
    let weapon_mesh = Arc::new(make_synthetic_mesh(1, false));

    let body_model = Model3D::new(body_mesh, None, None);
    let weapon_model = Model3D::new(weapon_mesh, None, None);

    let mut character = PaperdollCharacter::new();
    character.body = Some(body_model);
    character.right_weapon = Some(weapon_model);

    // Set character root world transform to offset X by 100.0
    let mut world = MAT4_IDENTITY;
    world[3][0] = 100.0;
    character.set_world_transform(world);

    character.update(0.0);

    // S_HR socket on body has local_matrix[3][1] = 5.0
    // Combined with character world transform (X = 100.0):
    // Weapon world matrix should have X = 100.0, Y = 5.0
    let weapon = character.right_weapon.as_ref().unwrap();
    assert_eq!(weapon.world_transform[3][0], 100.0);
    assert_eq!(weapon.world_transform[3][1], 5.0);

    let render_models = character.get_render_models();
    assert_eq!(render_models.len(), 2);
}

#[test]
fn unmapped_child_follows_mapped_parent() {
    let mesh = Arc::new(make_synthetic_mesh(2, false));
    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    let mut parent_anim = MAT4_IDENTITY;
    parent_anim[3][0] = 10.0;
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        skel.matrices[0] = parent_anim;
    }

    let mut model = Model3D::new(mesh.clone(), None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));

    let pose = model.evaluate_pose();
    let child = &mesh.bones[1];
    let expected_child = mat4_mul(
        &child.offset_matrix,
        &mat4_mul(&child.local_bind_matrix, &parent_anim),
    );

    assert_ne!(pose.bone_palette[1], MAT4_IDENTITY);
    assert_eq!(pose.bone_palette[1], expected_child);
}

#[test]
fn unmapped_grandchild_chain_follows_nearest_animated_ancestor() {
    let mesh = Arc::new(make_synthetic_mesh(3, false));
    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    let mut root_anim = MAT4_IDENTITY;
    root_anim[3][0] = 10.0;
    root_anim[3][1] = 5.0;
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        skel.matrices[0] = root_anim;
    }

    let mut model = Model3D::new(mesh.clone(), None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));

    let pose = model.evaluate_pose();
    let child = &mesh.bones[1];
    let grandchild = &mesh.bones[2];
    let child_anim = mat4_mul(&child.local_bind_matrix, &root_anim);
    let grandchild_anim = mat4_mul(&grandchild.local_bind_matrix, &child_anim);
    let expected_child = mat4_mul(&child.offset_matrix, &child_anim);
    let expected_grandchild = mat4_mul(&grandchild.offset_matrix, &grandchild_anim);

    assert_eq!(pose.bone_palette[1], expected_child);
    assert_ne!(pose.bone_palette[2], MAT4_IDENTITY);
    assert_eq!(pose.bone_palette[2], expected_grandchild);
}

#[test]
fn unmapped_root_chain_stays_identity() {
    let mut mesh = make_synthetic_mesh(2, false);
    // Use realistic local local_bind_matrix vs. model-space offset_matrix so offset * base != identity.
    mesh.bones[0].local_bind_matrix[3][0] = 5.0;
    mesh.bones[0].offset_matrix[3][0] = -5.0;
    mesh.bones[1].local_bind_matrix[3][0] = 10.0;
    mesh.bones[1].offset_matrix[3][0] = -15.0;

    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        skel.bone_names[0] = "OtherBone".to_string();
    }

    let mut model = Model3D::new(Arc::new(mesh), None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));

    let pose = model.evaluate_pose();
    assert_eq!(pose.bone_palette[0], MAT4_IDENTITY);
    assert_eq!(pose.bone_palette[1], MAT4_IDENTITY);
}

#[test]
fn cyclic_parent_indices_do_not_hang() {
    let mut mesh = make_synthetic_mesh(2, false);
    mesh.bones[0].parent_index = Some(1);
    mesh.bones[1].parent_index = Some(0);

    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        skel.bone_names[0] = "OtherBone".to_string();
    }

    let mut model = Model3D::new(Arc::new(mesh), None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));

    let pose = model.evaluate_pose();
    assert_eq!(pose.bone_palette[0], MAT4_IDENTITY);
    assert_eq!(pose.bone_palette[1], MAT4_IDENTITY);
}

// ---------------------------------------------------------------------------
// Real Archive Tests (Run against D:\Games\Volam\Client-2021-Offline-Original)
// ---------------------------------------------------------------------------

#[test]
fn test_real_client_npc_001_pose_evaluation() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = PakArchive::open(&image_pak_path).expect("Open image.pak");

    // Load 001.mesh (Wood dummy)
    let mesh_entry = pak.find_entry(0x85d16de6).expect("001.mesh entry");
    let mesh_data = pak.read_entry(mesh_entry).expect("read 001.mesh");
    let mesh = Arc::new(MeshFile::parse(&mesh_data).expect("parse 001.mesh"));

    // Load 001a.ani
    let ani_entry = pak.find_entry(0x2455e528).expect("001a.ani entry");
    let ani_data = pak.read_entry(ani_entry).expect("read 001a.ani");
    let ani = Arc::new(AnimationSetFile::parse(&ani_data).expect("parse 001a.ani"));

    let mut model = Model3D::new(mesh.clone(), None, Some(ani));
    assert!(model.set_clip("站立01"));

    // Evaluate pose at t = 0
    let pose0 = model.evaluate_pose();
    assert_eq!(pose0.bone_palette.len(), 4);

    // Frame 0 of idle animation is bind pose -> M_offset * M_anim = Identity
    for (i, m) in pose0.bone_palette.iter().enumerate() {
        assert!(
            (m[0][0] - 1.0).abs() < 1e-2,
            "Bone {} diag[0] must be ~1.0",
            i
        );
        assert!(
            (m[1][1] - 1.0).abs() < 1e-2,
            "Bone {} diag[1] must be ~1.0",
            i
        );
        assert!(
            (m[2][2] - 1.0).abs() < 1e-2,
            "Bone {} diag[2] must be ~1.0",
            i
        );
        assert!(
            (m[3][3] - 1.0).abs() < 1e-2,
            "Bone {} diag[3] must be ~1.0",
            i
        );
        assert!(
            m[3][0].abs() < 1e-2 && m[3][1].abs() < 1e-2 && m[3][2].abs() < 1e-2,
            "Bone {} translation must be ~0.0",
            i
        );
    }

    // Switch clip to "被击01" (Hurt, 7 frames, interval 92.85ms)
    assert!(model.set_clip("被击01"));
    model.update(50.0);
    let pose_hurt = model.evaluate_pose();
    assert_eq!(pose_hurt.bone_palette.len(), 4);
    for m in &pose_hurt.bone_palette {
        for row in m {
            for val in row {
                assert!(!val.is_nan(), "Pose matrix must not contain NaN");
            }
        }
    }
}

#[test]
fn test_real_client_player_paperdoll_and_weapon_socket_assembly() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = PakArchive::open(&image_pak_path).expect("Open image.pak");

    // 1. Load Head, Body, Leg meshes
    let hd_mesh_entry = pak.find_entry(0xab628489).expect("m2_hd_mod001.mesh");
    let hd_mesh = Arc::new(MeshFile::parse(&pak.read_entry(hd_mesh_entry).unwrap()).unwrap());

    let bd_mesh_entry = pak.find_entry(0x7b802fbd).expect("m2_bd_mod001.mesh");
    let bd_mesh = Arc::new(MeshFile::parse(&pak.read_entry(bd_mesh_entry).unwrap()).unwrap());

    let le_mesh_entry = pak
        .find_entry(0xe63fcd20)
        .or_else(|| {
            // Check m2_le_mod001.mesh by GBK hash
            let hash = jx2_render::hash_gbk_path(r"\image\player\m2_le_mod001.mesh");
            pak.find_entry(hash)
        })
        .expect("m2_le_mod001.mesh");
    let le_mesh = Arc::new(MeshFile::parse(&pak.read_entry(le_mesh_entry).unwrap()).unwrap());

    // 2. Load Weapon mesh (wea_bla_003.mesh)
    let wea_mesh_entry = pak.find_entry(0x83e936a6).expect("wea_bla_003.mesh");
    let wea_mesh = Arc::new(MeshFile::parse(&pak.read_entry(wea_mesh_entry).unwrap()).unwrap());

    // 3. Load Animation (单手类普通站立.ani)
    let ani_entry = pak.find_entry(0xe2a6dae8).expect("单手类普通站立.ani");
    let ani = Arc::new(AnimationSetFile::parse(&pak.read_entry(ani_entry).unwrap()).unwrap());
    let clip_name = ani.clips.first().map(|c| c.name.clone()).unwrap();

    // 4. Assemble Paperdoll
    let mut character = PaperdollCharacter::new();

    let mut hd_model = Model3D::new(hd_mesh, None, Some(ani.clone()));
    hd_model.set_clip(&clip_name);
    character.head = Some(hd_model);

    let mut bd_model = Model3D::new(bd_mesh, None, Some(ani.clone()));
    bd_model.set_clip(&clip_name);
    character.body = Some(bd_model);

    let mut le_model = Model3D::new(le_mesh, None, Some(ani.clone()));
    le_model.set_clip(&clip_name);
    character.leg = Some(le_model);

    let wea_model = Model3D::new(wea_mesh, None, None);
    character.right_weapon = Some(wea_model);

    // 5. Update animation by 100ms
    character.update(100.0);

    // 6. Verify Body has S_HR socket and Right Weapon got attached with valid world matrix
    let body = character.body.as_ref().unwrap();
    let socket_hr_world = body
        .get_socket_world_matrix("S_HR")
        .expect("S_HR socket exists");

    let right_weapon = character.right_weapon.as_ref().unwrap();
    assert_eq!(
        right_weapon.world_transform, socket_hr_world,
        "Right weapon world transform must match body S_HR socket"
    );

    // Verify no NaNs in weapon world matrix
    for row in &right_weapon.world_transform {
        for val in row {
            assert!(!val.is_nan(), "Weapon matrix must not be NaN");
        }
    }

    // Check render parts list: Head, Body, Leg, Weapon = 4 models
    let render_models = character.get_render_models();
    assert_eq!(render_models.len(), 4);
}

#[test]
fn unmapped_bone_pose_ignores_m2_and_follows_parent() {
    let mut mesh = make_synthetic_mesh(2, false);
    mesh.bones[0].offset_matrix[3][0] = 0.0;
    mesh.bones[1].offset_matrix[3][0] = -10.0;
    derive_local_bind_matrices(&mut mesh.bones);

    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        skel.matrices[0] = MAT4_IDENTITY;
        skel.matrices[0][3][0] = 7.0;
    }

    let mut model = Model3D::new(Arc::new(mesh), None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));
    let pose = model.evaluate_pose();

    for r in 0..4 {
        for c in 0..4 {
            assert!(
                (pose.bone_palette[1][r][c] - pose.bone_palette[0][r][c]).abs() < 1e-4,
                "bone_palette[1][{r}][{c}] ({}) != bone_palette[0][{r}][{c}] ({})",
                pose.bone_palette[1][r][c],
                pose.bone_palette[0][r][c]
            );
        }
    }
}

#[test]
fn socket_matrix_drops_parent_scale() {
    let mesh = Arc::new(make_synthetic_mesh(1, true));
    let mut anim_set = make_synthetic_anim_set(1, 1, 100.0);
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        let mut m = MAT4_IDENTITY;
        m[0][0] = 2.54;
        m[1][1] = 2.54;
        m[2][2] = 2.54;
        m[3] = [10.0, 20.0, 30.0, 1.0];
        skel.matrices[0] = m;
    }

    let mut model = Model3D::new(mesh, None, Some(Arc::new(anim_set)));
    assert!(model.set_clip("stand"));
    let pose = model.evaluate_pose();
    let sock = pose.socket_matrices[0];

    for (r, row) in sock.iter().take(3).enumerate() {
        let len = (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt();
        assert!(
            (len - 1.0).abs() < 1e-4,
            "socket row {r} length {len} should be ~1.0"
        );
    }
    let expected_t = [10.0, 25.0, 30.0, 1.0];
    for c in 0..4 {
        assert!(
            (sock[3][c] - expected_t[c]).abs() < 1e-4,
            "socket_matrices[0][3][{c}] = {}, expected {}",
            sock[3][c],
            expected_t[c]
        );
    }
}

#[test]
fn real_pak_fl_bone01_displacement_is_small() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real_pak_fl_bone01_displacement_is_small: client folder not found");
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = PakArchive::open(&image_pak_path).expect("Open image.pak");

    let mesh_entry = pak
        .find_entry(hash_gbk_path(r"\image\player\f1_hd_mod001.mesh"))
        .expect("f1_hd_mod001.mesh must exist in image.pak");
    let mesh_data = pak.read_entry(mesh_entry).expect("read f1_hd_mod001.mesh");
    let mesh = Arc::new(MeshFile::parse(&mesh_data).expect("parse f1_hd_mod001.mesh"));

    let ani_entry = pak
        .find_entry(0x266de36d)
        .expect("ani entry 0x266de36d must exist");
    let ani_data = pak.read_entry(ani_entry).expect("read ani");
    let ani = Arc::new(AnimationSetFile::parse(&ani_data).expect("parse ani"));

    let fl_idx = mesh
        .bones
        .iter()
        .position(|b| b.name == "FL_Bone01")
        .expect("FL_Bone01 must exist in f1_hd_mod001.mesh");
    let bind_m = mat4_invert(&mesh.bones[fl_idx].offset_matrix)
        .expect("FL_Bone01 offset_matrix must be invertible");
    let p = [bind_m[3][0], bind_m[3][1], bind_m[3][2]];

    let mut model = Model3D::new(mesh, None, Some(ani));
    assert!(
        model.set_clip("空手普通站立"),
        "clip 空手普通站立 must exist"
    );

    let mut max_disp = 0.0f32;
    for f in 0..19 {
        model.elapsed_ms = f as f32 * 160.0;
        let pose = model.evaluate_pose();
        let m = pose.bone_palette[fl_idx];
        let moved = [
            p[0] * m[0][0] + p[1] * m[1][0] + p[2] * m[2][0] + m[3][0],
            p[0] * m[0][1] + p[1] * m[1][1] + p[2] * m[2][1] + m[3][1],
            p[0] * m[0][2] + p[1] * m[1][2] + p[2] * m[2][2] + m[3][2],
        ];
        let disp =
            ((moved[0] - p[0]).powi(2) + (moved[1] - p[1]).powi(2) + (moved[2] - p[2]).powi(2))
                .sqrt();
        max_disp = max_disp.max(disp);
    }

    assert!(
        max_disp < 100.0,
        "FL_Bone01 max displacement {max_disp} >= 100.0"
    );
}

#[test]
fn test_model3d_non_looping_clamps_and_resumes_on_set_looping() {
    let mesh = Arc::new(make_synthetic_mesh(2, false));
    // 3 frames @ 100.0ms interval => total_duration_ms = 3 * 100.0 = 300.0ms
    let anim_set = Arc::new(make_synthetic_anim_set(2, 3, 100.0));
    let mut model = Model3D::new(mesh, None, Some(anim_set));
    assert!(model.set_clip("stand"));

    model.set_looping(false);
    assert!(!model.is_looping);
    assert!(!model.is_finished);

    // Advance past total duration
    model.update(350.0);
    assert!(model.is_finished);
    assert_eq!(model.elapsed_ms, 300.0);
    let final_pose = model.evaluate_pose();
    // Frame 2 (num_frames - 1): anim.x = 2.0, offset.x = 0.0 => 2.0
    assert_eq!(final_pose.bone_palette[0][3][0], 2.0);

    // Further updates stay pinned at the final frame
    model.update(150.0);
    assert!(model.is_finished);
    assert_eq!(model.elapsed_ms, 300.0);
    assert_eq!(model.evaluate_pose().bone_palette[0][3][0], 2.0);

    // Transitioning back to looping clears is_finished and resumes advancing
    model.set_looping(true);
    assert!(model.is_looping);
    assert!(!model.is_finished);
    model.update(50.0);
    assert_eq!(model.elapsed_ms, 50.0);
    assert!((model.evaluate_pose().bone_palette[0][3][0] - 0.5).abs() < 1e-5);
}

#[test]
fn test_model3d_snap_to_end_holds_final_frame() {
    let mesh = Arc::new(make_synthetic_mesh(2, false));
    let anim_set = Arc::new(make_synthetic_anim_set(2, 3, 100.0));
    let mut model = Model3D::new(mesh, None, Some(anim_set));
    assert!(model.set_clip("stand"));

    model.snap_to_end();
    assert!(!model.is_looping);
    assert!(model.is_finished);
    assert_eq!(model.elapsed_ms, 300.0);
    assert_eq!(model.evaluate_pose().bone_palette[0][3][0], 2.0);

    model.update(100.0);
    assert_eq!(model.elapsed_ms, 300.0);
    assert_eq!(model.evaluate_pose().bone_palette[0][3][0], 2.0);
}

#[test]
fn test_paperdoll_non_looping_clamp_snap_and_resume() {
    let mesh = Arc::new(make_synthetic_mesh(2, false));
    let anim_set = Arc::new(make_synthetic_anim_set(2, 3, 100.0));

    let mut head = Model3D::new(Arc::clone(&mesh), None, Some(Arc::clone(&anim_set)));
    let mut body = Model3D::new(Arc::clone(&mesh), None, Some(Arc::clone(&anim_set)));
    let mut leg = Model3D::new(Arc::clone(&mesh), None, Some(Arc::clone(&anim_set)));
    let mut mount = Model3D::new(mesh, None, Some(anim_set));
    mount.set_clip("stand");

    head.set_clip("stand");
    body.set_clip("stand");
    leg.set_clip("stand");

    let mut pd = PaperdollCharacter::new();
    pd.head = Some(head);
    pd.body = Some(body);
    pd.leg = Some(leg);
    pd.mount = Some(mount);
    pd.set_clip("stand");

    // Non-looping playback clamps elapsed_ms and finishes all parts
    pd.set_looping(false);
    pd.update(350.0);
    assert_eq!(pd.elapsed_ms, 300.0);
    for part in [&pd.head, &pd.body, &pd.leg, &pd.mount]
        .into_iter()
        .flatten()
    {
        assert!(!part.is_looping);
        assert!(part.is_finished);
        assert_eq!(part.elapsed_ms, 300.0);
        assert_eq!(part.evaluate_pose().bone_palette[0][3][0], 2.0);
    }

    // Re-enabling looping clears part.is_finished and resumes advancing
    pd.set_looping(true);
    pd.update(50.0);
    assert!((pd.elapsed_ms - 350.0).abs() < 1e-5);
    for part in [&pd.head, &pd.body, &pd.leg, &pd.mount]
        .into_iter()
        .flatten()
    {
        assert!(part.is_looping);
        assert!(!part.is_finished);
        assert!((part.elapsed_ms - 50.0).abs() < 1e-5);
    }

    // snap_to_end() holds final frame immediately across all parts
    pd.snap_to_end();
    assert!(!pd.is_looping);
    assert_eq!(pd.elapsed_ms, 300.0);
    for part in [&pd.head, &pd.body, &pd.leg, &pd.mount]
        .into_iter()
        .flatten()
    {
        assert!(!part.is_looping);
        assert!(part.is_finished);
        assert_eq!(part.elapsed_ms, 300.0);
        assert_eq!(part.evaluate_pose().bone_palette[0][3][0], 2.0);
    }
}

#[test]
fn socket_world_matrix_from_pose_matches_get_socket_world_matrix_and_paperdoll_single_pass() {
    let mut body_mesh = make_synthetic_mesh(2, true);
    let mut left_socket = MAT4_IDENTITY;
    left_socket[3][0] = -3.0;
    left_socket[3][1] = 4.0;
    body_mesh.sockets.push(MeshSocket {
        name: "S_HL".to_string(),
        parent_bone_name: "Bone_1".to_string(),
        parent_bone_index: Some(1),
        local_matrix: left_socket,
    });
    let body_mesh = Arc::new(body_mesh);
    let anim_set = Arc::new(make_synthetic_anim_set(2, 4, 100.0));
    let weapon_mesh = Arc::new(make_synthetic_mesh(1, false));

    let mut body = Model3D::new(Arc::clone(&body_mesh), None, Some(Arc::clone(&anim_set)));
    body.set_clip("stand");
    let mut root_tf = MAT4_IDENTITY;
    root_tf[3][0] = 120.0;
    root_tf[3][1] = -45.0;
    root_tf[3][2] = 10.0;
    body.world_transform = root_tf;
    body.update(150.0);

    let pose = body.evaluate_pose();
    assert_eq!(
        body.socket_world_matrix_from_pose(&pose, "S_HR"),
        body.get_socket_world_matrix("S_HR"),
        "single-pose S_HR lookup must match get_socket_world_matrix bit-for-bit"
    );
    assert_eq!(
        body.socket_world_matrix_from_pose(&pose, "s_hl"),
        body.get_socket_world_matrix("S_HL"),
        "single-pose case-insensitive S_HL lookup must match get_socket_world_matrix bit-for-bit"
    );
    assert_eq!(
        body.socket_world_matrix_from_pose(&pose, "nonexistent"),
        None
    );

    // PaperdollCharacter::advance_time advances elapsed_ms without touching weapon transforms,
    // while PaperdollCharacter::update synchronizes both weapons from the single body pose.
    let mut pd = PaperdollCharacter::new();
    pd.body = Some(Model3D::new(body_mesh, None, Some(anim_set)));
    pd.right_weapon = Some(Model3D::new(Arc::clone(&weapon_mesh), None, None));
    pd.left_weapon = Some(Model3D::new(weapon_mesh, None, None));
    pd.set_clip("stand");
    pd.set_world_transform(root_tf);

    pd.advance_time(150.0);
    assert_eq!(pd.elapsed_ms, 150.0);
    assert_eq!(pd.body.as_ref().unwrap().elapsed_ms, 150.0);
    assert_eq!(
        pd.right_weapon.as_ref().unwrap().world_transform,
        MAT4_IDENTITY
    );

    pd.update(0.0);
    let pd_body = pd.body.as_ref().unwrap();
    let expected_hr = pd_body.get_socket_world_matrix("S_HR").unwrap();
    let expected_hl = pd_body.get_socket_world_matrix("S_HL").unwrap();
    assert_eq!(
        pd.right_weapon.as_ref().unwrap().world_transform,
        expected_hr
    );
    assert_eq!(
        pd.left_weapon.as_ref().unwrap().world_transform,
        expected_hl
    );
}

#[test]
fn evaluate_pose_into_matches_owned_and_reuses_buffers() {
    // 1. Animated 3-bone mesh with mapped parent, unmapped child, and 2 sockets.
    let mut mesh = make_synthetic_mesh(3, true);
    let mut left_socket = MAT4_IDENTITY;
    left_socket[3][0] = -4.0;
    left_socket[3][2] = 2.0;
    mesh.sockets.push(MeshSocket {
        name: "S_HL".to_string(),
        parent_bone_name: "Bone_2".to_string(),
        parent_bone_index: Some(2),
        local_matrix: left_socket,
    });
    let mesh = Arc::new(mesh);

    // Only Bone_0 and Bone_1 have tracks; Bone_2 resolves via parent chain.
    let mut anim_set = make_synthetic_anim_set(2, 3, 100.0);
    if let AnimationTrackData::Skeletal(ref mut skel) = anim_set.clips[0].track {
        // Scale parent bone 0 on frame 1 to verify socket scale stripping parity.
        skel.matrices[1][0][0] = 2.0;
        skel.matrices[1][1][1] = 2.0;
        skel.matrices[1][2][2] = 2.0;
    }
    let anim_set = Arc::new(anim_set);
    let clip = anim_set.clips[0].clone();

    let mut model = Model3D::new(Arc::clone(&mesh), None, Some(Arc::clone(&anim_set)));
    let mut scratch = PoseEvalScratch::default();
    let mut out = SkeletalPose::default();

    // Calling evaluate_pose_into before set_clip (unbound bone_map) still resolves tracks by name.
    model.evaluate_pose_into(&clip, 50.0, true, &mut scratch, &mut out);
    assert!(model.set_clip("stand"));
    model.elapsed_ms = 50.0;
    model.is_looping = true;
    let expected_stand_50 = model.evaluate_pose();
    assert_eq!(out, expected_stand_50);
    assert_ne!(out.bone_palette, vec![MAT4_IDENTITY; 3]);

    // Bound active clip (pointer-equal to get_active_clip) uses fast bone_map path and matches.
    let active_clip = model.get_active_clip().unwrap();
    model.evaluate_pose_into(active_clip, 50.0, true, &mut scratch, &mut out);
    assert_eq!(out, expected_stand_50);

    let bone_cap = out.bone_palette.capacity();
    let socket_cap = out.socket_matrices.capacity();
    let bone_ptr = out.bone_palette.as_ptr();
    let socket_ptr = out.socket_matrices.as_ptr();
    assert!(bone_cap >= 3);
    assert!(socket_cap >= 2);

    // Passing a different clip with reordered bone_names falls back to name lookup instead of stale bone_map.
    let mut m_b1 = MAT4_IDENTITY;
    m_b1[3] = [10.0, 20.0, 30.0, 1.0];
    let mut m_b0 = MAT4_IDENTITY;
    m_b0[3] = [1.0, 2.0, 3.0, 1.0];
    let reordered_clip = AnimationClip {
        name: "reordered".to_string(),
        anim_type: 10,
        track: AnimationTrackData::Skeletal(SkeletalTrack {
            bone_names: vec!["Bone_1".to_string(), "Bone_0".to_string()],
            num_frames: 1,
            frame_interval: 100.0,
            matrices: vec![m_b1, m_b0],
        }),
    };
    let mut ref_model = Model3D::new(
        Arc::clone(&mesh),
        None,
        Some(Arc::new(AnimationSetFile {
            mask: 0,
            clips: vec![reordered_clip.clone()],
        })),
    );
    assert!(ref_model.set_clip("reordered"));
    let expected_reordered = ref_model.evaluate_pose();
    model.evaluate_pose_into(&reordered_clip, 0.0, true, &mut scratch, &mut out);
    assert_eq!(out, expected_reordered);
    assert_eq!(out.bone_palette.capacity(), bone_cap);
    assert_eq!(out.socket_matrices.capacity(), socket_cap);
    assert_eq!(out.bone_palette.as_ptr(), bone_ptr);
    assert_eq!(out.socket_matrices.as_ptr(), socket_ptr);

    // Subsequent animated calls (looping and non-looping clamped) match owned output without realloc.
    for &(time_ms, looping) in &[(0.0, true), (150.0, true), (500.0, false)] {
        model.elapsed_ms = time_ms;
        model.is_looping = looping;
        model.evaluate_pose_into(&clip, time_ms, looping, &mut scratch, &mut out);
        assert_eq!(out, model.evaluate_pose());
        assert_eq!(out.bone_palette.capacity(), bone_cap);
        assert_eq!(out.socket_matrices.capacity(), socket_cap);
        assert_eq!(out.bone_palette.as_ptr(), bone_ptr);
        assert_eq!(out.socket_matrices.as_ptr(), socket_ptr);
    }

    // 2. Bind pose into reused buffer matches default_bind_pose and keeps capacities.
    model.default_bind_pose_into(&mut out);
    assert_eq!(out, model.default_bind_pose());
    assert_eq!(out.bone_palette, vec![MAT4_IDENTITY; 3]);
    assert_eq!(out.bone_palette.capacity(), bone_cap);
    assert_eq!(out.socket_matrices.capacity(), socket_cap);
    assert_eq!(out.bone_palette.as_ptr(), bone_ptr);
    assert_eq!(out.socket_matrices.as_ptr(), socket_ptr);

    // 3. Zero-frame clip falls back to bind pose without reallocating.
    let empty_clip = AnimationClip {
        name: "empty".to_string(),
        anim_type: 10,
        track: AnimationTrackData::Skeletal(SkeletalTrack {
            bone_names: Vec::new(),
            num_frames: 0,
            frame_interval: 0.0,
            matrices: Vec::new(),
        }),
    };
    model.evaluate_pose_into(&empty_clip, 25.0, true, &mut scratch, &mut out);
    assert_eq!(out, model.default_bind_pose());
    assert_eq!(out.bone_palette.capacity(), bone_cap);
    assert_eq!(out.socket_matrices.capacity(), socket_cap);

    // 4. Zero-bone mesh with a socket preserves socket local matrix and buffer capacities.
    let mut zero_bone_mesh = make_synthetic_mesh(0, false);
    let mut socket_mat = MAT4_IDENTITY;
    socket_mat[3] = [2.0, 3.0, 4.0, 1.0];
    zero_bone_mesh.sockets.push(MeshSocket {
        name: "S_ORIGIN".to_string(),
        parent_bone_name: String::new(),
        parent_bone_index: None,
        local_matrix: socket_mat,
    });
    let zero_model = Model3D::new(Arc::new(zero_bone_mesh), None, None);

    zero_model.evaluate_pose_into(&clip, 50.0, true, &mut scratch, &mut out);
    assert_eq!(out, zero_model.evaluate_pose());
    assert!(out.bone_palette.is_empty());
    assert_eq!(out.socket_matrices, vec![socket_mat]);
    assert_eq!(out.bone_palette.capacity(), bone_cap);
    assert_eq!(out.socket_matrices.capacity(), socket_cap);
    assert_eq!(out.bone_palette.as_ptr(), bone_ptr);
    assert_eq!(out.socket_matrices.as_ptr(), socket_ptr);

    zero_model.default_bind_pose_into(&mut out);
    assert_eq!(out, zero_model.default_bind_pose());
    assert_eq!(out.socket_matrices, vec![socket_mat]);
    assert_eq!(out.bone_palette.capacity(), bone_cap);
    assert_eq!(out.socket_matrices.capacity(), socket_cap);
}
