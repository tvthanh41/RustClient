use std::{
    cell::RefCell,
    fs::File,
    io::BufWriter,
    net::SocketAddr,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

use bytes::BytesMut;
use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::{BuyerStallStage, SellerStallStage, TradeStage};
use jx2_item::{
    ItemKey, ROOM_BAG, ROOM_STALL_BUY, ROOM_STALL_SELL, ROOM_STORAGE, ROOM_TRADE_PARTNER,
    ROOM_TRADE_SELF,
};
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
use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sTradeCmd, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cBoxOperationSync, S2cItemSync,
    S2cNpcMinSync, S2cOpenSaleSync, S2cOpenStoreBoxSync, S2cOpenUiSync, S2cStallAdvSync,
    S2cSyncWorld, S2cTradeApplySync, S2cTradeStartSync, S2cTradeStateSync, ServerPacket,
};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source as open_shared_legacy_sprite_source, ScreenHost,
    WorldBootstrap, LEGACY_SHOP_BUY_MODAL_HASH, LEGACY_SHOP_PANEL_HASH,
    LEGACY_SHOP_REPAIR_MODAL_HASH, LEGACY_SHOP_SELL_MODAL_HASH, LEGACY_STALL_BUY_CONFIRM_HASH,
    LEGACY_STALL_BUY_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH, LEGACY_STALL_PRICE_MODAL_HASH,
    LEGACY_STORAGE_DEPOSIT_HASH, LEGACY_STORAGE_PANEL_HASH, LEGACY_STORAGE_PW_ASK_HASH,
    LEGACY_STORAGE_PW_CHANGE_HASH, LEGACY_STORAGE_PW_SET_HASH, LEGACY_STORAGE_WITHDRAW_HASH,
    LEGACY_TRADE_INVITE_HASH, LEGACY_TRADE_PANEL_HASH,
};
use jx2_screens::login::LEGACY_LOGIN_HASH;
use jx2_screens::role_select::LEGACY_ROLE_SELECT_HASH;
use jx2_ui::layout::WndClass;
use jx2_ui::render::{
    build_draw_list, FontMetrics, PakSpriteSource, SpriteKey, SpriteSource, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{LEGACY_F4_INVENTORY_HASH, LEGACY_PROMPT_HASH};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

const LOCAL_DW_ID: u32 = 1001;
const PARTNER_DW_ID: u32 = 2002;

fn legacy_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("JX2_TEST_DATA_DIR") {
        let path = PathBuf::from(dir);
        if path.join("ui.pak").exists() {
            return Some(path);
        }
    }
    let default = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    default.join("ui.pak").exists().then_some(default)
}

fn screenshot_output_dir() -> PathBuf {
    std::env::var_os("JX2_SCREENSHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("jx2_screens_screenshots"))
}

fn open_legacy_sprite_source(data_dir: &Path) -> Rc<RefCell<PakSpriteSource>> {
    open_shared_legacy_sprite_source(data_dir)
        .expect("open legacy sprite source")
        .expect("legacy sprite source present")
}

fn full_world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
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

fn render_host_to_png(
    context: &GraphicsContext,
    host: &ScreenHost,
    source: &mut Rc<RefCell<PakSpriteSource>>,
    fonts: &jx2_text::font::FontSet,
    metrics: &FontMetrics,
    out_path: &Path,
) -> (usize, usize) {
    let draw = host.draw_list(0, metrics);
    let keys = host.collect_active_sprite_keys(&draw);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let loaded = atlas.fill_from(source, &keys);
    assert!(
        atlas.overflow().is_empty(),
        "atlas overflow for {}: {:?}",
        out_path.display(),
        atlas.overflow()
    );
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        fonts,
        (800, 600),
    )
    .expect("create UiRenderer");
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        context.offscreen_view.as_ref().unwrap(),
        &draw,
        &atlas,
        Some(wgpu::Color::BLACK),
    );

    let (width, height) = (800u32, 600u32);
    let unpadded_row_bytes = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_row_bytes = unpadded_row_bytes.div_ceil(align) * align;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("Legacy economy screenshot readback"),
        size: u64::from(padded_row_bytes * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = context.device().create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row_bytes),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| tx.send(res).unwrap());
    context.instance.poll_all(true);
    rx.recv().unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    let mut pixels = Vec::with_capacity((unpadded_row_bytes * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_row_bytes as usize;
        pixels.extend_from_slice(&mapped[start..start + unpadded_row_bytes as usize]);
    }
    if matches!(
        context.texture_format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    ) {
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
    drop(mapped);
    buffer.unmap();

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).expect("create screenshot dir");
    }
    let file = File::create(out_path).expect("create png");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(&pixels).expect("png data");
    (loaded, stats.quads_missing)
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

