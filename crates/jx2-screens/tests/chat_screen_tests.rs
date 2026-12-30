#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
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
use jx2_protocol::{
    C2sExtendChat, ClientPacket, ProtocolDispatcher, S2cChatChannel, S2cSyncWorld, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const CHAT_INPUT_NAME: &str = "ChatInputEdit";
const VIEWPORT: (u32, u32) = (800, 600);
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

const HERO_A_NAME: &str = "hero_a";
const HERO_A_PLAYER_INDEX: u32 = 4;
const HERO_A_TOKEN: u32 = 0x1111_2222;
const HERO_A_MAC: [u8; 6] = [0x00, 0x0C, 0x29, 0x11, 0x22, 0x33];

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn key_down(code: KeyCode, is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown { code, is_repeat }
}

fn chat_edit_value(host: &ScreenHost) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH)?;
    let id = screen.tree.find(CHAT_INPUT_NAME)?;
    Some(screen.edit_value(id))
}

fn chat_edit_has_preedit(host: &ScreenHost) -> bool {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH)
        .is_some_and(|s| s.edits().has_active_preedit())
}

fn screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn encode_c2s(pkt: &ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_c2s(pkt).expect("encode C2S").to_vec()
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

fn build_enter_game_info_body(game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = HERO_A_NAME.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&HERO_A_PLAYER_INDEX.to_le_bytes());
    body[41..45].copy_from_slice(&HERO_A_TOKEN.to_le_bytes());
    body[45..51].copy_from_slice(&HERO_A_MAC);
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
            button: WinitMouseButton::Left,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: WinitMouseButton::Left,
        },
        now_ms,
        metrics,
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

struct ConnectedWorldHarness {
    _rt: Runtime,
    host: ScreenHost,
    s2c_tx: UnboundedSender<Vec<u8>>,
    c2s_rx: mpsc::Receiver<Vec<u8>>,
    now_ms: u32,
}

