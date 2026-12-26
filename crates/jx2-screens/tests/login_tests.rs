use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_ERR_ACCOUNT_STATE,
    BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_LOGIN,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_ui::layout::RawValue;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::{WidgetFlags, WidgetId};
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{ShellResult, UiAction};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Builder;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;
use panel_backdrop::{assert_panel_backdrop, assert_solid_backdrop_before};

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    bytes[0] = BISHOP_OPCODE_LOGIN;
    bytes[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    bytes[3..7].copy_from_slice(&result_code.to_le_bytes());
    let acct_bytes = account.as_bytes();
    let len = acct_bytes.len().min(32);
    bytes[7..7 + len].copy_from_slice(&acct_bytes[..len]);
    bytes[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
    bytes[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
    bytes
}

async fn send_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_login_request(stream: &mut TcpStream) -> BishopLoginRequest {
    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            assert!(frame.identify_code.is_some());
            return BishopLoginRequest::decode(&frame.payload).expect("valid login request");
        }
        let n = stream.read(&mut buf).await.expect("read login");
        assert!(n > 0, "unexpected EOF before login request");
        framer.feed(&buf[..n]);
    }
}

fn click_at(
    host: &mut ScreenHost,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FontMetrics<'_>,
) -> (ShellResult, ShellResult) {
    let device_id = DeviceId::dummy();
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms,
        metrics,
    );
    let press = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    let release = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    (press, release)
}

fn physical_key_for_ascii(ch: char) -> PhysicalKey {
    let code = match ch {
        'a' => WinitKeyCode::KeyA,
        'b' => WinitKeyCode::KeyB,
        'c' => WinitKeyCode::KeyC,
        'e' => WinitKeyCode::KeyE,
        'h' => WinitKeyCode::KeyH,
        'n' => WinitKeyCode::KeyN,
        'r' => WinitKeyCode::KeyR,
        's' => WinitKeyCode::KeyS,
        't' => WinitKeyCode::KeyT,
        '1' => WinitKeyCode::Digit1,
        '2' => WinitKeyCode::Digit2,
        '3' => WinitKeyCode::Digit3,
        _ => {
            return PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified);
        }
    };
    PhysicalKey::Code(code)
}

fn type_text(host: &mut ScreenHost, text: &str, now_ms: u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let key = physical_key_for_ascii(ch);
        let press =
            host.handle_keyboard_input(key, ElementState::Pressed, false, Some(s), now_ms, metrics);
        assert!(press.redraw && press.consumed);
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, now_ms, metrics);
    }
}

fn widget_id(host: &ScreenHost, name: &str) -> WidgetId {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
        .expect("login screen must be open");
    screen.tree.find(name).expect("widget must exist")
}

fn assert_login_result_stripped(
    host: &mut ScreenHost,
    result: &ShellResult,
    password_id: WidgetId,
    secret: &str,
) {
    assert!(
        !result.scripts.iter().any(|s| {
            s == "LoginSubmit()" || s == "RealmNext()" || s == "RealmPrev()" || s.contains(secret)
        }),
        "login script or secret leaked into ShellResult::scripts: {:?}",
        result.scripts
    );
    assert!(
        !result.actions.iter().any(|a| match a {
            UiAction::RunScript(s) => {
                s == "LoginSubmit()" || s == "RealmNext()" || s == "RealmPrev()"
            }
            UiAction::TextCommitted { widget, text } => {
                *widget == password_id || text == secret
            }
            _ => false,
        }),
        "login action or secret leaked into ShellResult::actions: {:?}",
        result.actions
    );
    assert!(
        host.drain_scripts().is_empty(),
        "DawnUiShell script queue was not drained"
    );
}

fn widget_text(host: &ScreenHost, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
        .expect("login screen must be open");
    let id = screen.tree.find(name).expect("widget must exist");
    let widget = screen.tree.widget(id).expect("widget node must exist");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn password_value(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
        .expect("login screen must be open");
    let id = screen
        .tree
        .find("PasswordEdit")
        .expect("PasswordEdit must exist");
    screen.edit_value(id)
}

fn is_submit_disabled(host: &ScreenHost) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
        .expect("login screen must be open");
    let id = screen.tree.find("SubmitBtn").expect("SubmitBtn must exist");
    screen
        .tree
        .widget(id)
        .expect("SubmitBtn node must exist")
        .flags
        .contains(WidgetFlags::DISABLED)
}

