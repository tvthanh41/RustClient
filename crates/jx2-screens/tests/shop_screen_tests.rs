#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;
#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;

use game_heartbeat::GameHeartbeat;
use panel_backdrop::assert_panel_backdrop;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_item::{split_copper, ROOM_BAG};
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
    C2sIdentifyItem, C2sPlayerBuyCmd, C2sRepairItem, C2sSellItem, ClientPacket, ItemGridCoord,
    ProtocolDispatcher, S2cBagSilverSync, S2cItemRemove, S2cItemSync, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::npc_dialog_panel::NPC_MSG_SEL_HASH;
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::F4_INVENTORY_HASH;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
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
const SHOP_PANEL_HASH: u32 = 0x4A58_3520;
const SHOP_BUY_MODAL_HASH: u32 = 0x4A58_3521;
const SHOP_SELL_MODAL_HASH: u32 = 0x4A58_3522;
const SHOP_REPAIR_MODAL_HASH: u32 = 0x4A58_3523;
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

fn press_escape(host: &mut ScreenHost, now_ms: u32, metrics: &FixedMetrics) {
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::KeyUp {
            code: KeyCode::Escape,
        },
        now_ms + 5,
        metrics,
    );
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

            let mut heartbeat = GameHeartbeat::new().await;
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
}