impl ConnectedWorldHarness {
    fn spawn() -> Self {
        let rt = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("build runtime");
        let bishop_listener = rt
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("bind bishop listener");
        let bishop_addr: SocketAddr = bishop_listener.local_addr().expect("bishop addr");
        let game_listener = rt
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("bind game listener");
        let game_port = game_listener.local_addr().expect("game addr").port();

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

            let role_body = build_role_list_body(&[HERO_A_NAME]);
            let role_frame =
                encode_frame(FramerMode::Standard4, None, &role_body).expect("encode role list");
            stream
                .write_all(&role_frame)
                .await
                .expect("write role list");
            stream.flush().await.expect("flush role list");

            while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
                if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                    let info = build_enter_game_info_body(game_port);
                    let info_frame = encode_frame(FramerMode::Standard4, None, &info)
                        .expect("encode enter info");
                    stream
                        .write_all(&info_frame)
                        .await
                        .expect("write enter info");
                    stream.flush().await.expect("flush enter info");
                }
            }
        });

        let (s2c_tx, mut s2c_rx) = unbounded_channel::<Vec<u8>>();
        let (c2s_tx, c2s_rx) = mpsc::channel::<Vec<u8>>();
        rt.spawn(async move {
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

            let sync_bytes = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 200,
                region_id: 0x0003_0004,
                weather: 0,
                reserved: [0; 4],
            }));
            peer_writer
                .write_packet(BytesMut::from(&sync_bytes[..]))
                .await
                .expect("send S2cSyncWorld");

            let mut heartbeat = GameHeartbeat::new().await;
            let mut dispatcher = ProtocolDispatcher::new();
            loop {
                tokio::select! {
                    frame = heartbeat.tick() => {
                        if peer_writer.write_packet(frame).await.is_err() {
                            break;
                        }
                    }
                    read_res = peer_reader.read_packet() => {
                        match read_res {
                            Ok(frame) => {
                                if matches!(dispatcher.decode_c2s(&frame), Ok(ClientPacket::SyncTime { .. })) {
                                    continue;
                                }
                                if c2s_tx.send(frame.to_vec()).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    maybe_out = s2c_rx.recv() => {
                        match maybe_out {
                            Some(bytes) => {
                                if peer_writer.write_packet(BytesMut::from(&bytes[..])).await.is_err() {
                                    break;
                                }
                            }
                            None => break,
                        }
                    }
                }
            }
        });

        let fonts = startup_fonts().expect("startup fonts");
        let metrics = FontMetrics::new(&fonts);
        let realms = vec![RealmEntry {
            id: "r1".to_string(),
            name: "TEST REALM".to_string(),
            addr: ServerEndpoint::from(bishop_addr),
        }];
        let mut host = ScreenHost::with_login(VIEWPORT, realms, None).expect("with_login");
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
        while !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH)
        {
            host.tick(now_ms);
            assert!(
                Instant::now() < deadline,
                "timed out waiting for ROLE_SELECT_HASH"
            );
            std::thread::sleep(Duration::from_millis(5));
            now_ms = now_ms.saturating_add(16);
        }

        click_at(&mut host, 250.0, 192.0, now_ms, &metrics);
        now_ms += 16;
        click_at(&mut host, 306.0, 356.0, now_ms, &metrics);

        let enter_deadline = Instant::now() + Duration::from_secs(20);
        loop {
            host.tick(now_ms);
            if host.world_session_mut().is_some() {
                break;
            }
            assert!(
                Instant::now() < enter_deadline,
                "timed out waiting for world entry"
            );
            std::thread::sleep(Duration::from_millis(5));
            now_ms = now_ms.saturating_add(16);
        }

        s2c_tx
            .send(encode_s2c(&ServerPacket::SyncEnd))
            .expect("queue SyncEnd");
        let sync_end_deadline = Instant::now() + Duration::from_secs(3);
        loop {
            now_ms = now_ms.saturating_add(16);
            host.tick(now_ms);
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
            std::thread::sleep(Duration::from_millis(5));
        }
        now_ms = now_ms.saturating_add(16);
        host.tick(now_ms);
        let mut drained = 0usize;
        while drained < 39 {
            let frame = c2s_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("expected initial SyncEnd/SubscribeChannel C2S frame");
            if frame.first() == Some(&0x20) {
                continue;
            }
            drained += 1;
        }

        Self {
            _rt: rt,
            host,
            s2c_tx,
            c2s_rx,
            now_ms,
        }
    }

    fn send_s2c_and_wait(
        &mut self,
        pkt: &ServerPacket,
        expected_check: impl Fn(&GameSession) -> bool,
    ) {
        self.s2c_tx.send(encode_s2c(pkt)).expect("queue s2c packet");
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if expected_check(self.host.world_session_mut().expect("world session")) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for S2C delivery"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn subscribe_channel(&mut self, name: &str, channel_id: u32) {
        self.send_s2c_and_wait(
            &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
                channel_name: name.to_string(),
                channel_id,
                cost: 0,
                flag: 0,
            }),
            |session| {
                session
                    .chat_view()
                    .channels
                    .iter()
                    .any(|c| c.channel_id == channel_id && c.name == name)
            },
        );
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        let mut dispatcher = ProtocolDispatcher::new();
        loop {
            let frame = self
                .c2s_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("expected ChannelCostToggle C2S frame");
            if frame.first() == Some(&0x20) {
                continue;
            }
            let pkt = dispatcher
                .decode_c2s(&frame)
                .expect("decode C2S frame after NotifyChannelId");
            assert!(
                matches!(
                    pkt,
                    ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle { .. })
                ),
                "expected ChannelCostToggle, got {pkt:?}"
            );
            break;
        }
    }

    fn pump_outbound(&mut self) -> Vec<u8> {
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        loop {
            let frame = self
                .c2s_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("expected outbound C2S packet on loopback peer");
            if frame.first() == Some(&0x20) {
                continue;
            }
            return frame;
        }
    }

    fn assert_no_outbound(&mut self) {
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        std::thread::sleep(Duration::from_millis(25));
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        while let Ok(frame) = self.c2s_rx.try_recv() {
            assert_eq!(
                frame.first(),
                Some(&0x20),
                "unexpected C2S frame received by peer"
            );
        }
        assert!(
            self.host
                .world_session_mut()
                .expect("world session")
                .drain_outbound_packets()
                .is_empty(),
            "unexpected queued outbound packet in GameSession"
        );
    }
}

