#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, click_widget_no_tick, enter_legacy_economy_world, feed_world_s2c,
    legacy_data_dir, press_key, type_ascii, wait_for_c2s, LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{
    C2sExtendChat, C2sNewTongHandler, ClientPacket, ProtocolDispatcher, S2cChatChannel,
    S2cTeamSync, S2cTradeStartSync, ServerPacket,
};
use jx2_screens::host::{
    LEGACY_CHAT_PANEL_HASH, LEGACY_F11_QUEST_FRAME_HASH, LEGACY_F5_FRAME_HASH,
    LEGACY_GUILD_PANEL_HASH, LEGACY_PARTY_HUD_HASH, LEGACY_PARTY_PANEL_HASH,
    LEGACY_TRADE_PANEL_HASH, LEGACY_WORLD_MAP_HASH,
};
use jx2_screens::options::LEGACY_SYSTEM_MENU_HASH;
use jx2_ui::render::{build_draw_list_at, FontMetrics, SpriteKey};
use jx2_ui::tree::WidgetFlags;
use jx2_ui::{LEGACY_F3_FRAME_HASH, LEGACY_F4_INVENTORY_HASH};

const LEGACY_HUD_FLAG_SPR_HASH: u32 = 0x21e0_5fac;
const LEGACY_HUD_IMAGE_BACK_SPR_HASH: u32 = 0x7aa8_b025;

