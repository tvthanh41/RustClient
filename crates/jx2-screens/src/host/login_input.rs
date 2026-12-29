use super::*;

#[derive(Default)]
struct LoginActions {
    should_return_to_realm_select: bool,
    dyn_pw_action: Option<String>,
    dyn_pw_input_id: Option<WidgetId>,
    realm_delta: isize,
    submit: bool,
    toggle_remember: bool,
    toggle_mini_keyboard: bool,
    realm_confirm: bool,
    realm_cancel: bool,
    role_enter: bool,
    role_virtual_click: bool,
    role_create_open: bool,
    role_create_back: bool,
    role_create_submit: bool,
    role_delete: bool,
    role_transfer: bool,
    role_slot: Option<usize>,
    role_scroll: isize,
    role_body: Option<usize>,
    role_turn_steps: i32,
    role_select_cancel: bool,
    connect_info_confirm: bool,
    connect_info_cancel: bool,
    connect_info_del_role: bool,
    connect_info_cancel_del_role: bool,
    connect_info_continue: bool,
    connect_info_account_url: bool,
}

impl ScreenHost {
    pub(super) fn handle_pre_game_keyboard_shortcut(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
    ) -> Option<ShellResult> {
        let InputEvent::KeyDown { code, is_repeat } = event else {
            return None;
        };
        self.login.as_ref()?;
        if let Some(connect_screen) = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        {
            let confirm_visible = is_screen_widget_visible(connect_screen, "ConfirmBtn");
            let cancel_visible = is_screen_widget_visible(connect_screen, "CancelBtn");
            let del_role_visible = is_screen_widget_visible(connect_screen, "DelRole");
            let cancel_del_role_visible = is_screen_widget_visible(connect_screen, "CancelDelRole");
            match code {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    if del_role_visible && self.shell.has_active_ime_preedit() {
                        return None;
                    }
                    let mut result = ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    };
                    if del_role_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) = handle_connect_info_del_role(
                            &mut self.shell,
                            login,
                            self.audio.as_mut(),
                            now_ms,
                        );
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if confirm_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_confirm(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    }
                    return Some(result);
                }
                KeyCode::Escape => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let mut result = ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    };
                    if cancel_del_role_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_cancel_del_role(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if cancel_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_cancel(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if confirm_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_confirm(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    }
                    return Some(result);
                }
                KeyCode::Tab | KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    return Some(ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        let top_hash = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| {
                self.shell.accepts_input(s.id)
                    && s.tree
                        .widget(s.root)
                        .is_some_and(|root| !root.flags.contains(WidgetFlags::HIDDEN))
            })
            .map(|s| s.hash)?;

        if is_login_hash(top_hash) {
            match code {
                KeyCode::Tab => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == top_hash)
                    {
                        let account_id = screen
                            .tree
                            .find("AccountEdit")
                            .or_else(|| screen.tree.find("Account"));
                        let password_id = screen
                            .tree
                            .find("PasswordEdit")
                            .or_else(|| screen.tree.find("Password"));
                        let focused = screen.edits().focused();
                        let target = if focused.is_some() && focused == account_id {
                            password_id.or(account_id)
                        } else {
                            account_id.or(password_id)
                        };
                        if let Some(id) = target {
                            let _ = screen.blur_edit();
                            let _ = screen.focus_edit(id, now_ms);
                        }
                    }
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Enter | KeyCode::NumpadEnter if !self.shell.has_active_ime_preedit() => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let advance_to_password = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == top_hash)
                        .and_then(|screen| {
                            let account_id = screen
                                .tree
                                .find("AccountEdit")
                                .or_else(|| screen.tree.find("Account"))?;
                            let password_id = screen
                                .tree
                                .find("PasswordEdit")
                                .or_else(|| screen.tree.find("Password"))?;
                            (screen.edits().focused() == Some(account_id)).then_some(password_id)
                        });
                    if let Some(password_id) = advance_to_password {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == top_hash)
                        {
                            let _ = screen.blur_edit();
                            let _ = screen.focus_edit(password_id, now_ms);
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                    let login = self.login.as_mut().unwrap();
                    let opened = handle_login_submit(&mut self.shell, login);
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        opened,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Escape
                    if top_hash == LEGACY_LOGIN_HASH && !self.shell.has_active_ime_preedit() =>
                {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let (closed, opened) = self.return_to_realm_select();
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        closed,
                        opened,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        if is_realm_select_hash(top_hash) {
            match code {
                KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let delta = if *code == KeyCode::ArrowUp { -1 } else { 1 };
                    let login = self.login.as_mut().unwrap();
                    login.screen.step_realm(delta);
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_realm_select_hash(s.hash))
                    {
                        login.screen.sync_realm_select_widgets(screen);
                    }
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let login = self.login.as_mut().unwrap();
                    let (closed, opened) = handle_realm_confirm(&mut self.shell, login, now_ms);
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        closed,
                        opened,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Escape => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    self.exit_requested = true;
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        None
    }

    pub(super) fn handle_login_actions(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        result: &mut ShellResult,
    ) {
        if self.login.is_none() {
            return;
        }
        let actions = self.collect_login_actions(event, result);
        self.apply_login_and_realm_actions(event, now_ms, result, &actions);
        self.apply_connect_info_actions(now_ms, result, &actions);
        self.apply_role_select_actions(event, now_ms, result, &actions);
        if actions.should_return_to_realm_select {
            let (closed, opened) = self.return_to_realm_select();
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }
    }

    fn collect_login_actions(&self, event: &InputEvent, result: &mut ShellResult) -> LoginActions {
        let is_enter = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat: false,
            }
        );
        let password_id = self
            .shell
            .screens()
            .iter()
            .find(|s| is_login_hash(s.hash))
            .and_then(|s| {
                s.tree
                    .find("PasswordEdit")
                    .or_else(|| s.tree.find("Password"))
            });
        let role_name_id = self
            .shell
            .screens()
            .iter()
            .find(|s| is_create_role_hash(s.hash))
            .and_then(|s| s.tree.find("RoleNameEdit").or_else(|| s.tree.find("Name")));
        let dyn_pw_input_id = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
            .and_then(|s| s.tree.find("Input"));
        let connect_info_password_id = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
            .and_then(|s| s.tree.find("Password"));

        let mut actions = LoginActions {
            dyn_pw_input_id,
            ..Default::default()
        };
        for action in &result.actions {
            match action {
                UiAction::RunScript(s) if s == SCRIPT_REALM_PREV => actions.realm_delta -= 1,
                UiAction::RunScript(s) if s == SCRIPT_REALM_NEXT => actions.realm_delta += 1,
                UiAction::RunScript(s) if s == SCRIPT_LOGIN_SUBMIT => actions.submit = true,
                UiAction::RunScript(s)
                    if s == SCRIPT_LOGIN_CANCEL || s == SCRIPT_OPEN_REALM_SELECT =>
                {
                    actions.should_return_to_realm_select = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_TOGGLE_REMEMBER => {
                    actions.toggle_remember = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_TOGGLE_MINI_KEYBOARD => {
                    actions.toggle_mini_keyboard = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_REALM_CONFIRM => {
                    actions.realm_confirm = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_REALM_CANCEL => {
                    actions.realm_cancel = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_ENTER => actions.role_enter = true,
                UiAction::RunScript(s) if s == SCRIPT_ROLE_VIRTUAL_CLICK => {
                    actions.role_virtual_click = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_OPEN => {
                    actions.role_create_open = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_BACK => {
                    actions.role_create_back = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_SUBMIT => {
                    actions.role_create_submit = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_DELETE => actions.role_delete = true,
                UiAction::RunScript(s) if s == SCRIPT_ROLE_TRANSFER => actions.role_transfer = true,
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_0 => actions.role_slot = Some(0),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_1 => actions.role_slot = Some(1),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_2 => actions.role_slot = Some(2),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SCROLL_UP => actions.role_scroll -= 1,
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SCROLL_DOWN => actions.role_scroll += 1,
                UiAction::RunScript(s) if s == SCRIPT_ROLE_SELECT_CANCEL => {
                    actions.role_select_cancel = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_0 => actions.role_body = Some(0),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_1 => actions.role_body = Some(1),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_2 => actions.role_body = Some(2),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_3 => actions.role_body = Some(3),
                UiAction::RunScript(s) if s == SCRIPT_ROLE_TURN_LEFT => {
                    actions.role_turn_steps += 1;
                }
                UiAction::RunScript(s) if s == SCRIPT_ROLE_TURN_RIGHT => {
                    actions.role_turn_steps -= 1;
                }
                UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CONFIRM => {
                    actions.connect_info_confirm = true;
                }
                UiAction::RunScript(s)
                    if matches!(
                        s.as_str(),
                        SCRIPT_DYN_PW_CONFIRM | SCRIPT_DYN_PW_RESEND | SCRIPT_DYN_PW_CANCEL
                    ) =>
                {
                    actions.dyn_pw_action = Some(s.clone())
                }
                UiAction::TextCommitted { widget, .. }
                    if is_enter && Some(*widget) == dyn_pw_input_id =>
                {
                    actions.dyn_pw_action = Some(SCRIPT_DYN_PW_CONFIRM.to_owned())
                }
                UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CANCEL => {
                    actions.connect_info_cancel = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_DEL_ROLE => {
                    actions.connect_info_del_role = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE => {
                    actions.connect_info_cancel_del_role = true;
                }
                UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CONTINUE => {
                    actions.connect_info_continue = true;
                }
                UiAction::RunScript(s)
                    if matches!(
                        s.as_str(),
                        SCRIPT_CONNECT_INFO_UNLOCK
                            | SCRIPT_CONNECT_INFO_ACTIVE
                            | SCRIPT_CONNECT_INFO_WEB
                    ) =>
                {
                    actions.connect_info_account_url = true;
                }
                UiAction::TextCommitted { widget, .. }
                    if is_enter && Some(*widget) == password_id =>
                {
                    actions.submit = true;
                }
                UiAction::TextCommitted { widget, .. }
                    if is_enter && Some(*widget) == role_name_id =>
                {
                    actions.role_create_submit = true;
                }
                _ => {}
            }
        }

        let is_login_or_role_script = |s: &str| {
            matches!(
                s,
                SCRIPT_REALM_PREV
                    | SCRIPT_REALM_NEXT
                    | SCRIPT_LOGIN_SUBMIT
                    | SCRIPT_LOGIN_CANCEL
                    | SCRIPT_TOGGLE_REMEMBER
                    | SCRIPT_TOGGLE_MINI_KEYBOARD
                    | SCRIPT_OPEN_REALM_SELECT
                    | SCRIPT_REALM_CONFIRM
                    | SCRIPT_REALM_CANCEL
                    | SCRIPT_ROLE_ENTER
                    | SCRIPT_ROLE_VIRTUAL_CLICK
                    | SCRIPT_ROLE_CREATE_OPEN
                    | SCRIPT_ROLE_CREATE_BACK
                    | SCRIPT_ROLE_CREATE_SUBMIT
                    | SCRIPT_ROLE_DELETE
                    | SCRIPT_ROLE_TRANSFER
                    | SCRIPT_ROLE_SLOT_0
                    | SCRIPT_ROLE_SLOT_1
                    | SCRIPT_ROLE_SLOT_2
                    | SCRIPT_ROLE_SCROLL_UP
                    | SCRIPT_ROLE_SCROLL_DOWN
                    | SCRIPT_ROLE_SELECT_CANCEL
                    | SCRIPT_ROLE_BODY_0
                    | SCRIPT_ROLE_BODY_1
                    | SCRIPT_ROLE_BODY_2
                    | SCRIPT_ROLE_BODY_3
                    | SCRIPT_ROLE_TURN_LEFT
                    | SCRIPT_ROLE_TURN_RIGHT
                    | SCRIPT_CONNECT_INFO_CONFIRM
                    | SCRIPT_DYN_PW_CONFIRM
                    | SCRIPT_DYN_PW_RESEND
                    | SCRIPT_DYN_PW_CANCEL
                    | SCRIPT_CONNECT_INFO_CANCEL
                    | SCRIPT_CONNECT_INFO_DEL_ROLE
                    | SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE
                    | SCRIPT_CONNECT_INFO_UNLOCK
                    | SCRIPT_CONNECT_INFO_ACTIVE
                    | SCRIPT_CONNECT_INFO_CONTINUE
                    | SCRIPT_CONNECT_INFO_WEB
            )
        };
        result.actions.retain(|action| match action {
            UiAction::RunScript(s) => !is_login_or_role_script(s),
            UiAction::TextCommitted { widget, .. } => {
                Some(*widget) != password_id
                    && Some(*widget) != role_name_id
                    && Some(*widget) != dyn_pw_input_id
                    && Some(*widget) != connect_info_password_id
            }
            _ => true,
        });
        result.scripts.retain(|s| !is_login_or_role_script(s));

        actions
    }

    fn apply_login_and_realm_actions(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        result: &mut ShellResult,
        actions: &LoginActions,
    ) {
        let Some(login) = self.login.as_mut() else {
            return;
        };
        let LoginActions {
            ref dyn_pw_action,
            dyn_pw_input_id,
            realm_delta,
            submit,
            toggle_remember,
            toggle_mini_keyboard,
            mut realm_confirm,
            realm_cancel,
            ..
        } = *actions;
        if let Some(action) = dyn_pw_action.as_deref() {
            result.consumed = true;
            result.redraw = true;
            match action {
                SCRIPT_DYN_PW_CANCEL => {
                    close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                    result.closed = Some(LEGACY_DYNAMIC_PASSWORD_HASH);
                    result.opened = handle_connect_info_cancel(&mut self.shell, login, now_ms).1;
                }
                SCRIPT_DYN_PW_RESEND => {
                    login.bishop.resend_dynamic_password();
                }
                SCRIPT_DYN_PW_CONFIRM => {
                    if let (Some(screen), Some(id)) = (
                        self.shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH),
                        dyn_pw_input_id,
                    ) {
                        let code = screen.edit_value(id);
                        screen.clear_edit(id);
                        let _ = screen.blur_edit();
                        if login.bishop.submit_dynamic_password(code) {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            result.closed = Some(LEGACY_DYNAMIC_PASSWORD_HASH);
                            result.opened = open_connect_info_progress(
                                &mut self.shell,
                                login,
                                ConnectInfoStage::ConnectingAccount,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        if result.closed.is_some_and(is_create_role_hash) {
            sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
        }

        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) {
            let realm_click = self
                .shell
                .screens()
                .iter()
                .rev()
                .find(|s| self.shell.accepts_input(s.id))
                .map(|screen| {
                    login
                        .screen
                        .select_realm_at(screen, self.last_cursor, now_ms)
                })
                .unwrap_or(RealmClickOutcome::None);
            match realm_click {
                RealmClickOutcome::None => {}
                RealmClickOutcome::Selected => {
                    for screen in self.shell.screens_mut() {
                        if is_login_hash(screen.hash) {
                            login.screen.sync_widgets(screen);
                        } else if is_realm_select_hash(screen.hash) {
                            login.screen.sync_realm_select_widgets(screen);
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }
                RealmClickOutcome::DoubleClickedConfirm => {
                    for screen in self.shell.screens_mut() {
                        if is_login_hash(screen.hash) {
                            login.screen.sync_widgets(screen);
                        } else if is_realm_select_hash(screen.hash) {
                            login.screen.sync_realm_select_widgets(screen);
                        }
                    }
                    realm_confirm = true;
                }
            }
        }

        if toggle_remember {
            login.screen.toggle_remember();
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_login_hash(s.hash))
            {
                login.screen.sync_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if toggle_mini_keyboard {
            login.screen.toggle_mini_keyboard();
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_login_hash(s.hash))
            {
                login.screen.sync_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if realm_delta != 0 {
            let page_size = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
                .map(server_list_page_size);
            match page_size {
                Some(size) => login.screen.page_realms(realm_delta, size),
                None => login.screen.step_realm(realm_delta),
            }
            for screen in self.shell.screens_mut() {
                if is_login_hash(screen.hash) {
                    login.screen.sync_widgets(screen);
                } else if is_realm_select_hash(screen.hash) {
                    login.screen.sync_realm_select_widgets(screen);
                }
            }
            result.consumed = true;
            result.redraw = true;
        }

        if realm_confirm {
            let (closed, opened) = handle_realm_confirm(&mut self.shell, login, now_ms);
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }

        if realm_cancel {
            self.exit_requested = true;
            result.consumed = true;
            result.redraw = true;
        }

        if submit {
            if let Some(opened) = handle_login_submit(&mut self.shell, login) {
                result.opened = Some(opened);
            }
            result.consumed = true;
            result.redraw = true;
        }
    }

    fn apply_connect_info_actions(
        &mut self,
        now_ms: u32,
        result: &mut ShellResult,
        actions: &LoginActions,
    ) {
        let Some(login) = self.login.as_mut() else {
            return;
        };
        let LoginActions {
            connect_info_confirm,
            connect_info_cancel,
            connect_info_del_role,
            connect_info_cancel_del_role,
            connect_info_continue,
            connect_info_account_url,
            ..
        } = *actions;
        if connect_info_cancel {
            let (closed, opened) = handle_connect_info_cancel(&mut self.shell, login, now_ms);
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }

        if connect_info_confirm {
            let (closed, opened) = handle_connect_info_confirm(&mut self.shell, login, now_ms);
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }

        if connect_info_del_role {
            let (closed, opened) =
                handle_connect_info_del_role(&mut self.shell, login, self.audio.as_mut(), now_ms);
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }

        if connect_info_cancel_del_role {
            let (closed, opened) =
                handle_connect_info_cancel_del_role(&mut self.shell, login, now_ms);
            if closed.is_some() {
                result.closed = closed;
            }
            if opened.is_some() {
                result.opened = opened;
            }
            result.consumed = true;
            result.redraw = true;
        }

        let mut return_to_login = connect_info_continue;
        if connect_info_account_url {
            let url = match login.connect_info.stage() {
                ConnectInfoStage::AccountAction { url, .. } => url.clone(),
                _ => String::new(),
            };
            return_to_login |= !open_external_url(&url);
        }
        if return_to_login {
            if let Some(closed) = close_connect_info(&mut self.shell, login) {
                result.closed = Some(closed);
            }
            if let Some(opened) = restore_connect_return_target(
                &mut self.shell,
                login,
                ConnectReturnTarget::Login,
                now_ms,
            ) {
                result.opened = Some(opened);
            }
        }
        if connect_info_continue || connect_info_account_url {
            result.consumed = true;
            result.redraw = true;
        }
    }

    fn apply_role_select_actions(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        result: &mut ShellResult,
        actions: &LoginActions,
    ) {
        let Some(login) = self.login.as_mut() else {
            return;
        };
        let LoginActions {
            mut role_enter,
            role_virtual_click,
            role_create_open,
            role_create_back,
            role_create_submit,
            role_delete,
            role_transfer,
            role_slot,
            role_scroll,
            role_body,
            role_turn_steps,
            role_select_cancel,
            ..
        } = *actions;
        if let Some(slot) = role_slot {
            if login.role_select.select_slot(slot) {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_scroll != 0 {
            login.role_select.scroll(role_scroll);
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if let Some(body) = role_body {
            login.role_select.set_body_type(body);
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_create_role_hash(s.hash))
            {
                login.role_select.sync_create_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_delete {
            if let Some(role_name) = login.role_select.selected_deletable_role() {
                if let Some(opened) =
                    open_connect_info_confirm_delete(&mut self.shell, login, role_name, now_ms)
                {
                    result.opened = Some(opened);
                }
            }
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_transfer {
            if login.role_select.request_transfer() {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .rev()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_select_cancel {
            login.bishop.disconnect();
            if self
                .shell
                .loader()
                .by_hash(LEGACY_REALM_SELECT_HASH)
                .is_some()
            {
                let (closed, opened) = return_to_realm_select_on_role_cancel(
                    &mut self.shell,
                    login,
                    self.audio.as_mut(),
                );
                if closed.is_some() {
                    result.closed = closed;
                }
                if opened.is_some() {
                    result.opened = opened;
                }
            } else {
                return_to_login_on_disconnect(
                    &mut self.shell,
                    login,
                    self.audio.as_mut(),
                    "",
                    now_ms,
                );
            }
            result.consumed = true;
            result.redraw = true;
        }

        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) && !self.shell.has_modal()
        {
            let clicked_role_root = self
                .shell
                .screens()
                .iter()
                .rev()
                .find_map(|screen| {
                    let hit = screen.tree.hit_test(self.last_cursor)?;
                    Some((screen.id, screen.hash, hit))
                })
                .and_then(|(screen_id, hash, hit)| {
                    if hash != ROLE_SELECT_HASH || !self.shell.accepts_input(screen_id) {
                        return None;
                    }
                    let screen = self.shell.screens().iter().find(|s| s.id == screen_id)?;
                    if screen.tree.find("EnterBtn") == Some(hit)
                        || screen.tree.find("OpenCreateBtn") == Some(hit)
                    {
                        return None;
                    }
                    let root = screen.tree.widget(screen.root)?;
                    if root.flags.contains(WidgetFlags::HIDDEN) {
                        return None;
                    }
                    Some(root.absolute)
                });

            if let Some(root_rect) = clicked_role_root {
                if login.role_select.select_at(root_rect, self.last_cursor) {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_role_select_hash(s.hash))
                    {
                        login.role_select.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }
            }
        }

        if role_create_open {
            let create_hash = if self
                .shell
                .loader()
                .by_hash(LEGACY_CREATE_ROLE_HASH)
                .is_some()
            {
                LEGACY_CREATE_ROLE_HASH
            } else {
                CREATE_ROLE_HASH
            };
            if login.role_select.can_open_create() && self.shell.open_modal(create_hash) {
                login.role_select.on_create_open();
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == create_hash)
                {
                    bind_legacy_screen_widgets(screen);
                    if let Some(id) = screen
                        .tree
                        .find("RoleNameEdit")
                        .or_else(|| screen.tree.find("Name"))
                    {
                        screen.clear_edit(id);
                    }
                    login.role_select.sync_create_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
                sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
                result.opened = Some(create_hash);
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_create_back {
            if !login.role_select.is_pending_create() {
                if let Some(create_id) = self
                    .shell
                    .screens()
                    .iter()
                    .find(|s| is_create_role_hash(s.hash))
                    .map(|s| s.id)
                {
                    let closed = self.shell.close(create_id);
                    result.closed = closed;
                    sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
                }
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_create_submit {
            let entered_name = self
                .shell
                .screens()
                .iter()
                .find(|s| is_create_role_hash(s.hash))
                .and_then(|screen| {
                    screen
                        .tree
                        .find("RoleNameEdit")
                        .or_else(|| screen.tree.find("Name"))
                        .map(|id| screen.edit_value(id))
                });
            if let Some(raw_name) = entered_name {
                if let Ok(valid_name) = login.role_select.try_begin_create(&raw_name) {
                    let body_type = login.role_select.body_type();
                    match login.bishop.request_create_role(valid_name, body_type) {
                        Ok(_) => {
                            if let Some(opened) = open_connect_info_progress(
                                &mut self.shell,
                                login,
                                ConnectInfoStage::CreatingRole,
                            ) {
                                result.opened = Some(opened);
                            }
                        }
                        Err(err) => {
                            if login.bishop.has_live_link() {
                                login.role_select.on_create_failed(&err.to_string());
                                let msg = login.connect_info.strings().get(7).to_string();
                                if let Some(opened) = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    msg,
                                    ConnectReturnTarget::RoleSelect,
                                ) {
                                    result.opened = Some(opened);
                                }
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    &err.to_string(),
                                    now_ms,
                                );
                            }
                        }
                    }
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_create_role_hash(s.hash))
                {
                    login.role_select.sync_create_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
            }
            result.consumed = true;
            result.redraw = true;
        }

        if role_virtual_click && login.role_select.handle_virtual_btn_click(now_ms) {
            role_enter = true;
        }

        if role_enter {
            let selected_frozen = !login.role_select.is_pending_enter()
                && !login.role_select.is_pending_delete()
                && login
                    .role_select
                    .selected_role()
                    .is_some_and(|role| role.is_frozen());
            if selected_frozen {
                let _ = login.role_select.try_begin_enter();
                let msg = login.connect_info.strings().get(41).to_string();
                if let Some(opened) = open_connect_info_error(
                    &mut self.shell,
                    login,
                    msg,
                    ConnectReturnTarget::RoleSelect,
                ) {
                    result.opened = Some(opened);
                }
            } else if let Some(name) = login.role_select.try_begin_enter() {
                match login.bishop.request_enter_game(name) {
                    Ok(_) => {
                        if let Some(opened) = open_connect_info_progress(
                            &mut self.shell,
                            login,
                            ConnectInfoStage::EnteringWorld,
                        ) {
                            result.opened = Some(opened);
                        }
                    }
                    Err(err) => {
                        if login.bishop.has_live_link() {
                            login.role_select.on_enter_failed(&err.to_string());
                            let msg = login.connect_info.strings().get(2).to_string();
                            if let Some(opened) = open_connect_info_error(
                                &mut self.shell,
                                login,
                                msg,
                                ConnectReturnTarget::RoleSelect,
                            ) {
                                result.opened = Some(opened);
                            }
                        } else {
                            return_to_login_on_disconnect(
                                &mut self.shell,
                                login,
                                self.audio.as_mut(),
                                &err.to_string(),
                                now_ms,
                            );
                        }
                    }
                }
            }
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
            result.consumed = true;
            result.redraw = true;
        }

        sync_role_preview_target(&self.shell, login);
        if role_turn_steps > 0 {
            login
                .role_preview
                .turn_left(ROLE_PREVIEW_CLICK_TURN_RAD * (role_turn_steps as f32));
            result.consumed = true;
            result.redraw = true;
        } else if role_turn_steps < 0 {
            login
                .role_preview
                .turn_right(ROLE_PREVIEW_CLICK_TURN_RAD * ((-role_turn_steps) as f32));
            result.consumed = true;
            result.redraw = true;
        }
    }
}
