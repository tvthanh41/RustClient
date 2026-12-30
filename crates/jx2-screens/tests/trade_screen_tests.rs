#[allow(dead_code)]
mod economy_legacy_common;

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
use jx2_app::{GameSession, TradeStage};
use jx2_item::ROOM_BAG;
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
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sTradeApplyStart, C2sTradeCmd, C2sTradePutItem, ClientPacket, ItemGridCoord,
    ProtocolDispatcher, S2cBagSilverSync, S2cItemSync, S2cSyncWorld, S2cTradeApplySync,
    S2cTradeStartSync, S2cTradeStateSync, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::LEGACY_TRADE_PANEL_HASH;
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LEGACY_HELPER_HASH: u32 = 0xba19_49a7;
const TRADE_PANEL_HASH: u32 = 0x4A58_350F;
const TRADE_INVITE_HASH: u32 = 0x4A58_3510;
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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn decode_c2s(bytes: &[u8]) -> ClientPacket {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.decode_c2s(bytes).expect("decode C2S")
}

fn click_panel(host: &mut ScreenHost, x: i32, y: i32, now_ms: u32, metrics: &FixedMetrics) {
    let pos = (x as f32, y as f32);
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms + 5,
        metrics,
    );
}

fn find_text_center(
    host: &ScreenHost,
    exact_text: &str,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> (i32, i32) {
    let dl = host.draw_list(now_ms, metrics);
    let cmd = dl
        .texts()
        .find(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == exact_text)
        .unwrap_or_else(|| panic!("expected text {exact_text:?} in draw_list"));
    let center = cmd.rect.center();
    (center.x, center.y)
}

fn click_text_button(host: &mut ScreenHost, exact_text: &str, now_ms: u32, metrics: &FixedMetrics) {
    let (x, y) = find_text_center(host, exact_text, now_ms, metrics);
    click_panel(host, x, y, now_ms, metrics);
}

fn screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
}

fn draw_texts(host: &ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> Vec<String> {
    host.draw_list(now_ms, metrics)
        .texts()
        .map(|t| t.text.to_string())
        .collect()
}

fn player_normal_sync_packet(
    player_id: u32,
    name: &str,
    bag_silver: i32,
    anti_addiction: AntiAddictionState,
) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 42,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: name.to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction,
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn spawn_aoi_player(host: &mut ScreenHost, dw_id: u32, name: &str) {
    let session = host.world_session_mut().expect("world session");
    let local_key = session.sim.world.local_player.expect("local player");
    let mut entity = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .clone();
    entity.dw_id = dw_id;
    entity.kind = NpcKind::Player;
    entity.name = name.to_owned();
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn AOI player");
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
                break;
            }
            assert!(Instant::now() < deadline, "timed out waiting for S2C state");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn recv_c2s_packet(&mut self) -> ClientPacket {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if let Ok(frame) = self.c2s_rx.try_recv() {
                if frame.first() == Some(&0x20) {
                    continue;
                }
                return decode_c2s(&frame);
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for C2S packet"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn assert_no_c2s_packet(&mut self) {
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        std::thread::sleep(Duration::from_millis(25));
        self.now_ms = self.now_ms.saturating_add(16);
        self.host.tick(self.now_ms);
        while let Ok(frame) = self.c2s_rx.try_recv() {
            assert_eq!(
                frame.first(),
                Some(&0x20),
                "expected zero C2S packets on loopback"
            );
        }
    }

    fn bind_hero_and_partner(&mut self, partner_dw_id: u32, partner_name: &str, bag_silver: i32) {
        self.send_s2c_and_wait(
            &player_normal_sync_packet(101, HERO_A_NAME, bag_silver, AntiAddictionState::default()),
            |s| s.sim.world.local_player.is_some(),
        );
        assert!(matches!(
            self.recv_c2s_packet(),
            ClientPacket::BoxOperation(pkt) if pkt.op_code == 0
        ));
        spawn_aoi_player(&mut self.host, partner_dw_id, partner_name);
    }
}

#[test]
fn incoming_invite_opens_prompt_and_accept_emits_c2s_0x35_then_opens_trade_panel() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 10_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(202)),
        |s| matches!(s.trade_view().stage, TradeStage::InvitePrompt { .. }),
    );
    assert!(screen_hashes(&h.host).contains(&TRADE_INVITE_HASH));
    assert!(!screen_hashes(&h.host).contains(&TRADE_PANEL_HASH));

    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "PartnerB wants to trade"));

    click_text_button(&mut h.host, "ACCEPT", h.now_ms, &metrics);
    let pkt = h.recv_c2s_packet();
    match pkt {
        ClientPacket::Trade(C2sTradeCmd::ReplyStart(reply)) => {
            assert!(reply.accept);
        }
        other => panic!("expected C2S TradeReplyStart(1), got {other:?}"),
    }

    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(55, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );
    assert!(!screen_hashes(&h.host).contains(&TRADE_INVITE_HASH));
    assert!(screen_hashes(&h.host).contains(&TRADE_PANEL_HASH));
}

