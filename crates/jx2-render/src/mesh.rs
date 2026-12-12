//! Binary 3D Mesh (`.mesh`) parser, Skeleton/Bones, Skinning Weights & Sockets.
//!
//! Reconstructs the 3D geometry and skeletal hierarchy from `represent3.dll`
//! (`mesh_media_t` at `VA 0x1000e010`, `Load` at `VA 0x1000e092`, and `Process` at `VA 0x1000e960`).
//!
//! Features:
//! - Validates the `"HSEM"` magic signature (`0x4d455348` at offset `+0x54`).
//! - Extracts vertex geometry: positions, normals, and texture coordinates.
//! - Extracts index buffers and groups faces into material `MeshSubset`s.
//! - Extracts bone hierarchies (`BoneKind::Standard`, `Flexible`, `Align`, `Ground`),
//!   offset matrices, and resolves parent-child relationships.
//! - Accumulates bone weights onto vertices (up to 4 influences per vertex, normalized).
//! - Extracts attachment sockets (`MeshSocket`) with local matrices and parent bone bindings.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::RenderError;

/// Monotonic identifier for immutable `MeshFile` geometry payloads (`0` = uncached/transient).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshId(pub u64);

static NEXT_MESH_ID: AtomicU64 = AtomicU64::new(1);

impl MeshId {
    /// Sentinel for transient or mutated meshes that must bypass persistent GPU VB/IB caching.
    pub const UNCACHED: Self = Self(0);

    /// Mints a new monotonically increasing non-zero `MeshId`.
    #[inline]
    pub fn next() -> Self {
        Self(NEXT_MESH_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns `true` if this mesh may be stored in `MeshGpuCache`.
    #[inline]
    pub const fn is_cacheable(self) -> bool {
        self.0 != 0
    }
}

impl Default for MeshId {
    #[inline]
    fn default() -> Self {
        Self::next()
    }
}

/// Header signature constant: ASCII `'MESH'` as little-endian u32 (`0x4d455348`),
/// or bytes `b"HSEM"`.
pub const MESH_MAGIC: u32 = 0x4d455348;

/// Minimum header size required to read offsets up to `+0xbc` (192 bytes = 0xc0).
pub const MIN_MESH_HEADER_SIZE: usize = 0xc0;

/// Bone classification based on name prefix (`VA 0x1000e4e2..0x1000e5cd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoneKind {
    /// Standard skeletal bone (default).
    #[default]
    Standard = 0,
    /// Flexible cloth/hair bone (prefix `"FL_"`).
    Flexible = 1,
    /// Surface-aligning bone (prefix `"AL_"`).
    Align = 2,
    /// Ground-contact / foot bone (prefix `"GL_"`).
    Ground = 3,
}

impl BoneKind {
    /// Classifies a bone by inspecting its name prefix.
    pub fn from_name(name: &str) -> Self {
        if name.starts_with("FL_") {
            Self::Flexible
        } else if name.starts_with("AL_") {
            Self::Align
        } else if name.starts_with("GL_") {
            Self::Ground
        } else {
            Self::Standard
        }
    }
}

/// 3D Mesh Vertex layout, packed for GPU buffer compatibility (`bytemuck::Pod`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    /// Position `[X, Y, Z]`.
    pub position: [f32; 3],
    /// Normal vector `[NX, NY, NZ]`.
    pub normal: [f32; 3],
    /// Texture coordinate `[U, V]`.
    pub uv: [f32; 2],
    /// Up to 4 bone indices influencing this vertex.
    pub bone_indices: [u8; 4],
    /// Normalized blend weights corresponding to `bone_indices` (sum = 1.0).
    pub bone_weights: [f32; 4],
}

impl Default for MeshVertex {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            bone_indices: [0; 4],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
        }
    }
}

