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
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, PacketWriter, ProtocolDispatcher, S2cSyncWorld, S2cTeamSync, ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_social::PartyRoleState;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, RectI, UiTextCmd, WidgetId};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    NpcKind, RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
    NPC_FLAG_TEAM_CREATE_BLOCKED,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const PARTY_PANEL_HASH: u32 = 0x4A58_350D;
const PARTY_HUD_WIDGET: WidgetId = WidgetId::new(u32::MAX, 4);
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

fn party_hud_rows(list: &DrawList) -> impl Iterator<Item = &UiTextCmd> {
    list.texts().filter(|text| text.widget == PARTY_HUD_WIDGET)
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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn player_normal_sync_packet(player_id: u32, name: &str, state_flags: u16) -> ServerPacket {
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
        state_flags,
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

fn bind_local_player(host: &mut ScreenHost, player_id: u32, name: &str, state_flags: u16) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    let player_sync = encode_s2c(&player_normal_sync_packet(player_id, name, state_flags));
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&sync_world));
    assert!(session.feed_network_frame(&player_sync));
    let _ = session.drain_outbound_packets();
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

fn feed_team_sync(host: &mut ScreenHost, sub_cmd: u8, payload: Vec<u8>) {
    let frame = encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(sub_cmd, payload)));
    assert!(host
        .world_session_mut()
        .expect("world session")
        .feed_network_frame(&frame));
}

fn write_fixed_cstr(writer: &mut PacketWriter, s: &str, len: usize) {
    let mut buf = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    writer.write_bytes(&buf);
}

fn payload_member_event(
    dw_id: u32,
    online: bool,
    camp: u8,
    attr: u8,
    route: u8,
    name: &str,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(dw_id);
    w.write_u8(u8::from(online));
    w.write_u8(camp);
    w.write_u8(attr);
    w.write_u8(route);
    write_fixed_cstr(&mut w, name, 32);
    w.into_bytes_mut().to_vec()
}

fn payload_invite_received(inviter_dw_id: u32, name: &str) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(inviter_dw_id);
    w.write_bytes(&[0u8; 4]);
    write_fixed_cstr(&mut w, name, 32);
    w.into_bytes_mut().to_vec()
}

fn payload_id_name(dw_id: u32, name: &str) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(dw_id);
    w.write_bytes(&[0u8; 4]);
    write_fixed_cstr(&mut w, name, name.len() + 1);
    w.into_bytes_mut().to_vec()
}

fn payload_member_pos(entries: &[(u32, u16, u16, u16)]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(entries.len() as u32);
    for &(dw_id, map_id, pos_x, pos_y) in entries {
        w.write_u32_le(dw_id);
        w.write_u8(0);
        w.write_u16_le(map_id);
        w.write_u16_le(pos_x);
        w.write_u16_le(pos_y);
    }
    w.into_bytes_mut().to_vec()
}

