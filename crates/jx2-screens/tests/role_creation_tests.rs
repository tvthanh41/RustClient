use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_CREATE_ROLE_RESULT_SIZE, BISHOP_LOGIN_BODY_LENGTH,
    BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_CREATE_ROLE,
    BISHOP_OPCODE_CREATE_ROLE_RESULT, BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN,
    BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_LIST_HEADER_SIZE,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::role_select::{CREATE_ROLE_HASH, ROLE_SELECT_HASH};
use jx2_ui::layout::RawValue;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{DrawItem, ShellResult, UiAction};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;
use panel_backdrop::assert_panel_backdrop;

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

fn build_empty_role_list_body() -> Vec<u8> {
    let mut body = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE];
    body[0] = BISHOP_OPCODE_ROLE_LIST;
    body[0x0A] = 0;
    body
}

fn build_create_role_result_body(result: u16) -> [u8; BISHOP_CREATE_ROLE_RESULT_SIZE] {
    let mut body = [0u8; BISHOP_CREATE_ROLE_RESULT_SIZE];
    body[0] = BISHOP_OPCODE_CREATE_ROLE_RESULT;
    body[0x25..0x27].copy_from_slice(&result.to_le_bytes());
    body
}

fn decode_enter_role_name(payload: &[u8]) -> String {
    assert_eq!(payload.len(), 37);
    assert_eq!(payload[0], BISHOP_OPCODE_ENTER_GAME);
    assert_eq!(payload[4], 0x0D);
    let end = payload[5..37].iter().position(|&b| b == 0).unwrap_or(32);
    String::from_utf8(payload[5..5 + end].to_vec()).expect("UTF-8 role name")
}

async fn send_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_next_c2s_frame(stream: &mut TcpStream, framer: &mut PacketFramer) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            assert!(frame.identify_code.is_some());
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.expect("read c2s");
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

fn spawn_peer<F, Fut>(rt: &Runtime, handler: F) -> SocketAddr
where
    F: FnOnce(TcpStream) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    rt.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept peer");
        handler(stream).await;
    });
    addr
}

fn spawn_create_role_peer(
    rt: &Runtime,
) -> (SocketAddr, mpsc::Receiver<Vec<u8>>, mpsc::Receiver<String>) {
    let (create_tx, create_rx) = mpsc::channel::<Vec<u8>>();
    let (enter_tx, enter_rx) = mpsc::channel::<String>();
    let addr = spawn_peer(rt, move |mut stream| async move {
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let login_payload = read_next_c2s_frame(&mut stream, &mut framer)
            .await
            .expect("login request");
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        stream.write_all(&verify_frame).await.expect("write verify");

        let role_list = build_empty_role_list_body();
        let role_list_frame =
            encode_frame(FramerMode::Standard4, None, &role_list).expect("encode role list");
        stream
            .write_all(&role_list_frame)
            .await
            .expect("write role list");
        stream.flush().await.expect("flush role list");

        // 1st C2S 0x21 -> reject with result = 0, keep TCP stream open
        let create_1 = read_next_c2s_frame(&mut stream, &mut framer)
            .await
            .expect("first create request");
        assert_eq!(create_1[0], BISHOP_OPCODE_CREATE_ROLE);
        let _ = create_tx.send(create_1);
        let reject = build_create_role_result_body(0);
        let reject_frame =
            encode_frame(FramerMode::Standard4, None, &reject).expect("encode create reject");
        stream.write_all(&reject_frame).await.expect("write reject");
        stream.flush().await.expect("flush reject");

        // Subsequent C2S 0x21 confirm with result = 1; C2S 0x23 records entered role name.
        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            match payload.first().copied() {
                Some(BISHOP_OPCODE_CREATE_ROLE) => {
                    let _ = create_tx.send(payload);
                    let confirm = build_create_role_result_body(1);
                    let confirm_frame = encode_frame(FramerMode::Standard4, None, &confirm)
                        .expect("encode create confirm");
                    stream
                        .write_all(&confirm_frame)
                        .await
                        .expect("write confirm");
                    stream.flush().await.expect("flush confirm");
                }
                Some(BISHOP_OPCODE_ENTER_GAME) => {
                    let role_name = decode_enter_role_name(&payload);
                    let _ = enter_tx.send(role_name);
                    break;
                }
                _ => {}
            }
        }
    });
    (addr, create_rx, enter_rx)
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
        'o' => WinitKeyCode::KeyO,
        'r' => WinitKeyCode::KeyR,
        's' => WinitKeyCode::KeyS,
        't' => WinitKeyCode::KeyT,
        'w' => WinitKeyCode::KeyW,
        '_' => WinitKeyCode::Minus,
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
        let _ =
            host.handle_keyboard_input(key, ElementState::Pressed, false, Some(s), now_ms, metrics);
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, now_ms, metrics);
    }
}

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn screen_widget_text(host: &ScreenHost, hash: u32, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .expect("screen must be open");
    let id = screen.tree.find(name).expect("widget must exist");
    let widget = screen.tree.widget(id).expect("widget node must exist");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn is_widget_disabled(host: &ScreenHost, hash: u32, name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .expect("screen must be open");
    let id = screen.tree.find(name).expect("widget must exist");
    screen
        .tree
        .widget(id)
        .expect("widget node must exist")
        .flags
        .contains(WidgetFlags::DISABLED)
}

fn submit_sign_in(host: &mut ScreenHost, now_ms: u32, metrics: &FontMetrics<'_>) {
    let _ = click_at(host, 400.0, 241.0, now_ms, metrics);
    type_text(host, "thanh", now_ms + 5, metrics);
    let _ = click_at(host, 400.0, 281.0, now_ms + 10, metrics);
    type_text(host, "secret123", now_ms + 15, metrics);
    let _ = click_at(host, 306.0, 328.0, now_ms + 20, metrics);
}

fn wait_for_role_select(host: &mut ScreenHost, start_ms: u32) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = start_ms;
    loop {
        host.tick(now_ms);
        if has_screen(host, ROLE_SELECT_HASH) {
            return now_ms;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for ROLE_SELECT_HASH transition"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
}

fn login_to_role_select(addr: SocketAddr, metrics: &FontMetrics<'_>) -> ScreenHost {
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(addr),
    }];
    let mut host = ScreenHost::with_login((800, 600), realms, None).expect("with_login");
    assert!(has_screen(&host, LOGIN_SCREEN_HASH));

    submit_sign_in(&mut host, 10, metrics);
    let _ = wait_for_role_select(&mut host, 50);
    host
}

