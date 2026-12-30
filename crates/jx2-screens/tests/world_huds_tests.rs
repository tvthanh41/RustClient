#[path = "support/game_heartbeat.rs"]
mod game_heartbeat;

use game_heartbeat::GameHeartbeat;
use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_app::{BuyerStallStage, GameSession};
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_ENTER_GAME, BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::player::{AntiAddictionState, RoleSex};
use jx2_protocol::{
    C2sExtendChat, C2sTradeCmd, ClientPacket, ProtocolDispatcher, S2cNpcMinSync,
    S2cPlayerNormalSync, S2cSyncWorld, S2cTeamSync, ServerPacket, TeamSubCmd,
};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::host::{
    bind_legacy_gather_progress_widgets, bind_legacy_interactive_bar_widgets,
    bind_legacy_system_status_widgets, draw_gather_progress_overlay, open_legacy_sprite_source,
    prepare_legacy_gather_progress_layout, prepare_legacy_interactive_bar_layout,
    prepare_legacy_system_status_layout, sync_system_status_hud, world_item_layouts, ScreenHost,
    WorldBootstrap, LEGACY_CHAT_PANEL_HASH, LEGACY_GATHER_PROGRESS_HASH,
    LEGACY_INTERACTIVE_BAR_HASH, LEGACY_SYSTEM_STATUS_HASH, SCRIPT_INTERACTIVE_EXPAND,
    SCRIPT_INTERACTIVE_PARTY, SCRIPT_INTERACTIVE_STALL, SCRIPT_INTERACTIVE_TRADE,
    SCRIPT_INTERACTIVE_UNEXPAND, SCRIPT_INTERACTIVE_WHISPER,
};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_social::PartyRoleState;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, DrawItem, DrawList, LayoutLoader, PointI,
    RectI, SpriteKey, UiAction, UiEvent, WidgetFlags, WndClass,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc;

const VIEWPORT: (u32, u32) = (800, 600);

const SYNTHETIC_SYSTEM_STATUS_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=660\r\n\
Top=2\r\n\
Width=132\r\n\
Height=22\r\n\
DummyWnd=1\r\n\
AutoAglin=1\r\n\
\r\n\
[txtGameTitle]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=4\r\n\
Top=4\r\n\
Width=124\r\n\
Height=14\r\n\
Font=12\r\n\
Color=255,255,255\r\n\
$Text=\r\n";

const SYNTHETIC_GATHER_PROGRESS_INI: &[u8] = b"\
[Main]\r\n\
._WndType=WndWindow\r\n\
Left=272\r\n\
Top=436\r\n\
Width=256\r\n\
Height=24\r\n\
AutoAglin=1\r\n\
\r\n\
[Main_01]\r\n\
Left=384\r\n\
Top=604\r\n\
\r\n\
[Main_02]\r\n\
Left=512\r\n\
Top=556\r\n\
\r\n\
[Main_03]\r\n\
Left=832\r\n\
Top=916\r\n\
\r\n\
[ProgressBar]\r\n\
._WndType=WndWindow\r\n\
._Parent=Main\r\n\
Left=8\r\n\
Top=4\r\n\
Width=100\r\n\
Height=16\r\n\
ShadowColor=0,0,0\r\n\
ShadowColorAlpha=128\r\n\
\r\n\
[TxtDiscrib]\r\n\
._WndType=WndText\r\n\
._Parent=Main\r\n\
Left=8\r\n\
Top=4\r\n\
Width=100\r\n\
Height=16\r\n\
Font=12\r\n\
Color=255,255,255\r\n\
$Text=Default\r\n";

const SYNTHETIC_INTERACTIVE_BAR_INI: &[u8] = b"\
[UiConfig]\r\n\
Version=1\r\n\
\r\n\
[test]\r\n\
Debug=1\r\n\
\r\n\
[WndMain]\r\n\
._WndType=WndWindow\r\n\
Left=100\r\n\
Top=520\r\n\
Width=260\r\n\
Height=32\r\n\
DummyWnd=1\r\n\
AutoAglin=1\r\n\
\r\n\
[WndMain_01]\r\n\
Left=212\r\n\
Top=688\r\n\
\r\n\
[WndMain_02]\r\n\
Left=340\r\n\
Top=640\r\n\
\r\n\
[WndMain_03]\r\n\
Left=660\r\n\
Top=1000\r\n\
\r\n\
[BntJiaoHu]\r\n\
._WndType=WndWindow\r\n\
Left=0\r\n\
Top=0\r\n\
Width=230\r\n\
Height=32\r\n\
\r\n\
[ImgEnergyProcess]\r\n\
._WndType=WndImage\r\n\
Left=0\r\n\
Top=26\r\n\
Width=230\r\n\
Height=6\r\n\
\r\n\
[BtnExpand]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=237\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BtnUnexpand]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=237\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu1]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=2\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu2]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=24\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu3]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=46\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu4]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=68\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu5]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=90\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu6]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=112\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu7]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=134\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu8]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=156\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
DummyWnd=1\r\n\
\r\n\
[BntJiaoHu9]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=178\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntJiaoHu10]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=200\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BtnJXDailyGuide]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=222\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n\
\r\n\
[BntStateChess]\r\n\
._WndType=WndButton\r\n\
._Parent=WndMain\r\n\
Left=156\r\n\
Top=4\r\n\
Width=20\r\n\
Height=20\r\n";

