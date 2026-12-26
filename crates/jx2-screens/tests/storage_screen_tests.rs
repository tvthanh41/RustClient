#[allow(dead_code)]
mod economy_legacy_common;

use std::cell::RefCell;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;
use panel_backdrop::{assert_panel_backdrop, assert_solid_backdrop_before};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::StoreBoxFlags;
use jx2_audio::AudioEngine;
use jx2_item::{ROOM_BAG, ROOM_STORAGE};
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
    C2sBoxOperation, C2sExchangeMoney, C2sNotifyBig, C2sNotifyEnvelope, C2sPlayerMoveItem,
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cBoxOperationSync, S2cExchangeMoney,
    S2cItemMoved, S2cItemSync, S2cOpenStoreBoxSync, S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    startup_fonts, ScreenHost, WorldBootstrap, LEGACY_STORAGE_PANEL_HASH,
    LEGACY_STORAGE_PW_ASK_HASH,
};
use jx2_screens::npc_dialog_panel::NPC_MSG_SEL_HASH;
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::F4_INVENTORY_HASH;
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const STORAGE_PANEL_HASH: u32 = 0x4A58_3515;
const STORAGE_SILVER_MODAL_HASH: u32 = 0x4A58_3516;
const STORAGE_PASSWORD_MODAL_HASH: u32 = 0x4A58_3517;
const VIEWPORT: (u32, u32) = (800, 600);
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

