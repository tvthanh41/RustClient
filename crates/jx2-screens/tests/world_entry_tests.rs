#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::transport::{FramedReader, FramedWriter, TransportError};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::game_login::{GAME_LOGIN_BODY_SIZE, GAME_LOGIN_OPCODE};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, S2cQuickBarSync, S2cSyncWorld, ServerPacket};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::login::{
    LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH, LOGIN_SCREEN_HASH,
};
use jx2_screens::options::LEGACY_SYSTEM_MENU_HASH;
use jx2_screens::role_select::{LEGACY_ROLE_SELECT_HASH, ROLE_SELECT_HASH};
use jx2_ui::layout::RawValue;
use jx2_ui::render::FontMetrics;
use jx2_ui::tree::WidgetFlags;
use jx2_ui::F4_INVENTORY_HASH;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

#[derive(Clone, Copy)]
struct RoleIdentity {
    name: &'static str,
    player_index: u32,
    token: u32,
    mac: [u8; 6],
}

const HERO_A: RoleIdentity = RoleIdentity {
    name: "hero_a",
    player_index: 4,
    token: 0x1111_2222,
    mac: [0x00, 0x0C, 0x29, 0x11, 0x22, 0x33],
};

const HERO_B: RoleIdentity = RoleIdentity {
    name: "hero_b",
    player_index: 9,
    token: 0x7D98_3643,
    mac: [0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37],
};

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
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

fn build_enter_game_info_body(role: RoleIdentity, game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = role.name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&role.player_index.to_le_bytes());
    body[41..45].copy_from_slice(&role.token.to_le_bytes());
    body[45..51].copy_from_slice(&role.mac);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&game_port.to_le_bytes());
    body
}

fn decode_enter_role_name(payload: &[u8]) -> String {
    assert_eq!(payload.len(), 37);
    assert_eq!(payload[0], BISHOP_OPCODE_ENTER_GAME);
    assert_eq!(payload[4], 0x0D);
    let end = payload[5..37].iter().position(|&b| b == 0).unwrap_or(32);
    String::from_utf8(payload[5..5 + end].to_vec()).expect("UTF-8 role name")
}

async fn send_bishop_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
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

fn click_at(host: &mut ScreenHost, x: f64, y: f64, now_ms: u32, metrics: &FontMetrics<'_>) {
    let device_id = DeviceId::dummy();
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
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
        other => panic!("unsupported test char {other}"),
    };
    PhysicalKey::Code(code)
}

fn type_text(host: &mut ScreenHost, text: &str, start_ms: u32, metrics: &FontMetrics<'_>) {
    for (idx, ch) in text.chars().enumerate() {
        let now_ms = start_ms + idx as u32;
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

fn role_widget_text(host: &ScreenHost, name: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == ROLE_SELECT_HASH)
        .expect("role select screen must be open");
    let id = screen.tree.find(name).expect("role widget must exist");
    let widget = screen.tree.widget(id).expect("role widget node must exist");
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

fn closed_loopback_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("local addr").port()
}

fn pack_quickbar_slot(col: u8, page: u8, entry_type: u8, param: u8) -> u32 {
    u32::from(col & 0x07)
        | (u32::from(page & 0x03) << 3)
        | (u32::from(entry_type & 0x07) << 5)
        | (u32::from(param & 0x3f) << 8)
}

fn build_runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("build runtime")
}

async fn read_non_keepalive_frame(
    reader: &mut FramedReader<tokio::net::tcp::OwnedReadHalf>,
) -> Result<Vec<u8>, TransportError> {
    loop {
        let frame = reader.read_packet().await?;
        if frame.first() == Some(&0x20) {
            continue;
        }
        return Ok(frame.to_vec());
    }
}

