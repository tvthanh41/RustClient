use super::*;

pub(super) fn toggle_normal_screen(shell: &mut DawnUiShell, hash: u32, result: &mut ShellResult) {
    if let Some(id) = shell
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .map(|s| s.id)
    {
        let closed = shell.close(id);
        result.closed = closed;
        result.consumed = true;
        result.redraw = true;
    } else if shell.open(hash) {
        result.opened = Some(hash);
        result.consumed = true;
        result.redraw = true;
    }
}

pub(super) fn maybe_trigger_initial_guild_sync(world: &mut WorldItems, connected: bool) {
    if connected
        && !world.social.guild_ui.initial_sync_sent
        && !world.sim.session.request_initial_guild_sync().is_empty()
    {
        world.social.guild_ui.initial_sync_sent = true;
    }
}

pub(super) fn toggle_guild_panel_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
    result: &mut ShellResult,
) -> bool {
    let guild_hash = if shell
        .loader()
        .by_hash(guild::LEGACY_GUILD_PANEL_HASH)
        .is_some()
    {
        guild::LEGACY_GUILD_PANEL_HASH
    } else {
        guild::GUILD_PANEL_HASH
    };
    toggle_normal_screen(shell, guild_hash, result);
    if result.opened.is_some_and(guild::is_guild_panel_hash)
        || result.closed.is_some_and(guild::is_guild_panel_hash)
    {
        world.social.guild_ui.reset_panel_state();
        if let Some(opened_hash) = result.opened {
            if opened_hash == guild::LEGACY_GUILD_PANEL_HASH {
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == opened_hash)
                {
                    bind_legacy_world_screen(screen, pak_source);
                }
            }
            guild::sync_guild_edit_visibility(
                shell,
                matches!(
                    world.sim.session.guild_view(),
                    jx2_social::GuildPanelView::MemberSummary { .. }
                ),
                world.social.guild_ui.active_tab,
            );
            guild::sync_legacy_online_checkbox(shell, world.social.guild_ui.online_only);
        }
        return true;
    }
    false
}

pub(super) fn open_tong_subscreen_inner(shell: &mut DawnUiShell, hash: u32) -> bool {
    if !guild::is_tong_subscreen_hash(hash) || !shell.open(hash) {
        return false;
    }
    if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == hash) {
        guild::bind_legacy_tong_subscreen_widgets(screen);
    }
    true
}

pub(super) fn handle_offline_trade_open_ui_event(
    event: S2cOpenUiSync,
    ui: &mut offline_trade_panel::OfflineTradeUiState,
    shell: &mut DawnUiShell,
    session: &mut GameSession,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
) {
    if event.ui_id != S2cOpenUiSync::UI_ID_OFFLINE_TRADE {
        return;
    }
    if event.param == 1 {
        session.open_offline_trade_local();
        ui.reset();
        let _ = open_preferred_world_screen(
            shell,
            pak_source,
            audio,
            offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH,
            offline_trade_panel::OFFLINE_TRADE_PANEL_HASH,
            false,
        );
        let view = session.offline_trade_view();
        offline_trade_panel::sync_offline_trade_widgets(shell, &view, ui);
    } else {
        session.offline_trade_reset_local();
        let _ = close_screen_by_hash(shell, offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH);
        let _ = close_screen_by_hash(shell, offline_trade_panel::OFFLINE_TRADE_PANEL_HASH);
        ui.reset();
    }
}

impl ScreenHost {
    pub fn request_trade_with_target(&mut self, target_dw_id: u32) -> Result<(), TradeError> {
        let Some(world) = self.world.as_mut() else {
            return Err(TradeError::Disconnected);
        };
        if !self.game_transport.is_connected() {
            world.economy.trade_ui.status_banner =
                Some(trade::format_trade_error(TradeError::Disconnected));
            return Err(TradeError::Disconnected);
        }
        match world.sim.session.request_trade(target_dw_id) {
            Ok(_) => {
                world.economy.trade_ui.status_banner = None;
                Ok(())
            }
            Err(err) => {
                world.economy.trade_ui.status_banner = Some(trade::format_trade_error(err));
                Err(err)
            }
        }
    }