#[test]
fn lock_and_6s_confirm_cooldown_gate_enforced_through_real_clicks() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 50_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );

    click_text_button(&mut h.host, "LOCK", h.now_ms, &metrics);
    let lock_pkt = h.recv_c2s_packet();
    assert!(matches!(
        lock_pkt,
        ClientPacket::Trade(C2sTradeCmd::StateChange(cmd)) if cmd.new_state == 1
    ));

    h.send_s2c_and_wait(
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_LOCKED,
        )),
        |s| s.trade_view().partner_locked,
    );

    let texts_during_cd = draw_texts(&h.host, h.now_ms, &metrics);
    let cd_label = texts_during_cd
        .iter()
        .find(|t| t.starts_with("CONFIRM ("))
        .cloned()
        .expect("expected countdown label on CONFIRM button");
    click_text_button(&mut h.host, &cd_label, h.now_ms, &metrics);
    h.assert_no_c2s_packet();

    h.now_ms = h.now_ms.saturating_add(6_100);
    h.host.tick(h.now_ms);
    let texts_ready = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts_ready.iter().any(|t| t == "CONFIRM"),
        "expected CONFIRM label after 6s cooldown, got {texts_ready:?}"
    );

    click_text_button(&mut h.host, "CONFIRM", h.now_ms, &metrics);
    let confirm_pkt = h.recv_c2s_packet();
    assert!(matches!(
        confirm_pkt,
        ClientPacket::Trade(C2sTradeCmd::StateChange(cmd)) if cmd.new_state == 2
    ));
}

#[test]
fn silver_display_reflects_s2c_0x32_sub_0x02_and_never_anti_addiction() {
    let mut h = ConnectedWorldHarness::spawn();
    let anti = AntiAddictionState {
        kind: 1,
        value_lo: 999_999,
        value_hi: 0,
    };
    h.send_s2c_and_wait(
        &player_normal_sync_packet(101, HERO_A_NAME, 12_345, anti),
        |s| s.sim.world.local_player.is_some(),
    );
    spawn_aoi_player(&mut h.host, 202, "PartnerB");
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(40, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t == "BAG SILVER: 1g 23s 45c"));

    h.send_s2c_and_wait(
        &ServerPacket::BagSilverSync(S2cBagSilverSync::new(25_607)),
        |s| s.silver_ledger().bag_silver() == 25_607,
    );
    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t == "BAG SILVER: 2g 56s 7c"),
        "expected updated BagSilverSync display, got {texts:?}"
    );
    assert!(!texts.iter().any(|t| t.contains("999")));
}

