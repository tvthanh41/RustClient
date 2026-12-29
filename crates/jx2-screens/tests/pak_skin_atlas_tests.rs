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
use jx2_app::config::WindowMode;
use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::{ItemKey, ROOM_BAG, ROOM_STORAGE};
use jx2_nav::{MapRegionRect, ObstacleGrid};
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
    C2sExtendChat, C2sNewTongHandler, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cChatChannel, S2cItemMoved, S2cItemSync, S2cNpcTagValueSync, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cSyncWorld, S2cTeamSync, ServerPacket, TeamSubCmd,
};
use jx2_quest::MainEventDef;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::LEGACY_CONNECT_INFO_HASH;
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source as open_shared_legacy_sprite_source,
    startup_fonts, ScreenHost, WorldBootstrap, LEGACY_CHAT_PANEL_HASH, LEGACY_F11_QUEST_FRAME_HASH,
    LEGACY_F5_FRAME_HASH, LEGACY_GUILD_PANEL_HASH, LEGACY_MINIMAP_HASH, LEGACY_PARTY_HUD_HASH,
    LEGACY_PARTY_PANEL_HASH, LEGACY_QUICKBAR_HASH, LEGACY_REGIONAL_MAP_HASH,
    LEGACY_SHOP_PANEL_HASH, LEGACY_SHOP_SELL_MODAL_HASH, LEGACY_STORAGE_PANEL_HASH,
    LEGACY_WORLD_MAP_HASH,
};
use jx2_screens::login::{LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::options::{SettingsSink, LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH};
use jx2_screens::role_preview::RolePreviewRenderer;
use jx2_screens::role_select::{LEGACY_CREATE_ROLE_HASH, LEGACY_ROLE_SELECT_HASH};
use jx2_ui::layout::WndClass;
use jx2_ui::render::{
    build_draw_list_at, FontMetrics, PakSpriteSource, SpriteKey, SpriteSource, UiRenderer,
    UiSpriteAtlas, DEFAULT_ATLAS_SIZE,
};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{
    LayoutLoader, RectI, ShellResult, UiError, WidgetId, F3_PAPERDOLL_TEXTURE_ID,
    LEGACY_F3_FRAME_HASH, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH, LEGACY_F4_LOCK_OP_HASH,
    LEGACY_PROMPT_HASH,
};
use jx2_vfs::{
    hash_virtual_path, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{NpcKind, RegionCoord, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::{dpi::PhysicalSize, event::WindowEvent};

const LAYOUT: &str = "/observatory/main.ini";
const BASE_IMAGE: &str = r"\observatory\compact.jpg";
const WIDE_IMAGE: &str = r"\observatory\summit.jpg";
const TITLE: &str = r"\observatory\title.spr";

fn observatory_path() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/observatory.pak"
    ))
}

fn patch_archive(hash: u32, payload: &[u8]) -> PakArchive {
    let data_offset = PAK_HEADER_SIZE as u32;
    let size = payload.len() as u32;
    let mut pak = Vec::new();
    for value in [MAGIC_PACK, 1, data_offset + size, data_offset] {
        pak.extend(value.to_le_bytes());
    }
    pak.resize(PAK_HEADER_SIZE, 0);
    pak.extend(payload);
    for value in [hash, data_offset, size, size] {
        pak.extend(value.to_le_bytes());
    }
    PakArchive::from_bytes(pak).unwrap()
}

#[test]
fn selected_layouts_follow_archive_order_and_admit_untyped_sections() {
    let hash = hash_virtual_path(LAYOUT);
    let base = PakArchive::open(observatory_path()).unwrap();
    let patch = patch_archive(
        hash,
        b"[Main]\nWidth=64\nHeight=32\nLeft=4\nLeft_1024=11\nLeft_1280=21\nLeft_1920=31\n",
    );
    let patched = LayoutLoader::from_archive_hashes(&[hash], [&patch, &base]).unwrap();
    let doc = patched.by_hash(hash).unwrap();
    assert_eq!(doc.stats().typed, 0);
    assert_eq!(doc.section("Main").unwrap().get_i32("Width"), Some(64));

    let unrelated = patch_archive(hash_virtual_path("/unrelated.ini"), b"[Other]\n");
    let fallback = LayoutLoader::from_archive_hashes(&[hash], [&unrelated, &base]).unwrap();
    assert!(fallback.by_hash(hash).unwrap().section("Photo").is_some());

    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(vec![
        ("patch", patch),
        ("base", base),
    ])));
    let mut host = ScreenHost::with_archived_layout((800, 600), source.clone(), hash).unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    for (width, expected_x) in [(800, 4), (1024, 11), (1280, 21), (1920, 31), (800, 4)] {
        host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(width, 600)),
            0,
            &metrics,
        );
        let screen = &host.shell().screens()[0];
        assert_eq!(
            screen.tree.widget(screen.root).unwrap().absolute,
            RectI::new(expected_x, 0, 64, 32)
        );
    }
    assert!(source.borrow().contains(hash_virtual_path(BASE_IMAGE)));

    let invalid = patch_archive(hash, b"not an INI layout");
    assert!(matches!(
        LayoutLoader::from_archive_hashes(&[hash], [&invalid]),
        Err(UiError::EmptyLayout { hash: invalid }) if invalid == hash
    ));
    assert!(matches!(
        LayoutLoader::from_archive_hashes(&[hash], []),
        Err(UiError::EntryNotFound { hash: missing }) if missing == hash
    ));
}

#[test]
fn viewport_selects_the_same_image_for_bounds_draw_commands_and_atlas() {
    let mut source = Rc::new(RefCell::new(
        PakSpriteSource::from_pak_paths(&[observatory_path()]).unwrap(),
    ));
    let mut host =
        ScreenHost::with_archived_layout((800, 600), source.clone(), hash_virtual_path(LAYOUT))
            .unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let base = SpriteKey::from_path(BASE_IMAGE, 0);
    let wide = SpriteKey::from_path(WIDE_IMAGE, 0);
    let title = SpriteKey::from_path(TITLE, 0);

    for (viewport, image, bounds) in [
        ((800, 600), base, RectI::new(342, 124, 414, 276)),
        ((1024, 768), wide, RectI::new(408, 124, 568, 379)),
        ((1280, 800), wide, RectI::new(424, 124, 568, 379)),
        ((1920, 1080), wide, RectI::new(440, 124, 568, 379)),
        ((1024, 700), base, RectI::new(569, 157, 414, 276)),
        ((800, 600), base, RectI::new(342, 124, 414, 276)),
    ] {
        host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(viewport.0, viewport.1)),
            0,
            &metrics,
        );
        let tree = &host.shell().screens()[0].tree;
        assert!(tree.find("Photo_01").is_none());
        let photo = tree.find("Photo").unwrap();
        assert_eq!(tree.widget(photo).unwrap().absolute, bounds);

        let draw = host.draw_list(0, &metrics);
        let quad = draw.quads().find(|quad| quad.widget == photo).unwrap();
        assert_eq!((quad.key, quad.dst), (image, bounds));
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(keys.contains(&image));
        assert!(!keys.contains(&if image == base { wide } else { base }));
        atlas.fill_from(&mut source, &keys);
        assert!(atlas.overflow().is_empty());
        let entry = atlas.entry(image).unwrap();
        assert_eq!(
            (entry.width, entry.height),
            (bounds.width as u32, bounds.height as u32)
        );
        assert_eq!(atlas.entry(title).unwrap().width, 290);
    }
    assert!(source.borrow().hit_miss().0 >= 6);
}

#[test]
fn viewport_jpeg_added_after_renderer_creation_reaches_the_gpu() {
    let context = match GraphicsContext::new_headless(1024, 768, RenderConfig::default()) {
        Ok(context) => context,
        Err(error) => {
            eprintln!("Skipping GPU readback because no graphics adapter is available: {error}");
            return;
        }
    };
    let mut source = Rc::new(RefCell::new(
        PakSpriteSource::from_pak_paths(&[observatory_path()]).unwrap(),
    ));
    let mut host =
        ScreenHost::with_archived_layout((800, 600), source.clone(), hash_virtual_path(LAYOUT))
            .unwrap();
    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let draw = host.draw_list(0, &metrics);
    let keys = host.collect_active_sprite_keys(&draw);
    assert!(atlas.fill_from(&mut source, &keys) >= 5);
    let mut renderer = UiRenderer::new(
        context.device(),
        context.queue(),
        context.texture_format,
        &atlas,
        &fonts,
        (1024, 768),
    )
    .unwrap();
    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1024, 768)),
        0,
        &metrics,
    );
    let draw = host.draw_list(0, &metrics);
    let keys = host.collect_active_sprite_keys(&draw);
    assert_eq!(atlas.fill_from(&mut source, &keys), 1);
    renderer.update_sprite_atlas(context.queue(), &mut atlas);
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        context.offscreen_view.as_ref().unwrap(),
        &draw,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    assert_eq!(stats.quads_missing, 0);
    let pixel = read_pixel(&context, 678, 330);
    let frame = source.frame(SpriteKey::from_path(WIDE_IMAGE, 0)).unwrap();
    let offset = (206 * usize::from(frame.width) + 270) * 4;
    assert_eq!(frame.rgba[offset + 3], 255);
    assert_ne!(pixel, [0, 0, 0, 255]);
    for (actual, expected) in pixel.iter().zip(&frame.rgba[offset..offset + 4]) {
        assert!(
            actual.abs_diff(*expected) <= 2,
            "{pixel:?} differs from the decoded JPEG"
        );
    }
}

fn read_pixel(context: &GraphicsContext, x: u32, y: u32) -> [u8; 4] {
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("Archive UI pixel readback"),
        size: 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = context.device().create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: Default::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    context.instance.poll_all(true);
    rx.recv().unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    mapped[..4].try_into().unwrap()
}

fn legacy_data_dir() -> Option<PathBuf> {
    let path = std::env::var_os("JX2_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data"));
    path.is_dir().then_some(path)
}

fn open_legacy_sprite_source(data_dir: &Path) -> Rc<RefCell<PakSpriteSource>> {
    open_shared_legacy_sprite_source(data_dir)
        .expect("open legacy PAKs")
        .expect("legacy PAKs present")
}

type AppliedSettingsLog = Rc<RefCell<Vec<(WindowMode, (u32, u32), u8)>>>;

struct RecordingSettingsSink {
    mode: WindowMode,
    resolution: (u32, u32),
    volume: u8,
    applied: AppliedSettingsLog,
}

impl SettingsSink for RecordingSettingsSink {
    fn window_mode(&self) -> WindowMode {
        self.mode
    }

    fn resolution(&self) -> (u32, u32) {
        self.resolution
    }

    fn master_volume(&self) -> u8 {
        self.volume
    }

    fn apply_and_save(
        &mut self,
        mode: WindowMode,
        resolution: (u32, u32),
        master_volume: u8,
    ) -> Result<(), String> {
        self.mode = mode;
        self.resolution = resolution;
        self.volume = master_volume;
        self.applied
            .borrow_mut()
            .push((mode, resolution, master_volume));
        Ok(())
    }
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

fn spawn_mock_bishop(
    rt: &Runtime,
    initial_roles: Vec<&'static str>,
    game_port: u16,
) -> (
    SocketAddr,
    mpsc::Receiver<BishopLoginRequest>,
    mpsc::Receiver<String>,
) {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind bishop");
    let addr = listener.local_addr().expect("bishop addr");
    let (login_tx, login_rx) = mpsc::channel();
    let (create_tx, create_rx) = mpsc::channel();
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
        let _ = login_tx.send(req.clone());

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
                    let name_bytes = &payload[4..];
                    let name_end = name_bytes
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(name_bytes.len());
                    let name = std::str::from_utf8(&name_bytes[..name_end])
                        .unwrap()
                        .to_string();
                    let _ = create_tx.send(name);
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
    (addr, login_rx, create_rx)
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
            region_id: 0x0003_0004,
            weather: 0,
            reserved: [0u8; 4],
        });
        let bytes = dispatcher.encode_s2c(&sync_world).unwrap();
        let _ = peer_writer.write_packet(BytesMut::from(&bytes[..])).await;
        std::future::pending::<()>().await;
    });
    port
}

fn world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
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

fn click_point(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (x as f64, y as f64),
            logical: (x as f32, y as f32),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: (x as f32, y as f32),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: (x as f32, y as f32),
        },
        *now_ms,
        metrics,
    )
}

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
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
        metrics,
    )
}

fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        *now_ms += 5;
        let _ = host.handle_input(&InputEvent::CharReceived(ch), *now_ms, metrics);
    }
}

fn wait_for_screen(host: &mut ScreenHost, hash: u32, now_ms: &mut u32) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !host.shell().screens().iter().any(|s| s.hash == hash) {
        *now_ms += 16;
        host.tick(*now_ms);
        assert!(Instant::now() < deadline, "timed out waiting for {hash:#x}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn visible_bg_sections(host: &ScreenHost) -> Vec<String> {
    let bg = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_BG_HASH)
        .expect("bg screen");
    [
        "Init", "Login", "Login2", "Login3", "Login4", "Login5", "Login6",
    ]
    .into_iter()
    .filter(|name| {
        bg.tree
            .find(name)
            .and_then(|id| bg.tree.widget(id))
            .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN))
    })
    .map(str::to_string)
    .collect()
}