fn spawn_mock_bishop(rt: &Runtime, initial_roles: Vec<&'static str>, game_port: u16) -> SocketAddr {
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

fn spawn_mock_game_server_recording(rt: &Runtime) -> (u16, mpsc::Receiver<ClientPacket>) {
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
        let _ = peer_writer.write_packet(BytesMut::from(&bytes[..])).await;
        while let Ok(frame) = peer_reader.read_packet().await {
            if let Ok(pkt) = dispatcher.decode_c2s(&frame) {
                let _ = c2s_tx.send(pkt);
            }
        }
    });
    (port, c2s_rx)
}

fn feed_world_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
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

fn click_point_no_tick(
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

fn click_widget_no_tick(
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

fn click_widget(
    host: &mut ScreenHost,
    hash: u32,
    name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    click_widget_no_tick(host, hash, name, now_ms, metrics);
    host.tick(*now_ms);
}

fn assert_idle_buttons(host: &ScreenHost, hash: u32, buttons: &[&str]) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
    let draw = build_draw_list(&screen.tree);
    for &name in buttons {
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("button {name} missing on 0x{hash:08x}"));
        assert!(
            draw.quads()
                .any(|q| q.widget == id && q.key != SpriteKey::SOLID && q.key.frame == 0),
            "idle button {name} on 0x{hash:08x} must emit non-SOLID quad with key.frame == 0"
        );
    }
}

fn assert_hidden_no_draw_items(host: &ScreenHost, hash: u32, names: &[&str]) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
    let draw = build_draw_list(&screen.tree);
    for &name in names {
        let id = screen
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("placeholder {name} missing on 0x{hash:08x}"));
        assert!(
            !draw.quads().any(|q| q.widget == id),
            "hidden placeholder {name} on 0x{hash:08x} must emit zero quads"
        );
        assert!(
            !draw.texts().any(|t| t.widget == id),
            "hidden placeholder {name} on 0x{hash:08x} must emit zero text items"
        );
    }
}

fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics) {
    for ch in text.chars() {
        *now_ms += 5;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
    }
    host.tick(*now_ms);
}

