use super::*;

use super::world_social_scripts::{is_social_script, PendingSocialScripts};

impl ScreenHost {
    pub(super) fn handle_world_ui_scripts(
        &mut self,
        result: &mut ShellResult,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        pending_toggle_stall_manage: &mut bool,
        pending_trade_invite: &mut Option<u32>,
        pending_stall_inspect: &mut Option<u32>,
    ) {
        if self.world.is_none() {
            return;
        }
        let is_handled = |s: &str| {
            matches!(
                s,
                SCRIPT_F3_CLOSE
                    | SCRIPT_F3_TAB_0
                    | SCRIPT_F3_TAB_1
                    | SCRIPT_F3_TAB_2
                    | SCRIPT_F3_TAB_3
                    | SCRIPT_F3_TAB_4
                    | SCRIPT_F3_TITLE_DROPDOWN
                    | SCRIPT_F3_TURN_LEFT
                    | SCRIPT_F3_TURN_RIGHT
                    | SCRIPT_F3_TOGGLE_COAT
                    | SCRIPT_F4_CLOSE
                    | SCRIPT_F4_EXT_CLOSE
                    | SCRIPT_F4_OPEN_F3
                    | SCRIPT_F4_EX_BAG
                    | SCRIPT_F4_EXT_PREV_PAGE
                    | SCRIPT_F4_EXT_NEXT_PAGE
                    | SCRIPT_F4_SORT
                    | SCRIPT_F4_SORT_CONFIRM
                    | SCRIPT_F4_SEPARATE_ITEM
                    | SCRIPT_F4_SORT_CANCEL
                    | SCRIPT_F4_STALL
                    | SCRIPT_F4_LOCK
                    | SCRIPT_F4_LOCK_OP_CLOSE
                    | SCRIPT_F4_LOCK_OP_UNLOCK
                    | SCRIPT_F3_FORCE_UNLOCK
                    | SCRIPT_F3_ITEM_UNLOCKING
                    | SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK
                    | SCRIPT_F4_PASSWORD
                    | skill_screen::SCRIPT_F5_CLOSE
                    | skill_screen::SCRIPT_F5_BGBTN_10
                    | skill_screen::SCRIPT_F5_BGBTN_11
                    | skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE
                    | skill_screen::SCRIPT_F5_LIVE_FORWARD
                    | skill_screen::SCRIPT_F5_LIVE_BACK
                    | skill_screen::SCRIPT_F5_BOOK_ADD_POINT
                    | skill_screen::SCRIPT_F5_SUB_BOOK_ADD_POINT
                    | skill_screen::SCRIPT_F5_BOOK_UP
                    | skill_screen::SCRIPT_F5_BOOK_DOWN
                    | skill_screen::SCRIPT_F5_SUB_BOOK_UP
                    | skill_screen::SCRIPT_F5_SUB_BOOK_DOWN
                    | skill_screen::SCRIPT_BOOK_APPENDIX_CLOSE
                    | skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT
                    | skill_screen::SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT
                    | skill_screen::SCRIPT_BOOK_APPENDIX_AUTO_READ
                    | skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_NEW
                    | skill_screen::SCRIPT_LEVEL_PICKER_CLOSE
                    | skill_screen::SCRIPT_QB_PREV_PAGE
                    | skill_screen::SCRIPT_QB_NEXT_PAGE
                    | skill_screen::SCRIPT_QB_EXPAND
                    | skill_screen::SCRIPT_QB_LOCK
                    | skill_screen::SCRIPT_QB_UNLOCK
                    | crate::minimap::SCRIPT_MINIMAP_LARGE
                    | crate::minimap::SCRIPT_WORLD_MAP_OPEN
                    | crate::world_map::SCRIPT_MINIMAP_SMALL
                    | crate::world_map::SCRIPT_WORLD_MAP_CLOSE
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTIONS
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_1
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_2
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_3
                    | crate::minimap::SCRIPT_MINIMAP_FLAG
                    | crate::minimap::SCRIPT_MINIMAP_DES_POS
                    | crate::minimap::SCRIPT_MINIMAP_PAN
                    | crate::world_map::SCRIPT_REGIONAL_PAN_UP
                    | crate::world_map::SCRIPT_REGIONAL_PAN_DOWN
                    | crate::world_map::SCRIPT_REGIONAL_PAN_LEFT
                    | crate::world_map::SCRIPT_REGIONAL_PAN_RIGHT
                    | crate::world_map::SCRIPT_WORLD_MAP_INPUT_POS
                    | crate::world_map::SCRIPT_INPUT_POS_OK
                    | quest_log::SCRIPT_QUEST_CLOSE
                    | quest_log::SCRIPT_QUEST_SCROLL_UP
                    | quest_log::SCRIPT_QUEST_SCROLL_DOWN
                    | quest_log::SCRIPT_QUEST_HELP
                    | quest_log::SCRIPT_QUEST_DETAIL_SCROLL_UP
                    | quest_log::SCRIPT_QUEST_DETAIL_SCROLL_DOWN
                    | quest_log::SCRIPT_QUEST_SCROLL_INDEX
                    | quest_log::SCRIPT_QUEST_LIST_SCROLL
                    | quest_log::SCRIPT_QUEST_STEP_SCROLL
                    | quest_log::SCRIPT_QUEST_CANCEL_CONFIRM
                    | quest_log::SCRIPT_QUEST_CANCEL_DISMISS
                    | role_status_hud::SCRIPT_ROLE_STATUS_TOGGLE_TEXT
                    | SCRIPT_CONNECT_INFO_CONFIRM
                    | SCRIPT_CONNECT_INFO_CANCEL
            ) || is_social_script(s)
                || skill_screen::SCRIPT_F5_TABS.contains(&s)
                || s.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SPEED_PREFIX)
                || s.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_PREFIX)
                || skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS.contains(&s)
        };
        let mut pending_script_cmds: Vec<ScriptHostCommand> = Vec::new();
        fn strip_open_target(name: &str) -> &str {
            name.strip_prefix("[[")
                .and_then(|s| s.strip_suffix("]]"))
                .unwrap_or(name)
        }
        let is_skillbar_open = |action: &UiAction| match action {
            UiAction::OpenScreen(name) => matches!(
                classify_open_target(strip_open_target(name)),
                OpenTarget::LeftSkill
                    | OpenTarget::RightSkill
                    | OpenTarget::Bounty
                    | OpenTarget::Battlefield
                    | OpenTarget::ParadeItem
                    | OpenTarget::Arena
            ),
            _ => false,
        };
        for action in &result.actions {
            if let UiAction::OpenScreen(name) = action {
                let stripped = strip_open_target(name);
                if matches!(
                    classify_open_target(stripped),
                    OpenTarget::LeftSkill
                        | OpenTarget::RightSkill
                        | OpenTarget::Bounty
                        | OpenTarget::Battlefield
                        | OpenTarget::ParadeItem
                        | OpenTarget::Arena
                ) {
                    pending_script_cmds.push(ScriptHostCommand::OpenWindow {
                        target: stripped.to_owned(),
                        args: Vec::new(),
                    });
                }
            }
        }
        if !pending_script_cmds.is_empty() {
            result.actions.retain(|action| !is_skillbar_open(action));
            result.consumed = true;
            result.redraw = true;
        }

        let tokens: Vec<String> = result
            .actions
            .iter()
            .filter_map(|action| match action {
                UiAction::RunScript(s) if is_handled(s) => Some(s.clone()),
                _ => None,
            })
            .collect();
        if tokens.is_empty() {
            if !pending_script_cmds.is_empty() {
                self.apply_script_commands(pending_script_cmds, result, now_ms);
            }
            return;
        }
        result
            .actions
            .retain(|action| !matches!(action, UiAction::RunScript(s) if is_handled(s)));
        result.scripts.retain(|s| !is_handled(s));
        result.consumed = true;
        result.redraw = true;
        let mut social = PendingSocialScripts::new(pending_trade_invite, pending_stall_inspect);
        for token in tokens {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            match token.as_str() {
                SCRIPT_CONNECT_INFO_CONFIRM | SCRIPT_CONNECT_INFO_CANCEL => {
                    pending_script_cmds.push(ScriptHostCommand::ExitToLogin);
                }
                s if social.queue_anti_plug(s) => {}
                SCRIPT_F3_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F3_FRAME_HASH) {
                        result.closed = Some(LEGACY_F3_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, F3_EQUIPMENT_HASH) {
                        result.closed = Some(F3_EQUIPMENT_HASH);
                    }
                }
                SCRIPT_F3_TAB_0 | SCRIPT_F3_TAB_1 | SCRIPT_F3_TAB_2 | SCRIPT_F3_TAB_3
                | SCRIPT_F3_TAB_4 => {
                    let tab = match token.as_str() {
                        SCRIPT_F3_TAB_0 => 0,
                        SCRIPT_F3_TAB_1 => 1,
                        SCRIPT_F3_TAB_2 => 2,
                        SCRIPT_F3_TAB_3 => 3,
                        _ => 4,
                    };
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                    {
                        world.economy.controller.set_f3_tab(screen, tab);
                        if tab == 1 {
                            world
                                .economy
                                .controller
                                .sync_f3_tab1_edit_nickname(screen, &world.sim.session);
                        }
                    }
                }
                SCRIPT_F3_TITLE_DROPDOWN => {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                    {
                        world.economy.controller.toggle_title_dropdown(screen);
                        result.redraw = true;
                    }
                }
                t if skill_screen::SCRIPT_F5_TABS.contains(&t) => {
                    let tab = skill_screen::SCRIPT_F5_TABS
                        .iter()
                        .position(|&s| s == t)
                        .unwrap_or(0) as u8;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
                    {
                        skill_screen::set_f5_tab(&mut world.social.skill_ui, screen, tab);
                    }
                    skill_screen::sync_legacy_f5_book_widgets(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        Some(metrics),
                    );
                    if tab == 2 {
                        if open_legacy_book_appendix(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            &world.social.book_appendix_ui,
                        ) {
                            result.opened = Some(skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                        }
                    } else {
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                        );
                    }
                    let _ = clear_pending_skill_drag(&mut self.shell, &mut world.social.skill_ui);
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui);
                }
                SCRIPT_F3_TURN_LEFT => {
                    world
                        .preview
                        .f3_preview
                        .turn_left(ROLE_PREVIEW_CLICK_TURN_RAD);
                }
                SCRIPT_F3_TURN_RIGHT => {
                    world
                        .preview
                        .f3_preview
                        .turn_right(ROLE_PREVIEW_CLICK_TURN_RAD);
                }
                SCRIPT_F3_TOGGLE_COAT => {
                    world.preview.show_coat = !world.preview.show_coat;
                }
                role_status_hud::SCRIPT_ROLE_STATUS_TOGGLE_TEXT => {
                    world.hud.role_status_show_bar_text = !world.hud.role_status_show_bar_text;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH)
                    {
                        role_status_hud::sync_role_status_bar_text_visibility(
                            screen,
                            world.hud.role_status_show_bar_text,
                        );
                    }
                }
                SCRIPT_F4_CLOSE => {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_INVENTORY_HASH) {
                        result.closed = Some(LEGACY_F4_INVENTORY_HASH);
                    } else if close_screen_by_hash(&mut self.shell, F4_INVENTORY_HASH) {
                        result.closed = Some(F4_INVENTORY_HASH);
                    }
                }
                SCRIPT_F4_EXT_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH) {
                        result.closed = Some(LEGACY_F4_EXT_BAG_HASH);
                    }
                }
                SCRIPT_F4_OPEN_F3 => {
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
                SCRIPT_F4_EX_BAG => {
                    if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_F4_EXT_BAG_HASH)
                        .is_some()
                    {
                        toggle_normal_screen(&mut self.shell, LEGACY_F4_EXT_BAG_HASH, result);
                        if result.opened == Some(LEGACY_F4_EXT_BAG_HASH) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
                            {
                                bind_legacy_world_screen(screen, self.pak_source.as_ref());
                            }
                        }
                    }
                }
                SCRIPT_F4_EXT_PREV_PAGE | SCRIPT_F4_EXT_NEXT_PAGE => {
                    let delta = if token == SCRIPT_F4_EXT_PREV_PAGE {
                        -1
                    } else {
                        1
                    };
                    let visible_rows = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
                        .and_then(|s| ext_bag_visible_rows(&s.tree))
                        .unwrap_or(6);
                    let pages = world
                        .economy
                        .controller
                        .ext_bag_pages(&world.sim.session, visible_rows);
                    world.economy.controller.step_ext_bag_page(delta, pages);
                }
                SCRIPT_F4_SORT => {
                    if !self.shell.has_modal() {
                        let modal_hash =
                            if self.shell.loader().by_hash(LEGACY_PROMPT_HASH).is_some() {
                                LEGACY_PROMPT_HASH
                            } else {
                                F4_SORT_CONFIRM_MODAL_HASH
                            };
                        if self.shell.open_modal(modal_hash) {
                            if modal_hash == LEGACY_PROMPT_HASH {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .rev()
                                    .find(|s| s.hash == LEGACY_PROMPT_HASH)
                                {
                                    bind_legacy_f4_sort_prompt(screen);
                                }
                            }
                            result.opened = Some(modal_hash);
                            world.social.skill_ui.hovered_skill = None;
                            world.social.skill_ui.hovered_book_appendix = None;
                        }
                    }
                }
                SCRIPT_F4_SORT_CONFIRM => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH) {
                        result.closed = Some(LEGACY_PROMPT_HASH);
                    }
                    let _ = world.sim.session.request_bag_sort();
                }
                SCRIPT_F4_SORT_CANCEL => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH) {
                        result.closed = Some(LEGACY_PROMPT_HASH);
                    }
                }
                SCRIPT_F4_SEPARATE_ITEM => {
                    if !self.shell.has_modal() {
                        open_selected_split(&mut self.shell, world, ROOM_BAG, result);
                    }
                }
                SCRIPT_F4_STALL => {
                    *pending_toggle_stall_manage = true;
                }
                SCRIPT_F4_LOCK => {
                    if !self.shell.has_modal() {
                        let protection_enabled = world.sim.session.item_protection_enabled();
                        if protection_enabled == Some(true)
                            && self
                                .shell
                                .loader()
                                .by_hash(LEGACY_F4_LOCK_OP_HASH)
                                .is_some()
                        {
                            if self.shell.open_modal(LEGACY_F4_LOCK_OP_HASH) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .rev()
                                    .find(|s| s.hash == LEGACY_F4_LOCK_OP_HASH)
                                {
                                    bind_legacy_f4_lock_op_widgets(screen, protection_enabled);
                                }
                                result.opened = Some(LEGACY_F4_LOCK_OP_HASH);
                                world.social.skill_ui.hovered_skill = None;
                                world.social.skill_ui.hovered_book_appendix = None;
                            }
                        } else {
                            let owner = skill_screen::local_player_dw_id(&world.sim.session);
                            if item_protection::open_f4_protection_modal(
                                &mut self.shell,
                                &mut world.economy.protect_ui,
                                &world.sim.session,
                                owner,
                                now_ms,
                            ) {
                                result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                                world.social.skill_ui.hovered_skill = None;
                                world.social.skill_ui.hovered_book_appendix = None;
                            }
                        }
                    }
                }
                SCRIPT_F4_LOCK_OP_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH) {
                        result.closed = Some(LEGACY_F4_LOCK_OP_HASH);
                    }
                }
                SCRIPT_F4_LOCK_OP_UNLOCK => {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH);
                    let owner = skill_screen::local_player_dw_id(&world.sim.session);
                    if item_protection::open_f4_protection_modal(
                        &mut self.shell,
                        &mut world.economy.protect_ui,
                        &world.sim.session,
                        owner,
                        now_ms,
                    ) {
                        result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                        world.social.skill_ui.hovered_skill = None;
                    }
                }
                SCRIPT_F3_FORCE_UNLOCK
                | SCRIPT_F3_ITEM_UNLOCKING
                | SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK
                | SCRIPT_F4_PASSWORD
                    if token != SCRIPT_F4_PASSWORD
                        || world.sim.session.item_protection_enabled() == Some(true) =>
                {
                    let action = match token.as_str() {
                        SCRIPT_F3_FORCE_UNLOCK => {
                            item_protection::ItemLockOpAction::StartForceUnlock
                        }
                        SCRIPT_F3_ITEM_UNLOCKING => {
                            item_protection::ItemLockOpAction::CancelForceUnlock
                        }
                        SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK => {
                            close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH);
                            item_protection::ItemLockOpAction::ConfirmPerItemUnlock
                        }
                        _ => item_protection::ItemLockOpAction::ChangePassword,
                    };
                    if !self.shell.has_modal()
                        && item_protection::open_item_lock_op_modal(
                            &mut self.shell,
                            &mut world.economy.lock_op_ext_ui,
                            action,
                            now_ms,
                        )
                    {
                        result.opened = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                        world.social.skill_ui.hovered_skill = None;
                    }
                }
                SCRIPT_F4_PASSWORD => {
                    if !self.shell.has_modal() {
                        let owner = skill_screen::local_player_dw_id(&world.sim.session);
                        if item_protection::open_f4_protection_modal(
                            &mut self.shell,
                            &mut world.economy.protect_ui,
                            &world.sim.session,
                            owner,
                            now_ms,
                        ) {
                            result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                            world.social.skill_ui.hovered_skill = None;
                        }
                    }
                }
                skill_screen::SCRIPT_F5_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_F5_FRAME_HASH) {
                        result.closed = Some(skill_screen::LEGACY_F5_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, skill_screen::F5_SKILLS_HASH) {
                        result.closed = Some(skill_screen::F5_SKILLS_HASH);
                    }
                    if result.closed.is_some() {
                        world.social.skill_ui.learn_mode = false;
                        world.social.skill_ui.scroll_offset = 0;
                        world.social.skill_ui.live_skill_page = 0;
                        world.social.skill_ui.book_scroll_offset = [0, 0];
                        world.social.skill_ui.hovered_book_appendix = None;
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
                skill_screen::SCRIPT_F5_BGBTN_10 | skill_screen::SCRIPT_F5_BGBTN_11 => {
                    let btn_name = if token == skill_screen::SCRIPT_F5_BGBTN_10 {
                        "BGBtn_10"
                    } else {
                        "BGBtn_11"
                    };
                    let resolved = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
                        .and_then(|s| {
                            skill_screen::resolve_f5_bg_btn_info(
                                s,
                                &world.sim.session.sim.world.skills,
                                btn_name,
                            )
                        });
                    if let (Some(info), Some(local_dw_id)) = (
                        resolved,
                        skill_screen::local_player_dw_id(&world.sim.session),
                    ) {
                        if self.shell.open_full(skill_screen::F5_INFO_HASH, true, true) {
                            world.social.skill_ui.hovered_skill = None;
                            world.social.skill_ui.info_target = Some((local_dw_id, info.skill_id));
                            result.opened = Some(skill_screen::F5_INFO_HASH);
                            result.redraw = true;
                        }
                    }
                }
                t if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE
                    || skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS.contains(&t) =>
                {
                    let widget_name = if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE {
                        "TabPage_1_btnBaseSkill1"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[0] {
                        "TabPage_1_btnSkill1"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[1] {
                        "TabPage_1_btnSkill2"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[2] {
                        "TabPage_1_btnSkill3"
                    } else {
                        "TabPage_1_btnSkill4"
                    };
                    if let Some(open) = skill_screen::resolve_live_skill_recipe_open_with_catalog(
                        &world.sim.session,
                        world.social.skill_ui.live_skill_page,
                        widget_name,
                        world.parity.crafting.catalog(),
                    )
                    .filter(|open| open.skill_id.is_some())
                    {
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
                        if world
                            .parity
                            .crafting
                            .open_live_skill_recipe(&open, &mut parity_ctx)
                        {
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
                skill_screen::SCRIPT_F5_LIVE_FORWARD => {
                    let max_page = skill_screen::partition_live_skills(
                        world.sim.session.life_skills(),
                        world.parity.crafting.catalog(),
                    )
                    .max_page();
                    world.social.skill_ui.live_skill_page = world
                        .social
                        .skill_ui
                        .live_skill_page
                        .min(max_page)
                        .saturating_sub(1);
                }
                skill_screen::SCRIPT_F5_LIVE_BACK => {
                    let max_page = skill_screen::partition_live_skills(
                        world.sim.session.life_skills(),
                        world.parity.crafting.catalog(),
                    )
                    .max_page();
                    world.social.skill_ui.live_skill_page = world
                        .social
                        .skill_ui
                        .live_skill_page
                        .saturating_add(1)
                        .min(max_page);
                }
                skill_screen::SCRIPT_F5_BOOK_ADD_POINT => {
                    let _ = world.sim.session.request_book_add_point(0x0b, 0, 1);
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_ADD_POINT => {
                    let _ = world.sim.session.request_book_add_point(0x09, 0, 1);
                }
                skill_screen::SCRIPT_F5_BOOK_UP => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        2,
                        false,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_BOOK_DOWN => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        2,
                        true,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_UP => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        3,
                        false,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_DOWN => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.sim.session,
                        &mut world.social.skill_ui,
                        3,
                        true,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_BOOK_APPENDIX_CLOSE => {
                    if close_screen_by_hash(
                        &mut self.shell,
                        skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                    ) {
                        result.closed = Some(skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                        result.redraw = true;
                    }
                }
                t if t == skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_AUTO_READ
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_NEW
                    || t.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SPEED_PREFIX)
                    || t.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_PREFIX) =>
                {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH)
                    {
                        if skill_screen::handle_book_appendix_script(
                            &mut world.social.book_appendix_ui,
                            screen,
                            t,
                        ) {
                            if t == skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT {
                                let _ = world.sim.session.request_book_add_point(0x0b, 0, 1);
                            }
                            result.redraw = true;
                        }
                    }
                }
                skill_screen::SCRIPT_LEVEL_PICKER_CLOSE => {
                    if close_skill_level_picker(&mut self.shell, &mut world.social.skill_ui) {
                        result.closed = Some(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH);
                        result.redraw = true;
                    }
                }
                skill_screen::SCRIPT_QB_PREV_PAGE | skill_screen::SCRIPT_QB_NEXT_PAGE => {
                    let pages = (0u8..8)
                        .take_while(|&p| !world.sim.session.quickbar_page_views(p).is_empty())
                        .count()
                        .max(1) as u8;
                    let cur = world.social.skill_ui.quickbar_page % pages;
                    world.social.skill_ui.quickbar_page =
                        if token == skill_screen::SCRIPT_QB_NEXT_PAGE {
                            (cur + 1) % pages
                        } else {
                            (cur + pages - 1) % pages
                        };
                    world.social.skill_ui.hovered_skill = None;
                }
                skill_screen::SCRIPT_QB_EXPAND => {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
                    {
                        skill_screen::toggle_legacy_quickbar_expand(
                            &mut world.social.skill_ui,
                            screen,
                        );
                        world.social.skill_ui.hovered_skill = None;
                        result.redraw = true;
                    }
                }
                skill_screen::SCRIPT_QB_LOCK | skill_screen::SCRIPT_QB_UNLOCK => {
                    let locked = token == skill_screen::SCRIPT_QB_LOCK;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
                    {
                        skill_screen::set_legacy_quickbar_locked(
                            &mut world.social.skill_ui,
                            screen,
                            locked,
                        );
                        result.redraw = true;
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_LARGE => {
                    open_legacy_regional_map(
                        &mut self.shell,
                        world,
                        self.pak_source.as_ref(),
                        result,
                    );
                }
                crate::world_map::SCRIPT_MINIMAP_SMALL => {
                    let _ = close_legacy_regional_map(&mut self.shell, world, result);
                }
                crate::minimap::SCRIPT_WORLD_MAP_OPEN => {
                    open_legacy_world_map(&mut self.shell, self.pak_source.as_ref(), result);
                }
                crate::world_map::SCRIPT_WORLD_MAP_CLOSE => {
                    if close_screen_by_hash(
                        &mut self.shell,
                        crate::world_map::LEGACY_WORLD_MAP_HASH,
                    ) {
                        world.map.world_map_search =
                            crate::world_map::WorldMapSearchState::default();
                        world.map.world_map_tooltips.hide();
                        result.closed = Some(crate::world_map::LEGACY_WORLD_MAP_HASH);
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_OPTIONS => {
                    world.map.world_map_search.toggle_options();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                    {
                        crate::world_map::sync_world_map_search_widgets(
                            screen,
                            &world.map.world_map_search,
                            &world.map.search_catalog,
                        );
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_OPTION_1
                | crate::world_map::SCRIPT_WORLD_MAP_OPTION_2
                | crate::world_map::SCRIPT_WORLD_MAP_OPTION_3 => {
                    // TODO(FEAT-15-45-02): wire locus filter options.
                    world.map.world_map_search.options_open = false;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                    {
                        crate::world_map::sync_world_map_search_widgets(
                            screen,
                            &world.map.world_map_search,
                            &world.map.search_catalog,
                        );
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_FLAG => {
                    world.map.minimap_ctrl.toggle_flag_mode();
                    let has_flag = world
                        .map
                        .minimap_ctrl
                        .flag_mps
                        .or_else(|| {
                            world
                                .map
                                .world_map
                                .last_dest_mps(world.sim.session.sim.world.subworld.subworld_id)
                                .map(|m| (m.x, m.y))
                        })
                        .is_some();
                    for screen in self.shell.screens_mut().iter_mut().filter(|s| {
                        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
                            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
                    }) {
                        crate::minimap::sync_minimap_control_chrome(
                            screen,
                            &world.map.minimap_ctrl,
                            has_flag,
                        );
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_PAN => {
                    world.map.minimap_ctrl.toggle_pan();
                    let has_flag = world.map.minimap_ctrl.flag_mps.is_some();
                    for screen in self.shell.screens_mut().iter_mut().filter(|s| {
                        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
                            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
                    }) {
                        crate::minimap::sync_minimap_control_chrome(
                            screen,
                            &world.map.minimap_ctrl,
                            has_flag,
                        );
                    }
                }
                crate::world_map::SCRIPT_REGIONAL_PAN_UP
                | crate::world_map::SCRIPT_REGIONAL_PAN_DOWN
                | crate::world_map::SCRIPT_REGIONAL_PAN_LEFT
                | crate::world_map::SCRIPT_REGIONAL_PAN_RIGHT => {
                    let step = crate::minimap::MINIMAP_PAN_STEP_PX;
                    let (dx, dy) = match token.as_str() {
                        crate::world_map::SCRIPT_REGIONAL_PAN_UP => (0, -step),
                        crate::world_map::SCRIPT_REGIONAL_PAN_DOWN => (0, step),
                        crate::world_map::SCRIPT_REGIONAL_PAN_LEFT => (-step, 0),
                        _ => (step, 0),
                    };
                    world.map.minimap_ctrl.step_pan(dx, dy);
                }
                crate::minimap::SCRIPT_MINIMAP_DES_POS => {
                    if world.map.minimap_ctrl.toggle_des_pos() {
                        let cur_map_id =
                            u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        open_legacy_input_pos(
                            &mut self.shell,
                            world,
                            self.pak_source.as_ref(),
                            cur_map_id,
                            result,
                        );
                    } else {
                        close_legacy_input_pos(&mut self.shell, world, result);
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_INPUT_POS => {
                    if world.map.input_pos_modal.open {
                        close_legacy_input_pos(&mut self.shell, world, result);
                    } else {
                        let cur_map_id =
                            u16::try_from(world.sim.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        let target_map_id = world
                            .map
                            .world_map_search
                            .selected_map_id
                            .unwrap_or(cur_map_id);
                        open_legacy_input_pos(
                            &mut self.shell,
                            world,
                            self.pak_source.as_ref(),
                            target_map_id,
                            result,
                        );
                    }
                }
                crate::world_map::SCRIPT_INPUT_POS_OK => {
                    if let Some(screen) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
                    {
                        crate::world_map::poll_input_pos_edits(
                            screen,
                            &mut world.map.input_pos_modal,
                        );
                    }
                    if let Some((target_map_id, mps)) = world.map.input_pos_modal.parse_target_mps()
                    {
                        let dest = (mps.x, mps.y);
                        let _ = world
                            .sim
                            .session
                            .start_cross_map_auto_move(target_map_id, dest);
                        world
                            .map
                            .world_map
                            .set_last_dest(Some((target_map_id, dest)));
                        world.map.minimap_ctrl.set_flag_mps(Some(dest));
                        close_legacy_input_pos(&mut self.shell, world, result);
                    }
                }
                quest_log::SCRIPT_QUEST_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                    {
                        world.social.quest_ui = quest_log::QuestLogUiState::default();
                        result.closed = Some(quest_log::LEGACY_F11_QUEST_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, quest_log::F11_QUEST_LOG_HASH) {
                        world.social.quest_ui = quest_log::QuestLogUiState::default();
                        result.closed = Some(quest_log::F11_QUEST_LOG_HASH);
                    }
                }
                quest_log::SCRIPT_QUEST_SCROLL_UP => {
                    let quest_view = world.sim.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.social.quest_ui.scroll_offset,
                        false,
                    );
                }
                quest_log::SCRIPT_QUEST_SCROLL_DOWN => {
                    let quest_view = world.sim.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.social.quest_ui.scroll_offset,
                        true,
                    );
                }
                quest_log::SCRIPT_QUEST_HELP => {
                    world.social.quest_ui.toggle_help();
                }
                quest_log::SCRIPT_QUEST_DETAIL_SCROLL_UP
                | quest_log::SCRIPT_QUEST_DETAIL_SCROLL_DOWN
                | quest_log::SCRIPT_QUEST_STEP_SCROLL => {
                    let quest_view = world.sim.session.quest_log_view();
                    let can_view = world
                        .social
                        .quest_ui
                        .show_acceptable_tab
                        .then(|| world.sim.session.acceptable_quests_view());
                    let max_scroll = quest_log::detail_max_scroll(
                        &self.shell,
                        &quest_view,
                        can_view.as_ref(),
                        &world.social.quest_ui,
                        metrics,
                    );
                    world.social.quest_ui.step_detail_scroll(
                        token != quest_log::SCRIPT_QUEST_DETAIL_SCROLL_UP,
                        max_scroll,
                    );
                }
                quest_log::SCRIPT_QUEST_SCROLL_INDEX => {
                    world.social.quest_ui.toggle_acceptable_tab();
                    world.social.quest_ui.reset_detail_scroll();
                    let can_view = world.sim.session.acceptable_quests_view();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                    {
                        quest_log::sync_task_can_widgets(
                            screen,
                            &can_view,
                            world.social.quest_ui.show_acceptable_tab,
                        );
                    }
                }
                quest_log::SCRIPT_QUEST_LIST_SCROLL => {
                    let quest_view = world.sim.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.social.quest_ui.scroll_offset,
                        true,
                    );
                }
                quest_log::SCRIPT_QUEST_CANCEL_CONFIRM => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_TASK_CANCEL_HASH) {
                        result.closed = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                    }
                    if let Some(task_id) = world.social.quest_ui.pending_cancel_task_id.take() {
                        let _ = world.sim.session.request_cancel_quest(task_id);
                    }
                }
                quest_log::SCRIPT_QUEST_CANCEL_DISMISS => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_TASK_CANCEL_HASH) {
                        result.closed = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                    }
                    world.social.quest_ui.pending_cancel_task_id = None;
                }
                s => self.handle_world_social_script(
                    s,
                    result,
                    now_ms,
                    metrics,
                    &mut pending_script_cmds,
                    &mut social,
                ),
            }
        }
        social.apply_anti_plug(self);
        if !pending_script_cmds.is_empty() {
            self.apply_script_commands(pending_script_cmds, result, now_ms);
        }
    }
}
