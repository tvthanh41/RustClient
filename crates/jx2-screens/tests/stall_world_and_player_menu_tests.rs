use std::net::SocketAddr;
use std::path::Path;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{BuyerStallStage, GameSession};
use jx2_item::{ItemKey, ROOM_STALL_BUY};
use jx2_nav::ReconcileEvent;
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
use jx2_protocol::npc::{NpcCommandKind, NpcMinFlags};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sTradeCmd, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cNpcMinSync,
    S2cOpenUiSync, S2cStallAdvSync, S2cSyncWorld, S2cTeamSync, ServerPacket, TeamSubCmd,
};
use jx2_render::{IsometricCamera, WorldMpsCoord};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    startup_fonts, world_item_layouts, ScreenHost, WorldBootstrap, LEGACY_CHAT_PANEL_HASH,
    PLAYER_SOCIAL_MENU_DRAW_TAG,
};
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_social::PartyRoleState;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead_with_offset, NpcKind, RegionCoord, StallBannerHitBox, WorldSimulation,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};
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
const STALL_BUY_PANEL_HASH: u32 = 0x4A58_3512;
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

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.encode_s2c(pkt).expect("encode S2C").to_vec()
}

fn decode_c2s(bytes: &[u8]) -> ClientPacket {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher.decode_c2s(bytes).expect("decode C2S")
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

fn spawn_remote_player_offset(
    host: &mut ScreenHost,
    dw_id: u32,
    name: &str,
    dx_cells: i32,
    dy_cells: i32,
) {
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
    entity.spatial.cell_x = entity.spatial.cell_x.saturating_add(dx_cells);
    entity.spatial.cell_y = entity.spatial.cell_y.saturating_add(dy_cells);
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn remote player");
}

fn synced_camera(host: &mut ScreenHost) -> IsometricCamera {
    let session = host.world_session_mut().expect("world session");
    let mut camera = IsometricCamera::new(VIEWPORT.0, VIEWPORT.1);
    let local_key = session.sim.world.local_player.expect("local player");
    let local = session.sim.world.get(local_key).expect("local entity");
    let pos = local.mps_pos();
    camera.look_at(pos.x, pos.y, None);
    camera.focus_z = local.map_z;
    camera
}

fn remote_stall_banner_hitbox(host: &mut ScreenHost, dw_id: u32) -> StallBannerHitBox {
    let camera = synced_camera(host);
    let session = host.world_session_mut().expect("world session");
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("remote player key");
    let offset = session.reconciler.offset(dw_id);
    let overlay = build_overhead_with_offset(
        &session.sim.world,
        key,
        &camera,
        &session.sim.palette,
        &session.sim.overhead_options,
        offset,
    )
    .expect("overhead overlay");
    overlay.stall_banner_hit.expect("stall_banner_hit")
}

fn remote_player_screen_point(host: &mut ScreenHost, dw_id: u32) -> (f64, f64) {
    let camera = synced_camera(host);
    let session = host.world_session_mut().expect("world session");
    let key = session
        .sim
        .world
        .get_by_dw_id(dw_id)
        .expect("remote player key");
    let entity = session.sim.world.get(key).expect("remote player");
    let pos = entity.mps_pos();
    let screen = camera.world_to_screen(WorldMpsCoord::new(pos.x, pos.y, entity.map_z));
    (f64::from(screen.x), f64::from(screen.y - 20.0))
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

fn ctrl_right_click_at(
    host: &mut ScreenHost,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    let device_id = DeviceId::dummy();
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms + 1,
        metrics,
    );
    let res = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: WinitMouseButton::Right,
        },
        now_ms + 2,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: WinitMouseButton::Right,
        },
        now_ms + 3,
        metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        now_ms + 4,
        metrics,
    );
    res
}

fn left_click_at(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    let pos = (x as f32, y as f32);
    let down = host.handle_input(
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
    down
}

fn press_escape(host: &mut ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> jx2_ui::ShellResult {
    let down = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Escape),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::Escape),
        ElementState::Released,
        false,
        None,
        now_ms + 5,
        metrics,
    );
    down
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

