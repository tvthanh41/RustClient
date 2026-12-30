//! Shared fixtures for legacy economy screen tests (`economy_legacy_skin_tests`
//! and `economy_legacy_interactions_tests`).

use std::{
    cell::RefCell,
    net::SocketAddr,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::ItemKey;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_CREATE_ROLE_RESULT_SIZE, BISHOP_LOGIN_BODY_LENGTH,
    BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_CREATE_ROLE,
    BISHOP_OPCODE_CREATE_ROLE_RESULT, BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN,
    BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_LIST_HEADER_SIZE,
    BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sExtendChat, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cSyncWorld,
    ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source as open_shared_legacy_sprite_source, ScreenHost,
    WorldBootstrap,
};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_text::font::FontSet;
use jx2_ui::render::{FontMetrics, PakSpriteSource, SpriteKey, SpriteSource};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

pub const LOCAL_DW_ID: u32 = 1001;
pub const PARTNER_DW_ID: u32 = 2002;

pub struct LegacyEconomyHarness {
    pub _rt: Runtime,
    pub host: ScreenHost,
    pub source: Rc<RefCell<PakSpriteSource>>,
    pub fonts: FontSet,
    pub c2s_rx: mpsc::Receiver<ClientPacket>,
    pub now_ms: u32,
}

pub fn legacy_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("JX2_TEST_DATA_DIR") {
        let path = PathBuf::from(dir);
        if path.join("ui.pak").exists() {
            return Some(path);
        }
    }
    let default = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    default.join("ui.pak").exists().then_some(default)
}

pub fn open_legacy_sprite_source(data_dir: &Path) -> Rc<RefCell<PakSpriteSource>> {
    open_shared_legacy_sprite_source(data_dir)
        .expect("open legacy sprite source")
        .expect("legacy sprite source present")
}

pub fn full_world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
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

fn build_create_role_result_body(success: bool) -> [u8; BISHOP_CREATE_ROLE_RESULT_SIZE] {
    let mut body = [0u8; BISHOP_CREATE_ROLE_RESULT_SIZE];
    body[0] = BISHOP_OPCODE_CREATE_ROLE_RESULT;
    body[0x25..0x27].copy_from_slice(&(u16::from(success)).to_le_bytes());
    body
}

fn build_enter_game_info_body(role_name: &str, game_port: u16) -> [u8; 59] {
    let mut body = [0u8; 59];
    body[0] = BISHOP_OPCODE_ENTER_GAME;
    let bytes = role_name.as_bytes();
    let len = bytes.len().min(32);
    body[1..1 + len].copy_from_slice(&bytes[..len]);
    body[33..37].copy_from_slice(&1u32.to_le_bytes());
    body[37..41].copy_from_slice(&9u32.to_le_bytes());
    body[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
    body[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
    body[53..57].copy_from_slice(&[127, 0, 0, 1]);
    body[57..59].copy_from_slice(&game_port.to_le_bytes());
    body
}

async fn send_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_next_c2s_frame(stream: &mut TcpStream, framer: &mut PacketFramer) -> Option<Vec<u8>> {
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return Some(frame.payload.to_vec());
        }
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        framer.feed(&buf[..n]);
    }
}

