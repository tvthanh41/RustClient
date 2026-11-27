pub mod cooldown;
pub mod data;
pub mod error;
pub mod roster;
pub mod validator;

pub use cooldown::{CombatCooldowns, SkillMutexTable};
pub use data::{
    eval_link, resolve_level_from_script, CurveKind, CurvePoint, MagicFactorEntry, SkillCombatRow,
    SkillDef, SkillLevelData, SkillTable,
};
pub use error::CombatError;
pub use roster::LocalSkillRoster;
pub use validator::{
    mps_distance, validate_cast, AdmittedCast, CastDecision, CastRejection, CastSnapshot,
    CastTarget,
};