fn screenshot_output_dir() -> PathBuf {
    std::env::var_os("JX2_SCREENSHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("jx2_screens_screenshots"))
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
    let _f3_paperdoll_target = if let Some((preview_state, vfs, (pw, ph))) =
        host.f3_paperdoll_inputs()
    {
        let size = (pw.max(1), ph.max(1));
        let texture = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("pak_skin_atlas_f3_paperdoll"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut preview_renderer = RolePreviewRenderer::new(
            context.device(),
            context.queue(),
            wgpu::TextureFormat::Rgba8Unorm,
            size,
            vfs,
        );
        preview_renderer.render_to_view(
            context.device(),
            context.queue(),
            &view,
            size,
            [0.0, 0.0, size.0 as f32, size.1 as f32],
            Some(wgpu::Color::TRANSPARENT),
            vfs,
            preview_state,
        );
        renderer.set_external_texture(context.device(), F3_PAPERDOLL_TEXTURE_ID, &view);
        Some((texture, view))
    } else {
        None
    };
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
        label: Some("Legacy screen screenshot readback"),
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

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).expect("create screenshot dir");
    }
    let file = File::create(out_path).expect("create screenshot PNG");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("write PNG header");
    writer.write_image_data(&pixels).expect("write PNG pixels");
    (loaded, stats.quads_missing)
}

#[test]
fn legacy_scr01_02_10_bindings_interactions_and_screenshot_gate() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy PAK test: data dir not found");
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
    let game_port = spawn_mock_game_server(&rt);
    let (bishop_addr_roles, login_rx_roles, _) =
        spawn_mock_bishop(&rt, vec!["ThanhLong"], game_port);
    let (bishop_addr_empty, _, create_rx) = spawn_mock_bishop(&rt, Vec::new(), game_port);

    let realms = vec![
        RealmEntry {
            id: "r1".into(),
            name: "TestRealm 1".into(),
            addr: ServerEndpoint::from(bishop_addr_roles),
        },
        RealmEntry {
            id: "r2".into(),
            name: "TestRealm 2".into(),
            addr: ServerEndpoint::from(bishop_addr_roles),
        },
    ];

    let mut now_ms = 100u32;
    let mut host_roles =
        ScreenHost::with_login_and_paks((800, 600), realms.clone(), None, source.clone())
            .expect("login");
    host_roles.set_world_bootstrap(WorldBootstrap {
        vfs: world_vfs_from_data_dir(&data_dir),
        tables: None,
    });

    click_widget(
        &mut host_roles,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );

    // 1. Login screen (0x7676fac8 + 0x46ef3b3b[Login5]): SRD hidden, Password alphanumeric, LastSelList populated.
    assert_eq!(visible_bg_sections(&host_roles), vec!["Login5"]);
    {
        let login_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .expect("legacy login screen open");
        for hidden_name in [
            "Main_SRD",
            "Remember_SRD",
            "MiniKeyboard_SRD",
            "btnUpdateDetector",
            "btnDetectSecurityRisk",
            "droplistDetectionFrequency",
            "droplistDetectionFrequency_Edit",
            "droplistDetectionFrequency_List",
            "SelItemImage",
        ] {
            let id = login_screen.tree.find(hidden_name).expect(hidden_name);
            let w = login_screen.tree.widget(id).unwrap();
            assert!(
                w.flags.contains(WidgetFlags::HIDDEN),
                "{hidden_name} must be hidden"
            );
            assert!(
                !w.flags.contains(WidgetFlags::INTERACTIVE),
                "{hidden_name} must not be interactive"
            );
        }
        for name in ["Account", "Password"] {
            let id = login_screen.tree.find(name).expect(name);
            let w = login_screen.tree.widget(id).unwrap();
            assert_eq!(w.class, WndClass::WndEdit, "{name} must be WndEdit");
            assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        }
        for name in ["Login", "Cancel", "btnBackSvrSel"] {
            let id = login_screen.tree.find(name).expect(name);
            let w = login_screen.tree.widget(id).unwrap();
            assert_eq!(w.class, WndClass::WndButton, "{name} must be WndButton");
            assert!(w.flags.contains(WidgetFlags::INTERACTIVE));
        }
        let draw = host_roles.draw_list(0, &metrics);
        let texts: Vec<_> = draw.texts().map(|t| t.text.as_ref()).collect();
        assert!(
            texts.contains(&"TestRealm 1"),
            "LastSelList missing TestRealm 1"
        );
    }

    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_roles,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("01_login.png"),
        );
        assert_eq!(missing, 0, "01_login.png had {missing} missing quads");
    }

    // 2. Realm Select (0x2a89b2eb + 0x46ef3b3b[Login2]): open via btnBackSvrSel, verify list + SelItemImage hidden, click row, close.
    let res = click_widget(
        &mut host_roles,
        LEGACY_LOGIN_HASH,
        "btnBackSvrSel",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(visible_bg_sections(&host_roles), vec!["Login2"]);
    {
        let realm_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
            .expect("realm select open");
        let sel_img = realm_screen
            .tree
            .find("SelItemImage")
            .expect("SelItemImage");
        assert!(
            realm_screen
                .tree
                .widget(sel_img)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0x2a89b2eb[SelItemImage] must be hidden"
        );
        let draw = host_roles.draw_list(0, &metrics);
        let texts: Vec<_> = draw.texts().map(|t| t.text.as_ref()).collect();
        assert!(
            texts.contains(&"Cụm máy chủ"),
            "RegionList/SelRegionText missing"
        );
        assert_eq!(
            texts.iter().filter(|&&t| t == "TestRealm 1").count(),
            1,
            "TestRealm 1 must appear only once when 0x7676fac8[Main] is hidden under 0x2a89b2eb"
        );
        assert_eq!(
            texts.iter().filter(|&&t| t == "TestRealm 2").count(),
            1,
            "TestRealm 2 must appear only once when 0x7676fac8[Main] is hidden under 0x2a89b2eb"
        );
    }

    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_roles,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("02_realm_select.png"),
        );
        assert_eq!(
            missing, 0,
            "02_realm_select.png had {missing} missing quads"
        );
    }

    // Click second row in ServerList (TestRealm 2), then confirm with Login button, then switch back to row 0.
    let server_list_rect = host_roles
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .and_then(|s| s.tree.find("ServerList").and_then(|id| s.tree.widget(id)))
        .unwrap()
        .absolute;
    click_point(
        &mut host_roles,
        server_list_rect.x + 20,
        server_list_rect.y + 36,
        &mut now_ms,
        &metrics,
    );
    let res = click_widget(
        &mut host_roles,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(res.closed, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(visible_bg_sections(&host_roles), vec!["Login5"]);

    // Toggle Remember checkbox, enter alphanumeric credentials, and submit login.
    click_widget(
        &mut host_roles,
        LEGACY_LOGIN_HASH,
        "Remember",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host_roles,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host_roles, "user01", &mut now_ms, &metrics);
    click_widget(
        &mut host_roles,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host_roles, "Pass#2026", &mut now_ms, &metrics);
    {
        let login_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .unwrap();
        let rem = login_screen.tree.find("Remember").unwrap();
        assert!(login_screen
            .tree
            .widget(rem)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
        let pw_id = login_screen.tree.find("Password").unwrap();
        assert_eq!(login_screen.edit_value(pw_id), "Pass#2026");
        assert_eq!(
            login_screen
                .tree
                .widget(pw_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("*********")
        );
    }
    click_widget(
        &mut host_roles,
        LEGACY_LOGIN_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    let login_req = login_rx_roles
        .recv_timeout(Duration::from_secs(3))
        .expect("bishop received login request");
    assert!(login_req.account.starts_with(b"user01\0"));

    // 3. Role Select (0xfb1b47c4 + 0x46ef3b3b[Login3]): verify SelRole parenting & bindings.
    wait_for_screen(&mut host_roles, LEGACY_ROLE_SELECT_HASH, &mut now_ms);
    assert_eq!(visible_bg_sections(&host_roles), vec!["Login3"]);
    {
        let role_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
            .unwrap();
        let roots = role_screen.tree.roots();
        let sel_role = role_screen.tree.find("SelRole").unwrap();
        assert_eq!(roots.len(), 2);
        assert!(roots.contains(&role_screen.tree.find("ImgBg").unwrap()));
        assert!(roots.contains(&sel_role));
        assert_eq!(role_screen.tree.widget(sel_role).unwrap().absolute.y, 166);
        let ok_btn = role_screen.tree.find("Ok").unwrap();
        assert_eq!(
            role_screen.tree.widget(ok_btn).unwrap().absolute.y,
            166 + 387
        );
        let name0 = role_screen.tree.find("Name0").unwrap();
        let w_name0 = role_screen.tree.widget(name0).unwrap();
        assert_eq!(w_name0.class, WndClass::WndText);
        assert!(!w_name0.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            w_name0.props.get_text("$Text").as_deref(),
            Some("ThanhLong")
        );
        for hidden_name in [
            "SelDeleteRoleTip",
            "RoleTransfer0",
            "RoleTransfer1",
            "RoleTransfer2",
            "Freeze0",
            "Freeze1",
            "Name1",
            "Name2",
        ] {
            let id = role_screen.tree.find(hidden_name).unwrap();
            assert!(
                role_screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{hidden_name} must be hidden"
            );
        }
    }
    // Select slot 0 via Player0 click, render 03_role_select.png, test Del script drain, then enter world.
    click_widget(
        &mut host_roles,
        LEGACY_ROLE_SELECT_HASH,
        "Player0",
        &mut now_ms,
        &metrics,
    );
    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_roles,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("03_role_select.png"),
        );
        assert_eq!(missing, 0, "03_role_select.png had {missing} missing quads");
    }
    let del_res = click_widget(
        &mut host_roles,
        LEGACY_ROLE_SELECT_HASH,
        "Del",
        &mut now_ms,
        &metrics,
    );
    assert!(
        del_res.scripts.is_empty(),
        "SCRIPT_ROLE_DELETE must be drained"
    );
    let cancel_del_res = click_widget(
        &mut host_roles,
        LEGACY_CONNECT_INFO_HASH,
        "CancelDelRole",
        &mut now_ms,
        &metrics,
    );
    assert!(
        cancel_del_res.scripts.is_empty(),
        "SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE must be drained"
    );
    click_widget(
        &mut host_roles,
        LEGACY_ROLE_SELECT_HASH,
        "Ok",
        &mut now_ms,
        &metrics,
    );

    // 4. Create Role (0xa88348cf + 0x46ef3b3b[Login4]) via second host with 0 roles.
    let mut host_create = ScreenHost::with_login_and_paks(
        (800, 600),
        vec![RealmEntry {
            id: "r1".into(),
            name: "EmptyRealm".into(),
            addr: ServerEndpoint::from(bishop_addr_empty),
        }],
        None,
        source.clone(),
    )
    .expect("create login host");
    click_widget(
        &mut host_create,
        LEGACY_REALM_SELECT_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host_create,
        LEGACY_LOGIN_HASH,
        "Account",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host_create, "newuser", &mut now_ms, &metrics);
    click_widget(
        &mut host_create,
        LEGACY_LOGIN_HASH,
        "Password",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host_create, "Pw999!", &mut now_ms, &metrics);
    click_widget(
        &mut host_create,
        LEGACY_LOGIN_HASH,
        "Login",
        &mut now_ms,
        &metrics,
    );
    wait_for_screen(&mut host_create, LEGACY_ROLE_SELECT_HASH, &mut now_ms);

    let open_create = click_widget(
        &mut host_create,
        LEGACY_ROLE_SELECT_HASH,
        "New",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(open_create.opened, Some(LEGACY_CREATE_ROLE_HASH));
    assert_eq!(visible_bg_sections(&host_create), vec!["Login4"]);
    {
        let create_screen = host_create
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CREATE_ROLE_HASH)
            .unwrap();
        let name_id = create_screen.tree.find("Name").unwrap();
        assert_eq!(
            create_screen.edit_value(name_id),
            "",
            "INI dummy text in [Name] must be cleared on open"
        );
        for hidden_name in [
            "PicFrame",
            "OnSelBgImg",
            "btnAgreeMent",
            "txtAgreeMent",
            "btnYHXY",
        ] {
            let id = create_screen.tree.find(hidden_name).unwrap();
            assert!(
                create_screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{hidden_name} must be hidden"
            );
        }
    }
    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_create,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("04_create_role.png"),
        );
        assert_eq!(missing, 0, "04_create_role.png had {missing} missing quads");
    }
    click_widget(
        &mut host_create,
        LEGACY_CREATE_ROLE_HASH,
        "ManStrong",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host_create,
        LEGACY_CREATE_ROLE_HASH,
        "Name",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host_create, "KiemKhach", &mut now_ms, &metrics);
    click_widget(
        &mut host_create,
        LEGACY_CREATE_ROLE_HASH,
        "OK",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(
        create_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("bishop create role"),
        "KiemKhach"
    );

    // 5. World transition preserves LEGACY_SYSTEM_MENU_HASH & LEGACY_OPTIONS_HASH + System Menu / Options seams.
    let deadline = Instant::now() + Duration::from_secs(15);
    while host_roles.world_session_mut().is_none() {
        now_ms += 16;
        host_roles.tick(now_ms);
        if host_roles.world_session_mut().is_some() {
            break;
        }
        if Instant::now() >= deadline {
            let draw = host_roles.draw_list(0, &metrics);
            let texts: Vec<_> = draw.texts().map(|t| t.text.as_ref()).collect();
            panic!("timed out waiting for GameTransportEvent::Connected (texts={texts:?})");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let applied_settings: AppliedSettingsLog = Rc::new(RefCell::new(Vec::new()));
    host_roles.set_settings_sink(Box::new(RecordingSettingsSink {
        mode: WindowMode::Windowed,
        resolution: (1024, 768),
        volume: 80,
        applied: Rc::clone(&applied_settings),
    }));
    // Press Esc in world to open legacy System Menu (0xb2b0d28a).
    let esc = InputEvent::KeyDown {
        code: AppKeyCode::Escape,
        is_repeat: false,
    };
    now_ms += 10;
    let esc_res = host_roles.handle_input(&esc, now_ms, &metrics);
    assert_eq!(
        esc_res.opened,
        Some(LEGACY_SYSTEM_MENU_HASH),
        "Esc in world must open legacy 0xb2b0d28a System Menu"
    );
    {
        let sys_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SYSTEM_MENU_HASH)
            .unwrap();
        let title_id = sys_screen.tree.find("Title").unwrap();
        assert_eq!(
            sys_screen.tree.widget(title_id).unwrap().class,
            WndClass::WndText
        );
        let trust_id = sys_screen.tree.find("Trusteeship").unwrap();
        let trust_w = sys_screen.tree.widget(trust_id).unwrap();
        assert_eq!(trust_w.class, WndClass::WndLabeledBtn);
        assert!(!trust_w.flags.contains(WidgetFlags::DISABLED));
        assert_eq!(
            trust_w.props.get_text("Script").as_deref(),
            Some("Open([[trusteeship]])")
        );
    }
    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_roles,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("05_system_menu.png"),
        );
        assert_eq!(missing, 0, "05_system_menu.png had {missing} missing quads");
    }

    // Open legacy Options (0xa6e77a63) from System Menu.
    let opt_open = click_widget(
        &mut host_roles,
        LEGACY_SYSTEM_MENU_HASH,
        "Options",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(opt_open.opened, Some(LEGACY_OPTIONS_HASH));
    {
        let opt_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_OPTIONS_HASH)
            .unwrap();
        let title_id = opt_screen.tree.find("Title").unwrap();
        assert_eq!(
            opt_screen.tree.widget(title_id).unwrap().class,
            WndClass::WndText
        );
        for non_zero_text in ["TxtWindowMode", "TxtScreenMode_0"] {
            let id = opt_screen.tree.find(non_zero_text).unwrap();
            let rect = opt_screen.tree.widget(id).unwrap().absolute;
            assert!(
                !rect.is_empty(),
                "{non_zero_text} must have non-zero bounds"
            );
        }
        for bar in ["ScrollMusic", "ScrollSound"] {
            let id = opt_screen.tree.find(bar).unwrap();
            assert_eq!(
                opt_screen.tree.widget(id).unwrap().class,
                WndClass::WndScrollBar
            );
        }
        let win_btn = opt_screen.tree.find("BtnWindowMode").unwrap();
        assert!(opt_screen
            .tree
            .widget(win_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
        for (name, expected_script) in [
            ("BtnHideNearPlayer", "OptToggleHideNear()"),
            ("BtnAllowExchange", "OptToggleExchange()"),
            ("BtnLightSwitch", "OptToggleLight()"),
            ("BtnShowOutfits", "OptToggleOutfits()"),
            ("BtnShowEnhance", "OptToggleEnhance()"),
            ("BtnGameHelp", "OptToggleGameHelp()"),
            ("BtnHelp", "Open([[help]])"),
            ("BtnResolution", "OptPopMenu()"),
            ("BtnPopMenu", "OptPopMenu()"),
            ("BtnDefaultMode", "OptDefault()"),
        ] {
            let id = opt_screen.tree.find(name).expect(name);
            let widget = opt_screen.tree.widget(id).unwrap();
            assert!(
                !widget.flags.contains(WidgetFlags::DISABLED),
                "{name} must be enabled"
            );
            assert_eq!(
                widget.props.get_text("Script").as_deref(),
                Some(expected_script),
                "{name} must carry {expected_script}"
            );
        }
    }
    if let Some(context) = &gpu {
        let (_loaded, missing) = render_host_to_png(
            context,
            &host_roles,
            &mut source,
            &fonts,
            &metrics,
            &out_dir.join("06_options.png"),
        );
        assert_eq!(missing, 0, "06_options.png had {missing} missing quads");
    }

    // Exercise Options interactions: toggle borderless, decrease volume, cancel (discard), reopen, apply.
    click_widget(
        &mut host_roles,
        LEGACY_OPTIONS_HASH,
        "BtnFullScreenMode",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host_roles,
        LEGACY_OPTIONS_HASH,
        "BtnMusicDown",
        &mut now_ms,
        &metrics,
    );
    {
        let opt_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_OPTIONS_HASH)
            .unwrap();
        let fs_btn = opt_screen.tree.find("BtnFullScreenMode").unwrap();
        assert!(opt_screen
            .tree
            .widget(fs_btn)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
        let bar_id = opt_screen.tree.find("ScrollMusic").unwrap();
        assert!(
            opt_screen.scrolls().model(bar_id).unwrap().pos < 72,
            "BtnMusicDown must move ScrollMusic pos below 80%"
        );
    }
    let cancel_opt = click_widget(
        &mut host_roles,
        LEGACY_OPTIONS_HASH,
        "BtnCancel",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(cancel_opt.closed, Some(LEGACY_OPTIONS_HASH));
    assert!(
        applied_settings.borrow().is_empty(),
        "BtnCancel must not invoke SettingsSink::apply_and_save"
    );
    click_widget(
        &mut host_roles,
        LEGACY_SYSTEM_MENU_HASH,
        "Options",
        &mut now_ms,
        &metrics,
    );
    {
        let opt_screen = host_roles
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_OPTIONS_HASH)
            .unwrap();
        let win_btn = opt_screen.tree.find("BtnWindowMode").unwrap();
        assert!(
            opt_screen
                .tree
                .widget(win_btn)
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            "BtnCancel must discard draft mode"
        );
    }
    click_widget(
        &mut host_roles,
        LEGACY_OPTIONS_HASH,
        "BtnFullScreenMode",
        &mut now_ms,
        &metrics,
    );
    let apply_opt = click_widget(
        &mut host_roles,
        LEGACY_OPTIONS_HASH,
        "BtnOk",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(apply_opt.closed, Some(LEGACY_OPTIONS_HASH));
    assert_eq!(
        *applied_settings.borrow(),
        vec![(WindowMode::Borderless, (1024, 768), 80)],
        "BtnOk must apply and save (Borderless, 1024x768, 80)"
    );

    // Verify zero missing sprite/jpeg keys across standalone legacy layouts too.
    for hash in [
        LEGACY_LOGIN_BG_HASH,
        LEGACY_LOGIN_HASH,
        LEGACY_REALM_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
        LEGACY_CREATE_ROLE_HASH,
        LEGACY_SYSTEM_MENU_HASH,
        LEGACY_OPTIONS_HASH,
    ] {
        let host = ScreenHost::with_archived_layout((800, 600), source.clone(), hash).unwrap();
        let draw = host.draw_list(0, &metrics);
        for key in host.collect_active_sprite_keys(&draw) {
            if key == SpriteKey::SOLID {
                continue;
            }
            assert!(
                source.borrow_mut().frame(key).is_some(),
                "layout {hash:#x}: missing sprite/jpeg key {key:?}"
            );
        }
    }
    host_roles.disconnect_active_sessions();
    host_create.disconnect_active_sessions();
}

fn full_world_vfs_from_data_dir(data_dir: &Path) -> Arc<VirtualFileSystem> {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["shiina.pak", "update.pak", "update_c.pak"]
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
                if matches!(pkt, ClientPacket::SyncTime { .. }) {
                    continue;
                }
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

fn feed_sync_end_and_drain(
    host: &mut ScreenHost,
    c2s_rx: &mpsc::Receiver<ClientPacket>,
    now_ms: &mut u32,
) {
    feed_world_s2c(host, &ServerPacket::SyncEnd);
    *now_ms += 16;
    host.tick(*now_ms);
    let mut sub_count = 0usize;
    while sub_count < 38 {
        let pkt = c2s_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("expected initial SubscribeChannel C2S packet");
        if matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel { .. })
        ) {
            sub_count += 1;
        }
    }
    while c2s_rx.try_recv().is_ok() {}
}

fn feed_learned_skill_raw(host: &mut ScreenHost, skill_id: u16, level: u16) {
    let mut frame = [0x32u8, 3, 0, 0, 0, 0];
    frame[2..4].copy_from_slice(&skill_id.to_le_bytes());
    frame[4..6].copy_from_slice(&level.to_le_bytes());
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&frame),
        "0x32/3 frame must apply cleanly"
    );
}