fn legacy_data_dir() -> Option<PathBuf> {
    let path = std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data"));
    path.is_dir().then_some(path)
}

fn world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "ui.pak", "settings.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.is_file() {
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

fn spawn_mock_game_server(
    rt: &Runtime,
) -> (
    u16,
    mpsc::UnboundedSender<ServerPacket>,
    mpsc::UnboundedReceiver<ClientPacket>,
) {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind game server");
    let port = listener.local_addr().unwrap().port();
    let (c2s_tx, c2s_rx) = mpsc::unbounded_channel();
    let (s2c_tx, mut s2c_rx) = mpsc::unbounded_channel::<ServerPacket>();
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
        let player_sync = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 101,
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
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "ThanhLong".to_owned(),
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
        }));
        let player_bytes = dispatcher.encode_s2c(&player_sync).unwrap();
        let _ = peer_writer
            .write_packet(BytesMut::from(&player_bytes[..]))
            .await;
        let sync_end_bytes = dispatcher.encode_s2c(&ServerPacket::SyncEnd).unwrap();
        let _ = peer_writer
            .write_packet(BytesMut::from(&sync_end_bytes[..]))
            .await;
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
                            if let Ok(pkt) = dispatcher.decode_c2s(&frame) {
                                if matches!(pkt, ClientPacket::SyncTime { .. }) {
                                    continue;
                                }
                                let _ = c2s_tx.send(pkt);
                            }
                        }
                        Err(_) => break,
                    }
                }
                maybe_pkt = s2c_rx.recv() => {
                    let Some(pkt) = maybe_pkt else {
                        break;
                    };
                    let bytes = dispatcher.encode_s2c(&pkt).expect("encode S2C");
                    if peer_writer.write_packet(BytesMut::from(&bytes[..])).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
    (port, s2c_tx, c2s_rx)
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

fn send_s2c_and_wait(
    host: &mut ScreenHost,
    s2c_tx: &mpsc::UnboundedSender<ServerPacket>,
    pkt: ServerPacket,
    now_ms: &mut u32,
    pred: impl Fn(&GameSession) -> bool,
) {
    s2c_tx.send(pkt).expect("queue S2C packet");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        *now_ms += 16;
        host.tick(*now_ms);
        if host.world_session().is_some_and(&pred) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for S2C state transition"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_c2s_matching(
    host: &mut ScreenHost,
    c2s_rx: &mut mpsc::UnboundedReceiver<ClientPacket>,
    now_ms: &mut u32,
    pred: impl Fn(&ClientPacket) -> bool,
    desc: &str,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        *now_ms += 16;
        host.tick(*now_ms);
        while let Ok(pkt) = c2s_rx.try_recv() {
            if pred(&pkt) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {desc}");
}

fn assert_no_interactive_c2s_packet(
    host: &mut ScreenHost,
    c2s_rx: &mut mpsc::UnboundedReceiver<ClientPacket>,
    now_ms: &mut u32,
    context: &str,
) {
    for _ in 0..3 {
        *now_ms += 16;
        host.tick(*now_ms);
        std::thread::sleep(Duration::from_millis(15));
    }
    while let Ok(pkt) = c2s_rx.try_recv() {
        assert!(
            !matches!(
                pkt,
                ClientPacket::Trade(_) | ClientPacket::Team(_) | ClientPacket::StallViewStall(_)
            ),
            "unexpected interactive C2S packet emitted for {context}: {pkt:?}"
        );
    }
}

fn chat_input_text(host: &ScreenHost) -> Option<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)?;
    let id = screen
        .tree
        .find("ChatInputEdit")
        .or_else(|| screen.tree.find("InputEdit"))?;
    Some(screen.edit_value(id))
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

#[test]
fn system_status_opens_top_right_and_syncs_realm_name_or_default() {
    let mut doc = parse_layout(SYNTHETIC_SYSTEM_STATUS_INI, LEGACY_SYSTEM_STATUS_HASH);
    prepare_legacy_system_status_layout(&mut doc);

    let mut loader = LayoutLoader::from_docs(vec![doc]);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_SYSTEM_STATUS_HASH, false, false));

    let screen = &mut shell.screens_mut()[0];
    bind_legacy_system_status_widgets(screen);

    let root = screen.tree.widget(screen.root).expect("Main root");
    assert!(
        root.absolute.x >= 660,
        "KUiSystemStatus must open top-right (got Left={})",
        root.absolute.x
    );
    assert_eq!(root.absolute.y, 2);

    let title_id = screen.tree.find("txtGameTitle").expect("txtGameTitle");
    assert_eq!(
        screen.tree.widget(title_id).unwrap().class,
        WndClass::WndText
    );

    sync_system_status_hud(screen, Some("Tương Dương"));
    assert_eq!(
        screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("Tương Dương")
    );

    sync_system_status_hud(screen, None);
    assert_eq!(
        screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("VLTK2")
    );

    sync_system_status_hud(screen, Some("   "));
    assert_eq!(
        screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("VLTK2")
    );
}