fn find_menu_label_center(
    host: &ScreenHost,
    label: &str,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> (i32, i32) {
    let dl = host.draw_list(now_ms, metrics);
    let cmd = dl
        .texts()
        .find(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG && t.text.as_ref() == label)
        .unwrap_or_else(|| panic!("expected player menu label {label:?} in draw_list"));
    let c = cmd.rect.center();
    (c.x, c.y)
}

fn menu_labels(host: &ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> Vec<String> {
    host.draw_list(now_ms, metrics)
        .texts()
        .filter(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG)
        .map(|t| t.text.to_string())
        .collect()
}

fn chat_input_text(host: &ScreenHost) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == CHAT_PANEL_HASH || s.hash == LEGACY_CHAT_PANEL_HASH)?;
    let id = screen
        .tree
        .find("ChatInputEdit")
        .or_else(|| screen.tree.find("InputEdit"))?;
    Some(screen.edit_value(id))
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
            assert_eq!(frame.first(), Some(&0x20), "unexpected C2S packet emitted");
        }
    }

    fn bind_hero(&mut self) {
        self.send_s2c_and_wait(&player_normal_sync_packet(101, HERO_A_NAME, 100_000), |s| {
            s.sim.world.local_player.is_some()
        });
        assert!(matches!(
            self.recv_c2s_packet(),
            ClientPacket::BoxOperation(pkt) if pkt.op_code == 0
        ));
    }
}

#[test]
fn world_stall_banner_left_click_emits_c2s_0x44_and_opens_kui_stall() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero();
    spawn_remote_player_offset(&mut h.host, 202, "SellerThuoc", 2, 0);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&min_sync_stall(202, 1), |s| {
        s.sim.world.entity_stall_state(202) == Some(1)
    });
    h.send_s2c_and_wait(
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(202, "Tiệm Thuốc")),
        |s| s.sim.world.entity_stall_banner(202) == Some("Tiệm Thuốc"),
    );

    let hit = remote_stall_banner_hitbox(&mut h.host, 202);
    let click_x = (hit.left + hit.right) / 2;
    let click_y = (hit.top + hit.bottom) / 2;
    assert!(hit.contains(click_x, click_y));

    let res = left_click_at(&mut h.host, click_x, click_y, h.now_ms, &metrics);
    assert!(res.consumed, "stall banner LeftClick must be consumed");

    match h.recv_c2s_packet() {
        ClientPacket::StallViewStall(pkt) => assert_eq!(pkt.seller_dw_id, 202),
        other => panic!("expected C2sStallViewStall (C2S 0x44), got {other:?}"),
    }
    h.assert_no_c2s_packet();

    // Feed S2C 0x31(room=9) + S2C 0x32 sub 0x07 (UI_ID_STALL=0x000e, param=1) -> opens KUiStall.
    h.send_s2c_and_wait(&item_sync(9001, 77, ROOM_STALL_BUY, 0, 0, 12_500), |s| {
        s.buyer_stall_view().items.len() == 1
    });
    h.send_s2c_and_wait(
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
        |s| matches!(s.buyer_stall_view().stage, BuyerStallStage::Browsing { .. }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    assert!(screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));
    let texts = draw_texts(&h.host, h.now_ms, &metrics);
    assert!(
        texts.iter().any(|t| t.contains("Tiệm Thuốc")),
        "expected KUiStall to display stall banner 'Tiệm Thuốc', got {texts:?}"
    );
}

