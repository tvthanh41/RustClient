pub mod cooldown;
pub mod data;
pub mod error;
pub mod feedback;
pub mod missile;
pub mod quickbar;
pub mod roster;
pub mod status;
pub mod validator;

pub use cooldown::{
    aggregate_equipment_cooldown_adjustments, should_instant_reset_cooldown, CombatCooldowns,
    CooldownEquipmentModifiers, SkillMutexTable,
};
/// Exposes missile data to the combat simulation and presentation consumers. Legacy anchor: 0x0045caf0.
pub use data::missile_def::{MissileDef, MissileResDef, MissileTable};
pub use data::{
    eval_link, format_skill_tooltip, format_skill_tooltip_with_context, resolve_combat_sound_path,
    resolve_level_from_script, resolve_level_from_script_with_vfs, resolve_skill_ani_name,
    CurveKind, CurvePoint, FollowingSkillLink, MagicFactorEntry, SkillAdjustAttriType,
    SkillAdjustEntry, SkillAdjustTable, SkillChainResolution, SkillChainStep, SkillCombatRow,
    SkillDef, SkillLevelData, SkillResourceEntry, SkillReverseLinks, SkillSfxSlot, SkillSoundSlot,
    SkillStateTitleTable, SkillTable, SkillTooltipPlayerContext, SpecialStateAttrib,
    SpecialStateEntry, SpecialStateTable, COMBAT_SOUND_PREFIX_GBK, COMMON_MOVEMENT_SKILL_HASH,
    DAMAGE_ATTRIB_NAMES, SKILL_BRANCH_HASHES,
};
pub use error::CombatError;
pub use feedback::{
    OverheadFeedbackQueue, OverheadFeedbackView, OVERHEAD_KIND_LIFETIMES, OVERHEAD_KIND_RED_DY,
    OVERHEAD_KIND_RED_MISS, OVERHEAD_KIND_WHITE_DY, OVERHEAD_KIND_WHITE_MISS,
    OVERHEAD_RING_CAPACITY,
};
pub use missile::{
    compute_burst_speed_rate, compute_scaled_burst_or_ankylose,
    compute_scaled_burst_or_ankylose_with_modifiers, scale_missile_wait_time, ActiveMissile,
    MissileChainedSkillEvent, MissileEngine, MissileKey, MissileOccupancyQuery, MissilePhase,
    MissilePhaseSfxEvent, MissilePierceHitEvent, MissileSpawnParams, SecondarySpeedModifiers,
    SkillMissileOverrides,
};
pub use quickbar::{
    QuickBarSlotEntry, QuickBarSlotView, QuickBarState, QUICKBAR_COLS, QUICKBAR_PAGES,
};
pub use roster::LocalSkillRoster;
pub use status::{
    ActiveStatusEntry, LocalStatusTable, DEATH_PRESERVED_STATUS_ID_RANGE,
    MAX_LISTED_STATUS_ENTRIES, MAX_LOCAL_STATUS_ID,
};
pub use validator::{
    mps_distance, validate_cast, validate_cast_extended, AdmittedCast, CastDecision, CastRejection,
    CastSnapshot, CastTarget, ExtendedCastCosts, ExtendedCastSnapshot, ReagentRequirement,
};
