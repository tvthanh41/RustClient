use super::*;

/// Event emitted once when an active skill cast reaches its `release_frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastReleaseEvent {
    pub caster_dw_id: u32,
    pub skill_id: u16,
    pub skill_level: u8,
    pub target: jx2_protocol::WireAttackTarget,
    pub tick: u64,
}

/// Upper bound on unconsumed [`ResolvedSubSkillCast`] events to prevent unbounded growth in live sessions.
pub const MAX_SUB_SKILL_CAST_EVENTS: usize = 256;

/// Resolved `SubSkill1ID`/`SubSkill2ID` trigger emitted on cast release (`0x004a7468..0x004a75fa`).
/// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedSubSkillCast {
    pub caster_dw_id: u32,
    pub parent_skill_id: u16,
    pub sub_skill_id: u16,
    pub sub_skill_level: u8,
    pub probability: i32,
    pub tick: u64,
}

/// Default bounded lifetime in 18 TPS ticks (10.0 s) for one-shot skill `.3e` effects.
pub const DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS: u64 = 180;
/// Maximum unconsumed age in ticks for ready audio buffers on headless `WorldState` stepping.
const MAX_UNCONSUMED_AUDIO_AGE_TICKS: u64 = 36;

/// Scheduled skill audio command queued on [`WorldState`] and projected into [`crate::RenderFrame`].
/// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillAudioCommand {
    Start {
        owner_dw_id: u32,
        skill_id: u16,
        raw_cell: Vec<u8>,
        world_mps: (i32, i32),
        wait_ticks: u16,
        looping: bool,
        crit: bool,
        seed: usize,
    },
    StopPersist {
        owner_dw_id: u32,
        skill_id: u16,
    },
}

/// Matches legacy `KSkillRes::PlaySound` (`0x004670a6`) + `KNpc+0xa9` (`0x004aed20`):
/// female players select token 1 (`crit = true`), male players and non-players select token 0.
#[inline]
fn skill_sound_female_token(entity: &WorldEntity) -> bool {
    entity.kind == NpcKind::Player
        && match entity.sex {
            2 => true,
            1 => false,
            _ => crate::player_visual::sex_for_figure(entity.figure) == 2,
        }
}

/// Active skill `.3e`/`.spr` effect spawned from `skill_res.txt` slots
/// (`LauncherBurstSFX_1/2`, `LauncherEndSFX`, `TargetSFX`, `PersistSFX_1/2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSkillEffect {
    pub raw_sfx_path: Vec<u8>,
    pub anchor_dw_id: Option<u32>,
    pub fallback_mps: (i32, i32),
    pub pos_slot: u8,
    pub height_override: Option<i32>,
    pub dir_override: Option<u8>,
    pub rotate_by_dir: bool,
    pub start_tick: u64,
    pub wait_ticks: u16,
    pub looping: bool,
    pub crit: bool,
    pub persist_owner: Option<(u32, u16)>,
}

#[inline]
fn has_non_empty_sfx_path(raw: &[u8]) -> bool {
    raw.iter().any(|b| !b.is_ascii_whitespace())
}

/// Overhead bubble/script trigger queued by `S2C 0x27` `cmd_state == 7` (`KNpcRes::0x4f9340`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverheadBubbleTrigger {
    pub entity_dw_id: u32,
    pub param1: i32,
    pub param2: i32,
    pub tick: u64,
}

impl WorldState {
    /// Drains all pending [`CastReleaseEvent`]s emitted during simulation ticks.
    pub fn drain_cast_release_events(&mut self) -> Vec<CastReleaseEvent> {
        std::mem::take(&mut self.cast_release_events)
    }

    /// Drains resolved `SubSkill1ID`/`SubSkill2ID` cast-release events.
    ///
    /// Bounded deferred public API seam (`MAX_SUB_SKILL_CAST_EVENTS = 256`).
    // TODO(FEAT-13-23): consume in sub-skill proc/VFX dispatch once unsynced attrs are wired.
    pub fn drain_sub_skill_cast_events(&mut self) -> Vec<ResolvedSubSkillCast> {
        self.sub_skill_cast_events.drain(..).collect()
    }

