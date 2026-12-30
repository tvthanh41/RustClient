#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_ERR_ACCOUNT,
    BISHOP_LOGIN_ERR_ACCOUNT_STATE, BISHOP_LOGIN_ERR_BISHOP_VERSION,
    BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_CREATE_ROLE, BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN,
    BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_LIST_HEADER_SIZE,
    BISHOP_ROLE_NAME_SIZE,
};
use jx2_screens::bishop_session::{auth_error_info_string_id, RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::{
    LEGACY_CONNECT_INFO_HASH, SCRIPT_CONNECT_INFO_CANCEL, SCRIPT_CONNECT_INFO_CONFIRM,
};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::login::{LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::{LEGACY_CREATE_ROLE_HASH, LEGACY_ROLE_SELECT_HASH};
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{ShellResult, UiAction};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const BG_SECTIONS: [&str; 7] = [
    "Init", "Login", "Login2", "Login3", "Login4", "Login5", "Login6",
];

fn legacy_data_dir() -> Option<PathBuf> {
    let dir = Path::new(REAL_CLIENT_DIR).join("data");
    dir.is_dir().then_some(dir)
}

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn is_root_hidden(host: &ScreenHost, hash: u32) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    screen
        .tree
        .widget(screen.root)
        .expect("root widget")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn is_widget_disabled(host: &ScreenHost, hash: u32, widget_name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} missing on {hash:#x}"));
    screen
        .tree
        .widget(id)
        .expect("widget node")
        .flags
        .contains(WidgetFlags::DISABLED)
}

fn is_widget_hidden(host: &ScreenHost, hash: u32, widget_name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} missing on {hash:#x}"));
    screen
        .tree
        .widget(id)
        .expect("widget node")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn visible_bg_sections(host: &ScreenHost) -> Vec<&'static str> {
    let bg = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_BG_HASH)
        .expect("LEGACY_LOGIN_BG_HASH must be open");
    BG_SECTIONS
        .iter()
        .copied()
        .filter(|name| {
            bg.tree
                .find(name)
                .and_then(|id| bg.tree.widget(id))
                .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN))
        })
        .collect()
}

fn edit_text_on(host: &ScreenHost, hash: u32, widget_name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen {hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} missing on {hash:#x}"));
    screen.edit_value(id)
}

fn press_enter(host: &mut ScreenHost, now_ms: &mut u32, metrics: &FontMetrics<'_>) -> ShellResult {
    *now_ms = now_ms.saturating_add(16);
    let res = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Enter),
        ElementState::Pressed,
        false,
        Some("\r"),
        *now_ms,
        metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Enter),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    res
}

