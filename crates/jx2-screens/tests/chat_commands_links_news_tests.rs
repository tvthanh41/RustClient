#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c,
    find_real_spr_item_key, legacy_data_dir, make_item_sync, press_key, wait_for_c2s,
};
use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_app::news_and_sysmsg::NEWS_SHOW_DURATION_MS;
use jx2_item::{ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::{
    C2sExtendChat, ClientPacket, S2cChatChannel, S2cNewTongHandler, S2cPlayerShowChat, ServerPacket,
};
use jx2_screens::host::{
    ScreenHost, ITEM_LINK_TOOLTIP_DRAW_TAG, LEGACY_CHAT_PANEL_HASH, LEGACY_NEWS_MESSAGE_HASH,
};
use jx2_social::TONG_CHANNEL_ID;
use jx2_ui::render::{build_draw_list_at, FontMetrics};
use jx2_ui::{
    OpenScreen, RectI, ScreenLayer, WidgetFlags, WidgetId, LEGACY_F3_FRAME_HASH,
    LEGACY_F4_INVENTORY_HASH,
};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

fn read_chat_input(host: &ScreenHost) -> String {
    let chat = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("legacy Chat 0x181bce67 mounted");
    let id = chat.tree.find("InputEdit").expect("InputEdit");
    chat.edit_value(id).to_string()
}

fn commit_text(host: &mut ScreenHost, text: &str, now_ms: &mut u32, metrics: &FontMetrics) {
    *now_ms += 10;
    let _ = host.handle_input(&InputEvent::ImeCommit(text.to_string()), *now_ms, metrics);
    host.tick(*now_ms);
}

fn ctrl_click_point(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    *now_ms += 10;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        *now_ms,
        metrics,
    );
    click_point_no_tick(host, x, y, now_ms, metrics);
    *now_ms += 10;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    host.tick(*now_ms);
}

fn find_weapon_item_key(host: &mut ScreenHost) -> (ItemKey, String) {
    let catalog = host
        .world_session_mut()
        .expect("world session")
        .item_catalog()
        .expect("item catalog loaded");
    for detail in 0u8..15 {
        for particular in 1u16..200 {
            let key = ItemKey {
                genre: 0,
                detail,
                particular,
            };
            if let Some(tpl) = catalog.get(key) {
                if !tpl.name().is_empty() {
                    return (key, tpl.name().to_owned());
                }
            }
        }
    }
    panic!("no weapon ItemKey found in ItemCatalog");
}

#[test]
fn slash_whisper_dispatches_via_enter_and_btn_send_message_and_alias_routes_to_team() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping chat commands test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Subscribe Nearby (1) and Team (2).
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Gần".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Tổ".to_string(),
            channel_id: 2,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    // (a1) /Alice Xin chào + Enter emits C2S 0x71 sub 0x07 (Whisper).
    h.now_ms = h.now_ms.saturating_add(1_500);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(h.host.shell().has_focused_edit());
    commit_text(&mut h.host, "/Alice Xin chào", &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "Xin chào"
        ))
        .is_some(),
        "Enter submit of `/Alice Xin chào` must emit C2sExtendChat::Whisper"
    );
    assert_eq!(read_chat_input(&h.host), "");

    // (a2) /Alice Xin chào + BtnSendMessage click also emits C2S 0x71 sub 0x07 (Whisper).
    h.now_ms = h.now_ms.saturating_add(1_500);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    commit_text(&mut h.host, "/Alice Xin chào", &mut h.now_ms, &metrics);
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnSendMessage",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "Xin chào"
        ))
        .is_some(),
        "BtnSendMessage submit of `/Alice Xin chào` must emit C2sExtendChat::Whisper"
    );
    assert_eq!(read_chat_input(&h.host), "");

    // (b) `&Đội Đi săn` routes to subscribed Team channel (channel_id = 2).
    h.now_ms = h.now_ms.saturating_add(1_500);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    commit_text(&mut h.host, "&Đội Đi săn", &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 2,
                message,
                ..
            }) if message == "Đi săn"
        ))
        .is_some(),
        "`&Đội Đi săn` must route to subscribed Team channel_id=2"
    );
}

