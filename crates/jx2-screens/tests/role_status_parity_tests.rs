#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;
use std::path::Path;
use std::sync::Arc;

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    CombatStatusPayload, ProtocolDispatcher, S2cCombatStatus, S2cNpcTagValueSync, S2cSyncWorld,
    ServerPacket,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    bind_legacy_role_status_widgets, compute_banked_exp_progress, open_legacy_sprite_source,
    prepare_legacy_role_status_layout, world_item_layouts, ScreenHost, WorldBootstrap,
    LEGACY_ROLE_STATUS_HASH, ROLE_STATUS_TOOLTIP_DRAW_TAG, SCRIPT_ROLE_STATUS_TOGGLE_TEXT,
};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, PointI, WndClass};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

const VIEWPORT: (u32, u32) = (800, 600);
const LEGACY_XVX_RANK_HASH: u32 = 0x23ea_02ba;
const ARENA_PANEL_HASH: u32 = 0x4A58_3721;

const SYNTHETIC_ROLE_STATUS_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=28\r\n\
Top=0\r\n\
Width=348\r\n\
Height=43\r\n\
DummyWnd=1\r\n\
\r\n\
[BtnLevel]\r\n\
._WndType=WndLabeledBtn\r\n\
._Parent=Main\r\n\
Left=4\r\n\
Top=4\r\n\
Width=24\r\n\
Height=20\r\n\
$Label=1\r\n\
\r\n\
[BtnRank]\r\n\
._WndType=WndLabeledBtn\r\n\
._Parent=Main\r\n\
Left=4\r\n\
Top=24\r\n\
Width=24\r\n\
Height=16\r\n\
$Label=99\r\n\
\r\n\
[BtnRank_01]\r\n\
._WndType=WndLabeledBtn\r\n\
._Parent=Main\r\n\
Left=4\r\n\
Top=24\r\n\
Width=24\r\n\
Height=16\r\n\
\r\n\
[Life]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=4\r\n\
Width=100\r\n\
Height=10\r\n\
PartType=1\r\n\
ShadowColor=0,0,0\r\n\
ShadowColorAlpha=128\r\n\
\r\n\
[Ico-Life]\r\n\
._WndType=WndImage\r\n\
._Parent=[Life]\r\n\
Left=2\r\n\
Top=1\r\n\
Width=8\r\n\
Height=8\r\n\
\r\n\
[LifeTxt]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=4\r\n\
Width=100\r\n\
Height=10\r\n\
$Text=0/0\r\n\
\r\n\
[Mana]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=16\r\n\
Width=100\r\n\
Height=10\r\n\
PartType=1\r\n\
ShadowColor=0,0,0\r\n\
ShadowColorAlpha=128\r\n\
\r\n\
[Ico-Mana]\r\n\
._WndType=WndImage\r\n\
._Parent=[Mana]\r\n\
Left=2\r\n\
Top=1\r\n\
Width=8\r\n\
Height=8\r\n\
\r\n\
[ManaTxt]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=16\r\n\
Width=100\r\n\
Height=10\r\n\
$Text=0/0\r\n\
\r\n\
[Sta]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=28\r\n\
Width=100\r\n\
Height=8\r\n\
PartType=1\r\n\
ShadowColor=0,0,0\r\n\
ShadowColorAlpha=128\r\n\
\r\n\
[Ico-Sta]\r\n\
._WndType=WndImage\r\n\
._Parent=[Sta]\r\n\
Left=2\r\n\
Top=1\r\n\
Width=8\r\n\
Height=6\r\n\
\r\n\
[StaminaTxt]\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=28\r\n\
Width=100\r\n\
Height=8\r\n\
$Text=0/0\r\n\
\r\n\
[Exp]\r\n\
._Parent=Main\r\n\
Left=150\r\n\
Top=28\r\n\
Width=120\r\n\
Height=8\r\n\
PartType=1\r\n\
ShadowColor=0,0,0\r\n\
ShadowColorAlpha=128\r\n\
\r\n\
[ExpTxt]\r\n\
._Parent=Main\r\n\
Left=150\r\n\
Top=28\r\n\
Width=120\r\n\
Height=8\r\n\
$Text=0\r\n\
\r\n\
[Ico-Exp]\r\n\
._WndType=WndLabeledBtn\r\n\
._Parent=Main\r\n\
Left=272\r\n\
Top=28\r\n\
Width=32\r\n\
Height=10\r\n\
$Label=0\r\n\
\r\n\
[Img18]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=310\r\n\
Top=4\r\n\
Width=32\r\n\
Height=32\r\n\
Image=\\UImage\\18_32.png\r\n\
\r\n\
[StatusPic0]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=10\r\n\
Top=50\r\n\
Width=24\r\n\
Height=24\r\n\
Image=\\spr\\ui\\buff0.spr\r\n\
\r\n\
[StatusPic1]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=36\r\n\
Top=50\r\n\
Width=20\r\n\
Height=20\r\n\
Image=\\spr\\ui\\buff1.spr\r\n\
\r\n\
[StatusPic2]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=62\r\n\
Top=50\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[CustomStatePic]\r\n\
._Parent=Main\r\n\
Image_0=\\spr\\ui\\custom0.spr\r\n\
\r\n\
[CustomStateDesc]\r\n\
._Parent=Main\r\n\
Desc_0=custom-desc-zero\r\n\
\r\n\
[StatusPicOffset]\r\n\
._Parent=Main\r\n\
X=290\r\n\
Y=-48\r\n\
\r\n\
[VirtualWnd]\r\n\
._Parent=Main\r\n\
Left=0\r\n\
Top=40\r\n\
Width=20\r\n\
Height=8\r\n";

