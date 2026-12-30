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
use jx2_app::{BuyerStallStage, GameSession, SellerStallStage, STALL_REMOTE_CLOSED_NOTICE};
use jx2_item::{ItemKey, ROOM_STALL_BUY, ROOM_STALL_SELL};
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
use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cNpcMinSync, S2cOpenUiSync,
    S2cStallAdvSync, S2cSyncWorld, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap, LEGACY_CHAT_PANEL_HASH,
    LEGACY_STALL_BUY_CONFIRM_HASH, LEGACY_STALL_BUY_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH,
    LEGACY_STALL_PRICE_MODAL_HASH,
};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    DawnUiShell, DrawItem, LayoutLoader, RectI, SpriteKey, WidgetFlags, F4_INVENTORY_HASH,
};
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
const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
const STALL_MANAGE_PANEL_HASH: u32 = 0x4A58_3511;
const STALL_BUY_PANEL_HASH: u32 = 0x4A58_3512;
const STALL_PRICE_MODAL_HASH: u32 = 0x4A58_3513;
const STALL_BUY_CONFIRM_MODAL_HASH: u32 = 0x4A58_3514;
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

fn press_key(host: &mut ScreenHost, code: KeyCode, now_ms: u32, metrics: &FixedMetrics) {
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(&InputEvent::KeyUp { code }, now_ms + 5, metrics);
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

fn player_normal_sync_packet(player_id: u32, name: &str, bag_silver: i32) -> ServerPacket {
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
        mana: 100,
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
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn item_sync(item_id: u32, particular: u16, room: u8, x: u8, y: u8, price: u32) -> ServerPacket {
    let key = ItemKey {
        genre: 0,
        detail: 0,
        particular,
    };
    let mut pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(room, x, y),
    );
    pkt.price = price;
    ServerPacket::ItemSync(Box::new(pkt))
}

fn min_sync_stall(dw_id: u32, stall_state: u8) -> ServerPacket {
    let flag2 = (stall_state & 1) << 1;
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id: dw_id,
        life_percent: 100,
        dir: 0,
        flags: NpcMinFlags {
            bit14: false,
            bit15: true,
            value3: 1,
            flag2,
            camp_raw: stall_state,
            bit28: false,
            bit29: false,
            bit30: false,
        },
    })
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

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut now_ms = 50u32;
        while !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == ROLE_SELECT_HASH)
        {
            host.tick(now_ms);
            assert!(
                Instant::now() < deadline,
                "timed out waiting for RoleSelect"
            );
            now_ms = now_ms.saturating_add(16);
            std::thread::sleep(Duration::from_millis(5));
        }

        click_at(&mut host, 250.0, 192.0, now_ms, &metrics);
        now_ms += 16;
        click_at(&mut host, 306.0, 356.0, now_ms, &metrics);

        let deadline = Instant::now() + Duration::from_secs(45);
        while host.world_session_mut().is_none() {
            host.tick(now_ms);
            if host.world_session_mut().is_some() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for GameSession"
            );
            now_ms = now_ms.saturating_add(16);
            std::thread::sleep(Duration::from_millis(5));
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

    fn send_s2c_and_wait(&mut self, pkt: &ServerPacket, pred: impl Fn(&GameSession) -> bool) {
        self.s2c_tx.send(encode_s2c(pkt)).expect("queue S2C packet");
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if self.host.world_session_mut().is_some_and(|s| pred(s)) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for S2C state transition"
            );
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
            &player_normal_sync_packet(101, HERO_A_NAME, bag_silver),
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
fn seller_bag_to_stall_manage_banner_mark_price_open_and_lock_flow() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "SellerB", 50_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&item_sync(7001, 42, ROOM_STALL_SELL, 0, 0, 0), |s| {
        s.seller_stall_view().items.len() == 1
    });

    // Open F4 Bag and click [STALL] to open KUiStallManage.
    press_key(&mut h.host, KeyCode::F4, h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&F4_INVENTORY_HASH));

    click_text_button(&mut h.host, "STALL", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&STALL_MANAGE_PANEL_HASH));
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .seller_stall_view()
            .stage,
        SellerStallStage::Preparing
    );

    // When !stalling, InputBanner's solid backdrop must appear BEFORE WndEdit's text item.
    {
        let (edit_id, box_rect) = {
            let screen = h
                .host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == STALL_MANAGE_PANEL_HASH)
                .expect("stall manage screen");
            let root_rect = screen
                .tree
                .widget(screen.root)
                .expect("root widget")
                .absolute;
            let edit_id = screen.tree.find("InputBanner").expect("InputBanner widget");
            (
                edit_id,
                RectI::new(root_rect.x + 78, root_rect.y + 34, 300, 20),
            )
        };
        let dl = h.host.draw_list(h.now_ms, &metrics);
        let backdrop_idx = dl
            .items
            .iter()
            .position(|item| {
                matches!(item, DrawItem::Quad(q) if q.key == SpriteKey::SOLID && q.dst == box_rect)
            })
            .expect("InputBanner solid backdrop quad");
        let banner_text_idx = dl
            .items
            .iter()
            .position(|item| {
                matches!(item, DrawItem::Text(t) if t.widget == edit_id && !t.text.is_empty())
            })
            .expect("InputBanner WndEdit text item");
        assert!(
            backdrop_idx < banner_text_idx,
            "InputBanner backdrop ({backdrop_idx}) must render before WndEdit text ({banner_text_idx})"
        );
    }

    // Click [SET BANNER] -> emits C2S 0x41.
    click_text_button(&mut h.host, "SET BANNER", h.now_ms, &metrics);
    let adv_pkt = h.recv_c2s_packet();
    assert!(matches!(adv_pkt, ClientPacket::StallSetSellAdv(_)));

    // Click Room 7 item -> opens STALL_PRICE_MODAL_HASH -> +1G +10S +1C -> [OK] emits C2S 0x42.
    click_text_button(&mut h.host, "#42", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&STALL_PRICE_MODAL_HASH));

    click_text_button(&mut h.host, "+1G", h.now_ms, &metrics);
    click_text_button(&mut h.host, "+10S", h.now_ms, &metrics);
    click_text_button(&mut h.host, "+1C", h.now_ms, &metrics);
    click_text_button(&mut h.host, "OK", h.now_ms, &metrics);

    let mark_pkt = h.recv_c2s_packet();
    match mark_pkt {
        ClientPacket::StallMarkPrice(pkt) => {
            assert_eq!(pkt.items.len(), 1);
            assert_eq!(pkt.items[0].item_id, 7001);
            assert_eq!(pkt.items[0].price, 11_001);
        }
        other => panic!("expected C2sStallMarkPrice, got {other:?}"),
    }
    assert!(!screen_hashes(&h.host).contains(&STALL_PRICE_MODAL_HASH));

    // Click [OPEN STALL] -> emits C2S 0x43(1).
    click_text_button(&mut h.host, "OPEN STALL", h.now_ms, &metrics);
    let open_pkt = h.recv_c2s_packet();
    match open_pkt {
        ClientPacket::StallSetSellState(pkt) => assert_eq!(pkt.open_flag, 1),
        other => panic!("expected C2sStallSetSellState(1), got {other:?}"),
    }

    // Receive S2C 0x6d(stall_state=1) -> transitions to Stalling and locks edits.
    h.send_s2c_and_wait(&min_sync_stall(101, 1), |s| {
        s.seller_stall_view().stage == SellerStallStage::Stalling
    });
    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "STATE: STALLING (LOCKED)"));
    assert!(texts.iter().any(|t| t == "CLOSE STALL"));

    // Clicking Room 7 item or [SET BANNER] while Stalling must NOT open price modal or emit packets.
    click_text_button(&mut h.host, "#42", h.now_ms, &metrics);
    assert!(!screen_hashes(&h.host).contains(&STALL_PRICE_MODAL_HASH));
    click_text_button(&mut h.host, "SET BANNER", h.now_ms, &metrics);
    h.assert_no_c2s_packet();
}