fn drag_points(
    host: &mut ScreenHost,
    from: (i32, i32),
    to: (i32, i32),
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (from.0 as f64, from.1 as f64),
            logical: (from.0 as f32, from.1 as f32),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: (from.0 as f32, from.1 as f32),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (to.0 as f64, to.1 as f64),
            logical: (to.0 as f32, to.1 as f32),
        },
        *now_ms,
        metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: (to.0 as f32, to.1 as f32),
        },
        *now_ms,
        metrics,
    )
}

fn wait_for_c2s<F>(
    host: &mut ScreenHost,
    rx: &mpsc::Receiver<ClientPacket>,
    now_ms: &mut u32,
    pred: F,
) -> Option<ClientPacket>
where
    F: Fn(&ClientPacket) -> bool,
{
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        *now_ms += 16;
        host.tick(*now_ms);
        while let Ok(pkt) = rx.try_recv() {
            if pred(&pkt) {
                return Some(pkt);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

#[test]
fn legacy_scr03_04_05_bindings_interactions_and_screenshot_gate() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy PAK test: data dir not found");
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
    let (bishop_addr, _login_rx, _) = spawn_mock_bishop(&rt, vec!["ThanhLong"], game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm 1".into(),
        addr: ServerEndpoint::from(bishop_addr),
    }];

    let mut now_ms = 100u32;
    let mut host =
        ScreenHost::with_login_and_paks((800, 600), realms, None, source.clone()).expect("login");
    host.set_world_bootstrap(WorldBootstrap {
        vfs: full_world_vfs_from_data_dir(&data_dir),
        tables: None,
    });

    // Server Select -> Login -> Role Select -> Enter Game -> World Connected.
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
            "timed out waiting for world connect"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_QUICKBAR_HASH),
        "QuickBar 0xf6ac8088 must open automatically on GameTransportEvent::Connected"
    );

    // Seed Shaolin route 2 character, stats, real catalog items, and real learned skills.
    feed_world_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 200,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 60,
            camp: 2,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 12_345,
            exp_high: 0,
            stat_15: 50,
            stat_17: 40,
            stat_19: 40,
            stat_1b: 25,
            stat_1d: 20,
            field_1f: 20,
            life: 1500,
            field_27: 1500,
            mana: 800,
            field_2f: 800,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 123_456,
            storage_silver: 0,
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
    feed_world_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![
                (0x1a, 20),
                (0x24, 0),
                (0x25, 420),
                (0x26, 0),
                (0x27, 280),
                (0x28, 0),
                (0x29, 310),
                (0x2a, 0),
                (0x2b, 195),
                (0x2f, 50),
                (0x30, 40),
                (0x31, 40),
                (0x32, 25),
                (0x33, 20),
                (0x34, 50),
                (0x35, 40),
                (0x36, 40),
                (0x37, 25),
                (0x38, 20),
            ],
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    feed_sync_end_and_drain(&mut host, &c2s_rx, &mut now_ms);

    let (equip_key, bag_key, bag_key_2, branch_skills) = {
        let session = host.world_session_mut().expect("session");
        let catalog = session.item_catalog().expect("item catalog loaded");
        let find_with_spr = |genre: u8| -> ItemKey {
            let mut candidate = None;
            for detail in 0..=15 {
                for particular in 1..=200 {
                    let k = ItemKey {
                        genre,
                        detail,
                        particular,
                    };
                    if catalog
                        .get(k)
                        .and_then(|t| t.resource_path())
                        .is_some_and(|p| !p.is_empty())
                    {
                        candidate = Some(k);
                        break;
                    }
                }
                if candidate.is_some() {
                    break;
                }
            }
            candidate.unwrap_or_else(|| panic!("expected real .spr catalog item for genre {genre}"))
        };
        let equip_k = find_with_spr(0);
        let bag_k1 = ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        };
        let bag_k = if catalog
            .get(bag_k1)
            .and_then(|t| t.resource_path())
            .is_some_and(|p| !p.is_empty())
        {
            bag_k1
        } else {
            equip_k
        };
        let bag_k2 = find_with_spr(1);
        let route_skills: Vec<u16> = session
            .sim
            .world
            .skills
            .branch_skill_ids(2)
            .expect("Shaolin branch 2 skill ids")
            .iter()
            .copied()
            .take(4)
            .collect();
        for &sid in &route_skills {
            assert!(
                session.sim.world.skills.icon_path_bytes(sid).is_some(),
                "skill {sid} must resolve col 37 icon from skill_res.txt"
            );
        }
        assert!(
            session.sim.world.skills.icon_path_bytes(20).is_some(),
            "jump skill 20 must resolve col 37 icon from skill_res.txt"
        );
        (equip_k, bag_k, bag_k2, route_skills)
    };

    // Equip weapon at slot 2 (ROOM_EQUIP = 1, x = 0, y = 2), bag items at (0, 0) & (1, 0).
    let mut eq_pkt = S2cItemSync::new(
        5001,
        equip_key.genre,
        equip_key.detail,
        equip_key.particular,
        1,
        0,
        ItemGridCoord::new(1, 0, 2),
    );
    eq_pkt.cur_durability = 50;
    eq_pkt.max_durability = 50;
    feed_world_s2c(&mut host, &ServerPacket::ItemSync(Box::new(eq_pkt)));

    feed_world_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            5002,
            bag_key.genre,
            bag_key.detail,
            bag_key.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            5003,
            bag_key_2.genre,
            bag_key_2.detail,
            bag_key_2.particular,
            3,
            0,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        ))),
    );
    feed_learned_skill_raw(&mut host, 20, 10);
    for (idx, &sid) in branch_skills.iter().enumerate() {
        feed_learned_skill_raw(&mut host, sid, (idx as u16) + 1);
    }

    // 1. F3 Equipment (0x7a35dec6 + 0x3c652479): verify bindings, icon sprites, stat allocation, and screenshot 07.
    now_ms += 10;
    let f3_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f3_res.opened, Some(LEGACY_F3_FRAME_HASH));
    {
        let f3_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 open");
        for name in ["Main", "AttributePad"] {
            let id = f3_screen.tree.find(name).expect(name);
            assert!(
                !f3_screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::DUMMY),
                "{name} must have DUMMY cleared"
            );
        }
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            draw.texts().any(|t| t.text.contains("12345")),
            "legacy F3 must display TxtCurLevelExp with player experience 12345"
        );
        assert!(
            draw.texts().any(|t| t.text.contains("Tăng cấp")),
            "legacy F3 must display TxtNextLevelExp"
        );
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 5,
            "legacy F3 must render chrome + equipped .spr quads"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy F3 missing sprite {k:?}"
                );
            }
        }
        assert!(
            host.f3_paperdoll_inputs().is_some(),
            "legacy F3 Tab 0 must provide 3D paperdoll inputs for 07_f3_equipment.png"
        );
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("07_f3_equipment.png"),
            );
            assert_eq!(
                missing, 0,
                "07_f3_equipment.png had {missing} missing quads"
            );
        }
    }

    // Drag legacy F3 MainHead by (+24, +18) and verify AttributePad moves in lockstep.
    let (head_before, attr_before) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let head = f3
            .tree
            .widget(f3.tree.find("MainHead").unwrap())
            .unwrap()
            .absolute;
        let attr = f3
            .tree
            .widget(f3.tree.find("AttributePad").unwrap())
            .unwrap()
            .absolute;
        (head, attr)
    };
    drag_points(
        &mut host,
        (head_before.x + 20, head_before.y + 12),
        (head_before.x + 44, head_before.y + 30),
        &mut now_ms,
        &metrics,
    );
    let (head_after, attr_after) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let head = f3
            .tree
            .widget(f3.tree.find("MainHead").unwrap())
            .unwrap()
            .absolute;
        let attr = f3
            .tree
            .widget(f3.tree.find("AttributePad").unwrap())
            .unwrap()
            .absolute;
        (head, attr)
    };
    assert_eq!(
        (head_after.x - head_before.x, head_after.y - head_before.y),
        (24, 18)
    );
    assert_eq!(
        (attr_after.x - attr_before.x, attr_after.y - attr_before.y),
        (24, 18),
        "AttributePad must move in lockstep with MainHead on drag"
    );

    // Click `+` on Str (row 0) then Confirm (`BtnAttribPointModifyOK`) on the moved F3 and assert C2sPlayerAddProperty arrives.
    let (add_pt, ok_pt) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let add_id = f3.tree.find("AddAttrBtns").unwrap();
        let add_rect = f3.tree.widget(add_id).unwrap().absolute;
        let ok_id = f3.tree.find("BtnAttribPointModifyOK").unwrap();
        let ok_rect = f3.tree.widget(ok_id).unwrap().absolute;
        (
            (add_rect.center().x, add_rect.center().y),
            (ok_rect.center().x, ok_rect.center().y),
        )
    };
    click_point(&mut host, add_pt.0, add_pt.1, &mut now_ms, &metrics);
    click_point(&mut host, ok_pt.0, ok_pt.1, &mut now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::PlayerAddProperty(_)
        ))
        .is_some(),
        "F3 AttributePad + and OK must emit C2sPlayerAddProperty"
    );
    click_widget(
        &mut host,
        LEGACY_F3_FRAME_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH),
        "F3 BtnClose must close 0x7a35dec6"
    );

    // 2. F4 Inventory (0x4b7593bb + 0x0fd2045a + 0x6c932e86 + 0xb0809fc5):
    // verify bindings, item sprites, move, ext bag overlay isolation, legacy modals, and screenshot 08.
    now_ms += 10;
    let f4_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_res.opened, Some(LEGACY_F4_INVENTORY_HASH));
    {
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 4,
            "legacy F4 must render chrome + item .spr quads"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy F4 missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("08_f4_inventory.png"),
            );
            assert_eq!(
                missing, 0,
                "08_f4_inventory.png had {missing} missing quads"
            );
        }
    }

    let (cell_0_0, cell_1_0, cell_2_1) = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .unwrap();
        let grid_id = f4.tree.find("ItemBox").expect("ItemBox");
        let grid_rect = f4.tree.widget(grid_id).unwrap().absolute;
        (
            (grid_rect.x + 19, grid_rect.y + 19),
            (grid_rect.x + 41 + 19, grid_rect.y + 19),
            (grid_rect.x + 2 * 41 + 19, grid_rect.y + 41 + 19),
        )
    };
    drag_points(&mut host, cell_0_0, cell_2_1, &mut now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::PlayerMoveItem(_)
        ))
        .is_some(),
        "F4 drag across ItemBox cells must emit C2sPlayerMoveItem"
    );
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "BtnExBag",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "BtnExBag must open 0x0fd2045a extension bag"
    );
    {
        let expected_weight_text = {
            let session = host.world_session().unwrap();
            let cat = session.item_catalog().unwrap();
            let view = session.inventory().unwrap().room_view(ROOM_BAG).unwrap();
            let mut seen = std::collections::HashSet::new();
            let mut total: i64 = 0;
            for placed in view.cells.iter().flatten() {
                if !seen.insert(placed.item.id) {
                    continue;
                }
                let unit = i64::from(
                    cat.get(placed.item.key)
                        .and_then(|t| t.weight())
                        .unwrap_or(0)
                        .max(0),
                );
                let qty = i64::from(placed.item.quantity().map_or(1, |q| q.get()));
                total += unit * qty;
            }
            total.to_string()
        };
        let draw_ext = host.draw_list(now_ms, &metrics);
        let weight_count = draw_ext
            .texts()
            .filter(|t| t.text.as_ref() == expected_weight_text)
            .count();
        assert_eq!(
            weight_count, 1,
            "TxtWeight ({expected_weight_text}) must only draw on primary 0x4b7593bb, not on extension bag 0x0fd2045a"
        );
        assert!(
            !draw_ext.texts().any(|t| t.text.starts_with("Free:")),
            "extension bag must not emit synthetic Free: label"
        );
    }

    // Legacy F4 sort prompt (0x6c932e86): Cancel emits 0 packets; Confirm closes and emits C2sPlayerMoveItem.
    while c2s_rx.try_recv().is_ok() {}
    feed_world_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(5002, ItemGridCoord::new(ROOM_BAG, 2, 1))),
    );
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "SortOutItem",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "SortOutItem must open legacy prompt modal 0x6c932e86"
    );
    {
        let draw_prompt = host.draw_list(now_ms, &metrics);
        for k in host.collect_active_sprite_keys(&draw_prompt) {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "0x6c932e86 missing sprite {k:?}"
                );
            }
        }
    }
    click_widget(
        &mut host,
        LEGACY_PROMPT_HASH,
        "SecondBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "0x6c932e86 SecondBtn must close sort prompt"
    );
    assert!(c2s_rx.try_recv().is_err(), "Cancel must emit 0 packets");

    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "SortOutItem",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_PROMPT_HASH));
    click_widget(
        &mut host,
        LEGACY_PROMPT_HASH,
        "FirstBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "0x6c932e86 FirstBtn must close sort prompt"
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::PlayerMoveItem(_)
        ))
        .is_some(),
        "0x6c932e86 FirstBtn must start bag sort and emit C2sPlayerMoveItem"
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::ItemMoved(S2cItemMoved::new(5002, ItemGridCoord::new(ROOM_BAG, 0, 0))),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        !host.world_session_mut().unwrap().is_bag_sort_active(),
        "bag sort must finish after authoritative S2cItemMoved"
    );

    // Legacy F4 lock selector (0xb0809fc5): when protection is enabled, BtnLock opens 0xb0809fc5.
    {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x32, 0x2b, 0x00, 0x00, 0x01, 0x00]));
    }
    now_ms += 16;
    host.tick(now_ms);
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "BtnLock",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_LOCK_OP_HASH),
        "BtnLock with protection enabled must open 0xb0809fc5"
    );
    {
        let draw_lock = host.draw_list(now_ms, &metrics);
        assert!(
            draw_lock
                .texts()
                .any(|t| t.text.as_ref() == "Protection on"),
            "0xb0809fc5 ShowInfo must render Protection on"
        );
        for k in host.collect_active_sprite_keys(&draw_lock) {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "0xb0809fc5 missing sprite {k:?}"
                );
            }
        }
    }
    click_widget(
        &mut host,
        LEGACY_F4_LOCK_OP_HASH,
        "BtnUnlock",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_LOCK_OP_HASH),
        "0xb0809fc5 BtnUnlock must close selector modal"
    );
    assert!(
        host.shell().screens().iter().any(|s| s.hash == 0x4A58_3526),
        "0xb0809fc5 BtnUnlock must open F4_PROTECTION_MODAL_HASH"
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "BtnLock",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F4_LOCK_OP_HASH));
    click_widget(
        &mut host,
        LEGACY_F4_LOCK_OP_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_LOCK_OP_HASH),
        "0xb0809fc5 BtnClose must close selector modal"
    );

    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "CloseBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "F4 CloseBtn must close 0x4b7593bb"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "F4 CloseBtn must also close extension bag 0x0fd2045a"
    );

    // 2b. Legacy F4 <-> Shop & F4 <-> Storage seams.
    while c2s_rx.try_recv().is_ok() {}
    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 0,
            price_rate: 100,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "Shop sync must open legacy F4 0x4b7593bb"
    );
    // Switch Shop to Sell mode by clicking SellBtn on the legacy shop panel.
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "SellBtn",
        &mut now_ms,
        &metrics,
    );
    // Right-click on consumable item 5003 at (1, 0) in Sell mode must be suppressed (0 C2sUseItem).
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (cell_1_0.0 as f64, cell_1_0.1 as f64),
            logical: (cell_1_0.0 as f32, cell_1_0.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Right,
            logical: (cell_1_0.0 as f32, cell_1_0.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Right,
            logical: (cell_1_0.0 as f32, cell_1_0.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 16;
    host.tick(now_ms);
    while let Ok(pkt) = c2s_rx.try_recv() {
        assert!(
            !matches!(pkt, ClientPacket::UseItem(_)),
            "Right-clicking F4 ItemBox in Shop Sell mode must NOT emit C2sUseItem: {pkt:?}"
        );
    }
    // Left-click on item 5003 at (1, 0) in Sell mode must open LEGACY_SHOP_SELL_MODAL_HASH.
    click_point(&mut host, cell_1_0.0, cell_1_0.1, &mut now_ms, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_SELL_MODAL_HASH),
        "Left-clicking legacy F4 ItemBox in Shop Sell mode must open LEGACY_SHOP_SELL_MODAL_HASH"
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "CloseBtn",
        &mut now_ms,
        &metrics,
    );

    // Storage seam: open Storage + legacy F4, drag item 5003 from (1, 0) to storage (0, 0).
    while c2s_rx.try_recv().is_ok() {}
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
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "Storage sync must open legacy F4 0x4b7593bb"
    );
    let storage_cell_0_0 = {
        let storage = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PANEL_HASH)
            .expect("Storage panel open");
        let grid_id = storage.tree.find("ItemBox").expect("Storage ItemBox");
        let grid = storage.tree.widget(grid_id).unwrap().absolute;
        (grid.x + grid.width / 10, grid.y + grid.height / 14)
    };
    drag_points(&mut host, cell_1_0, storage_cell_0_0, &mut now_ms, &metrics);
    let storage_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::PlayerMoveItem(_))
    })
    .expect("Dragging legacy F4 ItemBox to Storage must emit C2sPlayerMoveItem");
    if let ClientPacket::PlayerMoveItem(mv) = storage_pkt {
        assert_eq!(mv.from.room, ROOM_BAG);
        assert_eq!(mv.to.room, ROOM_STORAGE);
    }
    // Close Storage & F4 cleanly before F5 test.
    while host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PANEL_HASH || s.hash == LEGACY_F4_INVENTORY_HASH)
    {
        now_ms += 10;
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: AppKeyCode::Escape,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
    }

    // 3. F5 Skills (0xc6f24499 + route 2 0xfe3e39f6 + 0xedd10ced) & QuickBar (0xf6ac8088).
    now_ms += 10;
    let f5_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F5,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f5_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let skill_box_center = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        let jump_id = f5.tree.find("SkillBox_Jump").expect("SkillBox_Jump");
        let jump_w = f5.tree.widget(jump_id).unwrap();
        assert_eq!(
            jump_w.props.get_i32("SkillId"),
            Some(20),
            "SkillBox_Jump must inherit SkillId=20 from 0xedd10ced"
        );
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 5,
            "legacy F5 must render chrome + real .spr skill icons"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy F5 missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("09_f5_skills.png"),
            );
            assert_eq!(missing, 0, "09_f5_skills.png had {missing} missing quads");
        }
        let target_box = f5
            .tree
            .arena()
            .iter()
            .find(|w| {
                w.name.starts_with("SkillBox_")
                    && !w.flags.contains(WidgetFlags::HIDDEN)
                    && w.props.get_i32("SkillId") == Some(20)
            })
            .unwrap();
        (
            target_box.absolute.center().x,
            target_box.absolute.center().y,
        )
    };

    let qb_slot0 = {
        let qb = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .expect("QuickBar open");
        let box0_id = qb.tree.find("MainBox_0").expect("MainBox_0");
        let box0_rect = qb.tree.widget(box0_id).unwrap().absolute;
        (box0_rect.center().x, box0_rect.center().y)
    };

    drag_points(&mut host, skill_box_center, qb_slot0, &mut now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::SetQuickBar(_)
        ))
        .is_some(),
        "Dragging F5 SkillBox to QuickBar slot 0 must emit C2sSetQuickBar"
    );

    // Live F5 route update while F5 is open (route 2 -> route 3) refreshes open SkillBox_ IDs;
    // also verify unlearned SkillBox without learning_details does not open F5_INFO_HASH.
    let route3_skills: Vec<u16> = host
        .world_session_mut()
        .unwrap()
        .sim
        .world
        .skills
        .branch_skill_ids(3)
        .expect("route 3 skills")
        .to_vec();
    feed_world_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 60,
            camp: 3,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 12_345,
            exp_high: 0,
            stat_15: 50,
            stat_17: 40,
            stat_19: 40,
            stat_1b: 25,
            stat_1d: 20,
            field_1f: 20,
            life: 1500,
            field_27: 1500,
            mana: 800,
            field_2f: 800,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 123_456,
            storage_silver: 0,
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
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 remains open on route change");
        let open_ids: Vec<u16> = f5
            .tree
            .arena()
            .iter()
            .filter(|w| w.name.starts_with("SkillBox_") && !w.flags.contains(WidgetFlags::HIDDEN))
            .filter_map(|w| {
                w.props
                    .get_i32("SkillId")
                    .and_then(|v| u16::try_from(v).ok())
            })
            .collect();
        assert!(
            route3_skills.iter().all(|id| open_ids.contains(id)),
            "Live F5 route change to route 3 must refresh open SkillBox_ IDs ({open_ids:?})"
        );
    }

    click_widget(
        &mut host,
        LEGACY_F5_FRAME_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F5_FRAME_HASH),
        "F5 BtnClose must close 0xc6f24499"
    );

    // 4. QuickBar screenshot 10 & page cycling.
    {
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy QuickBar missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("10_quickbar.png"),
            );
            assert_eq!(missing, 0, "10_quickbar.png had {missing} missing quads");
        }
    }
    click_widget(
        &mut host,
        LEGACY_QUICKBAR_HASH,
        "BtnMainNextPage",
        &mut now_ms,
        &metrics,
    );
    let draw_page2 = host.draw_list(now_ms, &metrics);
    assert!(
        draw_page2.texts().any(|t| t.text.as_ref() == "2"),
        "QuickBar BtnMainNextPage must advance page indicator to 2"
    );
    click_widget(
        &mut host,
        LEGACY_QUICKBAR_HASH,
        "BtnMainPrePage",
        &mut now_ms,
        &metrics,
    );
    let draw_page1 = host.draw_list(now_ms, &metrics);
    assert!(
        draw_page1.texts().any(|t| t.text.as_ref() == "1"),
        "QuickBar BtnMainPrePage must return page indicator to 1"
    );

    host.disconnect_active_sessions();
}