fn legacy_data_dir() -> Option<PathBuf> {
    let path = std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data"));
    path.is_dir().then_some(path)
}

fn world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "maps.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = data_dir.join(pak_name);
        if path.is_file() {
            if let Ok(archive) = PakArchive::open(&path) {
                vfs.add_package(archive);
            }
        }
    }
    Arc::new(vfs)
}

#[derive(Clone, Copy)]
struct TestVitals {
    level: u8,
    exp: u64,
    rank: u16,
    hp: (u32, u32),
    mp: (u32, u32),
    sta: (i16, i16),
}

fn sample_player_sync(v: TestVitals) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: 1001,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: v.level,
        camp: 1,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: v.exp as u32,
        exp_high: (v.exp >> 32) as u32,
        stat_15: 10,
        stat_17: 10,
        stat_19: 10,
        stat_1b: 10,
        stat_1d: 10,
        field_1f: v.hp.1,
        life: v.hp.0,
        field_27: v.mp.1,
        mana: v.mp.0,
        field_2f: 0,
        attr_11_raw: v.sta.0.max(0) as u16,
        field_33: 0,
        map_x: 40_000,
        map_y: 80_000,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "VitalTester".into(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: v.rank,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_s2c(packet).expect("encode S2C").to_vec();
    assert!(
        host.world_session_mut()
            .expect("world session")
            .feed_network_frame(&bytes),
        "apply S2C"
    );
}

fn feed_vitals(host: &mut ScreenHost, v: TestVitals) {
    feed_s2c(host, &sample_player_sync(v));
    feed_s2c(
        host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x18, v.sta.1 as u16), (0x19, v.sta.0 as u16)],
        }),
    );
}

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    bytes[0] = BISHOP_OPCODE_LOGIN;
    bytes[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    bytes[3..7].copy_from_slice(&result_code.to_le_bytes());
    let acct_bytes = account.as_bytes();
    let len = acct_bytes.len().min(32);
    bytes[7..7 + len].copy_from_slice(&acct_bytes[..len]);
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

fn spawn_mock_bishop(rt: &Runtime, game_port: u16) -> std::net::SocketAddr {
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
        let roles_body = build_role_list_body(&["ThanhLong"]);
        let roles_frame = encode_frame(FramerMode::Standard4, None, &roles_body).unwrap();
        let _ = stream.write_all(&roles_frame).await;
        let _ = stream.flush().await;

        while let Some(payload) = read_next_c2s_frame(&mut stream, &mut framer).await {
            if payload.first().copied() == Some(BISHOP_OPCODE_ENTER_GAME) {
                let info = build_enter_game_info_body("ThanhLong", game_port);
                let frame = encode_frame(FramerMode::Standard4, None, &info).unwrap();
                let _ = stream.write_all(&frame).await;
                let _ = stream.flush().await;
            }
        }
    });
    addr
}

