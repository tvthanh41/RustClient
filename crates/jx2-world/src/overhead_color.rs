//! Overhead nameplate and health-bar color resolution (`z_unpacked.exe` `0x0047e425..0x0047ec9e`,
//! `0x004f96e2..0x004f9760`, `0x004f9dac..0x004f9f82`).
//!
//! Public library API consumed by `TASK-11-06-07` (`nameplate.rs`).

use std::collections::HashMap;

use jx2_data::DataError;
use jx2_render::{decode_gbk_text, read_vfs_gbk};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{EntityKey, NpcKind, WorldEntity};
use crate::error::WorldError;
use crate::team::{CounterpartLookup, TeamMembership};
use crate::world::WorldState;

/// Virtual path loaded by `KCharacterConfig` (`VA 0x00867118`).
pub const CHARACTER_NAME_COLOR_INI_PATH: &str = r"\settings\npcres\character_name_color.ini";
/// Maximum `LEVEL_DIFF_*` entries parsed (`VA 0x0047e58c`: `cmp idx, 0x20`).
pub const MAX_LEVEL_DIFF_COLORS: usize = 32;
/// Player flag `0x8000` white override (`VA 0x004f9e86`).
pub const PLAYER_FLAG_8000_COLOR_ARGB: u32 = 0xFFFF_FFFF;
/// Kind-13 flag `0x4000_0000` red override (`VA 0x004fa006`).
pub const KIND13_FLAG_40000000_COLOR_ARGB: u32 = 0xFFFF_0000;
/// Stall banner text color (`VA 0x004f996a`: `0x0ffcc662`, opaque ARGB).
pub const STALL_TEXT_COLOR_ARGB: u32 = 0xFFFC_C662;
/// HP bar empty track color (`VA 0x004f987b`: `0x00a0a0a0`, opaque ARGB).
pub const HP_BAR_EMPTY_ARGB: u32 = 0xFFA0_A0A0;
/// HP bar fill colors (`VA 0x004f96f1..0x004f9759`, opaque ARGB).
pub const HP_BAR_GREEN_ARGB: u32 = 0xFF00_FF00;
pub const HP_BAR_YELLOW_ARGB: u32 = 0xFFFF_FF00;
pub const HP_BAR_RED_ARGB: u32 = 0xFFFF_0000;
pub const HP_BAR_PLAYER_MODE2_ARGB: u32 = 0xFFEE_0000;
pub const HP_BAR_PLAYER_MODE3_ARGB: u32 = 0xFFFF_00FF;

// Hardcoded binary fallbacks when keys are omitted in an INI file (`0x0047e425..0x0047ea95`).
const FALLBACK_NPC_DEFAULT: u32 = 0;
const FALLBACK_NPC_TARGET: u32 = 0;
const FALLBACK_NPC_BOSS_NORMAL: u32 = 0;
const FALLBACK_NPC_BOSS_POWERFUL: u32 = 0;
const FALLBACK_PLAYER_FACTION_NONE: u32 = 0;
const FALLBACK_PLAYER_FACTION_BELONG: u32 = 0;
const FALLBACK_PLAYER_TEAM_MEMBER: u32 = 0;
const FALLBACK_PLAYER_PK_FIGHT_1: u32 = 0xFFFF_0000;
const FALLBACK_PLAYER_PK_FIGHT_2: u32 = 0xFFFF_00FF;
const FALLBACK_PLAYER_PK_FIGHT_3: u32 = 0xFF00_00FF;
const FALLBACK_PLAYER_TONG_FIGHT: u32 = 0xFF00_00FF;
const FALLBACK_PLAYER_ENEMY: u32 = 0xFFFF_0000;
const FALLBACK_PLAYER_FRIEND: u32 = 0xFF00_00FF;
const FALLBACK_PLAYER_FRIEND_TEAMMATE: u32 = 0xFFFF_6103;

/// Resolved ARGB colors for an overhead HP bar (`0x004f96e2..0x004f9760`, `0x004f987b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpBarColors {
    pub fill_argb: u32,
    pub empty_argb: u32,
}

/// Parsed `\settings\npcres\character_name_color.ini` palette (`0x00b7f8e4`, `0x0047e425..0x0047ea95`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameColorPalette {
    pub npc_default: u32,
    pub npc_target: u32,
    pub npc_boss_normal: u32,
    pub npc_boss_powerful: u32,
    /// Ordered `(min_level_diff, argb)` pairs (`LEVEL_DIFF_1..=32`).
    pub level_diff_colors: Vec<(i32, u32)>,
    pub player_faction_none: u32,
    pub player_faction_belong: u32,
    pub player_team_member: u32,
    pub player_pk_fight_1: u32,
    pub player_pk_fight_2: u32,
    pub player_pk_fight_3: u32,
    pub player_tong_fight: u32,
    pub player_enemy: u32,
    pub player_friend: u32,
    pub player_friend_teammate: u32,
}