pub fn spawn_mock_bishop(
    rt: &Runtime,
    initial_roles: Vec<&'static str>,
    game_port: u16,
) -> SocketAddr {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind bishop");
    let addr = listener.local_addr().expect("bishop addr");
    rt.spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        let Some(login_payload) = read_next_c2s_frame(&mut stream, &mut framer).await else {
            return;
        };
        let req = BishopLoginRequest::decode(&login_payload).expect("decode BishopLoginRequest");
        let acct_end = req.account.iter().position(|&b| b == 0).unwrap_or(32);
        let acct_str = std::str::from_utf8(&req.account[..acct_end]).unwrap_or("");

        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, acct_str);
        let verify_frame = encode_frame(FramerMode::Standard4, None, &verify).unwrap();
        let _ = stream.write_all(&verify_frame).await;
        let role_refs: Vec<&str> = initial_roles.clone();
        let roles_body = build_role_list_body(&role_refs);
        let roles_frame = encode_frame(FramerMode::Standard4, None, &roles_body).unwrap();
        let _ = stream.write_all(&roles_frame).await;
        let _ = stream.flush().await;

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            match payload.first().copied() {
                Some(BISHOP_OPCODE_CREATE_ROLE) => {
                    let res = build_create_role_result_body(true);
                    let frame = encode_frame(FramerMode::Standard4, None, &res).unwrap();
                    let _ = stream.write_all(&frame).await;
                    let _ = stream.flush().await;
                }
                Some(BISHOP_OPCODE_ENTER_GAME) => {
                    let end = payload[5..37].iter().position(|&b| b == 0).unwrap_or(32);
                    let role_name =
                        std::str::from_utf8(&payload[5..5 + end]).unwrap_or("ThanhLong");
                    let info = build_enter_game_info_body(role_name, game_port);
                    let frame = encode_frame(FramerMode::Standard4, None, &info).unwrap();
                    let _ = stream.write_all(&frame).await;
                    let _ = stream.flush().await;
                }
                _ => {}
            }
        }
    });
    addr
}

pub fn spawn_mock_game_server_recording(rt: &Runtime) -> (u16, mpsc::Receiver<ClientPacket>) {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind recording game server");
    let port = listener.local_addr().unwrap().port();
    let (c2s_tx, c2s_rx) = mpsc::channel();
    rt.spawn(async move {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);
        let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
        let _ = peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await;
        peer_writer.set_framer_mode(FramerMode::Standard4);
        let _ = peer_reader.read_packet().await;
        let mut dispatcher = ProtocolDispatcher::new();
        let sync_world = ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: 0x0003_0004,
            weather: 0,
            reserved: [0u8; 4],
        });
        let bytes = dispatcher.encode_s2c(&sync_world).unwrap();
        if peer_writer
            .write_packet(BytesMut::from(&bytes[..]))
            .await
            .is_err()
        {
            return;
        }
        let heartbeat = dispatcher
            .encode_s2c(&ServerPacket::SyncTime {
                server_tick: 0,
                client_tick: 0,
            })
            .expect("encode SyncTime");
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
                read_result = peer_reader.read_packet() => {
                    let Ok(frame) = read_result else {
                        break;
                    };
                    let Ok(pkt) = dispatcher.decode_c2s(&frame) else {
                        continue;
                    };
                    if matches!(pkt, ClientPacket::SyncTime { .. }) {
                        continue;
                    }
                    if c2s_tx.send(pkt).is_err() {
                        break;
                    }
                }
            }
        }
    });
    (port, c2s_rx)
}

pub fn enter_legacy_economy_world(data_dir: &Path) -> LegacyEconomyHarness {
    let source = open_legacy_sprite_source(data_dir);
    let fonts = load_runtime_fonts(Some(data_dir)).expect("load font.pak");
    let metrics = FontMetrics::new(&fonts);

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (game_port, c2s_rx) = spawn_mock_game_server_recording(&rt);
    let bishop_addr = spawn_mock_bishop(&rt, vec!["ThanhLong"], game_port);
    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm 1".into(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut now_ms = 100u32;
    let mut host =
        ScreenHost::with_login_and_paks((800, 600), realms, None, source.clone()).expect("login");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: full_world_vfs_from_data_dir(data_dir),
        tables: None,
    });

    click_widget(
        &mut host,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "tester", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "secret", &mut now_ms, &metrics);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);

    let role_deadline = Instant::now() + Duration::from_secs(10);
    while !host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
    {
        now_ms += 16;
        host.tick(now_ms);
        assert!(
            Instant::now() < role_deadline,
            "timed out waiting for role select"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );

    let world_deadline = Instant::now() + Duration::from_secs(45);
    while host.world_session_mut().is_none() {
        now_ms += 16;
        host.tick(now_ms);
        if host.world_session_mut().is_some() {
            break;
        }
        assert!(
            Instant::now() < world_deadline,
            "timed out waiting for world session"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    feed_world_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_DW_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 1,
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
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver: 100_000,
            storage_silver: 50_000,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ThanhLong".to_string(),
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
        })),
    );
    feed_world_s2c(&mut host, &ServerPacket::SyncEnd);
    now_ms += 16;
    host.tick(now_ms);
    let mut sub_count = 0usize;
    while sub_count < 38 {
        let pkt = c2s_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("expected initial C2S packet during legacy world entry");
        if matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel { .. })
        ) {
            sub_count += 1;
        }
    }
    {
        let session = host.world_session_mut().unwrap();
        let local_key = session.sim.world.local_player.expect("local player");
        let mut partner = session.sim.world.get(local_key).unwrap().clone();
        partner.dw_id = PARTNER_DW_ID;
        partner.kind = NpcKind::Player;
        partner.name = "PartnerHero".to_owned();
        session
            .sim
            .world
            .spawn_entity(partner)
            .expect("spawn partner");
    }

    LegacyEconomyHarness {
        _rt: rt,
        host,
        source,
        fonts,
        c2s_rx,
        now_ms,
    }
}

