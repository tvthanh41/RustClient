use super::*;

pub(super) fn is_social_script(s: &str) -> bool {
    matches!(
        s,
        chat::SCRIPT_CHAT_SEND
            | chat::SCRIPT_CHAT_CYCLE_CHANNEL
            | chat::SCRIPT_CHAT_TOGGLE_GUILD
            | chat::SCRIPT_CHAT_TOGGLE_PARTY
            | chat::SCRIPT_CHAT_SCROLL_UP
            | chat::SCRIPT_CHAT_SCROLL_DOWN
            | chat::SCRIPT_CHAT_SCROLL_BOTTOM
            | chat::SCRIPT_CHAT_TOGGLE_F3
            | chat::SCRIPT_CHAT_TOGGLE_F4
            | chat::SCRIPT_CHAT_TOGGLE_F5
            | chat::SCRIPT_CHAT_TOGGLE_F11
            | chat::SCRIPT_CHAT_OPEN_SYSTEM_MENU
            | chat::SCRIPT_CHAT_TOGGLE_FRIENDS
            | chat::SCRIPT_CHAT_TOGGLE_MERIDIAN
            | chat::SCRIPT_CHAT_TOGGLE_SIZE
            | chat::SCRIPT_CHAT_SCROLL_THUMB
            | chat::SCRIPT_CHAT_TOGGLE_EMOTES
            | chat::SCRIPT_CHAT_TOGGLE_MOTIONS
            | chat::SCRIPT_CHAT_TOGGLE_FIGHT_MODE
            | chat::SCRIPT_CHAT_TOGGLE_MOTION_STATE
            | chat::SCRIPT_FACE_PREV_PAGE
            | chat::SCRIPT_FACE_NEXT_PAGE
            | chat::SCRIPT_INTERACT_CANCEL
            | chat::SCRIPT_CHAT_OPEN_BATTLEGROUND
            | chat::SCRIPT_CHAT_OPEN_COMBAT_BATTLE
            | chat::SCRIPT_CHAT_OPEN_COMBAT_GEST
            | chat::SCRIPT_CHAT_OPEN_COMBAT_PVP
            | chat::SCRIPT_CHAT_OPEN_3V3
            | chat::SCRIPT_CHAT_MOTION_WALK
            | chat::SCRIPT_CHAT_MOTION_SIT
            | party::SCRIPT_PARTY_CLOSE
            | guild::SCRIPT_GUILD_CLOSE
            | guild::SCRIPT_GUILD_TAB_0
            | guild::SCRIPT_GUILD_TAB_1
            | guild::SCRIPT_GUILD_TAB_2
            | guild::SCRIPT_GUILD_TAB_3
            | npc_dialog_panel::SCRIPT_GET_STRING_OK
            | npc_dialog_panel::SCRIPT_GET_STRING_CANCEL
            | npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST
            | npc_dialog_panel::SCRIPT_COUNTDOWN_CLOSE
            | world_huds::SCRIPT_INTERACTIVE_EXPAND
            | world_huds::SCRIPT_INTERACTIVE_UNEXPAND
            | world_huds::SCRIPT_INTERACTIVE_TRADE
            | world_huds::SCRIPT_INTERACTIVE_PARTY
            | world_huds::SCRIPT_INTERACTIVE_STALL
            | world_huds::SCRIPT_INTERACTIVE_WHISPER
            | stall::SCRIPT_STALL_VIEW_MESSAGE
            | stall::SCRIPT_STALL_LEFT_MESSAGE
            | world_huds::SCRIPT_INTERACTIVE_FOLLOW
            | world_huds::SCRIPT_ANTI_ENTHRALLMENT_CLICK
            | ib_shop::SCRIPT_IB_LOCK_STORE
    ) || SCRIPT_ANTI_PLUG_SELECT.contains(&s)
        || s == SCRIPT_ANTI_PLUG_CONFIRM
        || s.starts_with(chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX)
}