impl Default for NameColorPalette {
    /// Returns the exact shipped `settings.pak` defaults (VFS hash `0x049f95b9`).
    fn default() -> Self {
        Self {
            npc_default: 0xFF00_FF00,
            npc_target: 0xFF00_FF00,
            npc_boss_normal: 0xFF5E_88FF,
            npc_boss_powerful: 0xFFFF_EE00,
            level_diff_colors: vec![
                (-9_999_999, 0xFFC8_C8C8),
                (-8, 0xFFFF_FFFF),
                (5, 0xFFF2_2123),
            ],
            player_faction_none: 0xFFFF_FFFF,
            player_faction_belong: 0xFF95_FF95,
            player_team_member: 0xFF71_97FF,
            player_pk_fight_1: 0xFFFF_CE15,
            player_pk_fight_2: 0xFFFF_82FF,
            player_pk_fight_3: 0xFF00_E4FF,
            player_tong_fight: 0xFF94_00D3,
            player_enemy: 0xFFFF_0000,
            player_friend: 0xFF71_97FF,
            player_friend_teammate: 0xFFFF_CE15,
        }
    }
}

impl NameColorPalette {
    /// Parses `\settings\npcres\character_name_color.ini` text using Kingsoft `KIniFile`
    /// first-key-wins semantics per section and exact binary fallbacks (`0x0047e425..0x0047ea95`).
    pub fn parse_ini(text: &str) -> Result<Self, WorldError> {
        let mut sections: HashMap<String, HashMap<String, (usize, String)>> = HashMap::new();
        let mut current_section = String::new();

        let clean_text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (idx, raw_line) in clean_text.lines().enumerate() {
            let line_num = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
                continue;
            }
            if line.starts_with('[') {
                let Some(close_bracket) = line.find(']') else {
                    return Err(WorldError::Data(DataError::IniParseError {
                        line: line_num,
                        message: format!("invalid INI section header: '{line}'"),
                    }));
                };
                let sec_name = line[1..close_bracket].trim();
                if sec_name.is_empty() {
                    return Err(WorldError::Data(DataError::IniParseError {
                        line: line_num,
                        message: format!("empty INI section header: '{line}'"),
                    }));
                }
                current_section = sec_name.to_string();
                sections.entry(current_section.clone()).or_default();
                continue;
            }
            if let Some((raw_key, raw_val)) = line.split_once('=') {
                let key = raw_key.trim();
                if key.is_empty() {
                    continue;
                }
                let val = strip_ini_comment(raw_val.trim()).to_string();
                // First-key-wins within each section (`KIniFile::GetString`).
                sections
                    .entry(current_section.clone())
                    .or_default()
                    .entry(key.to_string())
                    .or_insert((line_num, val));
            }
        }

        let npc_sec = sections.get("NPC");
        let player_sec = sections.get("PLAYER");

        let mut level_diff_colors = Vec::new();
        for idx in 1..=MAX_LEVEL_DIFF_COLORS {
            let key = format!("LEVEL_DIFF_{idx}");
            match npc_sec.and_then(|sec| sec.get(&key)) {
                None => {
                    if idx == 1 {
                        return Err(WorldError::Data(DataError::IniParseError {
                            line: 1,
                            message: "missing required [NPC] LEVEL_DIFF_1 entry".to_string(),
                        }));
                    }
                    break;
                }
                Some((line_num, raw_val)) => {
                    let (threshold_str, color_str) = raw_val.split_once(',').ok_or_else(|| {
                        WorldError::Data(DataError::IniParseError {
                            line: *line_num,
                            message: format!(
                                "malformed [NPC] {key}='{raw_val}': expected '<diff>,<color>'"
                            ),
                        })
                    })?;
                    let threshold = threshold_str.trim().parse::<i32>().map_err(|_| {
                        WorldError::Data(DataError::IniParseError {
                            line: *line_num,
                            message: format!(
                                "invalid level-diff integer in [NPC] {key}='{raw_val}'"
                            ),
                        })
                    })?;
                    let color = parse_strtoul_u32(color_str.trim()).ok_or_else(|| {
                        WorldError::Data(DataError::IniParseError {
                            line: *line_num,
                            message: format!("invalid color literal in [NPC] {key}='{raw_val}'"),
                        })
                    })?;
                    if color == 0 {
                        return Err(WorldError::Data(DataError::IniParseError {
                            line: *line_num,
                            message: format!("[NPC] {key} color must be non-zero"),
                        }));
                    }
                    level_diff_colors.push((threshold, color));
                }
            }
        }