fn draw_texts(host: &ScreenHost, now_ms: u32, metrics: &FontMetrics<'_>) -> Vec<String> {
    host.draw_list(now_ms, metrics)
        .texts()
        .map(|cmd| cmd.text.to_string())
        .collect()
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

fn assert_connect_info_scripts_stripped(result: &ShellResult) {
    assert!(
        !result
            .scripts
            .iter()
            .any(|s| s == SCRIPT_CONNECT_INFO_CONFIRM || s == SCRIPT_CONNECT_INFO_CANCEL),
        "connect_info script leaked into ShellResult::scripts: {:?}",
        result.scripts
    );
    assert!(
        !result.actions.iter().any(|a| matches!(
            a,
            UiAction::RunScript(s)
                if s == SCRIPT_CONNECT_INFO_CONFIRM || s == SCRIPT_CONNECT_INFO_CANCEL
        )),
        "connect_info script leaked into ShellResult::actions: {:?}",
        result.actions
    );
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

async fn send_bishop_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_next_c2s_frame(stream: &mut TcpStream, framer: &mut PacketFramer) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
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

fn build_enter_game_info_body(role_name: &str, game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = role_name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&8u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&game_port.to_le_bytes());
    body
}

fn spawn_reject_then_stall_bishop(
    rt: &Runtime,
    reject_code: u32,
) -> (SocketAddr, mpsc::Receiver<()>, mpsc::Receiver<()>) {
    let (stall_req_tx, stall_req_rx) = mpsc::channel();
    let (stall_eof_tx, stall_eof_rx) = mpsc::channel();
    let addr = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            // Connection 1: reject with `reject_code`.
            if let Ok((mut stream, _)) = listener.accept().await {
                if send_bishop_handshake(&mut stream).await.is_ok() {
                    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
                    if let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                        let _ = BishopLoginRequest::decode(&payload).expect("valid login");
                        let verify = build_verify_result(reject_code, "tester");
                        let frame =
                            encode_frame(FramerMode::Standard4, None, &verify).expect("verify");
                        let _ = stream.write_all(&frame).await;
                        let _ = stream.flush().await;
                    }
                }
            }
            // Connection 2: stall until client cancels and closes socket.
            if let Ok((mut stream, _)) = listener.accept().await {
                if send_bishop_handshake(&mut stream).await.is_ok() {
                    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
                    if let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                        let _ = BishopLoginRequest::decode(&payload).expect("valid login");
                        let _ = stall_req_tx.send(());
                        let mut buf = [0u8; 64];
                        loop {
                            match stream.read(&mut buf).await {
                                Ok(0) | Err(_) => {
                                    let _ = stall_eof_tx.send(());
                                    break;
                                }
                                Ok(_) => {}
                            }
                        }
                    }
                }
            }
        });
        addr
    });
    (addr, stall_req_rx, stall_eof_rx)
}

fn spawn_enter_world_bishop(
    rt: &Runtime,
    roles: Vec<&'static str>,
) -> (SocketAddr, mpsc::Sender<()>) {
    let (release_enter_tx, release_enter_rx) = mpsc::channel();
    let addr = rt.block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            if send_bishop_handshake(&mut stream).await.is_err() {
                return;
            }
            let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
            let Some(login_payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
                return;
            };
            let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");
            let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
            let verify_frame = encode_frame(FramerMode::Standard4, None, &verify).expect("verify");
            let _ = stream.write_all(&verify_frame).await;
            let role_list = build_role_list_packet(&roles);
            let role_frame = encode_frame(FramerMode::Standard4, None, &role_list).expect("roles");
            let _ = stream.write_all(&role_frame).await;
            let _ = stream.flush().await;

            if let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                    let _ = release_enter_rx.recv_timeout(Duration::from_secs(5));
                    let info = build_enter_game_info_body("ThanhLong", 6666);
                    let frame =
                        encode_frame(FramerMode::Standard4, None, &info).expect("enter info");
                    let _ = stream.write_all(&frame).await;
                    let _ = stream.flush().await;
                }
            }
            let mut buf = [0u8; 64];
            while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {}
        });
        addr
    });
    (addr, release_enter_tx)
}

#[test]
fn auth_error_info_string_id_maps_wire_and_masked_codes() {
    assert_eq!(auth_error_info_string_id(Some(0x03)), 5);
    assert_eq!(
        auth_error_info_string_id(Some(BISHOP_LOGIN_ERR_ACCOUNT_STATE)),
        5
    );
    assert_eq!(auth_error_info_string_id(Some(0x04)), 6);
    assert_eq!(auth_error_info_string_id(Some(BISHOP_LOGIN_ERR_ACCOUNT)), 6);
    assert_eq!(auth_error_info_string_id(Some(0x0f)), 6);
    assert_eq!(auth_error_info_string_id(Some(0x0a)), 14);
    assert_eq!(
        auth_error_info_string_id(Some(BISHOP_LOGIN_ERR_BISHOP_VERSION)),
        14
    );
    assert_eq!(auth_error_info_string_id(Some(0x0b)), 30);
    assert_eq!(auth_error_info_string_id(Some(0x14)), 12);
    assert_eq!(
        auth_error_info_string_id(Some(BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN)),
        12
    );
    assert_eq!(auth_error_info_string_id(None), 2);
    assert_eq!(auth_error_info_string_id(Some(0x50099)), 42);
}