const HERO_NAME: &str = "hero_a";
const HERO_PLAYER_INDEX: u32 = 4;
const HERO_TOKEN: u32 = 0x1111_2222;
const HERO_MAC: [u8; 6] = [0x00, 0x0C, 0x29, 0x11, 0x22, 0x33];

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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn decode_c2s(bytes: &[u8]) -> ClientPacket {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.decode_c2s(bytes).expect("decode C2S")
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

fn find_text_color(
    host: &ScreenHost,
    exact_text: &str,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> [u8; 3] {
    let dl = host.draw_list(now_ms, metrics);
    let color = dl
        .texts()
        .find(|t| t.text.as_ref() == exact_text)
        .unwrap_or_else(|| panic!("expected text {exact_text:?} in draw_list"))
        .color;
    color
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

fn click_text_button(host: &mut ScreenHost, exact_text: &str, now_ms: u32, metrics: &FixedMetrics) {
    let (x, y) = find_text_center(host, exact_text, now_ms, metrics);
    click_panel(host, x, y, now_ms, metrics);
}

fn type_ascii_chars(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FixedMetrics) {
    for ch in text.chars() {
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
        *now_ms += 5;
    }
}

fn player_normal_sync_packet(player_id: u32, bag_silver: i32, storage_silver: i32) -> ServerPacket {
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
        storage_silver,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: HERO_NAME.to_string(),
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
    let bytes = HERO_NAME.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&HERO_PLAYER_INDEX.to_le_bytes());
    body[41..45].copy_from_slice(&HERO_TOKEN.to_le_bytes());
    body[45..51].copy_from_slice(&HERO_MAC);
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

            let role_body = build_role_list_body(&[HERO_NAME]);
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

            loop {
                tokio::select! {
                    read_res = peer_reader.read_packet() => {
                        match read_res {
                            Ok(frame) => {
                                if frame.first() == Some(&0x20) {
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

    fn send_s2c_and_wait<F>(&mut self, pkt: &ServerPacket, mut predicate: F)
    where
        F: FnMut(&jx2_app::GameSession) -> bool,
    {
        self.s2c_tx.send(encode_s2c(pkt)).expect("queue S2C frame");
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if let Some(session) = self.host.world_session_mut() {
                if predicate(session) {
                    return;
                }
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for S2C effect"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn recv_c2s_packet(&mut self) -> ClientPacket {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if let Ok(bytes) = self.c2s_rx.try_recv() {
                if bytes.first() == Some(&0x20) {
                    continue;
                }
                return decode_c2s(&bytes);
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for C2S packet"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn recv_raw_c2s(&mut self) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            self.now_ms = self.now_ms.saturating_add(16);
            self.host.tick(self.now_ms);
            if let Ok(bytes) = self.c2s_rx.try_recv() {
                if bytes.first() == Some(&0x20) {
                    continue;
                }
                return bytes;
            }
            assert!(Instant::now() < deadline, "timed out waiting for raw C2S");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn storage_screen_end_to_end_over_loopback_tcp() {
    let mut h = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    // Drain initial C2S packets (e.g. login lock-state query C2S 0x3c sub 0)
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    // Seed Bag item #8001 at (0,0) and Storage items #9001 at (0,0) (page 0) and #9002 at (0,7) (page 1)
    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            8001,
            0,
            0,
            101,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(8001)).is_some(),
    );
    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            0,
            0,
            201,
            1,
            0,
            ItemGridCoord::new(ROOM_STORAGE, 0, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(9001)).is_some(),
    );
    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9002,
            0,
            0,
            202,
            1,
            0,
            ItemGridCoord::new(ROOM_STORAGE, 0, 7),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(9002)).is_some(),
    );

    // 1. S2C 0x32 sub 0x0e opens both KUiStoreBox and F4 Bag
    h.send_s2c_and_wait(
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
        |s| s.storage_panel_view().is_open,
    );
    assert!(
        screen_hashes(&h.host).contains(&STORAGE_PANEL_HASH),
        "KUiStoreBox must open on S2C 0x32 sub 0x0e"
    );
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        STORAGE_PANEL_HASH,
        "STORAGE BOX",
    );
    assert!(
        screen_hashes(&h.host).contains(&F4_INVENTORY_HASH),
        "F4 Bag must auto-open alongside KUiStoreBox"
    );

    // 2. Page next/prev slices ROOM_STORAGE rows
    let texts_p0 = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_p0.iter().any(|t| t == "#9001"));
    assert!(!texts_p0.iter().any(|t| t == "#9002"));

    click_text_button(&mut h.host, "NEXT", h.now_ms, &metrics);
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    let texts_p1 = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_p1.iter().any(|t| t == "Page 2/2 (OPEN)"));
    assert!(texts_p1.iter().any(|t| t == "#9002"));
    assert!(!texts_p1.iter().any(|t| t == "#9001"));

    // Clicking NEXT at page 1 (unlocked_pages == 2) must be gated and stay on page 1.
    click_text_button(&mut h.host, "NEXT", h.now_ms, &metrics);
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host
            .world_session_mut()
            .expect("world session")
            .storage_panel_view()
            .active_page,
        1
    );
    let texts_p1_gated = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_p1_gated.iter().any(|t| t == "Page 2/2 (OPEN)"));
    assert!(texts_p1_gated.iter().any(|t| t == "#9002"));

    click_text_button(&mut h.host, "PREV", h.now_ms, &metrics);
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    let texts_back = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_back.iter().any(|t| t == "#9001"));

    // 3. Deposit and Withdraw silver clicks emit C2S 0x3b and render updated S2C 0x4a Gold/Silver/Copper totals
    click_text_button(&mut h.host, "DEPOSIT", h.now_ms, &metrics);
    h.now_ms += 20;
    assert!(screen_hashes(&h.host).contains(&STORAGE_SILVER_MODAL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        STORAGE_SILVER_MODAL_HASH,
        "SILVER TRANSFER",
    );

    click_text_button(&mut h.host, "+1G", h.now_ms, &metrics);
    h.now_ms += 20;
    click_text_button(&mut h.host, "CONFIRM", h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::ExchangeMoney(C2sExchangeMoney::new(ROOM_BAG, ROOM_STORAGE, 10_000))
    );

    h.send_s2c_and_wait(
        &ServerPacket::ExchangeMoney(S2cExchangeMoney::new(ROOM_BAG, ROOM_STORAGE, 10_000)),
        |s| s.storage_panel_view().storage_silver == 30_000,
    );
    let texts_after_deposit = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts_after_deposit.iter().any(|t| t == "Storage: 3g 0s 0c"),
        "expected updated storage balance after deposit, got {texts_after_deposit:?}"
    );
    assert!(
        texts_after_deposit.iter().any(|t| t == "Bag: 4g 0s 0c"),
        "expected updated bag balance after deposit, got {texts_after_deposit:?}"
    );

    click_text_button(&mut h.host, "WITHDRAW", h.now_ms, &metrics);
    h.now_ms += 20;
    assert!(screen_hashes(&h.host).contains(&STORAGE_SILVER_MODAL_HASH));

    click_text_button(&mut h.host, "+1G", h.now_ms, &metrics);
    h.now_ms += 20;
    click_text_button(&mut h.host, "CONFIRM", h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::ExchangeMoney(C2sExchangeMoney::new(ROOM_STORAGE, ROOM_BAG, 10_000))
    );

    h.send_s2c_and_wait(
        &ServerPacket::ExchangeMoney(S2cExchangeMoney::new(ROOM_STORAGE, ROOM_BAG, 10_000)),
        |s| {
            let v = s.storage_panel_view();
            v.storage_silver == 20_000 && v.bag_silver == 50_000
        },
    );
    let texts_after_withdraw = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts_after_withdraw
            .iter()
            .any(|t| t == "Storage: 2g 0s 0c"),
        "expected updated storage balance after withdraw, got {texts_after_withdraw:?}"
    );
    assert!(
        texts_after_withdraw.iter().any(|t| t == "Bag: 5g 0s 0c"),
        "expected updated bag balance after withdraw, got {texts_after_withdraw:?}"
    );

    // 4. Password modal enforces 3..=8 chars and emits 130-byte C2S 0x3c with uppercase MD5
    click_text_button(&mut h.host, "PASSWORD", h.now_ms, &metrics);
    h.now_ms += 20;
    assert!(screen_hashes(&h.host).contains(&STORAGE_PASSWORD_MODAL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        STORAGE_PASSWORD_MODAL_HASH,
        "STORAGE SECURITY",
    );

    // Focus InputPassword at (230 + 110 + 20, 120 + 36 + 10) = (360, 166)
    click_panel(&mut h.host, 360, 166, h.now_ms, &metrics);
    h.now_ms += 20;
    type_ascii_chars(&mut h.host, "ab", &mut h.now_ms, &metrics);
    let password_modal = h.host.shell().screens().last().unwrap();
    let password = password_modal.tree.find("InputPassword").unwrap();
    let draw = h.host.draw_list(h.now_ms, &metrics);
    let password_text_index = draw.items.iter().position(|item| matches!(
        item, jx2_ui::DrawItem::Text(text) if text.widget == password && !text.text.is_empty()
            && password_modal.tree.widget(password).unwrap().absolute.intersect(&text.rect) == text.rect
    )).expect("password field text");
    for name in ["InputPassword", "InputNewPassword"] {
        let id = password_modal.tree.find(name).unwrap();
        assert_solid_backdrop_before(
            &draw,
            password_modal.tree.widget(id).unwrap(),
            password_text_index,
        );
    }
    click_text_button(&mut h.host, "SET PW", h.now_ms, &metrics);
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    let pw_err_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        pw_err_texts.iter().any(|t| t.contains("3..=8")),
        "expected 3..=8 validation error, got {pw_err_texts:?}"
    );
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "invalid password length must not emit C2S 0x3c"
    );

    // Append 4 chars -> "abaaaa" (6 chars, valid)
    click_panel(&mut h.host, 360, 166, h.now_ms, &metrics);
    h.now_ms += 20;
    type_ascii_chars(&mut h.host, "aaaa", &mut h.now_ms, &metrics);
    click_text_button(&mut h.host, "SET PW", h.now_ms, &metrics);
    let raw_box = h.recv_raw_c2s();
    assert_eq!(raw_box.len(), 130);
    let md5_hex = std::str::from_utf8(&raw_box[2..34]).expect("ascii md5 hex");
    assert!(md5_hex
        .bytes()
        .all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')));
    assert_eq!(
        decode_c2s(&raw_box),
        ClientPacket::BoxOperation(Box::new(
            C2sBoxOperation::set_password("abaaaa").expect("valid password")
        ))
    );

    h.send_s2c_and_wait(
        &ServerPacket::BoxOperationSync(S2cBoxOperationSync {
            op_code: 1,
            box_state: 0x000A,
            result_code: 0,
        }),
        |s| s.storage_panel_view().has_password(),
    );
    let texts_after_pw = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts_after_pw.iter().any(|t| t == "Storage password set."));

    // 5. First Esc closes active modal only
    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&STORAGE_PASSWORD_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&STORAGE_PANEL_HASH));

    // 6. Empty bag cell clears selection; WindowFocusChanged(false) clears pending drag;
    //    drag F4 Bag item #8001 at (0,0) -> KUiStoreBox cell (1,0) emits C2S 0x25 and clears selection
    let storage_cell = find_text_center(&h.host, "#9001", h.now_ms, &metrics);
    let empty_storage_cell = (300.0, storage_cell.1 as f32);
    let empty_storage_physical = (300.0, f64::from(storage_cell.1));
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 10;
    assert_eq!(
        find_text_color(&h.host, "STORE SELECTED", h.now_ms, &metrics),
        [242, 242, 246]
    );
    click_panel(&mut h.host, 70, 89, h.now_ms, &metrics);
    h.now_ms += 10;
    assert_eq!(
        find_text_color(&h.host, "STORE SELECTED", h.now_ms, &metrics),
        [128, 132, 140],
        "clicking an empty F4 Bag cell must clear selected_bag_item"
    );

    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (47.0, 89.0),
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::WindowFocusChanged(false),
        h.now_ms + 5,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseMove {
            logical: empty_storage_cell,
            physical: empty_storage_physical,
        },
        h.now_ms + 10,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: empty_storage_cell,
        },
        h.now_ms + 15,
        &metrics,
    );
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "WindowFocusChanged(false) must cancel pending storage drag"
    );
    h.now_ms += 20;

    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (47.0, 89.0),
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseMove {
            logical: empty_storage_cell,
            physical: empty_storage_physical,
        },
        h.now_ms + 10,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: empty_storage_cell,
        },
        h.now_ms + 20,
        &metrics,
    );
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::PlayerMoveItem(C2sPlayerMoveItem {
            from: ItemGridCoord::new(ROOM_BAG, 0, 0),
            to: ItemGridCoord::new(ROOM_STORAGE, 1, 0),
        })
    );
    assert_eq!(
        find_text_color(&h.host, "STORE SELECTED", h.now_ms + 20, &metrics),
        [128, 132, 140],
        "successful drag-drop must clear selected_bag_item"
    );

    // 6b. Disconnected guard prevents TakeSelectedStorageItem and surfaces StorageError::Disconnected
    h.host.disconnect_active_sessions();
    click_panel(
        &mut h.host,
        storage_cell.0,
        storage_cell.1,
        h.now_ms + 25,
        &metrics,
    );
    click_text_button(&mut h.host, "TAKE SELECTED", h.now_ms + 30, &metrics);
    h.now_ms += 40;
    let disconnected_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        disconnected_texts
            .iter()
            .any(|t| t == "Disconnected: cannot send storage command"),
        "expected disconnected status banner, got {disconnected_texts:?}"
    );
    assert!(h.c2s_rx.try_recv().is_err());

    // 7. Esc closes topmost KUiStoreBox locally with no C2S packet, then next Esc closes F4 Bag
    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms + 30,
        &metrics,
    );
    h.now_ms += 40;
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&STORAGE_PANEL_HASH));
    assert!(screen_hashes(&h.host).contains(&F4_INVENTORY_HASH));

    let _ = h.host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms + 10,
        &metrics,
    );
    h.now_ms += 20;
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&F4_INVENTORY_HASH));
    std::thread::sleep(Duration::from_millis(30));
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "closing KUiStoreBox via Esc must not emit any C2S packet"
    );
}

