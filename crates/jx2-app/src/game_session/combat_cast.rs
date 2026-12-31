use super::*;

struct CastTiming {
    release_frame: u32,
    total_frames: u32,
    burst_speed_rate: i32,
}

impl GameSession {
    /// Resets session-level combat UI/QuickBar state on local-player switch/teardown.
    pub fn reset_session_combat_state(&mut self) {
        self.quickbar.clear_all();
        self.skill_shortcuts.clear_all();
        self.left_skill = None;
        self.right_skill = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.sit_requested = false;
        self.mount_channel = None;
        self.energy_recover_ticks = 0;
    }

    /// Returns elapsed cooldown progress in `0.0..1.0` for `skill_id`, or `1.0` when ready or unlearned.
    ///
    /// Legacy anchor: `KSkillResManager::DrawSkillIcon` (`0x00466a11`) + `GetSkillCooldownProgress` (`0x0051a360`).
    pub fn skill_cooldown_progress(&self, skill_id: u16) -> f32 {
        if self.effective_skill_level(skill_id).is_none() {
            return 1.0;
        }
        self.sim.world.cooldowns.cooldown_progress(
            skill_id,
            self.sim.world.current_tick,
            &self.sim.world.skill_mutex,
        )
    }

    pub(super) fn resolve_skill_cast_interval(&self, skill_id: u16, skill_level: u8) -> i32 {
        self.sim.resolve_skill_cast_interval(skill_id, skill_level)
    }

    fn is_target_hostile(
        &self,
        local_key: jx2_world::EntityKey,
        target_key: jx2_world::EntityKey,
    ) -> bool {
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        matches!(
            self.sim
                .world
                .evaluate_relation(Some(local_key), Some(target_key), &relation_ctx),
            RelationOutcome::Raw(RelationRaw(0x8))
        )
    }

    fn is_target_dw_id_hostile(&self, target_dw_id: u32) -> bool {
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        self.is_target_hostile(local_key, target_key)
    }

    fn is_transient_attack_block(doing: NpcDoing) -> bool {
        matches!(
            doing,
            NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::Hurt
                | NpcDoing::Hurt2
                | NpcDoing::Knockdown
                | NpcDoing::GetUp
                | NpcDoing::KnockBack
                | NpcDoing::Drag
                | NpcDoing::Jump
        )
    }

