//! Integration tests for 3D Mesh (`.mesh`) binary decoding, Skeleton, Skinning & Sockets.

use jx2_render::{
    derive_local_bind_matrices, BoneKind, MeshBone, MeshFile, RenderError, MAT4_IDENTITY,
    MIN_MESH_HEADER_SIZE,
};
use jx2_vfs::PakArchive;
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn test_ac1_and_ac2_real_mesh_parsing() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Client path does not exist, skipping real mesh test");
        return;
    }

    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = match PakArchive::open(&image_pak_path) {
        Ok(p) => p,
        Err(_) => return,
    };

    // 1. 001.mesh (enemy model, 176 vertices, 156 faces, 4 bones)
    let entry_001 = pak.find_entry(0x85d16de6).expect("001.mesh must exist");
    let raw_001 = pak.read_entry(entry_001).unwrap();
    let mesh_001 = MeshFile::parse(&raw_001).expect("Must parse 001.mesh");

    assert_eq!(mesh_001.vertex_count(), 176);
    assert_eq!(mesh_001.face_count(), 156);
    assert_eq!(mesh_001.bone_count(), 4);
    assert_eq!(mesh_001.socket_count(), 0);
    assert!(mesh_001.is_skinned());
    assert_eq!(mesh_001.bones[0].name, "Bone01");
    assert_eq!(mesh_001.bones[1].name, "Bone03");
    assert_eq!(mesh_001.bones[2].name, "Bone02");
    assert_eq!(mesh_001.bones[3].name, "Bone04");

    // Check parent links
    // Bone01 parent is "Scene Root" -> None
    assert_eq!(mesh_001.bones[0].parent_index, None);
    // Bone03 parent is "Bone02" -> Some(2)
    assert_eq!(mesh_001.bones[1].parent_index, Some(2));
    // Bone02 parent is "Bone01" -> Some(0)
    assert_eq!(mesh_001.bones[2].parent_index, Some(0));

    // 2. m2_bd_mod001.mesh (player male body, 415 vertices, 376 faces, 50 bones, 2 sockets)
    let entry_bd = pak
        .find_entry(0x7b802fbd)
        .expect("m2_bd_mod001.mesh must exist");
    let raw_bd = pak.read_entry(entry_bd).unwrap();
    let mesh_bd = MeshFile::parse(&raw_bd).expect("Must parse m2_bd_mod001.mesh");

    assert_eq!(mesh_bd.vertex_count(), 415);
    assert_eq!(mesh_bd.face_count(), 376);
    assert_eq!(mesh_bd.bone_count(), 50);
    assert_eq!(mesh_bd.socket_count(), 2);
    assert!(mesh_bd.is_skinned());

    // Sockets verification
    let s_hl = mesh_bd.find_socket("S_HL").expect("Socket S_HL must exist");
    assert_eq!(s_hl.parent_bone_name, "Bone_HL");
    assert!(s_hl.parent_bone_index.is_some());

    let s_hr = mesh_bd.find_socket("S_HR").expect("Socket S_HR must exist");
    assert_eq!(s_hr.parent_bone_name, "Bone_HR");
    assert!(s_hr.parent_bone_index.is_some());

    // 3. m2_hd_mod001.mesh (player head, 186 vertices, 168 faces, 50 bones)
    let entry_hd = pak
        .find_entry(0xab628489)
        .expect("m2_hd_mod001.mesh must exist");
    let raw_hd = pak.read_entry(entry_hd).unwrap();
    let mesh_hd = MeshFile::parse(&raw_hd).expect("Must parse m2_hd_mod001.mesh");
    assert_eq!(mesh_hd.vertex_count(), 186);
    assert_eq!(mesh_hd.face_count(), 168);
    assert_eq!(mesh_hd.bone_count(), 50);

    // 4. m2_le_mod001.mesh (player legs, 273 vertices, 236 faces, 50 bones)
    let entry_le = pak
        .find_entry(0x46f8e448)
        .expect("m2_le_mod001.mesh must exist");
    let raw_le = pak.read_entry(entry_le).unwrap();
    let mesh_le = MeshFile::parse(&raw_le).expect("Must parse m2_le_mod001.mesh");
    assert_eq!(mesh_le.vertex_count(), 273);
    assert_eq!(mesh_le.face_count(), 236);
    assert_eq!(mesh_le.bone_count(), 50);

    // 5. rd_horse_001.mesh (horse mount, 707 vertices, 800 faces, 43 bones)
    let entry_horse = pak
        .find_entry(0x9e290767)
        .expect("rd_horse_001.mesh must exist");
    let raw_horse = pak.read_entry(entry_horse).unwrap();
    let mesh_horse = MeshFile::parse(&raw_horse).expect("Must parse rd_horse_001.mesh");
    assert_eq!(mesh_horse.vertex_count(), 707);
    assert_eq!(mesh_horse.face_count(), 800);
    assert_eq!(mesh_horse.bone_count(), 43);

    // 6. wea_bla_003.mesh (static weapon sword, 31 vertices, 47 faces, 0 bones)
    let entry_wea = pak
        .find_entry(0x83e936a6)
        .expect("wea_bla_003.mesh must exist");
    let raw_wea = pak.read_entry(entry_wea).unwrap();
    let mesh_wea = MeshFile::parse(&raw_wea).expect("Must parse wea_bla_003.mesh");
    assert_eq!(mesh_wea.vertex_count(), 31);
    assert_eq!(mesh_wea.face_count(), 47);
    assert_eq!(mesh_wea.bone_count(), 0);
    assert_eq!(mesh_wea.socket_count(), 0);
    assert!(!mesh_wea.is_skinned());
    assert!(mesh_wea.vertices.iter().any(|v| v.position[0] > 70.0));
}

