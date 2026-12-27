use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::BytesMut;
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
    bind_legacy_role_status_widgets, format_status_remaining_time, open_legacy_sprite_source,
    prepare_legacy_role_status_layout, world_item_layouts, ScreenHost, WorldBootstrap,
    LEGACY_MINIMAP_HASH, LEGACY_REGIONAL_MAP_HASH, LEGACY_ROLE_STATUS_HASH,
};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::render::{PakSpriteSource, SpriteKey, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, LayoutLoader, RawValue, RectI, WidgetFlags, WidgetId,
    WndClass,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

const VIEWPORT: (u32, u32) = (800, 600);

const SYNTHETIC_ROLE_STATUS_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=28\r\n\
Top=0\r\n\
Width=348\r\n\
Height=43\r\n\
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
[BtnRank_02]\r\n\
._WndType=WndLabeledBtn\r\n\
._Parent=Main\r\n\
Left=4\r\n\
Top=24\r\n\
Width=24\r\n\
Height=16\r\n\
\r\n\
[BtnRank_03]\r\n\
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
[LifeOuterWoundTxt]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=4\r\n\
Width=40\r\n\
Height=10\r\n\
$Text=0\r\n\
\r\n\
[LifeInnerWoundTxt]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=80\r\n\
Top=4\r\n\
Width=40\r\n\
Height=10\r\n\
$Text=0\r\n\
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
$Label=100%\r\n\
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
[StatusPic209]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=36\r\n\
Top=50\r\n\
Width=24\r\n\
Height=24\r\n\
Image=\\spr\\ui\\buff209.spr\r\n\
\r\n\
[StatusPic1000]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=62\r\n\
Top=50\r\n\
Width=24\r\n\
Height=24\r\n\
Image=\\spr\\ui\\buff1000.spr\r\n\
\r\n\
[StatusPic1021]\r\n\
._WndType=WndImage\r\n\
._Parent=Main\r\n\
Left=88\r\n\
Top=50\r\n\
Width=24\r\n\
Height=24\r\n\
Image=\\spr\\ui\\buff1021.spr\r\n\
\r\n\
[txtStatusLeftTime]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=10\r\n\
Top=76\r\n\
Width=30\r\n\
Height=10\r\n\
$Text=0:00\r\n\
\r\n\
[txtStatusLeftTime1]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=40\r\n\
Top=76\r\n\
Width=30\r\n\
Height=10\r\n\
$Text=0:00\r\n\
\r\n\
[HealthExp]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=150\r\n\
Top=4\r\n\
Width=50\r\n\
Height=10\r\n\
\r\n\
[CustomStatePic]\r\n\
._Parent=Main\r\n\
Image_0=\\spr\\ui\\custom0.spr\r\n\
\r\n\
[CustomStateDesc]\r\n\
._Parent=Main\r\n\
Desc_0=custom\r\n\
\r\n\
[StatusPicOffset]\r\n\
._Parent=Main\r\n\
X=290\r\n\
Y=-48\r\n\
\r\n\
[VirtualWnd]\r\n\
._Parent=Main\r\n\
Left=0\r\n\
Top=0\r\n\
Width=10\r\n\
Height=10\r\n";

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

#[derive(Clone, Copy)]
struct TestVitals {
    level: u8,
    exp: u64,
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

fn spawn_mock_bishop(rt: &Runtime, game_port: u16) -> SocketAddr {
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
        std::future::pending::<()>().await;
    });
    port
}

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FixedMetrics,
) {
    let rect = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .and_then(|s| s.tree.find(widget_name).and_then(|id| s.tree.widget(id)))
        .unwrap_or_else(|| panic!("widget {widget_name} on {screen_hash:#x}"))
        .absolute;
    let x = rect.x + rect.width / 2;
    let y = rect.y + rect.height / 2;
    for ev in [
        jx2_app::input::InputEvent::MouseMove {
            physical: (x as f64, y as f64),
            logical: (x as f32, y as f32),
        },
        jx2_app::input::InputEvent::MouseDown {
            button: jx2_app::input::MouseButton::Left,
            logical: (x as f32, y as f32),
        },
        jx2_app::input::InputEvent::MouseUp {
            button: jx2_app::input::MouseButton::Left,
            logical: (x as f32, y as f32),
        },
    ] {
        *now_ms += 10;
        let _ = host.handle_input(&ev, *now_ms, metrics);
    }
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

fn assert_role_status_normalized_and_bound(host: &ScreenHost) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
        .expect("KUiRoleStatus (0x96211aae) must be open");

    for stripped in ["BtnRank_01", "BtnRank_02", "BtnRank_03"] {
        assert!(
            screen.tree.find(stripped).is_none(),
            "{stripped} must be stripped from layout"
        );
    }

    for (child_name, expected_parent) in [
        ("Ico-Life", "Life"),
        ("Ico-Mana", "Mana"),
        ("Ico-Sta", "Sta"),
    ] {
        let child_id = screen
            .tree
            .find(child_name)
            .unwrap_or_else(|| panic!("missing {child_name}"));
        let parent_id = screen
            .tree
            .find(expected_parent)
            .unwrap_or_else(|| panic!("missing {expected_parent}"));
        let child = screen.tree.widget(child_id).unwrap();
        assert_eq!(
            child.parent,
            Some(parent_id),
            "{child_name} must be parented under {expected_parent}"
        );
    }

    if let Some(img18_id) = screen.tree.find("Img18") {
        let img18 = screen.tree.widget(img18_id).unwrap();
        assert!(
            img18.flags.contains(WidgetFlags::HIDDEN),
            "Img18 must be hidden"
        );
        assert_eq!(
            img18.props.get_bytes("Image").unwrap_or_default(),
            b"",
            "Img18 Image prop must be cleared"
        );
    }

    let status_pics: Vec<_> = screen
        .tree
        .arena()
        .iter()
        .filter(|w| w.name.to_ascii_lowercase().starts_with("statuspic"))
        .collect();
    assert!(
        !status_pics.is_empty(),
        "StatusPic* widgets must exist in layout"
    );
    for w in status_pics {
        assert!(
            w.flags.contains(WidgetFlags::HIDDEN),
            "{} must be hidden",
            w.name
        );
    }

    for hidden_name in [
        "LifeOuterWoundTxt",
        "LifeInnerWoundTxt",
        "txtStatusLeftTime",
        "txtStatusLeftTime1",
        "HealthExp",
        "CustomStatePic",
        "CustomStateDesc",
        "StatusPicOffset",
    ] {
        if let Some(id) = screen.tree.find(hidden_name) {
            let w = screen.tree.widget(id).unwrap();
            assert!(
                w.flags.contains(WidgetFlags::HIDDEN),
                "{hidden_name} must be hidden"
            );
        }
    }

    if let Some(id) = screen.tree.find("VirtualWnd") {
        let w = screen.tree.widget(id).unwrap();
        assert!(
            !w.flags.contains(WidgetFlags::HIDDEN),
            "VirtualWnd must not be hidden"
        );
        assert!(
            w.flags.contains(WidgetFlags::INTERACTIVE),
            "VirtualWnd must be interactive"
        );
    }

    for txt_name in ["LifeTxt", "ManaTxt", "StaminaTxt", "ExpTxt"] {
        let id = screen
            .tree
            .find(txt_name)
            .unwrap_or_else(|| panic!("missing {txt_name}"));
        let w = screen.tree.widget(id).unwrap();
        assert_eq!(
            w.class,
            WndClass::WndText,
            "{txt_name} must be retyped to WndText"
        );
    }

    let rank_id = screen.tree.find("BtnRank").expect("BtnRank");
    assert_eq!(
        screen
            .tree
            .widget(rank_id)
            .unwrap()
            .props
            .get_text("$Label")
            .as_deref(),
        Some("?")
    );
}