    fn is_local_transiently_blocked_for_attack(&self) -> bool {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|entity| Self::is_transient_attack_block(entity.doing))
    }

    fn is_target_type1_live_hostile(&self, skill_id: u16, target_dw_id: u32) -> bool {
        let Some(combat_row) = self.sim.world.skills.combat_row(skill_id) else {
            return false;
        };
        if combat_row.target_type != 1 {
            return false;
        }
        let Some(skill_def) = self.sim.world.skills.get(skill_id) else {
            return false;
        };
        if skill_def.skill_type == 8 {
            return false;
        }
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        self.is_target_hostile(local_key, target_key)
    }

    fn resolve_skill_raw_max_range_mps(&self, skill_id: u16, requested_level: Option<u8>) -> i32 {
        let actor_alive = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|actor| !matches!(actor.doing, NpcDoing::Death | NpcDoing::Corpse));
        let equipped_weapon_detail_type = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)))
            .map(|placed| u16::from(placed.item.key.detail));
        let effective_roster = self.effective_skill_roster();
        self.resolve_skill_level_and_range(
            skill_id,
            requested_level,
            actor_alive,
            equipped_weapon_detail_type,
            &effective_roster,
        )
        .3
    }

    fn entity_distance_mps(&self, target_dw_id: u32) -> Option<i32> {
        let local_key = self.sim.world.local_player?;
        let actor = self.sim.world.get(local_key)?;
        let target_key = self.sim.world.get_by_dw_id(target_dw_id)?;
        let target_entity = self.sim.world.get(target_key)?;
        let actor_pos = actor.mps_pos();
        let target_pos = target_entity.mps_pos();
        Some(jx2_combat::mps_distance(
            (actor_pos.x, actor_pos.y),
            (target_pos.x, target_pos.y),
        ))
    }

    fn target_type1_hostile_out_of_range(
        &self,
        skill_id: u16,
        requested_level: Option<u8>,
        target_dw_id: u32,
    ) -> Option<(i32, i32)> {
        if !self.is_target_type1_live_hostile(skill_id, target_dw_id) {
            return None;
        }
        let max_range_mps = self.resolve_skill_raw_max_range_mps(skill_id, requested_level);
        if max_range_mps <= 0 {
            return None;
        }
        let distance_mps = self.entity_distance_mps(target_dw_id)?;
        (distance_mps > max_range_mps).then_some((distance_mps, max_range_mps))
    }

    // See docs/evidence/left-click-auto-attack-and-burst-time-gate.md (§2, `KNpc::SetActiveSkill` / `KNpc::DoAttack`).
    pub(super) fn cast_targeted_or_chase(
        &mut self,
        skill_id: u16,
        requested_level: Option<u8>,
        target_dw_id: u32,
        continue_attack: bool,
    ) -> CombatInputOutcome {
        self.follow_target_dw_id = None;
        let (decision, range_mps) = if let Some((distance_mps, raw_range_mps)) =
            self.target_type1_hostile_out_of_range(skill_id, requested_level, target_dw_id)
        {
            let (precheck, range_mps) = self.check_cast_with_range(
                skill_id,
                requested_level,
                CastTarget::Entity(target_dw_id),
            );
            match precheck {
                CastDecision::Admitted(_) => (
                    CastDecision::Rejected(CastRejection::OutOfRange {
                        distance_mps,
                        max_range_mps: raw_range_mps,
                    }),
                    range_mps,
                ),
                other => (other, range_mps),
            }
        } else {
            self.request_cast_inner(
                skill_id,
                requested_level,
                CastTarget::Entity(target_dw_id),
                false,
            )
        };
        let is_leap = self
            .sim
            .world
            .skills
            .get(skill_id)
            .is_some_and(|def| matches!(def.skill_type, 7 | 14));
        let retain_continue =
            continue_attack && !is_leap && self.is_target_dw_id_hostile(target_dw_id);
        match decision {
            CastDecision::Rejected(CastRejection::OutOfRange { max_range_mps, .. }) => {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    requested_level,
                    range_mps: max_range_mps.max(1),
                    continue_attack: retain_continue,
                    chasing: true,
                });
                let _ = self.check_pending_chase_attack();
                CombatInputOutcome::Moved(true)
            }
            CastDecision::Admitted(_) => {
                if retain_continue {
                    self.pending_chase_attack = Some(PendingChaseAttack {
                        target_dw_id,
                        skill_id,
                        requested_level,
                        range_mps: range_mps.max(1),
                        continue_attack: true,
                        chasing: false,
                    });
                } else {
                    self.pending_chase_attack = None;
                }
                CombatInputOutcome::Cast(decision)
            }
            CastDecision::Rejected(CastRejection::OnCooldown { .. }) if retain_continue => {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    requested_level,
                    range_mps: range_mps.max(1),
                    continue_attack: true,
                    chasing: false,
                });
                CombatInputOutcome::Cast(decision)
            }
            CastDecision::Rejected(CastRejection::ActorUnavailable)
                if retain_continue && self.is_local_transiently_blocked_for_attack() =>
            {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    requested_level,
                    range_mps: range_mps.max(1),
                    continue_attack: true,
                    chasing: false,
                });
                CombatInputOutcome::Cast(decision)
            }
            _ => {
                self.pending_chase_attack = None;
                CombatInputOutcome::Cast(decision)
            }
        }
    }

    // See docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md (§4, 0x0058fd00..0x0058ffdb, 0x00510820)
    // and docs/evidence/left-click-auto-attack-and-burst-time-gate.md (§2).
    pub(super) fn check_pending_chase_attack(&mut self) -> bool {
        let Some(chase) = self.pending_chase_attack else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.pending_chase_attack = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.pending_chase_attack = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_chase_attack = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let local_doing = local_entity.doing;

        let Some(target_key) = self.sim.world.get_by_dw_id(chase.target_dw_id) else {
            self.pending_chase_attack = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.pending_chase_attack = None;
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_chase_attack = None;
            return false;
        }
        if chase.continue_attack && !self.is_target_hostile(local_key, target_key) {
            self.pending_chase_attack = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();

        let dx = i64::from(local_pos.x) - i64::from(target_pos.x);
        let dy = i64::from(local_pos.y) - i64::from(target_pos.y);
        let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
        let range_sq = i64::from(chase.range_mps).saturating_mul(i64::from(chase.range_mps));
        let approach_range = if chase.range_mps <= 40 {
            chase.range_mps
        } else {
            ((chase.range_mps * 2) / 3).max(40).min(chase.range_mps)
        };
        let approach_sq = i64::from(approach_range).saturating_mul(i64::from(approach_range));
        let need_move = if chase.chasing {
            dist_sq > approach_sq
        } else {
            dist_sq > range_sq
        };

        if need_move {
            if !chase.chasing {
                if let Some(pending) = self.pending_chase_attack.as_mut() {
                    pending.chasing = true;
                }
            }
            let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
            true
        } else {
            if chase.chasing {
                if let Some(pending) = self.pending_chase_attack.as_mut() {
                    pending.chasing = false;
                }
            }
            if let Some((_, max_range_mps)) = self.target_type1_hostile_out_of_range(
                chase.skill_id,
                chase.requested_level,
                chase.target_dw_id,
            ) {
                self.pending_chase_attack = Some(PendingChaseAttack {
                    range_mps: max_range_mps.max(1),
                    chasing: true,
                    ..chase
                });
                let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
                return true;
            }
            self.sim.world.halt_walk_run(local_key);
            let (decision, updated_range) = self.request_cast_inner(
                chase.skill_id,
                chase.requested_level,
                CastTarget::Entity(chase.target_dw_id),
                true,
            );
            match decision {
                CastDecision::Admitted(_) => {
                    if chase.continue_attack {
                        self.pending_chase_attack = Some(PendingChaseAttack {
                            range_mps: updated_range.max(1),
                            chasing: false,
                            ..chase
                        });
                    } else {
                        self.pending_chase_attack = None;
                    }
                    true
                }
                CastDecision::Rejected(CastRejection::OutOfRange { max_range_mps, .. }) => {
                    self.pending_chase_attack = Some(PendingChaseAttack {
                        range_mps: max_range_mps.max(1),
                        chasing: true,
                        ..chase
                    });
                    let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
                    true
                }
                CastDecision::Rejected(CastRejection::OnCooldown { .. }) => true,
                CastDecision::Rejected(CastRejection::ActorUnavailable)
                    if Self::is_transient_attack_block(local_doing) =>
                {
                    true
                }
                _ => {
                    self.pending_chase_attack = None;
                    true
                }
            }
        }
    }

    /// Checks a request using the current world entity, target and skill state. Legacy anchor: 0x004a2f00.
    #[must_use]
    pub fn check_cast(&self, skill_id: u16, target: CastTarget) -> CastDecision {
        self.check_cast_with_range(skill_id, None, target).0
    }

    fn resolve_skill_level_and_range(
        &self,
        skill_id: u16,
        requested_level: Option<u8>,
        actor_alive: bool,
        equipped_weapon_detail_type: Option<u16>,
        effective_roster: &jx2_combat::LocalSkillRoster,
    ) -> (u8, bool, Option<jx2_combat::SkillLevelData>, i32) {
        let is_default_normal_attack = skill_id
            == self
                .sim
                .world
                .skills
                .default_normal_skill_for_weapon(equipped_weapon_detail_type);

        // Pass level 1 when unlearned so validate_cast reports SkillNotLearned (except the active
        // weapon's default normal attack, which is castable at level 1 without being in local_skills).
        // Map base_level > u8::MAX to 0 so is_valid_skill_level rejects instead of clamping to 255.
        let learned_level = effective_roster.base_level(skill_id);
        let chosen_level = requested_level.filter(|&lvl| lvl > 0).or_else(|| {
            [self.right_skill, self.left_skill]
                .into_iter()
                .flatten()
                .find(|&(id, _)| id == skill_id)
                .map(|(_, lvl)| lvl)
                .filter(|&lvl| lvl > 0)
        });
        let skill_level = learned_level.map_or(1, |lvl| {
            let learned_u8 = u8::try_from(lvl).unwrap_or(0);
            if learned_u8 == 0 {
                0
            } else if let Some(chosen) = chosen_level {
                chosen.min(learned_u8)
            } else {
                learned_u8
            }
        });

        let skill_def = self.sim.world.skills.get(skill_id);
        // Active right-selectable skill types; excludes passive (3), sit (6), item (50), etc.
        let skill_supported =
            skill_def.is_some_and(|def| !matches!(def.skill_type % 100, 0 | 3 | 6 | 25 | 50));

        let combat_row = self.sim.world.skills.combat_row(skill_id);
        let fallback_range = combat_row.map_or(0, |row| row.use_range);
        let level_valid = self
            .sim
            .world
            .skills
            .is_valid_skill_level(skill_id, skill_level);
        // Skip VFS script I/O when validate_cast will reject before range/cost evaluation.
        let level_data = if actor_alive
            && skill_def.is_some()
            && level_valid
            && (learned_level.is_some() || (is_default_normal_attack && skill_level == 1))
            && skill_supported
        {
            self.sim
                .resolve_skill_level(skill_id, skill_level)
                .and_then(Result::ok)
        } else {
            None
        };
        let max_range_mps = level_data
            .as_ref()
            .and_then(|data| data.attr_value("skill_use_range"))
            .unwrap_or(fallback_range);
        (skill_level, skill_supported, level_data, max_range_mps)
    }

    fn check_cast_with_range(
        &self,
        skill_id: u16,
        requested_level: Option<u8>,
        target: CastTarget,
    ) -> (CastDecision, i32) {
        self.check_cast_with_range_and_combo_root(skill_id, None, requested_level, target)
    }

    fn check_cast_with_range_and_combo_root(
        &self,
        skill_id: u16,
        combo_root: Option<u16>,
        requested_level: Option<u8>,
        target: CastTarget,
    ) -> (CastDecision, i32) {
        let Some(local_key) = self.sim.world.local_player else {
            return (CastDecision::Rejected(CastRejection::ActorUnavailable), 0);
        };
        let Some(actor) = self.sim.world.get(local_key) else {
            return (CastDecision::Rejected(CastRejection::ActorUnavailable), 0);
        };
        let actor_alive = !matches!(actor.doing, NpcDoing::Death | NpcDoing::Corpse);
        let actor_pos = actor.mps_pos();

        let equipped_weapon = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)));
        let equipped_weapon_detail_type =
            equipped_weapon.map(|placed| u16::from(placed.item.key.detail));
        let effective_roster = self.cast_validation_roster(skill_id, combo_root);
        let (skill_level, skill_supported, level_data, max_range_mps) = self
            .resolve_skill_level_and_range(
                skill_id,
                requested_level,
                actor_alive,
                equipped_weapon_detail_type,
                &effective_roster,
            );

        let combat_row = self.sim.world.skills.combat_row(skill_id);
        let fallback_cast_in_city = combat_row.is_none_or(|row| row.cast_in_city);
        let target_type = combat_row.map_or(2, |row| row.target_type);
        let fallback_valid_object = combat_row.map_or(0, |row| row.valid_object);
        let horse_limit = combat_row.map_or(0, |row| row.horse_limit);
        let weapon_limit = combat_row.map_or(-1, |row| row.weapon_limit);
        let vitals = actor.vital_sync;
        let (cast_in_city, valid_object, mana_cost, life_cost, stamina_cost) =
            if let Some(data) = level_data.as_ref() {
                let mana = data.cost_mana().max(0);
                let life = resolve_percent_cost(
                    data.attr_value("cost_life_point").unwrap_or(0),
                    data.attr_value("cost_life_percent").unwrap_or(0),
                    vitals.max_life,
                );
                let stamina = data.attr_value("cost_stamina_point").unwrap_or(0).max(0);
                let valid_object = data
                    .attr_value("skill_valid_object")
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(fallback_valid_object);
                (
                    data.attr_value("skill_cast_in_city")
                        .map_or(fallback_cast_in_city, |v| v != 0),
                    valid_object,
                    mana,
                    life,
                    stamina,
                )
            } else {
                (fallback_cast_in_city, fallback_valid_object, 0, 0, 0)
            };

        let actor_is_riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        // `0x004abdb0` (`KNpc::IsRidingWarHorse`): slot 0xa horse kind == 6 (Yang Family) or 20.
        let actor_has_warhorse = actor_is_riding
            && self.items.as_ref().is_some_and(|items| {
                let view = EquipmentView::new(&items.inventory, &items.equipment_slots);
                view.equipped(EquipmentSlot::new(0xa)).is_some_and(|horse| {
                    items.catalog.get(horse.item.key).is_some_and(|tpl| {
                        let horse_kind = tpl.require_non_novice_or_horse_kind();
                        (horse_kind == 6 && actor.current_camp == 6) || horse_kind == 20
                    })
                })
            });
        let equipped_weapon_durability = equipped_weapon.and_then(|placed| {
            placed
                .item
                .details
                .as_ref()
                .map(|d| i32::from(i16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]])))
        });

        let (target_mps, target_alive, relation_allows_attack) =
            self.cast_target_context(local_key, target);

        let snap = CastSnapshot {
            skill_id,
            skill_level,
            skill_supported,
            target_type,
            valid_object,
            target,
            actor_dw_id: Some(actor.dw_id),
            actor_mps: (actor_pos.x, actor_pos.y),
            actor_alive,
            actor_is_riding,
            actor_has_warhorse,
            actor_in_city: (actor.entity_flags & 0x8) != 0,
            cast_in_city,
            horse_limit,
            weapon_limit,
            equipped_weapon_detail_type,
            equipped_weapon_durability,
            actor_mana: self.local_mana_values().map(|(m, _)| m),
            actor_life: vitals.life,
            life_cost,
            actor_stamina: vitals.stamina.map(i32::from),
            stamina_cost,
            target_mps,
            target_alive,
            relation_allows_attack,
            max_range_mps,
            mana_cost,
            current_tick: self.sim.loop_rate,
        };

        let extended_snap = self.extended_cast_snapshot(snap, level_data.as_ref());
        let decision = validate_cast_extended(
            &self.sim.world.skills,
            &effective_roster,
            &self.sim.world.cooldowns,
            &self.sim.world.skill_mutex,
            &extended_snap,
        );
        (decision, max_range_mps)
    }

    fn cast_validation_roster(
        &self,
        skill_id: u16,
        combo_root: Option<u16>,
    ) -> jx2_combat::LocalSkillRoster {
        let mut effective_roster = self.effective_skill_roster();
        if let Some(root_id) = combo_root {
            if root_id != skill_id && effective_roster.base_level(skill_id).is_none() {
                if let Some(root_level) = effective_roster.base_level(root_id) {
                    effective_roster.apply_learned_level(skill_id, root_level);
                }
            }
        }
        effective_roster
    }

    fn cast_target_context(
        &self,
        local_key: jx2_world::EntityKey,
        target: CastTarget,
    ) -> (Option<(i32, i32)>, bool, bool) {
        match target {
            CastTarget::Entity(dw_id) => {
                if let Some(target_key) = self.sim.world.get_by_dw_id(dw_id) {
                    if let Some(target_entity) = self.sim.world.get(target_key) {
                        let target_pos = target_entity.mps_pos();
                        let alive =
                            !matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse);
                        // Client peace byte `KNpc+0x39a5` has no nonzero writer and stays 0
                        // (`docs/evidence/task-36-peace-byte-writer-trace.md`).
                        (
                            Some((target_pos.x, target_pos.y)),
                            alive,
                            self.is_target_hostile(local_key, target_key),
                        )
                    } else {
                        (None, false, false)
                    }
                } else {
                    (None, false, false)
                }
            }
            CastTarget::Trap(trap_id) => {
                let pos = u32::try_from(trap_id)
                    .ok()
                    .and_then(|obj_id| self.sim.world.ground_objects.get(obj_id))
                    .map(|obj| (obj.mps_x, obj.mps_y));
                (pos, pos.is_some(), true)
            }
            CastTarget::GroundMps { .. } => (None, false, false),
        }
    }

    fn extended_cast_snapshot(
        &self,
        snap: CastSnapshot,
        level_data: Option<&jx2_combat::SkillLevelData>,
    ) -> ExtendedCastSnapshot {
        let is_pk = matches!(snap.target, CastTarget::Entity(dw_id) if self
            .sim
            .world
            .get_by_dw_id(dw_id)
            .and_then(|k| self.sim.world.get(k))
            .is_some_and(|e| e.kind == jx2_world::NpcKind::Player));
        let costs = level_data
            .map(|d| ExtendedCastCosts::from_level_data(d, is_pk))
            .unwrap_or_default();
        let mut available_reagents: Vec<(u32, i32)> = Vec::new();
        if let Some(items) = self.items.as_ref() {
            if let Some(bag) = items.inventory.room_view(ROOM_BAG) {
                for placed in bag.cells.into_iter().flatten() {
                    let count = placed.item.quantity().map_or(1, |q| i32::from(q.get()));
                    let packed_gd = (u32::from(placed.item.key.genre) << 16)
                        | u32::from(placed.item.key.detail);
                    available_reagents.push((packed_gd, count));
                    if packed_gd != u32::from(placed.item.key.particular) {
                        available_reagents.push((u32::from(placed.item.key.particular), count));
                    }
                }
            }
        }
        // Slot 12 holds genre=2 thrown weapon (detail 11) or ammo (detail 15); see equipment.rs::default_slot.
        let equip_slot_12_detail = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(12)))
            .map(|placed| placed.item.key.detail);
        let has_thrown_weapon = self
            .items
            .as_ref()
            .map(|_| equip_slot_12_detail == Some(11));
        let has_ammo = self
            .items
            .as_ref()
            .map(|_| equip_slot_12_detail == Some(15));

        // Unsynced pools (gas, spirit, lingli, tianzi, love_degree) stay `None` (skipped by `check_pool_cost`).
        ExtendedCastSnapshot {
            base: snap,
            costs,
            actor_max_mana: self.local_mana_values().map(|(_, max)| max),
            actor_gas: None,
            actor_max_gas: None,
            actor_spirit: None,
            actor_momentum: self.sim.world.momentum_cast_context(),
            actor_lingli: None,
            actor_tianzi: None,
            actor_love_degree: None,
            available_reagents,
            has_thrown_weapon,
            has_ammo,
        }
    }

    /// Queues one attack after validating the local request. Legacy anchor: 0x004a086a.
    pub fn request_cast(&mut self, skill_id: u16, target: CastTarget) -> CastDecision {
        self.request_cast_inner(skill_id, None, target, false).0
    }

    pub(super) fn request_cast_inner(
        &mut self,
        skill_id: u16,
        requested_level: Option<u8>,
        target: CastTarget,
        preserve_pending_chase: bool,
    ) -> (CastDecision, i32) {
        if let Some(admitted) = self.try_release_following_cast(skill_id, target) {
            return (CastDecision::Admitted(admitted), 0);
        }
        let effective_skill_id = self.sim.world.local_player.map_or(skill_id, |k| {
            self.sim.world.resolve_combo_cast_skill(k, skill_id)
        });
        let combo_root = (effective_skill_id != skill_id).then_some(skill_id);
        let (decision, max_range_mps) = self.check_cast_with_range_and_combo_root(
            effective_skill_id,
            combo_root,
            requested_level,
            target,
        );
        let CastDecision::Admitted(admitted) = decision else {
            return (decision, max_range_mps);
        };
        let wire_target = self.admitted_cast_wire_target(target, admitted, max_range_mps);
        let decision =
            match self.start_admitted_cast(skill_id, admitted, wire_target, preserve_pending_chase)
            {
                Ok(()) => decision,
                Err(rejection) => CastDecision::Rejected(rejection),
            };
        (decision, max_range_mps)
    }

    fn try_release_following_cast(
        &mut self,
        skill_id: u16,
        target: CastTarget,
    ) -> Option<jx2_combat::AdmittedCast> {
        // Legacy `0x004a029c..0x004a035b`: burst_mode == 1 re-cast snaps to release and sends
        // C2S 0x23/0x26 before CanCast/cooldown rejection without overwriting `active_cast`.
        let local_key = self.sim.world.local_player?;
        let active_level = self
            .sim
            .world
            .get(local_key)
            .and_then(|e| e.active_cast)
            .map(|c| c.skill_level);
        if !self
            .sim
            .world
            .try_interrupt_following_burst_mode(local_key, skill_id)
        {
            return None;
        }
        let skill_level = active_level.unwrap_or(1);
        self.queue_cast_packet(skill_id, skill_level, wire_attack_target(target));
        Some(jx2_combat::AdmittedCast {
            skill_id,
            skill_level,
            target,
            distance_mps: 0,
        })
    }

    fn admitted_cast_wire_target(
        &self,
        target: CastTarget,
        admitted: jx2_combat::AdmittedCast,
        max_range_mps: i32,
    ) -> WireAttackTarget {
        let in_raw_range = |id: u32| {
            max_range_mps <= 0
                || self
                    .entity_distance_mps(id)
                    .is_some_and(|dist| dist <= max_range_mps)
        };
        match target {
            CastTarget::Entity(id)
                if self.is_target_type1_live_hostile(admitted.skill_id, id) && in_raw_range(id) =>
            {
                WireAttackTarget::EntityId(id)
            }
            _ => wire_attack_target(admitted.target),
        }
    }

    fn start_admitted_cast(
        &mut self,
        root_skill_id: u16,
        admitted: jx2_combat::AdmittedCast,
        wire_target: WireAttackTarget,
        preserve_pending_chase: bool,
    ) -> Result<(), CastRejection> {
        let combat_row = self.sim.world.skills.combat_row(admitted.skill_id);
        let skill_def = self.sim.world.skills.get(admitted.skill_id);
        let skill_type = skill_def.map(|def| def.skill_type);
        let style1 = skill_def.map_or(0, |def| def.style1);
        let level_data = self
            .sim
            .resolve_skill_level(admitted.skill_id, admitted.skill_level)
            .and_then(Result::ok);
        let CastTiming {
            release_frame,
            total_frames,
            burst_speed_rate,
        } = self.cast_timing(
            admitted.skill_id,
            skill_type.unwrap_or(1),
            style1,
            combat_row,
            level_data.as_ref(),
        );
        let cooldown_delay_ticks =
            self.resolve_skill_cast_interval(admitted.skill_id, admitted.skill_level);

        let local_key = self
            .sim
            .world
            .local_player
            .ok_or(CastRejection::ActorUnavailable)?;
        let caster_mps = self
            .sim
            .world
            .get(local_key)
            .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
        let (target_x, target_y) = match wire_target {
            WireAttackTarget::EntityId(id) => self
                .sim
                .world
                .get_by_dw_id(id)
                .and_then(|target_key| self.sim.world.get(target_key))
                .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                    let mps = target_entity.mps_pos();
                    (mps.x, mps.y)
                }),
            WireAttackTarget::GroundMps { x, y } => (x, y),
            WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
        };
        let frames = Some(u16::try_from(total_frames).unwrap_or(u16::MAX));
        // See docs/evidence/khinh-cong-leap-trajectory.md (§2): `skill_type == 7 | 14` routes to 3-phase leap.
        let leap_speed = combat_row.map_or(30, |r| r.burst_speed);
        let cmd = match skill_type {
            Some(skill_type @ (7 | 14)) => NpcCommand::Leap {
                skill_id: admitted.skill_id,
                skill_level: admitted.skill_level,
                skill_type,
                target_x,
                target_y,
                up_frames: combat_row.map_or(8, |r| r.burst_time),
                down_frames: combat_row.map_or(8, |r| r.ankylose_time),
                speed: leap_speed,
            },
            _ => NpcCommand::Attack {
                target_x,
                target_y,
                frames,
            },
        };
        // Gate packet emission on FSM acceptance (`0x004a086a`).
        if !matches!(self.sim.world.send_command(local_key, cmd), Ok(true)) {
            return Err(CastRejection::ActorUnavailable);
        }

        self.mount_channel = None;
        self.follow_target_dw_id = None;
        if !preserve_pending_chase {
            self.pending_chase_attack = None;
        }
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }

        if let Some(entity) = self.sim.world.get_mut(local_key) {
            let cast_seq = entity.allocate_cast_seq();
            entity.last_skill_id = admitted.skill_id;
            entity.last_skill_level = admitted.skill_level;
            entity.last_attack_target = Some(wire_target);
            entity.burst_speed_rate = burst_speed_rate;
            entity.active_cast = Some(ActiveCastState {
                skill_id: admitted.skill_id,
                skill_level: admitted.skill_level,
                target: wire_target,
                release_frame,
                total_frames,
                released: false,
                cooldown_delay_ticks,
                cast_seq,
                chain_depth: 0,
            });
            if skill_type == Some(20) {
                let param1 = level_data
                    .as_ref()
                    .and_then(|d| d.attr_value("skill_param1"))
                    .unwrap_or(0);
                if param1 != 0 {
                    entity.rush = Some(jx2_world::RushState {
                        speed_mps_per_tick: param1.saturating_abs(),
                        allow_pass_target: param1 < 0,
                        target_mps: (target_x, target_y),
                    });
                }
            }
        }

        // See docs/evidence/khinh-cong-leap-trajectory.md (§3): `skill_type == 7` starts cooldown
        // on `Special3` completion (`0x004a63fd`), not on entry (`0x004a3b73`).
        let defer_leap_cooldown = matches!(skill_type, Some(7)) && leap_speed > 0;
        if !defer_leap_cooldown {
            let action_offset = if matches!(skill_type, Some(17 | 20)) {
                0
            } else {
                total_frames
            };
            self.sim.world.record_local_skill_cooldown(
                admitted.skill_id,
                self.sim.loop_rate,
                action_offset,
                cooldown_delay_ticks,
            );
        }

        self.queue_cast_packet(admitted.skill_id, admitted.skill_level, wire_target);
        self.sim.world.record_combo_chain_window(
            local_key,
            root_skill_id,
            admitted.skill_id,
            admitted.skill_level,
        );
        Ok(())
    }

    fn cast_timing(
        &self,
        skill_id: u16,
        skill_type: i32,
        style1: i32,
        combat_row: Option<&jx2_combat::SkillCombatRow>,
        level_data: Option<&jx2_combat::SkillLevelData>,
    ) -> CastTiming {
        let base_burst_time = level_data
            .and_then(|d| d.attr_value("skill_burst_time"))
            .filter(|&v| v > 0)
            .or_else(|| combat_row.map(|r| r.burst_time).filter(|&v| v > 0))
            .unwrap_or(17);
        let base_ankylose_time = level_data
            .and_then(|d| d.attr_value("skill_ankylose_time"))
            .or_else(|| combat_row.map(|r| r.ankylose_time))
            .unwrap_or(0)
            .max(0);
        let burst_speed_pct = level_data
            .and_then(|d| d.attr_value("skill_burst_speed_percent"))
            .or_else(|| combat_row.map(|r| r.burst_speed).filter(|&v| v != 0))
            .unwrap_or(100);
        let ankylose_speed_pct = level_data
            .and_then(|d| d.attr_value("skill_ankylose_speed_percent"))
            .or_else(|| combat_row.map(|r| r.ankylose_speed).filter(|&v| v != 0))
            .unwrap_or(100);

        let (attack_speed_raw, cast_speed) = self
            .sim
            .world
            .local_player
            .and_then(|k| self.sim.world.get(k))
            .map_or((100, 0), |e| {
                (
                    e.stat_sync.combat_attrs.attack_speed,
                    e.stat_sync.combat_attrs.cast_speed,
                )
            });
        // `CombatAttrSync::default()` starts at `0`, while live `S2C 0x34` `0x1f` sends `100`.
        let attack_speed = if attack_speed_raw > 0 {
            attack_speed_raw
        } else {
            100
        };

        // See docs/evidence/missile-wait-time-attack-speed-scaling.md (§2.2, §2.3).
        let speed_mods = self.sim.world.local_player.map_or_else(
            || {
                jx2_combat::SecondarySpeedModifiers::from_roster(
                    &self.sim.world.local_skills,
                    skill_id,
                )
            },
            |k| self.sim.world.secondary_speed_modifiers(k, skill_id),
        );
        let scaled_burst = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_burst_time,
            skill_type,
            style1,
            false,
            burst_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(1);
        let scaled_ankylose = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_ankylose_time,
            skill_type,
            style1,
            true,
            ankylose_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(0);
        let burst_speed_rate = jx2_combat::compute_burst_speed_rate(base_burst_time, scaled_burst);
        let release_frame = scaled_burst as u32;
        let total_frames = release_frame.saturating_add(scaled_ankylose as u32);
        CastTiming {
            release_frame,
            total_frames,
            burst_speed_rate,
        }
    }

    fn queue_cast_packet(&mut self, skill_id: u16, skill_level: u8, target: WireAttackTarget) {
        let pkt = jx2_protocol::npc::C2sNpcCommandSync::attack(skill_id, skill_level, target, 0, 0);
        self.outbound_packets
            .push(ClientPacket::NpcCommandSync(pkt));
    }
}

fn wire_attack_target(target: CastTarget) -> WireAttackTarget {
    match target {
        CastTarget::Entity(id) => WireAttackTarget::EntityId(id),
        CastTarget::Trap(id) => WireAttackTarget::CursorToken(id),
        CastTarget::GroundMps { x, y } => WireAttackTarget::GroundMps { x, y },
    }
}

/// Resolves flat + percentage vital cost (`0x00595a92..0x00595b3b`), clamping `>= 1` when `percent > 0`.
fn resolve_percent_cost(point: i32, percent: i32, max_vital: Option<i32>) -> i32 {
    let pct_part = max_vital.map_or(0, |max| {
        i32::try_from(i64::from(max).saturating_mul(i64::from(percent)) / 100).unwrap_or(i32::MAX)
    });
    let mut total = point.saturating_add(pct_part);
    if percent > 0 && total == 0 {
        total = 1;
    }
    total.max(0)
}
