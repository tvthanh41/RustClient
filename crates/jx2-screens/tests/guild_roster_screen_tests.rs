#[allow(dead_code)]
mod economy_legacy_common;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, legacy_data_dir, wait_for_c2s, LOCAL_DW_ID,
};
use jx2_app::input::{InputEvent, MouseButton};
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
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNewTongHandler, ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    startup_fonts, ScreenHost, WorldBootstrap, LEGACY_CHAT_PANEL_HASH, LEGACY_GUILD_PANEL_HASH,
};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_social::GuildPanelView;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::WidgetFlags;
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
const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const GUILD_PANEL_HASH: u32 = 0x4A58_350E;
const CHAT_INPUT_NAME: &str = "ChatInputEdit";
const VIEWPORT: (u32, u32) = (800, 600);
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;

const HERO_A_NAME: &str = "hero_a";
const HERO_A_PLAYER_INDEX: u32 = 4;
const HERO_A_TOKEN: u32 = 0x1111_2222;
const HERO_A_MAC: [u8; 6] = [0x00, 0x0C, 0x29, 0x11, 0x22, 0x33];

const ONLINE_COLOR: [u8; 3] = [246, 246, 246];
const OFFLINE_COLOR: [u8; 3] = [140, 140, 140];
const COOLDOWN_HINT: &str = "Không thể làm mới nhiều lần, xin đợi 1 phút!";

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
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn write_fixed_cstr(buf: &mut Vec<u8>, s: &str, len: usize) {
    let mut slot = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    slot[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf.extend_from_slice(&slot);
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn player_normal_sync_packet(player_id: u32, name: &str) -> ServerPacket {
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
        state_flags: 0x0001,
        bag_silver: 0,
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

fn raw_s2c_0x65(
    npc_id: u32,
    tong_figure: u32,
    tong_name_id: u32,
    tong_flag: u8,
    tong_name: &str,
    tong_title: &str,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(78);
    buf.push(0x65);
    buf.extend_from_slice(&npc_id.to_le_bytes());
    buf.extend_from_slice(&tong_figure.to_le_bytes());
    buf.extend_from_slice(&tong_name_id.to_le_bytes());
    buf.push(tong_flag);
    write_fixed_cstr(&mut buf, tong_name, 32);
    write_fixed_cstr(&mut buf, tong_title, 32);
    assert_eq!(buf.len(), 78);
    buf
}

fn raw_s2c_0x62(sub_cmd: u8, body: &[u8]) -> Vec<u8> {
    let total_len = 6 + body.len();
    let w_len = (total_len - 1) as u32;
    let mut buf = Vec::with_capacity(total_len);
    buf.push(0x62);
    buf.extend_from_slice(&w_len.to_le_bytes());
    buf.push(sub_cmd);
    buf.extend_from_slice(body);
    buf
}

struct BaseInfoFixture<'a> {
    tong_name: &'a str,
    duty_title: &'a str,
    population: u32,
    tong_flag: u8,
    tong_figure: u32,
    tong_level: u32,
    cash: u32,
    personal_liveness: u32,
}

fn raw_s2c_0x62_base_info(info: BaseInfoFixture<'_>) -> Vec<u8> {
    let mut body = Vec::with_capacity(101);
    write_fixed_cstr(&mut body, info.tong_name, 32);
    write_fixed_cstr(&mut body, info.duty_title, 32);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&info.population.to_le_bytes());
    body.push(info.tong_flag);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&info.tong_figure.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&info.tong_level.to_le_bytes());
    body.extend_from_slice(&info.cash.to_le_bytes());
    body.extend_from_slice(&info.personal_liveness.to_le_bytes());
    let frame = raw_s2c_0x62(0x28, &body);
    assert_eq!(frame.len(), 107);
    frame
}