#[test]
fn only_the_selected_role_enters_when_the_game_peer_is_ready() {
    let rt = build_runtime();
    let closed_port = closed_loopback_port();

    let game_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game listener");
    let live_game_port = game_listener.local_addr().expect("game addr").port();

    let (enter_tx, enter_rx) = mpsc::channel::<String>();
    let (first_inbound_seen_tx, mut first_inbound_seen_rx) = tokio::sync::oneshot::channel::<()>();
    let (received_both_tx, received_both_rx) = mpsc::channel::<()>();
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
        let login_payload = read_next_c2s_frame(&mut stream, &mut framer)
            .await
            .expect("login request");
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        stream.write_all(&verify_frame).await.expect("write verify");

        let role_body = build_role_list_body(&[HERO_A.name, HERO_B.name]);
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
                let role = match role_name.as_str() {
                    "hero_a" => HERO_A,
                    "hero_b" => HERO_B,
                    other => panic!("unexpected role {other}"),
                };
                let port = if enter_count == 1 {
                    closed_port
                } else {
                    live_game_port
                };
                let info = build_enter_game_info_body(role, port);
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

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send game handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_frame = peer_reader.read_packet().await.expect("read login frame");
        assert_eq!(login_frame.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(login_frame[0], GAME_LOGIN_OPCODE);
        assert_eq!(&login_frame[1..5], &HERO_B.player_index.to_le_bytes());
        assert_eq!(&login_frame[5..9], &HERO_B.token.to_le_bytes());
        assert_eq!(&login_frame[9..15], &HERO_B.mac);
        assert!(
            login_frame[0x0F..].iter().all(|&b| b == 0),
            "GameServerLoginRequest padding bytes 0x0F.. must be zero"
        );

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

        let qb_slot = pack_quickbar_slot(3, 1, 4, 2);
        let qb_1 = ServerPacket::QuickBarSync(S2cQuickBarSync::new(qb_slot, 7001));
        let qb_1_bytes = dispatcher.encode_s2c(&qb_1).expect("encode QuickBarSync 1");
        peer_writer
            .write_packet(BytesMut::from(&qb_1_bytes[..]))
            .await
            .expect("send QuickBarSync 1");

        let mut heartbeat = GameHeartbeat::new().await;
        loop {
            tokio::select! {
                result = &mut first_inbound_seen_rx => {
                    result.expect("client observed first inbound QuickBarSync");
                    break;
                }
                frame = heartbeat.tick() => {
                    peer_writer.write_packet(frame).await.expect("send SyncTime heartbeat");
                }
            }
        }

        for skill_id in [7002u32, 7003u32] {
            let qb_pkt = ServerPacket::QuickBarSync(S2cQuickBarSync::new(qb_slot, skill_id));
            let qb_bytes = dispatcher.encode_s2c(&qb_pkt).expect("encode QuickBarSync");
            peer_writer
                .write_packet(BytesMut::from(&qb_bytes[..]))
                .await
                .expect("send ordered QuickBarSync");
        }

        let sync_end_bytes = dispatcher
            .encode_s2c(&ServerPacket::SyncEnd)
            .expect("encode SyncEnd");
        peer_writer
            .write_packet(BytesMut::from(&sync_end_bytes[..]))
            .await
            .expect("send SyncEnd");

        let (frame1, frame2) = {
            let read_outbound = async {
                for _ in 0..39 {
                    read_non_keepalive_frame(&mut peer_reader)
                        .await
                        .expect("drain initial SyncEnd/SubscribeChannel C2S frame");
                }

                let frame1 = read_non_keepalive_frame(&mut peer_reader)
                    .await
                    .expect("read outbound 1");
                let frame2 = read_non_keepalive_frame(&mut peer_reader)
                    .await
                    .expect("read outbound 2");
                (frame1, frame2)
            };
            tokio::pin!(read_outbound);
            loop {
                tokio::select! {
                    frames = &mut read_outbound => break frames,
                    frame = heartbeat.tick() => {
                        peer_writer.write_packet(frame).await.expect("send SyncTime heartbeat");
                    }
                }
            }
        };
        received_both_tx
            .send(())
            .expect("signal outbound frames received");
        let eof = read_non_keepalive_frame(&mut peer_reader).await;
        assert!(
            matches!(eof, Err(TransportError::ConnectionReset)),
            "expected EOF (ConnectionReset) after disconnect_active_sessions, got {eof:?}"
        );

        (frame1, frame2)
    });

    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login((800, 600), realms, None).expect("with_login");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: item_vfs(),
        tables: None,
    });

    click_at(&mut host, 400.0, 241.0, 10, &metrics);
    type_text(&mut host, "thanh", 15, &metrics);
    click_at(&mut host, 400.0, 281.0, 20, &metrics);
    type_text(&mut host, "secret123", 25, &metrics);
    click_at(&mut host, 306.0, 328.0, 30, &metrics);

    let mut now_ms = 50u32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !has_screen(&host, ROLE_SELECT_HASH) {
        host.tick(now_ms);
        assert!(
            Instant::now() < deadline,
            "timed out waiting for ROLE_SELECT_HASH"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }
    assert!(!has_screen(&host, LOGIN_SCREEN_HASH));

    // Select row 1 ("hero_b") and click EnterBtn -> attempt 1 hits closed GameServer port.
    click_at(&mut host, 250.0, 220.0, now_ms, &metrics);
    now_ms += 16;
    click_at(&mut host, 306.0, 356.0, now_ms, &metrics);
    assert!(is_enter_disabled(&host));
    assert_eq!(
        enter_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("first C2S 0x23"),
        "hero_b"
    );

    let fail_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        host.tick(now_ms);
        if !is_enter_disabled(&host) {
            break;
        }
        assert!(
            Instant::now() < fail_deadline,
            "timed out waiting for closed GameServer failure"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert!(host.world_session_mut().is_none());
    assert!(has_screen(&host, ROLE_SELECT_HASH));
    assert!(!role_widget_text(&host, "StatusText").is_empty());
    assert!(!is_enter_disabled(&host));

    // Attempt 2: click EnterBtn again -> live GameServer peer accepts hero_b and sends S2C 0x22.
    now_ms += 16;
    click_at(&mut host, 306.0, 356.0, now_ms, &metrics);
    assert_eq!(
        enter_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("second C2S 0x23"),
        "hero_b"
    );

    let enter_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        host.tick(now_ms);
        if host.world_session_mut().is_some() {
            break;
        }
        assert!(
            Instant::now() < enter_deadline,
            "timed out waiting for world entry"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
    }

    assert_eq!(
        host.world_session_mut()
            .expect("world session present")
            .sim
            .world
            .subworld
            .subworld_id,
        200
    );

    let inbound_1_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if host
            .world_session_mut()
            .and_then(|s| s.quickbar.get(1, 3))
            .map(|e| (e.entry_type, e.sub_param, e.entry_id))
            == Some((4, 2, 7001))
        {
            break;
        }
        assert!(
            Instant::now() < inbound_1_deadline,
            "timed out waiting for first inbound QuickBarSync"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
    }

    first_inbound_seen_tx
        .send(())
        .expect("notify peer of first inbound QuickBarSync");

    let inbound_fifo_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if host
            .world_session_mut()
            .and_then(|s| s.quickbar.get(1, 3))
            .map(|e| (e.entry_type, e.sub_param, e.entry_id))
            == Some((4, 2, 7003))
        {
            break;
        }
        assert!(
            Instant::now() < inbound_fifo_deadline,
            "timed out waiting for ordered inbound QuickBarSync updates"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
    }

    std::thread::sleep(Duration::from_millis(10));
    now_ms = now_ms.saturating_add(16);
    host.tick(now_ms);
    assert_eq!(
        host.world_session_mut()
            .and_then(|s| s.quickbar.get(1, 3))
            .map(|e| (e.entry_type, e.sub_param, e.entry_id)),
        Some((4, 2, 7003))
    );

    assert!(!has_screen(&host, ROLE_SELECT_HASH));
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));

    let sync_end_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if host
            .world_session_mut()
            .is_some_and(|s| s.sync_end_received())
        {
            break;
        }
        assert!(
            Instant::now() < sync_end_deadline,
            "timed out waiting for sync_end_received"
        );
        std::thread::sleep(Duration::from_millis(10));
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
    }
    now_ms = now_ms.saturating_add(16);
    host.tick(now_ms);

    let (expected_1, expected_2) = {
        let mut dispatcher = ProtocolDispatcher::new();
        let session = host.world_session_mut().expect("world session present");
        let pkt1 = session
            .assign_quickbar(0, 1, 1, 0, 1001)
            .expect("assign slot 1");
        let pkt2 = session
            .assign_quickbar(0, 2, 1, 0, 1002)
            .expect("assign slot 2");
        let b1 = dispatcher
            .encode_c2s(&ClientPacket::SetQuickBar(pkt1))
            .expect("encode pkt1")
            .to_vec();
        let b2 = dispatcher
            .encode_c2s(&ClientPacket::SetQuickBar(pkt2))
            .expect("encode pkt2")
            .to_vec();
        (b1, b2)
    };

    now_ms += 16;
    host.tick(now_ms);
    received_both_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("game peer should receive both outbound frames before disconnect");
    host.disconnect_active_sessions();

    let (got_1, got_2) = rt
        .block_on(game_peer_handle)
        .expect("game peer task completed");
    assert_eq!(got_1, expected_1);
    assert_eq!(got_2, expected_2);
}

