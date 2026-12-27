//! NPC & Character Resource Configuration Registry (`\settings\npcres\*.txt`).
//!
//! Re-engineered from Kingsoft Client 2021 settings (`settings.pak`).
//! Maps character models, equipment parts (head, body, leg, mount, weapon),
//! and actions to concrete `.mesh`, `.mtl`, and `.ani` virtual paths.

use std::collections::{HashMap, HashSet};

use jx2_data::TabDocument;
use jx2_vfs::{hash_bytes, normalize_virtual_path, VirtualFileSystem};

use crate::error::RenderError;
use crate::material::MaterialFile;

/// Player character body type variants (`人物显示类型`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterBodyType {
    /// Standard Male (`标准男主角`).
    StandardMale,
    /// Muscular Male (`魁梧男主角`).
    MuscularMale,
    /// Sexy Female (`性感女主角`).
    SexyFemale,
    /// Petite Female (`娇小女主角`).
    PetiteFemale,
}

impl CharacterBodyType {
    /// Returns the Kingsoft table identifier name for this body type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StandardMale => "标准男主角",
            Self::MuscularMale => "魁梧男主角",
            Self::SexyFemale => "性感女主角",
            Self::PetiteFemale => "娇小女主角",
        }
    }

    /// Parses from a string name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "标准男主角" => Some(Self::StandardMale),
            "魁梧男主角" => Some(Self::MuscularMale),
            "性感女主角" => Some(Self::SexyFemale),
            "娇小女主角" => Some(Self::PetiteFemale),
            _ => None,
        }
    }
}

/// High-level logical action states for entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalAction {
    /// Combat stance (`战斗站立`).
    FightStand,
    /// Alert / guard stance (`警戒站立`).
    GuardStand,
    /// Peaceful / idle stance (`普通站立`).
    NormalStand,
    /// Walking (`行走`).
    Walk,
    /// Running (`奔跑`).
    Run,
    /// Taking damage / hurt (`被击`).
    Hurt,
    /// Blocking / parrying (`格档`).
    Block,
    /// Dodging (`闪避`).
    Dodge,
    /// Knocked back (`击退`).
    Knockback,
    /// Knocked down (`击倒`).
    Knockdown,
    /// Death (`死亡`).
    Death,
    /// Getting up (`爬起`).
    GetUp,
    /// Normal attack 1 (`攻击1`).
    Attack1,
    /// Normal attack 2 (`攻击2`).
    Attack2,
    /// Critical / special attack (`暴击`).
    CritAttack,
}

impl LogicalAction {
    /// Returns `true` for looping stances/locomotion (`0..=4`) and `false` for one-shot actions (`5..=14`).
    /// See `docs/evidence/npc-animation-loop-and-playback.md` (`KNpc::Paint` `0x004a0e6b..0x004a23a3`).
    #[must_use]
    pub const fn is_looping(self) -> bool {
        matches!(
            self,
            Self::FightStand | Self::GuardStand | Self::NormalStand | Self::Walk | Self::Run
        )
    }

    /// Returns the Chinese column name in `\settings\npcres\` action tables.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FightStand => "战斗站立",
            Self::GuardStand => "警戒站立",
            Self::NormalStand => "普通站立",
            Self::Walk => "行走",
            Self::Run => "奔跑",
            Self::Hurt => "被击",
            Self::Block => "格档",
            Self::Dodge => "闪避",
            Self::Knockback => "击退",
            Self::Knockdown => "击倒",
            Self::Death => "死亡",
            Self::GetUp => "爬起",
            Self::Attack1 => "攻击1",
            Self::Attack2 => "攻击2",
            Self::CritAttack => "暴击",
        }
    }

    /// Parses from a Chinese action string.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "战斗站立" => Some(Self::FightStand),
            "警戒站立" => Some(Self::GuardStand),
            "普通站立" => Some(Self::NormalStand),
            "行走" => Some(Self::Walk),
            "奔跑" => Some(Self::Run),
            "被击" => Some(Self::Hurt),
            "格档" => Some(Self::Block),
            "闪避" => Some(Self::Dodge),
            "击退" => Some(Self::Knockback),
            "击倒" => Some(Self::Knockdown),
            "死亡" => Some(Self::Death),
            "爬起" => Some(Self::GetUp),
            "攻击1" => Some(Self::Attack1),
            "攻击2" => Some(Self::Attack2),
            "暴击" => Some(Self::CritAttack),
            _ => None,
        }
    }
}

/// Player equipment part slot for row-indexed NpcRes lookup (`KUiSelPlayer::GetPartModelPath`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerPartKind {
    /// Head slot (`主角头部.txt`).
    Head,
    /// Body/armor slot (`主角躯体.txt`).
    Body,
    /// Leg/pants slot (`主角下身.txt`).
    Leg,
}

impl PlayerPartKind {
    fn table_suffix(self) -> &'static str {
        match self {
            Self::Head => "主角头部.txt",
            Self::Body => "主角躯体.txt",
            Self::Leg => "主角下身.txt",
        }
    }
}

/// Reference to a 3D Mesh and its associated Material file in VFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartMeshRef {
    /// Virtual path to the `.mesh` file (e.g. `\image\player\m2_bd_mod001.mesh`).
    pub mesh_path: String,
    /// Virtual path to the `.mtl` file (e.g. `\image\player\m2_bd_mod001a.mtl`).
    pub mtl_path: String,
}

/// Resolved weapon attachment for a normal NPC (`0x005f04f1..0x005f0965`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcWeaponRef {
    pub socket_name: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_path: Option<String>,
}

/// Entry in `\settings\npcres\普通npc坐骑类型表.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcMountEntry {
    pub horse_name: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_dir: String,
}

/// Resolved peer-slot mount for a normal NPC (`0x005f3430`, `0x005f2701..0x005f27ce`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcMountRef {
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_dir: String,
    pub ani_path: String,
    pub clip_name: String,
}

/// Resolved resource bundle for a standard NPC / monster.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalNpcResolvedRes {
    /// Virtual path to the primary `.mesh` file.
    pub mesh_path: String,
    /// Virtual path to the primary `.mtl` file.
    pub mtl_path: String,
    /// Virtual path to the `.ani` animation set file.
    pub ani_path: String,
    /// Animation clip name inside `.ani` for the requested action (e.g. `"站立01"`).
    pub clip_name: String,
    /// Scaling percentage / factor (e.g. 50.0).
    pub scale: f32,
    /// Entity height in world units (e.g. 130.0).
    pub height: f32,
    /// Animation playback speed percentage (typically 100).
    pub speed_percent: u32,
    /// Resolved weapon attachments for this NPC.
    pub weapons: Vec<NormalNpcWeaponRef>,
    /// Resolved peer-slot mount for this NPC, if mounted.
    pub mount: Option<NormalNpcMountRef>,
}

/// Equipment loadout query for player paperdoll resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerEquipmentQuery<'a> {
    /// Head part equipment identifier (e.g. `"标准男头部001"`).
    pub head: Option<&'a str>,
    /// Body armor equipment identifier (e.g. `"标准男躯干000"`).
    pub body: Option<&'a str>,
    /// Leg armor equipment identifier (e.g. `"标准男下身000"`).
    pub leg: Option<&'a str>,
    /// Mount / horse equipment identifier (e.g. `"汗血宝马"`, `None` or `"马00"` for unmounted).
    pub mount: Option<&'a str>,
    /// Weapon equipment identifier (e.g. `"单刀1c"` or `"空手"`).
    pub weapon: Option<&'a str>,
}

/// Per-slot `NpcRes` row ids for one player (`KNpcRes::SetBasePart/SetCoatPart/SetWeapon/SetHorse` inputs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlayerEquipmentIds {
    pub head: i16,
    pub body: i16,
    pub leg: i16,
    pub coat_head: i16,
    pub coat_body: i16,
    pub coat_leg: i16,
    pub weapon: i16,
    pub weapon_hand_mode: u8, // 0 right (S_HR), 1 left (S_HL), 2 both
    pub horse: i16,           // 0 = unmounted
    pub show_coat: bool,
}

/// Weapon meshes chosen for one weapon row and hand mode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerWeaponRes {
    pub weapon_name: Option<String>,
    pub left: Option<PartMeshRef>,
    pub right: Option<PartMeshRef>,
}

/// Resolved Paperdoll resource bundle for a player character.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPaperdollResolvedRes {
    /// Head part mesh and material.
    pub head: Option<PartMeshRef>,
    /// Body armor part mesh and material.
    pub body: Option<PartMeshRef>,
    /// Leg armor part mesh and material.
    pub leg: Option<PartMeshRef>,
    /// Mount / horse part mesh and material.
    pub mount: Option<PartMeshRef>,
    /// Left-hand weapon mesh and material.
    pub left_weapon: Option<PartMeshRef>,
    /// Right-hand weapon mesh and material.
    pub right_weapon: Option<PartMeshRef>,
    /// Virtual path to the body `.ani` animation set file.
    pub body_ani_path: String,
    /// Virtual path to the mount `.ani` animation set file (if mounted).
    pub mount_ani_path: Option<String>,
    /// Animation playback speed percentage.
    pub speed_percent: u32,
}

/// Resolved `.ani` paths and playback speed for a player action without scanning equipment parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerActionResolvedRes {
    /// Virtual path to the body `.ani` animation set file.
    pub body_ani_path: String,
    /// Virtual path to the mount `.ani` animation set file (if mounted).
    pub mount_ani_path: Option<String>,
    /// Animation playback speed percentage.
    pub speed_percent: u32,
}

/// Entry in `\settings\npcres\人物类型.txt`.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterTypeEntry {
    /// Display type identifier (e.g. `"标准男主角"`, `"木人桩"`).
    pub display_type: String,
    /// Whether this entry represents a player character (`主角`).
    pub is_player: bool,
    /// Base VFS asset directory (e.g. `\image\player` or `\image\enemy\001`).
    pub base_dir: String,
    /// Shadow circle size factor.
    pub shadow_size: u32,
    /// Model height.
    pub height: f32,
    /// Model scale factor.
    pub scale: f32,
    /// Head equipment table filename (e.g. `"标准男主角头部.txt"`).
    pub head_table: String,
    /// Body equipment table filename.
    pub body_table: String,
    /// Leg equipment table filename.
    pub leg_table: String,
    /// Mount equipment table filename.
    pub mount_table: String,
    /// Body animation subdirectory (e.g. `"\MA_STD"`).
    pub body_action_dir: String,
    /// Mount animation subdirectory (e.g. `"\RD_HORSE"`).
    pub mount_action_dir: String,
}

