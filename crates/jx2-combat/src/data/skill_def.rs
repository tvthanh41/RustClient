use std::collections::{HashMap, HashSet};

use jx2_vfs::{FindFileMode, VirtualFileSystem};

use crate::data::skill_adjust::SkillAdjustTable;
use crate::data::skill_level::{
    resolve_level_from_script, resolve_level_from_script_with_vfs, SkillLevelData,
};
use crate::data::special_state::SpecialStateTable;
use crate::error::CombatError;

const MAX_DEFAULT_ATTRIBS: usize = 20;

/// Per-route F5 skill-branch layout hashes (`0x008fdbe8`, S3 `0x006d4d0e..0x006d5cbb`).
pub const SKILL_BRANCH_HASHES: [u32; 33] = [
    0xdb79_3830,
    0xdb79_3830,
    0xfe3e_39f6,
    0x30f2_4cc2,
    0x4374_2c90,
    0xdb79_3830,
    0xecbe_8125,
    0xdb79_3830,
    0x8dd9_d5b7,
    0x2d4c_9c27,
    0xdb79_3830,
    0xf2ac_33c8,
    0xa0ac_6f7d,
    0xdb79_3830,
    0x0a53_5919,
    0xa23c_e166,
    0xdb79_3830,
    0x72ae_08b6,
    0xfac5_f5d4,
    0xdb79_3830,
    0x30e0_9afd,
    0x948c_7f5e,
    0xdb79_3830,
    0xa8d7_0a7e,
    0xdb79_3830,
    0x1037_d3e0,
    0x1039_95d0,
    0x0447_2208,
    0xdb79_3830,
    0xbceb_6c6e,
    0x0516_33b4,
    0x46ee_a6d8,
    0xe5b7_2c74,
];
/// Common movement skill layout hash (`SkillBox_Jump.SkillId`, S3 `0x006d4eb8..0x006d50f0`).
pub const COMMON_MOVEMENT_SKILL_HASH: u32 = 0xedd1_0ced;
/// Raw GBK prefix `\uimage\技能图标\` concatenated ahead of `skill_res.txt` col 37 (`0x004669b9..0x004669d2`).
const SKILL_ICON_PREFIX_GBK: &[u8] = b"\x5cuimage\x5c\xbc\xbc\xc4\xdc\xcd\xbc\xb1\xea\x5c";
/// Raw GBK prefix `\sound\技能音效\` prepended to relative combat sound cells.
/// See docs/evidence/combat-skill-and-npc-action-sfx.md.
pub const COMBAT_SOUND_PREFIX_GBK: &[u8] = b"\x5csound\x5c\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\x5c";
const SKILL_RES_WIN: &str = "\\settings\\skill\\skill_res.txt";
const SKILL_RES_UNIX: &str = "settings/skill/skill_res.txt";

/// Canonical `skills.txt` definition row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillDef {
    pub id: u16,
    pub skill_type: i32,
    pub style1: i32,
    pub route: i32,
    pub max_level: i32,
    pub max_expand_level: i32,
}

/// Extended combat columns parsed from `\settings\skill\skills.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillCombatRow {
    pub use_range: i32,
    /// Col 43 (`BurstTime`): wind-up/burst frames (`0x004aa380`).
    pub burst_time: i32,
    /// Col 44 (`BurstSpeed`): horizontal leap speed in MPS/tick (`0x004aa380`).
    pub burst_speed: i32,
    pub missile_id: u16,
    pub missile_wait_time: i32,
    pub missile_num: i32,
    pub missiles_form: i32,
    /// `MissleReferenceFrame`: `1` = target origin, `0/2/3` = caster origin (`0x005998a2..0x005998de`).
    pub missle_reference_frame: i32,
    /// `MissleGenerateOrder`: missile emission ordering (`0x0059b010`).
    pub missle_generate_order: i32,
    /// `MissleRelativePosType`: relative offset mode (`0x0059b010`).
    pub missle_relative_pos_type: i32,
    /// `MissleGenerateData`: pattern spacing/angle parameter (`0x0059b010`).
    pub missle_generate_data: i32,
    pub next_skill_id: u16,
    pub next_skill_wait_time: i32,
    pub following_skill_id: u16,
    pub following_skill_burst_mode: i32,
    pub following_skill_target_type: i32,
    pub sub_skill1_id: u16,
    pub sub_skill2_id: u16,
    /// Col 8 (`Series`): five-elements affinity (`skills.txt`).
    pub series: i32,
    /// Col 17 (`MoveType`, `KSkill::GetAttr(9)`): non-zero shifts missiles with launcher delta (`0x005e817e`).
    pub move_type: i32,
    pub weapon_limit: i32,
    pub horse_limit: u8,
    pub cast_in_city: bool,
    pub cast_in_left_key: bool,
    /// Col 32 (`PoisonFlag`): poison handling mode (`skills.txt`).
    pub poison_flag: i32,
    /// Col 40 (`MissleStopWhenMove`, `KSkill::GetAttr(0x20)`): vanish if launcher moves when `MoveType == 0` (`0x005e8622`).
    pub missle_stop_when_move: bool,
    /// Col 12 (`DamageType`): 0=Outer, 1=Inner, 2=Fixed (`0x004a9f10`).
    pub damage_type: i32,
    /// Col 13 (`TargetType`): 0=Entity, 1=Ground, 2=EntityOrGround, 3=Trap (`0x0059819c`).
    pub target_type: i32,
    /// Col 40 (`ValidObject`): target bitmask (`0x00465bfe`).
    pub valid_object: u32,
    /// Col 43 (`EffectRadius`): area effect radius in MPS (`skills.txt`).
    pub effect_radius: i32,
    /// Col 45 (`AnkyloseTime`): post-release recovery frames (`0x004a3e96`).
    pub ankylose_time: i32,
    /// Col 46 (`AnkyloseSpeed`): post-release movement speed in MPS/tick (`skills.txt`).
    pub ankylose_speed: i32,
    pub lvl_set_script_raw: Vec<u8>,
    pub default_attribs: Vec<(String, i32)>,
}

impl Default for SkillCombatRow {
    fn default() -> Self {
        Self {
            use_range: 0,
            burst_time: 0,
            burst_speed: 0,
            missile_id: 0,
            missile_wait_time: 0,
            missile_num: 0,
            missiles_form: 0,
            missle_reference_frame: 0,
            missle_generate_order: 0,
            missle_relative_pos_type: 0,
            missle_generate_data: 0,
            next_skill_id: 0,
            next_skill_wait_time: 0,
            following_skill_id: 0,
            following_skill_burst_mode: 0,
            following_skill_target_type: 0,
            sub_skill1_id: 0,
            sub_skill2_id: 0,
            series: 0,
            move_type: 0,
            weapon_limit: -1,
            horse_limit: 0,
            cast_in_city: true,
            cast_in_left_key: false,
            poison_flag: 0,
            missle_stop_when_move: false,
            damage_type: 0,
            target_type: 2,
            valid_object: 0,
            effect_radius: 0,
            ankylose_time: 0,
            ankylose_speed: 0,
            lvl_set_script_raw: Vec::new(),
            default_attribs: Vec::new(),
        }
    }
}

impl SkillCombatRow {
    /// Returns `true` when `MoveType != 0` (`KSkill::GetAttr(9)` in `0x005e817e`).
    #[must_use]
    pub const fn follow_launcher(&self) -> bool {
        self.move_type != 0
    }
}

/// One step in a `NextSkillID` chain resolved from [`SkillTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillChainStep {
    pub skill_id: u16,
    pub wait_time: i32,
}

/// Following skill link metadata (`FollowingSkillID` / `BurstMode` / `TargetType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowingSkillLink {
    pub skill_id: u16,
    pub burst_mode: i32,
    pub target_type: i32,
}

/// Resolved `NextSkillID`, `FollowingSkillID`, and `SubSkill1..2ID` graph for one root skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillChainResolution {
    pub root_skill_id: u16,
    pub next_chain: Vec<SkillChainStep>,
    pub following_skill: Option<FollowingSkillLink>,
    pub sub_skills: Vec<u16>,
}

/// Reverse parent skill references targeting a given skill ID.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillReverseLinks {
    pub next_from: Vec<u16>,
    pub following_from: Vec<u16>,
    pub sub_skill_of: Vec<u16>,
    pub resource_owner_ids: Vec<u16>,
}