#[test]
fn cancel_button_and_esc_close_emit_c2s_0x39_zero_and_close_panel() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 10_000);
    let metrics = FixedMetrics { per_char: 8 };

    // 1. Cancel button closes panel and sends C2S 0x39(0).
    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(40, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );
    click_text_button(&mut h.host, "CANCEL", h.now_ms, &metrics);
    let cancel_pkt = h.recv_c2s_packet();
    assert!(matches!(
        cancel_pkt,
        ClientPacket::Trade(C2sTradeCmd::StateChange(cmd)) if cmd.new_state == 0
    ));
    assert!(!screen_hashes(&h.host).contains(&TRADE_PANEL_HASH));

    // 2. Escape closes active trade panel and sends C2S 0x39(0).
    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(40, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );
    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    let esc_cancel_pkt = h.recv_c2s_packet();
    assert!(matches!(
        esc_cancel_pkt,
        ClientPacket::Trade(C2sTradeCmd::StateChange(cmd)) if cmd.new_state == 0
    ));
    assert!(!screen_hashes(&h.host).contains(&TRADE_PANEL_HASH));
}

#[test]
fn disconnected_trade_actions_show_feedback_with_zero_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    // Bind local player & open active trade via S2C frame while transport is disconnected.
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: 0x0001_0001,
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&player_normal_sync_packet(
        101,
        HERO_A_NAME,
        50_000,
        AntiAddictionState::default(),
    ));
    let trade_start = encode_s2c(&ServerPacket::TradeStartSync(S2cTradeStartSync::new(
        35, 202,
    )));
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&sync_world));
        assert!(session.feed_network_frame(&player_sync));
        let _ = session.drain_outbound_packets();
    }
    spawn_aoi_player(&mut host, 202, "PartnerB");
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&trade_start));
        let _ = session.drain_outbound_packets();
    }
    host.tick(100);
    assert!(screen_hashes(&host).contains(&TRADE_PANEL_HASH));

    click_text_button(&mut host, "LOCK", 110, &metrics);
    let texts = draw_texts(&host, 120, &metrics);
    assert!(
        texts
            .iter()
            .any(|t| t == "Disconnected: cannot send trade command"),
        "expected disconnected feedback banner, got {texts:?}"
    );
    assert!(host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn offer_bag_item_offers_two_items_sequentially() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 10_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            5001,
            0,
            0,
            1,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(5001)).is_some(),
    );
    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            5002,
            0,
            0,
            2,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(5002)).is_some(),
    );

    h.send_s2c_and_wait(
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(50, 202)),
        |s| matches!(s.trade_view().stage, TradeStage::Active { .. }),
    );

    click_text_button(&mut h.host, "OFFER BAG ITEM", h.now_ms, &metrics);
    let pkt1 = h.recv_c2s_packet();
    assert_eq!(
        pkt1,
        ClientPacket::Trade(C2sTradeCmd::PutItem(C2sTradePutItem::new(
            ROOM_BAG, 0, 0, 0, 0
        )))
    );

    click_text_button(&mut h.host, "OFFER BAG ITEM", h.now_ms + 10, &metrics);
    let pkt2 = h.recv_c2s_packet();
    assert_eq!(
        pkt2,
        ClientPacket::Trade(C2sTradeCmd::PutItem(C2sTradePutItem::new(
            ROOM_BAG, 1, 0, 1, 0
        )))
    );

    let view = h
        .host
        .world_session_mut()
        .expect("world session")
        .trade_view();
    assert_eq!(view.self_items.len(), 2);
    assert_eq!(view.self_items[0].item.id, 5001);
    assert_eq!(view.self_items[1].item.id, 5002);
}

#[test]
fn esc_on_invite_prompt_emits_c2s_0x35_zero_and_closes_prompt() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 10_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(202)),
        |s| matches!(s.trade_view().stage, TradeStage::InvitePrompt { .. }),
    );
    assert!(screen_hashes(&h.host).contains(&TRADE_INVITE_HASH));

    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    match h.recv_c2s_packet() {
        ClientPacket::Trade(C2sTradeCmd::ReplyStart(reply)) => {
            assert!(!reply.accept);
        }
        other => panic!("expected C2S TradeReplyStart(0), got {other:?}"),
    }
    assert!(!screen_hashes(&h.host).contains(&TRADE_INVITE_HASH));
    h.now_ms = h.now_ms.saturating_add(16);
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&TRADE_INVITE_HASH));
}