#[test]
fn enter_focuses_chat_input_and_ignores_repeat() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    assert!(!host.shell().has_focused_edit());
    assert!(host.shell().screens().is_empty());

    let res = host.handle_input(&key_down(KeyCode::Enter, false), 10, &metrics);
    assert!(res.consumed);
    assert!(res.redraw);
    assert!(host.shell().has_focused_edit());
    assert_eq!(screen_hashes(&host), vec![CHAT_PANEL_HASH]);
    let chat_screen = &host.shell().screens()[0];
    assert!(!chat_screen.modal);
    assert!(!chat_screen.closable);

    let repeat_res = host.handle_input(&key_down(KeyCode::Enter, true), 20, &metrics);
    assert!(repeat_res.consumed);
    assert!(host.shell().has_focused_edit());
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    let esc_1 = host.handle_input(&key_down(KeyCode::Escape, false), 30, &metrics);
    assert!(esc_1.consumed);
    assert_eq!(esc_1.closed, None);
    assert_eq!(esc_1.opened, None);
    assert!(!host.shell().has_focused_edit());
    assert_eq!(screen_hashes(&host), vec![CHAT_PANEL_HASH]);

    let esc_2 = host.handle_input(&key_down(KeyCode::Escape, false), 40, &metrics);
    assert_eq!(esc_2.opened, Some(SYSTEM_MENU_HASH));
    assert_eq!(
        screen_hashes(&host),
        vec![CHAT_PANEL_HASH, SYSTEM_MENU_HASH]
    );

    // Close system menu, open F4, click chat panel (HUD stays below F4), then Esc closes F4.
    let esc_3 = host.handle_input(&key_down(KeyCode::Escape, false), 50, &metrics);
    assert_eq!(esc_3.closed, Some(SYSTEM_MENU_HASH));

    let f4_res = host.handle_input(&key_down(KeyCode::F4, false), 60, &metrics);
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    assert_eq!(
        screen_hashes(&host),
        vec![CHAT_PANEL_HASH, F4_INVENTORY_HASH]
    );

    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (460.0, 446.0),
        },
        70,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (460.0, 446.0),
        },
        75,
        &metrics,
    );
    assert_eq!(
        screen_hashes(&host),
        vec![CHAT_PANEL_HASH, F4_INVENTORY_HASH]
    );

    let esc_4 = host.handle_input(&key_down(KeyCode::Escape, false), 80, &metrics);
    assert_eq!(esc_4.closed, Some(F4_INVENTORY_HASH));
    assert_eq!(screen_hashes(&host), vec![CHAT_PANEL_HASH]);
}

#[test]
fn modal_blocks_chat_focus_on_enter() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), 10, &metrics);
    assert_eq!(esc_res.opened, Some(SYSTEM_MENU_HASH));
    assert!(host.shell().has_modal());

    let enter_res = host.handle_input(&key_down(KeyCode::Enter, false), 20, &metrics);
    assert!(enter_res.consumed);
    assert!(!host.shell().has_focused_edit());
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
}

#[test]
fn ime_preedit_blocks_enter_then_commit_and_enter_sends() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    // Connected world entry opens the non-modal, non-closable chat panel immediately.
    let chat_screen = harness
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH)
        .expect("CHAT_PANEL_HASH should be opened on GameTransportEvent::Connected");
    assert!(!chat_screen.modal);
    assert!(!chat_screen.closable);

    harness.subscribe_channel("Nearby", 1);

    // Priority 6: Enter focuses ChatInputEdit.
    let focus_res =
        harness
            .host
            .handle_input(&key_down(KeyCode::Enter, false), harness.now_ms, &metrics);
    assert!(focus_res.consumed);
    assert!(harness.host.shell().has_focused_edit());

    // Priority 4 & 4a: ImePreedit sets composition; Enter does NOT send or blur.
    let preedit_res = harness.host.handle_input(
        &InputEvent::ImePreedit("chao".to_string(), Some((4, 4))),
        harness.now_ms + 10,
        &metrics,
    );
    assert!(preedit_res.consumed);
    assert!(preedit_res.redraw);
    assert!(chat_edit_has_preedit(&harness.host));

    let blocked_enter = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 20,
        &metrics,
    );
    assert!(blocked_enter.consumed);
    assert!(harness.host.shell().has_focused_edit());
    assert!(chat_edit_has_preedit(&harness.host));
    harness.assert_no_outbound();

    // Priority 4b: Escape clears preedit without blurring ChatInputEdit.
    let cancel_preedit = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 30,
        &metrics,
    );
    assert!(cancel_preedit.consumed);
    assert!(harness.host.shell().has_focused_edit());
    assert!(!chat_edit_has_preedit(&harness.host));

    // Commit IME text and submit via Enter -> sends C2S 0x71 sub 8, clears & blurs edit;
    // delivered history stays empty until authoritative S2C 0x3d sub 8 arrives.
    let _ = harness.host.handle_input(
        &InputEvent::ImePreedit("chao".to_string(), Some((4, 4))),
        harness.now_ms + 40,
        &metrics,
    );
    let _ = harness.host.handle_input(
        &InputEvent::ImeCommit("chào".to_string()),
        harness.now_ms + 50,
        &metrics,
    );
    assert!(!chat_edit_has_preedit(&harness.host));
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some("chào"));

    let send_res = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 60,
        &metrics,
    );
    assert!(send_res.consumed);
    assert!(send_res.redraw);
    assert!(!harness.host.shell().has_focused_edit());
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some(""));
    assert!(harness
        .host
        .world_session_mut()
        .unwrap()
        .chat_view()
        .messages
        .is_empty());

    let got_c2s = harness.pump_outbound();
    let expected_c2s = encode_c2s(&ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
        channel_id: 1,
        cost: 0,
        flag: 0,
        message: "chào".to_string(),
    }));
    assert_eq!(got_c2s, expected_c2s);

    // Authoritative S2C arrival updates chat_view() and renders in draw_list.
    harness.send_s2c_and_wait(
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Hero".to_string(),
            channel_id: 1,
            message: "chào".to_string(),
        }),
        |session| session.chat_view().messages.len() == 1,
    );
    let dl = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl.texts().any(|t| t.text.contains("chào")));
}

