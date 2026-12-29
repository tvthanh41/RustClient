use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_net::build_account_begin;
use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS,
    BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_ROLE_ENTRY_SIZE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE,
};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::bishop_session::{RealmEntry, ServerEndpoint};
use jx2_screens::connect_info::LEGACY_CONNECT_INFO_HASH;
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_REALM_SELECT_HASH};
use jx2_screens::options::{LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH};
use jx2_screens::role_preview::{
    RolePreviewRenderer, RolePreviewTarget, LEGACY_CAMERA_LOOK_AT_Y, PREVIEW_FEET_FRAC_FROM_TOP,
    PREVIEW_ORTHO_WORLD_HEIGHT, PREVIEW_ORTHO_WORLD_WIDTH,
};
use jx2_screens::role_select::{LEGACY_CREATE_ROLE_HASH, LEGACY_ROLE_SELECT_HASH};
use jx2_ui::render::{FontMetrics, PakSpriteSource};
use jx2_ui::ShellResult;
use jx2_vfs::{
    FindFileMode, PakArchive, VirtualFileSystem, FLAG_TYPE_NONE, MAGIC_PACK, PAK_HEADER_SIZE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[derive(Clone, Copy)]
struct OrthoCase {
    size: (u32, u32),
    expected_left: f32,
    expected_top: f32,
    expected_scale: f32,
}

const SEL_PLAYER_CASES: [OrthoCase; 5] = [
    OrthoCase {
        size: (800, 600),
        expected_left: 365.0,
        expected_top: 240.0,
        expected_scale: 1.8,
    },
    OrthoCase {
        size: (1024, 768),
        expected_left: 500.0,
        expected_top: 270.0,
        expected_scale: 2.5,
    },
    OrthoCase {
        size: (1280, 800),
        expected_left: 650.0,
        expected_top: 270.0,
        expected_scale: 2.5,
    },
    OrthoCase {
        size: (1280, 720),
        expected_left: 584.0,
        expected_top: 288.0,
        expected_scale: 2.16,
    },
    OrthoCase {
        size: (1920, 1080),
        expected_left: 1000.0,
        expected_top: 350.0,
        expected_scale: 3.0,
    },
];

const NEW_PLAYER_CASES: [OrthoCase; 5] = [
    OrthoCase {
        size: (800, 600),
        expected_left: 365.0,
        expected_top: 240.0,
        expected_scale: 1.8,
    },
    OrthoCase {
        size: (1024, 768),
        expected_left: 480.0,
        expected_top: 270.0,
        expected_scale: 2.5,
    },
    OrthoCase {
        size: (1280, 800),
        expected_left: 650.0,
        expected_top: 270.0,
        expected_scale: 2.5,
    },
    OrthoCase {
        size: (1280, 720),
        expected_left: 584.0,
        expected_top: 288.0,
        expected_scale: 2.16,
    },
    OrthoCase {
        size: (1920, 1080),
        expected_left: 1000.0,
        expected_top: 300.0,
        expected_scale: 3.5,
    },
];

fn create_rgba8_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("role_preview_ortho_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn readback_rgba8(
    ctx: &GraphicsContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let bytes_per_pixel = 4u32;
    let unpadded_row = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_row = unpadded_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("role_preview_ortho_readback"),
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("role_preview_ortho_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(Some(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    rx.recv()
        .expect("readback channel")
        .expect("map readback buffer");

    let mapped = slice.get_mapped_range().expect("map readback slice");
    let mut pixels = Vec::with_capacity((unpadded_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_row as usize;
        pixels.extend_from_slice(&mapped[start..start + unpadded_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    pixels
}

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut pkt = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    pkt[0] = BISHOP_OPCODE_LOGIN;
    pkt[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    pkt[3..7].copy_from_slice(&result_code.to_le_bytes());
    let bytes = account.as_bytes();
    let len = bytes.len().min(32);
    pkt[7..7 + len].copy_from_slice(&bytes[..len]);
    pkt[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
    pkt[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
    pkt
}

fn build_role_list_packet(roles: &[(&str, u8)]) -> Vec<u8> {
    let mut pkt = vec![0u8; BISHOP_ROLE_LIST_HEADER_SIZE + roles.len() * BISHOP_ROLE_ENTRY_SIZE];
    pkt[0] = BISHOP_OPCODE_ROLE_LIST;
    pkt[10] = roles.len() as u8;
    for (i, &(name, body_type)) in roles.iter().enumerate() {
        let base = BISHOP_ROLE_LIST_HEADER_SIZE + i * BISHOP_ROLE_ENTRY_SIZE;
        let bytes = name.as_bytes();
        let len = bytes.len().min(BISHOP_ROLE_NAME_SIZE - 1);
        pkt[base..base + len].copy_from_slice(&bytes[..len]);
        pkt[base + 0x20] = body_type;
        pkt[base + 0x21] = 10;
    }
    pkt
}

async fn send_bishop_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn read_login_request(stream: &mut TcpStream) -> BishopLoginRequest {
    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            return BishopLoginRequest::decode(&frame.payload).expect("valid login request");
        }
        let n = stream.read(&mut buf).await.expect("read login");
        assert!(n > 0, "unexpected EOF before login request");
        framer.feed(&buf[..n]);
    }
}

fn spawn_mock_bishop_with_roles(roles: Vec<(&'static str, u8)>) -> (Runtime, SocketAddr) {
    let rt = Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind mock bishop");
    let addr = listener.local_addr().expect("bishop local addr");
    rt.spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        if send_bishop_handshake(&mut stream).await.is_err() {
            return;
        }
        let _req = read_login_request(&mut stream).await;
        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        let verify_frame =
            encode_frame(FramerMode::Standard4, None, &verify).expect("encode verify");
        let _ = stream.write_all(&verify_frame).await;
        let role_pkt = build_role_list_packet(&roles);
        let role_frame =
            encode_frame(FramerMode::Standard4, None, &role_pkt).expect("encode role list");
        let _ = stream.write_all(&role_frame).await;
        let _ = stream.flush().await;
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    (rt, addr)
}

fn widget_center(host: &ScreenHost, screen_hash: u32, widget_name: &str) -> (f64, f64) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .unwrap_or_else(|| panic!("screen {screen_hash:#x} not open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} missing on {screen_hash:#x}"));
    let rect = screen
        .tree
        .widget(id)
        .unwrap_or_else(|| panic!("widget {widget_name} node missing"))
        .absolute;
    (
        rect.x as f64 + (rect.width.max(2) as f64) * 0.5,
        rect.y as f64 + (rect.height.max(2) as f64) * 0.5,
    )
}

fn click_widget(
    host: &mut ScreenHost,
    screen_hash: u32,
    widget_name: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics<'_>,
) -> ShellResult {
    let (x, y) = widget_center(host, screen_hash, widget_name);
    *now_ms = now_ms.saturating_add(16);
    let device_id = DeviceId::dummy();
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        *now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    );
    *now_ms = now_ms.saturating_add(16);
    host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        *now_ms,
        metrics,
    )
}

fn type_ascii(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    for ch in text.chars() {
        *now_ms = now_ms.saturating_add(16);
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let key = match ch {
            'a' => PhysicalKey::Code(WinitKeyCode::KeyA),
            'e' => PhysicalKey::Code(WinitKeyCode::KeyE),
            'p' => PhysicalKey::Code(WinitKeyCode::KeyP),
            'r' => PhysicalKey::Code(WinitKeyCode::KeyR),
            's' => PhysicalKey::Code(WinitKeyCode::KeyS),
            't' => PhysicalKey::Code(WinitKeyCode::KeyT),
            'w' => PhysicalKey::Code(WinitKeyCode::KeyW),
            '1' => PhysicalKey::Code(WinitKeyCode::Digit1),
            _ => PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
        };
        let _ = host.handle_keyboard_input(
            key,
            ElementState::Pressed,
            false,
            Some(s),
            *now_ms,
            metrics,
        );
        let _ =
            host.handle_keyboard_input(key, ElementState::Released, false, None, *now_ms, metrics);
    }
}

fn wait_for_screen(host: &mut ScreenHost, hash: u32, now_ms: &mut u32) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !host.shell().screens().iter().any(|s| s.hash == hash) {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for screen {hash:#x}"
        );
        *now_ms = now_ms.saturating_add(16);
        host.tick(*now_ms);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn login_to_role_select(host: &mut ScreenHost, now_ms: &mut u32, metrics: &FontMetrics<'_>) {
    click_widget(host, LEGACY_REALM_SELECT_HASH, "Login", now_ms, metrics);
    click_widget(host, LEGACY_LOGIN_HASH, "Account", now_ms, metrics);
    type_ascii(host, "tester", now_ms, metrics);
    click_widget(host, LEGACY_LOGIN_HASH, "Password", now_ms, metrics);
    type_ascii(host, "pw1", now_ms, metrics);
    click_widget(host, LEGACY_LOGIN_HASH, "Login", now_ms, metrics);
    wait_for_screen(host, LEGACY_ROLE_SELECT_HASH, now_ms);
}

fn opaque_vertical_bbox(pixels: &[u8], width: u32, height: u32) -> (u32, u32, usize) {
    let mut min_y = u32::MAX;
    let mut max_y = 0u32;
    let mut count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            if pixels[idx + 3] > 0 {
                count += 1;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (min_y, max_y, count)
}

struct PreviewHarness<'a> {
    ctx: &'a GraphicsContext,
    renderer: &'a mut RolePreviewRenderer,
    vfs: &'a VirtualFileSystem,
}

fn assert_preview_feet_and_head_bounds(
    harness: &mut PreviewHarness<'_>,
    host: &ScreenHost,
    case: OrthoCase,
    expected_body_type: u8,
    label: &str,
) {
    let (w, h) = case.size;
    let (state, _, viewport_rect) = host
        .role_preview_inputs()
        .unwrap_or_else(|| panic!("{label}: role_preview_inputs must be Some"));
    match &state.target {
        Some(RolePreviewTarget::RoleSelect { body_type, .. })
        | Some(RolePreviewTarget::CreateRole { body_type }) => {
            assert_eq!(
                *body_type, expected_body_type,
                "{label}: unexpected body_type"
            );
        }
        None => panic!("{label}: preview target must be Some"),
        other => panic!("{label}: unexpected preview target {other:?}"),
    }

    let expected_box_w = PREVIEW_ORTHO_WORLD_WIDTH * case.expected_scale;
    let expected_box_h = PREVIEW_ORTHO_WORLD_HEIGHT * case.expected_scale;
    assert!(
        (viewport_rect[2] - expected_box_w).abs() < 1e-3
            && (viewport_rect[3] - expected_box_h).abs() < 1e-3,
        "{label}: expected viewport size [{expected_box_w}, {expected_box_h}], got [{}, {}]",
        viewport_rect[2],
        viewport_rect[3]
    );
    let legacy_feet_y = h as f32 - (case.expected_top - LEGACY_CAMERA_LOOK_AT_Y);
    let anchored_feet_y = viewport_rect[1] + viewport_rect[3] * PREVIEW_FEET_FRAC_FROM_TOP;
    assert!(
        (anchored_feet_y - legacy_feet_y).abs() < 1e-3,
        "{label}: expected anchored feet_y={legacy_feet_y:.1}, got {anchored_feet_y:.1}"
    );

    let (tex, view) = create_rgba8_target(harness.ctx, w, h);
    harness.renderer.render_to_view(
        harness.ctx.device(),
        harness.ctx.queue(),
        &view,
        (w, h),
        viewport_rect,
        Some(wgpu::Color::TRANSPARENT),
        harness.vfs,
        state,
    );

    let pixels = readback_rgba8(harness.ctx, &tex, w, h);
    let (min_y, max_y, count) = opaque_vertical_bbox(&pixels, w, h);
    assert!(
        count > 500,
        "{label}: expected > 500 opaque preview pixels, got {count}"
    );
    assert!(
        min_y > 50,
        "{label}: top-most opaque pixel y={min_y} <= 50 (head clipped)"
    );

    let feet_delta = (max_y as f32 - legacy_feet_y).abs();
    assert!(
        feet_delta <= 15.0,
        "{label}: bottom-most opaque pixel y={max_y} differs from legacy feet_y={legacy_feet_y:.1} by {feet_delta:.1} px (> 15 px)"
    );
}

#[test]
fn real_pak_ortho_preview_pixel_bbox_across_resolutions() {
    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
    if !client_path.exists() {
        return;
    }

    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let Some(source) = open_legacy_sprite_source(&data_dir).expect("open legacy sprite source")
    else {
        return;
    };
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "shiina.pak",
        "settings.pak",
        "image.pak",
        "update.pak",
        "resource.pak",
    ] {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }
    let vfs = Arc::new(vfs);

    let (_rt, bishop_addr) =
        spawn_mock_bishop_with_roles(vec![("HeroNormal", 0), ("HeroStrong", 1)]);
    let mut host = ScreenHost::with_login_and_paks(
        (1024, 768),
        vec![RealmEntry {
            id: "r1".into(),
            name: "RealRealm".into(),
            addr: ServerEndpoint::from(bishop_addr),
        }],
        None,
        Rc::clone(&source),
    )
    .expect("create real login host");
    host.set_world_vfs(Arc::clone(&vfs));

    let fonts = startup_fonts().expect("startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut now_ms = 0u32;
    login_to_role_select(&mut host, &mut now_ms, &metrics);

    let ctx = GraphicsContext::new_headless(800, 600, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let mut renderer = RolePreviewRenderer::new(
        ctx.device(),
        ctx.queue(),
        wgpu::TextureFormat::Rgba8Unorm,
        (800, 600),
        &vfs,
    );

    let mut harness = PreviewHarness {
        ctx: &ctx,
        renderer: &mut renderer,
        vfs: &vfs,
    };

    // 1. KUiSelPlayer (0xfb1b47c4) across all 5 resolutions for ManNormal (0) & ManStrong (1).
    for &case in &SEL_PLAYER_CASES {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics,
        );
        click_widget(
            &mut host,
            LEGACY_ROLE_SELECT_HASH,
            "Player0",
            &mut now_ms,
            &metrics,
        );
        assert_preview_feet_and_head_bounds(
            &mut harness,
            &host,
            case,
            0,
            &format!("KUiSelPlayer ManNormal {w}x{h}"),
        );

        click_widget(
            &mut host,
            LEGACY_ROLE_SELECT_HASH,
            "Player1",
            &mut now_ms,
            &metrics,
        );
        assert_preview_feet_and_head_bounds(
            &mut harness,
            &host,
            case,
            1,
            &format!("KUiSelPlayer ManStrong {w}x{h}"),
        );
    }

    // 2. KUiNewPlayer (0xa88348cf) across all 5 resolutions for ManNormal (0) & ManStrong (1).
    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "New",
        &mut now_ms,
        &metrics,
    );
    wait_for_screen(&mut host, LEGACY_CREATE_ROLE_HASH, &mut now_ms);

    for &case in &NEW_PLAYER_CASES {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics,
        );
        click_widget(
            &mut host,
            LEGACY_CREATE_ROLE_HASH,
            "ManNormal",
            &mut now_ms,
            &metrics,
        );
        assert_preview_feet_and_head_bounds(
            &mut harness,
            &host,
            case,
            0,
            &format!("KUiNewPlayer ManNormal {w}x{h}"),
        );

        click_widget(
            &mut host,
            LEGACY_CREATE_ROLE_HASH,
            "ManStrong",
            &mut now_ms,
            &metrics,
        );
        assert_preview_feet_and_head_bounds(
            &mut harness,
            &host,
            case,
            1,
            &format!("KUiNewPlayer ManStrong {w}x{h}"),
        );
    }
}

fn build_synthetic_pak_by_hash(mut records: Vec<(u32, Vec<u8>)>) -> PakArchive {
    records.sort_by_key(|(id, _)| *id);
    let mut entries = Vec::with_capacity(records.len());
    let mut data_section = Vec::new();
    for (hash, payload) in records {
        let offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
        let len = payload.len() as u32;
        entries.push((hash, offset, len));
        data_section.extend_from_slice(&payload);
    }

    let index_offset = (PAK_HEADER_SIZE + data_section.len()) as u32;
    let mut pak = Vec::with_capacity(index_offset as usize + entries.len() * 16);
    pak.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    pak.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    pak.extend_from_slice(&index_offset.to_le_bytes());
    pak.extend_from_slice(&(PAK_HEADER_SIZE as u32).to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(&[0u8; 12]);
    pak.extend_from_slice(&data_section);
    for (hash, offset, len) in entries {
        pak.extend_from_slice(&hash.to_le_bytes());
        pak.extend_from_slice(&offset.to_le_bytes());
        pak.extend_from_slice(&len.to_le_bytes());
        pak.extend_from_slice(&(len | FLAG_TYPE_NONE).to_le_bytes());
    }
    PakArchive::from_bytes(pak).expect("synthetic PAK by hash must parse")
}

fn build_synthetic_login_host(
    sel_model_pos: &str,
    new_model_pos: &str,
) -> (Runtime, ScreenHost, FontMetrics<'static>) {
    let login_bg_ini = "[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
         [Login5]\n._WndType=WndImage\n._Parent=Main\nLeft=0\nTop=0\nWidth=800\nHeight=600\n";
    let realm_ini = "[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
         [Login]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=24\n";
    let login_ini = "[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
         [Account]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n\
         [Password]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=36\nWidth=100\nHeight=20\nPassword=1\n\
         [Login]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=64\nWidth=60\nHeight=24\n";
    let role_select_ini = format!(
        "[SelRole]\nLeft=0\nTop=166\nWidth=800\nHeight=434\n\
         [Player0]\nLeft=10\nTop=10\nWidth=80\nHeight=24\n\
         [New]\nLeft=10\nTop=44\nWidth=60\nHeight=24\n\
         {sel_model_pos}"
    );
    let create_role_ini = format!(
        "[NewPlayer]\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
         [ManNormal]\nLeft=10\nTop=10\nWidth=60\nHeight=24\n\
         {new_model_pos}"
    );
    let connect_info_ini = "[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
         [MsgLine]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=10\nWidth=120\nHeight=20\n\
         [ConfirmBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=40\nWidth=40\nHeight=20\n\
         [CancelBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=60\nTop=40\nWidth=40\nHeight=20\n";
    let minimal_ini = "[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=100\nHeight=100\n";

    let pak = build_synthetic_pak_by_hash(vec![
        (LEGACY_LOGIN_BG_HASH, login_bg_ini.as_bytes().to_vec()),
        (LEGACY_REALM_SELECT_HASH, realm_ini.as_bytes().to_vec()),
        (LEGACY_LOGIN_HASH, login_ini.as_bytes().to_vec()),
        (LEGACY_ROLE_SELECT_HASH, role_select_ini.into_bytes()),
        (LEGACY_CREATE_ROLE_HASH, create_role_ini.into_bytes()),
        (
            LEGACY_CONNECT_INFO_HASH,
            connect_info_ini.as_bytes().to_vec(),
        ),
        (LEGACY_SYSTEM_MENU_HASH, minimal_ini.as_bytes().to_vec()),
        (LEGACY_OPTIONS_HASH, minimal_ini.as_bytes().to_vec()),
    ]);
    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(vec![(
        "synthetic_ortho.pak",
        pak,
    )])));
    let (rt, bishop_addr) = spawn_mock_bishop_with_roles(vec![("HeroA", 0)]);
    let mut host = ScreenHost::with_login_and_paks(
        (800, 600),
        vec![RealmEntry {
            id: "r1".into(),
            name: "SynthRealm".into(),
            addr: ServerEndpoint::from(bishop_addr),
        }],
        None,
        source,
    )
    .expect("create synthetic login host");
    let vfs = Arc::new(VirtualFileSystem::new(
        std::env::temp_dir(),
        FindFileMode::DiskFirst,
    ));
    host.set_world_vfs(vfs);
    let fonts = Box::leak(Box::new(startup_fonts().expect("startup fonts")));
    let metrics = FontMetrics::new(fonts);
    (rt, host, metrics)
}

fn assert_viewport_rect_matches(viewport_rect: [f32; 4], case: OrthoCase, label: &str) {
    let (_, h) = case.size;
    let box_w = PREVIEW_ORTHO_WORLD_WIDTH * case.expected_scale;
    let box_h = PREVIEW_ORTHO_WORLD_HEIGHT * case.expected_scale;
    let feet_y = h as f32 - (case.expected_top - LEGACY_CAMERA_LOOK_AT_Y);
    let expected = [
        case.expected_left - box_w * 0.5,
        feet_y - box_h * PREVIEW_FEET_FRAC_FROM_TOP,
        box_w,
        box_h,
    ];
    assert!(
        viewport_rect
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| (a - b).abs() < 1e-3),
        "{label}: expected viewport_rect={expected:?}, got {viewport_rect:?}"
    );
}

#[test]
fn synthetic_model_pos_variants_and_scale_selection() {
    let sel_model_pos = "\
        [ModelPos]\nLeft=365\nTop=240\nScale=1.8\nAutoAglin=1\n\
        [ModelPos_01]\nLeft=500\nTop=270\nScale=2.5\n\
        [ModelPos_02]\nLeft=650\nTop=270\nScale=2.5\n\
        [ModelPos_03]\nLeft=1000\nTop=350\nScale=3\n";
    let new_model_pos = "\
        [ModelPos]\nLeft=365\nTop=240\nScale=1.8\nAutoAglin=1\n\
        [ModelPos_01]\nLeft=480\nTop=270\nScale=2.5\n\
        [ModelPos_02]\nLeft=650\nTop=270\nScale=2.5\n\
        [ModelPos_03]\nLeft=1000\nTop=300\nScale=3.5\n";

    let (_rt, mut host, metrics) = build_synthetic_login_host(sel_model_pos, new_model_pos);
    let mut now_ms = 0u32;
    login_to_role_select(&mut host, &mut now_ms, &metrics);

    for &case in &SEL_PLAYER_CASES {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics,
        );
        let (_, _, rect) = host
            .role_preview_inputs()
            .expect("KUiSelPlayer role_preview_inputs");
        assert_viewport_rect_matches(rect, case, &format!("synthetic KUiSelPlayer {w}x{h}"));
    }

    click_widget(
        &mut host,
        LEGACY_ROLE_SELECT_HASH,
        "New",
        &mut now_ms,
        &metrics,
    );
    wait_for_screen(&mut host, LEGACY_CREATE_ROLE_HASH, &mut now_ms);

    for &case in &NEW_PLAYER_CASES {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics,
        );
        let (_, _, rect) = host
            .role_preview_inputs()
            .expect("KUiNewPlayer role_preview_inputs");
        assert_viewport_rect_matches(rect, case, &format!("synthetic KUiNewPlayer {w}x{h}"));
    }
}

#[test]
fn synthetic_missing_model_pos_and_invalid_scale_fallbacks() {
    // 1. Missing [ModelPos] section uses legacy default (365, 240, 1.8) scaled by viewport.
    let (_rt_missing, mut host_missing, metrics_missing) = build_synthetic_login_host("", "");
    let mut now_ms = 0u32;
    login_to_role_select(&mut host_missing, &mut now_ms, &metrics_missing);

    for &(w, h) in &[(800, 600), (1024, 768), (1280, 720), (1920, 1080)] {
        now_ms = now_ms.saturating_add(16);
        let _ = host_missing.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics_missing,
        );
        let (_, _, rect) = host_missing
            .role_preview_inputs()
            .expect("missing ModelPos fallback must still provide role_preview_inputs");
        let case = OrthoCase {
            size: (w, h),
            expected_left: 365.0 * (w as f32 / 800.0),
            expected_top: 240.0 * (h as f32 / 600.0),
            expected_scale: 1.8 * (h as f32 / 600.0),
        };
        assert_viewport_rect_matches(rect, case, &format!("missing ModelPos {w}x{h}"));
    }

    // 2. Non-positive / non-finite Scale values fall back cleanly instead of producing invalid rects.
    let sel_invalid_variants = "\
        [ModelPos]\nLeft=365\nTop=240\nScale=2.0\nAutoAglin=1\n\
        [ModelPos_01]\nLeft=500\nTop=270\nScale=0\n\
        [ModelPos_02]\nLeft=650\nTop=270\nScale=-2.5\n\
        [ModelPos_03]\nLeft=1000\nTop=350\nScale=NaN\n";
    let new_invalid_base = "\
        [ModelPos]\nLeft=365\nTop=240\nScale=-1.0\nAutoAglin=1\n\
        [ModelPos_01]\nLeft=480\nTop=270\nScale=inf\n";

    let (_rt_bad, mut host_bad, metrics_bad) =
        build_synthetic_login_host(sel_invalid_variants, new_invalid_base);
    let mut now_ms = 0u32;
    login_to_role_select(&mut host_bad, &mut now_ms, &metrics_bad);

    for case in [
        OrthoCase {
            size: (1024, 768),
            expected_left: 500.0,
            expected_top: 270.0,
            expected_scale: 2.0 * (768.0 / 600.0),
        },
        OrthoCase {
            size: (1280, 800),
            expected_left: 650.0,
            expected_top: 270.0,
            expected_scale: 2.0 * (800.0 / 600.0),
        },
        OrthoCase {
            size: (1920, 1080),
            expected_left: 1000.0,
            expected_top: 350.0,
            expected_scale: 2.0 * (1080.0 / 600.0),
        },
    ] {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host_bad.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics_bad,
        );
        let (_, _, rect) = host_bad
            .role_preview_inputs()
            .expect("invalid variant scale fallback");
        assert_viewport_rect_matches(rect, case, &format!("invalid variant Scale {w}x{h}"));
    }

    click_widget(
        &mut host_bad,
        LEGACY_ROLE_SELECT_HASH,
        "New",
        &mut now_ms,
        &metrics_bad,
    );
    wait_for_screen(&mut host_bad, LEGACY_CREATE_ROLE_HASH, &mut now_ms);

    for case in [
        OrthoCase {
            size: (800, 600),
            expected_left: 365.0,
            expected_top: 240.0,
            expected_scale: 1.8,
        },
        OrthoCase {
            size: (1024, 768),
            expected_left: 480.0,
            expected_top: 270.0,
            expected_scale: 1.8 * (768.0 / 600.0),
        },
    ] {
        let (w, h) = case.size;
        now_ms = now_ms.saturating_add(16);
        let _ = host_bad.handle_window_event(
            &WindowEvent::Resized(PhysicalSize::new(w, h)),
            now_ms,
            &metrics_bad,
        );
        let (_, _, rect) = host_bad
            .role_preview_inputs()
            .expect("invalid base scale fallback");
        assert_viewport_rect_matches(rect, case, &format!("invalid base Scale {w}x{h}"));
    }
}
