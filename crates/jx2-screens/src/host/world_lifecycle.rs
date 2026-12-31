use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AntiPlugState {
    param0: u16,
    param2: u16,
    selected_index: Option<u8>,
}

impl ScreenHost {
    pub fn open_anti_plug(&mut self, param0: u16, param2: u16) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        world.sim.anti_plug = Some(AntiPlugState {
            param0,
            param2,
            selected_index: None,
        });
        if self.shell.loader().by_hash(LEGACY_ANTI_PLUG_HASH).is_none() {
            return;
        }
        if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            let _ = self.shell.open_full(LEGACY_ANTI_PLUG_HASH, true, false);
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            for (idx, script) in SCRIPT_ANTI_PLUG_SELECT.iter().enumerate() {
                let name = format!("Select{}", idx + 1);
                bind_legacy_widget(screen, &name, WndClass::WndButton, Some(script));
                if let Some(id) = screen.tree.find(&name) {
                    screen.set_button_checked(id, false);
                }
            }
            bind_legacy_widget(
                screen,
                "Qure",
                WndClass::WndButton,
                Some(SCRIPT_ANTI_PLUG_CONFIRM),
            );
        }
    }

    pub(super) fn select_anti_plug_choice(&mut self, choice: u8) {
        if !(1..=8).contains(&choice) {
            return;
        }
        if let Some(world) = self.world.as_mut() {
            if let Some(state) = world.sim.anti_plug.as_mut() {
                state.selected_index = Some(choice);
            }
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            for idx in 1u8..=8 {
                if let Some(id) = screen.tree.find(&format!("Select{idx}")) {
                    screen.set_button_checked(id, idx == choice);
                }
            }
        }
    }

    pub fn confirm_anti_plug(&mut self) {
        let Some(state) = self.world.as_ref().and_then(|w| w.sim.anti_plug) else {
            return;
        };
        let Some(answer_index) = state.selected_index.filter(|&i| (1..=8).contains(&i)) else {
            return;
        };
        let packet = ClientPacket::C2sGamePlugAnti {
            param0: state.param0,
            answer_index,
            param2: state.param2,
        };
        if let Ok(bytes) = self.protocol_dispatcher.encode_c2s(&packet) {
            let _ = self.game_transport.send_frame(bytes.to_vec());
        }
        if let Some(world) = self.world.as_mut() {
            world.sim.anti_plug = None;
        }
        let _ = close_screen_by_hash(&mut self.shell, LEGACY_ANTI_PLUG_HASH);
    }

    /// Returns the `KUiLoading` map-transition overlay state.
    #[must_use]
    pub fn loading_state(&self) -> &KUiLoadingState {
        &self.loading
    }

    /// Returns `true` while the `KUiLoading` overlay is active.
    #[must_use]
    pub fn is_loading_screen_visible(&self) -> bool {
        self.loading.active
    }

    pub(super) fn open_loading_overlay(&mut self) {
        if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LOADING_HASH)
            && self.shell.open_full(LEGACY_LOADING_HASH, false, false)
        {
            if let Some(screen) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_LOADING_HASH)
            {
                self.loading.load_tips_from_screen(screen);
            }
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_LOADING_HASH)
        {
            self.loading.sync_widgets(screen);
        }
    }

    pub(super) fn close_loading_overlay(&mut self) {
        self.world_entry_loading = false;
        self.loading.complete();
        if let Some(id) = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOADING_HASH)
            .map(|s| s.id)
        {
            let _ = self.shell.close(id);
        }
    }

    pub fn attach_world_items(
        &mut self,
        mut session: GameSession,
        vfs: &Vfs,
        tables: Option<ItemAttributeTables>,
    ) -> Result<(), ItemSessionSetupError> {
        session.configure_items(vfs, &default_profile_rooms(), &item_equipment_slots())?;
        if let Err(err) = session.attach_quest_catalog_from_vfs(vfs) {
            tracing::warn!(error = %err, "failed to load quest catalog from VFS");
        }
        let _ = session.attach_world_path_from_vfs(vfs);
        let map_links_by_id = vfs
            .read_file(r"\settings\map_links.ini")
            .ok()
            .map(|bytes| crate::world_map::parse_all_map_links_ini(&bytes))
            .unwrap_or_default();
        let search_catalog = jx2_nav::WorldSearchCatalog::from_vfs(vfs).unwrap_or_default();
        let role_resource =
            crate::role_preview::RoleResourceConfig::from_vfs(vfs).unwrap_or_default();
        let (w, h) = self.shell.viewport();
        let camera = IsometricCamera::new(w.max(1) as u32, h.max(1) as u32);
        let controller = ItemScreenController::new(ROOM_BAG);
        let router = CombatInputRouter::new(ShortcutProfile::new());
        let mut shortcuts = match self.active_world_vfs() {
            Some(arc_vfs) => init_world_shortcuts_with_vfs(arc_vfs),
            None => init_world_shortcuts(vfs),
        };
        let mut loaded_role_script_auto = false;
        if let Some(path) = self.role_ui_config_path.as_deref() {
            match RoleUiConfig::load(path) {
                Ok(role_cfg) if !role_cfg.script_auto_raw.is_empty() => {
                    match shortcuts.apply_script_auto_ini_bytes(&role_cfg.script_auto_raw) {
                        Ok(applied) => loaded_role_script_auto = applied,
                        Err(err) => {
                            tracing::warn!(
                                error = %err,
                                path = %path.display(),
                                "failed to apply UiConfig.ini [ScriptAuto]"
                            );
                        }
                    }
                }
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => {
                    tracing::warn!(
                        error = %err,
                        path = %path.display(),
                        "failed to read UiConfig.ini"
                    );
                }
            }
        }
        if !loaded_role_script_auto {
            if let Some(path) = self.shortcut_ini_path.as_deref() {
                match std::fs::read(path) {
                    Ok(raw_bytes) => {
                        if let Err(err) = shortcuts.apply_script_auto_ini_bytes(&raw_bytes) {
                            tracing::warn!(
                                error = %err,
                                path = %path.display(),
                                "failed to apply shortcut INI overrides"
                            );
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            path = %path.display(),
                            "failed to read shortcut INI"
                        );
                    }
                }
            }
        }
        let initial_shortcut_bytes = (self.role_ui_config_path.is_some()
            || self.shortcut_ini_path.is_some())
        .then(|| shortcuts.export_script_auto_ini_bytes());
        let protect_ui = item_protection::F4ProtectionUiState::for_session(
            &session,
            skill_screen::local_player_dw_id(&session),
        );
        let skill_ui = skill_screen::SkillUiState {
            selector: self.build_skill_tree_popup_selector(None),
            ..Default::default()
        };
        let mut parity = ParityHostStates::default();
        parity.crafting.ensure_loaded_from_vfs(vfs);
        self.world = Some(WorldItems {
            sim: WorldSimState {
                sys_msg_centre: SysMsgCentreState::default(),
                anti_plug: None,
                session,
                router,
                camera,
                tables,
                last_tick_ms: None,
                last_ping_sent_ms: None,
                last_render_frame: None,
                sim_clock_base: Instant::now(),
                sim_elapsed_ms: 0,
                last_common_input_prompt: None,
            },
            map: WorldMapState {
                map_runtime: WorldMapRuntime::new(),
                world_map: crate::world_map::WorldMapOverlay::default(),
                map_links_by_id,
                search_catalog,
                minimap_ctrl: crate::minimap::MinimapControlState::default(),
                input_pos_modal: crate::world_map::InputPosModalState::default(),
                world_map_search: crate::world_map::WorldMapSearchState::default(),
                world_map_tooltips: jx2_ui::TooltipManager::default(),
                cached_radar_meta: RefCell::new(None),
            },
            preview: WorldPreviewState {
                f3_preview: RolePreviewState::new(),
                f3_pet_preview: RolePreviewState::new(),
                ib_preview: RolePreviewState::new(),
                dynamic_views: Vec::new(),
                role_resource,
                last_role_button_body_type: None,
                show_coat: true,
            },
            shortcut: WorldShortcutState {
                shortcuts,
                shortcuts_modified: false,
                initial_shortcut_bytes,
                last_automation_outcome: None,
            },
            viewport: WorldViewportState {
                left_world_move_held: false,
                last_hold_move_ms: 0,
                last_cast_rejection_notice: None,
                hovered_world_target: None,
                panel_item_tooltips: jx2_ui::TooltipManager::default(),
            },
            hud: WorldHudMiscState {
                interactive_bar_expanded: true,
                role_status_show_bar_text: true,
                compose_progress: None,
                switch_assist: false,
                combat_stance: false,
                last_friend_relation_epoch: 0,
                last_master_prentice_epoch: 0,
            },
            economy: WorldEconomyUi {
                controller,
                trade_ui: trade::TradeUiState::default(),
                stall_ui: stall::StallUiState::default(),
                storage_ui: storage::StorageUiState::default(),
                shop_ui: shop::ShopUiState::default(),
                equip_shop_ui: equip_shop_panel::EquipShopUiState::default(),
                offline_trade_ui: offline_trade_panel::OfflineTradeUiState::default(),
                protect_ui,
                lock_op_ext_ui: item_protection::ItemLockOpModalState::default(),
            },
            social: WorldSocialSkillUi {
                skill_ui,
                book_appendix_ui: skill_screen::BookAppendixUiState::default(),
                quest_ui: quest_log::QuestLogUiState::default(),
                chat_ui: chat::ChatUiState::default(),
                party_ui: party::PartyUiState::default(),
                guild_ui: guild::GuildUiState::default(),
                player_menu: None,
                cached_chat_view: RefCell::new(None),
            },
            parity,
        });
        self.drain_shortcut_runtime_outputs();
        Ok(())
    }

    pub fn disconnect_active_sessions(&mut self) {
        let active_path = self
            .role_ui_config_path
            .as_deref()
            .or(self.shortcut_ini_path.as_deref());
        if let (Some(path), Some(world)) = (active_path, self.world.as_ref()) {
            let changed = world.shortcut.shortcuts_modified
                || world
                    .shortcut
                    .initial_shortcut_bytes
                    .as_deref()
                    .is_some_and(|init| {
                        world
                            .shortcut
                            .shortcuts
                            .export_script_auto_ini_bytes()
                            .as_slice()
                            != init
                    });
            if changed || path.exists() {
                if let Err(err) = self.save_shortcut_ini() {
                    tracing::warn!(
                        error = %err,
                        path = %path.display(),
                        "failed to save shortcut INI on disconnect"
                    );
                }
            }
        }
        self.game_transport.disconnect();
        if self.world_entry_loading || self.loading.active {
            self.close_loading_overlay();
        }
        if let Some(world) = self.world.as_mut() {
            let f3_screen = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
            reset_world_on_disconnect(world, f3_screen);
        }
        if let Some(login) = self.login.as_mut() {
            login.bishop.disconnect();
        }
    }

    pub(super) fn poll_game_transport(&mut self) {
        for event in self.game_transport.poll() {
            match event {
                GameTransportEvent::Failed { message, .. } => {
                    tracing::warn!(%message, "GameServer connection failed");
                    if self.world_entry_loading {
                        self.close_loading_overlay();
                    }
                    if let Some(login) = self.login.as_mut() {
                        login.role_select.on_enter_failed(&message);
                        let modal_msg = login.connect_info.strings().get(2).to_string();
                        let _ = open_connect_info_error(
                            &mut self.shell,
                            login,
                            modal_msg,
                            ConnectReturnTarget::RoleSelect,
                        );
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                    }
                }
                GameTransportEvent::Connected { initial_frame, .. } => {
                    tracing::info!(initial_len = initial_frame.len(), "GameServer connected");
                    let Some((vfs, tables)) = self
                        .world_bootstrap
                        .as_ref()
                        .map(|b| (Arc::clone(&b.vfs), b.tables.clone()))
                    else {
                        self.game_transport.disconnect();
                        if self.world_entry_loading {
                            self.close_loading_overlay();
                        }
                        if let Some(login) = self.login.as_mut() {
                            login
                                .role_select
                                .on_enter_failed("WORLD DATA NOT CONFIGURED");
                            let modal_msg = login.connect_info.strings().get(2).to_string();
                            let _ = open_connect_info_error(
                                &mut self.shell,
                                login,
                                modal_msg,
                                ConnectReturnTarget::RoleSelect,
                            );
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| is_role_select_hash(s.hash))
                            {
                                login.role_select.sync_widgets(screen);
                            }
                        }
                        continue;
                    };

                    let init_result: Result<(), String> = (|| {
                        let registry = if let Some(existing) = self.shared_npc_res.get() {
                            Arc::clone(existing)
                        } else {
                            let loaded = Arc::new(
                                NpcResRegistry::load_from_vfs(&vfs).map_err(|e| e.to_string())?,
                            );
                            let _ = self.shared_npc_res.set(Arc::clone(&loaded));
                            loaded
                        };
                        let sim = WorldSimulation::with_shared_registry(Arc::clone(&vfs), registry)
                            .map_err(|e| e.to_string())?;
                        let session = GameSession::new(sim);
                        self.attach_world_items(session, &vfs, tables)
                            .map_err(|e| e.to_string())
                    })();

                    if let Err(err) = init_result {
                        tracing::warn!(%err, "world init failed");
                        self.game_transport.disconnect();
                        self.world = None;
                        if self.world_entry_loading {
                            self.close_loading_overlay();
                        }
                        if let Some(login) = self.login.as_mut() {
                            login
                                .role_select
                                .on_enter_failed(&format!("WORLD INIT FAILED: {err}"));
                            let modal_msg = login.connect_info.strings().get(4).to_string();
                            let _ = open_connect_info_error(
                                &mut self.shell,
                                login,
                                modal_msg,
                                ConnectReturnTarget::RoleSelect,
                            );
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| is_role_select_hash(s.hash))
                            {
                                login.role_select.sync_widgets(screen);
                            }
                        }
                        continue;
                    }

                    let mut docs = world_item_layouts();
                    let mut has_legacy_paks = false;
                    let mut legacy_f5_assets = None;
                    if let Some(source) = self.pak_source.as_ref() {
                        has_legacy_paks = true;
                        let borrowed = source.borrow();
                        let archives = borrowed.archives();
                        if let Ok(legacy_loader) = LayoutLoader::from_archive_hashes(
                            &[LEGACY_SYSTEM_MENU_HASH, LEGACY_OPTIONS_HASH],
                            archives,
                        ) {
                            docs.extend(legacy_loader.layouts().iter().cloned());
                        }
                        if let Some(doc) = load_optional_layout(archives, LEGACY_LOADING_HASH) {
                            docs.push(doc);
                        }
                        if let Some(doc) = load_optional_layout(archives, LEGACY_CONNECT_INFO_HASH)
                        {
                            docs.push(prepare_legacy_connect_info_layout(&doc));
                        }
                        let (world_legacy_docs, f5_assets) = load_legacy_world_layouts(archives);
                        docs.extend(world_legacy_docs);
                        legacy_f5_assets = f5_assets;
                    }
                    let mut world_loader = LayoutLoader::from_docs(docs);
                    world_loader.set_exact_width_overrides(has_legacy_paks);
                    let mut world_shell = DawnUiShell::new(
                        world_loader,
                        self.shell.viewport(),
                        Box::new(MemoryClipboard::default()),
                    );
                    if let Some(source) = self.pak_source.as_ref() {
                        world_shell.set_sprite_dimensions(Box::new(Rc::clone(source)));
                    }
                    if let Some(audio) = self.audio.as_ref() {
                        world_shell.set_sfx_sink(audio.ui_sfx_sink());
                    }
                    self.shell = world_shell;
                    self.legacy_f5_assets = legacy_f5_assets;
                    ensure_chat_panel_open(&mut self.shell, self.pak_source.as_ref());
                    ensure_quickbar_open(&mut self.shell, self.pak_source.as_ref());
                    if self.world_entry_loading
                        && self
                            .world
                            .as_ref()
                            .is_some_and(|w| !w.sim.session.sync_end_received())
                    {
                        self.open_loading_overlay();
                    }
                    let prev_active = self
                        .world
                        .as_ref()
                        .and_then(|world| world.social.skill_ui.selector.active);
                    let next_selector = self.build_skill_tree_popup_selector(prev_active);
                    if let Some(world) = self.world.as_mut() {
                        world.social.skill_ui.selector = next_selector;
                        let _ = world.sim.session.feed_tcp_frame(&initial_frame);
                        sync_legacy_f5_route_layout(
                            &mut self.shell,
                            world,
                            self.legacy_f5_assets.as_ref(),
                            self.pak_source.as_ref(),
                        );
                        sync_role_button_sprite(&mut self.shell, world);
                    }
                    if let Some(login) = self.login.as_mut() {
                        login.connect_info.hide();
                        login.bishop.disconnect();
                    }
                }
                GameTransportEvent::Frame { payload, .. } => {
                    if let Some(world) = self.world.as_mut() {
                        let _ = world.sim.session.feed_tcp_frame(&payload);
                        sync_legacy_f5_route_layout(
                            &mut self.shell,
                            world,
                            self.legacy_f5_assets.as_ref(),
                            self.pak_source.as_ref(),
                        );
                    }
                }
                GameTransportEvent::Disconnected { reason, .. } => {
                    if self.world_entry_loading {
                        self.close_loading_overlay();
                    }
                    self.on_game_transport_disconnected(&reason);
                }
            }
        }
    }

    pub(super) fn tick_world_simulation_and_outbound(
        &mut self,
        now_ms: u32,
        on_panel_and_hud_syncs: impl FnOnce(&mut Self, u32),
    ) {
        let active_vfs = self.active_world_vfs().cloned();
        let dt_ms = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            let refresh_epoch = world.sim.session.guild_base_refresh_epoch();
            if refresh_epoch != world.social.guild_ui.last_base_refresh_epoch {
                world.social.guild_ui.last_base_refresh_epoch = refresh_epoch;
                world.social.guild_ui.status_banner = None;
            }
            let dt_ms = world
                .sim
                .last_tick_ms
                .map_or(0, |prev| now_ms.saturating_sub(prev));
            world.sim.last_tick_ms = Some(now_ms);
            let raw_dt = Duration::from_millis(u64::from(dt_ms));
            let clamped_dt = Duration::from_millis(u64::from(dt_ms.min(250)));

            let vfs_ref = active_vfs.as_deref();
            let subworld_id = world.sim.session.sim.world.subworld.subworld_id;
            if subworld_id != 0 {
                if world.map.map_runtime.active_map_id() != Some(subworld_id)
                    || world.sim.session.sim.world.obstacle_grid.is_none()
                {
                    let initial_mps =
                        local_player_mps(&world.sim.session)
                            .or_else(|| {
                                world.sim.session.sim.world.subworld.center_region.map(|r| {
                                    WorldMpsCoord::new_2d(r.rx * 512 + 256, r.ry * 1024 + 512)
                                })
                            })
                            .unwrap_or_else(|| WorldMpsCoord::new_2d(0, 0));
                    if !self.world_entry_loading
                        && world.map.map_runtime.active_map_id() != Some(subworld_id)
                        && vfs_ref.is_some()
                        && !world.map.map_runtime.has_failed_vfs_load(subworld_id)
                    {
                        self.loading.begin_map_transition(subworld_id, "");
                        if !self
                            .shell
                            .screens()
                            .iter()
                            .any(|s| s.hash == LEGACY_LOADING_HASH)
                            && self.shell.open_full(LEGACY_LOADING_HASH, false, false)
                        {
                            if let Some(screen) = self
                                .shell
                                .screens()
                                .iter()
                                .find(|s| s.hash == LEGACY_LOADING_HASH)
                            {
                                self.loading.load_tips_from_screen(screen);
                            }
                        }
                    }
                    let _ = world.map.map_runtime.load_map_if_changed(
                        vfs_ref,
                        subworld_id,
                        initial_mps,
                        &mut world.sim.session.sim.world,
                    );
                    world.sim.last_render_frame = None;
                }
                if let Some(audio) = self.audio.as_mut() {
                    if audio.active_map_id() != Some(subworld_id) {
                        audio.stop_world_loops();
                        audio.on_map_changed(subworld_id);
                    }
                }
            }

            world.sim.sim_elapsed_ms = world.sim.sim_elapsed_ms.saturating_add(u64::from(dt_ms));
            let sim_now =
                world.sim.sim_clock_base + Duration::from_millis(world.sim.sim_elapsed_ms);
            let frame_dt_ms = world.sim.session.step_simulated(raw_dt, sim_now);
            sync_shortcut_runtime_context(world);
            // Sync camera to post-tick focus before snapshot collection so frustum culling and
            // entity overlays are computed once against the final viewport.
            sync_world_camera_to_local_player(world);
            let mut frame = world.sim.last_render_frame.take().unwrap_or_default();
            world
                .sim
                .session
                .collect_render_frame_into(&world.sim.camera, frame_dt_ms, &mut frame);
            if let Some(audio) = self.audio.as_mut() {
                // Sync the 2D listener to the post-simulation player position before spatial SFX dispatch.
                let listener_mps = local_player_visual_mps(&world.sim.session);
                audio.tick(clamped_dt, listener_mps);
                audio.play_missile_events(&frame.missile_audio_events);
                audio.play_skill_audio_events(&frame.skill_audio_events);
                audio.play_npc_action_audio_events(&frame.npc_action_audio_events);
                audio.on_weather_changed(frame.weather);
                audio.play_game_audio_events(&frame.game_audio_events);
            }

            let outcome = world.sim.session.take_automation_outcome();
            if !outcome.is_empty() {
                world.shortcut.last_automation_outcome = Some(outcome);
            }

            world.sim.last_render_frame = Some(frame);

            if !self.world_entry_loading && self.loading.active {
                self.loading.tick(dt_ms);
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == LEGACY_LOADING_HASH)
                {
                    self.loading.sync_widgets(screen);
                }
                let map_ready = world.map.map_runtime.active_map_id() == Some(subworld_id)
                    && world.map.map_runtime.region_grid().is_some();
                let map_load_blocked = subworld_id == 0
                    || vfs_ref.is_none()
                    || world.map.map_runtime.has_failed_vfs_load(subworld_id);
                if map_ready || map_load_blocked {
                    self.loading.complete();
                    if let Some(id) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_LOADING_HASH)
                        .map(|s| s.id)
                    {
                        let _ = self.shell.close(id);
                    }
                }
            }

            if let Some(local_mps) = local_player_mps(&world.sim.session) {
                let _ = world.map.map_runtime.update_focus_regions(
                    vfs_ref,
                    local_mps,
                    &mut world.sim.session.sim.world,
                );
            }
            dt_ms
        };

        // Held movement and script actions can enqueue packets for this tick.
        on_panel_and_hud_syncs(self, dt_ms);

        if self.game_transport.is_connected() {
            if let Some(world) = self.world.as_mut() {
                for packet in world.sim.session.drain_sendable_outbound_packets() {
                    match self.protocol_dispatcher.encode_c2s(&packet) {
                        Ok(bytes) => {
                            let (opcode, len) = (packet.opcode(), bytes.len());
                            if matches!(
                                packet,
                                ClientPacket::SyncTime { .. } | ClientPacket::NpcCommandSync(_)
                            ) {
                                tracing::debug!(opcode, len, "C2S sent");
                            } else {
                                tracing::info!(opcode, len, "C2S sent");
                            }
                            if self.game_transport.send_frame(bytes.to_vec()) {
                                if tracing::enabled!(target: "jx2::combat_trace", tracing::Level::DEBUG)
                                {
                                    if let ClientPacket::NpcCommandSync(cmd) = &packet {
                                        if let Some(attack) = cmd.decode_attack() {
                                            tracing::debug!(
                                                target: "jx2::combat_trace",
                                                tick = world.sim.session.sim.world.current_tick,
                                                skill_id = attack.skill_id,
                                                skill_level = attack.skill_level,
                                                target = ?attack.target,
                                                "combat_attack_enqueued"
                                            );
                                        }
                                    }
                                }
                            } else {
                                tracing::warn!(opcode, "C2S dropped: GameServer channel closed");
                            }
                        }
                        Err(err) => {
                            tracing::warn!(opcode = packet.opcode(), ?err, "C2S encode failed")
                        }
                    }
                }
                // Keepalive fires 3s after SyncEnd (`z_unpacked.exe` 0x0048a038).
                // See `docs/evidence/gameserver-s2c-demux-and-handshake.md` §4.
                if world.sim.session.sync_end_received() {
                    match world.sim.last_ping_sent_ms {
                        None => {
                            world.sim.last_ping_sent_ms = Some(now_ms);
                        }
                        Some(last) if now_ms.saturating_sub(last) >= KEEPALIVE_INTERVAL_MS => {
                            if let Ok(bytes) =
                                self.protocol_dispatcher
                                    .encode_c2s(&ClientPacket::SyncTime {
                                        client_tick: now_ms,
                                    })
                            {
                                if self.game_transport.send_frame(bytes.to_vec()) {
                                    world.sim.last_ping_sent_ms = Some(now_ms);
                                }
                            }
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }

    pub fn set_shortcut_ini_path(&mut self, path: PathBuf) {
        self.shortcut_ini_path = Some(path);
    }

    /// Sets the per-role `UserData/<role_dir>/UiConfig.ini` path for `[ScriptAuto]` persistence (public API for FEAT-03).
    pub fn set_role_ui_config_path(&mut self, path: PathBuf) {
        self.role_ui_config_path = Some(path);
    }

    pub fn apply_shortcut_ini_bytes(&mut self, raw_bytes: &[u8]) -> Result<bool, ScriptError> {
        let Some(world) = self.world.as_mut() else {
            return Ok(false);
        };
        let applied = world
            .shortcut
            .shortcuts
            .apply_script_auto_ini_bytes(raw_bytes)?;
        if applied {
            world.shortcut.shortcuts_modified = true;
        }
        self.drain_shortcut_runtime_outputs();
        Ok(applied)
    }

    pub fn apply_shortcut_ini(&mut self, ini_text: &str) -> Result<bool, ScriptError> {
        self.apply_shortcut_ini_bytes(ini_text.as_bytes())
    }

    pub fn export_shortcut_ini(&self) -> Option<String> {
        self.world
            .as_ref()
            .map(|world| world.shortcut.shortcuts.export_script_auto_ini())
    }

    pub fn export_shortcut_ini_bytes(&self) -> Option<Vec<u8>> {
        self.world
            .as_ref()
            .map(|world| world.shortcut.shortcuts.export_script_auto_ini_bytes())
    }

    /// Persist `[ScriptAuto]` atomically (`.tmp` + rename), preserving non-`[ScriptAuto]` sections verbatim.
    pub fn save_shortcut_ini(&self) -> std::io::Result<bool> {
        let Some(script_auto_bytes) = self.export_shortcut_ini_bytes() else {
            return Ok(false);
        };
        if let Some(path) = self.role_ui_config_path.as_deref() {
            let role_cfg = match RoleUiConfig::load(path) {
                Ok(cfg) => cfg,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => RoleUiConfig::default(),
                Err(err) => return Err(err),
            };
            role_cfg
                .with_script_auto(script_auto_bytes)
                .save_atomic(path)?;
            return Ok(true);
        }
        let Some(path) = self.shortcut_ini_path.as_deref() else {
            return Ok(false);
        };
        let payload = match std::fs::read(path) {
            Ok(existing) => merge_script_auto_section(&existing, &script_auto_bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => script_auto_bytes,
            Err(err) => return Err(err),
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);
        if let Err(err) = std::fs::write(&tmp_path, &payload) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
        if let Err(err) = std::fs::rename(&tmp_path, path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
        Ok(true)
    }

    pub(super) fn drain_shortcut_runtime_outputs(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let (say_log, talk_log, local_news, played_sfx) = {
            let mut ws = world.shortcut.shortcuts.world_state_mut();
            (
                std::mem::take(&mut ws.say_log),
                std::mem::take(&mut ws.talk_log),
                std::mem::take(&mut ws.local_news),
                std::mem::take(&mut ws.played_sfx),
            )
        };
        for msg in say_log {
            world.sim.session.push_system_message(msg);
        }
        for pages in talk_log {
            world.sim.session.push_system_message(pages.join(" | "));
        }
        for news in local_news {
            world.sim.session.push_local_news(news);
        }
        if let Some(audio) = self.audio.as_ref() {
            for ev in played_sfx {
                if let Some(name) = ev.name.as_deref() {
                    let _ = audio.audio().borrow_mut().play_sfx(name);
                } else if ev.sfx_id >= 0 {
                    audio.play_game_sfx(ev.sfx_id as u32);
                }
            }
        }
        world
            .sim
            .session
            .set_banned_channels(world.shortcut.shortcuts.registry().banned_channels());
        let ui = world.shortcut.shortcuts.ui_state();
        world.social.chat_ui.script_chat_font_size = Some(ui.chat_font_size);
        world.social.chat_ui.script_channel_colors.clear();
        for (channel_name, (fg, _bg)) in &ui.channel_text_colors {
            if let Some(rgb) = chat::parse_script_rgb(fg) {
                world
                    .social
                    .chat_ui
                    .script_channel_colors
                    .insert(channel_name.clone(), rgb);
            }
        }
        world.parity.bounty.emote_templates.clear();
        for binding in ui.emotes.values() {
            if !binding.key.trim().is_empty() {
                world.parity.bounty.emote_templates.insert(
                    binding.key.trim().to_ascii_lowercase(),
                    binding.message.clone(),
                );
            }
            if !binding.command.trim().is_empty() {
                world.parity.bounty.emote_templates.insert(
                    binding.command.trim().to_ascii_lowercase(),
                    binding.message.clone(),
                );
            }
        }
    }
}

pub(super) fn sync_shortcut_runtime_context(world: &mut WorldItems) {
    let map_id = world.sim.session.sim.world.subworld.subworld_id as i32;
    if let Some(pos) = local_player_mps(&world.sim.session) {
        world
            .shortcut
            .shortcuts
            .set_player_pos(pos.x, pos.y, map_id);
    }
    world.shortcut.shortcuts.set_player_map_id(map_id);
    let chat_view = world.sim.session.chat_view();
    if let Some(w) = chat_view.recent_whispers.first() {
        world.shortcut.shortcuts.set_recent_player_name(w.clone());
    }
    if let Some(ch) = world.social.chat_ui.resolved_channel(&chat_view) {
        world
            .shortcut
            .shortcuts
            .set_current_channel_name(ch.name.clone());
    }
}

pub(super) fn sync_world_camera_to_local_player(world: &mut WorldItems) {
    if let Some(visual_mps) = local_player_visual_mps(&world.sim.session) {
        let local_z = world
            .sim
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.sim.session.sim.world.get(key))
            .map_or(0, |local| local.map_z);
        world
            .map
            .map_runtime
            .sync_camera(&mut world.sim.camera, visual_mps, local_z);
        return;
    }

    let fallback = world.map.map_runtime.region_grid().map(|grid| {
        if let Some(r) = world.sim.session.sim.world.subworld.center_region {
            ((r.rx * 512 + 256) as f32, (r.ry * 1024 + 512) as f32)
        } else {
            let wor = grid.wor();
            (
                (((wor.rect_left + wor.rect_right) / 2) * 512 + 256) as f32,
                (((wor.rect_top + wor.rect_bottom) / 2) * 1024 + 512) as f32,
            )
        }
    });
    if let Some(fallback) = fallback {
        world
            .map
            .map_runtime
            .sync_camera(&mut world.sim.camera, fallback, 0);
    }
}

fn merge_script_auto_section(existing: &[u8], script_auto_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(existing.len() + script_auto_bytes.len());
    let mut in_script_auto = false;
    let mut replaced = false;

    for raw_line in existing.split_inclusive(|&b| b == b'\n') {
        if let Some(sec_name) = parse_ini_section_header(raw_line) {
            if sec_name.eq_ignore_ascii_case(b"ScriptAuto") {
                in_script_auto = true;
                if !replaced {
                    out.extend_from_slice(script_auto_bytes);
                    replaced = true;
                }
                continue;
            }
            if in_script_auto {
                in_script_auto = false;
                if !out.is_empty() && !out.ends_with(b"\n\n") && !out.ends_with(b"\r\n\r\n") {
                    out.push(b'\n');
                }
            }
            out.extend_from_slice(raw_line);
        } else if !in_script_auto {
            out.extend_from_slice(raw_line);
        }
    }

    if !replaced {
        if !out.is_empty() {
            if !out.ends_with(b"\n") {
                out.push(b'\n');
            }
            if !out.ends_with(b"\n\n") && !out.ends_with(b"\r\n\r\n") {
                out.push(b'\n');
            }
        }
        out.extend_from_slice(script_auto_bytes);
    }

    out
}

fn parse_ini_section_header(line: &[u8]) -> Option<&[u8]> {
    let mut trimmed = trim_ascii_bytes(line);
    while let Some(rest) = trimmed.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        trimmed = trim_ascii_bytes(rest);
    }
    let inner = trimmed.strip_prefix(b"[")?.strip_suffix(b"]")?;
    Some(trim_ascii_bytes(inner))
}

fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

pub(super) fn reset_world_on_disconnect(
    world: &mut WorldItems,
    mut f3_screen: Option<&mut OpenScreen>,
) {
    world.social.guild_ui.initial_sync_sent = false;
    world.parity.reset();
    world.sim.session.reset_parity_state();
    world.sim.last_ping_sent_ms = None;
    world.sim.session.reset_movement_state();
    world.sim.session.clear_friend_relations();
    world.sim.session.clear_master_prentice();
    world.hud.last_friend_relation_epoch = world.sim.session.friend_relation_epoch();
    world.hud.last_master_prentice_epoch = world.sim.session.master_prentice_epoch();
    world
        .economy
        .controller
        .set_f3_master_prentice_enabled(f3_screen.as_deref_mut(), false);
    world
        .economy
        .controller
        .set_f3_marriage_enabled(f3_screen, false);
}