fn poll_until_status<F>(host: &mut ScreenHost, timeout: Duration, mut pred: F) -> String
where
    F: FnMut(&str) -> bool,
{
    let deadline = Instant::now() + timeout;
    let mut now_ms = 100u32;
    loop {
        host.tick(now_ms);
        let status = widget_text(host, "StatusText");
        if pred(&status) {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for status; last status = {status:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
}

#[test]
fn sign_in_failure_can_retry_on_the_selected_realm() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");

    let unused_addr = {
        let listener = peer_rt
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("bind temp listener");
        listener.local_addr().expect("temp addr")
    };

    let listener = peer_rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind r2 listener");
    let r2_addr: SocketAddr = listener.local_addr().expect("r2 addr");
    let (req_tx, req_rx) = mpsc::channel::<BishopLoginRequest>();

    peer_rt.spawn(async move {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().await.expect("accept r2");
            send_handshake(&mut stream).await.expect("send handshake");
            let req = read_login_request(&mut stream).await;
            let _ = req_tx.send(req);
            let code = if attempt == 0 {
                BISHOP_LOGIN_ERR_ACCOUNT_STATE
            } else {
                BISHOP_LOGIN_SUCCESS
            };
            let resp = build_verify_result(code, "thanh");
            let frame =
                encode_frame(FramerMode::Standard4, None, &resp).expect("encode verify result");
            stream.write_all(&frame).await.expect("write verify");
            stream.flush().await.expect("flush verify");
            if attempt == 1 {
                let mut drain = [0u8; 64];
                while matches!(stream.read(&mut drain).await, Ok(n) if n > 0) {}
            }
        }
    });

    let temp_config_path: PathBuf = std::env::temp_dir().join(format!(
        "jx2_login_test_{}_{}.ini",
        std::process::id(),
        Instant::now().elapsed().as_nanos()
    ));
    let _ = std::fs::remove_file(&temp_config_path);

    let realms = vec![
        RealmEntry {
            id: "r1".to_string(),
            name: "REALM ONE".to_string(),
            addr: ServerEndpoint::from(unused_addr),
        },
        RealmEntry {
            id: "r2".to_string(),
            name: "REALM TWO".to_string(),
            addr: ServerEndpoint::from(r2_addr),
        },
    ];

    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host =
        ScreenHost::with_login((800, 600), realms.clone(), Some(temp_config_path.clone()))
            .expect("create ScreenHost::with_login");
    let password_id = widget_id(&host, "PasswordEdit");

    assert_eq!(widget_text(&host, "RealmLabel"), "REALM ONE");

    // 1. Click RealmNext (548, 198) -> "r2", focus AccountEdit (400, 241), type "thanh",
    //    focus PasswordEdit (400, 281), type "secret123" -> assert $Text renders "*********".
    let (realm_press, realm_release) = click_at(&mut host, 548.0, 198.0, 10, &metrics);
    assert_login_result_stripped(&mut host, &realm_press, password_id, "secret123");
    assert_login_result_stripped(&mut host, &realm_release, password_id, "secret123");
    assert_eq!(widget_text(&host, "RealmLabel"), "REALM TWO");

    let _ = click_at(&mut host, 400.0, 241.0, 20, &metrics);
    type_text(&mut host, "thanh", 25, &metrics);
    assert_eq!(widget_text(&host, "AccountEdit"), "thanh");

    let _ = click_at(&mut host, 400.0, 281.0, 30, &metrics);
    type_text(&mut host, "secret123", 35, &metrics);
    assert_eq!(widget_text(&host, "PasswordEdit"), "*********");

    // 2. Click SubmitBtn (306, 328): PasswordEdit cleared immediately, resize while pending works,
    //    synthetic peer receives exactly one BishopLoginRequest on r2 and replies with 0x50003.
    let (submit_press, submit_release) = click_at(&mut host, 306.0, 328.0, 40, &metrics);
    assert_login_result_stripped(&mut host, &submit_press, password_id, "secret123");
    assert_login_result_stripped(&mut host, &submit_release, password_id, "secret123");
    assert_eq!(password_value(&host), "");
    assert_eq!(widget_text(&host, "PasswordEdit"), "");
    assert!(is_submit_disabled(&host));

    let resize_res = host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1024, 768)),
        45,
        &metrics,
    );
    assert!(resize_res.redraw);
    assert_eq!(host.shell().viewport(), (1024, 768));

    let first_req = req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("r2 peer should receive first BishopLoginRequest");
    assert!(first_req.account.starts_with(b"thanh\0"));
    assert!(
        req_rx.try_recv().is_err(),
        "peer must receive exactly one BishopLoginRequest on first submit"
    );

    // 3. Poll host.tick(now_ms) until failure arrives -> StatusText shows failure,
    //    SubmitBtn is re-enabled, and retry via KeyCode::Enter on PasswordEdit succeeds.
    let fail_status = poll_until_status(&mut host, Duration::from_secs(3), |s| s.contains("50003"));
    assert!(
        fail_status.contains("50003"),
        "expected failure status with 0x50003, got: {fail_status}"
    );
    assert!(!is_submit_disabled(&host));

    let _ = click_at(&mut host, 400.0, 281.0, 200, &metrics);
    type_text(&mut host, "secret123", 210, &metrics);
    let enter_submit = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Enter),
        ElementState::Pressed,
        false,
        Some("\r"),
        220,
        &metrics,
    );
    assert_login_result_stripped(&mut host, &enter_submit, password_id, "secret123");
    assert_eq!(password_value(&host), "");
    assert_eq!(widget_text(&host, "PasswordEdit"), "");
    assert!(is_submit_disabled(&host));

    let second_req = req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("r2 peer should receive retry BishopLoginRequest");
    assert!(second_req.account.starts_with(b"thanh\0"));

    let ok_status = poll_until_status(&mut host, Duration::from_secs(3), |s| s == "AUTHENTICATED");
    assert_eq!(ok_status, "AUTHENTICATED");
    assert!(
        is_submit_disabled(&host),
        "sign-in must stay locked while the role list loads"
    );

    // 4. Read temp_config_path from disk -> assert [login] contains last_realm_id=r2,
    //    file contains neither "secret123" nor its MD5 hash, and fresh ScreenHost reloads r2.
    let ini = std::fs::read_to_string(&temp_config_path).expect("read temp config.ini");
    assert!(ini.contains("[login]"), "missing [login] section:\n{ini}");
    assert!(
        ini.contains("last_realm_id=r2"),
        "missing last_realm_id=r2:\n{ini}"
    );
    assert!(
        !ini.contains("secret123"),
        "password leaked to config:\n{ini}"
    );
    let lower_ini = ini.to_ascii_lowercase();
    assert!(
        !lower_ini.contains("4297f44b13955235245b2497399d7a93"),
        "password MD5 leaked to config:\n{ini}"
    );

    let reloaded = ScreenHost::with_login((800, 600), realms, Some(temp_config_path.clone()))
        .expect("reload ScreenHost::with_login");
    assert_eq!(widget_text(&reloaded, "RealmLabel"), "REALM TWO");

    let _ = std::fs::remove_file(&temp_config_path);
}