#[test]
fn empty_credentials_auth_failed_and_cancel_route_through_connect_info_preserving_login_bg() {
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
    let (bishop_addr, stall_req_rx, stall_eof_rx) =
        spawn_reject_then_stall_bishop(&rt, BISHOP_LOGIN_ERR_ACCOUNT_STATE);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    // Move from KUiSelServer -> KUiLogin (LoginBg = Login5).
    click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);

    // 1. Empty login credentials -> KUiConnectInfo with InfoString[15] + ConfirmBtn, LoginBg != Init.
    let empty_res = click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    assert_eq!(empty_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);
    assert!(!visible_bg_sections(&host).contains(&"Init"));
    let texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t == "Xin nhập tài khoản và mật mã!"),
        "expected InfoString[15] in draw_list, got: {texts:?}"
    );

    // Clicking ConfirmBtn closes 0x83a1ad7d and restores KUiLogin.
    let confirm_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&confirm_res);
    assert_eq!(confirm_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);

    // 2. AuthFailed(Some(0x50003)) -> InfoString[5] + ConfirmBtn, LoginBg preserved.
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
    let submit_res = click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    assert_eq!(submit_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);

    let deadline = Instant::now() + Duration::from_secs(5);
    while is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "ConfirmBtn") {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for AuthFailed ConfirmBtn"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);
    assert!(!visible_bg_sections(&host).contains(&"Init"));
    let auth_fail_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        auth_fail_texts
            .iter()
            .any(|t| t == "Lỗi nhập tài khoản hoặc mật mã!"),
        "expected InfoString[5] in draw_list, got: {auth_fail_texts:?}"
    );

    let dismiss_auth_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&dismiss_auth_res);
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!is_root_hidden(&host, LEGACY_LOGIN_HASH));

    // 3. CancelBtn during ConnectingAccount disconnects Bishop and returns to KUiLogin.
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);
    let connecting_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        connecting_texts
            .iter()
            .any(|t| t == "Đang liên kết server!..."),
        "expected InfoString[1] while connecting, got: {connecting_texts:?}"
    );

    stall_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("stalling bishop received login request");

    let cancel_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&cancel_res);
    assert_eq!(cancel_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert_eq!(visible_bg_sections(&host), vec!["Login5"]);

    stall_eof_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("CancelBtn must disconnect Bishop socket");
}

