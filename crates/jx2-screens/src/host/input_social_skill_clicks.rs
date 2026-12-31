use super::*;

impl ScreenHost {
    pub(super) fn handle_map_and_skill_clicks(
        &mut self,
        before: &InputSnapshot,
        click: &LeftClick,
        result: &mut ShellResult,
    ) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let InputSnapshot {
            had_modal,
            had_focused_edit,
            ..
        } = *before;
        let LeftClick {
            pointer,
            over_map_button,
            ..
        } = *click;
        if over_map_button
            && !result.consumed
            && !had_modal
            && !had_focused_edit
            && !self.shell.has_modal()
            && !self.shell.has_focused_edit()
            && !self.shell.is_input_consumed_at(pointer)
        {
            world.map.world_map.toggle();
            world.viewport.hovered_world_target = None;
            result.consumed = true;
            result.redraw = true;
            return true;
        }
        if let Some(local_dw_id) = skill_screen::local_player_dw_id(&world.sim.session) {
            if let Some((f5_screen_id, skill_id)) = skill_screen::hit_f5_learn(
                &self.shell,
                &world.sim.session,
                self.last_cursor,
                world.social.skill_ui.scroll_offset,
                world.social.skill_ui.learn_mode,
                world.social.skill_ui.active_tab,
            ) {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|screen| screen.id == f5_screen_id)
                {
                    screen.tree.cancel_drag_and_capture();
                }
                world.viewport.hovered_world_target = None;
                let _ = world.sim.session.request_learn_skill(skill_id);
                result.consumed = true;
                result.redraw = true;
                return true;
            }
            if let Some((f5_screen_id, skill_id)) = skill_screen::hit_f5_info(
                &self.shell,
                &world.sim.session,
                self.last_cursor,
                world.social.skill_ui.scroll_offset,
                world.social.skill_ui.active_tab,
            ) {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|screen| screen.id == f5_screen_id)
                {
                    screen.tree.cancel_drag_and_capture();
                }
                if self.shell.open_full(skill_screen::F5_INFO_HASH, true, true) {
                    world.viewport.hovered_world_target = None;
                    world.social.skill_ui.hovered_skill = None;
                    world.social.skill_ui.info_target = Some((local_dw_id, skill_id));
                    result.opened = Some(skill_screen::F5_INFO_HASH);
                    result.consumed = true;
                    result.redraw = true;
                    return true;
                }
            }
            if let Some(hit) = skill_screen::hit_legacy_f5_active_skill(
                &self.shell,
                &world.sim.session,
                self.last_cursor,
                world.social.skill_ui.learn_mode,
                world.social.skill_ui.active_tab,
            ) {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|screen| screen.id == hit.screen_id)
                {
                    screen.tree.cancel_drag_and_capture();
                }
                if hit.skill_id == 20 {
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                    world.social.skill_ui.pending_drag = Some(skill_screen::PendingSkillDrag {
                        screen_id: hit.screen_id,
                        local_dw_id,
                        skill_id: 20,
                        chosen_level: hit.learned_level,
                        start: self.last_cursor,
                        sticky: true,
                    });
                } else {
                    let max_level = hit.learned_level.min(20);
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                    world.social.skill_ui.selector.active = None;
                    if self
                        .shell
                        .loader()
                        .by_hash(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
                        .is_none()
                    {
                        if let Some(doc) = self
                            .legacy_f5_assets
                            .as_ref()
                            .and_then(|a| a.select_skill_level.as_ref())
                        {
                            self.shell.loader_mut().upsert(doc.clone());
                        }
                    }
                    if self
                        .shell
                        .open(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
                    {
                        world.social.skill_ui.level_picker =
                            Some(skill_screen::SkillLevelPickerState {
                                skill_id: hit.skill_id,
                                max_level,
                            });
                        if let Some(picker_screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
                        {
                            let pak_source = self.pak_source.as_ref();
                            skill_screen::bind_legacy_select_skill_level_widgets(
                                picker_screen,
                                max_level,
                                |hash| sprite_exists_in_pak(pak_source, hash),
                            );
                        }
                    } else {
                        world.social.skill_ui.pending_drag = Some(skill_screen::PendingSkillDrag {
                            screen_id: hit.screen_id,
                            local_dw_id,
                            skill_id: hit.skill_id,
                            chosen_level: hit.learned_level,
                            start: self.last_cursor,
                            sticky: true,
                        });
                    }
                }
                result.consumed = true;
                result.redraw = true;
            } else if let Some((screen_id, skill_id)) = skill_screen::hit_f5_skill_row(
                &self.shell,
                &world.sim.session,
                self.last_cursor,
                world.social.skill_ui.scroll_offset,
                world.social.skill_ui.learn_mode,
            ) {
                world.social.skill_ui.pending_drag = Some(skill_screen::PendingSkillDrag {
                    screen_id,
                    local_dw_id,
                    skill_id,
                    chosen_level: 0,
                    start: self.last_cursor,
                    sticky: false,
                });
                result.consumed = true;
            } else if world.social.skill_ui.level_picker.is_some() {
                let _ = self
                    .shell
                    .open(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH);
            }
        }
        false
    }

    pub(super) fn input_social_skill_clicks(
        &mut self,
        result: &mut ShellResult,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        modifiers: jx2_app::input::Modifiers,
    ) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let quest_view = world.sim.session.quest_log_view();
        let (quest_row_hit, quest_detail_hit) = if world.social.quest_ui.show_acceptable_tab {
            (None, None)
        } else {
            (
                quest_log::hit_quest_row(
                    &self.shell,
                    &quest_view,
                    self.last_cursor,
                    world.social.quest_ui.scroll_offset,
                ),
                quest_log::hit_quest_detail_action(
                    &self.shell,
                    &quest_view,
                    &world.social.quest_ui,
                    self.last_cursor,
                    metrics,
                ),
            )
        };
        if let Some(selected) = quest_row_hit {
            if world.social.quest_ui.selected != Some(selected) {
                world.social.quest_ui.selected = Some(selected);
                world.social.quest_ui.reset_detail_scroll();
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some((quest_screen_id, action)) = quest_detail_hit {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|screen| screen.id == quest_screen_id)
            {
                screen.tree.cancel_drag_and_capture();
            }
            match action {
                quest_log::QuestDetailAction::NavigateActionPoint(point) => {
                    let _ = world.sim.session.navigate_to_quest_action_point(&point);
                    result.consumed = true;
                    result.redraw = true;
                }
                quest_log::QuestDetailAction::OpenCancelModal(task_id) => {
                    if !self.shell.has_modal()
                        && self.shell.open_modal(quest_log::LEGACY_TASK_CANCEL_HASH)
                    {
                        let quest_title = quest_view
                            .entries
                            .iter()
                            .find(|e| {
                                e.family == jx2_quest::QuestFamily::GTask
                                    && (e.quest_id & 0x3ff) as u16 == task_id
                            })
                            .map(|e| e.title.as_str());
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .rev()
                            .find(|s| s.hash == quest_log::LEGACY_TASK_CANCEL_HASH)
                        {
                            let pak_source = self.pak_source.as_ref();
                            quest_log::bind_legacy_task_cancel_widgets(
                                screen,
                                quest_title,
                                |hash| sprite_exists_in_pak(pak_source, hash),
                            );
                        }
                        world.social.quest_ui.pending_cancel_task_id = Some(task_id);
                        world.social.skill_ui.hovered_skill = None;
                        result.opened = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
            }
        } else {
            let chat_view = world.sim.session.chat_view();
            let chat_msg_hit = chat::hit_chat_message_interaction(
                &self.shell,
                &chat_view,
                &world.social.chat_ui,
                self.last_cursor,
                metrics,
            )
            .filter(|hit| {
                matches!(hit, chat::ChatLogHit::ItemLink { .. })
                    || (modifiers.control && matches!(hit, chat::ChatLogHit::Sender(_)))
            });
            if let Some(action) = chat::handle_face_selector_click(
                &self.shell,
                self.last_cursor,
                world.sim.session.emote_catalog(),
                &mut world.social.chat_ui,
            )
            .or_else(|| {
                chat::handle_gesture_popup_click(
                    &self.shell,
                    self.last_cursor,
                    world.sim.session.emote_catalog(),
                    &mut world.social.chat_ui,
                )
            }) {
                apply_chat_button_action(
                    &mut self.shell,
                    self.pak_source.as_ref(),
                    world,
                    now_ms,
                    action,
                    result,
                );
            } else if let Some(channel_id) =
                chat::hit_channel_tab(&self.shell, &chat_view, self.last_cursor, metrics)
            {
                world.social.chat_ui.active_channel_id = Some(channel_id);
                world.social.chat_ui.cycle_whisper_index = None;
                clear_untouched_cycled_whisper_prefix(&mut self.shell, &mut world.social.chat_ui);
                world.social.chat_ui.status_banner = None;
                result.consumed = true;
                result.redraw = true;
            } else if let Some(hit) = chat_msg_hit {
                match hit {
                    chat::ChatLogHit::ItemLink {
                        genre,
                        detail,
                        particular,
                    } => {
                        if let (Ok(g), Ok(d)) = (u8::try_from(genre), u8::try_from(detail)) {
                            let key = jx2_item::ItemKey {
                                genre: g,
                                detail: d,
                                particular,
                            };
                            if let Some(catalog) = world.sim.session.item_catalog() {
                                if let Some(tpl) = catalog.get(key) {
                                    let lines = jx2_ui::build_item_tooltip_lines(
                                        &jx2_ui::ItemTooltipInput {
                                            key,
                                            template: Some(tpl),
                                            instance: None,
                                            equipped: false,
                                            tables: None,
                                            item_catalog: Some(catalog),
                                            book_appendices: world
                                                .sim
                                                .session
                                                .book_appendix_catalog(),
                                            player: None,
                                            permission_ctx: None,
                                            skill_name: None,
                                            panel_price: None,
                                            book_affinity_bonus: None,
                                            enhance_catalog: world.sim.session.enhance_catalog(),
                                        },
                                    );
                                    world.social.chat_ui.active_item_link_tooltip =
                                        Some((self.last_cursor, lines));
                                }
                            }
                        }
                        result.consumed = true;
                        result.redraw = true;
                    }
                    chat::ChatLogHit::Sender(sender) => {
                        if prefill_chat_input(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &format!("/{sender} "),
                        ) {
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
            } else {
                return false;
            }
        }
        true
    }

    pub(super) fn handle_party_clicks(
        &mut self,
        result: &mut ShellResult,
        pending: &mut PendingInput,
    ) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if chat::hit_guild_toggle_chip(&self.shell, self.last_cursor) {
            let _ =
                toggle_guild_panel_inner(&mut self.shell, self.pak_source.as_ref(), world, result);
            if result.opened.is_some_and(guild::is_guild_panel_hash) {
                maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
            }
        } else {
            let party_view = world.sim.session.party_view();
            if let Some(outcome) = party::handle_party_click(
                &self.shell,
                &party_view,
                self.last_cursor,
                &mut world.social.party_ui,
            ) {
                match outcome {
                    party::PartyClickOutcome::Consumed => {}
                    party::PartyClickOutcome::Action(req) => {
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
                    party::PartyClickOutcome::InviteTrade(target_dw_id) => {
                        pending.trade_invite = Some(target_dw_id);
                    }
                    party::PartyClickOutcome::InspectStall(target_dw_id) => {
                        pending.stall_inspect = Some(target_dw_id);
                    }
                }
                result.consumed = true;
                result.redraw = true;
            } else {
                return false;
            }
        }
        true
    }

    pub(super) fn handle_guild_clicks(&mut self, result: &mut ShellResult, now_ms: u32) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if let Some((sub_id, outcome)) = guild::handle_tong_subscreen_click(
            &self.shell,
            self.last_cursor,
            &mut world.social.guild_ui,
        ) {
            self.shell.close(sub_id);
            match outcome {
                guild::GuildClickOutcome::Consumed => {}
                guild::GuildClickOutcome::Action(req) => {
                    if let Err(err) = world
                        .sim
                        .session
                        .request_guild_action_at(req, u64::from(now_ms))
                    {
                        world.social.guild_ui.status_banner = Some(guild::format_guild_error(err));
                    }
                }
                guild::GuildClickOutcome::WhisperMember(_) => {}
            }
            result.consumed = true;
            result.redraw = true;
        } else {
            let guild_view = world.sim.session.guild_view();
            if let Some(outcome) = guild::handle_guild_click(
                &self.shell,
                &guild_view,
                self.last_cursor,
                &mut world.social.guild_ui,
            ) {
                match outcome {
                    guild::GuildClickOutcome::Consumed => {
                        let in_guild =
                            matches!(guild_view, jx2_social::GuildPanelView::MemberSummary { .. });
                        guild::sync_guild_edit_visibility(
                            &mut self.shell,
                            in_guild,
                            world.social.guild_ui.active_tab,
                        );
                        guild::sync_legacy_online_checkbox(
                            &mut self.shell,
                            world.social.guild_ui.online_only,
                        );
                    }
                    guild::GuildClickOutcome::WhisperMember(name) => {
                        let _ = prefill_chat_input(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &format!("/{name} "),
                        );
                    }
                    guild::GuildClickOutcome::Action(req) => {
                        if let jx2_social::GuildActionRequest::Unsupported { .. } = req {
                            if let Err(err) = world
                                .sim
                                .session
                                .request_guild_action_at(req, u64::from(now_ms))
                            {
                                world.social.guild_ui.status_banner =
                                    Some(guild::format_guild_error(err));
                            }
                        } else if !self.game_transport.is_connected() {
                            world.social.guild_ui.status_banner = Some(guild::format_guild_error(
                                jx2_social::GuildActionError::Disconnected,
                            ));
                        } else {
                            let is_leave =
                                matches!(req, jx2_social::GuildActionRequest::LeaveGuild);
                            let clear_kind = match &req {
                                jx2_social::GuildActionRequest::KickMember { .. } => Some(0u8),
                                jx2_social::GuildActionRequest::UpdateRule { .. } => Some(1u8),
                                jx2_social::GuildActionRequest::PostNotice { .. } => Some(2u8),
                                _ => None,
                            };
                            match world
                                .sim
                                .session
                                .request_guild_action_at(req, u64::from(now_ms))
                            {
                                Ok(_) => {
                                    world.social.guild_ui.status_banner = None;
                                    if is_leave {
                                        world.social.guild_ui.initial_sync_sent = false;
                                    }
                                    if let Some(kind) = clear_kind {
                                        if let Some(screen) = self
                                            .shell
                                            .screens_mut()
                                            .iter_mut()
                                            .find(|s| guild::is_guild_panel_hash(s.hash))
                                        {
                                            let widget_name = match kind {
                                                0 => guild::guild_kick_input_name(screen.hash),
                                                1 => guild::guild_rule_input_name(screen.hash),
                                                _ => guild::guild_notice_input_name(screen.hash),
                                            };
                                            if let Some(id) = screen.tree.find(widget_name) {
                                                screen.clear_edit(id);
                                            }
                                        }
                                    }
                                }
                                Err(err) => {
                                    world.social.guild_ui.status_banner =
                                        Some(guild::format_guild_error(err));
                                }
                            }
                        }
                    }
                }
                result.consumed = true;
                result.redraw = true;
            } else {
                return false;
            }
        }
        true
    }
}