/// Legacy skill `.3e` SFX slot parsed from `skill_res.txt` (`0x00462e80..0x004631bc`, `0x004673c0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillSfxSlot {
    pub raw_path: Vec<u8>,
    pub pos: u8,
    pub waittime_ticks: u16,
}

/// Legacy skill audio slot parsed from `skill_res.txt` cols 25–30.
/// See docs/evidence/combat-skill-and-npc-action-sfx.md.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillSoundSlot {
    pub raw_path: Vec<u8>,
    pub waittime_ticks: i16,
}

/// Decoded UTF-8 tooltip, animation, SFX, and blade metadata parsed from `\settings\skill\skill_res.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillResourceEntry {
    pub name: String,
    pub skill_type_text: String,
    pub effect_desc: String,
    pub desc: String,
    pub name_color: String,
    pub sub_skill1_name: String,
    pub sub_skill1_desc: String,
    pub sub_skill2_name: String,
    pub sub_skill2_desc: String,
    /// Col 43 (`SubSkillOwnerID`): owner skill ID for sub-skill proc attributes (`0x004635cc`).
    pub sub_skill_owner_id: u16,
    pub ani_play_speed: i32,
    pub ani_burst_on_horse: String,
    pub ani_end_on_horse: String,
    pub ani_burst_not_on_horse: String,
    pub ani_end_not_on_horse: String,
    pub launcher_burst_sfx: [SkillSfxSlot; 2],
    pub launcher_end_sfx: SkillSfxSlot,
    pub target_sfx: SkillSfxSlot,
    pub persist_sfx: [SkillSfxSlot; 2],
    pub launcher_burst_sound: [SkillSoundSlot; 2],
    pub target_sound: SkillSoundSlot,
    pub persist_sound: SkillSoundSlot,
    // TODO(U-SFX-3): blade ribbon VFS path prefix and bone attachment (`0x004675e0`, `0x004f7400`).
    pub blade: String,
    // TODO(U-SFX-3): blade animation path (`0x004675e0`).
    pub blade_ani: String,
    // TODO(U-SFX-3): blade material path (`0x004675e0`).
    pub blade_mtl: String,
    // TODO(U-SFX-6): afterimage blur count (`BlurNum`).
    pub blur_num: i32,
    // TODO(U-SFX-6): afterimage blur interval (`BlurInterval`).
    pub blur_interval: i32,
}

impl Default for SkillResourceEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            skill_type_text: String::new(),
            effect_desc: String::new(),
            desc: String::new(),
            name_color: String::new(),
            sub_skill1_name: String::new(),
            sub_skill1_desc: String::new(),
            sub_skill2_name: String::new(),
            sub_skill2_desc: String::new(),
            sub_skill_owner_id: 0,
            ani_play_speed: 100,
            ani_burst_on_horse: String::new(),
            ani_end_on_horse: String::new(),
            ani_burst_not_on_horse: String::new(),
            ani_end_not_on_horse: String::new(),
            launcher_burst_sfx: Default::default(),
            launcher_end_sfx: Default::default(),
            target_sfx: Default::default(),
            persist_sfx: Default::default(),
            launcher_burst_sound: Default::default(),
            target_sound: Default::default(),
            persist_sound: Default::default(),
            blade: String::new(),
            blade_ani: String::new(),
            blade_mtl: String::new(),
            blur_num: 0,
            blur_interval: 0,
        }
    }
}

/// Active skill table parsed from `\settings\skill\skills.txt`.
#[derive(Debug, Clone, Default)]
pub struct SkillTable {
    skills: HashMap<u16, SkillDef>,
    combat_rows: HashMap<u16, SkillCombatRow>,
    display_names: HashMap<u16, String>,
    learning_details: HashMap<u16, String>,
    icon_paths: HashMap<u16, Vec<u8>>,
    resource_entries: HashMap<u16, SkillResourceEntry>,
    branch_skills: HashMap<u32, Vec<u16>>,
    common_movement_skill: Option<u16>,
    default_normal_skills: [Option<u16>; 16],
    special_states: SpecialStateTable,
    skill_adjusts: SkillAdjustTable,
}

struct HeaderColumns {
    id: usize,
    name: Option<usize>,
    skill_type: Option<usize>,
    style1: Option<usize>,
    route: Option<usize>,
    max_level: Option<usize>,
    max_expand_level: Option<usize>,
    use_range: Option<usize>,
    burst_time: Option<usize>,
    burst_speed: Option<usize>,
    missile_id: Option<usize>,
    missile_wait_time: Option<usize>,
    missile_num: Option<usize>,
    missiles_form: Option<usize>,
    missle_reference_frame: Option<usize>,
    missle_generate_order: Option<usize>,
    missle_relative_pos_type: Option<usize>,
    missle_generate_data: Option<usize>,
    next_skill_id: Option<usize>,
    next_skill_wait_time: Option<usize>,
    following_skill_id: Option<usize>,
    following_skill_burst_mode: Option<usize>,
    following_skill_target_type: Option<usize>,
    sub_skill1_id: Option<usize>,
    sub_skill2_id: Option<usize>,
    series: Option<usize>,
    move_type: Option<usize>,
    weapon_limit: Option<usize>,
    horse_limit: Option<usize>,
    cast_in_city: Option<usize>,
    cast_in_left_key: Option<usize>,
    poison_flag: Option<usize>,
    missle_stop_when_move: Option<usize>,
    damage_type: Option<usize>,
    target_type: Option<usize>,
    valid_object: Option<usize>,
    effect_radius: Option<usize>,
    ankylose_time: Option<usize>,
    ankylose_speed: Option<usize>,
    lvl_set_script: Option<usize>,
    default_attribs: [Option<usize>; MAX_DEFAULT_ATTRIBS],
    default_values: [Option<usize>; MAX_DEFAULT_ATTRIBS],
}