    pub fn push_overhead_bubble_trigger(&mut self, trigger: OverheadBubbleTrigger) {
        self.overhead_bubble_triggers.push(trigger);
    }

    #[must_use]
    pub fn drain_overhead_bubble_triggers(&mut self) -> Vec<OverheadBubbleTrigger> {
        std::mem::take(&mut self.overhead_bubble_triggers)
    }

    /// Active skill `.3e`/`.spr` effects currently tracked by `WorldState`.
    #[must_use]
    pub fn skill_effects(&self) -> &[ActiveSkillEffect] {
        &self.skill_effects
    }

    #[inline]
    fn next_audio_seed(&mut self) -> usize {
        let seed = self.audio.audio_seed_counter;
        self.audio.audio_seed_counter = self.audio.audio_seed_counter.wrapping_add(1);
        seed
    }

    #[inline]
    fn alloc_audio_seq(&mut self) -> u64 {
        self.audio.next_audio_seq = self.audio.next_audio_seq.saturating_add(1);
        self.audio.next_audio_seq
    }

    pub(super) fn queue_skill_audio(&mut self, cmd: SkillAudioCommand) {
        if matches!(cmd, SkillAudioCommand::Start { wait_ticks, .. } if wait_ticks > 0) {
            self.audio.pending_skill_audio.push(cmd);
        } else {
            let seq = self.alloc_audio_seq();
            self.audio
                .ready_skill_audio
                .push((seq, self.current_tick, cmd));
        }
    }

    fn push_pending_missile_audio(&mut self, ev: crate::render_bridge::MissileAudioEvent) {
        let seq = self.alloc_audio_seq();
        self.audio
            .pending_missile_audio
            .push((seq, self.current_tick, ev));
    }

    pub(super) fn tick_pending_skill_audio(&mut self) {
        let pending = std::mem::take(&mut self.audio.pending_skill_audio);
        let mut remaining = Vec::with_capacity(pending.len());
        let mut ready = Vec::new();
        for cmd in pending {
            match cmd {
                SkillAudioCommand::Start {
                    owner_dw_id,
                    skill_id,
                    raw_cell,
                    world_mps,
                    wait_ticks,
                    looping,
                    crit,
                    seed,
                } => {
                    let next_wait = wait_ticks.saturating_sub(1);
                    if next_wait == 0 {
                        let live_mps = self
                            .by_dw_id
                            .get(&owner_dw_id)
                            .copied()
                            .and_then(|k| self.entities.get(k))
                            .map(WorldEntity::mps_pos)
                            .map_or(world_mps, |m| (m.x, m.y));
                        ready.push(SkillAudioCommand::Start {
                            owner_dw_id,
                            skill_id,
                            raw_cell,
                            world_mps: live_mps,
                            wait_ticks: 0,
                            looping,
                            crit,
                            seed,
                        });
                    } else {
                        remaining.push(SkillAudioCommand::Start {
                            owner_dw_id,
                            skill_id,
                            raw_cell,
                            world_mps,
                            wait_ticks: next_wait,
                            looping,
                            crit,
                            seed,
                        });
                    }
                }
                other => ready.push(other),
            }
        }
        self.audio.pending_skill_audio = remaining;
        for cmd in ready {
            let seq = self.alloc_audio_seq();
            self.audio
                .ready_skill_audio
                .push((seq, self.current_tick, cmd));
        }
        let current_tick = self.current_tick;
        self.audio.ready_skill_audio.retain(|(_, emitted_tick, _)| {
            current_tick.saturating_sub(*emitted_tick) <= MAX_UNCONSUMED_AUDIO_AGE_TICKS
        });
        self.audio
            .pending_missile_audio
            .retain(|(_, emitted_tick, _)| {
                current_tick.saturating_sub(*emitted_tick) <= MAX_UNCONSUMED_AUDIO_AGE_TICKS
            });
    }