#[test]
fn system_status_tick_without_login_falls_back_to_vltk2() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping world simulation test: data dir not found");
        return;
    };
    let mut doc = parse_layout(SYNTHETIC_SYSTEM_STATUS_INI, LEGACY_SYSTEM_STATUS_HASH);
    prepare_legacy_system_status_layout(&mut doc);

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
    assert!(shell.open_full(LEGACY_SYSTEM_STATUS_HASH, false, false));
    {
        let screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_SYSTEM_STATUS_HASH)
            .expect("KUiSystemStatus open");
        bind_legacy_system_status_widgets(screen);
    }

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    host.tick(100);

    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYSTEM_STATUS_HASH)
        .expect("KUiSystemStatus open");
    let title_id = screen.tree.find("txtGameTitle").expect("txtGameTitle");
    assert_eq!(
        screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("VLTK2")
    );
}

#[test]
fn gather_progress_hidden_by_default_and_overlay_draws_mask_and_label() {
    let mut doc = parse_layout(SYNTHETIC_GATHER_PROGRESS_INI, LEGACY_GATHER_PROGRESS_HASH);
    prepare_legacy_gather_progress_layout(&mut doc);

    for variant in ["Main_01", "Main_02", "Main_03"] {
        let sec = doc
            .sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(variant))
            .unwrap_or_else(|| panic!("{variant} must be preserved for AutoAglin=1"));
        assert!(
            sec.parent.is_none(),
            "{variant} must keep explicit parent unset for resolution_sections"
        );
    }

    let mut loader = LayoutLoader::from_docs(vec![doc.clone()]);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_GATHER_PROGRESS_HASH, false, false));

    let screen = &mut shell.screens_mut()[0];
    bind_legacy_gather_progress_widgets(screen);

    assert!(
        screen
            .tree
            .widget(screen.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "KUiGatherProgress must be hidden by default"
    );

    let mut hidden_draw = DrawList::default();
    draw_gather_progress_overlay(screen, 0.5, "Gathering", &mut hidden_draw);
    assert!(
        hidden_draw.is_empty(),
        "hidden KUiGatherProgress must not emit overlay items"
    );

    screen
        .tree
        .widget_mut(screen.root)
        .unwrap()
        .flags
        .remove(WidgetFlags::HIDDEN);

    let bar_id = screen.tree.find("ProgressBar").expect("ProgressBar");
    let bar_rect = screen.tree.widget(bar_id).unwrap().absolute;
    let txt_id = screen.tree.find("TxtDiscrib").expect("TxtDiscrib");

    let mut part = DrawList::default();
    draw_gather_progress_overlay(screen, 0.5, "Đang tụ khí", &mut part);

    let (mask_idx, mask_quad) = part
        .items
        .iter()
        .enumerate()
        .find_map(|(idx, item)| match item {
            DrawItem::Quad(q) if q.widget == bar_id && q.key == SpriteKey::SOLID => {
                Some((idx, q.clone()))
            }
            _ => None,
        })
        .expect("0.5 progress must emit right-to-left ShadowColor mask quad");

    assert_eq!(
        mask_quad.dst,
        RectI::new(bar_rect.x + 50, bar_rect.y, 50, bar_rect.height)
    );
    assert_eq!(mask_quad.tint, [0, 0, 0, 128]);
    assert_eq!(part.stats.quads, 1);

    let (txt_idx, txt_cmd) = part
        .items
        .iter()
        .enumerate()
        .find_map(|(idx, item)| match item {
            DrawItem::Text(t) if t.widget == txt_id => Some((idx, t.clone())),
            _ => None,
        })
        .expect("TxtDiscrib label must be emitted");
    assert_eq!(txt_cmd.text.as_ref(), "Đang tụ khí");
    assert_eq!(part.stats.texts, 1);
    assert!(
        mask_idx < txt_idx,
        "mask quad (idx={mask_idx}) must render before TxtDiscrib (idx={txt_idx})"
    );

    let mut full_part = DrawList::default();
    draw_gather_progress_overlay(screen, 1.0, "Complete", &mut full_part);
    assert!(
        !full_part
            .quads()
            .any(|q| q.widget == bar_id && q.key == SpriteKey::SOLID),
        "1.0 progress must not emit a mask quad"
    );

    let mut loader_1920 = LayoutLoader::from_docs(vec![doc]);
    loader_1920.set_exact_width_overrides(true);
    let mut shell_1920 = DawnUiShell::new(
        loader_1920,
        (1920, 1080),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell_1920.open_full(LEGACY_GATHER_PROGRESS_HASH, false, false));
    let root_1920 = shell_1920.screens()[0]
        .tree
        .widget(shell_1920.screens()[0].root)
        .unwrap();
    assert_eq!(
        root_1920.absolute.y, 916,
        "1920x1080 viewport must apply Main_03 AutoAglin override"
    );
}