impl HeaderColumns {
    fn from_header_line(header_line: &[u8]) -> Option<Self> {
        let mut col_id = None;
        let mut name_col = None;
        let mut skill_type = None;
        let mut style1 = None;
        let mut route = None;
        let mut max_level = None;
        let mut max_expand_level = None;
        let mut use_range = None;
        let mut burst_time = None;
        let mut burst_speed = None;
        let mut missile_id = None;
        let mut missile_wait_time = None;
        let mut missile_num = None;
        let mut missiles_form = None;
        let mut missle_reference_frame = None;
        let mut missle_generate_order = None;
        let mut missle_relative_pos_type = None;
        let mut missle_generate_data = None;
        let mut next_skill_id = None;
        let mut next_skill_wait_time = None;
        let mut following_skill_id = None;
        let mut following_skill_burst_mode = None;
        let mut following_skill_target_type = None;
        let mut sub_skill1_id = None;
        let mut sub_skill2_id = None;
        let mut series = None;
        let mut move_type = None;
        let mut weapon_limit = None;
        let mut horse_limit = None;
        let mut cast_in_city = None;
        let mut cast_in_left_key = None;
        let mut poison_flag = None;
        let mut missle_stop_when_move = None;
        let mut damage_type = None;
        let mut target_type = None;
        let mut valid_object = None;
        let mut effect_radius = None;
        let mut ankylose_time = None;
        let mut ankylose_speed = None;
        let mut lvl_set_script = None;
        let mut default_attribs = [None; MAX_DEFAULT_ATTRIBS];
        let mut default_values = [None; MAX_DEFAULT_ATTRIBS];

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let name = String::from_utf8_lossy(cell);
            let trimmed = name.trim();
            match trimmed {
                "ID" => col_id = Some(idx),
                "Name" => name_col = Some(idx),
                "Type" => skill_type = Some(idx),
                "Style1" => style1 = Some(idx),
                "Route" => route = Some(idx),
                "MaxLevel" => max_level = Some(idx),
                "MaxExpandLevel" => max_expand_level = Some(idx),
                "UseRange" => use_range = Some(idx),
                "BurstTime" => burst_time = Some(idx),
                "BurstSpeed" => burst_speed = Some(idx),
                "MissleID" => missile_id = Some(idx),
                "MissleWaitTime" => missile_wait_time = Some(idx),
                "MissleNum" => missile_num = Some(idx),
                "MisslesForm" => missiles_form = Some(idx),
                "MissleReferenceFrame" => missle_reference_frame = Some(idx),
                "MissleGenerateOrder" => missle_generate_order = Some(idx),
                "MissleRelativePosType" => missle_relative_pos_type = Some(idx),
                "MissleGenerateData" => missle_generate_data = Some(idx),
                "NextSkillID" => next_skill_id = Some(idx),
                "NextSkillWaitTime" => next_skill_wait_time = Some(idx),
                "FollowingSkillID" => following_skill_id = Some(idx),
                "FollowingSkillBurstMode" => following_skill_burst_mode = Some(idx),
                "FollowingSkillTargetType" => following_skill_target_type = Some(idx),
                "SubSkill1ID" => sub_skill1_id = Some(idx),
                "SubSkill2ID" => sub_skill2_id = Some(idx),
                "Series" => series = Some(idx),
                "MoveType" => move_type = Some(idx),
                "WeaponLimit" => weapon_limit = Some(idx),
                "HorseLimit" => horse_limit = Some(idx),
                "CastInCity" => cast_in_city = Some(idx),
                "CastInLeftKey" => cast_in_left_key = Some(idx),
                "PoisonFlag" => poison_flag = Some(idx),
                "MissleStopWhenMove" => missle_stop_when_move = Some(idx),
                "DamageType" => damage_type = Some(idx),
                "TargetType" => target_type = Some(idx),
                "ValidObject" => valid_object = Some(idx),
                "EffectRadius" => effect_radius = Some(idx),
                "AnkyloseTime" => ankylose_time = Some(idx),
                "AnkyloseSpeed" => ankylose_speed = Some(idx),
                "LvlSetScript" => lvl_set_script = Some(idx),
                _ => {
                    if let Some(rest) = trimmed.strip_prefix("DefaultAttrib") {
                        if let Ok(n) = rest.parse::<usize>() {
                            if (1..=MAX_DEFAULT_ATTRIBS).contains(&n) {
                                default_attribs[n - 1] = Some(idx);
                            }
                        }
                    } else if let Some(rest) = trimmed.strip_prefix("DefaultValue") {
                        if let Ok(n) = rest.parse::<usize>() {
                            if (1..=MAX_DEFAULT_ATTRIBS).contains(&n) {
                                default_values[n - 1] = Some(idx);
                            }
                        }
                    }
                }
            }
        }

        Some(Self {
            id: col_id?,
            name: name_col,
            skill_type,
            style1,
            route,
            max_level,
            max_expand_level,
            use_range,
            burst_time,
            burst_speed,
            missile_id,
            missile_wait_time,
            missile_num,
            missiles_form,
            missle_reference_frame,
            missle_generate_order,
            missle_relative_pos_type,
            missle_generate_data,
            next_skill_id,
            next_skill_wait_time,
            following_skill_id,
            following_skill_burst_mode,
            following_skill_target_type,
            sub_skill1_id,
            sub_skill2_id,
            series,
            move_type,
            weapon_limit,
            horse_limit,
            cast_in_city,
            cast_in_left_key,
            poison_flag,
            missle_stop_when_move,
            damage_type,
            target_type,
            valid_object,
            effect_radius,
            ankylose_time,
            ankylose_speed,
            lvl_set_script,
            default_attribs,
            default_values,
        })
    }
}

