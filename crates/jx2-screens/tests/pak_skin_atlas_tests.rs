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
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::bishop_session::RealmEntry;
use jx2_screens::host::{
    load_runtime_fonts, open_legacy_sprite_source as open_shared_legacy_sprite_source,
    startup_fonts, ScreenHost, WorldBootstrap,
};
use jx2_screens::login::{LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::options::{SettingsSink, LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH};
use jx2_screens::role_select::{LEGACY_CREATE_ROLE_HASH, LEGACY_ROLE_SELECT_HASH};
use jx2_ui::layout::WndClass;
use jx2_ui::render::{
    FontMetrics, PakSpriteSource, SpriteKey, SpriteSource, UiRenderer, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{LayoutLoader, RectI, ShellResult, UiError};
use jx2_vfs::{
    hash_virtual_path, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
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
        ((1024, 700), base, RectI::new(400, 115, 414, 276)),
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
    renderer.update_sprite_atlas(context.queue(), &atlas);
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

struct RecordingSettingsSink {
    mode: WindowMode,
    volume: u8,
    applied: Rc<RefCell<Vec<(WindowMode, u8)>>>,
}

impl SettingsSink for RecordingSettingsSink {
    fn window_mode(&self) -> WindowMode {
        self.mode
    }

    fn master_volume(&self) -> u8 {
        self.volume
    }

    fn apply_and_save(&mut self, mode: WindowMode, master_volume: u8) -> Result<(), String> {
        self.mode = mode;
        self.volume = master_volume;
        self.applied.borrow_mut().push((mode, master_volume));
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
            addr: bishop_addr_roles,
        },
        RealmEntry {
            id: "r2".into(),
            name: "TestRealm 2".into(),
            addr: bishop_addr_roles,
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
        assert_eq!(
            role_screen.tree.roots().len(),
            1,
            "0xfb1b47c4 must have SelRole as single root"
        );
        let sel_role = role_screen.tree.find("SelRole").unwrap();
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
            addr: bishop_addr_empty,
        }],
        None,
        source.clone(),
    )
    .expect("create login host");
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
    let applied_settings: Rc<RefCell<Vec<(WindowMode, u8)>>> = Rc::new(RefCell::new(Vec::new()));
    host_roles.set_settings_sink(Box::new(RecordingSettingsSink {
        mode: WindowMode::Windowed,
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
        assert!(trust_w.flags.contains(WidgetFlags::DISABLED));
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
        for disabled_name in [
            "BtnHideNearPlayer",
            "BtnAllowExchange",
            "BtnLightSwitch",
            "BtnShowOutfits",
            "BtnShowEnhance",
            "BtnResolution",
            "BtnDefaultMode",
            "BtnGameHelp",
            "BtnPopMenu",
            "BtnHelp",
        ] {
            let id = opt_screen.tree.find(disabled_name).expect(disabled_name);
            assert!(
                opt_screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::DISABLED),
                "U-10 toggle {disabled_name} must be disabled"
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
        vec![(WindowMode::Borderless, 80)],
        "BtnOk must apply and save (Borderless, 80)"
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
