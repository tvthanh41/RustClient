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
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_social::GuildPanelView;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, WidgetFlags};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CHAT_PANEL_HASH: u32 = 0x4A58_350C;
const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
const GUILD_PANEL_HASH: u32 = 0x4A58_350E;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const CHAT_INPUT_NAME: &str = "ChatInputEdit";
const GUILD_KICK_INPUT: &str = "InputKickTarget";
const GUILD_RULE_INPUT: &str = "InputRule";
const GUILD_NOTICE_INPUT: &str = "InputNotice";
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

fn widget_center(host: &ScreenHost, screen_hash: u32, widget_name: &str) -> (i32, i32) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .expect("screen open");
    let id = screen.tree.find(widget_name).expect("widget exists");
    let center = screen
        .tree
        .widget(id)
        .expect("widget node")
        .absolute
        .center();
    (center.x, center.y)
}

fn guild_edit_value(host: &ScreenHost, widget_name: &str) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == GUILD_PANEL_HASH)?;
    let id = screen.tree.find(widget_name)?;
    Some(screen.edit_value(id))
}

fn guild_edit_hidden(host: &ScreenHost, widget_name: &str) -> Option<bool> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == GUILD_PANEL_HASH)?;
    let id = screen.tree.find(widget_name)?;
    let widget = screen.tree.widget(id)?;
    Some(widget.flags.contains(WidgetFlags::HIDDEN))
}

fn chat_edit_focused(host: &ScreenHost) -> bool {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH)
        .and_then(|s| {
            s.tree
                .find(CHAT_INPUT_NAME)
                .map(|id| s.edits().focused() == Some(id))
        })
        .unwrap_or(false)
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

fn bind_local_player(host: &mut ScreenHost, player_id: u32, name: &str) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&player_normal_sync_packet(player_id, name));
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&sync_world));
    assert!(session.feed_network_frame(&player_sync));
    let _ = session.drain_outbound_packets();
}

fn feed_raw_frame(host: &mut ScreenHost, frame: &[u8]) {
    assert!(host
        .world_session_mut()
        .expect("world session")
        .feed_network_frame(frame));
}