fn fixed_cstr(buf: &mut Vec<u8>, text: &str, len: usize) {
    let mut slot = vec![0u8; len];
    let bytes = text.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    slot[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf.extend_from_slice(&slot);
}

fn party_frame(sub_cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(&ServerPacket::TeamSync(S2cTeamSync::new(
            sub_cmd,
            payload.to_vec(),
        )))
        .expect("encode S2cTeamSync")
        .to_vec()
}

fn party_snapshot(leader_dw_id: u32, loot_mode: u8, members: &[(u32, u8, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&leader_dw_id.to_le_bytes());
    body.extend_from_slice(&(members.len() as u32).to_le_bytes());
    body.push(loot_mode);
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
        fixed_cstr(&mut body, name, 21);
    }
    party_frame(5, &body)
}

#[test]
fn legacy_party_hud_hides_immediately_on_panel_open_without_tick() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let pkt = party_snapshot(
        PARTNER_DW_ID,
        0,
        &[
            (LOCAL_DW_ID, 2, "ThanhLong"),
            (PARTNER_DW_ID, 3, "KiemKhach"),
        ],
    );
    {
        let session = h.host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    // Baseline: Party HUD is visible and emits its sprites before opening any panel.
    {
        let hud = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .expect("legacy Party HUD 0x0fd376e4 mounted");
        assert!(
            !hud.tree
                .widget(hud.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0x0fd376e4 must be visible when party roster is non-empty"
        );
        let draw = h.host.draw_list(h.now_ms, &metrics);
        let keys = h.host.collect_active_sprite_keys(&draw);
        assert!(keys.contains(&SpriteKey::new(LEGACY_HUD_IMAGE_BACK_SPR_HASH, 0)));
        assert!(keys.contains(&SpriteKey::new(LEGACY_HUD_FLAG_SPR_HASH, 0)));
    }

    // Case 1: Press KeyP without calling tick() — 0x0fd376e4 must immediately emit 0 quads/text.
    h.now_ms += 16;
    let res = h.host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::KeyP,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_PARTY_PANEL_HASH));
    {
        let hud = h
            .host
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
            "0x0fd376e4 root must be HIDDEN immediately after KeyP without tick()"
        );
        let hud_draw = build_draw_list_at(&hud.tree, h.now_ms);
        assert!(
            hud_draw.quads().next().is_none() && hud_draw.texts().next().is_none(),
            "0x0fd376e4 tree must emit 0 quads and 0 texts after KeyP without tick()"
        );
        let draw = h.host.draw_list(h.now_ms, &metrics);
        let keys = h.host.collect_active_sprite_keys(&draw);
        assert!(
            !keys.contains(&SpriteKey::new(LEGACY_HUD_IMAGE_BACK_SPR_HASH, 0))
                && !keys.contains(&SpriteKey::new(LEGACY_HUD_FLAG_SPR_HASH, 0)),
            "0x0fd376e4 overlay must emit 0 sprites after KeyP without tick()"
        );
    }

    // Close Party panel via Escape without tick() — Party HUD must immediately become visible again.
    h.now_ms += 16;
    let esc = h.host.handle_input(
        &InputEvent::KeyDown {
            code: AppKeyCode::Escape,
            is_repeat: false,
        },
        h.now_ms,
        &metrics,
    );
    assert_eq!(esc.closed, Some(LEGACY_PARTY_PANEL_HASH));
    {
        let hud = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .unwrap();
        assert!(
            !hud.tree
                .widget(hud.root)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "0x0fd376e4 must be visible again after closing Party panel"
        );
    }

    // Case 2: Open Guild via BtnBangPai without calling tick() — 0x0fd376e4 must immediately hide.
    click_widget_no_tick(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "BtnBangPai must open legacy Guild 0xf428b83a"
    );
    {
        let hud = h
            .host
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
            "0x0fd376e4 root must be HIDDEN immediately after opening Guild without tick()"
        );
        let hud_draw = build_draw_list_at(&hud.tree, h.now_ms);
        assert!(
            hud_draw.quads().next().is_none() && hud_draw.texts().next().is_none(),
            "0x0fd376e4 tree must emit 0 quads and 0 texts after opening Guild without tick()"
        );
        let draw = h.host.draw_list(h.now_ms, &metrics);
        let keys = h.host.collect_active_sprite_keys(&draw);
        assert!(
            !keys.contains(&SpriteKey::new(LEGACY_HUD_IMAGE_BACK_SPR_HASH, 0))
                && !keys.contains(&SpriteKey::new(LEGACY_HUD_FLAG_SPR_HASH, 0)),
            "0x0fd376e4 overlay must emit 0 sprites after opening Guild without tick()"
        );
    }

    // Case 3: Direct public ScreenHost::toggle_guild_panel() and open_stall_manage() without tick().
    let hud_is_hidden = |host: &jx2_screens::host::ScreenHost| -> bool {
        let hud = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .expect("legacy Party HUD 0x0fd376e4 mounted");
        hud.tree
            .widget(hud.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN)
    };
    assert!(
        h.host.toggle_guild_panel(),
        "toggle_guild_panel closes Guild"
    );
    assert!(
        !hud_is_hidden(&h.host),
        "0x0fd376e4 must flip back to visible immediately after toggle_guild_panel() closes Guild"
    );
    assert!(
        h.host.toggle_guild_panel(),
        "toggle_guild_panel opens Guild"
    );
    assert!(
        hud_is_hidden(&h.host),
        "0x0fd376e4 must flip to HIDDEN immediately after toggle_guild_panel() opens Guild"
    );
    assert!(
        h.host.toggle_guild_panel(),
        "toggle_guild_panel closes Guild again"
    );
    assert!(
        !hud_is_hidden(&h.host),
        "0x0fd376e4 must flip back to visible immediately after toggle_guild_panel() closes Guild"
    );

    assert!(
        h.host.open_stall_manage(),
        "open_stall_manage opens Stall Manage"
    );
    assert!(
        hud_is_hidden(&h.host),
        "0x0fd376e4 must flip to HIDDEN immediately after open_stall_manage() opens Stall Manage"
    );
    assert!(
        h.host.open_stall_manage(),
        "open_stall_manage closes Stall Manage"
    );
    assert!(
        !hud_is_hidden(&h.host),
        "0x0fd376e4 must flip back to visible immediately after open_stall_manage() closes Stall Manage"
    );
}

