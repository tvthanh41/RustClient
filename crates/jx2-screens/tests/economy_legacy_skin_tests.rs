mod economy_legacy_common;

use std::{
    cell::RefCell,
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
    rc::Rc,
};

use economy_legacy_common::{
    click_point_no_tick, click_widget, click_widget_no_tick, enter_legacy_economy_world,
    feed_world_s2c, find_real_spr_item_key, legacy_data_dir, make_item_sync, press_key,
    wait_for_c2s, LegacyEconomyHarness, LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::{BuyerStallStage, SellerStallStage, TradeStage};
use jx2_item::{
    ROOM_BAG, ROOM_STALL_BUY, ROOM_STALL_SELL, ROOM_STORAGE, ROOM_TRADE_PARTNER, ROOM_TRADE_SELF,
};
use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::{
    C2sTradeCmd, ClientPacket, S2cBoxOperationSync, S2cNpcMinSync, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cOpenUiSync, S2cStallAdvSync, S2cTradeApplySync, S2cTradeStartSync,
    S2cTradeStateSync, ServerPacket,
};
use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{
    ScreenHost, LEGACY_SHOP_BUY_MODAL_HASH, LEGACY_SHOP_PANEL_HASH, LEGACY_SHOP_REPAIR_MODAL_HASH,
    LEGACY_SHOP_SELL_MODAL_HASH, LEGACY_STALL_BUY_CONFIRM_HASH, LEGACY_STALL_BUY_PANEL_HASH,
    LEGACY_STALL_MANAGE_PANEL_HASH, LEGACY_STALL_PRICE_MODAL_HASH, LEGACY_STORAGE_DEPOSIT_HASH,
    LEGACY_STORAGE_PANEL_HASH, LEGACY_STORAGE_PW_ASK_HASH, LEGACY_STORAGE_PW_CHANGE_HASH,
    LEGACY_STORAGE_PW_SET_HASH, LEGACY_STORAGE_WITHDRAW_HASH, LEGACY_TRADE_INVITE_HASH,
    LEGACY_TRADE_PANEL_HASH,
};
use jx2_ui::layout::WndClass;
use jx2_ui::render::{
    build_draw_list, FontMetrics, PakSpriteSource, SpriteKey, UiRenderer, UiSpriteAtlas,
    DEFAULT_ATLAS_SIZE,
};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{DrawItem, LEGACY_F4_INVENTORY_HASH, LEGACY_PROMPT_HASH};

fn screenshot_output_dir() -> PathBuf {
    std::env::var_os("JX2_SCREENSHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("jx2_screens_screenshots"))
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

#[test]
fn legacy_scr11_13_economy_skins_icons_smart_esc_and_wgpu_renders() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy PAK test: data dir not found");
        return;
    };
    let out_dir = screenshot_output_dir();
    let gpu = GraphicsContext::new_headless(800, 600, RenderConfig::default()).ok();

    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        mut source,
        fonts,
        c2s_rx,
        mut now_ms,
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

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
            let id = invite.tree.find(hidden).expect(hidden);
            assert!(invite
                .tree
                .widget(id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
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
            trade_draw
                .quads()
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
                trade_draw
                    .texts()
                    .any(|t| t.widget == id && t.text.as_ref() == expected),
                "Trade must emit {widget_name} text {expected:?}"
            );
        }
        let trade_title = screen.tree.find("TxtTitle").expect("TxtTitle");
        assert!(
            trade_draw
                .texts()
                .any(|t| t.widget == trade_title && !t.text.trim().is_empty()),
            "Trade must emit non-empty TxtTitle text"
        );
        for hidden in [
            "TxtOtherCarryLabel",
            "TxtOtherCarry",
            "TxtSelfCarryLabel",
            "TxtSelfCarry",
        ] {
            let id = screen.tree.find(hidden).expect(hidden);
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
        let stall_draw = build_draw_list(&screen.tree);
        let header_id = screen.tree.find("TxtHeader").expect("TxtHeader");
        assert!(
            stall_draw
                .texts()
                .any(|t| t.widget == header_id && !t.text.trim().is_empty()),
            "Seller Stall must emit non-empty TxtHeader text"
        );
        let view_msg_id = screen.tree.find("BtnViewMessage").expect("BtnViewMessage");
        assert!(
            stall_draw
                .quads()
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
        let buyer_stall_draw = build_draw_list(&screen.tree);
        let header_id = screen.tree.find("TxtHeader").expect("TxtHeader");
        assert!(
            buyer_stall_draw
                .texts()
                .any(|t| t.widget == header_id && !t.text.trim().is_empty()),
            "Buyer Stall must emit non-empty TxtHeader text"
        );
        let adv_id = screen.tree.find("txtSellAdv").expect("txtSellAdv");
        assert!(
            buyer_stall_draw
                .texts()
                .any(|t| t.widget == adv_id && t.text.as_ref() == "Best Gear"),
            "Buyer Stall must emit txtSellAdv text \"Best Gear\""
        );
        let left_msg_id = screen.tree.find("BtnLeftMessage").expect("BtnLeftMessage");
        assert!(
            buyer_stall_draw
                .quads()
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
        let storage_draw = build_draw_list(&storage_screen.tree);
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
                storage_draw
                    .quads()
                    .any(|q| q.widget == id && q.key != SpriteKey::SOLID),
                "Storage must emit a non-SOLID quad for {name}"
            );
        }
        let page_id = storage_screen
            .tree
            .find("TxtPageIndex")
            .expect("TxtPageIndex");
        assert!(
            storage_draw
                .texts()
                .any(|t| t.widget == page_id && t.text.as_ref() == "1/2"),
            "Storage must emit TxtPageIndex text \"1/2\""
        );
        let gold_id = storage_screen.tree.find("TxtGold").expect("TxtGold");
        assert!(
            storage_draw
                .texts()
                .any(|t| t.widget == gold_id && t.text.as_ref() == "5"),
            "Storage must emit TxtGold text \"5\" for 50_000 copper"
        );
        let title_id = storage_screen.tree.find("TxtTitle").expect("TxtTitle");
        assert!(
            storage_draw
                .texts()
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
        let item_box_id = screen.tree.find("ItemBox").expect("Shop ItemBox");
        let item_box_rect = screen.tree.widget(item_box_id).unwrap().absolute;
        assert!(
            draw.items.iter().any(|item| matches!(
                item,
                DrawItem::Quad(q)
                    if q.widget == item_box_id
                        && q.key != SpriteKey::SOLID
                        && item_box_rect.contains(q.dst.center())
            )),
            "Legacy Merchant Shop ItemBox must emit at least one non-SOLID .spr quad inside ItemBox bounds"
        );
        let shop_draw = build_draw_list(&screen.tree);
        let title_id = screen.tree.find("WndTitle").expect("WndTitle");
        assert!(
            shop_draw
                .texts()
                .any(|t| t.widget == title_id && !t.text.trim().is_empty()),
            "Shop must emit non-empty WndTitle text"
        );
        let judge_id = screen.tree.find("JudgeBtn").expect("JudgeBtn");
        assert!(
            shop_draw
                .quads()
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
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH),
        "clicking first shop cell in ItemBox must open LEGACY_SHOP_BUY_MODAL_HASH (0xcbdbe826)"
    );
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

    // SellBtn + click F4 bag (0,0) -> Sell Modal (0xd0f94be0) without extra tick
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "SellBtn",
        &mut now_ms,
        &metrics,
    );
    let sell_f4_rect = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("F4 inventory must be open for Shop Sell");
        let box_id = f4
            .tree
            .find("ItemBox")
            .expect("F4 ItemBox must exist for Shop Sell");
        f4.tree.widget(box_id).unwrap().absolute
    };
    click_point_no_tick(
        &mut host,
        sell_f4_rect.x + 12,
        sell_f4_rect.y + 12,
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_SELL_MODAL_HASH),
        "clicking F4 bag cell in Sell mode must open LEGACY_SHOP_SELL_MODAL_HASH (0xd0f94be0)"
    );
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
    let expected_sell_quote = host
        .world_session_mut()
        .unwrap()
        .shop_sell_quote(5001)
        .expect("sell quote for bag item 5001");
    let expected_sell_denom =
        jx2_item::split_copper(i32::try_from(expected_sell_quote.net_copper).unwrap_or(i32::MAX));
    let expected_gold = expected_sell_denom.gold.to_string();
    let expected_silver = expected_sell_denom.silver.to_string();
    let expected_coin = expected_sell_denom.copper.to_string();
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
            ("TxtGold", expected_gold.as_str()),
            ("TxtSilver", expected_silver.as_str()),
            ("TxtCoin", expected_coin.as_str()),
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

    // RepairBtn + click F4 bag (0,0) -> Repair Modal (0xf1f23506) without extra tick
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "RepairBtn",
        &mut now_ms,
        &metrics,
    );
    let repair_f4_rect = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("F4 inventory must be open for Shop Repair");
        let box_id = f4
            .tree
            .find("ItemBox")
            .expect("F4 ItemBox must exist for Shop Repair");
        f4.tree.widget(box_id).unwrap().absolute
    };
    click_point_no_tick(
        &mut host,
        repair_f4_rect.x + 12,
        repair_f4_rect.y + 12,
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_REPAIR_MODAL_HASH),
        "clicking F4 bag cell in Repair mode must open LEGACY_SHOP_REPAIR_MODAL_HASH (0xf1f23506)"
    );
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
                    .all(|t| t.widget != id || t.text.is_empty()),
                "Shop Repair modal {field} must not emit hardcoded \"0\" or stale placeholder when cost is unset"
            );
            assert_eq!(
                modal.tree.widget(id).and_then(|w| w.props.get("$Text")),
                Some(&jx2_ui::RawValue::Text(std::sync::Arc::from(""))),
                "Shop Repair modal {field} must clear $Text when pending_repair_cost_copper is None"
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

    // JudgeBtn toggles Identify mode (no C2S packet on toggle) and SmartEsc resets to Buy.
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "JudgeBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SHOP_PANEL_HASH));
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SHOP_PANEL_HASH));

    // Legacy BtnHelp opens live HelpUiState panel (0xba19_49a7), then Esc closes it.
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0xba19_49a7));
    click_widget(
        &mut host,
        LEGACY_SHOP_PANEL_HASH,
        "BtnHelp",
        &mut now_ms,
        &metrics,
    );
    assert!(host.shell().screens().iter().any(|s| s.hash == 0xba19_49a7));
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    assert!(!host.shell().screens().iter().any(|s| s.hash == 0xba19_49a7));

    // Esc closes Shop (already in Buy mode after Identify SmartEsc).
    press_key(&mut host, AppKeyCode::Escape, &mut now_ms, &metrics);
    let remaining: Vec<u32> = host.shell().screens().iter().map(|s| s.hash).collect();
    assert!(
        !remaining.contains(&LEGACY_SHOP_PANEL_HASH),
        "Esc should close Shop; remaining screens: {remaining:#x?}"
    );
}