fn write_fixed_cstr(buf: &mut Vec<u8>, s: &str, len: usize) {
    let mut slot = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    slot[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf.extend_from_slice(&slot);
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

fn raw_s2c_0x62_base_info(
    tong_name: &str,
    duty_title: &str,
    tong_flag: u8,
    tong_figure: u32,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(101);
    write_fixed_cstr(&mut body, tong_name, 32);
    write_fixed_cstr(&mut body, duty_title, 32);
    body.extend_from_slice(&10u32.to_le_bytes());
    body.extend_from_slice(&20u32.to_le_bytes());
    body.extend_from_slice(&30u32.to_le_bytes());
    body.push(tong_flag);
    body.extend_from_slice(&40u32.to_le_bytes());
    body.extend_from_slice(&tong_figure.to_le_bytes());
    body.extend_from_slice(&50u32.to_le_bytes());
    body.extend_from_slice(&60u32.to_le_bytes());
    body.extend_from_slice(&70u32.to_le_bytes());
    body.extend_from_slice(&80u32.to_le_bytes());
    let frame = raw_s2c_0x62(0x28, &body);
    assert_eq!(frame.len(), 107);
    frame
}

fn raw_s2c_0x62_new_event(ts_or_id: u32, msg: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(260);
    body.extend_from_slice(&ts_or_id.to_le_bytes());
    write_fixed_cstr(&mut body, msg, 256);
    let frame = raw_s2c_0x62(0x35, &body);
    assert_eq!(frame.len(), 266);
    frame
}

fn raw_s2c_0x62_kick_ack(member_name: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(32);
    write_fixed_cstr(&mut body, member_name, 32);
    let frame = raw_s2c_0x62(0x0b, &body);
    assert_eq!(frame.len(), 38);
    frame
}

fn raw_c2s_0x48(sub_cmd: u8, body: &[u8]) -> Vec<u8> {
    let total_len = 6 + body.len();
    let w_len = (total_len - 1) as u32;
    let mut buf = Vec::with_capacity(total_len);
    buf.push(0x48);
    buf.extend_from_slice(&w_len.to_le_bytes());
    buf.push(sub_cmd);
    buf.extend_from_slice(body);
    buf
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
        'b' => WinitKeyCode::KeyB,
        'c' => WinitKeyCode::KeyC,
        'd' => WinitKeyCode::KeyD,
        'e' => WinitKeyCode::KeyE,
        'g' => WinitKeyCode::KeyG,
        'h' => WinitKeyCode::KeyH,
        'i' => WinitKeyCode::KeyI,
        'k' => WinitKeyCode::KeyK,
        'l' => WinitKeyCode::KeyL,
        'm' => WinitKeyCode::KeyM,
        'n' => WinitKeyCode::KeyN,
        'o' => WinitKeyCode::KeyO,
        'p' => WinitKeyCode::KeyP,
        'r' => WinitKeyCode::KeyR,
        's' => WinitKeyCode::KeyS,
        't' => WinitKeyCode::KeyT,
        'u' => WinitKeyCode::KeyU,
        '1' => WinitKeyCode::Digit1,
        '2' => WinitKeyCode::Digit2,
        '3' => WinitKeyCode::Digit3,
        ' ' => WinitKeyCode::Space,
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

fn type_ascii_input(host: &mut ScreenHost, text: &str, start_ms: u32, metrics: &FixedMetrics) {
    for (idx, ch) in text.chars().enumerate() {
        let now_ms = start_ms + idx as u32;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), now_ms, metrics);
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

            let heartbeat = encode_s2c(&ServerPacket::SyncTime {
                server_tick: 0,
                client_tick: 0,
            });
            let mut heartbeat_interval = tokio::time::interval(Duration::from_secs(3));
            heartbeat_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            heartbeat_interval.tick().await;

            loop {
                tokio::select! {
                    _ = heartbeat_interval.tick() => {
                        if peer_writer.write_packet(BytesMut::from(&heartbeat[..])).await.is_err() {
                            break;
                        }
                    }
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

    fn send_s2c_raw_and_wait(
        &mut self,
        raw: Vec<u8>,
        expected_check: impl Fn(&GameSession) -> bool,
    ) {
        self.s2c_tx.send(raw).expect("queue s2c raw frame");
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
fn guild_hud_chip_toggles_panel_and_esc_closes_before_system_menu() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    // Verify no unverified keyboard hotkey opens GUILD_PANEL_HASH (U-7).
    // Note: F6 is bound to Open([[friend]]) in script_bridge.rs.
    for key in [
        KeyCode::KeyG,
        KeyCode::KeyT,
        KeyCode::KeyO,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F12,
    ] {
        let res = harness
            .host
            .handle_input(&key_down(key, false), harness.now_ms, &metrics);
        assert_ne!(res.opened, Some(GUILD_PANEL_HASH));
        assert!(!screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));
    }

    // Persistent CHAT_PANEL_HASH shows compact [GUILD] trigger chip at top-right.
    let dl = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl.texts().any(|t| t.text.as_ref() == "[GUILD]"));

    // Clicking [GUILD] chip opens GUILD_PANEL_HASH.
    click_text_button(&mut harness.host, "[GUILD]", harness.now_ms + 10, &metrics);
    assert!(screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    // Clicking [GUILD] chip again closes GUILD_PANEL_HASH.
    click_text_button(&mut harness.host, "[GUILD]", harness.now_ms + 20, &metrics);
    assert!(!screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    // Public toggle_guild_panel() opens GUILD_PANEL_HASH; Esc closes it before SYSTEM_MENU_HASH.
    assert!(harness.host.toggle_guild_panel());
    assert!(screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    let esc_1 = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 30,
        &metrics,
    );
    assert_eq!(esc_1.closed, Some(GUILD_PANEL_HASH));
    assert_eq!(esc_1.opened, None);
    assert!(!screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    let esc_2 = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 40,
        &metrics,
    );
    assert_eq!(esc_2.opened, Some(SYSTEM_MENU_HASH));
    assert!(harness.host.shell().has_modal());

    // Modal blocks toggle_guild_panel() and [GUILD] chip clicks.
    assert!(!harness.host.toggle_guild_panel());
    click_panel(&mut harness.host, 740, 446, harness.now_ms + 50, &metrics);
    assert!(!screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));
}

#[test]
fn raw_s2c_0x65_and_0x62_render_all_summary_telemetry_events_and_notices() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    bind_local_player(&mut host, 1001, "Hero");
    assert!(host.toggle_guild_panel());

    // Initial NotInGuild state renders "Not in a guild", Refresh, and disabled Create.
    let dl_none = host.draw_list(10, &metrics);
    let none_texts: Vec<&str> = dl_none.texts().map(|t| t.text.as_ref()).collect();
    assert!(none_texts.contains(&"Not in a guild"));
    assert!(none_texts.contains(&"Refresh"));
    assert!(none_texts.contains(&"Create"));

    // S2C 0x65 (NpcTongSync) sets tong_name_id, tong_figure, tong_flag, tong_name, tong_title.
    feed_raw_frame(
        &mut host,
        &raw_s2c_0x65(1001, 7, 0x1234_5678, 3, "DragonClan", "Elder"),
    );

    // S2C 0x62 sub 0x28 (BaseInfo) updates name, duty_title, flag, figure.
    feed_raw_frame(
        &mut host,
        &raw_s2c_0x62_base_info("DragonClan", "GrandMaster", 5, 9),
    );

    // S2C 0x62 telemetry: 0x2a LevelUp, 0x2e Population, 0x2f Rank, 0x31 Cash, 0x35 NewEvent.
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x2a, &6u32.to_le_bytes()));
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x2e, &142u32.to_le_bytes()));
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x2f, &[4]));
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x31, &500_000u32.to_le_bytes()));
    feed_raw_frame(
        &mut host,
        &raw_s2c_0x62_new_event(9001, "War declared on Phoenix"),
    );

    // S2C 0x62 ack/error notices: 0x0b KickAck, 0x15 RuleUpdated, 0x16 NoticePosted, 0x01 ErrorNotice.
    feed_raw_frame(&mut host, &raw_s2c_0x62_kick_ack("RogueOne"));
    let dl_kick_ack = host.draw_list(20, &metrics);
    assert!(dl_kick_ack
        .texts()
        .any(|t| t.text.as_ref() == "Kicked guild member: RogueOne"));

    feed_raw_frame(&mut host, &raw_s2c_0x62(0x15, &[]));
    assert!(host
        .draw_list(21, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == "Guild rule updated"));

    feed_raw_frame(&mut host, &raw_s2c_0x62(0x16, &[]));
    assert!(host
        .draw_list(22, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == "Guild notice posted"));

    feed_raw_frame(&mut host, &raw_s2c_0x62(0x01, &[0x0d, 0x2a, 0x00]));
    let dl_summary = host.draw_list(25, &metrics);
    let summary_texts: Vec<&str> = dl_summary.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "GUILD",
        "DragonClan (ID: 0x12345678)",
        "Title: GrandMaster",
        "Figure: 9  Flag: 5",
        "Level: 6",
        "Pop: 142",
        "Rank: 4",
        "Cash: 500000",
        "RECENT EVENTS",
        "[9001] War declared on Phoenix",
        "Guild action error (op=0x0d, code=42)",
        "Refresh",
        "Leave",
        "Kick",
        "Update Rule",
        "Post Notice",
        "Dismiss",
        "Create",
        "Appoint",
        "Treasury",
        "Totem",
        "MemberList",
        "EventHistory",
    ] {
        assert!(
            summary_texts.contains(&expected),
            "missing rendered guild text {expected:?} in {summary_texts:?}"
        );
    }

    // S2C 0x62 membership clear transitions: 0x0c LeaveAck, 0x0f KickedNotice, 0x11 RemovedSilent, 0x1b TongDeleted.
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x0c, &[]));
    let dl_leave = host.draw_list(30, &metrics);
    assert!(dl_leave
        .texts()
        .any(|t| t.text.as_ref() == "Not in a guild"));
    assert!(dl_leave.texts().any(|t| t.text.as_ref() == "Left guild"));

    feed_raw_frame(
        &mut host,
        &raw_s2c_0x65(1001, 2, 0x9988_7766, 1, "SecondGuild", "Member"),
    );
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x0f, &[]));
    let dl_kicked = host.draw_list(35, &metrics);
    assert!(dl_kicked
        .texts()
        .any(|t| t.text.as_ref() == "Not in a guild"));
    assert!(dl_kicked
        .texts()
        .any(|t| t.text.as_ref() == "Removed from guild"));

    feed_raw_frame(
        &mut host,
        &raw_s2c_0x65(1001, 2, 0x9988_7766, 1, "SecondGuild", "Member"),
    );
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x11, &[]));
    assert!(host
        .draw_list(40, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == "Not in a guild"));

    feed_raw_frame(
        &mut host,
        &raw_s2c_0x65(1001, 2, 0x9988_7766, 1, "SecondGuild", "Member"),
    );
    feed_raw_frame(&mut host, &raw_s2c_0x62(0x1b, &[]));
    let dl_deleted = host.draw_list(45, &metrics);
    assert!(dl_deleted
        .texts()
        .any(|t| t.text.as_ref() == "Not in a guild"));
    assert!(dl_deleted
        .texts()
        .any(|t| t.text.as_ref() == "Guild disbanded"));
}