impl SkillTable {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            skills: HashMap::new(),
            combat_rows: HashMap::new(),
            display_names: HashMap::new(),
            learning_details: HashMap::new(),
            icon_paths: HashMap::new(),
            resource_entries: HashMap::new(),
            branch_skills: HashMap::new(),
            common_movement_skill: None,
            default_normal_skills: [None; 16],
            special_states: SpecialStateTable::default(),
            skill_adjusts: SkillAdjustTable::default(),
        }
    }

    /// Initializes the world skill catalog from the selected profile. Legacy anchor: 0x0046c051.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let bytes = super::load_tab_bytes_with_fallback(
            vfs,
            "\\settings\\skill\\skills.txt",
            "settings/skill/skills.txt",
        )?;
        let mut table = Self::parse_raw_bytes(&bytes);
        if let Ok(detail_bytes) = vfs.read_file_by_hash(0x8371_fe2b) {
            table.learning_details = parse_learning_details(&detail_bytes);
        }
        match super::load_tab_bytes_with_fallback(vfs, SKILL_RES_WIN, SKILL_RES_UNIX) {
            Ok(res_bytes) => {
                table.load_skill_res_bytes(&res_bytes);
            }
            Err(CombatError::Data(jx2_data::DataError::FileNotFound(_))) => {}
            Err(err) => return Err(err),
        }
        let mut loaded_hashes = HashSet::new();
        for &hash in &SKILL_BRANCH_HASHES {
            if !loaded_hashes.insert(hash) {
                continue;
            }
            let Ok(branch_bytes) = vfs.read_file_by_hash(hash) else {
                continue;
            };
            let Ok(doc) = jx2_data::IniDocument::parse(&String::from_utf8_lossy(&branch_bytes))
            else {
                continue;
            };
            let Some(skill_num) = doc
                .get_u32("Main", "SkillNum")
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| n <= doc.sections().len())
            else {
                continue;
            };
            let mut ids = Vec::with_capacity(skill_num);
            for idx in 0..skill_num {
                let Some(skill_id) = doc
                    .get_u32(&format!("SkillBox_{idx}"), "SkillId")
                    .and_then(|id| u16::try_from(id).ok())
                    .filter(|&id| id > 0)
                else {
                    continue;
                };
                if !ids.contains(&skill_id) {
                    ids.push(skill_id);
                }
            }
            table.branch_skills.insert(hash, ids);
        }
        if let Ok(move_bytes) = vfs.read_file_by_hash(COMMON_MOVEMENT_SKILL_HASH) {
            if let Ok(doc) = jx2_data::IniDocument::parse(&String::from_utf8_lossy(&move_bytes)) {
                table.common_movement_skill = doc
                    .get_u32("SkillBox_Jump", "SkillId")
                    .and_then(|id| u16::try_from(id).ok())
                    .filter(|&id| id > 0);
            }
        }
        table.special_states = SpecialStateTable::from_vfs(vfs)?;
        table.skill_adjusts = SkillAdjustTable::from_vfs(vfs)?;
        Ok(table)
    }

    /// Loads verified combat skill definition rows using the selected VFS profile. Legacy anchor: 0x0046c010.
    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Self::empty();
        };

        let Some(cols) = HeaderColumns::from_header_line(header_line) else {
            return Self::empty();
        };

        let mut skills = HashMap::new();
        let mut combat_rows = HashMap::new();
        let mut display_names = HashMap::new();
        let mut default_normal_skills = [None; 16];

        for raw in lines {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let id = parse_cell_i32(&cells, cols.id, -1);
            if id <= 0 || id >= 0x10000 {
                continue;
            }
            let id_u16 = id as u16;
            if let Some(name_idx) = cols.name {
                if let Some(raw_name) = cells.get(name_idx).copied() {
                    let trimmed_name = trim_ascii_whitespace(raw_name);
                    if !trimmed_name.is_empty() {
                        let decoded = jx2_data::encoding::decode_text(trimmed_name);
                        let clean_name = decoded.trim();
                        if !clean_name.is_empty() {
                            display_names.insert(id_u16, clean_name.to_owned());
                        }
                    }
                }
            }
            let skill_type = cols
                .skill_type
                .map_or(-2, |idx| parse_cell_i32(&cells, idx, -2));
            let style1 = cols.style1.map_or(0, |idx| parse_cell_i32(&cells, idx, 0));
            let route = cols.route.map_or(0, |idx| parse_cell_i32(&cells, idx, 0));
            let type_mod = skill_type % 100;
            if type_mod <= -2 || type_mod >= 51 {
                continue;
            }

            let max_level = cols
                .max_level
                .map_or(20, |idx| parse_cell_i32(&cells, idx, 20));
            let max_expand_level = cols
                .max_expand_level
                .map_or(max_level, |idx| parse_cell_i32(&cells, idx, max_level));

            let missile_id_raw = cols
                .missile_id
                .map_or(0, |idx| parse_cell_i32(&cells, idx, 0));
            let missile_id = u16::try_from(missile_id_raw).unwrap_or(0);

            let lvl_set_script_raw = cols
                .lvl_set_script
                .and_then(|idx| cells.get(idx).copied())
                .map(|raw_cell| trim_ascii_whitespace(raw_cell).to_vec())
                .unwrap_or_default();

            let mut default_attribs = Vec::new();
            for i in 0..MAX_DEFAULT_ATTRIBS {
                let Some(attr_idx) = cols.default_attribs[i] else {
                    continue;
                };
                let Some(raw_attr) = cells.get(attr_idx).copied() else {
                    continue;
                };
                let trimmed_attr = trim_ascii_whitespace(raw_attr);
                if trimmed_attr.is_empty() {
                    continue;
                }
                let attr_name = String::from_utf8_lossy(trimmed_attr).into_owned();
                let value =
                    cols.default_values[i].map_or(0, |val_idx| parse_cell_i32(&cells, val_idx, 0));
                default_attribs.push((attr_name, value));
            }

            let weapon_limit = cols
                .weapon_limit
                .map_or(-1, |idx| parse_cell_i32(&cells, idx, -1));
            let horse_limit = cols.horse_limit.map_or(0, |idx| {
                u8::try_from(parse_cell_i32(&cells, idx, 0)).unwrap_or(0)
            });
            let cast_in_city = cols
                .cast_in_city
                .is_none_or(|idx| parse_cell_i32(&cells, idx, 1) != 0);
            let cast_in_left_key = cols
                .cast_in_left_key
                .is_some_and(|idx| parse_cell_i32(&cells, idx, 0) != 0);

            if skill_type == -1 {
                for dt in 0..16u32 {
                    if weapon_limit == (1i32 << dt) {
                        default_normal_skills[dt as usize].get_or_insert(id_u16);
                    }
                }
            }

            skills.insert(
                id_u16,
                SkillDef {
                    id: id_u16,
                    skill_type,
                    style1,
                    route,
                    max_level,
                    max_expand_level,
                },
            );
            combat_rows.insert(
                id_u16,
                SkillCombatRow {
                    use_range: cols
                        .use_range
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    burst_time: cols
                        .burst_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    burst_speed: cols
                        .burst_speed
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missile_id,
                    missile_wait_time: cols
                        .missile_wait_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missile_num: cols
                        .missile_num
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missiles_form: cols
                        .missiles_form
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missle_reference_frame: cols
                        .missle_reference_frame
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missle_generate_order: cols
                        .missle_generate_order
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missle_relative_pos_type: cols
                        .missle_relative_pos_type
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missle_generate_data: cols
                        .missle_generate_data
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    next_skill_id: cols.next_skill_id.map_or(0, |idx| {
                        u16::try_from(parse_cell_i32(&cells, idx, 0)).unwrap_or(0)
                    }),
                    next_skill_wait_time: cols
                        .next_skill_wait_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    following_skill_id: cols.following_skill_id.map_or(0, |idx| {
                        u16::try_from(parse_cell_i32(&cells, idx, 0)).unwrap_or(0)
                    }),
                    following_skill_burst_mode: cols
                        .following_skill_burst_mode
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    following_skill_target_type: cols
                        .following_skill_target_type
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    sub_skill1_id: cols.sub_skill1_id.map_or(0, |idx| {
                        u16::try_from(parse_cell_i32(&cells, idx, 0)).unwrap_or(0)
                    }),
                    sub_skill2_id: cols.sub_skill2_id.map_or(0, |idx| {
                        u16::try_from(parse_cell_i32(&cells, idx, 0)).unwrap_or(0)
                    }),
                    series: cols.series.map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    move_type: cols
                        .move_type
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    weapon_limit,
                    horse_limit,
                    cast_in_city,
                    cast_in_left_key,
                    poison_flag: cols
                        .poison_flag
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missle_stop_when_move: cols
                        .missle_stop_when_move
                        .is_some_and(|idx| parse_cell_i32(&cells, idx, 0) != 0),
                    damage_type: cols
                        .damage_type
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    target_type: cols
                        .target_type
                        .map_or(2, |idx| parse_cell_i32(&cells, idx, 2)),
                    valid_object: cols
                        .valid_object
                        .map_or(0, |idx| parse_cell_u32(&cells, idx, 0)),
                    effect_radius: cols
                        .effect_radius
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    ankylose_time: cols
                        .ankylose_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    ankylose_speed: cols
                        .ankylose_speed
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    lvl_set_script_raw,
                    default_attribs,
                },
            );
        }

        Self {
            skills,
            combat_rows,
            display_names,
            learning_details: HashMap::new(),
            icon_paths: HashMap::new(),
            resource_entries: HashMap::new(),
            branch_skills: HashMap::new(),
            common_movement_skill: None,
            default_normal_skills,
            special_states: SpecialStateTable::default(),
            skill_adjusts: SkillAdjustTable::default(),
        }
    }

    /// Parses `\settings\skill\skills.txt` with acceptance bounds:
    /// `0 < ID < 0x10000` and `-2 < (Type % 100) < 51`.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        Self::parse_raw_bytes(bytes)
    }

    pub fn insert(&mut self, skill: SkillDef) {
        self.skills.insert(skill.id, skill);
    }

    pub fn insert_combat_row(&mut self, id: u16, row: SkillCombatRow) {
        self.combat_rows.insert(id, row);
    }

    #[must_use]
    pub fn special_states(&self) -> &SpecialStateTable {
        &self.special_states
    }

    pub fn set_special_states(&mut self, special_states: SpecialStateTable) {
        self.special_states = special_states;
    }

    /// Exposed as public API for FEAT-13; runtime `[KNpc+0x39a8]` sync consumer is deferred.
    #[must_use]
    pub fn skill_adjusts(&self) -> &SkillAdjustTable {
        &self.skill_adjusts
    }

    #[must_use]
    pub fn get(&self, id: u16) -> Option<&SkillDef> {
        self.skills.get(&id)
    }

    #[must_use]
    pub fn combat_row(&self, id: u16) -> Option<&SkillCombatRow> {
        self.combat_rows.get(&id)
    }

    /// Walks the `NextSkillID` chain starting from `root_skill_id` with cycle protection.
    #[must_use]
    pub fn resolve_next_skill_chain(&self, root_skill_id: u16) -> Vec<SkillChainStep> {
        let mut steps = Vec::new();
        let mut visited = HashSet::new();
        visited.insert(root_skill_id);
        let mut cur_id = root_skill_id;
        while let Some(row) = self.combat_rows.get(&cur_id) {
            let next_id = row.next_skill_id;
            if next_id == 0 || !visited.insert(next_id) {
                break;
            }
            steps.push(SkillChainStep {
                skill_id: next_id,
                wait_time: row.next_skill_wait_time,
            });
            cur_id = next_id;
        }
        steps
    }

    /// Returns non-zero `SubSkill1ID` / `SubSkill2ID` entries declared on `skill_id`.
    #[must_use]
    pub fn resolve_sub_skills(&self, skill_id: u16) -> Vec<u16> {
        let Some(row) = self.combat_rows.get(&skill_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for sub_id in [row.sub_skill1_id, row.sub_skill2_id] {
            if sub_id != 0 && !out.contains(&sub_id) {
                out.push(sub_id);
            }
        }
        out
    }

    /// Resolves `NextSkillID`, `FollowingSkillID`, and `SubSkill1..2ID` links for `root_skill_id`.
    #[must_use]
    pub fn resolve_skill_chain(&self, root_skill_id: u16) -> Option<SkillChainResolution> {
        let row = self.combat_rows.get(&root_skill_id)?;
        let following_skill = (row.following_skill_id != 0).then_some(FollowingSkillLink {
            skill_id: row.following_skill_id,
            burst_mode: row.following_skill_burst_mode,
            target_type: row.following_skill_target_type,
        });
        Some(SkillChainResolution {
            root_skill_id,
            next_chain: self.resolve_next_skill_chain(root_skill_id),
            following_skill,
            sub_skills: self.resolve_sub_skills(root_skill_id),
        })
    }

    /// Finds all skills in the table that reference `target_skill_id` via `NextSkillID`,
    /// `FollowingSkillID`, `SubSkill1..2ID`, or `skill_res.txt` `SubSkillOwnerID`.
    #[must_use]
    pub fn reverse_chain_links(&self, target_skill_id: u16) -> SkillReverseLinks {
        let mut links = SkillReverseLinks::default();
        if target_skill_id == 0 {
            return links;
        }
        for (&src_id, row) in &self.combat_rows {
            if row.next_skill_id == target_skill_id {
                links.next_from.push(src_id);
            }
            if row.following_skill_id == target_skill_id {
                links.following_from.push(src_id);
            }
            if row.sub_skill1_id == target_skill_id || row.sub_skill2_id == target_skill_id {
                links.sub_skill_of.push(src_id);
            }
        }
        if let Some(entry) = self.resource_entries.get(&target_skill_id) {
            if entry.sub_skill_owner_id != 0 {
                links.resource_owner_ids.push(entry.sub_skill_owner_id);
            }
        }
        links.next_from.sort_unstable();
        links.following_from.sort_unstable();
        links.sub_skill_of.sort_unstable();
        links.resource_owner_ids.sort_unstable();
        links
    }

    /// Returns sorted deduplicated skill IDs that chain into `target_skill_id` via `NextSkillID`,
    /// `FollowingSkillID`, or `SubSkill1..2ID`.
    #[must_use]
    pub fn skills_chaining_to(&self, target_skill_id: u16) -> Vec<u16> {
        let links = self.reverse_chain_links(target_skill_id);
        let mut all = links.next_from;
        all.extend(links.following_from);
        all.extend(links.sub_skill_of);
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Returns sorted deduplicated owner skill IDs for a sub-skill (`SubSkill1..2ID` + `SubSkillOwnerID`).
    #[must_use]
    pub fn owner_skill_ids(&self, sub_skill_id: u16) -> Vec<u16> {
        let links = self.reverse_chain_links(sub_skill_id);
        let mut owners = links.sub_skill_of;
        owners.extend(links.resource_owner_ids);
        owners.sort_unstable();
        owners.dedup();
        owners
    }

    /// Returns the localized `skills.txt` display name for `skill_id` (`0x0046c3a4..0x0046c420`).
    #[must_use]
    pub fn display_name(&self, skill_id: u16) -> Option<&str> {
        self.display_names.get(&skill_id).map(String::as_str)
    }

    /// Returns the formatted `0x8371_fe2b` learning description for `skill_id` (`0x004627be`, `0x006d7180`).
    #[must_use]
    pub fn learning_details(&self, skill_id: u16) -> Option<&str> {
        self.learning_details.get(&skill_id).map(String::as_str)
    }

    /// Returns the raw GBK `.spr` path (`\uimage\技能图标\` + `skill_res.txt` col 37) for `skill_id`.
    #[must_use]
    pub fn icon_path_bytes(&self, skill_id: u16) -> Option<&[u8]> {
        self.icon_paths.get(&skill_id).map(Vec::as_slice)
    }

    /// Returns the decoded `skill_res.txt` tooltip, animation, SFX, and blade metadata for `skill_id`.
    #[must_use]
    pub fn resource_entry(&self, skill_id: u16) -> Option<&SkillResourceEntry> {
        self.resource_entries.get(&skill_id)
    }

    /// Parses `\settings\skill\skill_res.txt` bytes and populates icon paths and tooltip, animation, SFX, and blade entries.
    pub fn load_skill_res_bytes(&mut self, bytes: &[u8]) {
        let (icons, entries) = parse_skill_res(bytes);
        self.icon_paths = icons;
        self.resource_entries = entries;
    }

    /// Returns the F5 layout hash for `route`, defaulting to the no-route layout (`0xdb793830`).
    #[must_use]
    pub fn branch_layout_hash(route: u8) -> u32 {
        SKILL_BRANCH_HASHES
            .get(usize::from(route))
            .copied()
            .unwrap_or(SKILL_BRANCH_HASHES[0])
    }

    /// Returns the ordered skill IDs for `route` (`0..=32`) from the loaded S3 branch layout (`0x008fdbe8`).
    #[must_use]
    pub fn branch_skill_ids(&self, route: u8) -> Option<&[u16]> {
        let &hash = SKILL_BRANCH_HASHES.get(usize::from(route))?;
        self.branch_skills.get(&hash).map(Vec::as_slice)
    }

    /// Returns the common movement skill ID (`SkillBox_Jump.SkillId` in `0xedd1_0ced`).
    #[must_use]
    pub fn common_movement_skill_id(&self) -> Option<u16> {
        self.common_movement_skill
    }

    /// Returns whether `skill_id` can be bound to the Left skill slot (`0x0051a510`).
    #[must_use]
    pub fn is_left_selectable(&self, skill_id: u16) -> bool {
        let Some(def) = self.skills.get(&skill_id) else {
            return false;
        };
        if def.skill_type == -1 || matches!(def.skill_type % 100, 0 | 3 | 6 | 25) {
            return false;
        }
        self.combat_rows
            .get(&skill_id)
            .is_some_and(|row| row.cast_in_left_key)
    }

    /// Returns whether `skill_id` can be bound to the Right skill slot (`0x0051a270`).
    #[must_use]
    pub fn is_right_selectable(&self, skill_id: u16) -> bool {
        self.skills
            .get(&skill_id)
            .is_some_and(|def| !matches!(def.skill_type % 100, -1 | 0 | 3 | 6 | 25))
    }

    /// Returns whether `skill_id` may be cast inside city/peace zones (`skills.txt` `CastInCity`).
    #[must_use]
    pub fn cast_in_city(&self, skill_id: u16) -> bool {
        self.combat_rows
            .get(&skill_id)
            .is_none_or(|row| row.cast_in_city)
    }

    /// Returns the default `Type == -1` normal-attack skill ID for `weapon_detail_type` (`0x005058b0`).
    #[must_use]
    pub fn default_normal_skill_for_weapon(&self, weapon_detail_type: Option<u16>) -> u16 {
        let slot = match weapon_detail_type {
            None => 15,
            Some(dt) if usize::from(dt) < 16 => usize::from(dt),
            Some(_) => return 1,
        };
        self.default_normal_skills[slot].unwrap_or(1)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Checks whether `skill_id` and `skill_level` are valid (`1 <= skill_level <= MaxExpandLevel`).
    #[must_use]
    pub fn is_valid_skill_level(&self, skill_id: u16, skill_level: u8) -> bool {
        if skill_id == 0 || skill_level == 0 {
            return false;
        }
        self.skills
            .get(&skill_id)
            .is_some_and(|def| i32::from(skill_level) <= def.max_expand_level)
    }

    /// Resolves the verified static defaults and level callback values for a skill. Legacy anchor: 0x0059b140.
    pub fn resolve_level(
        &self,
        vfs: &VirtualFileSystem,
        skill_id: u16,
        level: u8,
    ) -> Result<SkillLevelData, CombatError> {
        let Some(def) = self.skills.get(&skill_id) else {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        };
        let Some(row) = self.combat_rows.get(&skill_id) else {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        };
        if level == 0 || i32::from(level) > def.max_expand_level {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        }

        if row.lvl_set_script_raw.is_empty() {
            return resolve_level_from_script(skill_id, level, def, row, None);
        }

        let script_bytes = read_script_bytes(vfs, &row.lvl_set_script_raw).map_err(|_| {
            CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "missing LvlSetScript".into(),
            }
        })?;
        resolve_level_from_script_with_vfs(
            skill_id,
            level,
            def,
            row,
            Some(&script_bytes),
            Some(vfs),
        )
    }
}

/// Reads a skill script from `vfs` using raw GBK path bytes for PAK hash lookup and decoded path for disk lookup.
pub fn read_script_bytes(vfs: &VirtualFileSystem, raw_path: &[u8]) -> Result<Vec<u8>, CombatError> {
    let hash = jx2_vfs::hash_bytes(raw_path);
    let decoded = match std::str::from_utf8(raw_path) {
        Ok(s) => std::borrow::Cow::Borrowed(s),
        Err(_) => std::borrow::Cow::Owned(jx2_data::decode_text_with(
            raw_path,
            jx2_data::TextEncoding::Gbk,
        )),
    };

    let result = match vfs.find_mode() {
        FindFileMode::DiskFirst => vfs
            .read_file(&decoded)
            .or_else(|_| vfs.read_file_by_hash(hash)),
        FindFileMode::PakFirst => vfs
            .read_file_by_hash(hash)
            .or_else(|_| vfs.read_file(&decoded)),
    };

    result.map_err(CombatError::Vfs)
}

/// Resolves the legacy caster `.ani` clip name (`KSkillRes::GetAniName` at `0x00463760` + `KNpc::UpdateAction` at `0x004a1aaa..0x004a1f77`).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn resolve_skill_ani_name(
    entry: &SkillResourceEntry,
    mounted: bool,
    is_end_stage: bool,
    weapon_variant: usize,
    is_crit: bool,
    is_self_target: bool,
    style: i32,
    combo_index: usize,
    variant_seed: usize,
) -> Option<String> {
    let raw = match (mounted, is_end_stage) {
        (true, false) => entry.ani_burst_on_horse.as_str(),
        (true, true) => entry.ani_end_on_horse.as_str(),
        (false, false) => entry.ani_burst_not_on_horse.as_str(),
        (false, true) => entry.ani_end_not_on_horse.as_str(),
    }
    .trim();
    if raw.is_empty() {
        return None;
    }

    let expanded = if let Some(verbatim) = raw.strip_prefix('*') {
        if verbatim.is_empty() {
            return None;
        }
        verbatim.to_owned()
    } else if let Some(zero_pos) = raw.find('0') {
        let after_zero = &raw[zero_pos + 1..];
        let digit_len = after_zero
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digit_len > 0 {
            let n = after_zero[..digit_len].parse::<usize>().unwrap_or(0);
            if n > 0 {
                let chosen = variant_seed % n;
                format!("{}{chosen}", &raw[..zero_pos + 1])
            } else {
                raw.to_owned()
            }
        } else {
            raw.to_owned()
        }
    } else {
        raw.to_owned()
    };

    let weapon_selected = if expanded.contains('|') {
        expanded
            .split('|')
            .filter(|part| !part.is_empty())
            .nth(weapon_variant)?
            .trim()
    } else {
        expanded.as_str()
    };
    if weapon_selected.is_empty() {
        return None;
    }

    let final_clip = if weapon_selected.contains(',') {
        let (comma_source, token_idx) = if style == 0 {
            (weapon_selected, usize::from(!is_crit))
        } else if let Some(stripped) = weapon_selected.strip_prefix(':') {
            (stripped, combo_index)
        } else if style == 0x0b {
            (weapon_selected, usize::from(!is_self_target))
        } else {
            (weapon_selected, 0)
        };
        comma_source
            .split(',')
            .filter(|part| !part.is_empty())
            .nth(token_idx)?
            .trim()
            .to_owned()
    } else {
        weapon_selected.to_owned()
    };

    (!final_clip.is_empty()).then_some(final_clip)
}