#[test]
fn buyer_inspect_opens_kui_stall_confirm_buy_emits_c2s_0x45_and_remote_close_dismisses() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "SellerB", 100_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&min_sync_stall(202, 1), |s| {
        s.sim.world.entity_stall_state(202) == Some(1)
    });
    h.send_s2c_and_wait(
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(202, "Shop Bob")),
        |s| s.sim.world.entity_stall_banner(202) == Some("Shop Bob"),
    );

    // Open Party panel, select nearby stalling player, and click [INSPECT STALL] -> C2S 0x44.
    press_key(&mut h.host, KeyCode::KeyP, h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&PARTY_PANEL_HASH));
    click_text_button(&mut h.host, "SellerB", h.now_ms, &metrics);
    click_text_button(&mut h.host, "INSPECT STALL", h.now_ms, &metrics);

    let inspect_pkt = h.recv_c2s_packet();
    match inspect_pkt {
        ClientPacket::StallViewStall(pkt) => assert_eq!(pkt.seller_dw_id, 202),
        other => panic!("expected C2sStallViewStall, got {other:?}"),
    }

    // Receive S2C 0x32/0x07(0x0e, 1) + S2C 0x31(room=9, price=15_000) -> opens KUiStall.
    h.send_s2c_and_wait(
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
        |s| matches!(s.buyer_stall_view().stage, BuyerStallStage::Browsing { .. }),
    );
    h.send_s2c_and_wait(&item_sync(9001, 77, ROOM_STALL_BUY, 0, 0, 15_000), |s| {
        s.buyer_stall_view().items.len() == 1
    });
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));

    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "BANNER: Shop Bob"));

    // Click Room 9 item -> opens STALL_BUY_CONFIRM_MODAL_HASH -> [BUY] emits C2S 0x45.
    click_text_button(&mut h.host, "#77", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_CONFIRM_MODAL_HASH));

    click_text_button(&mut h.host, "BUY", h.now_ms, &metrics);
    let buy_pkt = h.recv_c2s_packet();
    match buy_pkt {
        ClientPacket::StallBuy(pkt) => {
            assert_eq!(pkt.seller_dw_id, 202);
            assert_eq!(pkt.item_id, 9001);
            assert_eq!(pkt.expected_price, 15_000);
        }
        other => panic!("expected C2sStallBuy, got {other:?}"),
    }
    assert!(!screen_hashes(&h.host).contains(&STALL_BUY_CONFIRM_MODAL_HASH));

    // Remote seller closes stall (S2C 0x6d stall_state=0) -> auto-closes KUiStall & displays notice.
    h.send_s2c_and_wait(&min_sync_stall(202, 0), |s| {
        matches!(s.buyer_stall_view().stage, BuyerStallStage::Idle)
    });
    assert!(!screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));
    let texts_after = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_after.iter().any(|t| t == STALL_REMOTE_CLOSED_NOTICE));
}