fn spawn_mock_game_server(rt: &Runtime) -> u16 {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game server");
    let port = listener.local_addr().unwrap().port();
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
            region_id: 0x0050_0050,
            weather: 0,
            reserved: [0u8; 4],
        });
        let bytes = dispatcher.encode_s2c(&sync_world).unwrap();
        let _ = peer_writer.write_packet(BytesMut::from(&bytes[..])).await;
        let mut heartbeat = GameHeartbeat::new().await;
        loop {
            tokio::select! {
                frame = heartbeat.tick() => {
                    if peer_writer.write_packet(frame).await.is_err() {
                        break;
                    }
                }
                result = peer_reader.read_packet() => {
                    if result.is_err() {
                        break;
                    }
                }
            }
        }
    });
    port
}

fn click_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    let logical = (x as f32, y as f32);
    let physical = (f64::from(x), f64::from(y));
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove { physical, logical },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
}

fn click_widget(host: &mut ScreenHost, screen_hash: u32, widget_name: &str, now_ms: &mut u32) {
    let rect = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .and_then(|s| s.tree.find(widget_name).and_then(|id| s.tree.widget(id)))
        .unwrap_or_else(|| panic!("widget {widget_name} on {screen_hash:#x}"))
        .absolute;
    click_point(
        host,
        rect.x + rect.width / 2,
        rect.y + rect.height / 2,
        now_ms,
    );
}

fn wait_for_screen(host: &mut ScreenHost, hash: u32, now_ms: &mut u32) {
    let deadline = Instant::now() + Duration::from_secs(45);
    while !host.shell().screens().iter().any(|s| s.hash == hash) {
        *now_ms += 16;
        host.tick(*now_ms);
        assert!(Instant::now() < deadline, "timed out waiting for {hash:#x}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn ico_exp_counts_banked_levels_and_exp_txt_formats_two_decimals() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping world simulation test: data dir not found");
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut doc);

    let mut docs = world_item_layouts();
    docs.push(doc);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_ROLE_STATUS_HASH, false, false));
    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_ROLE_STATUS_HASH {
            bind_legacy_role_status_widgets(screen);
        }
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    let base_level: u16 = 50;
    let reborn_hi = 0u8;
    let next0 = host
        .world_session()
        .unwrap()
        .sim
        .world
        .level_exp
        .next_level_exp(base_level, reborn_hi)
        .expect("next exp at Lv.50");
    let next1 = host
        .world_session()
        .unwrap()
        .sim
        .world
        .level_exp
        .next_level_exp(base_level + 1, reborn_hi)
        .expect("next exp at Lv.51");

    for (raw_exp, expected_banked, expected_rem, expected_next) in [
        (next0 / 2, 0u32, next0 / 2, next0),
        (next0 + next0 / 3, 1u32, next0 / 3, next1),
        (
            next0 + next1 + next1 / 4,
            2u32,
            next1 / 4,
            host.world_session()
                .unwrap()
                .sim
                .world
                .level_exp
                .next_level_exp(base_level + 2, reborn_hi)
                .unwrap(),
        ),
    ] {
        feed_vitals(
            &mut host,
            TestVitals {
                level: base_level as u8,
                exp: raw_exp as u64,
                rank: 0,
                hp: (500, 1000),
                mp: (200, 400),
                sta: (50, 100),
            },
        );
        host.tick(100);

        let (pct_f64, ratio_f32, next_val) = {
            let session = host.world_session().unwrap();
            let (banked, pct, ratio, nxt) = compute_banked_exp_progress(session);
            assert_eq!(banked, expected_banked, "banked level count");
            (pct, ratio, nxt)
        };
        assert_eq!(next_val, expected_next, "remainder level next_exp");
        let expected_ratio = expected_rem as f64 / expected_next as f64;
        assert!((ratio_f32 - expected_ratio as f32).abs() < 1e-5);
        assert!((pct_f64 - expected_ratio * 100.0).abs() < 1e-6);

        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let exp_txt_id = screen.tree.find("ExpTxt").unwrap();
        let ico_exp_id = screen.tree.find("Ico-Exp").unwrap();
        let exp_txt = screen
            .tree
            .widget(exp_txt_id)
            .unwrap()
            .props
            .get_text("$Text")
            .unwrap()
            .into_owned();
        let ico_exp = screen
            .tree
            .widget(ico_exp_id)
            .unwrap()
            .props
            .get_text("$Label")
            .unwrap()
            .into_owned();
        let expected_exp_txt = format!("{raw_exp}({:.2}%)", expected_ratio * 100.0);
        assert_eq!(exp_txt, expected_exp_txt);
        assert_eq!(ico_exp, expected_banked.to_string());
    }
}