#[test]
fn all_five_admitted_guild_controls_queue_exact_c2s_0x48_frames() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.send_s2c_raw_and_wait(
        encode_s2c(&player_normal_sync_packet(1001, HERO_A_NAME)),
        |session| session.sim.world.local_player.is_some(),
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "Leader"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );

    assert!(harness.host.toggle_guild_panel());

    // 1. BtnRefresh -> C2S 0x48 sub 0x1b (6 bytes)
    click_text_button(&mut harness.host, "Refresh", harness.now_ms + 10, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x48, 0x05, 0x00, 0x00, 0x00, 0x1b]
    );

    // 2. InputKickTarget + BtnKick -> C2S 0x48 sub 0x09 (38 bytes), clears input
    let (kx, ky) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_KICK_INPUT);
    click_panel(&mut harness.host, kx, ky, harness.now_ms + 20, &metrics);
    type_ascii_input(&mut harness.host, "BadGuy", harness.now_ms + 30, &metrics);
    click_text_button(&mut harness.host, "Kick", harness.now_ms + 40, &metrics);
    let mut expected_kick = Vec::with_capacity(32);
    write_fixed_cstr(&mut expected_kick, "BadGuy", 32);
    assert_eq!(harness.pump_outbound(), raw_c2s_0x48(0x09, &expected_kick));
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_KICK_INPUT).as_deref(),
        Some("")
    );

    // 3. InputRule + BtnUpdateRule -> C2S 0x48 sub 0x0d, clears input
    let (rx, ry) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_RULE_INPUT);
    click_panel(&mut harness.host, rx, ry, harness.now_ms + 50, &metrics);
    type_ascii_input(&mut harness.host, "No PK", harness.now_ms + 60, &metrics);
    click_text_button(
        &mut harness.host,
        "Update Rule",
        harness.now_ms + 70,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        raw_c2s_0x48(0x0d, &[0x05, 0x00, b'N', b'o', b' ', b'P', b'K'])
    );
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_RULE_INPUT).as_deref(),
        Some("")
    );

    // 4. InputNotice + BtnPostNotice -> C2S 0x48 sub 0x0e, clears input
    let (nx, ny) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_NOTICE_INPUT);
    click_panel(&mut harness.host, nx, ny, harness.now_ms + 80, &metrics);
    type_ascii_input(
        &mut harness.host,
        "Boss Raid",
        harness.now_ms + 90,
        &metrics,
    );
    click_text_button(
        &mut harness.host,
        "Post Notice",
        harness.now_ms + 100,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        raw_c2s_0x48(
            0x0e,
            &[0x09, 0x00, b'B', b'o', b's', b's', b' ', b'R', b'a', b'i', b'd']
        )
    );
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_NOTICE_INPUT).as_deref(),
        Some("")
    );

    // 5. BtnLeave -> C2S 0x48 sub 0x0a (6 bytes)
    click_text_button(&mut harness.host, "Leave", harness.now_ms + 110, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x48, 0x05, 0x00, 0x00, 0x00, 0x0a]
    );
}

