pub mod data;
pub mod error;

pub use data::{
    eval_link, resolve_level_from_script, CurveKind, CurvePoint, MagicFactorEntry, SkillCombatRow,
    SkillDef, SkillLevelData, SkillTable,
};
pub use error::CombatError;
