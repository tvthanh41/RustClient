use super::*;

#[derive(Default)]
pub(super) struct QuestSubsystems {
    pub(super) quest: jx2_quest::QuestStore,
    pub(super) quest_catalog: jx2_quest::QuestCatalog,
    pub(super) client_triggers: jx2_quest::ClientTriggerTable,
    pub(super) quest_triggers: jx2_quest::QuestTriggerTables,
    pub(super) quest_config_tables: jx2_quest::QuestConfigTables,
}

impl GameSession {
    /// Initiates dialogue with a non-hostile/dialog NPC (`C2S 0x23 cmd = 4`, `< 1024` MPS).
    ///
    /// Returns `Ok(true)` if `C2S 0x23` was queued immediately, or `Ok(false)` if auto-approach
    /// toward the NPC was started (`pending_talk_npc_id` armed until Euclidean distance `< 1024` MPS).
    pub fn request_talk_to_npc(&mut self, npc_dw_id: u32) -> Result<bool, String> {
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_entity = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?;
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return Err("local player cannot talk while dead".to_owned());
        }
        let local_pos = local_entity.mps_pos();
        let local_move_blocked = local_entity.doing.blocks_client_move()
            || local_entity.immobilize_root
            || (local_entity.attr_c2 & 1) != 0;

