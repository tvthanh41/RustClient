use super::items::WorldEquipSkillLookup;
use super::*;

/// Outcome produced by [`GameSession::handle_combat_action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatInputOutcome {
    None,
    SelectedSkill(u16, u8),
    BoundShortcut { slot: u8, skill_id: u16 },
    Cast(CastDecision),
    Moved(bool),
    QuickBarTriggered(u8),
    ScreenRequested(u8),
}

/// Pending F5 skill UI action requested by `S2C 0x32` sub `0x07` (`ui_id == 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSkillUiCommand {
    Close,
    Open { learn_mode: bool },
}

impl GameSession {
    /// Returns the localized display name for `skill_id` when loaded and nonempty.
    #[must_use]
    pub fn skill_display_name(&self, skill_id: u16) -> Option<&str> {
        self.sim
            .world
            .skills
            .display_name(skill_id)
            .filter(|name| !name.is_empty())
    }

    /// Derives the local player's effective skill roster from authoritative learned skills plus
    /// eligible equipped Main Book (`0x0b`) and Sub-Book (`0x09`) grants.
    /// See `docs/evidence/book-skill-activation-and-max-level.md`.
    #[must_use]
    pub fn effective_skill_roster(&self) -> jx2_combat::LocalSkillRoster {
        self.derive_effective_skill_roster(true)
    }

    /// Returns the effective level for `skill_id` across learned skills and eligible equipped books.
    #[must_use]
    pub fn effective_skill_level(&self, skill_id: u16) -> Option<u16> {
        self.effective_skill_roster().base_level(skill_id)
    }

    pub(super) fn derive_effective_skill_roster(
        &self,
        include_sub_book: bool,
    ) -> jx2_combat::LocalSkillRoster {
        let mut roster = self.sim.world.local_skills.clone();
        let Some(items) = self.items.as_ref() else {
            return roster;
        };
        let Some(ctx) = self.local_equip_context() else {
            return roster;
        };
        let equip_view = EquipmentView::new(&items.inventory, &items.equipment_slots);
        self.apply_equipped_book_slot_grant(
            &mut roster,
            items,
            &equip_view,
            &ctx,
            EquipmentSlot::new(0x0b),
        );
        if include_sub_book {
            self.apply_equipped_book_slot_grant(
                &mut roster,
                items,
                &equip_view,
                &ctx,
                EquipmentSlot::new(0x09),
            );
        }
        roster
    }