#[test]
fn filter_tabs_filter_rendered_messages_and_apply_legacy_channel_colors() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping chat filter tab test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Tổ".to_string(),
            channel_id: 2,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Tong".to_string(),
            channel_id: TONG_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "TeamMate".to_string(),
            channel_id: 2,
            message: "team-only-line".to_string(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Alice".to_string(),
            message: "secret-whisper-line".to_string(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NewTongHandler(S2cNewTongHandler::ChatArrival {
            reserved: [0; 4],
            sender: "GuildChief".to_string(),
            message: "guild-only-line".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    // Default Tổng hợp tab shows all three lines with legacy RGB colors.
    let dl_all = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_all
        .texts()
        .any(|t| t.text.contains("team-only-line") && t.color == [64, 190, 255]));
    assert!(dl_all
        .texts()
        .any(|t| t.text.contains("secret-whisper-line") && t.color == [252, 151, 255]));
    assert!(dl_all
        .texts()
        .any(|t| t.text.contains("guild-only-line") && t.color == [0, 255, 255]));

    // Click "Mật" filter tab -> only whisper line remains visible.
    let whisper_tab_rect = dl_all
        .texts()
        .find(|t| t.text.as_ref() == "Mật")
        .expect("Mật filter tab rendered")
        .rect;
    click_point_no_tick(
        &mut h.host,
        whisper_tab_rect.center().x,
        whisper_tab_rect.center().y,
        &mut h.now_ms,
        &metrics,
    );
    let dl_whisper = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_whisper
        .texts()
        .any(|t| t.text.contains("secret-whisper-line")));
    assert!(!dl_whisper
        .texts()
        .any(|t| t.text.contains("team-only-line")));
    assert!(!dl_whisper
        .texts()
        .any(|t| t.text.contains("guild-only-line")));

    // Click "Bang phái" filter tab -> only guild line remains visible.
    let tong_tab_rect = dl_whisper
        .texts()
        .find(|t| t.text.as_ref() == "Bang phái")
        .expect("Bang phái filter tab rendered")
        .rect;
    click_point_no_tick(
        &mut h.host,
        tong_tab_rect.center().x,
        tong_tab_rect.center().y,
        &mut h.now_ms,
        &metrics,
    );
    let dl_tong = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_tong.texts().any(|t| t.text.contains("guild-only-line")));
    assert!(!dl_tong
        .texts()
        .any(|t| t.text.contains("secret-whisper-line")));
    assert!(!dl_tong.texts().any(|t| t.text.contains("team-only-line")));
}

