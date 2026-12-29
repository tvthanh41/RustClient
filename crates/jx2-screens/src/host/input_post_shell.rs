use super::*;

impl ScreenHost {
    pub(super) fn apply_world_shell_result(
        &mut self,
        before: &InputSnapshot,
        shell_result: &mut ShellResult,
    ) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let InputSnapshot {
            protect_edit_ids,
            lock_op_ext_edit_ids,
            get_string_edit_id,
            ..
        } = *before;
        shell_result.actions.retain(|action| {
            !matches!(
                action,
                UiAction::TextCommitted { widget, .. }
                    if protect_edit_ids.contains(&Some(*widget))
                        || lock_op_ext_edit_ids.contains(&Some(*widget))
                        || get_string_edit_id == Some(*widget)
            )
        });
        match world.controller.take_stat_action() {
            StatAllocationAction::Confirm { deltas } => {
                let _ = world.session.request_add_property(deltas);
                shell_result.redraw = true;
            }
            StatAllocationAction::Cancel => {
                let _ = world.session.request_stat_resync();
                shell_result.redraw = true;
            }
            StatAllocationAction::FatigueBlocked => {
                shell_result.redraw = true;
            }
            StatAllocationAction::None => {}
        }
        if let Some(opened_hash) = shell_result.opened {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == opened_hash)
            {
                bind_legacy_world_screen(screen, self.pak_source.as_ref());
                if opened_hash == LEGACY_F3_FRAME_HASH {
                    on_legacy_f3_opened(world, screen);
                }
            }
        }
    }

    pub(super) fn handle_login_input(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        ui_event: UiEvent,
    ) -> ShellResult {
        let mut result = self.shell.handle_with(&ui_event, now_ms, metrics);

        let _ = self.shell.drain_scripts();
        let close_startup = result
            .actions
            .iter()
            .any(|action| matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT));
        if close_startup {
            if let Some(top) = self.shell.screens().last() {
                if top.hash == STARTUP_HASH {
                    let id = top.id;
                    let closed = self.shell.close(id);
                    result.closed = closed;
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        result.actions.retain(
            |action| !matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT),
        );
        result.scripts.retain(|s| s != CLOSE_STARTUP_SCRIPT);

        self.handle_login_actions(event, now_ms, &mut result);
        result
    }

    pub(super) fn input_post_shell(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        before: &InputSnapshot,
        result: &mut ShellResult,
        pending: &mut PendingInput,
    ) {
        let InputSnapshot {
            stack_effectively_empty,
            had_modal,
            had_focused_edit,
            chat_edit_was_focused,
            chat_edit_was_composing,
            lock_op_ext_was_open_with_preedit,
            protect_modal_was_open_with_preedit,
            get_string_was_open_with_preedit,
            is_fresh_enter,
            fresh_escape,
            modifiers,
            ..
        } = *before;
        let mut pending_chat_script_cmds: Vec<ScriptHostCommand> = Vec::new();
        let dropdown_was_open = self
            .world
            .as_ref()
            .is_some_and(|w| w.controller.title_dropdown_open());
        self.handle_world_ui_scripts(
            result,
            now_ms,
            metrics,
            &mut pending.toggle_stall_manage,
            &mut pending.trade_invite,
            &mut pending.stall_inspect,
        );
        if let Some(world) = self.world.as_mut() {
            if !had_modal && dropdown_was_open {
                if let InputEvent::MouseDown {
                    button: MouseButton::Left,
                    logical,
                    ..
                } = event
                {
                    if world.controller.title_dropdown_open() {
                        let pos = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
                        let f3_is_topmost_at_pos = self
                            .shell
                            .screens()
                            .iter()
                            .rev()
                            .find(|s| {
                                self.shell.accepts_input(s.id) && s.tree.hit_test(pos).is_some()
                            })
                            .is_some_and(|s| s.hash == LEGACY_F3_FRAME_HASH);
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                        {
                            if !f3_is_topmost_at_pos {
                                world.controller.set_title_dropdown_open(screen, false);
                            } else if world.controller.handle_f3_tab1_title_list_click(
                                screen,
                                pos,
                                &mut world.session,
                            ) {
                                result.consumed = true;
                            }
                        }
                    }
                }
                if !world.controller.title_dropdown_open() {
                    result.redraw = true;
                }
            }
            if let Some(nick_edit_id) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                .and_then(|s| s.tree.find("TabPage_1_EditNickName"))
            {
                let committed_nick = result.actions.iter().find_map(|action| match action {
                    UiAction::TextCommitted { widget, text } if *widget == nick_edit_id => {
                        Some(text.clone())
                    }
                    _ => None,
                });
                if let Some(text) = committed_nick {
                    result.actions.retain(|action| {
                        !matches!(action, UiAction::TextCommitted { widget, .. } if *widget == nick_edit_id)
                    });
                    if fresh_escape {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                        {
                            world
                                .controller
                                .sync_f3_tab1_edit_nickname(screen, &world.session);
                        }
                        result.redraw = true;
                    } else if is_fresh_enter || text != world.session.local_nickname().unwrap_or("")
                    {
                        let _ = world.session.set_player_nickname(&text);
                        if is_fresh_enter {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                            {
                                let _ = screen.blur_edit();
                            }
                        }
                        result.redraw = true;
                    }
                }
            }
        }
        if self.world.is_some() {
            if (fresh_escape || is_fresh_enter)
                && !lock_op_ext_was_open_with_preedit
                && result.closed.is_none()
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| s.hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH)
            {
                if let Some(world) = self.world.as_mut() {
                    let should_close = if fresh_escape {
                        true
                    } else if let Some(pkt) = item_protection::submit_item_lock_op_modal(
                        &self.shell,
                        &mut world.lock_op_ext_ui,
                    ) {
                        world
                            .session
                            .queue_client_packet(ClientPacket::ItemLockOp(Box::new(pkt)));
                        true
                    } else {
                        false
                    };
                    if should_close
                        && item_protection::close_item_lock_op_modal(
                            &mut self.shell,
                            &mut world.lock_op_ext_ui,
                        )
                    {
                        result.closed = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if fresh_escape
                && !protect_modal_was_open_with_preedit
                && result.closed != Some(item_protection::F4_PROTECTION_MODAL_HASH)
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| s.hash == item_protection::F4_PROTECTION_MODAL_HASH)
                && self.world.as_mut().is_some_and(|world| {
                    item_protection::close_f4_protection_modal(
                        &mut self.shell,
                        &mut world.protect_ui,
                    )
                })
            {
                result.closed = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                result.consumed = true;
                result.redraw = true;
            }
            if fresh_escape && !get_string_was_open_with_preedit {
                let get_string_hash = result
                    .closed
                    .filter(|&h| npc_dialog_panel::is_get_string_hash(h))
                    .or_else(|| {
                        self.shell
                            .screens()
                            .last()
                            .map(|s| s.hash)
                            .filter(|&h| npc_dialog_panel::is_get_string_hash(h))
                    });
                if let Some(hash) = get_string_hash {
                    self.reconcile_closed_world_screen(hash);
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if fresh_escape
                && (result.closed.is_some_and(|h| {
                    npc_dialog_panel::is_npc_msg_sel_hash(h)
                        || npc_dialog_panel::is_npc_talk_info_hash(h)
                }) || (!result.consumed
                    && !self.shell.has_modal()
                    && !self.shell.has_focused_edit()
                    && self
                        .world
                        .as_ref()
                        .is_some_and(|world| world.session.npc_dialog_view().is_some())))
            {
                if let Some(closed) = self.dismiss_npc_dialog_escape_state() {
                    result.closed = Some(closed);
                }
                result.consumed = true;
                result.redraw = true;
            }
            if is_fresh_enter
                && !get_string_was_open_with_preedit
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| npc_dialog_panel::is_get_string_hash(s.hash))
                && self
                    .world
                    .as_mut()
                    .is_some_and(|world| submit_get_string_input(&mut self.shell, world))
            {
                result.consumed = true;
                result.redraw = true;
            }
            if fresh_escape
                && !result.consumed
                && !stack_effectively_empty
                && !had_focused_edit
                && !self.shell.has_focused_edit()
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| is_persistent_world_hud(s.hash))
            {
                if let Some(id) = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .take_while(|s| self.shell.accepts_input(s.id))
                    .find(|s| s.closable)
                    .map(|s| s.id)
                {
                    result.closed = self.shell.close(id);
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if let Some(hash) = result.closed.filter(|h| {
                matches!(
                    *h,
                    crate::world_map::LEGACY_REGIONAL_MAP_HASH
                        | crate::world_map::LEGACY_WORLD_MAP_HASH
                        | crate::world_map::LEGACY_INPUT_POS_HASH
                        | chat::LEGACY_FACE_SELECTOR_HASH
                ) || ib_shop::is_ib_frame_hash(*h)
                    || ib_shop::is_ib_child_pad_hash(*h)
            }) {
                self.reconcile_closed_world_screen(hash);
            }
        }
        if let Some(world) = self.world.as_mut() {
            if !had_modal && chat_edit_was_focused && !chat_edit_was_composing {
                if is_fresh_enter {
                    if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                        let committed_text =
                            result.actions.iter().find_map(|action| match action {
                                UiAction::TextCommitted { widget, text } if *widget == edit_id => {
                                    Some(text.clone())
                                }
                                _ => None,
                            });
                        result.actions.retain(|action| {
                            !matches!(action, UiAction::TextCommitted { widget, .. } if *widget == edit_id)
                        });
                        if let Some(raw_text) = committed_text {
                            pending_chat_script_cmds = submit_chat_text(
                                &mut self.shell,
                                world,
                                self.game_transport.is_connected(),
                                screen_idx,
                                edit_id,
                                raw_text,
                                now_ms,
                            );
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                } else if !modifiers.alt && !modifiers.super_key {
                    if let InputEvent::KeyDown {
                        code: code @ (KeyCode::ArrowUp | KeyCode::ArrowDown),
                        ..
                    } = event
                    {
                        let delta = if *code == KeyCode::ArrowUp { -1 } else { 1 };
                        if modifiers.control {
                            if apply_chat_cycle(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                world,
                                delta,
                                now_ms,
                            ) {
                                result.consumed = true;
                                result.redraw = true;
                            }
                        } else if let Some(recalled) =
                            world.chat_ui.step_recall(delta).map(str::to_string)
                        {
                            if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                                self.shell.screens_mut()[screen_idx]
                                    .set_edit_text(edit_id, &recalled);
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                }
            }
        }

        if !pending_chat_script_cmds.is_empty() {
            self.apply_script_commands(pending_chat_script_cmds, result, now_ms);
        }
        self.drain_shortcut_runtime_outputs();

        if let Some(world) = self.world.as_mut() {
            let vfs = Self::resolve_world_vfs(
                self.world_vfs_override.as_ref(),
                self.world_bootstrap.as_ref(),
            );
            let mut parity_ctx = make_parity_ctx(
                &mut self.shell,
                &mut world.session,
                self.pak_source.as_ref(),
                vfs,
                self.audio.as_ref(),
                self.last_cursor,
                now_ms,
            );
            if world.parity.on_input(event, &mut parity_ctx, result) {
                result.consumed = true;
                result.redraw = true;
            }
        }

        if self.world.is_some()
            && !result.consumed
            && !had_modal
            && !had_focused_edit
            && !self.shell.has_modal()
            && !self.shell.has_focused_edit()
        {
            if let InputEvent::KeyDown {
                code,
                is_repeat: false,
            } = event
            {
                if *code != KeyCode::Escape {
                    if let Some(sk) = key_event_to_shortcut(*code, modifiers) {
                        let cmds = match self.world.as_mut().unwrap().shortcuts.trigger_key(sk) {
                            Ok(cmds) => cmds,
                            Err(err) => {
                                tracing::warn!(
                                    error = %err,
                                    key = ?code,
                                    "shortcut Lua execution failed"
                                );
                                Vec::new()
                            }
                        };
                        if !cmds.is_empty() {
                            result.consumed = true;
                            result.redraw = true;
                            self.apply_script_commands(cmds, result, now_ms);
                        }
                        self.drain_shortcut_runtime_outputs();
                    }
                }
            }
        }

        if let Some(world) = self.world.as_mut() {
            if self.shell.has_modal() {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                world.skill_ui.hovered_book_appendix = None;
            }
            if result.closed == Some(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH) {
                world.skill_ui.level_picker = None;
                world.skill_ui.hovered_skill = None;
            }
            if result.closed.is_some_and(skill_screen::is_f5_skills_hash)
                || result.opened.is_some_and(skill_screen::is_f5_skills_hash)
            {
                world.skill_ui.scroll_offset = 0;
                world.skill_ui.learn_mode = false;
                world.skill_ui.live_skill_page = 0;
                world.skill_ui.book_scroll_offset = [0, 0];
                world.skill_ui.hovered_book_appendix = None;
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                skill_screen::sync_legacy_f5_book_widgets(
                    &mut self.shell,
                    &world.session,
                    &mut world.skill_ui,
                    Some(metrics),
                );
            }
            if matches!(
                event,
                InputEvent::MouseDown { .. }
                    | InputEvent::MouseMove { .. }
                    | InputEvent::MouseUp { .. }
            ) && skill_screen::sync_book_scroll_from_scrollbar(
                &mut self.shell,
                &world.session,
                &mut world.skill_ui,
                metrics,
            ) {
                result.redraw = true;
            }
            if result.closed.is_some_and(quest_log::is_quest_log_hash)
                || result.opened.is_some_and(quest_log::is_quest_log_hash)
            {
                world.quest_ui = quest_log::QuestLogUiState::default();
            } else if result.closed == Some(quest_log::LEGACY_TASK_CANCEL_HASH) {
                world.quest_ui.pending_cancel_task_id = None;
            }
            if result.closed.is_some_and(party::is_party_panel_hash)
                || result.opened.is_some_and(party::is_party_panel_hash)
            {
                world.party_ui = party::PartyUiState::default();
            }
            if !result.consumed
                && !had_modal
                && !had_focused_edit
                && !self.shell.has_modal()
                && !self.shell.has_focused_edit()
                && modifiers.alt
                && !modifiers.control
                && !modifiers.super_key
                && matches!(
                    event,
                    InputEvent::KeyDown {
                        code: KeyCode::KeyT,
                        is_repeat: false,
                    }
                )
            {
                let _ = toggle_guild_panel_inner(
                    &mut self.shell,
                    self.pak_source.as_ref(),
                    world,
                    result,
                );
                if result.opened.is_some_and(guild::is_guild_panel_hash) {
                    maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
                }
                result.consumed = true;
                result.redraw = true;
            }
            if result.closed.is_some_and(guild::is_guild_panel_hash)
                || result.opened.is_some_and(guild::is_guild_panel_hash)
            {
                world.guild_ui.reset_panel_state();
            }
            if result.closed.is_some_and(trade::is_trade_panel_hash) {
                let closed_hash = result.closed.unwrap();
                if self.game_transport.is_connected() {
                    let _ = world.session.trade_cancel();
                    world.trade_ui = trade::TradeUiState::default();
                } else {
                    world.trade_ui = trade::TradeUiState::default();
                    world.trade_ui.dismissed_screen_hash = Some(closed_hash);
                }
            }
            if result.closed.is_some_and(trade::is_trade_invite_hash) {
                let closed_hash = result.closed.unwrap();
                if self.game_transport.is_connected() {
                    let _ = world.session.reply_trade(false);
                    world.trade_ui = trade::TradeUiState::default();
                } else {
                    world.trade_ui = trade::TradeUiState::default();
                    world.trade_ui.dismissed_screen_hash = Some(closed_hash);
                }
            }
            if result.closed.is_some_and(stall::is_stall_price_modal_hash) {
                world.stall_ui.mark_price_target_item_id = None;
                world.stall_ui.mark_price_draft_copper = 0;
                world.stall_ui.price_modal_edits_synced = None;
                world.stall_ui.status_banner = None;
            }
            if result.closed == Some(skill_screen::F5_INFO_HASH) {
                world.skill_ui.info_target = None;
            }
            if result.closed.is_some_and(skill_screen::is_f5_skills_hash) {
                let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                let _ =
                    close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                world.skill_ui.info_target = None;
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            }
            if result.closed.is_some_and(stall::is_stall_buy_confirm_hash) {
                world.stall_ui.buy_confirm_item_id = None;
                world.stall_ui.buy_confirm_price_copper = 0;
                world.stall_ui.status_banner = None;
            }
            if result.closed.is_some_and(stall::is_stall_buy_hash) {
                let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                let _ = close_screen_by_hash(&mut self.shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                world.session.stall_close_buyer();
                world.stall_ui.buy_confirm_item_id = None;
                world.stall_ui.buy_confirm_price_copper = 0;
                world.stall_ui.status_banner = None;
            }
            if result.closed.is_some_and(stall::is_stall_manage_hash) {
                let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
                let _ = close_screen_by_hash(&mut self.shell, stall::STALL_PRICE_MODAL_HASH);
                world.session.stall_close_manage();
                world.stall_ui.mark_price_target_item_id = None;
                world.stall_ui.mark_price_draft_copper = 0;
                world.stall_ui.price_modal_edits_synced = None;
                world.stall_ui.status_banner = None;
            }
            if result
                .closed
                .is_some_and(storage::is_storage_silver_modal_hash)
            {
                world.storage_ui.silver_modal_mode = None;
                world.storage_ui.silver_draft_copper = 0;
                world.storage_ui.modal_status_banner = None;
            }
            if result
                .closed
                .is_some_and(storage::is_storage_password_modal_hash)
            {
                world.storage_ui.modal_status_banner = None;
            }
            if result.closed == Some(storage::STORAGE_SEPARATE_MODAL_HASH) {
                world.storage_ui.pending_separate = None;
            }
            if result.closed.is_some_and(storage::is_storage_panel_hash) {
                close_all_storage_modals(&mut self.shell);
                world.session.close_storage_local();
                world.storage_ui.reset_closed();
            }
            if result.closed.is_some_and(shop::is_shop_buy_modal_hash) {
                world.shop_ui.pending_buy = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed.is_some_and(shop::is_shop_sell_modal_hash) {
                world.shop_ui.pending_sell = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed.is_some_and(shop::is_shop_repair_modal_hash) {
                world.shop_ui.pending_repair = None;
                world.shop_ui.pending_repair_cost_copper = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed == Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH)
                || result.closed.is_some_and(is_f4_primary_hash)
            {
                item_protection::close_item_lock_op_modal(
                    &mut self.shell,
                    &mut world.lock_op_ext_ui,
                );
            }
            if result.closed == Some(item_protection::F4_PROTECTION_MODAL_HASH) {
                let _ = item_protection::close_f4_protection_modal(
                    &mut self.shell,
                    &mut world.protect_ui,
                );
            }
            if result.closed.is_some_and(is_f4_primary_hash) {
                let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                let _ = close_screen_by_hash(&mut self.shell, F4_SORT_CONFIRM_MODAL_HASH);
                let _ = close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH);
                let _ =
                    item_protection::close_f4_protection_ui(&mut self.shell, &mut world.protect_ui);
            }
            if result.closed.is_some_and(shop::is_shop_panel_hash)
                || (result.closed.is_some_and(is_f4_primary_hash)
                    && world.session.merchant_shop_view().is_open)
            {
                close_shop_with_f4(&mut self.shell, world);
            }
            if result
                .closed
                .is_some_and(equip_shop_panel::is_equip_shop_hash)
            {
                world.session.close_equip_shop_local();
                world.equip_shop_ui.reset_selection();
                world.equip_shop_ui.prev_is_open = false;
                world.equip_shop_ui.prev_shop_id = None;
            }
            if result
                .closed
                .is_some_and(offline_trade_panel::is_offline_trade_hash)
            {
                world.session.offline_trade_reset_local();
                world.offline_trade_ui.reset();
            }
            if let InputEvent::MouseWheel { delta_y, .. } = event {
                let f5_scrolled = skill_screen::handle_f5_scroll(
                    &self.shell,
                    &world.session,
                    self.last_cursor,
                    *delta_y,
                    &mut world.skill_ui,
                    metrics,
                );
                if f5_scrolled {
                    skill_screen::sync_legacy_f5_book_widgets(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        Some(metrics),
                    );
                }
                if (npc_dialog_panel::msg_sel_contains(&self.shell, self.last_cursor)
                    && npc_dialog_panel::apply_msg_sel_scroll(
                        &self.shell,
                        &mut world.session,
                        metrics,
                        npc_dialog_panel::MsgSelScroll::By(if *delta_y > 0.0 { -1 } else { 1 }),
                    ))
                    || f5_scrolled
                {
                    result.consumed = true;
                    result.redraw = true;
                } else {
                    let quest_view = world.session.quest_log_view();
                    if quest_log::handle_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        self.last_cursor,
                        *delta_y,
                        &mut world.quest_ui.scroll_offset,
                    ) {
                        result.consumed = true;
                        result.redraw = true;
                    } else {
                        let chat_view = world.session.chat_view();
                        if chat::handle_chat_scroll(
                            &self.shell,
                            &chat_view,
                            world.chat_ui.active_tab,
                            self.last_cursor,
                            *delta_y,
                            &mut world.chat_ui.scroll_offset,
                            world.chat_ui.status_banner.is_some(),
                        ) {
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            let guild_view = world.session.guild_view();
                            if guild::handle_guild_scroll(
                                &self.shell,
                                &guild_view,
                                self.last_cursor,
                                *delta_y,
                                &mut world.guild_ui,
                            ) {
                                result.consumed = true;
                                result.redraw = true;
                            } else {
                                let party_view = world.session.party_view();
                                if party::handle_party_scroll(
                                    &self.shell,
                                    &party_view,
                                    self.last_cursor,
                                    *delta_y,
                                    &mut world.party_ui,
                                ) {
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if !result.consumed
                                    && !had_modal
                                    && !self.shell.has_modal()
                                    && !is_pointer_blocked_by_synthetic_map(
                                        &self.shell,
                                        world,
                                        self.last_cursor,
                                    )
                                    && world.player_menu.is_none()
                                    && !self.shell.is_input_consumed_at(self.last_cursor)
                                {
                                    let prev_zoom = world.camera.zoom;
                                    if *delta_y > 0.0 {
                                        world
                                            .map_runtime
                                            .camera_controller_mut()
                                            .zoom_in(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                                        result.consumed = true;
                                    } else if *delta_y < 0.0 {
                                        world
                                            .map_runtime
                                            .camera_controller_mut()
                                            .zoom_out(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                                        result.consumed = true;
                                    }
                                    if world.camera.zoom != prev_zoom {
                                        result.redraw = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if matches!(event, InputEvent::WindowFocusChanged(false)) {
                world.chat_ui.active_item_link_tooltip = None;
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
                world.left_world_move_held = false;
                world.hovered_world_target = None;
                world.skill_ui.hovered_skill = None;
                world.skill_ui.hovered_book_appendix = None;
            }
            if matches!(
                event,
                InputEvent::MouseDown { .. }
                    | InputEvent::MouseUp { .. }
                    | InputEvent::KeyDown { .. }
            ) {
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
            }
            if matches!(event, InputEvent::WindowFocusChanged(false))
                || result.closed.is_some_and(skill_screen::is_f5_skills_hash)
                || !self
                    .shell
                    .screens()
                    .iter()
                    .any(|screen| skill_screen::is_f5_skills_hash(screen.hash))
            {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            }
            if matches!(
                event,
                InputEvent::WindowFocusChanged(false) | InputEvent::MouseDown { .. }
            ) || result.closed.is_some_and(storage::is_storage_panel_hash)
                || !self
                    .shell
                    .screens()
                    .iter()
                    .any(|screen| storage::is_storage_panel_hash(screen.hash))
            {
                world.storage_ui.pending_drag = None;
            }
        }
    }

    pub(super) fn finish_handle_input(
        &mut self,
        now_ms: u32,
        before: InputSnapshot,
        mut result: ShellResult,
        pending: PendingInput,
    ) -> ShellResult {
        let InputSnapshot {
            fresh_escape,
            had_focused_edit,
            stack_effectively_empty,
            ..
        } = before;
        let PendingInput {
            trade_invite: pending_trade_invite,
            stall_inspect: pending_stall_inspect,
            toggle_stall_manage: pending_toggle_stall_manage,
            mouse_shortcut_cmds: pending_mouse_shortcut_cmds,
        } = pending;
        if let Some(world) = self.world.as_mut() {
            if self.shell.has_modal() {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                world.storage_ui.pending_drag = None;
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
            }
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.left_world_move_held = false;
                world.hovered_world_target = None;
            }
            guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
            let prev_overlay = world.guild_ui.active_overlay;
            if matches!(
                prev_overlay,
                guild::GuildSubOverlay::Create
                    | guild::GuildSubOverlay::Title
                    | guild::GuildSubOverlay::Operation
            ) {
                let sub_hash = match prev_overlay {
                    guild::GuildSubOverlay::Create => guild::LEGACY_TONG_CREATE_SHEET_HASH,
                    guild::GuildSubOverlay::Title => guild::LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
                    _ => guild::LEGACY_TONG_ATTRIBUTES_HASH,
                };
                if open_tong_subscreen_inner(&mut self.shell, sub_hash) {
                    world.guild_ui.active_overlay = guild::GuildSubOverlay::None;
                }
            }
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
            {
                if crate::world_map::poll_world_map_search_edits(
                    screen,
                    &mut world.world_map_search,
                ) {
                    crate::world_map::sync_world_map_search_widgets(
                        screen,
                        &world.world_map_search,
                        &world.search_catalog,
                    );
                    result.redraw = true;
                }
            }
        }

        if !pending_mouse_shortcut_cmds.is_empty() {
            self.apply_script_commands(pending_mouse_shortcut_cmds, &mut result, now_ms);
            self.drain_shortcut_runtime_outputs();
        }

        if pending_toggle_stall_manage {
            let _ = self.open_stall_manage();
        }
        if let Some(seller_dw_id) = pending_stall_inspect {
            let inspect_res = self.inspect_stalling_entity(seller_dw_id);
            if let Some(world) = self.world.as_mut() {
                world.party_ui.status_banner = inspect_res.err().map(stall::format_stall_error);
            }
        }
        if let Some(target_dw_id) = pending_trade_invite {
            let trade_res = self.request_trade_with_target(target_dw_id);
            if let Some(world) = self.world.as_mut() {
                world.party_ui.status_banner = trade_res.err().map(trade::format_trade_error);
            }
        }

        if result
            .closed
            .is_some_and(|h| is_create_role_hash(h) || is_realm_select_hash(h))
        {
            sync_login_background(
                &mut self.shell,
                self.login.as_mut().map(|l| &mut l.active_login_bg),
            );
        }

        if let Some(opt_screen) = self
            .shell
            .screens()
            .iter()
            .find(|s| is_options_hash(s.hash))
        {
            if self.options.sync_volume_from_scrolls(opt_screen) {
                self.sync_options_widgets();
                result.redraw = true;
            }
        }

        self.handle_system_and_options_actions(&mut result);
        self.handle_parity_actions(&mut result, now_ms);

        if self.world.is_some() {
            let pending_scripts = std::mem::take(&mut result.scripts);
            let _ = self.shell.drain_scripts();
            for script in pending_scripts {
                if self.dispatch_rich_text_link_script(&script, &mut result, now_ms) {
                    continue;
                }
                let cmds = match self.world.as_mut().map(|world| {
                    sync_shortcut_runtime_context(world);
                    world.shortcuts.exec_script(&script)
                }) {
                    Some(Ok(cmds)) => cmds,
                    Some(Err(err)) => {
                        tracing::warn!(
                            error = %err,
                            script = %script,
                            "widget RunScript Lua execution failed"
                        );
                        Vec::new()
                    }
                    None => break,
                };
                if !cmds.is_empty() {
                    result.consumed = true;
                    result.redraw = true;
                    self.apply_script_commands(cmds, &mut result, now_ms);
                }
                self.drain_shortcut_runtime_outputs();
            }
        } else {
            let _ = self.shell.drain_scripts();
        }

        if fresh_escape
            && !result.consumed
            && !had_focused_edit
            && !self.shell.has_modal()
            && !self.shell.has_focused_edit()
            && stack_effectively_empty
        {
            self.trigger_system_escape(&mut result, false);
        }
        if let Some(world) = self.world.as_mut() {
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.left_world_move_held = false;
                world.hovered_world_target = None;
            }
        }
        result
    }
}