    pub(crate) fn ready_skill_audio_since(&self, after_seq: u64) -> (u64, Vec<SkillAudioCommand>) {
        let mut max_seq = after_seq;
        let mut out = Vec::new();
        for (seq, _, cmd) in &self.audio.ready_skill_audio {
            if *seq > after_seq {
                max_seq = max_seq.max(*seq);
                out.push(cmd.clone());
            }
        }
        (max_seq, out)
    }

    pub(crate) fn pending_missile_audio_since(
        &self,
        after_seq: u64,
    ) -> (u64, Vec<crate::render_bridge::MissileAudioEvent>) {
        let mut max_seq = after_seq;
        let mut out = Vec::new();
        for (seq, _, ev) in &self.audio.pending_missile_audio {
            if *seq > after_seq {
                max_seq = max_seq.max(*seq);
                out.push(ev.clone());
            }
        }
        (max_seq, out)
    }

    pub(crate) fn clear_ready_audio_events(&mut self) {
        self.audio.ready_skill_audio.clear();
        self.audio.pending_missile_audio.clear();
    }

    /// Returns `next_skill_id` when `requested_skill_id` matches the active `skill_type == 13`
    /// combo root within `NextSkillWaitTime` (`0x004a7a62..0x004a7ab6`); otherwise `requested_skill_id`.
    /// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
    #[must_use]
    pub fn resolve_combo_cast_skill(&self, key: EntityKey, requested_skill_id: u16) -> u16 {
        let Some(def) = self.skills.get(requested_skill_id) else {
            return requested_skill_id;
        };
        if def.skill_type != 13 {
            return requested_skill_id;
        }
        match self.combo_windows.get(&key) {
            Some(win)
                if win.root_skill_id == requested_skill_id
                    && win.next_skill_id != 0
                    && self.current_tick <= win.expire_tick =>
            {
                win.next_skill_id
            }
            _ => requested_skill_id,
        }
    }

    /// Advances or clears the `NextSkillID` combo window after casting `cast_skill_id` (`0x004a7a62`).
    pub fn record_combo_chain_window(
        &mut self,
        key: EntityKey,
        root_skill_id: u16,
        cast_skill_id: u16,
        skill_level: u8,
    ) {
        if !self
            .skills
            .get(root_skill_id)
            .is_some_and(|d| d.skill_type == 13)
        {
            self.combo_windows.remove(&key);
            return;
        }
        let chain = self.skills.resolve_next_skill_chain(root_skill_id);
        let next_step = if cast_skill_id == root_skill_id {
            chain.first().copied()
        } else {
            chain
                .iter()
                .position(|s| s.skill_id == cast_skill_id)
                .and_then(|idx| chain.get(idx + 1).copied())
        };
        let wait_override = self
            .resolve_cached_skill_level(cast_skill_id, skill_level)
            .and_then(|d| d.attr_value("skill_nextskill_wait_time"))
            .filter(|&v| v > 0);
        if let Some(step) = next_step {
            let wait = wait_override.unwrap_or(step.wait_time).max(0) as u64;
            self.combo_windows.insert(
                key,
                ComboChainWindow {
                    root_skill_id,
                    next_skill_id: step.skill_id,
                    expire_tick: self.current_tick.saturating_add(wait),
                },
            );
        } else {
            self.combo_windows.remove(&key);
        }
    }

