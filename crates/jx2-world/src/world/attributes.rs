use super::*;

/// Read-only local player equipment eligibility context projected from `WorldState`.
/// See `docs/evidence/character-equip-and-stat-actions.md` §1.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalEquipContext {
    pub level: u16,
    pub reborn_count: Option<u16>,
    pub equip_level_reduction: i16,
    pub sex: u8,
    pub figure: u8,
    pub route: u8,
    pub allowed_weapon_mask: u32,
    pub pk_mode: Option<u8>,
    pub slot_lock_mask: Option<u32>,
    pub faction_reputation: Option<i32>,
    pub task_6b3_state: Option<i32>,
    pub costume_appearance_valid: Option<(bool, bool)>,
}

/// Read-only local player stat-allocation snapshot projected from `WorldState`.
/// See `docs/evidence/character-equip-and-stat-actions.md` §2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalStatAllocationState {
    pub confirmed_remain_points: Option<i32>,
    pub confirmed_base_stats: [i32; 5],
    pub effective_stats: [i32; 5],
    pub anti_addiction: AntiAddictionState,
    pub external_injury: i32,
    pub internal_injury: i32,
    pub reborn_stat_cap: Option<i32>,
    pub doing: NpcDoing,
}

/// Local-player F3 values: decoded `S2C 0x34` tags plus computed Dodge/Accuracy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalCombatAttributes {
    pub fixed_damage: i32,
    pub accuracy: i32,
    pub outer_def_pct: i32,
    pub outer_def_flat: i32,
    pub inner_def_pct: i32,
    pub inner_def_flat: i32,
    pub dodge: i32,
    pub fatal_strike: i32,
    pub crit_rate: i32,
    pub crit_def: i32,
    pub crit_dmg_bonus: i32,
    pub crit_dmg_red: i32,
    pub armor_pierce: i32,
    pub dmg_negation: i32,
    pub cast_speed: i32,
    pub attack_speed: i32,
    pub walk_speed: u16,
    pub run_speed: u16,
    pub element_attack: [i32; 5],
    pub element_defend: [i32; 5],
}