        Ok(Self {
            npc_default: parse_optional_color(npc_sec, "DEFAULT", FALLBACK_NPC_DEFAULT)?,
            npc_target: parse_optional_color(npc_sec, "TARGET", FALLBACK_NPC_TARGET)?,
            npc_boss_normal: parse_optional_color(
                npc_sec,
                "BOSS_NORMAL",
                FALLBACK_NPC_BOSS_NORMAL,
            )?,
            npc_boss_powerful: parse_optional_color(
                npc_sec,
                "BOSS_POWERFUL",
                FALLBACK_NPC_BOSS_POWERFUL,
            )?,
            level_diff_colors,
            player_faction_none: parse_optional_color(
                player_sec,
                "FACTION_NONE",
                FALLBACK_PLAYER_FACTION_NONE,
            )?,
            player_faction_belong: parse_optional_color(
                player_sec,
                "FACTION_BELONG",
                FALLBACK_PLAYER_FACTION_BELONG,
            )?,
            player_team_member: parse_optional_color(
                player_sec,
                "TEAM_MEMBER",
                FALLBACK_PLAYER_TEAM_MEMBER,
            )?,
            player_pk_fight_1: parse_optional_color(
                player_sec,
                "PK_FIGHT_1",
                FALLBACK_PLAYER_PK_FIGHT_1,
            )?,
            player_pk_fight_2: parse_optional_color(
                player_sec,
                "PK_FIGHT_2",
                FALLBACK_PLAYER_PK_FIGHT_2,
            )?,
            player_pk_fight_3: parse_optional_color(
                player_sec,
                "PK_FIGHT_3",
                FALLBACK_PLAYER_PK_FIGHT_3,
            )?,
            player_tong_fight: parse_optional_color(
                player_sec,
                "TONG_FIGHT",
                FALLBACK_PLAYER_TONG_FIGHT,
            )?,
            player_enemy: parse_optional_color(player_sec, "ENEMY", FALLBACK_PLAYER_ENEMY)?,
            player_friend: parse_optional_color(player_sec, "FRIEND", FALLBACK_PLAYER_FRIEND)?,
            player_friend_teammate: parse_optional_color(
                player_sec,
                "FRIENDTEAMMATE",
                FALLBACK_PLAYER_FRIEND_TEAMMATE,
            )?,
        })
    }

    /// Reads and parses `\settings\npcres\character_name_color.ini` from the VFS.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let bytes = read_vfs_gbk(vfs, CHARACTER_NAME_COLOR_INI_PATH)?;
        let text = decode_gbk_text(&bytes);
        Self::parse_ini(&text)
    }

    /// Resolves boss/elite NPC nameplate color (`VA 0x0047eb10`).
    #[must_use]
    pub fn npc_boss_color(&self, series_raw: i32) -> u32 {
        if series_raw == 2 {
            self.npc_boss_powerful
        } else {
            self.npc_boss_normal
        }
    }

    /// Resolves selected non-combat/dialoger NPC target color (`[NPC] TARGET`, `0x0047eaf0`).
    #[must_use]
    pub fn npc_target_color(&self) -> u32 {
        if self.npc_target != 0 {
            self.npc_target
        } else {
            self.npc_default
        }
    }

    /// Resolves combat NPC nameplate color by `target.level - viewer.level` (`VA 0x0047eb40`).
    #[must_use]
    pub fn npc_level_diff_color(&self, diff: i32) -> u32 {
        for &(threshold, color) in self.level_diff_colors.iter().rev() {
            if diff >= threshold {
                return color;
            }
        }
        self.level_diff_colors
            .first()
            .map(|&(_, color)| color)
            .unwrap_or(self.npc_default)
    }

    /// Resolves player (`kind == 5`) nameplate color in exact binary precedence (`VA 0x0047eba0`).
    #[must_use]
    pub fn player_name_color(
        &self,
        current_camp: u8,
        mode_211: Option<i8>,
        submode_212: Option<i8>,
        is_teammate: bool,
        flag_0x8000000: bool,
        flag_0x40000: bool,
    ) -> u32 {
        if flag_0x8000000 {
            return self.player_enemy;
        }
        if flag_0x40000 {
            return if is_teammate {
                self.player_friend_teammate
            } else {
                self.player_friend
            };
        }
        if current_camp == 0 {
            return if is_teammate {
                self.player_team_member
            } else {
                self.player_faction_none
            };
        }
        if mode_211 == Some(1) {
            return match submode_212 {
                Some(0) => self.player_pk_fight_1,
                Some(1) => self.player_pk_fight_2,
                Some(2) => self.player_pk_fight_3,
                _ => 0,
            };
        }
        if mode_211 == Some(2) {
            return self.player_enemy;
        }
        if mode_211 == Some(3) {
            return self.player_tong_fight;
        }
        if is_teammate {
            self.player_team_member
        } else {
            self.player_faction_belong
        }
    }

    /// Resolves the overhead nameplate color for `target_key` (`0x004f9dac..0x004f9f82`, `0x004fa006`).
    #[must_use]
    pub fn resolve_name_color(
        &self,
        world: &WorldState,
        viewer_key: Option<EntityKey>,
        target_key: EntityKey,
    ) -> u32 {
        let Some(target) = world.get(target_key) else {
            return self.npc_default;
        };
        match target.kind {
            NpcKind::CombatNpc
            | NpcKind::Kind1
            | NpcKind::Kind2
            | NpcKind::MonsterLow
            | NpcKind::Monster => {
                if (target.entity_flags & 0x4000) != 0 || (target.entity_flags & 0x20_0000) != 0 {
                    self.npc_boss_color(target.series.to_raw())
                } else if let Some(viewer) = viewer_key.and_then(|key| world.get(key)) {
                    let diff = i32::from(target.level) - i32::from(viewer.level);
                    self.npc_level_diff_color(diff)
                } else {
                    self.npc_default
                }
            }
            NpcKind::Player => {
                if (target.entity_flags & 0x8000) != 0 {
                    PLAYER_FLAG_8000_COLOR_ARGB
                } else {
                    let is_teammate = viewer_key.is_some_and(|vk| {
                        matches!(
                            world.counterpart_for(vk),
                            CounterpartLookup::Bound(cp) if cp.slot_index == 1
                        ) && world.local_team_membership(target.dw_id) == TeamMembership::Member
                    });
                    self.player_name_color(
                        target.current_camp,
                        target.relation_mode_211,
                        target.relation_submode_212,
                        is_teammate,
                        (target.entity_flags & 0x0800_0000) != 0,
                        (target.entity_flags & 0x0004_0000) != 0,
                    )
                }
            }
            NpcKind::Kind13 => {
                if (target.entity_flags & 0x4000_0000) != 0 {
                    KIND13_FLAG_40000000_COLOR_ARGB
                } else {
                    self.npc_default
                }
            }
            _ => {
                if self.npc_target != 0 && world.selected_entity() == Some(target_key) {
                    self.npc_target
                } else {
                    self.npc_default
                }
            }
        }
    }
}

