#[allow(dead_code)]
mod economy_legacy_common;

use std::path::Path;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir,
    press_key, wait_for_c2s, LegacyEconomyHarness, LOCAL_DW_ID, PARTNER_DW_ID,
};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::ItemKey;
use jx2_protocol::{
    C2sInteractiveApply, C2sInteractiveClean, ClientPacket, S2cChatChannel, ServerPacket,
};
use jx2_screens::host::{
    ITEM_LINK_TOOLTIP_DRAW_TAG, LEGACY_CHAT_PANEL_HASH, LEGACY_FACE_SELECTOR_HASH,
    LEGACY_PLAYER_INTERACT_HASH,
};
use jx2_social::GestureButtonEntry;
use jx2_ui::render::{FontMetrics, SpriteKey};
use jx2_ui::{PointI, RectI};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

fn configure_emote_tables(h: &mut LegacyEconomyHarness, data_dir: &Path) {
    let client_root = data_dir.parent().unwrap_or(data_dir);
    let mut vfs = VirtualFileSystem::new(client_root, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "ui.pak"] {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    h.host
        .world_session_mut()
        .expect("world session attached")
        .configure_social_tables_from_vfs(&vfs);
}

fn chat_input_value(h: &LegacyEconomyHarness) -> String {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
        .expect("chat panel open");
    let id = screen.tree.find("InputEdit").expect("InputEdit widget");
    screen.edit_value(id).to_owned()
}

fn click_point_and_tick(
    host: &mut jx2_screens::host::ScreenHost,
    now_ms: &mut u32,
    metrics: &FontMetrics,
    pt: PointI,
) {
    click_point_no_tick(host, pt.x, pt.y, now_ms, metrics);
    *now_ms += 16;
    host.tick(*now_ms);
}

fn drawn_texts(h: &LegacyEconomyHarness) -> Vec<String> {
    let metrics = FontMetrics::new(&h.fonts);
    h.host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .map(|t| t.text.as_ref().to_owned())
        .collect()
}

#[test]
fn chat_hud_six_buttons_and_hidden_dropdowns_route_in_host() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping chat HUD emotes test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    configure_emote_tables(&mut h, &data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    {
        let session = h.host.world_session().expect("world session");
        let catalog = session.emote_catalog();
        assert_eq!(catalog.faces.len(), 159, "expected 159 PAK faces");
        assert_eq!(catalog.gestures.len(), 25, "expected 25 PAK gestures");
        assert!(
            catalog.emotion_actions.is_empty(),
            "emotion_actions table is unmounted"
        );
    }

    for i in 1..=12 {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                sender: String::new(),
                channel_id: 1,
                message: format!("msg-{i:02}"),
            }),
        );
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let texts_before = drawn_texts(&h);
    assert!(
        !texts_before.iter().any(|t| t.contains("msg-03")),
        "msg-03 must be hidden before SizeBtn: {texts_before:?}"
    );

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "SizeBtn",
        &mut h.now_ms,
        &metrics,
    );
    let texts_expanded = drawn_texts(&h);
    assert!(
        texts_expanded.iter().any(|t| t.contains("msg-03")),
        "msg-03 must appear after SizeBtn expands log: {texts_expanded:?}"
    );
    assert!(
        !texts_expanded.iter().any(|t| t.contains("msg-02")),
        "msg-02 must still be hidden after SizeBtn: {texts_expanded:?}"
    );

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "ChatRoom_Scroll_Btn",
        &mut h.now_ms,
        &metrics,
    );
    let texts_scrolled = drawn_texts(&h);
    assert!(
        texts_scrolled.iter().any(|t| t.contains("msg-02")),
        "msg-02 must appear after ChatRoom_Scroll_Btn: {texts_scrolled:?}"
    );
    assert!(
        !texts_scrolled.iter().any(|t| t.contains("msg-12")),
        "msg-12 must scroll out after ChatRoom_Scroll_Btn: {texts_scrolled:?}"
    );

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnFightMode_Normal",
        &mut h.now_ms,
        &metrics,
    );
    let pk_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::Pk(_))
    });
    assert!(
        pk_pkt.is_some(),
        "BtnFightMode_Normal must send C2S PK packet"
    );

    let local_key = h
        .host
        .world_session()
        .unwrap()
        .sim
        .world
        .local_player
        .expect("local player key");
    let run_before = h
        .host
        .world_session()
        .unwrap()
        .sim
        .world
        .get(local_key)
        .unwrap()
        .run_mode;
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnMotionState_Run",
        &mut h.now_ms,
        &metrics,
    );
    let run_after = h
        .host
        .world_session()
        .unwrap()
        .sim
        .world
        .get(local_key)
        .unwrap()
        .run_mode;
    assert_ne!(
        run_before, run_after,
        "BtnMotionState_Run must flip run_mode"
    );
}