#[test]
fn disconnected_esc_on_trade_panel_and_invite_closes_with_zero_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: 0x0001_0001,
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&player_normal_sync_packet(
        101,
        HERO_A_NAME,
        50_000,
        AntiAddictionState::default(),
    ));
    let invite_sync = encode_s2c(&ServerPacket::TradeApplySync(S2cTradeApplySync::new(202)));
    let trade_start = encode_s2c(&ServerPacket::TradeStartSync(S2cTradeStartSync::new(
        35, 202,
    )));
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&sync_world));
        assert!(session.feed_network_frame(&player_sync));
        let _ = session.drain_outbound_packets();
    }
    spawn_aoi_player(&mut host, 202, "PartnerB");

    // 1. Disconnected Escape on invite prompt closes prompt, emits 0 packets, and stays closed on tick.
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&invite_sync));
        let _ = session.drain_outbound_packets();
    }
    host.tick(100);
    assert!(screen_hashes(&host).contains(&TRADE_INVITE_HASH));

    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        110,
        &metrics,
    );
    assert!(!screen_hashes(&host).contains(&TRADE_INVITE_HASH));
    assert!(host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets()
        .is_empty());
    host.tick(120);
    assert!(!screen_hashes(&host).contains(&TRADE_INVITE_HASH));

    // 2. Disconnected Escape on active trade panel closes panel, emits 0 packets, and stays closed on tick.
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&trade_start));
        let _ = session.drain_outbound_packets();
    }
    host.tick(140);
    assert!(screen_hashes(&host).contains(&TRADE_PANEL_HASH));

    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        150,
        &metrics,
    );
    assert!(!screen_hashes(&host).contains(&TRADE_PANEL_HASH));
    assert!(host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets()
        .is_empty());
    host.tick(160);
    assert!(!screen_hashes(&host).contains(&TRADE_PANEL_HASH));
}