#[test]
fn legacy_scr06_07_08_bindings_interactions_and_screenshot_gate() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy PAK test: data dir not found");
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
    let (bishop_addr, _login_rx, _) = spawn_mock_bishop(&rt, vec!["ThanhLong"], game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm 1".into(),
        addr: ServerEndpoint::from(bishop_addr),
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
            player_id: 1001,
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
            bag_silver: 0,
            storage_silver: 0,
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
    feed_sync_end_and_drain(&mut host, &c2s_rx, &mut now_ms);
    {
        let session = host.world_session_mut().unwrap();
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 3, 0));
        for rx in 0..=3 {
            grid.insert_raw_region(RegionCoord::new(rx, 0), [[0u8; 32]; 16]);
        }
        session.sim.world.obstacle_grid = Some(grid);
        assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 1, 0, 5, 0, 0, 0]));
        session.quest_catalog_mut().insert_main_event(
            7,
            MainEventDef {
                title: "MAIN 7".into(),
                finish_step: 3,
            },
        );
        assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 1, 0, 0, 0]));
        let _ = session.drain_outbound_packets();
    }
    now_ms += 16;
    host.tick(now_ms);

    // 1. SCR-06 Compact Minimap (0xa1b1d57c)
    let minimap_draw_tag = WidgetId::new(u32::MAX, 0);
    let map_button_draw_tag = WidgetId::new(u32::MAX, 3);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_MINIMAP_HASH),
        "legacy Minimap 0xa1b1d57c must be open in world mode"
    );
    {
        let minimap = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap();
        assert!(
            !minimap
                .tree
                .widget(minimap.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0xa1b1d57c must be visible initially"
        );
        let cfg_flag = minimap
            .tree
            .arena()
            .iter()
            .find(|w| w.name.as_ref() == "BtnFlag")
            .expect("0xa1b1d57c exact-case BtnFlag section");
        assert!(
            cfg_flag.flags.contains(WidgetFlags::HIDDEN),
            "0xa1b1d57c exact-case BtnFlag config section must be HIDDEN"
        );
        let toolbar_flag = minimap
            .tree
            .arena()
            .iter()
            .find(|w| w.name.as_ref() == "btnFlag")
            .expect("0xa1b1d57c exact-case btnFlag toolbar button");
        assert!(
            !toolbar_flag.flags.contains(WidgetFlags::HIDDEN),
            "0xa1b1d57c exact-case btnFlag toolbar button must remain visible"
        );
        let minimap_draw = build_draw_list_at(&minimap.tree, now_ms);
        assert!(
            !minimap_draw.quads().any(|q| q.key.hash == 0xc937_1d0d),
            "0xa1b1d57c must not emit stray BtnFlag sprite 0xc9371d0d"
        );
        for required_hash in [0x456a_fc74u32, 0x23ff_34a3u32] {
            assert!(
                minimap_draw.quads().any(|q| q.key.hash == required_hash),
                "0xa1b1d57c tree must emit expected sprite 0x{required_hash:08x}"
            );
        }
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            draw.quads().any(|q| q.widget == minimap_draw_tag),
            "0xa1b1d57c must emit minimap entity quads when visible"
        );
        let keys = host.collect_active_sprite_keys(&draw);
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy Minimap missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("11_minimap.png"),
            );
            assert_eq!(missing, 0, "11_minimap.png had {missing} missing quads");
        }
    }

    // 1b. Clicking btnWorldMap on 0xa1b1d57c opens 0xbeade0c7, and Escape closes it.
    let world_open_res = click_widget(
        &mut host,
        LEGACY_MINIMAP_HASH,
        "btnWorldMap",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(world_open_res.opened, Some(LEGACY_WORLD_MAP_HASH));
    now_ms += 10;
    let esc_world_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_world_res.closed, Some(LEGACY_WORLD_MAP_HASH));
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_WORLD_MAP_HASH),
        "Escape must close 0xbeade0c7"
    );

    // 2. SCR-07 Regional Map (0x7d4f1e51): click btnLargeMap -> hide 0xa1b1d57c -> click MapRect for automove -> btnSmallMap restore
    click_widget(
        &mut host,
        LEGACY_MINIMAP_HASH,
        "btnLargeMap",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH),
        "btnLargeMap must open legacy Regional Map 0x7d4f1e51"
    );
    {
        let minimap = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap();
        assert!(
            minimap
                .tree
                .widget(minimap.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0xa1b1d57c root must be HIDDEN while 0x7d4f1e51 is open"
        );
        assert!(
            build_draw_list_at(&minimap.tree, now_ms).is_empty(),
            "0xa1b1d57c tree must emit 0 items while 0x7d4f1e51 is open"
        );
    }
    let map_rect_center = {
        let regional = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .unwrap();
        let cfg_flag = regional
            .tree
            .arena()
            .iter()
            .find(|w| w.name.as_ref() == "BtnFlag")
            .expect("0x7d4f1e51 exact-case BtnFlag section");
        assert!(
            cfg_flag.flags.contains(WidgetFlags::HIDDEN),
            "0x7d4f1e51 exact-case BtnFlag config section must be HIDDEN"
        );
        let toolbar_flag = regional
            .tree
            .arena()
            .iter()
            .find(|w| w.name.as_ref() == "btnFlag")
            .expect("0x7d4f1e51 exact-case btnFlag toolbar button");
        assert!(
            !toolbar_flag.flags.contains(WidgetFlags::HIDDEN),
            "0x7d4f1e51 exact-case btnFlag toolbar button must remain visible"
        );
        let regional_draw = build_draw_list_at(&regional.tree, now_ms);
        assert!(
            !regional_draw.quads().any(|q| q.key.hash == 0xc937_1d0d),
            "0x7d4f1e51 must not emit stray BtnFlag sprite 0xc9371d0d"
        );
        for required_hash in [0x4a3c_d55cu32, 0x96fb_ba52u32, 0xde7b_2721u32] {
            assert!(
                regional_draw.quads().any(|q| q.key.hash == required_hash),
                "0x7d4f1e51 tree must emit expected sprite 0x{required_hash:08x}"
            );
        }
        let rect = regional
            .tree
            .widget(regional.tree.find("MapRect").expect("MapRect"))
            .unwrap()
            .absolute;
        (rect.center().x, rect.center().y)
    };
    while c2s_rx.try_recv().is_ok() {}
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    click_widget(
        &mut host,
        LEGACY_REGIONAL_MAP_HASH,
        "btnArrowUp",
        &mut now_ms,
        &metrics,
    );
    let arrow_queued = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(
        !arrow_queued
            .iter()
            .any(|pkt| matches!(pkt, ClientPacket::NpcCommandSync(_))),
        "Clicking 0x7d4f1e51[btnArrowUp] must not queue C2sNpcCommandSync automove"
    );
    now_ms += 16;
    host.tick(now_ms);
    while let Ok(pkt) = c2s_rx.try_recv() {
        assert!(
            !matches!(pkt, ClientPacket::NpcCommandSync(_)),
            "Clicking 0x7d4f1e51[btnArrowUp] must not emit C2sNpcCommandSync automove"
        );
    }
    click_point(
        &mut host,
        map_rect_center.0,
        map_rect_center.1,
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NpcCommandSync(_)
        ))
        .is_some(),
        "Clicking MapRect on legacy Regional Map must emit C2sNpcCommandSync"
    );
    {
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            !draw.quads().any(|q| q.widget == minimap_draw_tag),
            "0xa1b1d57c entity overlay must not render while 0x7d4f1e51 is open"
        );
        assert!(
            !draw.quads().any(|q| q.widget == map_button_draw_tag),
            "synthetic Map button must not render while 0x7d4f1e51 is open"
        );
        assert!(
            !draw.texts().any(|t| t.text.as_ref() == "Map"),
            "synthetic Map label must not render while 0x7d4f1e51 is open"
        );
        let keys = host.collect_active_sprite_keys(&draw);
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy Regional Map missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("12_regional_map.png"),
            );
            assert_eq!(
                missing, 0,
                "12_regional_map.png had {missing} missing quads"
            );
        }
    }

    // 2b. Click btnWorldMap on 0x7d4f1e51 -> Escape closes only 0xbeade0c7 (SmartEsc z-order)
    let world_from_regional = click_widget(
        &mut host,
        LEGACY_REGIONAL_MAP_HASH,
        "btnWorldMap",
        &mut now_ms,
        &metrics,
    );
    assert_eq!(world_from_regional.opened, Some(LEGACY_WORLD_MAP_HASH));
    now_ms += 10;
    let esc_top_world = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_top_world.closed, Some(LEGACY_WORLD_MAP_HASH));
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH),
        "0x7d4f1e51 must stay open when Escape closes 0xbeade0c7 above it"
    );

    click_widget(
        &mut host,
        LEGACY_REGIONAL_MAP_HASH,
        "btnSmallMap",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH),
        "btnSmallMap must close 0x7d4f1e51"
    );
    {
        let minimap = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap();
        assert!(
            !minimap
                .tree
                .widget(minimap.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0xa1b1d57c must be restored when 0x7d4f1e51 closes via btnSmallMap"
        );
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            draw.quads().any(|q| q.widget == minimap_draw_tag),
            "0xa1b1d57c overlay must resume rendering after 0x7d4f1e51 closes"
        );
    }

    // 2c. Tab opens 0x7d4f1e51 -> F11 opens on top -> Escape closes F11 first -> second Escape closes 0x7d4f1e51 & restores 0xa1b1d57c
    now_ms += 10;
    let tab_open = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Tab,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(tab_open.opened, Some(LEGACY_REGIONAL_MAP_HASH));
    assert!(
        host.shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap()
            .tree
            .widget(
                host.shell()
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_MINIMAP_HASH)
                    .unwrap()
                    .root
            )
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "0xa1b1d57c must hide when 0x7d4f1e51 opens via Tab"
    );
    now_ms += 10;
    let f11_above = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F11,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f11_above.opened, Some(LEGACY_F11_QUEST_FRAME_HASH));
    now_ms += 10;
    let esc_f11 = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_f11.closed, Some(LEGACY_F11_QUEST_FRAME_HASH));
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REGIONAL_MAP_HASH),
        "Escape must close F11 above 0x7d4f1e51 before closing 0x7d4f1e51"
    );
    now_ms += 10;
    let esc_regional = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_regional.closed, Some(LEGACY_REGIONAL_MAP_HASH));
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_MINIMAP_HASH)
            .unwrap()
            .tree
            .widget(
                host.shell()
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_MINIMAP_HASH)
                    .unwrap()
                    .root
            )
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "0xa1b1d57c must restore when 0x7d4f1e51 closes via Escape"
    );

    // 3. SCR-07 World Map (0xbeade0c7): press G, verify .jpg 0x52c4534e + missing BtnViewMode_* guard, screenshot 13
    now_ms += 10;
    let g_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::KeyG,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(g_res.opened, Some(LEGACY_WORLD_MAP_HASH));
    {
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        let jpg_key = SpriteKey::new(0x52c4_534e, 0);
        assert!(
            keys.contains(&jpg_key),
            "legacy World Map must emit .jpg background 0x52c4534e"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy World Map missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("13_world_map.png"),
            );
            assert_eq!(missing, 0, "13_world_map.png had {missing} missing quads");
        }
    }
    click_widget(
        &mut host,
        LEGACY_WORLD_MAP_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_WORLD_MAP_HASH),
        "World Map BtnClose must close 0xbeade0c7"
    );

    // 4. SCR-08 F11 Quest Log (0x30cd8627 + 0x617a4d01): press F11, select quest, verify detail + screenshot 14
    now_ms += 10;
    let f11_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::F11,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f11_res.opened, Some(LEGACY_F11_QUEST_FRAME_HASH));
    {
        let f11 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .expect("legacy F11 Quest Log screen");
        let title_id = f11.tree.find("TxtTitle").expect("TxtTitle widget");
        let f11_draw = build_draw_list_at(&f11.tree, now_ms);
        assert!(
            f11_draw
                .texts()
                .any(|t| t.widget == title_id && !t.text.trim().is_empty()),
            "0x30cd8627[TxtTitle] must emit a non-empty UiTextCmd"
        );
        for required_hash in [0xf8df_cb44u32, 0xec14_9eccu32] {
            assert!(
                f11_draw.quads().any(|q| q.key.hash == required_hash),
                "0x30cd8627 tree must emit expected sprite 0x{required_hash:08x}"
            );
        }
    }
    let quest_pt = {
        let draw = host.draw_list(now_ms, &metrics);
        let entry = draw
            .texts()
            .find(|t| t.text.as_ref() == "MAIN 7 - IN PROGRESS")
            .expect("legacy F11 Quest Log must display seeded quest row");
        (entry.rect.center().x, entry.rect.center().y)
    };
    let img_main_before = {
        let f11 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .expect("legacy F11 Quest Log screen");
        f11.tree
            .widget(f11.tree.find("ImgMain").expect("ImgMain"))
            .unwrap()
            .absolute
    };
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (quest_pt.0 as f64, quest_pt.1 as f64),
            logical: (quest_pt.0 as f32, quest_pt.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: (quest_pt.0 as f32, quest_pt.1 as f32),
        },
        now_ms,
        &metrics,
    );
    let drag_pt = (quest_pt.0 + 40, quest_pt.1 + 40);
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (drag_pt.0 as f64, drag_pt.1 as f64),
            logical: (drag_pt.0 as f32, drag_pt.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: (drag_pt.0 as f32, drag_pt.1 as f32),
        },
        now_ms,
        &metrics,
    );
    {
        let f11 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .expect("legacy F11 Quest Log screen");
        let img_main_after = f11
            .tree
            .widget(f11.tree.find("ImgMain").expect("ImgMain"))
            .unwrap()
            .absolute;
        assert_eq!(
            img_main_after, img_main_before,
            "Clicking and dragging on a quest row must not move Moveable=1 ImgMain"
        );
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            draw.texts().any(|t| t.text.as_ref() == "STEP 1/3"),
            "Selecting quest row in legacy F11 Quest Log must display STEP 1/3"
        );
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("14_quest_log.png"),
            );
            assert_eq!(missing, 0, "14_quest_log.png had {missing} missing quads");
        }
    }

    // 4b. Legacy F11 scroll buttons & wheel scrolling with >= 10 rows (ListIndex height 270 -> 9 visible rows)
    {
        let session = host.world_session_mut().unwrap();
        for id in 10u8..=18u8 {
            session.quest_catalog_mut().insert_main_event(
                u16::from(id),
                MainEventDef {
                    title: format!("MAIN {id}"),
                    finish_step: 2,
                },
            );
            assert!(session.feed_network_frame(&[0x50, id, 0, 0, 0, 1, 0, 0, 0]));
        }
        let _ = session.drain_outbound_packets();
    }
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "MAIN 18 - IN PROGRESS"),
        "Last quest row must initially be scrolled below the 9-row viewport"
    );
    // 13 total rows, 9 visible rows => max_scroll = 4; click BtnScrollDown1 6 times to test clamping.
    for _ in 0..6 {
        click_widget(
            &mut host,
            LEGACY_F11_QUEST_FRAME_HASH,
            "BtnScrollDown1",
            &mut now_ms,
            &metrics,
        );
    }
    assert!(
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "MAIN 18 - IN PROGRESS"),
        "BtnScrollDown1 must reach the final row MAIN 18 - IN PROGRESS"
    );
    // Single BtnScrollUp1 click must immediately scroll up (no dead offset accumulated past bottom).
    click_widget(
        &mut host,
        LEGACY_F11_QUEST_FRAME_HASH,
        "BtnScrollUp1",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "MAIN 18 - IN PROGRESS"),
        "Single BtnScrollUp1 after overscrolling must immediately scroll up"
    );
    let list_center = {
        let f11 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH)
            .unwrap();
        f11.tree
            .widget(f11.tree.find("ListIndex").expect("ListIndex"))
            .unwrap()
            .absolute
            .center()
    };
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (list_center.x as f64, list_center.y as f64),
            logical: (list_center.x as f32, list_center.y as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let wheel_down = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        now_ms,
        &metrics,
    );
    assert!(wheel_down.consumed);
    assert!(
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "MAIN 18 - IN PROGRESS"),
        "MouseWheel down must reach the final row MAIN 18 - IN PROGRESS"
    );
    now_ms += 10;
    let wheel_up = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: 4.0,
        },
        now_ms,
        &metrics,
    );
    assert!(wheel_up.consumed);
    assert!(
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref() == "TASKS"),
        "MouseWheel up must return to top row TASKS"
    );

    click_widget(
        &mut host,
        LEGACY_F11_QUEST_FRAME_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F11_QUEST_FRAME_HASH),
        "Quest Log BtnClose must close 0x30cd8627"
    );

    host.disconnect_active_sessions();
}