#[test]
fn keyboard_input_seam_types_text_and_ignores_modified_or_control_chars() {
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "REALM ONE".to_string(),
        addr: ServerEndpoint::new("127.0.0.1", 0),
    }];
    let mut host = ScreenHost::with_login((800, 600), realms, None).expect("with_login");
    assert_panel_backdrop(&host, 0, &metrics, LOGIN_SCREEN_HASH, "SIGN IN");

    let _ = click_at(&mut host, 400.0, 241.0, 10, &metrics);
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyA),
        ElementState::Pressed,
        false,
        Some("a"),
        15,
        &metrics,
    );
    // Released state should not insert a duplicate character.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyA),
        ElementState::Released,
        false,
        Some("a"),
        16,
        &metrics,
    );
    // Control chars like carriage return must not be inserted into the edit box;
    // Enter on AccountEdit advances focus to PasswordEdit.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Enter),
        ElementState::Pressed,
        false,
        Some("\r"),
        17,
        &metrics,
    );
    assert_eq!(
        host.shell().screens().last().unwrap().edits().focused(),
        Some(widget_id(&host, "PasswordEdit"))
    );
    let _ = click_at(&mut host, 400.0, 241.0, 17, &metrics);
    assert_eq!(
        host.shell().screens().last().unwrap().edits().focused(),
        Some(widget_id(&host, "AccountEdit"))
    );
    // Ctrl+A selects all instead of inserting text.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        18,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyA),
        ElementState::Pressed,
        false,
        Some("a"),
        19,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        20,
        &metrics,
    );
    assert_eq!(widget_text(&host, "AccountEdit"), "a");
    let screen = host.shell().screens().last().unwrap();
    let account = widget_id(&host, "AccountEdit");
    let draw = host.draw_list(20, &metrics);
    let account_text_index = draw.items.iter().position(|item| matches!(
        item, jx2_ui::DrawItem::Text(text) if text.widget == account && text.text.as_ref() == "a"
    )).expect("account text");
    for name in ["AccountEdit", "PasswordEdit"] {
        let id = widget_id(&host, name);
        assert_solid_backdrop_before(&draw, screen.tree.widget(id).unwrap(), account_text_index);
    }

    // Replacing selection with a single character verifies Ctrl+A selected "a".
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyB),
        ElementState::Pressed,
        false,
        Some("b"),
        21,
        &metrics,
    );
    assert_eq!(widget_text(&host, "AccountEdit"), "b");

    // Alt+Key must not insert text.
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::AltLeft),
        ElementState::Pressed,
        false,
        None,
        22,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyC),
        ElementState::Pressed,
        false,
        Some("c"),
        23,
        &metrics,
    );
    assert_eq!(widget_text(&host, "AccountEdit"), "b");
}

