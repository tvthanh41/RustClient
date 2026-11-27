use thiserror::Error;

/// Errors produced during combat data loading and skill evaluation.
#[derive(Debug, Error)]
pub enum CombatError {
    #[error("vfs error: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    #[error("data error: {0}")]
    Data(#[from] jx2_data::DataError),

    #[error("unsupported skill script for skill {skill_id}: {reason}")]
    UnsupportedSkillScript { skill_id: u16, reason: String },

    #[error("invalid skill level {level} for skill {skill_id}")]
    InvalidSkillLevel { skill_id: u16, level: u8 },

    #[error("malformed missile table: {reason}")]
    MalformedMissileTable { reason: String },
}
