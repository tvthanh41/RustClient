//! World-space 3D model transforms and 64-direction orientation (`0x005f2c80..0x005f2f8d`).
//!
//! Public library API consumed by `WorldRenderBridge` (`TASK-11-06-08`).

use std::f32::consts::PI;

use jx2_render::{
    build_entity_world_transform, Model3D, PaperdollCharacter, SkeletalPose, WorldMpsCoord,
};

use crate::entity::WorldEntity;
use crate::visual_resources::NormalNpcWeaponModel;

/// Converts a 64-direction heading (`0 = South`, `16 = West`, `32 = North`, `48 = East`)
/// to yaw radians for [`build_entity_world_transform`] (`0.0 = South`, matching `DIR64_COS_Q10`/`DIR64_SIN_Q10`
/// and `z_unpacked.exe` `SetDirection` `0x005f2c80..0x005f2d74`).
#[inline]
#[must_use]
pub fn dir64_to_yaw_radians(dir: u8) -> f32 {
    -((dir & 63) as f32) * (PI / 32.0)
}

/// Returns the entity's ground-plus-elevation world MPS coordinate `(mps.x, mps.y, entity.map_z)`.
#[inline]
#[must_use]
pub fn entity_world_mps(entity: &WorldEntity) -> WorldMpsCoord {
    let mps = entity.mps_pos();
    WorldMpsCoord::new(mps.x, mps.y, entity.map_z)
}

/// Builds the 4x4 Direct3D row-major world transform for `entity` at `scale_pct`
/// (`SetScale` `0x005f2d80` `/ 100.0`, `SetDirection` `0x005f2c80`).
#[inline]
#[must_use]
pub fn entity_world_transform(entity: &WorldEntity, scale_pct: f32) -> [[f32; 4]; 4] {
    entity_world_transform_with_offset(entity, scale_pct, (0.0, 0.0))
}

/// Builds the 4x4 Direct3D row-major world transform for `entity` at `scale_pct` with an
/// additive visual-only MPS offset `(offset_x, offset_y)` (does not mutate `entity.spatial`).
#[inline]
#[must_use]
pub fn entity_world_transform_with_offset(
    entity: &WorldEntity,
    scale_pct: f32,
    offset: (f32, f32),
) -> [[f32; 4]; 4] {
    let mut mat = build_entity_world_transform(
        entity_world_mps(entity),
        dir64_to_yaw_radians(entity.dir),
        scale_pct,
    );
    if offset.0.is_finite() {
        mat[3][0] += offset.0;
    }
    if offset.1.is_finite() {
        mat[3][1] += offset.1;
    }
    mat
}

/// Pre-evaluated skeletal poses produced while applying paperdoll world transforms.
#[derive(Debug, Clone, Default)]
pub struct PaperdollEvaluatedPoses {
    pub mount: Option<SkeletalPose>,
    pub body: Option<SkeletalPose>,
}

/// Propagates `transform` across all paperdoll parts and weapon sockets WITHOUT advancing `elapsed_ms`,
/// returning the single-pass `mount` and `body` poses for downstream reuse.
///
/// Mirrors `ApplyTransformToSlot` (`0x005f2e80..0x005f2f8d`): mount, leg, body, and head share the
/// exact root world transform (`rider_anchor_is_root = true` unless a custom mesh exposes `s_rider`/`Bone01`),
/// while left/right weapons attach to `body`'s `S_HL`/`S_HR` sockets (`0x005f0dc1..0x005f0e11`).
pub fn apply_paperdoll_world_transform_with_poses(
    paperdoll: &mut PaperdollCharacter,
    transform: [[f32; 4]; 4],
) -> PaperdollEvaluatedPoses {
    paperdoll.set_world_transform(transform);
    let (rider_world, mount_pose) = if let Some(mount) = &mut paperdoll.mount {
        mount.world_transform = transform;
        if mount.mesh.sockets.is_empty() {
            (transform, None)
        } else {
            let pose = mount.evaluate_pose();
            let rider = mount
                .socket_world_matrix_from_pose(&pose, "s_rider")
                .or_else(|| mount.socket_world_matrix_from_pose(&pose, "Bone01"))
                .unwrap_or(transform);
            (rider, Some(pose))
        }
    } else {
        (transform, None)
    };
    for part in [&mut paperdoll.head, &mut paperdoll.body, &mut paperdoll.leg]
        .into_iter()
        .flatten()
    {
        part.world_transform = rider_world;
    }
    let body_pose = if let Some(body) = &paperdoll.body {
        let pose = body.evaluate_pose();
        if let Some(rw) = &mut paperdoll.right_weapon {
            rw.world_transform = body
                .socket_world_matrix_from_pose(&pose, "S_HR")
                .or_else(|| body.socket_world_matrix_from_pose(&pose, "s_hand_r"))
                .unwrap_or(rider_world);
        }
        if let Some(lw) = &mut paperdoll.left_weapon {
            lw.world_transform = body
                .socket_world_matrix_from_pose(&pose, "S_HL")
                .or_else(|| body.socket_world_matrix_from_pose(&pose, "s_hand_l"))
                .unwrap_or(rider_world);
        }
        Some(pose)
    } else {
        None
    };
    PaperdollEvaluatedPoses {
        mount: mount_pose,
        body: body_pose,
    }
}

/// Propagates `transform` across all paperdoll parts and weapon sockets WITHOUT advancing `elapsed_ms`.
pub fn apply_paperdoll_world_transform(
    paperdoll: &mut PaperdollCharacter,
    transform: [[f32; 4]; 4],
) {
    let _ = apply_paperdoll_world_transform_with_poses(paperdoll, transform);
}

/// Shares the root transform between a normal NPC body and its peer mount (`0x005f3430`, `0x005f2e80`),
/// binds each weapon to its declared body socket (`0x005f0670`), and returns the single-pass body pose.
pub fn apply_normal_npc_world_transform_with_pose(
    body: &mut Model3D,
    weapons: &mut [NormalNpcWeaponModel],
    mount: Option<&mut Model3D>,
    transform: [[f32; 4]; 4],
) -> SkeletalPose {
    body.world_transform = transform;
    if let Some(mount_model) = mount {
        mount_model.world_transform = transform;
    }
    let body_pose = body.evaluate_pose();
    for weapon in weapons {
        weapon.model.world_transform = body
            .socket_world_matrix_from_pose(&body_pose, &weapon.socket_name)
            .unwrap_or(transform);
    }
    body_pose
}

/// Shares the root transform between a normal NPC body and its peer mount (`0x005f3430`, `0x005f2e80`)
/// and binds each weapon to its declared body socket (`0x005f0670`).
pub fn apply_normal_npc_world_transform(
    body: &mut Model3D,
    weapons: &mut [NormalNpcWeaponModel],
    mount: Option<&mut Model3D>,
    transform: [[f32; 4]; 4],
) {
    let _ = apply_normal_npc_world_transform_with_pose(body, weapons, mount, transform);
}
