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
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{
    bind_legacy_gather_progress_widgets, bind_legacy_system_status_widgets,
    draw_gather_progress_overlay, open_legacy_sprite_source, prepare_legacy_gather_progress_layout,
    prepare_legacy_system_status_layout, sync_system_status_hud, world_item_layouts, ScreenHost,
    WorldBootstrap, LEGACY_GATHER_PROGRESS_HASH, LEGACY_SYSTEM_STATUS_HASH,
};
use jx2_screens::login::{LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    load_layout_from_pak, parse_layout, DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI,
    SpriteKey, WidgetFlags, WndClass,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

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
    let game_port = spawn_mock_game_server(&rt);
    let bishop_addr = spawn_mock_bishop(&rt, game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "Kinh Đô".into(),
        addr: bishop_addr,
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
}
