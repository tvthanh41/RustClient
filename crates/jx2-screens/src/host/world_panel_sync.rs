use super::*;

impl ScreenHost {
    pub(super) fn tick_world_panel_and_hud_syncs(
        &mut self,
        now_ms: u32,
        dt_ms: u32,
        metrics: &dyn TextMetrics,
    ) {
        let trade_connected = self.game_transport.is_connected();
        let compose_progress_update = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            if world.social.player_menu.as_ref().is_some_and(|menu| {
                world
                    .sim
                    .session
                    .sim
                    .world
                    .get_by_dw_id(menu.target_dw_id)
                    .is_none()
            }) {
                world.social.player_menu = None;
            }
            sync_legacy_f5_route_layout(
                &mut self.shell,
                world,
                self.legacy_f5_assets.as_ref(),
                self.pak_source.as_ref(),
            );
            sync_skill_ui_panels_inner(&mut self.shell, self.pak_source.as_ref(), world);
            skill_screen::sync_legacy_f5_book_widgets(
                &mut self.shell,
                &world.sim.session,
                &mut world.social.skill_ui,
                Some(metrics),
            );
            if world
                .social
                .skill_ui
                .info_target
                .is_some_and(|(owner_dw_id, _)| {
                    skill_screen::local_player_dw_id(&world.sim.session) != Some(owner_dw_id)
                })
            {
                let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                world.social.skill_ui.info_target = None;
            }
            sync_trade_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
                trade_connected,
            );
            sync_stall_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_storage_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_shop_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_equip_shop_panel_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_offline_trade_panel_inner(&mut self.shell, world);
            sync_npc_dialog_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
                now_ms,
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
            let compose_progress_update = world.parity.crafting.sync_compose_progress_snapshot();
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.viewport.left_world_move_held = false;
                world.viewport.hovered_world_target = None;
                if self.shell.has_modal() {
                    world.social.skill_ui.hovered_skill = None;
                }
            } else if let Some(hover) = world.viewport.hovered_world_target {
                let stale = match hover {
                    WorldHoverTarget::Entity(dw_id) => world
                        .sim
                        .session
                        .sim
                        .world
                        .get_by_dw_id(dw_id)
                        .is_none_or(|key| {
                            world.sim.session.sim.world.get(key).is_none_or(|ent| {
                                matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse)
                            }) || !matches!(
                                world.sim.session.sim.world.evaluate_visibility(key),
                                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
                            )
                        }),
                    WorldHoverTarget::GroundObject(obj_id) => world
                        .sim
                        .session
                        .sim
                        .world
                        .ground_objects
                        .get(obj_id)
                        .is_none(),
                };
                if stale {
                    world.viewport.hovered_world_target = None;
                }
            }
            let _ = try_reissue_left_hold_move(
                &self.shell,
                world,
                self.last_cursor,
                ScreenCoord::new(self.last_cursor.x as f32, self.last_cursor.y as f32),
                now_ms,
            );
            let in_guild = world.sim.session.is_in_guild();
            if !in_guild {
                world.social.guild_ui.initial_sync_sent = false;
            }
            if self
                .shell
                .screens()
                .iter()
                .any(|s| guild::is_guild_panel_hash(s.hash))
            {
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
            if self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == party::LEGACY_PARTY_PANEL_HASH)
            {
                let party_view = world.sim.session.party_view();
                party::sync_legacy_party_widgets(&mut self.shell, &party_view);
            }
            let shichen_names = self.shichen_names.get_or_insert_with(|| {
                self.pak_source
                    .as_ref()
                    .and_then(|source| {
                        source.borrow().archives().iter().find_map(|pak| {
                            pak.read_file_by_hash(crate::minimap::LEGACY_TIME_SETTING_INI_HASH)
                                .ok()
                        })
                    })
                    .map(|bytes| crate::minimap::parse_shichen_names(&bytes))
                    .unwrap_or_else(crate::minimap::default_shichen_names)
            });
            let map_name = world
                .map
                .map_runtime
                .active_map_entry()
                .map(|entry| entry.name_utf8.as_str())
                .unwrap_or("");
            let player_mps = local_player_mps(&world.sim.session);
            let flag_mps = world
                .map
                .world_map
                .last_dest_mps(world.sim.session.sim.world.subworld.subworld_id)
                .or_else(|| {
                    world
                        .map
                        .minimap_ctrl
                        .flag_mps
                        .map(|(x, y)| WorldMpsCoord::new_2d(x, y))
                });
            let shichen_idx = match world.sim.session.server_frame() {
                Some(frame) => ((frame / 12_000) % 12) as usize,
                None => ((world.sim.sim_elapsed_ms / 120_000) % 12) as usize,
            };
            let shichen = shichen_names[shichen_idx].as_str();
            let realm_name = self
                .login
                .as_ref()
                .and_then(|login| login.screen.selected_realm())
                .map(|realm| realm.name.as_str());
            let gather_progress = world.sim.session.gather_progress();
            for screen in self.shell.screens_mut() {
                if screen.hash == crate::minimap::LEGACY_MINIMAP_HASH {
                    crate::minimap::sync_minimap_widgets(
                        screen,
                        map_name,
                        player_mps,
                        flag_mps,
                        Some(shichen),
                    );
                    crate::minimap::sync_minimap_control_chrome(
                        screen,
                        &world.map.minimap_ctrl,
                        flag_mps.is_some(),
                    );
                } else if screen.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
                    crate::minimap::sync_minimap_widgets(
                        screen, map_name, player_mps, flag_mps, None,
                    );
                    crate::minimap::sync_minimap_control_chrome(
                        screen,
                        &world.map.minimap_ctrl,
                        flag_mps.is_some(),
                    );
                } else if screen.hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
                    crate::world_map::sync_world_map_search_widgets(
                        screen,
                        &world.map.world_map_search,
                        &world.map.search_catalog,
                    );
                } else if screen.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH {
                    let role_blink_on = ((world.sim.sim_elapsed_ms / 250) % 2) == 1;
                    role_status_hud::sync_role_status_hud(
                        screen,
                        &world.sim.session,
                        role_blink_on,
                    );
                    role_status_hud::sync_role_status_bar_text_visibility(
                        screen,
                        world.hud.role_status_show_bar_text,
                    );
                } else if screen.hash == quest_log::LEGACY_F11_QUEST_FRAME_HASH {
                    let can_view = world.sim.session.acceptable_quests_view();
                    quest_log::sync_task_can_widgets(
                        screen,
                        &can_view,
                        world.social.quest_ui.show_acceptable_tab,
                    );
                } else if screen.hash == world_huds::LEGACY_SYSTEM_STATUS_HASH {
                    world_huds::sync_system_status_hud(screen, realm_name);
                } else if screen.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH {
                    if let Some(root) = screen.tree.widget_mut(screen.root) {
                        root.flags
                            .set(WidgetFlags::HIDDEN, gather_progress.is_none());
                    }
                } else if screen.hash == world_huds::LEGACY_ANTI_ENTHRALLMENT_HASH {
                    world_huds::sync_anti_enthrallment_hud(screen, &world.sim.session);
                } else if screen.hash == world_huds::LEGACY_EQUIP_REPAIR_ALERT_HASH {
                    world_huds::sync_equip_repair_alert_hud(screen, &world.sim.session);
                } else if screen.hash == world_huds::LEGACY_CARRY_ALERT_HASH {
                    world_huds::sync_carry_alert_hud(screen, &world.sim.session);
                } else if screen.hash == world_huds::LEGACY_COMPOSE_PROGRESS_HASH {
                    let view = world
                        .hud
                        .compose_progress
                        .as_ref()
                        .map(|(c, m, l)| (*c, *m, l.as_str()));
                    world_huds::sync_compose_progress_hud(screen, view);
                } else if screen.hash == world_huds::LEGACY_NOTICE_FUNC_ZONE_HASH {
                    let map_id = world.sim.session.sim.world.subworld.subworld_id;
                    world_huds::sync_notice_func_zone_hud(screen, map_id);
                } else if screen.hash == world_huds::LEGACY_NEWS_MESSAGE_HASH {
                    world_huds::sync_news_message_hud(
                        screen,
                        world.sim.session.news_marquee_view().as_ref(),
                    );
                } else if screen.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH {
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
            sync_role_button_sprite(&mut self.shell, world);
            if world.preview.f3_preview.target.is_some() {
                world.preview.f3_preview.advance((dt_ms as f32) / 1000.0);
            }
            if world.preview.f3_pet_preview.target.is_some() {
                world
                    .preview
                    .f3_pet_preview
                    .advance((dt_ms as f32) / 1000.0);
            }
            if world.preview.ib_preview.target.is_some() {
                world.preview.ib_preview.advance((dt_ms as f32) / 1000.0);
            }
            for entry in &mut world.preview.dynamic_views {
                entry.state.advance((dt_ms as f32) / 1000.0);
            }
            let _ = world.chat_view_arc();
            compose_progress_update
        };
        self.drain_and_apply_do_script_actions(now_ms);
        self.sync_legacy_party_hud_visibility();
        self.sync_f3_preview_state();
        self.sync_ib_preview_and_generic_3d_views();
        self.sync_sys_msg_centre(now_ms);
        self.apply_compose_progress_update(compose_progress_update);
    }

    fn sync_sys_msg_centre(&mut self, now_ms: u32) {
        let (party_inv, trade_inv, mail_badge, banked_levels) = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            world.sim.sys_msg_centre.expire(now_ms);
            let p = world
                .sim
                .session
                .party_view()
                .pending_invites
                .first()
                .map(|i| (i.dw_id, i.name.clone()));
            let t = match world.sim.session.trade_view().stage {
                TradeStage::InvitePrompt {
                    requester_dw_id,
                    requester_name,
                } => Some((requester_dw_id, requester_name)),
                _ => None,
            };
            let mail_view = world.sim.session.mail_view();
            let mail_badge =
                (mail_view.new_mail_announced || mail_view.unread_count > 0).then(|| {
                    let preview = if mail_view.unread_count > 0 {
                        format!("New mail ({} unread)", mail_view.unread_count)
                    } else {
                        mail_view
                            .last_notice
                            .clone()
                            .unwrap_or_else(|| "New mail arrived".to_owned())
                    };
                    (mail_view.epoch.max(1), preview)
                });
            world.sim.sys_msg_centre.retain_live_source(
                SysMsgCategory::PartyInvite,
                p.as_ref().map(|(id, _)| u64::from(*id)),
            );
            world.sim.sys_msg_centre.retain_live_source(
                SysMsgCategory::TradeInvite,
                t.as_ref().map(|(id, _)| u64::from(*id)),
            );
            world.sim.sys_msg_centre.retain_live_source(
                world_huds::SysMsgCategory::Other,
                mail_badge.as_ref().map(|(k, _)| *k),
            );
            let banked_levels = role_status_hud::compute_banked_exp_progress(&world.sim.session).0;
            world.sim.sys_msg_centre.retain_live_source(
                SysMsgCategory::LevelUp,
                (banked_levels > 0).then_some(u64::from(banked_levels)),
            );
            (p, t, mail_badge, banked_levels)
        };
        if let Some((id, name)) = party_inv {
            self.push_sys_msg(
                SysMsgCategory::PartyInvite,
                u64::from(id),
                format!("Party invite: {name}"),
                now_ms,
            );
        }
        if let Some((id, name)) = trade_inv {
            self.push_sys_msg(
                SysMsgCategory::TradeInvite,
                u64::from(id),
                format!("Trade invite: {name}"),
                now_ms,
            );
        }
        if let Some((key, preview)) = mail_badge {
            self.push_sys_msg(world_huds::SysMsgCategory::Other, key, preview, now_ms);
        }
        if banked_levels > 0 {
            self.push_sys_msg(
                SysMsgCategory::LevelUp,
                u64::from(banked_levels),
                format!("Level up available ({banked_levels})"),
                now_ms,
            );
        }
        // TODO(FEAT-15-50-05): FriendRequest incoming queue requires S2C 0x3e producer (not yet in FriendListStore).
        if let (Some(w), Some(s)) = (
            self.world.as_ref(),
            self.shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH),
        ) {
            sync_sys_msg_centre_hud(s, &w.sim.sys_msg_centre);
        }
    }

    pub(super) fn sync_legacy_party_hud_visibility(&mut self) {
        let Some(world) = self.world.as_ref() else {
            return;
        };
        let has_members = world
            .sim
            .session
            .has_party_hud_members(skill_screen::local_player_dw_id(&world.sim.session));
        let hide_party_hud = should_hide_party_hud(&self.shell, &world.parity, has_members);
        if let Some(hud) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == party::LEGACY_PARTY_HUD_HASH)
        {
            if let Some(root) = hud.tree.widget_mut(hud.root) {
                root.flags.set(WidgetFlags::HIDDEN, hide_party_hud);
            }
        }
    }
}

