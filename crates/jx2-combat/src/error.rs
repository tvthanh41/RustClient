use thiserror::Error;

/// Errors produced during combat data loading and skill evaluation.
#[derive(Debug, Error)]
pub enum CombatError {
    #[error("vfs error: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    #[error("data error: {0}")]
    Data(#[from] jx2_data::DataError),
}
