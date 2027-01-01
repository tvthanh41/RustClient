use super::*;

impl ScreenHost {
    pub(super) fn input_pre_shell(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        fresh_escape: bool,
    ) -> Option<ShellResult> {
        if matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: true
            }
        ) || (self.world.is_some()
            && matches!(
                event,
                InputEvent::KeyDown {
                    code: KeyCode::Enter | KeyCode::NumpadEnter,
                    is_repeat: true
                }
            ))
        {
            return Some(ShellResult {
                consumed: true,
                ..ShellResult::default()
            });
        }

        if let InputEvent::MouseMove { logical, .. }
        | InputEvent::MouseDown { logical, .. }
        | InputEvent::MouseUp { logical, .. } = event
        {
            self.last_cursor = PointI::from(*logical);
        }

        if self.is_logo_splash_visible()
            && matches!(
                event,
                InputEvent::KeyDown {
                    is_repeat: false,
                    ..
                } | InputEvent::MouseDown { .. }
            )
        {
            return Some(self.dismiss_logo_splash());
        }

        if self.options.is_resolution_dropdown_open()
            && matches!(
                event,
                InputEvent::MouseDown {
                    button: MouseButton::Left,
                    ..
                }
            )
        {
            let handled = self
                .shell
                .screens()
                .iter()
                .find(|s| is_options_hash(s.hash))
                .is_some_and(|screen| {
                    self.options
                        .handle_resolution_dropdown_click(screen, self.last_cursor)
                });
            if handled {
                self.sync_options_widgets();
                return Some(ShellResult {
                    consumed: true,
                    redraw: true,
                    ..ShellResult::default()
                });
            }
        }

        if self.world.is_some()
            && self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
            && matches!(
                event,
                InputEvent::KeyDown {
                    code: KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape,
                    is_repeat: false
                }
            )
        {
            self.return_to_login_from_world();
            return Some(ShellResult {
                consumed: true,
                redraw: true,
                closed: Some(LEGACY_CONNECT_INFO_HASH),
                opened: self.shell.screens().last().map(|s| s.hash),
                ..ShellResult::default()
            });
        }

        let mut compose_progress_update = None;
        if let Some(world) = self.world.as_mut() {
            let in_guild = matches!(
                world.sim.session.guild_view(),
                jx2_social::GuildPanelView::MemberSummary { .. }
            );
            if !in_guild {
                world.social.guild_ui.initial_sync_sent = false;
            }
            guild::sync_guild_edit_visibility(
                &mut self.shell,
                in_guild,
                world.social.guild_ui.active_tab,
            );
            guild::sync_legacy_online_checkbox(&mut self.shell, world.social.guild_ui.online_only);
            let seller_view = world.sim.session.seller_stall_view();
            stall::sync_manage_banner_edit(
                &mut self.shell,
                &seller_view,
                &mut world.economy.stall_ui,
            );
            item_protection::sync_f4_protection_modal(
                &mut self.shell,
                &mut world.economy.protect_ui,
                &world.sim.session,
                skill_screen::local_player_dw_id(&world.sim.session),
            );
            {
                let open_ui_events = world.sim.session.drain_open_ui_events();
                let parity_s2c_events = world.sim.session.drain_parity_s2c_events();
                let sysmsg_events = world.sim.session.drain_system_message_events();
                let vfs = Self::resolve_world_vfs(
                    self.world_vfs_override.as_ref(),
                    self.world_bootstrap.as_ref(),
                );
                let mut parity_ctx = make_parity_ctx(
                    &mut self.shell,
                    &mut world.sim.session,
                    self.pak_source.as_ref(),
                    vfs,
                    self.audio.as_ref(),
                    self.last_cursor,
                    now_ms,
                );
                for event in open_ui_events {
                    let _ = world.parity.on_open_ui(event, &mut parity_ctx);
                    handle_offline_trade_open_ui_event(
                        event,
                        &mut world.economy.offline_trade_ui,
                        parity_ctx.shell,
                        parity_ctx.session,
                        parity_ctx.pak_source,
                        parity_ctx.audio,
                    );
                }
                for event in &parity_s2c_events {
                    if matches!(
                        event,
                        ParityS2cEvent::InteractiveRequest(_)
                            | ParityS2cEvent::InteractiveResponse(_)
                            | ParityS2cEvent::InteractiveCleanSync(_)
                            | ParityS2cEvent::InteractiveFlagSync(_)
                    ) {
                        tracing::trace!(?event, "interactive parity S2C event");
                    }
                    let _ = world.parity.on_parity_s2c(event, &mut parity_ctx);
                }
                for event in &sysmsg_events {
                    let _ = world.parity.on_system_message(event, &mut parity_ctx);
                }
                world.parity.tick(&mut parity_ctx, metrics);
            }
            compose_progress_update = world.parity.crafting.sync_compose_progress_snapshot();
        }
        self.apply_compose_progress_update(compose_progress_update);

        self.drain_and_apply_do_script_actions(now_ms);

        let modifiers = self.input.state().modifiers();
        if fresh_escape
            && !self.shell.has_focused_edit()
            && self.dismiss_world_transient_escape_state()
        {
            return Some(ShellResult {
                consumed: true,
                redraw: true,
                ..ShellResult::default()
            });
        }
        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) {
            if let Some(world) = self.world.as_mut() {
                world.viewport.left_world_move_held = false;
            }
        }
        if !self.shell.has_modal() {
            let selector_active = self.world.as_mut().and_then(|world| {
                let mode = world.social.skill_ui.selector.active?;
                if world
                    .social
                    .skill_ui
                    .selector
                    .layout_cells(&world.sim.session, self.shell.viewport())
                    .is_none()
                {
                    world.social.skill_ui.selector.active = None;
                    world.social.skill_ui.hovered_skill = None;
                    return None;
                }
                Some(mode)
            });
            if let Some(mode) = selector_active {
                match event {
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let viewport = self.shell.viewport();
                        let over_slot = is_over_skill_bar_slot(&self.shell, self.last_cursor);
                        if let Some(world) = self.world.as_mut() {
                            if let Some((skill_id, level)) = skill_screen::skill_tree_popup_skill_at(
                                &world.social.skill_ui.selector,
                                &world.sim.session,
                                viewport,
                                self.last_cursor,
                            ) {
                                match mode {
                                    skill_screen::SkillBarSelectorMode::Left => {
                                        let _ = world
                                            .sim
                                            .session
                                            .select_left_skill(skill_id, Some(level));
                                    }
                                    skill_screen::SkillBarSelectorMode::Right => {
                                        let _ = world
                                            .sim
                                            .session
                                            .select_right_skill(skill_id, Some(level));
                                    }
                                }
                                world.social.skill_ui.selector.active = None;
                                world.social.skill_ui.hovered_skill = None;
                                world.viewport.hovered_world_target = None;
                                return Some(ShellResult {
                                    consumed: true,
                                    redraw: true,
                                    ..ShellResult::default()
                                });
                            }
                            if !over_slot {
                                world.social.skill_ui.selector.active = None;
                                world.social.skill_ui.hovered_skill = None;
                                world.viewport.hovered_world_target = None;
                                return Some(ShellResult {
                                    consumed: true,
                                    redraw: true,
                                    ..ShellResult::default()
                                });
                            }
                        }
                    }
                    // Dismiss on MouseUp (legacy WM_RBUTTONUP 0x00703e50) so MouseUp doesn't leak into F4 bag item use.
                    InputEvent::MouseDown {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.viewport.hovered_world_target = None;
                        }
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    InputEvent::MouseUp {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.social.skill_ui.selector.active = None;
                            world.social.skill_ui.hovered_skill = None;
                            world.viewport.hovered_world_target = None;
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                    _ => {}
                }
            }
            if self
                .world
                .as_ref()
                .is_some_and(|world| world.social.skill_ui.level_picker.is_some())
            {
                match event {
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let hit = self.world.as_ref().and_then(|world| {
                            skill_screen::hit_level_picker_slot(
                                &self.shell,
                                &world.social.skill_ui,
                                self.last_cursor,
                            )
                            .map(|(slot_idx, _)| slot_idx)
                        });
                        if let Some(slot_idx) = hit {
                            if let Some(world) = self.world.as_mut() {
                                if let Some(screen) =
                                    self.shell.screens_mut().iter_mut().find(|s| {
                                        s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH
                                    })
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                                let f5_screen_id = self
                                    .shell
                                    .screens()
                                    .iter()
                                    .find(|s| skill_screen::is_f5_skills_hash(s.hash))
                                    .map(|s| s.id);
                                if let (Some(picker), Some(screen_id), Some(local_dw_id)) = (
                                    world.social.skill_ui.level_picker.take(),
                                    f5_screen_id,
                                    skill_screen::local_player_dw_id(&world.sim.session),
                                ) {
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.social.skill_ui,
                                    );
                                    world.social.skill_ui.pending_drag =
                                        Some(skill_screen::PendingSkillDrag {
                                            screen_id,
                                            local_dw_id,
                                            skill_id: picker.skill_id,
                                            chosen_level: slot_idx + 1,
                                            start: self.last_cursor,
                                            sticky: true,
                                        });
                                } else {
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.social.skill_ui,
                                    );
                                }
                            }
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                    }
                    InputEvent::MouseDown {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.viewport.hovered_world_target = None;
                        }
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    InputEvent::MouseUp {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            if let Some(picker) = world.social.skill_ui.level_picker {
                                if let Some((slot_idx, _)) = skill_screen::hit_level_picker_slot(
                                    &self.shell,
                                    &world.social.skill_ui,
                                    self.last_cursor,
                                ) {
                                    let _ = world
                                        .sim
                                        .session
                                        .select_right_skill(picker.skill_id, Some(slot_idx + 1));
                                }
                            }
                            let _ = close_skill_level_picker(
                                &mut self.shell,
                                &mut world.social.skill_ui,
                            );
                            world.viewport.hovered_world_target = None;
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                    _ => {}
                }
            }
            if let Some(world) = self.world.as_mut() {
                if world.social.skill_ui.pending_drag.is_some()
                    || world.social.skill_ui.pending_drag_right_cancel
                {
                    match event {
                        InputEvent::MouseDown {
                            button: MouseButton::Left,
                            ..
                        } if world
                            .social
                            .skill_ui
                            .pending_drag
                            .is_some_and(|pending| pending.sticky) =>
                        {
                            world.social.skill_ui.pending_drag_right_cancel = false;
                            if let Some(pending) = world.social.skill_ui.pending_drag.take() {
                                let _ = try_drop_pending_skill_drag(
                                    &self.shell,
                                    world,
                                    pending,
                                    self.last_cursor,
                                );
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.id == pending.screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                            }
                            world.viewport.hovered_world_target = None;
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        InputEvent::MouseUp {
                            button: MouseButton::Left,
                            ..
                        } if world.social.skill_ui.pending_drag.is_some() => {
                            if let Some(pending) = world.social.skill_ui.pending_drag.take() {
                                let dragged = (self.last_cursor.x - pending.start.x).abs()
                                    >= DRAG_THRESHOLD
                                    || (self.last_cursor.y - pending.start.y).abs()
                                        >= DRAG_THRESHOLD;
                                if dragged {
                                    let _ = try_drop_pending_skill_drag(
                                        &self.shell,
                                        world,
                                        pending,
                                        self.last_cursor,
                                    );
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.id == pending.screen_id)
                                    {
                                        screen.tree.cancel_drag_and_capture();
                                    }
                                } else if pending.sticky {
                                    world.social.skill_ui.pending_drag = Some(pending);
                                } else if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.id == pending.screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                            }
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        InputEvent::MouseDown {
                            button: MouseButton::Right,
                            ..
                        } if world.social.skill_ui.pending_drag.is_some() => {
                            let _ = clear_pending_skill_drag(
                                &mut self.shell,
                                &mut world.social.skill_ui,
                            );
                            world.social.skill_ui.pending_drag_right_cancel = true;
                            world.viewport.hovered_world_target = None;
                            world.viewport.left_world_move_held = false;
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        InputEvent::MouseUp {
                            button: MouseButton::Right,
                            ..
                        } if world.social.skill_ui.pending_drag_right_cancel
                            || world.social.skill_ui.pending_drag.is_some() =>
                        {
                            let _ = clear_pending_skill_drag(
                                &mut self.shell,
                                &mut world.social.skill_ui,
                            );
                            world.viewport.hovered_world_target = None;
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) && !self.shell.has_modal()
        {
            if let Some(world) = self.world.as_mut() {
                if world.sim.session.interactive_request_view().is_some() {
                    let viewport = self.shell.viewport();
                    let (panel, _, _, _) = interactive_prompt_rects(viewport);
                    let hit = hit_interactive_prompt(viewport, self.last_cursor);
                    match hit {
                        Some(InteractivePromptButton::Accept) => {
                            world.sim.session.reply_interactive_request(true);
                        }
                        Some(InteractivePromptButton::Decline) => {
                            world.sim.session.reply_interactive_request(false);
                        }
                        Some(InteractivePromptButton::Cancel) => {
                            world.sim.session.cancel_interactive_request();
                        }
                        None => {}
                    }
                    if hit.is_some() || panel.contains(self.last_cursor) {
                        world.viewport.hovered_world_target = None;
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                }
            }
            let menu_click = self.world.as_mut().and_then(|world| {
                world.social.player_menu.take().map(|menu| {
                    player_interact::hit_extended_player_social_menu(
                        &menu,
                        self.shell.viewport(),
                        self.last_cursor,
                    )
                })
            });
            if let Some(maybe_action) = menu_click {
                if let Some(world) = self.world.as_mut() {
                    world.viewport.hovered_world_target = None;
                }
                if let Some(action) = maybe_action {
                    use player_interact::ExtendedPlayerSocialAction as MenuAction;
                    match action {
                        MenuAction::Whisper(name) => {
                            let _ = prefill_chat_input(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                now_ms,
                                &format!("/{name} "),
                            );
                        }
                        MenuAction::InviteParty(req) => {
                            if let Some(world) = self.world.as_mut() {
                                if !self.game_transport.is_connected() {
                                    world.social.party_ui.status_banner =
                                        Some(party::format_party_error(
                                            jx2_social::PartyActionError::Disconnected,
                                        ));
                                } else {
                                    world.social.party_ui.status_banner = world
                                        .sim
                                        .session
                                        .request_party_action(req)
                                        .err()
                                        .map(party::format_party_error);
                                }
                            }
                        }
                        MenuAction::Trade(target_dw_id) => {
                            let trade_res = self.request_trade_with_target(target_dw_id);
                            if let Some(world) = self.world.as_mut() {
                                world.social.party_ui.status_banner =
                                    trade_res.err().map(trade::format_trade_error);
                            }
                        }
                        MenuAction::InspectStall(seller_dw_id) => {
                            let inspect_res = self.inspect_stalling_entity(seller_dw_id);
                            if let Some(world) = self.world.as_mut() {
                                world.social.party_ui.status_banner =
                                    inspect_res.err().map(stall::format_stall_error);
                            }
                        }
                        MenuAction::Follow(target_dw_id) => {
                            if let Some(world) = self.world.as_mut() {
                                let _ = world
                                    .sim
                                    .session
                                    .sim
                                    .world
                                    .select_entity_by_dw_id(target_dw_id);
                                world.social.party_ui.status_banner =
                                    Some(format!("Following target {target_dw_id} (selected)."));
                            }
                        }
                        MenuAction::AddFriend(_)
                        | MenuAction::ViewEquip(_)
                        | MenuAction::GuildInvite(_)
                        | MenuAction::Duel(_) => {
                            if let Some(world) = self.world.as_mut() {
                                if !self.game_transport.is_connected() {
                                    world.social.party_ui.status_banner =
                                        Some(party::format_party_error(
                                            jx2_social::PartyActionError::Disconnected,
                                        ));
                                } else {
                                    match player_interact::build_extended_player_social_packet(
                                        &action,
                                    ) {
                                        Ok(Some(pkt)) => {
                                            world.sim.session.queue_client_packet(pkt);
                                            world.social.party_ui.status_banner = None;
                                        }
                                        Ok(None) => world.social.party_ui.status_banner = None,
                                        Err(err) => {
                                            world.social.party_ui.status_banner =
                                                Some(format!("Friend error: {err:?}"));
                                        }
                                    }
                                }
                            }
                        }
                        MenuAction::Blacklist(name) => {
                            if let Some(world) = self.world.as_mut() {
                                match world.sim.session.prepare_friend_action(
                                    &jx2_social::FriendActionRequest::AddBlackList { name },
                                ) {
                                    Ok(_) => {
                                        world.social.party_ui.status_banner =
                                            world.sim.session.friend_view().last_notice;
                                    }
                                    Err(err) => {
                                        world.social.party_ui.status_banner =
                                            Some(format!("Friend error: {err:?}"));
                                    }
                                }
                            }
                        }
                        MenuAction::CopyName(name) => {
                            if let Some(world) = self.world.as_mut() {
                                world.social.party_ui.status_banner =
                                    Some(format!("Copied name: {name}"));
                            }
                        }
                        MenuAction::Cancel => {}
                    }
                }
                return Some(ShellResult {
                    consumed: true,
                    redraw: true,
                    ..ShellResult::default()
                });
            }
            if let Some(world) = self.world.as_mut() {
                if !world.social.chat_ui.action_menu_open {
                    if let Some(tab) = chat::hit_filter_tab(&self.shell, self.last_cursor, metrics)
                    {
                        world.viewport.hovered_world_target = None;
                        world.social.chat_ui.active_item_link_tooltip = None;
                        world.social.chat_ui.active_tab = tab;
                        world.social.chat_ui.scroll_offset = 0;
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                }
                if modifiers.control {
                    let linked_placed = if let Some((bx, by)) = f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.economy.controller.ext_bag_page(),
                    ) {
                        let room_id = world.economy.controller.primary_room();
                        world.sim.session.inventory().and_then(|inv| {
                            inv.room_view(room_id).and_then(|room| {
                                let idx =
                                    usize::from(by) * usize::from(room.width) + usize::from(bx);
                                room.cells.get(idx).and_then(|cell| (*cell).cloned())
                            })
                        })
                    } else if let Some(slot) = f3_equip_slot_at(&self.shell, self.last_cursor) {
                        world
                            .sim
                            .session
                            .equipment_view()
                            .and_then(|eq| eq.equipped(slot).cloned())
                    } else {
                        None
                    };
                    if let Some(placed) = linked_placed {
                        let key = placed.item.key;
                        let name = world
                            .sim
                            .session
                            .item_catalog()
                            .and_then(|cat| cat.get(key))
                            .map(|tpl| tpl.name().to_owned())
                            .unwrap_or_else(|| format!("#{}", placed.item.id));
                        let link = jx2_social::format_item_link(
                            u16::from(key.genre),
                            u16::from(key.detail),
                            key.particular,
                            &name,
                        );
                        world.viewport.hovered_world_target = None;
                        world.social.chat_ui.active_item_link_tooltip = None;
                        let _ = append_chat_input_link(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &link,
                        );
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                }
                if world.sim.session.merchant_shop_view().is_open
                    && world.economy.shop_ui.mode != shop::ShopMode::Buy
                {
                    if let Some((bx, by)) = f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.economy.controller.ext_bag_page(),
                    ) {
                        world.viewport.hovered_world_target = None;
                        let placed = world.sim.session.inventory().and_then(|inv| {
                            inv.room_view(ROOM_BAG).and_then(|room| {
                                let idx =
                                    usize::from(by) * usize::from(room.width) + usize::from(bx);
                                room.cells.get(idx).and_then(|cell| cell.as_ref().cloned())
                            })
                        });
                        if let Some(placed) = placed {
                            let name = world
                                .sim
                                .session
                                .item_catalog()
                                .and_then(|cat| cat.get(placed.item.key))
                                .map(|tpl| tpl.name().to_owned())
                                .unwrap_or_else(|| format!("#{}", placed.item.id));
                            match world.economy.shop_ui.mode {
                                shop::ShopMode::Sell => {
                                    let quote = world
                                        .sim
                                        .session
                                        .shop_sell_quote(placed.item.id)
                                        .unwrap_or(jx2_app::SellQuote {
                                            gross_copper: 0,
                                            tax_copper: 0,
                                            net_copper: 0,
                                            is_coin_override: false,
                                            sellable: false,
                                        });
                                    if !quote.sellable {
                                        world.economy.shop_ui.status_banner = Some(
                                            shop::format_shop_error(ShopError::ItemNotSellable),
                                        );
                                        return Some(ShellResult {
                                            consumed: true,
                                            redraw: true,
                                            ..ShellResult::default()
                                        });
                                    }
                                    world.economy.shop_ui.status_banner = None;
                                    world.economy.shop_ui.pending_sell =
                                        Some(shop::PendingShopSell {
                                            item_id: placed.item.id,
                                            name,
                                            stack_count: placed
                                                .item
                                                .quantity()
                                                .map_or(1, std::num::NonZeroU16::get),
                                            quote,
                                        });
                                    world.economy.shop_ui.modal_status_banner = None;
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        shop::LEGACY_SHOP_SELL_MODAL_HASH,
                                        shop::SHOP_SELL_MODAL_HASH,
                                        true,
                                    );
                                    let shop_view = world.sim.session.merchant_shop_view();
                                    shop::sync_legacy_shop_widgets(
                                        &mut self.shell,
                                        &shop_view,
                                        &mut world.economy.shop_ui,
                                    );
                                }
                                shop::ShopMode::Repair => {
                                    let quote = estimate_item_repair_price(
                                        &placed.item,
                                        world.sim.session.item_catalog(),
                                    );
                                    world.economy.shop_ui.pending_repair =
                                        Some(shop::PendingShopRepair {
                                            item_id: placed.item.id,
                                            name,
                                            room: ROOM_BAG,
                                            x: bx,
                                            y: by,
                                            mode: ShopRepairMode::Normal,
                                        });
                                    world.economy.shop_ui.pending_repair_cost_copper =
                                        quote.repairable.then_some(quote.cost_copper);
                                    world.economy.shop_ui.modal_status_banner = None;
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        shop::LEGACY_SHOP_REPAIR_MODAL_HASH,
                                        shop::SHOP_REPAIR_MODAL_HASH,
                                        true,
                                    );
                                    let shop_view = world.sim.session.merchant_shop_view();
                                    shop::sync_legacy_shop_widgets(
                                        &mut self.shell,
                                        &shop_view,
                                        &mut world.economy.shop_ui,
                                    );
                                }
                                shop::ShopMode::Identify => {
                                    if !self.game_transport.is_connected() {
                                        world.economy.shop_ui.status_banner =
                                            Some(shop::format_shop_error(ShopError::Disconnected));
                                    } else {
                                        world.economy.shop_ui.status_banner = None;
                                        world.sim.session.send_identify_item(C2sIdentifyItem {
                                            item_id: placed.item.id,
                                        });
                                    }
                                }
                                shop::ShopMode::Buy => {}
                            }
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                } else if !world.sim.session.storage_panel_view().is_open
                    && self
                        .shell
                        .screens()
                        .iter()
                        .any(|s| s.hash == trade::LEGACY_TRADE_PANEL_HASH)
                {
                    let trade_view = world.sim.session.trade_view();
                    if matches!(trade_view.stage, TradeStage::Active { .. })
                        && !trade_view.self_locked
                    {
                        if let Some((bx, by)) = f4_bag_cell_at_for_page(
                            &self.shell,
                            self.last_cursor,
                            world.economy.controller.ext_bag_page(),
                        ) {
                            world.viewport.hovered_world_target = None;
                            let res = if !self.game_transport.is_connected() {
                                Err(TradeError::Disconnected)
                            } else {
                                offer_specific_bag_cell_to_trade(&mut world.sim.session, bx, by)
                            };
                            match res {
                                Ok(()) => world.economy.trade_ui.status_banner = None,
                                Err(err) => {
                                    world.economy.trade_ui.status_banner =
                                        Some(trade::format_trade_error(err));
                                }
                            }
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                    }
                }
            }
        }
        if let InputEvent::MouseDown {
            button: button @ (MouseButton::Left | MouseButton::Right),
            logical,
        } = event
        {
            if !self.shell.has_modal() {
                let pointer = PointI::from(*logical);
                let hit_slot = visible_sys_msg_slot(&self.shell, pointer);
                if let (Some(slot), Some(world)) = (hit_slot, self.world.as_mut()) {
                    if let Some(entry) = world.sim.sys_msg_centre.dismiss_slot(slot) {
                        if let Some(s) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == world_huds::LEGACY_SYS_MSG_CENTRE_HASH)
                        {
                            world_huds::sync_sys_msg_centre_hud(s, &world.sim.sys_msg_centre);
                        }
                        let mut result = ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                        if *button == MouseButton::Left {
                            let mut open_if_closed = |host: &mut Self, legacy, fallback, target| {
                                if !host
                                    .shell
                                    .screens()
                                    .iter()
                                    .any(|s| s.hash == legacy || s.hash == fallback)
                                {
                                    host.apply_open_window_command(
                                        target,
                                        &[],
                                        &mut result,
                                        now_ms,
                                    );
                                }
                            };
                            match entry.category {
                                world_huds::SysMsgCategory::PartyInvite => {
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        party::LEGACY_PARTY_PANEL_HASH,
                                        party::PARTY_PANEL_HASH,
                                        false,
                                    );
                                    let party_view = world.sim.session.party_view();
                                    party::sync_legacy_party_widgets(&mut self.shell, &party_view);
                                }
                                world_huds::SysMsgCategory::TradeInvite => {
                                    world.economy.trade_ui.dismissed_screen_hash = None;
                                    sync_trade_panels_inner(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        world,
                                        self.game_transport.is_connected(),
                                    );
                                }
                                SysMsgCategory::LevelUp => {
                                    open_if_closed(
                                        self,
                                        LEGACY_F3_FRAME_HASH,
                                        F3_EQUIPMENT_HASH,
                                        "status",
                                    );
                                }
                                SysMsgCategory::QuestNotice => {
                                    open_if_closed(
                                        self,
                                        quest_log::LEGACY_F11_QUEST_FRAME_HASH,
                                        quest_log::F11_QUEST_LOG_HASH,
                                        "tasknote",
                                    );
                                }
                                SysMsgCategory::GuildNotice => {
                                    self.open_guild_panel_and_sync();
                                }
                                SysMsgCategory::FriendRequest => {
                                    open_if_closed(
                                        self,
                                        friends::LEGACY_CHAT_CENTRE_HASH,
                                        friends::FRIENDS_PANEL_HASH,
                                        "friend",
                                    );
                                }
                                SysMsgCategory::Other => {
                                    if !self
                                        .shell
                                        .screens()
                                        .iter()
                                        .any(|s| mail::MailUiState::is_own_screen_hash(s.hash))
                                    {
                                        self.apply_open_window_command(
                                            "mailbox",
                                            &[],
                                            &mut result,
                                            now_ms,
                                        );
                                    }
                                }
                            }
                        }
                        return Some(result);
                    }
                }
            }
        }
        if matches!(
            event,
            InputEvent::MouseUp {
                button: MouseButton::Right,
                ..
            }
        ) && !self.shell.has_modal()
        {
            if let Some(world) = self.world.as_ref() {
                if world.sim.session.merchant_shop_view().is_open
                    && world.economy.shop_ui.mode != shop::ShopMode::Buy
                    && f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.economy.controller.ext_bag_page(),
                    )
                    .is_some()
                {
                    return Some(ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    });
                }
            }
        }
        None
    }

    pub(super) fn input_snapshot(
        &mut self,
        event: &InputEvent,
        prev_cursor: PointI,
        fresh_escape: bool,
    ) -> InputSnapshot {
        let stack_effectively_empty = self.is_stack_effectively_empty();
        let had_modal = self.shell.has_modal();
        let had_focused_edit = self.shell.has_focused_edit();
        let chat_edit_was_focused = self.world.is_some() && is_chat_edit_focused(&self.shell);
        let chat_edit_was_composing = self.world.is_some() && is_chat_edit_composing(&self.shell);
        let lock_op_ext_was_open_with_preedit =
            self.world.is_some() && item_protection::has_active_lock_op_ext_preedit(&self.shell);
        let lock_op_ext_edit_ids = if self.world.is_some() {
            item_protection::lock_op_ext_modal_edit_ids(&self.shell)
        } else {
            [None; 3]
        };
        let protect_modal_was_open_with_preedit =
            self.world.is_some() && item_protection::has_active_modal_preedit(&self.shell);
        let protect_edit_ids = if self.world.is_some() {
            item_protection::protection_modal_edit_ids(&self.shell)
        } else {
            [None, None]
        };
        let get_string_was_open_with_preedit =
            self.world.is_some() && npc_dialog_panel::has_active_get_string_preedit(&self.shell);
        let get_string_edit_id = self
            .world
            .as_ref()
            .and_then(|_| npc_dialog_panel::get_string_edit_id(&self.shell).map(|(_, id)| id));
        let is_fresh_enter = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat: false
            }
        );
        InputSnapshot {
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
            prev_cursor,
            modifiers: self.input.state().modifiers(),
            lock_op_ext_edit_ids,
            protect_edit_ids,
            get_string_edit_id,
        }
    }

    pub(super) fn intercept_dialog_keys(
        &mut self,
        event: &InputEvent,
        metrics: &dyn TextMetrics,
        is_fresh_enter: bool,
    ) -> Option<ShellResult> {
        if let Some(world) = self.world.as_mut() {
            if !self.shell.has_modal() && !self.shell.has_focused_edit() {
                match world.sim.session.npc_dialog_view() {
                    Some(ActiveNpcDialogView::Say { selected_index, .. }) => match event {
                        InputEvent::KeyDown {
                            code: KeyCode::ArrowUp,
                            ..
                        } => {
                            let _ = world.sim.session.npc_dialog_move_selection(-1);
                            npc_dialog_panel::reveal_msg_sel_selection(
                                &self.shell,
                                &mut world.sim.session,
                                metrics,
                            );
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        InputEvent::KeyDown {
                            code: KeyCode::ArrowDown,
                            ..
                        } => {
                            let _ = world.sim.session.npc_dialog_move_selection(1);
                            npc_dialog_panel::reveal_msg_sel_selection(
                                &self.shell,
                                &mut world.sim.session,
                                metrics,
                            );
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        _ if is_fresh_enter => {
                            let _ = world.sim.session.npc_dialog_confirm_option(selected_index);
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::NPC_MSG_SEL_HASH,
                            );
                            return Some(ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            });
                        }
                        _ => {}
                    },
                    Some(ActiveNpcDialogView::Talk { .. }) if is_fresh_enter => {
                        if world.sim.session.npc_dialog_advance_talk() {
                            let dialog_view = world.sim.session.npc_dialog_view();
                            let input_view = world.sim.session.common_input_view().cloned();
                            npc_dialog_panel::sync_npc_dialog_widgets(
                                &mut self.shell,
                                dialog_view.as_ref(),
                                input_view.as_ref(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                            npc_dialog_panel::sync_talk_portrait_widget(
                                &mut self.shell,
                                world.sim.session.npc_dialog_talk_portrait_spr(),
                                world.sim.session.npc_dialog_talk_speaker_npc_id(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        } else {
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::NPC_TALK_INFO_HASH,
                            );
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                    _ => {}
                }
            }
        }
        if is_fresh_enter {
            if let Some(world) = self.world.as_mut() {
                let trade_view = world.sim.session.trade_view();
                if let Some(action) = trade::handle_trade_enter_key(
                    &self.shell,
                    &trade_view,
                    &mut world.economy.trade_ui,
                ) {
                    if !self.game_transport.is_connected() {
                        world.economy.trade_ui.status_banner =
                            Some(trade::format_trade_error(TradeError::Disconnected));
                    } else {
                        let action_res = match action {
                            trade::TradeAction::SetSilver(amount) => {
                                world.sim.session.trade_set_silver(amount).map(|_| ())
                            }
                            trade::TradeAction::SetHighYinpiao(amount) => {
                                world.sim.session.trade_set_high_yinpiao(amount).map(|_| ())
                            }
                            trade::TradeAction::SetLowYinpiao(amount) => {
                                world.sim.session.trade_set_low_yinpiao(amount).map(|_| ())
                            }
                            _ => Ok(()),
                        };
                        match action_res {
                            Ok(_) => world.economy.trade_ui.status_banner = None,
                            Err(err) => {
                                world.economy.trade_ui.status_banner =
                                    Some(trade::format_trade_error(err));
                            }
                        }
                    }
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
            }
        }
        None
    }

    pub(super) fn login_pre_shell(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        modifiers: jx2_app::input::Modifiers,
    ) -> Result<UiEvent, ShellResult> {
        if let Some(early_result) = self.handle_pre_game_keyboard_shortcut(event, now_ms) {
            return Err(early_result);
        }
        let Some(ui_event) = UiEvent::from_input_with_modifiers(event, self.last_cursor, modifiers)
        else {
            return Err(ShellResult::default());
        };
        if !self.shell.has_modal()
            && matches!(
                event,
                InputEvent::MouseDown {
                    button: MouseButton::Left,
                    ..
                }
            )
        {
            if let Some(login) = self.login.as_mut() {
                if login.screen.is_mini_keyboard_open() {
                    let viewport = self.shell.viewport();
                    let handled = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .rev()
                        .find(|s| is_login_hash(s.hash))
                        .is_some_and(|screen| {
                            login.screen.handle_mini_keyboard_click(
                                screen,
                                viewport,
                                self.last_cursor,
                            )
                        });
                    if handled {
                        return Err(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                }
            }
        }
        if !self.shell.has_modal() && matches!(event, InputEvent::MouseMove { .. }) {
            if let Some(login) = self.login.as_mut() {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .rev()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.update_hover(screen, self.last_cursor);
                }
            }
        }
        Ok(ui_event)
    }
}

fn quickbar_drop_col(shell: &DawnUiShell, cursor: PointI) -> Option<(bool, u8)> {
    if shell
        .screens()
        .iter()
        .any(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
    {
        let top_is_quickbar_or_none = shell
            .screens()
            .iter()
            .rev()
            .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())
            .is_none_or(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH);
        if top_is_quickbar_or_none {
            skill_screen::legacy_quickbar_slot_target_at(shell, cursor)
        } else {
            None
        }
    } else if !shell.is_input_consumed_at(cursor) {
        skill_screen::quickbar_slot_at(shell.viewport(), cursor).map(|col| (false, col))
    } else {
        None
    }
}

fn try_drop_pending_skill_drag(
    shell: &DawnUiShell,
    world: &mut WorldItems,
    pending: skill_screen::PendingSkillDrag,
    cursor: PointI,
) -> bool {
    if world.social.skill_ui.quickbar_locked
        || !shell.accepts_input(pending.screen_id)
        || shell.has_modal()
        || skill_screen::local_player_dw_id(&world.sim.session) != Some(pending.local_dw_id)
        || world
            .sim
            .session
            .effective_skill_level(pending.skill_id)
            .is_none()
    {
        return false;
    }
    let Some((is_subbar, col)) = quickbar_drop_col(shell, cursor) else {
        return false;
    };
    let target_page = if is_subbar {
        (world.social.skill_ui.quickbar_page + 1) % 3
    } else {
        world.social.skill_ui.quickbar_page
    };
    let _ = world.sim.session.assign_quickbar(
        target_page,
        col,
        4,
        pending.chosen_level,
        i32::from(pending.skill_id),
    );
    true
}