fn sync_skill_ui_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
) {
    let Some(cmd) = world.sim.session.take_pending_skill_ui_sync() else {
        return;
    };
    let f5_hash = if shell
        .loader()
        .by_hash(skill_screen::LEGACY_F5_FRAME_HASH)
        .is_some()
    {
        skill_screen::LEGACY_F5_FRAME_HASH
    } else {
        skill_screen::F5_SKILLS_HASH
    };
    match cmd {
        jx2_app::PendingSkillUiCommand::Close => {
            let _ = close_screen_by_hash(shell, skill_screen::LEGACY_F5_FRAME_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::F5_SKILLS_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::F5_INFO_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
            world.social.skill_ui.learn_mode = false;
            world.social.skill_ui.scroll_offset = 0;
            world.social.skill_ui.live_skill_page = 0;
            world.social.skill_ui.book_scroll_offset = [0, 0];
            world.social.skill_ui.hovered_book_appendix = None;
            world.social.skill_ui.info_target = None;
            let _ = clear_pending_skill_drag(shell, &mut world.social.skill_ui);
            let _ = close_skill_level_picker(shell, &mut world.social.skill_ui);
        }
        jx2_app::PendingSkillUiCommand::Open { learn_mode } => {
            let was_open = shell.screens().iter().any(|s| s.hash == f5_hash);
            if shell.open(f5_hash) {
                if !was_open {
                    if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f5_hash)
                    {
                        bind_legacy_world_screen(screen, pak_source);
                        skill_screen::set_f5_tab(&mut world.social.skill_ui, screen, 0);
                    }
                    world.social.skill_ui.scroll_offset = 0;
                    world.social.skill_ui.live_skill_page = 0;
                    world.social.skill_ui.book_scroll_offset = [0, 0];
                    world.social.skill_ui.hovered_book_appendix = None;
                } else if let Some(screen) =
                    shell.screens_mut().iter_mut().find(|s| s.hash == f5_hash)
                {
                    skill_screen::set_f5_tab(&mut world.social.skill_ui, screen, 0);
                }
                world.social.skill_ui.learn_mode = learn_mode;
                if learn_mode {
                    let _ = clear_pending_skill_drag(shell, &mut world.social.skill_ui);
                    let _ = close_skill_level_picker(shell, &mut world.social.skill_ui);
                }
            }
        }
    }
}

