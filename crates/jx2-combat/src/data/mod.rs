pub mod missile_def;
pub mod skill_adjust;
pub mod skill_def;
pub mod skill_level;
pub mod skill_state_title;
pub mod skill_tooltip;
pub mod special_state;

pub use missile_def::{MissileDef, MissileResDef, MissileTable};
pub use skill_adjust::{
    SkillAdjustAttriType, SkillAdjustEntry, SkillAdjustTable, DAMAGE_ATTRIB_NAMES,
};
pub use skill_def::{
    resolve_combat_sound_path, resolve_skill_ani_name, FollowingSkillLink, SkillChainResolution,
    SkillChainStep, SkillCombatRow, SkillDef, SkillResourceEntry, SkillReverseLinks, SkillSfxSlot,
    SkillSoundSlot, SkillTable, COMBAT_SOUND_PREFIX_GBK, COMMON_MOVEMENT_SKILL_HASH,
    SKILL_BRANCH_HASHES,
};
pub use skill_level::{
    eval_link, resolve_level_from_script, resolve_level_from_script_with_vfs, CurveKind,
    CurvePoint, MagicFactorEntry, SkillLevelData,
};
pub use skill_state_title::SkillStateTitleTable;
pub use skill_tooltip::{
    format_skill_tooltip, format_skill_tooltip_with_context, SkillTooltipPlayerContext,
};
pub use special_state::{SpecialStateAttrib, SpecialStateEntry, SpecialStateTable};

pub(crate) fn load_tab_bytes_with_fallback(
    vfs: &jx2_vfs::VirtualFileSystem,
    win_path: &str,
    unix_path: &str,
) -> Result<Vec<u8>, crate::error::CombatError> {
    match jx2_data::load_tab_bytes_from_vfs(vfs, win_path) {
        Ok(bytes) => Ok(bytes),
        Err(jx2_data::DataError::FileNotFound(_)) => {
            Ok(jx2_data::load_tab_bytes_from_vfs(vfs, unix_path)?)
        }
        Err(err) => Err(err.into()),
    }
}
