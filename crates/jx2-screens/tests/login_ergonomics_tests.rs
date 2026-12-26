use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_app::config::AppConfig;
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::LEGACY_CONNECT_INFO_HASH;
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{
    LoginScreen, SubmitAttempt, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH, LOGIN_SCREEN_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::list::list_spec;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, ShellResult, UiAction, WidgetId};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, Ime, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn legacy_data_dir() -> Option<PathBuf> {
    let dir = Path::new(REAL_CLIENT_DIR).join("data");
    dir.is_dir().then_some(dir)
}

fn temp_config_path(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "jx2_login_ergonomics_{tag}_{}_{nanos}.ini",
        std::process::id()
    ))
}

fn sample_realms() -> Vec<RealmEntry> {
    vec![
        RealmEntry {
            id: "r1".to_string(),
            name: "REALM ONE".to_string(),
            addr: ServerEndpoint::new("127.0.0.1", 0),
        },
        RealmEntry {
            id: "r2".to_string(),
            name: "REALM TWO".to_string(),
            addr: ServerEndpoint::new("127.0.0.1", 0),
        },
    ]
}

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn widget_id_on(host: &ScreenHost, hash: u32, name: &str) -> WidgetId {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on {hash:#x}"))
}

fn focused_edit_on(host: &ScreenHost, hash: u32) -> Option<WidgetId> {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .and_then(|s| s.edits().focused())
}

fn edit_text_on(host: &ScreenHost, hash: u32, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = widget_id_on(host, hash, name);
    screen.edit_value(id)
}

fn status_text_on(host: &ScreenHost, hash: u32) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = widget_id_on(host, hash, "StatusText");
    screen
        .tree
        .widget(id)
        .and_then(|w| w.props.get_text("$Text"))
        .map(|s| s.into_owned())
        .unwrap_or_default()
}

fn press_key(
    host: &mut ScreenHost,
    key: WinitKeyCode,
    text: Option<&str>,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    *now_ms = now_ms.saturating_add(16);
    let res = host.handle_keyboard_input(
        PhysicalKey::Code(key),
        ElementState::Pressed,
        false,
        text,
        *now_ms,
        metrics,
    );
    *now_ms = now_ms.saturating_add(8);
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(key),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    res
}

fn press_key_repeat(
    host: &mut ScreenHost,
    key: WinitKeyCode,
    text: Option<&str>,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    *now_ms = now_ms.saturating_add(16);
    host.handle_keyboard_input(
        PhysicalKey::Code(key),
        ElementState::Pressed,
        true,
        text,
        *now_ms,
        metrics,
    )
}

fn selected_server_name_on(host: &ScreenHost, now_ms: u32, metrics: &FontMetrics<'_>) -> String {
    let server_list_id = widget_id_on(host, LEGACY_REALM_SELECT_HASH, "ServerList");
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .expect("KUiSelServer open");
    let widget = screen
        .tree
        .widget(server_list_id)
        .expect("ServerList widget");
    let sel_color = list_spec(widget).expect("ServerList list_spec").sel_color;
    let draw = host.draw_list(now_ms, metrics);
    let selected: Vec<&str> = draw
        .texts()
        .filter(|t| t.widget == server_list_id && t.color == sel_color)
        .map(|t| t.text.as_ref())
        .collect();
    assert_eq!(
        selected.len(),
        1,
        "expected exactly 1 selected server row, got {selected:?}"
    );
    selected[0].to_string()
}

fn physical_key_for_ascii(ch: char) -> PhysicalKey {
    let code = match ch {
        'a' => WinitKeyCode::KeyA,
        'b' => WinitKeyCode::KeyB,
        'c' => WinitKeyCode::KeyC,
        'd' => WinitKeyCode::KeyD,
        'e' => WinitKeyCode::KeyE,
        'h' => WinitKeyCode::KeyH,
        'i' => WinitKeyCode::KeyI,
        'l' => WinitKeyCode::KeyL,
        'o' => WinitKeyCode::KeyO,
        'p' => WinitKeyCode::KeyP,
        'r' => WinitKeyCode::KeyR,
        's' => WinitKeyCode::KeyS,
        't' => WinitKeyCode::KeyT,
        'w' => WinitKeyCode::KeyW,
        '1' => WinitKeyCode::Digit1,
        '2' => WinitKeyCode::Digit2,
        '3' => WinitKeyCode::Digit3,
        _ => panic!("unsupported test char '{ch}'"),
    };
    PhysicalKey::Code(code)
}

fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        *now_ms = now_ms.saturating_add(16);
        let _ = host.handle_keyboard_input(
            physical_key_for_ascii(ch),
            ElementState::Pressed,
            false,
            Some(s),
            *now_ms,
            metrics,
        );
        *now_ms = now_ms.saturating_add(8);
        let _ = host.handle_keyboard_input(
            physical_key_for_ascii(ch),
            ElementState::Released,
            false,
            None,
            *now_ms,
            metrics,
        );
    }
}

fn click_widget(
    host: &mut ScreenHost,
    hash: u32,
    name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    let rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
        let id = widget_id_on(host, hash, name);
        screen.tree.widget(id).expect("widget").absolute
    };
    let device_id = DeviceId::dummy();
    let x = rect.x as f64 + (rect.width.max(2) as f64) * 0.5;
    let y = rect.y as f64 + (rect.height.max(2) as f64) * 0.5;
    *now_ms = now_ms.saturating_add(16);
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        *now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    );
    host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    )
}

#[test]
fn synthetic_login_autofocus_tab_toggle_and_enter_chain() {
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = ScreenHost::with_login((800, 600), sample_realms(), None).expect("with_login");
    let mut now_ms = 100u32;

    let account_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "AccountEdit");
    let password_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "PasswordEdit");

    // Auto-focus selects AccountEdit when saved account is empty.
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));

    type_ascii(&mut host, "hero", &mut now_ms, &metrics);
    assert_eq!(
        edit_text_on(&host, LOGIN_SCREEN_HASH, "AccountEdit"),
        "hero"
    );

    // Tab toggles AccountEdit -> PasswordEdit -> AccountEdit without losing focus or text.
    let tab1 = press_key(
        &mut host,
        WinitKeyCode::Tab,
        Some("\t"),
        &mut now_ms,
        &metrics,
    );
    assert!(tab1.consumed);
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));
    assert_eq!(
        edit_text_on(&host, LOGIN_SCREEN_HASH, "AccountEdit"),
        "hero"
    );

    let tab2 = press_key(
        &mut host,
        WinitKeyCode::Tab,
        Some("\t"),
        &mut now_ms,
        &metrics,
    );
    assert!(tab2.consumed);
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));

    // Enter on AccountEdit moves focus to PasswordEdit with no TextCommitted leak.
    let enter1 = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(enter1.consumed);
    assert!(
        !enter1
            .actions
            .iter()
            .any(|a| matches!(a, UiAction::TextCommitted { .. })),
        "Enter on AccountEdit must not leak TextCommitted"
    );
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));
    assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "");

    // Type password and submit with NumpadEnter.
    type_ascii(&mut host, "pass123", &mut now_ms, &metrics);
    let enter2 = press_key(
        &mut host,
        WinitKeyCode::NumpadEnter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(enter2.consumed);
    assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "SIGNING IN...");
}

fn make_minimal_login_shell() -> DawnUiShell {
    const MINI_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=400\n\
Height=300\n\
[AccountEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=200\n\
Height=24\n\
MaxLen=32\n\
[PasswordEdit]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=10\n\
Top=44\n\
Width=200\n\
Height=24\n\
MaxLen=32\n\
Password=1\n";
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![parse_layout(MINI_INI, LOGIN_SCREEN_HASH)]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LOGIN_SCREEN_HASH, false, false));
    shell
}