#[test]
fn unsupported_controls_and_disconnected_clicks_show_feedback_with_zero_packets() {
    let metrics = FixedMetrics { per_char: 8 };

    // Part A: Disconnected host -> Refresh and Create submit give Disconnected banner with 0 packets.
    {
        let vfs = item_vfs();
        let mut host = world_host(&vfs);
        bind_local_player(&mut host, 1001, "Hero");
        assert!(host.toggle_guild_panel());

        click_text_button(&mut host, "Refresh", 10, &metrics);
        let dl_disc = host.draw_list(15, &metrics);
        assert!(dl_disc
            .texts()
            .any(|t| t.text.as_ref().contains("Disconnected") && t.color == [255, 140, 120]));

        click_text_button(&mut host, "Create", 20, &metrics);
        let dl_create = host.draw_list(25, &metrics);
        assert!(dl_create
            .texts()
            .any(|t| t.text.as_ref() == "KUiTongCreateSheet — Create Guild"));
        click_text_button(&mut host, "Create Tong", 30, &metrics);
        let dl_submit = host.draw_list(35, &metrics);
        assert!(dl_submit
            .texts()
            .any(|t| t.text.as_ref().contains("Disconnected") && t.color == [255, 140, 120]));
        assert!(host
            .world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty());
    }

    // Part B: Connected host in guild -> Dismiss shows safe banner, sub-overlays open/close locally,
    // and MemberList/EventHistory emit verified query packets.
    let mut harness = ConnectedWorldHarness::spawn();
    harness.send_s2c_raw_and_wait(
        encode_s2c(&player_normal_sync_packet(1001, HERO_A_NAME)),
        |session| session.sim.world.local_player.is_some(),
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "Leader"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );
    assert!(harness.host.toggle_guild_panel());

    click_text_button(&mut harness.host, "Dismiss", harness.now_ms + 10, &metrics);
    let dl_dismiss = harness.host.draw_list(harness.now_ms + 15, &metrics);
    assert!(dl_dismiss.texts().any(|t| {
        t.text.as_ref() == "Dismiss guild is disabled on server (0x11 NO-OP)"
            && t.color == [255, 140, 120]
    }));
    harness.assert_no_outbound();

    for (label, overlay_title) in [
        ("Create", "KUiTongCreateSheet — Create Guild"),
        ("Appoint", "KUiTongAssignBox — Appoint Duty"),
        ("Treasury", "KUiTongSalary — Treasury Transfer"),
        ("Totem", "UiTongTotem — Totem Controls"),
    ] {
        click_text_button(&mut harness.host, label, harness.now_ms + 10, &metrics);
        let dl_open = harness.host.draw_list(harness.now_ms + 15, &metrics);
        assert!(
            dl_open.texts().any(|t| t.text.as_ref() == overlay_title),
            "missing sub-overlay title {overlay_title:?} for {label:?}"
        );
        harness.assert_no_outbound();

        click_text_button(&mut harness.host, "Close", harness.now_ms + 20, &metrics);
        let dl_closed = harness.host.draw_list(harness.now_ms + 25, &metrics);
        assert!(
            !dl_closed.texts().any(|t| t.text.as_ref() == overlay_title),
            "sub-overlay {overlay_title:?} did not close"
        );
        harness.assert_no_outbound();
    }

    click_text_button(
        &mut harness.host,
        "MemberList",
        harness.now_ms + 10,
        &metrics,
    );
    for _ in 0..6 {
        let pkt = harness.pump_outbound();
        assert_eq!(pkt[0], 0x48);
        assert_eq!(pkt[5], 0x03);
    }
    harness.assert_no_outbound();

    click_text_button(
        &mut harness.host,
        "EventHistory",
        harness.now_ms + 10,
        &metrics,
    );
    let ev_pkt = harness.pump_outbound();
    assert_eq!(ev_pkt[0], 0x48);
    assert_eq!(ev_pkt[5], 0x1d);
    harness.assert_no_outbound();

    // Empty kick input also fails locally with zero outbound packets.
    click_text_button(&mut harness.host, "Kick", harness.now_ms + 20, &metrics);
    let dl_empty = harness.host.draw_list(harness.now_ms + 25, &metrics);
    assert!(dl_empty
        .texts()
        .any(|t| t.text.as_ref() == "Input cannot be empty" && t.color == [255, 140, 120]));
    harness.assert_no_outbound();
}