#[test]
fn failed_send_retains_draft_and_retries_cleanly() {
    // Part A: Disconnected transport retains draft, keeps focus, shows error banner, queues 0 packets.
    let vfs = item_vfs();
    let mut disconnected_host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    let _ = disconnected_host.handle_input(&key_down(KeyCode::Enter, false), 10, &metrics);
    let _ = disconnected_host.handle_input(
        &InputEvent::ImeCommit("offline draft".to_string()),
        20,
        &metrics,
    );
    let _ = disconnected_host.handle_input(&key_down(KeyCode::Home, false), 25, &metrics);
    let fail_res = disconnected_host.handle_input(&key_down(KeyCode::Enter, false), 30, &metrics);
    assert!(fail_res.consumed);
    assert!(disconnected_host.shell().has_focused_edit());
    assert_eq!(
        chat_edit_value(&disconnected_host).as_deref(),
        Some("offline draft")
    );
    assert!(disconnected_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    let dl = disconnected_host.draw_list(40, &metrics);
    assert!(dl
        .texts()
        .any(|t| t.text.contains("NOT CONNECTED") && t.color == [255, 140, 120]));
    let _ = disconnected_host.handle_input(&InputEvent::ImeCommit("!".to_string()), 45, &metrics);
    assert_eq!(
        chat_edit_value(&disconnected_host).as_deref(),
        Some("offline draft!")
    );

    // Empty whitespace Enter blurs without sending.
    {
        let mut h = world_host(&vfs);
        let _ = h.handle_input(&key_down(KeyCode::Enter, false), 10, &metrics);
        let _ = h.handle_input(&InputEvent::ImeCommit("   ".to_string()), 20, &metrics);
        let r = h.handle_input(&key_down(KeyCode::Enter, false), 30, &metrics);
        assert!(r.consumed);
        assert!(!h.shell().has_focused_edit());
        assert!(h
            .world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty());
    }

    // Part B: Connected with zero subscribed channels -> fails cleanly; after S2C 0x3d sub 3, retries cleanly.
    let mut harness = ConnectedWorldHarness::spawn();
    let _ = harness
        .host
        .handle_input(&key_down(KeyCode::Enter, false), harness.now_ms, &metrics);
    let _ = harness.host.handle_input(
        &InputEvent::ImeCommit("retry msg".to_string()),
        harness.now_ms + 10,
        &metrics,
    );
    let unsub_fail = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 20,
        &metrics,
    );
    assert!(unsub_fail.consumed);
    assert!(harness.host.shell().has_focused_edit());
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some("retry msg"));
    harness.assert_no_outbound();
    let dl = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl
        .texts()
        .any(|t| t.text.contains("NO SUBSCRIBED CHANNEL") && t.color == [255, 140, 120]));

    harness.subscribe_channel("Nearby", 1);

    // Immediate Enter retry sends without retyping, clears draft, blurs, and clears banner.
    let retry_ok = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 30,
        &metrics,
    );
    assert!(retry_ok.consumed);
    assert!(!harness.host.shell().has_focused_edit());
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some(""));
    let dl_after = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(!dl_after
        .texts()
        .any(|t| t.text.contains("NO SUBSCRIBED CHANNEL")));

    let got_c2s = harness.pump_outbound();
    let expected_c2s = encode_c2s(&ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
        channel_id: 1,
        cost: 0,
        flag: 0,
        message: "retry msg".to_string(),
    }));
    assert_eq!(got_c2s, expected_c2s);
}