#[test]
fn role_status_normalization_and_widget_binding_on_synthetic_ini() {
    let mut doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut doc);

    let mut docs = world_item_layouts();
    docs.push(doc);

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
            .expect("open role status");
        bind_legacy_role_status_widgets(screen);
    }

    let host = ScreenHost::new(VIEWPORT, shell);
    assert_role_status_normalized_and_bound(&host);
}

#[test]
fn role_status_vitals_binding_and_half_hp_mask_quad() {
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
            .expect("open role status");
        bind_legacy_role_status_widgets(screen);
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    assert_role_status_normalized_and_bound(&host);

    feed_vitals(
        &mut host,
        TestVitals {
            level: 55,
            exp: 123_456,
            hp: (500, 1000),
            mp: (120, 400),
            sta: (60, 100),
        },
    );
    host.tick(100);

    let (life_id, life_rect, mana_id, sta_id, exp_id, life_txt_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .expect("role status screen open");
        let next_exp = host
            .world_session()
            .and_then(|s| s.local_next_level_exp())
            .filter(|&n| n > 0);
        let expected_exp_txt = next_exp.map_or_else(
            || "123456(0.00%)".to_owned(),
            |n| {
                format!(
                    "123456({:.2}%)",
                    (123_456_f64 / n as f64).clamp(0.0, 1.0) * 100.0
                )
            },
        );
        let prop_text = |name: &str, key: &str| {
            let id = screen.tree.find(name).unwrap();
            screen
                .tree
                .widget(id)
                .unwrap()
                .props
                .get_text(key)
                .map(|c| c.into_owned())
        };
        assert_eq!(prop_text("LifeTxt", "$Text").as_deref(), Some("500/1000"));
        assert_eq!(prop_text("ManaTxt", "$Text").as_deref(), Some("120/400"));
        assert_eq!(prop_text("StaminaTxt", "$Text").as_deref(), Some("60/100"));
        assert_eq!(prop_text("BtnLevel", "$Label").as_deref(), Some("55"));
        assert_eq!(
            prop_text("ExpTxt", "$Text").as_deref(),
            Some(expected_exp_txt.as_str())
        );
        assert_eq!(prop_text("Ico-Exp", "$Label").as_deref(), Some("0"));

        let life_id = screen.tree.find("Life").unwrap();
        let life_rect = screen.tree.widget(life_id).unwrap().absolute;
        (
            life_id,
            life_rect,
            screen.tree.find("Mana").unwrap(),
            screen.tree.find("Sta").unwrap(),
            screen.tree.find("Exp").unwrap(),
            screen.tree.find("LifeTxt").unwrap(),
        )
    };

    let metrics = FixedMetrics { per_char: 7 };
    let draw = host.draw_list(100, &metrics);

    let find_mask = |wid: WidgetId| {
        draw.items.iter().enumerate().find_map(|(idx, item)| {
            if let DrawItem::Quad(q) = item {
                if q.widget == wid && q.key == SpriteKey::SOLID {
                    return Some((idx, q.clone()));
                }
            }
            None
        })
    };

    let (life_mask_idx, life_mask) = find_mask(life_id).expect("50% HP mask quad on [Life]");
    let expected_fill_w = life_rect.width / 2;
    assert_eq!(
        life_mask.dst,
        RectI::new(
            life_rect.x + expected_fill_w,
            life_rect.y,
            life_rect.width - expected_fill_w,
            life_rect.height
        ),
        "half-HP mask must cover right 50% of [Life]"
    );
    assert_eq!(life_mask.tint, [0, 0, 0, 128]);

    let (_, mana_mask) = find_mask(mana_id).expect("30% MP mask quad on [Mana]");
    assert_eq!(mana_mask.dst.width, 70);
    let (_, sta_mask) = find_mask(sta_id).expect("60% Sta mask quad on [Sta]");
    assert_eq!(sta_mask.dst.width, 40);
    let (_, exp_mask) = find_mask(exp_id).expect("9% Exp mask quad on [Exp]");
    assert!(
        exp_mask.dst.width > 0 && exp_mask.dst.width < 120,
        "non-zero Exp ratio must reduce the dark remainder mask below full 120px width, got {}",
        exp_mask.dst.width
    );

    let life_txt_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.widget == life_txt_id))
        .expect("LifeTxt text command emitted");
    assert!(
        life_mask_idx < life_txt_idx,
        "bar mask quad (idx={life_mask_idx}) must splice behind LifeTxt (idx={life_txt_idx})"
    );

    feed_vitals(
        &mut host,
        TestVitals {
            level: 55,
            exp: 123_456,
            hp: (1000, 1000),
            mp: (400, 400),
            sta: (100, 100),
        },
    );
    host.tick(116);
    let full_draw = host.draw_list(116, &metrics);
    assert!(
        !full_draw
            .quads()
            .any(|q| q.widget == life_id && q.key == SpriteKey::SOLID),
        "full HP must not emit a shadow mask quad"
    );
}