#[test]
fn startup_fonts_includes_realm_chevron_glyphs() {
    let fonts = startup_fonts().expect("startup_fonts");
    let font = &fonts.fonts()[0];
    for ch in ['<', '>'] {
        let glyph = font
            .glyph(ch as u16)
            .expect("glyph lookup")
            .expect("glyph must exist");
        assert!(
            glyph.alpha.iter().any(|&a| a > 0),
            "glyph {ch:?} must have visible ink"
        );
    }
    let metrics = FontMetrics::new(&fonts);
    assert!(metrics.advance("<", 12) > 0);
    assert!(metrics.advance(">", 12) > 0);
}

#[test]
fn login_submit_persists_recent_servers_to_ui_common_ini() {
    use jx2_app::user_settings::UiCommonConfig;

    let tmp_dir = std::env::temp_dir().join(format!(
        "jx2_login_uicommon_{}_{}",
        std::process::id(),
        Instant::now().elapsed().as_nanos()
    ));
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let config_path = tmp_dir.join("config.ini");
    let ui_common_path = tmp_dir.join("uiCommon.ini");
    std::fs::write(&ui_common_path, "[Options]\noption_01=1\noption_10=1\n").unwrap();

    let realms = vec![
        RealmEntry {
            id: "r1".into(),
            name: "Shiina Eopi".into(),
            addr: ServerEndpoint::new("127.0.0.1", 1),
        },
        RealmEntry {
            id: "r2".into(),
            name: "Backup Realm".into(),
            addr: ServerEndpoint::new("127.0.0.1", 2),
        },
    ];
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = ScreenHost::with_login((800, 600), realms, Some(config_path)).unwrap();
    host.set_ui_common_ini_path(ui_common_path.clone());

    let _ = click_at(&mut host, 400.0, 241.0, 20, &metrics);
    type_text(&mut host, "thanh", 25, &metrics);
    let _ = click_at(&mut host, 400.0, 281.0, 30, &metrics);
    type_text(&mut host, "secret123", 35, &metrics);
    let _ = click_at(&mut host, 306.0, 328.0, 40, &metrics);
    host.disconnect_active_sessions();

    let saved = UiCommonConfig::load(&ui_common_path).expect("reload uiCommon.ini");
    assert_eq!(saved.get_login("LastSelRegion0"), Some("0"));
    assert_eq!(saved.get_login("LastSelServer0"), Some("0"));
    assert_eq!(saved.get_login("LastSelName0"), Some("Shiina Eopi"));
    for slot in [1, 6] {
        assert_eq!(saved.get_login(&format!("LastSelRegion{slot}")), Some("-1"));
        assert_eq!(saved.get_login(&format!("LastSelServer{slot}")), Some("-1"));
        assert_eq!(saved.get_login(&format!("LastSelName{slot}")), Some(""));
    }
    assert_eq!(saved.get_login("SelServerRegion"), Some("0"));
    assert_eq!(saved.get_login("LastGameServer"), Some("Shiina Eopi"));
    assert_eq!((saved.option(1), saved.option(10)), (1, 1));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
