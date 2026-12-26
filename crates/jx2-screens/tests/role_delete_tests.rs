use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopDeleteRoleRequest, BishopDeleteRoleResult, BishopLoginRequest, BishopRoleEntry,
    BISHOP_DELETE_ROLE_BODY_SIZE, BISHOP_DELETE_ROLE_RESULT_SIZE, BISHOP_LOGIN_BODY_LENGTH,
    BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_DELETE_ROLE, BISHOP_OPCODE_LOGIN,
    BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_LIST_HEADER_SIZE,
    BISHOP_ROLE_NAME_SIZE,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::{
    InfoStringTable, LEGACY_CONNECT_INFO_HASH, SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE,
    SCRIPT_CONNECT_INFO_CONFIRM, SCRIPT_CONNECT_INFO_DEL_ROLE,
};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::{RoleSelectScreen, LEGACY_ROLE_SELECT_HASH};
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{ShellResult, UiAction};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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

fn widget_text(host: &ScreenHost, hash: u32, widget_name: &str) -> Option<String> {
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
        .props
        .get_text("$Text")
        .map(|s| s.to_string())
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

fn physical_key_for_ascii(ch: char) -> PhysicalKey {
    let code = match ch {
        'a' => WinitKeyCode::KeyA,
        'b' => WinitKeyCode::KeyB,
        'c' => WinitKeyCode::KeyC,
        'e' => WinitKeyCode::KeyE,
        'g' => WinitKeyCode::KeyG,
        'n' => WinitKeyCode::KeyN,
        'o' => WinitKeyCode::KeyO,
        'r' => WinitKeyCode::KeyR,
        's' => WinitKeyCode::KeyS,
        't' => WinitKeyCode::KeyT,
        'w' => WinitKeyCode::KeyW,
        '1' => WinitKeyCode::Digit1,
        '2' => WinitKeyCode::Digit2,
        '3' => WinitKeyCode::Digit3,
        '4' => WinitKeyCode::Digit4,
        '5' => WinitKeyCode::Digit5,
        '6' => WinitKeyCode::Digit6,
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

fn assert_delete_scripts_stripped(result: &ShellResult) {
    for script in [
        SCRIPT_CONNECT_INFO_DEL_ROLE,
        SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE,
        SCRIPT_CONNECT_INFO_CONFIRM,
    ] {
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

fn build_delete_role_result(
    succeeded: bool,
    error_code: u8,
) -> [u8; BISHOP_DELETE_ROLE_RESULT_SIZE] {
    let mut body = [0u8; BISHOP_DELETE_ROLE_RESULT_SIZE];
    body[0] = BISHOP_OPCODE_DELETE_ROLE;
    body[0x25] = u8::from(succeeded);
    body[0x26] = error_code;
    body
}

fn spawn_delete_role_bishop(
    rt: &Runtime,
    roles: Vec<&'static str>,
    replies: Vec<(bool, u8)>,
) -> (SocketAddr, mpsc::Receiver<Vec<u8>>) {
    let (req_tx, req_rx) = mpsc::channel();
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

            for (succeeded, error_code) in replies {
                let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
                    break;
                };
                let _ = req_tx.send(payload);
                let reply = build_delete_role_result(succeeded, error_code);
                let frame = encode_frame(FramerMode::Standard4, None, &reply).expect("del reply");
                let _ = stream.write_all(&frame).await;
                let _ = stream.flush().await;
            }

            let mut buf = [0u8; 64];
            while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {}
        });
        addr
    });
    (addr, req_rx)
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
fn delete_role_wire_encoding_129b_md5_and_s2c_39b_decode() {
    assert_eq!(BISHOP_DELETE_ROLE_BODY_SIZE, 129);
    assert_eq!(BISHOP_DELETE_ROLE_RESULT_SIZE, 39);

    let req = BishopDeleteRoleRequest::new("tester", "123456", "ThanhLong").unwrap();
    let body = req.encode_body();
    assert_eq!(body.len(), 129);
    assert_eq!(body[0x00], BISHOP_OPCODE_DELETE_ROLE);
    assert_eq!(&body[0x01..0x07], b"tester");
    assert!(body[0x07..0x21].iter().all(|&b| b == 0));

    // Uppercase MD5("123456") = E10ADC3949BA59ABBE56E057F20F883E
    assert_eq!(&body[0x21..0x41], b"E10ADC3949BA59ABBE56E057F20F883E");
    assert_eq!(body[0x41], 0);
    assert!(body[0x41..0x61].iter().all(|&b| b == 0));

    assert_eq!(&body[0x61..0x6A], b"ThanhLong");
    assert!(body[0x6A..0x81].iter().all(|&b| b == 0));
    assert_eq!(BishopDeleteRoleRequest::decode(&body).unwrap(), req);

    // Empty password leaves [0x21..0x61] all-zero.
    let empty_pw_body = BishopDeleteRoleRequest::new("tester", "", "ThanhLong")
        .unwrap()
        .encode_body();
    assert!(empty_pw_body[0x21..0x61].iter().all(|&b| b == 0));

    // S2C 0x22 39B decode: success, error_code=2 (locked), error_code=1 (wrong password).
    let ok = BishopDeleteRoleResult::decode(&build_delete_role_result(true, 0)).unwrap();
    assert!(ok.succeeded);
    assert_eq!(ok.error_code, 0);

    let locked = BishopDeleteRoleResult::decode(&build_delete_role_result(false, 2)).unwrap();
    assert!(!locked.succeeded);
    assert_eq!(locked.error_code, 2);

    let bad_pw = BishopDeleteRoleResult::decode(&build_delete_role_result(false, 1)).unwrap();
    assert!(!bad_pw.succeeded);
    assert_eq!(bad_pw.error_code, 1);

    assert!(BishopDeleteRoleResult::decode(&[BISHOP_OPCODE_DELETE_ROLE; 38]).is_err());
    let mut bad_op = build_delete_role_result(true, 0);
    bad_op[0] = 0x21;
    assert!(BishopDeleteRoleResult::decode(&bad_op).is_err());
}

#[test]
fn role_select_on_role_deleted_removes_directly_and_reselects_slot_zero() {
    let mut screen = RoleSelectScreen::new();
    screen.set_roles(vec![role_entry(b"ThanhLong"), role_entry(b"BachHo")]);
    assert_eq!(screen.selected_name(), Some("ThanhLong"));
    assert_eq!(
        screen.selected_deletable_role().as_deref(),
        Some("ThanhLong")
    );

    assert!(screen.begin_delete("ThanhLong"));
    assert!(screen.is_pending_delete());
    assert!(screen.selected_deletable_role().is_none());
    assert!(screen.try_begin_enter().is_none());

    assert!(screen.on_role_deleted("ThanhLong"));
    assert!(!screen.is_pending_delete());
    assert_eq!(screen.roles().len(), 1);
    assert_eq!(screen.roles()[0].name_str(), Some("BachHo"));
    assert_eq!(screen.selected_name(), Some("BachHo"));

    assert!(screen.begin_delete("BachHo"));
    assert!(screen.on_role_deleted("BachHo"));
    assert!(screen.roles().is_empty());
    assert_eq!(screen.selected_name(), None);
    assert!(screen.selected_deletable_role().is_none());
}

#[test]
fn role_delete_confirm_cancel_errors_and_direct_removal_end_to_end() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let info_strings = InfoStringTable::from_archives(source.borrow().archives());
    assert_ne!(
        info_strings.get(20),
        info_strings.get(31),
        "InfoString[20] and InfoString[31] must be distinct"
    );
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (bishop_addr, del_req_rx) = spawn_delete_role_bishop(
        &rt,
        vec!["ThanhLong", "BachHo"],
        vec![(false, 1), (false, 2), (true, 0)],
    );
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TestRealm 1".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    let mut now_ms = 100u32;

    // 1. Login and reach KUiSelPlayer with ["ThanhLong", "BachHo"].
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
    type_ascii(&mut host, "123456", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, LEGACY_ROLE_SELECT_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for KUiSelPlayer"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        widget_text(&host, LEGACY_ROLE_SELECT_HASH, "Name0").as_deref(),
        Some("ThanhLong")
    );
    assert_eq!(
        widget_text(&host, LEGACY_ROLE_SELECT_HASH, "Name1").as_deref(),
        Some("BachHo")
    );

    // 2. Del -> ConfirmDeleteRole -> CancelDelRole restores KUiSelPlayer without sending C2S 0x22.
    let del_res = click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(del_res.opened, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    for shown in [
        "DelRoleBgImg",
        "DelRole",
        "CancelDelRole",
        "Password",
        "RoleName",
    ] {
        assert!(
            !is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, shown),
            "{shown} must be visible in ConfirmDeleteRole"
        );
    }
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
    assert_eq!(
        widget_text(&host, LEGACY_CONNECT_INFO_HASH, "RoleName").as_deref(),
        Some("ThanhLong")
    );
    assert!(host.shell().has_focused_edit(), "Password must be focused");
    let confirm_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        confirm_texts
            .iter()
            .any(|t| t == "Xin nhập mật mã cấp 2 để xóa nhân vật"),
        "expected InfoString[13], got: {confirm_texts:?}"
    );

    let cancel_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "CancelDelRole",
        &mut now_ms,
        &metrics,
    );
    assert_delete_scripts_stripped(&cancel_res);
    assert_eq!(cancel_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(del_req_rx.try_recv().is_err());

    // 3. Del -> Esc also cancels without sending C2S 0x22.
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "123456", &mut now_ms, &metrics);
    let esc_res = press_key(&mut host, WinitKeyCode::Escape, None, &mut now_ms, &metrics);
    assert_eq!(esc_res.closed, Some(LEGACY_CONNECT_INFO_HASH));
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert!(del_req_rx.try_recv().is_err());

    // 4. Empty Password -> InfoString[15] Error returning to ConfirmDeleteRole.
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    let empty_del_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "DelRole",
        &mut now_ms,
        &metrics,
    );
    assert_delete_scripts_stripped(&empty_del_res);
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    assert!(is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "DelRole"));
    let empty_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        empty_texts
            .iter()
            .any(|t| t == "Xin nhập tài khoản và mật mã!"),
        "expected InfoString[15], got: {empty_texts:?}"
    );
    click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(!is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "DelRole"
    ));
    assert!(host.shell().has_focused_edit());

    // 5. Enter submits delete -> error_code=1 -> InfoString[20] returning to KUiSelPlayer.
    type_ascii(&mut host, "wrong1", &mut now_ms, &metrics);
    press_key(
        &mut host,
        WinitKeyCode::Enter,
        Some("\r"),
        &mut now_ms,
        &metrics,
    );
    assert!(is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "DelRole"));
    assert!(is_widget_hidden(
        &host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn"
    ));
    let deleting_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        deleting_texts
            .iter()
            .any(|t| t == "Đang xóa nhân vật, xin đợi..."),
        "expected InfoString[9], got: {deleting_texts:?}"
    );
    let first_wire = del_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("first C2S 0x22");
    assert_eq!(first_wire.len(), BISHOP_DELETE_ROLE_BODY_SIZE);
    assert_eq!(first_wire[0], BISHOP_OPCODE_DELETE_ROLE);

    let err1_deadline = Instant::now() + Duration::from_secs(5);
    while is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "ConfirmBtn") {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < err1_deadline,
            "timed out waiting for error_code=1 modal"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let err1_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        err1_texts.iter().any(|t| t == info_strings.get(20)),
        "expected InfoString[20] ({:?}) for error_code=1, got: {err1_texts:?}",
        info_strings.get(20)
    );
    click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));
    assert!(!is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));

    // 6. error_code=2 -> InfoString[31] returning to KUiSelPlayer.
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "123456", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "DelRole",
        &mut now_ms,
        &metrics,
    );
    let _second_wire = del_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("second C2S 0x22");
    let err2_deadline = Instant::now() + Duration::from_secs(5);
    while is_widget_hidden(&host, LEGACY_CONNECT_INFO_HASH, "ConfirmBtn") {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < err2_deadline,
            "timed out waiting for error_code=2 modal"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let err2_texts = draw_texts(&host, now_ms, &metrics);
    assert!(
        err2_texts.iter().any(|t| t == info_strings.get(31)),
        "expected InfoString[31] ({:?}) for error_code=2, got: {err2_texts:?}",
        info_strings.get(31)
    );
    click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "ConfirmBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(!has_screen(&host, LEGACY_CONNECT_INFO_HASH));

    // 7. Del -> DelRole -> RoleDeleted removes "ThanhLong" directly and auto-selects "BachHo".
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "123456", &mut now_ms, &metrics);
    let submit_del_res = click_widget(
        &mut host,
        LEGACY_CONNECT_INFO_HASH,
        "DelRole",
        &mut now_ms,
        &metrics,
    );
    assert_delete_scripts_stripped(&submit_del_res);
    let third_wire = del_req_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("third C2S 0x22");
    assert_eq!(third_wire.len(), 129);
    assert_eq!(third_wire[0x00], BISHOP_OPCODE_DELETE_ROLE);
    assert_eq!(&third_wire[0x01..0x07], b"tester");
    assert_eq!(&third_wire[0x21..0x41], b"E10ADC3949BA59ABBE56E057F20F883E");
    assert_eq!(third_wire[0x41], 0);
    assert_eq!(&third_wire[0x61..0x6A], b"ThanhLong");

    let ok_deadline = Instant::now() + Duration::from_secs(5);
    while has_screen(&host, LEGACY_CONNECT_INFO_HASH) {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        assert!(
            Instant::now() < ok_deadline,
            "timed out waiting for RoleDeleted to close KUiConnectInfo"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!is_root_hidden(&host, LEGACY_ROLE_SELECT_HASH));
    assert_eq!(
        widget_text(&host, LEGACY_ROLE_SELECT_HASH, "Name0").as_deref(),
        Some("BachHo")
    );
    assert!(is_widget_hidden(&host, LEGACY_ROLE_SELECT_HASH, "Name1"));

    host.disconnect_active_sessions();
}
