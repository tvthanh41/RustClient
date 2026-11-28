use std::collections::BTreeMap;

use jx2_protocol::S2cSkillModifierRecord;

/// Authoritative learned-skill and supplemental modifier roster for the local player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalSkillRoster {
    learned_levels: BTreeMap<u16, u16>,
    modifiers: BTreeMap<u16, S2cSkillModifierRecord>,
}

impl LocalSkillRoster {
    /// Updates or removes only a learned skill's base level for the local owner
    /// (removes when `base_level == 0`). Supplemental modifiers are handled separately
    /// by [`Self::apply_modifier`] (`0x0048b9e0`). Legacy anchor: `0x0051a0a0`.
    pub fn apply_learned_level(&mut self, skill_id: u16, base_level: u16) {
        if skill_id == 0 {
            return;
        }
        if base_level > 0 {
            self.learned_levels.insert(skill_id, base_level);
        } else {
            self.learned_levels.remove(&skill_id);
        }
    }

    /// Updates or removes only the `player+0x66dc` modifier record (`0x0048b9e0`); never removes `learned_levels`.
    pub fn apply_modifier(&mut self, record: S2cSkillModifierRecord) {
        let Ok(skill_id) = u16::try_from(record.skill_id) else {
            return;
        };
        if skill_id == 0 {
            return;
        }
        if record.is_all_zero() {
            self.modifiers.remove(&skill_id);
        } else {
            self.modifiers.insert(skill_id, record);
        }
    }

    #[must_use]
    pub fn base_level(&self, skill_id: u16) -> Option<u16> {
        self.learned_levels.get(&skill_id).copied()
    }

    /// Iterates `(skill_id, base_level)` in ascending `skill_id` order.
    pub fn learned_levels(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.learned_levels.iter().map(|(&id, &level)| (id, level))
    }

    #[must_use]
    pub fn modifier(&self, skill_id: u16) -> Option<&S2cSkillModifierRecord> {
        self.modifiers.get(&skill_id)
    }

    #[must_use]
    pub fn timing_adjust(&self, skill_id: u16) -> i16 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.timing_adjust)
    }

    pub fn clear(&mut self) {
        self.learned_levels.clear();
        self.modifiers.clear();
    }
}
