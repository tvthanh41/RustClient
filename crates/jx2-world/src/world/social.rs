use super::*;

impl WorldState {
    /// Evaluates relation for `viewer` and `target` using generation-safe world
    /// entity lookups for pet/master and linked-entity substitution, rows 4–5
    /// (`resolved_target.entity_flags` bits `0x0004_0000` and `0x0800_0000`) whenever
    /// the resolved viewer has a verified bound player counterpart (`0x0048eee0`),
    /// custom-camp routes, Row-9 PK predicates (`local_pk_relation_view()`),
    /// rows 10–12 mode/DWORD predicates (`relation_byte_210`, `relation_mode_211`,
    /// `relation_submode_212`, `tong_name_id`), verified conditional-peace entries
    /// (`RelationContext::{viewer_peace, target_peace}`), the resolved viewer's
    /// counterpart/team provenance, and `RelationContext::team_shortcut`.
    #[must_use]
    pub fn evaluate_relation(
        &self,
        viewer: Option<EntityKey>,
        target: Option<EntityKey>,
        ctx: &crate::relation::RelationContext,
    ) -> crate::relation::RelationOutcome {
        crate::relation::evaluate_verified_prefix_with_lookup(
            viewer.and_then(|key| self.get(key)),
            target.and_then(|key| self.get(key)),
            ctx,
            |key| self.get(key),
            &self.custom_camps,
            |resolved_viewer, resolved_target| {
                self.viewer_counterpart_view(resolved_viewer, resolved_target)
            },
            self.local_pk_relation_view(),
        )
    }

    /// Evaluates model and overhead paint eligibility for `target_key` using the verified
    /// local slot-1 counterpart viewer (`0x004efc87..0x004efcd4`).
    #[must_use]
    pub fn evaluate_visibility(
        &self,
        target_key: EntityKey,
    ) -> crate::visibility::VisibilityOutcome {
        let viewer_key = self.local_player.filter(|&key| {
            matches!(
                self.counterpart_for(key),
                CounterpartLookup::Bound(cp) if cp.slot_index == 1
            )
        });
        crate::visibility::evaluate_entity_visibility(self, viewer_key, target_key)
    }

    /// Evaluates model and overhead paint eligibility for `target_key` from an explicit
    /// `viewer_key` (`0x004efc87..0x004efe39`).
    #[must_use]
    pub fn evaluate_visibility_for_viewer(
        &self,
        viewer_key: Option<EntityKey>,
        target_key: EntityKey,
    ) -> crate::visibility::VisibilityOutcome {
        crate::visibility::evaluate_entity_visibility(self, viewer_key, target_key)
    }

    /// Records that `key` was created by a traced path with no player counterpart (ordinary `0x24`,
    /// VA `0x004e318b`), unless `key` is already bound as the local player.
    pub fn mark_counterpart_verified_absent(&mut self, key: EntityKey) {
        if self.entities.contains_key(key)
            && self.local_player != Some(key)
            && self
                .counterparts
                .local_counterpart
                .is_none_or(|cp| cp.entity_key != key)
            && !self.counterparts.remote_counterparts.contains_key(&key)
        {
            self.counterparts.verified_absent_counterparts.insert(key);
        }
    }

    /// Binds a remote `KPlayer` counterpart (slot `>= 2`, `S2C 0x58`, VA `0x004ec8c0..0x004ecb55`).
    pub fn bind_remote_player_counterpart(
        &mut self,
        key: EntityKey,
        expected_dw_id: u32,
    ) -> Option<PlayerCounterpart> {
        let entity = self.entities.get(key)?;
        if entity.dw_id != expected_dw_id || self.local_player == Some(key) {
            return None;
        }
        let slot_index = if let Some(existing) = self.counterparts.remote_counterparts.get(&key) {
            existing.slot_index
        } else {
            let slot = self.counterparts.next_remote_counterpart_slot.max(2);
            self.counterparts.next_remote_counterpart_slot = slot.wrapping_add(1).max(2);
            slot
        };
        let cp = PlayerCounterpart {
            slot_index,
            entity_key: key,
            dw_id: expected_dw_id,
        };
        self.counterparts.verified_absent_counterparts.remove(&key);
        self.counterparts.remote_counterparts.insert(key, cp);
        Some(cp)
    }

