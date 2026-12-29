use super::*;

fn has_legacy_connect_info(shell: &DawnUiShell) -> bool {
    shell.loader().by_hash(LEGACY_CONNECT_INFO_HASH).is_some()
}

fn open_connect_info(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    if !shell.open_full(LEGACY_CONNECT_INFO_HASH, true, false) {
        return None;
    }
    let is_confirm_delete = matches!(
        login.connect_info.stage(),
        ConnectInfoStage::ConfirmDeleteRole { .. }
    );
    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_CONNECT_INFO_HASH {
            bind_legacy_connect_info_widgets(screen, login.connect_info.stage());
            if !is_confirm_delete {
                let _ = screen.blur_edit();
                if let Some(pw_id) = screen.tree.find("Password") {
                    screen.clear_edit(pw_id);
                }
            }
        } else {
            let _ = screen.blur_edit();
        }
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    Some(LEGACY_CONNECT_INFO_HASH)
}

pub(super) fn open_connect_info_confirm_delete(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    role_name: String,
    now_ms: u32,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login
        .connect_info
        .show_progress(ConnectInfoStage::ConfirmDeleteRole { role_name });
    let opened = open_connect_info(shell, login)?;
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
    {
        if let Some(pw_id) = screen.tree.find("Password") {
            screen.clear_edit(pw_id);
            let _ = screen.focus_edit(pw_id, now_ms);
        }
    }
    Some(opened)
}

pub(super) fn open_connect_info_progress(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    stage: ConnectInfoStage,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_progress(stage);
    open_connect_info(shell, login)
}

pub(super) fn open_connect_info_error(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: impl Into<String>,
    return_to: ConnectReturnTarget,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_error(message, return_to);
    open_connect_info(shell, login)
}

pub(super) fn open_connect_info_account_action(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: impl Into<String>,
    url: impl Into<String>,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_account_action(message, url);
    open_connect_info(shell, login)
}

pub(super) fn handle_bishop_auth_failed(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: &str,
    result_code: Option<u32>,
) {
    login.authenticated_account = None;
    login.screen.on_auth_failed(message);
    let info_id = auth_error_info_string_id(result_code);
    let modal_msg = login.connect_info.strings().get(info_id).to_string();
    if matches!(
        result_code.map(|code| code & 0xFF00_FFFF),
        Some(0x0a | 0x0b)
    ) {
        let _ = open_connect_info_account_action(shell, login, modal_msg, String::new());
    } else {
        let _ = open_connect_info_error(shell, login, modal_msg, ConnectReturnTarget::Login);
    }
}

/// Opens `http://`/`https://` URL via OS shell (`ShellExecute` `0x0065b0bb`); no-op in `#[cfg(test)]`.
pub(super) fn open_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return false;
    }
    #[cfg(test)]
    {
        true
    }
    #[cfg(not(test))]
    {
        #[cfg(target_os = "windows")] // rundll32 avoids cmd.exe interpreting `&`/`|` query chars
        let status = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .spawn();
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(trimmed).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let status = std::process::Command::new("xdg-open").arg(trimmed).spawn();
        status.is_ok()
    }
}

pub(super) fn close_connect_info(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    login.connect_info.hide();
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
    {
        if let Some(pw_id) = screen.tree.find("Password") {
            screen.clear_edit(pw_id);
        }
        let _ = screen.blur_edit();
    }
    shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        .map(|s| s.id)
        .and_then(|id| shell.close(id))
}

