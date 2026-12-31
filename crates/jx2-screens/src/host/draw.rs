use super::*;

struct WorldOverlayViews {
    buyer_stall_view: Option<jx2_app::BuyerStallView>,
    quest_view: Option<jx2_quest::QuestLogView>,
    quest_can_view: Option<jx2_quest::QuestTaskCanView>,
    chat_view: Arc<jx2_social::ChatPanelView>,
    local_dw_id: Option<u32>,
    hide_party_hud: bool,
    party_hud_members: Option<Vec<jx2_social::PartyMemberView>>,
    party_view: Option<jx2_social::PartyPanelView>,
}

impl ScreenHost {
    pub fn draw_list(&self, now_ms: u32, metrics: &dyn TextMetrics) -> DrawList {
        if let Some(world) = self.world.as_ref() {
            let mut list = DrawList::default();
            let views = self.draw_pre_shell_world_overlays(world, &mut list);
            list.extend(self.draw_per_screen_world_overlay(world, &views, now_ms, metrics));
            self.draw_post_shell_world_overlays(world, &views, now_ms, metrics, &mut list);
            list
        } else if let Some(login) = self.login.as_ref() {
            let viewport = self.shell.viewport();
            self.shell
                .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                    if is_role_select_hash(screen.hash) {
                        login.role_select.draw_overlay(screen, part, viewport);
                    } else if is_create_role_hash(screen.hash) {
                        login
                            .role_select
                            .draw_create_overlay(screen, part, viewport);
                    } else {
                        self.draw_common_screen_overlay(screen, part, viewport);
                    }
                })
        } else {
            let viewport = self.shell.viewport();
            self.shell
                .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                    self.draw_common_screen_overlay(screen, part, viewport);
                })
        }
    }

    fn draw_pre_shell_world_overlays(
        &self,
        world: &WorldItems,
        list: &mut DrawList,
    ) -> WorldOverlayViews {
        let viewport = self.shell.viewport();
        let has_legacy_minimap = has_legacy_minimap_ui(&self.shell);
        draw_world_overhead_overlays(list, world, viewport);
        if !has_legacy_minimap {
            list.extend(crate::minimap::draw_minimap(&world.sim.session, viewport));
        }
        let has_legacy_quickbar = self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH);
        if !has_legacy_quickbar {
            list.extend(skill_screen::draw_quickbar_hud(
                viewport,
                &world.sim.session,
            ));
        }
        if self
            .shell
            .loader()
            .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            .is_none()
        {
            list.extend(world.map.world_map.draw(&world.sim.session, viewport));
        }
        if !has_legacy_minimap {
            crate::minimap::append_map_button(
                list,
                &world.sim.session,
                viewport,
                world.map.world_map.is_open(),
            );
        }
        list.extend(stall::draw_stall_notice_hud(
            viewport,
            world.sim.session.buyer_stall_idle_notice(),
        ));
        let buyer_stall_view = self
            .shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_buy_hash(s.hash))
            .then(|| world.sim.session.buyer_stall_view());
        let quest_view = self
            .shell
            .screens()
            .iter()
            .any(|s| quest_log::is_quest_log_hash(s.hash))
            .then(|| world.sim.session.quest_log_view());
        let quest_can_view = quest_view
            .is_some()
            .then(|| world.sim.session.acceptable_quests_view());
        let chat_view = world.chat_view_arc();
        let local_dw_id = skill_screen::local_player_dw_id(&world.sim.session);
        let has_legacy_party_hud = self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == party::LEGACY_PARTY_HUD_HASH);
        let has_party_hud_members = world
            .sim
            .session
            .has_party_hud_members(has_legacy_party_hud.then_some(local_dw_id).flatten());
        let hide_party_hud =
            should_hide_party_hud(&self.shell, &world.parity, has_party_hud_members);
        let party_panel_open = self
            .shell
            .screens()
            .iter()
            .any(|screen| party::is_party_panel_hash(screen.hash));
        let party_hud_members =
            (!party_panel_open && !hide_party_hud).then(|| world.sim.session.party_hud_members());
        let party_view = if party_panel_open {
            Some(world.sim.session.party_view())
        } else {
            if let (false, Some(members)) = (has_legacy_party_hud, party_hud_members.as_ref()) {
                list.extend(party::draw_party_hud(viewport, members));
            }
            None
        };

        WorldOverlayViews {
            buyer_stall_view,
            quest_view,
            quest_can_view,
            chat_view,
            local_dw_id,
            hide_party_hud,
            party_hud_members,
            party_view,
        }
    }

    fn draw_per_screen_world_overlay(
        &self,
        world: &WorldItems,
        views: &WorldOverlayViews,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> DrawList {
        let viewport = self.shell.viewport();
        let WorldOverlayViews {
            ref buyer_stall_view,
            ref quest_view,
            ref quest_can_view,
            ref chat_view,
            local_dw_id,
            hide_party_hud,
            ref party_hud_members,
            ref party_view,
        } = *views;
        let guild_view = self
            .shell
            .screens()
            .iter()
            .any(|s| guild::is_guild_panel_hash(s.hash) || guild::is_tong_subscreen_hash(s.hash))
            .then(|| world.sim.session.guild_view());
        let totem_view = guild_view
            .is_some()
            .then(|| world.sim.session.guild_totem_view());
        let trade_view = self
            .shell
            .screens()
            .iter()
            .any(|s| trade::is_trade_panel_hash(s.hash) || trade::is_trade_invite_hash(s.hash))
            .then(|| world.sim.session.trade_view());
        let has_stall_manage = self
            .shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_manage_hash(s.hash));
        let seller_stall_view = has_stall_manage.then(|| world.sim.session.seller_stall_view());
        let storage_view = self
            .shell
            .screens()
            .iter()
            .any(|s| {
                storage::is_storage_panel_hash(s.hash)
                    || storage::is_storage_silver_modal_hash(s.hash)
                    || storage::is_storage_password_modal_hash(s.hash)
            })
            .then(|| world.sim.session.storage_panel_view());
        let shop_view = self
            .shell
            .screens()
            .iter()
            .any(|s| {
                shop::is_shop_panel_hash(s.hash)
                    || shop::is_shop_buy_modal_hash(s.hash)
                    || shop::is_shop_sell_modal_hash(s.hash)
                    || shop::is_shop_repair_modal_hash(s.hash)
            })
            .then(|| world.sim.session.merchant_shop_view());
        let equip_shop_view = self
            .shell
            .screens()
            .iter()
            .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash))
            .then(|| world.sim.session.equip_shop_view());
        let sort_modal_open = self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH || s.hash == LEGACY_PROMPT_HASH);
        let protect_modal_open = self.shell.screens().iter().any(|s| {
            s.hash == item_protection::F4_PROTECTION_MODAL_HASH || s.hash == LEGACY_F4_LOCK_OP_HASH
        });
        let radar_overlay = {
            let (jpg_hash, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world);
            crate::minimap::RadarMapOverlay {
                jpg_hash,
                jpg_size,
                active_wor: world.map.map_runtime.active_wor(),
                lt_region: world.map.map_runtime.minimap_lt_region(),
                pan_offset_px: world.map.minimap_ctrl.pan_offset_px,
            }
        };
        let npc_dialog_view = world.sim.session.npc_dialog_view();
        world.economy.controller.draw_list_with_screen_overlay(
            &self.shell,
            &world.sim.session,
            world.sim.tables.as_ref(),
            now_ms,
            metrics,
            |screen, part| {
                if screen.hash == F4_INVENTORY_HASH {
                    stall::draw_f4_stall_button(screen, part, viewport, has_stall_manage);
                    draw_f4_protection_status(
                        screen,
                        part,
                        viewport,
                        world.sim.session.item_protection_enabled(),
                    );
                    draw_f4_sort_button(
                        screen,
                        part,
                        viewport,
                        world.sim.session.is_bag_sort_active() || sort_modal_open,
                    );
                    draw_f4_protect_button(
                        screen,
                        part,
                        viewport,
                        world.sim.session.item_protection_enabled(),
                        world.sim.session.pending_item_protection().is_some() || protect_modal_open,
                    );
                } else if screen.hash == F4_SORT_CONFIRM_MODAL_HASH {
                    draw_f4_sort_confirm_modal(screen, part, viewport);
                } else if screen.hash == item_protection::F4_PROTECTION_MODAL_HASH {
                    item_protection::draw_f4_protection_modal(
                        screen,
                        part,
                        viewport,
                        &world.sim.session,
                        &world.economy.protect_ui,
                    );
                } else if screen.hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH {
                    item_protection::draw_item_lock_op_modal(
                        screen,
                        part,
                        viewport,
                        &world.economy.lock_op_ext_ui,
                    );
                } else if skill_screen::is_f5_skills_hash(screen.hash) {
                    skill_screen::draw_f5_overlay(
                        screen,
                        part,
                        viewport,
                        &world.sim.session,
                        &world.social.skill_ui,
                        world.parity.crafting.catalog(),
                        metrics,
                    );
                } else if screen.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH {
                    if let Some(picker) = world.social.skill_ui.level_picker {
                        skill_screen::draw_f5_level_picker_overlay(
                            screen,
                            part,
                            viewport,
                            &world.sim.session,
                            picker,
                        );
                    }
                } else if screen.hash == skill_screen::LEGACY_QUICKBAR_HASH {
                    skill_screen::draw_legacy_quickbar_overlay(
                        screen,
                        part,
                        viewport,
                        &world.sim.session,
                        world.social.skill_ui.quickbar_page,
                    );
                } else if screen.hash == skill_screen::LEGACY_SKILL_BAR_HASH {
                    skill_screen::draw_legacy_skill_bar_overlay(screen, &world.sim.session, part);
                } else if screen.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH {
                    if let Some((pct, label)) = world.sim.session.gather_progress() {
                        world_huds::draw_gather_progress_overlay(screen, pct, &label, part);
                    }
                } else if screen.hash == world_huds::LEGACY_COMPOSE_PROGRESS_HASH {
                    if let Some((cur, max, label)) = world.hud.compose_progress.as_ref() {
                        world_huds::draw_compose_progress_overlay(screen, *cur, *max, label, part);
                    }
                } else if screen.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH {
                    world_huds::draw_interactive_bar_overlay(screen, part);
                } else if screen.hash == skill_screen::F5_INFO_HASH {
                    if let Some((owner_dw_id, skill_id)) = world.social.skill_ui.info_target {
                        if skill_screen::local_player_dw_id(&world.sim.session) == Some(owner_dw_id)
                        {
                            skill_screen::draw_f5_info_overlay(
                                screen,
                                part,
                                viewport,
                                &world.sim.session,
                                skill_id,
                            );
                        }
                    }
                } else if screen.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH {
                    skill_screen::draw_legacy_book_appendix_overlay(
                        screen,
                        part,
                        viewport,
                        &world.social.book_appendix_ui,
                        &world.sim.session,
                    );
                } else if screen.hash == crate::minimap::LEGACY_MINIMAP_HASH {
                    let cur_map_id =
                        u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                            .unwrap_or(0);
                    let traffic = world.map.search_catalog.traffic_for_map(cur_map_id);
                    let hotspots = world
                        .map
                        .map_links_by_id
                        .get(&cur_map_id)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    crate::minimap::draw_legacy_minimap_overlay(
                        screen,
                        part,
                        &world.sim.session,
                        viewport,
                        radar_overlay,
                        traffic,
                        hotspots,
                    );
                } else if screen.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
                    let cur_map_id =
                        u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                            .unwrap_or(0);
                    let traffic = world.map.search_catalog.traffic_for_map(cur_map_id);
                    let hotspots = world
                        .map
                        .map_links_by_id
                        .get(&cur_map_id)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    crate::world_map::draw_legacy_regional_map_overlay(
                        screen,
                        part,
                        &world.map.world_map,
                        &world.sim.session,
                        viewport,
                        radar_overlay,
                        traffic,
                        hotspots,
                    );
                } else if screen.hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
                    crate::world_map::draw_legacy_world_map_overlay(
                        screen,
                        part,
                        world
                            .map
                            .map_links_by_id
                            .get(&0)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        world.map.search_catalog.traffic_for_map(0),
                    );
                } else if quest_log::is_quest_log_hash(screen.hash) {
                    if let Some(quest_view) = quest_view.as_ref() {
                        quest_log::draw_quest_log_overlay(
                            screen,
                            part,
                            viewport,
                            quest_view,
                            quest_can_view.as_ref(),
                            &world.social.quest_ui,
                            metrics,
                        );
                    }
                } else if screen.hash == quest_log::LEGACY_TASK_CANCEL_HASH {
                    quest_log::draw_task_cancel_modal_overlay(screen, part, viewport);
                } else if chat::is_chat_panel_hash(screen.hash) {
                    chat::draw_chat_overlay(
                        screen,
                        part,
                        viewport,
                        chat_view,
                        world.sim.session.emote_catalog(),
                        &world.social.chat_ui,
                        metrics,
                    );
                } else if screen.hash == chat::LEGACY_FACE_SELECTOR_HASH {
                    chat::draw_face_selector_overlay(
                        screen,
                        part,
                        viewport,
                        world.sim.session.emote_catalog(),
                        &world.social.chat_ui,
                    );
                } else if screen.hash == party::LEGACY_PARTY_HUD_HASH {
                    if !hide_party_hud {
                        if let Some(members) = party_hud_members.as_ref() {
                            party::draw_legacy_party_hud_overlay(
                                screen,
                                part,
                                viewport,
                                members,
                                local_dw_id,
                            );
                        }
                    }
                } else if screen.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH {
                    let local_statuses = world
                        .sim
                        .last_render_frame
                        .as_ref()
                        .map(|frame| frame.local_statuses.as_slice())
                        .unwrap_or(&[]);
                    role_status_hud::draw_legacy_role_status_overlay(
                        screen,
                        &world.sim.session,
                        local_statuses,
                        part,
                        viewport,
                        |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                    );
                } else if party::is_party_panel_hash(screen.hash) {
                    if let Some(party_view) = party_view.as_ref() {
                        party::draw_party_overlay(
                            screen,
                            part,
                            viewport,
                            party_view,
                            &world.social.party_ui,
                        );
                    }
                } else if guild::is_guild_panel_hash(screen.hash) {
                    if let (Some(guild_view), Some(totem_view)) =
                        (guild_view.as_ref(), totem_view.as_ref())
                    {
                        guild::draw_guild_overlay(
                            screen,
                            part,
                            viewport,
                            guild_view,
                            totem_view,
                            &world.social.guild_ui,
                        );
                    }
                } else if guild::is_tong_subscreen_hash(screen.hash) {
                    if let (Some(guild_view), Some(totem_view)) =
                        (guild_view.as_ref(), totem_view.as_ref())
                    {
                        guild::draw_tong_subscreen_overlay(
                            screen,
                            part,
                            viewport,
                            guild_view,
                            totem_view,
                            &world.social.guild_ui,
                        );
                    }
                } else if trade::is_trade_panel_hash(screen.hash) {
                    if let Some(trade_view) = trade_view.as_ref() {
                        trade::draw_trade_overlay(
                            screen,
                            part,
                            viewport,
                            trade_view,
                            &world.economy.trade_ui,
                            world.sim.session.item_catalog(),
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    }
                } else if trade::is_trade_invite_hash(screen.hash) {
                    if let Some(trade_view) = trade_view.as_ref() {
                        trade::draw_trade_invite_overlay(
                            screen,
                            part,
                            viewport,
                            trade_view,
                            &world.economy.trade_ui,
                        );
                    }
                } else if stall::is_stall_manage_hash(screen.hash) {
                    if let Some(seller_view) = seller_stall_view.as_ref() {
                        stall::draw_stall_manage_overlay(
                            screen,
                            part,
                            viewport,
                            seller_view,
                            &world.economy.stall_ui,
                            world.sim.session.item_catalog(),
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    }
                } else if stall::is_stall_price_modal_hash(screen.hash) {
                    stall::draw_stall_price_modal_overlay(
                        screen,
                        part,
                        viewport,
                        &world.economy.stall_ui,
                    );
                } else if stall::is_stall_buy_hash(screen.hash) {
                    if let Some(buyer_view) = buyer_stall_view.as_ref() {
                        stall::draw_stall_buy_overlay(
                            screen,
                            part,
                            viewport,
                            buyer_view,
                            &world.economy.stall_ui,
                            world.sim.session.item_catalog(),
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    }
                } else if stall::is_stall_buy_confirm_hash(screen.hash) {
                    stall::draw_stall_buy_confirm_overlay(
                        screen,
                        part,
                        viewport,
                        &world.economy.stall_ui,
                    );
                } else if storage::is_storage_panel_hash(screen.hash) {
                    if let Some(storage_view) = storage_view.as_ref() {
                        storage::draw_storage_overlay(
                            screen,
                            part,
                            viewport,
                            storage_view,
                            &world.economy.storage_ui,
                            world.sim.session.item_catalog(),
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    }
                } else if storage::is_storage_silver_modal_hash(screen.hash) {
                    if let Some(storage_view) = storage_view.as_ref() {
                        storage::draw_silver_modal_overlay(
                            screen,
                            part,
                            viewport,
                            storage_view,
                            &world.economy.storage_ui,
                        );
                    }
                } else if storage::is_storage_password_modal_hash(screen.hash) {
                    if let Some(storage_view) = storage_view.as_ref() {
                        storage::draw_password_modal_overlay(
                            screen,
                            part,
                            viewport,
                            storage_view,
                            &world.economy.storage_ui,
                        );
                    }
                } else if screen.hash == storage::STORAGE_SEPARATE_MODAL_HASH {
                    storage::draw_separate_modal_overlay(
                        screen,
                        part,
                        viewport,
                        world.economy.storage_ui.pending_separate.as_ref(),
                    );
                } else if shop::is_shop_panel_hash(screen.hash) {
                    if let Some(shop_view) = shop_view.as_ref() {
                        shop::draw_shop_overlay(
                            screen,
                            part,
                            viewport,
                            shop_view,
                            &world.economy.shop_ui,
                            world.sim.session.item_catalog(),
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    }
                } else if shop::is_shop_buy_modal_hash(screen.hash) {
                    if let Some(shop_view) = shop_view.as_ref() {
                        shop::draw_buy_modal_overlay(
                            screen,
                            part,
                            viewport,
                            shop_view,
                            &world.economy.shop_ui,
                        );
                    }
                } else if shop::is_shop_sell_modal_hash(screen.hash) {
                    shop::draw_sell_modal_overlay(screen, part, viewport, &world.economy.shop_ui);
                } else if shop::is_shop_repair_modal_hash(screen.hash) {
                    shop::draw_repair_modal_overlay(screen, part, viewport, &world.economy.shop_ui);
                } else if screen.hash == equip_shop_panel::EQUIP_SHOP_PANEL_HASH {
                    if let Some(view) = equip_shop_view.as_ref() {
                        equip_shop_panel::draw_equip_shop_overlay(
                            screen,
                            part,
                            viewport,
                            view,
                            &world.economy.equip_shop_ui,
                        );
                    }
                } else if npc_dialog_panel::is_npc_msg_sel_hash(screen.hash) {
                    if let Some(view) = npc_dialog_view.as_ref() {
                        npc_dialog_panel::draw_msg_sel_overlay(
                            screen, part, viewport, view, metrics,
                        );
                    }
                } else if npc_dialog_panel::is_npc_talk_info_hash(screen.hash) {
                    npc_dialog_panel::draw_talk_info_overlay(screen, part, viewport);
                } else if npc_dialog_panel::is_get_string_hash(screen.hash) {
                    npc_dialog_panel::draw_get_string_overlay(screen, part, viewport);
                } else if npc_dialog_panel::is_countdown_dialog_hash(screen.hash) {
                    npc_dialog_panel::draw_countdown_dialog_overlay(screen, part, viewport);
                } else {
                    self.draw_common_screen_overlay(screen, part, viewport);
                    world.parity.draw_screen_overlay(
                        screen,
                        part,
                        viewport,
                        &world.sim.session,
                        self.last_cursor,
                        metrics,
                    );
                }
            },
        )
    }

    fn draw_post_shell_world_overlays(
        &self,
        world: &WorldItems,
        views: &WorldOverlayViews,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        list: &mut DrawList,
    ) {
        let viewport = self.shell.viewport();
        let WorldOverlayViews {
            local_dw_id,
            hide_party_hud,
            ref party_hud_members,
            ..
        } = *views;
        world.parity.draw_post_shell_overlay(
            &self.shell,
            &world.sim.session,
            self.last_cursor,
            now_ms,
            metrics,
            list,
        );
        if !self.shell.has_modal() && world.social.skill_ui.selector.active.is_some() {
            skill_screen::draw_skill_tree_popup_overlay(
                &world.social.skill_ui.selector,
                &world.sim.session,
                viewport,
                list,
            );
        }
        if !hide_party_hud {
            if let Some(members) = party_hud_members.as_ref() {
                party::draw_party_hud_tooltip_overlay(
                    &self.shell,
                    list,
                    viewport,
                    members,
                    local_dw_id,
                    self.last_cursor,
                );
            }
        }
        let role_statuses = world
            .sim
            .last_render_frame
            .as_ref()
            .map(|f| f.local_statuses.as_slice())
            .unwrap_or(&[]);
        role_status_hud::draw_role_status_tooltip_overlay(
            &self.shell,
            &world.sim.session,
            role_statuses,
            world.hud.role_status_show_bar_text,
            self.last_cursor,
            metrics,
            list,
        );
        if let Some((anchor, lines)) = world.social.chat_ui.active_item_link_tooltip.as_ref() {
            chat::draw_item_link_tooltip(list, viewport, *anchor, lines, metrics);
        }
        let panel_item_tooltip_drawn = !self.shell.has_modal()
            && world.social.chat_ui.active_item_link_tooltip.is_none()
            && world.economy.controller.visible_tooltip(now_ms).is_none()
            && draw_panel_item_tooltip_overlay(
                &self.shell,
                world,
                self.last_cursor,
                now_ms,
                list,
                metrics,
            );
        if !self.shell.has_modal() {
            if let Some(hovered_id) = world.map.world_map_tooltips.visible(now_ms) {
                if let Some((screen_root, (_, label))) = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .take_while(|s| self.shell.accepts_input(s.id))
                    .find(|s| s.tree.hit_test(self.last_cursor).is_some())
                    .filter(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                    .and_then(|s| {
                        let hotspots = world
                            .map
                            .map_links_by_id
                            .get(&0)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        crate::world_map::hit_legacy_world_map_hover_tooltip(
                            s,
                            hotspots,
                            &world.map.search_catalog,
                            self.last_cursor,
                        )
                        .filter(|(id, _)| *id == hovered_id)
                        .map(|hit| (s.root, hit))
                    })
                {
                    let lines = [jx2_ui::TooltipLine::solid(label, [255, 240, 180])];
                    jx2_ui::draw_item_tooltip_lines(
                        list,
                        screen_root,
                        self.last_cursor,
                        viewport,
                        &lines,
                        [130, 140, 160, 255],
                        metrics,
                    );
                }
            }
        }
        if !self.shell.has_modal()
            && world.social.chat_ui.active_item_link_tooltip.is_none()
            && world.economy.controller.visible_tooltip(now_ms).is_none()
            && !panel_item_tooltip_drawn
            && world.social.skill_ui.hovered_skill.is_some()
        {
            if let Some(hovered) = skill_screen::resolve_hovered_skill(
                &self.shell,
                &world.sim.session,
                &world.social.skill_ui,
                self.last_cursor,
            ) {
                let vfs = self.active_world_vfs().map(|v| v.as_ref());
                skill_screen::draw_skill_tooltip_overlay(
                    &world.sim.session,
                    vfs,
                    hovered,
                    self.last_cursor,
                    viewport,
                    list,
                    metrics,
                );
            }
        }
        if !self.shell.has_modal()
            && world.social.chat_ui.active_item_link_tooltip.is_none()
            && world.economy.controller.visible_tooltip(now_ms).is_none()
            && !panel_item_tooltip_drawn
            && world.social.skill_ui.hovered_skill.is_none()
            && world.social.skill_ui.hovered_book_appendix.is_some()
        {
            if let Some(hovered) = skill_screen::resolve_hovered_book_appendix(
                &self.shell,
                &world.sim.session,
                &world.social.skill_ui,
                self.last_cursor,
            ) {
                skill_screen::draw_book_appendix_tooltip_overlay(
                    &hovered.description,
                    self.last_cursor,
                    viewport,
                    list,
                    metrics,
                );
            }
        }
        if !self.shell.has_modal() {
            if let Some(menu) = world.social.player_menu.as_ref() {
                player_interact::draw_extended_player_social_menu(list, viewport, menu);
            }
            if let Some(pending) = world.social.skill_ui.pending_drag {
                skill_screen::draw_pending_skill_drag_cursor(
                    list,
                    viewport,
                    &world.sim.session,
                    pending,
                    self.last_cursor,
                );
            }
            if let Some(req) = world.sim.session.interactive_request_view() {
                let requester = world
                    .sim
                    .session
                    .sim
                    .world
                    .get_by_dw_id(req.requester_id)
                    .and_then(|key| world.sim.session.sim.world.get(key))
                    .map(|entity| entity.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| format!("#{}", req.requester_id));
                draw_interactive_prompt_overlay(list, viewport, req, &requester);
            }
        }
    }

    pub fn draw_login_layers(
        &self,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> (DrawList, DrawList) {
        let mut bg = DrawList::default();
        let viewport = self.shell.viewport();
        let fg = self
            .shell
            .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                if let Some(login) = self.login.as_ref() {
                    if is_role_select_hash(screen.hash) {
                        login.role_select.draw_overlay(screen, part, viewport);
                    } else if is_create_role_hash(screen.hash) {
                        login
                            .role_select
                            .draw_create_overlay(screen, part, viewport);
                    } else {
                        self.draw_common_screen_overlay(screen, part, viewport);
                    }
                } else {
                    self.draw_common_screen_overlay(screen, part, viewport);
                }
                if screen.hash == LEGACY_LOGIN_BG_HASH {
                    bg.extend(std::mem::take(part));
                } else if screen.hash == LEGACY_ROLE_SELECT_HASH {
                    if let Some(img_bg_id) = screen.tree.find("ImgBg") {
                        let (img_w, img_h) = screen
                            .tree
                            .widget(img_bg_id)
                            .map(|w| {
                                (
                                    w.props.get_i32("ImageWidth").unwrap_or(1280).max(1),
                                    w.props.get_i32("ImageHeight").unwrap_or(800).max(1),
                                )
                            })
                            .unwrap_or((1280, 800));
                        let cover_dst = compute_cover_rect(viewport, img_w, img_h);
                        let vp_scissor = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
                        let show_bg = !is_screen_root_hidden(screen);
                        let mut kept = Vec::with_capacity(part.items.len());
                        for item in std::mem::take(&mut part.items) {
                            match item {
                                DrawItem::Quad(mut q) if q.widget == img_bg_id => {
                                    part.stats.quads = part.stats.quads.saturating_sub(1);
                                    if show_bg {
                                        q.dst = cover_dst;
                                        q.scissor = vp_scissor;
                                        q.stretch = true;
                                        bg.items.push(DrawItem::Quad(q));
                                        bg.stats.quads += 1;
                                    }
                                }
                                other => kept.push(other),
                            }
                        }
                        part.items = kept;
                    }
                }
            });
        (bg, fg)
    }

    pub fn collect_active_sprite_keys(&self, draw_list: &DrawList) -> Vec<SpriteKey> {
        let mut keys = draw_list.sprite_keys();
        for screen in self.shell.screens() {
            keys.extend(collect_sprite_keys(&screen.tree));
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    fn draw_common_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if screen.hash == STARTUP_HASH || is_system_menu_hash(screen.hash) {
            if !has_legacy_sprite(screen) {
                prepend_panel_background(
                    screen,
                    part,
                    viewport,
                    [20, 24, 34, 255],
                    [110, 124, 150, 255],
                );
            }
        } else if is_login_hash(screen.hash) {
            if let Some(login) = &self.login {
                login.screen.draw_overlay(screen, part, viewport);
            }
        } else if is_realm_select_hash(screen.hash) {
            if let Some(login) = &self.login {
                login.screen.draw_realm_select_overlay(screen, part);
            }
        } else if screen.hash == LEGACY_CONNECT_INFO_HASH {
            if let Some(login) = &self.login {
                login.connect_info.draw_overlay(screen, part);
            }
        } else if is_options_hash(screen.hash) {
            self.options.draw_overlay(screen, part, viewport);
        }
    }
}
fn draw_world_overhead_overlays(list: &mut DrawList, world: &WorldItems, viewport: (i32, i32)) {
    if let Some(frame) = world.sim.last_render_frame.as_ref() {
        world_overlays::emit_world_overhead_overlays(
            list,
            viewport,
            &world.sim.camera,
            &world.sim.session,
            Some(frame),
            world.viewport.hovered_world_target,
        );
        return;
    }

    let mut camera = world.sim.camera.clone();
    if let Some(pos) = local_player_mps(&world.sim.session) {
        let local_z = world
            .sim
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.sim.session.sim.world.get(key))
            .map_or(0, |local| local.map_z);
        camera.look_at(pos.x, pos.y, None);
        camera.focus_z = local_z;
    }
    world_overlays::emit_world_overhead_overlays(
        list,
        viewport,
        &camera,
        &world.sim.session,
        None,
        world.viewport.hovered_world_target,
    );
}

fn draw_interactive_prompt_overlay(
    list: &mut DrawList,
    viewport: (i32, i32),
    req: IncomingInteractiveRequest,
    requester_label: &str,
) {
    let (panel, accept, decline, cancel) = interactive_prompt_rects(viewport);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = panel.intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    append_solid_box(
        list,
        INTERACTIVE_PROMPT_DRAW_TAG,
        panel,
        [18, 22, 32, 240],
        [184, 152, 92, 240],
        panel_clip,
    );

    let push_text = |list: &mut DrawList, text: String, rect: RectI, color: [u8; 3]| {
        let scissor = rect.intersect(&panel_clip);
        if scissor.is_empty() {
            return;
        }
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: INTERACTIVE_PROMPT_DRAW_TAG,
            text: Arc::from(text),
            font: 12,
            color,
            border: Some([0, 0, 0]),
            rect,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    };

    push_text(
        list,
        format!("Interactive #{}: {requester_label}", req.action_id),
        RectI::new(panel.x + 12, panel.y + 14, panel.width - 24, 24),
        [255, 224, 128],
    );

    for (label, rect) in [("Đồng ý", accept), ("Từ chối", decline), ("Hủy", cancel)] {
        append_solid_box(
            list,
            INTERACTIVE_PROMPT_DRAW_TAG,
            rect,
            [36, 48, 68, 235],
            [120, 140, 170, 240],
            panel_clip,
        );
        push_text(list, label.to_owned(), rect, [238, 238, 238]);
    }
}