#[test]
fn ctrl_click_sender_prefills_whisper_and_focuses_chat_input() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping ctrl-click sender test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "KiemKhach".to_string(),
            channel_id: 1,
            message: "Hello world".to_string(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::WhisperReceipt {
            status: 0,
            target: "Alice".to_string(),
            message: "Outgoing secret".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let msg_rect = dl
        .texts()
        .find(|t| t.text.contains("KiemKhach") && t.text.contains("Hello world"))
        .expect("chat message line rendered")
        .rect;

    assert!(!h.host.shell().has_focused_edit());
    ctrl_click_point(
        &mut h.host,
        msg_rect.x + 12,
        msg_rect.center().y,
        &mut h.now_ms,
        &metrics,
    );

    assert!(
        h.host.shell().has_focused_edit(),
        "Ctrl+LeftClick on sender must focus chat input"
    );
    assert_eq!(read_chat_input(&h.host), "/KiemKhach ");

    // Outgoing whisper receipt stores peer in `source` and local player in `sender`;
    // Ctrl+LeftClick must prefill the peer (`/Alice `), not the local player.
    let outgoing_rect = dl
        .texts()
        .find(|t| t.text.contains("Alice") && t.text.contains("Outgoing secret"))
        .expect("outgoing whisper line rendered")
        .rect;
    ctrl_click_point(
        &mut h.host,
        outgoing_rect.x + 12,
        outgoing_rect.center().y,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host.shell().has_focused_edit(),
        "Ctrl+LeftClick on outgoing whisper must keep chat input focused"
    );
    assert_eq!(read_chat_input(&h.host), "/Alice ");
}

#[test]
fn ctrl_click_f4_bag_and_f3_equip_inserts_item_link_without_drag_and_click_shows_tooltip() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping item link test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let (bag_key, _) = find_real_spr_item_key(&mut h.host, &h.source);
    let bag_name = h
        .host
        .world_session_mut()
        .unwrap()
        .item_catalog()
        .unwrap()
        .get(bag_key)
        .unwrap()
        .name()
        .to_owned();
    let (weapon_key, weapon_name) = find_weapon_item_key(&mut h.host);

    feed_world_s2c(
        &mut h.host,
        &make_item_sync(5001, bag_key, ROOM_BAG, 0, 0, 500),
    );
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(5002, weapon_key, ROOM_EQUIP, 0, 2, 1_000),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            matches!(
                pkt,
                ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle { channel_id: 1, .. })
            )
        })
        .is_some(),
        "expected ChannelCostToggle for channel_id 1"
    );

    // Open F4 and Ctrl+Click + drag past threshold on bag cell (0, 0).
    press_key(&mut h.host, AppKeyCode::F4, &mut h.now_ms, &metrics);
    let f4_cell_pt = {
        let f4 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("legacy F4 open");
        let grid = f4.tree.widget(f4.tree.find("ItemBox").unwrap()).unwrap();
        (grid.absolute.x + 12, grid.absolute.y + 12)
    };
    h.now_ms += 10;
    let _ = h.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        h.now_ms,
        &metrics,
    );
    h.now_ms += 5;
    let _ = h.host.handle_input(
        &InputEvent::MouseDown {
            button: AppMouseButton::Left,
            logical: (f4_cell_pt.0 as f32, f4_cell_pt.1 as f32),
        },
        h.now_ms,
        &metrics,
    );
    h.now_ms += 5;
    let _ = h.host.handle_input(
        &InputEvent::MouseMove {
            physical: ((f4_cell_pt.0 + 48) as f64, f4_cell_pt.1 as f64),
            logical: ((f4_cell_pt.0 + 48) as f32, f4_cell_pt.1 as f32),
        },
        h.now_ms,
        &metrics,
    );
    h.now_ms += 5;
    let _ = h.host.handle_input(
        &InputEvent::MouseUp {
            button: AppMouseButton::Left,
            logical: ((f4_cell_pt.0 + 48) as f32, f4_cell_pt.1 as f32),
        },
        h.now_ms,
        &metrics,
    );
    h.now_ms += 5;
    let _ = h.host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        h.now_ms,
        &metrics,
    );
    h.host.tick(h.now_ms);

    let expected_bag_link = format!(
        "<item={},{},{}>[{bag_name}]</item>",
        bag_key.genre, bag_key.detail, bag_key.particular
    );
    assert_eq!(read_chat_input(&h.host), expected_bag_link);
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "Ctrl+Click on F4 item must not start drag or emit ItemMove"
    );

    // Blur chat input, close F4 via Escape, open F3, and Ctrl+Click equipped slot Obj_2 -> appends weapon link.
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "F4 must be closed before opening F3"
    );
    press_key(&mut h.host, AppKeyCode::F3, &mut h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}
    let f3_slot_pt = {
        let f3 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("legacy F3 open");
        let slot = f3.tree.widget(f3.tree.find("Obj_2").unwrap()).unwrap();
        slot.absolute.center()
    };
    ctrl_click_point(
        &mut h.host,
        f3_slot_pt.x,
        f3_slot_pt.y,
        &mut h.now_ms,
        &metrics,
    );
    let expected_weapon_link = format!(
        "<item={},{},{}>[{weapon_name}]</item>",
        weapon_key.genre, weapon_key.detail, weapon_key.particular
    );
    assert_eq!(
        read_chat_input(&h.host),
        format!("{expected_bag_link}{expected_weapon_link}")
    );
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "Ctrl+Click on F3 item must not start drag or emit ItemMove"
    );

    // Blur chat input and close F3 via Escape so chat panel is unobstructed, then deliver chat message containing weapon link.
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH),
        "F3 must be closed before clicking chat link"
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Smith".to_string(),
            channel_id: 1,
            message: format!("Check {expected_weapon_link} now"),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let expected_display = format!("[{weapon_name}]");
    let link_cmd = dl
        .texts()
        .find(|t| t.text.as_ref() == expected_display && t.color == [255, 215, 64])
        .expect("gold [ItemName] link span rendered in chat log");
    let link_center = link_cmd.rect.center();

    // Left-click the rendered [ItemName] span -> renders preview tooltip.
    click_point_no_tick(
        &mut h.host,
        link_center.x,
        link_center.y,
        &mut h.now_ms,
        &metrics,
    );
    let dl_tip = h.host.draw_list(h.now_ms, &metrics);
    let tip_texts: Vec<&str> = dl_tip
        .texts()
        .filter(|t| t.widget == ITEM_LINK_TOOLTIP_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        tip_texts.contains(&weapon_name.as_str()),
        "Clicking item link must render ITEM_LINK_TOOLTIP_DRAW_TAG with template name; got {tip_texts:?}"
    );
    assert!(
        tip_texts.iter().any(|t| {
            t.starts_with("Ngoại công:")
                || t.starts_with("Nội công:")
                || t.starts_with("Nặng:")
                || t.starts_with("Giá:")
                || t.starts_with("Cần:")
        }),
        "Chat item-link tooltip must use shared Vietnamese template preview; got {tip_texts:?}"
    );
    assert!(
        !tip_texts
            .iter()
            .any(|t| t.starts_with("Template:") || t.starts_with("Required Level:")),
        "Chat item-link tooltip must not emit legacy English debug lines; got {tip_texts:?}"
    );

    // Clicking elsewhere dismisses the tooltip.
    click_point_no_tick(&mut h.host, 10, 10, &mut h.now_ms, &metrics);
    let dl_after = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        !dl_after
            .texts()
            .any(|t| t.widget == ITEM_LINK_TOOLTIP_DRAW_TAG),
        "Clicking outside item link must dismiss active tooltip"
    );
}