        let target_key = self
            .sim
            .world
            .get_by_dw_id(npc_dw_id)
            .ok_or_else(|| format!("target NPC {npc_dw_id} not found"))?;
        if target_key == local_key {
            return Err("cannot talk to local player".to_owned());
        }
        let target_entity = self
            .sim
            .world
            .get(target_key)
            .ok_or_else(|| format!("target NPC {npc_dw_id} not found"))?;
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return Err(format!("target NPC {npc_dw_id} is dead"));
        }
        if matches!(
            target_entity.kind,
            NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
        ) {
            return Err(format!(
                "target entity {npc_dw_id} is not a dialog NPC ({:?})",
                target_entity.kind
            ));
        }
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        let relation =
            self.sim
                .world
                .evaluate_relation(Some(local_key), Some(target_key), &relation_ctx);
        if matches!(relation, RelationOutcome::Raw(RelationRaw(0x8))) {
            return Err(format!("target NPC {npc_dw_id} is hostile"));
        }
        let target_pos = target_entity.mps_pos();

        if is_within_npc_talk_range((local_pos.x, local_pos.y), (target_pos.x, target_pos.y)) {
            self.pending_talk_npc_id = None;
            self.pending_pickup_obj_id = None;
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                self.cancel_automove();
            }
            self.outbound_packets
                .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                    npc_dw_id,
                )));
            self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
            return Ok(true);
        }

        if local_move_blocked {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            return Err("local player movement is currently blocked".to_owned());
        }

        if self.has_active_cross_map_plan() {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
        }
        let started = if self.sim.world.obstacle_grid.is_some() {
            self.request_automove_internal((target_pos.x, target_pos.y), false)
                .map_err(|err| err.to_string())?
        } else {
            self.issue_move_command((target_pos.x, target_pos.y), false)
        };
        if !started {
            return Err("failed to start auto-approach toward target NPC".to_owned());
        }
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.pending_talk_npc_id = Some(npc_dw_id);
        Ok(false)
    }

    /// Returns the NPC `dw_id` currently being auto-approached for dialogue, if any.
    #[must_use]
    pub fn pending_talk_npc_id(&self) -> Option<u32> {
        self.pending_talk_npc_id
    }

    /// Read-only view of the active NPC `Say` or `Talk` dialogue.
    #[must_use]
    pub fn npc_dialog_view(&self) -> Option<ActiveNpcDialogView> {
        self.npc_dialog.view()
    }

    /// Read-only portrait SPR path of the active NPC `Talk` dialogue, if any.
    #[must_use]
    pub fn npc_dialog_talk_portrait_spr(&self) -> Option<&str> {
        self.npc_dialog.talk_portrait_spr()
    }

    /// Read-only speaker NPC ID of the active NPC `Talk` dialogue, if any.
    #[must_use]
    pub fn npc_dialog_talk_speaker_npc_id(&self) -> Option<u32> {
        self.npc_dialog.talk_speaker_npc_id()
    }

    /// Read-only view of an active `S2C 0x7c` countdown choice prompt (`KUiCountDown`).
    #[must_use]
    pub fn countdown_dialog_view(&self) -> Option<&CountDownDialogView> {
        self.npc_dialog.countdown_view()
    }

    /// Returns remaining milliseconds for an active `S2C 0x7c` countdown dialog.
    #[must_use]
    pub fn countdown_dialog_remaining_ms(&self) -> Option<u64> {
        self.npc_dialog.remaining_ms()
    }

    /// Advances the active `S2C 0x7c` `KUiCountDown` timer by `dt_ms`; closes locally on expiry with 0 C2S bytes.
    pub fn tick_countdown_dialog(&mut self, dt_ms: u64) -> bool {
        self.npc_dialog.tick_countdown(dt_ms)
    }

    /// Confirms an active `S2C 0x7c` countdown choice (`1 = FirstBtn`, `0 = BtnClose`), queuing `C2S 0x53` once.
    pub fn confirm_countdown_choice(&mut self, choice: u8) -> bool {
        let Some(pkt) = self.npc_dialog.confirm_countdown_choice(choice) else {
            return false;
        };
        self.countdown_tick_ms_rem = 0;
        self.queue_client_packet(pkt);
        true
    }

    /// Cancels an active `S2C 0x7c` countdown dialog locally with 0 C2S bytes (public API for `TASK-15-34-01`).
    pub fn cancel_countdown_dialog(&mut self) {
        self.countdown_tick_ms_rem = 0;
        self.npc_dialog.cancel_countdown_local();
    }

    /// Opens a client-side extended `Say` dialogue (`is_ext = 1`, emits `C2S 0x65` on confirm).
    #[allow(clippy::too_many_arguments)]
    pub fn open_extended_say_dialog(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        param1: u32,
        param2: u32,
        param3: u32,
        question: impl Into<String>,
        options: Vec<String>,
    ) {
        self.npc_dialog.open_say_extended(
            speaker_npc_id,
            portrait_spr,
            param1,
            param2,
            param3,
            question.into(),
            options,
        );
    }

    /// Moves the highlighted option index in an active `Say` dialogue (`VK_UP` / `VK_DOWN`).
    pub fn npc_dialog_move_selection(&mut self, delta: isize) -> Option<usize> {
        self.npc_dialog.move_selection(delta)
    }

    /// Sets the first visible option row of the active `Say` dialogue (`KUiMsgSel` scroll).
    pub fn npc_dialog_set_scroll_row(&mut self, row: usize) -> Option<usize> {
        self.npc_dialog.set_scroll_row(row)
    }

    /// Confirms option `index` in an active `Say` dialogue, queuing and returning `C2S 0x55/0x01` or `C2S 0x65`.
    pub fn npc_dialog_confirm_option(&mut self, index: usize) -> Option<ClientPacket> {
        let pkt = self.npc_dialog.confirm_option(index)?;
        tracing::info!(index, opcode = pkt.opcode(), "NPC dialog option confirmed");
        match &pkt {
            ClientPacket::PlayerSelectResult(select) => {
                self.send_player_select_result(select.clone())
            }
            _ => self.outbound_packets.push(pkt.clone()),
        }
        Some(pkt)
    }

    /// Advances an active `Talk` dialogue by one page, or closes on the final page
    /// (queuing one-shot `C2S 0x55/0x01` when `b_callback == 1`).
    pub fn npc_dialog_advance_talk(&mut self) -> bool {
        let (still_open, callback_pkt) = self.npc_dialog.advance_talk_packet();
        if let Some(pkt) = callback_pkt {
            self.outbound_packets.push(pkt);
        }
        still_open
    }

    /// Closes active NPC dialogue locally without emitting any C2S packet (`0x0070c290`).
    pub fn close_npc_dialog_local(&mut self) {
        self.npc_dialog.close_local();
    }

    /// Read-only view of an active `S2C 0x6c` string/number input prompt (`KUiGetString`).
    #[must_use]
    pub fn common_input_view(&self) -> Option<&CommonInputView> {
        self.common_input.as_ref()
    }

    /// Validates and submits a string answer (`C2S 0x4c`) for an active `StringPrompt`.
    pub fn submit_common_input_string(
        &mut self,
        text: &str,
    ) -> Result<C2sCommonInputString, String> {
        let Some(CommonInputView::StringPrompt {
            min_len,
            max_len,
            callback_id,
            ..
        }) = self.common_input.as_ref()
        else {
            return Err("no active string input prompt".to_owned());
        };
        let encoded_len = jx2_data::utf8_to_tcvn3(text).len();
        if encoded_len < *min_len
            || encoded_len > *max_len
            || encoded_len > C2sCommonInputString::MAX_TEXT_BYTES
        {
            return Err(format!(
                "input length {encoded_len} out of bounds [{min_len}, {max_len}]"
            ));
        }
        let pkt = C2sCommonInputString::new(*callback_id, text);
        self.common_input = None;
        self.outbound_packets
            .push(ClientPacket::CommonInputString(pkt.clone()));
        Ok(pkt)
    }

    /// Clamps `value` to `[min_val, max_val]` and submits a numeric answer (`C2S 0x4d`).
    pub fn submit_common_input_number(
        &mut self,
        value: i32,
    ) -> Result<C2sCommonInputNumber, String> {
        let Some(CommonInputView::NumberPrompt {
            min_val,
            max_val,
            callback_id,
            ..
        }) = self.common_input.as_ref()
        else {
            return Err("no active number input prompt".to_owned());
        };
        let clamped = value.clamp(*min_val, *max_val);
        let pkt = C2sCommonInputNumber::new(*callback_id, clamped);
        self.common_input = None;
        self.outbound_packets
            .push(ClientPacket::CommonInputNumber(pkt));
        Ok(pkt)
    }

    /// Cancels an active `KUiGetString` input prompt locally with 0 C2S packets (`0x0072db50`).
    pub fn cancel_common_input_local(&mut self) {
        self.common_input = None;
    }

    /// Loads the quest catalog, client and quest triggers, and quest/activity tables from VFS.
    pub fn attach_quest_catalog_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        let quest_catalog = jx2_quest::QuestCatalog::from_vfs(vfs)?;
        let client_triggers = jx2_quest::ClientTriggerTable::from_vfs(vfs)?;
        let quest_triggers = jx2_quest::QuestTriggerTables::from_vfs(vfs)?;
        let quest_config_tables = jx2_quest::QuestConfigTables::from_vfs(vfs)?;
        self.quest_subsystems.quest_catalog = quest_catalog;
        self.quest_subsystems.client_triggers = client_triggers;
        self.quest_subsystems.quest_triggers = quest_triggers;
        self.quest_subsystems.quest_config_tables = quest_config_tables;
        self.sync_npc_quest_markers();
        Ok(())
    }

    /// Loads the five `\settings\trigger\*.txt` tables used by the legacy loader at `0x004bb180`.
    pub fn configure_quest_triggers_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        self.quest_subsystems.quest_triggers = jx2_quest::QuestTriggerTables::from_vfs(vfs)?;
        Ok(())
    }

    /// Loads the quest and activity configuration tables for `TASK-15-44-01..04`.
    pub fn configure_quest_config_tables_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        self.quest_subsystems.quest_config_tables = jx2_quest::QuestConfigTables::from_vfs(vfs)?;
        Ok(())
    }

    #[must_use]
    pub fn quest_triggers(&self) -> &jx2_quest::QuestTriggerTables {
        &self.quest_subsystems.quest_triggers
    }

    #[must_use]
    pub fn monthly_goals(&self) -> &jx2_quest::MonthlyGoalTable {
        &self.quest_subsystems.quest_config_tables.monthly_goals
    }

    #[must_use]
    pub fn activity_interface_conditions(&self) -> &jx2_quest::ActivityConditionTable {
        &self
            .quest_subsystems
            .quest_config_tables
            .activity_conditions
    }

    #[must_use]
    pub fn pop_tables(&self) -> &jx2_quest::PopTable {
        &self.quest_subsystems.quest_config_tables.pop
    }

    #[must_use]
    pub fn large_msg_info(&self) -> &jx2_quest::LargeMsgTable {
        &self.quest_subsystems.quest_config_tables.large_msg
    }

    /// Installs a pre-parsed `ClientTriggerTable` and recomputes world NPC quest markers.
    pub fn attach_client_triggers(&mut self, table: jx2_quest::ClientTriggerTable) {
        self.quest_subsystems.client_triggers = table;
        self.sync_npc_quest_markers();
    }

    #[must_use]
    pub fn client_triggers(&self) -> &jx2_quest::ClientTriggerTable {
        &self.quest_subsystems.client_triggers
    }

    /// Projects local player thresholds consumed by `client_trigger.txt` evaluation.
    #[must_use]
    pub fn player_trigger_context(&self) -> jx2_quest::PlayerTriggerContext {
        let Some(local) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return jx2_quest::PlayerTriggerContext::default();
        };
        let reputation = self
            .sim
            .world
            .local_equip_context()
            .and_then(|ctx| ctx.faction_reputation)
            .unwrap_or(0);
        jx2_quest::PlayerTriggerContext {
            level: i32::from(local.level),
            reputation,
            exp: i64::try_from(local.player_normal_sync_mirror.experience).unwrap_or(i64::MAX),
            money: i64::from(self.silver.bag_silver().max(0)),
        }
    }

    /// Recomputes overhead quest markers on world NPCs from `ClientTriggerTable` + `QuestStore`.
    pub fn sync_npc_quest_markers(&mut self) {
        if self.quest_subsystems.client_triggers.is_empty() || self.sim.world.local_player.is_none()
        {
            self.sim.world.sync_npc_quest_markers(|_| None);
            return;
        }
        let player_ctx = self.player_trigger_context();
        let triggers = &self.quest_subsystems.client_triggers;
        let quest = &self.quest_subsystems.quest;
        self.sim.world.sync_npc_quest_markers(|npc_name| {
            triggers
                .evaluate_npc(npc_name, quest, &player_ctx)
                .map(|marker| match marker {
                    jx2_quest::NpcQuestMarker::Accept => jx2_world::NpcQuestMarker::Accept,
                    jx2_quest::NpcQuestMarker::TurnIn => jx2_world::NpcQuestMarker::TurnIn,
                })
        });
    }

    /// Read-only F11 quest-log snapshot.
    #[must_use]
    pub fn quest_log_view(&self) -> jx2_quest::QuestLogView {
        self.quest_subsystems
            .quest
            .project(&self.quest_subsystems.quest_catalog)
    }

    /// Projects the available local player state for `gtask_condition.txt` evaluation.
    #[must_use]
    pub fn player_condition_context(&self) -> jx2_quest::PlayerConditionContext {
        let mut ctx = jx2_quest::PlayerConditionContext::default();
        if let Some(local) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        {
            ctx.level = i32::from(local.level);
            ctx.exp = i64::try_from(local.player_normal_sync_mirror.experience).unwrap_or(i64::MAX);
        }
        if let Some(equip_ctx) = self.sim.world.local_equip_context() {
            ctx.reborn_count = i32::from(equip_ctx.reborn_count.unwrap_or(0));
            ctx.sex = i32::from(equip_ctx.sex);
            ctx.route_id = i32::from(equip_ctx.route);
        }
        ctx.money = i64::from(self.silver.bag_silver().max(0));
        if let Some(view) = self
            .items
            .as_ref()
            .and_then(|items| items.inventory.room_view(ROOM_BAG))
        {
            let mut seen_ids = HashSet::new();
            for placed in view.cells.iter().flatten() {
                if !seen_ids.insert(placed.item.id) {
                    continue;
                }
                let key = placed.item.key;
                let quantity = i32::from(placed.item.quantity().map_or(1, NonZeroU16::get));
                let count = ctx
                    .item_counts
                    .entry((
                        i32::from(key.genre),
                        i32::from(key.detail),
                        i32::from(key.particular),
                    ))
                    .or_default();
                *count = count.saturating_add(quantity);
            }
        }
        ctx
    }

    #[must_use]
    pub fn acceptable_quests_view(&self) -> jx2_quest::QuestTaskCanView {
        self.quest_subsystems
            .quest
            .project_acceptable_quests_with_context(
                &self.quest_subsystems.quest_catalog,
                &self.player_condition_context(),
            )
    }

    /// Enforces the task ID, access code, and client-modify rules from `taskid_status.txt`.
    pub fn set_task_value_checked(
        &mut self,
        task_id: u32,
        value: i32,
        access_code: i32,
        is_client_request: bool,
    ) -> jx2_quest::TaskWriteResult {
        let result = self.quest_subsystems.quest.set_task_value_checked(
            &self.quest_subsystems.quest_catalog,
            task_id,
            value,
            access_code,
            is_client_request,
        );
        if matches!(result, jx2_quest::TaskWriteResult::Applied { .. }) {
            if task_id == 0x602 {
                self.sim.world.set_local_task_0x602(value);
            }
            self.sync_npc_quest_markers();
        }
        result
    }

    pub fn clear_task_values_by_period(&mut self, period: jx2_quest::TaskClearPeriod) -> usize {
        let cleared = self
            .quest_subsystems
            .quest
            .clear_by_period(&self.quest_subsystems.quest_catalog, period);
        if cleared > 0 {
            self.sync_npc_quest_markers();
        }
        cleared
    }

    pub fn apply_task_recycle_version(&mut self, current_version: i32) -> usize {
        let cleared = self
            .quest_subsystems
            .quest
            .apply_recycle_version(&self.quest_subsystems.quest_catalog, current_version);
        if cleared > 0 {
            self.sync_npc_quest_markers();
        }
        cleared
    }

    #[must_use]
    pub fn gtask_finish_talk(&self, task_id: u16) -> &[String] {
        self.quest_subsystems
            .quest_catalog
            .gtask_finish_talk(task_id)
    }

    #[must_use]
    pub fn gtask_get_talk_pages(&self, task_id: u16) -> &[String] {
        self.quest_subsystems
            .quest_catalog
            .gtask_get_talk_pages(task_id)
    }

    #[must_use]
    pub fn quest_store(&self) -> &jx2_quest::QuestStore {
        &self.quest_subsystems.quest
    }

    pub fn quest_catalog_mut(&mut self) -> &mut jx2_quest::QuestCatalog {
        &mut self.quest_subsystems.quest_catalog
    }

    /// Validates `can_cancel` and queues 6-byte `C2S 0x26` sub `0x33` (`KUiTaskCancel`, `0x0050bd80`).
    pub fn request_cancel_quest(&mut self, task_id: u16) -> Result<C2sNotify, String> {
        if task_id == 0 {
            return Err("invalid quest task_id 0".to_owned());
        }
        if !self.quest_subsystems.quest.is_gtask_active(task_id) {
            return Err(format!("quest {task_id} is not active"));
        }
        let Some(main) = self.quest_subsystems.quest_catalog.gtask_main(task_id) else {
            return Err(format!("quest {task_id} not found in gtask catalog"));
        };
        if !main.can_cancel {
            return Err(format!("quest {task_id} cannot be canceled"));
        }
        let pkt = C2sNotify::cancel_gtask(task_id);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    pub(super) fn advance_countdown_tick(&mut self) {
        if self.npc_dialog.countdown_view().is_none() {
            self.countdown_tick_ms_rem = 0;
            return;
        }
        // Accumulate 1000/18 ms per 18 TPS tick so 18 ticks == 1000 ms exactly.
        let total = u32::from(self.countdown_tick_ms_rem) + 1_000;
        let dt_ms = u64::from(total / 18);
        self.countdown_tick_ms_rem = (total % 18) as u8;
        let _ = self.tick_countdown_dialog(dt_ms);
    }

    /// Checks whether an active auto-approach for `pending_talk_npc_id` has entered `< 1024` MPS.
    /// Returns `true` when `C2S 0x23 cmd = 4` was emitted and auto-move was stopped.
    pub(super) fn check_pending_talk_arrival(&mut self) -> bool {
        let Some(npc_dw_id) = self.pending_talk_npc_id else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.pending_talk_npc_id = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_talk_npc_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();

        let Some(target_key) = self.sim.world.get_by_dw_id(npc_dw_id) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_talk_npc_id = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();

        if !is_within_npc_talk_range((local_pos.x, local_pos.y), (target_pos.x, target_pos.y)) {
            return false;
        }

        self.pending_talk_npc_id = None;
        if self.auto_move.is_active() {
            self.cancel_automove();
        }
        let _ = self.sim.world.send_command(local_key, NpcCommand::Stand);
        self.outbound_packets
            .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                npc_dw_id,
            )));
        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
        true
    }
}
