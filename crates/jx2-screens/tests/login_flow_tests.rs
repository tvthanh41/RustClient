use std::net::SocketAddr;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::LEGACY_CONNECT_INFO_HASH;
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::ShellResult;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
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

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    let rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == screen_hash)
            .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
        let id = screen
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("widget {widget_name} missing on {screen_hash:#x}"));
        screen
            .tree
            .widget(id)
            .unwrap_or_else(|| panic!("widget {widget_name} node missing"))
            .absolute
    };
    *now_ms = now_ms.saturating_add(16);
    let (_, release) = click_at(
        host,
        rect.x as f64 + (rect.width.max(2) as f64) * 0.5,
        rect.y as f64 + (rect.height.max(2) as f64) * 0.5,
        *now_ms,
        metrics,
    );
    release
}

fn physical_key_for_ascii(ch: char) -> PhysicalKey {
    let code = match ch {
        'a' => WinitKeyCode::KeyA,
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
        _ => return PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
    };
    PhysicalKey::Code(code)
}

fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        *now_ms = now_ms.saturating_add(16);
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let key = physical_key_for_ascii(ch);
        let _ = host.handle_keyboard_input(
            key,
            ElementState::Pressed,
            false,
            Some(s),
            *now_ms,
            metrics,
        );
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, *now_ms, metrics);
    }
}

fn login_button_disabled(host: &ScreenHost) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .expect("LEGACY_LOGIN_HASH must be open");
    let id = screen.tree.find("Login").expect("Login button");
    screen
        .tree
        .widget(id)
        .expect("Login widget")
        .flags
        .contains(WidgetFlags::DISABLED)
}

async fn send_bishop_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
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
            return BishopLoginRequest::decode(&frame.payload).expect("valid login request");
        }
        let n = stream.read(&mut buf).await.expect("read login");
        assert!(n > 0, "unexpected EOF before login request");
        framer.feed(&buf[..n]);
    }
}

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

fn build_role_list_packet(names: &[&str]) -> Vec<u8> {
    let mut bytes = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + names.len() * BISHOP_ROLE_ENTRY_SIZE];
    bytes[0] = BISHOP_OPCODE_ROLE_LIST;
    bytes[0x0A] = names.len() as u8;
    for (idx, name) in names.iter().enumerate() {
        let base = BISHOP_ROLE_LIST_HEADER_SIZE + idx * BISHOP_ROLE_ENTRY_SIZE;
        let raw = name.as_bytes();
        let len = raw.len().min(BISHOP_ROLE_NAME_SIZE);
        bytes[base..base + len].copy_from_slice(&raw[..len]);
    }
    bytes
}

fn spawn_stalling_bishop(rt: &Runtime) -> (SocketAddr, mpsc::Receiver<()>, mpsc::Receiver<()>) {
    let (login_rx_tx, login_rx_rx) = mpsc::channel();
    let (eof_tx, eof_rx) = mpsc::channel();
    let addr = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                if send_bishop_handshake(&mut stream).await.is_err() {
                    continue;
                }
                let _req = read_login_request(&mut stream).await;
                let _ = login_rx_tx.send(());
                let mut buf = [0u8; 64];
                loop {
                    match stream.read(&mut buf).await {
                        Ok(0) | Err(_) => {
                            let _ = eof_tx.send(());
                            break;
                        }
                        Ok(_) => {}
                    }
                }
            }
        });
        addr
    });
    (addr, login_rx_rx, eof_rx)
}

fn spawn_role_list_bishop(rt: &Runtime, roles: Vec<&'static str>) -> SocketAddr {
    rt.block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            if send_bishop_handshake(&mut stream).await.is_err() {
                return;
            }
            let _req = read_login_request(&mut stream).await;
            let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
            let frame = encode_frame(FramerMode::Standard4, None, &verify).expect("verify frame");
            if stream.write_all(&frame).await.is_err() {
                return;
            }
            let role_list = build_role_list_packet(&roles);
            let frame =
                encode_frame(FramerMode::Standard4, None, &role_list).expect("role list frame");
            let _ = stream.write_all(&frame).await;
            let _ = stream.flush().await;
            let mut buf = [0u8; 64];
            loop {
                match stream.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        });
        addr
    })
}

fn legacy_data_dir() -> Option<std::path::PathBuf> {
    let dir = Path::new(REAL_CLIENT_DIR).join("data");
    if dir.is_dir() {
        Some(dir)
    } else {
        None
    }
}