pub(super) fn sync_trade_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
    is_connected: bool,
) {
    if is_connected {
        world.economy.trade_ui.dismissed_screen_hash = None;
    }
    let view = world.sim.session.trade_view();
    let has_invite = shell
        .screens()
        .iter()
        .any(|s| trade::is_trade_invite_hash(s.hash));
    let has_panel = shell
        .screens()
        .iter()
        .any(|s| trade::is_trade_panel_hash(s.hash));
    let preferred_invite_hash = if shell
        .loader()
        .by_hash(trade::LEGACY_TRADE_INVITE_HASH)
        .is_some()
    {
        trade::LEGACY_TRADE_INVITE_HASH
    } else {
        trade::TRADE_INVITE_HASH
    };
    let preferred_panel_hash = if shell
        .loader()
        .by_hash(trade::LEGACY_TRADE_PANEL_HASH)
        .is_some()
    {
        trade::LEGACY_TRADE_PANEL_HASH
    } else {
        trade::TRADE_PANEL_HASH
    };
    match view.stage {
        TradeStage::InvitePrompt { .. } => {
            if has_panel {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_PANEL_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_PANEL_HASH);
            }
            if world
                .economy
                .trade_ui
                .dismissed_screen_hash
                .is_some_and(trade::is_trade_panel_hash)
            {
                world.economy.trade_ui.dismissed_screen_hash = None;
            }
            if !has_invite
                && !world
                    .economy
                    .trade_ui
                    .dismissed_screen_hash
                    .is_some_and(trade::is_trade_invite_hash)
            {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    preferred_invite_hash,
                    trade::TRADE_INVITE_HASH,
                    false,
                );
            }
        }
        TradeStage::Active { .. } => {
            if has_invite {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_INVITE_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_INVITE_HASH);
            }
            if world
                .economy
                .trade_ui
                .dismissed_screen_hash
                .is_some_and(trade::is_trade_invite_hash)
            {
                world.economy.trade_ui.dismissed_screen_hash = None;
            }
            if !has_panel
                && !world
                    .economy
                    .trade_ui
                    .dismissed_screen_hash
                    .is_some_and(trade::is_trade_panel_hash)
            {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    preferred_panel_hash,
                    trade::TRADE_PANEL_HASH,
                    false,
                );
            }
            world.economy.trade_ui.sync_from_view(&view);
        }
        TradeStage::Idle | TradeStage::InviteSent { .. } => {
            if has_invite {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_INVITE_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_INVITE_HASH);
            }
            if has_panel {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_PANEL_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_PANEL_HASH);
            }
            if has_invite || has_panel || world.economy.trade_ui.dismissed_screen_hash.is_some() {
                world.economy.trade_ui = trade::TradeUiState::default();
            }
        }
    }
    let self_name = world
        .sim
        .session
        .sim
        .world
        .local_player
        .and_then(|key| world.sim.session.sim.world.get(key))
        .map(|entity| entity.name.as_str())
        .unwrap_or("");
    for screen in shell.screens_mut() {
        if screen.hash == trade::LEGACY_TRADE_PANEL_HASH
            || screen.hash == trade::LEGACY_TRADE_INVITE_HASH
        {
            trade::sync_legacy_trade_widgets(screen, &view, &mut world.economy.trade_ui, self_name);
        }
    }
}

