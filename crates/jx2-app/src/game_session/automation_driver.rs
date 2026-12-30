use super::*;

#[derive(Default)]
pub(super) struct AutomationState {
    pub(super) last_automove_pos: Option<(i32, i32)>,
    pub(super) automove_stuck_ticks: u32,
    pub(super) automation_cfg: AutomationConfig,
    pub(super) last_auto_potion_ms: Option<u64>,
    pub(super) last_auto_buff_ms: Option<u64>,
    pub(super) last_auto_pickup_ms: Option<u64>,
    pub(super) last_automation_outcome: AutomationOutcome,
}

enum PotionKind {
    Hp,
    Mp,
}

impl GameSession {
    /// Returns the current opt-in QoL automation configuration.
    #[must_use]
    pub fn automation_config(&self) -> &AutomationConfig {
        &self.automation.automation_cfg
    }

    /// Returns mutable access to the opt-in QoL automation configuration.
    pub fn automation_config_mut(&mut self) -> &mut AutomationConfig {
        &mut self.automation.automation_cfg
    }

    /// Takes and clears the latest automation outcome recorded by `step_automation`.
    #[must_use]
    pub fn take_automation_outcome(&mut self) -> AutomationOutcome {
        std::mem::take(&mut self.automation.last_automation_outcome)
    }

    pub(super) fn step_automation(&mut self) {
        if !self.automation.automation_cfg.enabled
            || self.is_local_player_dead()
            || self.local_player_stall_state().is_some_and(|s| s != 0)
            || self.seller_stall.is_stalling()
            || matches!(self.trade.stage(), TradeStage::Active { .. })
            || self.is_bag_sort_active()
        {
            return;
        }

        let cooldown_ms = self
            .automation
            .automation_cfg
            .potion_cooldown_ms
            .max(MIN_POTION_COOLDOWN_MS);
        let mut cooldown_ready = self
            .automation
            .last_auto_potion_ms
            .is_none_or(|prev| self.session_clock_ms.saturating_sub(prev) >= cooldown_ms);
        let local_life_pct = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.life_percent);
        if self.automation.automation_cfg.hp_threshold_pct > 0
            && cooldown_ready
            && local_life_pct.is_some_and(|hp| hp < self.automation.automation_cfg.hp_threshold_pct)
        {
            if let Some(item_id) = self.find_auto_potion_item_id(PotionKind::Hp) {
                if self.request_use_bag_item(item_id) {
                    self.automation.last_auto_potion_ms = Some(self.session_clock_ms);
                    self.automation.last_automation_outcome.used_potion_item_id = Some(item_id);
                    cooldown_ready = false;
                }
            }
        }

        if self.automation.automation_cfg.mp_threshold_pct > 0 && cooldown_ready {
            let below_mp_threshold = self
                .local_mana_values()
                .filter(|&(_, max_mana)| max_mana > 0)
                .is_some_and(|(mana, max_mana)| {
                    let mp_pct = (i64::from(mana.max(0)) * 100) / i64::from(max_mana);
                    mp_pct < i64::from(self.automation.automation_cfg.mp_threshold_pct)
                });
            if below_mp_threshold {
                if let Some(item_id) = self.find_auto_potion_item_id(PotionKind::Mp) {
                    if self.request_use_bag_item(item_id) {
                        self.automation.last_auto_potion_ms = Some(self.session_clock_ms);
                        self.automation.last_automation_outcome.used_potion_item_id = Some(item_id);
                    }
                }
            }
        }