fn raw_s2c_0x62_member_list(
    rank_kind: u8,
    entries: &[(&str, &str, u8, bool, u8, u32, u32)],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(12 + entries.len() * 95);
    body.push(rank_kind);
    body.extend_from_slice(&[0u8; 3]);
    body.extend_from_slice(&[0u8; 6]);
    body.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for &(name, title, sex_or_route, online, level, weekly_liveness, contribution) in entries {
        write_fixed_cstr(&mut body, name, 32);
        write_fixed_cstr(&mut body, title, 32);
        body.push(sex_or_route);
        body.push(u8::from(online));
        body.push(level);
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&weekly_liveness.to_le_bytes());
        body.extend_from_slice(&contribution.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&[0u8; 8]);
        body.extend_from_slice(&0u32.to_le_bytes());
    }
    raw_s2c_0x62(0x05, &body)
}

fn raw_s2c_0x62_rule_text(rule: &str) -> Vec<u8> {
    let text = rule.as_bytes();
    let len_plus_5 = (text.len() + 5) as u16;
    let mut body = Vec::with_capacity(7 + text.len());
    body.extend_from_slice(&len_plus_5.to_le_bytes());
    body.extend_from_slice(&[0u8; 5]);
    body.extend_from_slice(text);
    raw_s2c_0x62(0x06, &body)
}

fn raw_s2c_0x62_notice_text(notice: &str) -> Vec<u8> {
    let text = notice.as_bytes();
    let mut body = Vec::with_capacity(13 + text.len());
    body.extend_from_slice(&[0u8; 7]);
    if text.is_empty() {
        body.push(0);
    } else {
        body.push(1);
        body.extend_from_slice(&[0u8; 4]);
        body.push(text.len() as u8);
        body.extend_from_slice(text);
    }
    raw_s2c_0x62(0x07, &body)
}