fn press_key(host: &mut ScreenHost, code: AppKeyCode, now_ms: &mut u32, metrics: &FontMetrics) {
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

fn wait_for_c2s(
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

fn make_item_sync(item_id: u32, key: ItemKey, room: u8, x: u8, y: u8, price: u32) -> ServerPacket {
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

fn find_real_spr_item_key(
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

#[test]
fn legacy_scr11_13_economy_skins_icons_smart_esc_and_wgpu_renders() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy PAK test: data dir not found");
        return;
    };
    let mut source = open_legacy_sprite_source(&data_dir);
    let fonts = load_runtime_fonts(Some(&data_dir)).expect("load font.pak");
    let metrics = FontMetrics::new(&fonts);
    let out_dir = screenshot_output_dir();
    let gpu = GraphicsContext::new_headless(800, 600, RenderConfig::default()).ok();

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
        addr: bishop_addr,
    }];

    let mut now_ms = 100u32;
    let mut host =
        ScreenHost::with_login_and_paks((800, 600), realms, None, source.clone()).expect("login");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: full_world_vfs_from_data_dir(&data_dir),
        tables: None,
    });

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

    let world_deadline = Instant::now() + Duration::from_secs(15);
    while host.world_session_mut().is_none() {
        now_ms += 16;
        host.tick(now_ms);
        assert!(
            Instant::now() < world_deadline,
            "timed out waiting for world session"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // Sync local player via S2cPlayerNormalSync and spawn partner entity in AoI.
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
    now_ms += 16;
    host.tick(now_ms);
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

    let (real_item_key, real_item_sprite) = find_real_spr_item_key(&mut host, &source);

    // Put a real item in bag (0,0) for F4 sort confirm & shop sell/repair.
    feed_world_s2c(
        &mut host,
        &make_item_sync(5001, real_item_key, ROOM_BAG, 0, 0, 0),
    );
    now_ms += 16;
    host.tick(now_ms);

    // -------------------------------------------------------------------------
    // 1. SCR-11 Trade Invite (0x6c932e87) & Trade Panel (0x69104ac6)
    // -------------------------------------------------------------------------
    assert!(
        host.shell().loader().by_hash(LEGACY_PROMPT_HASH).is_some(),
        "LEGACY_PROMPT_HASH must remain loaded for F4 sort confirm"
    );
    assert!(
        host.shell()
            .loader()
            .by_hash(LEGACY_TRADE_INVITE_HASH)
            .is_some(),
        "LEGACY_TRADE_INVITE_HASH clone must be loaded"
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(PARTNER_DW_ID)),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(matches!(
        host.world_session_mut().unwrap().trade_view().stage,
        TradeStage::InvitePrompt { .. }
    ));
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_TRADE_INVITE_HASH),
        "Trade invite must open LEGACY_TRADE_INVITE_HASH (0x6c932e87)"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "Trade invite must NOT open LEGACY_PROMPT_HASH (owned by F4 sort confirm)"
    );
    {
        let invite = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_TRADE_INVITE_HASH)
            .unwrap();
        for hidden in ["NpcPic", "ImgHead"] {
            if let Some(id) = invite.tree.find(hidden) {
                assert!(invite
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN));
            }
        }
        let invite_draw = build_draw_list(&invite.tree);
        for (btn, label) in [("FirstBtn", "Accept"), ("SecondBtn", "Decline")] {
            let id = invite.tree.find(btn).expect(btn);
            assert!(
                invite_draw
                    .texts()
                    .any(|t| t.widget == id && t.text.as_ref() == label),
                "Trade invite {btn} must emit label {label:?}"
            );
        }
    }
    assert_idle_buttons(&host, LEGACY_TRADE_INVITE_HASH, &["FirstBtn", "SecondBtn"]);

    // Accept invite -> server opens trade panel (0x69104ac6).
    while c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut host,
        LEGACY_TRADE_INVITE_HASH,
        "FirstBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
            matches!(pkt, ClientPacket::Trade(C2sTradeCmd::ReplyStart(r)) if r.accept)
        })
        .is_some(),
        "FirstBtn on Trade Invite must emit TradeReplyStart(accept=true)"
    );

    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, PARTNER_DW_ID)),
    );
    feed_world_s2c(
        &mut host,
        &make_item_sync(5010, real_item_key, ROOM_TRADE_SELF, 0, 0, 0),
    );
    feed_world_s2c(
        &mut host,
        &make_item_sync(5011, real_item_key, ROOM_TRADE_PARTNER, 1, 0, 0),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_TRADE_PANEL_HASH),
        "Active trade must open LEGACY_TRADE_PANEL_HASH (0x69104ac6)"
    );
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_TRADE_PANEL_HASH)
            .unwrap();
        for edit_name in ["SelfMoneyGold", "SelfMoneySilver", "SelfMoneyCoin"] {
            let id = screen.tree.find(edit_name).expect(edit_name);
            assert_eq!(screen.tree.widget(id).unwrap().class, WndClass::WndEdit);
        }
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(keys
            .iter()
            .any(|&k| k != SpriteKey::SOLID && k != real_item_sprite));
        assert!(
            keys.contains(&real_item_sprite),
            "Legacy Trade grid must emit real .spr item icon"
        );
        let main_rect = screen.tree.widget(screen.root).unwrap().absolute;
        assert_eq!(
            (main_rect.width, main_rect.height),
            (281, 411),
            "Trade Main must retain clickable 281x411 bounds after clearing backdrop Image"
        );
        let trade_draw = build_draw_list(&screen.tree);
        assert!(
            !trade_draw
                .quads()
                .any(|q| q.widget == screen.root && q.key != SpriteKey::SOLID),
            "Trade Main must emit no backdrop sprite quad"
        );
        assert!(
            !draw.quads().any(|q| q.key.hash == 0xdd81_9758),
            "Trade Main protruding backdrop 0xdd819758 must not appear in host draw_list"
        );
        let img_back = screen.tree.find("ImgBack").expect("ImgBack");
        assert!(
            draw.quads()
                .any(|q| q.widget == img_back && q.key.hash == 0xa9c9_3b30),
            "Trade ImgBack must emit its backdrop sprite quad (0xa9c93b30)"
        );
        assert!(
            screen.tree.hit_test(main_rect.center()).is_some(),
            "Trade panel must remain hit-testable after clearing Main Image"
        );
        for (widget_name, expected) in [
            ("SelfName", "ThanhLong"),
            ("OtherName", "PartnerHero"),
            ("OtherLevel", "Lv.60"),
            ("OtherMoneyGold", "0"),
        ] {
            let id = screen.tree.find(widget_name).expect(widget_name);
            assert!(
                draw.texts()
                    .any(|t| t.widget == id && t.text.as_ref() == expected),
                "Trade must emit {widget_name} text {expected:?}"
            );
        }
        let trade_title = screen.tree.find("TxtTitle").expect("TxtTitle");
        assert!(
            draw.texts()
                .any(|t| t.widget == trade_title && !t.text.trim().is_empty()),
            "Trade must emit non-empty TxtTitle text"
        );
        for hidden in [
            "TxtOtherCarryLabel",
            "TxtOtherCarry",
            "TxtSelfCarryLabel",
            "TxtSelfCarry",
        ] {
            if let Some(id) = screen.tree.find(hidden) {
                assert!(
                    screen
                        .tree
                        .widget(id)
                        .unwrap()
                        .flags
                        .contains(WidgetFlags::HIDDEN),
                    "Trade placeholder {hidden} must be hidden"
                );
            }
        }
        if let Some(ctx) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                ctx,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("19_trade.png"),
            );
            assert_eq!(missing, 0, "19_trade.png had {missing} missing quads");
        }
    }

    // Lock self via OkBtn + partner locked -> verify 6s confirm cooldown gate -> SmartEsc cancels.
    while c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "OkBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
            matches!(pkt, ClientPacket::Trade(C2sTradeCmd::StateChange(c)) if c.new_state == 1)
        })
        .is_some(),
        "OkBtn must emit Trade Lock"
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_LOCKED,
        )),
    );
    now_ms += 16;
    host.tick(now_ms);
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_TRADE_PANEL_HASH)
            .unwrap();
        let trade_btn = screen.tree.find("TradeBtn").unwrap();
        assert!(
            screen
                .tree
                .widget(trade_btn)
                .unwrap()
                .flags
                .contains(WidgetFlags::DISABLED),
            "TradeBtn must be disabled during 6s confirm cooldown"
        );
    }
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_TRADE_PANEL_HASH),
        "SmartEsc must close legacy Trade panel"
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStateSync(S2cTradeStateSync::new(0)),
    );
    now_ms += 16;
    host.tick(now_ms);

    // -------------------------------------------------------------------------
    // 2. SCR-11 Seller Stall (0x6b461df4), Price Modal (0xd05ea8b1),
    //    Buyer Stall (0x7bc72b99), Buy Confirm (0xa64f06af)
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut host,
        &make_item_sync(6001, real_item_key, ROOM_STALL_SELL, 0, 0, 12_345),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host.open_stall_manage(), "open_stall_manage must succeed");
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH),
        "Seller stall must open LEGACY_STALL_MANAGE_PANEL_HASH (0x6b461df4)"
    );
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH)
            .unwrap();
        let adv = screen.tree.find("EdtSellAdv").expect("EdtSellAdv");
        assert_eq!(screen.tree.widget(adv).unwrap().class, WndClass::WndEdit);
        let switch_btn = screen.tree.find("BtnSwitchStall").unwrap();
        let cancel_btn = screen.tree.find("BtnCancelStall").unwrap();
        assert!(!screen
            .tree
            .widget(switch_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(screen
            .tree
            .widget(cancel_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));

        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.contains(&real_item_sprite),
            "Stall Manage must emit real .spr item icon"
        );
        let header_id = screen.tree.find("TxtHeader").expect("TxtHeader");
        assert!(
            draw.texts()
                .any(|t| t.widget == header_id && !t.text.trim().is_empty()),
            "Seller Stall must emit non-empty TxtHeader text"
        );
        let view_msg_id = screen.tree.find("BtnViewMessage").expect("BtnViewMessage");
        assert!(
            draw.quads()
                .any(|q| q.widget == view_msg_id && q.key != SpriteKey::SOLID && q.key.frame == 0),
            "Seller Stall BtnViewMessage must emit a non-SOLID quad with key.frame == 0"
        );
        if let Some(ctx) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                ctx,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("20_stall_manage.png"),
            );
            assert_eq!(
                missing, 0,
                "20_stall_manage.png had {missing} missing quads"
            );
        }
    }

    // Open price modal via BtnMarkPrice -> verify immediate sync (before any extra tick),
    // WndEdit height>=14, idle button frames -> SmartEsc closes modal first.
    click_widget_no_tick(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnMarkPrice",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH),
        "BtnMarkPrice must open LEGACY_STALL_PRICE_MODAL_HASH (0xd05ea8b1)"
    );
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH)
            .unwrap();
        let modal_draw = build_draw_list(&modal.tree);
        let txt_name = modal.tree.find("TxtName").expect("TxtName");
        assert!(
            modal_draw
                .texts()
                .any(|t| t.widget == txt_name && t.text.as_ref() == "Item #6001"),
            "Stall Price modal must sync TxtName immediately on open without extra tick"
        );
        for (name, expected) in [("TxtGold", "1"), ("TxtSilver", "23"), ("TxtCoin", "45")] {
            let id = modal.tree.find(name).expect(name);
            let w = modal.tree.widget(id).unwrap();
            assert_eq!(w.class, WndClass::WndEdit);
            assert!(w.absolute.height >= 14, "{name} height must be >= 14");
            assert_eq!(
                modal.edit_value(id),
                expected,
                "Stall Price modal {name} must reflect live price immediately on open"
            );
        }
    }
    assert_idle_buttons(
        &host,
        LEGACY_STALL_PRICE_MODAL_HASH,
        &["BtnOK", "BtnCancel"],
    );
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH));
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH));

    // Verify BtnSwitchStall / BtnCancelStall mutual exclusion when Stalling.
    feed_world_s2c(&mut host, &min_sync_stall(LOCAL_DW_ID, 1));
    now_ms += 16;
    host.tick(now_ms);
    assert_eq!(
        host.world_session_mut().unwrap().seller_stall_view().stage,
        SellerStallStage::Stalling
    );
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH)
            .unwrap();
        let switch_btn = screen.tree.find("BtnSwitchStall").unwrap();
        let cancel_btn = screen.tree.find("BtnCancelStall").unwrap();
        assert!(screen
            .tree
            .widget(switch_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!screen
            .tree
            .widget(cancel_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH));
    feed_world_s2c(&mut host, &min_sync_stall(LOCAL_DW_ID, 0));
    now_ms += 16;
    host.tick(now_ms);

    // Buyer Stall (0x7bc72b99) + Buy Confirm (0xa64f06af).
    feed_world_s2c(&mut host, &min_sync_stall(PARTNER_DW_ID, 1));
    feed_world_s2c(
        &mut host,
        &ServerPacket::StallAdvSync(S2cStallAdvSync::new(PARTNER_DW_ID, "Best Gear")),
    );
    now_ms += 16;
    host.tick(now_ms);
    host.inspect_stalling_entity(PARTNER_DW_ID)
        .expect("inspect stall");
    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    feed_world_s2c(
        &mut host,
        &make_item_sync(6101, real_item_key, ROOM_STALL_BUY, 0, 0, 15_000),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(matches!(
        host.world_session_mut().unwrap().buyer_stall_view().stage,
        BuyerStallStage::Browsing { .. }
    ));
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STALL_BUY_PANEL_HASH),
        "Buyer stall must open LEGACY_STALL_BUY_PANEL_HASH (0x7bc72b99)"
    );
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_BUY_PANEL_HASH)
            .unwrap();
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.contains(&real_item_sprite),
            "Buyer Stall must emit real .spr item icon"
        );
        let header_id = screen.tree.find("TxtHeader").expect("TxtHeader");
        assert!(
            draw.texts()
                .any(|t| t.widget == header_id && !t.text.trim().is_empty()),
            "Buyer Stall must emit non-empty TxtHeader text"
        );
        let adv_id = screen.tree.find("txtSellAdv").expect("txtSellAdv");
        assert!(
            draw.texts()
                .any(|t| t.widget == adv_id && t.text.as_ref() == "Best Gear"),
            "Buyer Stall must emit txtSellAdv text \"Best Gear\""
        );
        let left_msg_id = screen.tree.find("BtnLeftMessage").expect("BtnLeftMessage");
        assert!(
            draw.quads()
                .any(|q| q.widget == left_msg_id && q.key != SpriteKey::SOLID && q.key.frame == 0),
            "Buyer Stall BtnLeftMessage must emit a non-SOLID quad with key.frame == 0"
        );
        if let Some(ctx) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                ctx,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("21_stall_buy.png"),
            );
            assert_eq!(missing, 0, "21_stall_buy.png had {missing} missing quads");
        }
    }
    click_widget_no_tick(
        &mut host,
        LEGACY_STALL_BUY_PANEL_HASH,
        "BtnBuyIn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STALL_BUY_CONFIRM_HASH),
        "BtnBuyIn must open LEGACY_STALL_BUY_CONFIRM_HASH (0xa64f06af)"
    );
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_BUY_CONFIRM_HASH)
            .unwrap();
        let modal_draw = build_draw_list(&modal.tree);
        for (name, expected) in [
            ("TxtName", "Item #6101"),
            ("TxtGold", "1"),
            ("TxtSilver", "50"),
            ("TxtCoin", "0"),
        ] {
            let id = modal.tree.find(name).expect(name);
            assert!(
                modal_draw
                    .texts()
                    .any(|t| t.widget == id && t.text.as_ref() == expected),
                "Stall Buy Confirm {name} must emit {expected:?} immediately on open"
            );
        }
    }
    assert_idle_buttons(
        &host,
        LEGACY_STALL_BUY_CONFIRM_HASH,
        &["BtnOK", "BtnCancel"],
    );
    assert_hidden_no_draw_items(
        &host,
        LEGACY_STALL_BUY_CONFIRM_HASH,
        &["TxtCountLabel", "TxtTotalWeight", "ImgWeight"],
    );
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_BUY_CONFIRM_HASH));
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_BUY_PANEL_HASH));

    // -------------------------------------------------------------------------
    // 3. SCR-13 Storage (0xd869935d) + Deposit/Withdraw + Password Modals
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut host,
        &make_item_sync(7001, real_item_key, ROOM_STORAGE, 0, 0, 0),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STORAGE_PANEL_HASH),
        "Storage must open LEGACY_STORAGE_PANEL_HASH (0xd869935d)"
    );
    {
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.contains(&real_item_sprite),
            "Storage must emit real .spr item icon"
        );
        let storage_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PANEL_HASH)
            .expect("Storage screen must be open");
        for name in [
            "ImgBack",
            "BtnClose",
            "BtnPutMoney",
            "BtnGetMoney",
            "BtnLock",
            "BtnPassword",
            "ImgGold",
        ] {
            let id = storage_screen
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("Storage widget {name} missing"));
            assert!(
                draw.quads()
                    .any(|q| q.widget == id && q.key != SpriteKey::SOLID),
                "Storage must emit a non-SOLID quad for {name}"
            );
        }
        let page_id = storage_screen
            .tree
            .find("TxtPageIndex")
            .expect("TxtPageIndex");
        assert!(
            draw.texts()
                .any(|t| t.widget == page_id && t.text.as_ref() == "1/2"),
            "Storage must emit TxtPageIndex text \"1/2\""
        );
        let gold_id = storage_screen.tree.find("TxtGold").expect("TxtGold");
        assert!(
            draw.texts()
                .any(|t| t.widget == gold_id && t.text.as_ref() == "5"),
            "Storage must emit TxtGold text \"5\" for 50_000 copper"
        );
        let title_id = storage_screen.tree.find("TxtTitle").expect("TxtTitle");
        assert!(
            draw.texts()
                .any(|t| t.widget == title_id && !t.text.trim().is_empty()),
            "Storage must emit non-empty TxtTitle text"
        );
        if let Some(ctx) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                ctx,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("22_storage.png"),
            );
            assert_eq!(missing, 0, "22_storage.png had {missing} missing quads");
        }
    }

    // Deposit (0x39e0499c) & Withdraw (0x1aba112e)
    click_widget(
        &mut host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnPutMoney",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_DEPOSIT_HASH));
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_DEPOSIT_HASH)
            .unwrap();
        for name in ["EditGold", "EditSilver", "EditCopper"] {
            let id = modal.tree.find(name).expect(name);
            assert_eq!(modal.tree.widget(id).unwrap().class, WndClass::WndEdit);
        }
    }
    assert_idle_buttons(&host, LEGACY_STORAGE_DEPOSIT_HASH, &["OkBtn", "CancelBtn"]);
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_DEPOSIT_HASH));

    click_widget(
        &mut host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnGetMoney",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_WITHDRAW_HASH));
    assert_idle_buttons(&host, LEGACY_STORAGE_WITHDRAW_HASH, &["OkBtn", "CancelBtn"]);
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_WITHDRAW_HASH));

    // Set PW (0x248f22a9) when !has_password
    click_widget(
        &mut host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnPassword",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PW_SET_HASH));
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PW_SET_HASH)
            .unwrap();
        for name in ["NewPassword", "NewPassConfirm"] {
            let id = modal.tree.find(name).expect(name);
            let w = modal.tree.widget(id).unwrap();
            assert_eq!(w.class, WndClass::WndEdit);
            assert!(w.absolute.height >= 14);
        }
    }
    assert_idle_buttons(&host, LEGACY_STORAGE_PW_SET_HASH, &["Confirm", "Cancel"]);
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);

    // With password set (box_state 0x000A = page2 + has_password):
    // BtnLock -> Ask (0xab7af56a), BtnPassword -> Change (0x6811a646)
    feed_world_s2c(
        &mut host,
        &ServerPacket::BoxOperationSync(S2cBoxOperationSync {
            op_code: 1,
            box_state: 0x000A,
            result_code: 0,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    click_widget(
        &mut host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnLock",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PW_ASK_HASH));
    assert_idle_buttons(&host, LEGACY_STORAGE_PW_ASK_HASH, &["Confirm", "Cancel"]);
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);

    click_widget(
        &mut host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnPassword",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PW_CHANGE_HASH));
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PW_CHANGE_HASH)
            .unwrap();
        let fu = modal.tree.find("ForceUnlock").unwrap();
        let cfu = modal.tree.find("CancelForceUnlock").unwrap();
        assert!(!modal
            .tree
            .widget(fu)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(modal
            .tree
            .widget(cfu)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    assert_idle_buttons(
        &host,
        LEGACY_STORAGE_PW_CHANGE_HASH,
        &["Confirm", "Cancel", "ForceUnlock"],
    );
    // Force unlock pending (bit 0x0800): ForceUnlock hidden, CancelForceUnlock visible.
    feed_world_s2c(
        &mut host,
        &ServerPacket::BoxOperationSync(S2cBoxOperationSync {
            op_code: 6,
            box_state: 0x080A,
            result_code: 0,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PW_CHANGE_HASH)
            .unwrap();
        let fu = modal.tree.find("ForceUnlock").unwrap();
        let cfu = modal.tree.find("CancelForceUnlock").unwrap();
        assert!(modal
            .tree
            .widget(fu)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!modal
            .tree
            .widget(cfu)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    assert_idle_buttons(
        &host,
        LEGACY_STORAGE_PW_CHANGE_HASH,
        &["Confirm", "Cancel", "CancelForceUnlock"],
    );
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PANEL_HASH));

    // Close F4 before opening Shop so Shop auto-opens F4 cleanly.
    if host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
    {
        press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    }

    // -------------------------------------------------------------------------
    // 4. SCR-13 Merchant Shop (0x8bffef9a) + Buy/Sell/Repair Modals
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 1,
            price_rate: 100,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_PANEL_HASH),
        "Merchant shop must open LEGACY_SHOP_PANEL_HASH (0x8bffef9a)"
    );
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SHOP_PANEL_HASH)
            .unwrap();
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 2,
            "Legacy Merchant Shop must emit non-SOLID .spr frame and item icons"
        );
        let title_id = screen.tree.find("WndTitle").expect("WndTitle");
        assert!(
            draw.texts()
                .any(|t| t.widget == title_id && !t.text.trim().is_empty()),
            "Shop must emit non-empty WndTitle text"
        );
        let judge_id = screen.tree.find("JudgeBtn").expect("JudgeBtn");
        assert!(
            draw.quads()
                .any(|q| q.widget == judge_id && q.key != SpriteKey::SOLID && q.key.frame == 0),
            "Shop JudgeBtn must emit a non-SOLID quad with key.frame == 0"
        );
        if let Some(ctx) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                ctx,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("23_shop.png"),
            );
            assert_eq!(missing, 0, "23_shop.png had {missing} missing quads");
        }
    }

    // Click first shop cell in ItemBox -> Buy Modal (0xcbdbe826) without extra tick
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SHOP_PANEL_HASH)
            .unwrap();
        let grid = screen
            .tree
            .widget(screen.tree.find("ItemBox").unwrap())
            .unwrap()
            .absolute;
        click_point_no_tick(&mut host, grid.x + 12, grid.y + 12, &mut now_ms, &metrics);
    }
    if host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH)
    {
        {
            let modal = host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH)
                .unwrap();
            let edit = modal.tree.find("EditCount").expect("EditCount");
            assert_eq!(modal.tree.widget(edit).unwrap().class, WndClass::WndEdit);
            assert_eq!(
                modal.edit_value(edit),
                "1",
                "Shop Buy modal EditCount must sync to 1 immediately on open"
            );
            let modal_draw = build_draw_list(&modal.tree);
            let txt_name = modal.tree.find("TxtName").expect("TxtName");
            let name_text = modal_draw
                .texts()
                .find(|t| t.widget == txt_name)
                .expect("Shop Buy modal TxtName must emit text")
                .text
                .as_ref();
            assert!(
                !name_text.trim().is_empty()
                    && name_text != "Tên vật phẩm:"
                    && name_text != "hhhhhhhhh",
                "Shop Buy modal TxtName must reflect live item name, got {name_text:?}"
            );
            for field in ["TxtGold", "TxtSilver", "TxtCoin"] {
                let id = modal.tree.find(field).expect(field);
                let val = modal_draw
                    .texts()
                    .find(|t| t.widget == id)
                    .unwrap_or_else(|| panic!("Shop Buy modal {field} must emit text"))
                    .text
                    .as_ref();
                assert!(
                    val != "99999" && val.parse::<u32>().is_ok(),
                    "Shop Buy modal {field} must reflect live price, got {val:?}"
                );
            }
        }
        assert_idle_buttons(&host, LEGACY_SHOP_BUY_MODAL_HASH, &["BtnOK", "BtnCancel"]);
        assert_hidden_no_draw_items(
            &host,
            LEGACY_SHOP_BUY_MODAL_HASH,
            &["TxtTotalWeight", "ImgWeight"],
        );
        press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
        assert!(!host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH));
    }

    // SellBtn + click F4 bag (0,0) -> Sell Modal (0xd0f94be0) without extra tick
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "SellBtn",
        &mut now_ms,
        &metrics,
    );
    if let Some(f4) = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
    {
        if let Some(box_id) = f4.tree.find("ItemBox") {
            let rect = f4.tree.widget(box_id).unwrap().absolute;
            click_point_no_tick(&mut host, rect.x + 12, rect.y + 12, &mut now_ms, &metrics);
            assert!(host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_SHOP_SELL_MODAL_HASH));
            let expected_sell_count = host
                .world_session_mut()
                .unwrap()
                .inventory()
                .and_then(|inv| inv.room_view(ROOM_BAG))
                .and_then(|room| {
                    room.cells
                        .first()
                        .and_then(|cell| cell.as_ref())
                        .and_then(|placed| placed.item.quantity())
                })
                .map_or(1, std::num::NonZeroU16::get)
                .to_string();
            {
                let modal = host
                    .shell()
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_SHOP_SELL_MODAL_HASH)
                    .unwrap();
                let modal_draw = build_draw_list(&modal.tree);
                let txt_name = modal.tree.find("TxtName").expect("TxtName");
                let name_text = modal_draw
                    .texts()
                    .find(|t| t.widget == txt_name)
                    .expect("Shop Sell modal TxtName must emit text")
                    .text
                    .as_ref();
                assert!(
                    !name_text.trim().is_empty()
                        && name_text != "Tên vật phẩm:"
                        && name_text != "hhhhhhhhh",
                    "Shop Sell modal TxtName must reflect live item name, got {name_text:?}"
                );
                for (field, expected) in [
                    ("EditCount", expected_sell_count.as_str()),
                    ("TxtGold", "0"),
                    ("TxtSilver", "0"),
                    ("TxtCoin", "0"),
                ] {
                    let id = modal.tree.find(field).expect(field);
                    assert!(
                        modal_draw
                            .texts()
                            .any(|t| t.widget == id && t.text.as_ref() == expected),
                        "Shop Sell modal {field} must emit {expected:?} immediately on open"
                    );
                }
            }
            assert_idle_buttons(&host, LEGACY_SHOP_SELL_MODAL_HASH, &["BtnOK", "BtnCancel"]);
            assert_hidden_no_draw_items(
                &host,
                LEGACY_SHOP_SELL_MODAL_HASH,
                &["TxtTotalWeight", "ImgWeight"],
            );
            press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
            assert!(!host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_SHOP_SELL_MODAL_HASH));
        }
    }

    // RepairBtn + click F4 bag (0,0) -> Repair Modal (0xf1f23506) without extra tick
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "RepairBtn",
        &mut now_ms,
        &metrics,
    );
    if let Some(f4) = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
    {
        if let Some(box_id) = f4.tree.find("ItemBox") {
            let rect = f4.tree.widget(box_id).unwrap().absolute;
            click_point_no_tick(&mut host, rect.x + 12, rect.y + 12, &mut now_ms, &metrics);
            assert!(host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_SHOP_REPAIR_MODAL_HASH));
            {
                let modal = host
                    .shell()
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_SHOP_REPAIR_MODAL_HASH)
                    .unwrap();
                let modal_draw = build_draw_list(&modal.tree);
                let txt_name = modal.tree.find("TxtName").expect("TxtName");
                let name_text = modal_draw
                    .texts()
                    .find(|t| t.widget == txt_name)
                    .expect("Shop Repair modal TxtName must emit text")
                    .text
                    .as_ref();
                assert!(
                    !name_text.trim().is_empty()
                        && name_text != "Tên vật phẩm:"
                        && name_text != "hhhhhhhhh",
                    "Shop Repair modal TxtName must reflect live item name, got {name_text:?}"
                );
                for field in ["TxtPriceGold", "TxtPriceSilver", "TxtPriceCopper"] {
                    let id = modal.tree.find(field).expect(field);
                    assert!(
                        modal_draw
                            .texts()
                            .any(|t| t.widget == id && t.text.as_ref() == "0"),
                        "Shop Repair modal {field} must emit \"0\" immediately on open"
                    );
                }
            }
            assert_idle_buttons(
                &host,
                LEGACY_SHOP_REPAIR_MODAL_HASH,
                &["BtnOK", "BtnCancel"],
            );
            press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
            assert!(!host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_SHOP_REPAIR_MODAL_HASH));
        }
    }

    // SmartEsc: first Esc exits Repair mode back to Buy (Shop stays open); second Esc closes Shop.
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_PANEL_HASH),
        "first Esc in Repair mode should reset to Buy mode without closing Shop"
    );
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    let remaining: Vec<u32> = host.shell().screens().iter().map(|s| s.hash).collect();
    assert!(
        !remaining.contains(&LEGACY_SHOP_PANEL_HASH),
        "second Esc should close Shop; remaining screens: {remaining:#x?}"
    );
}