/// Skeletal Bone definition with transform matrices and parent linkage.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshBone {
    /// Bone name (up to 30 characters ASCII/GBK).
    pub name: String,
    /// Parent bone name (e.g. `"Scene Root"`, `"Bip01 Pelvis"`).
    pub parent_name: String,
    /// Resolved parent bone index in the mesh skeleton, or `None` if root.
    pub parent_index: Option<usize>,
    /// Classification kind (`Standard`, `Flexible`, `Align`, `Ground`).
    pub kind: BoneKind,
    /// Inverse bind pose offset matrix (transforms mesh vertex to bone space).
    pub offset_matrix: [[f32; 4]; 4],
    /// Parent-relative bind pose: `inverse(offset_matrix) * parent.offset_matrix` (root: `inverse(offset_matrix)`).
    pub local_bind_matrix: [[f32; 4]; 4],
}

/// Fills `local_bind_matrix` for every bone; call after `parent_index` is resolved.
/// `.mesh` `m2` is never read by the legacy engine (represent3.dll `0x1000e2ca..0x1000e2f3`, bind `0x1000e64f..0x1000e770`).
pub fn derive_local_bind_matrices(bones: &mut [MeshBone]) {
    let offsets: Vec<[[f32; 4]; 4]> = bones.iter().map(|b| b.offset_matrix).collect();
    for bone in bones.iter_mut() {
        let Some(model_bind) = crate::model::mat4_invert(&bone.offset_matrix) else {
            bone.local_bind_matrix = crate::model::MAT4_IDENTITY;
            continue;
        };
        bone.local_bind_matrix = match bone.parent_index {
            Some(p) if p < offsets.len() => crate::model::mat4_mul(&model_bind, &offsets[p]),
            _ => model_bind,
        };
    }
}

/// Attachment Socket (`_mesh_socket_t`) for mounting weapons, effects, and accessories.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshSocket {
    /// Socket name (e.g. `"s_hand_r"`, `"s_hand_l"`, `"s_back"`).
    pub name: String,
    /// Parent bone name that this socket is attached to.
    pub parent_bone_name: String,
    /// Resolved parent bone index in the mesh skeleton, or `None` if unlinked.
    pub parent_bone_index: Option<usize>,
    /// Local transform matrix relative to the parent bone.
    pub local_matrix: [[f32; 4]; 4],
}

/// Material subset describing a contiguous range of triangle indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshSubset {
    /// Material attribute identifier.
    pub material_id: u32,
    /// Starting index offset in the mesh index buffer.
    pub index_start: u32,
    /// Number of indices (triangles * 3) in this subset.
    pub index_count: u32,
}

/// Complete parsed 3D Mesh container (`mesh_media_t`).
#[derive(Debug, Clone)]
pub struct MeshFile {
    /// Unique monotonic identifier for GPU buffer caching; preserved on `Clone`.
    pub id: MeshId,
    /// List of vertices with positions, normals, UVs, and skinning weights.
    pub vertices: Vec<MeshVertex>,
    /// Index buffer (triangle vertex indices).
    pub indices: Vec<u32>,
    /// Material subsets grouping triangles.
    pub subsets: Vec<MeshSubset>,
    /// Skeletal bones hierarchy.
    pub bones: Vec<MeshBone>,
    /// Attachment sockets for accessories.
    pub sockets: Vec<MeshSocket>,
    /// Maximum number of bone weights influencing any vertex (0 for static mesh, 1..=4 for skinned).
    pub max_blend_weights_per_vertex: u32,
}