    pub(super) fn reconcile_local_skills_owner(&mut self, owner_dw_id: Option<u32>) {
        if owner_dw_id.is_none() || self.local_skills_owner != owner_dw_id {
            self.local_skills.clear();
            self.local_statuses.clear();
            self.cooldowns.clear();
        }
        self.local_skills_owner = owner_dw_id;
    }

    /// Binds the ordinary `0x23` local player counterpart (slot `1`, VA `0x004e2a90 -> 0x00495660`)
    /// after verifying live `key` matches `expected_dw_id`. Retains existing `local_team`,
    /// `local_pk`, `local_effect_state`, `local_skills`, `local_statuses`, and `cooldowns` only
    /// when owned by the same `expected_dw_id`; otherwise initializes a confirmed-inactive roster,
    /// confirmed-zeroed PK state, clear effect state, an empty `local_skills` roster, a cleared
    /// `local_statuses` table, and cleared `cooldowns`.
    pub fn bind_local_player_counterpart(&mut self, key: EntityKey, expected_dw_id: u32) -> bool {
        let Some(entity) = self.entities.get(key) else {
            return false;
        };
        if entity.dw_id != expected_dw_id {
            return false;
        }
        self.local_player = Some(key);
        self.counterparts.verified_absent_counterparts.remove(&key);
        self.counterparts.remote_counterparts.remove(&key);
        self.counterparts.local_counterpart = Some(PlayerCounterpart {
            slot_index: 1,
            entity_key: key,
            dw_id: expected_dw_id,
        });
        if self.local_team.owner_dw_id() != Some(expected_dw_id) {
            self.local_team = LocalTeamState::new_inactive(expected_dw_id);
        }
        if self.local_pk.owner_dw_id() != Some(expected_dw_id) {
            self.local_pk = LocalPkState::new_initialized(expected_dw_id);
        }
        if self.local_effect_state.owner_dw_id() != Some(expected_dw_id) {
            self.local_effect_state = LocalPlayerEffectState::new_clear(expected_dw_id);
        }
        if self
            .local_skills_owner
            .is_some_and(|prev| prev != expected_dw_id)
        {
            self.progression.local_task_0x602 = None;
            self.progression.local_reborn_hi = None;
            self.progression.local_faction = None;
            self.progression.local_momentum = 0;
            self.progression.pending_momentum_notifications.clear();
            self.progression.local_meridian = MeridianState::default();
            self.progression.local_fair = FairState::default();
            for slot in &mut self.progression.collection_slots {
                slot.clear();
            }
            self.progression.local_charm_state = CharmState::default();
            self.loaded_local_effect_3e = None;
        }
        self.reconcile_local_skills_owner(Some(expected_dw_id));
        let (reborn_hi, cultural_hi) = self.progression.local_reborn_hi.unwrap_or((0, 0));
        let local_faction = self.progression.local_faction;
        if let Some(entity) = self.entities.get_mut(key) {
            entity.reborn_hi = reborn_hi;
            entity.cultural_hi = cultural_hi;
            if let Some(faction) = local_faction {
                entity.stat_sync.faction = faction;
            }
        }
        true
    }

    /// Clears the live local counterpart binding (and optionally drops team/PK/effect/`local_skills`/
    /// `local_statuses`/`cooldowns` ownership on identity replacement or teardown).
    pub fn unbind_local_player_counterpart(&mut self, clear_team: bool) {
        if clear_team {
            if let Some(entity) = self.local_player.and_then(|key| self.entities.get_mut(key)) {
                entity.reborn_hi = 0;
                entity.cultural_hi = 0;
                entity.stat_sync.faction = 0;
            }
        }
        self.local_player = None;
        self.selected_entity = None;
        self.counterparts.local_counterpart = None;
        if clear_team {
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
            self.progression.local_task_0x602 = None;
            self.progression.local_reborn_hi = None;
            self.progression.local_faction = None;
            self.progression.local_momentum = 0;
            self.progression.pending_momentum_notifications.clear();
            self.progression.local_meridian = MeridianState::default();
            self.progression.local_fair = FairState::default();
            for slot in &mut self.progression.collection_slots {
                slot.clear();
            }
            self.progression.local_charm_state = CharmState::default();
            self.loaded_local_effect_3e = None;
            self.reconcile_local_skills_owner(None);
        }
    }