    fn apply_equipped_book_slot_grant(
        &self,
        roster: &mut jx2_combat::LocalSkillRoster,
        items: &ItemSession,
        equip_view: &EquipmentView<'_, '_>,
        ctx: &EquipEligibilityContext,
        slot: EquipmentSlot,
    ) {
        let expected_detail = match slot.index() {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            _ => return,
        };
        let Some(placed) = equip_view
            .equipped(slot)
            .filter(|p| p.item.key.genre == 0 && p.item.key.detail == expected_detail)
        else {
            return;
        };
        let Some(template) = items.catalog.get(placed.item.key) else {
            return;
        };
        let Some(details) = placed.item.details.as_ref().map(BookItemDetails::from_raw) else {
            return;
        };
        let mastery = details.book_skill_level;
        if mastery == 0 {
            return;
        }
        let skills_lookup = WorldEquipSkillLookup {
            skills: &self.sim.world.skills,
            local_skills: roster,
        };
        let (req, _) = evaluate_equip_requirements_detailed(
            &placed.item,
            &items.catalog,
            slot,
            equip_view,
            Some(ctx),
            Some(&skills_lookup),
        );
        if req != EquipRequirements::Met {
            return;
        }
        let player_route = i32::from(ctx.route as i8);
        if let Some(primary_id) = template
            .miji_skill_id()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|&id| id > 0)
        {
            self.apply_book_skill_grant(roster, primary_id, mastery, player_route, true);
        }
        if let Some(secondary_id) = template
            .miji_secondary_skill_id()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|&id| id > 0)
        {
            self.apply_book_skill_grant(roster, secondary_id, mastery, player_route, false);
        }
    }

    // Applies B4-B5 add, replace, route, and delta rules (`0x00571d00..0x00571f45`, `0x00519e70..0x0051a26e`).
    // See `docs/evidence/book-skill-activation-and-max-level.md`.
    fn apply_book_skill_grant(
        &self,
        roster: &mut jx2_combat::LocalSkillRoster,
        skill_id: u16,
        mastery: u8,
        player_route: i32,
        allow_style_delta: bool,
    ) {
        if mastery == 0 {
            return;
        }
        let Some(def) = self.sim.world.skills.get(skill_id) else {
            return;
        };
        if allow_style_delta && matches!(def.style1, 3 | 7) {
            if let Some(existing) = roster.base_level(skill_id) {
                let updated = i32::from(existing) + i32::from(mastery);
                if updated <= 0 {
                    roster.apply_learned_level(skill_id, 0);
                } else if updated <= def.max_expand_level {
                    if let Ok(lvl) = u16::try_from(updated) {
                        roster.apply_learned_level(skill_id, lvl);
                    }
                }
                return;
            }
        }
        if def.route > 0 && def.route != player_route {
            return;
        }
        if !self
            .sim
            .world
            .skills
            .is_valid_skill_level(skill_id, mastery)
        {
            return;
        }
        roster.apply_learned_level(skill_id, u16::from(mastery));
    }

    /// Validates `skill_id > 0` and active F5 route membership, then queues `C2S 0x26/0x07`
    /// without mutating local skill levels, EXP, or silver (`0x0050aab0`).
    pub fn request_learn_skill(&mut self, skill_id: u16) -> Result<C2sNotify, String> {
        if skill_id == 0 {
            return Err("invalid skill_id 0".to_owned());
        }
        let local = self
            .sim
            .world
            .local_equip_context()
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let branch_ids = self
            .sim
            .world
            .skills
            .branch_skill_ids(local.route)
            .ok_or_else(|| format!("no F5 skill tree loaded for route {}", local.route))?;
        if !branch_ids.contains(&skill_id) {
            return Err(format!(
                "skill {skill_id} does not belong to active F5 route {}",
                local.route
            ));
        }
        let pkt = C2sNotify::learn_skill(skill_id);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Returns all currently synced life-skill entries for F5 Tab 1 (`KUiLiveSkill`).
    #[must_use]
    pub fn life_skills(&self) -> &[LifeSkillEntry] {
        self.life_skills.entries()
    }

    /// Returns learned life-skill crafting recipe IDs (`S2C 0x69` / `0x6a`).
    #[must_use]
    pub fn life_skill_recipes(&self) -> &[u32] {
        self.life_skills.recipes()
    }

    /// Returns the full life-skill store.
    #[must_use]
    pub fn life_skill_store(&self) -> &LifeSkillStore {
        &self.life_skills
    }

    /// Queues `C2S 0x26` sub `0x14` (`0x00508640`) to add practice points to an equipped Book (`0x0b`) or SubBook (`0x09`).
    pub fn request_book_add_point(
        &mut self,
        equip_slot: u8,
        target_slot: u8,
        amount: u16,
    ) -> Result<C2sNotify, String> {
        let expected_detail = match equip_slot {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            other => return Err(format!("invalid book equip slot {other:#x}")),
        };
        if amount == 0 {
            return Err("book add point amount must be > 0".to_owned());
        }
        let equipped = self
            .equipment_view()
            .and_then(|eq| eq.equipped(EquipmentSlot::new(equip_slot)))
            .filter(|placed| {
                placed.item.key.genre == 0 && placed.item.key.detail == expected_detail
            })
            .ok_or_else(|| format!("no book equipped in slot {equip_slot:#x}"))?;
        let book_level = equipped
            .item
            .details
            .as_ref()
            .map_or(0, |d| d.fields[4] & 0x7f);
        if book_level >= 100 {
            return Err("equipped book is already at max level".to_owned());
        }
        let pkt = C2sNotify::book_add_point(equip_slot, target_slot, amount);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Collects live player combat values required by `KSkillResManager::GetSkillDesc` (`0x004a0950`).
    #[must_use]
    pub fn local_skill_tooltip_context(&self) -> jx2_combat::SkillTooltipPlayerContext {
        let effective_stats = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or([0; 5], |e| e.stat_sync.effective);
        let dmg = self.local_character_damage();
        let weapon_tpl = self.equipment_view().and_then(|view| {
            let placed = view.equipped(EquipmentSlot::new(2))?;
            self.items.as_ref()?.catalog.get(placed.item.key)
        });
        jx2_combat::SkillTooltipPlayerContext {
            effective_stats,
            outer_attack: dmg.outer.unwrap_or((0, 0)),
            inner_attack: dmg.inner.unwrap_or((0, 0)),
            weapon_outer_attack: weapon_tpl.and_then(|t| t.outer_damage()).unwrap_or((0, 0)),
            weapon_inner_attack: weapon_tpl.and_then(|t| t.inner_damage()).unwrap_or((0, 0)),
            fatal_strike: self.local_combat_attributes().map_or(0, |a| a.fatal_strike),
        }
    }

    pub fn selected_left_skill(&self) -> Option<(u16, u8)> {
        self.left_skill
    }

    /// Returns the currently selected Right skill, if any.
    pub fn selected_right_skill(&self) -> Option<(u16, u8)> {
        self.right_skill
    }

    /// Returns the weapon-matched default `Type == -1` normal-attack skill ID (`0x00503e22` / `0x005041df`).
    pub fn default_normal_attack_skill(&self) -> u16 {
        let weapon_detail_type = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)))
            .map(|placed| u16::from(placed.item.key.detail));
        self.sim
            .world
            .skills
            .default_normal_skill_for_weapon(weapon_detail_type)
    }

    /// Returns `(skill_id, level)` candidates for the Left skill popup (`0x0051a510`).
    /// Slot 0 is always `(default_normal_attack_skill(), 1)`.
    pub fn left_skill_candidates(&self) -> Vec<(u16, u8)> {
        let default_id = self.default_normal_attack_skill();
        let mut out = vec![(default_id, 1)];
        let roster = self.effective_skill_roster();
        for (skill_id, base_level) in roster.learned_levels() {
            if skill_id == default_id || !self.sim.world.skills.is_left_selectable(skill_id) {
                continue;
            }
            let Ok(level) = u8::try_from(base_level) else {
                continue;
            };
            if self.sim.world.skills.is_valid_skill_level(skill_id, level) {
                out.push((skill_id, level));
            }
        }
        out
    }

    /// Returns `(skill_id, level)` candidates for the Right skill popup (`0x0051a270`).
    pub fn right_skill_candidates(&self) -> Vec<(u16, u8)> {
        let mut out = Vec::new();
        let roster = self.effective_skill_roster();
        for (skill_id, base_level) in roster.learned_levels() {
            if !self.sim.world.skills.is_right_selectable(skill_id) {
                continue;
            }
            let Ok(level) = u8::try_from(base_level) else {
                continue;
            };
            if self.sim.world.skills.is_valid_skill_level(skill_id, level) {
                out.push((skill_id, level));
            }
        }
        out
    }

    fn resolve_learned_skill_level(&self, skill_id: u16, level: Option<u8>) -> Option<u8> {
        let base_lvl = self.effective_skill_level(skill_id)?;
        let resolved = match level {
            Some(explicit) => {
                if u16::from(explicit) > base_lvl {
                    return None;
                }
                explicit
            }
            None => u8::try_from(base_lvl).ok()?,
        };
        self.sim
            .world
            .skills
            .is_valid_skill_level(skill_id, resolved)
            .then_some(resolved)
    }

    /// Selects a skill for the Left slot (`0x0048aca0`), accepting `default_normal_attack_skill()`
    /// even if not in `local_skills`, or any learned `is_left_selectable` skill.
    pub fn select_left_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool {
        if skill_id == self.default_normal_attack_skill() {
            let resolved = level.unwrap_or(1);
            if resolved == 0 {
                return false;
            }
            if self.sim.world.skills.get(skill_id).is_some()
                && !self
                    .sim
                    .world
                    .skills
                    .is_valid_skill_level(skill_id, resolved)
            {
                return false;
            }
            self.left_skill = Some((skill_id, resolved));
            return true;
        }
        if !self.sim.world.skills.is_left_selectable(skill_id) {
            return false;
        }
        let Some(resolved) = self.resolve_learned_skill_level(skill_id, level) else {
            return false;
        };
        self.left_skill = Some((skill_id, resolved));
        true
    }

    /// Selects a skill for the Right slot (`0x0048abf0`), accepting learned `is_right_selectable`
    /// or active combat skills.
    pub fn select_right_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool {
        if !self.sim.world.skills.is_right_selectable(skill_id)
            && !self.is_active_combat_skill(skill_id)
        {
            return false;
        }
        let Some(resolved) = self.resolve_learned_skill_level(skill_id, level) else {
            return false;
        };
        self.right_skill = Some((skill_id, resolved));
        true
    }

    /// Selects a learned skill for the Right slot by ID (`0x0048abf0`, `0x006792b0`).
    ///
    /// Leaves `right_skill` unchanged and returns `false` if unlearned or invalid.
    pub fn select_skill(&mut self, skill_id: u16) -> bool {
        self.select_right_skill(skill_id, None)
    }

    /// Active combat styles only: `skill_type % 100` in `-1..=2` (`0x0046c30b..0x0046c3a1`).
    fn is_active_combat_skill(&self, skill_id: u16) -> bool {
        self.sim
            .world
            .skills
            .get(skill_id)
            .is_some_and(|def| matches!(def.skill_type % 100, -1..=2))
    }

    /// Auto-selects weapon-matched default normal attack for `left_skill` and the first
    /// learned `is_right_selectable` skill for `right_skill` when unset.
    pub(super) fn try_auto_select_default_skill(&mut self) {
        if self.left_skill.is_none() {
            self.left_skill = Some((self.default_normal_attack_skill(), 1));
        }
        if self.right_skill.is_none() {
            if let Some((skill_id, level)) = self.right_skill_candidates().into_iter().next() {
                let _ = self.select_right_skill(skill_id, Some(level));
            }
        }
    }

    pub(super) fn sync_left_skill_after_weapon_change(&mut self, prev_default_normal: u16) {
        let new_default_normal = self.default_normal_attack_skill();
        if prev_default_normal == new_default_normal {
            return;
        }
        let should_update = self.left_skill.is_none()
            || self
                .left_skill
                .is_some_and(|(id, _)| id == prev_default_normal);
        if should_update {
            self.left_skill = Some((new_default_normal, 1));
        }
    }

    pub(super) fn reconcile_skill_selections(&mut self) {
        let roster = self.effective_skill_roster();
        let default_normal = self.default_normal_attack_skill();
        if let Some((skill_id, level)) = self.left_skill {
            if skill_id != default_normal {
                let eff = roster
                    .base_level(skill_id)
                    .and_then(|lvl| u8::try_from(lvl).ok())
                    .filter(|&lvl| self.sim.world.skills.is_valid_skill_level(skill_id, lvl));
                if let Some(eff) =
                    eff.filter(|_| self.sim.world.skills.is_left_selectable(skill_id))
                {
                    let clamped = level.clamp(1, eff);
                    self.left_skill = if self
                        .sim
                        .world
                        .skills
                        .is_valid_skill_level(skill_id, clamped)
                    {
                        Some((skill_id, clamped))
                    } else {
                        Some((skill_id, eff))
                    };
                } else {
                    self.left_skill = Some((default_normal, 1));
                }
            }
        }
        if let Some((skill_id, level)) = self.right_skill {
            let eff = roster
                .base_level(skill_id)
                .and_then(|lvl| u8::try_from(lvl).ok())
                .filter(|&lvl| self.sim.world.skills.is_valid_skill_level(skill_id, lvl));
            let selectable = self.sim.world.skills.is_right_selectable(skill_id)
                || self.is_active_combat_skill(skill_id);
            if let Some(eff) = eff.filter(|_| selectable) {
                let clamped = level.clamp(1, eff);
                self.right_skill = if self
                    .sim
                    .world
                    .skills
                    .is_valid_skill_level(skill_id, clamped)
                {
                    Some((skill_id, clamped))
                } else {
                    Some((skill_id, eff))
                };
            } else {
                self.right_skill = None;
            }
        }
        let skills = &self.sim.world.skills;
        self.skill_shortcuts.retain(|skill_id| {
            let active_combat = skills
                .get(skill_id)
                .is_some_and(|def| matches!(def.skill_type % 100, -1..=2));
            (skills.is_right_selectable(skill_id) || active_combat)
                && roster
                    .base_level(skill_id)
                    .and_then(|lvl| u8::try_from(lvl).ok())
                    .is_some_and(|eff| skills.is_valid_skill_level(skill_id, eff))
        });
        if let Some(chase) = self.pending_chase_attack.as_mut() {
            if chase.skill_id != default_normal {
                let eff = roster
                    .base_level(chase.skill_id)
                    .and_then(|lvl| u8::try_from(lvl).ok())
                    .filter(|&lvl| skills.is_valid_skill_level(chase.skill_id, lvl));
                if let Some(eff) = eff {
                    if let Some(req) = chase.requested_level.as_mut() {
                        *req = (*req).clamp(1, eff);
                    }
                } else {
                    self.pending_chase_attack = None;
                }
            }
        }
    }

    /// Uses `left_skill` for `MouseAction` and `right_skill` for `MouseForce1` / `MouseForce1Continue`. Legacy anchor: 0x0040c925.
    pub fn handle_combat_action(
        &mut self,
        action: crate::CombatAction,
        camera: &IsometricCamera,
        cursor_target_dw_id: Option<u32>,
        hovered_skill_id: Option<u16>,
    ) -> CombatInputOutcome {
        match action {
            crate::CombatAction::ShortcutSkill(slot) => {
                let Some(skill_id) = self.skill_shortcuts.get(slot) else {
                    return CombatInputOutcome::None;
                };
                if self.select_right_skill(skill_id, None) {
                    if let Some((id, lvl)) = self.right_skill {
                        CombatInputOutcome::SelectedSkill(id, lvl)
                    } else {
                        CombatInputOutcome::None
                    }
                } else {
                    CombatInputOutcome::None
                }
            }
            crate::CombatAction::DirectShortcutSkill(slot) => {
                let Some(skill_id) = hovered_skill_id else {
                    return CombatInputOutcome::None;
                };
                if self.skill_shortcuts.bind_direct(slot, skill_id) {
                    CombatInputOutcome::BoundShortcut { slot, skill_id }
                } else {
                    CombatInputOutcome::None
                }
            }
            crate::CombatAction::MouseForce1 { logical }
            | crate::CombatAction::MouseForce1Continue { logical } => {
                let continue_attack =
                    matches!(action, crate::CombatAction::MouseForce1Continue { .. });
                let Some((skill_id, level)) = self.right_skill else {
                    return CombatInputOutcome::None;
                };
                let requested_level = (level > 0).then_some(level);
                if let Some(target_dw_id) = cursor_target_dw_id {
                    self.cast_targeted_or_chase(
                        skill_id,
                        requested_level,
                        target_dw_id,
                        continue_attack,
                    )
                } else {
                    self.pending_chase_attack = None;
                    self.follow_target_dw_id = None;
                    let actor_z = self
                        .sim
                        .world
                        .local_player
                        .and_then(|key| self.sim.world.get(key))
                        .map_or(0, |actor| actor.map_z);
                    let world =
                        camera.screen_to_world(ScreenCoord::new(logical.0, logical.1), actor_z);
                    let decision = self
                        .request_cast_inner(
                            skill_id,
                            requested_level,
                            CastTarget::GroundMps {
                                x: world.x,
                                y: world.y,
                            },
                            false,
                        )
                        .0;
                    CombatInputOutcome::Cast(decision)
                }
            }
            crate::CombatAction::MouseAction { logical } => {
                if let Some(target_dw_id) = cursor_target_dw_id {
                    let Some((skill_id, level)) = self.left_skill else {
                        return CombatInputOutcome::None;
                    };
                    let requested_level = (level > 0).then_some(level);
                    self.cast_targeted_or_chase(skill_id, requested_level, target_dw_id, true)
                } else {
                    self.pending_chase_attack = None;
                    CombatInputOutcome::Moved(
                        self.request_click_move(camera, ScreenCoord::new(logical.0, logical.1)),
                    )
                }
            }
            crate::CombatAction::ShortcutUseItem(slot) => self.trigger_quickbar_slot(0, slot),
            crate::CombatAction::ShortcutUseItemByPage { slot, page } => {
                self.trigger_quickbar_slot(page.wrapping_sub(1), slot)
            }
            crate::CombatAction::OpenScreen(screen) => CombatInputOutcome::ScreenRequested(screen),
        }
    }

    /// Assigns or clears an observed QuickBar slot through the existing packet path. Legacy anchor: 0x0050ab00.
    pub fn assign_quickbar(
        &mut self,
        page: u8,
        col: u8,
        entry_type: u8,
        sub_param: u8,
        entry_id: i32,
    ) -> Option<jx2_protocol::C2sSetQuickBar> {
        if entry_type == 0 {
            return self.clear_quickbar(page, col);
        }
        let entry = jx2_combat::QuickBarSlotEntry {
            entry_type,
            sub_param,
            entry_id,
        };
        if !self.quickbar.assign(page, col, entry) {
            return None;
        }
        let pkt = jx2_protocol::C2sSetQuickBar::new(col, page, entry_type, sub_param, entry_id);
        self.outbound_packets.push(ClientPacket::SetQuickBar(pkt));
        Some(pkt)
    }

    /// Uses the item (`entry_type 5`, `entry_id` = item id) or selects the skill (`entry_type 4`, low 16 bits) bound at `(page, col)`.
    fn trigger_quickbar_slot(&mut self, page: u8, col: u8) -> CombatInputOutcome {
        if let Some(entry) = self.quickbar.get(page, col) {
            match entry.entry_type {
                5 => {
                    if let Ok(item_id) = u32::try_from(entry.entry_id) {
                        let _ = self.request_use_bag_item(item_id);
                    }
                }
                4 => {
                    let skill_id = entry.entry_id as u16;
                    let chosen = (entry.sub_param > 0).then_some(entry.sub_param);
                    let is_type_25 = self
                        .sim
                        .world
                        .skills
                        .get(skill_id)
                        .is_some_and(|def| def.skill_type % 100 == 25);
                    if is_type_25 {
                        if let Some(level) = self.resolve_learned_skill_level(skill_id, chosen) {
                            let now_tick = self.sim.world.current_tick;
                            if self.sim.world.cooldowns.remaining_ticks(
                                skill_id,
                                now_tick,
                                &self.sim.world.skill_mutex,
                            ) == 0
                            {
                                if let Some(npc_id) = self.local_player_dw_id() {
                                    self.outbound_packets
                                        .push(ClientPacket::NpcImmedCommandSync(
                                            C2sNpcImmedCommandSync {
                                                npc_id,
                                                cmd_kind: NpcCommandKind::from(0x11),
                                                param_x: i32::from(skill_id),
                                                param_y: i32::from(level),
                                                param_z: 0,
                                            },
                                        ));
                                    let delay_ticks =
                                        self.resolve_skill_cast_interval(skill_id, level);
                                    self.sim.world.record_local_skill_cooldown(
                                        skill_id,
                                        now_tick,
                                        0,
                                        delay_ticks,
                                    );
                                }
                            }
                        }
                    } else {
                        let _ = self.select_right_skill(skill_id, chosen);
                    }
                }
                _ => {}
            }
        }
        CombatInputOutcome::QuickBarTriggered(col)
    }

    /// Clears an observed QuickBar slot through the existing packet path. Legacy anchor: 0x00417e37.
    pub fn clear_quickbar(&mut self, page: u8, col: u8) -> Option<jx2_protocol::C2sSetQuickBar> {
        if !self.quickbar.clear(page, col) {
            return None;
        }
        let pkt = jx2_protocol::C2sSetQuickBar::new(col, page, 0, 0, 0);
        self.outbound_packets.push(ClientPacket::SetQuickBar(pkt));
        Some(pkt)
    }

    /// Returns the 8 slot views for `page` with live cooldown fractions.
    pub fn quickbar_page_views(&self, page: u8) -> Vec<jx2_combat::QuickBarSlotView> {
        self.quickbar.page_views(
            page,
            &self.sim.world.cooldowns,
            &self.sim.world.skill_mutex,
            self.sim.loop_rate,
        )
    }

    pub(super) fn handle_quickbar_sync(&mut self, pkt: S2cQuickBarSync) {
        let page = pkt.page();
        let col = pkt.column();
        match pkt.entry_type() {
            0 if pkt.raw_value == 0 => {
                let _ = self.quickbar.clear(page, col);
            }
            4 => {
                let _ = self.quickbar.assign(
                    page,
                    col,
                    jx2_combat::QuickBarSlotEntry {
                        entry_type: 4,
                        sub_param: pkt.parameter(),
                        entry_id: pkt.raw_value as i32,
                    },
                );
            }
            5 => {
                let valid_item = pkt.raw_value > 0
                    && self
                        .items
                        .as_ref()
                        .and_then(|session| session.inventory.item(pkt.raw_value))
                        .is_some_and(|placed| {
                            matches!(placed.location.room, ROOM_EQUIP | ROOM_BAG)
                        });
                if valid_item {
                    let _ = self.quickbar.assign(
                        page,
                        col,
                        jx2_combat::QuickBarSlotEntry {
                            entry_type: 5,
                            sub_param: 0,
                            entry_id: pkt.raw_value as i32,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    /// Drains the latest pending F5 skill UI command queued by `S2C 0x32` sub `0x07`.
    pub fn take_pending_skill_ui_sync(&mut self) -> Option<PendingSkillUiCommand> {
        self.pending_skill_ui_sync.take()
    }
}