#[test]
fn real_client_world_entry_opens_normalizes_and_renders_role_status_hud() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let mut source: Rc<RefCell<PakSpriteSource>> = open_legacy_sprite_source(&data_dir)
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
    for ch in "tester".chars() {
        now_ms += 5;
        let _ = host.handle_input(
            &jx2_app::input::InputEvent::CharReceived(ch),
            now_ms,
            &metrics,
        );
    }
    click_widget(
        &mut host,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    for ch in "pass1234".chars() {
        now_ms += 5;
        let _ = host.handle_input(
            &jx2_app::input::InputEvent::CharReceived(ch),
            now_ms,
            &metrics,
        );
    }
    click_widget(&mut host, LEGACY_LOGIN_HASH, "Login", &mut now_ms, &metrics);
    wait_for_screen(&mut host, LEGACY_ROLE_SELECT_HASH, &mut now_ms);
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
    wait_for_screen(&mut host, LEGACY_ROLE_STATUS_HASH, &mut now_ms);

    assert_role_status_normalized_and_bound(&host);

    feed_vitals(
        &mut host,
        TestVitals {
            level: 80,
            exp: 987_654,
            hp: (250, 500),
            mp: (300, 600),
            sta: (50, 100),
        },
    );
    now_ms += 16;
    host.tick(now_ms);

    let (life_id, life_rect, life_txt_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let life_id = screen.tree.find("Life").expect("Life");
        let life_txt_id = screen.tree.find("LifeTxt").expect("LifeTxt");
        assert_eq!(
            screen
                .tree
                .widget(life_txt_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("250/500")
        );
        assert_eq!(
            screen
                .tree
                .widget(screen.tree.find("BtnLevel").unwrap())
                .unwrap()
                .props
                .get_text("$Label")
                .as_deref(),
            Some("80")
        );
        (
            life_id,
            screen.tree.widget(life_id).unwrap().absolute,
            life_txt_id,
        )
    };

    let draw = host.draw_list(now_ms, &metrics);
    let (mask_idx, mask_quad) = draw
        .items
        .iter()
        .enumerate()
        .find_map(|(idx, item)| match item {
            DrawItem::Quad(q) if q.widget == life_id && q.key == SpriteKey::SOLID => {
                Some((idx, q.clone()))
            }
            _ => None,
        })
        .expect("real 0x96211aae must emit half-HP mask quad on [Life]");

    let expected_fill_w =
        ((f64::from(life_rect.width) * 0.5).round() as i32).clamp(0, life_rect.width);
    assert_eq!(
        mask_quad.dst,
        RectI::new(
            life_rect.x + expected_fill_w,
            life_rect.y,
            life_rect.width - expected_fill_w,
            life_rect.height
        )
    );
    assert_eq!(mask_quad.tint, [0, 0, 0, 128]);

    let txt_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.widget == life_txt_id))
        .expect("real LifeTxt text command must be emitted");
    assert!(
        mask_idx < txt_idx,
        "real [Life] mask quad (idx={mask_idx}) must appear before LifeTxt (idx={txt_idx})"
    );

    let keys = host.collect_active_sprite_keys(&draw);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let loaded = atlas.fill_from(&mut source, &keys);
    assert!(loaded > 0);
    assert!(atlas.overflow().is_empty(), "atlas overflow on world HUDs");
    for key in &keys {
        assert!(
            atlas.entry(*key).is_some(),
            "missing sprite key in atlas: {key:?}"
        );
    }
}