#[test]
fn btn_rank_fallback_right_align_on_resize_and_click_opens_rank() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source: Rc<RefCell<PakSpriteSource>> = open_legacy_sprite_source(&data_dir)
        .expect("open legacy PAKs")
        .expect("legacy PAKs present");

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let game_port = spawn_mock_game_server(&rt);
    let bishop_addr = spawn_mock_bishop(&rt, game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm".into(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;
    let mut host = ScreenHost::with_login_and_paks(VIEWPORT, realms, None, source.clone())
        .expect("login host");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: world_vfs_from_data_dir(&data_dir),
        tables: None,
    });

    click_widget(&mut host, LEGACY_REALM_SELECT_HASH, "Login", &mut now_ms);
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Account", &mut now_ms);
    for ch in "tester".chars() {
        now_ms += 5;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), now_ms, &metrics);
    }
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Password", &mut now_ms);
    for ch in "pass1234".chars() {
        now_ms += 5;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), now_ms, &metrics);
    }
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms);
    wait_for_screen(&mut host, LEGACY_ROLE_SELECT_HASH, &mut now_ms);
    click_widget(&mut host, LEGACY_ROLE_SELECT_HASH, "Player0", &mut now_ms);
    click_widget(&mut host, LEGACY_ROLE_SELECT_HASH, "Ok", &mut now_ms);
    wait_for_screen(&mut host, LEGACY_ROLE_STATUS_HASH, &mut now_ms);

    feed_vitals(
        &mut host,
        TestVitals {
            level: 55,
            exp: 12_345,
            rank: 0,
            hp: (500, 1000),
            mp: (200, 400),
            sta: (50, 100),
        },
    );
    now_ms += 16;
    host.tick(now_ms);

    let btn_rank_x = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let id = screen.tree.find("BtnRank").unwrap();
        let w = screen.tree.widget(id).unwrap();
        assert_eq!(w.props.get_text("$Label").as_deref(), Some("?"));
        assert_eq!(
            w.props.get_text("Script").as_deref(),
            Some("Open([[rank]])")
        );
        assert!(w.flags.contains(jx2_ui::WidgetFlags::INTERACTIVE));
        assert!(!w.flags.contains(jx2_ui::WidgetFlags::DUMMY));
        assert_eq!(
            screen.tree.widget(screen.root).unwrap().class,
            WndClass::WndWindow
        );
        assert!(!screen
            .tree
            .widget(screen.root)
            .unwrap()
            .flags
            .contains(jx2_ui::WidgetFlags::DUMMY));
        w.absolute.x
    };

    feed_vitals(
        &mut host,
        TestVitals {
            level: 55,
            exp: 12_345,
            rank: 7,
            hp: (500, 1000),
            mp: (200, 400),
            sta: (50, 100),
        },
    );
    now_ms += 16;
    host.tick(now_ms);
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let id = screen.tree.find("BtnRank").unwrap();
        assert_eq!(
            screen
                .tree
                .widget(id)
                .unwrap()
                .props
                .get_text("$Label")
                .as_deref(),
            Some("7")
        );
    }

    host.handle_window_event(
        &winit::event::WindowEvent::Resized(winit::dpi::PhysicalSize::new(1024, 768)),
        now_ms,
        &metrics,
    );
    let resized_x = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let id = screen.tree.find("BtnRank").unwrap();
        screen.tree.widget(id).unwrap().absolute.x
    };
    assert_eq!(
        resized_x,
        btn_rank_x + 224,
        "BtnRank X shifts by 1024 - 800"
    );

    click_widget(&mut host, LEGACY_ROLE_STATUS_HASH, "BtnRank", &mut now_ms);
    host.tick(now_ms + 10);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_XVX_RANK_HASH || s.hash == ARENA_PANEL_HASH),
        "clicking BtnRank must open XvX rank (0x23ea02ba) or Arena panel (0x4A583721)"
    );
}

