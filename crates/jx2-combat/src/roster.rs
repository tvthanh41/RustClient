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

    #[must_use]
    pub fn field_0(&self, skill_id: u16) -> u16 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.field_0)
    }

    // Remaining 0x6e accessors (field_4, attack_completion_adjust, completion_byte, field_c) are U-1 protocol-parity accessors; see docs/evidence/combat-learned-skill-sync.md.
    #[must_use]
    pub fn field_4(&self, skill_id: u16) -> u8 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.field_4)
    }

    /// Signed attack completion bonus (`+8`, `0x004a6885`).
    #[must_use]
    pub fn attack_completion_adjust(&self, skill_id: u16) -> i8 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.field_6)
    }

    #[must_use]
    pub fn field_2(&self, skill_id: u16) -> u16 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.field_2)
    }

    #[must_use]
    pub fn completion_byte(&self, skill_id: u16) -> u8 {
        self.modifiers
            .get(&skill_id)
            .map_or(0, |m| m.completion_byte)
    }

    #[must_use]
    pub fn field_c(&self, skill_id: u16) -> u16 {
        self.modifiers.get(&skill_id).map_or(0, |m| m.field_c)
    }

    pub fn modifiers(&self) -> impl Iterator<Item = (u16, &S2cSkillModifierRecord)> + '_ {
        self.modifiers.iter().map(|(&id, record)| (id, record))
    }

    pub fn clear(&mut self) {
        self.learned_levels.clear();
        self.modifiers.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_exposes_all_skill_modifier_sync_fields_and_deletes_on_zero() {
        let mut roster = LocalSkillRoster::default();
        let rec = S2cSkillModifierRecord {
            skill_id: 110,
            field_0: 3,
            timing_adjust: -5,
            field_4: 7,
            field_6: -2,
            field_2: 11,
            completion_byte: 1,
            field_c: 42,
        };
        roster.apply_modifier(rec);

        assert_eq!(roster.field_0(110), 3);
        assert_eq!(roster.timing_adjust(110), -5);
        assert_eq!(roster.field_4(110), 7);
        assert_eq!(roster.attack_completion_adjust(110), -2);
        assert_eq!(roster.field_2(110), 11);
        assert_eq!(roster.completion_byte(110), 1);
        assert_eq!(roster.field_c(110), 42);
        assert_eq!(roster.modifiers().count(), 1);

        roster.apply_modifier(S2cSkillModifierRecord {
            skill_id: 110,
            field_0: 0,
            timing_adjust: 0,
            field_4: 0,
            field_6: 0,
            field_2: 0,
            completion_byte: 0,
            field_c: 0,
        });
        assert_eq!(roster.field_0(110), 0);
        assert_eq!(roster.field_c(110), 0);
        assert_eq!(roster.modifiers().count(), 0);
    }
}
