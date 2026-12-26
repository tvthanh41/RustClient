use std::collections::HashMap;

use jx2_data::DataError;
use jx2_vfs::VirtualFileSystem;

use crate::error::CombatError;

const SKILL_ADJUST_WIN: &str = "\\settings\\skill\\skill_adjust.txt";
const SKILL_ADJUST_UNIX: &str = "settings/skill/skill_adjust.txt";

/// Exact 38-entry damage attribute registry (`z_unpacked.exe` `0x008799d8`, searched by `0x0059d910`).
/// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md §7.1 & Addendum #7.
pub const DAMAGE_ATTRIB_NAMES: [&str; 38] = [
    "common_probability",
    "damage_destroy_zhen",
    "damage_direct_death",
    "damage_pn_attack_add",
    "damage_attack_enemy_def_add",
    "damage_ignore_rebound_per",
    "damage_knockdown",
    "damage_knockback",
    "damage_recovery_delay",
    "damage_yin_life",
    "damage_life",
    "damage_life2",
    "damage_life_monster",
    "damage_life_player",
    "damage_mana",
    "damage_stamina",
    "damage_absorb_life",
    "damage_absorb_mana",
    "damage_absorb_stamina",
    "damage_weapon_perdure",
    "damage_armor_perdure",
    "damage_cause_i_wound_level",
    "damage_cause_o_wound_level",
    "damage_thieve_money",
    "damage_thieve_skill",
    "damage_thieve_item",
    "damage_dispell_type",
    "damage_dispell_num",
    "damage_self_perdure_p",
    "damage_reserved",
    "damage_add_enmity_p",
    "damage_draw_near",
    "damage_interrupt_rate_add",
    "damage_retrusive_rate_add",
    "damage_change_position",
    "damage_zhen",
    "damage_go_near",
    "damage_condition_attribute",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillAdjustAttriType {
    MagicAttrib,
    SkillAttrib,
    DamageAttrib(u8),
}

/// One row from `\settings\skill\skill_adjust.txt` (`KSkillAdjustManager::Init`, `0x005908a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillAdjustEntry {
    pub id: u32,
    pub skill_ids: Vec<u16>,
    pub attri_type: SkillAdjustAttriType,
    pub attri_content: String,
    pub adjust_value: i32,
    pub adjust_percent: i32,
}

impl SkillAdjustEntry {
    /// Applies flat and percentage adjustment: `base + adjust_value + (base * adjust_percent) / 100`.
    #[must_use]
    pub const fn apply_to_value(&self, base: i32) -> i32 {
        base.saturating_add(self.adjust_value)
            .saturating_add(base.saturating_mul(self.adjust_percent) / 100)
    }
}

/// Optional skill-adjustment table (`g_SkillManager + 0x44`, `0x005908a0`).
/// Intentionally exposed `public API for FEAT-13` (runtime `[KNpc+0x39a8]` sync consumer deferred).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillAdjustTable {
    entries: HashMap<u32, SkillAdjustEntry>,
    by_skill: HashMap<u16, Vec<u32>>,
}

impl SkillAdjustTable {
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let bytes =
            match super::load_tab_bytes_with_fallback(vfs, SKILL_ADJUST_WIN, SKILL_ADJUST_UNIX) {
                Ok(bytes) => bytes,
                Err(CombatError::Data(DataError::FileNotFound(_))) => return Ok(Self::default()),
                Err(err) => return Err(err),
            };
        Ok(Self::parse_raw_bytes(&bytes))
    }

    #[must_use]
    pub fn lookup_damage_attrib_index(name: &str) -> Option<u8> {
        DAMAGE_ATTRIB_NAMES
            .iter()
            .position(|&n| n == name)
            .map(|i| i as u8)
    }

    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes
            .split(|&b| b == b'\n')
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l));
        let Some(header) = lines.find(|l| !l.is_empty()) else {
            return Self::default();
        };
        let cols: HashMap<String, usize> = header
            .split(|&b| b == b'\t')
            .enumerate()
            .map(|(i, c)| (String::from_utf8_lossy(c).trim().to_owned(), i))
            .collect();
        let (Some(&c_id), Some(&c_sk), Some(&c_ty), Some(&c_ct)) = (
            cols.get("ID"),
            cols.get("SkillID"),
            cols.get("AttriType"),
            cols.get("AttriContent"),
        ) else {
            return Self::default();
        };
        let (c_val, c_pct) = (
            cols.get("AdjustValue").copied(),
            cols.get("AdjustPercent").copied(),
        );
        let mut entries = HashMap::new();
        let mut by_skill: HashMap<u16, Vec<u32>> = HashMap::new();
        for line in lines.filter(|l| !l.is_empty()) {
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let cell = |idx: usize| {
                cells
                    .get(idx)
                    .map(|c| String::from_utf8_lossy(c).trim().to_owned())
                    .unwrap_or_default()
            };
            let Ok(id) = cell(c_id).parse::<u32>() else {
                continue;
            };
            // 0x00590b4c: first ID wins
            if id == 0 || entries.contains_key(&id) {
                continue;
            }
            let attri_content = cell(c_ct);
            let attri_type = match cell(c_ty).parse::<u8>() {
                Ok(0) => SkillAdjustAttriType::MagicAttrib,
                Ok(1) => SkillAdjustAttriType::SkillAttrib,
                Ok(2) => match Self::lookup_damage_attrib_index(&attri_content) {
                    Some(idx) => SkillAdjustAttriType::DamageAttrib(idx),
                    // 0x00590aac: skip unknown damage attrib
                    None => continue,
                },
                _ => continue,
            };
            let skill_ids: Vec<u16> = cell(c_sk)
                .split(';')
                .filter_map(|s| s.trim().parse::<u16>().ok())
                .filter(|&sid| sid > 0)
                .take(3)
                .collect();
            let adjust_value = c_val.and_then(|i| cell(i).parse::<i32>().ok()).unwrap_or(0);
            let adjust_percent = c_pct.and_then(|i| cell(i).parse::<i32>().ok()).unwrap_or(0);
            for &sid in &skill_ids {
                by_skill.entry(sid).or_default().push(id);
            }
            entries.insert(
                id,
                SkillAdjustEntry {
                    id,
                    skill_ids,
                    attri_type,
                    attri_content,
                    adjust_value,
                    adjust_percent,
                },
            );
        }
        for ids in by_skill.values_mut() {
            ids.sort_unstable();
            ids.dedup();
        }
        Self { entries, by_skill }
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&SkillAdjustEntry> {
        self.entries.get(&id)
    }

    #[must_use]
    pub fn entries_for_skill(&self, skill_id: u16) -> Vec<&SkillAdjustEntry> {
        self.by_skill
            .get(&skill_id)
            .map(|ids| ids.iter().filter_map(|id| self.entries.get(id)).collect())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