#[test]
fn smart_esc_closes_stall_modal_before_panel_with_zero_spurious_packets() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero_and_partner(202, "SellerB", 50_000);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&item_sync(7001, 42, ROOM_STALL_SELL, 0, 0, 0), |s| {
        s.seller_stall_view().items.len() == 1
    });

    assert!(h.host.open_stall_manage());
    click_text_button(&mut h.host, "#42", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&STALL_PRICE_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&STALL_MANAGE_PANEL_HASH));

    // First Esc closes only STALL_PRICE_MODAL_HASH.
    press_key(&mut h.host, KeyCode::Escape, h.now_ms, &metrics);
    assert!(!screen_hashes(&h.host).contains(&STALL_PRICE_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&STALL_MANAGE_PANEL_HASH));

    // Second Esc closes STALL_MANAGE_PANEL_HASH with zero packets.
    press_key(&mut h.host, KeyCode::Escape, h.now_ms, &metrics);
    assert!(!screen_hashes(&h.host).contains(&STALL_MANAGE_PANEL_HASH));
    h.assert_no_c2s_packet();

    // Buyer side: open KUiStall + buy confirm modal, Esc closes modal then panel with zero packets.
    h.send_s2c_and_wait(&min_sync_stall(202, 1), |s| {
        s.sim.world.entity_stall_state(202) == Some(1)
    });
    h.host.inspect_stalling_entity(202).expect("inspect");
    let _ = h.recv_c2s_packet();

    h.send_s2c_and_wait(
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
        |s| matches!(s.buyer_stall_view().stage, BuyerStallStage::Browsing { .. }),
    );
    h.send_s2c_and_wait(&item_sync(9001, 77, ROOM_STALL_BUY, 0, 0, 5_000), |s| {
        s.buyer_stall_view().items.len() == 1
    });

    click_text_button(&mut h.host, "#77", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_CONFIRM_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));

    press_key(&mut h.host, KeyCode::Escape, h.now_ms, &metrics);
    assert!(!screen_hashes(&h.host).contains(&STALL_BUY_CONFIRM_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));

    press_key(&mut h.host, KeyCode::Escape, h.now_ms, &metrics);
    assert!(!screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));
    assert_eq!(
        h.host.world_session_mut().unwrap().buyer_stall_view().stage,
        BuyerStallStage::Idle
    );
    h.assert_no_c2s_packet();
}