#[test]
fn vital_markers_slide_with_fill_edge_and_blink_at_low_ratio() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping world simulation test: data dir not found");
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut doc);

    let mut docs = world_item_layouts();
    docs.push(doc);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_ROLE_STATUS_HASH, false, false));
    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_ROLE_STATUS_HASH {
            bind_legacy_role_status_widgets(screen);
        }
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    let metrics = FixedMetrics { per_char: 7 };

    feed_vitals(
        &mut host,
        TestVitals {
            level: 50,
            exp: 1000,
            rank: 0,
            hp: (500, 1000),
            mp: (200, 400),
            sta: (50, 100),
        },
    );
    host.tick_with(100, &metrics);

    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        for (bar_name, ico_name) in [
            ("Life", "Ico-Life"),
            ("Mana", "Ico-Mana"),
            ("Sta", "Ico-Sta"),
        ] {
            let bar = screen
                .tree
                .widget(screen.tree.find(bar_name).unwrap())
                .unwrap();
            let ico = screen
                .tree
                .widget(screen.tree.find(ico_name).unwrap())
                .unwrap();
            let expected_x = bar.absolute.x + (f64::from(bar.absolute.width) * 0.5).floor() as i32
                - ico.absolute.width / 2;
            assert_eq!(
                ico.absolute.x, expected_x,
                "{ico_name} tracks 50% fill edge"
            );
            assert_eq!(ico.props.get_text("Frame").as_deref(), Some("0"));
        }
    }

    feed_vitals(
        &mut host,
        TestVitals {
            level: 50,
            exp: 1000,
            rank: 0,
            hp: (150, 1000),
            mp: (80, 400),
            sta: (20, 100),
        },
    );

    let mut frames = Vec::new();
    let mut now_ms = 200u32;
    for _ in 0..4 {
        host.tick_with(now_ms, &metrics);
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let mut tick_frames = Vec::new();
        for (bar_name, ico_name, ratio) in [
            ("Life", "Ico-Life", 0.15f64),
            ("Mana", "Ico-Mana", 0.20f64),
            ("Sta", "Ico-Sta", 0.20f64),
        ] {
            let bar = screen
                .tree
                .widget(screen.tree.find(bar_name).unwrap())
                .unwrap();
            let ico = screen
                .tree
                .widget(screen.tree.find(ico_name).unwrap())
                .unwrap();
            let ratio_f32 = ratio as f32;
            let expected_x = bar.absolute.x
                + (f64::from(bar.absolute.width) * f64::from(ratio_f32)).floor() as i32
                - ico.absolute.width / 2;
            assert_eq!(
                ico.absolute.x, expected_x,
                "{ico_name} slides to 15-20% fill edge"
            );
            tick_frames.push(ico.props.get_text("Frame").unwrap().into_owned());
        }
        assert_eq!(tick_frames[0], tick_frames[1]);
        assert_eq!(tick_frames[1], tick_frames[2]);
        frames.push(tick_frames[0].clone());
        now_ms += 250;
    }
    assert_ne!(
        frames[0], frames[1],
        "low vital Frame toggles across 250ms ticks"
    );
    assert_eq!(frames[0], frames[2]);
    assert_eq!(frames[1], frames[3]);
}