pub fn feed_world_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

pub fn click_point_no_tick(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    let logical = (x as f32, y as f32);
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical,
        },
        *now_ms,
        metrics,
    );
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical,
        },
        *now_ms,
        metrics,
    );
}

pub fn click_widget_no_tick(
    host: &mut ScreenHost,
    hash: u32,
    name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
    let pt = screen.tree.widget(id).unwrap().absolute.center();
    click_point_no_tick(host, pt.x, pt.y, now_ms, metrics);
}

pub fn click_widget(
    host: &mut ScreenHost,
    hash: u32,
    name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    click_widget_no_tick(host, hash, name, now_ms, metrics);
    host.tick(*now_ms);
}

pub fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics) {
    for ch in text.chars() {
        *now_ms += 5;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
    }
    host.tick(*now_ms);
}

pub fn press_key(host: &mut ScreenHost, code: AppKeyCode, now_ms: &mut u32, metrics: &FontMetrics) {
    *now_ms += 16;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        *now_ms,
        metrics,
    );
    *now_ms += 16;
    let _ = host.handle_input(&InputEvent::KeyUp { code }, *now_ms, metrics);
    host.tick(*now_ms);
}

pub fn wait_for_c2s(
    host: &mut ScreenHost,
    rx: &mpsc::Receiver<ClientPacket>,
    now_ms: &mut u32,
    pred: impl Fn(&ClientPacket) -> bool,
) -> Option<ClientPacket> {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        *now_ms += 16;
        host.tick(*now_ms);
        while let Ok(pkt) = rx.try_recv() {
            if pred(&pkt) {
                return Some(pkt);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

pub fn make_item_sync(
    item_id: u32,
    key: ItemKey,
    room: u8,
    x: u8,
    y: u8,
    price: u32,
) -> ServerPacket {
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

pub fn find_real_spr_item_key(
    host: &mut ScreenHost,
    source: &Rc<RefCell<PakSpriteSource>>,
) -> (ItemKey, SpriteKey) {
    let catalog = host
        .world_session_mut()
        .expect("world session")
        .item_catalog()
        .expect("item catalog loaded from client PAKs");
    for genre in [1u8, 2, 0] {
        for detail in 0u8..20 {
            for particular in 0u16..200 {
                let key = ItemKey {
                    genre,
                    detail,
                    particular,
                };
                if let Some(tpl) = catalog.get(key) {
                    if let Some(path) = tpl.resource_path() {
                        if !path.is_empty() {
                            let sk = SpriteKey::from_path_bytes(path, 0);
                            if source.borrow_mut().frame(sk).is_some() {
                                return (key, sk);
                            }
                        }
                    }
                }
            }
        }
    }
    panic!("no ItemCatalog entry with a decodable .spr icon found in mounted PAKs");
}