fn scr09_12_fixed_cstr(buf: &mut Vec<u8>, s: &str, len: usize) {
    let mut slot = vec![0u8; len];
    let bytes = s.as_bytes();
    let n = bytes.len().min(len.saturating_sub(1));
    slot[..n].copy_from_slice(&bytes[..n]);
    buf.extend_from_slice(&slot);
}

fn scr09_12_party_frame(sub_cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(
            sub_cmd,
            payload.to_vec(),
        )))
        .expect("encode S2cTeamSync")
        .to_vec()
}

fn scr09_12_party_snapshot(leader_dw_id: u32, members: &[(u32, u8, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&leader_dw_id.to_le_bytes());
    body.extend_from_slice(&(members.len() as u32).to_le_bytes());
    body.push(3);
    for idx in 0..8 {
        let id = members.get(idx).map_or(0, |m| m.0);
        body.extend_from_slice(&id.to_le_bytes());
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        body.push(u8::from(idx < members.len()));
    }
    for idx in 0..8 {
        let route = members.get(idx).map_or(0, |m| m.1);
        body.push(route);
    }
    for (_, _, name) in members {
        scr09_12_fixed_cstr(&mut body, name, 21);
    }
    scr09_12_party_frame(5, &body)
}

fn scr09_12_id_name_payload(dw_id: u32, name: &str) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&dw_id.to_le_bytes());
    body.extend_from_slice(&[0u8; 4]);
    scr09_12_fixed_cstr(&mut body, name, name.len() + 1);
    body
}

