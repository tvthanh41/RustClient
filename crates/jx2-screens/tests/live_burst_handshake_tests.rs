#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::game_login::{GAME_LOGIN_BODY_SIZE, GAME_LOGIN_OPCODE};
use jx2_protocol::{ClientPacket, ProtocolDispatcher};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

const ENTER_WORLD_FRAME1: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame1.bin");
const ENTER_WORLD_FRAME2: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame2.bin");
const ENTER_WORLD_FRAME3: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame3.bin");

enum ServerCommand {
    SendFrame(Vec<u8>),
    Disconnect,
}

fn client_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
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
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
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

fn build_role_list_body(name: &str) -> Vec<u8> {
    let mut body = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + BISHOP_ROLE_ENTRY_SIZE];
    body[0] = BISHOP_OPCODE_ROLE_LIST;
    body[0x0A] = 1;
    let bytes = name.as_bytes();
    let len = bytes.len().min(BISHOP_ROLE_NAME_SIZE);
    body[BISHOP_ROLE_LIST_HEADER_SIZE..BISHOP_ROLE_LIST_HEADER_SIZE + len]
        .copy_from_slice(&bytes[..len]);
    body
}

fn build_enter_game_info_body(name: &str, game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&7u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x11, 0x22, 0x33]);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&game_port.to_le_bytes());
    body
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
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

fn spawn_mock_bishop_server(rt: &Runtime, game_port: u16) -> SocketAddr {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind mock bishop");
    let addr = listener.local_addr().expect("bishop local_addr");

    rt.spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        if send_bishop_handshake(&mut stream).await.is_err() {
            return;
        }
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let Some(_login_payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
            return;
        };

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        let f1 = encode_frame(FramerMode::Standard4, None, &verify).unwrap();
        let _ = stream.write_all(&f1).await;

        let roles = build_role_list_body("testabc");
        let f2 = encode_frame(FramerMode::Standard4, None, &roles).unwrap();
        let _ = stream.write_all(&f2).await;
        let _ = stream.flush().await;

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let enter_info = build_enter_game_info_body("testabc", game_port);
                let f3 = encode_frame(FramerMode::Standard4, None, &enter_info).unwrap();
                let _ = stream.write_all(&f3).await;
                let _ = stream.flush().await;
                break;
            }
        }

        tokio::time::sleep(Duration::from_secs(2)).await;
    });

    addr
}