#[test]
fn s2c_show_chat_mode_2_renders_top_news_marquee() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping news marquee test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
            2,
            0x00A6_FFCA,
            "<color=Gold>Server maintenance in 5 minutes</color>",
        )),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let news_screen = news_message_screen(&h.host);
    let dl = build_draw_list_at(&news_screen.tree, h.now_ms);
    let marquee_text = dl
        .texts()
        .find(|text| text.widget == news_screen.root)
        .expect("S2C 0x28 (mode 2) must render the news HUD root");
    assert_eq!(
        marquee_text.text.as_ref(),
        "Server maintenance in 5 minutes"
    );
    assert_eq!(marquee_text.color, [166, 255, 202]);
    assert_eq!(marquee_text.font, 14);
    assert_eq!(marquee_text.rect, RectI::new(200, 38, 400, 16));
    assert!(h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .any(|text| text == marquee_text));
}

fn news_message_screen(host: &ScreenHost) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == LEGACY_NEWS_MESSAGE_HASH)
        .expect("legacy news HUD mounted")
}

#[test]
fn kui_news_message_spawns_hidden_when_empty() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping empty news HUD test: data dir not found");
        return;
    };
    let h = enter_legacy_economy_world(&data_dir);
    let news_screen = news_message_screen(&h.host);
    assert_eq!(news_screen.layer, ScreenLayer::Hud);
    let root = news_screen
        .tree
        .widget(news_screen.root)
        .expect("news HUD root");
    assert!(root.flags.contains(WidgetFlags::HIDDEN));
    assert!(!build_draw_list_at(&news_screen.tree, h.now_ms)
        .texts()
        .any(|text| text.widget == news_screen.root));
}

#[test]
fn kui_news_message_renders_s2c_news_without_synthetic_marquee() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping news HUD rendering test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(2, 0x00A6_FFCA, "Test news")),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let news_screen = news_message_screen(&h.host);
    let root = news_screen
        .tree
        .widget(news_screen.root)
        .expect("news HUD root");
    assert!(!root.flags.contains(WidgetFlags::HIDDEN));
    let screen_dl = build_draw_list_at(&news_screen.tree, h.now_ms);
    let mut news_texts = screen_dl
        .texts()
        .filter(|text| text.widget == news_screen.root);
    let text = news_texts.next().expect("news HUD text");
    assert_eq!(text.text.as_ref(), "Test news");
    assert_eq!(text.h_align, 1);
    assert!(news_texts.next().is_none());
    let dl = h.host.draw_list(h.now_ms, &metrics);
    assert_eq!(dl.texts().filter(|candidate| *candidate == text).count(), 1);
    assert!(!dl
        .items
        .iter()
        .any(|item| item.widget() == WidgetId::new(u32::MAX, 6)));

    h.now_ms += NEWS_SHOW_DURATION_MS as u32;
    h.host.tick(h.now_ms);
    let news_screen = news_message_screen(&h.host);
    let root = news_screen
        .tree
        .widget(news_screen.root)
        .expect("news HUD root");
    assert!(root.flags.contains(WidgetFlags::HIDDEN));

    let long_news =
        "Server maintenance will begin in five minutes. Please find a safe place to log out.";
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(2, 0x00A6_FFCA, long_news)),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let news_screen = news_message_screen(&h.host);
    let dl = build_draw_list_at(&news_screen.tree, h.now_ms);
    let text = dl
        .texts()
        .find(|text| text.widget == news_screen.root)
        .expect("long news HUD text");
    assert_eq!(text.text.as_ref(), long_news);
    assert_eq!(text.h_align, 0);
}