#[test]
fn face_selector_gesture_popup_and_cancel_interact_wire_c2s_0x3d_0x3f() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping chat face selector test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    configure_emote_tables(&mut h, &data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let (face0_text, face0_key, face42_key, expected_label, expected_kind) = {
        let catalog = h.host.world_session().unwrap().emote_catalog();
        (
            catalog.faces[0].text.clone(),
            SpriteKey::new(jx2_vfs::hash_bytes(&catalog.faces[0].spr_raw), 0),
            SpriteKey::new(jx2_vfs::hash_bytes(&catalog.faces[42].spr_raw), 0),
            catalog.gestures[0].tip.as_str().to_owned(),
            catalog.gestures[0].action_index as i8,
        )
    };

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBiaoQing",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FACE_SELECTOR_HASH),
        "BtnBiaoQing must open KUiFaceSelector 0xd210_026c"
    );

    click_widget(
        &mut h.host,
        LEGACY_FACE_SELECTOR_HASH,
        "btnJianTouXia",
        &mut h.now_ms,
        &metrics,
    );
    let page1_quads: Vec<SpriteKey> = h
        .host
        .draw_list(h.now_ms, &metrics)
        .quads()
        .map(|q| q.key)
        .collect();
    assert!(
        page1_quads.contains(&face42_key),
        "btnJianTouXia must advance to page 1 containing face[42] sprite"
    );

    click_widget(
        &mut h.host,
        LEGACY_FACE_SELECTOR_HASH,
        "btnJianTouShang",
        &mut h.now_ms,
        &metrics,
    );
    let page0_quads: Vec<SpriteKey> = h
        .host
        .draw_list(h.now_ms, &metrics)
        .quads()
        .map(|q| q.key)
        .collect();
    assert!(
        page0_quads.contains(&face0_key),
        "btnJianTouShang must return to page 0 containing face[0] sprite"
    );

    click_point_and_tick(&mut h.host, &mut h.now_ms, &metrics, PointI::new(309, 449));
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FACE_SELECTOR_HASH),
        "selecting face cell must close KUiFaceSelector"
    );
    assert!(
        chat_input_value(&h).contains(&face0_text),
        "InputEdit must contain {:?}, got {:?}",
        face0_text,
        chat_input_value(&h)
    );

    assert!(
        h.host
            .world_session_mut()
            .unwrap()
            .sim
            .world
            .select_entity_by_dw_id(PARTNER_DW_ID),
        "must select PARTNER_DW_ID"
    );

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnZhiTiDongZhuo",
        &mut h.now_ms,
        &metrics,
    );
    let gesture_pt = h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .find(|t| t.text.as_ref() == expected_label)
        .expect("gesture cell 0 label drawn")
        .rect
        .center();
    click_point_and_tick(&mut h.host, &mut h.now_ms, &metrics, gesture_pt);

    let apply_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::InteractiveApply(_))
    });
    assert_eq!(
        apply_pkt,
        Some(ClientPacket::InteractiveApply(C2sInteractiveApply {
            kind: expected_kind,
            target_id: PARTNER_DW_ID,
        })),
        "gesture cell 0 must emit C2S 0x3d InteractiveApply"
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PLAYER_INTERACT_HASH),
        "LEGACY_PLAYER_INTERACT_HASH must open after InteractiveApply"
    );

    click_widget(
        &mut h.host,
        LEGACY_PLAYER_INTERACT_HASH,
        "btnClose",
        &mut h.now_ms,
        &metrics,
    );
    let clean_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::InteractiveClean(_))
    });
    assert_eq!(
        clean_pkt,
        Some(ClientPacket::InteractiveClean(C2sInteractiveClean)),
        "btnClose must emit C2S 0x3f InteractiveClean"
    );
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PLAYER_INTERACT_HASH),
        "btnClose must close LEGACY_PLAYER_INTERACT_HASH"
    );
}