/// Entry in `\settings\npcres\普通npc资源.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcEntry {
    /// NPC display type (e.g. `"木人桩"`).
    pub display_type: String,
    /// Mesh filename (e.g. `"001.mesh"`).
    pub mesh: String,
    /// Material filename (e.g. `"001a.Mtl"`).
    pub mtl: String,
    /// Animation set filename (e.g. `"001a.Ani"`).
    pub ani: String,
    /// Attachment slot 1 name.
    pub slot1: String,
    /// Weapon 1 name.
    pub weapon1: String,
    /// Attachment slot 2 name.
    pub slot2: String,
    /// Weapon 2 name.
    pub weapon2: String,
    /// Optional mount horse name (`坐骑` column).
    pub mount: Option<String>,
}

/// Entry in `\settings\npcres\武器图形类型表.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeaponEntry {
    /// Weapon display type name (e.g. `"单刀1c"`).
    pub weapon_name: String,
    /// Left-hand mesh path.
    pub left_mesh: Option<String>,
    /// Left-hand material path.
    pub left_mtl: Option<String>,
    /// Left-hand animation path.
    pub left_ani: Option<String>,
    /// Right-hand mesh path.
    pub right_mesh: Option<String>,
    /// Right-hand material path.
    pub right_mtl: Option<String>,
    /// Right-hand animation path.
    pub right_ani: Option<String>,
}

/// Virtual path to `\settings\npcres\DecorateModelInfo.ini` (`z_unpacked.exe 0x004732d0`).
pub const DECORATE_MODEL_INFO_INI_PATH: &str = r"\settings\npcres\DecorateModelInfo.ini";

pub const NPC_BLOOD_TABLE_PATH: &str = r"\settings\npcres\冒血相关.txt";
pub const NPC_ACTION_ID_TABLE_PATH: &str = r"\settings\npcres\动作编号表.txt";
pub const NPC_TRANSFORM_ACTION_TABLE_PATH: &str = r"\settings\npcres\变身后动作表.txt";
pub const NPC_COMMON_ANIM_TABLE_PATH: &str = r"\settings\npcres\图形常用动画名称.txt";
pub const NPC_STALL_MODEL_LEVEL_TABLE_PATH: &str = r"\settings\npcres\摆摊模型级别表.txt";
pub const NPC_WUXING_TABLE_PATH: &str = r"\settings\npc_wuxing.txt";

/// Floating blood/damage/exp popup motion parameters (`\settings\npcres\冒血相关.txt`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (§6, Addendum 2026-12-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BloodPopConfig {
    pub time: i32,
    pub speed: i32,
    pub acc_start_time: i32,
    pub acc_time: i32,
    pub acc: i32,
    pub dir: i32,
    pub h_offset: i32,
    pub x_offset: i32,
    pub alpha_start_time: i32,
    pub alpha_time: i32,
    pub alpha: i32,
}

/// One body-type stall model triple (`\settings\npcres\摆摊模型级别表.txt`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StallModelEntry {
    pub mesh: String,
    pub mtl: String,
    pub ani_dir: String,
}

/// Five-element attack/defense % modifiers (`[Kim, Mộc, Thủy, Hỏa, Thổ]`, `\settings\npc_wuxing.txt`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NpcWuxingEntry {
    pub attack_pct: [i16; 5],
    pub defense_pct: [i16; 5],
}

/// Parses `\settings\npcres\冒血相关.txt` INI sections (first-section-wins, case-insensitive keys, `;`/`//` comments stripped, missing/invalid ints default to `0`).
#[must_use]
pub fn parse_blood_pop_configs(bytes: &[u8]) -> HashMap<String, BloodPopConfig> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<(String, BloodPopConfig)> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some((sec, cfg)) = current.take() {
                out.entry(sec).or_insert(cfg);
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some((sec.to_string(), BloodPopConfig::default()));
                }
            }
            continue;
        }
        let Some((_, cfg)) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v
            .split(';')
            .next()
            .unwrap_or("")
            .split("//")
            .next()
            .unwrap_or("")
            .trim();
        let Ok(v) = val.parse::<i32>() else {
            continue;
        };
        if key.eq_ignore_ascii_case("Time") {
            cfg.time = v;
        } else if key.eq_ignore_ascii_case("Speed") {
            cfg.speed = v;
        } else if key.eq_ignore_ascii_case("AccStartTime") {
            cfg.acc_start_time = v;
        } else if key.eq_ignore_ascii_case("AccTime") {
            cfg.acc_time = v;
        } else if key.eq_ignore_ascii_case("Acc") {
            cfg.acc = v;
        } else if key.eq_ignore_ascii_case("Dir") {
            cfg.dir = v;
        } else if key.eq_ignore_ascii_case("HOffset") {
            cfg.h_offset = v;
        } else if key.eq_ignore_ascii_case("XOffset") {
            cfg.x_offset = v;
        } else if key.eq_ignore_ascii_case("AlphaStartTime") {
            cfg.alpha_start_time = v;
        } else if key.eq_ignore_ascii_case("AlphaTime") {
            cfg.alpha_time = v;
        } else if key.eq_ignore_ascii_case("Alpha") {
            cfg.alpha = v;
        }
    }
    if let Some((sec, cfg)) = current.take() {
        out.entry(sec).or_insert(cfg);
    }
    out
}

/// Maps 1-based `CharacterTypeEntry::shadow_size` (`1..=5`) to its `shadow_*.ini` VFS path.
#[must_use]
pub const fn shadow_ini_path_for_size(shadow_size: u32) -> Option<&'static str> {
    match shadow_size {
        1 => Some(r"\settings\npcres\shadow_s.ini"),
        2 => Some(r"\settings\npcres\shadow_m.ini"),
        3 => Some(r"\settings\npcres\shadow_l.ini"),
        4 => Some(r"\settings\npcres\shadow_xl.ini"),
        5 => Some(r"\settings\npcres\shadow_long.ini"),
        _ => None,
    }
}

/// Parsed `[Board]` + `[FileNames]` entity ground-shadow config (`shadow_*.ini`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowConfig {
    pub shadow_type: u32,
    pub size: f32,
    pub rotation: f32,
    /// ARGB bytes `[A, R, G, B]`.
    pub color: [u8; 4],
    pub file_name: String,
}

impl ShadowConfig {
    /// Legacy default ground-shadow geometry/color per `shadow_size` (`1..=5`).
    #[must_use]
    pub fn default_for_size(shadow_size: u32) -> Option<Self> {
        let size = match shadow_size {
            1 => 25.0,
            2 => 50.0,
            3 => 100.0,
            4 => 150.0,
            5 => 80.0,
            _ => return None,
        };
        Some(Self {
            shadow_type: 1,
            size,
            rotation: 0.0,
            color: [128, 0, 0, 0],
            file_name: r"\image\player\Texture\Shadow.png".to_string(),
        })
    }

    /// Parses a `shadow_*.ini` file (`[Board]` + `[FileNames]`).
    pub fn parse_ini(bytes: &[u8], shadow_size: u32) -> Self {
        let mut cfg = Self::default_for_size(shadow_size).unwrap_or(Self {
            shadow_type: 1,
            size: 50.0,
            rotation: 0.0,
            color: [128, 0, 0, 0],
            file_name: r"\image\player\Texture\Shadow.png".to_string(),
        });
        let text = decode_gbk_text(bytes);
        let mut section = String::new();

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
                continue;
            }
            if line.starts_with('[') {
                if let Some(close) = line.find(']') {
                    section = line[1..close].trim().to_ascii_lowercase();
                }
                continue;
            }
            let Some((raw_k, raw_v)) = line.split_once('=') else {
                continue;
            };
            let key = raw_k.trim();
            let val = raw_v
                .split(';')
                .next()
                .unwrap_or("")
                .split("//")
                .next()
                .unwrap_or("")
                .trim();

            if section == "board" {
                if key.eq_ignore_ascii_case("Type") {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.shadow_type = v;
                    }
                } else if key.eq_ignore_ascii_case("Size") {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() && v > 0.0 {
                            cfg.size = v;
                        }
                    }
                } else if key.eq_ignore_ascii_case("Rotation") {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.rotation = v;
                        }
                    }
                } else if key.eq_ignore_ascii_case("Color") {
                    let parts: Vec<u8> = val
                        .split(',')
                        .filter_map(|p| p.trim().parse::<u8>().ok())
                        .collect();
                    if parts.len() >= 4 {
                        cfg.color = [parts[0], parts[1], parts[2], parts[3]];
                    } else if parts.len() == 3 {
                        cfg.color = [255, parts[0], parts[1], parts[2]];
                    }
                }
            } else if section == "filenames"
                && key.eq_ignore_ascii_case("FileName0")
                && !val.is_empty()
            {
                cfg.file_name = val.to_string();
            }
        }
        cfg
    }
}

/// Optional decorate-model entry parsed from `\settings\npcres\DecorateModelInfo.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorateModelEntry {
    pub section_name: String,
    pub trans: [f32; 9],
    pub slot_name: String,
    pub mesh_name: String,
    pub mtl_name: String,
    pub ani_name: String,
}

/// Parses `\settings\npcres\DecorateModelInfo.ini` (accepts both legacy `SoltName` and `SlotName`).
#[must_use]
pub fn parse_decorate_model_info_ini(bytes: &[u8]) -> HashMap<String, DecorateModelEntry> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<DecorateModelEntry> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(prev) = current.take() {
                if !prev.section_name.is_empty() {
                    out.insert(prev.section_name.clone(), prev);
                }
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some(DecorateModelEntry {
                        section_name: sec.to_string(),
                        trans: [0.0; 9],
                        slot_name: String::new(),
                        mesh_name: String::new(),
                        mtl_name: String::new(),
                        ani_name: String::new(),
                    });
                }
            }
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v.trim();
        if key.eq_ignore_ascii_case("Trans") {
            for (i, part) in val.split(',').take(9).enumerate() {
                if let Ok(v) = part.trim().parse::<f32>() {
                    entry.trans[i] = v;
                }
            }
        } else if key.eq_ignore_ascii_case("SoltName") || key.eq_ignore_ascii_case("SlotName") {
            entry.slot_name = val.to_string();
        } else if key.eq_ignore_ascii_case("MeshName") {
            entry.mesh_name = val.to_string();
        } else if key.eq_ignore_ascii_case("MtlName") {
            entry.mtl_name = val.to_string();
        } else if key.eq_ignore_ascii_case("AniName") {
            entry.ani_name = val.to_string();
        }
    }

    if let Some(prev) = current.take() {
        if !prev.section_name.is_empty() {
            out.insert(prev.section_name.clone(), prev);
        }
    }

    out
}

