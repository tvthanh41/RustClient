#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir,
    press_key, type_ascii, wait_for_c2s, LegacyEconomyHarness, LOCAL_DW_ID, PARTNER_DW_ID,
};

// Serializes mock game-server entry within this binary (economy_legacy_common parallel Disconnected flake).
static MOCK_SERVER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{
    C2sInteractiveClean, C2sInteractiveReply, C2sMasterPrentice, ClientPacket, MasterPrenticeNode,
    S2cInteractiveCleanSync, S2cInteractiveFlagSync, S2cInteractiveRequest, S2cInteractiveResponse,
    S2cMasterPrenticeSync, ServerPacket,
};
use jx2_screens::host::{interactive_prompt_rects, INTERACTIVE_PROMPT_DRAW_TAG};
use jx2_ui::render::FontMetrics;
use jx2_ui::{WidgetFlags, LEGACY_F3_FRAME_HASH};

fn f3_tab3_visible(h: &LegacyEconomyHarness) -> bool {
    h.host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .and_then(|s| s.tree.find("TabPage_3").and_then(|id| s.tree.widget(id)))
        .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN))
}

fn prompt_items_count(h: &LegacyEconomyHarness, metrics: &FontMetrics) -> usize {
    h.host
        .draw_list(h.now_ms, metrics)
        .items
        .iter()
        .filter(|item| item.widget() == INTERACTIVE_PROMPT_DRAW_TAG)
        .count()
}