#[test]
fn legacy_startup_and_sel_server_login_cancel_navigation_are_mutually_exclusive() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (bishop_addr, login_rx, eof_rx) = spawn_stalling_bishop(&rt);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    // 1. Legacy startup opens KUiSelServer (0x2a89b2eb) non-modal, NOT KUiLogin (0x7676fac8).
    assert!(has_screen(&host, LEGACY_LOGIN_BG_HASH));
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!host.shell().has_modal());

    // 2. Clicking Login on KUiSelServer closes 0x2a89b2eb and opens 0x7676fac8 non-modal.
    let res = click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(res.closed, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(res.opened, Some(LEGACY_LOGIN_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!host.shell().has_modal());

    // 3. Submitting login opens KUiConnectInfo; cancelling it disconnects Bishop and
    //    restores KUiLogin, then clicking btnBackSvrSel or Cancel returns to KUiSelServer.
    for back_button in ["btnBackSvrSel", "Cancel"] {
        assert!(
            !login_button_disabled(&host),
            "Login button should be enabled before submit ({back_button})"
        );
        click_widget(
            &mut host,
            LEGACY_LOGIN_HASH,
            "Account",
            &mut now_ms,
            &metrics,
        );
        type_ascii(&mut host, "tester", &mut now_ms, &metrics);
        click_widget(
            &mut host,
            LEGACY_LOGIN_HASH,
            "Password",
            &mut now_ms,
            &metrics,
        );
        type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
        click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
        assert!(
            has_screen(&host, LEGACY_CONNECT_INFO_HASH),
            "KUiConnectInfo should open while auth is pending ({back_button})"
        );
        assert!(
            login_button_disabled(&host),
            "Login button should be disabled while auth is pending ({back_button})"
        );

        login_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("mock bishop should receive login request");

        let cancel_connect_res = click_widget(
            &mut host,
            LEGACY_CONNECT_INFO_HASH,
            "CancelBtn",
            &mut now_ms,
            &metrics,
        );
        assert_eq!(cancel_connect_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
        assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
        assert!(has_screen(&host, LEGACY_LOGIN_HASH));
        assert!(!host.shell().has_modal());

        eof_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("bishop connection must disconnect when cancelling KUiConnectInfo");

        assert!(
            !login_button_disabled(&host),
            "Login button must not be stuck disabled after cancelling KUiConnectInfo"
        );

        let back_res = click_widget(
            &mut host,
            LEGACY_LOGIN_HASH,
            back_button,
            &mut now_ms,
            &metrics,
        );
        assert_eq!(back_res.closed, Some(LEGACY_LOGIN_HASH));
        assert_eq!(back_res.opened, Some(LEGACY_REALM_SELECT_HASH));
        assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
        assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
        assert!(!host.shell().has_modal());
        assert!(
            !host.exit_requested(),
            "{back_button} on KUiLogin must return to KUiSelServer, not exit"
        );

        // Re-enter KUiLogin and confirm pending remains cleared so Login is enabled.
        let reopen_res = click_widget(
            &mut host,
            LEGACY_REALM_SELECT_HASH,
            "Login",
            &mut now_ms,
            &metrics,
        );
        assert_eq!(reopen_res.closed, Some(LEGACY_REALM_SELECT_HASH));
        assert_eq!(reopen_res.opened, Some(LEGACY_LOGIN_HASH));
        assert!(
            !login_button_disabled(&host),
            "Login button must not be stuck disabled after {back_button}"
        );
    }
}

#[test]
fn legacy_role_select_cancel_returns_to_sel_server() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let bishop_addr = spawn_role_list_bishop(&rt, vec!["ThanhLong"]);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "tester", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for LEGACY_ROLE_SELECT_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));

    let cancel_res = click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Cancel",
        &mut now_ms,
        &metrics,
    );

    assert_eq!(cancel_res.closed, Some(LEGACY_ROLE_SELECT_HASH));
    assert_eq!(cancel_res.opened, Some(LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!host.shell().has_modal());
    assert!(!host.exit_requested());

    let reopen_res = click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(reopen_res.closed, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(reopen_res.opened, Some(LEGACY_LOGIN_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(
        !login_button_disabled(&host),
        "Login button must not be stuck disabled after cancelling KUiSelPlayer"
    );
}