/// Resolves a raw `skill_res.txt` / `missle_res.txt` sound cell into `(raw_gbk_vfs_path, looping)`.
/// See docs/evidence/combat-skill-and-npc-action-sfx.md.
#[must_use]
pub fn resolve_combat_sound_path(
    raw_cell: &[u8],
    crit: bool,
    variant_seed: usize,
) -> Option<(Vec<u8>, bool)> {
    let trimmed = trim_ascii_whitespace(raw_cell);
    if trimmed.is_empty() {
        return None;
    }

    let mut parts = trimmed.split(|&b| b == b',');
    let first = parts.next().map(trim_ascii_whitespace).unwrap_or_default();
    let second = parts.next().map(trim_ascii_whitespace).unwrap_or_default();
    let mut token = if crit && !second.is_empty() {
        second
    } else {
        first
    };
    if token.is_empty() {
        return None;
    }

    let mut looping = false;
    if let Some(stripped) = token.strip_suffix(b"+") {
        looping = true;
        token = trim_ascii_whitespace(stripped);
        if token.is_empty() {
            return None;
        }
    }

    let resolved_rel = if token.ends_with(b"-") {
        if token.len() >= 6 {
            let suffix = &token[token.len() - 6..];
            let digit_len = suffix.iter().take_while(|b| b.is_ascii_digit()).count();
            let count = std::str::from_utf8(&suffix[..digit_len])
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            if count > 0 {
                let mut buf = Vec::with_capacity(token.len() + 4);
                buf.extend_from_slice(&token[..token.len() - 6]);
                buf.extend_from_slice(format!("{}.wav", variant_seed % count).as_bytes());
                buf
            } else {
                token[..token.len() - 1].to_vec()
            }
        } else {
            token[..token.len() - 1].to_vec()
        }
    } else {
        token.to_vec()
    };

    if resolved_rel.is_empty() {
        return None;
    }

    const SOUND_ROOT_WIN: &[u8] = b"\\sound\\";
    const SOUND_ROOT_UNIX: &[u8] = b"/sound/";

    let full_path = if resolved_rel.len() >= SOUND_ROOT_WIN.len()
        && (resolved_rel[..SOUND_ROOT_WIN.len()].eq_ignore_ascii_case(SOUND_ROOT_WIN)
            || resolved_rel[..SOUND_ROOT_UNIX.len()].eq_ignore_ascii_case(SOUND_ROOT_UNIX))
    {
        resolved_rel
    } else {
        let trimmed_rel = resolved_rel
            .iter()
            .position(|&b| b != b'\\' && b != b'/')
            .map(|idx| &resolved_rel[idx..])
            .unwrap_or_default();
        if trimmed_rel.is_empty() {
            return None;
        }
        let mut buf = Vec::with_capacity(COMBAT_SOUND_PREFIX_GBK.len() + trimmed_rel.len());
        buf.extend_from_slice(COMBAT_SOUND_PREFIX_GBK);
        buf.extend_from_slice(trimmed_rel);
        buf
    };

    Some((full_path, looping))
}