pub(super) fn restore_connect_return_target(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    target: ConnectReturnTarget,
    now_ms: u32,
) -> Option<u32> {
    let mut opened = None;
    match target {
        ConnectReturnTarget::Login => {
            let login_hash = if shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some() {
                LEGACY_LOGIN_HASH
            } else {
                LOGIN_SCREEN_HASH
            };
            if !shell.screens().iter().any(|s| is_login_hash(s.hash))
                && shell.open_full(login_hash, false, false)
            {
                opened = Some(login_hash);
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == login_hash)
                {
                    bind_legacy_screen_widgets(screen);
                }
            }
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_login_hash(s.hash))
            {
                login.screen.sync_widgets(screen);
                login.screen.prefill_and_focus(screen, now_ms);
            }
        }
        ConnectReturnTarget::RoleSelect => {
            for hash in [CREATE_ROLE_HASH, LEGACY_CREATE_ROLE_HASH] {
                if let Some(id) = shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == hash)
                    .map(|s| s.id)
                {
                    let _ = shell.close(id);
                }
            }
            let role_hash = if shell.loader().by_hash(LEGACY_ROLE_SELECT_HASH).is_some() {
                LEGACY_ROLE_SELECT_HASH
            } else {
                ROLE_SELECT_HASH
            };
            if !shell.screens().iter().any(|s| is_role_select_hash(s.hash))
                && shell.open_full(role_hash, false, false)
            {
                opened = Some(role_hash);
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == role_hash) {
                    bind_legacy_screen_widgets(screen);
                }
            }
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
        }
        ConnectReturnTarget::ConfirmDeleteRole { role_name } => {
            return open_connect_info_confirm_delete(shell, login, role_name, now_ms);
        }
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    opened
}

pub(super) fn sync_login_background(shell: &mut DawnUiShell, active_login_bg: Option<&mut String>) {
    let has_create_role = shell.screens().iter().any(|s| is_create_role_hash(s.hash));
    let has_connect_info = shell
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH);

    for screen in shell.screens_mut() {
        if is_role_select_hash(screen.hash) {
            let hide = has_create_role || has_connect_info;
            if let Some(root) = screen.tree.widget_mut(screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, hide);
            }
            if hide {
                let _ = screen.blur_edit();
            }
        } else if is_login_hash(screen.hash) || is_create_role_hash(screen.hash) {
            if let Some(root) = screen.tree.widget_mut(screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, has_connect_info);
            }
            if has_connect_info {
                let _ = screen.blur_edit();
            }
        }
    }

    let detected_bg = if has_connect_info {
        None
    } else {
        shell
            .screens()
            .iter()
            .rev()
            .filter(|s| s.hash != LEGACY_LOGIN_BG_HASH && s.hash != LEGACY_CONNECT_INFO_HASH)
            .find_map(|s| {
                let root = s.tree.root().and_then(|id| s.tree.widget(id));
                if root.is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN)) {
                    return None;
                }
                let from_prop = root
                    .and_then(|w| w.props.get_text("LoginBg"))
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| v.to_string());
                from_prop.or_else(|| match s.hash {
                    LEGACY_CREATE_ROLE_HASH => Some("Login4".to_string()),
                    LEGACY_ROLE_SELECT_HASH => Some("Login3".to_string()),
                    LEGACY_REALM_SELECT_HASH => Some("Login2".to_string()),
                    LEGACY_LOGIN_HASH => Some("Login5".to_string()),
                    _ => None,
                })
            })
    };

    // Preserve the last non-connect-info LoginBg while KUiConnectInfo is open so
    // KUiLoginBackGround never falls back to the 800x400 `[Init]` section.
    // See `docs/evidence/login-server-select-and-connect-info.md` §2.
    let active_bg = match (detected_bg, active_login_bg) {
        (Some(bg), Some(saved)) => {
            *saved = bg.clone();
            bg
        }
        (Some(bg), None) => bg,
        (None, Some(saved)) => {
            if saved.is_empty() || saved.eq_ignore_ascii_case("Init") {
                *saved = "Login5".to_string();
            }
            saved.clone()
        }
        (None, None) => {
            if has_connect_info {
                "Login5".to_string()
            } else {
                "Init".to_string()
            }
        }
    };

    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_LOGIN_BG_HASH {
            select_legacy_login_bg(screen, &active_bg);
        }
    }
}

pub(super) fn handle_connect_info_cancel(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    login.bishop.disconnect();
    login.authenticated_account = None;
    login.role_select.on_create_failed("");
    login.role_select.on_enter_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login.screen.on_auth_failed("");
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            let _ = shell.close(id);
        }
    }
    let closed = close_connect_info(shell, login);
    let opened = restore_connect_return_target(shell, login, ConnectReturnTarget::Login, now_ms);
    (closed, opened)
}