#[test]
fn test_ac3_vertex_skinning_weights_normalization() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return;
    }
    let image_pak_path = client_path.join("data").join("image.pak");
    let pak = match PakArchive::open(&image_pak_path) {
        Ok(p) => p,
        Err(_) => return,
    };

    let entry_bd = pak.find_entry(0x7b802fbd).unwrap();
    let mesh_bd = MeshFile::parse(&pak.read_entry(entry_bd).unwrap()).unwrap();

    // Verify all vertices have normalized bone weights
    for (i, v) in mesh_bd.vertices.iter().enumerate() {
        let total_w: f32 = v.bone_weights.iter().sum();
        assert!(
            (total_w - 1.0).abs() < 1e-4,
            "Vertex {} bone weights sum ({}) must be ~1.0",
            i,
            total_w
        );

        // Verify bone indices reference valid bones
        for &b_idx in &v.bone_indices {
            assert!(
                (b_idx as usize) < mesh_bd.bone_count(),
                "Vertex {} bone index {} out of bounds (bone count {})",
                i,
                b_idx,
                mesh_bd.bone_count()
            );
        }
    }
}

#[test]
fn test_ac4_corrupted_mesh_error_handling() {
    // 1. Truncated header (< MIN_MESH_HEADER_SIZE)
    assert!(matches!(
        MeshFile::parse(&[0u8; 100]),
        Err(RenderError::InvalidMeshHeader(_))
    ));

    // 2. Invalid magic signature
    let mut bad_magic = vec![0u8; MIN_MESH_HEADER_SIZE];
    bad_magic[0x54..0x58].copy_from_slice(b"WAVE");
    assert!(matches!(
        MeshFile::parse(&bad_magic),
        Err(RenderError::InvalidMeshHeader(_))
    ));

    // 3. Out-of-bounds position buffer offset
    let mut bad_pos = vec![0u8; MIN_MESH_HEADER_SIZE];
    bad_pos[0x54..0x58].copy_from_slice(&jx2_render::MESH_MAGIC.to_le_bytes());
    bad_pos[0x90..0x94].copy_from_slice(&100u32.to_le_bytes()); // 100 vertices
    bad_pos[0x9c..0xa0].copy_from_slice(&1000u32.to_le_bytes()); // offset 1000 (exceeds file)
    assert!(matches!(
        MeshFile::parse(&bad_pos),
        Err(RenderError::CorruptedMesh(_))
    ));

    // 4. Face index out of bounds
    let mut bad_idx = vec![0u8; MIN_MESH_HEADER_SIZE + 36 + 12];
    bad_idx[0x54..0x58].copy_from_slice(&jx2_render::MESH_MAGIC.to_le_bytes());
    bad_idx[0x90..0x94].copy_from_slice(&3u32.to_le_bytes()); // 3 vertices
    bad_idx[0x94..0x98].copy_from_slice(&1u32.to_le_bytes()); // 1 face

    let pos_off = MIN_MESH_HEADER_SIZE as u32;
    bad_idx[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());

    let idx_off = pos_off + 36;
    bad_idx[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());

    // Face with vertex index 99 (exceeds 3)
    let idx_start = idx_off as usize;
    bad_idx[idx_start..idx_start + 4].copy_from_slice(&0u32.to_le_bytes());
    bad_idx[idx_start + 4..idx_start + 8].copy_from_slice(&1u32.to_le_bytes());
    bad_idx[idx_start + 8..idx_start + 12].copy_from_slice(&99u32.to_le_bytes());

    assert!(matches!(
        MeshFile::parse(&bad_idx),
        Err(RenderError::CorruptedMesh(_))
    ));
}

