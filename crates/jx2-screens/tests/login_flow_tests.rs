use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::game_login::{GAME_LOGIN_BODY_SIZE, GAME_LOGIN_OPCODE};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::LEGACY_CONNECT_INFO_HASH;
use jx2_screens::host::LEGACY_DYNAMIC_PASSWORD_HASH;
use jx2_screens::host::{
    open_legacy_sprite_source, startup_fonts, ScreenHost, WorldBootstrap, LEGACY_CHAT_PANEL_HASH,
};
use jx2_screens::loading::LEGACY_LOADING_HASH;
use jx2_screens::login::{
    LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_LOGO_HASH, LEGACY_REALM_SELECT_HASH,
};
use jx2_screens::options::LEGACY_SYSTEM_MENU_HASH;
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::layout::WndClass;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{ShellResult, LEGACY_F3_FRAME_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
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

async fn read_next_c2s_payload(
    stream: &mut TcpStream,
    framer: &mut PacketFramer,
) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.expect("read c2s");
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

fn build_enter_game_info_packet(port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let name = b"hero_a";
    body[1..1 + name.len()].copy_from_slice(name);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&4u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x11, 0x22, 0x33]);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&port.to_le_bytes());
    body
}

#[test]
fn legacy_logo_splash_skips_on_input_and_timeout_to_sel_server() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let bishop_addr: SocketAddr = "127.0.0.1:32489".parse().expect("valid socket addr");
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");

    assert!(host.open_logo_splash());
    assert!(host.is_logo_splash_visible());
    assert!(has_screen(&host, LEGACY_LOGO_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGO_HASH)
            .expect("KUiLogo screen open");
        assert_eq!(screen.tree.roots().len(), 1);
        let root = screen
            .tree
            .widget(screen.root)
            .expect("KUiLogo root widget exists");
        assert_eq!(&*root.name, "Logo_BigCenter_800");
        assert_eq!(root.class, WndClass::WndImage);
    }

    let (press, _) = click_at(&mut host, 400.0, 300.0, 10, &metrics);
    assert_eq!(press.closed, Some(LEGACY_LOGO_HASH));
    assert_eq!(press.opened, Some(LEGACY_REALM_SELECT_HASH));
    assert!(!host.is_logo_splash_visible());
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));

    assert!(host.open_logo_splash());
    assert!(host.is_logo_splash_visible());
    host.tick(100);
    assert!(host.is_logo_splash_visible());
    assert!(has_screen(&host, LEGACY_LOGO_HASH));
    host.tick(1_600);
    assert!(!host.is_logo_splash_visible());
    assert!(!has_screen(&host, LEGACY_LOGO_HASH));
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));

    assert!(host.open_logo_splash());
    let key_res = host.handle_input(
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Space,
            is_repeat: false,
        },
        2_000,
        &metrics,
    );
    assert!(key_res.consumed);
    assert!(!host.is_logo_splash_visible());
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
}