fn decode_res_cell(cells: &[&[u8]], col: Option<usize>) -> String {
    let Some(raw) = col.and_then(|idx| cells.get(idx).copied()) else {
        return String::new();
    };
    let trimmed = trim_ascii_whitespace(raw);
    if trimmed.is_empty() {
        return String::new();
    }
    jx2_data::encoding::decode_text(trimmed).trim().to_owned()
}

fn decode_res_gbk_cell(cells: &[&[u8]], col: Option<usize>) -> String {
    let Some(raw) = col.and_then(|idx| cells.get(idx).copied()) else {
        return String::new();
    };
    let trimmed = trim_ascii_whitespace(raw);
    if trimmed.is_empty() {
        return String::new();
    }
    match std::str::from_utf8(trimmed) {
        Ok(utf8) => utf8.trim().to_owned(),
        Err(_) => jx2_data::decode_text_with(trimmed, jx2_data::TextEncoding::Gbk)
            .trim()
            .to_owned(),
    }
}

fn raw_res_bytes(cells: &[&[u8]], col: Option<usize>) -> Vec<u8> {
    col.and_then(|idx| cells.get(idx).copied())
        .map(trim_ascii_whitespace)
        .filter(|raw| !raw.is_empty())
        .map(|raw| raw.to_vec())
        .unwrap_or_default()
}

fn parse_sfx_slot(
    cells: &[&[u8]],
    path_col: Option<usize>,
    pos_col: Option<usize>,
    wait_col: Option<usize>,
) -> SkillSfxSlot {
    let raw_path = raw_res_bytes(cells, path_col);
    let pos = pos_col.map_or(0, |idx| {
        u8::try_from(parse_cell_i32(cells, idx, -1).max(0)).unwrap_or(0)
    });
    let waittime_ticks = wait_col.map_or(0, |idx| {
        u16::try_from(parse_cell_i32(cells, idx, 0).unsigned_abs()).unwrap_or(u16::MAX)
    });
    SkillSfxSlot {
        raw_path,
        pos,
        waittime_ticks,
    }
}

fn parse_sound_slot(
    cells: &[&[u8]],
    path_col: Option<usize>,
    wait_col: Option<usize>,
) -> SkillSoundSlot {
    let raw_path = raw_res_bytes(cells, path_col);
    let waittime_ticks = wait_col.map_or(0, |idx| {
        parse_cell_i32(cells, idx, 0).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    });
    SkillSoundSlot {
        raw_path,
        waittime_ticks,
    }
}