fn click_widget_on_screen(
    host: &mut ScreenHost,
    screen_hash: u32,
    name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) {
    let (cx, cy) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == screen_hash)
            .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("widget {name} not found on {screen_hash:#x}"));
        let rect = screen
            .tree
            .widget(id)
            .unwrap_or_else(|| panic!("widget node {name} missing"))
            .absolute;
        (
            f64::from(rect.x + rect.width / 2),
            f64::from(rect.y + rect.height / 2),
        )
    };
    *now_ms = now_ms.saturating_add(16);
    click_at(host, cx, cy, *now_ms, metrics);
}

#[test]
fn exit_to_sel_game_tears_down_world_and_returns_to_login() {
    let rt = build_runtime();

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
        let login_payload = read_next_c2s_frame(&mut stream, &mut framer)
            .await
            .expect("login request");
        let _ = BishopLoginRequest::decode(&login_payload).expect("valid login");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "thanh");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        stream.write_all(&verify_frame).await.expect("write verify");

        let role_body = build_role_list_body(&[HERO_A.name]);
        let role_frame =
            encode_frame(FramerMode::Standard4, None, &role_body).expect("encode role list");
        stream
            .write_all(&role_frame)
            .await
            .expect("write role list");
        stream.flush().await.expect("flush role list");

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let info = build_enter_game_info_body(HERO_A, live_game_port);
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

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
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

        let eof = peer_reader.read_packet().await;
        assert!(
            matches!(eof, Err(TransportError::ConnectionReset)),
            "expected EOF (ConnectionReset) after ExitToSelGame, got {eof:?}"
        );
    });

    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let source = open_legacy_sprite_source(&data_dir)
        .expect("open legacy sprite source")
        .expect("legacy PAKs present");
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login_and_paks((800, 600), realms, None, source)
        .expect("with_login_and_paks");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: item_vfs(),
        tables: None,
    });

    let mut now_ms = 10u32;
    click_widget_on_screen(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    click_widget_on_screen(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    type_text(&mut host, "thanh", now_ms, &metrics);
    now_ms += 100;
    click_widget_on_screen(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    type_text(&mut host, "secret123", now_ms, &metrics);
    now_ms += 150;
    click_widget_on_screen(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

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

    click_widget_on_screen(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    click_widget_on_screen(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );

    let enter_deadline = Instant::now() + Duration::from_secs(45);
    while host.world_session_mut().is_none() {
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        if host.world_session_mut().is_some() {
            break;
        }
        assert!(
            Instant::now() < enter_deadline,
            "timed out waiting for world entry (game_peer_finished={})",
            game_peer_handle.is_finished()
        );
        std::thread::sleep(Duration::from_millis(10));
    }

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

    click_widget_on_screen(
        &mut host,
        LEGACY_SYSTEM_MENU_HASH,
        "ExitToSelGame",
        &mut now_ms,
        &metrics,
    );

    rt.block_on(game_peer_handle)
        .expect("game peer observed EOF");

    assert!(host.world_session_mut().is_none());
    assert!(!host.exit_requested());
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(
        host.shell()
            .screens()
            .iter()
            .all(|s| s.hash == LEGACY_LOGIN_BG_HASH || s.hash == LEGACY_REALM_SELECT_HASH),
        "expected only realm-select screens after ExitToSelGame, got {:?}",
        host.shell()
            .screens()
            .iter()
            .map(|s| format!("{:#x}", s.hash))
            .collect::<Vec<_>>()
    );

    click_widget_on_screen(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));

    let before_account = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .expect("LEGACY_LOGIN_HASH open");
        let id = screen.tree.find("Account").expect("Account widget");
        match screen.tree.widget(id).and_then(|w| w.props.get("$Text")) {
            Some(RawValue::Text(s)) => s.to_string(),
            _ => String::new(),
        }
    };
    click_widget_on_screen(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    now_ms = now_ms.saturating_add(16);
    type_text(&mut host, "a", now_ms, &metrics);
    let after_account = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .expect("LEGACY_LOGIN_HASH open");
        let id = screen.tree.find("Account").expect("Account widget");
        match screen.tree.widget(id).and_then(|w| w.props.get("$Text")) {
            Some(RawValue::Text(s)) => s.to_string(),
            _ => String::new(),
        }
    };
    assert!(!host.exit_requested());
    assert_ne!(after_account, before_account);
}