#[test]
fn legacy_party_non_leader_loot_radios_are_disabled() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Seed Member state (PARTNER_DW_ID is leader, loot_mode = 0 Individual so BtnGoodsShare is unchecked).
    let pkt = party_snapshot(
        PARTNER_DW_ID,
        0,
        &[
            (PARTNER_DW_ID, 3, "KiemKhach"),
            (LOCAL_DW_ID, 2, "ThanhLong"),
        ],
    );
    {
        let session = h.host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    press_key(&mut h.host, AppKeyCode::KeyP, &mut h.now_ms, &metrics);
    while h.c2s_rx.try_recv().is_ok() {}

    // Member state: all loot radios must be DISABLED and clicking BtnGoodsShare emits 0 packets.
    let member_checked_before = {
        let party = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .expect("legacy Party Manage 0xff78f807");
        for name in [
            "BtnGoodsIndividual",
            "BtnGoodsLeader",
            "BtnGoodsInOrder",
            "BtnGoodsShare",
        ] {
            let id = party.tree.find(name).expect(name);
            assert!(
                party
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::DISABLED),
                "{name} must be DISABLED in Member state"
            );
        }
        let share_id = party.tree.find("BtnGoodsShare").unwrap();
        party
            .tree
            .widget(share_id)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED)
    };
    assert!(!member_checked_before);

    click_widget(
        &mut h.host,
        LEGACY_PARTY_PANEL_HASH,
        "BtnGoodsShare",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "Clicking disabled BtnGoodsShare in Member state must emit 0 outbound packets"
    );
    {
        let party = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .unwrap();
        let share_id = party.tree.find("BtnGoodsShare").unwrap();
        assert_eq!(
            party
                .tree
                .widget(share_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            member_checked_before,
            "BtnGoodsShare CHECKED state must not change in Member state"
        );
    }

    // Closed state: loot radios remain DISABLED and clicking BtnGoodsShare emits 0 packets.
    {
        let session = h.host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&party_frame(3, &[])));
        let _ = session.drain_outbound_packets();
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    while h.c2s_rx.try_recv().is_ok() {}

    let closed_checked_before = {
        let party = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .unwrap();
        let share_id = party.tree.find("BtnGoodsShare").unwrap();
        let flags = party.tree.widget(share_id).unwrap().flags;
        assert!(
            flags.contains(WidgetFlags::DISABLED),
            "BtnGoodsShare must be DISABLED in Closed state"
        );
        flags.contains(WidgetFlags::CHECKED)
    };
    click_widget(
        &mut h.host,
        LEGACY_PARTY_PANEL_HASH,
        "BtnGoodsShare",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.c2s_rx.try_recv().is_err(),
        "Clicking disabled BtnGoodsShare in Closed state must emit 0 outbound packets"
    );
    {
        let party = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .unwrap();
        let share_id = party.tree.find("BtnGoodsShare").unwrap();
        assert_eq!(
            party
                .tree
                .widget(share_id)
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            closed_checked_before,
            "BtnGoodsShare CHECKED state must not change in Closed state"
        );
    }
}

fn guild_sync(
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
    fixed_cstr(&mut buf, tong_name, 32);
    fixed_cstr(&mut buf, tong_title, 32);
    buf
}