#[test]
fn focused_guild_input_blocks_chat_enter_and_esc_blurs_before_closing() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.send_s2c_raw_and_wait(
        encode_s2c(&player_normal_sync_packet(1001, HERO_A_NAME)),
        |session| session.sim.world.local_player.is_some(),
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "Leader"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );
    assert!(harness.host.toggle_guild_panel());

    // Focus InputKickTarget and type into it.
    let (kx, ky) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_KICK_INPUT);
    click_panel(&mut harness.host, kx, ky, harness.now_ms + 10, &metrics);
    assert!(harness.host.shell().has_focused_edit());
    assert!(!chat_edit_focused(&harness.host));
    type_ascii_input(&mut harness.host, "Target", harness.now_ms + 20, &metrics);

    // Enter while guild edit is focused does NOT focus chat or close Guild.
    let enter_res = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 30,
        &metrics,
    );
    assert!(enter_res.consumed);
    assert!(!chat_edit_focused(&harness.host));
    assert!(harness.host.shell().has_focused_edit());
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_KICK_INPUT).as_deref(),
        Some("Target")
    );

    // KeyP (Party) and F11 (Quest Log) stay blocked while a guild edit is focused.
    for blocked_key in [KeyCode::KeyP, KeyCode::F11] {
        let res =
            harness
                .host
                .handle_input(&key_down(blocked_key, false), harness.now_ms + 35, &metrics);
        assert_eq!(res.opened, None);
        assert!(!screen_hashes(&harness.host).contains(&PARTY_PANEL_HASH));
        assert!(!screen_hashes(&harness.host).contains(&F11_QUEST_LOG_HASH));
        assert!(harness.host.shell().has_focused_edit());
    }
    harness.assert_no_outbound();

    // First Esc blurs InputKickTarget without closing GUILD_PANEL_HASH or opening SYSTEM_MENU_HASH.
    let esc_1 = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 40,
        &metrics,
    );
    assert!(esc_1.consumed);
    assert_eq!(esc_1.closed, None);
    assert_eq!(esc_1.opened, None);
    assert!(!harness.host.shell().has_focused_edit());
    assert!(screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    // Second Esc closes GUILD_PANEL_HASH before SYSTEM_MENU_HASH.
    let esc_2 = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 50,
        &metrics,
    );
    assert_eq!(esc_2.closed, Some(GUILD_PANEL_HASH));
    assert_eq!(esc_2.opened, None);
    assert!(!screen_hashes(&harness.host).contains(&GUILD_PANEL_HASH));

    // Third Esc opens SYSTEM_MENU_HASH.
    let esc_3 = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 60,
        &metrics,
    );
    assert_eq!(esc_3.opened, Some(SYSTEM_MENU_HASH));
}