#[test]
fn filter_tab_click_does_not_raise_overlapping_screen_behind_chat() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping filter-tab overlap test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Tổ".to_string(),
            channel_id: 2,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "TeamMate".to_string(),
            channel_id: 2,
            message: "team-line-overlap".to_string(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Alice".to_string(),
            message: "whisper-line-overlap".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    // Open F3, then click an unobstructed non-opening PlayerBar child button:
    // Chat is in ScreenLayer::Hud and must remain strictly below F3.
    press_key(&mut h.host, AppKeyCode::F3, &mut h.now_ms, &metrics);
    let chat_click_pt = {
        let chat = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy chat open");
        let f3 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("F3 open");
        [
            "BtnMotionState_Run",
            "BtnFightMode_Normal",
            "BtnBiaoQing",
            "BtnZhiTiDongZhuo",
        ]
        .into_iter()
        .find_map(|name| {
            let id = chat.tree.find(name)?;
            let center = chat.tree.widget(id)?.absolute.center();
            (chat.tree.hit_test(center).is_some() && f3.tree.hit_test(center).is_none())
                .then_some(center)
        })
        .expect("unobstructed non-opening PlayerBar child button")
    };
    click_point_no_tick(
        &mut h.host,
        chat_click_pt.x,
        chat_click_pt.y,
        &mut h.now_ms,
        &metrics,
    );

    let z_order = |host: &ScreenHost, hash: u32| -> usize {
        host.shell()
            .screens()
            .iter()
            .position(|s| s.hash == hash)
            .expect("screen open")
    };
    assert!(
        z_order(&h.host, LEGACY_CHAT_PANEL_HASH) < z_order(&h.host, LEGACY_F3_FRAME_HASH),
        "Chat HUD must remain strictly below F3 after clicking unobstructed PlayerBar button"
    );

    let dl = h.host.draw_list(h.now_ms, &metrics);
    let whisper_tab_rect = dl
        .texts()
        .find(|t| t.text.as_ref() == "Mật")
        .expect("Mật filter tab rendered")
        .rect;
    let tab_pt = whisper_tab_rect.center();

    // Confirm F3 overlaps the Mật filter tab point inside the legacy chat panel.
    let f3_hits_tab = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("F3 open")
        .tree
        .hit_test(tab_pt)
        .is_some();
    assert!(
        f3_hits_tab,
        "Legacy F3 must overlap Mật filter tab point ({}, {}) to verify occlusion",
        tab_pt.x, tab_pt.y
    );

    // Clicking the overlapped Mật filter tab is blocked by F3; chat filter must stay unchanged.
    click_point_no_tick(&mut h.host, tab_pt.x, tab_pt.y, &mut h.now_ms, &metrics);

    assert!(
        z_order(&h.host, LEGACY_CHAT_PANEL_HASH) < z_order(&h.host, LEGACY_F3_FRAME_HASH),
        "F3 must remain above Chat after clicking the overlapped area"
    );
    let dl_after = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_after
            .texts()
            .any(|t| t.text.contains("team-line-overlap")),
        "Overlapped click must be blocked by F3 instead of switching Chat to Mật filter"
    );
    assert!(dl_after
        .texts()
        .any(|t| t.text.contains("whisper-line-overlap")));

    // Clicking an unobstructed area on the Chat+PlayerBar HUD still interacts without raising Chat over F3.
    let btn_dao_ju_pt = {
        let chat = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy chat open");
        let id = chat.tree.find("BtnDaoJu").expect("BtnDaoJu");
        chat.tree
            .widget(id)
            .expect("BtnDaoJu widget")
            .absolute
            .center()
    };
    let f3_hits_btn = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("F3 open")
        .tree
        .hit_test(btn_dao_ju_pt)
        .is_some();
    assert!(
        !f3_hits_btn,
        "BtnDaoJu ({}, {}) must be unobstructed by F3",
        btn_dao_ju_pt.x, btn_dao_ju_pt.y
    );
    click_point_no_tick(
        &mut h.host,
        btn_dao_ju_pt.x,
        btn_dao_ju_pt.y,
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH),
        "Clicking unobstructed BtnDaoJu on Chat+PlayerBar must still open F4"
    );
    assert!(
        z_order(&h.host, LEGACY_CHAT_PANEL_HASH) < z_order(&h.host, LEGACY_F3_FRAME_HASH),
        "Interacting with unobstructed Chat must never raise Chat above F3"
    );
    assert!(
        z_order(&h.host, LEGACY_CHAT_PANEL_HASH) < z_order(&h.host, LEGACY_F4_INVENTORY_HASH),
        "Interacting with unobstructed Chat must never raise Chat above F4"
    );

    // Close F3 so the Mật filter tab is now unobstructed while F4 remains open; clicking Mật
    // must switch the filter without raising Chat above F4.
    press_key(&mut h.host, AppKeyCode::F3, &mut h.now_ms, &metrics);
    click_point_no_tick(&mut h.host, tab_pt.x, tab_pt.y, &mut h.now_ms, &metrics);
    assert!(
        z_order(&h.host, LEGACY_CHAT_PANEL_HASH) < z_order(&h.host, LEGACY_F4_INVENTORY_HASH),
        "Clicking an unobstructed chat filter tab must never raise Chat above F4"
    );
    let dl_filtered = h.host.draw_list(h.now_ms, &metrics);
    assert!(dl_filtered
        .texts()
        .any(|t| t.text.contains("whisper-line-overlap")));
    assert!(!dl_filtered
        .texts()
        .any(|t| t.text.contains("team-line-overlap")));
}