#[test]
fn shop_screen_end_to_end_over_loopback_tcp() {
    let mut h = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    // 1. S2C 0x32 sub 0x00 opens KUiShop + F4 Bag populated from ShopCatalog.
    h.send_s2c_and_wait(
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 120,
        }),
        |s| s.merchant_shop_view().is_open,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let hashes = screen_hashes(&h.host);
    assert!(hashes.contains(&SHOP_PANEL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        SHOP_PANEL_HASH,
        "MERCHANT SHOP",
    );
    assert!(hashes.contains(&F4_INVENTORY_HASH));

    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "MERCHANT SHOP"));
    assert!(texts.iter().any(|t| t.contains("Shop #0  Rate: 120%")));
    assert!(texts.iter().any(|t| t == "Bag: 5g 0s 0c"));
    assert!(texts.iter().any(|t| t == "Page 1/4"));
    // Verify goods-cell unit prices reflect price_rate=120 scaling (floor(8*120/100)=9c, floor(312*120/100)=3s 74c).
    assert!(texts.iter().any(|t| t == "0g 0s 9c"));
    assert!(texts.iter().any(|t| t == "0g 3s 74c"));

    // Exercise NEXT/PREV pagination across shop #0's 4 pages.
    click_text_button(&mut h.host, "NEXT", h.now_ms, &metrics);
    h.now_ms += 16;
    let page2_view = h
        .host
        .world_session_mut()
        .expect("world session")
        .merchant_shop_view();
    assert_eq!(page2_view.active_page, 1);
    assert_eq!(page2_view.page_items[0].buy_idx, 12);
    let page2_first_title = if page2_view.page_items[0].name.is_empty() {
        format!("Goods #{}", page2_view.page_items[0].goods_id)
    } else {
        page2_view.page_items[0].name.clone()
    };
    let page2_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(page2_texts.iter().any(|t| t == "Page 2/4"));
    assert!(page2_texts.iter().any(|t| t == &page2_first_title));

    click_text_button(&mut h.host, "PREV", h.now_ms, &metrics);
    h.now_ms += 16;
    let page1_view = h
        .host
        .world_session_mut()
        .expect("world session")
        .merchant_shop_view();
    assert_eq!(page1_view.active_page, 0);
    assert_eq!(page1_view.page_items[0].buy_idx, 0);
    let first_item = &page1_view.page_items[0];
    let first_title = if first_item.name.is_empty() {
        format!("Goods #{}", first_item.goods_id)
    } else {
        first_item.name.clone()
    };
    let page1_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(page1_texts.iter().any(|t| t == "Page 1/4"));
    assert!(page1_texts.iter().any(|t| t == "0g 0s 9c"));

    // 2. Click first shop item -> opens Buy modal; Esc closes modal while keeping KUiShop open.
    click_text_button(&mut h.host, &first_title, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        SHOP_BUY_MODAL_HASH,
        "BUY CONFIRM",
    );
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));
    assert!(screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));

    // Re-open Buy modal, increment qty to 2 & confirm -> emits C2S 0x27.
    click_text_button(&mut h.host, &first_title, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    click_text_button(&mut h.host, "+1", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Qty: 2")));

    click_text_button(&mut h.host, "CONFIRM BUY", h.now_ms, &metrics);
    let buy_pkt = h.recv_c2s_packet();
    assert_eq!(
        buy_pkt,
        ClientPacket::PlayerBuyCmd(C2sPlayerBuyCmd::for_bag(0, 2).unwrap())
    );
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    // Feed S2C 0x31 (damaged item 50/100 for Repair test) + S2C 0x32/0x02 and verify Bag + Silver update.
    let bought_item_id = 0x5555_0001;
    let mut bought_sync = S2cItemSync::new(
        bought_item_id,
        1,
        0,
        1,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    bought_sync.cur_durability = 50;
    bought_sync.max_durability = 100;
    h.send_s2c_and_wait(&ServerPacket::ItemSync(Box::new(bought_sync)), |s| {
        s.inventory()
            .and_then(|inv| inv.item(bought_item_id))
            .is_some()
    });
    h.send_s2c_and_wait(
        &ServerPacket::BagSilverSync(S2cBagSilverSync {
            new_bag_silver: 49_760,
        }),
        |s| s.merchant_shop_view().bag_silver == 49_760,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t == "Bag: 4g 97s 60c"));

    // 3. Sell mode: goods-grid clicks must not open Buy modal; Esc closes Sell modal before cancelling Sell mode.
    click_text_button(&mut h.host, "SELL", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: SELL (click Bag)")));

    click_text_button(&mut h.host, &first_title, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_SELL_MODAL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        SHOP_SELL_MODAL_HASH,
        "SELL CONFIRM",
    );

    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_SELL_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: SELL (click Bag)")));

    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_SELL_MODAL_HASH));

    click_text_button(&mut h.host, "CONFIRM SELL", h.now_ms, &metrics);
    let sell_pkt = h.recv_c2s_packet();
    assert_eq!(
        sell_pkt,
        ClientPacket::SellItem(C2sSellItem::new(bought_item_id))
    );
    assert!(!screen_hashes(&h.host).contains(&SHOP_SELL_MODAL_HASH));

    // 4. Repair mode: goods-grid clicks ignored; Esc closes Repair modal before cancelling Repair mode.
    click_text_button(&mut h.host, "REPAIR", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: REPAIR (click Bag)")));

    click_text_button(&mut h.host, &first_title, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    assert_panel_backdrop(
        &h.host,
        h.now_ms,
        &metrics,
        SHOP_REPAIR_MODAL_HASH,
        "REPAIR CONFIRM",
    );

    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: REPAIR (click Bag)")));

    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));

    click_text_button(&mut h.host, "CONFIRM REPAIR", h.now_ms, &metrics);
    let repair_pkt = h.recv_c2s_packet();
    assert_eq!(
        repair_pkt,
        ClientPacket::RepairItem(C2sRepairItem::normal(ROOM_BAG, 0, 0).unwrap())
    );
    assert!(!screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));

    // Stale PendingShopRepair.item_id check: if the item disappears before Confirm, reject without sending C2S 0x26/0x0c.
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    h.send_s2c_and_wait(
        &ServerPacket::ItemRemove(S2cItemRemove {
            item_id: bought_item_id,
        }),
        |s| {
            s.inventory()
                .and_then(|inv| inv.item(bought_item_id))
                .is_none()
        },
    );
    click_text_button(&mut h.host, "CONFIRM REPAIR", h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h.c2s_rx.try_recv().is_err());
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Item not found in shop or bag")));
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));

    // 5. SmartEsc: first Esc cancels active REPAIR mode back to BUY without closing KUiShop.
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: BUY")));

    // Second Esc closes KUiShop + F4 locally without emitting any C2S packet.
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));
    assert!(!screen_hashes(&h.host).contains(&F4_INVENTORY_HASH));
    assert!(h.c2s_rx.try_recv().is_err());

    // 6. Open shop_id=0 with Buy modal open, then receive shop_id=52 -> stale Buy modal must close.
    h.send_s2c_and_wait(
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 100,
        }),
        |s| s.merchant_shop_view().is_open && s.merchant_shop_view().shop_id == 0,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    click_text_button(&mut h.host, &first_title, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    // Opening shop 52 closes the stale modal and exposes items priced in Xu.
    h.send_s2c_and_wait(
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 52,
            price_rate: 100,
        }),
        |s| s.merchant_shop_view().is_open && s.merchant_shop_view().shop_id == 52,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    click_text_button(&mut h.host, "SELL", h.now_ms, &metrics);
    h.now_ms += 16;
    click_text_button(&mut h.host, "1 Xu", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    click_text_button(&mut h.host, "BUY", h.now_ms, &metrics);
    h.now_ms += 16;
    click_text_button(&mut h.host, "1 Xu", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));
    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(texts.iter().any(|t| t == "Unit: 1 Xu   Qty: 1"));
    assert!(texts.iter().any(|t| t == "Total: 1 Xu"));

    click_text_button(&mut h.host, "CONFIRM BUY", h.now_ms, &metrics);
    assert!(screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t == "Insufficient bag coins"));
    assert!(h.c2s_rx.try_recv().is_err());

    let coin_id = 0x5555_0002;
    let mut coin_sync =
        S2cItemSync::new(coin_id, 2, 1, 198, 1, 0, ItemGridCoord::new(ROOM_BAG, 1, 0));
    coin_sync.cur_durability = 2;
    coin_sync.max_durability = 999;
    h.send_s2c_and_wait(&ServerPacket::ItemSync(Box::new(coin_sync)), |s| {
        s.inventory().and_then(|inv| inv.item(coin_id)).is_some()
    });
    click_text_button(&mut h.host, "CONFIRM BUY", h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::PlayerBuyCmd(C2sPlayerBuyCmd::for_bag(0, 1).unwrap())
    );
    assert!(!screen_hashes(&h.host).contains(&SHOP_BUY_MODAL_HASH));

    // 7. Shop -> Storage transition (S2C 0x32/0x0e) keeps F4_INVENTORY_HASH open for KUiStoreBox.
    h.send_s2c_and_wait(
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
        |s| s.storage_panel_view().is_open && !s.merchant_shop_view().is_open,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let transition_hashes = screen_hashes(&h.host);
    assert!(!transition_hashes.contains(&SHOP_PANEL_HASH));
    assert!(transition_hashes.contains(&STORAGE_PANEL_HASH));
    assert!(transition_hashes.contains(&F4_INVENTORY_HASH));
}

