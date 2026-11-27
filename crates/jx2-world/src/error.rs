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

    #[error("combat error: {0}")]
    Combat(#[from] jx2_combat::CombatError),

    #[error("render error: {0}")]
    Render(#[from] jx2_render::RenderError),

    #[error(transparent)]
    NpcVisual(#[from] NpcVisualError),

    #[error(transparent)]
    PlayerVisual(#[from] PlayerVisualError),
}

/// Which paperdoll slot of a player visual failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerPartKind {
    Head,
    Body,
    Leg,
    Mount,
    LeftWeapon,
    RightWeapon,
}

impl core::fmt::Display for PlayerPartKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Head => write!(f, "head"),
            Self::Body => write!(f, "body"),
            Self::Leg => write!(f, "leg"),
            Self::Mount => write!(f, "mount"),
            Self::LeftWeapon => write!(f, "left weapon"),
            Self::RightWeapon => write!(f, "right weapon"),
        }
    }
}

/// Per-entity player paperdoll failures.
///
/// Kept separate from [`NpcVisualError`] so a player failure names the body
/// template and paperdoll slot instead of being reported as an NPC. Registry
/// and table resolution failures stay [`WorldError::Render`].
#[derive(Debug, Error)]
pub enum PlayerVisualError {
    #[error("player body '{body_type}': missing {part} at '{path}': {source}")]
    Missing {
        body_type: String,
        part: PlayerPartKind,
        path: String,
        source: jx2_render::RenderError,
    },

    #[error("player body '{body_type}': corrupt {part} at '{path}': {source}")]
    Corrupt {
        body_type: String,
        part: PlayerPartKind,
        path: String,
        source: jx2_render::RenderError,
    },

    #[error(
        "player body '{body_type}': unknown clip '{clip}' for {part} (animation has {available} clips)"
    )]
    UnknownClip {
        body_type: String,
        part: PlayerPartKind,
        clip: String,
        available: usize,
    },

    /// A resolved clip whose timing the renderer cannot consume.
    ///
    /// `Model3D` falls back to the bind pose when the selected clip has no
    /// frames or a non-positive frame interval. Non-finite timing also requires
    /// direct rejection; a finite pose does not establish usable animation.
    #[error(
        "player body '{body_type}': unusable animation timing for {part} clip '{clip}': {reason}"
    )]
    InvalidAnimationTiming {
        body_type: String,
        part: PlayerPartKind,
        clip: String,
        reason: String,
    },

    #[error(
        "player body '{body_type}': empty geometry for {part} (vertices={vertices}, faces={faces})"
    )]
    EmptyGeometry {
        body_type: String,
        part: PlayerPartKind,
        vertices: usize,
        faces: usize,
    },

    #[error("player body '{body_type}': {part} has no resolved animation path although the part is present")]
    MissingAnimationPath {
        body_type: String,
        part: PlayerPartKind,
    },

    /// The declared default loadout must provide every character part, and the
    /// mount when the entity is mounted. A missing table resolves to `None`
    /// rather than an error, so the builder rejects the incomplete build instead
    /// of returning a paperdoll that looks unmounted.
    #[error(
        "player body '{body_type}': required {part} part did not resolve from the registry tables"
    )]
    UnresolvedPart {
        body_type: String,
        part: PlayerPartKind,
    },

    #[error("player body '{body_type}': non-finite geometry for {part}: {reason}")]
    InvalidGeometry {
        body_type: String,
        part: PlayerPartKind,
        reason: String,
    },

    #[error("player body '{body_type}': non-finite pose/socket data for {part}: {reason}")]
    InvalidPose {
        body_type: String,
        part: PlayerPartKind,
        reason: String,
    },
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
