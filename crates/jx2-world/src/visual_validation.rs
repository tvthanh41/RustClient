//! Shared finite-data admission for CPU visual models.
//!
//! `jx2_render::MeshFile::parse` and `Model3D` accept `NaN`/`Infinity`; every
//! renderer-consumed float must be rejected before a model is admitted to a
//! scene or GPU consumer.
//!
//! One implementation serves both entity families so the checks cannot drift:
//! `TASK-11-06-10` owns the normal-NPC boundary
//! (`visual_resources::validate_geometry_finite`) and `TASK-11-06-18` owns the
//! player boundary. Each caller adds its own context (NPC display type or
//! player body/slot) and keeps its existing error type, so the normal-NPC
//! contract is unchanged.
//!
//! Coverage: vertex positions, normals, UVs and bone weights; bone offset and
//! base matrices; the evaluated bone palette; socket matrices; and any part or
//! root world transform.

use jx2_render::{MeshFile, SkeletalPose};

/// Returns the first non-finite mesh value, or `None` when the mesh is finite.
///
/// Order and wording are the normal-NPC contract
/// (`non-finite position at vertex {i} lane {lane}: {value}` etc.), so the NPC
/// error text stays byte-identical.
pub(crate) fn mesh_nonfinite_reason(mesh: &MeshFile) -> Option<String> {
    for (i, v) in mesh.vertices.iter().enumerate() {
        for (lane, value) in v.position.iter().enumerate() {
            if !value.is_finite() {
                return Some(format!(
                    "non-finite position at vertex {i} lane {lane}: {value}"
                ));
            }
        }
        for (lane, value) in v.normal.iter().enumerate() {
            if !value.is_finite() {
                return Some(format!(
                    "non-finite normal at vertex {i} lane {lane}: {value}"
                ));
            }
        }
        for (lane, value) in v.uv.iter().enumerate() {
            if !value.is_finite() {
                return Some(format!("non-finite uv at vertex {i} lane {lane}: {value}"));
            }
        }
        for (lane, value) in v.bone_weights.iter().enumerate() {
            if !value.is_finite() {
                return Some(format!(
                    "non-finite bone weight at vertex {i} slot {lane}: {value}"
                ));
            }
        }
    }
    for (i, bone) in mesh.bones.iter().enumerate() {
        for (r, row) in bone.offset_matrix.iter().enumerate() {
            for (c, value) in row.iter().enumerate() {
                if !value.is_finite() {
                    return Some(format!(
                        "non-finite offset matrix at bone {i} [{r}][{c}]: {value}"
                    ));
                }
            }
        }
        for (r, row) in bone.base_transform.iter().enumerate() {
            for (c, value) in row.iter().enumerate() {
                if !value.is_finite() {
                    return Some(format!(
                        "non-finite base transform at bone {i} [{r}][{c}]: {value}"
                    ));
                }
            }
        }
    }
    None
}

/// Returns the first non-finite evaluated bone-palette value, or `None`.
pub(crate) fn pose_nonfinite_reason(pose: &SkeletalPose) -> Option<String> {
    for (i, m) in pose.bone_palette.iter().enumerate() {
        for (r, row) in m.iter().enumerate() {
            for (c, value) in row.iter().enumerate() {
                if !value.is_finite() {
                    return Some(format!(
                        "non-finite pose value at bone {i} [{r}][{c}]: {value}"
                    ));
                }
            }
        }
    }
    None
}

/// Returns the first non-finite value of one 4x4 matrix, or `None`.
pub(crate) fn matrix_nonfinite_reason(matrix: &[[f32; 4]; 4]) -> Option<String> {
    for (r, row) in matrix.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            if !value.is_finite() {
                return Some(format!("non-finite matrix value at [{r}][{c}]: {value}"));
            }
        }
    }
    None
}

/// Returns the first non-finite socket matrix of one evaluated pose, or `None`.
pub(crate) fn socket_nonfinite_reason(pose: &SkeletalPose) -> Option<String> {
    for (i, matrix) in pose.socket_matrices.iter().enumerate() {
        if let Some(reason) = matrix_nonfinite_reason(matrix) {
            return Some(format!("non-finite socket matrix {i}: {reason}"));
        }
    }
    None
}