fn sync_stall_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let seller_view = world.sim.session.seller_stall_view();
    if seller_view.stage == SellerStallStage::Stalling
        && shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_price_modal_hash(s.hash))
    {
        let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
        let _ = close_screen_by_hash(shell, stall::STALL_PRICE_MODAL_HASH);
        world.economy.stall_ui.mark_price_target_item_id = None;
        world.economy.stall_ui.mark_price_draft_copper = 0;
        world.economy.stall_ui.price_modal_edits_synced = None;
    }
    stall::sync_manage_banner_edit(shell, &seller_view, &mut world.economy.stall_ui);

    let buyer_view = world.sim.session.buyer_stall_view();
    let has_buy_panel = shell
        .screens()
        .iter()
        .any(|s| stall::is_stall_buy_hash(s.hash));
    let has_buy_confirm = shell
        .screens()
        .iter()
        .any(|s| stall::is_stall_buy_confirm_hash(s.hash));

    match buyer_view.stage {
        BuyerStallStage::Browsing { .. } | BuyerStallStage::Buying { .. } => {
            if !has_buy_panel {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    stall::LEGACY_STALL_BUY_PANEL_HASH,
                    stall::STALL_BUY_PANEL_HASH,
                    false,
                );
            }
        }
        BuyerStallStage::Idle => {
            if has_buy_confirm {
                let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                let _ = close_screen_by_hash(shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                world.economy.stall_ui.buy_confirm_item_id = None;
                world.economy.stall_ui.buy_confirm_price_copper = 0;
            }
            if has_buy_panel {
                let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_BUY_PANEL_HASH);
                let _ = close_screen_by_hash(shell, stall::STALL_BUY_PANEL_HASH);
            }
        }
        BuyerStallStage::Fetching { .. } => {}
    }
    stall::sync_legacy_stall_widgets(
        shell,
        &seller_view,
        &buyer_view,
        &mut world.economy.stall_ui,
    );
}