fn raw_s2c_0x62_all_events(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut body = Vec::with_capacity(5_204);
    body.extend_from_slice(&(entries.len().min(20) as u32).to_le_bytes());
    for i in 0..20 {
        if let Some(&(ts, msg)) = entries.get(i) {
            body.extend_from_slice(&ts.to_le_bytes());
            write_fixed_cstr(&mut body, msg, 256);
        } else {
            body.extend_from_slice(&[0u8; 260]);
        }
    }
    let frame = raw_s2c_0x62(0x34, &body);
    assert_eq!(frame.len(), 5_210);
    frame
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

fn chat_edit_value(host: &ScreenHost, screen_hash: u32, widget_name: &str) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)?;
    let id = screen.tree.find(widget_name)?;
    Some(screen.edit_value(id))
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
            .expect("tokio runtime");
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

            loop {
                tokio::select! {
                    read_res = peer_reader.read_packet() => {
                        match read_res {
                            Ok(frame) => {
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

        let mut harness = Self {
            _rt: rt,
            host,
            s2c_tx,
            c2s_rx,
            now_ms,
        };
        harness.send_s2c_raw_and_wait(encode_s2c(&ServerPacket::SyncEnd), |session| {
            session.sync_end_received()
        });
        harness.now_ms = harness.now_ms.saturating_add(16);
        harness.host.tick(harness.now_ms);
        for _ in 0..39 {
            let _ = harness.pump_one_outbound();
        }
        harness.send_s2c_raw_and_wait(
            encode_s2c(&player_normal_sync_packet(1001, HERO_A_NAME)),
            |session| session.sim.world.local_player.is_some(),
        );
        let init_sync = harness.pump_one_outbound();
        assert_eq!(&init_sync[..2], &[0x3c, 0x00]);
        harness
    }

    fn send_s2c_raw_and_wait(&mut self, raw: Vec<u8>, predicate: impl Fn(&GameSession) -> bool) {
        self.s2c_tx.send(raw).expect("send fake S2C");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.host.tick(self.now_ms);
            self.now_ms += 16;
            if let Some(session) = self.host.world_session_mut() {
                if predicate(session) {
                    return;
                }
            }
            assert!(Instant::now() < deadline, "timed out waiting for S2C state");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn pump_one_outbound(&mut self) -> Vec<u8> {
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

    fn pump_n_outbound(&mut self, count: usize) -> Vec<Vec<u8>> {
        (0..count).map(|_| self.pump_one_outbound()).collect()
    }

    fn assert_no_outbound(&mut self) {
        for _ in 0..8 {
            self.host.tick(self.now_ms);
            self.now_ms += 16;
            while let Ok(frame) = self.c2s_rx.try_recv() {
                assert_eq!(
                    frame.first(),
                    Some(&0x20),
                    "expected zero outbound C2S packets"
                );
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn decode_c2s_tong(raw: &[u8]) -> C2sNewTongHandler {
    let mut dispatcher = ProtocolDispatcher::new();
    match dispatcher.decode_c2s(raw).expect("decode C2S") {
        ClientPacket::NewTongHandler(pkt) => pkt,
        other => panic!("expected NewTongHandler, got {other:?}"),
    }
}

#[test]
fn open_guild_panel_and_sync_emits_initial_batch_once_and_resets_after_leave() {
    let mut harness = ConnectedWorldHarness::spawn();
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "Leader"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );

    assert!(harness.host.open_guild_panel_and_sync());
    assert!(harness
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == GUILD_PANEL_HASH));

    let batch: Vec<C2sNewTongHandler> = harness
        .pump_n_outbound(10)
        .iter()
        .map(|raw| decode_c2s_tong(raw))
        .collect();
    assert_eq!(batch[0], C2sNewTongHandler::RefreshBaseInfo);
    for rank_kind in 1..=6u8 {
        assert_eq!(
            batch[usize::from(rank_kind)],
            C2sNewTongHandler::QueryMemberList {
                rank_kind,
                start_index: 0,
                count: 30,
            }
        );
    }
    assert_eq!(batch[7], C2sNewTongHandler::QueryRule);
    assert_eq!(batch[8], C2sNewTongHandler::QueryNotice);
    assert_eq!(batch[9], C2sNewTongHandler::QueryAllEvents);
    harness.assert_no_outbound();

    // Closing and reopening while still in the same guild must NOT re-emit the 10-packet batch.
    assert!(harness.host.toggle_guild_panel());
    assert!(harness.host.open_guild_panel_and_sync());
    harness.assert_no_outbound();

    // Leaving the guild and joining a new one resets initial_sync_sent so opening via Alt+T syncs again.
    let metrics = FixedMetrics { per_char: 8 };
    harness.send_s2c_raw_and_wait(raw_s2c_0x62(0x0c, &[]), |session| {
        matches!(session.guild_view(), GuildPanelView::NotInGuild { .. })
    });
    assert!(harness.host.toggle_guild_panel()); // close panel
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 2, 0x1122_3344, 1, "NewGuild", "Member"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::AltLeft),
        ElementState::Pressed,
        false,
        None,
        harness.now_ms + 10,
        &metrics,
    );
    let alt_t_res = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyT),
        ElementState::Pressed,
        false,
        None,
        harness.now_ms + 15,
        &metrics,
    );
    let _ = harness.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::AltLeft),
        ElementState::Released,
        false,
        None,
        harness.now_ms + 20,
        &metrics,
    );
    assert_eq!(alt_t_res.opened, Some(GUILD_PANEL_HASH));
    let second_batch = harness.pump_n_outbound(10);
    assert_eq!(
        decode_c2s_tong(&second_batch[0]),
        C2sNewTongHandler::RefreshBaseInfo
    );
    assert_eq!(
        decode_c2s_tong(&second_batch[9]),
        C2sNewTongHandler::QueryAllEvents
    );
    harness.assert_no_outbound();
}

#[test]
fn synthetic_overview_members_events_tabs_and_refresh_cooldown_work_end_to_end() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "BangChu"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x62_base_info(BaseInfoFixture {
            tong_name: "AzureGuild",
            duty_title: "BangChu",
            population: 42,
            tong_flag: 2,
            tong_figure: 4,
            tong_level: 7,
            cash: 888_000,
            personal_liveness: 1234,
        }),
        |session| {
            matches!(
                session.guild_view(),
                GuildPanelView::MemberSummary {
                    cash: Some(888_000),
                    personal_liveness: Some(1234),
                    ..
                }
            )
        },
    );
    harness.send_s2c_raw_and_wait(raw_s2c_0x62_rule_text("No PK inside guild"), |session| {
        matches!(
            session.guild_view(),
            GuildPanelView::MemberSummary { ref rule_text, .. } if rule_text == "No PK inside guild"
        )
    });
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x62_notice_text("Boss raid at 20:00"),
        |session| matches!(
            session.guild_view(),
            GuildPanelView::MemberSummary { ref notice_text, .. } if notice_text == "Boss raid at 20:00"
        ),
    );
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x62_member_list(
            5,
            &[
                ("Charlie", "Scout", 1, true, 75, 200, 500),
                ("Alice", "Elder", 2, true, 90, 400, 1200),
                ("Bob", "Guard", 3, false, 99, 100, 2500),
            ],
        ),
        |session| {
            matches!(
                session.guild_view(),
                GuildPanelView::MemberSummary { ref members, .. } if members.len() == 3
            )
        },
    );

    let event_msgs: Vec<String> = (1..=20).map(|i| format!("GuildEvent#{i:02}")).collect();
    let event_refs: Vec<(u32, &str)> = event_msgs
        .iter()
        .enumerate()
        .map(|(i, s)| (1000 + i as u32, s.as_str()))
        .collect();
    harness.send_s2c_raw_and_wait(raw_s2c_0x62_all_events(&event_refs), |session| {
        matches!(
            session.guild_view(),
            GuildPanelView::MemberSummary { ref recent_events, .. } if recent_events.len() == 20
        )
    });

    // Open without emitting extra packets for clean assertions.
    assert!(harness.host.toggle_guild_panel());

    // (c) Overview displays rule_text, notice_text, cash, personal_liveness.
    let dl_overview = harness.host.draw_list(harness.now_ms, &metrics);
    let overview_texts: Vec<&str> = dl_overview.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "Rule: No PK inside guild",
        "Notice: Boss raid at 20:00",
        "Cash: 888000",
        "Liveness: 1234",
    ] {
        assert!(
            overview_texts.contains(&expected),
            "missing Overview text {expected:?} in {overview_texts:?}"
        );
    }

    // (b) Switch to Members tab: online/offline colors, sort by Level/Contribution, online toggle, whisper prefill.
    click_text_button(
        &mut harness.host,
        "Thành viên",
        harness.now_ms + 10,
        &metrics,
    );
    harness.now_ms += 20;

    let dl_members = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(
        dl_members
            .texts()
            .any(|t| t.text.starts_with("Alice |") && t.color == ONLINE_COLOR),
        "online member Alice must render in ONLINE_COLOR"
    );
    assert!(
        dl_members
            .texts()
            .any(|t| t.text.starts_with("Bob |") && t.color == OFFLINE_COLOR),
        "offline member Bob must render in OFFLINE_COLOR"
    );

    // Sort by Level (highest first: Bob 99, Alice 90, Charlie 75).
    click_text_button(&mut harness.host, "Level", harness.now_ms + 10, &metrics);
    harness.now_ms += 20;
    let level_rows: Vec<String> = harness
        .host
        .draw_list(harness.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| t.text.to_string())
        .collect();
    assert_eq!(level_rows.len(), 3);
    assert!(level_rows[0].starts_with("Bob | Lv.99"));
    assert!(level_rows[1].starts_with("Alice | Lv.90"));
    assert!(level_rows[2].starts_with("Charlie | Lv.75"));

    // Sort by Contribution (highest first: Bob 2500, Alice 1200, Charlie 500), then click again to reverse (ascending).
    click_text_button(
        &mut harness.host,
        "Contribution",
        harness.now_ms + 10,
        &metrics,
    );
    harness.now_ms += 20;
    click_text_button(
        &mut harness.host,
        "Contribution",
        harness.now_ms + 10,
        &metrics,
    );
    harness.now_ms += 20;
    let contrib_asc: Vec<String> = harness
        .host
        .draw_list(harness.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| t.text.to_string())
        .collect();
    assert!(contrib_asc[0].starts_with("Charlie |"));
    assert!(contrib_asc[1].starts_with("Alice |"));
    assert!(contrib_asc[2].starts_with("Bob |"));

    // Toggle Online filter -> hides offline Bob.
    click_text_button(
        &mut harness.host,
        "[ ] Online",
        harness.now_ms + 10,
        &metrics,
    );
    harness.now_ms += 20;
    let online_rows: Vec<String> = harness
        .host
        .draw_list(harness.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| t.text.to_string())
        .collect();
    assert_eq!(online_rows.len(), 2);
    assert!(online_rows.iter().all(|r| !r.starts_with("Bob |")));

    // Clicking a member row prefills "/Alice " in chat input.
    let alice_row = online_rows
        .iter()
        .find(|r| r.starts_with("Alice |"))
        .unwrap()
        .clone();
    click_text_button(&mut harness.host, &alice_row, harness.now_ms + 10, &metrics);
    harness.now_ms += 20;
    assert_eq!(
        chat_edit_value(&harness.host, CHAT_PANEL_HASH, CHAT_INPUT_NAME).as_deref(),
        Some("/Alice ")
    );

    // (e) Double-clicking Refresh on Members within 60s emits 6 rank queries first, then shows cooldown hint with 0 packets.
    click_text_button(&mut harness.host, "Refresh", harness.now_ms + 10, &metrics);
    harness.now_ms += 20;
    let first_refresh: Vec<C2sNewTongHandler> = harness
        .pump_n_outbound(6)
        .iter()
        .map(|raw| decode_c2s_tong(raw))
        .collect();
    for rank_kind in 1..=6u8 {
        assert_eq!(
            first_refresh[usize::from(rank_kind - 1)],
            C2sNewTongHandler::QueryMemberList {
                rank_kind,
                start_index: 0,
                count: 30,
            }
        );
    }

    // Second click 1s later -> blocked with NoRefreshHint and 0 packets.
    harness.now_ms += 1_000;
    click_text_button(&mut harness.host, "Refresh", harness.now_ms, &metrics);
    harness.now_ms += 20;
    let dl_cooldown = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(
        dl_cooldown
            .texts()
            .any(|t| t.text.as_ref() == COOLDOWN_HINT && t.color == [255, 140, 120]),
        "missing cooldown banner {COOLDOWN_HINT:?}"
    );
    harness.assert_no_outbound();

    // After 60s elapses, clicking Refresh succeeds again.
    harness.now_ms += 60_000;
    click_text_button(&mut harness.host, "Refresh", harness.now_ms, &metrics);
    let second_refresh = harness.pump_n_outbound(6);
    assert_eq!(second_refresh.len(), 6);

    // (d) Switch to Events tab: displays all 20 entries from sub 0x34 and "Làm mới nhật ký" emits QueryAllEvents.
    click_text_button(&mut harness.host, "Nhật ký", harness.now_ms + 10, &metrics);
    harness.now_ms += 20;
    let dl_events = harness.host.draw_list(harness.now_ms, &metrics);
    let rendered_events: Vec<&str> = dl_events
        .texts()
        .map(|t| t.text.as_ref())
        .filter(|s| s.contains("GuildEvent#"))
        .collect();
    assert_eq!(rendered_events.len(), 20);
    assert!(rendered_events.contains(&"[1000] GuildEvent#01"));
    assert!(rendered_events.contains(&"[1019] GuildEvent#20"));

    click_text_button(
        &mut harness.host,
        "Làm mới nhật ký",
        harness.now_ms + 10,
        &metrics,
    );
    let ev_pkt = decode_c2s_tong(&harness.pump_one_outbound());
    assert_eq!(ev_pkt, C2sNewTongHandler::QueryAllEvents);
}