#[test]
fn remember_account_persists_to_disk_and_autofocuses_password_on_reopen() {
    let config_path = temp_config_path("disk");
    let _ = std::fs::remove_file(&config_path);

    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    // 1. Save with Remember checked via LoginScreen API + synthetic screen.
    {
        let mut login = LoginScreen::new(sample_realms(), Some(config_path.clone()));
        login.toggle_remember();
        let mut shell = make_minimal_login_shell();
        let screen = shell.screens_mut().last_mut().unwrap();
        let account_id = screen.tree.find("AccountEdit").unwrap();
        let password_id = screen.tree.find("PasswordEdit").unwrap();
        screen.set_edit_text(account_id, "alice");
        screen.set_edit_text(password_id, "secret");
        let attempt = login.try_submit_attempt(screen);
        assert!(matches!(attempt, SubmitAttempt::Ready(_, ref a, _) if a == "alice"));
    }

    let saved_cfg = AppConfig::from_file_or_default(&config_path);
    assert_eq!(saved_cfg.get_extra_value("login", "account"), Some("alice"));
    assert_eq!(
        saved_cfg.get_extra_value("login", "remember_account"),
        Some("1")
    );

    // 2. Reopening ScreenHost prefills AccountEdit and auto-focuses PasswordEdit.
    {
        let mut host =
            ScreenHost::with_login((800, 600), sample_realms(), Some(config_path.clone()))
                .expect("reopen with_login");
        let password_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "PasswordEdit");
        assert_eq!(
            edit_text_on(&host, LOGIN_SCREEN_HASH, "AccountEdit"),
            "alice"
        );
        assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));

        // Typing immediately goes into PasswordEdit and Enter submits.
        let mut now_ms = 200u32;
        type_ascii(&mut host, "pass123", &mut now_ms, &metrics);
        let submit = press_key(
            &mut host,
            WinitKeyCode::Enter,
            Some("\r"),
            &mut now_ms,
            &metrics,
        );
        assert!(submit.consumed);
        assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "SIGNING IN...");
    }

    // 3. Unchecking Remember and submitting clears [Login] Account on disk.
    {
        let mut login = LoginScreen::new(sample_realms(), Some(config_path.clone()));
        login.toggle_remember(); // now unchecked
        let mut shell = make_minimal_login_shell();
        let screen = shell.screens_mut().last_mut().unwrap();
        let account_id = screen.tree.find("AccountEdit").unwrap();
        let password_id = screen.tree.find("PasswordEdit").unwrap();
        screen.set_edit_text(account_id, "alice");
        screen.set_edit_text(password_id, "secret");
        let attempt = login.try_submit_attempt(screen);
        assert!(matches!(attempt, SubmitAttempt::Ready(_, _, _)));
    }

    let cleared_cfg = AppConfig::from_file_or_default(&config_path);
    assert_eq!(cleared_cfg.get_extra_value("login", "account"), Some(""));
    assert_eq!(
        cleared_cfg.get_extra_value("login", "remember_account"),
        Some("0")
    );

    // Reopening after clearing leaves AccountEdit empty and auto-focuses AccountEdit.
    let reopened = ScreenHost::with_login((800, 600), sample_realms(), Some(config_path.clone()))
        .expect("reopen cleared");
    let account_id = widget_id_on(&reopened, LOGIN_SCREEN_HASH, "AccountEdit");
    assert_eq!(
        edit_text_on(&reopened, LOGIN_SCREEN_HASH, "AccountEdit"),
        ""
    );
    assert_eq!(
        focused_edit_on(&reopened, LOGIN_SCREEN_HASH),
        Some(account_id)
    );

    let _ = std::fs::remove_file(&config_path);
}