fn sync_storage_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let view = world.sim.session.storage_panel_view();
    if view.is_open && !world.economy.storage_ui.prev_is_open {
        if let Some(audio) = audio {
            audio.play_game_sfx(11);
        }
        if !shell.screens().iter().any(|s| is_f4_primary_hash(s.hash)) {
            let f4_hash = if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                LEGACY_F4_INVENTORY_HASH
            } else {
                F4_INVENTORY_HASH
            };
            if shell.open(f4_hash) {
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f4_hash) {
                    bind_legacy_f4_widgets(screen);
                }
            }
        }
        if !shell
            .screens()
            .iter()
            .any(|s| storage::is_storage_panel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                None,
                storage::LEGACY_STORAGE_PANEL_HASH,
                storage::STORAGE_PANEL_HASH,
                false,
            );
        }
    } else if !view.is_open && world.economy.storage_ui.prev_is_open {
        if let Some(audio) = audio {
            audio.play_game_sfx(12);
        }
        close_all_storage_modals(shell);
        let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_PANEL_HASH);
        let _ = close_screen_by_hash(shell, storage::STORAGE_PANEL_HASH);
        world.economy.storage_ui.reset_closed();
    }
    world.economy.storage_ui.prev_is_open = view.is_open;
    storage::sync_legacy_storage_widgets(shell, &view);
}