#[test]
fn ctrl_right_click_player_menu_dispatches_leader_actions_escape_and_despawn_clear() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero();
    spawn_remote_player_offset(&mut h.host, 202, "PlayerName", 2, 0);
    let metrics = FixedMetrics { per_char: 8 };

    h.send_s2c_and_wait(&min_sync_stall(202, 1), |s| {
        s.sim.world.entity_stall_state(202) == Some(1)
    });
    h.send_s2c_and_wait(
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(202, "Tiệm Thuốc")),
        |s| s.sim.world.entity_stall_banner(202) == Some("Tiệm Thuốc"),
    );

    // Promote local player to party leader via S2C 0x39 sub 2.
    h.send_s2c_and_wait(
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
        |s| s.party_view().role == PartyRoleState::Leader,
    );

    let (px, py) = remote_player_screen_point(&mut h.host, 202);

    // 1. Ctrl + RightClick -> "Mật" prefills "/PlayerName ".
    let open_res = ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics);
    assert!(open_res.consumed);
    let labels = menu_labels(&h.host, h.now_ms, &metrics);
    assert!(labels.iter().any(|l| l == "Mật"));
    assert!(labels.iter().any(|l| l == "Tổ đội"));
    assert!(labels.iter().any(|l| l == "Giao dịch"));
    assert!(labels.iter().any(|l| l == "Xem sạp"));

    let (wx, wy) = find_menu_label_center(&h.host, "Mật", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, wx, wy, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h.host, h.now_ms, &metrics).is_empty());
    assert_eq!(chat_input_text(&h.host).as_deref(), Some("/PlayerName "));
    h.assert_no_c2s_packet();

    // Blur chat input via Escape before testing menu Escape dismiss later.
    h.now_ms += 16;
    let _ = press_escape(&mut h.host, h.now_ms, &metrics);

    // 2. Ctrl + RightClick -> "Giao dịch" emits C2S 0x34 (TradeApplyStart).
    h.now_ms += 16;
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    let (tx, ty) = find_menu_label_center(&h.host, "Giao dịch", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, tx, ty, h.now_ms, &metrics).consumed);
    match h.recv_c2s_packet() {
        ClientPacket::Trade(C2sTradeCmd::ApplyStart(pkt)) => assert_eq!(pkt.target_player_id, 202),
        other => panic!("expected C2sTradeApplyStart (C2S 0x34), got {other:?}"),
    }

    // 3. Ctrl + RightClick -> "Tổ đội" as leader emits C2S 0x2a (InviteJoin).
    h.now_ms += 16;
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    let (ix, iy) = find_menu_label_center(&h.host, "Tổ đội", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, ix, iy, h.now_ms, &metrics).consumed);
    match h.recv_c2s_packet() {
        ClientPacket::Team(pkt) => {
            assert_eq!(pkt.sub_cmd, TeamSubCmd::InviteJoin);
            assert_eq!(pkt.param1, 202);
        }
        other => panic!("expected C2sTeamCmd InviteJoin (C2S 0x2a), got {other:?}"),
    }

    // 4. Ctrl + RightClick -> "Xem sạp" emits C2S 0x44 (StallViewStall).
    h.now_ms += 16;
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    let (sx, sy) = find_menu_label_center(&h.host, "Xem sạp", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, sx, sy, h.now_ms, &metrics).consumed);
    match h.recv_c2s_packet() {
        ClientPacket::StallViewStall(pkt) => assert_eq!(pkt.seller_dw_id, 202),
        other => panic!("expected C2sStallViewStall (C2S 0x44), got {other:?}"),
    }

    // 5. Ctrl + RightClick -> Escape dismisses menu without opening System Menu.
    h.now_ms += 16;
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    assert!(!menu_labels(&h.host, h.now_ms, &metrics).is_empty());
    h.now_ms += 16;
    let esc_res = press_escape(&mut h.host, h.now_ms, &metrics);
    assert!(esc_res.consumed);
    assert!(menu_labels(&h.host, h.now_ms, &metrics).is_empty());
    assert!(!screen_hashes(&h.host).contains(&SYSTEM_MENU_HASH));
    h.assert_no_c2s_packet();

    // 6. Ctrl + RightClick -> AOI despawn + tick clears menu.
    h.now_ms += 16;
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    assert!(!menu_labels(&h.host, h.now_ms, &metrics).is_empty());
    let key = h
        .host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .get_by_dw_id(202)
        .expect("entity key");
    let _ = h
        .host
        .world_session_mut()
        .expect("session")
        .sim
        .world
        .remove_entity(key);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(menu_labels(&h.host, h.now_ms, &metrics).is_empty());
}