#[test]
fn not_in_guild_hides_edits_and_leaving_blurs_and_clears_drafts() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.send_s2c_raw_and_wait(
        encode_s2c(&player_normal_sync_packet(1001, HERO_A_NAME)),
        |session| session.sim.world.local_player.is_some(),
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);
    assert!(harness.host.toggle_guild_panel());

    // While NotInGuild, all three guild edits are hidden and clicking their coordinates does not focus them.
    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        assert_eq!(guild_edit_hidden(&harness.host, name), Some(true));
        let (x, y) = widget_center(&harness.host, GUILD_PANEL_HASH, name);
        click_panel(&mut harness.host, x, y, harness.now_ms + 10, &metrics);
        assert!(!harness.host.shell().has_focused_edit());
        type_ascii_input(&mut harness.host, "abc", harness.now_ms + 15, &metrics);
        assert_eq!(guild_edit_value(&harness.host, name).as_deref(), Some(""));
    }

    // Enter still focuses chat normally while NotInGuild guild panel is open.
    let enter_res = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 20,
        &metrics,
    );
    assert!(enter_res.consumed);
    assert!(chat_edit_focused(&harness.host));
    let _ = harness.host.handle_input(
        &key_down(KeyCode::Escape, false),
        harness.now_ms + 25,
        &metrics,
    );
    assert!(!chat_edit_focused(&harness.host));

    // Joining a guild makes the edits visible; type drafts in both an unfocused and focused edit.
    harness.send_s2c_raw_and_wait(
        raw_s2c_0x65(1001, 4, 0xAABB_CCDD, 2, "AzureGuild", "Leader"),
        |session| matches!(session.guild_view(), GuildPanelView::MemberSummary { .. }),
    );
    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        assert_eq!(guild_edit_hidden(&harness.host, name), Some(false));
    }

    let (rx, ry) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_RULE_INPUT);
    click_panel(&mut harness.host, rx, ry, harness.now_ms + 30, &metrics);
    type_ascii_input(
        &mut harness.host,
        "RuleDraft",
        harness.now_ms + 35,
        &metrics,
    );

    let (kx, ky) = widget_center(&harness.host, GUILD_PANEL_HASH, GUILD_KICK_INPUT);
    click_panel(&mut harness.host, kx, ky, harness.now_ms + 40, &metrics);
    type_ascii_input(
        &mut harness.host,
        "KickDraft",
        harness.now_ms + 45,
        &metrics,
    );
    assert!(harness.host.shell().has_focused_edit());
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_RULE_INPUT).as_deref(),
        Some("RuleDraft")
    );
    assert_eq!(
        guild_edit_value(&harness.host, GUILD_KICK_INPUT).as_deref(),
        Some("KickDraft")
    );

    // Leaving the guild immediately hides, blurs, and clears all draft text.
    harness.send_s2c_raw_and_wait(raw_s2c_0x62(0x0c, &[]), |session| {
        matches!(session.guild_view(), GuildPanelView::NotInGuild { .. })
    });
    assert!(!harness.host.shell().has_focused_edit());
    for name in [GUILD_KICK_INPUT, GUILD_RULE_INPUT, GUILD_NOTICE_INPUT] {
        assert_eq!(guild_edit_hidden(&harness.host, name), Some(true));
        assert_eq!(guild_edit_value(&harness.host, name).as_deref(), Some(""));
    }
    let dl_after_leave = harness.host.draw_list(harness.now_ms + 50, &metrics);
    assert!(!dl_after_leave
        .texts()
        .any(|t| t.text.as_ref().contains("KickDraft") || t.text.as_ref().contains("RuleDraft")));

    // Clicking the edit coordinate after leaving still does not focus any edit, and Enter focuses chat.
    click_panel(&mut harness.host, kx, ky, harness.now_ms + 55, &metrics);
    assert!(!harness.host.shell().has_focused_edit());
    let enter_after_leave = harness.host.handle_input(
        &key_down(KeyCode::Enter, false),
        harness.now_ms + 60,
        &metrics,
    );
    assert!(enter_after_leave.consumed);
    assert!(chat_edit_focused(&harness.host));
}