#[test]
fn legacy_loading_overlay_shows_on_enter_game_loads_tips_and_hides_on_sync_end() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let game_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game listener");
    let live_game_port = game_listener.local_addr().expect("game addr").port();
    let bishop_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind bishop listener");
    let bishop_addr: SocketAddr = bishop_listener.local_addr().expect("bishop addr");

    rt.spawn(async move {
        let (mut stream, _) = bishop_listener.accept().await.expect("accept bishop");
        send_bishop_handshake(&mut stream)
            .await
            .expect("bishop handshake");
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let login_payload = read_next_c2s_payload(&mut stream, &mut framer)
            .await
            .expect("login request");
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        stream.write_all(&verify_frame).await.expect("write verify");

        let role_frame = encode_frame(
            FramerMode::Standard4,
            None,
            &build_role_list_packet(&["hero_a"]),
        )
        .expect("encode role list");
        stream
            .write_all(&role_frame)
            .await
            .expect("write role list");
        stream.flush().await.expect("flush role list");

        while let Some(payload) = read_next_c2s_payload(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let info = build_enter_game_info_packet(live_game_port);
                let info_frame =
                    encode_frame(FramerMode::Standard4, None, &info).expect("encode enter info");
                stream
                    .write_all(&info_frame)
                    .await
                    .expect("write enter info");
                stream.flush().await.expect("flush enter info");
            }
        }
    });

    let (sync_end_tx, mut sync_end_rx) = tokio::sync::oneshot::channel::<()>();
    let game_peer_handle = rt.spawn(async move {
        let (stream, _) = game_listener.accept().await.expect("accept game client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send game handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_frame = peer_reader.read_packet().await.expect("read login frame");
        assert_eq!(login_frame.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(login_frame[0], GAME_LOGIN_OPCODE);

        let mut dispatcher = ProtocolDispatcher::new();
        let sync_world = ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: 0x0003_0004,
            weather: 0,
            reserved: [0u8; 4],
        });
        let sync_bytes = dispatcher
            .encode_s2c(&sync_world)
            .expect("encode S2cSyncWorld");
        peer_writer
            .write_packet(BytesMut::from(&sync_bytes[..]))
            .await
            .expect("send S2cSyncWorld");

        // Slow PAK loads can outlast the transport's receive idle timeout.
        loop {
            tokio::select! {
                _ = &mut sync_end_rx => break,
                _ = tokio::time::sleep(Duration::from_secs(3)) => {
                    let heartbeat = dispatcher
                        .encode_s2c(&ServerPacket::SyncTime { server_tick: 0, client_tick: 0 })
                        .expect("encode SyncTime");
                    peer_writer
                        .write_packet(BytesMut::from(&heartbeat[..]))
                        .await
                        .expect("send SyncTime");
                }
            }
        }
        let sync_end_bytes = dispatcher
            .encode_s2c(&ServerPacket::SyncEnd)
            .expect("encode SyncEnd");
        peer_writer
            .write_packet(BytesMut::from(&sync_end_bytes[..]))
            .await
            .expect("send SyncEnd");

        let _ = tokio::time::timeout(Duration::from_secs(30), async {
            while peer_reader.read_packet().await.is_ok() {}
        })
        .await;
    });

    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");

    let mut vfs = VirtualFileSystem::new(
        data_dir.parent().unwrap_or(&data_dir),
        FindFileMode::PakFirst,
    );
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    host.set_world_bootstrap(WorldBootstrap {
        vfs: Arc::new(vfs),
        tables: None,
    });

    let mut now_ms = 100u32;
    click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "thanh", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let role_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for LEGACY_ROLE_SELECT_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );

    let loading_deadline = Instant::now() + Duration::from_secs(30);
    while !host.is_loading_screen_visible() {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        if host.is_loading_screen_visible() {
            break;
        }
        assert!(
            Instant::now() < loading_deadline,
            "timed out waiting for KUiLoading world-entry overlay"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(has_screen(&host, LEGACY_LOADING_HASH));
    assert_eq!(host.loading_state().tips.len(), 24);

    let world_deadline = Instant::now() + Duration::from_secs(30);
    while host.world_session().is_none() {
        assert!(
            host.is_loading_screen_visible() && has_screen(&host, LEGACY_LOADING_HASH),
            "KUiLoading overlay must remain visible before world_shell swap"
        );
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < world_deadline,
            "timed out waiting for world_session"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    for _ in 0..5 {
        assert!(
            host.is_loading_screen_visible() && has_screen(&host, LEGACY_LOADING_HASH),
            "KUiLoading overlay must persist across world_shell swap until SyncEnd"
        );
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        std::thread::sleep(Duration::from_millis(10));
    }

    let _ = sync_end_tx.send(());
    let sync_end_deadline = Instant::now() + Duration::from_secs(10);
    while host.is_loading_screen_visible() {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < sync_end_deadline,
            "timed out waiting for KUiLoading overlay to hide after SyncEnd"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!has_screen(&host, LEGACY_LOADING_HASH));

    // Cached VfsFailure(200) must not re-open KUiLoading or swallow HUD clicks on subsequent ticks.
    for _ in 0..3 {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            !host.is_loading_screen_visible() && !has_screen(&host, LEGACY_LOADING_HASH),
            "cached VfsFailure(200) must not re-open KUiLoading after SyncEnd"
        );
    }

    // Fresh in-game VfsFailure(9999) must also close KUiLoading immediately without sticking open.
    let mut dispatcher = ProtocolDispatcher::new();
    let bad_map_bytes = dispatcher
        .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 9999,
            region_id: 0x0001_0001,
            weather: 0,
            reserved: [0u8; 4],
        }))
        .expect("encode S2cSyncWorld(9999)");
    assert!(
        host.world_session_mut()
            .expect("world session")
            .feed_network_frame(&bad_map_bytes),
        "feed S2cSyncWorld(9999)"
    );
    for _ in 0..3 {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            !host.is_loading_screen_visible() && !has_screen(&host, LEGACY_LOADING_HASH),
            "unmapped subworld VfsFailure must not leave KUiLoading stuck open"
        );
    }

    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnRoleInfo",
        &mut now_ms,
        &metrics,
    );
    assert!(
        has_screen(&host, LEGACY_F3_FRAME_HASH),
        "BtnRoleInfo click must remain unblocked after failed map loads"
    );

    host.disconnect_active_sessions();
    assert!(!host.is_loading_screen_visible());
    assert!(!has_screen(&host, LEGACY_LOADING_HASH));
    rt.block_on(game_peer_handle)
        .expect("game peer task finished");
}