#[test]
fn disconnected_stall_actions_show_feedback_with_zero_packets() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    assert!(host.inspect_stalling_entity(202).is_err());

    assert!(host.open_stall_manage());
    assert!(screen_hashes(&host).contains(&STALL_MANAGE_PANEL_HASH));

    click_text_button(&mut host, "SET BANNER", 100, &metrics);
    let texts = draw_texts(&host, 105, &metrics);
    assert!(texts
        .iter()
        .any(|t| t == "Disconnected: cannot send stall command"));

    click_text_button(&mut host, "OPEN STALL", 110, &metrics);
    let texts2 = draw_texts(&host, 115, &metrics);
    assert!(texts2
        .iter()
        .any(|t| t == "Disconnected: cannot send stall command"));

    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn legacy_stall_message_help_controls_and_hidden_steppers() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        return;
    };
    let economy_legacy_common::LegacyEconomyHarness {
        _rt: rt,
        mut host,
        source,
        fonts,
        mut now_ms,
        c2s_rx: _c2s_rx,
        ..
    } = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = jx2_ui::render::FontMetrics::new(&fonts);
    let (real_item_key, _) = economy_legacy_common::find_real_spr_item_key(&mut host, &source);

    const STEPPER_WIDGETS: [&str; 7] = [
        "TxtTotalPrice",
        "EditCount",
        "BtnIncrease",
        "BtnDecrease",
        "TxtCountLabel",
        "TxtTotalWeight",
        "ImgWeight",
    ];
    let assert_steppers_hidden = |host: &ScreenHost, hash: u32| {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("screen 0x{hash:08x} must be open"));
        for name in STEPPER_WIDGETS {
            let id = screen
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
            let widget = screen.tree.widget(id).expect("stepper widget");
            assert!(
                widget.flags.contains(WidgetFlags::HIDDEN),
                "{name} on 0x{hash:08x} must have WidgetFlags::HIDDEN"
            );
        }
    };

    // Seller (`KUiStallManage`, `0x6b461df4`).
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &economy_legacy_common::make_item_sync(
            6001,
            real_item_key,
            jx2_item::ROOM_STALL_SELL,
            0,
            0,
            0,
        ),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host.open_stall_manage());
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH));

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnViewMessage",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .draw_list(now_ms, &metrics)
        .texts()
        .any(|t| t.text.as_ref().contains("Stall messages: see chat log")));
    {
        let chat = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy chat panel must be open");
        let input_id = chat.tree.find("InputEdit").expect("chat InputEdit");
        assert_eq!(chat.edits().focused(), Some(input_id));
    }

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnHelp",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_HELPER_HASH));
    economy_legacy_common::press_key(&mut host, KeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_HELPER_HASH));

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnMarkPrice",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH));
    assert_steppers_hidden(&host, LEGACY_STALL_PRICE_MODAL_HASH);

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_PRICE_MODAL_HASH,
        "BtnCancel",
        &mut now_ms,
        &metrics,
    );
    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH));

    // Buyer (`KUiStall`, `0x7bc72b99`).
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &min_sync_stall(economy_legacy_common::PARTNER_DW_ID, 1),
    );
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(
            economy_legacy_common::PARTNER_DW_ID,
            "Best Gear",
        )),
    );
    now_ms += 16;
    host.tick(now_ms);
    host.inspect_stalling_entity(economy_legacy_common::PARTNER_DW_ID)
        .expect("inspect stall");
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    economy_legacy_common::feed_world_s2c(
        &mut host,
        &economy_legacy_common::make_item_sync(
            6101,
            real_item_key,
            jx2_item::ROOM_STALL_BUY,
            0,
            0,
            15_000,
        ),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_BUY_PANEL_HASH));

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_BUY_PANEL_HASH,
        "BtnLeftMessage",
        &mut now_ms,
        &metrics,
    );
    {
        let chat = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy chat panel must be open");
        let input_id = chat.tree.find("InputEdit").unwrap();
        assert_eq!(chat.edits().focused(), Some(input_id));
        assert_eq!(chat.edit_value(input_id), "/PartnerHero ");
    }

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_BUY_PANEL_HASH,
        "BtnHelp",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_HELPER_HASH));
    economy_legacy_common::press_key(
        &mut host,
        jx2_app::keycodes::KeyCode::Escape,
        &mut now_ms,
        &metrics,
    );
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_HELPER_HASH));

    economy_legacy_common::click_widget(
        &mut host,
        LEGACY_STALL_BUY_PANEL_HASH,
        "BtnBuyIn",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_BUY_CONFIRM_HASH));
    assert_steppers_hidden(&host, LEGACY_STALL_BUY_CONFIRM_HASH);
}
