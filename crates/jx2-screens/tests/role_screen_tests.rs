use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BishopRoleEntry, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE,
    BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST,
    BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_screens::bishop_session::{BishopEvent, BishopSession, RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::role_select::{row_rects, RoleSelectScreen, ROLE_SELECT_HASH};
use jx2_ui::layout::RawValue;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{DrawItem, PointI, RectI, ShellResult, UiAction};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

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

fn build_role_list_body(names: &[&str]) -> Vec<u8> {
    let mut body = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + names.len() * BISHOP_ROLE_ENTRY_SIZE];
    body[0] = BISHOP_OPCODE_ROLE_LIST;
    body[0x0A] = names.len() as u8;
    for (idx, name) in names.iter().enumerate() {
        let start = BISHOP_ROLE_LIST_HEADER_SIZE + idx * BISHOP_ROLE_ENTRY_SIZE;
        let bytes = name.as_bytes();
        let len = bytes.len().min(BISHOP_ROLE_NAME_SIZE);
        body[start..start + len].copy_from_slice(&bytes[..len]);
    }
    body
}

fn build_enter_game_info_body(role_name: &str) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = role_name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&8u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
    body[53..57].copy_from_slice(&[192, 168, 45, 130]);
    body[57..59].copy_from_slice(&6666u16.to_le_bytes());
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

fn spawn_verify_then_close_peer(rt: &Runtime) -> SocketAddr {
    spawn_peer(rt, |mut stream| async move {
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
        stream.flush().await.expect("flush verify");
        let _ = stream.shutdown().await;
    })
}

enum EnterReply {
    ObserveOnly,
    CloseEof,
    SendEnterInfo,
    SendMalformedThenInfo,
}

fn spawn_role_peer(
    rt: &Runtime,
    roles: Vec<&'static str>,
    reply: EnterReply,
) -> (SocketAddr, mpsc::Receiver<String>) {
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

        let role_body = build_role_list_body(&roles);
        let role_frame =
            encode_frame(FramerMode::Standard4, None, &role_body).expect("encode role list");
        stream
            .write_all(&role_frame)
            .await
            .expect("write role list");
        stream.flush().await.expect("flush role list");

        let mut enter_count = 0usize;
        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                enter_count += 1;
                let role_name = decode_enter_role_name(&payload);
                let _ = enter_tx.send(role_name.clone());
                match reply {
                    EnterReply::ObserveOnly => {}
                    EnterReply::CloseEof => {
                        let _ = stream.shutdown().await;
                        break;
                    }
                    EnterReply::SendEnterInfo => {
                        let info = build_enter_game_info_body(&role_name);
                        let info_frame = encode_frame(FramerMode::Standard4, None, &info)
                            .expect("encode enter info");
                        stream
                            .write_all(&info_frame)
                            .await
                            .expect("write enter info");
                        stream.flush().await.expect("flush enter info");
                    }
                    EnterReply::SendMalformedThenInfo => {
                        let body = if enter_count == 1 {
                            let mut malformed = [0u8; 59];
                            malformed[0] = 0x7F;
                            malformed
                        } else {
                            build_enter_game_info_body(&role_name)
                        };
                        let frame = encode_frame(FramerMode::Standard4, None, &body)
                            .expect("encode enter reply");
                        stream.write_all(&frame).await.expect("write enter reply");
                        stream.flush().await.expect("flush enter reply");
                    }
                }
            }
        }
    });
    (addr, enter_rx)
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
        let _ =
            host.handle_keyboard_input(key, ElementState::Pressed, false, Some(s), now_ms, metrics);
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, now_ms, metrics);
    }
}

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn role_status_text(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == ROLE_SELECT_HASH)
        .expect("role select screen must be open");
    let id = screen
        .tree
        .find("StatusText")
        .expect("StatusText must exist");
    let widget = screen.tree.widget(id).expect("StatusText node must exist");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn is_enter_disabled(host: &ScreenHost) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == ROLE_SELECT_HASH)
        .expect("role select screen must be open");
    let id = screen.tree.find("EnterBtn").expect("EnterBtn must exist");
    screen
        .tree
        .widget(id)
        .expect("EnterBtn node must exist")
        .flags
        .contains(WidgetFlags::DISABLED)
}

