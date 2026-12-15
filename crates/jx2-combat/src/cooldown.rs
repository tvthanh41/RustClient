use std::collections::HashMap;

use jx2_data::{decode_text, IniDocument};
use jx2_vfs::{VfsError, VirtualFileSystem};

use crate::CombatError;

const SKILL_MUTEX_INI_PATH: &str = r"\settings\skill\skill_mutex.ini";
const SKILL_CD_SHARE_SECTION: &str = "SkillCDShare";

/// Symmetric skill cooldown-sharing groups loaded from `\settings\skill\skill_mutex.ini`.
///
/// Legacy anchor: `KSkillManager` (`0x0046e1b0`, `[SkillCDShare]`, `0x0046eab0`).
#[derive(Debug, Clone, Default)]
pub struct SkillMutexTable {
    cd_share: HashMap<u16, Vec<u16>>,
}

impl SkillMutexTable {
    /// Parses `[SkillCDShare]` (`SkillSet0..N`) from raw INI bytes and inserts symmetric `i != j` links.
    pub fn parse_ini(bytes: &[u8]) -> Self {
        let text = decode_text(bytes);
        let Ok(doc) = IniDocument::parse(&text) else {
            return Self::default();
        };

        let Some(section) = doc.section(SKILL_CD_SHARE_SECTION) else {
            return Self::default();
        };

        let mut table = Self::default();
        for (key, value) in section {
            let Some(suffix) = key.strip_prefix("SkillSet") else {
                continue;
            };
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }

            let skill_ids: Vec<u16> = value
                .split(',')
                .filter_map(|part| part.trim().parse::<u16>().ok())
                .collect();

            for &lhs in &skill_ids {
                for &rhs in &skill_ids {
                    if lhs == rhs {
                        continue;
                    }
                    let linked = table.cd_share.entry(lhs).or_default();
                    if !linked.contains(&rhs) {
                        linked.push(rhs);
                    }
                }
            }
        }