#[test]
fn shop_screen_npc_say_handoff_sell_quote_and_undamaged_repair_guard() {
    let mut h = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    // 1. NPC Say dialog (KUiMsgSel) -> S2C 0x32/0x00 closes NPC dialog and opens KUiShop + F4.
    h.send_s2c_and_wait(
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0001_0001,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Welcome!|Open Shop|Leave".to_owned(),
            raw_msg_bytes: Box::default(),
        }),
        |s| s.npc_dialog_view().is_some(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h
        .host
        .world_session_mut()
        .unwrap()
        .npc_dialog_view()
        .is_some());
    assert!(screen_hashes(&h.host).contains(&NPC_MSG_SEL_HASH));

    h.send_s2c_and_wait(
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 100,
        }),
        |s| s.merchant_shop_view().is_open && s.npc_dialog_view().is_none(),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let hashes = screen_hashes(&h.host);
    assert!(!hashes.contains(&NPC_MSG_SEL_HASH));
    assert!(hashes.contains(&SHOP_PANEL_HASH));
    assert!(hashes.contains(&F4_INVENTORY_HASH));

    // 2. Sell modal displays net_copper and tax breakdown when cess_permille > 0.
    let (equip_key, equip_base) = {
        let session = h.host.world_session_mut().unwrap();
        session.set_shop_cess_permille(50);
        assert_eq!(session.merchant_shop_view().cess_permille, 50);
        (0u16..170)
            .filter_map(|shop_id| session.shop_catalog()?.shop_items(shop_id))
            .flatten()
            .find_map(|entry| {
                let key = entry.item_key();
                if key.genre != 0 {
                    return None;
                }
                let price = session.item_catalog()?.get(key)?.price()?;
                let price_u32 = u32::try_from(price).ok()?;
                (price_u32 >= 1000).then_some((key, price_u32))
            })
            .expect("catalog must contain a genre=0 item with base_price >= 1000")
    };

    let undamaged_id = 0x5555_0002;
    let mut undamaged_sync = S2cItemSync::new(
        undamaged_id,
        equip_key.genre,
        equip_key.detail,
        equip_key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    undamaged_sync.cur_durability = 100;
    undamaged_sync.max_durability = 100;
    h.send_s2c_and_wait(&ServerPacket::ItemSync(Box::new(undamaged_sync)), |s| {
        s.inventory()
            .and_then(|inv| inv.item(undamaged_id))
            .is_some()
    });
    let expected_quote =
        jx2_app::estimate_sell_price(equip_base, 0, false, false, false, 100, 100, 50);
    assert!(expected_quote.net_copper > 0);
    assert!(expected_quote.tax_copper > 0);
    let net_d = split_copper(i32::try_from(expected_quote.net_copper).unwrap());
    let tax_d = split_copper(i32::try_from(expected_quote.tax_copper).unwrap());
    let expected_receive_text = format!(
        "Receive: {}g {}s {}c (Tax: {}g {}s {}c)",
        net_d.gold, net_d.silver, net_d.copper, tax_d.gold, tax_d.silver, tax_d.copper
    );

    click_text_button(&mut h.host, "SELL", h.now_ms, &metrics);
    h.now_ms += 16;
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_SELL_MODAL_HASH));
    let sell_texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        sell_texts.iter().any(|t| t == &expected_receive_text),
        "sell modal must display exact quote '{expected_receive_text}', got {sell_texts:?}"
    );
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;

    // 3. Undamaged item (100/100) in Repair mode rejects before sending C2S 0x26.
    click_text_button(&mut h.host, "REPAIR", h.now_ms, &metrics);
    h.now_ms += 16;
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    click_text_button(&mut h.host, "CONFIRM REPAIR", h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "undamaged item must not emit C2S 0x26"
    );
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Item does not need repair")));
}