#[test]
fn enter_game_without_world_bootstrap_shows_error_confirm_and_restores_role_select() {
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
    let (bishop_addr, release_enter_tx) = spawn_enter_world_bishop(&rt, vec!["ThanhLong"]);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    // Intentionally omit `set_world_bootstrap` so EnterGameInfo hits `world_bootstrap == None`.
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

    let role_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert_eq!(visible_bg_sections(&host), vec!["Login3"]);

    // Click Ok on KUiSelPlayer -> EnteringWorld (InfoString[11], NO buttons, LoginBg = Login3).
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    let enter_res = click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(enter_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login3"]);
    assert!(!visible_bg_sections(&host).contains(&"Init"));
    let entering_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        entering_texts
            .iter()
            .any(|t| t == "Đang đăng nhập vào trò chơi..."),
        "expected InfoString[11] while entering world, got: {entering_texts:?}"
    );

    // Release EnterGameInfo from Bishop -> with world_bootstrap == None, modal MUST transition
    // to Error { return_to: RoleSelect } with ConfirmBtn visible (no softlock).
    release_enter_tx
        .send(())
        .expect("release EnterGameInfo response");
    let err_deadline = Instant::now() + Duration::from_secs(5);
    while is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "ConfirmBtn") {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < err_deadline,
            "softlock: ConfirmBtn never appeared after EnterGameInfo with world_bootstrap == None"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    assert_eq!(visible_bg_sections(&host), vec!["Login3"]);
    assert!(!visible_bg_sections(&host).contains(&"Init"));

    // Clicking ConfirmBtn closes modal and restores KUiSelPlayer cleanly.
    let confirm_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&confirm_res);
    assert_eq!(confirm_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(!is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert_eq!(visible_bg_sections(&host), vec!["Login3"]);

    host.disconnect_active_sessions();
}

#[test]
fn enter_submit_blurs_hidden_login_edit_so_input_cannot_bleed_behind_connect_info() {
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
    let (bishop_addr, stall_req_rx, _stall_eof_rx) =
        spawn_reject_then_stall_bishop(&rt, BISHOP_LOGIN_ERR_ACCOUNT_STATE);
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
    assert!(host.shell().has_focused_edit());

    let submit_res = press_enter(&mut host, &mut now_ms, &metrics);
    assert_eq!(submit_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert!(
        !host.shell().has_focused_edit(),
        "hidden KUiLogin edit must lose focus when KUiConnectInfo opens"
    );

    // Keystrokes and Enter while ConnectingAccount is open must not mutate hidden Password or re-submit.
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    let _ = press_enter(&mut host, &mut now_ms, &metrics);
    assert_eq!(edit_text_on(&host, LEGACY_LOGIN_HASH, "Password"), "");
    assert_eq!(edit_text_on(&host, LEGACY_LOGIN_HASH, "Account"), "tester");
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));

    // Wait for AuthFailed (InfoString[5] + ConfirmBtn).
    let deadline = Instant::now() + Duration::from_secs(5);
    while is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "ConfirmBtn") {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for AuthFailed ConfirmBtn"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // Typing while Error modal is open must not bleed into hidden Password or overwrite InfoString[5].
    type_ascii(&mut host, "secret123", &mut now_ms, &metrics);
    assert_eq!(edit_text_on(&host, LEGACY_LOGIN_HASH, "Password"), "");
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    let texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t == "Lỗi nhập tài khoản hoặc mật mã!"),
        "expected InfoString[5] to remain intact, got: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "Xin nhập tài khoản và mật mã!"),
        "hidden Password input must not overwrite InfoString[5] with InfoString[15]: {texts:?}"
    );

    // Pressing Enter while Error modal has ConfirmBtn visible confirms the modal and returns to
    // KUiLogin without falling through to submit a second Bishop login request.
    let confirm_res = press_enter(&mut host, &mut now_ms, &metrics);
    assert_eq!(confirm_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert_eq!(edit_text_on(&host, LEGACY_LOGIN_HASH, "Password"), "");
    assert!(
        stall_req_rx.try_recv().is_err(),
        "Enter on ConfirmBtn must not submit a second Bishop login request"
    );

    host.disconnect_active_sessions();
}

fn spawn_create_role_stall_then_relogin_bishop(
    rt: &Runtime,
) -> (
    SocketAddr,
    mpsc::Receiver<()>,
    mpsc::Receiver<()>,
    mpsc::Receiver<()>,
) {
    let (create_req_tx, create_req_rx) = mpsc::channel();
    let (create_eof_tx, create_eof_rx) = mpsc::channel();
    let (relogin_req_tx, relogin_req_rx) = mpsc::channel();
    let addr = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            // Connection 1: authenticate, send empty role list, then stall on CreateRole until EOF.
            if let Ok((mut stream, _)) = listener.accept().await {
                if send_bishop_handshake(&mut stream).await.is_ok() {
                    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
                    if let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                        let _ = BishopLoginRequest::decode(&payload).expect("valid login 1");
                        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
                        let verify_frame =
                            encode_frame(FramerMode::Standard4, None, &verify).expect("verify");
                        let _ = stream.write_all(&verify_frame).await;
                        let role_list = build_role_list_packet(&[]);
                        let role_frame =
                            encode_frame(FramerMode::Standard4, None, &role_list).expect("roles");
                        let _ = stream.write_all(&role_frame).await;
                        let _ = stream.flush().await;

                        if let Some(create_payload) =
                            read_next_c2s_frame(&mut stream, &mut framer).await
                        {
                            assert_eq!(create_payload[0], BISHOP_OPCODE_CREATE_ROLE);
                            let _ = create_req_tx.send(());
                            let mut buf = [0u8; 64];
                            loop {
                                match stream.read(&mut buf).await {
                                    Ok(0) | Err(_) => {
                                        let _ = create_eof_tx.send(());
                                        break;
                                    }
                                    Ok(_) => {}
                                }
                            }
                        }
                    }
                }
            }

            // Connection 2: accept a fresh login after cancel and return role list cleanly.
            if let Ok((mut stream, _)) = listener.accept().await {
                if send_bishop_handshake(&mut stream).await.is_ok() {
                    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
                    if let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                        let _ = BishopLoginRequest::decode(&payload).expect("valid login 2");
                        let _ = relogin_req_tx.send(());
                        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
                        let verify_frame =
                            encode_frame(FramerMode::Standard4, None, &verify).expect("verify 2");
                        let _ = stream.write_all(&verify_frame).await;
                        let role_list = build_role_list_packet(&["ThanhLong"]);
                        let role_frame =
                            encode_frame(FramerMode::Standard4, None, &role_list).expect("roles 2");
                        let _ = stream.write_all(&role_frame).await;
                        let _ = stream.flush().await;
                        let mut buf = [0u8; 64];
                        while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {}
                    }
                }
            }
        });
        addr
    });
    (addr, create_req_rx, create_eof_rx, relogin_req_rx)
}