#[test]
fn legacy_loading_overlay_closes_on_exit_to_sel_game_before_sync_end() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let game_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game listener");
    let live_game_port = game_listener.local_addr().expect("game addr").port();
    let bishop_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind bishop listener");
    let bishop_addr: SocketAddr = bishop_listener.local_addr().expect("bishop addr");

    rt.spawn(async move {
        let (mut stream, _) = bishop_listener.accept().await.expect("accept bishop");
        send_bishop_handshake(&mut stream)
            .await
            .expect("bishop handshake");
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let login_payload = read_next_c2s_payload(&mut stream, &mut framer)
            .await
            .expect("login request");
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        stream.write_all(&verify_frame).await.expect("write verify");

        let role_frame = encode_frame(
            FramerMode::Standard4,
            None,
            &build_role_list_packet(&["hero_a"]),
        )
        .expect("encode role list");
        stream
            .write_all(&role_frame)
            .await
            .expect("write role list");
        stream.flush().await.expect("flush role list");

        while let Some(payload) = read_next_c2s_payload(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let info = build_enter_game_info_packet(live_game_port);
                let info_frame =
                    encode_frame(FramerMode::Standard4, None, &info).expect("encode enter info");
                stream
                    .write_all(&info_frame)
                    .await
                    .expect("write enter info");
                stream.flush().await.expect("flush enter info");
            }
        }
    });

    let game_peer_handle = rt.spawn(async move {
        let (stream, _) = game_listener.accept().await.expect("accept game client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send game handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_frame = peer_reader.read_packet().await.expect("read login frame");
        assert_eq!(login_frame.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(login_frame[0], GAME_LOGIN_OPCODE);

        let mut dispatcher = ProtocolDispatcher::new();
        let sync_world = ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: 0x0003_0004,
            weather: 0,
            reserved: [0u8; 4],
        });
        let sync_bytes = dispatcher
            .encode_s2c(&sync_world)
            .expect("encode S2cSyncWorld");
        peer_writer
            .write_packet(BytesMut::from(&sync_bytes[..]))
            .await
            .expect("send S2cSyncWorld");

        let _ = tokio::time::timeout(Duration::from_secs(30), async {
            while peer_reader.read_packet().await.is_ok() {}
        })
        .await;
    });

    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");

    let mut vfs = VirtualFileSystem::new(
        data_dir.parent().unwrap_or(&data_dir),
        FindFileMode::PakFirst,
    );
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    host.set_world_bootstrap(WorldBootstrap {
        vfs: Arc::new(vfs),
        tables: None,
    });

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
    type_ascii(&mut host, "thanh", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let role_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for LEGACY_ROLE_SELECT_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );

    let world_deadline = Instant::now() + Duration::from_secs(30);
    while host.world_session().is_none() || !host.is_loading_screen_visible() {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < world_deadline,
            "timed out waiting for active world-entry loading after world_shell swap"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(host.is_loading_screen_visible());
    assert!(has_screen(&host, LEGACY_LOADING_HASH));

    now_ms = now_ms.saturating_add(16);
    let esc_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_res.opened, Some(LEGACY_SYSTEM_MENU_HASH));
    assert!(has_screen(&host, LEGACY_SYSTEM_MENU_HASH));

    click_widget(
        &mut host,
        LEGACY_SYSTEM_MENU_HASH,
        "ExitToSelGame",
        &mut now_ms,
        &metrics,
    );

    assert!(!host.is_loading_screen_visible());
    assert!(!has_screen(&host, LEGACY_LOADING_HASH));
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));

    for _ in 0..3 {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
    }
    assert!(!host.is_loading_screen_visible());
    assert!(!has_screen(&host, LEGACY_LOADING_HASH));

    drop(host);
    rt.block_on(game_peer_handle)
        .expect("game peer task finished");
}