    /// Applies one decoded `0x39` (`S2cTeamSync`) event to the verified live local counterpart.
    ///
    /// When `local_counterpart` is unbound (e.g. before initial `0x23` bind or after
    /// `ItemSessionReset` / role switch) or its cached entity key is stale, membership-mutating
    /// subtypes (`0, 1, 2, 3, 5, 10`) downgrade any retained `Owned` roster to
    /// `TeamRosterAuthority::Unavailable` (VA `0x00494430`, `0x004eae30`).
    pub fn apply_team_sync(&mut self, sub_cmd: u8, payload: &[u8]) {
        let Some(cp) = self.counterparts.local_counterpart else {
            self.local_team.note_detached_sync(sub_cmd);
            return;
        };
        let Some((owner_flags, owner_name, owner_camp, owner_attr)) = self
            .entities
            .get(cp.entity_key)
            .filter(|entity| entity.dw_id == cp.dw_id)
            .map(|entity| {
                (
                    entity.entity_flags,
                    if sub_cmd == 2 {
                        entity.name.clone()
                    } else {
                        String::new()
                    },
                    entity.camp,
                    entity.level as u8,
                )
            })
        else {
            self.counterparts.local_counterpart = None;
            self.local_team.note_detached_sync(sub_cmd);
            return;
        };
        let local_pk = self.local_pk_relation_view();
        let owner_ctx = LocalTeamOwnerContext {
            entity_flags: owner_flags,
            name: &owner_name,
            camp: owner_camp,
            attr: owner_attr,
            // `KNpc` does not yet mirror `player+0x1c8` / task `0x602` route byte.
            route: 0,
            local_pk,
        };
        let result = self
            .local_team
            .apply_sync(cp.dw_id, owner_ctx, sub_cmd, payload);
        if let Some(entity) = self.entities.get_mut(cp.entity_key) {
            if let Some(set_flag) = result.owner_flag_2000 {
                if set_flag {
                    entity.entity_flags |= NPC_FLAG_TEAM_SNAPSHOT_BIT;
                } else {
                    entity.entity_flags &= !NPC_FLAG_TEAM_SNAPSHOT_BIT;
                }
            }
            if let Some(set_flag) = result.owner_flag_800 {
                if set_flag {
                    entity.entity_flags |= NPC_FLAG_TEAM_LEADER_BIT;
                } else {
                    entity.entity_flags &= !NPC_FLAG_TEAM_LEADER_BIT;
                }
            }
        }
    }

    /// Updates local `WorldEntity` guild identity from `S2C 0x62 sub 0x28` (`0x005a5840..0x005a58a9`).
    pub fn apply_local_tong_base_info(
        &mut self,
        tong_name: String,
        tong_title: String,
        tong_figure: u32,
        tong_flag: u8,
    ) -> bool {
        let Some(key) = self.local_player else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.tong_name = tong_name;
        entity.tong_title = tong_title;
        entity.tong_figure = tong_figure;
        entity.tong_flag = tong_flag;
        true
    }

    /// Clears local `WorldEntity` guild identity (`0x005a5ea0 -> 0x005a8880(0)`).
    pub fn clear_local_tong_identity(&mut self) -> bool {
        let Some(key) = self.local_player else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.tong_name_id = Some(0);
        entity.tong_figure = 0;
        entity.tong_flag = 0;
        entity.tong_name.clear();
        entity.tong_title.clear();
        true
    }

    /// Applies one decoded `0x3A` (`S2cPlayerPkSync`) event to the verified live local counterpart.
    ///
    /// When `local_counterpart` is unbound (e.g. before initial `0x23` bind or after
    /// `ItemSessionReset` / role switch) or its cached entity key is stale, Row-9-mutating
    /// sub-commands (`3 | 4`) downgrade any retained `Owned` PK state to
    /// `PkStateAuthority::Unavailable`.
    pub fn apply_player_pk_sync(&mut self, sub_cmd: u8, payload: &[u8]) {
        let Some(cp) = self.counterparts.local_counterpart else {
            self.local_pk.note_detached_sync(sub_cmd);
            return;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            self.counterparts.local_counterpart = None;
            self.local_pk.note_detached_sync(sub_cmd);
            return;
        }
        self.local_pk.apply_sync(cp.dw_id, sub_cmd, payload);
    }