fn login_widget_text(host: &ScreenHost, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
        .expect("login screen must be open");
    let id = screen.tree.find(name).expect("login widget must exist");
    let widget = screen
        .tree
        .widget(id)
        .expect("login widget node must exist");
    match widget.props.get("$Text") {
        Some(RawValue::Text(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn is_login_submit_disabled(host: &ScreenHost) -> bool {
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

fn submit_sign_in(host: &mut ScreenHost, metrics: &FontMetrics<'_>) {
    let _ = click_at(host, 400.0, 241.0, 10, metrics);
    type_text(host, "thanh", 15, metrics);
    let _ = click_at(host, 400.0, 281.0, 20, metrics);
    type_text(host, "secret123", 25, metrics);
    let _ = click_at(host, 306.0, 328.0, 30, metrics);
}

fn login_to_role_select(addr: SocketAddr, metrics: &FontMetrics<'_>) -> ScreenHost {
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(addr),
    }];
    let mut host = ScreenHost::with_login((800, 600), realms, None).expect("with_login");
    assert!(has_screen(&host, LOGIN_SCREEN_HASH));

    submit_sign_in(&mut host, metrics);

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 50u32;
    loop {
        host.tick(now_ms);
        if has_screen(&host, ROLE_SELECT_HASH) {
            assert!(
                !has_screen(&host, LOGIN_SCREEN_HASH),
                "login screen must close once role select opens"
            );
            return host;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for ROLE_SELECT_HASH transition"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
}

fn assert_role_enter_stripped(host: &mut ScreenHost, result: &ShellResult) {
    assert!(
        !result.scripts.iter().any(|s| s == "RoleEnter()"),
        "RoleEnter() leaked into ShellResult::scripts: {:?}",
        result.scripts
    );
    assert!(
        !result
            .actions
            .iter()
            .any(|a| matches!(a, UiAction::RunScript(s) if s == "RoleEnter()")),
        "RoleEnter() leaked into ShellResult::actions: {:?}",
        result.actions
    );
    assert!(
        host.drain_scripts().is_empty(),
        "DawnUiShell script queue was not drained"
    );
}

fn role_entry(name: &[u8]) -> BishopRoleEntry {
    let mut name_buf = [0u8; BISHOP_ROLE_NAME_SIZE];
    let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
    let len = name.len().min(BISHOP_ROLE_NAME_SIZE);
    name_buf[..len].copy_from_slice(&name[..len]);
    raw[..len].copy_from_slice(&name[..len]);
    BishopRoleEntry {
        name: name_buf,
        raw,
    }
}

#[test]
fn role_select_requests_only_the_selected_role() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    // 1. Empty role list (count = 0): transitions to ROLE_SELECT_HASH; EnterBtn is disabled and clicking it emits 0 C2S 0x23 packets.
    let (empty_addr, empty_enter_rx) = spawn_role_peer(&peer_rt, vec![], EnterReply::ObserveOnly);
    let mut empty_host = login_to_role_select(empty_addr, &metrics);
    assert!(is_enter_disabled(&empty_host));
    let (press, release) = click_at(&mut empty_host, 306.0, 356.0, 100, &metrics);
    assert_role_enter_stripped(&mut empty_host, &press);
    assert_role_enter_stripped(&mut empty_host, &release);
    assert!(
        empty_enter_rx
            .recv_timeout(Duration::from_millis(120))
            .is_err(),
        "empty role list must emit 0 C2S 0x23 packets"
    );
    assert!(is_enter_disabled(&empty_host));

    // 1b. Non-empty role list auto-selects slot 0 ("hero_a"): clicking EnterBtn immediately sends C2S 0x23 for "hero_a".
    let (auto_addr, auto_enter_rx) =
        spawn_role_peer(&peer_rt, vec!["hero_a", "hero_b"], EnterReply::ObserveOnly);
    let mut auto_host = login_to_role_select(auto_addr, &metrics);
    assert!(!is_enter_disabled(&auto_host));
    let _ = click_at(&mut auto_host, 306.0, 356.0, 105, &metrics);
    let auto_entered = auto_enter_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("auto-selected slot 0 must send C2S 0x23 on EnterBtn");
    assert_eq!(auto_entered, "hero_a");

    // 2 & 3. Two roles ("hero_a", "hero_b") with peer closing stream (EOF) on enter:
    //        slot 0 ("hero_a") is auto-selected and EnterBtn is enabled;
    //        clicking row 1 ("hero_b") overrides selection and EnterBtn sends C2S 0x23 naming "hero_b";
    //        peer EOF closes ROLE_SELECT_HASH and reopens LOGIN_SCREEN_HASH with DISCONNECTED status.
    let (eof_addr, eof_enter_rx) =
        spawn_role_peer(&peer_rt, vec!["hero_a", "hero_b"], EnterReply::CloseEof);
    let mut eof_host = login_to_role_select(eof_addr, &metrics);

    let draw_before = eof_host.draw_list(100, &metrics);
    let title_idx = draw_before
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == "SELECT ROLE"))
        .expect("SELECT ROLE title must render");
    let bg_idx = draw_before
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(_)))
        .expect("ROLE_SELECT_HASH background quad must render");
    assert!(
        bg_idx < title_idx,
        "panel background must render behind SELECT ROLE title"
    );
    assert!(draw_before
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == "hero_a")));
    assert!(draw_before
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == "hero_b")));
    assert!(!is_enter_disabled(&eof_host));

    // Click row 1 ("hero_b") at root (220, 140) + row 1 offset (16, 70) -> center (316, 222).
    let (sel_press, _) = click_at(&mut eof_host, 316.0, 222.0, 120, &metrics);
    assert!(sel_press.consumed && sel_press.redraw);

    let (enter_press, enter_release) = click_at(&mut eof_host, 306.0, 356.0, 130, &metrics);
    assert_role_enter_stripped(&mut eof_host, &enter_press);
    assert_role_enter_stripped(&mut eof_host, &enter_release);
    assert!(is_enter_disabled(&eof_host));

    let entered = eof_enter_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("peer should receive C2S 0x23 for hero_b");
    assert_eq!(entered, "hero_b");

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 150u32;
    loop {
        eof_host.tick(now_ms);
        if has_screen(&eof_host, LOGIN_SCREEN_HASH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for EOF failure to reopen LOGIN_SCREEN_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
    assert!(
        !has_screen(&eof_host, ROLE_SELECT_HASH),
        "ROLE_SELECT_HASH must close after EOF failure"
    );
    assert!(
        login_widget_text(&eof_host, "StatusText").starts_with("DISCONNECTED"),
        "login StatusText must report DISCONNECTED after EOF failure"
    );
    assert!(
        !is_login_submit_disabled(&eof_host),
        "SubmitBtn must be re-enabled on reopened login screen"
    );
    assert!(eof_host.take_pending_enter_info().is_none());

    // 4. Peer replying with valid S2C 0x23 BishopEnterGameInfo for "hero_b":
    //    take_pending_enter_info() returns Some(info) with role_name_str() == Some("hero_b").
    let (ok_addr, ok_enter_rx) = spawn_role_peer(
        &peer_rt,
        vec!["hero_a", "hero_b"],
        EnterReply::SendEnterInfo,
    );
    let mut ok_host = login_to_role_select(ok_addr, &metrics);
    let _ = click_at(&mut ok_host, 316.0, 222.0, 200, &metrics);
    let _ = click_at(&mut ok_host, 306.0, 356.0, 210, &metrics);

    let sent_role = ok_enter_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("peer should receive C2S 0x23");
    assert_eq!(sent_role, "hero_b");

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 220u32;
    let info = loop {
        ok_host.tick(now_ms);
        if let Some(info) = ok_host.take_pending_enter_info() {
            break info;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for BishopEnterGameInfo"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    };
    assert_eq!(info.role_name_str(), Some("hero_b"));
    assert_eq!(info.game_ip, [192, 168, 45, 130]);
    assert_eq!(info.game_port, 6666);
    assert!(ok_host.take_pending_enter_info().is_none());
}

#[test]
fn fresh_role_list_clears_invalidated_selection_and_pending_blocks_selection() {
    let root = RectI::new(220, 140, 360, 280);
    let rects = row_rects(root, 2);
    assert_eq!(rects[0], RectI::new(236, 184, 160, 24));
    assert_eq!(rects[1], RectI::new(236, 210, 160, 24));

    let mut screen = RoleSelectScreen::new();
    screen.set_roles(vec![role_entry(b"hero_a"), role_entry(b"hero_b")]);
    assert_eq!(screen.selected_name(), Some("hero_a"));
    assert!(screen.select_at(root, PointI::new(250, 220)));
    assert_eq!(screen.selected_name(), Some("hero_b"));

    // Fresh list keeping hero_b preserves selection.
    screen.set_roles(vec![role_entry(b"hero_b"), role_entry(b"hero_c")]);
    assert_eq!(screen.selected_name(), Some("hero_b"));

    // Fresh list dropping hero_b auto-selects slot 0 ("hero_a").
    screen.set_roles(vec![role_entry(b"hero_a"), role_entry(b"hero_c")]);
    assert_eq!(screen.selected_name(), Some("hero_a"));

    // Empty list clears selection so enter emits nothing.
    let mut empty_screen = RoleSelectScreen::new();
    empty_screen.set_roles(vec![role_entry(b"hero_a")]);
    assert_eq!(empty_screen.selected_name(), Some("hero_a"));
    empty_screen.set_roles(Vec::new());
    assert_eq!(empty_screen.selected_name(), None);
    assert_eq!(empty_screen.try_begin_enter(), None);

    // Beginning enter on slot 0 blocks further selection changes until failure.
    assert!(screen.select_at(root, PointI::new(250, 190)));
    assert_eq!(screen.try_begin_enter().as_deref(), Some("hero_a"));
    assert!(!screen.select_at(root, PointI::new(250, 220)));
    assert_eq!(screen.selected_name(), Some("hero_a"));

    screen.on_enter_failed("eof");
    assert!(!screen.is_pending_enter());
    assert!(screen.select_at(root, PointI::new(250, 220)));
    assert_eq!(screen.selected_name(), Some("hero_c"));
}

#[test]
fn bishop_session_rejects_unauthenticated_and_discards_stale_enter_responses() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");

    let mut session = BishopSession::new().expect("session");
    assert!(
        session.request_enter_game("hero_a".into()).is_err(),
        "unauthenticated session must reject enter game"
    );

    let (ok_addr, ok_enter_rx) =
        spawn_role_peer(&peer_rt, vec!["hero_a"], EnterReply::SendEnterInfo);
    let attempt = session.submit_login(
        ServerEndpoint::from(ok_addr),
        "thanh".into(),
        "secret".into(),
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut got_roles = false;
    while Instant::now() < deadline {
        for ev in session.poll() {
            if let BishopEvent::RoleList { attempt_id, roles } = ev {
                assert_eq!(attempt_id, attempt);
                assert_eq!(roles.len(), 1);
                got_roles = true;
            }
        }
        if got_roles {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(got_roles, "must receive RoleList");

    let enter_attempt = session
        .request_enter_game("hero_a".into())
        .expect("request enter");
    assert_eq!(enter_attempt, attempt);
    assert!(
        session.request_enter_game("hero_a".into()).is_err(),
        "second in-flight enter request must be rejected"
    );
    assert_eq!(
        ok_enter_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("peer receives enter"),
        "hero_a"
    );

    // Allow peer reply to queue in mpsc, then disconnect() and assert stale event is discarded.
    std::thread::sleep(Duration::from_millis(50));
    session.disconnect();
    assert!(
        session.poll().is_empty(),
        "poll() must discard stale EnterGameInfo after disconnect()"
    );
}

#[test]
fn all_decodable_roles_are_visible_and_selectable() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let names: Vec<&'static str> = vec![
        "hero_00", "hero_01", "hero_02", "hero_03", "hero_04", "hero_05", "hero_06", "hero_07",
        "hero_08", "hero_09", "hero_10", "hero_11",
    ];
    let (addr, enter_rx) = spawn_role_peer(&peer_rt, names.clone(), EnterReply::ObserveOnly);
    let mut host = login_to_role_select(addr, &metrics);

    let (root, title, enter_btn, status_text) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == ROLE_SELECT_HASH)
            .expect("role select screen must be open");
        let abs = |name: &str| {
            let id = screen.tree.find(name).expect("widget must exist");
            screen.tree.widget(id).expect("widget node").absolute
        };
        (
            screen.tree.widget(screen.root).expect("root node").absolute,
            abs("Title"),
            abs("EnterBtn"),
            abs("StatusText"),
        )
    };

    let rects = row_rects(root, 12);
    assert_eq!(rects.len(), 12);
    for (idx, rect) in rects.iter().enumerate() {
        assert_eq!(
            rect.intersect(&root),
            *rect,
            "row {idx} must lie inside panel root"
        );
        assert!(
            rect.intersect(&title).is_empty(),
            "row {idx} must not intersect Title"
        );
        assert!(
            rect.intersect(&enter_btn).is_empty(),
            "row {idx} must not intersect EnterBtn"
        );
        assert!(
            rect.intersect(&status_text).is_empty(),
            "row {idx} must not intersect StatusText"
        );
    }

    let draw_list = host.draw_list(100, &metrics);
    for name in &names {
        assert!(
            draw_list
                .items
                .iter()
                .any(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == *name)),
            "draw_list must contain DrawItem::Text for {name}"
        );
    }

    let row_11 = rects[11];
    let center_x = f64::from(row_11.x + row_11.width / 2);
    let center_y = f64::from(row_11.y + row_11.height / 2);
    let (sel_press, _) = click_at(&mut host, center_x, center_y, 120, &metrics);
    assert!(sel_press.consumed && sel_press.redraw);

    let (enter_press, enter_release) = click_at(&mut host, 306.0, 356.0, 130, &metrics);
    assert_role_enter_stripped(&mut host, &enter_press);
    assert_role_enter_stripped(&mut host, &enter_release);

    let entered = enter_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("peer should receive C2S 0x23 for hero_11");
    assert_eq!(entered, "hero_11");
}