#[test]
fn legacy_chat_recall_ring_and_enter_to_send() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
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
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle { channel_id: 1, .. })
        ))
        .is_some(),
        "NotifyChannelId for Nearby must emit ChannelCostToggle"
    );
    while h.c2s_rx.try_recv().is_ok() {}

    // Send two messages using Enter to focus and Enter to send (advancing past the 1s send cooldown).
    for msg in ["First line", "Second line"] {
        h.now_ms = h.now_ms.saturating_add(1200);
        press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
        assert!(
            h.host.shell().has_focused_edit(),
            "Enter must focus legacy Chat InputEdit"
        );
        type_ascii(&mut h.host, msg, &mut h.now_ms, &metrics);
        press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
        assert!(
            wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
                pkt,
                ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                    channel_id: 1,
                    message,
                    ..
                }) if message == msg
            ))
            .is_some(),
            "Enter-to-send must emit ChannelSay({msg:?})"
        );
    }

    // Refocus InputEdit and step through the recall ring with ArrowUp / ArrowDown.
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(h.host.shell().has_focused_edit());

    let read_input = |host: &jx2_screens::host::ScreenHost| -> String {
        let chat = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("legacy Chat 0x181bce67");
        let id = chat.tree.find("InputEdit").expect("InputEdit");
        chat.edit_value(id).to_string()
    };

    press_key(&mut h.host, AppKeyCode::ArrowUp, &mut h.now_ms, &metrics);
    assert_eq!(read_input(&h.host), "Second line");

    press_key(&mut h.host, AppKeyCode::ArrowUp, &mut h.now_ms, &metrics);
    assert_eq!(read_input(&h.host), "First line");

    press_key(&mut h.host, AppKeyCode::ArrowDown, &mut h.now_ms, &metrics);
    assert_eq!(read_input(&h.host), "Second line");

    while h.c2s_rx.try_recv().is_ok() {}
    h.now_ms = h.now_ms.saturating_add(1200);
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                channel_id: 1,
                message,
                ..
            }) if message == "Second line"
        ))
        .is_some(),
        "Enter after recall must re-send recalled message"
    );
}

#[test]
fn legacy_chat_btn_bang_pai_and_btn_zu_dui_toggle_panels() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "Guild panel must start closed"
    );
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "First BtnBangPai click must open LEGACY_GUILD_PANEL_HASH"
    );
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "Second BtnBangPai click must close LEGACY_GUILD_PANEL_HASH"
    );

    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "Party panel must start closed"
    );
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnZuDui",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "First BtnZuDui click must open LEGACY_PARTY_PANEL_HASH"
    );
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnZuDui",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
        "Second BtnZuDui click must close LEGACY_PARTY_PANEL_HASH"
    );
}

#[test]
fn legacy_guild_btn_tong_exit_emits_leave_guild_in_member_summary() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    {
        let session = h.host.world_session_mut().unwrap();
        let pkt = guild_sync(LOCAL_DW_ID, 1, 0x1234_5678, 1, "ThienDiaHoi", "BangChu");
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBangPai",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_GUILD_PANEL_HASH),
        "BtnBangPai must open legacy Guild panel"
    );
    while h.c2s_rx.try_recv().is_ok() {}

    click_widget(
        &mut h.host,
        LEGACY_GUILD_PANEL_HASH,
        "Tab0/BtnTongExit",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::NewTongHandler(C2sNewTongHandler::LeaveGuild)
        ))
        .is_some(),
        "Tab0/BtnTongExit in MemberSummary must emit LeaveGuild (C2S 0x48)"
    );
}

#[test]
fn legacy_player_bar_shortcuts_toggle_f3_f4_f5_f11_and_system_menu() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let has_screen = |host: &jx2_screens::host::ScreenHost, hash: u32| {
        host.shell().screens().iter().any(|s| s.hash == hash)
    };

    for (btn, target_hash, label) in [
        ("BtnRoleInfo", LEGACY_F3_FRAME_HASH, "F3"),
        ("BtnDaoJu", LEGACY_F4_INVENTORY_HASH, "F4"),
        ("BtnSkill", LEGACY_F5_FRAME_HASH, "F5"),
        ("BtnRenWu", LEGACY_F11_QUEST_FRAME_HASH, "F11"),
    ] {
        assert!(
            !has_screen(&h.host, target_hash),
            "{label} must start closed"
        );
        click_widget(
            &mut h.host,
            LEGACY_CHAT_PANEL_HASH,
            btn,
            &mut h.now_ms,
            &metrics,
        );
        assert!(
            has_screen(&h.host, target_hash),
            "First {btn} click must open {label} ({target_hash:#010x})"
        );
        click_widget(
            &mut h.host,
            LEGACY_CHAT_PANEL_HASH,
            btn,
            &mut h.now_ms,
            &metrics,
        );
        assert!(
            !has_screen(&h.host, target_hash),
            "Second {btn} click must close {label} ({target_hash:#010x})"
        );
    }

    assert!(
        !has_screen(&h.host, LEGACY_SYSTEM_MENU_HASH),
        "System Menu must start closed"
    );
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnXiTong",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        has_screen(&h.host, LEGACY_SYSTEM_MENU_HASH),
        "BtnXiTong click must open LEGACY_SYSTEM_MENU_HASH"
    );
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        !has_screen(&h.host, LEGACY_SYSTEM_MENU_HASH),
        "Esc must close LEGACY_SYSTEM_MENU_HASH"
    );

    let chat_screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("LEGACY_CHAT_PANEL_HASH mounted");
    for (enabled_btn, expected_script) in [
        ("BtnHaoYou", "ChatToggleFriends()"),
        ("BtnMeridian", "ChatToggleMeridian()"),
    ] {
        let id = chat_screen
            .tree
            .find(enabled_btn)
            .unwrap_or_else(|| panic!("{enabled_btn} missing on LEGACY_CHAT_PANEL_HASH"));
        let w = chat_screen.tree.widget(id).unwrap();
        assert!(
            !w.flags.contains(WidgetFlags::DISABLED),
            "{enabled_btn} must be enabled (not DISABLED)"
        );
        assert_eq!(
            w.props.get_text("Script").as_deref(),
            Some(expected_script),
            "{enabled_btn} must bind {expected_script}"
        );
    }
}