#[test]
fn shop_repair_price_estimate_identify_mode_and_help_button_over_loopback_tcp() {
    let mut h = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&player_normal_sync_packet(101, 50_000, 20_000), |s| {
        s.sim.world.local_player.is_some()
    });
    std::thread::sleep(Duration::from_millis(30));
    while h.c2s_rx.try_recv().is_ok() {}

    h.send_s2c_and_wait(
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 100,
        }),
        |s| s.merchant_shop_view().is_open && s.merchant_shop_view().price_rate == 100,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));

    let (equip_key, equip_base) = {
        let session = h.host.world_session_mut().expect("world session");
        session
            .shop_catalog()
            .into_iter()
            .flat_map(|cat| cat.shop_items(0).into_iter().flatten())
            .find_map(|entry| {
                let key = entry.item_key();
                if key.genre != 0 || matches!(key.detail, 0x6b | 0x70 | 0x71..=0x75 | 0x77..=0x79) {
                    return None;
                }
                let price = session.item_catalog()?.get(key)?.price()?;
                let price_u32 = u32::try_from(price).ok()?;
                (price_u32 >= 1000).then_some((key, price_u32))
            })
            .expect("catalog must contain a repairable genre=0 item with price >= 1000")
    };

    let equip_id = 0x5555_0010;
    let mut equip_sync = S2cItemSync::new(
        equip_id,
        equip_key.genre,
        equip_key.detail,
        equip_key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    equip_sync.cur_durability = 50;
    equip_sync.max_durability = 100;
    equip_sync.max_lingqi = 0;
    h.send_s2c_and_wait(&ServerPacket::ItemSync(Box::new(equip_sync)), |s| {
        s.inventory().and_then(|inv| inv.item(equip_id)).is_some()
    });
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    click_text_button(&mut h.host, "REPAIR", h.now_ms, &metrics);
    h.now_ms += 16;
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    let quote = jx2_app::estimate_repair_price(
        equip_key.genre,
        equip_key.detail,
        50,
        100,
        equip_base,
        0,
        0,
    );
    assert!(quote.repairable);
    let expected_cost = {
        let session = h.host.world_session().expect("world session");
        let item = session
            .inventory()
            .and_then(|inv| inv.item(equip_id))
            .expect("damaged equip in bag");
        jx2_app::estimate_item_repair_price(&item.item, session.item_catalog())
    };
    assert_eq!(expected_cost.cost_copper, quote.cost_copper);
    let d = split_copper(i32::try_from(expected_cost.cost_copper).unwrap_or(i32::MAX));
    let expected_text = format!(
        "Mode: Normal  Cost: {}g {}s {}c",
        d.gold, d.silver, d.copper
    );
    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t == &expected_text),
        "repair modal must display exact cost '{expected_text}', got {texts:?}"
    );
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));

    h.send_s2c_and_wait(
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: equip_id }),
        |s| s.inventory().and_then(|inv| inv.item(equip_id)).is_none(),
    );
    let consumable_id = 0x5555_0011;
    let consumable_sync = S2cItemSync::new(
        consumable_id,
        1,
        0,
        1,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    );
    h.send_s2c_and_wait(&ServerPacket::ItemSync(Box::new(consumable_sync)), |s| {
        s.inventory()
            .and_then(|inv| inv.item(consumable_id))
            .is_some()
    });
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t == "Mode: Normal  Cost: --"));
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(!screen_hashes(&h.host).contains(&SHOP_REPAIR_MODAL_HASH));

    click_text_button(&mut h.host, "IDENTIFY", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: IDENTIFY (click Bag)")));
    click_panel(&mut h.host, 47, 89, h.now_ms, &metrics);
    assert_eq!(
        h.recv_c2s_packet(),
        ClientPacket::IdentifyItem(C2sIdentifyItem {
            item_id: consumable_id,
        })
    );
    click_text_button(&mut h.host, "IDENTIFY", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: BUY")));

    click_text_button(&mut h.host, "IDENTIFY", h.now_ms, &metrics);
    h.now_ms += 16;
    press_escape(&mut h.host, h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));
    assert!(draw_texts(&h.host, h.now_ms, &metrics)
        .iter()
        .any(|t| t.contains("Mode: BUY")));

    click_text_button(&mut h.host, "HELP", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(screen_hashes(&h.host).contains(&SHOP_PANEL_HASH));
}