fn parse_skill_res(bytes: &[u8]) -> (HashMap<u16, Vec<u8>>, HashMap<u16, SkillResourceEntry>) {
    let mut lines = bytes.split(|&b| b == b'\n');
    let Some(header_line) = lines.find_map(|raw| {
        let trimmed = trim_cr(raw);
        (!trimmed.is_empty()).then_some(trimmed)
    }) else {
        return (HashMap::new(), HashMap::new());
    };

    let mut id_col = None;
    let mut name_col = None;
    let mut type_col = None;
    let mut effect_desc_col = None;
    let mut ani_play_speed_col = None;
    let mut ani_burst_on_horse_col = None;
    let mut ani_end_on_horse_col = None;
    let mut ani_burst_not_on_horse_col = None;
    let mut ani_end_not_on_horse_col = None;
    let mut launcher_burst_sfx1_col = None;
    let mut launcher_burst_sfx1_pos_col = None;
    let mut launcher_burst_sfx1_wait_col = None;
    let mut launcher_burst_sfx2_col = None;
    let mut launcher_burst_sfx2_pos_col = None;
    let mut launcher_burst_sfx2_wait_col = None;
    let mut launcher_end_sfx_col = None;
    let mut launcher_end_sfx_pos_col = None;
    let mut launcher_end_sfx_wait_col = None;
    let mut target_sfx_col = None;
    let mut target_sfx_pos_col = None;
    let mut persist_sfx1_col = None;
    let mut persist_sfx1_pos_col = None;
    let mut persist_sfx2_col = None;
    let mut persist_sfx2_pos_col = None;
    let mut launcher_burst_sound1_col = None;
    let mut launcher_burst_sound1_wait_col = None;
    let mut launcher_burst_sound2_col = None;
    let mut launcher_burst_sound2_wait_col = None;
    let mut target_sound_col = None;
    let mut persist_sound_col = None;
    let mut blade_col = None;
    let mut blade_ani_col = None;
    let mut blade_mtl_col = None;
    let mut blur_num_col = None;
    let mut blur_interval_col = None;
    let mut icon_col = None;
    let mut desc_col = None;
    let mut name_color_col = None;
    let mut sub1_name_col = None;
    let mut sub1_desc_col = None;
    let mut sub2_name_col = None;
    let mut sub2_desc_col = None;
    let mut sub_skill_owner_id_col = None;

    for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
        match String::from_utf8_lossy(cell).trim() {
            "ID" => id_col = Some(idx),
            "Name" => name_col = Some(idx),
            "Type" => type_col = Some(idx),
            "EffectDesc" => effect_desc_col = Some(idx),
            "AniPlaySpeed" => ani_play_speed_col = Some(idx),
            "AniBurstSkillOnHorse" => ani_burst_on_horse_col = Some(idx),
            "AniEndSkillOnHorse" => ani_end_on_horse_col = Some(idx),
            "AniBurstSkillNotOnHorse" => ani_burst_not_on_horse_col = Some(idx),
            "AniEndSkillNotOnHorse" => ani_end_not_on_horse_col = Some(idx),
            "LauncherBurstSFX_1" => launcher_burst_sfx1_col = Some(idx),
            "LauncherBurstSFXPos_1" => launcher_burst_sfx1_pos_col = Some(idx),
            "LauncherBurstSFXWaittime_1" => launcher_burst_sfx1_wait_col = Some(idx),
            "LauncherBurstSFX_2" => launcher_burst_sfx2_col = Some(idx),
            "LauncherBurstSFXPos_2" => launcher_burst_sfx2_pos_col = Some(idx),
            "LauncherBurstSFXWaittime_2" => launcher_burst_sfx2_wait_col = Some(idx),
            "LauncherEndSFX" => launcher_end_sfx_col = Some(idx),
            "LauncherEndSFXPos" => launcher_end_sfx_pos_col = Some(idx),
            "LauncherEndSFXWaittime" => launcher_end_sfx_wait_col = Some(idx),
            "TargetSFX" => target_sfx_col = Some(idx),
            "TargetSFXPos" => target_sfx_pos_col = Some(idx),
            "PersistSFX_1" => persist_sfx1_col = Some(idx),
            "PersistSFXPos_1" => persist_sfx1_pos_col = Some(idx),
            "PersistSFX_2" => persist_sfx2_col = Some(idx),
            "PersistSFXPos_2" => persist_sfx2_pos_col = Some(idx),
            "LauncherBurstSound_1" => launcher_burst_sound1_col = Some(idx),
            "LauncherBurstSoundWaittime_1" => launcher_burst_sound1_wait_col = Some(idx),
            "LauncherBurstSound_2" => launcher_burst_sound2_col = Some(idx),
            "LauncherBurstSoundWaittime_2" => launcher_burst_sound2_wait_col = Some(idx),
            "TargetSound" => target_sound_col = Some(idx),
            "PersistSound" => persist_sound_col = Some(idx),
            "Blade" => blade_col = Some(idx),
            "BladeAni" => blade_ani_col = Some(idx),
            "BladeMtl" => blade_mtl_col = Some(idx),
            "BlurNum" => blur_num_col = Some(idx),
            "BlurInterval" => blur_interval_col = Some(idx),
            "Icon" => icon_col = Some(idx),
            "Desc" => desc_col = Some(idx),
            "NameColor" => name_color_col = Some(idx),
            "SubSkill1Name" => sub1_name_col = Some(idx),
            "SubSkill1Desc" => sub1_desc_col = Some(idx),
            "SubSkill2Name" => sub2_name_col = Some(idx),
            "SubSkill2Desc" => sub2_desc_col = Some(idx),
            "SubSkillOwnerID" => sub_skill_owner_id_col = Some(idx),
            _ => {}
        }
    }
    let id_col = id_col.unwrap_or(0);

    let mut icons = HashMap::new();
    let mut entries = HashMap::new();
    for raw in lines {
        let line = trim_cr(raw);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let id = parse_cell_i32(&cells, id_col, -1);
        if id <= 0 || id >= 0x10000 {
            continue;
        }
        let id_u16 = id as u16;

        if let Some(raw_icon) = icon_col
            .and_then(|idx| cells.get(idx).copied())
            .map(trim_ascii_whitespace)
            .filter(|raw| !raw.is_empty())
        {
            let full_path = if raw_icon.starts_with(b"\\") || raw_icon.starts_with(b"/") {
                raw_icon.to_vec()
            } else {
                let mut buf = Vec::with_capacity(SKILL_ICON_PREFIX_GBK.len() + raw_icon.len());
                buf.extend_from_slice(SKILL_ICON_PREFIX_GBK);
                buf.extend_from_slice(raw_icon);
                buf
            };
            icons.entry(id_u16).or_insert(full_path);
        }

        entries.entry(id_u16).or_insert_with(|| SkillResourceEntry {
            name: decode_res_cell(&cells, name_col),
            skill_type_text: decode_res_cell(&cells, type_col),
            effect_desc: decode_res_cell(&cells, effect_desc_col),
            desc: decode_res_cell(&cells, desc_col),
            name_color: decode_res_cell(&cells, name_color_col),
            sub_skill1_name: decode_res_cell(&cells, sub1_name_col),
            sub_skill1_desc: decode_res_cell(&cells, sub1_desc_col),
            sub_skill2_name: decode_res_cell(&cells, sub2_name_col),
            sub_skill2_desc: decode_res_cell(&cells, sub2_desc_col),
            sub_skill_owner_id: sub_skill_owner_id_col
                .and_then(|idx| u16::try_from(parse_cell_i32(&cells, idx, 0)).ok())
                .unwrap_or(0),
            ani_play_speed: ani_play_speed_col.map_or(100, |idx| parse_cell_i32(&cells, idx, 100)),
            ani_burst_on_horse: decode_res_gbk_cell(&cells, ani_burst_on_horse_col),
            ani_end_on_horse: decode_res_gbk_cell(&cells, ani_end_on_horse_col),
            ani_burst_not_on_horse: decode_res_gbk_cell(&cells, ani_burst_not_on_horse_col),
            ani_end_not_on_horse: decode_res_gbk_cell(&cells, ani_end_not_on_horse_col),
            launcher_burst_sfx: [
                parse_sfx_slot(
                    &cells,
                    launcher_burst_sfx1_col,
                    launcher_burst_sfx1_pos_col,
                    launcher_burst_sfx1_wait_col,
                ),
                parse_sfx_slot(
                    &cells,
                    launcher_burst_sfx2_col,
                    launcher_burst_sfx2_pos_col,
                    launcher_burst_sfx2_wait_col,
                ),
            ],
            launcher_end_sfx: parse_sfx_slot(
                &cells,
                launcher_end_sfx_col,
                launcher_end_sfx_pos_col,
                launcher_end_sfx_wait_col,
            ),
            target_sfx: parse_sfx_slot(&cells, target_sfx_col, target_sfx_pos_col, None),
            persist_sfx: [
                parse_sfx_slot(&cells, persist_sfx1_col, persist_sfx1_pos_col, None),
                parse_sfx_slot(&cells, persist_sfx2_col, persist_sfx2_pos_col, None),
            ],
            launcher_burst_sound: [
                parse_sound_slot(
                    &cells,
                    launcher_burst_sound1_col,
                    launcher_burst_sound1_wait_col,
                ),
                parse_sound_slot(
                    &cells,
                    launcher_burst_sound2_col,
                    launcher_burst_sound2_wait_col,
                ),
            ],
            target_sound: parse_sound_slot(&cells, target_sound_col, None),
            persist_sound: parse_sound_slot(&cells, persist_sound_col, None),
            blade: decode_res_gbk_cell(&cells, blade_col),
            blade_ani: decode_res_gbk_cell(&cells, blade_ani_col),
            blade_mtl: decode_res_gbk_cell(&cells, blade_mtl_col),
            blur_num: blur_num_col.map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
            blur_interval: blur_interval_col.map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
        });
    }
    (icons, entries)
}

