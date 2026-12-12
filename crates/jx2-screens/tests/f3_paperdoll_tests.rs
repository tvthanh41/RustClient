use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, world_item_layouts, ScreenHost};
use jx2_screens::role_preview::{RolePreviewRenderer, RolePreviewTarget, DEFAULT_PREVIEW_YAW_RAD};
use jx2_ui::render::{FontMetrics, PakSpriteSource, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, f3_paperdoll_rect, load_layout_from_pak, prepare_legacy_f4_layout,
    DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI, WidgetFlags, F3_PAPERDOLL_TEXTURE_ID,
    LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH,
    LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH,
    LEGACY_F4_INVENTORY_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

fn real_client_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    assert!(
        data_dir.exists(),
        "real client data folder missing: {}",
        data_dir.display()
    );
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn load_pak_layout(ui_paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    ui_paks
        .iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
}

fn build_f3_paperdoll_host(
    strip_role_img: bool,
) -> (
    ScreenHost,
    Arc<VirtualFileSystem>,
    Rc<RefCell<PakSpriteSource>>,
) {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let vfs = real_client_vfs();
    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("legacy PAK sprite source must exist");

    let ui_paks: Vec<PakArchive> = ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect();
    let frame = load_pak_layout(&ui_paks, LEGACY_F3_FRAME_HASH);
    let mut equip = load_pak_layout(&ui_paks, LEGACY_F3_EQUIP_HASH);
    if strip_role_img {
        equip
            .sections
            .retain(|sec| !sec.name.eq_ignore_ascii_case("RoleImg"));
    }
    let tab1 = load_pak_layout(&ui_paks, LEGACY_F3_TAB1_BASE_INFO_HASH);
    let tab2 = load_pak_layout(&ui_paks, LEGACY_F3_TAB2_PET_HASH);
    let tab3 = load_pak_layout(&ui_paks, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH);
    let tab4 = load_pak_layout(&ui_paks, LEGACY_F3_TAB4_MARRIAGE_HASH);
    let legacy_f3 = compose_legacy_f3_layout(
        &frame,
        &equip,
        [Some(&tab1), Some(&tab2), Some(&tab3), Some(&tab4)],
    );
    let legacy_f4 = prepare_legacy_f4_layout(&load_pak_layout(&ui_paks, LEGACY_F4_INVENTORY_HASH));

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);
    docs.push(legacy_f4);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let session = GameSession::new(sim);
    let mut loader = LayoutLoader::from_docs(docs);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(
        loader,
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    (host, vfs, pak_source)
}

fn click_f3_widget(host: &mut ScreenHost, widget_name: &str, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    let center = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must be open");
        let id = f3
            .tree
            .find(widget_name)
            .unwrap_or_else(|| panic!("missing F3 widget {widget_name}"));
        let w = f3.tree.widget(id).unwrap();
        assert!(
            !w.flags.contains(WidgetFlags::HIDDEN),
            "widget {widget_name} must be visible before clicking"
        );
        w.absolute.center()
    };
    let logical = (center.x as f32, center.y as f32);
    let physical = (f64::from(center.x), f64::from(center.y));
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

fn create_rgba8_target(
    ctx: &GraphicsContext,
    label: &str,
    width: u32,
    height: u32,
    extra_usage: wgpu::TextureUsages,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | extra_usage,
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
    let unpadded = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = unpadded.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("f3_paperdoll_readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("f3_paperdoll_readback_encoder"),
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
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .expect("readback channel")
        .expect("map readback buffer");

    let mapped = slice.get_mapped_range().expect("get mapped range");
    let mut out = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        out.extend_from_slice(&mapped[start..start + unpadded as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

fn count_diff_pixels_in_rect(a: &[u8], b: &[u8], width: u32, height: u32, rect: RectI) -> usize {
    let x0 = rect.x.max(0) as u32;
    let y0 = rect.y.max(0) as u32;
    let x1 = (rect.x + rect.width).clamp(0, width as i32) as u32;
    let y1 = (rect.y + rect.height).clamp(0, height as i32) as u32;
    let mut diff = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = ((y * width + x) * 4) as usize;
            if a[idx..idx + 4] != b[idx..idx + 4] {
                diff += 1;
            }
        }
    }
    diff
}

#[test]
fn f3_tab0_emits_external_quad_at_role_img_and_secondary_tabs_omit_it() {
    let (mut host, _, _) = build_f3_paperdoll_host(false);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    assert!(
        host.f3_paperdoll_inputs().is_none(),
        "f3_paperdoll_inputs must be None when F3 is closed"
    );

    let opened = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(opened.opened, Some(LEGACY_F3_FRAME_HASH));

    let (role_img_id, role_img_rect, main_id, left_btn_id, right_btn_id, coat_btn_id) = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 must be open");
        let (rid, dst, _) = f3_paperdoll_rect(&f3.tree).expect("RoleImg rect must resolve");
        assert_eq!(f3.tree.widget(rid).unwrap().name.as_ref(), "RoleImg");
        assert_eq!((dst.width, dst.height), (158, 280));
        (
            rid,
            dst,
            f3.tree.find("Main").expect("Main"),
            f3.tree.find("Bntzouzuang").expect("Bntzouzuang"),
            f3.tree.find("Bntyouzuang").expect("Bntyouzuang"),
            f3.tree.find("CheckButton").expect("CheckButton"),
        )
    };

    let (preview_state, _, preview_size) = host
        .f3_paperdoll_inputs()
        .expect("f3_paperdoll_inputs must be Some on F3 Tab 0");
    assert_eq!(preview_size, (158, 280));
    assert!(matches!(
        preview_state.target,
        Some(RolePreviewTarget::RoleSelect {
            body_type: 0,
            head_res_id: 0,
            body_res_id: 0,
            leg_res_id: 0,
            coat_head_res_id: 0,
            coat_body_res_id: 0,
            coat_leg_res_id: 0,
            show_coat: true,
        })
    ));

    let draw_tab0 = host.draw_list(now_ms, &metrics);
    let ext_pos = draw_tab0
        .items
        .iter()
        .position(|item| {
            matches!(
                item,
                DrawItem::ExternalQuad {
                    widget,
                    texture,
                    dst,
                    uv,
                    tint,
                    ..
                } if *widget == role_img_id
                    && *texture == F3_PAPERDOLL_TEXTURE_ID
                    && *dst == role_img_rect
                    && *uv == [0.0, 0.0, 1.0, 1.0]
                    && *tint == [255, 255, 255, 255]
            )
        })
        .expect("F3 Tab 0 must emit DrawItem::ExternalQuad(F3_PAPERDOLL_TEXTURE_ID) at RoleImg");

    let main_pos = draw_tab0
        .items
        .iter()
        .rposition(|item| item.widget() == main_id)
        .expect("[Main] background quad must exist");
    assert!(
        ext_pos > main_pos,
        "ExternalQuad ({ext_pos}) must be spliced after [Main] background ({main_pos})"
    );
    for (name, btn_id) in [
        ("Bntzouzuang", left_btn_id),
        ("Bntyouzuang", right_btn_id),
        ("CheckButton", coat_btn_id),
    ] {
        let btn_pos = draw_tab0
            .items
            .iter()
            .position(|item| item.widget() == btn_id)
            .unwrap_or_else(|| panic!("{name} must emit draw item"));
        assert!(
            ext_pos < btn_pos,
            "ExternalQuad ({ext_pos}) must precede {name} ({btn_pos})"
        );
    }

    host.set_f3_master_prentice_enabled(true);
    host.set_f3_marriage_enabled(true);
    for tab in 1..=4u8 {
        click_f3_widget(&mut host, &format!("BtnInfoPad_{tab}"), &mut now_ms);
        assert!(
            host.f3_paperdoll_inputs().is_none(),
            "f3_paperdoll_inputs must be None on Tab {tab}"
        );
        let draw = host.draw_list(now_ms, &metrics);
        assert!(
            !draw
                .items
                .iter()
                .any(|item| matches!(item, DrawItem::ExternalQuad { .. })),
            "Tab {tab} must NOT emit DrawItem::ExternalQuad"
        );
    }

    click_f3_widget(&mut host, "BtnInfoPad_0", &mut now_ms);
    assert!(
        host.f3_paperdoll_inputs().is_some(),
        "restoring Tab 0 must re-enable f3_paperdoll_inputs"
    );
    let draw_restored = host.draw_list(now_ms, &metrics);
    assert!(
        draw_restored.items.iter().any(|item| matches!(
            item,
            DrawItem::ExternalQuad {
                texture,
                dst,
                ..
            } if *texture == F3_PAPERDOLL_TEXTURE_ID && *dst == role_img_rect
        )),
        "restoring Tab 0 must emit DrawItem::ExternalQuad again"
    );

    click_f3_widget(&mut host, "BtnClose", &mut now_ms);
    assert!(
        host.f3_paperdoll_inputs().is_none(),
        "closing F3 must clear f3_paperdoll_inputs"
    );
}

#[test]
fn f3_paperdoll_controls_mutate_yaw_and_coat_toggle_and_support_self_image_fallback() {
    let (mut host, _, _) = build_f3_paperdoll_host(false);
    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );

    let yaw0 = host.f3_paperdoll_inputs().expect("F3 inputs").0.yaw_rad;
    assert!((yaw0 - DEFAULT_PREVIEW_YAW_RAD).abs() < 1e-5);

    click_f3_widget(&mut host, "Bntzouzuang", &mut now_ms);
    let yaw_after_left = host.f3_paperdoll_inputs().expect("F3 inputs").0.yaw_rad;
    assert!(
        (yaw_after_left - (yaw0 + 0.15).rem_euclid(std::f32::consts::TAU)).abs() < 1e-4,
        "Bntzouzuang must turn left by +0.15 rad: before={yaw0}, after={yaw_after_left}"
    );

    click_f3_widget(&mut host, "Bntyouzuang", &mut now_ms);
    click_f3_widget(&mut host, "Bntyouzuang", &mut now_ms);
    let yaw_after_right = host.f3_paperdoll_inputs().expect("F3 inputs").0.yaw_rad;
    assert!(
        (yaw_after_right - (yaw0 - 0.15).rem_euclid(std::f32::consts::TAU)).abs() < 1e-4,
        "Bntyouzuang x2 must turn right by -0.30 rad: expected {}, got {yaw_after_right}",
        (yaw0 - 0.15).rem_euclid(std::f32::consts::TAU)
    );

    // Toggle coat off via CheckButton and verify yaw is preserved.
    click_f3_widget(&mut host, "CheckButton", &mut now_ms);
    {
        let (state, _, _) = host.f3_paperdoll_inputs().expect("F3 inputs");
        assert!(
            matches!(
                state.target,
                Some(RolePreviewTarget::RoleSelect {
                    show_coat: false,
                    ..
                })
            ),
            "CheckButton must toggle show_coat to false, got {:?}",
            state.target
        );
        assert!(
            (state.yaw_rad - yaw_after_right).abs() < 1e-5,
            "toggling coat must preserve paperdoll yaw"
        );
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let cb_id = f3.tree.find("CheckButton").unwrap();
        assert!(
            !f3.tree
                .widget(cb_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            "CheckButton CHECKED flag must sync to false"
        );
    }

    // Toggle coat back on.
    click_f3_widget(&mut host, "CheckButton", &mut now_ms);
    {
        let (state, _, _) = host.f3_paperdoll_inputs().expect("F3 inputs");
        assert!(matches!(
            state.target,
            Some(RolePreviewTarget::RoleSelect {
                show_coat: true,
                ..
            })
        ));
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .unwrap();
        let cb_id = f3.tree.find("CheckButton").unwrap();
        assert!(f3
            .tree
            .widget(cb_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
    }

    // Verify SelfImage fallback when RoleImg is absent.
    let (mut fallback_host, _, _) = build_f3_paperdoll_host(true);
    fallback_host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let f3 = fallback_host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .unwrap();
    let (self_img_id, self_img_rect, _) =
        f3_paperdoll_rect(&f3.tree).expect("SelfImage fallback must resolve");
    assert_eq!(
        f3.tree.widget(self_img_id).unwrap().name.as_ref(),
        "SelfImage"
    );
    let draw = fallback_host.draw_list(now_ms, &metrics);
    assert!(draw.items.iter().any(|item| matches!(
        item,
        DrawItem::ExternalQuad {
            widget,
            texture,
            dst,
            ..
        } if *widget == self_img_id
            && *texture == F3_PAPERDOLL_TEXTURE_ID
            && *dst == self_img_rect
    )));
}

#[test]
fn f3_paperdoll_headless_gpu_render_and_f4_modal_occlusion() {
    let ctx = GraphicsContext::new_headless(VIEWPORT.0, VIEWPORT.1, RenderConfig::default())
        .expect("headless wgpu GraphicsContext");
    let (mut host, vfs, pak_source) = build_f3_paperdoll_host(false);
    let fonts = startup_fonts().expect("load startup fonts");
    let metrics = FontMetrics::new(&fonts);
    let mut now_ms = 100;

    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    let role_img_rect = {
        let f3 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("F3 open");
        f3_paperdoll_rect(&f3.tree).expect("RoleImg rect").1
    };

    let draw_f3 = host.draw_list(now_ms, &metrics);
    let keys = host.collect_active_sprite_keys(&draw_f3);
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    atlas.fill_from(&mut *pak_source.borrow_mut(), &keys);

    let mut ui_renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        wgpu::TextureFormat::Rgba8Unorm,
        &atlas,
        &fonts,
        VIEWPORT,
    )
    .expect("UiRenderer::new");

    let (frame_tex, frame_view) = create_rgba8_target(
        &ctx,
        "f3_paperdoll_frame_target",
        VIEWPORT.0,
        VIEWPORT.1,
        wgpu::TextureUsages::empty(),
    );

    // 1. Baseline draw without registered external texture: must skip & count missing without panic.
    let baseline_stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &draw_f3,
        &atlas,
        Some(CLEAR_COLOR),
    );
    assert!(
        baseline_stats.quads_missing >= 1,
        "unregistered F3_PAPERDOLL_TEXTURE_ID must increment quads_missing"
    );
    let baseline_pixels = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);

    // 2. Render 3D paperdoll into offscreen Rgba8Unorm texture and register it with UiRenderer.
    let (preview_state, preview_vfs, (pw, ph)) = host
        .f3_paperdoll_inputs()
        .expect("f3_paperdoll_inputs must be Some");
    let (paperdoll_tex, paperdoll_view) = create_rgba8_target(
        &ctx,
        "f3_paperdoll_offscreen",
        pw,
        ph,
        wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let mut preview_renderer = RolePreviewRenderer::new(
        ctx.device(),
        ctx.queue(),
        wgpu::TextureFormat::Rgba8Unorm,
        (pw, ph),
        preview_vfs,
    );
    preview_renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &paperdoll_view,
        (pw, ph),
        [0.0, 0.0, pw as f32, ph as f32],
        Some(wgpu::Color::TRANSPARENT),
        preview_vfs,
        preview_state,
    );

    let paperdoll_pixels = readback_rgba8(&ctx, &paperdoll_tex, pw, ph);
    let non_transparent_paperdoll = paperdoll_pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 0)
        .count();
    assert!(
        non_transparent_paperdoll > 500,
        "offscreen 3D paperdoll must render non-transparent pixels, got {non_transparent_paperdoll}"
    );
    assert_paperdoll_no_head_or_foot_clipping(&paperdoll_pixels, pw, ph, "ManNormal");

    ui_renderer.set_external_texture(ctx.device(), F3_PAPERDOLL_TEXTURE_ID, &paperdoll_view);
    let paperdoll_stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &draw_f3,
        &atlas,
        Some(CLEAR_COLOR),
    );
    assert_eq!(
        baseline_stats.quads_missing,
        paperdoll_stats.quads_missing + 1,
        "registering F3_PAPERDOLL_TEXTURE_ID must resolve exactly 1 previously missing external quad"
    );
    assert_eq!(
        paperdoll_stats.quads_drawn,
        baseline_stats.quads_drawn + 1,
        "registering F3_PAPERDOLL_TEXTURE_ID must draw 1 additional external quad"
    );
    let with_paperdoll_pixels = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);
    let paperdoll_diff = count_diff_pixels_in_rect(
        &baseline_pixels,
        &with_paperdoll_pixels,
        VIEWPORT.0,
        VIEWPORT.1,
        role_img_rect,
    );
    assert!(
        paperdoll_diff > 500,
        "UiRenderer ExternalQuad must paint 3D paperdoll pixels inside RoleImg, got {paperdoll_diff} differing pixels"
    );

    // 3. Open real legacy F4 on top of F3, drag F4 over RoleImg, and prove clean z-order occlusion.
    now_ms += 10;
    let f4_opened = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    assert_eq!(f4_opened.opened, Some(LEGACY_F4_INVENTORY_HASH));

    // Drag F4 by its top header bar so its opaque body overlaps RoleImg.
    let f4_rect_before = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("F4 open");
        f4.tree.widget(f4.root).unwrap().absolute
    };
    let drag_start = (f4_rect_before.x + 60, f4_rect_before.y + 12);
    let dx = role_img_rect.x - f4_rect_before.x;
    let dy = role_img_rect.y - f4_rect_before.y;
    let drag_end = (drag_start.0 + dx, drag_start.1 + dy);
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (drag_start.0 as f32, drag_start.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(drag_end.0), f64::from(drag_end.1)),
            logical: (drag_end.0 as f32, drag_end.1 as f32),
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (drag_end.0 as f32, drag_end.1 as f32),
        },
        now_ms,
        &metrics,
    );

    let f4_overlap = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("F4 open");
        let f4_item_box = f4
            .tree
            .find("ItemBox")
            .and_then(|id| f4.tree.widget(id))
            .expect("F4 ItemBox")
            .absolute;
        f4_item_box.intersect(&role_img_rect)
    };
    assert!(
        !f4_overlap.is_empty() && f4_overlap.width >= 60 && f4_overlap.height >= 80,
        "dragged F4 ItemBox must overlap RoleImg, got {f4_overlap:?}"
    );

    let draw_occluded = host.draw_list(now_ms, &metrics);
    let f4_keys = host.collect_active_sprite_keys(&draw_occluded);
    atlas.fill_from(&mut *pak_source.borrow_mut(), &f4_keys);
    ui_renderer.update_sprite_atlas(ctx.queue(), &mut atlas);

    // Verify F4 remains topmost in DawnUiShell and draws strictly after F3's ExternalQuad.
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(LEGACY_F4_INVENTORY_HASH),
        "F4 must remain on top of F3 after dragging over RoleImg"
    );
    let f3_ext_idx = draw_occluded
        .items
        .iter()
        .position(|item| {
            matches!(
                item,
                DrawItem::ExternalQuad { texture, .. } if *texture == F3_PAPERDOLL_TEXTURE_ID
            )
        })
        .expect("F3 ExternalQuad must remain in draw list when F4 is open");
    // WidgetId is per-tree, so slice F4's draw items using F3's draw-list length boundary.
    let f4_first_idx = draw_f3.items.len();
    assert!(
        f4_first_idx > f3_ext_idx && draw_occluded.items.len() > f4_first_idx,
        "F4 items starting at {f4_first_idx} must draw strictly after F3 ExternalQuad ({f3_ext_idx})"
    );

    // Render F4's own draw items over black and white to identify pixels with zero transmittance.
    let f4_only = DrawList {
        items: draw_occluded.items[f4_first_idx..].to_vec(),
        stats: Default::default(),
    };
    let _ = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &f4_only,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    let f4_on_black = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);
    let _ = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &f4_only,
        &atlas,
        Some(wgpu::Color::WHITE),
    );
    let f4_on_white = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);

    let _ = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &draw_occluded,
        &atlas,
        Some(CLEAR_COLOR),
    );
    let occluded_with_paperdoll = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);

    ui_renderer.remove_external_texture(F3_PAPERDOLL_TEXTURE_ID);
    let _ = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &draw_occluded,
        &atlas,
        Some(CLEAR_COLOR),
    );
    let occluded_without_paperdoll = readback_rgba8(&ctx, &frame_tex, VIEWPORT.0, VIEWPORT.1);

    // Every truly opaque F4 pixel overlapping the rendered paperdoll must completely occlude it.
    let x0 = role_img_rect.x.max(0) as u32;
    let y0 = role_img_rect.y.max(0) as u32;
    let x1 = (role_img_rect.x + role_img_rect.width).clamp(0, VIEWPORT.0 as i32) as u32;
    let y1 = (role_img_rect.y + role_img_rect.height).clamp(0, VIEWPORT.1 as i32) as u32;
    let mut opaque_f4_over_paperdoll = 0usize;
    let mut opaque_bleed_through = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = ((y * VIEWPORT.0 + x) * 4) as usize;
            let f4_opaque = f4_on_black[idx..idx + 3] == f4_on_white[idx..idx + 3];
            let had_paperdoll =
                baseline_pixels[idx..idx + 4] != with_paperdoll_pixels[idx..idx + 4];
            if f4_opaque && had_paperdoll {
                opaque_f4_over_paperdoll += 1;
                if occluded_with_paperdoll[idx..idx + 4] != occluded_without_paperdoll[idx..idx + 4]
                {
                    opaque_bleed_through += 1;
                }
            }
        }
    }
    assert!(
        opaque_f4_over_paperdoll > 500,
        "opaque F4 pixels must overlap rendered paperdoll, got {opaque_f4_over_paperdoll}"
    );
    assert_eq!(
        opaque_bleed_through, 0,
        "opaque F4 pixels must completely occlude F3 paperdoll pixels (0 bleed-through)"
    );

    // Confirm an empty DrawList after removal does not fail.
    let empty_stats = ui_renderer.draw(
        ctx.device(),
        ctx.queue(),
        &frame_view,
        &DrawList::default(),
        &atlas,
        None,
    );
    assert_eq!(empty_stats.quads_drawn, 0);

    // Verify ManStrong (body_type = 1) also fits within 158x280 without head or foot clipping.
    let mut man_strong_state = host
        .f3_paperdoll_inputs()
        .expect("f3_paperdoll_inputs must be Some")
        .0
        .clone();
    man_strong_state.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 1,
        head_res_id: 0,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 0,
        coat_leg_res_id: 0,
        show_coat: true,
    });
    preview_renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &paperdoll_view,
        (pw, ph),
        [0.0, 0.0, pw as f32, ph as f32],
        Some(wgpu::Color::TRANSPARENT),
        &vfs,
        &man_strong_state,
    );
    let man_strong_pixels = readback_rgba8(&ctx, &paperdoll_tex, pw, ph);
    assert_paperdoll_no_head_or_foot_clipping(&man_strong_pixels, pw, ph, "ManStrong");
}

fn assert_paperdoll_no_head_or_foot_clipping(pixels: &[u8], width: u32, height: u32, label: &str) {
    let mut min_y = u32::MAX;
    let mut max_y = 0u32;
    let mut opaque_count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            if pixels[idx + 3] > 0 {
                opaque_count += 1;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(
        opaque_count > 500,
        "{label} 158x280 paperdoll must render > 500 opaque pixels, got {opaque_count}"
    );
    assert!(
        min_y >= 4,
        "{label} 158x280 paperdoll head clipped into top rows 0..4 (min_y={min_y})"
    );
    assert!(
        max_y <= height - 5,
        "{label} 158x280 paperdoll feet clipped into bottom rows 276..279 (max_y={max_y})"
    );
}
