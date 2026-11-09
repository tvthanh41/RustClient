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

    #[error("malformed npc table at line {line}: {reason}")]
    MalformedNpcTable { line: usize, reason: String },

    #[error("vfs error: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    #[error("data error: {0}")]
    Data(#[from] jx2_data::DataError),
}