fn payload_full_snapshot(leader_id: u32, loot_mode: u8, members: &[(u32, &str)]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(leader_id);
    w.write_u32_le(members.len() as u32);
    w.write_u8(loot_mode);

    let mut ids = [0u32; 8];
    let mut online = [0u8; 8];
    let mut camp = [0u8; 8];
    let mut attr = [0u8; 8];
    let mut route = [0u8; 8];
    for (idx, (dw_id, _)) in members.iter().enumerate() {
        ids[idx] = *dw_id;
        online[idx] = 1;
        camp[idx] = 1;
        attr[idx] = 2;
        route[idx] = 3;
    }
    for id in ids {
        w.write_u32_le(id);
    }
    w.write_bytes(&online);
    w.write_bytes(&camp);
    w.write_bytes(&attr);
    w.write_bytes(&route);
    for (_, name) in members {
        write_fixed_cstr(&mut w, name, 21);
    }
    w.into_bytes_mut().to_vec()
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
fn party_world_hud_tracks_confirmed_roster_without_opening_panel() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };
    bind_local_player(&mut host, 1001, "Hero", 0x0001);
    let bound = host.draw_list(0, &metrics);
    assert!(party_hud_rows(&bound).next().is_none());
    assert!(bound.quads().all(|quad| quad.widget != PARTY_HUD_WIDGET));

    let mut snapshot = payload_full_snapshot(2002, 3, &[(1001, "Hero"), (2002, "Bob")]);
    let online_offset = 4 + 4 + 1 + 8 * 4;
    snapshot[online_offset + 1] = 0;
    feed_team_sync(&mut host, 5, snapshot.clone());

    let assert_roster_labels = |list: &DrawList| {
        assert_eq!(
            party_hud_rows(list)
                .map(|row| row.text.as_ref())
                .collect::<Vec<_>>(),
            ["Hero [Online]", "Bob [Leader] [Offline]"]
        );
    };
    let world_list = host.draw_list(1, &metrics);
    assert_roster_labels(&world_list);
    let rows: Vec<_> = party_hud_rows(&world_list).collect();
    assert_eq!(rows[0].rect, RectI::new(22, 50, 204, 16));
    assert_eq!(rows[1].rect, RectI::new(22, 66, 204, 16));
    assert_eq!(rows[0].scissor, rows[0].rect);
    assert_eq!(rows[1].scissor, rows[1].rect);
    assert_eq!(rows[0].color, [240, 244, 250]);
    assert_eq!(rows[1].color, [165, 178, 192]);
    let screens_before_press = screen_hashes(&host);
    assert!(!screens_before_press.contains(&PARTY_PANEL_HASH));
    let center = rows[0].rect.center();
    let logical = (center.x as f32, center.y as f32);
    let press = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        2,
        &metrics,
    );
    assert!(!press.consumed);
    assert_eq!(screen_hashes(&host), screens_before_press);
    assert_roster_labels(&host.draw_list(2, &metrics));
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        3,
        &metrics,
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .iter()
        .all(|p| !matches!(p, ClientPacket::Team(_))));

    let open = host.handle_input(&key_down(KeyCode::KeyP, false), 4, &metrics);
    assert_eq!(open.opened, Some(PARTY_PANEL_HASH));
    let management_list = host.draw_list(4, &metrics);
    assert!(party_hud_rows(&management_list).next().is_none());
    assert!(management_list
        .texts()
        .any(|text| text.text.as_ref() == "STATUS: MEMBER"));
    let close = host.handle_input(&key_down(KeyCode::KeyP, false), 5, &metrics);
    assert_eq!(close.closed, Some(PARTY_PANEL_HASH));
    assert_roster_labels(&host.draw_list(5, &metrics));

    for (key, hash) in [
        (KeyCode::F3, jx2_ui::F3_EQUIPMENT_HASH),
        (KeyCode::F4, jx2_ui::F4_INVENTORY_HASH),
    ] {
        assert_eq!(
            host.handle_input(&key_down(key, false), 5, &metrics).opened,
            Some(hash)
        );
        assert!(party_hud_rows(&host.draw_list(5, &metrics))
            .next()
            .is_none());
        assert_eq!(
            host.handle_input(&key_down(KeyCode::Escape, false), 5, &metrics)
                .closed,
            Some(hash)
        );
        assert_roster_labels(&host.draw_list(5, &metrics));
    }

    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(100, 75)),
        6,
        &metrics,
    );
    let clipped = host.draw_list(6, &metrics);
    assert_roster_labels(&clipped);
    let scissors: Vec<_> = party_hud_rows(&clipped).map(|row| row.scissor).collect();
    assert_eq!(
        scissors,
        [RectI::new(22, 50, 78, 16), RectI::new(22, 66, 78, 9)]
    );
    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(VIEWPORT.0, VIEWPORT.1)),
        7,
        &metrics,
    );

    feed_team_sync(&mut host, 3, Vec::new());
    assert!(party_hud_rows(&host.draw_list(8, &metrics))
        .next()
        .is_none());
    feed_team_sync(&mut host, 5, snapshot);
    assert_roster_labels(&host.draw_list(9, &metrics));
    bind_local_player(&mut host, 3003, "Next", 0x0001);
    assert!(party_hud_rows(&host.draw_list(10, &metrics))
        .next()
        .is_none());
}