#[test]
fn format_status_remaining_time_matches_legacy_rules() {
    assert_eq!(format_status_remaining_time(-1), "N/A");
    assert_eq!(format_status_remaining_time(7200), " 2h");
    assert_eq!(format_status_remaining_time(900), " 15m");
    assert_eq!(format_status_remaining_time(195), "3:15");
    assert_eq!(format_status_remaining_time(5), "0:05");
    assert_eq!(format_status_remaining_time(600), "10:00");
    assert_eq!(format_status_remaining_time(0), "0:00");
}

#[test]
fn role_status_local_statuses_render_icons_and_timers() {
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
            .expect("open role status");
        bind_legacy_role_status_widgets(screen);
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    feed_vitals(
        &mut host,
        TestVitals {
            level: 50,
            exp: 1000,
            hp: (1000, 1000),
            mp: (400, 400),
            sta: (100, 100),
        },
    );
    host.tick(100);

    let (root_abs, slot0_local, slot1_local, slot0_id, slot1_id, timer_id) = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_STATUS_HASH)
            .unwrap();
        let root_abs = screen.tree.widget(screen.root).unwrap().absolute;
        let slot0_id = screen.tree.find("StatusPic0").unwrap();
        let slot1_id = screen.tree.find("StatusPic1").unwrap();
        let timer_id = screen.tree.find("txtStatusLeftTime").unwrap();
        (
            root_abs,
            screen.tree.widget(slot0_id).unwrap().local,
            screen.tree.widget(slot1_id).unwrap().local,
            slot0_id,
            slot1_id,
            timer_id,
        )
    };

    let buff0_key = SpriteKey::from_path(r"\spr\ui\buff0.spr", 0);
    let custom0_key = SpriteKey::from_path(r"\spr\ui\custom0.spr", 0);
    let metrics = FixedMetrics { per_char: 7 };

    // Empty local_statuses emits 0 buff quads and 0 timer texts.
    let empty_draw = host.draw_list(100, &metrics);
    assert!(
        !empty_draw.quads().any(|q| q.widget == slot0_id
            || q.widget == slot1_id
            || q.key == buff0_key
            || q.key == custom0_key),
        "empty local_statuses must emit 0 buff quads"
    );
    assert!(
        !empty_draw
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(t) if t.widget == timer_id)),
        "empty local_statuses must emit 0 buff timer texts"
    );

    // Feed status_id = 0 (195s -> "3:15") and status_id = 154 (permanent -> "N/A").
    feed_s2c(
        &mut host,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 0,
            active: true,
            duration_ticks: 195 * 18,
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
    host.tick(100);

    let draw = host.draw_list(100, &metrics);
    let expected_icon0 = RectI::new(
        root_abs.x + slot0_local.x + 290,
        root_abs.y + slot0_local.y - 48,
        slot0_local.width,
        slot0_local.height,
    );
    let expected_icon1 = RectI::new(
        root_abs.x + slot1_local.x + 290,
        root_abs.y + slot1_local.y - 48,
        slot1_local.width,
        slot1_local.height,
    );

    let q0 = draw
        .quads()
        .find(|q| q.key == buff0_key)
        .expect("status_id=0 buff icon quad");
    assert_eq!(q0.widget, slot0_id);
    assert_eq!(q0.dst, expected_icon0);

    let q1 = draw
        .quads()
        .find(|q| q.key == custom0_key)
        .expect("status_id=154 custom buff icon quad");
    assert_eq!(q1.widget, slot1_id);
    assert_eq!(q1.dst, expected_icon1);

    let timer_cmds: Vec<_> = draw
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text(t) if t.widget == timer_id => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(timer_cmds.len(), 2, "expected 2 buff timer labels");

    assert_eq!(timer_cmds[0].text.as_ref(), "3:15");
    assert_eq!(timer_cmds[0].rect.x, expected_icon0.x - 1);
    assert_eq!(
        timer_cmds[0].rect.y,
        expected_icon0.y + expected_icon0.height + 8
    );
    assert_eq!(timer_cmds[0].font, 12);
    assert_eq!(timer_cmds[0].color, [255, 255, 255]);
    assert_eq!(timer_cmds[0].border, Some([9, 9, 9]));

    assert_eq!(timer_cmds[1].text.as_ref(), "N/A");
    assert_eq!(timer_cmds[1].rect.x, expected_icon1.x - 1);
    assert_eq!(
        timer_cmds[1].rect.y,
        expected_icon1.y + expected_icon1.height + 8
    );
    assert_eq!(timer_cmds[1].font, 12);
    assert_eq!(timer_cmds[1].color, [255, 255, 255]);
    assert_eq!(timer_cmds[1].border, Some([9, 9, 9]));
}