    /// Resolves `SubSkill1ID`/`SubSkill2ID` entries on cast release (`0x004a7468..0x004a75fa`).
    /// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
    #[must_use]
    pub fn resolve_cast_sub_skills(
        &mut self,
        caster_dw_id: u32,
        parent_skill_id: u16,
        parent_level: u8,
    ) -> Vec<ResolvedSubSkillCast> {
        let sub_ids = self.skills.resolve_sub_skills(parent_skill_id);
        if sub_ids.is_empty() {
            return Vec::new();
        }
        let sub1_id = self
            .skills
            .combat_row(parent_skill_id)
            .map_or(0, |r| r.sub_skill1_id);
        let level_data = self.resolve_cached_skill_level(parent_skill_id, parent_level);
        // TODO(FEAT-13-23): wire `skill_sub_skill{1,2}_factor`, `attr[0x9f]`, `attr[0x105]`, `attr[0xe3]`, `attr[0x106]`, `[npc+0x344c]`.
        sub_ids
            .into_iter()
            .map(|sub_skill_id| {
                let prob_key = if sub_skill_id == sub1_id {
                    "skill_sub_skill1_probability"
                } else {
                    "skill_sub_skill2_probability"
                };
                let prob = level_data
                    .as_ref()
                    .and_then(|d| d.attr_value(prob_key))
                    .unwrap_or(100)
                    .clamp(0, 100);
                ResolvedSubSkillCast {
                    caster_dw_id,
                    parent_skill_id,
                    sub_skill_id,
                    sub_skill_level: parent_level,
                    probability: prob,
                    tick: self.current_tick,
                }
            })
            .collect()
    }