#[test]
fn key_p_toggles_party_panel_suppresses_repeat_and_esc_closes_before_menu() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    let open_res = host.handle_input(&key_down(KeyCode::KeyP, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(PARTY_PANEL_HASH));
    assert!(open_res.consumed);
    assert!(open_res.redraw);
    assert_eq!(screen_hashes(&host), vec![PARTY_PANEL_HASH]);
    let dl = host.draw_list(10, &metrics);
    assert!(dl.texts().any(|t| t.text.as_ref() == "PARTY"));

    let repeat_res = host.handle_input(&key_down(KeyCode::KeyP, true), 20, &metrics);
    assert_eq!(repeat_res.opened, None);
    assert_eq!(repeat_res.closed, None);
    assert_eq!(screen_hashes(&host), vec![PARTY_PANEL_HASH]);

    let close_res = host.handle_input(&key_down(KeyCode::KeyP, false), 30, &metrics);
    assert_eq!(close_res.closed, Some(PARTY_PANEL_HASH));
    assert!(close_res.consumed);
    assert!(close_res.redraw);
    assert!(host.shell().screens().is_empty());

    let reopen_res = host.handle_input(&key_down(KeyCode::KeyP, false), 40, &metrics);
    assert_eq!(reopen_res.opened, Some(PARTY_PANEL_HASH));

    let esc_1 = host.handle_input(&key_down(KeyCode::Escape, false), 50, &metrics);
    assert_eq!(esc_1.closed, Some(PARTY_PANEL_HASH));
    assert_eq!(esc_1.opened, None);
    assert!(host.shell().screens().is_empty());

    let esc_2 = host.handle_input(&key_down(KeyCode::Escape, false), 60, &metrics);
    assert_eq!(esc_2.opened, Some(SYSTEM_MENU_HASH));
    assert!(host.shell().has_modal());

    let modal_p = host.handle_input(&key_down(KeyCode::KeyP, false), 70, &metrics);
    assert_eq!(modal_p.opened, None);
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);

    let esc_3 = host.handle_input(&key_down(KeyCode::Escape, false), 80, &metrics);
    assert_eq!(esc_3.closed, Some(SYSTEM_MENU_HASH));

    let enter_res = host.handle_input(&key_down(KeyCode::Enter, false), 90, &metrics);
    assert!(enter_res.consumed);
    assert!(host.shell().has_focused_edit());

    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyP),
        ElementState::Pressed,
        false,
        Some("p"),
        100,
        &metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::KeyP),
        ElementState::Released,
        false,
        None,
        105,
        &metrics,
    );
    assert_eq!(screen_hashes(&host), vec![CHAT_PANEL_HASH]);
    assert_eq!(chat_edit_value(&host).as_deref(), Some("p"));
}