#[test]
fn face_and_gesture_mouse_down_do_not_fall_through_to_overlapping_panels() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping chat face/gesture fallthrough test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    configure_emote_tables(&mut h, &data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let orig_catalog = h.host.world_session().unwrap().emote_catalog().clone();
    let face0_text = orig_catalog.faces[0].text.clone();

    for (name, id) in [("Nearby", 1u32), ("World", 2u32)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
                channel_name: name.to_string(),
                channel_id: id,
                cost: 0,
                flag: 0,
            }),
        );
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (nearby_tab_rect, world_tab_center) = {
        let draw = h.host.draw_list(h.now_ms, &metrics);
        let nearby = draw
            .texts()
            .find(|t| t.text.as_ref() == "Nearby")
            .expect("Nearby channel tab drawn")
            .rect;
        let world = draw
            .texts()
            .find(|t| t.text.as_ref() == "World")
            .expect("World channel tab drawn")
            .rect
            .center();
        (nearby, world)
    };
    assert!(nearby_tab_rect.y >= 504 && nearby_tab_rect.y < 523);
    assert!(world_tab_center.y >= 504 && world_tab_center.y < 523);

    // (a1) Gesture cell overlapping Nearby channel tab must not fall through to hit_channel_tab
    // and wipe the status_banner set by apply_chat_button_action.
    assert!(h
        .host
        .world_session_mut()
        .unwrap()
        .sim
        .world
        .select_entity_by_dw_id(LOCAL_DW_ID));
    let mut need_other_catalog = orig_catalog.clone();
    need_other_catalog.gestures = (0..25)
        .map(|i| GestureButtonEntry {
            button_index: i,
            action_index: i,
            tip: format!("TestNeedOtherGesture{i}"),
            spr: String::new(),
            spr_raw: Vec::new(),
            need_other: true,
        })
        .collect();
    h.host
        .world_session_mut()
        .unwrap()
        .set_emote_catalog(need_other_catalog);

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnZhiTiDongZhuo",
        &mut h.now_ms,
        &metrics,
    );
    let gesture_tab_pt = {
        let draw = h.host.draw_list(h.now_ms, &metrics);
        (0..25)
            .find_map(|i| {
                let label = format!("TestNeedOtherGesture{i}");
                let t = draw.texts().find(|t| t.text.as_ref() == label.as_str())?;
                let overlap = t.rect.intersect(&t.scissor).intersect(&nearby_tab_rect);
                (!overlap.is_empty()).then(|| overlap.center())
            })
            .expect("a 25-gesture cell visible scissor must overlap Nearby channel tab")
    };
    h.now_ms += 16;
    let down_res = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (gesture_tab_pt.x as f32, gesture_tab_pt.y as f32),
        },
        h.now_ms,
        &metrics,
    );
    assert!(down_res.consumed && down_res.redraw);
    assert!(
        drawn_texts(&h)
            .iter()
            .any(|t| t == "Select a player target first."),
        "gesture click over Nearby channel tab must keep status_banner instead of wiping via hit_channel_tab (pt={gesture_tab_pt:?}, texts={:?})",
        drawn_texts(&h),
    );

    // (a2) Gesture cell overlapping Nearby channel tab must not switch active_channel_id away from World (2).
    let mut non_other_catalog = orig_catalog.clone();
    non_other_catalog.gestures = (0..25)
        .map(|i| GestureButtonEntry {
            button_index: i,
            action_index: 42,
            tip: format!("TestNonOtherGesture{i}"),
            spr: String::new(),
            spr_raw: Vec::new(),
            need_other: false,
        })
        .collect();
    h.host
        .world_session_mut()
        .unwrap()
        .set_emote_catalog(non_other_catalog);

    click_point_and_tick(&mut h.host, &mut h.now_ms, &metrics, world_tab_center);
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnZhiTiDongZhuo",
        &mut h.now_ms,
        &metrics,
    );
    let (overlapping_pt, overlapping_label) = {
        let draw = h.host.draw_list(h.now_ms, &metrics);
        (0..25)
            .find_map(|i| {
                let label = format!("TestNonOtherGesture{i}");
                let t = draw.texts().find(|t| t.text.as_ref() == label.as_str())?;
                let overlap = t.rect.intersect(&t.scissor).intersect(&nearby_tab_rect);
                (!overlap.is_empty()).then(|| (overlap.center(), label))
            })
            .expect("a 25-gesture cell visible scissor must overlap Nearby channel tab")
    };

    click_point_and_tick(&mut h.host, &mut h.now_ms, &metrics, overlapping_pt);
    assert!(chat_input_value(&h).contains(&overlapping_label));

    h.now_ms += 3_500;
    press_key(&mut h.host, AppKeyCode::Enter, &mut h.now_ms, &metrics);
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| matches!(
            pkt,
            ClientPacket::ExtendChat(jx2_protocol::C2sExtendChat::ChannelSay { channel_id: 2, message, .. })
                if message == &overlapping_label
        ))
        .is_some(),
        "gesture click over Nearby tab must preserve active_channel_id = 2"
    );

    // (b) Face cell MouseDown on KUiFaceSelector (0xd210_026c) still runs pre-chain cleanup
    // (active_item_link_tooltip.take()), consumes the click, closes 0xd210_026c, inserts the
    // face token, and does not fall through to world left-click movement.
    h.host
        .world_session_mut()
        .unwrap()
        .set_emote_catalog(orig_catalog);
    let (genre, detail, particular, item_name) = {
        let catalog = h
            .host
            .world_session()
            .unwrap()
            .item_catalog()
            .expect("item catalog loaded");
        (0u8..15)
            .find_map(|detail| {
                (1u16..200).find_map(|particular| {
                    let key = ItemKey {
                        genre: 0,
                        detail,
                        particular,
                    };
                    let tpl = catalog.get(key)?;
                    (!tpl.name().is_empty())
                        .then(|| (key.genre, key.detail, key.particular, tpl.name().to_owned()))
                })
            })
            .expect("weapon ItemKey in ItemCatalog")
    };
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Smith".to_string(),
            channel_id: 1,
            message: format!("Check <item={genre},{detail},{particular}>[{item_name}]</item> now"),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnBiaoQing",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FACE_SELECTOR_HASH),
        "BtnBiaoQing must open KUiFaceSelector"
    );

    // Click the chat item link (left of 0xd210_026c) so active_item_link_tooltip is open while
    // KUiFaceSelector remains open.
    let item_link_pt = h
        .host
        .draw_list(h.now_ms, &metrics)
        .texts()
        .find(|t| t.text.contains(&item_name))
        .expect("item link text drawn in chat log")
        .rect
        .center();
    click_point_and_tick(&mut h.host, &mut h.now_ms, &metrics, item_link_pt);
    assert!(
        h.host
            .draw_list(h.now_ms, &metrics)
            .texts()
            .any(|t| t.widget == ITEM_LINK_TOOLTIP_DRAW_TAG),
        "clicking chat item link must open active_item_link_tooltip"
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FACE_SELECTOR_HASH),
        "0xd210_026c must remain open after clicking chat item link outside its bounds"
    );

    let face_pt = {
        let fs = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_FACE_SELECTOR_HASH)
            .unwrap();
        let fs_root = fs.tree.widget(fs.root).unwrap().absolute;
        RectI::new(fs_root.x + 9, fs_root.y + 7, 20, 20).center()
    };

    while h.c2s_rx.try_recv().is_ok() {}
    h.now_ms += 16;
    let down_res = h.host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (face_pt.x as f32, face_pt.y as f32),
        },
        h.now_ms,
        &metrics,
    );
    assert!(
        down_res.consumed && down_res.redraw,
        "handled face cell click must set result.consumed and result.redraw"
    );
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_FACE_SELECTOR_HASH),
        "face cell MouseDown must close KUiFaceSelector"
    );
    assert!(
        chat_input_value(&h).contains(&face0_text),
        "face text must be inserted into InputEdit, got {:?}",
        chat_input_value(&h)
    );
    assert!(
        !h.host
            .draw_list(h.now_ms, &metrics)
            .texts()
            .any(|t| t.widget == ITEM_LINK_TOOLTIP_DRAW_TAG),
        "pre-chain active_item_link_tooltip.take() must still clear the tooltip on face cell MouseDown"
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let world_move_pkts: Vec<ClientPacket> = h
        .c2s_rx
        .try_iter()
        .filter(|pkt| {
            matches!(
                pkt,
                ClientPacket::NpcCommandSync(_) | ClientPacket::NpcImmedCommandSync(_)
            )
        })
        .collect();
    assert!(
        world_move_pkts.is_empty(),
        "handled face cell click must not fall through to world left-click movement: {world_move_pkts:?}"
    );
}