#[test]
fn unchanged_hud_skips_writes_and_reopen_refreshes() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping: real client data dir not present");
        return;
    };

    const MINIMAP_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=600\r\nTop=0\r\nWidth=150\r\nHeight=170\r\n\
[txtSceneName]\r\n._WndType=WndText\r\n._Parent=wndMain\r\n$Text=stale_map\r\n\
[txtScenePos]\r\n._WndType=WndText\r\n._Parent=wndMain\r\n$Text=0/0\r\n\
[txtFlagPos]\r\n._WndType=WndText\r\n._Parent=wndMain\r\n$Text=stale_flag\r\n\
[txtTime]\r\n._WndType=WndText\r\n._Parent=wndMain\r\n$Text=stale_time\r\n";

    let mut role_doc = parse_layout(SYNTHETIC_ROLE_STATUS_INI, LEGACY_ROLE_STATUS_HASH);
    prepare_legacy_role_status_layout(&mut role_doc);
    let minimap_doc = parse_layout(MINIMAP_INI, LEGACY_MINIMAP_HASH);
    let regional_doc = parse_layout(MINIMAP_INI, LEGACY_REGIONAL_MAP_HASH);

    let mut docs = world_item_layouts();
    docs.push(role_doc);
    docs.push(minimap_doc);
    docs.push(regional_doc);

    let vfs = world_vfs_from_data_dir(&data_dir);
    let build_host = || {
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let session = GameSession::new(sim);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs.clone()),
            (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open_full(LEGACY_ROLE_STATUS_HASH, false, false));
        assert!(shell.open_full(LEGACY_MINIMAP_HASH, false, false));
        assert!(shell.open_full(LEGACY_REGIONAL_MAP_HASH, false, false));
        for screen in shell.screens_mut() {
            if screen.hash == LEGACY_ROLE_STATUS_HASH {
                bind_legacy_role_status_widgets(screen);
            }
        }
        let mut host = ScreenHost::new(VIEWPORT, shell);
        host.attach_world_items(session, &vfs, None)
            .expect("attach world items");
        host
    };

    let mut host = build_host();

    let metrics = FixedMetrics { per_char: 8 };
    let get_prop_arc = |host: &ScreenHost, screen_hash: u32, widget: &str, key: &str| -> Arc<str> {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == screen_hash)
            .expect("screen open");
        let id = screen.tree.find(widget).expect("widget exists");
        match screen.tree.widget(id).unwrap().props.get(key) {
            Some(RawValue::Text(arc)) => Arc::clone(arc),
            other => panic!("expected RawValue::Text for {widget}.{key}, got {other:?}"),
        }
    };

    feed_vitals(
        &mut host,
        TestVitals {
            level: 42,
            exp: 98_765,
            hp: (500, 1000),
            mp: (120, 400),
            sta: (60, 100),
        },
    );
    host.tick_with(100, &metrics);

    let life_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "LifeTxt", "$Text");
    let mana_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ManaTxt", "$Text");
    let sta_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "StaminaTxt", "$Text");
    let lvl_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "BtnLevel", "$Label");
    let exp_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ExpTxt", "$Text");
    let ico_1 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "Ico-Exp", "$Label");
    assert_eq!(life_1.as_ref(), "500/1000");
    assert_eq!(mana_1.as_ref(), "120/400");
    assert_eq!(sta_1.as_ref(), "60/100");
    assert_eq!(lvl_1.as_ref(), "42");
    let expected_exp_txt = host
        .world_session()
        .and_then(|s| s.local_next_level_exp())
        .filter(|&n| n > 0)
        .map_or_else(
            || "98765(0.00%)".to_owned(),
            |n| {
                format!(
                    "98765({:.2}%)",
                    (98_765_f64 / n as f64).clamp(0.0, 1.0) * 100.0
                )
            },
        );
    assert_eq!(exp_1.as_ref(), expected_exp_txt.as_str());
    assert_eq!(ico_1.as_ref(), "0");

    let mm_pos_1 = get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtScenePos", "$Text");
    let mm_flag_1 = get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtFlagPos", "$Text");
    let mm_time_1 = get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtTime", "$Text");
    assert_eq!(mm_pos_1.as_ref(), "156/156");
    assert_eq!(mm_flag_1.as_ref(), "");

    // Regional map txtTime must be hidden on first sync.
    let regional_time_hidden = |host: &ScreenHost| -> bool {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .expect("regional map open");
        let id = screen.tree.find("txtTime").expect("txtTime");
        let w = screen.tree.widget(id).unwrap();
        w.flags.contains(WidgetFlags::HIDDEN) && !w.flags.contains(WidgetFlags::INTERACTIVE)
    };
    assert!(regional_time_hidden(&host));

    // Unchanged tick must skip property re-insertions (identical Arc<str> pointers).
    host.tick_with(116, &metrics);
    assert!(Arc::ptr_eq(
        &life_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "LifeTxt", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &mana_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ManaTxt", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &sta_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "StaminaTxt", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &lvl_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "BtnLevel", "$Label")
    ));
    assert!(Arc::ptr_eq(
        &exp_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ExpTxt", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &ico_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "Ico-Exp", "$Label")
    ));
    assert!(Arc::ptr_eq(
        &mm_pos_1,
        &get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtScenePos", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &mm_flag_1,
        &get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtFlagPos", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &mm_time_1,
        &get_prop_arc(&host, LEGACY_MINIMAP_HASH, "txtTime", "$Text")
    ));
    assert!(regional_time_hidden(&host));

    // Changing only HP updates LifeTxt while leaving unchanged HUD properties untouched.
    let updated_vitals = TestVitals {
        level: 42,
        exp: 98_765,
        hp: (750, 1000),
        mp: (120, 400),
        sta: (60, 100),
    };
    feed_vitals(&mut host, updated_vitals);
    host.tick_with(132, &metrics);
    let life_2 = get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "LifeTxt", "$Text");
    assert_eq!(life_2.as_ref(), "750/1000");
    assert!(!Arc::ptr_eq(&life_1, &life_2));
    assert!(Arc::ptr_eq(
        &mana_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ManaTxt", "$Text")
    ));
    assert!(Arc::ptr_eq(
        &exp_1,
        &get_prop_arc(&host, LEGACY_ROLE_STATUS_HASH, "ExpTxt", "$Text")
    ));

    // Rebuilding/reopening fresh HUD screens must initialize all properties and hide regional txtTime on first sync.
    let mut reopened = build_host();
    assert!(
        !regional_time_hidden(&reopened),
        "freshly reopened regional map starts with txtTime visible"
    );
    feed_vitals(&mut reopened, updated_vitals);
    reopened.tick_with(148, &metrics);
    assert_eq!(
        get_prop_arc(&reopened, LEGACY_ROLE_STATUS_HASH, "LifeTxt", "$Text").as_ref(),
        "750/1000"
    );
    assert_eq!(
        get_prop_arc(&reopened, LEGACY_ROLE_STATUS_HASH, "ManaTxt", "$Text").as_ref(),
        "120/400"
    );
    assert_eq!(
        get_prop_arc(&reopened, LEGACY_ROLE_STATUS_HASH, "BtnLevel", "$Label").as_ref(),
        "42"
    );
    assert_eq!(
        get_prop_arc(&reopened, LEGACY_ROLE_STATUS_HASH, "Ico-Exp", "$Label").as_ref(),
        "0"
    );
    assert!(
        regional_time_hidden(&reopened),
        "reopened regional map must hide txtTime on first sync"
    );
}