        if self.automation.automation_cfg.auto_target_hostile
            && self.automation.automation_cfg.auto_target_radius_mps > 0
        {
            if let Some((local_key, local_pos)) = self
                .sim
                .world
                .local_player
                .and_then(|key| self.sim.world.get(key).map(|ent| (key, ent.mps_pos())))
            {
                let radius = i64::from(self.automation.automation_cfg.auto_target_radius_mps);
                let max_dist_sq = radius.saturating_mul(radius);
                let needs_target = match self
                    .sim
                    .world
                    .selected_entity()
                    .and_then(|key| self.sim.world.get(key))
                {
                    None => true,
                    Some(ent) => {
                        if matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse) {
                            true
                        } else {
                            let pos = ent.mps_pos();
                            let dx = i64::from(pos.x) - i64::from(local_pos.x);
                            let dy = i64::from(pos.y) - i64::from(local_pos.y);
                            dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
                                > max_dist_sq
                        }
                    }
                };
                if needs_target {
                    let relation_ctx = RelationContext {
                        viewer_peace: Some(false),
                        target_peace: Some(false),
                        team_shortcut: None,
                    };
                    let best_dw_id = self
                        .sim
                        .world
                        .active_entities()
                        .into_iter()
                        .filter(|&(key, ent)| {
                            key != local_key
                                && matches!(ent.kind, NpcKind::Monster | NpcKind::MonsterLow)
                                && !matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse)
                        })
                        .filter_map(|(key, ent)| {
                            let pos = ent.mps_pos();
                            let dx = i64::from(pos.x) - i64::from(local_pos.x);
                            let dy = i64::from(pos.y) - i64::from(local_pos.y);
                            let dist_sq =
                                dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
                            if dist_sq > max_dist_sq {
                                return None;
                            }
                            let relation = self.sim.world.evaluate_relation(
                                Some(local_key),
                                Some(key),
                                &relation_ctx,
                            );
                            (relation == RelationOutcome::Raw(RelationRaw(0x8)))
                                .then_some((dist_sq, ent.dw_id))
                        })
                        .min()
                        .map(|(_, dw_id)| dw_id);

                    if let Some(best_dw_id) = best_dw_id {
                        if self.sim.world.select_entity_by_dw_id(best_dw_id) {
                            self.automation
                                .last_automation_outcome
                                .selected_target_dw_id = Some(best_dw_id);
                        }
                    }
                }
            }
        }

        // See docs/evidence/quest-triggers-and-bounty-automation-contract.md §6.
        let Some((local_dw_id, local_mps)) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|ent| {
                let pos = ent.mps_pos();
                (ent.dw_id, (pos.x, pos.y))
            })
        else {
            return;
        };

        let buff_active = self
            .sim
            .world
            .local_statuses
            .is_active(self.automation.automation_cfg.auto_buff_skill_id);
        if let Some(skill_id) = evaluate_auto_buff(
            &self.automation.automation_cfg,
            self.session_clock_ms,
            self.automation.last_auto_buff_ms,
            buff_active,
            false,
        ) {
            // Gate on self-targetable non-leap skills so `TargetType == 1` hostile skills
            // (rewritten to `GroundMps` in `validate_cast`) cannot emit attack spam.
            let is_self_buff = self
                .sim
                .world
                .skills
                .combat_row(skill_id)
                .is_some_and(|r| (r.valid_object & 0x2) != 0)
                && self
                    .sim
                    .world
                    .skills
                    .get(skill_id)
                    .is_some_and(|d| !matches!(d.skill_type, 7 | 14));
            if is_self_buff
                && matches!(
                    self.request_cast(skill_id, CastTarget::Entity(local_dw_id)),
                    CastDecision::Admitted(_)
                )
            {
                self.automation.last_auto_buff_ms = Some(self.session_clock_ms);
                self.automation.last_automation_outcome.cast_buff_skill_id = Some(skill_id);
            }
        }

        if self.automation.automation_cfg.auto_pickup_enabled
            && self.automation.automation_cfg.auto_pickup_radius_mps > 0
        {
            let candidates: Vec<(u32, (i32, i32))> = self
                .sim
                .world
                .ground_objects
                .iter()
                .filter(|obj| obj.is_pickable())
                .map(|obj| (obj.obj_id, (obj.mps_x, obj.mps_y)))
                .collect();
            if let Some(obj_id) = evaluate_auto_pickup(
                &self.automation.automation_cfg,
                self.session_clock_ms,
                self.automation.last_auto_pickup_ms,
                local_mps,
                &candidates,
                self.pending_pickup_obj_id.is_some(),
            ) {
                if self.request_pick_obj(obj_id) {
                    self.automation.last_auto_pickup_ms = Some(self.session_clock_ms);
                    self.automation.last_automation_outcome.picked_obj_id = Some(obj_id);
                }
            }
        }
    }

    fn find_auto_potion_item_id(&self, kind: PotionKind) -> Option<u32> {
        let session = self.items.as_ref()?;
        let cfg = &self.automation.automation_cfg;
        let (page, slot) = match kind {
            PotionKind::Hp => (cfg.hp_quickbar_page, cfg.hp_quickbar_slot),
            PotionKind::Mp => (cfg.mp_quickbar_page, cfg.mp_quickbar_slot),
        };
        let matches_potion = |placed: &jx2_item::PlacedItem| {
            placed.location.room == ROOM_BAG
                && placed.item.key.genre == 1
                && placed.item.key.detail == 0
                && placed
                    .item
                    .details
                    .as_ref()
                    .is_none_or(|d| (d.fields[0x04] & 0x80) == 0)
                && session
                    .catalog
                    .get(placed.item.key)
                    .is_some_and(|template| match kind {
                        PotionKind::Hp => template.restores_life(),
                        PotionKind::Mp => template.restores_mana(),
                    })
        };
        if let Some(entry) = self.quickbar.get(page, slot) {
            if entry.entry_type == 5 {
                if let Ok(item_id) = u32::try_from(entry.entry_id) {
                    if session.inventory.item(item_id).is_some_and(matches_potion) {
                        return Some(item_id);
                    }
                }
            }
        }
        let bag = session.inventory.room_view(ROOM_BAG)?;
        bag.cells
            .into_iter()
            .flatten()
            .filter(|placed| matches_potion(placed))
            .min_by_key(|placed| (placed.location.y, placed.location.x, placed.item.id))
            .map(|placed| placed.item.id)
    }
}
