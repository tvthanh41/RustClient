//! Normal-NPC CPU resource loading for `TASK-11-06-01`.
//!
//! Loads one standalone monster/dummy model (`Model3D`) through
//! `NpcResRegistry::resolve_normal_npc` plus VFS `mesh`/`mtl`/`ani` parsing.
//! Registry-initialization failure surfaces as `WorldError::Render`; every
//! per-entity missing/corrupt/unknown-clip/empty-geometry failure surfaces as
//! the typed `NpcVisualError` so a valid sibling still loads.
//!
//! No GPU device is required. Playback ownership stays in `Model3D`
//! (`elapsed_ms`); this module never stores a mirror clip time.

use std::sync::Arc;

use jx2_render::{
    hash_gbk_path, read_vfs_gbk, AnimationSetFile, LogicalAction, MaterialFile, MeshFile, Model3D,
    NormalNpcResolvedRes, NpcResRegistry,
};
use jx2_vfs::VirtualFileSystem;

use crate::error::{NpcResourceKind, NpcVisualError, WorldError};

/// VFS package load order for NPC fixtures (`settings_c.pak` wins).
pub const NPC_FIXTURE_ARCHIVE_PRECEDENCE: &[&str] =
    &["settings_c.pak", "settings.pak", "image.pak"];

/// Recorded real-resource identity plus independently checked geometry facts.
///
/// Built by [`build_fixture_manifest`] from one validated load. Integration
/// tests compare observed loads against checked-in expectations derived from
/// this manifest shape instead of re-asserting freshly built values.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcFixtureManifest {
    pub display_type: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_path: String,
    pub mesh_hash: u32,
    pub mtl_hash: u32,
    pub ani_hash: u32,
    pub clip_name: String,
    pub scale: f32,
    pub height: f32,
    pub speed_percent: u32,
    pub vertices: usize,
    pub faces: usize,
    pub bones: usize,
    pub clip_duration_ms: f32,
    pub archive_precedence: Vec<String>,
}

/// One validated CPU model with its resolved metadata and fixture manifest.
#[derive(Debug, Clone)]
pub struct ValidatedNpcModel {
    pub model: Model3D,
    pub resolved: NormalNpcResolvedRes,
    pub manifest: NpcFixtureManifest,
}

/// Loads `NpcResRegistry` tables from VFS.
///
/// Failure here is a registry-initialization failure (`WorldError::Render`),
/// distinct from any per-entity resource failure below.
pub fn load_npc_registry(vfs: &VirtualFileSystem) -> Result<NpcResRegistry, WorldError> {
    Ok(NpcResRegistry::load_from_vfs(vfs)?)
}

/// Builds the fixture manifest for one validated load.
pub fn build_fixture_manifest(
    display_type: &str,
    resolved: &NormalNpcResolvedRes,
    model: &Model3D,
) -> NpcFixtureManifest {
    let clip_duration_ms = model
        .get_active_clip()
        .map(|c| c.total_duration_ms())
        .unwrap_or(0.0);
    NpcFixtureManifest {
        display_type: display_type.to_string(),
        mesh_path: resolved.mesh_path.clone(),
        mtl_path: resolved.mtl_path.clone(),
        ani_path: resolved.ani_path.clone(),
        mesh_hash: hash_gbk_path(&resolved.mesh_path),
        mtl_hash: hash_gbk_path(&resolved.mtl_path),
        ani_hash: hash_gbk_path(&resolved.ani_path),
        clip_name: resolved.clip_name.clone(),
        scale: resolved.scale,
        height: resolved.height,
        speed_percent: resolved.speed_percent,
        vertices: model.mesh.vertex_count(),
        faces: model.mesh.face_count(),
        bones: model.mesh.bone_count(),
        clip_duration_ms,
        archive_precedence: NPC_FIXTURE_ARCHIVE_PRECEDENCE
            .iter()
            .map(|s| s.to_string())
            .collect(),
    }
}

fn missing(
    display_type: &str,
    kind: NpcResourceKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    WorldError::NpcVisual(NpcVisualError::Missing {
        display_type: display_type.to_string(),
        kind,
        path: path.to_string(),
        source,
    })
}