    pub fn open_stall_manage(&mut self) -> bool {
        if self.shell.has_modal() {
            return false;
        }
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let is_open = self
            .shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_manage_hash(s.hash));
        let changed = if is_open {
            let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_MANAGE_PANEL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, stall::STALL_MANAGE_PANEL_HASH);
            world.sim.session.stall_close_manage();
            world.economy.stall_ui.mark_price_target_item_id = None;
            world.economy.stall_ui.mark_price_draft_copper = 0;
            world.economy.stall_ui.price_modal_edits_synced = None;
            world.economy.stall_ui.status_banner = None;
            true
        } else {
            world.sim.session.stall_open_manage();
            let opened = open_preferred_world_screen(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                stall::LEGACY_STALL_MANAGE_PANEL_HASH,
                stall::STALL_MANAGE_PANEL_HASH,
                false,
            )
            .is_some();
            let view = world.sim.session.seller_stall_view();
            world.economy.stall_ui.banner_draft = view.banner.clone();
            world.economy.stall_ui.status_banner = None;
            stall::sync_manage_banner_edit(&mut self.shell, &view, &mut world.economy.stall_ui);
            let buyer_view = world.sim.session.buyer_stall_view();
            stall::sync_legacy_stall_widgets(
                &mut self.shell,
                &view,
                &buyer_view,
                &mut world.economy.stall_ui,
            );
            opened
        };
        self.sync_legacy_party_hud_visibility();
        changed
    }

    pub fn inspect_stalling_entity(&mut self, seller_dw_id: u32) -> Result<(), StallError> {
        let Some(world) = self.world.as_mut() else {
            return Err(StallError::Disconnected);
        };
        if !self.game_transport.is_connected() {
            world.economy.stall_ui.status_banner =
                Some(stall::format_stall_error(StallError::Disconnected));
            return Err(StallError::Disconnected);
        }
        match world.sim.session.stall_inspect(seller_dw_id) {
            Ok(_) => {
                world.economy.stall_ui.status_banner = None;
                Ok(())
            }
            Err(err) => {
                world.economy.stall_ui.status_banner = Some(stall::format_stall_error(err));
                Err(err)
            }
        }
    }

    pub fn toggle_guild_panel(&mut self) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            return false;
        }
        let mut result = ShellResult::default();
        let toggled = toggle_guild_panel_inner(
            &mut self.shell,
            self.pak_source.as_ref(),
            world,
            &mut result,
        );
        if toggled {
            self.sync_legacy_party_hud_visibility();
        }
        toggled
    }

    /// Opens the Guild panel (if not already open) and triggers initial guild sync once per session/membership.
    pub fn open_guild_panel_and_sync(&mut self) -> bool {
        let connected = self.game_transport.is_connected();
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            return false;
        }
        let already_open = self
            .shell
            .screens()
            .iter()
            .any(|s| guild::is_guild_panel_hash(s.hash));
        if !already_open {
            let mut result = ShellResult::default();
            if !toggle_guild_panel_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                world,
                &mut result,
            ) {
                return false;
            }
        }
        maybe_trigger_initial_guild_sync(world, connected);
        guild::sync_legacy_online_checkbox(&mut self.shell, world.social.guild_ui.online_only);
        self.sync_legacy_party_hud_visibility();
        true
    }

    pub fn open_tong_subscreen(&mut self, hash: u32) -> bool {
        open_tong_subscreen_inner(&mut self.shell, hash)
    }

    pub(super) fn toggle_guild_from_script(&mut self, result: &mut ShellResult) {
        if let Some(world) = self.world.as_mut() {
            let _ =
                toggle_guild_panel_inner(&mut self.shell, self.pak_source.as_ref(), world, result);
            if result.opened.is_some_and(guild::is_guild_panel_hash) {
                maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
            }
        }
    }

    pub(super) fn toggle_world_map_from_script(&mut self, result: &mut ShellResult) {
        if self
            .shell
            .loader()
            .by_hash(crate::world_map::LEGACY_WORLD_MAP_HASH)
            .is_some()
        {
            if close_screen_by_hash(&mut self.shell, crate::world_map::LEGACY_WORLD_MAP_HASH) {
                if let Some(world) = self.world.as_mut() {
                    world.map.world_map_search = crate::world_map::WorldMapSearchState::default();
                    world.map.world_map_tooltips.hide();
                }
                result.closed = Some(crate::world_map::LEGACY_WORLD_MAP_HASH);
            } else {
                open_legacy_world_map(&mut self.shell, self.pak_source.as_ref(), result);
            }
            result.consumed = true;
            result.redraw = true;
        }
    }

    pub(super) fn toggle_regional_map_from_script(&mut self, result: &mut ShellResult) {
        if let Some(world) = self.world.as_mut() {
            if self
                .shell
                .loader()
                .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
                .is_some()
            {
                if !close_legacy_regional_map(&mut self.shell, world, result) {
                    open_legacy_regional_map(
                        &mut self.shell,
                        world,
                        self.pak_source.as_ref(),
                        result,
                    );
                }
            } else {
                world.map.world_map.toggle();
            }
            result.consumed = true;
            result.redraw = true;
        }
    }

    pub(super) fn open_stall_from_script(&mut self, result: &mut ShellResult) {
        if self.open_stall_manage() {
            result.consumed = true;
            result.redraw = true;
        }
    }

    pub(super) fn toggle_trade_from_script(&mut self, result: &mut ShellResult) {
        if self
            .shell
            .screens()
            .iter()
            .any(|s| trade::is_trade_panel_hash(s.hash))
        {
            let _ = close_screen_by_hash(&mut self.shell, trade::LEGACY_TRADE_PANEL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, trade::TRADE_PANEL_HASH);
            result.consumed = true;
            result.redraw = true;
        } else {
            let target_dw_id = self
                .world
                .as_ref()
                .and_then(|world| world.sim.session.sim.world.selected_entity())
                .and_then(|k| self.world.as_ref()?.sim.session.sim.world.get(k))
                .map(|e| e.dw_id);
            match target_dw_id {
                Some(dw_id) => {
                    let _ = self.request_trade_with_target(dw_id);
                    result.consumed = true;
                    result.redraw = true;
                }
                None => {
                    if let Some(world) = self.world.as_mut() {
                        world
                            .sim
                            .session
                            .push_system_message("Select a player to trade with.");
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
            }
        }
    }

    pub(super) fn toggle_storage_from_script(&mut self, result: &mut ShellResult) {
        if self
            .shell
            .screens()
            .iter()
            .any(|s| storage::is_storage_panel_hash(s.hash))
        {
            let _ = close_screen_by_hash(&mut self.shell, storage::LEGACY_STORAGE_PANEL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, storage::STORAGE_PANEL_HASH);
            result.consumed = true;
            result.redraw = true;
        } else {
            let storage_open = self
                .world
                .as_ref()
                .is_some_and(|world| world.sim.session.storage_panel_view().is_open);
            if storage_open {
                let _ = open_preferred_world_screen(
                    &mut self.shell,
                    self.pak_source.as_ref(),
                    self.audio.as_ref(),
                    storage::LEGACY_STORAGE_PANEL_HASH,
                    storage::STORAGE_PANEL_HASH,
                    false,
                );
                result.consumed = true;
                result.redraw = true;
            } else if let Some(world) = self.world.as_mut() {
                world
                    .sim
                    .session
                    .push_system_message("Storage is only available at a storage NPC.");
                result.consumed = true;
                result.redraw = true;
            }
        }
    }
}
