use thiserror::Error;

/// Errors produced during world simulation, template loading, and entity lifecycle.
#[derive(Debug, Error)]
pub enum WorldError {
    #[error("template not found: {0}")]
    TemplateNotFound(u16),

    #[error("invalid entity id (0 is reserved)")]
    InvalidEntityId,

    #[error("duplicate entity id: {0}")]
    DuplicateEntityId(u32),

    #[error("target region {0:?} is not active or loaded")]
    RegionNotActive(jx2_render::coords::RegionCoord),

    #[error(
        "invalid cell position: cell ({cell_x}, {cell_y}) must be in 0..16 / 0..32 and subcell ({dx_fixed}, {dy_fixed}) in 0..0x8000"
    )]
    InvalidCellPosition {
        cell_x: i32,
        cell_y: i32,
        dx_fixed: i32,
        dy_fixed: i32,
    },

    #[error("malformed npc table at line {line}: {reason}")]
    MalformedNpcTable { line: usize, reason: String },

    #[error("vfs error: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    #[error("data error: {0}")]
    Data(#[from] jx2_data::DataError),

    #[error("render error: {0}")]
    Render(#[from] jx2_render::RenderError),

    #[error(transparent)]
    NpcVisual(#[from] NpcVisualError),
}

/// Which resource slot of a normal-NPC visual failed.
///
/// Kept separate from [`WorldError`] so registry-initialization failure
/// (`WorldError::Render` from `NpcResRegistry::load_from_vfs`) never mixes
/// with a per-entity missing/corrupt file failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcResourceKind {
    RegistryEntry,
    Mesh,
    Material,
    Animation,
}

impl core::fmt::Display for NpcResourceKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RegistryEntry => write!(f, "registry entry"),
            Self::Mesh => write!(f, "mesh"),
            Self::Material => write!(f, "material"),
            Self::Animation => write!(f, "animation"),
        }
    }
}

/// Per-entity normal-NPC visual failures.
///
/// Registry-initialization failure stays `WorldError::Render`; every variant
/// below names the failing entity and resource so a valid sibling can still
/// load while the broken one is isolated.
#[derive(Debug, Error)]
pub enum NpcVisualError {
    #[error("NPC '{display_type}': missing {kind} at '{path}': {source}")]
    Missing {
        display_type: String,
        kind: NpcResourceKind,
        path: String,
        source: jx2_render::RenderError,
    },

    #[error("NPC '{display_type}': corrupt {kind} at '{path}': {source}")]
    Corrupt {
        display_type: String,
        kind: NpcResourceKind,
        path: String,
        source: jx2_render::RenderError,
    },

    #[error("NPC '{display_type}': unknown clip '{clip}' (animation has {available} clips)")]
    UnknownClip {
        display_type: String,
        clip: String,
        available: usize,
    },

    #[error("NPC '{display_type}': empty geometry (vertices={vertices}, faces={faces})")]
    EmptyGeometry {
        display_type: String,
        vertices: usize,
        faces: usize,
    },

    #[error("NPC '{display_type}': invalid geometry: {reason}")]
    InvalidGeometry {
        display_type: String,
        reason: String,
    },

    #[error("NPC '{display_type}': invalid pose: {reason}")]
    InvalidPose {
        display_type: String,
        reason: String,
    },
}