#[test]
fn ctrl_right_click_solo_player_party_action_emits_apply_join() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero();
    spawn_remote_player_offset(&mut h.host, 303, "LeaderB", 2, 0);
    let metrics = FixedMetrics { per_char: 8 };

    assert_eq!(
        h.host
            .world_session_mut()
            .expect("session")
            .party_view()
            .role,
        PartyRoleState::Closed
    );

    let (px, py) = remote_player_screen_point(&mut h.host, 303);
    assert!(ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics).consumed);
    let labels = menu_labels(&h.host, h.now_ms, &metrics);
    assert!(labels.iter().any(|l| l == "Mật"));
    assert!(labels.iter().any(|l| l == "Tổ đội"));
    assert!(labels.iter().any(|l| l == "Giao dịch"));
    assert!(!labels.iter().any(|l| l == "Xem sạp"));

    let (ax, ay) = find_menu_label_center(&h.host, "Tổ đội", h.now_ms, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, ax, ay, h.now_ms, &metrics).consumed);
    match h.recv_c2s_packet() {
        ClientPacket::Team(pkt) => {
            assert_eq!(pkt.sub_cmd, TeamSubCmd::ApplyJoin);
            assert_eq!(pkt.param1, 303);
        }
        other => panic!("expected C2sTeamCmd ApplyJoin (C2S 0x2a), got {other:?}"),
    }
}