fn scr09_12_invite_payload(inviter_dw_id: u32, name: &str) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&inviter_dw_id.to_le_bytes());
    body.extend_from_slice(&[0u8; 4]);
    scr09_12_fixed_cstr(&mut body, name, 32);
    body
}

fn scr09_12_guild_sync(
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
    scr09_12_fixed_cstr(&mut buf, tong_name, 32);
    scr09_12_fixed_cstr(&mut buf, tong_title, 32);
    buf
}

fn scr09_12_guild_0x62(sub_cmd: u8, body: &[u8]) -> Vec<u8> {
    let total_len = 6 + body.len();
    let w_len = (total_len - 1) as u32;
    let mut buf = Vec::with_capacity(total_len);
    buf.push(0x62);
    buf.extend_from_slice(&w_len.to_le_bytes());
    buf.push(sub_cmd);
    buf.extend_from_slice(body);
    buf
}

fn scr09_12_guild_base_info(tong_name: &str, duty_title: &str, population: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(101);
    scr09_12_fixed_cstr(&mut body, tong_name, 32);
    scr09_12_fixed_cstr(&mut body, duty_title, 32);
    body.extend_from_slice(&5u32.to_le_bytes());
    body.extend_from_slice(&population.to_le_bytes());
    body.extend_from_slice(&12u32.to_le_bytes());
    body.push(1);
    body.extend_from_slice(&40u32.to_le_bytes());
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&50u32.to_le_bytes());
    body.extend_from_slice(&12345u32.to_le_bytes());
    body.extend_from_slice(&70u32.to_le_bytes());
    body.extend_from_slice(&80u32.to_le_bytes());
    scr09_12_guild_0x62(0x28, &body)
}

fn click_draw_text(
    host: &mut ScreenHost,
    label: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    let draw = host.draw_list(*now_ms, metrics);
    let pt = draw
        .texts()
        .find(|t| !jx2_screens::is_world_overlay_widget(t.widget) && t.text.as_ref() == label)
        .unwrap_or_else(|| panic!("missing text button {label:?}"))
        .rect
        .center();
    click_point(host, pt.x, pt.y, now_ms, metrics)
}