#[test]
fn local_bind_is_inverse_offset_times_parent_offset() {
    let mut root_offset = MAT4_IDENTITY;
    root_offset[3][0] = -100.0;
    let mut child_offset = MAT4_IDENTITY;
    child_offset[3][0] = -130.0;

    let mut bones = vec![
        MeshBone {
            name: "Root".to_string(),
            parent_name: String::new(),
            parent_index: None,
            kind: BoneKind::Standard,
            offset_matrix: root_offset,
            local_bind_matrix: MAT4_IDENTITY,
        },
        MeshBone {
            name: "Child".to_string(),
            parent_name: "Root".to_string(),
            parent_index: Some(0),
            kind: BoneKind::Standard,
            offset_matrix: child_offset,
            local_bind_matrix: MAT4_IDENTITY,
        },
        MeshBone {
            name: "Singular".to_string(),
            parent_name: String::new(),
            parent_index: None,
            kind: BoneKind::Standard,
            offset_matrix: [[0.0; 4]; 4],
            local_bind_matrix: MAT4_IDENTITY,
        },
    ];

    derive_local_bind_matrices(&mut bones);

    assert!((bones[0].local_bind_matrix[3][0] - 100.0).abs() < 1e-4);
    assert!((bones[1].local_bind_matrix[3][0] - 30.0).abs() < 1e-4);
    assert_eq!(bones[2].local_bind_matrix, MAT4_IDENTITY);
}