impl MeshFile {
    /// Parses a `.mesh` binary file from an in-memory byte slice.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        if bytes.len() < MIN_MESH_HEADER_SIZE {
            return Err(RenderError::InvalidMeshHeader(format!(
                "File size ({} bytes) is smaller than required header ({} bytes)",
                bytes.len(),
                MIN_MESH_HEADER_SIZE
            )));
        }

        // 1. Signature check at +0x54
        let sig = u32::from_le_bytes([bytes[0x54], bytes[0x55], bytes[0x56], bytes[0x57]]);
        if sig != MESH_MAGIC {
            return Err(RenderError::InvalidMeshHeader(format!(
                "Invalid signature 0x{:08x} at +0x54, expected 0x{:08x} ('HSEM')",
                sig, MESH_MAGIC
            )));
        }

        // 2. Read counts and offsets
        let num_vertices =
            u32::from_le_bytes([bytes[0x90], bytes[0x91], bytes[0x92], bytes[0x93]]) as usize;
        let num_faces =
            u32::from_le_bytes([bytes[0x94], bytes[0x95], bytes[0x96], bytes[0x97]]) as usize;
        let pos_offset =
            u32::from_le_bytes([bytes[0x9c], bytes[0x9d], bytes[0x9e], bytes[0x9f]]) as usize;
        let normal_offset =
            u32::from_le_bytes([bytes[0xa0], bytes[0xa1], bytes[0xa2], bytes[0xa3]]) as usize;
        let texcoord_offset =
            u32::from_le_bytes([bytes[0xa8], bytes[0xa9], bytes[0xaa], bytes[0xab]]) as usize;
        let index_offset =
            u32::from_le_bytes([bytes[0xb4], bytes[0xb5], bytes[0xb6], bytes[0xb7]]) as usize;
        let attribute_offset =
            u32::from_le_bytes([bytes[0xb8], bytes[0xb9], bytes[0xba], bytes[0xbb]]) as usize;
        let bone_offset =
            u32::from_le_bytes([bytes[0xbc], bytes[0xbd], bytes[0xbe], bytes[0xbf]]) as usize;

        // 3. Extract vertex positions (required)
        let pos_bytes = num_vertices
            .checked_mul(12)
            .ok_or_else(|| RenderError::CorruptedMesh("Vertex position size overflow".into()))?;
        let pos_end = pos_offset
            .checked_add(pos_bytes)
            .ok_or_else(|| RenderError::CorruptedMesh("Position offset overflow".into()))?;
        if pos_end > bytes.len() {
            return Err(RenderError::CorruptedMesh(format!(
                "Position buffer [{}..{}] exceeds file size {}",
                pos_offset,
                pos_end,
                bytes.len()
            )));
        }

        let mut positions = Vec::with_capacity(num_vertices);
        for i in 0..num_vertices {
            let off = pos_offset + i * 12;
            let x =
                f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
            let y = f32::from_le_bytes([
                bytes[off + 4],
                bytes[off + 5],
                bytes[off + 6],
                bytes[off + 7],
            ]);
            let z = f32::from_le_bytes([
                bytes[off + 8],
                bytes[off + 9],
                bytes[off + 10],
                bytes[off + 11],
            ]);
            positions.push([x, y, z]);
        }

        // 4. Extract normals (optional)
        let mut normals = Vec::with_capacity(num_vertices);
        if normal_offset > 0 {
            let norm_end = normal_offset
                .checked_add(pos_bytes)
                .ok_or_else(|| RenderError::CorruptedMesh("Normal offset overflow".into()))?;
            if norm_end <= bytes.len() {
                for i in 0..num_vertices {
                    let off = normal_offset + i * 12;
                    let nx = f32::from_le_bytes([
                        bytes[off],
                        bytes[off + 1],
                        bytes[off + 2],
                        bytes[off + 3],
                    ]);
                    let ny = f32::from_le_bytes([
                        bytes[off + 4],
                        bytes[off + 5],
                        bytes[off + 6],
                        bytes[off + 7],
                    ]);
                    let nz = f32::from_le_bytes([
                        bytes[off + 8],
                        bytes[off + 9],
                        bytes[off + 10],
                        bytes[off + 11],
                    ]);
                    normals.push([nx, ny, nz]);
                }
            }
        }
        if normals.len() < num_vertices {
            normals.resize(num_vertices, [0.0, 1.0, 0.0]);
        }

        // 5. Extract texture coordinates (optional, 12 bytes per vertex [u, v, w], take [u, v])
        let mut texcoords = Vec::with_capacity(num_vertices);
        if texcoord_offset > 0 {
            let uv_end = texcoord_offset
                .checked_add(pos_bytes)
                .ok_or_else(|| RenderError::CorruptedMesh("Texcoord offset overflow".into()))?;
            if uv_end <= bytes.len() {
                for i in 0..num_vertices {
                    let off = texcoord_offset + i * 12;
                    let u = f32::from_le_bytes([
                        bytes[off],
                        bytes[off + 1],
                        bytes[off + 2],
                        bytes[off + 3],
                    ]);
                    let v = f32::from_le_bytes([
                        bytes[off + 4],
                        bytes[off + 5],
                        bytes[off + 6],
                        bytes[off + 7],
                    ]);
                    texcoords.push([u, v]);
                }
            }
        }
        if texcoords.len() < num_vertices {
            texcoords.resize(num_vertices, [0.0, 0.0]);
        }

        // 6. Extract triangle indices and material attributes
        let idx_bytes = num_faces
            .checked_mul(12)
            .ok_or_else(|| RenderError::CorruptedMesh("Index buffer size overflow".into()))?;
        let idx_end = index_offset
            .checked_add(idx_bytes)
            .ok_or_else(|| RenderError::CorruptedMesh("Index offset overflow".into()))?;
        if idx_end > bytes.len() {
            return Err(RenderError::CorruptedMesh(format!(
                "Index buffer [{}..{}] exceeds file size {}",
                index_offset,
                idx_end,
                bytes.len()
            )));
        }

        let mut raw_faces = Vec::with_capacity(num_faces);
        for f in 0..num_faces {
            let off = index_offset + f * 12;
            let i0 =
                u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
            let i1 = u32::from_le_bytes([
                bytes[off + 4],
                bytes[off + 5],
                bytes[off + 6],
                bytes[off + 7],
            ]);
            let i2 = u32::from_le_bytes([
                bytes[off + 8],
                bytes[off + 9],
                bytes[off + 10],
                bytes[off + 11],
            ]);

            if i0 as usize >= num_vertices
                || i1 as usize >= num_vertices
                || i2 as usize >= num_vertices
            {
                return Err(RenderError::CorruptedMesh(format!(
                    "Face {} index out of bounds: ({}, {}, {}), max {}",
                    f, i0, i1, i2, num_vertices
                )));
            }

            raw_faces.push((i0, i1, i2));
        }

        // Material attributes
        let mut attributes = Vec::with_capacity(num_faces);
        if attribute_offset > 0 {
            let attr_bytes = num_faces
                .checked_mul(4)
                .ok_or_else(|| RenderError::CorruptedMesh("Attribute size overflow".into()))?;
            let attr_end = attribute_offset
                .checked_add(attr_bytes)
                .ok_or_else(|| RenderError::CorruptedMesh("Attribute offset overflow".into()))?;
            if attr_end <= bytes.len() {
                for f in 0..num_faces {
                    let off = attribute_offset + f * 4;
                    attributes.push(u32::from_le_bytes([
                        bytes[off],
                        bytes[off + 1],
                        bytes[off + 2],
                        bytes[off + 3],
                    ]));
                }
            }
        }
        if attributes.len() < num_faces {
            attributes.resize(num_faces, 0);
        }

        // Group faces into subsets by material ID
        let mut indices = Vec::with_capacity(num_faces * 3);
        let mut subsets = Vec::new();

        if !raw_faces.is_empty() {
            // Sort faces by material ID to produce contiguous subsets
            let mut face_order: Vec<usize> = (0..num_faces).collect();
            face_order.sort_by_key(|&idx| attributes[idx]);

            let mut current_mat = attributes[face_order[0]];
            let mut start_idx = 0u32;
            let mut count = 0u32;

            for &f_idx in &face_order {
                let mat = attributes[f_idx];
                let (i0, i1, i2) = raw_faces[f_idx];

                if mat != current_mat {
                    subsets.push(MeshSubset {
                        material_id: current_mat,
                        index_start: start_idx,
                        index_count: count,
                    });
                    current_mat = mat;
                    start_idx = indices.len() as u32;
                    count = 0;
                }

                indices.push(i0);
                indices.push(i1);
                indices.push(i2);
                count += 3;
            }

            subsets.push(MeshSubset {
                material_id: current_mat,
                index_start: start_idx,
                index_count: count,
            });
        }

        // 7. Extract Bones and Skinning Weights (if bone_offset > 0)
        let mut bones = Vec::new();
        let mut sockets = Vec::new();
        let mut vert_bone_influences: Vec<Vec<(u8, f32)>> = vec![Vec::new(); num_vertices];

        if bone_offset > 0 && bone_offset + 4 <= bytes.len() {
            let mut pos = bone_offset;
            let num_bones =
                u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                    as usize;
            pos += 4;

            for b in 0..num_bones {
                if pos + 64 > bytes.len() {
                    return Err(RenderError::CorruptedMesh(format!(
                        "Bone {} header truncated at pos {}",
                        b, pos
                    )));
                }

                let bone_name = read_string_30(bytes, pos);
                let parent_name = read_string_30(bytes, pos + 30);
                let num_children = u32::from_le_bytes([
                    bytes[pos + 60],
                    bytes[pos + 61],
                    bytes[pos + 62],
                    bytes[pos + 63],
                ]) as usize;
                pos += 64;

                // Skip child names: num_children * 30
                let children_bytes = num_children
                    .checked_mul(30)
                    .ok_or_else(|| RenderError::CorruptedMesh("Children size overflow".into()))?;
                pos = pos
                    .checked_add(children_bytes)
                    .ok_or_else(|| RenderError::CorruptedMesh("Offset overflow".into()))?;

                // Read matrices: 128 bytes (offset_matrix + skipped m2)
                if pos + 128 > bytes.len() {
                    return Err(RenderError::CorruptedMesh(format!(
                        "Bone {} matrices truncated at pos {}",
                        b, pos
                    )));
                }
                // `m2` (second 64-byte matrix) is skipped on purpose; docs/evidence/3d-skinning-material-and-player-equip-sync.md §1.
                let offset_matrix = read_matrix4x4(bytes, pos);
                pos += 128;

                // Read skin weights
                if pos + 4 > bytes.len() {
                    return Err(RenderError::CorruptedMesh(format!(
                        "Bone {} num_weights truncated at pos {}",
                        b, pos
                    )));
                }
                let num_weights = u32::from_le_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]) as usize;
                pos += 4;

                let weights_total_bytes = num_weights
                    .checked_mul(8)
                    .ok_or_else(|| RenderError::CorruptedMesh("Weights size overflow".into()))?;
                if pos + weights_total_bytes > bytes.len() {
                    return Err(RenderError::CorruptedMesh(format!(
                        "Bone {} weights stream truncated: needed {} bytes at {}",
                        b, weights_total_bytes, pos
                    )));
                }

                let indices_off = pos;
                let weights_off = pos + num_weights * 4;
                pos += weights_total_bytes;

                let bone_id = b as u8;
                for w in 0..num_weights {
                    let v_idx = u32::from_le_bytes([
                        bytes[indices_off + w * 4],
                        bytes[indices_off + w * 4 + 1],
                        bytes[indices_off + w * 4 + 2],
                        bytes[indices_off + w * 4 + 3],
                    ]) as usize;
                    let weight = f32::from_le_bytes([
                        bytes[weights_off + w * 4],
                        bytes[weights_off + w * 4 + 1],
                        bytes[weights_off + w * 4 + 2],
                        bytes[weights_off + w * 4 + 3],
                    ]);

                    if v_idx < num_vertices {
                        vert_bone_influences[v_idx].push((bone_id, weight));
                    }
                }

                let kind = BoneKind::from_name(&bone_name);

                bones.push(MeshBone {
                    name: bone_name,
                    parent_name,
                    parent_index: None, // Resolved after loop
                    kind,
                    offset_matrix,
                    local_bind_matrix: crate::model::MAT4_IDENTITY,
                });
            }

            // Resolve parent_index for each bone
            for i in 0..bones.len() {
                let p_name = bones[i].parent_name.clone();
                if p_name != "Scene Root" && !p_name.is_empty() {
                    bones[i].parent_index = bones.iter().position(|b| b.name == p_name);
                }
            }
            derive_local_bind_matrices(&mut bones);

            // 8. Extract Sockets (immediately after bones)
            if pos + 4 <= bytes.len() {
                let num_sockets = u32::from_le_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]) as usize;
                pos += 4;

                for _s in 0..num_sockets {
                    if pos + 124 > bytes.len() {
                        break; // End of file or truncated sockets
                    }

                    let socket_name = read_string_30(bytes, pos);
                    let parent_bone_name = read_string_30(bytes, pos + 30);
                    pos += 60;

                    let local_matrix = read_matrix4x4(bytes, pos);
                    pos += 64;

                    let parent_bone_index = bones.iter().position(|b| b.name == parent_bone_name);

                    sockets.push(MeshSocket {
                        name: socket_name,
                        parent_bone_name,
                        parent_bone_index,
                        local_matrix,
                    });
                }
            }
        }

        // 9. Assemble MeshVertex array with skinning weights.
        // Legacy `.mesh` assets can carry non-finite UVs, normals, weights, or unreferenced
        // vertex positions (`represent3.dll 0x1000eb08..0x1000ebb2`); sanitize them here while
        // preserving referenced non-finite positions for downstream validation.
        // See docs/evidence/mesh-nonfinite-vertex-sanitization.md.
        let mut referenced = vec![false; num_vertices];
        for &idx in &indices {
            referenced[idx as usize] = true;
        }

        let mut vertices = Vec::with_capacity(num_vertices);
        let mut max_blend_weights = 0u32;

        for (i, &raw_pos) in positions.iter().enumerate() {
            let pos = if !referenced[i] && raw_pos.iter().any(|c| !c.is_finite()) {
                [0.0, 0.0, 0.0]
            } else {
                raw_pos
            };
            let raw_normal = normals[i];
            let normal = if raw_normal.iter().any(|c| !c.is_finite()) {
                [0.0, 1.0, 0.0]
            } else {
                raw_normal
            };
            let [u, v] = texcoords[i];
            let uv = [
                if u.is_finite() { u } else { 0.0 },
                if v.is_finite() { v } else { 0.0 },
            ];

            let mut bone_indices = [0u8; 4];
            let mut bone_weights = [0.0f32; 4];

            let influences = &mut vert_bone_influences[i];
            if influences.is_empty() {
                // Static vertex: default to bone 0 with weight 1.0
                bone_weights = [1.0, 0.0, 0.0, 0.0];
            } else {
                for (_, w) in influences.iter_mut() {
                    if !w.is_finite() {
                        *w = 0.0;
                    }
                }
                // Sort descending by weight
                influences
                    .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

                let count = influences.len().min(4);
                max_blend_weights = max_blend_weights.max(count as u32);

                let mut sum = 0.0f32;
                for j in 0..count {
                    bone_indices[j] = influences[j].0;
                    bone_weights[j] = influences[j].1;
                    sum += influences[j].1;
                }

                // Normalize weights so sum == 1.0
                if sum > 0.0 && sum.is_finite() {
                    for weight in bone_weights.iter_mut().take(count) {
                        *weight /= sum;
                    }
                } else {
                    bone_weights = [1.0, 0.0, 0.0, 0.0];
                }
            }

            vertices.push(MeshVertex {
                position: pos,
                normal,
                uv,
                bone_indices,
                bone_weights,
            });
        }

        Ok(Self {
            id: MeshId::next(),
            vertices,
            indices,
            subsets,
            bones,
            sockets,
            max_blend_weights_per_vertex: max_blend_weights,
        })
    }

    /// Marks this mesh as uncached after in-place vertex mutation (e.g. `.3e` vertex morphing).
    #[inline]
    pub fn invalidate_id(&mut self) {
        self.id = MeshId::UNCACHED;
    }

    /// Returns true if this is a skinned skeletal mesh.
    #[inline]
    pub fn is_skinned(&self) -> bool {
        !self.bones.is_empty() && self.max_blend_weights_per_vertex > 0
    }

    /// Number of vertices in the mesh.
    #[inline]
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Number of triangles in the mesh.
    #[inline]
    pub fn face_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Number of bones in the skeleton.
    #[inline]
    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    /// Number of sockets in the mesh.
    #[inline]
    pub fn socket_count(&self) -> usize {
        self.sockets.len()
    }

    /// Finds a socket by name.
    pub fn find_socket(&self, name: &str) -> Option<&MeshSocket> {
        self.sockets
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// Finds a bone by name.
    pub fn find_bone(&self, name: &str) -> Option<(usize, &MeshBone)> {
        self.bones
            .iter()
            .enumerate()
            .find(|(_, b)| b.name.eq_ignore_ascii_case(name))
    }
}