#[test]
fn creating_role_cancel_disconnects_bishop_and_returns_to_login() {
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
    let (bishop_addr, create_req_rx, create_eof_rx, relogin_req_rx) =
        spawn_create_role_stall_then_relogin_bishop(&rt);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    // 1. Legacy startup -> KUiLogin -> authenticate -> KUiSelPlayer.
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

    let role_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // 2. Open KUiNewPlayer, enter role name, submit -> KUiConnectInfo(CreatingRole).
    let open_create = click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "New",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(open_create.opened, Some(LEGACY_CREATE_ROLE_HASH));
    assert!(has_screen(&host, LEGACY_CREATE_ROLE_HASH));

    click_widget(
        &mut host,
        LEGACY_CREATE_ROLE_HASH,
        "ManStrong",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_CREATE_ROLE_HASH,
        "Name",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "testchar1", &mut now_ms, &metrics);
    let submit_create = click_widget(
        &mut host,
        LEGACY_CREATE_ROLE_HASH,
        "OK",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(submit_create.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    let creating_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        creating_texts
            .iter()
            .any(|t| t == "Đang tạo nhân vật, xin đợi..."),
        "expected InfoString[8] while creating role, got: {creating_texts:?}"
    );

    create_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("stalling bishop received CreateRole request");

    // 3. CancelBtn during CreatingRole disconnects Bishop, closes connect/create/role screens,
    //    and returns to an enabled KUiLogin.
    let cancel_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&cancel_res);
    assert_eq!(cancel_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CREATE_ROLE_HASH));
    assert!(!has_screen(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!is_root_hidden(&host, LEGACY_LOGIN_HASH));
    assert!(
        !is_widget_disabled(&host, LEGACY_LOGIN_HASH, "Login"),
        "KUiLogin Login button must be enabled after cancelling CreatingRole"
    );

    create_eof_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("CancelBtn during CreatingRole must disconnect Bishop socket");

    // 4. Re-submitting login from KUiLogin works cleanly and reaches KUiSelPlayer again.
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
    let relogin_res = click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    assert_eq!(relogin_res.opened, Some(LEGACY_CONNECT_INFO_HASH));

    relogin_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("fresh Bishop login request after cancel");

    let relogin_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < relogin_deadline,
            "timed out waiting for KUiSelPlayer after re-login"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    host.disconnect_active_sessions();
}

