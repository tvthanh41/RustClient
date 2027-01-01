use super::*;

impl ScreenHost {
    /// Drains queued `S2C 0x28/08` `DoScriptAction::OpenWindow` commands through `apply_script_commands`.
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §1 (`0x008fbba0`).
    pub(super) fn drain_and_apply_do_script_actions(&mut self, now_ms: u32) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let cmds: Vec<ScriptHostCommand> = world
            .sim
            .session
            .drain_do_script_actions()
            .into_iter()
            .filter_map(|action| match action {
                DoScriptAction::OpenWindow { target } => Some(ScriptHostCommand::OpenWindow {
                    target,
                    args: Vec::new(),
                }),
                _ => None,
            })
            .collect();
        if !cmds.is_empty() {
            let mut result = ShellResult::default();
            self.apply_script_commands(cmds, &mut result, now_ms);
        }
    }

    pub(super) fn dispatch_rich_text_link_script(
        &mut self,
        script: &str,
        result: &mut ShellResult,
        now_ms: u32,
    ) -> bool {
        let Some(cmd) = parse_rich_text_link_script(script) else {
            return false;
        };
        match cmd {
            RichTextLinkCommand::OpenTarget(target) => {
                self.apply_script_commands(
                    vec![ScriptHostCommand::OpenWindow {
                        target,
                        args: Vec::new(),
                    }],
                    result,
                    now_ms,
                );
            }
            RichTextLinkCommand::ActionPoint { npc_name, action } => {
                if let Some(world) = self.world.as_mut() {
                    let point = jx2_quest::QuestActionPoint {
                        npc_name,
                        action,
                        display_text: String::new(),
                    };
                    let _ = world.sim.session.navigate_to_quest_action_point(&point);
                }
            }
            RichTextLinkCommand::InspectItem {
                genre,
                detail,
                particular,
            } => {
                if let Some(world) = self.world.as_mut() {
                    let key = jx2_item::ItemKey {
                        genre,
                        detail,
                        particular,
                    };
                    if let Some(catalog) = world.sim.session.item_catalog() {
                        if let Some(template) = catalog.get(key) {
                            let lines =
                                jx2_ui::build_item_tooltip_lines(&jx2_ui::ItemTooltipInput {
                                    key,
                                    template: Some(template),
                                    instance: None,
                                    equipped: false,
                                    tables: None,
                                    item_catalog: Some(catalog),
                                    book_appendices: world.sim.session.book_appendix_catalog(),
                                    player: None,
                                    permission_ctx: None,
                                    skill_name: None,
                                    panel_price: None,
                                    book_affinity_bonus: None,
                                    enhance_catalog: world.sim.session.enhance_catalog(),
                                });
                            world.social.chat_ui.active_item_link_tooltip =
                                Some((self.last_cursor, lines));
                        }
                    }
                }
            }
        }
        result.consumed = true;
        result.redraw = true;
        true
    }

    pub(crate) fn apply_script_commands(
        &mut self,
        cmds: Vec<ScriptHostCommand>,
        result: &mut ShellResult,
        now_ms: u32,
    ) {
        for cmd in cmds {
            match cmd {
                ScriptHostCommand::OpenWindow { target, args } => {
                    self.apply_open_window_command(&target, &args, result, now_ms);
                }
                ScriptHostCommand::FocusCommandLine => {
                    if focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms) {
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::SwitchToggle { target, mode } => {
                    self.apply_switch_toggle_command(&target, mode, result, now_ms);
                }
                shortcut @ (ScriptHostCommand::ShortcutSkill(_)
                | ScriptHostCommand::DirectShortcutSkill(_)
                | ScriptHostCommand::ShortcutUseItem(_)
                | ScriptHostCommand::ShortcutUseItemByPage { .. }) => {
                    self.apply_shortcut_command(shortcut, result, now_ms)
                }
                ScriptHostCommand::TravelChatTab(delta) => {
                    if let Some(world) = self.world.as_mut() {
                        let tabs = ChatTabFilter::ALL;
                        let idx = tabs
                            .iter()
                            .position(|&tab| tab == world.social.chat_ui.active_tab)
                            .unwrap_or(0);
                        let next_idx = if delta == 0 {
                            (idx + 1) % tabs.len()
                        } else {
                            (idx + tabs.len() - 1) % tabs.len()
                        };
                        world.social.chat_ui.active_tab = tabs[next_idx];
                        world.social.chat_ui.scroll_offset = 0;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::TravelChannel(delta) => {
                    if let Some(world) = self.world.as_mut() {
                        let step = if delta == 0 { 1 } else { -1 };
                        if apply_chat_cycle(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            world,
                            step,
                            now_ms,
                        ) {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::ClearMessage => {
                    if let Some(world) = self.world.as_mut() {
                        world.social.chat_ui.status_banner = None;
                        world.social.chat_ui.scroll_offset = 0;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::ExitGame => {
                    self.disconnect_active_sessions();
                    self.exit_requested = true;
                }
                ScriptHostCommand::ExitToLogin => {
                    self.return_to_login_from_world();
                }
                ScriptHostCommand::PickNearest => {
                    if let Some(world) = self.world.as_mut() {
                        let _ = world.sim.session.request_pick_nearest_obj();
                    }
                }
                ScriptHostCommand::SocialAction { fn_name, target } => {
                    self.apply_social_action(&fn_name, target.as_deref(), result);
                }
                ScriptHostCommand::ZoomIn => {
                    if let Some(world) = self.world.as_mut() {
                        let prev_zoom = world.sim.camera.zoom;
                        world
                            .map
                            .map_runtime
                            .camera_controller_mut()
                            .zoom_in(&mut world.sim.camera, WORLD_CAMERA_ZOOM_STEP);
                        result.consumed = true;
                        if world.sim.camera.zoom != prev_zoom {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::ZoomOut => {
                    if let Some(world) = self.world.as_mut() {
                        let prev_zoom = world.sim.camera.zoom;
                        world
                            .map
                            .map_runtime
                            .camera_controller_mut()
                            .zoom_out(&mut world.sim.camera, WORLD_CAMERA_ZOOM_STEP);
                        result.consumed = true;
                        if world.sim.camera.zoom != prev_zoom {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::SayPhrase(idx) => {
                    let is_connected = self.game_transport.is_connected();
                    if let Some(world) = self.world.as_mut() {
                        if let Some(text) = world
                            .shortcut
                            .shortcuts
                            .registry()
                            .phrase(usize::from(idx))
                            .map(decode_shortcut_phrase)
                            .filter(|s| !s.trim().is_empty())
                            .map(std::borrow::Cow::into_owned)
                        {
                            let send_result = if !is_connected {
                                Err(ChatSendError::Disconnected)
                            } else {
                                let chat_view = world.sim.session.chat_view();
                                world
                                    .social
                                    .chat_ui
                                    .resolved_channel(&chat_view)
                                    .map(|c| c.channel_id)
                                    .ok_or(ChatSendError::ChannelNotSubscribed)
                                    .and_then(|channel_id| {
                                        world.sim.session.request_chat_send(
                                            &ChatSendRequest::Channel { channel_id, text },
                                            now_ms,
                                        )
                                    })
                            };
                            match send_result {
                                Ok(()) => world.social.chat_ui.status_banner = None,
                                Err(err) => {
                                    world.social.chat_ui.status_banner =
                                        Some(chat::ChatUiState::format_error(err));
                                }
                            }
                            result.redraw = true;
                        }
                    }
                }
                other @ (ScriptHostCommand::MoveTo { .. }
                | ScriptHostCommand::TurnTo(_)
                | ScriptHostCommand::SwitchScreen
                | ScriptHostCommand::SetFullWindow(_)
                | ScriptHostCommand::WeaponEffectActive
                | ScriptHostCommand::PrintScreen
                | ScriptHostCommand::HoldCursor
                | ScriptHostCommand::SwitchPrivateMsgMode
                | ScriptHostCommand::SayEmote { .. }
                | ScriptHostCommand::MouseAction(_)
                | ScriptHostCommand::Set3D(_)) => {
                    if let Some(world) = self.world.as_mut() {
                        let vfs = Self::resolve_world_vfs(
                            self.world_vfs_override.as_ref(),
                            self.world_bootstrap.as_ref(),
                        );
                        let mut ctx = make_parity_ctx(
                            &mut self.shell,
                            &mut world.sim.session,
                            self.pak_source.as_ref(),
                            vfs,
                            self.audio.as_ref(),
                            self.last_cursor,
                            now_ms,
                        );
                        if world.parity.dispatch_script_command(&other, &mut ctx) {
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            tracing::debug!(?other, "ignored ScriptHostCommand");
                        }
                    }
                }
            }
        }
        self.drain_shortcut_runtime_outputs();
    }

    pub(super) fn apply_open_window_command(
        &mut self,
        target: &str,
        args: &[String],
        result: &mut ShellResult,
        now_ms: u32,
    ) {
        match classify_open_target(target) {
            OpenTarget::System => {
                self.trigger_system_escape(result, true);
            }
            OpenTarget::Options => {
                self.open_options_modal(result);
            }
            OpenTarget::StatusF3 => {
                let f3_hash = self.active_hash(LEGACY_F3_FRAME_HASH, F3_EQUIPMENT_HASH);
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
                            if let Some(world) = self.world.as_mut() {
                                on_legacy_f3_opened(world, screen);
                            }
                        }
                    }
                }
            }
            OpenTarget::MasterPrentice => {
                let f3_hash = self.active_hash(LEGACY_F3_FRAME_HASH, F3_EQUIPMENT_HASH);
                if !self.shell.screens().iter().any(|s| s.hash == f3_hash)
                    && self.shell.open(f3_hash)
                {
                    result.opened = Some(f3_hash);
                }
                result.consumed = true;
                result.redraw = true;
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == f3_hash)
                {
                    if result.opened == Some(f3_hash) {
                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                    }
                    if f3_hash == LEGACY_F3_FRAME_HASH {
                        if let Some(world) = self.world.as_mut() {
                            sync_f3_secondary_tab_gating(world, Some(screen));
                            if !world.sim.session.is_master_prentice_enabled() {
                                world.sim.session.request_master_prentice_sync();
                                world
                                    .economy
                                    .controller
                                    .set_f3_master_prentice_enabled(Some(screen), true);
                            }
                            world.economy.controller.set_f3_tab(screen, 3);
                        }
                    }
                }
            }
            OpenTarget::ItemsF4 => {
                let f4_hash = self.active_hash(LEGACY_F4_INVENTORY_HASH, F4_INVENTORY_HASH);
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
                } else if result.closed == Some(LEGACY_F4_INVENTORY_HASH) {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                }
            }
            OpenTarget::SkillsF5 => {
                let f5_hash = self.active_hash(
                    skill_screen::LEGACY_F5_FRAME_HASH,
                    skill_screen::F5_SKILLS_HASH,
                );
                if let Some(world) = self.world.as_mut() {
                    sync_legacy_f5_route_layout(
                        &mut self.shell,
                        world,
                        self.legacy_f5_assets.as_ref(),
                        self.pak_source.as_ref(),
                    );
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
                        let _ =
                            close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                    } else if result.closed == Some(f5_hash) {
                        world.social.skill_ui.scroll_offset = 0;
                        world.social.skill_ui.learn_mode = false;
                        world.social.skill_ui.live_skill_page = 0;
                        let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                        );
                        world.social.skill_ui.info_target = None;
                        let _ =
                            close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                    }
                }
            }
            open_target @ (OpenTarget::LeftSkill | OpenTarget::RightSkill) => {
                let target_mode = if matches!(open_target, OpenTarget::LeftSkill) {
                    skill_screen::SkillBarSelectorMode::Left
                } else {
                    skill_screen::SkillBarSelectorMode::Right
                };
                let prev_active = self
                    .world
                    .as_ref()
                    .and_then(|world| world.social.skill_ui.selector.active);
                let mut next_selector = self.build_skill_tree_popup_selector(prev_active);
                if let Some(world) = self.world.as_mut() {
                    let has_candidates = skill_screen::SkillBarSelectorState::has_candidates(
                        &world.sim.session,
                        target_mode,
                    );
                    next_selector.active = if !has_candidates || prev_active == Some(target_mode) {
                        None
                    } else {
                        Some(target_mode)
                    };
                    world.social.skill_ui.selector = next_selector;
                    world.social.skill_ui.hovered_skill = None;
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            OpenTarget::TaskNoteF11 => {
                let quest_hash = self.active_hash(
                    quest_log::LEGACY_F11_QUEST_FRAME_HASH,
                    quest_log::F11_QUEST_LOG_HASH,
                );
                if let Some(world) = self.world.as_mut() {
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
                        world.social.quest_ui = quest_log::QuestLogUiState::default();
                        world
                            .social
                            .quest_ui
                            .ensure_selection(&world.sim.session.quest_log_view());
                    } else if result.closed == Some(quest_hash) {
                        world.social.quest_ui = quest_log::QuestLogUiState::default();
                    }
                }
            }
            OpenTarget::TeamParty => {
                let party_hash =
                    self.active_hash(party::LEGACY_PARTY_PANEL_HASH, party::PARTY_PANEL_HASH);
                if let Some(world) = self.world.as_mut() {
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
                    if result.opened == Some(party_hash) || result.closed == Some(party_hash) {
                        world.social.party_ui = party::PartyUiState::default();
                    }
                }
            }
            OpenTarget::GuildManager => self.toggle_guild_from_script(result),
            OpenTarget::WorldMap => self.toggle_world_map_from_script(result),
            OpenTarget::RegionalMap => self.toggle_regional_map_from_script(result),
            OpenTarget::NoopStub | OpenTarget::Unsupported => {
                tracing::debug!(target = %target, "ignored Open() target");
            }
            OpenTarget::Chat => {
                if focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms) {
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            OpenTarget::Stall => self.open_stall_from_script(result),
            OpenTarget::Trade => self.toggle_trade_from_script(result),
            OpenTarget::Storage => self.toggle_storage_from_script(result),
            OpenTarget::GmConsole => {
                let _ =
                    prefill_chat_input(&mut self.shell, self.pak_source.as_ref(), now_ms, "?gm ");
                result.consumed = true;
                result.redraw = true;
            }
            other => {
                if let Some(world) = self.world.as_mut() {
                    let vfs = Self::resolve_world_vfs(
                        self.world_vfs_override.as_ref(),
                        self.world_bootstrap.as_ref(),
                    );
                    let mut ctx = make_parity_ctx(
                        &mut self.shell,
                        &mut world.sim.session,
                        self.pak_source.as_ref(),
                        vfs,
                        self.audio.as_ref(),
                        self.last_cursor,
                        now_ms,
                    );
                    if world.parity.dispatch_open_target(other, target, &mut ctx) {
                        result.consumed = true;
                        result.redraw = true;
                    } else {
                        tracing::debug!(target = %target, "unhandled Open() target");
                    }
                    if other == OpenTarget::Help {
                        if let Some(first) = args.first() {
                            world.parity.help.apply_open_arg(first);
                        }
                    }
                }
            }
        }
    }

    fn apply_switch_toggle_command(
        &mut self,
        target: &str,
        mode: Option<i32>,
        result: &mut ShellResult,
        now_ms: u32,
    ) {
        if let Some(world) = self.world.as_mut() {
            let next_bool = |cur: bool| match mode {
                Some(0) => false,
                Some(1) => true,
                _ => !cur,
            };
            match classify_switch_target(target) {
                SwitchTarget::Pk => {
                    // Legacy 0x006416f8: 1-arg (None or -1) toggles local pk_mode 0 <-> 1 (!cur);
                    // 2-arg sends explicit mode via C2S 0x2b sub 0. See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md.
                    let next_mode = match mode {
                        None | Some(-1) => {
                            let cur = world
                                .sim
                                .session
                                .sim
                                .world
                                .local_pk_state()
                                .normal_pk_mode()
                                .unwrap_or(0);
                            u8::from(cur == 0)
                        }
                        Some(explicit) => (explicit as u8) & 0x0f,
                    };
                    world
                        .sim
                        .session
                        .send_pk_command(jx2_world::build_pk_mode_packet(next_mode, 0));
                    result.redraw = true;
                }
                SwitchTarget::Run => {
                    let session = &mut world.sim.session;
                    match mode {
                        Some(0) => {
                            let _ = session.set_run_mode_synced(false);
                        }
                        Some(1) => {
                            let _ = session.set_run_mode_synced(true);
                        }
                        _ => {
                            let _ = session.toggle_run_mode();
                        }
                    }
                    result.redraw = true;
                }
                SwitchTarget::Sit => {
                    match mode {
                        Some(0) => {
                            let _ = world.sim.session.set_sit_mode(false);
                        }
                        Some(1) => {
                            let _ = world.sim.session.set_sit_mode(true);
                        }
                        _ => {
                            let _ = world.sim.session.toggle_sit();
                        }
                    }
                    result.redraw = true;
                }
                SwitchTarget::Horse => {
                    match mode {
                        Some(0) => {
                            let _ = world.sim.session.set_mount_mode(false);
                        }
                        Some(1) => {
                            let _ = world.sim.session.set_mount_mode(true);
                        }
                        _ => {
                            let _ = world.sim.session.toggle_mount();
                        }
                    }
                    result.redraw = true;
                }
                SwitchTarget::TradeAutoReject => {
                    let next = next_bool(world.sim.session.trade_auto_reject());
                    world.sim.session.set_trade_auto_reject(next);
                    result.redraw = true;
                }
                SwitchTarget::ShowPlayerName => {
                    let o = &mut world.sim.session.sim.overhead_options;
                    o.show_player_name = next_bool(o.show_player_name);
                    result.redraw = true;
                }
                SwitchTarget::ShowPlayerLife => {
                    let o = &mut world.sim.session.sim.overhead_options;
                    o.show_player_life = next_bool(o.show_player_life);
                    result.redraw = true;
                }
                SwitchTarget::ShowPlayerMana => {
                    let o = &mut world.sim.session.sim.overhead_options;
                    o.show_player_mana = next_bool(o.show_player_mana);
                    result.redraw = true;
                }
                SwitchTarget::ShowPlayerNumber => {
                    let o = &mut world.sim.session.sim.overhead_options;
                    o.show_player_number = next_bool(o.show_player_number);
                    result.redraw = true;
                }
                SwitchTarget::SwitchAssist => {
                    world.hud.switch_assist = next_bool(world.hud.switch_assist);
                    result.redraw = true;
                }
                SwitchTarget::Combat => {
                    world.hud.combat_stance = next_bool(world.hud.combat_stance);
                    result.redraw = true;
                }
                other @ SwitchTarget::Unsupported => {
                    tracing::debug!(target = %target, "unsupported Switch() target");
                    let vfs = Self::resolve_world_vfs(
                        self.world_vfs_override.as_ref(),
                        self.world_bootstrap.as_ref(),
                    );
                    let mut ctx = make_parity_ctx(
                        &mut self.shell,
                        &mut world.sim.session,
                        self.pak_source.as_ref(),
                        vfs,
                        self.audio.as_ref(),
                        self.last_cursor,
                        now_ms,
                    );
                    let _ = world.parity.dispatch_switch_target(other, target, &mut ctx);
                }
            }
        }
    }

    fn apply_shortcut_command(
        &mut self,
        cmd: ScriptHostCommand,
        result: &mut ShellResult,
        now_ms: u32,
    ) {
        match cmd {
            ScriptHostCommand::ShortcutSkill(slot) => {
                if let Some(world) = self.world.as_mut() {
                    let outcome = world.sim.session.handle_combat_action(
                        CombatAction::ShortcutSkill(slot),
                        &world.sim.camera,
                        None,
                        None,
                    );
                    if push_cast_rejection_notice(world, outcome, now_ms) {
                        result.redraw = true;
                    }
                }
            }
            ScriptHostCommand::DirectShortcutSkill(slot) => {
                if let Some(world) = self.world.as_mut() {
                    let outcome = world.sim.session.handle_combat_action(
                        CombatAction::DirectShortcutSkill(slot),
                        &world.sim.camera,
                        None,
                        None,
                    );
                    if push_cast_rejection_notice(world, outcome, now_ms) {
                        result.redraw = true;
                    }
                }
            }
            ScriptHostCommand::ShortcutUseItem(slot) => {
                if let Some(world) = self.world.as_mut() {
                    if let Some(pending) = world.social.skill_ui.pending_drag.take() {
                        if !self.shell.has_modal()
                            && self.shell.accepts_input(pending.screen_id)
                            && skill_screen::local_player_dw_id(&world.sim.session)
                                == Some(pending.local_dw_id)
                            && world
                                .sim
                                .session
                                .effective_skill_level(pending.skill_id)
                                .is_some()
                            && slot < 8
                            && !world.social.skill_ui.quickbar_locked
                        {
                            let _ = world.sim.session.assign_quickbar(
                                world.social.skill_ui.quickbar_page,
                                slot,
                                4,
                                pending.chosen_level,
                                i32::from(pending.skill_id),
                            );
                        }
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.id == pending.screen_id)
                        {
                            screen.tree.cancel_drag_and_capture();
                        }
                        result.redraw = true;
                    } else {
                        let active_page = world.social.skill_ui.quickbar_page.saturating_add(1);
                        let outcome = world.sim.session.handle_combat_action(
                            CombatAction::ShortcutUseItemByPage {
                                slot,
                                page: active_page,
                            },
                            &world.sim.camera,
                            None,
                            None,
                        );
                        if should_play_quickbar_sfx(outcome) {
                            if let Some(audio) = self.audio.as_ref() {
                                audio.play_game_sfx(13);
                            }
                        }
                        if push_cast_rejection_notice(world, outcome, now_ms) {
                            result.redraw = true;
                        }
                    }
                }
            }
            ScriptHostCommand::ShortcutUseItemByPage { slot, page } => {
                if let Some(world) = self.world.as_mut() {
                    let outcome = world.sim.session.handle_combat_action(
                        CombatAction::ShortcutUseItemByPage { slot, page },
                        &world.sim.camera,
                        None,
                        None,
                    );
                    if should_play_quickbar_sfx(outcome) {
                        if let Some(audio) = self.audio.as_ref() {
                            audio.play_game_sfx(13);
                        }
                    }
                    if push_cast_rejection_notice(world, outcome, now_ms) {
                        result.redraw = true;
                    }
                }
            }
            _ => unreachable!("only shortcut commands are routed here"),
        }
    }

    pub(super) fn handle_parity_actions(&mut self, result: &mut ShellResult, now_ms: u32) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        if result.actions.is_empty() {
            return;
        }
        let actions = std::mem::take(&mut result.actions);
        let mut remaining_actions = Vec::with_capacity(actions.len());
        let mut handled_scripts = Vec::new();
        {
            let vfs = Self::resolve_world_vfs(
                self.world_vfs_override.as_ref(),
                self.world_bootstrap.as_ref(),
            );
            let mut ctx = make_parity_ctx(
                &mut self.shell,
                &mut world.sim.session,
                self.pak_source.as_ref(),
                vfs,
                self.audio.as_ref(),
                self.last_cursor,
                now_ms,
            );
            for action in actions {
                if world.parity.dispatch_ui_action(&action, &mut ctx) {
                    result.consumed = true;
                    result.redraw = true;
                    if let UiAction::RunScript(token) = action {
                        handled_scripts.push(token);
                    }
                } else {
                    remaining_actions.push(action);
                }
            }
        }
        result.actions = remaining_actions;
        if !handled_scripts.is_empty() {
            result.scripts.retain(|s| !handled_scripts.contains(s));
        }
    }

    fn apply_social_action(
        &mut self,
        fn_name: &str,
        target: Option<&str>,
        result: &mut ShellResult,
    ) {
        let connected = self.game_transport.is_connected();
        let target_dw_id = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            target.and_then(|name| {
                world
                    .sim
                    .session
                    .sim
                    .world
                    .active_entities()
                    .into_iter()
                    .find_map(|(_, ent)| {
                        (ent.kind == NpcKind::Player && ent.name.eq_ignore_ascii_case(name))
                            .then_some(ent.dw_id)
                    })
            })
        };

        if fn_name == "Trade" {
            if !connected {
                if let Some(world) = self.world.as_mut() {
                    world.economy.trade_ui.status_banner =
                        Some(trade::format_trade_error(TradeError::Disconnected));
                    result.redraw = true;
                }
                return;
            }
            if let Some(dw_id) = target_dw_id {
                let _ = self.request_trade_with_target(dw_id);
            } else if let Some(world) = self.world.as_mut() {
                world.economy.trade_ui.status_banner =
                    Some(trade::format_trade_error(TradeError::InvalidTarget));
            }
            result.redraw = true;
            return;
        }

        let Some(world) = self.world.as_mut() else {
            return;
        };
        let party_req = match fn_name {
            "CreateTeam" => Some(jx2_social::PartyActionRequest::CreateTeam),
            "InviteTeam" => target_dw_id
                .map(|target_dw_id| jx2_social::PartyActionRequest::InvitePlayer { target_dw_id }),
            "JoinTeam" => target_dw_id
                .map(|leader_dw_id| jx2_social::PartyActionRequest::ApplyJoin { leader_dw_id }),
            _ => {
                tracing::debug!(fn_name = %fn_name, ?target, "unsupported SocialAction");
                return;
            }
        };

        if !connected {
            world.social.party_ui.status_banner = Some(party::format_party_error(
                jx2_social::PartyActionError::Disconnected,
            ));
            result.redraw = true;
            return;
        }
        match party_req {
            Some(req) => match world.sim.session.request_party_action(req) {
                Ok(_) => world.social.party_ui.status_banner = None,
                Err(err) => {
                    world.social.party_ui.status_banner = Some(party::format_party_error(err));
                }
            },
            None => {
                world.social.party_ui.status_banner = Some(party::format_party_error(
                    jx2_social::PartyActionError::InvalidTarget,
                ));
            }
        }
        result.redraw = true;
    }
}