fn assert_create_scripts_stripped(host: &mut ScreenHost, result: &ShellResult) {
    for script in ["RoleCreateOpen()", "RoleCreateBack()", "RoleCreateSubmit()"] {
        assert!(
            !result.scripts.iter().any(|s| s == script),
            "{script} leaked into ShellResult::scripts: {:?}",
            result.scripts
        );
        assert!(
            !result
                .actions
                .iter()
                .any(|a| matches!(a, UiAction::RunScript(s) if s == script)),
            "{script} leaked into ShellResult::actions: {:?}",
            result.actions
        );
    }
    assert!(
        host.drain_scripts().is_empty(),
        "DawnUiShell script queue was not drained"
    );
}

#[test]
fn creation_keeps_the_list_server_owned() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (addr, create_rx, enter_rx) = spawn_create_role_peer(&rt);
    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = login_to_role_select(addr, &metrics);

    assert!(!is_widget_disabled(
        &host,
        ROLE_SELECT_HASH,
        "OpenCreateBtn"
    ));

    // 1. Open Create Role modal and submit empty name -> 0 wire packets + StatusText error.
    let (_, open_release) = click_at(&mut host, 478.0, 356.0, 100, &metrics);
    assert_create_scripts_stripped(&mut host, &open_release);
    assert!(has_screen(&host, CREATE_ROLE_HASH));
    let root_rect = |hash| {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|screen| screen.hash == hash)
            .unwrap();
        screen.tree.widget(screen.root).unwrap().absolute
    };
    let select_root = root_rect(ROLE_SELECT_HASH);
    let create_root = root_rect(CREATE_ROLE_HASH);
    assert!(create_root.height >= 280);
    assert_eq!(create_root.intersect(&select_root), select_root);
    assert_panel_backdrop(&host, 100, &metrics, CREATE_ROLE_HASH, "CREATE ROLE");

    let (_, empty_submit) = click_at(&mut host, 306.0, 254.0, 110, &metrics);
    assert_create_scripts_stripped(&mut host, &empty_submit);
    host.tick(120);
    assert!(
        create_rx.try_recv().is_err(),
        "empty role name must not send any wire packet"
    );
    assert!(has_screen(&host, CREATE_ROLE_HASH));
    let empty_err = screen_widget_text(&host, CREATE_ROLE_HASH, "StatusText");
    assert!(
        !empty_err.is_empty(),
        "empty role name must show a visible StatusText error"
    );
    assert!(!is_widget_disabled(&host, CREATE_ROLE_HASH, "CreateBtn"));
    assert!(!is_widget_disabled(&host, CREATE_ROLE_HASH, "BackBtn"));

    // 2. Type "hero_new" and click CreateBtn -> server returns result = 0.
    let _ = click_at(&mut host, 400.0, 205.0, 130, &metrics);
    type_text(&mut host, "hero_new", 140, &metrics);
    let (_, submit_1) = click_at(&mut host, 306.0, 254.0, 150, &metrics);
    assert_create_scripts_stripped(&mut host, &submit_1);

    let wire_1 = create_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("expected first C2S 0x21");
    assert_eq!(
        wire_1,
        vec![0x21, 0x00, 0x00, 0x00, b'h', b'e', b'r', b'o', b'_', b'n', b'e', b'w', 0x00]
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 160u32;
    loop {
        host.tick(now_ms);
        if !is_widget_disabled(&host, CREATE_ROLE_HASH, "CreateBtn") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for server rejection to re-enable CreateBtn"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
    assert!(has_screen(&host, CREATE_ROLE_HASH));
    assert!(!is_widget_disabled(&host, CREATE_ROLE_HASH, "BackBtn"));
    assert!(!is_widget_disabled(
        &host,
        ROLE_SELECT_HASH,
        "OpenCreateBtn"
    ));
    let reject_status = screen_widget_text(&host, CREATE_ROLE_HASH, "StatusText");
    assert!(
        reject_status.contains("code=0"),
        "expected server rejection status, got {reject_status:?}"
    );
    let role_select_root = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == ROLE_SELECT_HASH)
        .expect("ROLE_SELECT_HASH must be open")
        .root;
    let draw_after_reject = host.draw_list(now_ms, &metrics);
    assert!(
        !draw_after_reject.items.iter().any(|item| {
            matches!(
                item,
                DrawItem::Text(cmd) if cmd.widget == role_select_root && cmd.text.as_ref() == "hero_new"
            )
        }),
        "rejected role must not be added to RoleSelectScreen"
    );

    // 3. Click CreateBtn again on the same connection -> server returns result = 1.
    let (_, submit_2) = click_at(&mut host, 306.0, 254.0, now_ms + 10, &metrics);
    assert_create_scripts_stripped(&mut host, &submit_2);

    let wire_2 = create_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("expected second C2S 0x21");
    assert_eq!(wire_2, wire_1);

    let deadline = Instant::now() + Duration::from_secs(3);
    now_ms += 20;
    loop {
        host.tick(now_ms);
        if !has_screen(&host, CREATE_ROLE_HASH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for CREATE_ROLE_HASH to close after confirmation"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert!(
        !is_widget_disabled(&host, ROLE_SELECT_HASH, "OpenCreateBtn"),
        "OpenCreateBtn must stay enabled with 1 role (< 3)"
    );
    let draw_after_confirm = host.draw_list(now_ms, &metrics);
    assert!(
        draw_after_confirm
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == "hero_new")),
        "confirmed role must be rendered in RoleSelectScreen"
    );

    // 4. Create 2nd and 3rd roles -> OpenCreateBtn stays enabled after 2, disables only after 3.
    for (name, expect_disabled_after) in [("hero_2", false), ("hero_3", true)] {
        let (_, open_rel) = click_at(&mut host, 478.0, 356.0, now_ms + 10, &metrics);
        assert_create_scripts_stripped(&mut host, &open_rel);
        assert!(has_screen(&host, CREATE_ROLE_HASH));
        let _ = click_at(&mut host, 400.0, 205.0, now_ms + 20, &metrics);
        type_text(&mut host, name, now_ms + 30, &metrics);
        let (_, submit_rel) = click_at(&mut host, 306.0, 254.0, now_ms + 40, &metrics);
        assert_create_scripts_stripped(&mut host, &submit_rel);

        let wire = create_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("expected C2S 0x21 for additional role");
        assert_eq!(wire[0], BISHOP_OPCODE_CREATE_ROLE);
        assert_eq!(wire[1], 0x00);

        let deadline = Instant::now() + Duration::from_secs(3);
        now_ms += 50;
        loop {
            host.tick(now_ms);
            if !has_screen(&host, CREATE_ROLE_HASH) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for CREATE_ROLE_HASH to close after creating {name}"
            );
            std::thread::sleep(Duration::from_millis(10));
            now_ms = now_ms.saturating_add(16);
        }
        assert_eq!(
            is_widget_disabled(&host, ROLE_SELECT_HASH, "OpenCreateBtn"),
            expect_disabled_after,
            "OpenCreateBtn disabled state mismatch after creating {name}"
        );
    }

    // Select row 0 ("hero_new") and click EnterBtn -> sends C2S 0x23 naming "hero_new".
    let _ = click_at(&mut host, 316.0, 196.0, now_ms + 10, &metrics);
    let _ = click_at(&mut host, 306.0, 356.0, now_ms + 20, &metrics);
    let entered = enter_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("expected C2S 0x23 after role creation");
    assert_eq!(entered, "hero_new");
}