fn build_synthetic_mesh_bytes(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    faces: &[[u32; 3]],
    bone_weights_per_bone: &[&[(u32, f32)]],
) -> Vec<u8> {
    let num_v = positions.len();
    let num_f = faces.len();
    assert_eq!(normals.len(), num_v);
    assert_eq!(uvs.len(), num_v);

    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&jx2_render::MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

    let pos_off = out.len() as u32;
    out[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());
    for p in positions {
        for c in p {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }

    let norm_off = out.len() as u32;
    out[0xa0..0xa4].copy_from_slice(&norm_off.to_le_bytes());
    for n in normals {
        for c in n {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }

    let uv_off = out.len() as u32;
    out[0xa8..0xac].copy_from_slice(&uv_off.to_le_bytes());
    for uv in uvs {
        out.extend_from_slice(&uv[0].to_le_bytes());
        out.extend_from_slice(&uv[1].to_le_bytes());
        out.extend_from_slice(&0.0f32.to_le_bytes());
    }

    let idx_off = out.len() as u32;
    out[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());
    for f in faces {
        for &idx in f {
            out.extend_from_slice(&idx.to_le_bytes());
        }
    }

    let attr_off = out.len() as u32;
    out[0xb8..0xbc].copy_from_slice(&attr_off.to_le_bytes());
    for _ in 0..num_f {
        out.extend_from_slice(&0u32.to_le_bytes());
    }

    if !bone_weights_per_bone.is_empty() {
        let bone_off = out.len() as u32;
        out[0xbc..0xc0].copy_from_slice(&bone_off.to_le_bytes());
        out.extend_from_slice(&(bone_weights_per_bone.len() as u32).to_le_bytes());
        for (b_idx, weights) in bone_weights_per_bone.iter().enumerate() {
            let mut name = [0u8; 30];
            let label = format!("Bone{b_idx}");
            name[..label.len()].copy_from_slice(label.as_bytes());
            out.extend_from_slice(&name);
            out.extend_from_slice(&[0u8; 30]); // parent_name
            out.extend_from_slice(&0u32.to_le_bytes()); // num_children

            // offset_matrix (identity) + skipped m2 (identity)
            for _ in 0..2 {
                for row in MAT4_IDENTITY {
                    for val in row {
                        out.extend_from_slice(&val.to_le_bytes());
                    }
                }
            }
            out.extend_from_slice(&(weights.len() as u32).to_le_bytes());
            for &(v_idx, _) in *weights {
                out.extend_from_slice(&v_idx.to_le_bytes());
            }
            for &(_, w) in *weights {
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
    }

    out
}

#[test]
fn parse_sanitizes_nonfinite_uv_normal_weights_and_unreferenced_position() {
    // Vertices 0..3 are referenced by face (0, 1, 2); vertex 3 is unreferenced.
    let bytes = build_synthetic_mesh_bytes(
        &[
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0],
            [7.0, 8.0, 9.0],
            [f32::NAN, f32::INFINITY, -1.0],
        ],
        &[
            [f32::NAN, 0.0, 1.0],
            [0.0, f32::NEG_INFINITY, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
        ],
        &[
            [f32::NAN, 0.25],
            [0.75, f32::INFINITY],
            [f32::NEG_INFINITY, f32::NAN],
            [0.5, 0.5],
        ],
        &[[0, 1, 2]],
        &[
            &[(0, f32::NAN), (1, f32::INFINITY)],
            &[(0, 0.5), (1, f32::NEG_INFINITY)],
        ],
    );

    let mesh = MeshFile::parse(&bytes).expect("synthetic mesh must parse");
    assert_eq!(mesh.vertex_count(), 4);

    // Non-finite UV lanes replaced individually with 0.0; finite lanes preserved.
    assert_eq!(mesh.vertices[0].uv, [0.0, 0.25]);
    assert_eq!(mesh.vertices[1].uv, [0.75, 0.0]);
    assert_eq!(mesh.vertices[2].uv, [0.0, 0.0]);

    // Non-finite normals replaced with +Y default; finite normals preserved.
    assert_eq!(mesh.vertices[0].normal, [0.0, 1.0, 0.0]);
    assert_eq!(mesh.vertices[1].normal, [0.0, 1.0, 0.0]);
    assert_eq!(mesh.vertices[2].normal, [0.0, 0.0, 1.0]);

    // Non-finite bone weights zeroed before normalization:
    // vertex 0 had (bone 0: NaN, bone 1: 0.5) -> bone 1 normalized to 1.0.
    assert_eq!(mesh.vertices[0].bone_indices[0], 1);
    assert_eq!(mesh.vertices[0].bone_weights, [1.0, 0.0, 0.0, 0.0]);
    // vertex 1 had (bone 0: +Inf, bone 1: -Inf) -> sum == 0.0 -> default [1, 0, 0, 0].
    assert_eq!(mesh.vertices[1].bone_weights, [1.0, 0.0, 0.0, 0.0]);

    // Unreferenced vertex 3 non-finite position sanitized to origin.
    assert_eq!(mesh.vertices[3].position, [0.0, 0.0, 0.0]);
}

#[test]
fn parse_preserves_referenced_nonfinite_position_for_downstream_rejection() {
    let bytes = build_synthetic_mesh_bytes(
        &[
            [f32::NAN, 1.0, 2.0],
            [3.0, f32::INFINITY, 5.0],
            [6.0, 7.0, 8.0],
        ],
        &[[0.0, 1.0, 0.0]; 3],
        &[[0.0, 0.0]; 3],
        &[[0, 1, 2]],
        &[],
    );

    let mesh = MeshFile::parse(&bytes).expect("parser preserves referenced non-finite positions");
    assert!(
        mesh.vertices[0].position[0].is_nan(),
        "referenced NaN position must stay NaN for mesh_nonfinite_reason"
    );
    assert!(
        mesh.vertices[1].position[1].is_infinite(),
        "referenced Inf position must stay Inf for mesh_nonfinite_reason"
    );
    assert_eq!(mesh.vertices[2].position, [6.0, 7.0, 8.0]);
}