#[test]
fn npc_say_handoff_and_store_box_flags_gate_silver_withdrawal() {
    let mut h = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    // 1. NPC Say -> C2S 0x55/0x01 -> S2C 0x32/0x0e closes KUiMsgSel and opens KUiStoreBox + F4.
    h.send_s2c_and_wait(
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Warehouse|Open box|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
        |s| s.npc_dialog_view().is_some(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(screen_hashes(&h.host).contains(&NPC_MSG_SEL_HASH));

    click_text_button(&mut h.host, "Open box", h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
            0,
            0x0001_0001
        )))
    );

    // Re-seed Say dialog so we also verify S2C 0x32/0x0e itself closes KUiMsgSel on arrival.
    h.send_s2c_and_wait(
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Warehouse|Open box|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
        |s| s.npc_dialog_view().is_some(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(screen_hashes(&h.host).contains(&NPC_MSG_SEL_HASH));

    let all_bits = StoreBoxFlags::BOX_LOCKED
        | StoreBoxFlags::EQUIP_LOCKED
        | StoreBoxFlags::PASSWORD_SET
        | StoreBoxFlags::PASSWORD_PENDING
        | StoreBoxFlags::GOLD_LOCKED
        | StoreBoxFlags::LOCK_L2
        | StoreBoxFlags::LOCK_L3;
    h.send_s2c_and_wait(
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync {
            box_state: all_bits,
        }),
        |s| s.storage_panel_view().is_open && s.npc_dialog_view().is_none(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let hashes = screen_hashes(&h.host);
    assert!(!hashes.contains(&NPC_MSG_SEL_HASH));
    assert!(hashes.contains(&STORAGE_PANEL_HASH));
    assert!(hashes.contains(&F4_INVENTORY_HASH));

    let open_flags = h
        .host
        .world_session_mut()
        .unwrap()
        .storage_panel_view()
        .flags;
    assert_eq!(open_flags.bits(), all_bits);
    assert!(open_flags.is_box_locked());
    assert!(open_flags.is_equip_locked());
    assert!(open_flags.is_password_set());
    assert!(open_flags.is_password_pending());
    assert!(open_flags.is_gold_locked());
    assert!(open_flags.is_lock_l2());
    assert!(open_flags.is_lock_l3());

    let all_dl = h.host.draw_list(h.now_ms, &metrics);
    let flags_cmd = all_dl
        .texts()
        .find(|t| t.text.as_ref() == "Locked, Gold Locked, Equip Locked, Password Reset Pending")
        .expect("expected all StoreBoxFlags status labels in KUiStoreBox");
    let close_cmd = all_dl
        .texts()
        .find(|t| t.text.as_ref() == "X")
        .expect("expected Close button X in KUiStoreBox");
    assert!(
        flags_cmd.rect.x + flags_cmd.rect.width <= close_cmd.rect.x - 6,
        "flags status rect {:?} must stay left of Close button X rect {:?}",
        flags_cmd.rect,
        close_cmd.rect
    );

    // 2. GOLD_LOCKED | PASSWORD_SET (0x0014) labels UNLOCK/(LOCKED), disables WITHDRAW,
    //    and allows C2S 0x3c unlock without mislabeling PASSWORD_PENDING (0x0008).
    h.send_s2c_and_wait(
        &ServerPacket::BoxOperationSync(S2cBoxOperationSync {
            op_code: 4,
            box_state: StoreBoxFlags::GOLD_LOCKED | StoreBoxFlags::PASSWORD_SET,
            result_code: 0,
        }),
        |s| {
            let v = s.storage_panel_view();
            v.flags.is_gold_locked()
                && !v.flags.is_box_locked()
                && !v.flags.is_password_pending()
                && v.has_password()
                && v.is_locked()
        },
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let gold_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        gold_texts.iter().any(|t| t == "Gold Locked"),
        "expected Gold Locked status without Password Reset Pending, got {gold_texts:?}"
    );
    assert!(
        gold_texts.iter().any(|t| t == "Page 1/2 (LOCKED)"),
        "expected (LOCKED) page tag for GOLD_LOCKED, got {gold_texts:?}"
    );
    assert!(
        gold_texts.iter().any(|t| t == "UNLOCK"),
        "expected UNLOCK button label for GOLD_LOCKED, got {gold_texts:?}"
    );
    assert_eq!(
        find_text_color(&h.host, "WITHDRAW", h.now_ms, &metrics),
        [128, 132, 140],
        "WITHDRAW button must be disabled when GOLD_LOCKED"
    );

    click_text_button(&mut h.host, "WITHDRAW", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&STORAGE_SILVER_MODAL_HASH));

    click_text_button(&mut h.host, "PASSWORD", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&STORAGE_PASSWORD_MODAL_HASH));
    click_panel(&mut h.host, 360, 166, h.now_ms, &metrics);
    h.now_ms += 16;
    type_ascii_chars(&mut h.host, "abc123", &mut h.now_ms, &metrics);
    click_text_button(&mut h.host, "UNLOCK BOX", h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::BoxOperation(Box::new(
            C2sBoxOperation::unlock("abc123", 3).expect("valid unlock")
        ))
    );

    // 3. Clearing GOLD_LOCKED via S2C 0x4b re-enables WITHDRAW button.
    h.send_s2c_and_wait(
        &ServerPacket::BoxOperationSync(S2cBoxOperationSync {
            op_code: 5,
            box_state: StoreBoxFlags::PASSWORD_SET,
            result_code: 0,
        }),
        |s| !s.storage_panel_view().flags.is_gold_locked(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        find_text_color(&h.host, "WITHDRAW", h.now_ms, &metrics),
        [242, 242, 246],
        "WITHDRAW button must re-enable after GOLD_LOCKED clears"
    );
}

#[test]
fn legacy_store_box_renders_flags_status_and_unlocks_gold_lock() {
    let Some(data_dir) = economy_legacy_common::legacy_data_dir() else {
        return;
    };
    let mut h = economy_legacy_common::enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    economy_legacy_common::feed_world_s2c(
        &mut h.host,
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync {
            box_state: StoreBoxFlags::GOLD_LOCKED | StoreBoxFlags::PASSWORD_SET,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let legacy_screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_STORAGE_PANEL_HASH)
        .expect("LEGACY_STORAGE_PANEL_HASH must open");
    assert!(
        legacy_screen.tree.find("TxtLock").is_none(),
        "production 0xd869935d skin omits TxtLock"
    );

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let legacy_texts: Vec<String> = dl.texts().map(|t| t.text.to_string()).collect();
    assert!(
        legacy_texts.iter().any(|t| t == "Gold Locked"),
        "legacy KUiStoreBox overlay must draw StoreBoxFlags status when TxtLock is absent, got {legacy_texts:?}"
    );

    // Clicking BtnLock with GOLD_LOCKED | PASSWORD_SET opens LEGACY_STORAGE_PW_ASK_HASH
    // and Confirm must emit C2S 0x3c OP_UNLOCK (SubmitUnlock), not SubmitLock.
    economy_legacy_common::click_widget(
        &mut h.host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnLock",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STORAGE_PW_ASK_HASH),
        "BtnLock must open LEGACY_STORAGE_PW_ASK_HASH when PASSWORD_SET is active"
    );

    economy_legacy_common::click_widget(
        &mut h.host,
        LEGACY_STORAGE_PW_ASK_HASH,
        "Password",
        &mut h.now_ms,
        &metrics,
    );
    type_text(&mut h.host, "123123", h.now_ms, &metrics);
    h.now_ms += 16;
    economy_legacy_common::click_widget(
        &mut h.host,
        LEGACY_STORAGE_PW_ASK_HASH,
        "Confirm",
        &mut h.now_ms,
        &metrics,
    );
    let pkt = economy_legacy_common::wait_for_c2s(
        &mut h.host,
        &h.c2s_rx,
        &mut h.now_ms,
        |p| matches!(p, ClientPacket::BoxOperation(op) if op.op_code != C2sBoxOperation::OP_QUERY),
    );
    assert_eq!(
        pkt,
        Some(ClientPacket::BoxOperation(Box::new(
            C2sBoxOperation::unlock("123123", 3).expect("valid unlock")
        )))
    );
}

struct AudioTempDir(PathBuf);

impl AudioTempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_storage_audio_{tag}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }
}