pub(super) fn handle_connect_info_confirm(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let target = match login.connect_info.stage() {
        ConnectInfoStage::Error { return_to, .. } => return_to.clone(),
        _ => ConnectReturnTarget::Login,
    };
    if let ConnectReturnTarget::ConfirmDeleteRole { role_name } = target {
        let opened = open_connect_info_confirm_delete(shell, login, role_name, now_ms);
        return (None, opened);
    }
    let closed = close_connect_info(shell, login);
    let opened = restore_connect_return_target(shell, login, target, now_ms);
    (closed, opened)
}

pub(super) fn handle_connect_info_del_role(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let ConnectInfoStage::ConfirmDeleteRole { role_name } = login.connect_info.stage().clone()
    else {
        return (None, None);
    };
    let mut password = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        .and_then(|screen| {
            let id = screen.tree.find("Password")?;
            let value = screen.edit_value(id);
            screen.clear_edit(id);
            let _ = screen.blur_edit();
            Some(value)
        })
        .unwrap_or_default();

    if password.is_empty() {
        let msg = login.connect_info.strings().get(15).to_string();
        let opened = open_connect_info_error(
            shell,
            login,
            msg,
            ConnectReturnTarget::ConfirmDeleteRole { role_name },
        );
        return (None, opened);
    }

    let account = login.authenticated_account.clone().unwrap_or_default();
    let send_res = login.bishop.delete_role(&account, &password, &role_name);
    password.clear();

    match send_res {
        Ok(_) => {
            login.role_select.begin_delete(&role_name);
            let opened = open_connect_info_progress(
                shell,
                login,
                ConnectInfoStage::DeletingRole { role_name },
            );
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
            (None, opened)
        }
        Err(err) => {
            if login.bishop.has_live_link() {
                login.role_select.on_delete_failed(&err.to_string());
                let msg = login.connect_info.strings().get(20).to_string();
                let opened =
                    open_connect_info_error(shell, login, msg, ConnectReturnTarget::RoleSelect);
                (None, opened)
            } else {
                return_to_login_on_disconnect(shell, login, audio, &err.to_string(), now_ms);
                (Some(LEGACY_CONNECT_INFO_HASH), None)
            }
        }
    }
}

pub(super) fn handle_connect_info_cancel_del_role(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let closed = close_connect_info(shell, login);
    let opened =
        restore_connect_return_target(shell, login, ConnectReturnTarget::RoleSelect, now_ms);
    (closed, opened)
}

pub(super) fn handle_realm_confirm(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let closed = shell
        .screens()
        .iter()
        .find(|s| is_realm_select_hash(s.hash))
        .map(|s| s.id)
        .and_then(|id| shell.close(id));
    let opened = if !shell.screens().iter().any(|s| is_login_hash(s.hash))
        && shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some()
        && shell.open_full(LEGACY_LOGIN_HASH, false, false)
    {
        Some(LEGACY_LOGIN_HASH)
    } else {
        None
    };
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_widgets(screen);
        login.screen.prefill_and_focus(screen, now_ms);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    (closed, opened)
}

pub(super) fn handle_login_submit(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    let attempt = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
        .map(|screen| {
            let attempt = login.screen.try_submit_attempt(screen);
            login.screen.sync_widgets(screen);
            attempt
        })
        .unwrap_or(SubmitAttempt::Ignored);
    match attempt {
        SubmitAttempt::Ready(realm, account, password) => {
            tracing::info!(realm = %realm.name, addr = %realm.addr, "login submitted");
            login.authenticated_account = Some(account.clone());
            login.bishop.submit_login(realm.addr, account, password);
            open_connect_info_progress(shell, login, ConnectInfoStage::ConnectingAccount)
        }
        SubmitAttempt::EmptyCredentials => {
            let msg = login.connect_info.strings().get(15).to_string();
            open_connect_info_error(shell, login, msg, ConnectReturnTarget::Login)
        }
        SubmitAttempt::Ignored => None,
    }
}