#[test]
fn legacy_scr09_12_bindings_interactions_and_screenshot_gate() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy PAK test: data dir not found");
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
    let (bishop_addr, _login_rx, _) = spawn_mock_bishop(&rt, vec!["ThanhLong"], game_port);

    let realms = vec![RealmEntry {
        id: "r1".into(),
        name: "TestRealm 1".into(),
        addr: ServerEndpoint::from(bishop_addr),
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
            player_id: 1001,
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
            bag_silver: 0,
            storage_silver: 0,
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
    feed_sync_end_and_drain(&mut host, &c2s_rx, &mut now_ms);

    // 1. SCR-09 Multichannel Chat (0x181bce67 + 0x0c294e41):
    //    - Verify WndMain sits at y=530 below ChatRoom_List (354..474) and channel tabs (504..523)
    //    - Verify channels, messages, scroll clamping (6 lines without banner), draft retention on Enter refocus, and send
    {
        let chat = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy Chat 0x181bce67 must be open in world mode");
        let input_id = chat.tree.find("InputEdit").expect("InputEdit");
        assert_eq!(chat.tree.widget(input_id).unwrap().class, WndClass::WndEdit);
        let wnd_main_rect = chat
            .tree
            .widget(chat.tree.find("WndMain").expect("WndMain"))
            .unwrap()
            .absolute;
        let list_rect = chat
            .tree
            .widget(chat.tree.find("ChatRoom_List").expect("ChatRoom_List"))
            .unwrap()
            .absolute;
        assert_eq!(
            wnd_main_rect.y, 530,
            "WndMain must remain at Top=530 (not auto-aligned over ChatRoom_List)"
        );
        assert!(
            wnd_main_rect.y >= list_rect.y + list_rect.height,
            "WndMain ({wnd_main_rect:?}) must not overlap ChatRoom_List ({list_rect:?})"
        );
    }
    for (name, id) in [("Nearby", 1u32), ("World", 2u32)] {
        feed_world_s2c(
            &mut host,
            &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
                channel_name: name.to_string(),
                channel_id: id,
                cost: 0,
                flag: 0,
            }),
        );
    }
    for idx in 1..=8u32 {
        feed_world_s2c(
            &mut host,
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                sender: "Peer".to_string(),
                channel_id: 1,
                message: format!("msg-{idx}"),
            }),
        );
    }
    now_ms += 16;
    host.tick(now_ms);
    // Scroll clamping check: 8 messages, visible limit 6 => max_scroll = 2.
    for _ in 0..4 {
        click_widget(
            &mut host,
            LEGACY_CHAT_PANEL_HASH,
            "ChatRoom_Up",
            &mut now_ms,
            &metrics,
        );
    }
    assert!(
        host.draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("msg-1")),
        "ChatRoom_Up must reach oldest msg-1"
    );
    // One ChatRoom_Down click must immediately scroll down (no dead scroll offset past max_scroll=2).
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "ChatRoom_Down",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .draw_list(now_ms, &metrics)
            .texts()
            .any(|t| t.text.as_ref().contains("msg-1")),
        "Single ChatRoom_Down after overscrolling must immediately hide msg-1"
    );
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "ChatRoom_Bottom",
        &mut now_ms,
        &metrics,
    );
    // Channel tab click -> World (channel_id 2) send, then BtnPinDao cycles back to Nearby (channel_id 1).
    while c2s_rx.try_recv().is_ok() {}
    click_draw_text(&mut host, "World", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "InputEdit",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "WorldPing", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnSendMessage",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 2,
                message,
                ..
            }) if message == "WorldPing"
        ))
        .is_some(),
        "Clicking World channel tab and sending must emit ChannelSay with channel_id 2"
    );
    if host.shell().has_focused_edit() {
        now_ms += 10;
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: AppKeyCode::Escape,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
    }
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut now_ms,
        &metrics,
    );
    // Enter focus -> IME preedit + Enter -> IME commit -> Escape blur -> Enter refocus preserves draft.
    now_ms += 10;
    let enter_focus = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Enter,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(enter_focus.consumed);
    assert!(
        host.shell().has_focused_edit(),
        "Enter must focus legacy Chat InputEdit"
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::ImePreedit("ni".to_string(), Some((2, 2))),
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Enter,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(
        host.shell().has_focused_edit(),
        "Enter during IME preedit must not blur/send Chat InputEdit"
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::ImeCommit("Hello JX2".to_string()),
        now_ms,
        &metrics,
    );
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(!host.shell().has_focused_edit());
    now_ms += 10;
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Enter,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert!(host.shell().has_focused_edit());
    {
        let chat = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .unwrap();
        let input_id = chat.tree.find("InputEdit").unwrap();
        assert_eq!(
            chat.edit_value(input_id),
            "Hello JX2",
            "Refocusing InputEdit via Enter must retain existing draft"
        );
    }
    {
        let draw = host.draw_list(now_ms, &metrics);
        let chat_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy Chat 0x181bce67");
        let bg_btn_id = chat_screen
            .tree
            .find("BtnBattleGround")
            .expect("BtnBattleGround");
        assert!(
            chat_screen
                .tree
                .widget(bg_btn_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "BtnBattleGround must be HIDDEN so it does not overlap BtnMotionState_Run"
        );
        let pin_id = chat_screen.tree.find("BtnPinDao").expect("BtnPinDao");
        let pin_rect = chat_screen.tree.widget(pin_id).unwrap().absolute;
        assert!(
            draw.texts()
                .any(|t| !t.rect.intersect(&pin_rect).is_empty() && !t.text.is_empty()),
            "BtnPinDao ({pin_rect:?}) must contain a rendered active channel indicator"
        );
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.contains(&SpriteKey::new(0x7dcf_b691, 0)),
            "legacy Chat must emit WndMain l聊天输入框.spr (0x7dcfb691); got keys={keys:?}"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy Chat missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("15_chat.png"),
            );
            assert_eq!(missing, 0, "15_chat.png had {missing} missing quads");
        }
    }
    while c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnSendMessage",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "Hello JX2"
        ))
        .is_some(),
        "BtnPinDao cycle + BtnSendMessage must send draft Hello JX2 on channel_id 1"
    );
    // Ensure InputEdit is blurred so hotkeys work.
    if host.shell().has_focused_edit() {
        now_ms += 10;
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: AppKeyCode::Escape,
                is_repeat: false,
            },
            now_ms,
            &metrics,
        );
    }
    assert!(!host.shell().has_focused_edit());

    // 2. SCR-12 Party HUD (0x0fd376e4): seed 3-member party roster with remote leader (1002)
    {
        let pkt = scr09_12_party_snapshot(
            1002,
            &[
                (1001, 2, "ThanhLong"),
                (1002, 3, "KiemKhach"),
                (1003, 2, "VoDang"),
            ],
        );
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    now_ms += 16;
    host.tick(now_ms);
    {
        let hud = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .expect("legacy Party HUD 0x0fd376e4 must be mounted");
        assert!(
            !hud.tree
                .widget(hud.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0x0fd376e4 must be visible when party_hud_members is non-empty"
        );
        let draw = host.draw_list(now_ms, &metrics);
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.contains(&SpriteKey::new(0x7aa8_b025, 0)),
            "legacy Party HUD must emit ImageBack 0x7aa8b025; got keys={keys:?}"
        );
        assert!(
            keys.contains(&SpriteKey::new(0x21e0_5fac, 0)),
            "legacy Party HUD must emit leader flag sprite 0x21e05fac"
        );
        assert!(
            keys.contains(&SpriteKey::new(0x9933_e9ce, 0))
                && keys.contains(&SpriteKey::new(0xf83c_c0f0, 0)),
            "legacy Party HUD must emit ImgList route sprites; got keys={keys:?}"
        );
        assert!(
            draw.texts()
                .any(|t| !jx2_screens::is_world_overlay_widget(t.widget)
                    && t.text.as_ref() == "KiemKhach")
                && !draw.texts().any(|t| {
                    !jx2_screens::is_world_overlay_widget(t.widget)
                        && t.text.as_ref() == "ThanhLong"
                }),
            "legacy Party HUD must render remote teammates and exclude local self"
        );
        assert!(
            !draw.texts().any(|t| t.text.as_ref() == "ddddddddddd"),
            "legacy Party HUD must clear Name4 INI placeholder text"
        );
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("16_party_hud.png"),
            );
            assert_eq!(missing, 0, "16_party_hud.png had {missing} missing quads");
        }
    }

    // 3. SCR-12 Party Management (0xff78f807): P toggles 0xff78f807, ListMember/ListNearby == WndList,
    //    row selection, action buttons, and Invite/Apply Accept/Decline prompts + last_notice.
    {
        let session = host.world_session_mut().unwrap();
        let pkt = scr09_12_party_snapshot(1001, &[(1001, 2, "ThanhLong"), (1002, 3, "KiemKhach")]);
        assert!(session.feed_network_frame(&pkt));
        let local_key = session.sim.world.local_player.expect("local player");
        let mut nearby = session.sim.world.get(local_key).unwrap().clone();
        nearby.dw_id = 2002;
        nearby.kind = NpcKind::Player;
        nearby.name = "NearbyHero".to_string();
        session.sim.world.spawn_entity(nearby).unwrap();
        // Seed pending apply (sub 7) + kick/leave notice (sub 4) so prompt and last_notice render.
        assert!(session.feed_network_frame(&scr09_12_party_frame(
            7,
            &scr09_12_id_name_payload(4004, "Applicant")
        )));
        let _ = session.drain_outbound_packets();
    }
    now_ms += 10;
    let p_res = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::KeyP,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(p_res.opened, Some(LEGACY_PARTY_PANEL_HASH));
    now_ms += 16;
    host.tick(now_ms);
    {
        let party = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .expect("legacy Party Manage 0xff78f807");
        for list_name in ["ListMember", "ListNearby"] {
            let id = party.tree.find(list_name).expect(list_name);
            assert_eq!(
                party.tree.widget(id).unwrap().class,
                WndClass::WndList,
                "{list_name} must be overridden to WndList"
            );
        }
        let party_draw = build_draw_list_at(&party.tree, now_ms);
        for btn_name in [
            "BtnInvite",
            "BtnKick",
            "BtnAppoint",
            "BtnDismiss",
            "BtnRefresh",
        ] {
            let btn_id = party.tree.find(btn_name).expect(btn_name);
            let quad = party_draw
                .quads()
                .find(|q| q.widget == btn_id && q.key != SpriteKey::SOLID)
                .unwrap_or_else(|| panic!("{btn_name} must emit a sprite quad in Leader state"));
            assert_eq!(
                quad.key.frame, 0,
                "idle {btn_name} must render in frame 0 (Up=0), got {:?}",
                quad.key
            );
        }
        for header_name in [
            "TxtTeamMemberListLabel",
            "TxtNearbyPlayerListLabel",
            "TxtLootType",
        ] {
            let hdr_id = party.tree.find(header_name).expect(header_name);
            assert_eq!(
                party.tree.widget(hdr_id).unwrap().class,
                WndClass::WndText,
                "{header_name} must be promoted to WndText"
            );
            assert!(
                party_draw
                    .texts()
                    .any(|t| t.widget == hdr_id && !t.text.is_empty()),
                "{header_name} must emit a non-empty text command"
            );
        }
        let nearby_rect = party
            .tree
            .widget(party.tree.find("ListNearby").unwrap())
            .unwrap()
            .absolute;
        let draw = host.draw_list(now_ms, &metrics);
        let apply_cmd = draw
            .texts()
            .find(|t| t.text.as_ref() == "APPLY: Applicant")
            .expect("legacy Party Manage must render APPLY prompt");
        assert!(
            apply_cmd.rect.intersect(&nearby_rect).is_empty(),
            "APPLY prompt ({:?}) must not overlap ListNearby ({nearby_rect:?})",
            apply_cmd.rect
        );
        assert!(draw.texts().any(|t| t.text.as_ref() == "ACCEPT"));
        assert!(draw.texts().any(|t| t.text.as_ref() == "DECLINE"));
        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 4,
            "legacy Party Manage must emit non-SOLID .spr quads"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy Party Manage missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("17_party_manage.png"),
            );
            assert_eq!(
                missing, 0,
                "17_party_manage.png had {missing} missing quads"
            );
        }
    }
    while c2s_rx.try_recv().is_ok() {}
    // Accept pending apply -> C2sTeamCmd(ReplyApply, 4004, 1)
    click_draw_text(&mut host, "ACCEPT", &mut now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::Team(cmd) if cmd.sub_cmd == TeamSubCmd::ReplyApply && cmd.param1 == 4004 && cmd.param2 == 1
        ))
        .is_some(),
        "ACCEPT on legacy Party Manage must emit ReplyApply(4004, 1)"
    );
    // Select nearby row -> click BtnInvite -> C2sTeamCmd(InviteJoin, 2002, 0)
    click_draw_text(&mut host, "NearbyHero", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_PARTY_PANEL_HASH,
        "BtnInvite",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::Team(cmd) if cmd.sub_cmd == TeamSubCmd::InviteJoin && cmd.param1 == 2002
        ))
        .is_some(),
        "Clicking NearbyHero + BtnInvite must emit InviteJoin(2002)"
    );
    // Select member row -> click BtnKick -> C2sTeamCmd(KickMember, 1002, 0)
    click_draw_text(&mut host, "KiemKhach", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_PARTY_PANEL_HASH,
        "BtnKick",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::Team(cmd) if cmd.sub_cmd == TeamSubCmd::KickMember && cmd.param1 == 1002
        ))
        .is_some(),
        "Clicking KiemKhach + BtnKick must emit KickMember(1002)"
    );
    // Transition to Closed and test incoming Invite Decline + last_notice.
    {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&scr09_12_party_frame(3, &[])));
        assert!(session.feed_network_frame(&scr09_12_party_frame(
            4,
            &scr09_12_invite_payload(3003, "Inviter")
        )));
        let _ = session.drain_outbound_packets();
    }
    now_ms += 16;
    host.tick(now_ms);
    {
        let party = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .expect("legacy Party Manage 0xff78f807");
        let party_draw = build_draw_list_at(&party.tree, now_ms);
        for btn_name in ["BtnBuildTeam", "BtnApplyJoin"] {
            let btn_id = party.tree.find(btn_name).expect(btn_name);
            let quad = party_draw
                .quads()
                .find(|q| q.widget == btn_id && q.key != SpriteKey::SOLID)
                .unwrap_or_else(|| panic!("{btn_name} must emit a sprite quad in Closed state"));
            assert_eq!(
                quad.key.frame, 0,
                "idle {btn_name} must render in frame 0 (Up=0), got {:?}",
                quad.key
            );
        }
        let dl = host.draw_list(now_ms, &metrics);
        assert!(dl.texts().any(|t| t.text.as_ref() == "INVITE: Inviter"));
        assert!(
            dl.texts()
                .any(|t| t.text.as_ref() == "Inviter invited you to join a party."),
            "legacy Party Manage must draw view.last_notice"
        );
    }
    click_draw_text(&mut host, "DECLINE", &mut now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::Team(cmd) if cmd.sub_cmd == TeamSubCmd::ReplyInvite && cmd.param1 == 3003 && cmd.param2 == 0
        ))
        .is_some(),
        "DECLINE on legacy Party Manage must emit ReplyInvite(3003, 0)"
    );
    now_ms += 10;
    let esc_party = host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(esc_party.closed, Some(LEGACY_PARTY_PANEL_HASH));

    // Re-seed 2-member party roster so we can verify Party HUD is hidden behind Guild.
    {
        let pkt = scr09_12_party_snapshot(1001, &[(1001, 2, "ThanhLong"), (1002, 3, "KiemKhach")]);
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    now_ms += 16;
    host.tick(now_ms);

    // 4a. SCR-12 Guild NotInGuild gating: member-only buttons emit 0 packets; Tab1/BtnRefresh works.
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "Clicking BtnBangPai must open legacy Guild 0xf428b83a"
    );
    {
        let hud = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .unwrap();
        assert!(
            hud.tree
                .widget(hud.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "Party HUD 0x0fd376e4 must be hidden while Guild 0xf428b83a is open"
        );
        let guild_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .expect("legacy Guild 0xf428b83a");
        let guild_draw = build_draw_list_at(&guild_screen.tree, now_ms);
        let main_title_id = guild_screen.tree.find("MainTitle").expect("MainTitle");
        assert!(
            guild_draw
                .texts()
                .any(|t| t.widget == main_title_id && !t.text.is_empty()),
            "MainTitle must emit a non-empty text command in NotInGuild"
        );
        for placeholder in [
            "Tab0/TxtTongMemberObj_1",
            "Tab0/TxtTongMemberObj_2",
            "Tab1/TextGXD",
            "Tab1/BtnUpdateTitleName",
        ] {
            let ph_id = guild_screen
                .tree
                .find(placeholder)
                .unwrap_or_else(|| panic!("{placeholder} missing on 0xf428b83a"));
            assert!(
                guild_screen
                    .tree
                    .widget(ph_id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "{placeholder} must have WidgetFlags::HIDDEN"
            );
        }
        for forbidden in ["Chờ xử lý 1", "Chờ xử lý 2", "Độ cống hiến cá nhân:"]
        {
            assert!(
                !guild_draw.texts().any(|t| t.text.contains(forbidden)),
                "Guild Tab0 must hide static placeholder {forbidden:?}"
            );
        }
    }
    while c2s_rx.try_recv().is_ok() {}
    for btn in ["Tab0/BtnTongKick", "Tab0/BtnUpdateMsg", "Tab0/BtnTongExit"] {
        click_widget(
            &mut host,
            LEGACY_GUILD_PANEL_HASH,
            btn,
            &mut now_ms,
            &metrics,
        );
    }
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        c2s_rx.try_recv().is_err(),
        "NotInGuild must block Tab0 member actions"
    );
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_1",
        &mut now_ms,
        &metrics,
    );
    {
        let guild_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .expect("legacy Guild 0xf428b83a");
        let guild_draw = build_draw_list_at(&guild_screen.tree, now_ms);
        let level_title_id = guild_screen
            .tree
            .find("Tab1/txtTongLevelTitle")
            .expect("Tab1/txtTongLevelTitle");
        assert!(
            guild_draw
                .texts()
                .any(|t| t.widget == level_title_id && !t.text.is_empty()),
            "Tab1/txtTongLevelTitle must emit a non-empty text command on Tab 1"
        );
        for forbidden in ["Chờ xử lý 1", "Chờ xử lý 2", "Độ cống hiến cá nhân:"]
        {
            assert!(
                !guild_draw.texts().any(|t| t.text.contains(forbidden)),
                "Guild Tab1 must hide static placeholder {forbidden:?}"
            );
        }
    }
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab1/BtnRefresh",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::RefreshBaseInfo)
        ))
        .is_some(),
        "Tab1/BtnRefresh must still emit RefreshBaseInfo in NotInGuild"
    );
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );

    // 4b. SCR-12 Guild MemberSummary: edits, backdrops, telemetry, tab-isolated clicks, Kick/Notice/Rule submit
    {
        let session = host.world_session_mut().unwrap();
        let pkt = scr09_12_guild_sync(1001, 1, 0x1234_5678, 1, "ThienDiaHoi", "BangChu");
        assert!(session.feed_network_frame(&pkt));
        let base = scr09_12_guild_base_info("ThienDiaHoi", "BangChu", 42);
        assert!(session.feed_network_frame(&base));
        assert!(session.feed_network_frame(&scr09_12_guild_0x62(0x2a, &5u32.to_le_bytes())));
        assert!(session.feed_network_frame(&scr09_12_guild_0x62(0x2e, &42u32.to_le_bytes())));
        assert!(session.feed_network_frame(&scr09_12_guild_0x62(0x31, &12345u32.to_le_bytes())));
        let _ = session.drain_outbound_packets();
    }
    click_widget(
        &mut host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    host.tick(now_ms);
    {
        let guild_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .expect("legacy Guild 0xf428b83a");
        let kick_id = guild_screen.tree.find("Tab0/InputKickTarget").unwrap();
        let notice_id = guild_screen.tree.find("Tab0/MsgBox").unwrap();
        let rule_id = guild_screen.tree.find("Tab2/MsgBox").unwrap();
        assert_eq!(guild_screen.edit_value(notice_id), "");
        assert_eq!(guild_screen.edit_value(rule_id), "");

        let kick_rect = guild_screen.tree.widget(kick_id).unwrap().absolute;
        let remove_rect = guild_screen
            .tree
            .widget(guild_screen.tree.find("Tab0/BtnTongMemberRemove").unwrap())
            .unwrap()
            .absolute;
        let count_title_rect = guild_screen
            .tree
            .widget(guild_screen.tree.find("Tab0/TongMemberCountTitle").unwrap())
            .unwrap()
            .absolute;
        assert!(
            kick_rect.intersect(&remove_rect).is_empty()
                && kick_rect.intersect(&count_title_rect).is_empty(),
            "Tab0/InputKickTarget ({kick_rect:?}) must not overlap BtnTongMemberRemove ({remove_rect:?}) or TongMemberCountTitle ({count_title_rect:?})"
        );
        let agent_id = guild_screen.tree.find("Tab0/BtnTongAgent").unwrap();
        assert!(
            !guild_screen
                .tree
                .widget(agent_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::DISABLED),
            "Tab0/BtnTongAgent must be enabled"
        );
        let main_title_id = guild_screen.tree.find("MainTitle").expect("MainTitle");
        assert!(
            guild_screen
                .tree
                .widget(main_title_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "MainTitle must be hidden in MemberSummary so dynamic tong_name does not collide"
        );
        let guild_draw = build_draw_list_at(&guild_screen.tree, now_ms);
        for (idx, expected_frame) in [(0usize, 1u16), (1, 0), (2, 0), (3, 0)] {
            let tab_btn_name = format!("BtnTongMainPad_{idx}");
            let tab_btn_id = guild_screen
                .tree
                .find(&tab_btn_name)
                .unwrap_or_else(|| panic!("{tab_btn_name} missing"));
            let quad = guild_draw
                .quads()
                .find(|q| q.widget == tab_btn_id && q.key != SpriteKey::SOLID)
                .unwrap_or_else(|| panic!("{tab_btn_name} must emit a sprite quad"));
            assert_eq!(
                quad.key.frame, expected_frame,
                "{tab_btn_name} must render in frame {expected_frame}, got {:?}",
                quad.key
            );
        }
        for forbidden in ["Chờ xử lý 1", "Chờ xử lý 2", "Độ cống hiến cá nhân:"]
        {
            assert!(
                !guild_draw.texts().any(|t| t.text.contains(forbidden)),
                "Guild MemberSummary must hide static placeholder {forbidden:?}"
            );
        }

        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            draw.texts().any(|t| t.text.as_ref() == "42"),
            "Tab0/TxtTongMemberCount must display live population 42"
        );
        assert!(
            !draw.texts().any(|t| t.text.as_ref() == "999/999"),
            "Static 999/999 placeholder must be cleared"
        );
        // Edit backdrops must appear AFTER Tab0/Main sprite (0xaadd2e61), scoped to Guild rects.
        let notice_rect = guild_screen.tree.widget(notice_id).unwrap().absolute;
        let tab0_main_pos = draw
            .items
            .iter()
            .position(|item| {
                matches!(
                    item,
                    jx2_ui::DrawItem::Quad(q) if q.key == SpriteKey::new(0xaadd_2e61, 0)
                )
            })
            .expect("Tab0/Main sprite quad 0xaadd2e61");
        let notice_bg_pos = draw
            .items
            .iter()
            .enumerate()
            .skip(tab0_main_pos + 1)
            .find_map(|(idx, item)| {
                matches!(
                    item,
                    jx2_ui::DrawItem::Quad(q)
                        if q.key == SpriteKey::SOLID && q.dst == notice_rect
                )
                .then_some(idx)
            })
            .expect("Tab0/MsgBox backdrop quad after Tab0/Main");
        assert!(
            notice_bg_pos > tab0_main_pos,
            "Tab0/MsgBox backdrop ({notice_bg_pos}) must render after Tab0/Main ({tab0_main_pos})"
        );
        if let Some(notice_text_pos) = draw
            .items
            .iter()
            .enumerate()
            .skip(tab0_main_pos + 1)
            .find_map(|(idx, item)| {
                matches!(
                    item,
                    jx2_ui::DrawItem::Text(t)
                        if t.widget == notice_id && !t.rect.intersect(&notice_rect).is_empty()
                )
                .then_some(idx)
            })
        {
            assert!(
                notice_bg_pos < notice_text_pos,
                "Tab0/MsgBox backdrop ({notice_bg_pos}) must render before notice text ({notice_text_pos})"
            );
        }

        let keys = host.collect_active_sprite_keys(&draw);
        assert!(
            keys.iter().filter(|&&k| k != SpriteKey::SOLID).count() >= 4,
            "legacy Guild must emit non-SOLID .spr quads"
        );
        for &k in &keys {
            if k != SpriteKey::SOLID {
                assert!(
                    source.borrow_mut().frame(k).is_some(),
                    "legacy Guild missing sprite {k:?}"
                );
            }
        }
        if let Some(context) = &gpu {
            let (_loaded, missing) = render_host_to_png(
                context,
                &host,
                &mut source,
                &fonts,
                &metrics,
                &out_dir.join("18_guild.png"),
            );
            assert_eq!(missing, 0, "18_guild.png had {missing} missing quads");
        }
    }
    while c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/BtnTongAgent",
        &mut now_ms,
        &metrics,
    );
    let appoint_title = "KUiTongAssignBox — Appoint Duty";
    assert!(host
        .draw_list(now_ms, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == appoint_title));
    assert!(c2s_rx.try_recv().is_err());
    click_draw_text(&mut host, "Close", &mut now_ms, &metrics);
    assert!(!host
        .draw_list(now_ms, &metrics)
        .texts()
        .any(|t| t.text.as_ref() == appoint_title));
    assert!(c2s_rx.try_recv().is_err());

    // Tab 0 Kick submit
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/InputKickTarget",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "BadMember", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/BtnTongKick",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::KickMember { member_name }) if member_name == "BadMember"
        ))
        .is_some(),
        "Tab0/BtnTongKick must emit KickMember(BadMember)"
    );

    // Tab 0 Notice submit
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/MsgBox",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "GuildNotice", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/BtnUpdateMsg",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::PostNotice { text }) if text == "GuildNotice"
        ))
        .is_some(),
        "Tab0/BtnUpdateMsg must emit PostNotice(GuildNotice)"
    );

    // Switch to Tab 1: verify Tab1/Main visible AND clicking Tab0/BtnTongKick coordinates does NOT hit hidden Tab 0 button.
    let tab0_kick_center = {
        let g = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .unwrap();
        g.tree
            .widget(g.tree.find("Tab0/BtnTongKick").unwrap())
            .unwrap()
            .absolute
            .center()
    };
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_1",
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    host.tick(now_ms);
    {
        let g = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_GUILD_PANEL_HASH)
            .unwrap();
        assert!(!g
            .tree
            .widget(g.tree.find("Tab1/Main").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(g
            .tree
            .widget(g.tree.find("Tab0/Main").unwrap())
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    while c2s_rx.try_recv().is_ok() {}
    let _ = click_point(
        &mut host,
        tab0_kick_center.x,
        tab0_kick_center.y,
        &mut now_ms,
        &metrics,
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        c2s_rx.try_recv().is_err(),
        "Clicking hidden Tab0/BtnTongKick coordinates while on Tab 1 must emit 0 packets"
    );

    // Switch to Tab 2: Rule submit
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnTongMainPad_2",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab2/MsgBox",
        &mut now_ms,
        &metrics,
    );
    type_ascii(&mut host, "GuildRule", &mut now_ms, &metrics);
    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab2/BtnUpdateMsg",
        &mut now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::UpdateRule { text }) if text == "GuildRule"
        ))
        .is_some(),
        "Tab2/BtnUpdateMsg must emit UpdateRule(GuildRule)"
    );

    click_widget(
        &mut host,
        LEGACY_GUILD_PANEL_HASH,
        "BtnClose",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "Guild BtnClose must close 0xf428b83a"
    );

    host.disconnect_active_sessions();
}