fn corrupt(
    display_type: &str,
    kind: NpcResourceKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    WorldError::NpcVisual(NpcVisualError::Corrupt {
        display_type: display_type.to_string(),
        kind,
        path: path.to_string(),
        source,
    })
}

/// Resolves and validates one normal-NPC CPU model.
///
/// Steps: registry resolve, VFS `mesh`/`mtl`/`ani` reads, binary parses,
/// `Model3D` build, `set_clip`, then validated-clip plus geometry/pose
/// checks. `set_clip` returning `true` is insufficient on its own because the
/// current `Model3D::set_clip` always stores the name; the clip must actually
/// resolve through `get_active_clip`.
pub fn load_normal_npc_model(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    display_type: &str,
    action: LogicalAction,
) -> Result<ValidatedNpcModel, WorldError> {
    let resolved = registry
        .resolve_normal_npc(display_type, action)
        .map_err(|e| {
            WorldError::NpcVisual(NpcVisualError::Missing {
                display_type: display_type.to_string(),
                kind: NpcResourceKind::RegistryEntry,
                path: display_type.to_string(),
                source: e,
            })
        })?;

    let mesh_bytes = read_vfs_gbk(vfs, &resolved.mesh_path)
        .map_err(|e| missing(display_type, NpcResourceKind::Mesh, &resolved.mesh_path, e))?;
    let mesh = Arc::new(
        MeshFile::parse(&mesh_bytes)
            .map_err(|e| corrupt(display_type, NpcResourceKind::Mesh, &resolved.mesh_path, e))?,
    );

    let mtl_bytes = read_vfs_gbk(vfs, &resolved.mtl_path).map_err(|e| {
        missing(
            display_type,
            NpcResourceKind::Material,
            &resolved.mtl_path,
            e,
        )
    })?;
    let material = Arc::new(MaterialFile::parse(&mtl_bytes).map_err(|e| {
        corrupt(
            display_type,
            NpcResourceKind::Material,
            &resolved.mtl_path,
            e,
        )
    })?);

    let ani_bytes = read_vfs_gbk(vfs, &resolved.ani_path).map_err(|e| {
        missing(
            display_type,
            NpcResourceKind::Animation,
            &resolved.ani_path,
            e,
        )
    })?;
    let anim_set = Arc::new(AnimationSetFile::parse(&ani_bytes).map_err(|e| {
        corrupt(
            display_type,
            NpcResourceKind::Animation,
            &resolved.ani_path,
            e,
        )
    })?);

    let mut model = Model3D::new(mesh, Some(material), Some(anim_set));
    model.set_clip(&resolved.clip_name);
    let available = model.anim_set.as_ref().map(|a| a.clip_count()).unwrap_or(0);
    let clip = model.get_active_clip().ok_or_else(|| {
        WorldError::NpcVisual(NpcVisualError::UnknownClip {
            display_type: display_type.to_string(),
            clip: resolved.clip_name.clone(),
            available,
        })
    })?;

    let vertices = model.mesh.vertex_count();
    let faces = model.mesh.face_count();
    if vertices == 0 || faces == 0 {
        return Err(WorldError::NpcVisual(NpcVisualError::EmptyGeometry {
            display_type: display_type.to_string(),
            vertices,
            faces,
        }));
    }

    let total_duration = clip.total_duration_ms();
    if !total_duration.is_finite() || total_duration <= 0.0 {
        return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
            display_type: display_type.to_string(),
            reason: format!(
                "clip '{}' has non-positive duration {total_duration}",
                clip.name
            ),
        }));
    }

    let pose = model.evaluate_pose();
    if pose.bone_palette.len() != model.mesh.bone_count() {
        return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
            display_type: display_type.to_string(),
            reason: format!(
                "bone palette {} != mesh bones {}",
                pose.bone_palette.len(),
                model.mesh.bone_count()
            ),
        }));
    }
    for (i, m) in pose.bone_palette.iter().enumerate() {
        for (r, row) in m.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if !v.is_finite() {
                    return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
                        display_type: display_type.to_string(),
                        reason: format!("non-finite pose value at bone {i} [{r}][{c}]: {v}"),
                    }));
                }
            }
        }
    }

    let manifest = build_fixture_manifest(display_type, &resolved, &model);
    Ok(ValidatedNpcModel {
        model,
        resolved,
        manifest,
    })
}