fn spawn_mock_game_server(
    rt: &Runtime,
    initial_frame: Vec<u8>,
) -> (
    SocketAddr,
    UnboundedSender<ServerCommand>,
    mpsc::Receiver<Vec<u8>>,
) {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind mock game server");
    let addr = listener.local_addr().expect("game server local_addr");
    let (cmd_tx, mut cmd_rx) = unbounded_channel::<ServerCommand>();
    let (raw_c2s_tx, raw_c2s_rx) = mpsc::channel();

    rt.spawn(async move {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let (read_half, write_half) = stream.into_split();
        let mut reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        if writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .is_err()
        {
            return;
        }
        writer.set_framer_mode(FramerMode::Standard4);

        let Ok(login_frame) = reader.read_packet().await else {
            return;
        };
        assert_eq!(login_frame.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(login_frame[0], GAME_LOGIN_OPCODE);

        if writer
            .write_packet(BytesMut::from(&initial_frame[..]))
            .await
            .is_err()
        {
            return;
        }

        let mut heartbeat = GameHeartbeat::new().await;
        loop {
            tokio::select! {
                frame = heartbeat.tick() => {
                    if writer.write_packet(frame).await.is_err() {
                        break;
                    }
                }
                read_res = reader.read_packet() => {
                    match read_res {
                        Ok(frame) => {
                            let _ = raw_c2s_tx.send(frame.to_vec());
                        }
                        Err(_) => break,
                    }
                }
                cmd = cmd_rx.recv() => {
                    match cmd {
                        Some(ServerCommand::SendFrame(payload)) => {
                            if writer
                                .write_packet(BytesMut::from(&payload[..]))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                        Some(ServerCommand::Disconnect) | None => break,
                    }
                }
            }
        }
    });

    (addr, cmd_tx, raw_c2s_rx)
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

fn type_ascii(host: &mut ScreenHost, text: &str, start_ms: u32, metrics: &FontMetrics<'_>) {
    for (idx, ch) in text.chars().enumerate() {
        let key = PhysicalKey::Code(match ch {
            'a' => WinitKeyCode::KeyA,
            'e' => WinitKeyCode::KeyE,
            'r' => WinitKeyCode::KeyR,
            's' => WinitKeyCode::KeyS,
            't' => WinitKeyCode::KeyT,
            '1' => WinitKeyCode::Digit1,
            '2' => WinitKeyCode::Digit2,
            '3' => WinitKeyCode::Digit3,
            _ => WinitKeyCode::Space,
        });
        let s = ch.to_string();
        let now_ms = start_ms + idx as u32;
        let _ = host.handle_keyboard_input(
            key,
            ElementState::Pressed,
            false,
            Some(&s),
            now_ms,
            metrics,
        );
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, now_ms, metrics);
    }
}

fn drain_received(rx: &mpsc::Receiver<Vec<u8>>, settle: Duration) -> Vec<Vec<u8>> {
    std::thread::sleep(settle);
    let mut frames = Vec::new();
    while let Ok(frame) = rx.try_recv() {
        frames.push(frame);
    }
    frames
}

#[test]
fn live_enter_world_burst_sends_single_sync_end_3s_keepalive_and_disconnect_chat() {
    assert_eq!(ENTER_WORLD_FRAME1.len(), 6_464);
    assert_eq!(ENTER_WORLD_FRAME2, &[0x21]);
    assert_eq!(ENTER_WORLD_FRAME3.len(), 626);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let (game_addr, server_cmd_tx, raw_c2s_rx) =
        spawn_mock_game_server(&rt, ENTER_WORLD_FRAME1.to_vec());
    let bishop_addr = spawn_mock_bishop_server(&rt, game_addr.port());

    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "LiveBurstRealm".to_string(),
        addr: ServerEndpoint::from(bishop_addr),
    }];
    let mut host = ScreenHost::with_login(VIEWPORT, realms, None).expect("login host");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: client_vfs(),
        tables: None,
    });

    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    click_at(&mut host, 400.0, 241.0, 10, &metrics);
    type_ascii(&mut host, "tester", 20, &metrics);
    click_at(&mut host, 400.0, 281.0, 30, &metrics);
    type_ascii(&mut host, "123", 40, &metrics);
    click_at(&mut host, 306.0, 328.0, 50, &metrics);

    let mut now_ms = 60u32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        now_ms += 16;
        host.tick(now_ms);
        if host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH),
        "role select screen must open"
    );

    now_ms += 16;
    click_at(&mut host, 250.0, 196.0, now_ms, &metrics);
    let (enter_x, enter_y) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == ROLE_SELECT_HASH)
            .expect("role select screen");
        let id = screen.tree.find("EnterBtn").expect("EnterBtn");
        let rect = screen.tree.widget(id).expect("EnterBtn widget").absolute;
        (
            f64::from(rect.x + rect.width / 2),
            f64::from(rect.y + rect.height / 2),
        )
    };
    now_ms += 16;
    click_at(&mut host, enter_x, enter_y, now_ms, &metrics);

    // Wait for GameTransportEvent::Connected carrying Frame #1 (6,464 B burst).
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        now_ms += 16;
        host.tick(now_ms);
        if host.is_in_world() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.is_in_world(), "host must enter world on Frame #1");
    assert!(
        drain_received(&raw_c2s_rx, Duration::from_millis(100)).is_empty(),
        "nothing may be sent before SyncEnd"
    );
    {
        let session = host.world_session().expect("world session");
        assert_ne!(
            session.sim.world.subworld.subworld_id, 0,
            "Frame #1 SyncWorld must populate subworld_id"
        );
        assert!(
            session.sim.world.local_player.is_some(),
            "Frame #1 PlayerNormalSync must spawn local player"
        );
        assert!(
            !session.sync_end_received(),
            "SyncEnd must not be set before Frame #2"
        );
    }

    // Send Frame #2 (S2C 0x21 SyncEnd) and Frame #3 (626 B post-SyncEnd burst).
    let arm_ms = now_ms;
    server_cmd_tx
        .send(ServerCommand::SendFrame(ENTER_WORLD_FRAME2.to_vec()))
        .expect("send Frame #2");
    server_cmd_tx
        .send(ServerCommand::SendFrame(ENTER_WORLD_FRAME3.to_vec()))
        .expect("send Frame #3");

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        host.tick(arm_ms);
        if host.world_session().is_some_and(|s| s.sync_end_received()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        host.world_session().unwrap().sync_end_received(),
        "Frame #2 must set sync_end_received"
    );

    // Pump once more at arm_ms so Frame #3 is also consumed through ScreenHost::tick.
    std::thread::sleep(Duration::from_millis(50));
    host.tick(arm_ms);

    // Assert exactly 1 outbound [0x22] (C2S SyncEnd) and 0 keepalive frames so far.
    let first_c2s = raw_c2s_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("expected outbound C2S SyncEnd [0x22]");
    let mut all_outbound = vec![first_c2s];
    all_outbound.extend(drain_received(&raw_c2s_rx, Duration::from_millis(300)));

    assert_eq!(
        all_outbound[0].as_slice(),
        [0x22],
        "first outbound frame must be C2S 0x22 SyncEnd"
    );
    let subscribe_frames: Vec<&Vec<u8>> = all_outbound[1..]
        .iter()
        .filter(|f| f.len() >= 6 && f[0] == 0x71 && f[5] == 0x02)
        .collect();
    assert_eq!(
        subscribe_frames.len(),
        38,
        "must send 38 C2S 0x71 sub=2 channel subscribes after SyncEnd, got {}",
        subscribe_frames.len()
    );
    let mut expected_first_sub = vec![0x71, 0x25, 0x00, 0x00, 0x00, 0x02, 0x43, 0xcb, 0x6e];
    expected_first_sub.resize(expected_first_sub.len() + 29, 0);
    assert_eq!(subscribe_frames[0], &expected_first_sub);

    let sync_end_frames: Vec<&Vec<u8>> = all_outbound
        .iter()
        .filter(|f| f.as_slice() == [0x22])
        .collect();
    assert_eq!(
        sync_end_frames.len(),
        1,
        "must send exactly 1 C2S 0x22 SyncEnd frame, got {all_outbound:?}"
    );
    let keepalive_before = all_outbound
        .iter()
        .filter(|f| f.first().copied() == Some(0x20))
        .count();
    assert_eq!(
        keepalive_before, 0,
        "no C2S 0x20 keepalive should fire at arm_ms"
    );

    // Advance to arm_ms + 2_999: 0 C2S 0x20 frames sent.
    host.tick(arm_ms + 2_999);
    let before_threshold = drain_received(&raw_c2s_rx, Duration::from_millis(50));
    assert_eq!(
        before_threshold
            .iter()
            .filter(|f| f.first().copied() == Some(0x20))
            .count(),
        0,
        "0 C2S 0x20 frames must be sent at +2999ms, got {before_threshold:?}"
    );

    // Advance to arm_ms + 3_000: exactly 1 5-byte C2S 0x20 keepalive frame with client_tick == arm_ms + 3_000.
    let expected_tick = arm_ms + 3_000;
    host.tick(expected_tick);
    let ping_frame = raw_c2s_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("expected C2S 0x20 keepalive at +3000ms");
    let extra_after_ping = drain_received(&raw_c2s_rx, Duration::from_millis(50));

    let mut ping_frames = vec![ping_frame];
    ping_frames.extend(
        extra_after_ping
            .into_iter()
            .filter(|f| f.first().copied() == Some(0x20)),
    );
    assert_eq!(
        ping_frames.len(),
        1,
        "exactly 1 C2S 0x20 frame must be sent at +3000ms, got {ping_frames:?}"
    );
    assert_eq!(ping_frames[0].len(), 5, "C2S 0x20 must be 5 bytes");
    assert_eq!(ping_frames[0][0], 0x20);
    assert_eq!(
        u32::from_le_bytes(ping_frames[0][1..5].try_into().unwrap()),
        expected_tick
    );
    let mut dispatcher = ProtocolDispatcher::new();
    assert_eq!(
        dispatcher
            .decode_c2s(&ping_frames[0])
            .expect("decode C2S 0x20"),
        ClientPacket::SyncTime {
            client_tick: expected_tick,
        }
    );

    // Disconnect mock GameServer (EOF) -> system chat contains "Disconnected: EOF".
    server_cmd_tx
        .send(ServerCommand::Disconnect)
        .expect("send disconnect");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut saw_disconnect_chat = false;
    while Instant::now() < deadline {
        host.tick(expected_tick + 16);
        if host.world_session().is_some_and(|session| {
            session
                .chat_view()
                .messages
                .iter()
                .any(|m| m.text.contains("Disconnected: EOF"))
        }) {
            saw_disconnect_chat = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        saw_disconnect_chat,
        "system chat must contain 'Disconnected: EOF', got {:?}",
        host.world_session()
            .map(|s| s.chat_view().messages)
            .unwrap_or_default()
    );
}