/// Virtual path to `\settings\color_adjustment.ini` (`0x915953a5`, loader `0x4044af`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.10.
pub const COLOR_ADJUSTMENT_INI_PATH: &str = r"\settings\color_adjustment.ini";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusTintKind {
    #[default]
    None,
    Palsy,
    Fetter,
    Poison,
    MoveSlow,
    AttackSlow,
    OverLap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorAdjustmentTable {
    pub none: [f32; 3],
    pub palsy: [f32; 3],
    pub fetter: [f32; 3],
    pub poison: [f32; 3],
    pub move_slow: [f32; 3],
    pub attack_slow: [f32; 3],
    pub overlap: [f32; 3],
}

impl Default for ColorAdjustmentTable {
    fn default() -> Self {
        Self {
            none: [1.0, 1.0, 1.0],
            palsy: [0.0, 0.5, 0.0],
            fetter: [0.5, 0.5, 0.0],
            poison: [0.0, 0.5, 0.0],
            move_slow: [0.0, 0.0, 0.5],
            attack_slow: [0.5, 0.0, 0.5],
            overlap: [0.5, 0.5, 0.5],
        }
    }
}

impl ColorAdjustmentTable {
    /// Parses `R,G,B` integers divided by `256.0` (clamped `[0.0, 1.0]`).
    #[must_use]
    pub fn parse_ini(bytes: &[u8]) -> Self {
        let mut table = Self::default();
        for raw_line in decode_gbk_text(bytes).lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('[')
                || line.starts_with(';')
                || line.starts_with("//")
            {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let nums: Vec<f32> = v
                .split(',')
                .take(3)
                .filter_map(|p| p.trim().parse::<f32>().ok())
                .collect();
            if nums.len() != 3 {
                continue;
            }
            let rgb = [
                (nums[0] / 256.0).clamp(0.0, 1.0),
                (nums[1] / 256.0).clamp(0.0, 1.0),
                (nums[2] / 256.0).clamp(0.0, 1.0),
            ];
            match k.trim().to_ascii_lowercase().as_str() {
                "none" => table.none = rgb,
                "palsy" => table.palsy = rgb,
                "fetter" => table.fetter = rgb,
                "poison" => table.poison = rgb,
                "moveslow" => table.move_slow = rgb,
                "attackslow" => table.attack_slow = rgb,
                "overlap" => table.overlap = rgb,
                _ => {}
            }
        }
        table
    }

    #[must_use]
    pub const fn tint_rgba(&self, kind: StatusTintKind) -> [f32; 4] {
        let rgb = match kind {
            StatusTintKind::None => self.none,
            StatusTintKind::Palsy => self.palsy,
            StatusTintKind::Fetter => self.fetter,
            StatusTintKind::Poison => self.poison,
            StatusTintKind::MoveSlow => self.move_slow,
            StatusTintKind::AttackSlow => self.attack_slow,
            StatusTintKind::OverLap => self.overlap,
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }
}

/// Virtual path to `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
pub const DECORATE_EFFECT_INFO_INI_PATH: &str = r"\settings\npcres\DecorateEffectInfo.ini";

/// Decorate `.3e` effect entry parsed from `\settings\npcres\DecorateEffectInfo.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorateEffectEntry {
    pub section_name: String,
    pub trans_scale: [f32; 3],
    /// Rotation XYZ in legacy 180-degree units (`angle_rad = rot * PI`).
    pub trans_rot: [f32; 3],
    pub trans_translate: [f32; 3],
    pub slot_name: String,
    pub effect_name: String,
}

/// Builds a row-major 4×4 local transform (Direct3D row-vector convention, translation in row 3)
/// from legacy `Trans` (9 floats: scale, rot in 180° units, translate).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
#[must_use]
pub fn decorate_trans_matrix(
    scale: [f32; 3],
    rot_180: [f32; 3],
    translate: [f32; 3],
) -> [[f32; 4]; 4] {
    let sx = if scale[0].abs() > 1e-6 { scale[0] } else { 1.0 };
    let sy = if scale[1].abs() > 1e-6 { scale[1] } else { 1.0 };
    let sz = if scale[2].abs() > 1e-6 { scale[2] } else { 1.0 };
    let (rx, ry, rz) = (
        rot_180[0] * std::f32::consts::PI,
        rot_180[1] * std::f32::consts::PI,
        rot_180[2] * std::f32::consts::PI,
    );
    let (cx, sxr) = (rx.cos(), rx.sin());
    let (cy, syr) = (ry.cos(), ry.sin());
    let (cz, szr) = (rz.cos(), rz.sin());
    // Direct3D row-vector SRT: Scale * Rx * Ry * Rz + Translate (translation in row 3)
    [
        [cy * cz * sx, cy * szr * sx, -syr * sx, 0.0],
        [
            (sxr * syr * cz - cx * szr) * sy,
            (sxr * syr * szr + cx * cz) * sy,
            sxr * cy * sy,
            0.0,
        ],
        [
            (cx * syr * cz + sxr * szr) * sz,
            (cx * syr * szr - sxr * cz) * sz,
            cx * cy * sz,
            0.0,
        ],
        [translate[0], translate[1], translate[2], 1.0],
    ]
}

/// Parses `\settings\npcres\DecorateEffectInfo.ini` (accepts `SoltName` and `SlotName`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
#[must_use]
pub fn parse_decorate_effect_info_ini(bytes: &[u8]) -> HashMap<String, DecorateEffectEntry> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<DecorateEffectEntry> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(prev) = current.take() {
                if !prev.section_name.is_empty() {
                    out.insert(prev.section_name.clone(), prev);
                }
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some(DecorateEffectEntry {
                        section_name: sec.to_string(),
                        trans_scale: [1.0; 3],
                        trans_rot: [0.0; 3],
                        trans_translate: [0.0; 3],
                        slot_name: String::new(),
                        effect_name: String::new(),
                    });
                }
            }
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v.trim();
        if key.eq_ignore_ascii_case("Trans") {
            for (i, part) in val.split(',').take(9).enumerate() {
                if let Ok(v) = part.trim().parse::<f32>() {
                    match i {
                        0..=2 => entry.trans_scale[i] = v,
                        3..=5 => entry.trans_rot[i - 3] = v,
                        6..=8 => entry.trans_translate[i - 6] = v,
                        _ => {}
                    }
                }
            }
        } else if key.eq_ignore_ascii_case("SoltName") || key.eq_ignore_ascii_case("SlotName") {
            entry.slot_name = val.to_string();
        } else if key.eq_ignore_ascii_case("EffectName") {
            entry.effect_name = val.to_string();
        }
    }

    if let Some(prev) = current.take() {
        if !prev.section_name.is_empty() {
            out.insert(prev.section_name.clone(), prev);
        }
    }
    out
}

/// Encodes a UTF-8 string into GBK (Codepage 936) bytes for legacy PAK/SFX path matching.
#[must_use]
pub fn encode_gbk_bytes(text: &str) -> Vec<u8> {
    encoding_rs::GBK.encode(text).0.into_owned()
}

pub const WEAPON_EFFECT_ACTIVE_INFO_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_active_info.txt";
/// Virtual path to optional `\\settings\\portrait.ini` (`0x650416`, caller `0x622f46`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §7.2.
pub const PORTRAIT_INI_PATH: &str = r"\settings\portrait.ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectActiveEntry {
    pub weapon_detail_type: i32,
    pub active_ani_on_horse: String,
    pub active_ani_not_on_horse: String,
    pub active_sound_delay: u32,
    pub active_effect_delay: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortraitConfig {
    pub count: usize,
    pub width: u32,
    pub height: u32,
    pub images: Vec<String>,
}

/// Parses `weapon_effect_active_info.txt` (`0x5c150e`); duplicate `WeaponDetailType` rows keep first entry.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn parse_weapon_effect_active_info(bytes: &[u8]) -> HashMap<i32, WeaponEffectActiveEntry> {
    let Ok(tab) = TabDocument::parse(&decode_gbk_text(bytes)) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for row in 0..tab.row_count() {
        let Some(detail_type) = tab
            .get_str_by_name(row, "WeaponDetailType")
            .and_then(|s| s.trim().parse::<i32>().ok())
        else {
            continue;
        };
        let col_str = |name| {
            tab.get_str_by_name(row, name)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let col_u32 = |name| {
            tab.get_str_by_name(row, name)
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0)
        };
        out.entry(detail_type)
            .or_insert_with(|| WeaponEffectActiveEntry {
                weapon_detail_type: detail_type,
                active_ani_on_horse: col_str("ActiveAniOnHorse"),
                active_ani_not_on_horse: col_str("ActiveAniNotOnHorse"),
                active_sound_delay: col_u32("ActiveSoundDelay"),
                active_effect_delay: col_u32("ActiveEffectDelay"),
            });
    }
    out
}

