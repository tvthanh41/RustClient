#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, click_widget_no_tick, enter_legacy_economy_world, legacy_data_dir, press_key,
    LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{ProtocolDispatcher, S2cTeamSync, ServerPacket};
use jx2_screens::host::{
    LEGACY_CHAT_PANEL_HASH, LEGACY_GUILD_PANEL_HASH, LEGACY_PARTY_HUD_HASH, LEGACY_PARTY_PANEL_HASH,
};
use jx2_ui::render::{build_draw_list_at, FontMetrics, SpriteKey};
use jx2_ui::tree::WidgetFlags;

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
        LOCAL_DW_ID,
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
