use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ClosedPanel {
    Inventory,
    Skills,
    Other,
}

impl WorldSocialSkillUi {
    pub(super) fn reset_skill_page(&mut self, shell: &mut DawnUiShell) {
        self.skill_ui.learn_mode = false;
        self.skill_ui.scroll_offset = 0;
        self.skill_ui.live_skill_page = 0;
        let _ = close_skill_level_picker(shell, &mut self.skill_ui);
    }
}

impl ScreenHost {
    pub(super) fn is_stack_effectively_empty(&self) -> bool {
        self.shell.screens().is_empty()
            || (self.world.is_some()
                && self
                    .shell
                    .screens()
                    .iter()
                    .all(|s| is_persistent_world_hud(s.hash)))
    }

    pub(super) fn open_options_modal(&mut self, result: &mut ShellResult) {
        self.options.open_from(self.settings.as_deref());
        let options_hash = self.active_hash(LEGACY_OPTIONS_HASH, OPTIONS_SCREEN_HASH);
        if self.shell.open_modal(options_hash) {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == options_hash)
            {
                bind_legacy_screen_widgets(screen);
                self.options.load_resolutions_from_screen(screen);
            }
            if let Some(world) = self.world.as_mut() {
                world.social.skill_ui.hovered_skill = None;
            }
            result.opened = Some(options_hash);
            result.consumed = true;
            result.redraw = true;
        }
        self.sync_options_widgets();
    }

    pub(super) fn dismiss_world_transient_escape_state(&mut self) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            world.social.skill_ui.pending_drag = None;
            world.social.skill_ui.pending_drag_right_cancel = false;
            return false;
        }
        if world.social.skill_ui.selector.active.is_some() {
            let visible = world
                .social
                .skill_ui
                .selector
                .layout_cells(&world.sim.session, self.shell.viewport())
                .is_some();
            world.social.skill_ui.selector.active = None;
            world.social.skill_ui.hovered_skill = None;
            if visible {
                return true;
            }
        }
        if world.social.player_menu.take().is_some() {
            return true;
        }
        if world.social.chat_ui.action_menu_open {
            world.social.chat_ui.action_menu_open = false;
            return true;
        }
        if clear_pending_skill_drag(&mut self.shell, &mut world.social.skill_ui) {
            return true;
        }
        if world.social.skill_ui.level_picker.is_some()
            && !self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
        {
            let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
            return true;
        }
        if world.sim.session.merchant_shop_view().is_open
            && world.economy.shop_ui.mode != shop::ShopMode::Buy
        {
            world.economy.shop_ui.mode = shop::ShopMode::Buy;
            world.economy.shop_ui.status_banner = None;
            return true;
        }
        false
    }

    pub(super) fn dismiss_npc_dialog_escape_state(&mut self) -> Option<u32> {
        let world = self.world.as_mut()?;
        world.sim.session.close_npc_dialog_local();
        let mut closed = None;
        if close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        } else if close_screen_by_hash(&mut self.shell, npc_dialog_panel::NPC_MSG_SEL_HASH) {
            closed = Some(npc_dialog_panel::NPC_MSG_SEL_HASH);
        }
        if close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        } else if close_screen_by_hash(
            &mut self.shell,
            npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH,
        ) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        } else if close_screen_by_hash(&mut self.shell, npc_dialog_panel::NPC_TALK_INFO_HASH) {
            closed = Some(npc_dialog_panel::NPC_TALK_INFO_HASH);
        }
        closed
    }

    pub(super) fn reconcile_closed_world_screen(&mut self, closed_hash: u32) -> ClosedPanel {
        let Some(world) = self.world.as_mut() else {
            return ClosedPanel::Other;
        };
        let inventory = is_f4_primary_hash(closed_hash);
        if closed_hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH || inventory {
            item_protection::close_item_lock_op_modal(
                &mut self.shell,
                &mut world.economy.lock_op_ext_ui,
            );
            if inventory {
                if closed_hash == LEGACY_F4_INVENTORY_HASH {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                }
                return ClosedPanel::Inventory;
            }
        } else if closed_hash == item_protection::F4_PROTECTION_MODAL_HASH {
            let _ = item_protection::close_f4_protection_modal(
                &mut self.shell,
                &mut world.economy.protect_ui,
            );
        } else if closed_hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH {
            world.social.skill_ui.level_picker = None;
            world.social.skill_ui.hovered_skill = None;
        } else if skill_screen::is_f5_skills_hash(closed_hash) {
            let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
            let _ = close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
            world.social.skill_ui.info_target = None;
            world.social.reset_skill_page(&mut self.shell);
            return ClosedPanel::Skills;
        }
        ClosedPanel::Other
    }

    pub(super) fn reconcile_escape_close(&mut self, closed_hash: u32) {
        if self.world.is_none() {
            return;
        }
        if closed_hash == chat::LEGACY_FACE_SELECTOR_HASH {
            if let Some(world) = self.world.as_mut() {
                world.social.chat_ui.face_selector_open = false;
            }
        } else if npc_dialog_panel::is_get_string_hash(closed_hash) {
            if let Some(world) = self.world.as_mut() {
                world.sim.session.cancel_common_input_local();
                world.sim.last_common_input_prompt = None;
            }
            let _ = close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
            let _ = close_screen_by_hash(&mut self.shell, npc_dialog_panel::GET_STRING_HASH);
        } else if npc_dialog_panel::is_npc_msg_sel_hash(closed_hash)
            || npc_dialog_panel::is_npc_talk_info_hash(closed_hash)
        {
            let _ = self.dismiss_npc_dialog_escape_state();
        } else if closed_hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
            if let Some(world) = self.world.as_mut() {
                world.map.world_map.set_open(false);
                world.map.minimap_ctrl.reset_pan();
            }
            sync_legacy_minimap_visibility(&mut self.shell);
        } else if closed_hash == crate::world_map::LEGACY_INPUT_POS_HASH {
            if let Some(world) = self.world.as_mut() {
                world.map.input_pos_modal.close();
                world.map.minimap_ctrl.des_pos_input_open = false;
            }
        } else if closed_hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
            if let Some(world) = self.world.as_mut() {
                world.map.world_map_search = crate::world_map::WorldMapSearchState::default();
                world.map.world_map_tooltips.hide();
            }
        } else if ib_shop::is_ib_frame_hash(closed_hash)
            || ib_shop::is_ib_child_pad_hash(closed_hash)
        {
            if let Some(world) = self.world.as_mut() {
                world.parity.ib_shop.close_ib_frame(&mut self.shell);
            }
        } else {
            self.reconcile_closed_world_screen(closed_hash);
        }
    }

    // Only post-shell input closes the associated shop and sort prompt.
    pub(super) fn reconcile_input_panel_close(&mut self, closed_hash: u32, panel: ClosedPanel) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        if trade::is_trade_panel_hash(closed_hash) {
            if self.game_transport.is_connected() {
                let _ = world.sim.session.trade_cancel();
                world.economy.trade_ui = trade::TradeUiState::default();
            } else {
                world.economy.trade_ui = trade::TradeUiState::default();
                world.economy.trade_ui.dismissed_screen_hash = Some(closed_hash);
            }
        }
        if trade::is_trade_invite_hash(closed_hash) {
            if self.game_transport.is_connected() {
                let _ = world.sim.session.reply_trade(false);
                world.economy.trade_ui = trade::TradeUiState::default();
            } else {
                world.economy.trade_ui = trade::TradeUiState::default();
                world.economy.trade_ui.dismissed_screen_hash = Some(closed_hash);
            }
        }
        if stall::is_stall_price_modal_hash(closed_hash) {
            world.economy.stall_ui.mark_price_target_item_id = None;
            world.economy.stall_ui.mark_price_draft_copper = 0;
            world.economy.stall_ui.price_modal_edits_synced = None;
            world.economy.stall_ui.status_banner = None;
        }
        if closed_hash == skill_screen::F5_INFO_HASH {
            world.social.skill_ui.info_target = None;
        }
        if stall::is_stall_buy_confirm_hash(closed_hash) {
            world.economy.stall_ui.buy_confirm_item_id = None;
            world.economy.stall_ui.buy_confirm_price_copper = 0;
            world.economy.stall_ui.status_banner = None;
        }
        if stall::is_stall_buy_hash(closed_hash) {
            let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
            let _ = close_screen_by_hash(&mut self.shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
            world.sim.session.stall_close_buyer();
            world.economy.stall_ui.buy_confirm_item_id = None;
            world.economy.stall_ui.buy_confirm_price_copper = 0;
            world.economy.stall_ui.status_banner = None;
        }
        if stall::is_stall_manage_hash(closed_hash) {
            let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, stall::STALL_PRICE_MODAL_HASH);
            world.sim.session.stall_close_manage();
            world.economy.stall_ui.mark_price_target_item_id = None;
            world.economy.stall_ui.mark_price_draft_copper = 0;
            world.economy.stall_ui.price_modal_edits_synced = None;
            world.economy.stall_ui.status_banner = None;
        }
        if storage::is_storage_silver_modal_hash(closed_hash) {
            world.economy.storage_ui.silver_modal_mode = None;
            world.economy.storage_ui.silver_draft_copper = 0;
            world.economy.storage_ui.modal_status_banner = None;
        }
        if storage::is_storage_password_modal_hash(closed_hash) {
            world.economy.storage_ui.modal_status_banner = None;
        }
        if closed_hash == storage::STORAGE_SEPARATE_MODAL_HASH {
            world.economy.storage_ui.pending_separate = None;
        }
        if storage::is_storage_panel_hash(closed_hash) {
            close_all_storage_modals(&mut self.shell);
            world.sim.session.close_storage_local();
            world.economy.storage_ui.reset_closed();
        }
        if shop::is_shop_buy_modal_hash(closed_hash) {
            world.economy.shop_ui.pending_buy = None;
            world.economy.shop_ui.modal_status_banner = None;
        }
        if shop::is_shop_sell_modal_hash(closed_hash) {
            world.economy.shop_ui.pending_sell = None;
            world.economy.shop_ui.modal_status_banner = None;
        }
        if shop::is_shop_repair_modal_hash(closed_hash) {
            world.economy.shop_ui.pending_repair = None;
            world.economy.shop_ui.pending_repair_cost_copper = None;
            world.economy.shop_ui.modal_status_banner = None;
        }
        if panel == ClosedPanel::Inventory {
            if closed_hash != LEGACY_F4_INVENTORY_HASH {
                let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
            }
            let _ = close_screen_by_hash(&mut self.shell, F4_SORT_CONFIRM_MODAL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH);
            let _ = item_protection::close_f4_protection_ui(
                &mut self.shell,
                &mut world.economy.protect_ui,
            );
        }
        if shop::is_shop_panel_hash(closed_hash)
            || (panel == ClosedPanel::Inventory && world.sim.session.merchant_shop_view().is_open)
        {
            close_shop_with_f4(&mut self.shell, world);
        }
        if equip_shop_panel::is_equip_shop_hash(closed_hash) {
            world.sim.session.close_equip_shop_local();
            world.economy.equip_shop_ui.reset_selection();
            world.economy.equip_shop_ui.prev_is_open = false;
            world.economy.equip_shop_ui.prev_shop_id = None;
        }
        if offline_trade_panel::is_offline_trade_hash(closed_hash) {
            world.sim.session.offline_trade_reset_local();
            world.economy.offline_trade_ui.reset();
        }
    }

    pub(super) fn trigger_system_escape(
        &mut self,
        result: &mut ShellResult,
        include_shell_smart_esc: bool,
    ) {
        if include_shell_smart_esc {
            if !self.shell.has_focused_edit() && self.dismiss_world_transient_escape_state() {
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if let Some(hash) = self.shell.smart_esc() {
                result.closed = Some(hash);
                self.reconcile_escape_close(hash);
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if !self.shell.has_modal()
                && !self.shell.has_focused_edit()
                && self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.sim.session.npc_dialog_view().is_some())
            {
                if let Some(closed) = self.dismiss_npc_dialog_escape_state() {
                    result.closed = Some(closed);
                }
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if !self.is_stack_effectively_empty() && !self.shell.has_focused_edit() {
                if let Some(id) = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .take_while(|s| self.shell.accepts_input(s.id))
                    .find(|s| s.closable)
                    .map(|s| s.id)
                {
                    let closed = self.shell.close(id);
                    result.closed = closed;
                    if let Some(hash) = closed {
                        self.reconcile_escape_close(hash);
                    }
                    result.consumed = true;
                    result.redraw = true;
                    return;
                }
            }
        }

        if self.shell.has_modal()
            || self.shell.has_focused_edit()
            || !self.is_stack_effectively_empty()
        {
            return;
        }

        if self
            .shell
            .loader()
            .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            .is_none()
        {
            if let Some(world) = self.world.as_mut() {
                if world.map.world_map.is_open() {
                    world.map.world_map.set_open(false);
                    result.consumed = true;
                    result.redraw = true;
                    return;
                }
            }
        }

        if let Some(world) = self.world.as_mut() {
            if world.sim.session.has_active_cross_map_plan() {
                world.sim.session.cancel_automove();
                result.consumed = true;
                result.redraw = true;
                return;
            }
        }

        let system_menu_hash = self.active_hash(LEGACY_SYSTEM_MENU_HASH, SYSTEM_MENU_HASH);
        if self.shell.open_modal(system_menu_hash) {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == system_menu_hash)
            {
                bind_legacy_screen_widgets(screen);
            }
            if let Some(world) = self.world.as_mut() {
                world.social.skill_ui.hovered_skill = None;
            }
            result.opened = Some(system_menu_hash);
            result.consumed = true;
            result.redraw = true;
        }
    }

    /// Live runtime `KUiOptions` checkbox toggles (see `docs/evidence/core-ui-stage2-integration-closure.md`).
    #[must_use]
    pub fn options_runtime_toggles(&self) -> OptionsRuntimeToggles {
        self.options.runtime_toggles()
    }

    pub(super) fn sync_options_widgets(&mut self) {
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| is_options_hash(s.hash))
        {
            self.options.sync_widgets(screen);
        }
    }

    fn close_options_screen(&mut self) -> Option<u32> {
        let id = self
            .shell
            .screens()
            .iter()
            .find(|s| is_options_hash(s.hash))
            .map(|s| s.id)?;
        self.shell.close(id)
    }

    pub(super) fn handle_system_and_options_actions(&mut self, result: &mut ShellResult) {
        if result.closed.is_some_and(is_options_hash) {
            self.options.discard();
        }

        let mut tokens = Vec::new();
        for action in &result.actions {
            if let UiAction::RunScript(s) = action {
                if matches!(
                    s.as_str(),
                    SCRIPT_OPEN_OPTIONS
                        | SCRIPT_OPT_MODE_WINDOWED
                        | SCRIPT_OPT_MODE_BORDERLESS
                        | SCRIPT_OPT_VOL_DEC
                        | SCRIPT_OPT_VOL_INC
                        | SCRIPT_OPT_MUSIC_DEC
                        | SCRIPT_OPT_MUSIC_INC
                        | SCRIPT_OPT_SFX_DEC
                        | SCRIPT_OPT_SFX_INC
                        | SCRIPT_OPT_AMBIENT_DEC
                        | SCRIPT_OPT_AMBIENT_INC
                        | SCRIPT_OPT_TOGGLE_HIDE_NEAR
                        | SCRIPT_OPT_TOGGLE_EXCHANGE
                        | SCRIPT_OPT_TOGGLE_LIGHT
                        | SCRIPT_OPT_TOGGLE_OUTFITS
                        | SCRIPT_OPT_TOGGLE_ENHANCE
                        | SCRIPT_OPT_TOGGLE_GAME_HELP
                        | SCRIPT_OPT_POP_MENU
                        | SCRIPT_OPT_RES_NEXT
                        | SCRIPT_OPT_DEFAULT
                        | SCRIPT_OPT_APPLY
                        | SCRIPT_OPT_CANCEL
                        | SCRIPT_EXIT_GAME
                        | SCRIPT_EXIT_TO_SEL_GAME
                        | SCRIPT_CLOSE_SYSTEM_MENU
                ) {
                    tokens.push(s.clone());
                }
            }
        }

        if tokens.is_empty() {
            return;
        }

        let is_handled = |s: &str| {
            matches!(
                s,
                SCRIPT_OPEN_OPTIONS
                    | SCRIPT_OPT_MODE_WINDOWED
                    | SCRIPT_OPT_MODE_BORDERLESS
                    | SCRIPT_OPT_VOL_DEC
                    | SCRIPT_OPT_VOL_INC
                    | SCRIPT_OPT_MUSIC_DEC
                    | SCRIPT_OPT_MUSIC_INC
                    | SCRIPT_OPT_SFX_DEC
                    | SCRIPT_OPT_SFX_INC
                    | SCRIPT_OPT_AMBIENT_DEC
                    | SCRIPT_OPT_AMBIENT_INC
                    | SCRIPT_OPT_TOGGLE_HIDE_NEAR
                    | SCRIPT_OPT_TOGGLE_EXCHANGE
                    | SCRIPT_OPT_TOGGLE_LIGHT
                    | SCRIPT_OPT_TOGGLE_OUTFITS
                    | SCRIPT_OPT_TOGGLE_ENHANCE
                    | SCRIPT_OPT_TOGGLE_GAME_HELP
                    | SCRIPT_OPT_POP_MENU
                    | SCRIPT_OPT_RES_NEXT
                    | SCRIPT_OPT_DEFAULT
                    | SCRIPT_OPT_APPLY
                    | SCRIPT_OPT_CANCEL
                    | SCRIPT_EXIT_GAME
                    | SCRIPT_EXIT_TO_SEL_GAME
                    | SCRIPT_CLOSE_SYSTEM_MENU
            )
        };
        result.actions.retain(|action| match action {
            UiAction::RunScript(s) => !is_handled(s),
            _ => true,
        });
        result.scripts.retain(|s| !is_handled(s));
        result.consumed = true;
        result.redraw = true;

        for token in tokens {
            match token.as_str() {
                SCRIPT_OPEN_OPTIONS => {
                    self.open_options_modal(result);
                }
                SCRIPT_OPT_MODE_WINDOWED => {
                    self.options.set_mode(WindowMode::Windowed);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_MODE_BORDERLESS => {
                    self.options.set_mode(WindowMode::Borderless);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_VOL_DEC => {
                    self.options.adjust_volume(-10);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_VOL_INC => {
                    self.options.adjust_volume(10);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_APPLY => {
                    let ok = self.options.apply(
                        self.settings
                            .as_mut()
                            .map(|s| s.as_mut() as &mut dyn SettingsSink),
                    );
                    if ok {
                        if let Some(closed) = self.close_options_screen() {
                            result.closed = Some(closed);
                        }
                    } else {
                        self.sync_options_widgets();
                    }
                }
                SCRIPT_OPT_CANCEL => {
                    self.options.discard();
                    if let Some(closed) = self.close_options_screen() {
                        result.closed = Some(closed);
                    }
                }
                SCRIPT_OPT_RES_NEXT => {
                    self.options.cycle_resolution();
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_POP_MENU => {
                    self.options.toggle_resolution_dropdown();
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_DEFAULT => {
                    self.options.reset_defaults();
                    self.sync_options_widgets();
                }
                SCRIPT_EXIT_GAME => {
                    self.disconnect_active_sessions();
                    self.exit_requested = true;
                }
                SCRIPT_EXIT_TO_SEL_GAME => {
                    if self.login.is_some() {
                        self.return_to_login_from_world();
                    } else {
                        if let Some(id) = self
                            .shell
                            .screens()
                            .iter()
                            .find(|s| is_system_menu_hash(s.hash))
                            .map(|s| s.id)
                        {
                            result.closed = self.shell.close(id);
                        }
                        self.disconnect_active_sessions();
                    }
                }
                SCRIPT_CLOSE_SYSTEM_MENU => {
                    if let Some(id) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| is_system_menu_hash(s.hash))
                        .map(|s| s.id)
                    {
                        result.closed = self.shell.close(id);
                    }
                }
                other => {
                    if self.options.handle_script_token(other) {
                        if other == SCRIPT_OPT_TOGGLE_OUTFITS {
                            if let Some(world) = self.world.as_mut() {
                                world.preview.show_coat =
                                    self.options.runtime_toggles().show_outfits;
                            }
                        }
                        self.sync_options_widgets();
                    }
                }
            }
        }
    }
}