/// Parses `\\settings\\portrait.ini` (`0x650416`): `[Main]` `Count`/`Width`/`Height` and `[1]..[Count]` `Image=`.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §7.2.
#[must_use]
pub fn parse_portrait_ini(bytes: &[u8]) -> PortraitConfig {
    let mut cfg = PortraitConfig::default();
    let mut section_images: HashMap<usize, String> = HashMap::new();
    let mut current_section = String::new();
    for line in decode_gbk_text(bytes).lines().map(str::trim) {
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(close) = line.find(']') {
                current_section = line[1..close].trim().to_string();
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (key, val) = (k.trim(), v.trim());
        if current_section.eq_ignore_ascii_case("Main") {
            if key.eq_ignore_ascii_case("Count") {
                cfg.count = val.parse().unwrap_or(0);
            } else if key.eq_ignore_ascii_case("Width") {
                cfg.width = val.parse().unwrap_or(0);
            } else if key.eq_ignore_ascii_case("Height") {
                cfg.height = val.parse().unwrap_or(0);
            }
        } else if key.eq_ignore_ascii_case("Image") {
            if let Ok(idx) = current_section.parse::<usize>() {
                if idx >= 1 {
                    section_images.insert(idx, val.to_string());
                }
            }
        }
    }
    cfg.images = (1..=cfg.count)
        .map(|idx| section_images.remove(&idx).unwrap_or_default())
        .collect();
    cfg
}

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

enum SlotRow {
    Row(u16),
    Suppressed,
    Unset,
}

/// `show_coat` with `coat > 0` replaces the base row, `coat < 0` hides the slot (`KNpcRes::SetCoatPart` `0x005f16ef..0x005f1732`).
fn select_slot_row(base: i16, coat: i16, show_coat: bool) -> SlotRow {
    match (show_coat, coat, base) {
        (true, c, _) if c < 0 => SlotRow::Suppressed,
        (true, c, _) if c > 0 => SlotRow::Row(c as u16),
        (_, _, b) if b >= 0 => SlotRow::Row(b as u16),
        _ => SlotRow::Unset,
    }
}

impl NpcResRegistry {
    /// Creates an empty registry.
    pub fn new_empty() -> Self {
        Self::default()
    }

    /// Returns the 0-based `普通npc资源.txt` data row index for `display_type` (first-row-wins).
    /// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§3).
    #[must_use]
    pub fn normal_npc_row(&self, display_type: &str) -> Option<usize> {
        self.normal_npc_rows.get(display_type).copied()
    }

    /// Loads and parses all required NPC resource tables from VFS.
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, RenderError> {
        let mut registry = Self::new_empty();

        // 1. 人物类型.txt
        let char_type_bytes = read_vfs_gbk(vfs, r"\settings\npcres\人物类型.txt")?;
        let char_type_text = decode_gbk_text(&char_type_bytes);
        let char_type_tab = TabDocument::parse(&char_type_text)
            .map_err(|e| RenderError::NpcResError(format!("人物类型.txt parse error: {e}")))?;
        registry.parse_character_types(&char_type_tab);

        // 2. 普通npc资源.txt
        let npc_res_bytes = read_vfs_gbk(vfs, r"\settings\npcres\普通npc资源.txt")?;
        let npc_res_text = decode_gbk_text(&npc_res_bytes);
        let npc_res_tab = TabDocument::parse(&npc_res_text)
            .map_err(|e| RenderError::NpcResError(format!("普通npc资源.txt parse error: {e}")))?;
        registry.parse_normal_npcs(&npc_res_tab);

        // 3. 普通npc资源信息.txt
        let npc_info_bytes = read_vfs_gbk(vfs, r"\settings\npcres\普通npc资源信息.txt")?;
        let npc_info_text = decode_gbk_text(&npc_info_bytes);
        let npc_info_tab = TabDocument::parse(&npc_info_text).map_err(|e| {
            RenderError::NpcResError(format!("普通npc资源信息.txt parse error: {e}"))
        })?;
        registry.parse_normal_npc_speeds(&npc_info_tab);

        // 4. 基本动作表.txt
        let basic_act_bytes = read_vfs_gbk(vfs, r"\settings\npcres\基本动作表.txt")?;
        let basic_act_text = decode_gbk_text(&basic_act_bytes);
        let basic_act_tab = TabDocument::parse(&basic_act_text)
            .map_err(|e| RenderError::NpcResError(format!("基本动作表.txt parse error: {e}")))?;
        registry.parse_basic_actions(&basic_act_tab);

        // Optional: 普通npc坐骑类型表.txt (absent in settings.pak-only fixtures)
        if let Ok(bytes) = read_vfs_gbk(vfs, r"\settings\npcres\普通npc坐骑类型表.txt") {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_normal_npc_mounts(&tab);
            }
        }

        // Optional: 特殊坐骑动作路径表.txt (missing file defaults to empty map).
        if let Ok(bytes) = read_vfs_gbk(vfs, r"\settings\npcres\特殊坐骑动作路径表.txt") {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_special_mount_heights(&tab);
            }
        }

        // 5. 武器图形类型表.txt
        let wea_bytes = read_vfs_gbk(vfs, r"\settings\npcres\武器图形类型表.txt")?;
        let wea_text = decode_gbk_text(&wea_bytes);
        let wea_tab = TabDocument::parse(&wea_text).map_err(|e| {
            RenderError::NpcResError(format!("武器图形类型表.txt parse error: {e}"))
        })?;
        registry.parse_weapons(&wea_tab);

        // 6. 无坐骑行为关联表.txt
        let unmounted_bytes = read_vfs_gbk(vfs, r"\settings\npcres\无坐骑行为关联表.txt")?;
        let unmounted_text = decode_gbk_text(&unmounted_bytes);
        let unmounted_tab = TabDocument::parse(&unmounted_text).map_err(|e| {
            RenderError::NpcResError(format!("无坐骑行为关联表.txt parse error: {e}"))
        })?;
        registry.parse_action_associations(&unmounted_tab, false);

        // 7. 有坐骑行为关联表.txt
        let mounted_bytes = read_vfs_gbk(vfs, r"\settings\npcres\有坐骑行为关联表.txt")?;
        let mounted_text = decode_gbk_text(&mounted_bytes);
        let mounted_tab = TabDocument::parse(&mounted_text).map_err(|e| {
            RenderError::NpcResError(format!("有坐骑行为关联表.txt parse error: {e}"))
        })?;
        registry.parse_action_associations(&mounted_tab, true);

        // 8. Equipment part tables referenced by player character types
        let mut part_table_names = Vec::new();
        for entry in registry.character_types.values() {
            if entry.is_player {
                for table_name in [
                    &entry.head_table,
                    &entry.body_table,
                    &entry.leg_table,
                    &entry.mount_table,
                ] {
                    if !table_name.is_empty() && !part_table_names.contains(table_name) {
                        part_table_names.push(table_name.clone());
                    }
                }
            }
        }

        for table_name in part_table_names {
            let path = format!(r"\settings\npcres\{}", table_name);
            if let Ok(bytes) = read_vfs_gbk(vfs, &path) {
                let text = decode_gbk_text(&bytes);
                if let Ok(tab) = TabDocument::parse(&text) {
                    registry.parse_part_table(&table_name, &tab);
                }
            }
        }

        // 9. Optional ground shadow configs (shadow_s/m/l/xl/long.ini), DecorateModelInfo.ini, and DecorateEffectInfo.ini
        for shadow_size in 1..=5u32 {
            if let Some(path) = shadow_ini_path_for_size(shadow_size) {
                let cfg = read_vfs_gbk(vfs, path)
                    .map(|bytes| ShadowConfig::parse_ini(&bytes, shadow_size))
                    .ok()
                    .or_else(|| ShadowConfig::default_for_size(shadow_size));
                if let Some(cfg) = cfg {
                    registry.shadows.insert(shadow_size, cfg);
                }
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, DECORATE_MODEL_INFO_INI_PATH) {
            registry.decorate_models = parse_decorate_model_info_ini(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, DECORATE_EFFECT_INFO_INI_PATH) {
            registry.decorate_effects = parse_decorate_effect_info_ini(&bytes);
        }
        registry.color_adjustment = read_vfs_gbk(vfs, COLOR_ADJUSTMENT_INI_PATH)
            .map(|bytes| ColorAdjustmentTable::parse_ini(&bytes))
            .unwrap_or_default();

        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_BLOOD_TABLE_PATH) {
            registry.blood_pop_configs = parse_blood_pop_configs(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_ACTION_ID_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_action_id_table(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_TRANSFORM_ACTION_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_transform_actions(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_COMMON_ANIM_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_common_anim_ids(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_STALL_MODEL_LEVEL_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_stall_models(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_WUXING_TABLE_PATH) {
            registry.parse_npc_wuxing_bytes(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, WEAPON_EFFECT_ACTIVE_INFO_PATH) {
            registry.weapon_effect_active = parse_weapon_effect_active_info(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, PORTRAIT_INI_PATH) {
            registry.portrait_config = parse_portrait_ini(&bytes);
        }

        Ok(registry)
    }

    /// Looks up a `DecorateModelInfo.ini` entry by section name.
    #[must_use]
    pub fn decorate_model(&self, key: &str) -> Option<&DecorateModelEntry> {
        self.decorate_models.get(key)
    }

    /// Looks up a `DecorateEffectInfo.ini` entry by section name.
    #[must_use]
    pub fn decorate_effect(&self, key: &str) -> Option<&DecorateEffectEntry> {
        self.decorate_effects.get(key)
    }

    #[must_use]
    pub fn weapon_effect_active(
        &self,
        weapon_detail_type: i32,
    ) -> Option<&WeaponEffectActiveEntry> {
        self.weapon_effect_active.get(&weapon_detail_type)
    }

    /// Resolves the non-empty active weapon effect animation/path for `(weapon_detail_type, is_riding)` (`0x49ab70`).
    #[must_use]
    pub fn weapon_effect_active_ani(
        &self,
        weapon_detail_type: i32,
        is_riding: bool,
    ) -> Option<&str> {
        let entry = self.weapon_effect_active.get(&weapon_detail_type)?;
        let raw = if is_riding {
            &entry.active_ani_on_horse
        } else {
            &entry.active_ani_not_on_horse
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    pub fn parse_action_id_table(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            let v = tab.get_str(row, 1).map(str::trim).unwrap_or("");
            if !k.is_empty() && !v.is_empty() {
                self.action_id_table
                    .entry(k.to_string())
                    .or_insert_with(|| v.to_string());
            }
        }
    }

    pub fn parse_transform_actions(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            let v = tab.get_str(row, 1).map(str::trim).unwrap_or("");
            if !k.is_empty() && !v.is_empty() {
                self.transform_actions
                    .entry(k.to_string())
                    .or_insert_with(|| v.to_string());
            }
        }
    }

    /// Parses `图形常用动画名称.txt` (`KNameList::Init` `0x0051f100`): 1-based data row index (`row + 1`), first-row-wins.
    pub fn parse_common_anim_ids(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            if !k.is_empty() {
                self.common_anim_ids.entry(k.to_string()).or_insert(row + 1);
            }
        }
    }

    pub fn parse_stall_models(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let Some(level) = tab
                .get_str(row, 0)
                .and_then(|s| s.trim().parse::<u8>().ok())
            else {
                continue;
            };
            let entry_at = |base: usize| StallModelEntry {
                mesh: tab.get_str(row, base).unwrap_or("").trim().to_string(),
                mtl: tab.get_str(row, base + 1).unwrap_or("").trim().to_string(),
                ani_dir: tab.get_str(row, base + 2).unwrap_or("").trim().to_string(),
            };
            self.stall_models
                .entry(level)
                .or_insert_with(|| [entry_at(1), entry_at(4), entry_at(7), entry_at(10)]);
        }
    }

    /// Parses `\settings\npc_wuxing.txt` from raw TCVN3 bytes (skips header row, empty cells => `0`, first-row-wins).
    pub fn parse_npc_wuxing_bytes(&mut self, bytes: &[u8]) {
        for raw_line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let name = cells
                .first()
                .map(|c| jx2_text::tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let parse_i16 = |idx: usize| -> i16 {
                cells
                    .get(idx)
                    .and_then(|c| jx2_text::tcvn3_to_utf8(c).trim().parse::<i16>().ok())
                    .unwrap_or(0)
            };
            let entry = NpcWuxingEntry {
                attack_pct: [
                    parse_i16(1),
                    parse_i16(2),
                    parse_i16(3),
                    parse_i16(4),
                    parse_i16(5),
                ],
                defense_pct: [
                    parse_i16(6),
                    parse_i16(7),
                    parse_i16(8),
                    parse_i16(9),
                    parse_i16(10),
                ],
            };
            self.npc_wuxing.entry(name).or_insert(entry);
        }
    }

    #[must_use]
    pub fn blood_pop_config(&self, section: &str) -> Option<BloodPopConfig> {
        self.blood_pop_configs.get(section).copied()
    }

    #[must_use]
    pub fn blood_pop_config_for_feedback_kind(&self, kind: u8) -> Option<BloodPopConfig> {
        let section = match kind {
            0 => "DAMAGE_PVN",
            1 => "RESTORE_LIFE",
            2 => "DAMAGE_NVP",
            3 => "DAMAGE_PVN_S",
            4 => "RESTORE_MANA",
            5 => "EXP_ADD",
            6 => "DODGE_PVN",
            7 => "DODGE_NVP",
            8 => "RESIST_PVN",
            9 => "RESIST_NVP",
            _ => "SKILL_WORD",
        };
        self.blood_pop_config(section)
    }

    #[must_use]
    pub fn canonical_action_name<'a>(&'a self, action: &'a str) -> &'a str {
        self.action_id_table
            .get(action)
            .map(String::as_str)
            .unwrap_or(action)
    }

    #[must_use]
    pub fn transform_action_for(&self, player_action: &str) -> Option<&str> {
        self.transform_actions
            .get(player_action)
            .map(String::as_str)
    }

    #[must_use]
    pub fn common_anim_id(&self, action: &str) -> Option<usize> {
        self.common_anim_ids.get(action).copied()
    }

    /// Exact lookup by `level` (returns `None` if absent; no silent clamping).
    #[must_use]
    pub fn resolve_stall_model(
        &self,
        level: u8,
        body: CharacterBodyType,
    ) -> Option<&StallModelEntry> {
        let idx = match body {
            CharacterBodyType::StandardMale => 0,
            CharacterBodyType::MuscularMale => 1,
            CharacterBodyType::SexyFemale => 2,
            CharacterBodyType::PetiteFemale => 3,
        };
        self.stall_models.get(&level).map(|row| &row[idx])
    }

    #[must_use]
    pub fn npc_wuxing_for(&self, template_name: &str) -> Option<NpcWuxingEntry> {
        self.npc_wuxing.get(template_name).copied()
    }

    /// Resolves the `ShadowConfig` for a 1-based `shadow_size` (`1..=5`), falling back to legacy defaults.
    #[must_use]
    pub fn shadow_config_for(&self, shadow_size: u32) -> Option<ShadowConfig> {
        self.shadows
            .get(&shadow_size)
            .cloned()
            .or_else(|| ShadowConfig::default_for_size(shadow_size))
    }

    /// Resolves the configured `shadow_size` (`1..=5`) for `display_type` from `人物类型.txt`.
    #[must_use]
    pub fn entity_shadow_size(&self, display_type: &str) -> Option<u32> {
        self.character_types
            .get(display_type)
            .map(|e| e.shadow_size)
            .filter(|&sz| (1..=5).contains(&sz))
    }

    /// Resolves resources for a normal NPC or monster.
    pub fn resolve_normal_npc(
        &self,
        npc_display_type: &str,
        action: LogicalAction,
    ) -> Result<NormalNpcResolvedRes, RenderError> {
        let char_entry = self.character_types.get(npc_display_type).ok_or_else(|| {
            RenderError::NpcResError(format!(
                "Character display type '{}' not found in 人物类型.txt",
                npc_display_type
            ))
        })?;

        let npc_entry = self.normal_npcs.get(npc_display_type).ok_or_else(|| {
            RenderError::NpcResError(format!(
                "NPC display type '{}' not found in 普通npc资源.txt",
                npc_display_type
            ))
        })?;

        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
        let mesh_path = format!(r"{}\{}", base_dir, npc_entry.mesh.trim_start_matches('\\'));
        let mtl_path = format!(r"{}\{}", base_dir, npc_entry.mtl.trim_start_matches('\\'));
        let ani_path = format!(r"{}\{}", base_dir, npc_entry.ani.trim_start_matches('\\'));

        let action_name = action.as_str();
        let mut clip_name = self
            .basic_actions
            .get(action_name)
            .map(String::as_str)
            .or_else(|| self.transform_action_for(action_name))
            .unwrap_or("站立01")
            .to_string();

        let speed_percent = self
            .normal_npc_speeds
            .get(&(npc_display_type.to_string(), action_name.to_string()))
            .copied()
            .unwrap_or(100);

        let mount = npc_entry
            .mount
            .as_deref()
            .and_then(|m| self.normal_npc_mounts.get(m))
            .map(|entry| {
                let clip = self
                    .mounted_basic_actions
                    .get(action_name)
                    .or_else(|| self.mounted_basic_actions.get("普通站立"))
                    .cloned()
                    .unwrap_or_else(|| "骑马空手站立".to_string());
                let mount_ani_path = format!(
                    r"{}\{}.Ani",
                    entry.ani_dir.trim_end_matches(['\\', '/']),
                    clip
                );
                clip_name = clip.clone();
                NormalNpcMountRef {
                    mesh_path: entry.mesh_path.clone(),
                    mtl_path: entry.mtl_path.clone(),
                    ani_dir: entry.ani_dir.clone(),
                    ani_path: mount_ani_path,
                    clip_name: clip,
                }
            });

        let mut weapons = Vec::new();
        for (slot, weapon_name, is_first) in [
            (&npc_entry.slot1, &npc_entry.weapon1, true),
            (&npc_entry.slot2, &npc_entry.weapon2, false),
        ] {
            if slot.is_empty() || weapon_name.is_empty() {
                continue;
            }
            let Some(weap) = self.weapons.get(weapon_name) else {
                continue;
            };
            let (mesh, mtl, ani) = if is_first {
                (&weap.left_mesh, &weap.left_mtl, &weap.left_ani)
            } else {
                (&weap.right_mesh, &weap.right_mtl, &weap.right_ani)
            };
            if let (Some(mesh_path), Some(mtl_path)) = (mesh, mtl) {
                weapons.push(NormalNpcWeaponRef {
                    socket_name: slot.clone(),
                    mesh_path: mesh_path.clone(),
                    mtl_path: mtl_path.clone(),
                    ani_path: ani.clone(),
                });
            }
        }

        Ok(NormalNpcResolvedRes {
            mesh_path,
            mtl_path,
            ani_path,
            clip_name,
            scale: char_entry.scale,
            height: char_entry.height,
            speed_percent,
            weapons,
            mount,
        })
    }

    /// Resolves a player equipment part by 0-based `NpcRes` data row index (`KTabFile` row `row_id + 2`).
    ///
    /// See `docs/evidence/role-select-wire-and-3d-preview.md` (Addendum §3).
    pub fn resolve_player_part_by_row(
        &self,
        body_type: u8,
        part_kind: PlayerPartKind,
        row_id: u16,
    ) -> Option<PartMeshRef> {
        if row_id == 0xFFFF {
            return None;
        }

        let (prefix, display_type) = match body_type {
            0 => ("标准男", "标准男主角"),
            1 => ("魁梧男", "魁梧男主角"),
            2 => ("性感女", "性感女主角"),
            3 => ("娇小女", "娇小女主角"),
            _ => return None,
        };

        let table_name = format!("{prefix}{}", part_kind.table_suffix());
        let (mesh, mtl) = self
            .equipment_part_rows
            .get(&table_name)?
            .get(row_id as usize)?;
        if mesh.is_empty() {
            return None;
        }

        let base_dir = self
            .character_types
            .get(display_type)
            .map(|e| e.base_dir.trim_end_matches(['\\', '/']))
            .filter(|s| !s.is_empty())
            .unwrap_or(r"\image\player");

        Some(PartMeshRef {
            mesh_path: format!(r"{}\{}", base_dir, mesh.trim_start_matches('\\')),
            mtl_path: format!(r"{}\{}", base_dir, mtl.trim_start_matches('\\')),
        })
    }

    /// `KNpcRes::SetWeapon` (`0x005f0970`): mode 0 = `S_HR` only, 1 = `S_HL` only, 2 = both; row `<= 0` is unarmed.
    pub fn resolve_weapon_by_row(&self, row_id: i16, hand_mode: u8) -> PlayerWeaponRes {
        let Some(entry) = usize::try_from(row_id)
            .ok()
            .filter(|r| *r > 0)
            .and_then(|r| self.weapon_rows.get(r))
        else {
            return PlayerWeaponRes::default();
        };
        let part = |m: &Option<String>, t: &Option<String>| {
            m.clone()
                .zip(t.clone())
                .map(|(mesh_path, mtl_path)| PartMeshRef {
                    mesh_path,
                    mtl_path,
                })
        };
        let (left, right) = match hand_mode {
            0 => (false, true),
            1 => (true, false),
            2 => (true, true),
            _ => (false, false),
        };
        PlayerWeaponRes {
            weapon_name: (!entry.weapon_name.is_empty()).then(|| entry.weapon_name.clone()),
            left: if left {
                part(&entry.left_mesh, &entry.left_mtl)
            } else {
                None
            },
            right: if right {
                part(&entry.right_mesh, &entry.right_mtl)
            } else {
                None
            },
        }
    }

    /// `KNpcRes::SetHorse` (`0x005f2f90..0x005f3130`): row `<= 0` is unmounted; rows index the body type's mount table.
    pub fn resolve_mount_by_row(
        &self,
        body_type: CharacterBodyType,
        row_id: i16,
    ) -> Option<PartMeshRef> {
        let entry = self.character_types.get(body_type.as_str())?;
        let (mesh, mtl) = self
            .equipment_part_rows
            .get(&entry.mount_table)?
            .get(usize::try_from(row_id).ok().filter(|r| *r > 0)?)?;
        let base_dir = entry.base_dir.trim_end_matches(['\\', '/']);
        (!mesh.is_empty()).then(|| PartMeshRef {
            mesh_path: format!(r"{}\{}", base_dir, mesh.trim_start_matches('\\')),
            mtl_path: format!(r"{}\{}", base_dir, mtl.trim_start_matches('\\')),
        })
    }

    /// Resolves Paperdoll parts and animations for a player character.
    pub fn resolve_player_paperdoll(
        &self,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentQuery,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "Player body type '{}' not found in 人物类型.txt",
                    body_type.as_str()
                ))
            })?;

        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);

        // 1. Head
        let head = equipment.head.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.head_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 2. Body
        let body = equipment.body.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.body_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 3. Leg
        let leg = equipment.leg.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.leg_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 4. Mount
        let mount = equipment.mount.and_then(|eq| {
            if eq.is_empty() || eq == "马00" {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.mount_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        let is_mounted = mount.is_some();

        // 5. Weapon
        let weapon_name = equipment.weapon.unwrap_or("空手");
        let weapon_name = if weapon_name.is_empty() {
            "空手"
        } else {
            weapon_name
        };

        let weapon_entry = self.weapons.get(weapon_name);

        let left_weapon = weapon_entry.and_then(|w| match (&w.left_mesh, &w.left_mtl) {
            (Some(mesh), Some(mtl)) => Some(PartMeshRef {
                mesh_path: mesh.clone(),
                mtl_path: mtl.clone(),
            }),
            _ => None,
        });

        let right_weapon = weapon_entry.and_then(|w| match (&w.right_mesh, &w.right_mtl) {
            (Some(mesh), Some(mtl)) => Some(PartMeshRef {
                mesh_path: mesh.clone(),
                mtl_path: mtl.clone(),
            }),
            _ => None,
        });

        let (body_ani_path, mount_ani_path) =
            self.resolve_player_action_paths(char_entry, weapon_name, is_mounted, action);

        Ok(PlayerPaperdollResolvedRes {
            head,
            body,
            leg,
            mount,
            left_weapon,
            right_weapon,
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    fn resolve_player_action_paths(
        &self,
        char_entry: &CharacterTypeEntry,
        weapon_name: &str,
        is_mounted: bool,
        action: LogicalAction,
    ) -> (String, Option<String>) {
        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
        // 6. Action animation name
        let action_col = action.as_str();
        let explicit_action = if is_mounted {
            self.mounted_actions
                .get(&(weapon_name.to_string(), action_col.to_string()))
                .or_else(|| {
                    self.mounted_actions
                        .get(&("空手".to_string(), action_col.to_string()))
                })
                .cloned()
        } else {
            self.unmounted_actions
                .get(&(weapon_name.to_string(), action_col.to_string()))
                .or_else(|| {
                    self.unmounted_actions
                        .get(&("空手".to_string(), action_col.to_string()))
                })
                .cloned()
        };

        let action_name = if let Some(act) = explicit_action {
            act
        } else {
            // Unmounted action table has no attack columns (Attack1, Attack2, CritAttack).
            // Derive the standard attack animation based on weapon class and stance associations.
            let is_attack = matches!(
                action,
                LogicalAction::Attack1 | LogicalAction::Attack2 | LogicalAction::CritAttack
            );
            if is_attack {
                let stand_act = self
                    .unmounted_actions
                    .get(&(weapon_name.to_string(), "战斗站立".to_string()))
                    .or_else(|| {
                        self.unmounted_actions
                            .get(&(weapon_name.to_string(), "普通站立".to_string()))
                    });

                let is_pen = weapon_name.contains("笔");
                let is_single_handed = stand_act.is_some_and(|s| s.contains("单手类"))
                    || weapon_name.contains("单")
                    || weapon_name.contains("刀")
                    || weapon_name.contains("剑")
                    || is_pen;
                let is_two_handed =
                    stand_act.is_some_and(|s| s.contains("双手类")) || weapon_name.contains("棍");
                let is_spear =
                    stand_act.is_some_and(|s| s.contains("枪")) || weapon_name.contains("枪");
                let is_bow =
                    stand_act.is_some_and(|s| s.contains("弓")) || weapon_name.contains("弓");
                let is_dual_blades =
                    stand_act.is_some_and(|s| s.contains("双刀")) || weapon_name.contains("双刀");
                let is_claw =
                    stand_act.is_some_and(|s| s.contains("爪")) || weapon_name.contains("爪");
                let is_hidden_weapon =
                    stand_act.is_some_and(|s| s.contains("暗器")) || weapon_name.contains("暗器");

                if is_mounted {
                    match action {
                        LogicalAction::Attack1 => {
                            if is_spear {
                                "骑马枪攻击00"
                            } else if is_bow {
                                "骑马弓攻击00"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        LogicalAction::Attack2 => {
                            if is_spear {
                                "骑马枪攻击01"
                            } else if is_bow {
                                "骑马弓攻击01"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        LogicalAction::CritAttack => {
                            if is_spear {
                                "骑马枪暴击"
                            } else if is_bow {
                                "骑马弓暴击"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        _ => "骑马单手类站立",
                    }
                    .to_string()
                } else {
                    match action {
                        LogicalAction::Attack1 => {
                            if is_pen {
                                "单手类笔攻击00"
                            } else if is_single_handed {
                                "单手类剑攻击00"
                            } else if is_two_handed {
                                "双手类棍攻击00"
                            } else if is_spear {
                                "枪攻击00"
                            } else if is_bow {
                                "弓攻击00"
                            } else if is_dual_blades {
                                "双刀攻击00"
                            } else if is_claw {
                                "爪攻击00"
                            } else if is_hidden_weapon {
                                "暗器攻击"
                            } else {
                                "空手攻击00"
                            }
                        }
                        LogicalAction::Attack2 => {
                            if is_pen {
                                "单手类笔攻击01"
                            } else if is_single_handed {
                                "单手类剑攻击01"
                            } else if is_two_handed {
                                "双手类棍攻击01"
                            } else if is_spear {
                                "枪攻击01"
                            } else if is_bow {
                                "弓攻击01"
                            } else if is_dual_blades {
                                "双刀攻击01"
                            } else if is_claw {
                                "爪攻击01"
                            } else if is_hidden_weapon {
                                "暗器攻击"
                            } else {
                                "空手攻击01"
                            }
                        }
                        LogicalAction::CritAttack => {
                            if is_pen {
                                "单手类笔暴击"
                            } else if is_single_handed {
                                "单手类剑暴击"
                            } else if is_two_handed {
                                "双手类棍暴击"
                            } else if is_spear {
                                "枪暴击"
                            } else if is_bow {
                                "弓暴击"
                            } else if is_dual_blades {
                                "双刀暴击"
                            } else if is_claw {
                                "爪暴击"
                            } else if is_hidden_weapon {
                                "暗器暴击"
                            } else {
                                "空手暴击"
                            }
                        }
                        _ => "空手普通站立",
                    }
                    .to_string()
                }
            } else if is_mounted {
                "骑马空手站立".to_string()
            } else {
                "空手普通站立".to_string()
            }
        };

        let body_ani_path = format!(
            r"{}{}\{}.ani",
            base_dir, char_entry.body_action_dir, action_name
        );

        let mount_ani_path = if is_mounted {
            Some(format!(
                r"{}{}\{}.ani",
                base_dir, char_entry.mount_action_dir, action_name
            ))
        } else {
            None
        };

        (body_ani_path, mount_ani_path)
    }

    /// Resolves a player paperdoll from wire row ids; an unresolved slot falls back to the default part, a suppressed slot stays empty.
    pub fn resolve_player_paperdoll_by_ids(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentIds,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        self.resolve_player_paperdoll_with_clip_override(vfs, body_type, equipment, action, None)
    }

    /// Resolves a player paperdoll from wire row ids with an optional skill `.ani` clip override (`0x005f4290`, `0x004fb645`).
    pub fn resolve_player_paperdoll_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentIds,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let mounted = equipment.horse > 0;
        let defaults =
            self.resolve_default_player_paperdoll(vfs, body_type, mounted, None, action)?;
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "CharacterBodyType not found: {}",
                    body_type.as_str()
                ))
            })?;
        let index = body_type as u8;
        let slot = |kind: PlayerPartKind, base: i16, coat: i16, fallback: &Option<PartMeshRef>| {
            match select_slot_row(base, coat, equipment.show_coat) {
                SlotRow::Suppressed => None,
                SlotRow::Row(row) => self
                    .resolve_player_part_by_row(index, kind, row)
                    .or_else(|| fallback.clone()),
                SlotRow::Unset => fallback.clone(),
            }
        };
        let head = slot(
            PlayerPartKind::Head,
            equipment.head,
            equipment.coat_head,
            &defaults.head,
        );
        let body = slot(
            PlayerPartKind::Body,
            equipment.body,
            equipment.coat_body,
            &defaults.body,
        );
        let leg = slot(
            PlayerPartKind::Leg,
            equipment.leg,
            equipment.coat_leg,
            &defaults.leg,
        );
        let mount = if mounted {
            self.resolve_mount_by_row(body_type, equipment.horse)
                .or(defaults.mount)
        } else {
            None
        };
        let weapon = self.resolve_weapon_by_row(equipment.weapon, equipment.weapon_hand_mode);
        let weapon_name = weapon.weapon_name.as_deref().unwrap_or("空手");
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths_with_clip_override(
            vfs,
            char_entry,
            weapon_name,
            mount.is_some(),
            action,
            clip_override,
        );

        Ok(PlayerPaperdollResolvedRes {
            head,
            body,
            leg,
            mount,
            left_weapon: weapon.left,
            right_weapon: weapon.right,
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    /// Resolves player body/mount `.ani` paths with an optional skill clip override without VFS `.mtl` reads.
    pub fn resolve_player_action_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        weapon_row: i16,
        is_mounted: bool,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> Result<PlayerActionResolvedRes, RenderError> {
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "CharacterBodyType not found: {}",
                    body_type.as_str()
                ))
            })?;
        let weapon_name = self.weapon_name_by_row(weapon_row);
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths_with_clip_override(
            vfs,
            char_entry,
            weapon_name,
            is_mounted,
            action,
            clip_override,
        );
        Ok(PlayerActionResolvedRes {
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    fn weapon_name_by_row(&self, row_id: i16) -> &str {
        usize::try_from(row_id)
            .ok()
            .filter(|r| *r > 0)
            .and_then(|r| self.weapon_rows.get(r))
            .map(|entry| entry.weapon_name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("空手")
    }

    fn resolve_player_action_paths_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        char_entry: &CharacterTypeEntry,
        weapon_name: &str,
        is_mounted: bool,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> (String, Option<String>) {
        let (default_body_ani, default_mount_ani) =
            self.resolve_player_action_paths(char_entry, weapon_name, is_mounted, action);

        if let Some(raw_clip) = clip_override.map(str::trim).filter(|s| !s.is_empty()) {
            let clip = self.canonical_action_name(raw_clip);
            let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
            let candidate_body =
                format!(r"{}{}\{}.ani", base_dir, char_entry.body_action_dir, clip);
            let body_ani = if vfs_gbk_exists(vfs, &candidate_body) {
                candidate_body
            } else {
                let mut fallbacks = vec![default_body_ani.clone()];
                if is_mounted {
                    fallbacks.push(format!(
                        r"{}{}\骑马空手攻击00.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\骑马空手站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                } else {
                    fallbacks.push(format!(
                        r"{}{}\空手攻击00.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\空手普通站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\普通站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                }
                fallbacks
                    .into_iter()
                    .find(|path| vfs_gbk_exists(vfs, path))
                    .unwrap_or(default_body_ani)
            };

            let mount_ani = default_mount_ani.map(|default_mount| {
                let candidate_mount =
                    format!(r"{}{}\{}.ani", base_dir, char_entry.mount_action_dir, clip);
                if vfs_gbk_exists(vfs, &candidate_mount) {
                    candidate_mount
                } else if vfs_gbk_exists(vfs, &default_mount) {
                    default_mount
                } else {
                    let stand = format!(
                        r"{}{}\骑马空手站立.ani",
                        base_dir, char_entry.mount_action_dir
                    );
                    if vfs_gbk_exists(vfs, &stand) {
                        stand
                    } else {
                        default_mount
                    }
                }
            });
            (body_ani, mount_ani)
        } else {
            (default_body_ani, default_mount_ani)
        }
    }

    /// Resolves a default playable Paperdoll loadout for any of the 4 `CharacterBodyType`s,
    /// automatically picking the first valid Head, Body, Leg, and optional Mount that exists in `vfs`.
    pub fn resolve_default_player_paperdoll(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        mounted: bool,
        weapon: Option<&str>,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let type_name = body_type.as_str();
        let char_entry = self.character_types.get(type_name).ok_or_else(|| {
            RenderError::NpcResError(format!("CharacterBodyType not found: {}", type_name))
        })?;
        let base_dir = char_entry.base_dir.trim_end_matches('\\');

        let find_part = |table_name: &str| -> Option<String> {
            let mut candidates: Vec<(&String, &String, &String)> = self
                .equipment_parts
                .iter()
                .filter_map(|((tbl, disp), (mesh, mtl))| {
                    if tbl == table_name && !mesh.is_empty() && disp != "马00" {
                        Some((disp, mesh, mtl))
                    } else {
                        None
                    }
                })
                .collect();

            // Prioritize candidates with "mod" in mesh filename, then sort by name
            candidates.sort_by(|a, b| {
                let a_is_mod = a.1.contains("mod");
                let b_is_mod = b.1.contains("mod");
                b_is_mod.cmp(&a_is_mod).then_with(|| a.0.cmp(b.0))
            });

            for (disp, mesh, mtl) in &candidates {
                let full_mesh = format!(r"{}\{}", base_dir, mesh);
                let full_mtl = format!(r"{}\{}", base_dir, mtl);
                if vfs.contains_hash(hash_gbk_path(&full_mesh))
                    && vfs.contains_hash(hash_gbk_path(&full_mtl))
                {
                    if let Ok(bytes) = read_vfs_gbk(vfs, &full_mtl) {
                        if MaterialFile::parse(&bytes).is_ok() {
                            return Some((*disp).clone());
                        }
                    }
                }
            }
            candidates.first().map(|(disp, _, _)| (*disp).clone())
        };

        let head_eq = find_part(&char_entry.head_table);
        let body_eq = find_part(&char_entry.body_table);
        let leg_eq = find_part(&char_entry.leg_table);
        let mount_eq = if mounted {
            find_part(&char_entry.mount_table)
        } else {
            None
        };

        let weapon_resolved = weapon.filter(|w| self.weapons.contains_key(*w));

        let query = PlayerEquipmentQuery {
            head: head_eq.as_deref(),
            body: body_eq.as_deref(),
            leg: leg_eq.as_deref(),
            mount: mount_eq.as_deref(),
            weapon: weapon_resolved,
        };

        self.resolve_player_paperdoll(body_type, &query, action)
    }

    /// Parses `人物类型.txt` into `character_types` (first-row-wins per `0x0051f290` / `0x0047c000`).
    pub fn parse_character_types(&mut self, tab: &TabDocument) {
        let col_disp = tab.find_column("人物显示类型");
        let col_type = tab.find_column("人物类型");
        let col_dir = tab.find_column("资源文件路经");
        let col_shadow = tab.find_column("阴影大小");
        let col_height = tab.find_column("高度");
        let col_scale = tab.find_column("缩放比例");
        let col_head = tab.find_column("头部");
        let col_body = tab.find_column("躯体");
        let col_leg = tab.find_column("下身");
        let col_mount = tab.find_column("坐骑");
        let col_body_act = tab.find_column("躯体基本动作");
        let col_mount_act = tab.find_column("坐骑基本动作");

        for row in 0..tab.row_count() {
            let display_type = match col_disp.and_then(|c| tab.get_str(row, c)) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if self.character_types.contains_key(&display_type) {
                continue;
            }

            let is_player = col_type
                .and_then(|c| tab.get_str(row, c))
                .map(|s| s.trim() == "主角")
                .unwrap_or(false);

            let base_dir = col_dir
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let shadow_size = col_shadow
                .and_then(|c| tab.get_int(row, c))
                .map(|v| v.max(0) as u32)
                .unwrap_or(2);

            let height = col_height
                .and_then(|c| tab.get_float(row, c))
                .unwrap_or(0.0);

            let scale = col_scale
                .and_then(|c| tab.get_float(row, c))
                .unwrap_or(60.0);

            let head_table = col_head
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let body_table = col_body
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let leg_table = col_leg
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount_table = col_mount
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let body_action_dir = col_body_act
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount_action_dir = col_mount_act
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            self.character_types.insert(
                display_type.clone(),
                CharacterTypeEntry {
                    display_type,
                    is_player,
                    base_dir,
                    shadow_size,
                    height,
                    scale,
                    head_table,
                    body_table,
                    leg_table,
                    mount_table,
                    body_action_dir,
                    mount_action_dir,
                },
            );
        }
    }

    /// Parses `普通npc资源.txt` into `normal_npcs` (first-row-wins per `0x0051f290` / `0x0047c440`).
    pub fn parse_normal_npcs(&mut self, tab: &TabDocument) {
        let col_disp = tab.find_column("Npc显示类型");
        let col_mesh = tab.find_column("模型");
        let col_mtl = tab.find_column("贴图");
        let col_ani = tab.find_column("动画");
        let col_s1 = tab.find_column("插槽1");
        let col_w1 = tab.find_column("武器名称1");
        let col_s2 = tab.find_column("插槽2");
        let col_w2 = tab.find_column("武器名称2");
        let col_mount = tab.find_column("坐骑");

        for row in 0..tab.row_count() {
            let display_type = match col_disp.and_then(|c| tab.get_str(row, c)) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if self.normal_npcs.contains_key(&display_type) {
                continue;
            }

            let mesh = col_mesh
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mtl = col_mtl
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let ani = col_ani
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let slot1 = col_s1
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let weapon1 = col_w1
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let slot2 = col_s2
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let weapon2 = col_w2
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount = col_mount
                .and_then(|c| tab.get_str(row, c))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            self.normal_npc_rows.insert(display_type.clone(), row);
            self.normal_npcs.insert(
                display_type.clone(),
                NormalNpcEntry {
                    display_type,
                    mesh,
                    mtl,
                    ani,
                    slot1,
                    weapon1,
                    slot2,
                    weapon2,
                    mount,
                },
            );
        }
    }

    /// Parses `普通npc资源信息.txt` into `normal_npc_speeds` (first-row-wins per `0x0051f290` / `0x0047c7f0`).
    pub fn parse_normal_npc_speeds(&mut self, tab: &TabDocument) {
        let col_disp = match tab.find_column("NPC显示类型") {
            Some(c) => c,
            None => return,
        };

        let mut seen_display_types = HashSet::new();
        for row in 0..tab.row_count() {
            let display_type = match tab.get_str(row, col_disp) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if !seen_display_types.insert(display_type.clone()) {
                continue;
            }

            for col_idx in 0..tab.col_count() {
                if col_idx == col_disp {
                    continue;
                }
                if let Some(col_name) = tab.column_name(col_idx) {
                    if let Some(speed) = tab.get_int(row, col_idx) {
                        self.normal_npc_speeds
                            .entry((display_type.clone(), col_name.to_string()))
                            .or_insert(speed.max(0) as u32);
                    }
                }
            }
        }
    }

    /// Parses `基本动作表.txt` into `basic_actions` and `mounted_basic_actions`.
    pub fn parse_basic_actions(&mut self, tab: &TabDocument) {
        let col_doing = tab
            .find_column("基础动作")
            .or_else(|| tab.find_column("Doing"));
        let col_ani = tab
            .find_column("马下动作名")
            .or_else(|| tab.find_column("动画名"));
        let col_mounted = tab.find_column("马上动作名");

        for row in 0..tab.row_count() {
            let Some(doing) = col_doing.and_then(|c| tab.get_str(row, c)).map(str::trim) else {
                continue;
            };
            if doing.is_empty() {
                continue;
            }
            if let Some(ani) = col_ani.and_then(|c| tab.get_str(row, c)).map(str::trim) {
                if !ani.is_empty() {
                    self.basic_actions
                        .insert(doing.to_string(), ani.to_string());
                }
            }
            if let Some(mounted) = col_mounted.and_then(|c| tab.get_str(row, c)).map(str::trim) {
                if !mounted.is_empty() {
                    self.mounted_basic_actions
                        .insert(doing.to_string(), mounted.to_string());
                }
            }
        }
    }

    /// Parses a player equipment part table (e.g. `标准男主角头部.txt`, first-row-wins per `0x0051f290` / `0x0047ba93`).
    pub fn parse_part_table(&mut self, table_name: &str, tab: &TabDocument) {
        let col_disp = tab.find_column("装备显示类型");
        let col_mesh = tab.find_column("模型");
        let col_mtl = tab.find_column("贴图");

        let mut rows = Vec::with_capacity(tab.row_count());
        for row in 0..tab.row_count() {
            let raw_mesh = col_mesh.and_then(|c| tab.get_str(row, c));
            let raw_mtl = col_mtl.and_then(|c| tab.get_str(row, c));
            let mesh = raw_mesh.unwrap_or("").trim().to_string();
            let mtl = raw_mtl.unwrap_or("").trim().to_string();
            rows.push((mesh.clone(), mtl.clone()));

            if let (Some(disp), Some(_), Some(_)) = (
                col_disp.and_then(|c| tab.get_str(row, c)),
                raw_mesh,
                raw_mtl,
            ) {
                let disp = disp.trim().to_string();
                if !disp.is_empty() {
                    self.equipment_parts
                        .entry((table_name.to_string(), disp))
                        .or_insert((mesh, mtl));
                }
            }
        }
        self.equipment_part_rows
            .insert(table_name.to_string(), rows);
    }

    /// Parses `普通npc坐骑类型表.txt` (`horse | mesh | mtl | ani`, `ani` is a directory), first-row-wins.
    pub fn parse_normal_npc_mounts(&mut self, tab: &TabDocument) {
        let (Some(c_horse), Some(c_mesh), Some(c_mtl), Some(c_ani)) = (
            tab.find_column("horse"),
            tab.find_column("mesh"),
            tab.find_column("mtl"),
            tab.find_column("ani"),
        ) else {
            return;
        };
        for row in 0..tab.row_count() {
            let cell = |c: usize| tab.get_str(row, c).unwrap_or("").trim().to_string();
            let horse_name = cell(c_horse);
            let mesh_path = cell(c_mesh);
            if horse_name.is_empty() || mesh_path.is_empty() {
                continue;
            }
            self.normal_npc_mounts
                .entry(horse_name.clone())
                .or_insert(NormalNpcMountEntry {
                    horse_name,
                    mesh_path,
                    mtl_path: cell(c_mtl),
                    ani_dir: cell(c_ani),
                });
        }
    }

    /// Parses `特殊坐骑动作路径表.txt` (`AniPath`, `Height`) by 0-based data row index (`0x0047daa4..0x0047dc08`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2).
    pub fn parse_special_mount_heights(&mut self, tab: &TabDocument) {
        let (Some(c_ani), Some(c_height)) = (tab.find_column("AniPath"), tab.find_column("Height"))
        else {
            return;
        };
        for row in 0..tab.row_count() {
            let ani_path = tab.get_str(row, c_ani).unwrap_or("").trim();
            if ani_path.is_empty() {
                continue;
            }
            let height = tab.get_int(row, c_height).unwrap_or(0);
            if height != 0 {
                self.special_mount_heights.insert(row as i32, height);
            }
        }
    }

    /// Resolves `KNpcRes::GetHeight + GetHorseHeightOffset` (`0x005f3a90..0x005f3b63`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2–2.3).
    #[must_use]
    pub fn resolve_stature_height(&self, display_type: &str, mounted: bool, horse_id: i32) -> i32 {
        let base = self
            .character_types
            .get(display_type)
            .map_or(0, |e| e.height.round() as i32)
            .max(0);
        if !mounted {
            return base;
        }
        base.saturating_add(35).saturating_add(
            self.special_mount_heights
                .get(&horse_id)
                .copied()
                .unwrap_or(0),
        )
    }

    /// Parses `武器图形类型表.txt` into `weapons` using positional columns (first-row-wins).
    pub fn parse_weapons(&mut self, tab: &TabDocument) {
        let col_count = tab.col_count();
        if col_count == 0 {
            return;
        }

        self.weapon_rows.clear();
        for row in 0..tab.row_count() {
            let opt_cell = |col: usize| -> Option<String> {
                if col >= col_count {
                    return None;
                }
                tab.get_str(row, col)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };

            let Some(weapon_name) = opt_cell(0) else {
                self.weapon_rows.push(WeaponEntry::default());
                continue;
            };

            let entry = WeaponEntry {
                weapon_name: weapon_name.clone(),
                left_mesh: opt_cell(1),
                left_mtl: opt_cell(2),
                left_ani: opt_cell(3),
                right_mesh: opt_cell(4),
                right_mtl: opt_cell(5),
                right_ani: opt_cell(6),
            };
            self.weapon_rows.push(entry.clone());
            self.weapons.entry(weapon_name).or_insert(entry);
        }
    }

    /// Parses `无坐骑行为关联表.txt` or `有坐骑行为关联表.txt`.
    pub fn parse_action_associations(&mut self, tab: &TabDocument, is_mounted: bool) {
        let col_wea = match tab.find_column("武器显示类型") {
            Some(c) => c,
            None => return,
        };

        for row in 0..tab.row_count() {
            let weapon_type = match tab.get_str(row, col_wea) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };

            for col_idx in 0..tab.col_count() {
                if col_idx == col_wea {
                    continue;
                }
                if let (Some(col_name), Some(action_name)) =
                    (tab.column_name(col_idx), tab.get_str(row, col_idx))
                {
                    let col_name = col_name.trim().to_string();
                    let action_name = action_name.trim().to_string();
                    if !col_name.is_empty() && !action_name.is_empty() {
                        let map = if is_mounted {
                            &mut self.mounted_actions
                        } else {
                            &mut self.unmounted_actions
                        };
                        map.insert((weapon_type.clone(), col_name), action_name);
                    }
                }
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_player_registry() -> NpcResRegistry {
        let mut registry = NpcResRegistry::default();
        registry.character_types.insert(
            CharacterBodyType::StandardMale.as_str().to_string(),
            CharacterTypeEntry {
                display_type: CharacterBodyType::StandardMale.as_str().to_string(),
                is_player: true,
                base_dir: r"\image\player".to_string(),
                shadow_size: 1,
                height: 150.0,
                scale: 100.0,
                head_table: String::new(),
                body_table: String::new(),
                leg_table: String::new(),
                mount_table: String::new(),
                body_action_dir: r"\ani\body".to_string(),
                mount_action_dir: r"\ani\mount".to_string(),
            },
        );
        registry.unmounted_actions.insert(
            (
                "空手".to_string(),
                LogicalAction::NormalStand.as_str().to_string(),
            ),
            "空手普通站立".to_string(),
        );
        registry.unmounted_actions.insert(
            (
                "单刀1c".to_string(),
                LogicalAction::Run.as_str().to_string(),
            ),
            "单手类跑步".to_string(),
        );
        registry.mounted_actions.insert(
            (
                "空手".to_string(),
                LogicalAction::NormalStand.as_str().to_string(),
            ),
            "骑马空手站立".to_string(),
        );
        registry.weapon_rows = vec![
            WeaponEntry::default(),
            WeaponEntry {
                weapon_name: "单刀1c".to_string(),
                ..WeaponEntry::default()
            },
        ];
        registry
    }

    #[test]
    fn resolve_player_action_with_clip_override_skips_equipment_part_scan() {
        let registry = synthetic_player_registry();
        let vfs =
            VirtualFileSystem::new(std::path::PathBuf::new(), jx2_vfs::FindFileMode::PakFirst);

        let unmounted = registry
            .resolve_player_action_with_clip_override(
                &vfs,
                CharacterBodyType::StandardMale,
                1,
                false,
                LogicalAction::Run,
                None,
            )
            .expect("unmounted weapon action resolves");
        assert_eq!(
            unmounted.body_ani_path,
            r"\image\player\ani\body\单手类跑步.ani"
        );
        assert_eq!(unmounted.mount_ani_path, None);
        assert_eq!(unmounted.speed_percent, 100);

        // Mounted resolution works directly from `is_mounted = true` without needing `equipment_parts`.
        let mounted = registry
            .resolve_player_action_with_clip_override(
                &vfs,
                CharacterBodyType::StandardMale,
                0,
                true,
                LogicalAction::NormalStand,
                None,
            )
            .expect("mounted action resolves");
        assert_eq!(
            mounted.body_ani_path,
            r"\image\player\ani\body\骑马空手站立.ani"
        );
        assert_eq!(
            mounted.mount_ani_path.as_deref(),
            Some(r"\image\player\ani\mount\骑马空手站立.ani")
        );

        // Missing clip override falls back cleanly to default action paths without panicking or VFS reads.
        let fallback = registry
            .resolve_player_action_with_clip_override(
                &vfs,
                CharacterBodyType::StandardMale,
                0,
                false,
                LogicalAction::NormalStand,
                Some("missing_skill_clip"),
            )
            .expect("fallback action resolves");
        assert_eq!(
            fallback.body_ani_path,
            r"\image\player\ani\body\空手普通站立.ani"
        );
        assert_eq!(fallback.mount_ani_path, None);

        // Unknown body type returns an error.
        let err = NpcResRegistry::default().resolve_player_action_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            0,
            false,
            LogicalAction::NormalStand,
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn shadow_ini_and_decorate_model_info_parse() {
        assert_eq!(
            shadow_ini_path_for_size(1),
            Some(r"\settings\npcres\shadow_s.ini")
        );
        assert_eq!(
            shadow_ini_path_for_size(5),
            Some(r"\settings\npcres\shadow_long.ini")
        );
        assert_eq!(shadow_ini_path_for_size(0), None);

        let shadow_ini =
            b"[Board]\nType=1\nSize=75.0\nRotation=0.5\nColor=160,10,20,30\n[FileNames]\nFileName0=\\image\\player\\Texture\\Shadow.png\n";
        let cfg = ShadowConfig::parse_ini(shadow_ini, 2);
        assert_eq!(cfg.shadow_type, 1);
        assert!((cfg.size - 75.0).abs() < 1e-4);
        assert!((cfg.rotation - 0.5).abs() < 1e-4);
        assert_eq!(cfg.color, [160, 10, 20, 30]);
        assert_eq!(cfg.file_name, r"\image\player\Texture\Shadow.png");

        let deco_ini = b"[TestDeco]\nTrans=1,2,3,4,5,6,7,8,9\nSoltName=S_HR\nMeshName=a.mesh\nMtlName=a.mtl\nAniName=a.ani\n[AltDeco]\nSlotName=S_HL\n";
        let decos = parse_decorate_model_info_ini(deco_ini);
        let td = decos.get("TestDeco").expect("TestDeco");
        assert_eq!(td.slot_name, "S_HR");
        assert_eq!(td.trans, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(decos.get("AltDeco").unwrap().slot_name, "S_HL");
    }
}