#[test]
fn create_role_eof_returns_to_login_with_disconnected_status() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    let (create_tx, create_rx) = mpsc::channel::<Vec<u8>>();

    rt.spawn(async move {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().await.expect("accept peer");
            if send_handshake(&mut stream).await.is_err() {
                return;
            }
            let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
            let login_payload = read_next_c2s_frame(&mut stream, &mut framer)
                .await
                .expect("login request");
            let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

            let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
            let verify_frame =
                encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
            stream.write_all(&verify_frame).await.expect("write verify");

            let role_list = build_empty_role_list_body();
            let role_list_frame =
                encode_frame(FramerMode::Standard4, None, &role_list).expect("encode role list");
            stream
                .write_all(&role_list_frame)
                .await
                .expect("write role list");
            stream.flush().await.expect("flush role list");

            if attempt == 0 {
                let create = read_next_c2s_frame(&mut stream, &mut framer)
                    .await
                    .expect("create request");
                assert_eq!(create[0], BISHOP_OPCODE_CREATE_ROLE);
                let _ = create_tx.send(create);
                let _ = stream.shutdown().await;
            } else {
                let _ = read_next_c2s_frame(&mut stream, &mut framer).await;
            }
        }
    });

    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut host = login_to_role_select(addr, &metrics);

    let (_, open_release) = click_at(&mut host, 478.0, 356.0, 100, &metrics);
    assert_create_scripts_stripped(&mut host, &open_release);
    assert!(has_screen(&host, CREATE_ROLE_HASH));

    let _ = click_at(&mut host, 400.0, 205.0, 110, &metrics);
    type_text(&mut host, "hero_new", 120, &metrics);
    let (_, submit_release) = click_at(&mut host, 306.0, 254.0, 130, &metrics);
    assert_create_scripts_stripped(&mut host, &submit_release);
    assert!(is_widget_disabled(&host, CREATE_ROLE_HASH, "CreateBtn"));
    assert!(is_widget_disabled(&host, CREATE_ROLE_HASH, "BackBtn"));

    let wire = create_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("expected C2S 0x21 before EOF");
    assert_eq!(wire[0], BISHOP_OPCODE_CREATE_ROLE);

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 150u32;
    loop {
        host.tick(now_ms);
        if has_screen(&host, LOGIN_SCREEN_HASH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for C2S 0x21 EOF to reopen LOGIN_SCREEN_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert!(
        !has_screen(&host, CREATE_ROLE_HASH),
        "CREATE_ROLE_HASH must close after C2S 0x21 EOF"
    );
    assert!(
        !has_screen(&host, ROLE_SELECT_HASH),
        "ROLE_SELECT_HASH must close after C2S 0x21 EOF"
    );
    let login_status = screen_widget_text(&host, LOGIN_SCREEN_HASH, "StatusText");
    assert!(
        login_status.starts_with("DISCONNECTED"),
        "login StatusText must report DISCONNECTED after C2S 0x21 EOF, got {login_status:?}"
    );
    assert!(
        !is_widget_disabled(&host, LOGIN_SCREEN_HASH, "SubmitBtn"),
        "SubmitBtn must be re-enabled on reopened login screen"
    );

    // Re-authenticating from the reopened login screen must land cleanly on ROLE_SELECT_HASH.
    submit_sign_in(&mut host, now_ms.saturating_add(10), &metrics);
    now_ms = wait_for_role_select(&mut host, now_ms.saturating_add(40));
    assert!(!is_widget_disabled(
        &host,
        ROLE_SELECT_HASH,
        "OpenCreateBtn"
    ));

    let _ = click_at(&mut host, 478.0, 356.0, now_ms.saturating_add(10), &metrics);
    assert!(has_screen(&host, CREATE_ROLE_HASH));
    assert_eq!(
        screen_widget_text(&host, CREATE_ROLE_HASH, "StatusText"),
        ""
    );
    assert!(!is_widget_disabled(&host, CREATE_ROLE_HASH, "CreateBtn"));
    assert!(!is_widget_disabled(&host, CREATE_ROLE_HASH, "BackBtn"));
}