#[test]
fn enter_rejection_keeps_role_select_retryable() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let (addr, enter_rx) = spawn_role_peer(
        &peer_rt,
        vec!["hero_a", "hero_b"],
        EnterReply::SendMalformedThenInfo,
    );
    let mut host = login_to_role_select(addr, &metrics);

    let _ = click_at(&mut host, 316.0, 222.0, 110, &metrics);
    let _ = click_at(&mut host, 306.0, 356.0, 120, &metrics);
    assert!(is_enter_disabled(&host));
    assert_eq!(
        enter_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("peer should receive first C2S 0x23 for hero_b"),
        "hero_b"
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 140u32;
    loop {
        host.tick(now_ms);
        if !is_enter_disabled(&host) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for EnterBtn to re-enable after malformed reply"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
    assert!(
        has_screen(&host, ROLE_SELECT_HASH),
        "ROLE_SELECT_HASH must remain open after decode rejection"
    );
    assert!(
        !role_status_text(&host).is_empty(),
        "StatusText must report decode rejection"
    );

    let _ = click_at(&mut host, 306.0, 356.0, now_ms.saturating_add(10), &metrics);
    assert_eq!(
        enter_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("peer should receive second C2S 0x23 for hero_b"),
        "hero_b"
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = now_ms.saturating_add(20);
    let info = loop {
        host.tick(now_ms);
        if let Some(info) = host.take_pending_enter_info() {
            break info;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for BishopEnterGameInfo on retry"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    };
    assert_eq!(info.role_name_str(), Some("hero_b"));
}

#[test]
fn role_select_clears_status_after_disconnect_and_reauth() {
    let fonts = startup_fonts().expect("startup_fonts must load");
    let metrics = FontMetrics::new(&fonts);
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let listener = peer_rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    peer_rt.spawn(async move {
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

            let role_body = build_role_list_body(&["hero_a", "hero_b"]);
            let role_frame =
                encode_frame(FramerMode::Standard4, None, &role_body).expect("encode role list");
            stream
                .write_all(&role_frame)
                .await
                .expect("write role list");
            stream.flush().await.expect("flush role list");

            if attempt == 0 {
                while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                    if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                        let _ = stream.shutdown().await;
                        break;
                    }
                }
            } else {
                let _ = read_next_c2s_frame(&mut stream, &mut framer).await;
            }
        }
    });

    let mut host = login_to_role_select(addr, &metrics);
    let _ = click_at(&mut host, 316.0, 222.0, 120, &metrics);
    let _ = click_at(&mut host, 306.0, 356.0, 130, &metrics);

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 150u32;
    loop {
        host.tick(now_ms);
        if has_screen(&host, LOGIN_SCREEN_HASH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for EOF failure to reopen LOGIN_SCREEN_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    // Re-authenticate from the reopened LOGIN_SCREEN_HASH.
    let _ = click_at(&mut host, 400.0, 241.0, now_ms.saturating_add(10), &metrics);
    type_text(&mut host, "thanh", now_ms.saturating_add(15), &metrics);
    let _ = click_at(&mut host, 400.0, 281.0, now_ms.saturating_add(20), &metrics);
    type_text(&mut host, "secret123", now_ms.saturating_add(25), &metrics);
    let _ = click_at(&mut host, 306.0, 328.0, now_ms.saturating_add(30), &metrics);
    let deadline = Instant::now() + Duration::from_secs(3);
    now_ms = now_ms.saturating_add(40);
    loop {
        host.tick(now_ms);
        if has_screen(&host, ROLE_SELECT_HASH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for ROLE_SELECT_HASH after re-authentication"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert_eq!(
        role_status_text(&host),
        "",
        "ROLE_SELECT_HASH StatusText must not retain stale disconnect error after re-auth"
    );
}

#[test]
fn role_list_failure_unlocks_sign_in() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);
    let addr = spawn_verify_then_close_peer(&rt);

    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(addr),
    }];
    let mut host = ScreenHost::with_login((800, 600), realms, None).expect("with_login");
    submit_sign_in(&mut host, &metrics);

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut now_ms = 50u32;
    loop {
        host.tick(now_ms);
        let status = login_widget_text(&host, "StatusText");
        if status != "AUTHENTICATED" && status != "SIGNING IN..." {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for role-list failure status, last status: {status}"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert!(has_screen(&host, LOGIN_SCREEN_HASH));
    assert!(!has_screen(&host, ROLE_SELECT_HASH));
    assert!(
        !is_login_submit_disabled(&host),
        "SubmitBtn must unlock when role list fails after AuthVerified"
    );
}