#[test]
fn real_pak_world_entry_opens_system_status_and_hides_gather_progress() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping real client test: data dir not found");
        return;
    };
    let source: Rc<RefCell<PakSpriteSource>> = open_legacy_sprite_source(&data_dir)
        .expect("open legacy PAKs")
        .expect("legacy PAKs present");

    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        for (hash, label) in [
            (LEGACY_SYSTEM_STATUS_HASH, "KUiSystemStatus"),
            (LEGACY_GATHER_PROGRESS_HASH, "KUiGatherProgress"),
            (LEGACY_INTERACTIVE_BAR_HASH, "KUiInteractiveBar"),
        ] {
            let pak = archives
                .iter()
                .find(|p| p.contains_hash(hash))
                .unwrap_or_else(|| panic!("{label} ({hash:#x}) missing from legacy PAKs"));
            let doc = load_layout_from_pak(pak, hash)
                .unwrap_or_else(|err| panic!("{label} ({hash:#x}) failed to parse: {err}"));
            assert!(
                !doc.sections.is_empty(),
                "{label} ({hash:#x}) parsed with 0 sections"
            );
        }
    }

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (game_port, s2c_tx, mut c2s_rx) = spawn_mock_game_server(&rt);
    let bishop_addr = spawn_mock_bishop(&rt, game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "Kinh Đô".into(),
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
    wait_for_screen(&mut host, LEGACY_SYSTEM_STATUS_HASH, &mut now_ms);

    now_ms += 16;
    host.tick(now_ms);

    let sys_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYSTEM_STATUS_HASH)
        .expect("KUiSystemStatus (0x3c92c2b5) must be open on world entry");
    let sys_root = sys_screen.tree.widget(sys_screen.root).expect("Main");
    assert!(
        !sys_root.flags.contains(WidgetFlags::HIDDEN),
        "KUiSystemStatus must be visible"
    );
    assert!(
        sys_root.absolute.x >= 660,
        "KUiSystemStatus must be positioned top-right (got Left={})",
        sys_root.absolute.x
    );
    let title_id = sys_screen.tree.find("txtGameTitle").expect("txtGameTitle");
    assert_eq!(
        sys_screen
            .tree
            .widget(title_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("Kinh Đô")
    );

    let gather_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_GATHER_PROGRESS_HASH)
        .expect("KUiGatherProgress (0xcef6b2cb) must be loaded on world entry");
    let gather_root = gather_screen
        .tree
        .widget(gather_screen.root)
        .expect("GatherProgress Main");
    assert!(
        gather_root.flags.contains(WidgetFlags::HIDDEN),
        "KUiGatherProgress must remain hidden by default"
    );

    // Verify draw_gather_progress_overlay on the real PAK KUiGatherProgress layout.
    let mut gather_doc = {
        let borrowed = source.borrow();
        let pak = borrowed
            .archives()
            .iter()
            .find(|p| p.contains_hash(LEGACY_GATHER_PROGRESS_HASH))
            .expect("KUiGatherProgress pak");
        load_layout_from_pak(pak, LEGACY_GATHER_PROGRESS_HASH).expect("parse KUiGatherProgress")
    };
    prepare_legacy_gather_progress_layout(&mut gather_doc);
    let mut gather_loader = LayoutLoader::from_docs(vec![gather_doc]);
    gather_loader.set_exact_width_overrides(true);
    let mut gather_shell = DawnUiShell::new(
        gather_loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(gather_shell.open_full(LEGACY_GATHER_PROGRESS_HASH, false, false));
    let real_gather = &mut gather_shell.screens_mut()[0];
    bind_legacy_gather_progress_widgets(real_gather);
    real_gather
        .tree
        .widget_mut(real_gather.root)
        .unwrap()
        .flags
        .remove(WidgetFlags::HIDDEN);

    let bar_id = real_gather
        .tree
        .find("ProgressBar")
        .expect("real ProgressBar");
    let bar_rect = real_gather.tree.widget(bar_id).unwrap().absolute;
    let txt_id = real_gather
        .tree
        .find("TxtDiscrib")
        .expect("real TxtDiscrib");

    let mut part = DrawList::default();
    draw_gather_progress_overlay(real_gather, 0.5, "Thu thập", &mut part);

    let mask = part
        .quads()
        .find(|q| q.widget == bar_id && q.key == SpriteKey::SOLID)
        .expect("real ProgressBar must emit mask quad at 0.5 progress");
    let expected_fill_w =
        ((f64::from(bar_rect.width) * 0.5).round() as i32).clamp(0, bar_rect.width);
    assert_eq!(
        mask.dst,
        RectI::new(
            bar_rect.x + expected_fill_w,
            bar_rect.y,
            bar_rect.width - expected_fill_w,
            bar_rect.height
        )
    );
    assert_eq!(mask.tint, [0, 0, 0, 128]);
    assert!(
        part.texts()
            .any(|t| t.widget == txt_id && t.text.as_ref() == "Thu thập"),
        "real TxtDiscrib must render label"
    );

    // Verify KUiInteractiveBar (0xf9a4d907) opens on world entry, toggles collapse, and dispatches Trade/Whisper.
    let bar_screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
        .expect("KUiInteractiveBar (0xf9a4d907) must be open on world entry");
    assert!(
        bar_screen.tree.find("UiConfig").is_none(),
        "UiConfig metadata section must be stripped"
    );
    assert!(
        bar_screen.tree.find("test").is_none(),
        "test metadata section must be stripped"
    );
    for child_name in ["BntJiaoHu", "ImgEnergyProcess"] {
        let child_id = bar_screen
            .tree
            .find(child_name)
            .unwrap_or_else(|| panic!("{child_name} must exist in KUiInteractiveBar tree"));
        assert_eq!(
            bar_screen.tree.widget(child_id).unwrap().parent,
            Some(bar_screen.root),
            "{child_name} must be reparented to WndMain"
        );
    }
    for hidden_widget in ["BntJiaoHu", "BntJiaoHu8", "BntJiaoHu9"] {
        let id = bar_screen
            .tree
            .find(hidden_widget)
            .unwrap_or_else(|| panic!("{hidden_widget} missing"));
        let w = bar_screen.tree.widget(id).unwrap();
        assert!(
            w.flags.contains(WidgetFlags::HIDDEN),
            "{hidden_widget} must start hidden"
        );
        assert!(
            !w.flags.contains(WidgetFlags::INTERACTIVE),
            "{hidden_widget} must start non-interactive"
        );
    }
    for enabled_btn in [
        "BntJiaoHu1",
        "BntJiaoHu2",
        "BntJiaoHu3",
        "BntJiaoHu4",
        "BntJiaoHu5",
        "BntJiaoHu6",
        "BntJiaoHu7",
        "BntJiaoHu10",
        "BtnJXDailyGuide",
        "BntStateChess",
    ] {
        let id = bar_screen
            .tree
            .find(enabled_btn)
            .unwrap_or_else(|| panic!("{enabled_btn} missing"));
        let w = bar_screen.tree.widget(id).unwrap();
        assert!(
            !w.flags.contains(WidgetFlags::HIDDEN),
            "{enabled_btn} must be visible when expanded"
        );
        assert!(
            !w.flags.contains(WidgetFlags::DISABLED),
            "{enabled_btn} must be enabled"
        );
        assert!(
            w.props.get_text("Script").is_some(),
            "{enabled_btn} must have a bound Script"
        );
    }

    // Collapse via BtnUnexpand, then re-expand via BtnExpand.
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnUnexpand",
        &mut now_ms,
        &metrics,
    );
    {
        let bar = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
            .unwrap();
        assert!(bar
            .tree
            .widget(bar.tree.find("BtnUnexpand").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!bar
            .tree
            .widget(bar.tree.find("BtnExpand").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(bar
            .tree
            .widget(bar.tree.find("BntJiaoHu1").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BtnExpand",
        &mut now_ms,
        &metrics,
    );
    {
        let bar = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_INTERACTIVE_BAR_HASH)
            .unwrap();
        assert!(!bar
            .tree
            .widget(bar.tree.find("BtnUnexpand").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(bar
            .tree
            .widget(bar.tree.find("BtnExpand").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!bar
            .tree
            .widget(bar.tree.find("BntJiaoHu1").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    // Wait for local_player and SyncEnd, then establish authoritative party leader state.
    let local_deadline = Instant::now() + Duration::from_secs(5);
    while !host
        .world_session()
        .is_some_and(|s| s.sim.world.local_player.is_some() && s.sync_end_received())
    {
        now_ms += 16;
        host.tick(now_ms);
        assert!(
            Instant::now() < local_deadline,
            "timed out waiting for local_player and SyncEnd"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut sub_count = 0usize;
    let drain_deadline = Instant::now() + Duration::from_secs(3);
    while sub_count < 38 {
        now_ms += 16;
        host.tick(now_ms);
        while let Ok(pkt) = c2s_rx.try_recv() {
            if matches!(
                pkt,
                ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel { .. })
            ) {
                sub_count += 1;
            }
        }
        assert!(
            Instant::now() < drain_deadline,
            "timed out draining initial SubscribeChannel packets"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    send_s2c_and_wait(
        &mut host,
        &s2c_tx,
        ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
        &mut now_ms,
        |s| s.party_view().role == PartyRoleState::Leader,
    );
    while c2s_rx.try_recv().is_ok() {}

    const LOCAL_DW_ID: u32 = 101;
    const TARGET_DW_ID: u32 = 202;
    const MONSTER_DW_ID: u32 = 303;
    const DIALOGER_DW_ID: u32 = 304;
    const COMBAT_NPC_DW_ID: u32 = 305;
    {
        let session = host.world_session_mut().expect("world session");
        let local_key = session.sim.world.local_player.expect("local player");
        let base = session
            .sim
            .world
            .get(local_key)
            .expect("local entity")
            .clone();
        for (dw_id, kind, name) in [
            (TARGET_DW_ID, NpcKind::Player, "KiemKhach"),
            (MONSTER_DW_ID, NpcKind::Monster, "LangVuong"),
            (DIALOGER_DW_ID, NpcKind::Dialoger, "ChuTiemThuoc"),
            (COMBAT_NPC_DW_ID, NpcKind::CombatNpc, "HoVe"),
        ] {
            let mut ent = base.clone();
            ent.dw_id = dw_id;
            ent.kind = kind;
            ent.name = name.to_owned();
            session.sim.world.spawn_entity(ent).expect("spawn entity");
        }
    }
    // Mark entities as stalling so Stall inspect would fire unless guarded by the non-local Player check.
    for dw_id in [
        TARGET_DW_ID,
        MONSTER_DW_ID,
        DIALOGER_DW_ID,
        COMBAT_NPC_DW_ID,
    ] {
        send_s2c_and_wait(
            &mut host,
            &s2c_tx,
            min_sync_stall(dw_id, 1),
            &mut now_ms,
            |s| s.sim.world.entity_stall_state(dw_id) == Some(1),
        );
    }

    // Negative target cases: None, local_player, and non-player NPC kinds must fire no action.
    for (label, select_dw_id) in [
        ("selected_entity=None", None),
        ("selected_entity=local_player", Some(LOCAL_DW_ID)),
        ("selected_entity=NpcKind::Monster", Some(MONSTER_DW_ID)),
        ("selected_entity=NpcKind::Dialoger", Some(DIALOGER_DW_ID)),
        ("selected_entity=NpcKind::CombatNpc", Some(COMBAT_NPC_DW_ID)),
    ] {
        {
            let session = host.world_session_mut().expect("world session");
            match select_dw_id {
                Some(dw_id) => assert!(session.sim.world.select_entity_by_dw_id(dw_id)),
                None => assert!(session.sim.world.selected_entity().is_none()),
            }
        }
        for btn in ["BntJiaoHu1", "BntJiaoHu2", "BntJiaoHu4", "BntJiaoHu7"] {
            click_widget(
                &mut host,
                LEGACY_INTERACTIVE_BAR_HASH,
                btn,
                &mut now_ms,
                &metrics,
            );
        }
        assert_no_interactive_c2s_packet(&mut host, &mut c2s_rx, &mut now_ms, label);
        assert!(
            chat_input_text(&host).unwrap_or_default().is_empty(),
            "whisper must not prefill chat input for {label}"
        );
        assert!(
            matches!(
                host.world_session().unwrap().buyer_stall_view().stage,
                BuyerStallStage::Idle
            ),
            "stall inspect must stay Idle for {label}"
        );
    }

    // Positive target case: non-local NpcKind::Player dispatches Whisper, Trade, Party, and Stall.
    assert!(host
        .world_session_mut()
        .expect("world session")
        .sim
        .world
        .select_entity_by_dw_id(TARGET_DW_ID));

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu7",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(
        chat_input_text(&host).as_deref(),
        Some("/KiemKhach "),
        "clicking BntJiaoHu7 (Whisper) with a selected target must prefill chat input"
    );

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu1",
        &mut now_ms,
        &metrics,
    );
    wait_for_c2s_matching(
        &mut host,
        &mut c2s_rx,
        &mut now_ms,
        |pkt| {
            matches!(
                pkt,
                ClientPacket::Trade(C2sTradeCmd::ApplyStart(ref req))
                    if req.target_player_id == TARGET_DW_ID
            )
        },
        "C2sTradeCmd::ApplyStart from BntJiaoHu1",
    );

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu2",
        &mut now_ms,
        &metrics,
    );
    wait_for_c2s_matching(
        &mut host,
        &mut c2s_rx,
        &mut now_ms,
        |pkt| {
            matches!(
                pkt,
                ClientPacket::Team(ref cmd)
                    if cmd.sub_cmd == TeamSubCmd::InviteJoin && cmd.param1 == TARGET_DW_ID as i32
            )
        },
        "C2sTeamCmd::InviteJoin from BntJiaoHu2",
    );

    click_widget(
        &mut host,
        LEGACY_INTERACTIVE_BAR_HASH,
        "BntJiaoHu4",
        &mut now_ms,
        &metrics,
    );
    wait_for_c2s_matching(
        &mut host,
        &mut c2s_rx,
        &mut now_ms,
        |pkt| {
            matches!(
                pkt,
                ClientPacket::StallViewStall(ref req) if req.seller_dw_id == TARGET_DW_ID
            )
        },
        "C2sStallViewStall from BntJiaoHu4",
    );
}

#[test]
fn interactive_bar_reparents_strips_metadata_preserves_variants_and_toggles_visibility() {
    let mut doc = parse_layout(SYNTHETIC_INTERACTIVE_BAR_INI, LEGACY_INTERACTIVE_BAR_HASH);
    prepare_legacy_interactive_bar_layout(&mut doc);

    assert!(
        !doc.sections
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case("UiConfig") || s.name.eq_ignore_ascii_case("test")),
        "metadata sections UiConfig and test must be stripped"
    );

    let root_idx = doc.index_of("WndMain").expect("WndMain root");
    assert_eq!(doc.root, Some(root_idx));

    for variant in ["WndMain_01", "WndMain_02", "WndMain_03"] {
        let sec = doc
            .sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(variant))
            .unwrap_or_else(|| panic!("{variant} must be preserved for AutoAglin=1"));
        assert!(
            sec.parent.is_none(),
            "{variant} must remain unparented for resolution_sections"
        );
    }

    for child_name in ["BntJiaoHu", "ImgEnergyProcess"] {
        let sec = doc
            .sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(child_name))
            .unwrap_or_else(|| panic!("{child_name} missing"));
        assert_eq!(sec.parent.as_deref(), Some("WndMain"));
        assert_eq!(sec.parent_index, Some(root_idx));
    }

    let mut loader = LayoutLoader::from_docs(vec![doc.clone()]);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_INTERACTIVE_BAR_HASH, false, false));

    let screen = &mut shell.screens_mut()[0];
    assert!(
        screen
            .tree
            .widget(screen.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::DUMMY),
        "WndMain starts with DummyWnd=1 before binding"
    );
    bind_legacy_interactive_bar_widgets(screen, true);
    let root_flags = screen.tree.widget(screen.root).unwrap().flags;
    assert!(
        !root_flags.contains(WidgetFlags::DUMMY) && root_flags.contains(WidgetFlags::PENETRABLE),
        "bind_legacy_interactive_bar_widgets must convert DummyWnd -> PENETRABLE on WndMain"
    );

    let btn_unexpand = screen
        .tree
        .widget(screen.tree.find("BtnUnexpand").unwrap())
        .unwrap();
    let btn_expand = screen
        .tree
        .widget(screen.tree.find("BtnExpand").unwrap())
        .unwrap();
    assert!(!btn_unexpand.flags.contains(WidgetFlags::HIDDEN));
    assert_eq!(
        btn_unexpand.props.get_text("Script").as_deref(),
        Some(SCRIPT_INTERACTIVE_UNEXPAND)
    );
    assert!(btn_expand.flags.contains(WidgetFlags::HIDDEN));
    assert_eq!(
        btn_expand.props.get_text("Script").as_deref(),
        Some(SCRIPT_INTERACTIVE_EXPAND)
    );

    for (name, expected_script) in [
        ("BntJiaoHu1", SCRIPT_INTERACTIVE_TRADE),
        ("BntJiaoHu2", SCRIPT_INTERACTIVE_PARTY),
        ("BntJiaoHu4", SCRIPT_INTERACTIVE_STALL),
        ("BntJiaoHu7", SCRIPT_INTERACTIVE_WHISPER),
    ] {
        let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert!(!w.flags.contains(WidgetFlags::DISABLED));
        assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        assert_eq!(w.props.get_text("Script").as_deref(), Some(expected_script));
    }

    for name in ["BntJiaoHu", "BntJiaoHu8", "BntJiaoHu9"] {
        let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        assert!(
            w.flags.contains(WidgetFlags::HIDDEN),
            "{name} must start hidden"
        );
        assert!(
            !w.flags.contains(WidgetFlags::INTERACTIVE),
            "{name} must start non-interactive"
        );
    }

    for name in [
        "BntJiaoHu3",
        "BntJiaoHu5",
        "BntJiaoHu6",
        "BntJiaoHu10",
        "BtnJXDailyGuide",
        "BntStateChess",
    ] {
        let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert!(!w.flags.contains(WidgetFlags::DISABLED));
        assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        assert!(w.props.get_text("Script").is_some());
    }

    // Exercise hit-testing on WndMain after DummyWnd -> PENETRABLE conversion.
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100u32;
    for (name, expected_script) in [
        ("BntJiaoHu1", SCRIPT_INTERACTIVE_TRADE),
        ("BntJiaoHu2", SCRIPT_INTERACTIVE_PARTY),
        ("BntJiaoHu4", SCRIPT_INTERACTIVE_STALL),
        ("BntJiaoHu7", SCRIPT_INTERACTIVE_WHISPER),
    ] {
        let rect = shell.screens()[0]
            .tree
            .widget(shell.screens()[0].tree.find(name).unwrap())
            .unwrap()
            .absolute;
        let pos = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        now_ms += 10;
        let _ = shell.handle_with(&UiEvent::MouseMove { pos }, now_ms, &metrics);
        now_ms += 10;
        let _ = shell.handle_with(
            &UiEvent::MouseDown {
                pos,
                button: jx2_app::input::MouseButton::Left,
            },
            now_ms,
            &metrics,
        );
        now_ms += 10;
        let res = shell.handle_with(
            &UiEvent::MouseUp {
                pos,
                button: jx2_app::input::MouseButton::Left,
            },
            now_ms,
            &metrics,
        );
        assert!(
            res.actions
                .iter()
                .any(|a| matches!(a, UiAction::RunScript(s) if s == expected_script)),
            "clicking {name} through DawnUiShell must emit {expected_script}, got {:?}",
            res.actions
        );
    }

    let screen = &mut shell.screens_mut()[0];
    bind_legacy_interactive_bar_widgets(screen, false);
    assert!(screen
        .tree
        .widget(screen.tree.find("BtnUnexpand").unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(!screen
        .tree
        .widget(screen.tree.find("BtnExpand").unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    for name in [
        "BntJiaoHu1",
        "BntJiaoHu2",
        "BntJiaoHu3",
        "BntJiaoHu4",
        "BntJiaoHu5",
        "BntJiaoHu6",
        "BntJiaoHu7",
        "BntJiaoHu8",
        "BntJiaoHu9",
        "BntJiaoHu10",
        "BtnJXDailyGuide",
        "BntStateChess",
    ] {
        let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        assert!(
            w.flags.contains(WidgetFlags::HIDDEN),
            "{name} must be hidden when collapsed"
        );
    }

    let mut loader_1920 = LayoutLoader::from_docs(vec![doc]);
    loader_1920.set_exact_width_overrides(true);
    let mut shell_1920 = DawnUiShell::new(
        loader_1920,
        (1920, 1080),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell_1920.open_full(LEGACY_INTERACTIVE_BAR_HASH, false, false));
    let root_1920 = shell_1920.screens()[0]
        .tree
        .widget(shell_1920.screens()[0].root)
        .unwrap();
    assert_eq!(
        root_1920.absolute.y, 1000,
        "1920x1080 viewport must apply WndMain_03 AutoAglin override"
    );
}