fn sync_shop_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let any_shop_screen_open = shell.screens().iter().any(|s| {
        shop::is_shop_panel_hash(s.hash)
            || shop::is_shop_buy_modal_hash(s.hash)
            || shop::is_shop_sell_modal_hash(s.hash)
            || shop::is_shop_repair_modal_hash(s.hash)
    });
    if !world.sim.session.is_merchant_shop_open()
        && !world.economy.shop_ui.prev_is_open
        && !any_shop_screen_open
    {
        return;
    }
    let view = world.sim.session.merchant_shop_view();
    let shop_key = view.is_open.then_some((view.shop_id, view.price_rate));
    if view.is_open && !world.economy.shop_ui.prev_is_open {
        if !shell.screens().iter().any(|s| is_f4_primary_hash(s.hash)) {
            let f4_hash = if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                LEGACY_F4_INVENTORY_HASH
            } else {
                F4_INVENTORY_HASH
            };
            if shell.open(f4_hash) {
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f4_hash) {
                    bind_legacy_f4_widgets(screen);
                }
            }
        }
        if !shell
            .screens()
            .iter()
            .any(|s| shop::is_shop_panel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                shop::LEGACY_SHOP_PANEL_HASH,
                shop::SHOP_PANEL_HASH,
                false,
            );
        }
    } else if view.is_open && world.economy.shop_ui.prev_shop_key != shop_key {
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_BUY_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_BUY_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_SELL_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_SELL_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_REPAIR_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_REPAIR_MODAL_HASH);
        world.economy.shop_ui.clear_modals();
        world.economy.shop_ui.status_banner = None;
    } else if !view.is_open && world.economy.shop_ui.prev_is_open {
        close_shop_with_f4(shell, world);
    }
    world.economy.shop_ui.prev_is_open = view.is_open;
    world.economy.shop_ui.prev_shop_key = shop_key;
    shop::sync_legacy_shop_widgets(shell, &view, &mut world.economy.shop_ui);
}

fn sync_equip_shop_panel_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let any_equip_shop_screen_open = shell
        .screens()
        .iter()
        .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash));
    if !world.sim.session.is_equip_shop_open()
        && !world.economy.equip_shop_ui.prev_is_open
        && !any_equip_shop_screen_open
    {
        return;
    }
    let view = world.sim.session.equip_shop_view();
    let shop_key = view.is_open.then_some(view.shop_id);
    if view.is_open && !world.economy.equip_shop_ui.prev_is_open {
        world.economy.equip_shop_ui.reset_selection();
        if !shell
            .screens()
            .iter()
            .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                equip_shop_panel::LEGACY_EQUIP_SHOP_HASH,
                equip_shop_panel::EQUIP_SHOP_PANEL_HASH,
                false,
            );
        }
    } else if view.is_open && world.economy.equip_shop_ui.prev_shop_id != shop_key {
        world.economy.equip_shop_ui.reset_selection();
    } else if !view.is_open && world.economy.equip_shop_ui.prev_is_open {
        let _ = close_screen_by_hash(shell, equip_shop_panel::LEGACY_EQUIP_SHOP_HASH);
        let _ = close_screen_by_hash(shell, equip_shop_panel::EQUIP_SHOP_PANEL_HASH);
        world.economy.equip_shop_ui.reset_selection();
    }
    world.economy.equip_shop_ui.prev_is_open = view.is_open;
    world.economy.equip_shop_ui.prev_shop_id = shop_key;
    equip_shop_panel::sync_equip_shop_widgets(shell, &view, &mut world.economy.equip_shop_ui);
}

