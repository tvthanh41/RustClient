#[path = "support/front_end_skin.rs"]
mod front_end_skin;
#[path = "support/project_ui.rs"]
mod project_ui;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::{ROOM_BAG, ROOM_EQUIP};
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
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cQuickBarSync, S2cSyncWorld,
    ServerPacket,
};
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{startup_fonts, ScreenHost, WorldBootstrap};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::options::OPTIONS_SCREEN_HASH;
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::layout::RawValue;
use jx2_ui::render::{FontMetrics, SpriteKey, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{F3_EQUIPMENT_HASH, F4_INVENTORY_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

use front_end_skin::{assert_archived_panel, write_front_end_skin};
use project_ui::{solid_sprite, ProjectUiFixture};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const F5_SKILLS_HASH: u32 = 0x4A58_3505;
const EQUIPMENT_SKIN: &[u8] =
    b"[Main]\n._WndType=WndWindow\nLeft=170\nTop=40\nWidth=270\nHeight=330\n\
[Title]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=220\nHeight=20\n$Text=Equipment\n\
[EquipSlot2]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=136\nTop=38\nWidth=52\nHeight=30\n";
const INVENTORY_SKIN: &[u8] = b"[Main]\n._WndType=WndWindow\nLeft=20\nTop=40\nWidth=150\nHeight=370\n\
[Title]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=118\nHeight=20\n$Text=Inventory\n\
[ItemGrid]\n._WndType=WndRoomMatrix\n._Parent=Main\nLeft=16\nTop=38\nWidth=118\nHeight=286\nHUnits=5\nVUnits=12\nUnitBorder=2\n";
const SKILLS_SKIN: &[u8] = b"[Main]\n._WndType=WndWindow\nLeft=330\nTop=96\nWidth=256\nHeight=240\n\
[Title]\n._WndType=WndText\n._Parent=Main\nLeft=12\nTop=8\nWidth=232\nHeight=20\n$Text=LEARNED SKILLS\n";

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

#[test]
fn only_the_selected_role_enters_when_the_game_peer_is_ready() {
    let rt = build_runtime();
    let closed_port = closed_loopback_port();

    let game_listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game listener");
    let live_game_port = game_listener.local_addr().expect("game addr").port();

    let (enter_tx, enter_rx) = mpsc::channel::<String>();
    let (first_inbound_seen_tx, first_inbound_seen_rx) = tokio::sync::oneshot::channel::<()>();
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

        first_inbound_seen_rx
            .await
            .expect("client observed first inbound QuickBarSync");

        for skill_id in [7002u32, 7003u32] {
            let qb_pkt = ServerPacket::QuickBarSync(S2cQuickBarSync::new(qb_slot, skill_id));
            let qb_bytes = dispatcher.encode_s2c(&qb_pkt).expect("encode QuickBarSync");
            peer_writer
                .write_packet(BytesMut::from(&qb_bytes[..]))
                .await
                .expect("send ordered QuickBarSync");
        }

        let frame1 = peer_reader.read_packet().await.expect("read outbound 1");
        let frame2 = peer_reader.read_packet().await.expect("read outbound 2");
        received_both_tx
            .send(())
            .expect("signal outbound frames received");
        let eof = peer_reader.read_packet().await;
        assert!(
            matches!(eof, Err(TransportError::ConnectionReset)),
            "expected EOF (ConnectionReset) after disconnect_active_sessions, got {eof:?}"
        );

        (frame1.to_vec(), frame2.to_vec())
    });

    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let realms = vec![RealmEntry {
        id: "r1".to_string(),
        name: "TEST REALM".to_string(),
        addr: bishop_addr,
    }];
    let project_ui = ProjectUiFixture::new();
    let badge = SpriteKey::from_path(r"\project-ui\world-badge.spr", 0);
    let item_icon = SpriteKey::from_path(r"\project-ui\items\0-0-1.spr", 0);
    let skill_icon = SpriteKey::from_path(r"\project-ui\skills\42.spr", 0);
    let corrupt_icon = SpriteKey::from_path(r"\project-ui\skills\43.spr", 0);
    let bar_skin = SpriteKey::from_path(r"\project-ui\quickbar-slot.spr", 0);
    let chat_layout = br"
[Main]
._WndType=WndWindow
Left=440
Top=430
Width=360
Height=160

[ChatInputEdit]
._WndType=WndEdit
._Parent=Main
Left=78
Top=132
Width=272
Height=20
Font=12
MaxLen=128

[WorldBadge]
._WndType=WndImage
._Parent=Main
Left=2
Top=2
Image=\project-ui\world-badge.spr
";
    write_front_end_skin(
        &project_ui,
        &[
            (
                SYSTEM_MENU_HASH,
                include_bytes!("../src/layouts/system_menu.ini"),
            ),
            (
                OPTIONS_SCREEN_HASH,
                include_bytes!("../src/layouts/options.ini"),
            ),
            (F3_EQUIPMENT_HASH, EQUIPMENT_SKIN),
            (F4_INVENTORY_HASH, INVENTORY_SKIN),
            (F5_SKILLS_HASH, SKILLS_SKIN),
        ],
        &[
            (0x4A58_350C, chat_layout),
            (badge.hash, &solid_sprite(3, [35, 180, 90])),
            (item_icon.hash, &solid_sprite(5, [150, 195, 240])),
            (skill_icon.hash, &solid_sprite(6, [190, 160, 245])),
            (corrupt_icon.hash, b"invalid sprite"),
            (bar_skin.hash, &solid_sprite(4, [30, 50, 75])),
        ],
    );
    let mut host = ScreenHost::with_project_ui((800, 600), realms, None, Some(project_ui.path()))
        .expect("host with project UI");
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
    let world_draw = host.draw_list(now_ms, &metrics);
    let quad = world_draw.quads().find(|quad| quad.key == badge).unwrap();
    assert_eq!(quad.dst, jx2_ui::RectI::new(442, 432, 3, 3));
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    assert!(host.fill_sprite_atlas(&mut atlas, &world_draw).unwrap());
    assert_eq!(atlas.entry(badge).unwrap().width, 3);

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
    let escape = InputEvent::KeyDown {
        code: AppKeyCode::Escape,
        is_repeat: false,
    };
    now_ms += 16;
    assert_eq!(
        host.handle_input(&escape, now_ms, &metrics).opened,
        Some(SYSTEM_MENU_HASH)
    );
    assert_archived_panel(&host, now_ms, &metrics, SYSTEM_MENU_HASH, "SYSTEM MENU");
    now_ms += 16;
    click_at(&mut host, 400.0, 272.0, now_ms, &metrics);
    assert_archived_panel(&host, now_ms, &metrics, OPTIONS_SCREEN_HASH, "OPTIONS");
    now_ms += 16;
    click_at(&mut host, 465.0, 265.0, now_ms, &metrics);
    let draw = host.draw_list(now_ms, &metrics);
    assert!(draw.texts().any(|text| text.text.as_ref() == "VOLUME: 90"));
    assert!(draw.quads().any(|quad| {
        quad.dst == jx2_ui::RectI::new(236, 285, 273, 4) && quad.tint == [112, 225, 198, 255]
    }));
    now_ms += 16;
    assert_eq!(
        host.handle_input(&escape, now_ms, &metrics).closed,
        Some(OPTIONS_SCREEN_HASH)
    );
    now_ms += 16;
    assert_eq!(
        host.handle_input(&escape, now_ms, &metrics).closed,
        Some(SYSTEM_MENU_HASH)
    );

    {
        let session = host.world_session_mut().unwrap();
        let mut dispatcher = ProtocolDispatcher::new();
        for (id, coord) in [
            (101, ItemGridCoord::new(ROOM_BAG, 0, 0)),
            (102, ItemGridCoord::new(ROOM_EQUIP, 0, 2)),
        ] {
            let item = S2cItemSync::new(id, 0, 0, 1, 1, 0, coord);
            let frame = dispatcher
                .encode_s2c(&ServerPacket::ItemSync(Box::new(item)))
                .unwrap();
            assert!(session.feed_network_frame(&frame));
        }
        for id in [42, 43] {
            session.sim.world.local_skills.apply_learned_level(id, 3);
        }
        session.assign_quickbar(0, 2, 4, 0, 42).unwrap();
        session.assign_quickbar(0, 3, 4, 0, 43).unwrap();
        let _ = session.drain_outbound_packets();
    }

    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(F4_INVENTORY_HASH));
    assert_archived_panel(&host, now_ms, &metrics, F4_INVENTORY_HASH, "Inventory");
    for (code, hash, title) in [
        (AppKeyCode::F3, F3_EQUIPMENT_HASH, "Equipment"),
        (AppKeyCode::F5, F5_SKILLS_HASH, "LEARNED SKILLS"),
    ] {
        now_ms += 16;
        let result = host.handle_input(
            &InputEvent::KeyDown {
                code,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
        assert_eq!(result.opened, Some(hash));
        assert_archived_panel(&host, now_ms, &metrics, hash, title);
    }
    let draw = host.draw_list(now_ms, &metrics);
    for (key, dst) in [
        (item_icon, jx2_ui::RectI::new(36, 78, 22, 22)),
        (item_icon, jx2_ui::RectI::new(306, 78, 52, 30)),
        (skill_icon, jx2_ui::RectI::new(346, 134, 20, 20)),
        (skill_icon, jx2_ui::RectI::new(109, 553, 30, 30)),
        (bar_skin, jx2_ui::RectI::new(16, 548, 40, 40)),
        (
            SpriteKey::from_path(r"\project-ui\icons\skill.spr", 0),
            jx2_ui::RectI::new(153, 553, 30, 30),
        ),
    ] {
        assert!(
            draw.quads().any(|quad| quad.key == key && quad.dst == dst),
            "{key:?} at {dst:?}"
        );
    }
    assert!(!draw.quads().any(|quad| quad.key == corrupt_icon));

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
