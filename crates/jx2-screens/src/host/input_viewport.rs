use super::*;

impl ScreenHost {
    /// Default `autoexec.lua` Left/Right viewport actions already handled directly by the viewport
    /// (stalling inspect, ground pick, hold-move, right-skill cast, player context menu).
    fn is_direct_viewport_mouse_action(button: MouseButton, cmds: &[ScriptHostCommand]) -> bool {
        matches!(button, MouseButton::Left | MouseButton::Right)
            && !cmds.is_empty()
            && cmds.iter().all(|c| {
                matches!(
                    c,
                    ScriptHostCommand::MouseAction(
                        MouseBindingKind::Action
                            | MouseBindingKind::Force0
                            | MouseBindingKind::Force1
                            | MouseBindingKind::Menu
                    )
                )
            })
    }

    pub(super) fn input_left_viewport(
        &mut self,
        click: LeftClick,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        before: &InputSnapshot,
        result: &mut ShellResult,
        pending: &mut PendingInput,
    ) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let InputSnapshot {
            had_modal,
            modifiers,
            ..
        } = *before;
        let LeftClick {
            logical,
            pointer,
            initial_topmost_hit_screen_hash,
            over_map_button,
        } = click;
        let legacy_regional = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            .and_then(|s| {
                crate::world_map::legacy_regional_map_rect(s, self.shell.viewport())
                    .map(|panel| (s.id, panel))
            });
        let legacy_regional_panel = legacy_regional.map(|(_, panel)| panel);
        let regional_hit_button = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            .and_then(|s| {
                let wid = s.tree.hit_test(pointer)?;
                s.tree.widget(wid).map(|w| {
                    matches!(
                        w.class,
                        jx2_ui::layout::WndClass::WndButton
                            | jx2_ui::layout::WndClass::WndLabeledBtn
                            | jx2_ui::layout::WndClass::WndLabeledButton
                    )
                })
            })
            .unwrap_or(false);
        let allow_regional_click =
            legacy_regional_panel.is_some() && !regional_hit_button && result.actions.is_empty();
        let mut handled_map_click = false;
        if (!result.consumed || allow_regional_click)
            && !over_map_button
            && (world.map.world_map.is_open() || legacy_regional_panel.is_some())
            && !had_modal
            && !self.shell.has_modal()
        {
            let panel = legacy_regional_panel.unwrap_or_else(|| {
                crate::world_map::WorldMapOverlay::panel_rect(self.shell.viewport())
            });
            let blocked_by_shell = if legacy_regional_panel.is_some() {
                initial_topmost_hit_screen_hash
                    .is_some_and(|hash| hash != crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            } else {
                initial_topmost_hit_screen_hash.is_some()
                    || self.shell.is_input_consumed_at(pointer)
            };
            if !blocked_by_shell && panel.contains(pointer) {
                if let Some((screen_id, _)) = legacy_regional {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|screen| screen.id == screen_id)
                    {
                        screen.tree.cancel_drag_and_capture();
                    }
                }
                let (jpg_hash, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world);
                let hit_portal = legacy_regional_panel
                    .and(jpg_size)
                    .zip(u16::try_from(world.sim.session.sim.world.subworld.subworld_id).ok())
                    .and_then(|(size, cur_map_id)| {
                        let hotspots = world
                            .map
                            .map_links_by_id
                            .get(&cur_map_id)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        let traffic = world.map.search_catalog.traffic_for_map(cur_map_id);
                        crate::world_map::hit_regional_map_portal(
                            panel, size, hotspots, traffic, pointer,
                        )
                    });
                if let Some(target) = hit_portal {
                    if u32::from(target) != world.sim.session.sim.world.subworld.subworld_id {
                        let _ = world.sim.session.start_cross_map_auto_move_to_map(target);
                    }
                } else {
                    let mps_bounds = legacy_regional_panel
                        .and_then(|_| {
                            jpg_hash.and(jpg_size).and_then(|size| {
                                crate::minimap::minimap_jpg_mps_bounds(
                                    world.map.map_runtime.minimap_lt_region(),
                                    world.map.map_runtime.active_wor(),
                                    size,
                                )
                            })
                        })
                        .or_else(|| world.sim.session.active_map_mps_bounds())
                        .or_else(|| {
                            world
                                .map
                                .map_runtime
                                .active_wor()
                                .and_then(crate::minimap::wor_mps_bounds)
                        });
                    if let Some((mps_min, mps_max)) = mps_bounds {
                        if let Some(proj) =
                            crate::world_map::WorldMapProjection::new(panel, mps_min, mps_max)
                        {
                            if let Some(dest) = proj.screen_to_mps(pointer) {
                                if let Ok(current_map_id) =
                                    u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                                {
                                    match world
                                        .sim
                                        .session
                                        .start_cross_map_auto_move(current_map_id, dest)
                                    {
                                        Ok(()) => {
                                            world
                                                .map
                                                .world_map
                                                .set_last_dest(Some((current_map_id, dest)));
                                        }
                                        Err(err) => {
                                            tracing::debug!(
                                                map_id = current_map_id,
                                                dest = ?dest,
                                                error = %err,
                                                "regional map click auto-move failed"
                                            );
                                        }
                                    }
                                } else if matches!(
                                    world.sim.session.request_automove(dest),
                                    Ok(true)
                                ) {
                                    world.map.world_map.set_last_dest(None);
                                }
                            }
                        }
                    }
                }
                handled_map_click = true;
                result.consumed = true;
                result.redraw = true;
            }
        }
        if !handled_map_click
            && !over_map_button
            && !had_modal
            && !self.shell.has_modal()
            && result.actions.is_empty()
        {
            let legacy_minimap = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == crate::minimap::LEGACY_MINIMAP_HASH)
                .and_then(|s| {
                    let panel = crate::minimap::legacy_minimap_map_rect(s, self.shell.viewport())?;
                    let hit_button = s
                        .tree
                        .hit_test(pointer)
                        .and_then(|wid| s.tree.widget(wid))
                        .is_some_and(|w| {
                            matches!(
                                w.class,
                                jx2_ui::layout::WndClass::WndButton
                                    | jx2_ui::layout::WndClass::WndLabeledBtn
                                    | jx2_ui::layout::WndClass::WndLabeledButton
                            )
                        });
                    Some((s.id, panel, hit_button))
                });
            if let Some((screen_id, panel, false)) = legacy_minimap {
                let blocked_by_shell = initial_topmost_hit_screen_hash
                    .is_some_and(|hash| hash != crate::minimap::LEGACY_MINIMAP_HASH);
                if !blocked_by_shell && panel.contains(pointer) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|screen| screen.id == screen_id)
                    {
                        screen.tree.cancel_drag_and_capture();
                    }
                    if let (Some((_, local_mps)), Some(wor)) = (
                        crate::minimap::minimap_player_position(&world.sim.session),
                        world.map.map_runtime.active_wor(),
                    ) {
                        let (_, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world);
                        let hit_portal =
                            u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                                .ok()
                                .and_then(|cur_map_id| {
                                    let hotspots = world
                                        .map
                                        .map_links_by_id
                                        .get(&cur_map_id)
                                        .map(Vec::as_slice)
                                        .unwrap_or(&[]);
                                    let traffic =
                                        world.map.search_catalog.traffic_for_map(cur_map_id);
                                    crate::minimap::hit_compact_minimap_portal(
                                        pointer,
                                        panel,
                                        local_mps,
                                        wor,
                                        world.map.map_runtime.minimap_lt_region(),
                                        jpg_size,
                                        hotspots,
                                        traffic,
                                    )
                                });
                        if let Some(target) = hit_portal {
                            if u32::from(target) != world.sim.session.sim.world.subworld.subworld_id
                            {
                                let _ = world.sim.session.start_cross_map_auto_move_to_map(target);
                            }
                        } else if let Some(dest_mps) = crate::minimap::screen_to_mps_compact_minimap(
                            pointer,
                            panel,
                            local_mps,
                            wor,
                            world.map.map_runtime.minimap_lt_region(),
                            jpg_size,
                        ) {
                            let dest = (dest_mps.x, dest_mps.y);
                            if let Ok(current_map_id) =
                                u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                            {
                                match world
                                    .sim
                                    .session
                                    .start_cross_map_auto_move(current_map_id, dest)
                                {
                                    Ok(()) => {
                                        world
                                            .map
                                            .world_map
                                            .set_last_dest(Some((current_map_id, dest)));
                                    }
                                    Err(err) => {
                                        tracing::debug!(
                                            map_id = current_map_id,
                                            dest = ?dest,
                                            error = %err,
                                            "compact minimap click auto-move failed"
                                        );
                                    }
                                }
                            } else if matches!(world.sim.session.request_automove(dest), Ok(true)) {
                                world.map.world_map.set_last_dest(None);
                            }
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        let mut world_map_search_clicked = false;
        if !self.shell.has_modal() {
            let topmost_world_map_idx = self
                .shell
                .screens()
                .iter()
                .enumerate()
                .rev()
                .take_while(|(_, s)| self.shell.accepts_input(s.id))
                .find(|(_, s)| s.tree.hit_test(pointer).is_some())
                .filter(|(_, s)| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                .map(|(idx, _)| idx);
            if let Some(screen_idx) = topmost_world_map_idx {
                let pick = {
                    let screen = &self.shell.screens()[screen_idx];
                    crate::world_map::handle_world_map_search_click(
                        screen,
                        pointer,
                        &mut world.map.world_map_search,
                        &world.map.search_catalog,
                    )
                };
                if let Some(pick) = pick {
                    if let crate::world_map::WorldMapSearchPick::Npc { map_id, mps } = pick {
                        let _ = world
                            .sim
                            .session
                            .start_cross_map_auto_move(map_id, (mps.x, mps.y));
                        world
                            .map
                            .world_map
                            .set_last_dest(Some((map_id, (mps.x, mps.y))));
                    }
                    let screen = &mut self.shell.screens_mut()[screen_idx];
                    crate::world_map::sync_world_map_search_widgets(
                        screen,
                        &world.map.world_map_search,
                        &world.map.search_catalog,
                    );
                    world_map_search_clicked = true;
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        if !world_map_search_clicked && !self.shell.has_modal() && result.actions.is_empty() {
            let legacy_world_target = self
                .shell
                .screens()
                .iter()
                .rev()
                .take_while(|s| self.shell.accepts_input(s.id))
                .find(|s| s.tree.hit_test(pointer).is_some())
                .filter(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                .and_then(|s| {
                    crate::world_map::hit_legacy_world_map_entry(
                        s,
                        world
                            .map
                            .map_links_by_id
                            .get(&0)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        pointer,
                    )
                    .map(|target_map_id| (s.id, target_map_id))
                });
            if let Some((screen_id, target_map_id)) = legacy_world_target {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|screen| screen.id == screen_id)
                {
                    screen.tree.cancel_drag_and_capture();
                }
                if u32::from(target_map_id) != world.sim.session.sim.world.subworld.subworld_id {
                    let _ = world
                        .sim
                        .session
                        .start_cross_map_auto_move_to_map(target_map_id);
                }
                result.consumed = true;
                result.redraw = true;
            }
        }
        if !self.shell.has_modal() {
            match world.sim.session.npc_dialog_view() {
                Some(view @ ActiveNpcDialogView::Say { .. }) => {
                    if let Some(idx) =
                        npc_dialog_panel::hit_msg_sel_row(&self.shell, pointer, &view, metrics)
                    {
                        let _ = world.sim.session.npc_dialog_confirm_option(idx);
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                        );
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            npc_dialog_panel::NPC_MSG_SEL_HASH,
                        );
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
                Some(ActiveNpcDialogView::Talk { .. })
                    if npc_dialog_panel::hit_talk_info_panel(&self.shell, pointer) =>
                {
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
                    result.consumed = true;
                    result.redraw = true;
                }
                _ => {}
            }
            if !result.consumed && world.sim.session.countdown_dialog_view().is_some() {
                let hit_choice = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .find(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash))
                    .and_then(|s| npc_dialog_panel::hit_countdown_button(s, pointer));
                if let Some(choice) = hit_choice {
                    let _ = world.sim.session.confirm_countdown_choice(choice);
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                    );
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                    );
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        if !result.consumed && !had_modal && !self.shell.has_modal() {
            let party_hud_members = world.sim.session.party_hud_members();
            let local_dw_id = skill_screen::local_player_dw_id(&world.sim.session);
            if let Some(member) =
                party::hit_party_hud_member(&self.shell, &party_hud_members, local_dw_id, pointer)
            {
                if modifiers.control {
                    let _ = world
                        .sim
                        .session
                        .sim
                        .world
                        .select_entity_by_dw_id(member.dw_id);
                } else {
                    let _ = prefill_chat_input(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        now_ms,
                        &format!("/{} ", member.name),
                    );
                }
                result.consumed = true;
                result.redraw = true;
            }
        }
        if !result.consumed
            && !had_modal
            && !over_map_button
            && !self.shell.has_modal()
            && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
            && !self.shell.is_input_consumed_at(pointer)
        {
            if let Some(sk) = mouse_event_to_shortcut(MouseButton::Left, modifiers) {
                let cmds = match world.shortcut.shortcuts.trigger_key(sk) {
                    Ok(cmds) => cmds,
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            button = ?MouseButton::Left,
                            "mouse shortcut Lua execution failed"
                        );
                        Vec::new()
                    }
                };
                if !cmds.is_empty()
                    && !Self::is_direct_viewport_mouse_action(MouseButton::Left, &cmds)
                {
                    pending.mouse_shortcut_cmds = cmds;
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }
        if !result.consumed
            && !had_modal
            && !over_map_button
            && !self.shell.has_modal()
            && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
            && !self.shell.is_input_consumed_at(pointer)
        {
            sync_world_camera_to_local_player(world);
            let stalling_body = player_interact::pick_world_other_player(
                &world.sim.session,
                &world.sim.camera,
                pointer,
            )
            .filter(|(_, _, can_inspect_stall)| *can_inspect_stall)
            .map(|(seller_dw_id, _, _)| seller_dw_id);
            if let Some(seller_dw_id) = stalling_body.or_else(|| {
                player_interact::pick_world_stall_banner(
                    &world.sim.session,
                    &world.sim.camera,
                    pointer,
                )
            }) {
                pending.stall_inspect = Some(seller_dw_id);
                result.consumed = true;
                result.redraw = true;
            } else if let Some(dw_id) =
                world_picking::pick_world_entity(&world.sim.session, &world.sim.camera, pointer)
            {
                let is_hostile = is_world_entity_hostile(&world.sim.session, dw_id);
                let is_friendly_npc =
                    !is_hostile && is_world_entity_dialog_npc(&world.sim.session, dw_id);
                if is_hostile {
                    let _ = world.sim.session.sim.world.select_entity_by_dw_id(dw_id);
                    if let Some(audio) = self.audio.as_ref() {
                        audio.play_ui_sfx(8);
                    }
                    let outcome = world.sim.session.handle_combat_action(
                        CombatAction::MouseAction { logical },
                        &world.sim.camera,
                        Some(dw_id),
                        None,
                    );
                    if tracing::enabled!(target: "jx2::combat_trace", tracing::Level::DEBUG) {
                        tracing::debug!(
                            target: "jx2::combat_trace",
                            slot = "left",
                            tick = world.sim.session.sim.world.current_tick,
                            selected = ?world.sim.session.selected_left_skill(),
                            picked = ?Some(dw_id),
                            shift = modifiers.shift,
                            outcome = ?outcome,
                            "combat_input"
                        );
                    }
                    push_cast_rejection_notice(world, outcome, now_ms);
                    result.consumed = true;
                    result.redraw = true;
                } else if is_friendly_npc && world.sim.session.request_talk_to_npc(dw_id).is_ok() {
                    if let Some(audio) = self.audio.as_ref() {
                        audio.play_ui_sfx(8);
                    }
                    result.consumed = true;
                    result.redraw = true;
                } else {
                    let _ = world.sim.session.sim.world.select_entity_by_dw_id(dw_id);
                    result.redraw = true;
                }
            } else if let Some(obj_id) =
                world_picking::pick_ground_object(&world.sim.session, &world.sim.camera, pointer)
            {
                let _ = world.sim.session.request_pick_obj(obj_id);
                result.consumed = true;
                result.redraw = true;
            } else {
                if world.sim.session.sim.world.local_player.is_some() {
                    world.viewport.left_world_move_held = true;
                    world.viewport.last_hold_move_ms = now_ms;
                }
                let outcome = world.sim.session.handle_combat_action(
                    CombatAction::MouseAction { logical },
                    &world.sim.camera,
                    None,
                    None,
                );
                push_cast_rejection_notice(world, outcome, now_ms);
                result.redraw = true;
            }
        }
    }
    pub(super) fn input_viewport(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        before: &InputSnapshot,
        result: &mut ShellResult,
        pending: &mut PendingInput,
    ) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let InputSnapshot {
            had_modal,
            modifiers,
            prev_cursor,
            ..
        } = *before;
        match event {
            InputEvent::MouseDown {
                button: MouseButton::Right,
                logical,
            } => {
                world.viewport.left_world_move_held = false;
                if clear_pending_skill_drag(&mut self.shell, &mut world.social.skill_ui) {
                    result.consumed = true;
                    result.redraw = true;
                }
                let pointer = PointI::from(*logical);
                if !result.consumed
                    && !had_modal
                    && !self.shell.has_modal()
                    && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                    && !self.shell.is_input_consumed_at(pointer)
                {
                    if let Some(sk) = mouse_event_to_shortcut(MouseButton::Right, modifiers) {
                        let cmds = match world.shortcut.shortcuts.trigger_key(sk) {
                            Ok(cmds) => cmds,
                            Err(err) => {
                                tracing::warn!(
                                    error = %err,
                                    button = ?MouseButton::Right,
                                    "mouse shortcut Lua execution failed"
                                );
                                Vec::new()
                            }
                        };
                        if !cmds.is_empty()
                            && !Self::is_direct_viewport_mouse_action(MouseButton::Right, &cmds)
                        {
                            pending.mouse_shortcut_cmds = cmds;
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
                if !result.consumed
                    && !had_modal
                    && !self.shell.has_modal()
                    && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                    && !self.shell.is_input_consumed_at(pointer)
                {
                    sync_world_camera_to_local_player(world);
                    if modifiers.control {
                        if let Some((target_dw_id, target_name, can_inspect_stall)) =
                            player_interact::pick_world_other_player(
                                &world.sim.session,
                                &world.sim.camera,
                                pointer,
                            )
                        {
                            let party_role = world.sim.session.party_view().role;
                            world.social.player_menu =
                                Some(player_interact::ExtendedPlayerSocialMenuState {
                                    target_dw_id,
                                    target_name,
                                    anchor: self.last_cursor,
                                    can_inspect_stall,
                                    party_action: player_interact::party_action_for_target(
                                        party_role,
                                        target_dw_id,
                                    ),
                                });
                            result.consumed = true;
                            result.redraw = true;
                        } else if world.social.player_menu.take().is_some() {
                            result.redraw = true;
                        }
                    } else if world.social.player_menu.take().is_some() {
                        result.consumed = true;
                        result.redraw = true;
                    } else {
                        let picked = world_picking::pick_world_entity_for_right_skill(
                            &world.sim.session,
                            &world.sim.camera,
                            pointer,
                        );
                        if let Some(dw_id) = picked {
                            let _ = world.sim.session.sim.world.select_entity_by_dw_id(dw_id);
                        }
                        let action = if modifiers.shift {
                            CombatAction::MouseForce1Continue { logical: *logical }
                        } else {
                            CombatAction::MouseForce1 { logical: *logical }
                        };
                        let outcome = world.sim.session.handle_combat_action(
                            action,
                            &world.sim.camera,
                            picked,
                            None,
                        );
                        if tracing::enabled!(target: "jx2::combat_trace", tracing::Level::DEBUG) {
                            tracing::debug!(
                                target: "jx2::combat_trace",
                                slot = "right",
                                tick = world.sim.session.sim.world.current_tick,
                                selected = ?world.sim.session.selected_right_skill(),
                                picked = ?picked,
                                shift = modifiers.shift,
                                outcome = ?outcome,
                                "combat_input"
                            );
                        }
                        push_cast_rejection_notice(world, outcome, now_ms);
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
            }
            InputEvent::MouseDown {
                button: MouseButton::Middle,
                logical,
            } => {
                let pointer = PointI::from(*logical);
                if !result.consumed
                    && !had_modal
                    && !self.shell.has_modal()
                    && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                    && !self.shell.is_input_consumed_at(pointer)
                {
                    if let Some(sk) = mouse_event_to_shortcut(MouseButton::Middle, modifiers) {
                        let cmds = match world.shortcut.shortcuts.trigger_key(sk) {
                            Ok(cmds) => cmds,
                            Err(err) => {
                                tracing::warn!(
                                    error = %err,
                                    button = ?MouseButton::Middle,
                                    "mouse shortcut Lua execution failed"
                                );
                                Vec::new()
                            }
                        };
                        if !cmds.is_empty()
                            && !Self::is_direct_viewport_mouse_action(MouseButton::Middle, &cmds)
                        {
                            pending.mouse_shortcut_cmds = cmds;
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
            }
            InputEvent::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                world.viewport.left_world_move_held = false;
                if let Some(drag) = world.economy.storage_ui.pending_drag.take() {
                    let dragged = (self.last_cursor.x - drag.origin.x).abs() >= DRAG_THRESHOLD
                        || (self.last_cursor.y - drag.origin.y).abs() >= DRAG_THRESHOLD;
                    if dragged
                        && !self.shell.has_modal()
                        && world.sim.session.storage_panel_view().is_open
                    {
                        let storage_view = world.sim.session.storage_panel_view();
                        if let Some((gx, gy)) =
                            storage::storage_cell_at(&self.shell, self.last_cursor)
                        {
                            let target = InventoryLocation {
                                room: ROOM_STORAGE,
                                x: gx,
                                y: storage_view.active_page * STORAGE_GRID_HEIGHT + gy,
                            };
                            if target != drag.source {
                                if execute_storage_drag_move(
                                    self.game_transport.is_connected(),
                                    world,
                                    drag,
                                    target,
                                ) {
                                    if let Some(audio) = self.audio.as_ref() {
                                        audio.play_ui_sfx(3);
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                        } else if drag.source.room == ROOM_STORAGE {
                            if let Some((bx, by)) = f4_bag_cell_at_for_page(
                                &self.shell,
                                self.last_cursor,
                                world.economy.controller.ext_bag_page(),
                            ) {
                                let target = InventoryLocation {
                                    room: ROOM_BAG,
                                    x: bx,
                                    y: by,
                                };
                                if execute_storage_drag_move(
                                    self.game_transport.is_connected(),
                                    world,
                                    drag,
                                    target,
                                ) {
                                    if let Some(audio) = self.audio.as_ref() {
                                        audio.play_ui_sfx(3);
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                }
            }
            InputEvent::MouseMove { logical, .. } => {
                if world.social.skill_ui.pending_drag.is_some() {
                    result.redraw = true;
                }
                let pointer = PointI::from(*logical);
                let sys_msg_hit = visible_sys_msg_slot(&self.shell, pointer);
                if world.sim.sys_msg_centre.set_hovered_slot(sys_msg_hit) {
                    if let Some(s) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == world_huds::LEGACY_SYS_MSG_CENTRE_HASH)
                    {
                        world_huds::sync_sys_msg_centre_hud(s, &world.sim.sys_msg_centre);
                    }
                    result.redraw = true;
                }

                let next_panel_item_hover =
                    resolve_hovered_panel_item(&self.shell, world, pointer).map(|(k, _)| k);
                if world
                    .viewport
                    .panel_item_tooltips
                    .update(next_panel_item_hover, now_ms)
                {
                    result.redraw = true;
                }
                let next_wm_hover = if self.shell.has_modal() {
                    None
                } else {
                    self.shell
                        .screens()
                        .iter()
                        .rev()
                        .take_while(|s| self.shell.accepts_input(s.id))
                        .find(|s| s.tree.hit_test(pointer).is_some())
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
                                pointer,
                            )
                            .map(|(id, _)| id)
                        })
                };
                if world.map.world_map_tooltips.update(next_wm_hover, now_ms) {
                    result.redraw = true;
                }
                let next_skill_hover = skill_screen::resolve_hovered_skill(
                    &self.shell,
                    &world.sim.session,
                    &world.social.skill_ui,
                    pointer,
                );
                if world.social.skill_ui.hovered_skill != next_skill_hover
                    || next_skill_hover.is_some()
                {
                    world.social.skill_ui.hovered_skill = next_skill_hover;
                    result.redraw = true;
                }
                let next_book_hover = skill_screen::resolve_hovered_book_appendix(
                    &self.shell,
                    &world.sim.session,
                    &world.social.skill_ui,
                    pointer,
                );
                if world.social.skill_ui.hovered_book_appendix != next_book_hover
                    || next_book_hover.is_some()
                {
                    world.social.skill_ui.hovered_book_appendix = next_book_hover;
                    result.redraw = true;
                }
                if !self.shell.has_modal()
                    && npc_dialog_panel::hover_msg_sel_row(
                        &self.shell,
                        &mut world.sim.session,
                        pointer,
                        metrics,
                    )
                {
                    result.redraw = true;
                }
                if !self.shell.has_modal() {
                    let party_hud_members = world.sim.session.party_hud_members();
                    let local_dw_id = skill_screen::local_player_dw_id(&world.sim.session);
                    if party::hit_party_hud_member(
                        &self.shell,
                        &party_hud_members,
                        local_dw_id,
                        prev_cursor,
                    )
                    .is_some()
                        || party::hit_party_hud_member(
                            &self.shell,
                            &party_hud_members,
                            local_dw_id,
                            self.last_cursor,
                        )
                        .is_some()
                    {
                        result.redraw = true;
                    }
                    let pointer = PointI::from(*logical);
                    let world_unblocked =
                        !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                            && !self.shell.is_input_consumed_at(pointer);
                    let next_hover = if world_unblocked {
                        sync_world_camera_to_local_player(world);
                        world_picking::pick_world_entity(
                            &world.sim.session,
                            &world.sim.camera,
                            pointer,
                        )
                        .map(WorldHoverTarget::Entity)
                        .or_else(|| {
                            world_picking::pick_ground_object(
                                &world.sim.session,
                                &world.sim.camera,
                                pointer,
                            )
                            .map(WorldHoverTarget::GroundObject)
                        })
                    } else {
                        None
                    };
                    if world.viewport.hovered_world_target != next_hover {
                        world.viewport.hovered_world_target = next_hover;
                        result.redraw = true;
                    }
                    if try_reissue_left_hold_move(
                        &self.shell,
                        world,
                        pointer,
                        ScreenCoord::new(logical.0, logical.1),
                        now_ms,
                    ) {
                        result.redraw = true;
                    }
                } else {
                    if world.viewport.hovered_world_target.take().is_some() {
                        result.redraw = true;
                    }
                    world.viewport.left_world_move_held = false;
                }
            }
            _ => {}
        }
    }
}

fn execute_storage_drag_move(
    connected: bool,
    world: &mut WorldItems,
    drag: storage::PendingStorageDrag,
    target: InventoryLocation,
) -> bool {
    let res = if !connected {
        Err(StorageError::Disconnected)
    } else {
        let req = world
            .sim
            .session
            .evaluate_equip_requirements(drag.item_id, EquipmentSlot::new(target.y));
        world
            .sim
            .session
            .storage_move_item(drag.item_id, target, req)
    };
    match res {
        Ok(()) => {
            if world.economy.storage_ui.selected_bag_item == Some(drag.item_id) {
                world.economy.storage_ui.selected_bag_item = None;
            }
            if world.economy.storage_ui.selected_storage_item == Some(drag.item_id) {
                world.economy.storage_ui.selected_storage_item = None;
            }
            world.economy.storage_ui.status_banner = None;
            true
        }
        Err(err) => {
            world.economy.storage_ui.status_banner = Some(storage::format_storage_error(err));
            false
        }
    }
}