impl Drop for AudioTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tiny_storage_wav(sample_rate: u32, num_samples: u32) -> Vec<u8> {
    let data_size = num_samples * 2;
    let riff_size = 36 + data_size;
    let mut wav = Vec::with_capacity((44 + data_size) as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.resize((44 + data_size) as usize, 0);
    wav
}

fn setup_storage_audio_fixture(
    tag: &str,
) -> (
    AudioTempDir,
    Arc<VirtualFileSystem>,
    Rc<RefCell<AudioEngine>>,
) {
    let tmp = AudioTempDir::new(tag);
    let sfx_wav = tiny_storage_wav(48_000, 8);
    let pak_path = tmp.0.join("storage_audio.pak");
    let mut entries = vec![
        (
            hash_bytes(b"\\settings\\sound_list.txt"),
            b"[Ui]\n1=\\Sound\\sound_i014.wav\n2=\\Sound\\sound_i002.wav\n3=\\Sound\\sound_i012.wav\n\n[Game]\n11=\\Sound\\sound_i023.wav\n12=\\Sound\\sound_i024.wav\n"
                .to_vec(),
        ),
        (hash_bytes(b"\\Sound\\sound_i014.wav"), sfx_wav.clone()),
        (hash_bytes(b"\\Sound\\sound_i002.wav"), sfx_wav.clone()),
        (hash_bytes(b"\\Sound\\sound_i012.wav"), sfx_wav.clone()),
        (hash_bytes(b"\\Sound\\sound_i023.wav"), sfx_wav.clone()),
        (hash_bytes(b"\\Sound\\sound_i024.wav"), sfx_wav),
    ];
    entries.sort_by_key(|(hash, _)| *hash);
    let data_offset = 32u32;
    let mut data_buf = Vec::new();
    let mut index_entries = Vec::with_capacity(entries.len());
    for (hash, payload) in entries {
        let offset = data_offset + data_buf.len() as u32;
        let len = payload.len() as u32;
        data_buf.extend_from_slice(&payload);
        index_entries.push((hash, offset, len));
    }
    let index_offset = data_offset + data_buf.len() as u32;
    let mut pak = Vec::with_capacity(index_offset as usize + index_entries.len() * 16);
    pak.extend_from_slice(b"PACK");
    pak.extend_from_slice(&(index_entries.len() as u32).to_le_bytes());
    pak.extend_from_slice(&index_offset.to_le_bytes());
    pak.extend_from_slice(&data_offset.to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.resize(32, 0);
    pak.extend_from_slice(&data_buf);
    for (hash, offset, len) in index_entries {
        pak.extend_from_slice(&hash.to_le_bytes());
        pak.extend_from_slice(&offset.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
    }
    fs::write(&pak_path, pak).expect("write storage_audio.pak");

    let mut vfs = VirtualFileSystem::new(&tmp.0, FindFileMode::PakFirst);
    vfs.load_package(&pak_path).expect("load storage_audio.pak");
    let vfs = Arc::new(vfs);
    let engine = AudioEngine::mock(Arc::clone(&vfs))
        .expect("mock audio engine")
        .with_config_root(&tmp.0)
        .expect("audio config root");
    (tmp, vfs, Rc::new(RefCell::new(engine)))
}

fn drag_between(
    host: &mut ScreenHost,
    from: (f32, f32),
    to: (f32, f32),
    now_ms: &mut u32,
    metrics: &FixedMetrics,
) {
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: from,
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: to,
            physical: (f64::from(to.0), f64::from(to.1)),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: to,
        },
        *now_ms,
        metrics,
    );
}

fn drain_audio_voices(host: &mut ScreenHost, audio: &Rc<RefCell<AudioEngine>>, now_ms: &mut u32) {
    for _ in 0..64 {
        *now_ms += 16;
        host.tick(*now_ms);
    }
    assert_eq!(audio.borrow().sfx().active_voices(), 0);
}

#[test]
fn storage_drag_sfx_gates_on_move_success() {
    let (_tmp, audio_vfs, audio) = setup_storage_audio_fixture("drag_gate");
    let mut h = ConnectedWorldHarness::spawn();
    h.host.set_audio_engine(Rc::clone(&audio), Some(&audio_vfs));
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            8001,
            0,
            0,
            101,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(8001)).is_some(),
    );
    h.send_s2c_and_wait(
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9001,
            0,
            0,
            201,
            1,
            0,
            ItemGridCoord::new(ROOM_STORAGE, 0, 0),
        ))),
        |s| s.inventory().and_then(|inv| inv.item(9001)).is_some(),
    );
    h.send_s2c_and_wait(
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
        |s| s.storage_panel_view().is_open,
    );
    drain_audio_voices(&mut h.host, &audio, &mut h.now_ms);

    let bag_cell_0_0 = (47.0f32, 89.0f32);
    let bag_cell_1_0 = (70.0f32, 89.0f32);
    let storage_cell_0_0 = {
        let (x, y) = find_text_center(&h.host, "#9001", h.now_ms, &metrics);
        (x as f32, y as f32)
    };
    let storage_cell_1_0 = (300.0f32, storage_cell_0_0.1);

    // 1. Successful Bag -> empty Storage cell triggers [Ui] 3 SFX.
    drag_between(
        &mut h.host,
        bag_cell_0_0,
        storage_cell_1_0,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i012.wav"),
        "successful Bag -> Storage drag must play [Ui] 3 SFX"
    );
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::PlayerMoveItem(C2sPlayerMoveItem {
            from: ItemGridCoord::new(ROOM_BAG, 0, 0),
            to: ItemGridCoord::new(ROOM_STORAGE, 1, 0),
        })
    );
    drain_audio_voices(&mut h.host, &audio, &mut h.now_ms);

    // 2. While pending_move is still in flight (connected), a second drag fails with
    //    StorageError::InvalidMove and must NOT trigger [Ui] 3 SFX.
    drag_between(
        &mut h.host,
        storage_cell_0_0,
        bag_cell_1_0,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i012.wav"),
        "failed drag while move is pending must not play [Ui] 3 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 0);
    assert!(h.c2s_rx.try_recv().is_err());

    h.send_s2c_and_wait(
        &ServerPacket::ItemMoved(S2cItemMoved {
            item_id: 8001,
            coord: ItemGridCoord::new(ROOM_STORAGE, 1, 0),
        }),
        |s| {
            s.inventory()
                .and_then(|inv| inv.item(8001))
                .is_some_and(|p| p.location.room == ROOM_STORAGE && p.location.x == 1)
        },
    );
    drain_audio_voices(&mut h.host, &audio, &mut h.now_ms);

    // 3. Successful Storage -> empty Bag cell triggers [Ui] 3 SFX.
    drag_between(
        &mut h.host,
        storage_cell_0_0,
        bag_cell_1_0,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i012.wav"),
        "successful Storage -> Bag drag must play [Ui] 3 SFX"
    );
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::PlayerMoveItem(C2sPlayerMoveItem {
            from: ItemGridCoord::new(ROOM_STORAGE, 0, 0),
            to: ItemGridCoord::new(ROOM_BAG, 1, 0),
        })
    );
    h.send_s2c_and_wait(
        &ServerPacket::ItemMoved(S2cItemMoved {
            item_id: 9001,
            coord: ItemGridCoord::new(ROOM_BAG, 1, 0),
        }),
        |s| {
            s.inventory()
                .and_then(|inv| inv.item(9001))
                .is_some_and(|p| p.location.room == ROOM_BAG && p.location.x == 1)
        },
    );
    drain_audio_voices(&mut h.host, &audio, &mut h.now_ms);

    // 4. Disconnected drags in both directions (Bag -> Storage and Storage -> Bag) must NOT play [Ui] 3 SFX.
    h.host.disconnect_active_sessions();
    drag_between(
        &mut h.host,
        bag_cell_1_0,
        storage_cell_0_0,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i012.wav"),
        "disconnected Bag -> Storage drag must not play [Ui] 3 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 0);

    drag_between(
        &mut h.host,
        storage_cell_1_0,
        bag_cell_0_0,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !audio.borrow_mut().is_sfx_playing("\\Sound\\sound_i012.wav"),
        "disconnected Storage -> Bag drag must not play [Ui] 3 SFX"
    );
    assert_eq!(audio.borrow().sfx().active_voices(), 0);
}