#[test]
fn open_masterprentice_routes_to_f3_tab3_and_cdc80_refreshes_words() {
    let _guard = MOCK_SERVER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping R-12B Master-Prentice test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F9\", \"\", \"Open([[masterprentice]])\")\n",
        )
        .expect("apply shortcut ini");

    press_key(&mut h.host, AppKeyCode::F9, &mut h.now_ms, &metrics);
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F3_FRAME_HASH),
        "F9 Open([[masterprentice]]) must open LEGACY_F3_FRAME_HASH"
    );
    assert!(
        f3_tab3_visible(&h),
        "TabPage_3 must be visible after F9 open"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::FullTree {
            words: String::new(),
            root_name: String::new(),
            root: Box::new(MasterPrenticeNode::new(
                MasterPrenticeNode::FLAG_ENABLED,
                true,
            )),
        })),
    );
    for _ in 0..3 {
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        assert!(
            h.host
                .world_session()
                .expect("world session")
                .is_master_prentice_enabled(),
            "is_master_prentice_enabled() must remain true"
        );
        assert!(
            f3_tab3_visible(&h),
            "TabPage_3 must stay visible across ticks after MasterPrenticeSync"
        );
    }

    click_widget(
        &mut h.host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_EditMasterWords",
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "stale words", &mut h.now_ms, &metrics);
    {
        let f3 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("F3 screen open");
        let words_id = f3.tree.find("TabPage_3_EditMasterWords").unwrap();
        let non_edit_pt = f3
            .tree
            .find("TabPage_3_txtTaskContent")
            .and_then(|id| f3.tree.widget(id))
            .map(|w| w.absolute.center())
            .unwrap_or_else(|| {
                let page_id = f3.tree.find("TabPage_3").unwrap();
                let page = f3.tree.widget(page_id).unwrap();
                jx2_ui::PointI::new(page.absolute.x + 20, page.absolute.y + 20)
            });
        click_point_no_tick(
            &mut h.host,
            non_edit_pt.x,
            non_edit_pt.y,
            &mut h.now_ms,
            &metrics,
        );
        let f3 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("F3 screen open");
        assert_ne!(
            f3.edits().focused(),
            Some(words_id),
            "words edit must be unfocused"
        );
        assert!(
            f3.tree
                .widget(words_id)
                .unwrap()
                .props
                .get_text("$Text")
                .unwrap()
                .contains("stale words"),
            "stale text must remain in unfocused edit before CDC 0x80"
        );
    }

    assert_eq!(
        h.host
            .world_session()
            .expect("world session")
            .master_prentice_control_epoch(),
        0
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::MasterPrenticeSync(Box::new(S2cMasterPrenticeSync::Control {
            control_kind: 0x00,
            payload: vec![1, 2],
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    assert_eq!(
        h.host
            .world_session()
            .expect("world session")
            .master_prentice_control_epoch(),
        1
    );
    {
        let f3 = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            .expect("F3 screen open");
        let words_id = f3.tree.find("TabPage_3_EditMasterWords").unwrap();
        let text = f3
            .tree
            .widget(words_id)
            .unwrap()
            .props
            .get_text("$Text")
            .unwrap();
        assert_eq!(
            text.as_ref(),
            "",
            "CDC 0x80 control refresh must clear unfocused words"
        );
    }
    assert!(
        h.host
            .draw_list(h.now_ms, &metrics)
            .texts()
            .any(|t| t.text.contains("Master-Prentice refreshed (control 0x00)")),
        "CDC 0x80 control refresh must render F3 status banner"
    );

    click_widget(
        &mut h.host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_EditMasterWords",
        &mut h.now_ms,
        &metrics,
    );
    type_ascii(&mut h.host, "Be diligent", &mut h.now_ms, &metrics);
    click_widget(
        &mut h.host,
        LEGACY_F3_FRAME_HASH,
        "TabPage_3_BtnConfirmChangeWords",
        &mut h.now_ms,
        &metrics,
    );

    let pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| {
        matches!(
            p,
            ClientPacket::MasterPrentice(C2sMasterPrentice::ChangeWords { words })
                if words == "Be diligent"
        )
    });
    assert!(
        matches!(
            pkt,
            Some(ClientPacket::MasterPrentice(C2sMasterPrentice::ChangeWords { ref words }))
                if words == "Be diligent"
        ),
        "expected C2S MasterPrentice ChangeWords with edited words, got {pkt:?}"
    );
}

#[test]
fn incoming_s2c_0x52_interactive_prompt_accept_decline_cancel_and_0x54_clear() {
    let _guard = MOCK_SERVER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping R-12B Interactive prompt test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveRequest(S2cInteractiveRequest {
            action_id: 4,
            requester_id: PARTNER_DW_ID,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let list = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        list.items
            .iter()
            .any(|item| item.widget() == INTERACTIVE_PROMPT_DRAW_TAG),
        "prompt draw items must be present"
    );
    let prompt_texts: Vec<&str> = list
        .texts()
        .filter(|t| t.widget == INTERACTIVE_PROMPT_DRAW_TAG)
        .map(|t| t.text.as_ref())
        .collect();
    assert!(
        prompt_texts.iter().any(|t| t.contains("PartnerHero")),
        "header must include requester name PartnerHero, got {prompt_texts:?}"
    );
    for label in ["Đồng ý", "Từ chối", "Hủy"] {
        assert!(
            prompt_texts.contains(&label),
            "missing button label {label}, got {prompt_texts:?}"
        );
    }

    let (_, accept, decline, cancel) = interactive_prompt_rects(h.host.shell().viewport());

    let pt = accept.center();
    click_point_no_tick(&mut h.host, pt.x, pt.y, &mut h.now_ms, &metrics);
    let reply = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| {
        matches!(
            p,
            ClientPacket::InteractiveReply(C2sInteractiveReply { reply: 1, target_id })
                if *target_id == PARTNER_DW_ID
        )
    });
    assert!(
        matches!(
            reply,
            Some(ClientPacket::InteractiveReply(C2sInteractiveReply {
                reply: 1,
                target_id
            })) if target_id == PARTNER_DW_ID
        ),
        "Accept must emit C2S 0x3e reply=1, got {reply:?}"
    );
    assert_eq!(
        prompt_items_count(&h, &metrics),
        0,
        "prompt must clear after Accept"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveRequest(S2cInteractiveRequest {
            action_id: 2,
            requester_id: PARTNER_DW_ID,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(prompt_items_count(&h, &metrics) > 0);

    let pt = decline.center();
    click_point_no_tick(&mut h.host, pt.x, pt.y, &mut h.now_ms, &metrics);
    let reply = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| {
        matches!(
            p,
            ClientPacket::InteractiveReply(C2sInteractiveReply { reply: 0, target_id })
                if *target_id == PARTNER_DW_ID
        )
    });
    assert!(
        matches!(
            reply,
            Some(ClientPacket::InteractiveReply(C2sInteractiveReply {
                reply: 0,
                target_id
            })) if target_id == PARTNER_DW_ID
        ),
        "Decline must emit C2S 0x3e reply=0, got {reply:?}"
    );
    assert_eq!(
        prompt_items_count(&h, &metrics),
        0,
        "prompt must clear after Decline"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveRequest(S2cInteractiveRequest {
            action_id: 4,
            requester_id: PARTNER_DW_ID,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(prompt_items_count(&h, &metrics) > 0);

    let pt = cancel.center();
    click_point_no_tick(&mut h.host, pt.x, pt.y, &mut h.now_ms, &metrics);
    let clean = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| {
        matches!(p, ClientPacket::InteractiveClean(C2sInteractiveClean))
    });
    assert!(
        matches!(
            clean,
            Some(ClientPacket::InteractiveClean(C2sInteractiveClean))
        ),
        "Cancel must emit C2S 0x3f, got {clean:?}"
    );
    assert_eq!(
        prompt_items_count(&h, &metrics),
        0,
        "prompt must clear after Cancel"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveRequest(S2cInteractiveRequest {
            action_id: 4,
            requester_id: PARTNER_DW_ID,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(prompt_items_count(&h, &metrics) > 0);

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveCleanSync(S2cInteractiveCleanSync {
            id1: PARTNER_DW_ID,
            id2: LOCAL_DW_ID,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        prompt_items_count(&h, &metrics),
        0,
        "S2C 0x54 clean sync must clear prompt draw items"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveResponse(S2cInteractiveResponse {
            action_id: 4,
            requester_id: PARTNER_DW_ID,
            target_id: LOCAL_DW_ID,
            reply: 1,
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::InteractiveFlagSync(S2cInteractiveFlagSync {
            entity_id: LOCAL_DW_ID,
            flag_val: 1,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let session = h.host.world_session().expect("world session");
    assert_eq!(
        session.interactive_state().active_pair,
        Some((PARTNER_DW_ID, LOCAL_DW_ID, 4))
    );
    let local_key = session
        .sim
        .world
        .get_by_dw_id(LOCAL_DW_ID)
        .expect("local entity by dw_id");
    let local_entity = session.sim.world.get(local_key).expect("local entity");
    assert_ne!(
        local_entity.entity_flags & 0x2000_0000,
        0,
        "S2C 0x7d flag sync must set KNpc flag 0x2000_0000 on local entity"
    );
}