fn ctrl_arrow(host: &mut ScreenHost, arrow: WinitKeyCode, now_ms: &mut u32, metrics: &FontMetrics) {
    *now_ms += 10;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(arrow),
        ElementState::Pressed,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(arrow),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    *now_ms += 5;
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        *now_ms,
        metrics,
    );
    host.tick(*now_ms);
}

#[test]
fn cycle_channel_includes_recent_whispers_and_prefills_slash_prefix() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping channel-cycle whisper test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Gần".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Tổ".to_string(),
            channel_id: 2,
            cost: 0,
            flag: 0,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Alice".to_string(),
            message: "ping".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .chat_view()
            .recent_whispers,
        vec!["Alice".to_string()]
    );

    // BtnPinDao cycles channel 1 -> channel 2 -> whisper "Alice" (prefills "/Alice ").
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "");

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert!(h.host.shell().has_focused_edit());
    assert_eq!(read_chat_input(&h.host), "/Alice ");

    // Cycling past the whisper wraps back to channel 1 and clears untouched "/Alice ".
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "");

    // Ctrl+ArrowDown cycles channel 1 -> channel 2 -> "/Alice "; user-edited text stays intact on wrap.
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "");

    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice ");

    commit_text(&mut h.host, "hello", &mut h.now_ms, &metrics);
    assert_eq!(read_chat_input(&h.host), "/Alice hello");

    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice hello");

    // Ctrl+ArrowUp wraps backward from channel 1 directly to "Alice" while preserving draft body.
    ctrl_arrow(&mut h.host, WinitKeyCode::ArrowUp, &mut h.now_ms, &metrics);
    assert_eq!(read_chat_input(&h.host), "/Alice hello");

    // Sending "/Alice hello" dispatches whisper and clears input + whisper cycle cursor.
    h.now_ms = h.now_ms.saturating_add(1_500);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "hello"
        ))
        .is_some(),
        "Preserved whisper draft must still send as Whisper to Alice"
    );
    assert_eq!(read_chat_input(&h.host), "");

    // Untouched backward wrap prefills "/Alice ", and ArrowDown clears it on return to channel 1.
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    ctrl_arrow(&mut h.host, WinitKeyCode::ArrowUp, &mut h.now_ms, &metrics);
    assert_eq!(read_chat_input(&h.host), "/Alice ");
    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "");

    // Verify active channel really wrapped back to channel 1.
    h.now_ms = h.now_ms.saturating_add(3_500);
    commit_text(&mut h.host, "back on nearby", &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "back on nearby"
        ))
        .is_some(),
        "Wrapping past recent_whispers must return active channel to channel 1"
    );

    // Channel-tab click clears untouched auto-prefilled "/Alice " so next message routes to clicked channel.
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    ctrl_arrow(&mut h.host, WinitKeyCode::ArrowUp, &mut h.now_ms, &metrics);
    assert_eq!(read_chat_input(&h.host), "/Alice ");
    let tab_pt = first_channel_tab_center(&h.host);
    click_point_no_tick(&mut h.host, tab_pt.0, tab_pt.1, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert_eq!(
        read_chat_input(&h.host),
        "",
        "Clicking a channel tab must clear an untouched auto-prefilled whisper prefix"
    );
    h.now_ms = h.now_ms.saturating_add(3_500);
    if !h.host.shell().has_focused_edit() {
        press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    }
    commit_text(&mut h.host, "tab routed", &mut h.now_ms, &metrics);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "tab routed"
        ))
        .is_some(),
        "Message after clicking channel tab must route to channel 1, not whisper Alice"
    );
}