#[test]
fn recall_ring_and_channel_tab_switch() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.subscribe_channel("Nearby", 1);
    harness.subscribe_channel("Faction#1", 2);

    // Send two messages separated by > DEFAULT_SEND_INTERVAL_MS (1000ms).
    let _ = harness
        .host
        .handle_input(&key_down(KeyCode::Enter, false), harness.now_ms, &metrics);
    let _ = harness.host.handle_input(
        &InputEvent::ImeCommit("first".to_string()),
        harness.now_ms + 5,
        &metrics,
    );
    let _ = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 10,
        &metrics,
    );
    let _ = harness.pump_outbound();

    harness.now_ms = harness.now_ms.saturating_add(1200);
    let _ = harness
        .host
        .handle_input(&key_down(KeyCode::Enter, false), harness.now_ms, &metrics);
    let _ = harness.host.handle_input(
        &InputEvent::ImeCommit("second".to_string()),
        harness.now_ms + 5,
        &metrics,
    );
    let _ = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 10,
        &metrics,
    );
    let _ = harness.pump_outbound();

    // Refocus and step through recall ring with ArrowUp / ArrowDown.
    let _ = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 20,
        &metrics,
    );
    assert!(harness.host.shell().has_focused_edit());

    let _ = harness.host.handle_input(
        &key_down(KeyCode::ArrowUp, false),
        harness.now_ms + 30,
        &metrics,
    );
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some("second"));

    let _ = harness.host.handle_input(
        &key_down(KeyCode::ArrowUp, false),
        harness.now_ms + 40,
        &metrics,
    );
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some("first"));

    let _ = harness.host.handle_input(
        &key_down(KeyCode::ArrowDown, false),
        harness.now_ms + 50,
        &metrics,
    );
    assert_eq!(chat_edit_value(&harness.host).as_deref(), Some("second"));

    // Ctrl+ArrowDown cycles active channel from "Nearby" (1) to "Faction#1" (2).
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        harness.now_ms + 55,
        &metrics,
    );
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ArrowDown),
        ElementState::Pressed,
        false,
        None,
        harness.now_ms + 60,
        &metrics,
    );
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ArrowDown),
        ElementState::Released,
        false,
        None,
        harness.now_ms + 62,
        &metrics,
    );
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        harness.now_ms + 65,
        &metrics,
    );

    let dl_faction = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl_faction
        .texts()
        .any(|t| t.text.as_ref() == "Faction#1" && t.rect.y == 430 + 132));

    harness.now_ms = harness.now_ms.saturating_add(1200);
    let _ = harness
        .host
        .handle_input(&key_down(KeyCode::Enter, false), harness.now_ms, &metrics);
    let got_faction = harness.pump_outbound();
    assert_eq!(
        got_faction,
        encode_c2s(&ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
            channel_id: 2,
            cost: 0,
            flag: 0,
            message: "second".to_string(),
        }))
    );

    // Clicking Nearby switches back to channel 1.
    let tab_click = harness.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (460.0, 446.0),
        },
        harness.now_ms + 20,
        &metrics,
    );
    assert!(tab_click.consumed);
    let _ = harness.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (460.0, 446.0),
        },
        harness.now_ms + 25,
        &metrics,
    );
    let dl = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl
        .texts()
        .any(|t| t.text.as_ref() == "Nearby" && t.rect.y == 430 + 132));

    // Deliver 8 messages and test mouse-wheel scrollback over the chat panel.
    for idx in 1..=8u32 {
        let text = format!("line-{idx}");
        harness.send_s2c_and_wait(
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                sender: "Peer".to_string(),
                channel_id: 1,
                message: text,
            }),
            |session| {
                session
                    .chat_view()
                    .messages
                    .iter()
                    .any(|m| m.text == format!("line-{idx}"))
            },
        );
    }

    let dl_bottom = harness.host.draw_list(harness.now_ms, &metrics);
    let bottom_lines: Vec<String> = dl_bottom
        .texts()
        .filter(|t| t.text.contains("line-"))
        .map(|t| t.text.to_string())
        .collect();
    assert!(bottom_lines.iter().any(|l| l.contains("line-8")));
    assert!(!bottom_lines.iter().any(|l| l.contains("line-1")));

    let _ = harness.host.handle_input(
        &InputEvent::MouseMove {
            physical: (500.0, 480.0),
            logical: (500.0, 480.0),
        },
        harness.now_ms + 30,
        &metrics,
    );
    let wheel_res = harness.host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: 2.0,
        },
        harness.now_ms + 35,
        &metrics,
    );
    assert!(wheel_res.consumed);
    let dl_scrolled = harness.host.draw_list(harness.now_ms, &metrics);
    let scrolled_lines: Vec<String> = dl_scrolled
        .texts()
        .filter(|t| t.text.contains("line-"))
        .map(|t| t.text.to_string())
        .collect();
    assert!(scrolled_lines.iter().any(|l| l.contains("line-1")));
    assert!(!scrolled_lines.iter().any(|l| l.contains("line-8")));
}