/// Fixed slot count and per-slot byte cap for `KPlayerCollection` (`KPlayer+0x13658 + (slot << 10)`).
/// See docs/evidence/character-progression-systems-parity.md (§1.1).
pub const COLLECTION_SLOT_COUNT: usize = 6;
pub const COLLECTION_SLOT_MAX_BYTES: usize = 0x400;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeridianState {
    pub level: i32,
    pub zhen_qi: i32,
    pub node_levels: [i32; 4],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FairState {
    pub level: i32,
    pub star: i32,
    pub status: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharmState {
    pub categories: [u32; 5],
    pub total: u32,
    pub rank: u32,
}

impl WorldState {
    /// Loads all 22 progression config tables from VFS into `WorldState`.
    /// See docs/evidence/character-progression-systems-parity.md (§3, §3.1).
    pub fn load_progression_tables(&mut self, vfs: &VirtualFileSystem) {
        self.progression_tables = jx2_item::ProgressionCatalog::load_from_vfs(vfs);
    }

    #[must_use]
    pub fn progression_tables(&self) -> &jx2_item::ProgressionCatalog {
        &self.progression_tables
    }

    #[must_use]
    pub fn reputation_title(&self, rank: usize) -> Option<&str> {
        self.progression_tables
            .reputation(rank)
            .map(|row| row.title.as_str())
    }

    #[must_use]
    pub fn life_level_inc(&self, level: i32) -> Option<&jx2_item::LifeLevelIncRow> {
        self.progression_tables.life_level_inc(level)
    }

    #[must_use]
    pub fn muti_exp_for_level(&self, level: i32) -> Option<i32> {
        self.progression_tables
            .muti_exp_info(level)
            .map(|row| row.exp)
    }

    /// Supplies the original VFS context to the skill-level resolver. Legacy anchor: 0x0046c051.
    pub fn resolve_skill_level(
        &self,
        vfs: &jx2_vfs::VirtualFileSystem,
        skill_id: u16,
        level: u8,
    ) -> Result<jx2_combat::SkillLevelData, WorldError> {
        Ok(self.skills.resolve_level(vfs, skill_id, level)?)
    }

    /// Records `S2C 0x50` task `0x602` (`1538`) for `reborn` / `cultural` resolution.
    pub fn set_local_task_0x602(&mut self, value: i32) {
        self.progression.local_task_0x602 = Some(value);
    }

    /// Records `S2C 0x87` `(reborn_hi, cultural_hi)` on `WorldState` and mirrors it to `local_player` if bound.
    pub fn set_local_reborn_hi(&mut self, reborn_hi: u8, cultural_hi: u8) {
        self.progression.local_reborn_hi = Some((reborn_hi, cultural_hi));
        if let Some(entity) = self.local_player.and_then(|key| self.entities.get_mut(key)) {
            entity.reborn_hi = reborn_hi;
            entity.cultural_hi = cultural_hi;
        }
    }

    #[must_use]
    pub fn local_task_0x602(&self) -> Option<i32> {
        self.progression.local_task_0x602
    }

    /// Resolves effective `reborn` (`0..=10`) per `z_unpacked.exe 0x00582830`:
    /// `if reborn_hi != 0 { reborn_hi + 5 } else { task(0x602) & 0xff }`.
    /// Returns `None` before either `S2C 0x87` or `S2C 0x50` (`task 0x602`) is synced.
    #[must_use]
    pub fn local_effective_reborn(&self) -> Option<u8> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        if entity.reborn_hi != 0 {
            Some(entity.reborn_hi.saturating_add(5))
        } else if let Some(task_val) = self.progression.local_task_0x602 {
            Some((task_val & 0xff) as u8)
        } else if self.progression.local_reborn_hi.is_some() {
            Some(0)
        } else {
            None
        }
    }

    /// Resolves effective `cultural` (`Môn Hội`) per `z_unpacked.exe 0x00414ce1..0x00414d3f`:
    /// `if reborn_hi != 0 { cultural_hi } else { (task(0x602) >> 8) & 0xff }` (`0` if `task 0x602` unsynced).
    /// Returns `None` before either `S2C 0x87` or `S2C 0x50` (`task 0x602`) is synced.
    #[must_use]
    pub fn local_effective_cultural(&self) -> Option<u8> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        if entity.reborn_hi != 0 {
            Some(entity.cultural_hi)
        } else if let Some(task_val) = self.progression.local_task_0x602 {
            Some(((task_val >> 8) & 0xff) as u8)
        } else if self.progression.local_reborn_hi.is_some() {
            Some(0)
        } else {
            None
        }
    }

    /// Resolves `(genre, detail)` via `\settings\player\title.txt`.
    #[must_use]
    pub fn resolve_title(&self, genre: u8, detail: u16) -> Option<&str> {
        self.title_table.get(genre, detail)
    }

    /// Projects the local player's equipment eligibility context, or `None` before `S2C 0x23`.
    pub fn local_equip_context(&self) -> Option<LocalEquipContext> {
        let key = self.local_player?;
        let entity = self.entities.get(key)?;
        Some(LocalEquipContext {
            level: entity.level,
            reborn_count: self.local_effective_reborn().map(u16::from),
            equip_level_reduction: entity.stat_sync.equip_level_reduction,
            sex: entity.sex,
            figure: entity.figure,
            route: entity.route,
            allowed_weapon_mask: entity.stat_sync.allowed_weapon_mask,
            pk_mode: self.local_pk.normal_pk_mode(),
            // U-1, U-2, U-4: unobserved upstream writers deferred to server validation.
            slot_lock_mask: None,
            faction_reputation: None,
            task_6b3_state: None,
            costume_appearance_valid: None,
        })
    }

    /// Projects the local player's server-confirmed stat allocation state, or `None` before `S2C 0x23`.
    pub fn local_stat_allocation_state(&self) -> Option<LocalStatAllocationState> {
        let key = self.local_player?;
        let entity = self.entities.get(key)?;
        Some(LocalStatAllocationState {
            confirmed_remain_points: entity.stat_sync.unspent_stat_points,
            confirmed_base_stats: entity.stat_sync.confirmed_base,
            effective_stats: entity.stat_sync.effective,
            anti_addiction: entity.player_normal_sync_mirror.anti_addiction,
            external_injury: entity.stat_sync.external_injury,
            internal_injury: entity.stat_sync.internal_injury,
            reborn_stat_cap: self
                .local_effective_reborn()
                .and_then(|r| self.reborn_table.stat_cap(r)),
            doing: entity.doing,
        })
    }

    /// Local F3 combat values; `None` until the local player is bound.
    #[must_use]
    pub fn local_combat_attributes(&self) -> Option<LocalCombatAttributes> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        let c = entity.stat_sync.combat_attrs;
        let stats = entity.stat_sync.effective;
        let reborn = self.local_effective_reborn().unwrap_or(0);
        Some(LocalCombatAttributes {
            fixed_damage: c.fixed_damage,
            accuracy: self
                .combat_formula
                .accuracy(reborn, entity.level, stats, c.accuracy_bonus),
            outer_def_pct: c.outer_def_pct,
            outer_def_flat: c.outer_def_flat,
            inner_def_pct: c.inner_def_pct,
            inner_def_flat: c.inner_def_flat,
            dodge: self
                .combat_formula
                .dodge(reborn, entity.level, stats, c.dodge_bonus),
            fatal_strike: c.fatal_strike,
            crit_rate: c.crit_rate,
            crit_def: c.crit_def,
            crit_dmg_bonus: c.crit_dmg_bonus,
            crit_dmg_red: c.crit_dmg_red,
            armor_pierce: c.armor_pierce,
            dmg_negation: c.dmg_negation,
            cast_speed: c.cast_speed,
            attack_speed: c.attack_speed,
            walk_speed: c.walk_speed_attr.map_or(entity.walk_speed, u16::from),
            run_speed: c.run_speed_attr.map_or(entity.run_speed, u16::from),
            element_attack: c.element_attack,
            element_defend: c.element_defend,
        })
    }

    /// EXP needed for the local player's next level (`uplevel.txt`, keyed by `reborn_hi` `0..=5`).
    #[must_use]
    pub fn local_next_level_exp(&self) -> Option<i64> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        self.level_exp
            .next_level_exp(entity.level, entity.reborn_hi)
    }

    /// Sets an entity attribute value (`S2C 0x70` / `S2C 0x34`).
    pub fn set_entity_attr(&mut self, key: EntityKey, attr_id: u32, value: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.side_tables
            .entity_attrs
            .entry(key)
            .or_default()
            .insert(attr_id, value);
    }

    /// Queries an entity attribute value stored via `S2C 0x70` / `S2C 0x34`.
    #[must_use]
    pub fn entity_attr(&self, key: EntityKey, attr_id: u32) -> Option<i32> {
        self.side_tables
            .entity_attrs
            .get(&key)
            .and_then(|map| map.get(&attr_id).copied())
    }

    /// Builds [`jx2_combat::SecondarySpeedModifiers`] for `key` and `skill_id` from
    /// `LocalSkillRoster` (`field_0`/`field_2` for the local player) and `S2C 0x70`/`0x34`
    /// entity attributes (`0x97`, `0x98`, `0x93`, `0xa2`, `0x153..=0x157`).
    // See docs/evidence/missile-wait-time-attack-speed-scaling.md §2.3.
    #[must_use]
    pub fn secondary_speed_modifiers(
        &self,
        key: EntityKey,
        skill_id: u16,
    ) -> jx2_combat::SecondarySpeedModifiers {
        let mut mods = if Some(key) == self.local_player {
            jx2_combat::SecondarySpeedModifiers::from_roster(&self.local_skills, skill_id)
        } else {
            jx2_combat::SecondarySpeedModifiers {
                skill_id,
                ..Default::default()
            }
        };
        let attr = |id: u32| self.entity_attr(key, id).unwrap_or(0);
        mods.attr_97_burst_slow = attr(0x97);
        mods.attr_98_ankylose_neg = attr(0x98);
        mods.attr_93_burst_neg = attr(0x93);
        mods.attr_a2_ankylose_speed = attr(0xa2);
        mods.per_skill_speed_slots = [
            attr(0x153) as u32,
            attr(0x154) as u32,
            attr(0x155) as u32,
            attr(0x156) as u32,
            attr(0x157) as u32,
        ];
        mods
    }

    /// Builds [`jx2_combat::CooldownEquipmentModifiers`] for the local player from
    /// `S2C 0x70`/`0x34` entity attributes and `S2C 0x6e` `local_skills` (`0x0051a80a..0x0051aa1b`).
    // See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md §2, Addendum (2026-12-18).
    #[must_use]
    pub fn cooldown_equipment_modifiers(
        &self,
        skill_id: u16,
    ) -> jx2_combat::CooldownEquipmentModifiers {
        let attr = |id: u32| {
            self.local_player
                .and_then(|key| self.entity_attr(key, id))
                .unwrap_or(0)
        };
        jx2_combat::CooldownEquipmentModifiers {
            instant_reset_chance: attr(0x16f),
            skill_cd_reduction_slots: [
                attr(0x14d) as u32,
                attr(0x14e) as u32,
                attr(0x14f) as u32,
                attr(0x150) as u32,
                attr(0x151) as u32,
                attr(0x152) as u32,
            ],
            skill_cd_extension_slots: [
                attr(0x1ee) as u32,
                attr(0x1ef) as u32,
                attr(0x1f0) as u32,
                attr(0x1f1) as u32,
                attr(0x1f2) as u32,
            ],
            global_pct_modifier: attr(0x3c),
            global_flat_reduction: attr(0x96),
            style10_flat_reduction: attr(0x7c),
            skill_timing_adjust: self.local_skills.timing_adjust(skill_id),
        }
    }

    /// Records a local skill cooldown with equipment modifiers and an explicit `0..100` reset roll.
    pub fn record_local_skill_cooldown_with_roll(
        &mut self,
        skill_id: u16,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
        reset_roll_0_to_99: u32,
    ) -> bool {
        let skill_style1 = self.skills.get(skill_id).map_or(0, |def| def.style1);
        let mods = self.cooldown_equipment_modifiers(skill_id);
        self.cooldowns.record_cooldown_with_equipment(
            skill_id,
            skill_style1,
            now_tick,
            action_offset,
            base_delay,
            0,
            0,
            &mods,
            reset_roll_0_to_99,
        )
    }

    /// Records a local skill cooldown with equipment modifiers (`0x0051a80a..0x0051aa9d`).
    pub fn record_local_skill_cooldown(
        &mut self,
        skill_id: u16,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
    ) -> bool {
        self.cooldown_rng_state = self
            .cooldown_rng_state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let roll = self.cooldown_rng_state % 100;
        self.record_local_skill_cooldown_with_roll(
            skill_id,
            now_tick,
            action_offset,
            base_delay,
            roll,
        )
    }

    /// Updates the 7 global feature flags latched from `S2C 0x23 +0xec`.
    pub fn set_global_feature_flags(&mut self, word: u16) {
        self.global_feature_flags = decode_feature_flags(word);
    }

    /// Returns the 7 global feature flags latched from `S2C 0x23 +0xec` (public API for FEAT-13/15).
    #[must_use]
    pub fn global_feature_flags(&self) -> [bool; 7] {
        self.global_feature_flags
    }

    /// Stores `KNpcRes::0x4fb870` aux parameters (`0x24 +0x59..+0x5d`) in entity attrs `0x10_2428`/`0x10_2429`.
    pub fn set_npc_res_aux(&mut self, key: EntityKey, aux_i8: i8, aux_u32: u32) {
        self.set_entity_attr(key, 0x10_2428, i32::from(aux_i8));
        self.set_entity_attr(key, 0x10_2429, aux_u32 as i32);
    }

    /// Returns `(aux_i8, aux_u32)` stored by `set_npc_res_aux`, if present.
    #[must_use]
    pub fn npc_res_aux(&self, key: EntityKey) -> Option<(i8, u32)> {
        let a = self.entity_attr(key, 0x10_2428)? as i8;
        let b = self.entity_attr(key, 0x10_2429)? as u32;
        Some((a, b))
    }

    /// Inserts an effect ID into `[KNpc+0xac0]` (`S2C 0x34` tag `0x6c`).
    pub fn set_entity_state_effect_ac0(&mut self, key: EntityKey, effect_id: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.side_tables
            .state_effects_ac0
            .entry(key)
            .or_default()
            .insert(effect_id);
    }

    /// Removes an effect ID from `[KNpc+0xac0]` (`S2C 0x34` tag `0x6d`).
    pub fn clear_entity_state_effect_ac0(&mut self, key: EntityKey, effect_id: i32) {
        if let Some(set) = self.side_tables.state_effects_ac0.get_mut(&key) {
            set.remove(&effect_id);
        }
    }

    /// Queries active effect IDs stored in `[KNpc+0xac0]`.
    #[must_use]
    pub fn entity_state_effects_ac0(&self, key: EntityKey) -> Option<&BTreeSet<i32>> {
        self.side_tables.state_effects_ac0.get(&key)
    }

    /// Inserts an effect ID into `[KNpc+0xae0]` (`S2C 0x34` tag `0x7c`).
    pub fn set_entity_state_effect_ae0(&mut self, key: EntityKey, effect_id: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.side_tables
            .state_effects_ae0
            .entry(key)
            .or_default()
            .insert(effect_id);
    }

    /// Removes an effect ID from `[KNpc+0xae0]` (`S2C 0x34` tag `0x7d`).
    pub fn clear_entity_state_effect_ae0(&mut self, key: EntityKey, effect_id: i32) {
        if let Some(set) = self.side_tables.state_effects_ae0.get_mut(&key) {
            set.remove(&effect_id);
        }
    }

    /// Queries active effect IDs stored in `[KNpc+0xae0]`.
    #[must_use]
    pub fn entity_state_effects_ae0(&self, key: EntityKey) -> Option<&BTreeSet<i32>> {
        self.side_tables.state_effects_ae0.get(&key)
    }

    /// Records `(mount_aura_byte_c3, flag_c4_nonzero, mount_aura_word_c5)` from `S2C 0x24`.
    pub fn set_mount_aura(&mut self, key: EntityKey, byte_c3: u8, active: bool, word_c5: u16) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.side_tables
            .mount_auras
            .insert(key, (byte_c3, active, word_c5));
    }

    /// Queries mount aura triple `(byte_c3, active, word_c5)` synced by `S2C 0x24`.
    #[must_use]
    pub fn mount_aura(&self, key: EntityKey) -> Option<(u8, bool, u16)> {
        self.side_tables.mount_auras.get(&key).copied()
    }

    /// Records the local player's faction synced by `S2C 0x41`.
    pub fn set_local_faction(&mut self, faction: u8) {
        self.progression.local_faction = Some(faction);
        if let Some(entity) = self.local_player.and_then(|k| self.entities.get_mut(k)) {
            entity.stat_sync.faction = faction;
        }
    }

    /// Local player faction synced by `S2C 0x41`.
    #[must_use]
    pub fn local_faction(&self) -> Option<u8> {
        self.progression.local_faction
    }

    /// Local player Account Gold Coin (`IB Xu`, `KPlayer+0x65e4`) synced by `S2C 0x34` tags `0x59`/`0x5a`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (public library API for `TASK-14-09-03`).
    #[must_use]
    pub fn local_ib_gold_coin(&self) -> u32 {
        self.local_player
            .and_then(|key| self.entities.get(key))
            .map_or(0, |entity| entity.ib_gold_coin)
    }

    /// Local player `CollectionCoin` (`0x0048ad70`) synced by `S2C 0x34` tags `0x5b`/`0x5c`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (public library API for `TASK-14-09-03`).
    #[must_use]
    pub fn local_collection_coin(&self) -> u32 {
        self.local_player
            .and_then(|key| self.entities.get(key))
            .map_or(0, |entity| entity.collection_coin)
    }

    /// Updates local Momentum (`S2C 0x32` sub `0x32`); queues `CDC 0x0f` notification on change.
    pub fn set_local_momentum(&mut self, value: u32) {
        if self.progression.local_momentum != value {
            self.progression.local_momentum = value;
            self.progression.pending_momentum_notifications.push(value);
        }
    }

    #[must_use]
    pub const fn local_momentum(&self) -> u32 {
        self.progression.local_momentum
    }

    pub fn drain_momentum_notifications(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.progression.pending_momentum_notifications)
    }

    /// Read-only Momentum cast-context seam (production consumer: `TASK-13-22-02` `game_session.rs` -> `TASK-13-22-01` `validator.rs`).
    #[must_use]
    pub fn momentum_cast_context(&self) -> Option<i32> {
        self.local_player
            .map(|_| self.progression.local_momentum as i32)
    }

    /// Applies Meridian `KPlayerTask` (`2933`, `2934`, `2947..=2950`). Returns `true` if matched.
    pub fn apply_meridian_task(&mut self, task_id: u32, value: i32) -> bool {
        match task_id {
            2933 => self.progression.local_meridian.level = value,
            2934 => self.progression.local_meridian.zhen_qi = value,
            2947..=2950 => {
                self.progression.local_meridian.node_levels[(task_id - 2947) as usize] = value
            }
            _ => return false,
        }
        true
    }

    #[must_use]
    pub const fn local_meridian(&self) -> MeridianState {
        self.progression.local_meridian
    }

    /// Applies Fair `KPlayerTask` (`3510`, `3230`). Returns `true` if matched.
    pub fn apply_fair_task(&mut self, task_id: u32, value: i32) -> bool {
        match task_id {
            3510 => self.progression.local_fair.level = value,
            3230 => self.progression.local_fair.star = value,
            _ => return false,
        }
        true
    }

    /// Sets Fair status (deferred `GetGameData 0x89` / `0x004139e7` `[eax+0x36d2dc]` seam;
    /// no production S2C caller in `TASK-11-10-02`/`03`/`TASK-15-41-01..03` yet).
    pub fn set_fair_status(&mut self, value: u32) {
        self.progression.local_fair.status = value;
    }

    #[must_use]
    pub const fn local_fair(&self) -> FairState {
        self.progression.local_fair
    }

    /// Stores `S2C 0x92` collection payload for `slot` (`0..6`), clamping length to `0x400` bytes.
    pub fn set_collection_slot(&mut self, slot: u8, mut data: Vec<u8>) {
        if let Some(dst) = self.progression.collection_slots.get_mut(usize::from(slot)) {
            data.truncate(COLLECTION_SLOT_MAX_BYTES);
            *dst = data;
        }
    }

    /// Returns stored non-empty `S2C 0x92` collection payload for `slot` (`0..6`).
    #[must_use]
    pub fn collection_slot(&self, slot: u8) -> Option<&[u8]> {
        self.progression
            .collection_slots
            .get(usize::from(slot))
            .filter(|buf| !buf.is_empty())
            .map(Vec::as_slice)
    }

    /// Compatibility forwarding alias to [`Self::collection_slot`] for existing `jx2-screens` callers
    /// (removable in a post-`TASK-15-41-01..03` cleanup once `jx2-screens` migrates; `TASK-15-41-01..03` does not edit `jx2-world`).
    #[must_use]
    pub fn local_save_blob(&self, category: u8) -> Option<&[u8]> {
        self.collection_slot(category)
    }

    /// Stores clamped `S2C 0xa4` `KPlayerCharm` state (`0x0053d2d0`).
    pub fn set_local_charm_state(&mut self, state: CharmState) {
        self.progression.local_charm_state = state;
    }

    #[must_use]
    pub const fn local_charm_state(&self) -> CharmState {
        self.progression.local_charm_state
    }

    /// Read-only view of local slot-1 player sleep-effect state (public library API for `TASK-11-06-08`).
    #[must_use]
    pub fn local_effect_state(&self) -> LocalPlayerEffectState {
        self.local_effect_state
    }
}