        table
    }

    /// Loads `\settings\skill\skill_mutex.ini` from VFS; returns `Self::default()` if the file is missing.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        match vfs.read(SKILL_MUTEX_INI_PATH) {
            Ok(bytes) => Ok(Self::parse_ini(&bytes)),
            Err(VfsError::FileNotFound(_)) => Ok(Self::default()),
            Err(err) => Err(CombatError::Vfs(err)),
        }
    }

    /// Returns the slice of skill IDs that share cooldowns with `skill_id`.
    pub fn linked_cd_skills(&self, skill_id: u16) -> &[u16] {
        self.cd_share
            .get(&skill_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// Equipment and attribute cooldown modifiers (`z_unpacked.exe 0x0051a80a..0x0051aa9d`).
// TODO(FEAT-23-STAGE2): wire CooldownEquipmentModifiers and record_cooldown_with_equipment into world.rs cast cooldown recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CooldownEquipmentModifiers {
    /// `attr[0x16f]` (`S2C 0x34` tag `0x62`): `1..=100` percent chance of instant cooldown reset.
    pub instant_reset_chance: i32,
    /// `attr[0x14d..=0x152]` (6 packed slots): `(skill_id << 16) | (delta as u16)`.
    pub skill_cd_reduction_slots: [u32; 6],
    /// `attr[0x1ee..=0x1f2]` (5 packed slots): `(skill_id << 16) | (delta as u16)`.
    pub skill_cd_extension_slots: [u32; 5],
    /// `attr[0x3c]`: global percentage cooldown modifier.
    pub global_pct_modifier: i32,
    /// `attr[0x96]`: global flat cooldown reduction.
    pub global_flat_reduction: i32,
    /// `attr[0x7c]`: flat cooldown reduction for `Style1 == 10` skills.
    pub style10_flat_reduction: i32,
    /// `S2cSkillModifierRecord::timing_adjust` (`0x0048bac0` `+0xa`).
    pub skill_timing_adjust: i16,
}

/// Evaluates `attr 0x16f` (`0x0051a820..0x0051a83d`): returns `true` when `1..=100` and `roll < chance`.
#[must_use]
pub const fn should_instant_reset_cooldown(chance: i32, roll_0_to_99: u32) -> bool {
    chance > 0 && chance <= 100 && roll_0_to_99 < chance as u32
}

/// Aggregates `0x0048bac0`, `attr 0x14d..=0x152`, `attr 0x1ee..=0x1f2`, `attr 0x96`, `attr 0x7c`,
/// and `attr 0x3c` into `(effective_pct_modifier, effective_flat_adjust)` (`0x0051a8cd..0x0051aa1b`).
#[must_use]
pub fn aggregate_equipment_cooldown_adjustments(
    skill_id: u16,
    skill_style1: i32,
    pct_modifier: i32,
    flat_adjust: i32,
    mods: &CooldownEquipmentModifiers,
) -> (i32, i32) {
    let mut eff_flat = flat_adjust.saturating_sub(i32::from(mods.skill_timing_adjust));

    for &packed in &mods.skill_cd_reduction_slots {
        let slot_skill = ((packed >> 16) & 0xffff) as u16;
        if slot_skill == skill_id {
            let delta = (packed & 0xffff) as i16;
            eff_flat = eff_flat.saturating_sub(i32::from(delta));
            break;
        }
    }

    for &packed in &mods.skill_cd_extension_slots {
        let slot_skill = ((packed >> 16) & 0xffff) as u16;
        if slot_skill == skill_id {
            let delta = (packed & 0xffff) as i16;
            eff_flat = eff_flat.saturating_add(i32::from(delta));
            break;
        }
    }

    eff_flat = eff_flat.saturating_sub(mods.global_flat_reduction);
    if skill_style1 == 10 {
        eff_flat = eff_flat.saturating_sub(mods.style10_flat_reduction);
    }

    let eff_pct = pct_modifier.saturating_add(mods.global_pct_modifier);
    (eff_pct, eff_flat)
}

/// Tracks readiness deadlines in world ticks and derives the remaining cooldown.
///
/// Legacy anchors: `0x0051a7b0` (deadline writers) and `0x0051af10` (readiness query).
#[derive(Debug, Clone, Default)]
pub struct CombatCooldowns {
    action_deadlines: HashMap<u16, u64>,
    cooldown_deadlines: HashMap<u16, u64>,
    cooldown_durations: HashMap<u16, u32>,
}

impl CombatCooldowns {
    /// Records action and cooldown deadlines for `skill_id` starting at `now_tick`.
    ///
    /// Normal branch (`0x0051aa1e..0x0051aa9d`):
    /// - `action = now_tick + action_offset`
    /// - `delay = max(0, trunc(base_delay * (100 + pct_modifier) / 100) + flat_adjust)`
    /// - `cooldown = action + delay`
    pub fn record_cooldown(
        &mut self,
        skill_id: u16,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
        pct_modifier: i32,
        flat_adjust: i32,
    ) {
        let action_deadline = now_tick.saturating_add(u64::from(action_offset));
        let scaled = (i64::from(base_delay) * (100_i64 + i64::from(pct_modifier))) / 100_i64;
        let delay = u32::try_from((scaled + i64::from(flat_adjust)).max(0)).unwrap_or(u32::MAX);
        let cooldown_deadline = action_deadline.saturating_add(u64::from(delay));
        let total_duration =
            u32::try_from(cooldown_deadline.saturating_sub(now_tick)).unwrap_or(u32::MAX);

        self.action_deadlines.insert(skill_id, action_deadline);
        self.cooldown_deadlines.insert(skill_id, cooldown_deadline);
        self.cooldown_durations.insert(skill_id, total_duration);
    }

    /// Records cooldown deadlines with `attr 0x16f` instant-reset and `attr 0x14d..0x152`
    /// equipment aggregation (`0x0051a80a..0x0051aa9d`). Returns `true` if instant-reset fired.
    #[allow(clippy::too_many_arguments)]
    pub fn record_cooldown_with_equipment(
        &mut self,
        skill_id: u16,
        skill_style1: i32,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
        pct_modifier: i32,
        flat_adjust: i32,
        mods: &CooldownEquipmentModifiers,
        reset_roll_0_to_99: u32,
    ) -> bool {
        if should_instant_reset_cooldown(mods.instant_reset_chance, reset_roll_0_to_99) {
            self.action_deadlines.insert(skill_id, now_tick);
            self.cooldown_deadlines.insert(skill_id, now_tick);
            self.cooldown_durations.insert(skill_id, 0);
            return true;
        }
        let (eff_pct, eff_flat) = aggregate_equipment_cooldown_adjustments(
            skill_id,
            skill_style1,
            pct_modifier,
            flat_adjust,
            mods,
        );
        self.record_cooldown(
            skill_id,
            now_tick,
            action_offset,
            base_delay,
            eff_pct,
            eff_flat,
        );
        false
    }

    /// Returns the recorded action deadline (`+0x260`) for `skill_id`, if any.
    pub fn action_deadline(&self, skill_id: u16) -> Option<u64> {
        self.action_deadlines.get(&skill_id).copied()
    }

    /// Returns remaining cooldown ticks for `skill_id` at `now_tick` (`0` when `deadline <= now_tick`).
    ///
    /// Picks the entry with the maximum `cooldown_deadline` across `skill_id` and all
    /// `mutex.linked_cd_skills(skill_id)` (`0x0051a360`).
    pub fn remaining_ticks(&self, skill_id: u16, now_tick: u64, mutex: &SkillMutexTable) -> u64 {
        self.active_blocking_cooldown(skill_id, now_tick, mutex)
            .map_or(0, |(_, remaining)| remaining)
    }

    /// Returns elapsed cooldown progress in `0.0..1.0` while on cooldown, or `1.0` when ready.
    ///
    /// Legacy anchor: `KSkillList::GetSkillCooldownProgress` (`0x0051a360`).
    pub fn cooldown_progress(&self, skill_id: u16, now_tick: u64, mutex: &SkillMutexTable) -> f32 {
        let Some((blocking_skill, _)) = self.active_blocking_cooldown(skill_id, now_tick, mutex)
        else {
            return 1.0;
        };
        let start_tick = self
            .action_deadlines
            .get(&blocking_skill)
            .copied()
            .unwrap_or(0);
        let end_tick = self
            .cooldown_deadlines
            .get(&blocking_skill)
            .copied()
            .unwrap_or(0);
        if end_tick > now_tick && now_tick >= start_tick {
            (now_tick - start_tick) as f32 / (end_tick - start_tick) as f32
        } else {
            1.0
        }
    }

    /// Returns the remaining cooldown fraction in `0.0..=1.0` for the active blocking skill
    /// (direct or max-deadline linked skill), returning `0.0` when ready or when duration is `0`.
    pub fn cooldown_fraction(&self, skill_id: u16, now_tick: u64, mutex: &SkillMutexTable) -> f32 {
        let Some((blocking_skill, remaining)) =
            self.active_blocking_cooldown(skill_id, now_tick, mutex)
        else {
            return 0.0;
        };

        let total = self
            .cooldown_durations
            .get(&blocking_skill)
            .copied()
            .unwrap_or(0);
        if total == 0 {
            return 0.0;
        }

        (remaining as f32 / total as f32).clamp(0.0, 1.0)
    }

    /// Clears recorded deadlines and durations for the given skill IDs (`0x0051adc0`).
    pub fn clear_skill_ids<I: IntoIterator<Item = u16>>(&mut self, ids: I) {
        for id in ids {
            self.action_deadlines.remove(&id);
            self.cooldown_deadlines.remove(&id);
            self.cooldown_durations.remove(&id);
        }
    }

    /// Iterates skill IDs with recorded cooldown state.
    pub fn tracked_skill_ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.cooldown_deadlines.keys().copied()
    }

    /// Clears all recorded action deadlines, cooldown deadlines, and durations.
    pub fn clear(&mut self) {
        self.action_deadlines.clear();
        self.cooldown_deadlines.clear();
        self.cooldown_durations.clear();
    }

    fn active_blocking_cooldown(
        &self,
        skill_id: u16,
        now_tick: u64,
        mutex: &SkillMutexTable,
    ) -> Option<(u16, u64)> {
        let mut best_id = skill_id;
        let mut best_deadline = self.cooldown_deadlines.get(&skill_id).copied().unwrap_or(0);

        for &linked_id in mutex.linked_cd_skills(skill_id) {
            let linked_deadline = self
                .cooldown_deadlines
                .get(&linked_id)
                .copied()
                .unwrap_or(0);
            if linked_deadline > best_deadline {
                best_deadline = linked_deadline;
                best_id = linked_id;
            }
        }

        (best_deadline > now_tick).then(|| (best_id, best_deadline - now_tick))
    }
}