#[test]
fn left_click_stalling_player_body_inspects_stall_and_non_stalling_body_does_not() {
    let mut h = ConnectedWorldHarness::spawn();
    h.bind_hero();
    let metrics = FixedMetrics { per_char: 8 };

    // 1. Non-stalling remote player body (stall_state == 0) emits zero C2S 0x44 packets
    //    and does not swallow clicking an NPC behind them.
    spawn_remote_player_offset(&mut h.host, 303, "Bystander", 0, 2);
    let (px_303, py_303) = remote_player_screen_point(&mut h.host, 303);
    let miss_res = left_click_at(
        &mut h.host,
        px_303.round() as i32,
        py_303.round() as i32,
        h.now_ms,
        &metrics,
    );
    assert!(!miss_res.consumed);
    h.assert_no_c2s_packet();

    {
        let session = h.host.world_session_mut().expect("world session");
        let local_key = session.sim.world.local_player.expect("local player");
        let mut npc = session
            .sim
            .world
            .get(local_key)
            .expect("local entity")
            .clone();
        npc.dw_id = 404;
        npc.kind = NpcKind::Dialoger;
        npc.name = "VendorNpc".to_owned();
        npc.spatial.cell_y = npc.spatial.cell_y.saturating_add(2);
        session.sim.world.spawn_entity(npc).expect("spawn npc");
    }
    h.now_ms += 16;
    let npc_res = left_click_at(
        &mut h.host,
        px_303.round() as i32,
        py_303.round() as i32,
        h.now_ms,
        &metrics,
    );
    assert!(
        npc_res.consumed,
        "NPC behind non-stalling player must stay clickable"
    );
    match h.recv_c2s_packet() {
        ClientPacket::NpcCommandSync(pkt) => {
            assert_eq!(pkt.cmd_kind, NpcCommandKind::Target);
            assert_eq!(pkt.param_x, 404);
        }
        other => panic!("expected C2sNpcCommandSync talk (C2S 0x23), got {other:?}"),
    }
    h.assert_no_c2s_packet();

    // 2. Stalling remote player body with empty secondary_name (stall_banner_hit == None)
    //    emits C2S 0x44 with zero movement packets and opens KUiStall on reply.
    spawn_remote_player_offset(&mut h.host, 202, "SellerBody", 2, 0);
    h.send_s2c_and_wait(&min_sync_stall(202, 1), |s| {
        s.sim.world.entity_stall_state(202) == Some(1)
    });
    {
        let camera = synced_camera(&mut h.host);
        let session = h.host.world_session_mut().expect("world session");
        let key = session
            .sim
            .world
            .get_by_dw_id(202)
            .expect("stalling player key");
        let offset = session.reconciler.offset(202);
        let overlay = build_overhead_with_offset(
            &session.sim.world,
            key,
            &camera,
            &session.sim.palette,
            &session.sim.overhead_options,
            offset,
        )
        .expect("overhead overlay");
        assert!(
            overlay.stall_banner_hit.is_none(),
            "empty secondary_name must yield stall_banner_hit == None"
        );
    }

    let (px_202, py_202) = remote_player_screen_point(&mut h.host, 202);
    h.now_ms += 16;
    let body_res = left_click_at(
        &mut h.host,
        px_202.round() as i32,
        py_202.round() as i32,
        h.now_ms,
        &metrics,
    );
    assert!(
        body_res.consumed,
        "stalling player body LeftClick must be consumed"
    );

    match h.recv_c2s_packet() {
        ClientPacket::StallViewStall(pkt) => assert_eq!(pkt.seller_dw_id, 202),
        other => panic!("expected C2sStallViewStall (C2S 0x44), got {other:?}"),
    }
    h.assert_no_c2s_packet();

    h.send_s2c_and_wait(&item_sync(9002, 77, ROOM_STALL_BUY, 0, 0, 15_000), |s| {
        s.buyer_stall_view().items.len() == 1
    });
    h.send_s2c_and_wait(
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
        |s| matches!(s.buyer_stall_view().stage, BuyerStallStage::Browsing { .. }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(screen_hashes(&h.host).contains(&STALL_BUY_PANEL_HASH));
}

#[test]
fn pick_world_other_player_follows_reconciler_offset() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    let metrics = FixedMetrics { per_char: 8 };

    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    let local_sync = encode_s2c(&player_normal_sync_packet(101, HERO_A_NAME, 0));
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&sync_world));
        assert!(session.feed_network_frame(&local_sync));
        let _ = session.drain_outbound_packets();
    }

    spawn_remote_player_offset(&mut host, 202, "DriftedSeller", 2, 0);
    let stall_sync = encode_s2c(&min_sync_stall(202, 1));
    {
        let session = host.world_session_mut().expect("world session");
        assert!(session.feed_network_frame(&stall_sync));
        let _ = session.drain_outbound_packets();
    }

    let (unshifted_x, unshifted_y) = remote_player_screen_point(&mut host, 202);
    let shifted_pt = {
        let camera = synced_camera(&mut host);
        let session = host.world_session_mut().expect("world session");
        session
            .reconciler
            .apply_event(ReconcileEvent::smooth_drift(202, (0, 0), (-192, -192)));
        let offset = session.reconciler.offset(202);
        let key = session.sim.world.get_by_dw_id(202).expect("remote key");
        let entity = session.sim.world.get(key).expect("remote entity");
        let pos = entity.mps_pos();
        let screen = camera.world_to_screen(WorldMpsCoord::new(
            pos.x.saturating_add(offset.0.round() as i32),
            pos.y.saturating_add(offset.1.round() as i32),
            entity.map_z,
        ));
        (f64::from(screen.x), f64::from(screen.y - 20.0))
    };

    // Clicking the unshifted authoritative position must miss once visual drift is active.
    let miss_menu = ctrl_right_click_at(&mut host, unshifted_x, unshifted_y, 20, &metrics);
    assert!(!miss_menu.consumed);
    assert!(menu_labels(&host, 20, &metrics).is_empty());

    let miss_body = left_click_at(
        &mut host,
        unshifted_x.round() as i32,
        unshifted_y.round() as i32,
        30,
        &metrics,
    );
    assert!(!miss_body.consumed);

    // Clicking the reconciler-offset position hits both Ctrl+RightClick menu and LeftClick body pick.
    let hit_menu = ctrl_right_click_at(&mut host, shifted_pt.0, shifted_pt.1, 40, &metrics);
    assert!(hit_menu.consumed);
    let labels = menu_labels(&host, 40, &metrics);
    assert!(labels.iter().any(|l| l == "Mật"), "got {labels:?}");
    assert!(labels.iter().any(|l| l == "Xem sạp"), "got {labels:?}");
    assert!(press_escape(&mut host, 50, &metrics).consumed);

    let hit_body = left_click_at(
        &mut host,
        shifted_pt.0.round() as i32,
        shifted_pt.1.round() as i32,
        60,
        &metrics,
    );
    assert!(hit_body.consumed);
}