#[test]
fn legacy_sel_server_and_login_keyboard_navigation_and_connect_info_precedence() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy sprite source");
    let mut host = ScreenHost::with_login_and_paks((800, 600), sample_realms(), None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // ArrowDown / ArrowUp step realm selection on KUiSelServer.
    assert_eq!(
        selected_server_name_on(&host, now_ms, &metrics),
        "REALM ONE"
    );
    let down = press_key(
        &mut host,
        WinitKeyCode::ArrowDown,
        None,
        &mut now_ms,
        &metrics,
    );
    assert!(down.consumed);
    assert_eq!(
        selected_server_name_on(&host, now_ms, &metrics),
        "REALM TWO"
    );
    let up = press_key(
        &mut host,
        WinitKeyCode::ArrowUp,
        None,
        &mut now_ms,
        &metrics,
    );
    assert!(up.consumed);
    assert_eq!(
        selected_server_name_on(&host, now_ms, &metrics),
        "REALM ONE"
    );

    // Enter on KUiSelServer confirms realm, opens KUiLogin, and auto-focuses Account.
    let confirm = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(confirm.consumed);
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));
    let account_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Account");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(account_id));

    // 1st-press Esc on legacy KUiLogin (even while Account is focused) returns to KUiSelServer.
    let esc = press_key(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert!(esc.consumed);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // Re-enter KUiLogin with NumpadEnter.
    let _ = press_key(
        &mut host,
        WinitKeyCode::NumpadEnter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    let account_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Account");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(account_id));

    // Empty submit via Tab -> Password -> Enter opens KUiConnectInfo error modal.
    let password_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Password");
    let _ = press_key(
        &mut host,
        WinitKeyCode::Tab,
        Some("\t"),
        &mut now_ms,
        &metrics,
    );
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(password_id));
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    // Enter on KUiConnectInfo error modal confirms and returns to KUiLogin (re-focusing Account).
    let dismiss = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(dismiss.consumed);
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    let account_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Account");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(account_id));

    // Toggle Remember, type credentials, submit -> KUiConnectInfo ConnectingAccount (CancelBtn visible).
    let _ = click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Remember",
        &mut now_ms,
        &metrics,
    );
    let _ = click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "hero", &mut now_ms, &metrics);
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    let password_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Password");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(password_id));
    type_ascii(&mut host, "pass123", &mut now_ms, &metrics);
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    // Enter while KUiConnectInfo has only CancelBtn must NOT fall through to KUiLogin.
    let noop_enter = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(noop_enter.consumed);
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    // Esc while KUiConnectInfo has CancelBtn cancels and returns to KUiLogin with Password focused.
    let cancel_esc = press_key(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert!(cancel_esc.consumed);
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));

    // Return to KUiSelServer via Esc, then re-open KUiLogin: in-memory Remember prefills "hero"
    // and auto-focuses Password.
    let _ = press_key(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    let password_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Password");
    assert_eq!(edit_text_on(&host, LEGACY_LOGIN_HASH, "Account"), "hero");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(password_id));
}

#[test]
fn login_key_repeat_does_not_blur_leak_commit_or_spurious_submit() {
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = ScreenHost::with_login((800, 600), sample_realms(), None).expect("with_login");
    let mut now_ms = 100u32;

    let account_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "AccountEdit");
    let password_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "PasswordEdit");
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));

    type_ascii(&mut host, "hero", &mut now_ms, &metrics);

    // Holding Tab (is_repeat: true) must NOT blur AccountEdit or toggle focus.
    let tab_repeat = press_key_repeat(
        &mut host,
        WinitKeyCode::Tab,
        Some("\t"),
        &mut now_ms,
        &metrics,
    );
    assert!(tab_repeat.consumed);
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));

    // Holding Enter/NumpadEnter on AccountEdit must NOT leak TextCommitted, change focus, or submit.
    for key in [WinitKeyCode::Enter, WinitKeyCode::NumpadEnter] {
        let rep = press_key_repeat(&mut host, key, Some("\r"), &mut now_ms, &metrics);
        assert!(rep.consumed);
        assert!(
            !rep.actions
                .iter()
                .any(|a| matches!(a, UiAction::TextCommitted { .. })),
            "repeat {key:?} must not leak TextCommitted"
        );
        assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));
        assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "");
    }

    // Advance to PasswordEdit (empty) via non-repeat Enter, then send repeat Enter/NumpadEnter.
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));
    assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "");

    for key in [WinitKeyCode::Enter, WinitKeyCode::NumpadEnter] {
        let rep = press_key_repeat(&mut host, key, Some("\r"), &mut now_ms, &metrics);
        assert!(rep.consumed);
        assert!(
            !rep.actions
                .iter()
                .any(|a| matches!(a, UiAction::TextCommitted { .. })),
            "repeat {key:?} on PasswordEdit must not leak TextCommitted"
        );
        assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));
        assert_eq!(
            status_text_on(&host, LOGIN_SCREEN_HASH),
            "",
            "repeat {key:?} on empty PasswordEdit must not trigger spurious submit"
        );
    }
}