pub(super) fn return_to_login_on_disconnect(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
    message: &str,
    now_ms: u32,
) {
    let _ = close_connect_info(shell, login);
    login.authenticated_account = None;
    login.role_select.on_enter_failed("");
    login.role_select.on_create_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login
        .screen
        .on_auth_failed(&format!("DISCONNECTED: {message}"));
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
        LEGACY_REALM_SELECT_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            let _ = shell.close(id);
        }
    }
    let login_hash = if shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some() {
        LEGACY_LOGIN_HASH
    } else {
        LOGIN_SCREEN_HASH
    };
    if !shell.screens().iter().any(|s| is_login_hash(s.hash)) {
        let _ = shell.open_full(login_hash, false, false);
    }
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_widgets(screen);
        login.screen.prefill_and_focus(screen, now_ms);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    if let Some(audio) = audio {
        audio.enter_title_screen();
    }
}

pub(super) fn return_to_realm_select_on_role_cancel(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
) -> (Option<u32>, Option<u32>) {
    let _ = close_connect_info(shell, login);
    login.authenticated_account = None;
    login.role_select.on_enter_failed("");
    login.role_select.on_create_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login.screen.on_auth_failed("");
    let mut closed = None;
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
        LOGIN_SCREEN_HASH,
        LEGACY_LOGIN_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            if let Some(closed_hash) = shell.close(id) {
                if closed_hash == LEGACY_ROLE_SELECT_HASH || closed.is_none() {
                    closed = Some(closed_hash);
                }
            }
        }
    }
    let opened = if !shell
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        && shell.open_full(LEGACY_REALM_SELECT_HASH, false, false)
    {
        Some(LEGACY_REALM_SELECT_HASH)
    } else {
        None
    };
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_realm_select_widgets(screen);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    if let Some(audio) = audio {
        audio.enter_title_screen();
    }
    (closed, opened)
}

fn bind_and_sync_dynamic_password_screen<'a>(
    shell: &'a mut DawnUiShell,
    challenge: &BishopDynamicPasswordChallenge,
) -> Option<&'a mut OpenScreen> {
    let layout = shell.loader().by_hash(LEGACY_DYNAMIC_PASSWORD_HASH);
    let tries = challenge.try_times_left.to_string();
    let labels = [
        ("Series", "%s", challenge.series.as_str()),
        ("TryTimes", "%d", tries.as_str()),
    ]
    .map(|(name, placeholder, value)| {
        let template = layout
            .and_then(|doc| doc.section(name))
            .and_then(|section| section.get_text("$Text"))
            .map(|text| text.into_owned());
        (name, placeholder, value, template)
    });
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)?;
    for (name, script) in [
        ("Confirm", SCRIPT_DYN_PW_CONFIRM),
        ("ReSend", SCRIPT_DYN_PW_RESEND),
        ("Cancel", SCRIPT_DYN_PW_CANCEL),
    ] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(script));
    }
    bind_legacy_widget(screen, "Input", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("Input") {
        screen.clear_edit(id);
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert("$Text", RawValue::text(""));
        }
    }
    for (name, placeholder, value, template) in labels {
        if let Some(widget) = screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget_mut(id))
        {
            let text = template
                .or_else(|| widget.props.get_text("$Text").map(|t| t.into_owned()))
                .filter(|t| t.contains(placeholder))
                .map_or_else(|| value.to_owned(), |t| t.replace(placeholder, value));
            widget.props.insert("$Text", RawValue::text(text));
        }
    }
    if let Some(widget) = screen
        .tree
        .find("LastError")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        widget.flags.set(
            jx2_ui::tree::WidgetFlags::HIDDEN,
            !challenge.show_last_error,
        );
    }
    Some(screen)
}

const LEGACY_LOGIN_SHELL_HASHES: [u32; 8] = [
    LEGACY_LOGIN_BG_HASH,
    LEGACY_LOGIN_HASH,
    LEGACY_REALM_SELECT_HASH,
    LEGACY_ROLE_SELECT_HASH,
    LEGACY_CREATE_ROLE_HASH,
    LEGACY_CONNECT_INFO_HASH,
    LEGACY_SYSTEM_MENU_HASH,
    LEGACY_OPTIONS_HASH,
];