#[test]
fn legacy_party_hud_hides_for_trade_f5_f11_and_world_map() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy social test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let pkt = party_snapshot(
        PARTNER_DW_ID,
        0,
        &[
            (LOCAL_DW_ID, 2, "ThanhLong"),
            (PARTNER_DW_ID, 3, "KiemKhach"),
        ],
    );
    {
        let session = h.host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&pkt));
        let _ = session.drain_outbound_packets();
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let has_screen = |host: &jx2_screens::host::ScreenHost, hash: u32| -> bool {
        host.shell().screens().iter().any(|s| s.hash == hash)
    };
    let hud_is_hidden = |host: &jx2_screens::host::ScreenHost| -> bool {
        let hud = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)
            .expect("legacy Party HUD 0x0fd376e4 mounted");
        hud.tree
            .widget(hud.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN)
    };

    assert!(
        !hud_is_hidden(&h.host),
        "0x0fd376e4 must start visible when party roster is non-empty"
    );

    for (key, target_hash, label) in [
        (AppKeyCode::F5, LEGACY_F5_FRAME_HASH, "F5 Skills"),
        (
            AppKeyCode::F11,
            LEGACY_F11_QUEST_FRAME_HASH,
            "F11 Quest Log",
        ),
        (AppKeyCode::KeyG, LEGACY_WORLD_MAP_HASH, "World Map"),
    ] {
        press_key(&mut h.host, key, &mut h.now_ms, &metrics);
        assert!(
            has_screen(&h.host, target_hash),
            "{label} ({target_hash:#010x}) must open"
        );
        assert!(
            hud_is_hidden(&h.host),
            "0x0fd376e4 must be HIDDEN while {label} is open"
        );

        press_key(&mut h.host, key, &mut h.now_ms, &metrics);
        assert!(
            !has_screen(&h.host, target_hash),
            "{label} ({target_hash:#010x}) must close"
        );
        assert!(
            !hud_is_hidden(&h.host),
            "0x0fd376e4 must be visible again after closing {label}"
        );
    }

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, PARTNER_DW_ID)),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        has_screen(&h.host, LEGACY_TRADE_PANEL_HASH),
        "Trade panel ({LEGACY_TRADE_PANEL_HASH:#010x}) must open on S2C 0x36"
    );
    assert!(
        hud_is_hidden(&h.host),
        "0x0fd376e4 must be HIDDEN while Trade is open"
    );

    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(
        !has_screen(&h.host, LEGACY_TRADE_PANEL_HASH),
        "Esc must close Trade panel"
    );
    assert!(
        !hud_is_hidden(&h.host),
        "0x0fd376e4 must be visible again after closing Trade"
    );
}