pub(super) struct PendingSocialScripts<'a> {
    trade_invite: &'a mut Option<u32>,
    stall_inspect: &'a mut Option<u32>,
    anti_plug_select: Option<u8>,
    anti_plug_confirm: bool,
}
impl<'a> PendingSocialScripts<'a> {
    pub(super) fn new(
        trade_invite: &'a mut Option<u32>,
        stall_inspect: &'a mut Option<u32>,
    ) -> Self {
        Self {
            trade_invite,
            stall_inspect,
            anti_plug_select: None,
            anti_plug_confirm: false,
        }
    }

    pub(super) fn queue_anti_plug(&mut self, token: &str) -> bool {
        match token {
            SCRIPT_ANTI_PLUG_CONFIRM => self.anti_plug_confirm = true,
            s if SCRIPT_ANTI_PLUG_SELECT.contains(&s) => {
                self.anti_plug_select = SCRIPT_ANTI_PLUG_SELECT
                    .iter()
                    .position(|&t| t == s)
                    .map(|i| (i + 1) as u8);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn apply_anti_plug(self, host: &mut ScreenHost) {
        if let Some(choice) = self.anti_plug_select {
            host.select_anti_plug_choice(choice);
        }
        if self.anti_plug_confirm {
            host.confirm_anti_plug();
        }
    }
}

impl ScreenHost {
    pub(super) fn handle_world_social_script(
        &mut self,
        token: &str,
        result: &mut ShellResult,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        pending_script_cmds: &mut Vec<ScriptHostCommand>,
        social: &mut PendingSocialScripts<'_>,
    ) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        match token {
            chat::SCRIPT_CHAT_SEND => {
                if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                    let raw_text = self.shell.screens()[screen_idx]
                        .edit_value(edit_id)
                        .to_owned();
                    pending_script_cmds.extend(submit_chat_text(
                        &mut self.shell,
                        world,
                        self.game_transport.is_connected(),
                        screen_idx,
                        edit_id,
                        raw_text,
                        now_ms,
                    ));
                }
            }
            chat::SCRIPT_CHAT_CYCLE_CHANNEL => {
                let _ =
                    apply_chat_cycle(&mut self.shell, self.pak_source.as_ref(), world, 1, now_ms);
            }
            chat::SCRIPT_CHAT_TOGGLE_GUILD => {
                let _ = toggle_guild_panel_inner(
                    &mut self.shell,
                    self.pak_source.as_ref(),
                    world,
                    result,
                );
                if result.opened.is_some_and(guild::is_guild_panel_hash) {
                    maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
                }
            }
            guild::SCRIPT_GUILD_CLOSE => {
                if close_screen_by_hash(&mut self.shell, guild::LEGACY_GUILD_PANEL_HASH) {
                    world.social.guild_ui.reset_panel_state();
                    result.closed = Some(guild::LEGACY_GUILD_PANEL_HASH);
                } else if close_screen_by_hash(&mut self.shell, guild::GUILD_PANEL_HASH) {
                    world.social.guild_ui.reset_panel_state();
                    result.closed = Some(guild::GUILD_PANEL_HASH);
                }
            }
            guild::SCRIPT_GUILD_TAB_0
            | guild::SCRIPT_GUILD_TAB_1
            | guild::SCRIPT_GUILD_TAB_2
            | guild::SCRIPT_GUILD_TAB_3 => {
                let tab_idx = match token {
                    guild::SCRIPT_GUILD_TAB_0 => 0,
                    guild::SCRIPT_GUILD_TAB_1 => 1,
                    guild::SCRIPT_GUILD_TAB_2 => 2,
                    _ => 3,
                };
                world.social.guild_ui.active_tab = guild::GuildMainTab::from_index(tab_idx);
                guild::sync_guild_edit_visibility(
                    &mut self.shell,
                    matches!(
                        world.sim.session.guild_view(),
                        jx2_social::GuildPanelView::MemberSummary { .. }
                    ),
                    world.social.guild_ui.active_tab,
                );
                guild::sync_legacy_online_checkbox(
                    &mut self.shell,
                    world.social.guild_ui.online_only,
                );
            }
            chat::SCRIPT_CHAT_TOGGLE_PARTY => {
                let party_hash = if self
                    .shell
                    .loader()
                    .by_hash(party::LEGACY_PARTY_PANEL_HASH)
                    .is_some()
                {
                    party::LEGACY_PARTY_PANEL_HASH
                } else {
                    party::PARTY_PANEL_HASH
                };
                toggle_normal_screen(&mut self.shell, party_hash, result);
                if result.opened == Some(party::LEGACY_PARTY_PANEL_HASH) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == party::LEGACY_PARTY_PANEL_HASH)
                    {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                    }
                    let party_view = world.sim.session.party_view();
                    party::sync_legacy_party_widgets(&mut self.shell, &party_view);
                }
                if result.closed.is_some_and(party::is_party_panel_hash)
                    || result.opened.is_some_and(party::is_party_panel_hash)
                {
                    world.social.party_ui = party::PartyUiState::default();
                }
            }
            party::SCRIPT_PARTY_CLOSE => {
                if close_screen_by_hash(&mut self.shell, party::LEGACY_PARTY_PANEL_HASH) {
                    world.social.party_ui = party::PartyUiState::default();
                    result.closed = Some(party::LEGACY_PARTY_PANEL_HASH);
                } else if close_screen_by_hash(&mut self.shell, party::PARTY_PANEL_HASH) {
                    world.social.party_ui = party::PartyUiState::default();
                    result.closed = Some(party::PARTY_PANEL_HASH);
                }
            }
            chat::SCRIPT_CHAT_SCROLL_UP => {
                let chat_view = world.sim.session.chat_view();
                let limit = chat::visible_line_limit(world.social.chat_ui.status_banner.is_some());
                let filtered_len =
                    chat::filtered_message_count(&chat_view, world.social.chat_ui.active_tab);
                let max_scroll = filtered_len.saturating_sub(limit);
                world.social.chat_ui.scroll_offset = world
                    .social
                    .chat_ui
                    .scroll_offset
                    .saturating_add(1)
                    .min(max_scroll);
            }
            chat::SCRIPT_CHAT_SCROLL_DOWN => {
                world.social.chat_ui.scroll_offset =
                    world.social.chat_ui.scroll_offset.saturating_sub(1);
            }
            chat::SCRIPT_CHAT_SCROLL_BOTTOM => {
                world.social.chat_ui.scroll_offset = 0;
            }
            chat::SCRIPT_CHAT_TOGGLE_F3 => {
                let f3_hash = if self.shell.loader().by_hash(LEGACY_F3_FRAME_HASH).is_some() {
                    LEGACY_F3_FRAME_HASH
                } else {
                    F3_EQUIPMENT_HASH
                };
                toggle_normal_screen(&mut self.shell, f3_hash, result);
                if result.opened == Some(f3_hash) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == f3_hash)
                    {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                        if f3_hash == LEGACY_F3_FRAME_HASH {
                            on_legacy_f3_opened(world, screen);
                        }
                    }
                }
            }
            chat::SCRIPT_CHAT_TOGGLE_F4 => {
                let f4_hash = if self
                    .shell
                    .loader()
                    .by_hash(LEGACY_F4_INVENTORY_HASH)
                    .is_some()
                {
                    LEGACY_F4_INVENTORY_HASH
                } else {
                    F4_INVENTORY_HASH
                };
                toggle_normal_screen(&mut self.shell, f4_hash, result);
                if result.opened == Some(f4_hash) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == f4_hash)
                    {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                    }
                }
            }
            chat::SCRIPT_CHAT_TOGGLE_F5 => {
                sync_legacy_f5_route_layout(
                    &mut self.shell,
                    world,
                    self.legacy_f5_assets.as_ref(),
                    self.pak_source.as_ref(),
                );
                let f5_hash = if self
                    .shell
                    .loader()
                    .by_hash(skill_screen::LEGACY_F5_FRAME_HASH)
                    .is_some()
                {
                    skill_screen::LEGACY_F5_FRAME_HASH
                } else {
                    skill_screen::F5_SKILLS_HASH
                };
                toggle_normal_screen(&mut self.shell, f5_hash, result);
                if result.opened == Some(f5_hash) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == f5_hash)
                    {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                        skill_screen::set_f5_tab(&mut world.social.skill_ui, screen, 0);
                    }
                    world.social.skill_ui.scroll_offset = 0;
                    world.social.skill_ui.learn_mode = false;
                    world.social.skill_ui.live_skill_page = 0;
                    world.social.skill_ui.book_scroll_offset = [0, 0];
                    world.social.skill_ui.hovered_book_appendix = None;
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                    skill_screen::sync_legacy_f5_book_widgets(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        Some(metrics),
                    );
                } else if result.closed == Some(f5_hash) {
                    world.social.skill_ui.scroll_offset = 0;
                    world.social.skill_ui.learn_mode = false;
                    world.social.skill_ui.live_skill_page = 0;
                    world.social.skill_ui.book_scroll_offset = [0, 0];
                    world.social.skill_ui.hovered_book_appendix = None;
                    let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                    );
                    world.social.skill_ui.info_target = None;
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                }
            }
            chat::SCRIPT_CHAT_TOGGLE_F11 => {
                let quest_hash = if self
                    .shell
                    .loader()
                    .by_hash(quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                    .is_some()
                {
                    quest_log::LEGACY_F11_QUEST_FRAME_HASH
                } else {
                    quest_log::F11_QUEST_LOG_HASH
                };
                toggle_normal_screen(&mut self.shell, quest_hash, result);
                if result.opened == Some(quest_hash) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == quest_hash)
                    {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                    }
                }
            }
            chat::SCRIPT_CHAT_OPEN_SYSTEM_MENU => {
                let system_menu_hash = if self
                    .shell
                    .loader()
                    .by_hash(LEGACY_SYSTEM_MENU_HASH)
                    .is_some()
                {
                    LEGACY_SYSTEM_MENU_HASH
                } else {
                    SYSTEM_MENU_HASH
                };
                if !self.shell.has_modal() && self.shell.open_modal(system_menu_hash) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == system_menu_hash)
                    {
                        bind_legacy_screen_widgets(screen);
                    }
                    result.opened = Some(system_menu_hash);
                    world.social.skill_ui.hovered_skill = None;
                }
            }
            t if matches!(
                t,
                chat::SCRIPT_CHAT_TOGGLE_FRIENDS
                    | chat::SCRIPT_CHAT_TOGGLE_MERIDIAN
                    | chat::SCRIPT_CHAT_TOGGLE_SIZE
                    | chat::SCRIPT_CHAT_SCROLL_THUMB
                    | chat::SCRIPT_CHAT_TOGGLE_EMOTES
                    | chat::SCRIPT_CHAT_TOGGLE_MOTIONS
                    | chat::SCRIPT_CHAT_TOGGLE_FIGHT_MODE
                    | chat::SCRIPT_CHAT_TOGGLE_MOTION_STATE
                    | chat::SCRIPT_FACE_PREV_PAGE
                    | chat::SCRIPT_FACE_NEXT_PAGE
                    | chat::SCRIPT_INTERACT_CANCEL
                    | chat::SCRIPT_CHAT_OPEN_BATTLEGROUND
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_BATTLE
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_GEST
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_PVP
                    | chat::SCRIPT_CHAT_OPEN_3V3
                    | chat::SCRIPT_CHAT_MOTION_WALK
                    | chat::SCRIPT_CHAT_MOTION_SIT
            ) || t.starts_with(chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX) =>
            {
                let chat_view = world.sim.session.chat_view();
                let action = chat::handle_chat_script_action(
                    token,
                    &mut world.social.chat_ui,
                    &chat_view,
                    world.sim.session.emote_catalog(),
                );
                if let Some(action) = action {
                    match action {
                        chat::ChatButtonAction::OpenTarget(target) => {
                            pending_script_cmds.push(ScriptHostCommand::OpenWindow {
                                target: target.to_owned(),
                                args: Vec::new(),
                            });
                        }
                        chat::ChatButtonAction::ToggleFaceSelector(true) => {
                            if self.shell.open(chat::LEGACY_FACE_SELECTOR_HASH) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == chat::LEGACY_FACE_SELECTOR_HASH)
                                {
                                    chat::bind_legacy_face_selector_widgets(screen, |hash| {
                                        sprite_exists_in_pak(self.pak_source.as_ref(), hash)
                                    });
                                }
                                result.opened = Some(chat::LEGACY_FACE_SELECTOR_HASH);
                            } else {
                                world.social.chat_ui.face_selector_open = false;
                            }
                        }
                        chat::ChatButtonAction::ToggleFaceSelector(false) => {
                            close_screen_by_hash(&mut self.shell, chat::LEGACY_FACE_SELECTOR_HASH);
                        }
                        chat::ChatButtonAction::SetFightMode(mode) => {
                            pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                target: "pk".to_owned(),
                                mode,
                            });
                        }
                        chat::ChatButtonAction::ToggleMotionRun => {
                            pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                target: "run".to_owned(),
                                mode: None,
                            });
                        }
                        chat::ChatButtonAction::ToggleSit => {
                            pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                target: "sit".to_owned(),
                                mode: None,
                            });
                        }
                        chat::ChatButtonAction::InteractiveCancel => {
                            world
                                .sim
                                .session
                                .send_interactive_clean(jx2_protocol::C2sInteractiveClean);
                            close_screen_by_hash(
                                &mut self.shell,
                                chat::LEGACY_PLAYER_INTERACT_HASH,
                            );
                        }
                        chat::ChatButtonAction::Consumed => {
                            if !world.social.chat_ui.face_selector_open {
                                close_screen_by_hash(
                                    &mut self.shell,
                                    chat::LEGACY_FACE_SELECTOR_HASH,
                                );
                            }
                        }
                        chat::ChatButtonAction::InsertText(text) => {
                            append_chat_input_link(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                now_ms,
                                &text,
                            );
                            if !world.social.chat_ui.face_selector_open {
                                close_screen_by_hash(
                                    &mut self.shell,
                                    chat::LEGACY_FACE_SELECTOR_HASH,
                                );
                            }
                        }
                        chat::ChatButtonAction::InteractiveApply { kind } => {
                            let mut overlay_result = ShellResult::default();
                            apply_chat_button_action(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                world,
                                now_ms,
                                chat::ChatButtonAction::InteractiveApply { kind },
                                &mut overlay_result,
                            );
                            if overlay_result.opened.is_some() {
                                result.opened = overlay_result.opened;
                            }
                        }
                    }
                }
            }
            npc_dialog_panel::SCRIPT_GET_STRING_OK => {
                let _ = submit_get_string_input(&mut self.shell, world);
            }
            npc_dialog_panel::SCRIPT_GET_STRING_CANCEL => {
                world.sim.session.cancel_common_input_local();
                world.sim.last_common_input_prompt = None;
                let _ =
                    close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
                let _ = close_screen_by_hash(&mut self.shell, npc_dialog_panel::GET_STRING_HASH);
            }
            npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST | npc_dialog_panel::SCRIPT_COUNTDOWN_CLOSE => {
                let choice = u8::from(token == npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST);
                let _ = world.sim.session.confirm_countdown_choice(choice);
                let _ = close_screen_by_hash(
                    &mut self.shell,
                    npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                );
                let _ =
                    close_screen_by_hash(&mut self.shell, npc_dialog_panel::COUNTDOWN_DIALOG_HASH);
            }
            world_huds::SCRIPT_INTERACTIVE_EXPAND | world_huds::SCRIPT_INTERACTIVE_UNEXPAND => {
                world.hud.interactive_bar_expanded = token == world_huds::SCRIPT_INTERACTIVE_EXPAND;
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH)
                {
                    world_huds::bind_legacy_interactive_bar_widgets(
                        screen,
                        world.hud.interactive_bar_expanded,
                    );
                    world_huds::sync_interactive_bar_battlefield_button(
                        screen,
                        world.parity.battlefield.is_battlefield_active(),
                        world.hud.interactive_bar_expanded,
                    );
                    let show_counter = world_huds::interactive_bar_show_counter(screen);
                    world_huds::sync_interactive_bar_life_energy(
                        screen,
                        world.sim.session.life_energy(),
                        world.hud.interactive_bar_expanded,
                        show_counter,
                    );
                }
            }
            world_huds::SCRIPT_INTERACTIVE_TRADE => {
                if let Some(ent) = selected_other_player(world) {
                    *social.trade_invite = Some(ent.dw_id);
                }
            }
            world_huds::SCRIPT_INTERACTIVE_PARTY => {
                if let Some(dw_id) = selected_other_player(world).map(|ent| ent.dw_id) {
                    let party_role = world.sim.session.party_view().role;
                    if let Some(req) = player_interact::party_action_for_target(party_role, dw_id) {
                        if !self.game_transport.is_connected() {
                            world.social.party_ui.status_banner = Some(party::format_party_error(
                                jx2_social::PartyActionError::Disconnected,
                            ));
                        } else {
                            match world.sim.session.request_party_action(req) {
                                Ok(_) => world.social.party_ui.status_banner = None,
                                Err(err) => {
                                    world.social.party_ui.status_banner =
                                        Some(party::format_party_error(err));
                                }
                            }
                        }
                    }
                }
            }
            world_huds::SCRIPT_INTERACTIVE_STALL => {
                if let Some(ent) = selected_other_player(world) {
                    *social.stall_inspect = Some(ent.dw_id);
                }
            }
            world_huds::SCRIPT_INTERACTIVE_WHISPER => {
                if let Some(name) = selected_other_player(world)
                    .map(|ent| ent.name.trim().to_owned())
                    .filter(|name| !name.is_empty())
                {
                    let _ = prefill_chat_input(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        now_ms,
                        &format!("/{name} "),
                    );
                }
            }
            stall::SCRIPT_STALL_VIEW_MESSAGE => {
                world.economy.stall_ui.status_banner =
                    Some("Stall messages: see chat log".to_owned());
                let _ = focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms);
            }
            stall::SCRIPT_STALL_LEFT_MESSAGE => {
                let seller_name = world
                    .sim
                    .session
                    .buyer_stall_view()
                    .seller_dw_id
                    .and_then(|dw_id| world.sim.session.sim.world.get_by_dw_id(dw_id))
                    .and_then(|key| world.sim.session.sim.world.get(key))
                    .map(|ent| ent.name.trim().to_owned())
                    .filter(|name| !name.is_empty());
                if let Some(name) = seller_name {
                    let _ = prefill_chat_input(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        now_ms,
                        &format!("/{name} "),
                    );
                } else {
                    let _ = focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms);
                }
            }
            world_huds::SCRIPT_ANTI_ENTHRALLMENT_CLICK => {
                let secs = world_huds::local_anti_addiction(&world.sim.session).value_lo;
                world
                    .sim
                    .session
                    .push_system_message(world_huds::anti_enthrallment_stage_message(secs));
            }
            world_huds::SCRIPT_INTERACTIVE_FOLLOW => {
                if let Some(dw_id) = selected_other_player(world).map(|ent| ent.dw_id) {
                    let _ = world.sim.session.start_follow_player(dw_id);
                }
            }
            ib_shop::SCRIPT_IB_LOCK_STORE => {
                open_storage_lock_modal(
                    &mut self.shell,
                    world,
                    self.pak_source.as_ref(),
                    self.audio.as_ref(),
                );
            }
            _ => {}
        }
    }
}