#[test]
fn legacy_guild_roster_tab1_online_sort_whisper_cooldown_and_tab3_events() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy guild roster test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    {
        let session = h.host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&raw_s2c_0x65(
            LOCAL_DW_ID,
            4,
            0x1234_5678,
            1,
            "ThienDiaHoi",
            "BangChu",
        )));
        assert!(
            session.feed_network_frame(&raw_s2c_0x62_base_info(BaseInfoFixture {
                tong_name: "ThienDiaHoi",
                duty_title: "BangChu",
                population: 42,
                tong_flag: 1,
                tong_figure: 4,
                tong_level: 8,
                cash: 777_000,
                personal_liveness: 456,
            }))
        );
        assert!(session.feed_network_frame(&raw_s2c_0x62_rule_text("Rule legacy text")));
        assert!(session.feed_network_frame(&raw_s2c_0x62_notice_text("Notice legacy text")));
        assert!(session.feed_network_frame(&raw_s2c_0x62_member_list(
            5,
            &[
                ("Zed", "Member", 1, true, 60, 10, 300),
                ("Amy", "Elder", 2, false, 95, 50, 9000),
                ("Kai", "Guard", 3, true, 88, 25, 1500),
            ],
        )));
        let evs: Vec<String> = (1..=20).map(|i| format!("LegacyEv#{i:02}")).collect();
        let ev_refs: Vec<(u32, &str)> = evs
            .iter()
            .enumerate()
            .map(|(i, s)| (2000 + i as u32, s.as_str()))
            .collect();
        assert!(session.feed_network_frame(&raw_s2c_0x62_all_events(&ev_refs)));
        let _ = session.drain_outbound_packets();
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    assert!(h.host.open_guild_panel_and_sync());
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryAllEvents)
        ))
        .is_some(),
        "open_guild_panel_and_sync must flush initial sync batch"
    );
    while h.c2s_rx.try_recv().is_ok() {}

    // Tab0 shows online/pop ("2/42") and read-only boards.
    let dl_tab0 = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_tab0.texts().any(|t| t.text.as_ref() == "2/42"));
    assert!(dl_tab0
        .texts()
        .any(|t| t.text.as_ref() == "Rule: Rule legacy text"));
    assert!(dl_tab0
        .texts()
        .any(|t| t.text.as_ref() == "Notice: Notice legacy text"));

    // Switch to Tab1 (Members).
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_1",
        &mut h.now_ms,
        &metrics,
    );
    let dl_tab1 = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_tab1
        .texts()
        .any(|t| t.text.starts_with("Kai |") && t.color == ONLINE_COLOR));
    assert!(dl_tab1
        .texts()
        .any(|t| t.text.starts_with("Amy |") && t.color == OFFLINE_COLOR));
    assert!(dl_tab1.texts().any(|t| t.text.as_ref() == "Liveness: 456"));
    assert!(dl_tab1.texts().any(|t| t.text.as_ref() == "2/42"));
    assert!(
        !dl_tab1
            .texts()
            .any(|t| t.text.contains("Độ cống hiến cá nhân:")),
        "Tab1/TextGXD must remain hidden"
    );

    // Click Tab1/BtnLevel -> sorts by Level descending (Amy 95, Kai 88, Zed 60).
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnLevel",
        &mut h.now_ms,
        &metrics,
    );
    let level_rows: Vec<String> = h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| t.text.to_string())
        .collect();
    assert!(level_rows[0].starts_with("Amy | Lv.95"));
    assert!(level_rows[1].starts_with("Kai | Lv.88"));
    assert!(level_rows[2].starts_with("Zed | Lv.60"));

    // Click Tab1/Filter_listFilter header -> sorts by Contribution descending (Amy 9000, Kai 1500, Zed 300).
    let filter_header_pt = {
        let g = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .unwrap();
        let rect = g
            .tree
            .widget(g.tree.find("Tab1/Filter_listFilter").unwrap())
            .unwrap()
            .absolute;
        ((rect.x + rect.width / 2) as f32, (rect.y + 10) as f32)
    };
    h.now_ms += 16;
    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: filter_header_pt,
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: filter_header_pt,
        },
        h.now_ms + 5,
        &metrics,
    );
    let contrib_rows: Vec<String> = h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| t.text.to_string())
        .collect();
    assert!(contrib_rows[0].starts_with("Amy |"));
    assert!(contrib_rows[1].starts_with("Kai |"));
    assert!(contrib_rows[2].starts_with("Zed |"));

    // Click Tab1/BtnOnLine -> checks CheckBox=1 and hides offline Amy.
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnOnLine",
        &mut h.now_ms,
        &metrics,
    );
    {
        let g = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .unwrap();
        let online_id = g.tree.find("Tab1/BtnOnLine").unwrap();
        assert!(
            g.tree
                .widget(online_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            "Tab1/BtnOnLine must remain CHECKED after click"
        );
    }
    let filtered_rows: Vec<(jx2_ui::RectI, String)> = h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .filter(|t| t.text.contains(" | Lv."))
        .map(|t| (t.rect, t.text.to_string()))
        .collect();
    assert_eq!(filtered_rows.len(), 2);
    assert!(filtered_rows.iter().all(|(_, s)| !s.starts_with("Amy |")));

    // Clicking Kai's row prefills "/Kai " in legacy chat input.
    let kai_center = filtered_rows
        .iter()
        .find(|(_, s)| s.starts_with("Kai |"))
        .unwrap()
        .0
        .center();
    h.now_ms += 16;
    let pos = (kai_center.x as f32, kai_center.y as f32);
    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        h.now_ms + 5,
        &metrics,
    );
    assert_eq!(
        chat_edit_value(&h.host, LEGACY_CHAT_PANEL_HASH, "InputEdit").as_deref(),
        Some("/Kai ")
    );

    // Tab1/BtnRefresh emits QueryMemberList first, then blocks within 60s with COOLDOWN_HINT.
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnRefresh",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryMemberList { rank_kind: 6, .. })
        ))
        .is_some(),
        "Tab1/BtnRefresh in MemberSummary must emit 6-rank roster query"
    );
    while h.c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnRefresh",
        &mut h.now_ms,
        &metrics,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h.c2s_rx.try_recv().is_err());
    assert!(h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == COOLDOWN_HINT));

    // Enabled Tab1/BtnTongTitle opens the Title sub-overlay without emitting packets, and Close dismisses it.
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnTongTitle",
        &mut h.now_ms,
        &metrics,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h.c2s_rx.try_recv().is_err());
    let dl_title = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_title
            .texts()
            .any(|t| t.text.as_ref() == "KUiTongAssignTitle — Member Title"),
        "Tab1/BtnTongTitle must open GuildSubOverlay::Title"
    );
    assert!(
        !dl_title.texts().any(|t| t.text.as_ref() == "Set Agent"),
        "GuildSubOverlay::Title must not expose Set Agent button"
    );
    let close_center = dl_title
        .texts()
        .find(|t| t.text.as_ref() == "Close")
        .expect("Close button on Title sub-overlay")
        .rect
        .center();
    let close_pos = (close_center.x as f32, close_center.y as f32);
    h.now_ms += 16;
    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: close_pos,
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: close_pos,
        },
        h.now_ms + 5,
        &metrics,
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(h.c2s_rx.try_recv().is_err());
    assert!(
        !h.host
            .draw_list(h.now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "KUiTongAssignTitle — Member Title"),
        "Close must dismiss GuildSubOverlay::Title"
    );

    // Switch to Tab3 (Events): shows all 20 events and "Làm mới nhật ký" emits QueryAllEvents.
    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_3",
        &mut h.now_ms,
        &metrics,
    );
    let dl_tab3 = h.host.draw_list(h.now_ms, &metrics);
    let ev_count = dl_tab3
        .texts()
        .filter(|t| t.text.contains("LegacyEv#"))
        .count();
    assert_eq!(ev_count, 20);
    let refresh_ev_center = dl_tab3
        .texts()
        .find(|t| t.text.as_ref() == "Làm mới nhật ký")
        .expect("Làm mới nhật ký button on Tab3")
        .rect
        .center();
    let ev_pos = (refresh_ev_center.x as f32, refresh_ev_center.y as f32);
    h.now_ms += 16;
    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: ev_pos,
        },
        h.now_ms,
        &metrics,
    );
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: ev_pos,
        },
        h.now_ms + 5,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryAllEvents)
        ))
        .is_some(),
        "Tab3 Làm mới nhật ký must emit QueryAllEvents"
    );

    h.host.disconnect_active_sessions();
}