fn build_login_shell(
    viewport: (i32, i32),
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    login_screen: &LoginScreen,
    allow_synthetic_fallback: bool,
) -> Result<DawnUiShell, UiError> {
    let viewport = (viewport.0.max(1), viewport.1.max(1));
    if let Some(source) = pak_source {
        match LayoutLoader::from_archive_hashes(
            &LEGACY_LOGIN_SHELL_HASHES,
            source.borrow().archives(),
        ) {
            Ok(mut loader) => {
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_DYNAMIC_PASSWORD_HASH)
                {
                    loader.upsert(doc);
                }
                if let Some(doc) = loader.by_hash(LEGACY_CONNECT_INFO_HASH).cloned() {
                    loader.upsert(prepare_legacy_connect_info_layout(&doc));
                }
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_LOGO_HASH)
                {
                    loader.upsert(prepare_legacy_logo_layout(&doc, viewport));
                }
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_LOADING_HASH)
                {
                    loader.upsert(doc);
                }
                let mut shell =
                    DawnUiShell::new(loader, viewport, Box::new(MemoryClipboard::default()));
                shell.set_sprite_dimensions(Box::new(source.clone()));
                let _ = shell.open_full(LEGACY_LOGIN_BG_HASH, false, false);
                let _ = shell.open_full(LEGACY_REALM_SELECT_HASH, false, false);
                for screen in shell.screens_mut() {
                    bind_legacy_screen_widgets(screen);
                    if screen.hash == LEGACY_REALM_SELECT_HASH {
                        login_screen.sync_realm_select_widgets(screen);
                    }
                }
                sync_login_background(&mut shell, None);
                return Ok(shell);
            }
            Err(err) if !allow_synthetic_fallback => return Err(err),
            Err(_) => {}
        }
    }

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![
            system_menu_layout(),
            options_layout(),
            login_layout(),
            role_select_layout(),
            create_role_layout(),
        ]),
        viewport,
        Box::new(MemoryClipboard::default()),
    );
    let _ = shell.open_full(LOGIN_SCREEN_HASH, false, false);
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
    {
        login_screen.sync_widgets(screen);
        login_screen.prefill_and_focus(screen, 0);
    }
    sync_login_background(&mut shell, None);
    Ok(shell)
}