fn hover_point(host: &mut ScreenHost, x: i32, y: i32, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(x), f64::from(y)),
            logical: (x as f32, y as f32),
        },
        *now_ms,
        &metrics,
    );
    host.tick_with(*now_ms, &metrics);
}

fn tooltip_texts(draw: &jx2_ui::DrawList) -> Vec<String> {
    draw.items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text(t) if t.widget == ROLE_STATUS_TOOLTIP_DRAW_TAG => {
                Some(t.text.to_string())
            }
            _ => None,
        })
        .collect()
}

fn bar_text_hidden(host: &ScreenHost, name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
        .unwrap();
    let id = screen.tree.find(name).unwrap();
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(jx2_ui::WidgetFlags::HIDDEN)
}

#[test]
fn virtual_wnd_click_toggles_bar_text_and_hover_draws_bar_tooltips() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping world simulation test: data dir not found");
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut doc);

    let mut docs = world_item_layouts();
    docs.push(doc);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_ROLE_STATUS_HASH, false, false));
    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_ROLE_STATUS_HASH {
            bind_legacy_role_status_widgets(screen);
        }
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    let mut now_ms = 100u32;
    feed_vitals(
        &mut host,
        TestVitals {
            level: 50,
            exp: 12_345,
            rank: 0,
            hp: (500, 1000),
            mp: (200, 400),
            sta: (50, 100),
        },
    );
    host.tick_with(now_ms, &FixedMetrics { per_char: 7 });

    let vw_pt = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let id = screen.tree.find("VirtualWnd").expect("VirtualWnd");
        let w = screen.tree.widget(id).unwrap();
        assert_eq!(
            w.props.get_text("Script").as_deref(),
            Some(SCRIPT_ROLE_STATUS_TOGGLE_TEXT)
        );
        assert!(w.flags.contains(jx2_ui::WidgetFlags::INTERACTIVE));
        (
            w.absolute.x + w.absolute.width / 2,
            w.absolute.y + w.absolute.height / 2,
        )
    };

    for name in ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"] {
        assert!(!bar_text_hidden(&host, name), "{name} initially visible");
    }

    click_point(&mut host, vw_pt.0, vw_pt.1, &mut now_ms);
    host.tick_with(now_ms, &FixedMetrics { per_char: 7 });
    for name in ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"] {
        assert!(
            bar_text_hidden(&host, name),
            "{name} hidden after toggle click"
        );
    }

    let (life_center, exp_center, away) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let life = screen
            .tree
            .widget(screen.tree.find("Life").unwrap())
            .unwrap()
            .absolute;
        let exp = screen
            .tree
            .widget(screen.tree.find("Exp").unwrap())
            .unwrap()
            .absolute;
        (
            (life.x + life.width / 2, life.y + life.height / 2),
            (exp.x + exp.width / 2, exp.y + exp.height / 2),
            PointI::new(700, 550),
        )
    };

    hover_point(&mut host, life_center.0, life_center.1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    assert!(
        lines.iter().any(|l| l.contains("500/1000")),
        "hidden bar text should surface 500/1000 in tooltip, got {lines:?}"
    );

    click_point(&mut host, vw_pt.0, vw_pt.1, &mut now_ms);
    host.tick_with(now_ms, &FixedMetrics { per_char: 7 });
    for name in ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"] {
        assert!(
            !bar_text_hidden(&host, name),
            "{name} restored after second click"
        );
    }

    hover_point(&mut host, life_center.0, life_center.1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    assert!(
        !lines.is_empty() && lines.iter().all(|l| !l.contains("500/1000")),
        "visible bar text tooltip should omit 500/1000, got {lines:?}"
    );

    let exp_expected = {
        let session = host.world_session().unwrap();
        let (_, exp) = session.local_experience().unwrap_or((0, 0));
        let (_, pct, _, next) = compute_banked_exp_progress(session);
        assert!(next > 0);
        format!("{exp}({pct:.2}%)/{next}")
    };
    hover_point(&mut host, exp_center.0, exp_center.1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    assert!(
        lines.iter().any(|l| l.contains(&exp_expected)),
        "exp tooltip should contain {exp_expected}, got {lines:?}"
    );

    hover_point(&mut host, away.x, away.y, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    assert!(
        tooltip_texts(&draw).is_empty(),
        "moving cursor away must clear role status tooltips"
    );
}

#[test]
fn buff_status_hover_renders_title_and_duration_and_clears_on_leave() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping world simulation test: data dir not found");
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut doc);

    let mut docs = world_item_layouts();
    docs.push(doc);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_ROLE_STATUS_HASH, false, false));
    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .expect("role status open");
        bind_legacy_role_status_widgets(screen);
        if let Some(w) = screen
            .tree
            .find("StatusPic0")
            .and_then(|id| screen.tree.widget_mut(id))
        {
            w.props.insert("$", jx2_ui::RawValue::text("Từ StatusPic0"));
        }
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    let mut tail_bytes = [0u8; 32];
    let tail_name = b"TailBuffName";
    tail_bytes[..tail_name.len()].copy_from_slice(tail_name);

    feed_vitals(
        &mut host,
        TestVitals {
            level: 50,
            exp: 12_345,
            rank: 0,
            hp: (500, 1000),
            mp: (200, 400),
            sta: (50, 100),
        },
    );
    feed_s2c(
        &mut host,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 0,
            active: true,
            duration_ticks: 3723 * 18,
            payload: CombatStatusPayload::None,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 154,
            active: true,
            duration_ticks: -1,
            payload: CombatStatusPayload::None,
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 1,
            active: true,
            duration_ticks: 65 * 18,
            payload: CombatStatusPayload::Tail {
                word_7: 0,
                bytes: tail_bytes,
            },
        }),
    );

    let mut now_ms = 100u32;
    host.tick_with(now_ms, &FixedMetrics { per_char: 7 });
    assert!(
        host.last_render_frame()
            .is_some_and(|f| f.local_statuses.len() >= 3),
        "render frame must carry fed local statuses: {:?}",
        host.last_render_frame().map(|f| &f.local_statuses)
    );

    let slot_centers: Vec<(i32, i32)> = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let root = screen.tree.widget(screen.root).unwrap().absolute;
        (0..3)
            .map(|idx| {
                let w = screen
                    .tree
                    .widget(screen.tree.find(&format!("StatusPic{idx}")).unwrap())
                    .unwrap();
                let cx = root.x + w.local.x + 290 + w.local.width / 2;
                let cy = root.y + w.local.y - 48 + w.local.height / 2;
                (cx, cy)
            })
            .collect()
    };

    hover_point(&mut host, slot_centers[0].0, slot_centers[0].1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    let joined0 = lines.join("\n");
    assert!(
        joined0.contains("Từ StatusPic0") && joined0.contains("Còn lại: 1 giờ 2 phút 3 giây"),
        "slot 0 tooltip expected StatusPic0 name + hms duration, got {lines:?}"
    );

    hover_point(&mut host, slot_centers[1].0, slot_centers[1].1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    let joined1 = lines.join("\n");
    assert!(
        joined1.contains("TailBuffName") && joined1.contains("Còn lại: 1 phút 5 giây"),
        "slot 1 tooltip expected Tail payload name + min/sec duration, got {lines:?}"
    );

    hover_point(&mut host, slot_centers[2].0, slot_centers[2].1, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    let lines = tooltip_texts(&draw);
    let joined2 = lines.join("\n");
    assert!(
        joined2.contains("custom-desc-zero") && joined2.contains(" còn: N/A giây"),
        "slot 2 tooltip expected CustomStateDesc Desc_0 + N/A duration, got {lines:?}"
    );

    hover_point(&mut host, 700, 550, &mut now_ms);
    let draw = host.draw_list(now_ms, &FixedMetrics { per_char: 7 });
    assert!(tooltip_texts(&draw).is_empty(), "tooltip clears on leave");
}