fn sync_offline_trade_panel_inner(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let any_offline_trade_screen_open = shell
        .screens()
        .iter()
        .any(|s| offline_trade_panel::is_offline_trade_hash(s.hash));
    if !any_offline_trade_screen_open {
        return;
    }
    let view = world.sim.session.offline_trade_view();
    offline_trade_panel::sync_offline_trade_widgets(
        shell,
        &view,
        &mut world.economy.offline_trade_ui,
    );
}

fn local_player_role_button_body_type(session: &GameSession) -> Option<u8> {
    let key = session.sim.world.local_player?;
    let entity = session.sim.world.get(key)?;
    // GameSession::local_player_identity omits the player's figure.
    Some(
        match jx2_world::select_player_body(entity.figure, entity.sex).body_type {
            jx2_render::CharacterBodyType::StandardMale => 0,
            jx2_render::CharacterBodyType::MuscularMale => 1,
            jx2_render::CharacterBodyType::SexyFemale => 2,
            jx2_render::CharacterBodyType::PetiteFemale => 3,
        },
    )
}

pub(super) fn sync_role_button_sprite(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let Some(body_type) = local_player_role_button_body_type(&world.sim.session) else {
        return;
    };
    if world.preview.last_role_button_body_type == Some(body_type) {
        return;
    }
    let sprite_path = world
        .preview
        .role_resource
        .role_button_sprite_path(body_type);
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
    {
        if chat::apply_role_button_sprite(screen, sprite_path) {
            world.preview.last_role_button_body_type = Some(body_type);
        }
    }
}

fn sync_npc_dialog_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
    now_ms: u32,
) {
    let dialog_view = world.sim.session.npc_dialog_view();
    let input_view = world.sim.session.common_input_view().cloned();

    if matches!(dialog_view, Some(ActiveNpcDialogView::Say { .. })) {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_TALK_INFO_HASH);
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_npc_msg_sel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                npc_dialog_panel::NPC_MSG_SEL_HASH,
                false,
            );
        } else {
            npc_dialog_panel::ensure_msg_sel_topmost(shell);
        }
    } else if matches!(dialog_view, Some(ActiveNpcDialogView::Talk { .. })) {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_MSG_SEL_HASH);
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_npc_talk_info_hash(s.hash))
        {
            let preferred_talk_hash = if shell
                .loader()
                .by_hash(npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH)
                .is_some()
            {
                npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH
            } else {
                npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH
            };
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                preferred_talk_hash,
                npc_dialog_panel::NPC_TALK_INFO_HASH,
                false,
            );
        }
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_TALK_INFO_HASH);
    }

    if let Some(view) = input_view.as_ref() {
        let was_open = shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_get_string_hash(s.hash));
        let opened = if !was_open {
            open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_GET_STRING_HASH,
                npc_dialog_panel::GET_STRING_HASH,
                true,
            )
            .is_some()
        } else {
            false
        };
        let prompt_changed = opened || world.sim.last_common_input_prompt.as_ref() != Some(view);
        if prompt_changed {
            if let Some((idx, id)) = npc_dialog_panel::get_string_edit_id(shell) {
                let max_len = npc_dialog_panel::get_string_max_len(view);
                let screen = &mut shell.screens_mut()[idx];
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props
                        .insert("MaxLen", RawValue::text(max_len.to_string()));
                }
                screen.clear_edit(id);
                let _ = screen.focus_edit(id, now_ms);
            }
        }
        world.sim.last_common_input_prompt = Some(view.clone());
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::GET_STRING_HASH);
        world.sim.last_common_input_prompt = None;
    }

    let countdown_view = world.sim.session.countdown_dialog_view().cloned();
    if countdown_view.is_some() {
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                false,
            );
        }
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::COUNTDOWN_DIALOG_HASH);
    }
    npc_dialog_panel::sync_countdown_dialog_widgets(
        shell,
        countdown_view.as_ref(),
        world.sim.session.countdown_dialog_remaining_ms(),
    );
    npc_dialog_panel::sync_npc_dialog_widgets(
        shell,
        dialog_view.as_ref(),
        input_view.as_ref(),
        |hash| sprite_exists_in_pak(pak_source, hash),
    );
    npc_dialog_panel::sync_talk_portrait_widget(
        shell,
        world.sim.session.npc_dialog_talk_portrait_spr(),
        world.sim.session.npc_dialog_talk_speaker_npc_id(),
        |hash| sprite_exists_in_pak(pak_source, hash),
    );
}