/// Reads a null-terminated 30-byte string and decodes as clean UTF-8 string.
fn read_string_30(data: &[u8], offset: usize) -> String {
    if offset >= data.len() {
        return String::new();
    }
    let end = (offset + 30).min(data.len());
    let slice = &data[offset..end];
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..len]).trim().to_string()
}

/// Reads a 4x4 float matrix (16 floats = 64 bytes) from a byte slice.
fn read_matrix4x4(data: &[u8], offset: usize) -> [[f32; 4]; 4] {
    let mut m = [[0.0f32; 4]; 4];
    for (row, m_row) in m.iter_mut().enumerate() {
        for (col, item) in m_row.iter_mut().enumerate() {
            let idx = offset + (row * 4 + col) * 4;
            if idx + 4 <= data.len() {
                *item =
                    f32::from_le_bytes([data[idx], data[idx + 1], data[idx + 2], data[idx + 3]]);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_mesh(num_v: usize, num_f: usize) -> Vec<u8> {
        let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];

        // Magic
        out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());

        // Counts
        out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
        out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

        // Offsets
        let mut curr_offset = MIN_MESH_HEADER_SIZE as u32;

        // Positions
        out[0x9c..0xa0].copy_from_slice(&curr_offset.to_le_bytes());
        curr_offset += (num_v * 12) as u32;

        // Normals
        out[0xa0..0xa4].copy_from_slice(&curr_offset.to_le_bytes());
        curr_offset += (num_v * 12) as u32;

        // Texcoords
        out[0xa8..0xac].copy_from_slice(&curr_offset.to_le_bytes());
        curr_offset += (num_v * 12) as u32;

        // Indices
        out[0xb4..0xb8].copy_from_slice(&curr_offset.to_le_bytes());
        curr_offset += (num_f * 12) as u32;

        // Attributes
        out[0xb8..0xbc].copy_from_slice(&curr_offset.to_le_bytes());
        curr_offset += (num_f * 4) as u32;

        // Bones = 0 (static)
        out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());

        out.resize(curr_offset as usize, 0);
        out
    }

    #[test]
    fn test_invalid_header_rejection() {
        // Less than minimum size
        assert!(matches!(
            MeshFile::parse(&[0u8; 100]),
            Err(RenderError::InvalidMeshHeader(_))
        ));

        // Wrong magic
        let mut bad_magic = vec![0u8; MIN_MESH_HEADER_SIZE];
        bad_magic[0x54..0x58].copy_from_slice(b"TEST");
        assert!(matches!(
            MeshFile::parse(&bad_magic),
            Err(RenderError::InvalidMeshHeader(_))
        ));
    }

    #[test]
    fn test_synthetic_static_mesh_parse() {
        let raw = build_synthetic_mesh(3, 1);
        let mesh = MeshFile::parse(&raw).expect("Must parse synthetic mesh");

        assert_eq!(mesh.vertex_count(), 3);
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.bone_count(), 0);
        assert_eq!(mesh.socket_count(), 0);
        assert!(!mesh.is_skinned());
        assert_eq!(mesh.subsets.len(), 1);
        assert_eq!(mesh.subsets[0].index_count, 3);
        assert!(mesh.id.is_cacheable());

        let mesh2 = MeshFile::parse(&raw).expect("Must parse second synthetic mesh");
        assert!(mesh2.id > mesh.id);

        let mut cloned = mesh.clone();
        assert_eq!(cloned.id, mesh.id);
        cloned.invalidate_id();
        assert_eq!(cloned.id, MeshId::UNCACHED);
        assert!(!cloned.id.is_cacheable());
    }

    #[test]
    fn test_bone_kind_classification() {
        assert_eq!(BoneKind::from_name("FL_Cape01"), BoneKind::Flexible);
        assert_eq!(BoneKind::from_name("AL_Skirt02"), BoneKind::Align);
        assert_eq!(BoneKind::from_name("GL_Foot_L"), BoneKind::Ground);
        assert_eq!(BoneKind::from_name("Bip01 Pelvis"), BoneKind::Standard);
    }
}