#[test]
fn real_pak_connect_info_centers_box_text_and_solo_cancel_across_resolutions() {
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
    let (bishop_addr, _req_rx, _eof_rx) =
        spawn_reject_then_stall_bishop(&rt, BISHOP_LOGIN_ERR_ACCOUNT_STATE);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((1024, 768), realms, None, source)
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
    let login_res = click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    assert_eq!(login_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    let assert_centered = |host: &ScreenHost, now_ms: u32, viewport: (i32, i32)| {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
            .expect("KUiConnectInfo open");
        let expected_x = (viewport.0 - 800) / 2;
        let expected_y = (viewport.1 - 600) / 2;
        let main_abs = screen.tree.widget(screen.root).unwrap().absolute;
        let runing_abs = screen
            .tree
            .widget(screen.tree.find("RuningImgBg").expect("RuningImgBg"))
            .unwrap()
            .absolute;
        assert_eq!(main_abs.x, expected_x);
        assert_eq!(main_abs.y, expected_y);
        assert_eq!(main_abs.width, 800);
        assert_eq!(main_abs.height, 600);
        assert_eq!(runing_abs, main_abs);

        assert!(is_widget_hidden(
            host,
            LEGACY_CONNECT_INFO_HASH,
            "ConfirmBtn"
        ));
        assert!(!is_widget_hidden(
            host,
            LEGACY_CONNECT_INFO_HASH,
            "CancelBtn"
        ));
        let cancel_id = screen.tree.find("CancelBtn").expect("CancelBtn");
        let cancel_abs = screen.tree.widget(cancel_id).unwrap().absolute;
        assert_eq!(cancel_abs.x, main_abs.x + 340);
        assert_eq!(cancel_abs.y, main_abs.y + 344);
        assert!(
            cancel_abs.x >= main_abs.x + 223
                && cancel_abs.x + cancel_abs.width <= main_abs.x + 577
                && cancel_abs.y >= main_abs.y + 215
                && cancel_abs.y + cancel_abs.height <= main_abs.y + 384,
            "solo CancelBtn rect {:?} outside box {:?}",
            cancel_abs,
            main_abs
        );

        let draw = host.draw_list(now_ms, &metrics);
        let status_cmd = draw
            .texts()
            .find(|cmd| cmd.text.as_ref() == "Đang liên kết server!...")
            .expect("status text in draw_list");
        assert!(
            status_cmd.rect.x >= main_abs.x + 223
                && status_cmd.rect.x + status_cmd.rect.width <= main_abs.x + 577
                && status_cmd.rect.y >= main_abs.y + 215
                && status_cmd.rect.y + status_cmd.rect.height <= main_abs.y + 384,
            "status text rect {:?} outside box {:?}",
            status_cmd.rect,
            main_abs
        );
        assert!(
            draw.items.iter().any(|item| match item {
                jx2_ui::DrawItem::Quad(q) => q.widget == cancel_id,
                jx2_ui::DrawItem::Text(t) => t.widget == cancel_id,
                _ => false,
            }),
            "solo CancelBtn must emit a draw item in draw_list"
        );
    };

    assert_centered(&host, now_ms, (1024, 768));

    let resize_event = WindowEvent::Resized(winit::dpi::PhysicalSize::new(1920, 1080));
    now_ms = now_ms.saturating_add(16);
    host.handle_window_event(&resize_event, now_ms, &metrics);
    now_ms = now_ms.saturating_add(16);
    host.handle_window_event(&resize_event, now_ms, &metrics);
    assert_centered(&host, now_ms, (1920, 1080));

    host.disconnect_active_sessions();
}

#[test]
fn world_disconnect_shows_connect_info_modal_and_dismiss_returns_to_login_without_reconnect() {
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
        .unwrap();

    let game_listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let accepted_games = Arc::new(AtomicUsize::new(0));
    let accepted_games_bg = Arc::clone(&accepted_games);
    let (drop_game_tx, mut drop_game_rx) = tokio::sync::oneshot::channel::<()>();
    rt.spawn(async move {
        let (stream, _) = game_listener.accept().await.expect("accept game client");
        accepted_games_bg.fetch_add(1, Ordering::SeqCst);
        let (read_half, write_half) = stream.into_split();
        let mut reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut writer = FramedWriter::new(write_half, FramerMode::Standard);
        let hs = build_account_begin(0x1122_3344, 0x5566_7788);
        writer.write_packet(BytesMut::from(&hs[..])).await.unwrap();
        writer.set_framer_mode(FramerMode::Standard4);
        let _ = reader.read_packet().await.expect("read game login");
        writer
            .write_packet(BytesMut::from(&[0x22u8, 0x01, 0x02, 0x03][..]))
            .await
            .unwrap();
        let mut heartbeat = GameHeartbeat::new().await;
        loop {
            tokio::select! {
                _ = &mut drop_game_rx => break,
                frame = heartbeat.tick() => {
                    if writer.write_packet(frame).await.is_err() {
                        break;
                    }
                }
                result = reader.read_packet() => {
                    if result.is_err() {
                        break;
                    }
                }
            }
        }
        drop((reader, writer));

        while let Ok((extra_stream, _)) = game_listener.accept().await {
            accepted_games_bg.fetch_add(1, Ordering::SeqCst);
            drop(extra_stream);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });

    let bishop_listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let bishop_addr = bishop_listener.local_addr().unwrap();
    rt.spawn(async move {
        let (mut stream, _) = bishop_listener.accept().await.expect("accept bishop");
        send_bishop_handshake(&mut stream).await.expect("bishop hs");
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let _ = read_next_c2s_frame(&mut stream, &mut framer).await;
        let verify = encode_frame(
            FramerMode::Standard4,
            None,
            &build_verify_result(BISHOP_LOGIN_SUCCESS, "tester"),
        )
        .unwrap();
        let roles = encode_frame(
            FramerMode::Standard4,
            None,
            &build_role_list_packet(&["ThanhLong"]),
        )
        .unwrap();
        stream.write_all(&verify).await.unwrap();
        stream.write_all(&roles).await.unwrap();
        stream.flush().await.unwrap();
        if let Some(p) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if p.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let info = build_enter_game_info_body("ThanhLong", game_port);
                let frame = encode_frame(FramerMode::Standard4, None, &info).unwrap();
                let _ = stream.write_all(&frame).await;
                let _ = stream.flush().await;
            }
        }
        let mut buf = [0u8; 64];
        while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {}
    });

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm 1".into(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source).unwrap();
    let mut vfs = VirtualFileSystem::new(
        data_dir.parent().unwrap_or(&data_dir),
        FindFileMode::PakFirst,
    );
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        vfs.add_package(PakArchive::open(data_dir.join(pak_name)).unwrap());
    }
    host.set_world_bootstrap(WorldBootstrap {
        vfs: Arc::new(vfs),
        tables: None,
    });

    let mut now_ms = 100u32;
    for (hash, widget) in [
        (LEGACY_REALM_SELECT_HASH, "Login"),
        (LEGACY_LOGIN_HASH, "Account"),
    ] {
        click_widget(&mut host, hash, widget, &mut now_ms, &metrics);
    }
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

    let role_deadline = Instant::now() + Duration::from_secs(20);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms += 16;
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    for widget in ["Player0", "Ok"] {
        click_widget(
            &mut host,
            LEGACY_ROLE_SELECT_HASH,
            widget,
            &mut now_ms,
            &metrics,
        );
    }

    let enter_deadline = Instant::now() + Duration::from_secs(20);
    while host.world_session().is_none() {
        now_ms += 16;
        host.tick(now_ms);
        assert!(Instant::now() < enter_deadline, "timed out entering world");
        std::thread::sleep(Duration::from_millis(10));
    }

    drop_game_tx.send(()).unwrap();
    let modal_deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_CONNECT_INFO_HASH) {
        now_ms += 16;
        host.tick(now_ms);
        assert!(
            Instant::now() < modal_deadline,
            "timed out waiting for KUiConnectInfo"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(host.world_session().is_some());
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelBtn"
    ));
    let texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t.contains("EOF")),
        "expected EOF: {texts:?}"
    );

    let res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert_connect_info_scripts_stripped(&res);
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(host.world_session().is_none());
    assert!(has_screen(&host, LEGACY_LOGIN_BG_HASH));
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));

    host.tick(now_ms + 500);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(accepted_games.load(Ordering::SeqCst), 1);
}