/// Resolves overhead HP-bar fill and empty-track ARGB colors (`0x004f96e2..0x004f9760`, `0x004f987b`).
#[must_use]
pub fn resolve_hp_bar_colors(entity: &WorldEntity, clamped_life_percent: u8) -> HpBarColors {
    let width = if (entity.entity_flags & 0x4000) != 0 {
        60u32
    } else {
        50u32
    };
    let fill_w = (u32::from(clamped_life_percent.min(100)) * width) / 100;
    let base_fill = if entity.relation_byte_210.is_some_and(|v| v >= 4) {
        HP_BAR_RED_ARGB
    } else if fill_w * 2 > width {
        HP_BAR_GREEN_ARGB
    } else if fill_w * 5 > width {
        HP_BAR_YELLOW_ARGB
    } else {
        HP_BAR_RED_ARGB
    };
    let fill_argb = if entity.kind == NpcKind::Player {
        match entity.relation_mode_211 {
            Some(2) => HP_BAR_PLAYER_MODE2_ARGB,
            Some(3) => HP_BAR_PLAYER_MODE3_ARGB,
            _ => base_fill,
        }
    } else {
        base_fill
    };
    HpBarColors {
        fill_argb,
        empty_argb: HP_BAR_EMPTY_ARGB,
    }
}

fn strip_ini_comment(val: &str) -> &str {
    if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
        return &val[1..val.len() - 1];
    }
    let mut end_idx = val.len();
    if let Some(pos) = val.find("//") {
        end_idx = end_idx.min(pos);
    }
    if let Some(pos) = val.find(';') {
        end_idx = end_idx.min(pos);
    }
    val[..end_idx].trim()
}

/// Parses `0x`/`0X` hexadecimal or decimal `u32` (matching `strtoul(buf, end, 0)` for INI colors).
fn parse_strtoul_u32(s: &str) -> Option<u32> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

fn parse_optional_color(
    section: Option<&HashMap<String, (usize, String)>>,
    key: &str,
    fallback: u32,
) -> Result<u32, WorldError> {
    let Some((line_num, raw_val)) = section.and_then(|sec| sec.get(key)) else {
        return Ok(fallback);
    };
    if raw_val.is_empty() {
        return Ok(fallback);
    }
    parse_strtoul_u32(raw_val).ok_or_else(|| {
        WorldError::Data(DataError::IniParseError {
            line: *line_num,
            message: format!("invalid color literal for key '{key}'='{raw_val}'"),
        })
    })
}