fn first_channel_tab_center(host: &ScreenHost) -> (i32, i32) {
    let chat = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("legacy Chat 0x181bce67 mounted");
    let root = chat.tree.widget(chat.root).expect("chat root").absolute;
    (root.x + 14 + 16, root.y + 150 + 9)
}

#[test]
fn cycle_channel_preserves_draft_on_whisper_switches_and_handles_whispers_only() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping whisper-cycle draft test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Whispers-only (no subscribed channels): single whisper selects "/Alice " once and repeat is a no-op.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Alice".to_string(),
            message: "ping".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice ");

    commit_text(&mut h.host, "solo", &mut h.now_ms, &metrics);
    assert_eq!(read_chat_input(&h.host), "/Alice solo");

    // Repeating cycle on a lone whisper must not overwrite user-typed draft.
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice solo");

    // Add second whisper ("Bob"): recent_whispers == ["Bob", "Alice"].
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "Bob".to_string(),
            message: "pong".to_string(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .chat_view()
            .recent_whispers,
        vec!["Bob".to_string(), "Alice".to_string()]
    );

    // Send current whisper to reset edit and cycle cursor; sending to Alice moves Alice to front: ["Alice", "Bob"].
    h.now_ms = h.now_ms.saturating_add(1_500);
    if !h.host.shell().has_focused_edit() {
        press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    }
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::Whisper { target, message })
                if target == "Alice" && message == "solo"
        ))
        .is_some()
    );
    assert_eq!(read_chat_input(&h.host), "");
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .chat_view()
            .recent_whispers,
        vec!["Alice".to_string(), "Bob".to_string()]
    );

    // Still whispers-only with 2 entries: first forward cycle must select index 0 ("Alice"), then index 1 ("Bob").
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice ");
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnPinDao",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Bob ");

    // Subscribe channel 1 and click its tab: untouched "/Bob " must clear.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Gần".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let tab_pt = first_channel_tab_center(&h.host);
    click_point_no_tick(&mut h.host, tab_pt.0, tab_pt.1, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert_eq!(read_chat_input(&h.host), "");

    // Channel -> Whisper preserves plain draft body.
    if !h.host.shell().has_focused_edit() {
        press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    }
    commit_text(&mut h.host, "hello world", &mut h.now_ms, &metrics);
    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Alice hello world");

    // Whisper -> Whisper swaps leading "/Alice " to "/Bob " while preserving "hello world".
    ctrl_arrow(
        &mut h.host,
        WinitKeyCode::ArrowDown,
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(read_chat_input(&h.host), "/Bob hello world");

    // Channel-tab click preserves user-typed draft (does not wipe "/Bob hello world").
    click_point_no_tick(&mut h.host, tab_pt.0, tab_pt.1, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert_eq!(read_chat_input(&h.host), "/Bob hello world");
}
