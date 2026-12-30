//! NPC & Character Resource Configuration Registry (`\settings\npcres\*.txt`).
//!
//! Re-engineered from Kingsoft Client 2021 settings (`settings.pak`).
//! Maps character models, equipment parts (head, body, leg, mount, weapon),
//! and actions to concrete `.mesh`, `.mtl`, and `.ani` virtual paths.

mod aux_configs;
mod resolve;
mod tables;
mod types;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use jx2_vfs::{hash_bytes, normalize_virtual_path, VirtualFileSystem};

use crate::error::RenderError;

pub use aux_configs::{
    decorate_trans_matrix, encode_gbk_bytes, parse_blood_pop_configs,
    parse_decorate_effect_info_ini, parse_decorate_model_info_ini, parse_portrait_ini,
    parse_weapon_effect_active_info, shadow_ini_path_for_size, BloodPopConfig,
    ColorAdjustmentTable, DecorateEffectEntry, DecorateModelEntry, NpcWuxingEntry, PortraitConfig,
    ShadowConfig, StallModelEntry, StatusTintKind, WeaponEffectActiveEntry,
    COLOR_ADJUSTMENT_INI_PATH, DECORATE_EFFECT_INFO_INI_PATH, DECORATE_MODEL_INFO_INI_PATH,
    NPC_ACTION_ID_TABLE_PATH, NPC_BLOOD_TABLE_PATH, NPC_COMMON_ANIM_TABLE_PATH,
    NPC_STALL_MODEL_LEVEL_TABLE_PATH, NPC_TRANSFORM_ACTION_TABLE_PATH, NPC_WUXING_TABLE_PATH,
    PORTRAIT_INI_PATH, WEAPON_EFFECT_ACTIVE_INFO_PATH,
};
pub use types::{
    CharacterBodyType, CharacterTypeEntry, LogicalAction, NormalNpcEntry, NormalNpcMountEntry,
    NormalNpcMountRef, NormalNpcResolvedRes, NormalNpcWeaponRef, PartMeshRef,
    PlayerActionResolvedRes, PlayerEquipmentIds, PlayerEquipmentQuery, PlayerPaperdollResolvedRes,
    PlayerPartKind, PlayerWeaponRes, WeaponEntry,
};

/// Central registry managing all character and NPC display resources.
#[derive(Debug, Clone, Default)]
pub struct NpcResRegistry {
    /// `人物类型.txt`: key = `人物显示类型`.
    pub character_types: HashMap<String, CharacterTypeEntry>,
    /// `普通npc资源.txt`: key = `Npc显示类型`.
    pub normal_npcs: HashMap<String, NormalNpcEntry>,
    /// `普通npc资源.txt`: key = `Npc显示类型`, value = 0-based data row index (first-row-wins).
    normal_npc_rows: HashMap<String, usize>,
    /// `普通npc资源信息.txt`: key = `(Npc显示类型, action_name)`.
    pub normal_npc_speeds: HashMap<(String, String), u32>,
    /// `基本动作表.txt`: key = `基础动作` (or legacy `Doing`), value = `马下动作名` (or legacy `动画名`).
    pub basic_actions: HashMap<String, String>,
    /// `基本动作表.txt`: key = `基础动作`, value = `马上动作名`.
    pub mounted_basic_actions: HashMap<String, String>,
    /// `普通npc坐骑类型表.txt`: key = `horse`.
    pub normal_npc_mounts: HashMap<String, NormalNpcMountEntry>,
    /// `特殊坐骑动作路径表.txt`: key = 0-based data row index, value = `Height` when `AniPath` is non-empty.
    pub special_mount_heights: HashMap<i32, i32>,
    /// Equipment part tables: key = `(table_filename, equip_name)`, value = `(mesh, mtl)`.
    pub equipment_parts: HashMap<(String, String), (String, String)>,
    /// Row-ordered equipment part tables: key = `table_filename`, index = 0-based `TabDocument` row (`KTabFile` row `part_id + 2`), value = `(mesh, mtl)`.
    pub equipment_part_rows: HashMap<String, Vec<(String, String)>>,
    /// `武器图形类型表.txt`: key = `Weapon`.
    pub weapons: HashMap<String, WeaponEntry>,
    /// Row-ordered `武器图形类型表.txt` entries: index = 0-based data row (`KNpcRes::SetWeapon` `0x005f0970`).
    pub weapon_rows: Vec<WeaponEntry>,
    /// `无坐骑行为关联表.txt`: key = `(weapon_type, action_name)`, value = `action_ani_name`.
    pub unmounted_actions: HashMap<(String, String), String>,
    /// `有坐骑行为关联表.txt`: key = `(weapon_type, action_name)`, value = `action_ani_name`.
    pub mounted_actions: HashMap<(String, String), String>,
    /// Parsed `shadow_*.ini` configs keyed by `1..=5` (`shadow_size`).
    pub shadows: HashMap<u32, ShadowConfig>,
    /// Optional `DecorateModelInfo.ini` entries keyed by section name.
    pub decorate_models: HashMap<String, DecorateModelEntry>,
    /// Optional `DecorateEffectInfo.ini` entries keyed by section name.
    pub decorate_effects: HashMap<String, DecorateEffectEntry>,
    /// Status-effect RGB tint table parsed from `\settings\color_adjustment.ini`.
    pub color_adjustment: ColorAdjustmentTable,
    pub blood_pop_configs: HashMap<String, BloodPopConfig>,
    pub action_id_table: HashMap<String, String>,
    pub transform_actions: HashMap<String, String>,
    pub common_anim_ids: HashMap<String, usize>,
    pub stall_models: HashMap<u8, [StallModelEntry; 4]>,
    pub npc_wuxing: HashMap<String, NpcWuxingEntry>,
    pub weapon_effect_active: HashMap<i32, WeaponEffectActiveEntry>,
    pub portrait_config: PortraitConfig,
}

impl NpcResRegistry {
    /// Creates an empty registry.
    pub fn new_empty() -> Self {
        Self::default()
    }
}

/// Computes the 32-bit hash for a virtual path using GBK encoding.
///
/// Ensures exact matching with hashes in Kingsoft PAK archives (e.g. `settings.pak`, `image.pak`).
pub fn hash_gbk_path(path: &str) -> u32 {
    let normalized = normalize_virtual_path(path);
    let (bytes, _, _) = encoding_rs::GBK.encode(&normalized);
    hash_bytes(&bytes)
}

/// Checks whether a virtual path exists on disk or via GBK hash in PAK packages.
pub(crate) fn vfs_gbk_exists(vfs: &VirtualFileSystem, virtual_path: &str) -> bool {
    let normalized = normalize_virtual_path(virtual_path);
    vfs.contains_hash(hash_gbk_path(&normalized)) || vfs.exists(&normalized)
}

/// Reads a virtual file from VFS using GBK hash resolution if needed.
pub fn read_vfs_gbk(vfs: &VirtualFileSystem, virtual_path: &str) -> Result<Vec<u8>, RenderError> {
    let normalized = normalize_virtual_path(virtual_path);

    // Try reading directly from VFS (matches disk or ASCII hash)
    if let Ok(data) = vfs.read_file(&normalized) {
        return Ok(data);
    }

    // Fall back to reading by GBK hash from PAK packages
    let hash = hash_gbk_path(&normalized);
    vfs.read_file_by_hash(hash).map_err(RenderError::Vfs)
}

/// Decodes binary bytes into a Rust String using GBK (Codepage 936).
pub fn decode_gbk_text(bytes: &[u8]) -> String {
    let (decoded, _, _) = encoding_rs::GBK.decode(bytes);
    decoded.into_owned()
}