fn parse_learning_details(bytes: &[u8]) -> HashMap<u16, String> {
    let mut lines = bytes.split(|&b| b == b'\n');
    let Some(_) = lines.find_map(|raw| {
        let trimmed = trim_cr(raw);
        (!trimmed.is_empty()).then_some(trimmed)
    }) else {
        return HashMap::new();
    };

    let mut details = HashMap::new();
    for raw in lines {
        let line = trim_cr(raw);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id_bytes) = cells.first().copied().map(trim_ascii_whitespace) else {
            continue;
        };
        let Ok(id_str) = std::str::from_utf8(id_bytes) else {
            continue;
        };
        let Ok(skill_id) = id_str.parse::<u16>() else {
            continue;
        };
        if skill_id == 0 {
            continue;
        }

        let mut pieces = Vec::new();
        for col_idx in 2..=5 {
            let Some(raw_piece) = cells.get(col_idx).copied() else {
                continue;
            };
            let trimmed_piece = trim_ascii_whitespace(raw_piece);
            if trimmed_piece.is_empty() {
                continue;
            }
            let decoded = jx2_data::encoding::decode_text(trimmed_piece);
            let clean = decoded.trim();
            if !clean.is_empty() {
                pieces.push(clean.to_owned());
            }
        }
        if !pieces.is_empty() {
            details.insert(skill_id, pieces.join("\n"));
        }
    }
    details
}

fn parse_cell_i32(cells: &[&[u8]], idx: usize, default: i32) -> i32 {
    let Some(raw) = cells.get(idx) else {
        return default;
    };
    let s = String::from_utf8_lossy(raw);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return default;
    }
    trimmed.parse::<i32>().unwrap_or(default)
}

fn parse_cell_u32(cells: &[&[u8]], idx: usize, default: u32) -> u32 {
    let Some(raw) = cells.get(idx) else {
        return default;
    };
    let s = String::from_utf8_lossy(raw);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return default;
    }
    trimmed.parse::<u32>().unwrap_or(default)
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

#[inline]
fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_burst_speed_and_ankylose_speed_with_zero_defaults() {
        let tsv = concat!(
            "ID\tType\tBurstTime\tBurstSpeed\tAnkyloseTime\tAnkyloseSpeed\n",
            "20\t7\t8\t30\t8\t20\n",
            "21\t7\t8\t\t8\t\n",
        );
        let table = SkillTable::parse(tsv.as_bytes());
        let row20 = table.combat_row(20).expect("skill 20 combat row");
        assert_eq!(row20.burst_time, 8);
        assert_eq!(row20.burst_speed, 30);
        assert_eq!(row20.ankylose_time, 8);
        assert_eq!(row20.ankylose_speed, 20);

        let row21 = table.combat_row(21).expect("skill 21 combat row");
        assert_eq!(row21.burst_speed, 0);
        assert_eq!(row21.ankylose_speed, 0);

        let minimal_tsv = "ID\tType\n22\t7\n";
        let minimal = SkillTable::parse(minimal_tsv.as_bytes());
        let row22 = minimal.combat_row(22).expect("skill 22 combat row");
        assert_eq!(row22.burst_speed, 0);
        assert_eq!(row22.ankylose_speed, 0);
    }

    #[test]
    fn parses_missile_origin_and_chain_columns_with_zero_defaults() {
        let tsv = concat!(
            "ID\tType\tMissleReferenceFrame\tMissleGenerateOrder\tMissleRelativePosType\t",
            "MissleGenerateData\tNextSkillID\tNextSkillWaitTime\tFollowingSkillID\tSubSkill1ID\tSubSkill2ID\n",
            "110\t1\t1\t2\t3\t45\t240\t6\t241\t239\t242\n",
            "111\t1\t\t\t\t\t\t\t\t\t\n",
        );
        let table = SkillTable::parse(tsv.as_bytes());
        let row110 = table.combat_row(110).expect("skill 110 combat row");
        assert_eq!(row110.missle_reference_frame, 1);
        assert_eq!(row110.missle_generate_order, 2);
        assert_eq!(row110.missle_relative_pos_type, 3);
        assert_eq!(row110.missle_generate_data, 45);
        assert_eq!(row110.next_skill_id, 240);
        assert_eq!(row110.next_skill_wait_time, 6);
        assert_eq!(row110.following_skill_id, 241);
        assert_eq!(row110.sub_skill1_id, 239);
        assert_eq!(row110.sub_skill2_id, 242);

        let row111 = table.combat_row(111).expect("skill 111 combat row");
        assert_eq!(row111.missle_reference_frame, 0);
        assert_eq!(row111.missle_generate_order, 0);
        assert_eq!(row111.missle_relative_pos_type, 0);
        assert_eq!(row111.missle_generate_data, 0);
        assert_eq!(row111.next_skill_id, 0);
        assert_eq!(row111.next_skill_wait_time, 0);
        assert_eq!(row111.following_skill_id, 0);
        assert_eq!(row111.sub_skill1_id, 0);
        assert_eq!(row111.sub_skill2_id, 0);

        let minimal = SkillTable::parse(b"ID\tType\n112\t1\n");
        let row112 = minimal.combat_row(112).expect("skill 112 combat row");
        assert_eq!(row112.missle_reference_frame, 0);
        assert_eq!(row112.sub_skill1_id, 0);
    }

    #[test]
    fn parses_following_skill_chain_columns_with_zero_defaults() {
        let tsv = concat!(
            "ID\tType\tFollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\n",
            "30235\t20\t993\t1\t2\n",
            "30236\t20\t\t\t\n",
        );
        let table = SkillTable::parse(tsv.as_bytes());
        let row30235 = table.combat_row(30235).expect("skill 30235 combat row");
        assert_eq!(row30235.following_skill_id, 993);
        assert_eq!(row30235.following_skill_burst_mode, 1);
        assert_eq!(row30235.following_skill_target_type, 2);

        let row30236 = table.combat_row(30236).expect("skill 30236 combat row");
        assert_eq!(row30236.following_skill_id, 0);
        assert_eq!(row30236.following_skill_burst_mode, 0);
        assert_eq!(row30236.following_skill_target_type, 0);

        let minimal = SkillTable::parse(b"ID\tType\n30237\t20\n");
        let row30237 = minimal.combat_row(30237).expect("skill 30237 combat row");
        assert_eq!(row30237.following_skill_id, 0);
        assert_eq!(row30237.following_skill_burst_mode, 0);
        assert_eq!(row30237.following_skill_target_type, 0);
    }
}