#[test]
fn closed_party_shows_create_and_apply_and_hides_leader_controls() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    bind_local_player(&mut host, 1001, "Hero", 0x0001);
    spawn_aoi_player(&mut host, 2002, "NearbyLeader");

    let open_res = host.handle_input(&key_down(KeyCode::KeyP, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(PARTY_PANEL_HASH));

    let dl = host.draw_list(10, &metrics);
    let texts: Vec<&str> = dl.texts().map(|t| t.text.as_ref()).collect();

    for expected in [
        "PARTY",
        "STATUS: SOLO",
        "NO PARTY MEMBERS",
        "NearbyLeader",
        "CREATE",
        "APPLY",
        "REJECT INV: OFF",
    ] {
        assert!(
            texts.contains(&expected),
            "missing closed text {expected:?} in {texts:?}"
        );
    }

    for hidden in [
        "DISMISS",
        "INVITE",
        "KICK",
        "APPOINT",
        "LEAVE",
        "INDIVIDUAL",
        "LEADER",
        "IN ORDER",
        "FREE",
        "FLAG 0x40: OFF",
        "FLAG 0x40: ON",
    ] {
        assert!(
            !texts.contains(&hidden),
            "unexpected leader/member control {hidden:?}"
        );
    }

    // Clicking leader-only coordinates (loot strip & Kick/Appoint slots) produces no action.
    click_panel(&mut host, 160 + 280, 64 + 254, 20, &metrics);
    click_panel(&mut host, 160 + 100, 64 + 225, 30, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn raw_s2c_0x39_drives_create_member_leader_transitions_and_renders_names() {
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let metrics = FixedMetrics { per_char: 8 };

    bind_local_player(&mut host, 1001, "Hero", 0x0001);
    let _ = host.handle_input(&key_down(KeyCode::KeyP, false), 10, &metrics);

    // sub 2: CreateTeam -> Leader
    feed_team_sync(&mut host, 2, Vec::new());
    let dl_leader = host.draw_list(20, &metrics);
    let leader_texts: Vec<&str> = dl_leader.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "STATUS: LEADER",
        "MEMBERS (1/8)",
        "[L] Hero [ON]",
        "DISMISS",
        "INVITE",
        "KICK",
        "APPOINT",
        "INDIVIDUAL",
        "FLAG 0x40: OFF",
    ] {
        assert!(
            leader_texts.contains(&expected),
            "missing leader text {expected:?} in {leader_texts:?}"
        );
    }
    assert!(!leader_texts.contains(&"CREATE"));
    assert!(!leader_texts.contains(&"APPLY"));

    // sub 0 + sub 11: AddMember Alice + coordinates
    feed_team_sync(
        &mut host,
        0,
        payload_member_event(2002, true, 1, 2, 3, "Alice"),
    );
    feed_team_sync(&mut host, 11, payload_member_pos(&[(2002, 100, 120, 240)]));
    let dl_with_alice = host.draw_list(30, &metrics);
    let alice_texts: Vec<&str> = dl_with_alice.texts().map(|t| t.text.as_ref()).collect();
    assert!(alice_texts.contains(&"MEMBERS (2/8)"));
    assert!(alice_texts.contains(&"Alice [ON] (120,240)"));

    // sub 10: LeaderChanged -> Member
    feed_team_sync(&mut host, 10, payload_id_name(2002, "Alice"));
    let dl_member = host.draw_list(40, &metrics);
    let member_texts: Vec<&str> = dl_member.texts().map(|t| t.text.as_ref()).collect();
    for expected in [
        "STATUS: MEMBER",
        "[L] Alice [ON] (120,240)",
        "Hero [ON]",
        "LEAVE",
        "LOOT: INDIVIDUAL",
    ] {
        assert!(
            member_texts.contains(&expected),
            "missing member text {expected:?} in {member_texts:?}"
        );
    }
    for hidden in ["DISMISS", "KICK", "APPOINT", "INVITE", "FLAG 0x40: OFF"] {
        assert!(!member_texts.contains(&hidden));
    }

    // sub 3: DisbandTeam -> Closed
    feed_team_sync(&mut host, 3, Vec::new());
    let dl_closed = host.draw_list(50, &metrics);
    assert!(dl_closed.texts().any(|t| t.text.as_ref() == "STATUS: SOLO"));
    assert!(dl_closed
        .texts()
        .any(|t| t.text.as_ref() == "NO PARTY MEMBERS"));

    // sub 5: FullSnapshot -> Member with Bob as leader and loot_mode = 3 (FREE)
    feed_team_sync(
        &mut host,
        5,
        payload_full_snapshot(3003, 3, &[(3003, "Bob"), (1001, "Hero")]),
    );
    let dl_snap = host.draw_list(60, &metrics);
    let snap_texts: Vec<&str> = dl_snap.texts().map(|t| t.text.as_ref()).collect();
    assert!(snap_texts.contains(&"STATUS: MEMBER"));
    assert!(snap_texts.contains(&"[L] Bob [ON]"));
    assert!(snap_texts.contains(&"LOOT: FREE"));
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

#[test]
fn disconnected_and_rejected_actions_show_feedback_with_zero_outbound_packets() {
    let metrics = FixedMetrics { per_char: 8 };

    // Part A: Disconnected host -> missing target & disconnected feedback, zero packets.
    {
        let vfs = item_vfs();
        let mut host = world_host(&vfs);
        bind_local_player(&mut host, 1001, "Hero", 0x0001);
        spawn_aoi_player(&mut host, 2002, "Target");
        let _ = host.handle_input(&key_down(KeyCode::KeyP, false), 10, &metrics);

        click_text_button(&mut host, "APPLY", 20, &metrics);
        let dl_missing = host.draw_list(25, &metrics);
        assert!(dl_missing.texts().any(
            |t| t.text.as_ref() == "Select a nearby player first" && t.color == [255, 140, 120]
        ));

        click_text_button(&mut host, "CREATE", 30, &metrics);
        let dl_disc = host.draw_list(35, &metrics);
        assert!(dl_disc
            .texts()
            .any(|t| t.text.as_ref().contains("Disconnected") && t.color == [255, 140, 120]));
        assert!(host
            .world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty());
    }

    // Part B: Connected host -> blocked CreateTeam and invalid self-Kick show banner, zero packets.
    let mut harness = ConnectedWorldHarness::spawn();
    // S2cPlayerNormalSync state_flags bit 0x0800 maps to entity_flags NPC_FLAG_TEAM_CREATE_BLOCKED (0x0080_0000).
    let blocked_flags = 0x0001 | 0x0800;
    harness.send_s2c_and_wait(
        &player_normal_sync_packet(1001, "Hero", blocked_flags),
        |session| {
            session.party_view().role == PartyRoleState::Closed
                && session
                    .sim
                    .world
                    .local_player
                    .and_then(|k| session.sim.world.get(k))
                    .is_some_and(|e| (e.entity_flags & NPC_FLAG_TEAM_CREATE_BLOCKED) != 0)
        },
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);

    let _ = harness
        .host
        .handle_input(&key_down(KeyCode::KeyP, false), harness.now_ms, &metrics);
    click_text_button(&mut harness.host, "CREATE", harness.now_ms + 10, &metrics);
    let dl_blocked = harness.host.draw_list(harness.now_ms + 15, &metrics);
    assert!(dl_blocked
        .texts()
        .any(|t| t.text.as_ref() == "Cannot create party here" && t.color == [255, 140, 120]));
    harness.assert_no_outbound();

    // Clear create-block flag and become Leader; test missing member selection and self-kick guard.
    harness.send_s2c_and_wait(
        &player_normal_sync_packet(1001, "Hero", 0x0001),
        |session| session.sim.world.local_player.is_some(),
    );
    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
        |session| session.party_view().role == PartyRoleState::Leader,
    );

    click_text_button(&mut harness.host, "KICK", harness.now_ms + 20, &metrics);
    let dl_no_member = harness.host.draw_list(harness.now_ms + 25, &metrics);
    assert!(dl_no_member
        .texts()
        .any(|t| t.text.as_ref() == "Select a party member first"));
    harness.assert_no_outbound();

    click_text_button(
        &mut harness.host,
        "[L] Hero [ON]",
        harness.now_ms + 30,
        &metrics,
    );
    click_text_button(&mut harness.host, "KICK", harness.now_ms + 40, &metrics);
    let dl_self_kick = harness.host.draw_list(harness.now_ms + 45, &metrics);
    assert!(dl_self_kick
        .texts()
        .any(|t| t.text.as_ref() == "Invalid party target" && t.color == [255, 140, 120]));
    harness.assert_no_outbound();
}

#[test]
fn connected_party_buttons_and_prompt_accept_emit_exact_c2s_0x2a_frames() {
    let mut harness = ConnectedWorldHarness::spawn();
    let metrics = FixedMetrics { per_char: 8 };

    harness.send_s2c_and_wait(
        &player_normal_sync_packet(1001, "Hero", 0x0001),
        |session| session.party_view().role == PartyRoleState::Closed,
    );
    assert_eq!(harness.pump_outbound()[..2], [0x3c, 0x00]);
    spawn_aoi_player(&mut harness.host, 2002, "Peer");

    let open_res =
        harness
            .host
            .handle_input(&key_down(KeyCode::KeyP, false), harness.now_ms, &metrics);
    assert_eq!(open_res.opened, Some(PARTY_PANEL_HASH));

    // 1. CREATE -> C2S 0x2a sub 0
    click_text_button(&mut harness.host, "CREATE", harness.now_ms + 10, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    // 2. REJECT INV toggle -> C2S 0x2a sub 11 (true), then back off (false)
    click_text_button(
        &mut harness.host,
        "REJECT INV: OFF",
        harness.now_ms + 20,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 11, 0, 0, 0, 0, 1, 0, 0, 0]
    );
    click_text_button(
        &mut harness.host,
        "REJECT INV: ON",
        harness.now_ms + 30,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 11, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    // 3. Select Peer and APPLY -> C2S 0x2a sub 4
    click_text_button(&mut harness.host, "Peer", harness.now_ms + 40, &metrics);
    click_text_button(&mut harness.host, "APPLY", harness.now_ms + 50, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 4, 0xd2, 0x07, 0x00, 0x00, 0, 0, 0, 0]
    );

    // 4. Incoming invite prompt (S2C 0x39 sub 4) -> ACCEPT emits C2S 0x2a sub 6
    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(
            4,
            payload_invite_received(3003, "Inviter"),
        )),
        |session| session.party_view().pending_invites.len() == 1,
    );
    let dl_invite = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl_invite
        .texts()
        .any(|t| t.text.as_ref() == "INVITE: Inviter"));
    click_text_button(&mut harness.host, "ACCEPT", harness.now_ms + 60, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 6, 0xbb, 0x0b, 0x00, 0x00, 1, 0, 0, 0]
    );

    // 5. Become Leader via S2C 0x39 sub 2; INVITE, prompt APPLY ACCEPT, loot mode, flag 0x40, KICK, APPOINT, DISMISS
    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
        |session| session.party_view().role == PartyRoleState::Leader,
    );

    click_text_button(&mut harness.host, "Peer", harness.now_ms + 70, &metrics);
    click_text_button(&mut harness.host, "INVITE", harness.now_ms + 80, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 3, 0xd2, 0x07, 0x00, 0x00, 0, 0, 0, 0]
    );

    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(7, payload_id_name(4004, "Applicant"))),
        |session| session.party_view().pending_applies.len() == 1,
    );
    let dl_apply = harness.host.draw_list(harness.now_ms, &metrics);
    assert!(dl_apply
        .texts()
        .any(|t| t.text.as_ref() == "APPLY: Applicant"));
    click_text_button(&mut harness.host, "ACCEPT", harness.now_ms + 90, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 7, 0xa4, 0x0f, 0x00, 0x00, 1, 0, 0, 0]
    );

    click_text_button(
        &mut harness.host,
        "IN ORDER",
        harness.now_ms + 100,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 10, 0, 0, 0, 0, 2, 0, 0, 0]
    );

    click_text_button(
        &mut harness.host,
        "FLAG 0x40: OFF",
        harness.now_ms + 110,
        &metrics,
    );
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 12, 0, 0, 0, 0, 1, 0, 0, 0]
    );

    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(
            0,
            payload_member_event(2002, true, 1, 2, 3, "Peer"),
        )),
        |session| session.party_view().members.len() == 2,
    );

    click_text_button(
        &mut harness.host,
        "Peer [ON]",
        harness.now_ms + 120,
        &metrics,
    );
    click_text_button(&mut harness.host, "KICK", harness.now_ms + 130, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 8, 0xd2, 0x07, 0x00, 0x00, 0, 0, 0, 0]
    );

    click_text_button(&mut harness.host, "APPOINT", harness.now_ms + 140, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 9, 0xd2, 0x07, 0x00, 0x00, 0, 0, 0, 0]
    );

    click_text_button(&mut harness.host, "DISMISS", harness.now_ms + 150, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 2, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    // 6. Disband via sub 3, then Member state via S2C 0x39 sub 5 -> LEAVE emits C2S 0x2a sub 5
    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(3, Vec::new())),
        |session| session.party_view().role == PartyRoleState::Closed,
    );
    harness.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(
            5,
            payload_full_snapshot(3003, 0, &[(3003, "Bob"), (1001, "Hero")]),
        )),
        |session| session.party_view().role == PartyRoleState::Member,
    );
    click_text_button(&mut harness.host, "LEAVE", harness.now_ms + 160, &metrics);
    assert_eq!(
        harness.pump_outbound(),
        vec![0x2a, 5, 0, 0, 0, 0, 0, 0, 0, 0]
    );
}