#[test]
fn login_enter_during_ime_preedit_preserves_composition_and_focus() {
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = ScreenHost::with_login((800, 600), sample_realms(), None).expect("with_login");
    let mut now_ms = 100u32;

    let account_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "AccountEdit");
    let password_id = widget_id_on(&host, LOGIN_SCREEN_HASH, "PasswordEdit");
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));

    // Start active IME preedit on AccountEdit.
    now_ms += 16;
    let _ = host.handle_window_event(
        &WindowEvent::Ime(Ime::Preedit("a".to_string(), Some((1, 1)))),
        now_ms,
        &metrics,
    );
    assert!(host.shell().has_active_ime_preedit());

    // Enter / NumpadEnter during active IME preedit must NOT advance focus or discard composition.
    for key in [WinitKeyCode::Enter, WinitKeyCode::NumpadEnter] {
        let res = press_key(&mut host, key, Some("\r"), &mut now_ms, &metrics);
        assert!(res.consumed);
        assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(account_id));
        assert!(
            host.shell().has_active_ime_preedit(),
            "{key:?} must not discard active IME preedit"
        );
        assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "");
    }

    // Commit preedit, advance to PasswordEdit, start IME preedit there, and verify Enter does not submit.
    now_ms += 16;
    let _ = host.handle_window_event(
        &WindowEvent::Ime(Ime::Commit("hero".to_string())),
        now_ms,
        &metrics,
    );
    assert!(!host.shell().has_active_ime_preedit());
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));

    now_ms += 16;
    let _ = host.handle_window_event(
        &WindowEvent::Ime(Ime::Preedit("p".to_string(), Some((1, 1)))),
        now_ms,
        &metrics,
    );
    assert!(host.shell().has_active_ime_preedit());
    let res = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(res.consumed);
    assert_eq!(focused_edit_on(&host, LOGIN_SCREEN_HASH), Some(password_id));
    assert!(host.shell().has_active_ime_preedit());
    assert_eq!(status_text_on(&host, LOGIN_SCREEN_HASH), "");
}

#[test]
fn legacy_pre_game_key_repeat_is_swallowed_on_sel_server_login_and_connect_info() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy sprite source");
    let mut host = ScreenHost::with_login_and_paks((800, 600), sample_realms(), None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    // Repeat Enter/NumpadEnter on KUiSelServer must not advance to KUiLogin.
    for key in [WinitKeyCode::Enter, WinitKeyCode::NumpadEnter] {
        let rep = press_key_repeat(&mut host, key, Some("\r"), &mut now_ms, &metrics);
        assert!(rep.consumed);
        assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
        assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
    }

    // Confirm into KUiLogin.
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    let account_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Account");
    let password_id = widget_id_on(&host, LEGACY_LOGIN_HASH, "Password");
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(account_id));

    // Repeat Tab on KUiLogin must not blur Account.
    let rep_tab = press_key_repeat(
        &mut host,
        WinitKeyCode::Tab,
        Some("\t"),
        &mut now_ms,
        &metrics,
    );
    assert!(rep_tab.consumed);
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(account_id));

    // Advance to Password, then repeat Enter must not submit / open KUiConnectInfo.
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(password_id));
    let rep_enter = press_key_repeat(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(rep_enter.consumed);
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert_eq!(focused_edit_on(&host, LEGACY_LOGIN_HASH), Some(password_id));

    // Fresh Enter submits empty credentials -> opens KUiConnectInfo error modal (ConfirmBtn visible).
    let _ = press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    // Repeat Enter/NumpadEnter on KUiConnectInfo must not dismiss the modal.
    for key in [WinitKeyCode::Enter, WinitKeyCode::NumpadEnter] {
        let rep = press_key_repeat(&mut host, key, Some("\r"), &mut now_ms, &metrics);
        assert!(rep.consumed);
        assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    }
}

#[test]
fn sel_server_escape_requests_exit_and_ignores_repeat() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy sprite source");
    let mut host = ScreenHost::with_login_and_paks((800, 600), sample_realms(), None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!host.exit_requested());

    let repeat_esc = press_key_repeat(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert!(repeat_esc.consumed);
    assert!(!host.exit_requested());

    let fresh_esc = press_key(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert!(fresh_esc.consumed);
    assert!(fresh_esc.redraw);
    assert!(host.exit_requested());
}