    /// Sets local `KPlayerPK` PK value (`0x23 aux_0c`, `0x0053cdc0`) for the verified owner.
    pub fn set_local_pk_value(&mut self, expected_owner_dw_id: u32, raw: i8) {
        self.local_pk.set_pk_value(expected_owner_dw_id, raw);
    }

    /// Read-only view of local player PK state (`normal_pk_mode`, `normal_pk_submode`, `pk_value`).
    #[must_use]
    pub fn local_pk_state(&self) -> &LocalPkState {
        &self.local_pk
    }

    /// Returns verified counterpart provenance for `key` (consumed by relation rows 3–5, 8,
    /// and 9, and `visibility.rs`).
    #[must_use]
    pub fn counterpart_for(&self, key: EntityKey) -> CounterpartLookup {
        let Some(entity) = self.entities.get(key) else {
            return CounterpartLookup::Unavailable;
        };
        if let Some(cp) = self.counterparts.local_counterpart {
            if cp.entity_key == key && cp.dw_id == entity.dw_id {
                return CounterpartLookup::Bound(cp);
            }
        }
        if let Some(cp) = self.counterparts.remote_counterparts.get(&key).copied() {
            if cp.entity_key == key && cp.dw_id == entity.dw_id {
                return CounterpartLookup::Bound(cp);
            }
        }
        if self
            .counterparts
            .verified_absent_counterparts
            .contains(&key)
        {
            CounterpartLookup::VerifiedAbsent
        } else {
            CounterpartLookup::Unavailable
        }
    }

    /// Queries the live local counterpart's team roster for `target_dw_id`.
    #[must_use]
    pub fn local_team_membership(&self, target_dw_id: u32) -> TeamMembership {
        let Some(cp) = self.counterparts.local_counterpart else {
            return TeamMembership::Unavailable;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return TeamMembership::Unavailable;
        }
        self.local_team.query_member(cp.dw_id, target_dw_id)
    }

    /// Read-only view of local team roster state (for diagnostics and downstream consumers).
    #[must_use]
    pub fn local_team_state(&self) -> &LocalTeamState {
        &self.local_team
    }

    /// Consumed by relation.rs Row-9 evaluation (TASK-11-06-60).
    #[must_use]
    pub fn local_pk_relation_view(&self) -> LocalPkRelationView {
        let Some(cp) = self.counterparts.local_counterpart else {
            return LocalPkRelationView::Unavailable;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return LocalPkRelationView::Unavailable;
        }
        self.local_pk.relation_view(cp.dw_id)
    }

    #[must_use]
    pub(crate) fn viewer_counterpart_view(
        &self,
        resolved_viewer: &WorldEntity,
        resolved_target: &WorldEntity,
    ) -> crate::relation::ViewerCounterpartView {
        match self.counterpart_for(resolved_viewer.key) {
            CounterpartLookup::Bound(cp) => crate::relation::ViewerCounterpartView::Bound {
                slot_index: cp.slot_index,
                target_membership: self
                    .local_team
                    .query_member(cp.dw_id, resolved_target.dw_id),
            },
            CounterpartLookup::VerifiedAbsent => {
                crate::relation::ViewerCounterpartView::VerifiedAbsent
            }
            CounterpartLookup::Unavailable => crate::relation::ViewerCounterpartView::Unavailable,
        }
    }

    /// Returns a borrow of the shared ordered-pair custom-camp lookup.
    #[must_use]
    pub fn custom_camp_table(&self) -> &CustomCampTable {
        &self.custom_camps
    }

    /// S2C 0x88 (VA 0x004ed4a0 -> 0x005b5290) mutates the shared ordered-pair table.
    /// Negative values delete existing entries; zero/nonnegative overwrite existing;
    /// only positive values insert absent pairs. No entity lookup is required.
    pub fn update_custom_camp_entry(&mut self, key1: u32, key2: u32, value: i32) {
        self.custom_camps.update(key1, key2, value);
    }

    /// S2C 0x89 (VA 0x004ed547) writes NPC +0xb0 for a resolved dw_id, including zero.
    /// Returns false for a missing/stale entity; does not create an entity or exclude local players.
    pub fn set_custom_camp_by_dw_id(&mut self, dw_id: u32, value: u32) -> bool {
        let Some(key) = self.by_dw_id.get(&dw_id).copied() else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.custom_camp = Some(value);
        true
    }
}