#[test]
fn party_invite_trade_button_emits_c2s_0x34_and_shows_error_when_disconnected() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "PartnerB", 10_000);
    let metrics = FixedMetrics { per_char: 8 };

    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::KeyP,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    click_text_button(&mut h.host, "PartnerB", h.now_ms + 10, &metrics);
    click_text_button(&mut h.host, "INVITE TRADE", h.now_ms + 20, &metrics);

    let pkt = h.recv_c2s_packet();
    assert_eq!(
        pkt,
        ClientPacket::Trade(C2sTradeCmd::ApplyStart(C2sTradeApplyStart::new(202)))
    );

    // Disconnected Party INVITE TRADE surfaces error on party_ui.status_banner with 0 packets.
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: 0x0001_0001,
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&player_normal_sync_packet(
        101,
        HERO_A_NAME,
        10_000,
        AntiAddictionState::default(),
    ));
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&sync_world));
        assert!(session.feed_network_frame(&player_sync));
        let _ = session.drain_outbound_packets();
    }
    spawn_aoi_player(&mut host, 202, "PartnerB");
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::KeyP,
            is_repeat: false,
        },
        100,
        &metrics,
    );
    click_text_button(&mut host, "PartnerB", 110, &metrics);
    click_text_button(&mut host, "INVITE TRADE", 120, &metrics);
    let texts = draw_texts(&host, 130, &metrics);
    assert!(
        texts
            .iter()
            .any(|t| t == "Disconnected: cannot send trade command"),
        "expected Party UI banner on disconnected trade invite, got {texts:?}"
    );
    assert!(host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn legacy_trade_yinpiao_edit_sync_and_btn_help_opens_helper() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        return;
    };
    let economy_legacy_common::LegacyEconomyHarness {
        _rt: rt,
        mut host,
        fonts,
        c2s_rx,
        mut now_ms,
        ..
    } = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = jx2_ui::render::FontMetrics::new(&fonts);
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(
            60,
            economy_legacy_common::PARTNER_DW_ID,
        )),
    );
    now_ms += 16;
    host.tick(now_ms);

    let carry_widgets = [
        "TxtOtherCarryLabel",
        "TxtOtherCarry",
        "TxtSelfCarryLabel",
        "TxtSelfCarry",
    ];
    let trade_screen = |host: &ScreenHost| {
        host.shell()
            .screens()
            .iter()
            .position(|screen| screen.hash == LEGACY_TRADE_PANEL_HASH)
            .expect("legacy trade open")
    };
    let screen = &host.shell().screens()[trade_screen(&host)];
    for name in [
        "SelfHighYinpiao",
        "SelfLowYinpiao",
        "OtherHighYinpiao",
        "OtherLowYinpiao",
        "TextSelfHighYinPiao",
        "TextSelfLowYinPiao",
    ]
    .into_iter()
    .chain(carry_widgets)
    {
        let widget = screen
            .tree
            .widget(screen.tree.find(name).expect(name))
            .expect(name);
        assert!(
            widget.flags.contains(jx2_ui::WidgetFlags::HIDDEN),
            "{name} should start hidden"
        );
    }

    host.world_session_mut()
        .unwrap()
        .trade_set_extra_currency_balances(Some(15), Some(25), Some(5));
    now_ms += 16;
    host.tick(now_ms);
    let screen = &host.shell().screens()[trade_screen(&host)];
    for name in ["SelfHighYinpiao", "SelfLowYinpiao"] {
        let widget = screen
            .tree
            .widget(screen.tree.find(name).expect(name))
            .expect(name);
        assert!(
            !widget
                .flags
                .intersects(jx2_ui::WidgetFlags::HIDDEN | jx2_ui::WidgetFlags::DISABLED),
            "{name} should be visible and enabled"
        );
    }
    for (name, expected) in [("TextSelfHighYinPiao", "15"), ("TextSelfLowYinPiao", "25")] {
        let widget = screen
            .tree
            .widget(screen.tree.find(name).expect(name))
            .expect(name);
        assert_eq!(
            widget.props.get("$Text"),
            Some(&jx2_ui::RawValue::text(expected)),
            "{name}"
        );
    }
    for name in carry_widgets {
        let widget = screen
            .tree
            .widget(screen.tree.find(name).expect(name))
            .expect(name);
        assert!(
            widget.flags.contains(jx2_ui::WidgetFlags::HIDDEN),
            "{name} should stay hidden"
        );
    }

    for (name, text, sub_opcode, amount) in [
        ("SelfHighYinpiao", "6", 0x18, 6),
        ("SelfLowYinpiao", "14", 0x19, 14),
    ] {
        economy_legacy_common::click_widget(
            &mut host,
            LEGACY_TRADE_PANEL_HASH,
            name,
            &mut now_ms,
            &metrics,
        );
        economy_legacy_common::press_key(&mut host, KeyCode::End, &mut now_ms, &metrics);
        for _ in 0..4 {
            economy_legacy_common::press_key(&mut host, KeyCode::Backspace, &mut now_ms, &metrics);
        }
        economy_legacy_common::type_ascii(&mut host, text, &mut now_ms, &metrics);
        economy_legacy_common::press_key(&mut host, KeyCode::Enter, &mut now_ms, &metrics);
        assert!(economy_legacy_common::wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |packet| {
            matches!(packet, ClientPacket::Notify(jx2_protocol::C2sNotifyEnvelope::Standard(notify)) if notify.sub_opcode == sub_opcode && notify.param == amount)
        }).is_some(), "{name} should send offer {amount}");
    }

    for (attr_id, value) in [(0x1e, 4), (0x1f, 9)] {
        economy_legacy_common::feed_world_s2c(
            &mut host,
            &ServerPacket::PlayerAttrSync(jx2_protocol::S2cPlayerAttrSync { attr_id, value }),
        );
    }
    now_ms += 16;
    host.tick(now_ms);
    let screen = &host.shell().screens()[trade_screen(&host)];
    for (name, expected) in [("OtherHighYinpiao", "4"), ("OtherLowYinpiao", "9")] {
        let widget = screen
            .tree
            .widget(screen.tree.find(name).expect(name))
            .expect(name);
        assert_eq!(
            widget.props.get("$Text"),
            Some(&jx2_ui::RawValue::text(expected)),
            "{name}"
        );
    }

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "BtnHelp",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|screen| screen.hash == LEGACY_HELPER_HASH));
}