impl ScreenHost {
    /// Opens PAK-backed `KUiLogo` (`0x1085_8ae1`) before `KUiSelServer`; returns `false` if absent (no video probe).
    pub fn open_logo_splash(&mut self) -> bool {
        if self.login.is_none() || self.shell.loader().by_hash(LEGACY_LOGO_HASH).is_none() {
            return false;
        }
        for hash in [LEGACY_REALM_SELECT_HASH, LEGACY_LOGIN_BG_HASH] {
            if let Some(id) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == hash)
                .map(|s| s.id)
            {
                let _ = self.shell.close(id);
            }
        }
        if !self.shell.open_full(LEGACY_LOGO_HASH, false, false) {
            return false;
        }
        if let Some(login) = self.login.as_mut() {
            login.logo_splash_active = true;
            login.logo_splash_start_ms = None;
        }
        true
    }

    /// Returns `true` while the `KUiLogo` boot splash is active.
    #[must_use]
    pub fn is_logo_splash_visible(&self) -> bool {
        self.login.as_ref().is_some_and(|l| l.logo_splash_active)
    }

    pub(super) fn dismiss_logo_splash(&mut self) -> ShellResult {
        let Some(login) = self.login.as_mut() else {
            return ShellResult::default();
        };
        if !login.logo_splash_active {
            return ShellResult::default();
        }
        login.logo_splash_active = false;
        login.logo_splash_start_ms = None;
        let closed = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGO_HASH)
            .map(|s| s.id)
            .and_then(|id| self.shell.close(id));
        let _ = self.shell.open_full(LEGACY_LOGIN_BG_HASH, false, false);
        let _ = self.shell.open_full(LEGACY_REALM_SELECT_HASH, false, false);
        for screen in self.shell.screens_mut() {
            bind_legacy_screen_widgets(screen);
            if screen.hash == LEGACY_REALM_SELECT_HASH {
                login.screen.sync_realm_select_widgets(screen);
            }
        }
        sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
        ShellResult {
            consumed: true,
            redraw: true,
            closed,
            opened: Some(LEGACY_REALM_SELECT_HASH),
            ..ShellResult::default()
        }
    }

    pub fn with_login(
        viewport: (u32, u32),
        realms: Vec<RealmEntry>,
        config_path: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        Self::with_login_catalog(viewport, RealmCatalog::from_flat(realms), config_path)
    }

    pub fn with_login_catalog(
        viewport: (u32, u32),
        catalog: RealmCatalog,
        config_path: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        let login_screen = LoginScreen::with_catalog(catalog, config_path);
        let shell = build_login_shell((w as i32, h as i32), None, &login_screen, true)
            .expect("synthetic login shell cannot fail");
        let bishop = BishopSession::new()?;
        let mut host = Self::new(viewport, shell);
        host.login = Some(LoginState {
            screen: login_screen,
            role_select: RoleSelectScreen::new(),
            role_preview: RolePreviewState::new(),
            bishop,
            authenticated_account: None,
            connect_info: ConnectInfoModal::default(),
            active_login_bg: "Login5".to_string(),
            pending_enter_info: None,
            logo_splash_active: false,
            logo_splash_start_ms: None,
        });
        Ok(host)
    }

    pub fn with_login_and_paks(
        viewport: (u32, u32),
        realms: Vec<RealmEntry>,
        config_path: Option<PathBuf>,
        source: Rc<RefCell<PakSpriteSource>>,
    ) -> Result<Self, UiError> {
        Self::with_login_catalog_and_paks(
            viewport,
            RealmCatalog::from_flat(realms),
            config_path,
            source,
        )
    }

    pub fn with_login_catalog_and_paks(
        viewport: (u32, u32),
        catalog: RealmCatalog,
        config_path: Option<PathBuf>,
        source: Rc<RefCell<PakSpriteSource>>,
    ) -> Result<Self, UiError> {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        let login_screen = LoginScreen::with_catalog(catalog, config_path);
        let shell = build_login_shell((w as i32, h as i32), Some(&source), &login_screen, false)?;
        let bishop = BishopSession::new()?;
        let info_strings = InfoStringTable::from_archives(source.borrow().archives());
        let mut host = Self::new(viewport, shell);
        host.pak_source = Some(source);
        host.login = Some(LoginState {
            screen: login_screen,
            role_select: RoleSelectScreen::new(),
            role_preview: RolePreviewState::new(),
            bishop,
            authenticated_account: None,
            connect_info: ConnectInfoModal::new(info_strings),
            active_login_bg: "Login5".to_string(),
            pending_enter_info: None,
            logo_splash_active: false,
            logo_splash_start_ms: None,
        });
        sync_login_background(
            &mut host.shell,
            host.login.as_mut().map(|l| &mut l.active_login_bg),
        );
        Ok(host)
    }

    pub fn login_catalog(&self) -> Option<&RealmCatalog> {
        self.login.as_ref().map(|login| login.screen.catalog())
    }

    pub fn take_pending_enter_info(&mut self) -> Option<BishopEnterGameInfo> {
        self.login
            .as_mut()
            .and_then(|login| login.pending_enter_info.take())
    }

    pub fn disconnect_active_sessions(&mut self) {
        let active_path = self
            .role_ui_config_path
            .as_deref()
            .or(self.shortcut_ini_path.as_deref());
        if let (Some(path), Some(world)) = (active_path, self.world.as_ref()) {
            let changed = world.shortcuts_modified
                || world.initial_shortcut_bytes.as_deref().is_some_and(|init| {
                    world.shortcuts.export_script_auto_ini_bytes().as_slice() != init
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

    pub(super) fn on_game_transport_disconnected(&mut self, reason: &str) {
        tracing::warn!(%reason, "GameServer disconnected");
        if let Some(world) = self.world.as_mut() {
            let f3_screen = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
            reset_world_on_disconnect(world, f3_screen);
            world
                .session
                .push_system_message(format!("Disconnected: {reason}"));
        }
        if let Some(login) = self.login.as_mut() {
            let _ =
                open_connect_info_error(&mut self.shell, login, reason, ConnectReturnTarget::Login);
        }
    }

    pub fn return_to_login_from_world(&mut self) {
        self.disconnect_active_sessions();
        self.world = None;
        self.legacy_f5_assets = None;
        self.options.discard();
        let viewport = self.shell.viewport();
        let pak_source = self.pak_source.as_ref();
        if let Some(login) = self.login.as_mut() {
            login.connect_info.hide();
            login.role_select.on_enter_failed("");
            login.role_select.on_create_failed("");
            login.role_select.set_roles(Vec::new());
            login.pending_enter_info = None;
            login.screen.on_auth_failed("");
            if let Ok(shell) = build_login_shell(viewport, pak_source, &login.screen, true) {
                self.shell = shell;
                if let Some(audio) = self.audio.as_ref() {
                    self.shell.set_sfx_sink(audio.ui_sfx_sink());
                }
            }
            sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
            sync_role_preview_target(&self.shell, login);
        }
        if let Some(audio) = self.audio.as_mut() {
            audio.stop_world_loops();
            audio.enter_title_screen();
        }
    }

    pub(super) fn return_to_realm_select(&mut self) -> (Option<u32>, Option<u32>) {
        let Some(login) = self.login.as_mut() else {
            return (None, None);
        };
        if self
            .shell
            .loader()
            .by_hash(LEGACY_REALM_SELECT_HASH)
            .is_none()
        {
            return (None, None);
        }
        let _ = close_connect_info(&mut self.shell, login);
        let closed = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .map(|s| s.id)
            .and_then(|id| self.shell.close(id));
        login.bishop.disconnect();
        login.screen.on_auth_failed("");
        let opened = if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REALM_SELECT_HASH)
            && self.shell.open_full(LEGACY_REALM_SELECT_HASH, false, false)
        {
            Some(LEGACY_REALM_SELECT_HASH)
        } else {
            None
        };
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        {
            bind_legacy_screen_widgets(screen);
            login.screen.sync_realm_select_widgets(screen);
        }
        sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
        sync_role_preview_target(&self.shell, login);
        (closed, opened)
    }

    pub(super) fn poll_bishop_events(&mut self, now_ms: u32) {
        let mut begin_world_entry_loading = false;
        if let Some(login) = self.login.as_mut() {
            let events = login.bishop.poll();
            if !events.is_empty() {
                for event in events {
                    match event {
                        BishopEvent::DynamicPasswordChallenge { challenge, .. } => {
                            close_connect_info(&mut self.shell, login);
                            if self
                                .shell
                                .loader()
                                .by_hash(LEGACY_DYNAMIC_PASSWORD_HASH)
                                .is_some()
                                && !self
                                    .shell
                                    .screens()
                                    .iter()
                                    .any(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
                            {
                                self.shell
                                    .open_full(LEGACY_DYNAMIC_PASSWORD_HASH, true, false);
                            }
                            if let Some(screen) =
                                bind_and_sync_dynamic_password_screen(&mut self.shell, &challenge)
                            {
                                if let Some(id) = screen.tree.find("Input") {
                                    let _ = screen.focus_edit(id, now_ms);
                                }
                            } else {
                                handle_connect_info_cancel(&mut self.shell, login, now_ms);
                            }
                        }
                        BishopEvent::AuthFailed {
                            message,
                            result_code,
                            ..
                        } => {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            tracing::warn!(?result_code, %message, "Bishop auth failed");
                            handle_bishop_auth_failed(
                                &mut self.shell,
                                login,
                                &message,
                                result_code,
                            );
                        }
                        BishopEvent::AuthVerified { result, .. } => {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            tracing::info!("Bishop auth verified");
                            if let Some(acct) = result.account_str().filter(|s| !s.is_empty()) {
                                login.authenticated_account = Some(acct.to_string());
                            }
                            login.screen.on_auth_verified();
                            let _ = open_connect_info_progress(
                                &mut self.shell,
                                login,
                                ConnectInfoStage::FetchingRoles,
                            );
                        }
                        BishopEvent::RoleList { roles, .. } => {
                            tracing::info!(role_count = roles.len(), "Bishop role list received");
                            login.role_select.set_roles(roles);
                            let _ = close_connect_info(&mut self.shell, login);
                            for hash in [
                                LOGIN_SCREEN_HASH,
                                LEGACY_LOGIN_HASH,
                                LEGACY_REALM_SELECT_HASH,
                            ] {
                                if let Some(login_id) = self
                                    .shell
                                    .screens()
                                    .iter()
                                    .find(|s| s.hash == hash)
                                    .map(|s| s.id)
                                {
                                    let _ = self.shell.close(login_id);
                                }
                            }
                            let role_hash = if self
                                .shell
                                .loader()
                                .by_hash(LEGACY_ROLE_SELECT_HASH)
                                .is_some()
                            {
                                LEGACY_ROLE_SELECT_HASH
                            } else {
                                ROLE_SELECT_HASH
                            };
                            if !self
                                .shell
                                .screens()
                                .iter()
                                .any(|s| is_role_select_hash(s.hash))
                            {
                                let _ = self.shell.open_full(role_hash, false, false);
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == role_hash)
                                {
                                    bind_legacy_screen_widgets(screen);
                                }
                            }
                            sync_login_background(
                                &mut self.shell,
                                Some(&mut login.active_login_bg),
                            );
                        }
                        BishopEvent::RoleCreated { name, .. } => {
                            login.role_select.on_role_created(&name);
                            let _ = close_connect_info(&mut self.shell, login);
                            if let Some(create_id) = self
                                .shell
                                .screens()
                                .iter()
                                .find(|s| is_create_role_hash(s.hash))
                                .map(|s| s.id)
                            {
                                let _ = self.shell.close(create_id);
                            }
                            sync_login_background(
                                &mut self.shell,
                                Some(&mut login.active_login_bg),
                            );
                        }
                        BishopEvent::RoleCreateFailed { message, .. } => {
                            if login.bishop.has_live_link() {
                                login.role_select.on_create_failed(&message);
                                let modal_msg = login.connect_info.strings().get(7).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    &message,
                                    now_ms,
                                );
                            }
                        }
                        BishopEvent::RoleDeleted { role_name, .. } => {
                            let target = if role_name.is_empty() {
                                login
                                    .connect_info
                                    .pending_delete_role_name()
                                    .map(str::to_string)
                                    .unwrap_or_default()
                            } else {
                                role_name
                            };
                            login.role_select.on_role_deleted(&target);
                            let _ = close_connect_info(&mut self.shell, login);
                            let _ = restore_connect_return_target(
                                &mut self.shell,
                                login,
                                ConnectReturnTarget::RoleSelect,
                                now_ms,
                            );
                        }
                        BishopEvent::RoleDeleteFailed { error_code, .. } => {
                            if login.bishop.has_live_link() {
                                let info_id = if error_code == 2 { 31 } else { 20 };
                                let modal_msg =
                                    login.connect_info.strings().get(info_id).to_string();
                                login.role_select.on_delete_failed(&modal_msg);
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    "Bishop delete role connection lost",
                                    now_ms,
                                );
                            }
                        }
                        BishopEvent::EnterGameInfo { info, .. } => {
                            tracing::info!(ip = %std::net::Ipv4Addr::from(info.game_ip), port = info.game_port, "Bishop enter-game info; connecting GameServer");
                            login.pending_enter_info = Some(info.clone());
                            if self.world_bootstrap.is_none() {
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
                            } else if let Err(err) =
                                self.game_transport.connect(login.bishop.runtime(), &info)
                            {
                                tracing::warn!(%err, "GameServer connect rejected");
                                login.role_select.on_enter_failed(&err.to_string());
                                let modal_msg = login.connect_info.strings().get(2).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                begin_world_entry_loading = true;
                            }
                        }
                        BishopEvent::EnterGameFailed { message, .. } => {
                            tracing::warn!(%message, "Bishop enter-game failed");
                            if login.bishop.has_live_link() {
                                login.role_select.on_enter_failed(&message);
                                let modal_msg = login.connect_info.strings().get(4).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    &message,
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
                    .find(|s| is_login_hash(s.hash))
                {
                    login.screen.sync_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_create_role_hash(s.hash))
                {
                    login.role_select.sync_create_widgets(screen);
                }
            }
        }

        if begin_world_entry_loading {
            self.world_entry_loading = true;
            self.loading.begin_map_transition(0, "");
            self.open_loading_overlay();
        }
    }
}