    /// Spawns `LauncherBurstSFX_1/2` and schedules `LauncherBurstSound_1/2` once per `(key, skill_id, cast_seq)`.
    pub(crate) fn spawn_cast_burst_effects(
        &mut self,
        key: EntityKey,
        skill_id: u16,
        cast_seq: u32,
    ) {
        if self.presented_burst_casts.get(&key) == Some(&(skill_id, cast_seq)) {
            return;
        }
        let Some(entity) = self.entities.get(key) else {
            return;
        };
        let dw_id = entity.dw_id;
        let mps = entity.mps_pos();
        let crit = skill_sound_female_token(entity);
        self.presented_burst_casts.insert(key, (skill_id, cast_seq));
        let burst_sounds = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            for slot in &entry.launcher_burst_sfx {
                if has_non_empty_sfx_path(&slot.raw_path) {
                    self.skill_effects.push(ActiveSkillEffect {
                        raw_sfx_path: slot.raw_path.clone(),
                        anchor_dw_id: Some(dw_id),
                        fallback_mps: (mps.x, mps.y),
                        pos_slot: slot.pos,
                        height_override: None,
                        dir_override: None,
                        rotate_by_dir: true,
                        start_tick: self.current_tick,
                        wait_ticks: slot.waittime_ticks,
                        looping: false,
                        crit: false,
                        persist_owner: None,
                    });
                }
            }
            entry
                .launcher_burst_sound
                .iter()
                .filter(|slot| has_non_empty_sfx_path(&slot.raw_path))
                .map(|slot| {
                    (
                        slot.raw_path.clone(),
                        u16::try_from(slot.waittime_ticks).unwrap_or(0),
                    )
                })
                .collect::<Vec<_>>()
        };
        for (raw_cell, wait_ticks) in burst_sounds {
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: dw_id,
                skill_id,
                raw_cell,
                world_mps: (mps.x, mps.y),
                wait_ticks,
                looping: false,
                crit,
                seed,
            });
        }
    }

    pub(super) fn spawn_cast_end_effect(
        &mut self,
        caster_dw_id: u32,
        skill_id: u16,
        caster_mps: (i32, i32),
    ) {
        let Some(entry) = self.skills.resource_entry(skill_id) else {
            return;
        };
        let slot = &entry.launcher_end_sfx;
        if has_non_empty_sfx_path(&slot.raw_path) {
            self.skill_effects.push(ActiveSkillEffect {
                raw_sfx_path: slot.raw_path.clone(),
                anchor_dw_id: Some(caster_dw_id),
                fallback_mps: caster_mps,
                pos_slot: slot.pos,
                height_override: None,
                dir_override: None,
                rotate_by_dir: true,
                start_tick: self.current_tick,
                wait_ticks: slot.waittime_ticks,
                looping: false,
                crit: false,
                persist_owner: None,
            });
        }
    }

    /// Spawns looping `PersistSFX_1/2` descriptors and persist audio for `(dw_id, skill_id)` (`0x004aa8e0` stage=2).
    pub fn add_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16) {
        let Some(entity) = self
            .by_dw_id
            .get(&dw_id)
            .copied()
            .and_then(|key| self.entities.get(key))
        else {
            return;
        };
        let mps = entity.mps_pos();
        let crit = skill_sound_female_token(entity);
        let persist_sound_raw = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            if !self
                .skill_effects
                .iter()
                .any(|fx| fx.persist_owner == Some((dw_id, skill_id)))
            {
                for slot in &entry.persist_sfx {
                    if has_non_empty_sfx_path(&slot.raw_path) {
                        self.skill_effects.push(ActiveSkillEffect {
                            raw_sfx_path: slot.raw_path.clone(),
                            anchor_dw_id: Some(dw_id),
                            fallback_mps: (mps.x, mps.y),
                            pos_slot: slot.pos,
                            height_override: None,
                            dir_override: None,
                            rotate_by_dir: true,
                            start_tick: self.current_tick,
                            wait_ticks: 0,
                            looping: true,
                            crit: false,
                            persist_owner: Some((dw_id, skill_id)),
                        });
                    }
                }
            }
            entry.persist_sound.raw_path.clone()
        };
        if has_non_empty_sfx_path(&persist_sound_raw)
            && self.audio.active_persist_audio.insert((dw_id, skill_id))
        {
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: dw_id,
                skill_id,
                raw_cell: persist_sound_raw,
                world_mps: (mps.x, mps.y),
                wait_ticks: 0,
                looping: true,
                crit,
                seed,
            });
        }
    }

    /// Removes looping `PersistSFX_1/2` descriptors and stops persist audio for `(dw_id, skill_id)` (`0x004aadb0`).
    pub fn remove_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16) {
        self.skill_effects
            .retain(|fx| fx.persist_owner != Some((dw_id, skill_id)));
        if self.audio.active_persist_audio.remove(&(dw_id, skill_id)) {
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id: dw_id,
                skill_id,
            });
        }
    }

    /// Removes all looping `PersistSFX_1/2` descriptors and stops persist audio owned by `dw_id`.
    pub fn clear_entity_persist_effects(&mut self, dw_id: u32) {
        self.skill_effects
            .retain(|fx| !matches!(fx.persist_owner, Some((owner_id, _)) if owner_id == dw_id));
        let mut stopped_skills: Vec<u16> = self
            .audio
            .active_persist_audio
            .iter()
            .filter_map(|&(owner_id, skill_id)| (owner_id == dw_id).then_some(skill_id))
            .collect();
        stopped_skills.sort_unstable();
        for skill_id in stopped_skills {
            self.audio.active_persist_audio.remove(&(dw_id, skill_id));
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id: dw_id,
                skill_id,
            });
        }
    }

    pub(crate) fn spawn_target_sfx(
        &mut self,
        skill_id: u16,
        anchor_dw_id: Option<u32>,
        fallback_mps: (i32, i32),
        start_tick: u64,
    ) {
        let target_sound = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            let slot = &entry.target_sfx;
            if has_non_empty_sfx_path(&slot.raw_path) {
                self.skill_effects.push(ActiveSkillEffect {
                    raw_sfx_path: slot.raw_path.clone(),
                    anchor_dw_id,
                    fallback_mps,
                    pos_slot: slot.pos,
                    height_override: None,
                    dir_override: None,
                    rotate_by_dir: true,
                    start_tick,
                    wait_ticks: slot.waittime_ticks,
                    looping: false,
                    crit: false,
                    persist_owner: None,
                });
            }
            entry.target_sound.clone()
        };
        if has_non_empty_sfx_path(&target_sound.raw_path) {
            let crit = anchor_dw_id
                .and_then(|id| self.by_dw_id.get(&id).copied())
                .and_then(|key| self.entities.get(key))
                .is_some_and(skill_sound_female_token);
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: anchor_dw_id.unwrap_or(0),
                skill_id,
                raw_cell: target_sound.raw_path,
                world_mps: fallback_mps,
                wait_ticks: u16::try_from(target_sound.waittime_ticks).unwrap_or(0),
                looping: false,
                crit,
                seed,
            });
        }
    }

    pub(crate) fn consume_missile_phase_sfx_events(&mut self, tick: u64) {
        let events = self.missiles.drain_phase_sfx_events();
        for ev in events {
            let (raw_path, sound_index, sound_raw) = {
                let Some(res) = self.missile_table.get_res(ev.def_id) else {
                    continue;
                };
                match ev.phase {
                    jx2_combat::MissilePhase::Collision => (
                        res.collision_sfx_raw.clone(),
                        1u8,
                        res.collision_sound_raw.clone(),
                    ),
                    jx2_combat::MissilePhase::Vanish => (
                        res.vanish_sfx_raw.clone(),
                        2u8,
                        res.vanish_sound_raw.clone(),
                    ),
                    jx2_combat::MissilePhase::Wait | jx2_combat::MissilePhase::Fly => continue,
                }
            };
            if has_non_empty_sfx_path(&raw_path) {
                self.skill_effects.push(ActiveSkillEffect {
                    raw_sfx_path: raw_path,
                    anchor_dw_id: None,
                    fallback_mps: ev.world_mps,
                    pos_slot: 0,
                    height_override: Some(ev.height),
                    dir_override: Some(ev.dir),
                    rotate_by_dir: ev.move_kind != 0,
                    start_tick: tick,
                    wait_ticks: 0,
                    looping: false,
                    crit: ev.crit,
                    persist_owner: None,
                });
            }
            if has_non_empty_sfx_path(&sound_raw) {
                self.push_pending_missile_audio(crate::render_bridge::MissileAudioEvent {
                    def_id: ev.def_id,
                    phase: ev.phase,
                    sound_index,
                    sound_raw,
                    world_mps: ev.world_mps,
                });
            }
        }
    }

    /// Applies one idempotent U-8 sleep-bit update (`KPlayer+0x668c` bit `4`) for the live
    /// slot-1 local counterpart (`TASK-11-06-61`), stamping `current_tick` on clear (`0x004eed00`).
    pub fn apply_local_sleep_bit(
        &mut self,
        expected_owner_dw_id: u32,
        set: bool,
    ) -> PlayerSleepTransition {
        self.apply_local_sleep_bit_at(expected_owner_dw_id, set, self.current_tick)
    }

    /// Timestamped sleep-bit update (`apply_sleep_bit_at`) that resolves the attached `.3e`
    /// resource via `NpcEffectTable::load_transition_effect_3e` when VFS is present.
    pub fn apply_local_sleep_bit_at(
        &mut self,
        expected_owner_dw_id: u32,
        set: bool,
        now_tick: u64,
    ) -> PlayerSleepTransition {
        let Some(cp) = self.counterparts.local_counterpart else {
            return PlayerSleepTransition::Unchanged;
        };
        if cp.dw_id != expected_owner_dw_id
            || self
                .entities
                .get(cp.entity_key)
                .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return PlayerSleepTransition::Unchanged;
        }
        let transition =
            self.local_effect_state
                .apply_sleep_bit_at(expected_owner_dw_id, set, now_tick);
        match transition {
            PlayerSleepTransition::Attached { .. } => {
                if let Some(vfs) = self.vfs.as_ref() {
                    if let Ok(Some((path, _))) =
                        self.npc_effects.load_transition_effect_3e(vfs, transition)
                    {
                        self.loaded_local_effect_3e = Some(path);
                    }
                }
            }
            PlayerSleepTransition::Detached { .. } => {
                self.loaded_local_effect_3e = None;
            }
            PlayerSleepTransition::Unchanged => {}
        }
        transition
    }

    /// Active `.3e` resource IDs on the local slot-1 player (`player_effect.rs`).
    #[must_use]
    pub fn active_local_effect_resource_ids(&self) -> Vec<u32> {
        self.local_effect_state.active_effect_resource_ids()
    }

    /// Last resolved transition `.3e` asset path for local sleep effect, if loaded.
    #[must_use]
    pub fn loaded_local_effect_3e_path(&self) -> Option<&str> {
        self.loaded_local_effect_3e.as_deref()
    }
}