#[test]
fn legacy_login_srd_widgets_remain_hidden() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let bishop_addr: SocketAddr = "127.0.0.1:32489".parse().expect("valid socket addr");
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
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .expect("LEGACY_LOGIN_HASH open");
    let mut present_count = 0usize;
    for name in [
        "Main_SRD",
        "Remember_SRD",
        "MiniKeyboard_SRD",
        "btnUpdateDetector",
        "btnDetectSecurityRisk",
        "droplistDetectionFrequency",
        "droplistDetectionFrequency_Edit",
        "droplistDetectionFrequency_List",
        "SelItemImage",
    ] {
        if let Some(id) = screen.tree.find(name) {
            let widget = screen.tree.widget(id).expect("widget node present");
            assert!(
                widget.flags.contains(WidgetFlags::HIDDEN),
                "SRD widget {name} must remain HIDDEN"
            );
            present_count += 1;
        }
    }
    assert!(present_count > 0, "expected SRD widgets present in layout");
}

#[test]
fn dynamic_password_screen_opens_clears_default_input_and_cancel_returns_to_login() {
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
    let bishop_addr = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            send_bishop_handshake(&mut stream).await.unwrap();
            read_login_request(&mut stream).await;
            let challenge = [0x8a, 1, 2, 0, 0, 0, 0, b'1', b'2', 0];
            stream
                .write_all(&encode_frame(FramerMode::Standard4, None, &challenge).unwrap())
                .await
                .unwrap();
            let (reader, mut writer) = stream.into_split();
            let mut reader = FramedReader::new(reader, FramerMode::WithIdentify4, 65535);
            let resend = reader.read_packet().await.unwrap();
            assert_eq!(&resend[..], &[0x5d]);
            let refreshed = [0x8a, 0, 1, 0, 0, 0, 0, b'3', b'4', 0];
            writer
                .write_all(&encode_frame(FramerMode::Standard4, None, &refreshed).unwrap())
                .await
                .unwrap();
            let submit = reader.read_packet().await.unwrap();
            assert_eq!(&submit[..7], b"\x5e345678");
            writer
                .write_all(&encode_frame(FramerMode::Standard4, None, &challenge).unwrap())
                .await
                .unwrap();
            let _ = reader.read_packet().await;
        });
        addr
    });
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
    while !has_screen(&host, LEGACY_DYNAMIC_PASSWORD_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for LEGACY_DYNAMIC_PASSWORD_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
        .unwrap();
    let widget = |name: &str| screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert_eq!(screen.edit_value(screen.tree.find("Input").unwrap()), "");
    assert_eq!(widget("Input").props.get_text("$Text").as_deref(), Some(""));
    let layout = host
        .shell()
        .loader()
        .by_hash(LEGACY_DYNAMIC_PASSWORD_HASH)
        .unwrap();
    let template = |name: &str| {
        layout
            .section(name)
            .unwrap()
            .get_text("$Text")
            .unwrap()
            .into_owned()
    };
    let series_template = template("Series");
    let tries_template = template("TryTimes");
    assert!(series_template.contains("%s") && series_template != "%s");
    assert!(tries_template.contains("%d") && tries_template != "%d");
    let assert_prompts = |screen: &jx2_ui::shell::OpenScreen, series: &str, tries: &str| {
        for (name, expected) in [
            ("Series", series_template.replace("%s", series)),
            ("TryTimes", tries_template.replace("%d", tries)),
        ] {
            let label = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
            assert_eq!(label.props.get_text("$Text").unwrap(), expected, "{name}");
        }
    };
    assert_prompts(screen, "12", "2");
    for name in ["LastError", "Description", "Confirm", "ReSend", "Cancel"] {
        assert!(!widget(name).flags.contains(WidgetFlags::HIDDEN));
    }
    for (action, series, tries, hidden) in
        [("ReSend", "34", "1", true), ("Confirm", "12", "2", false)]
    {
        if action == "Confirm" {
            type_ascii(&mut host, "5678", &mut now_ms, &metrics);
        }
        click_widget(
            &mut host,
            LEGACY_DYNAMIC_PASSWORD_HASH,
            action,
            &mut now_ms,
            &metrics,
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            now_ms += 16;
            host.tick(now_ms);
            if let Some(screen) = host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
            {
                let widget =
                    |name: &str| screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
                if widget("Series")
                    .props
                    .get_text("$Text")
                    .unwrap()
                    .contains(series)
                {
                    assert_prompts(screen, series, tries);
                    assert_eq!(
                        widget("LastError").flags.contains(WidgetFlags::HIDDEN),
                        hidden
                    );
                    assert_eq!(screen.edit_value(screen.tree.find("Input").unwrap()), "");
                    break;
                }
            }
            assert!(
                Instant::now() < deadline,
                "challenge missing after {action}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    click_widget(
        &mut host,
        LEGACY_DYNAMIC_PASSWORD_HASH,
        "Cancel",
        &mut now_ms,
        &metrics,
    );
    assert!(!has_screen(&host, LEGACY_DYNAMIC_PASSWORD_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
}
