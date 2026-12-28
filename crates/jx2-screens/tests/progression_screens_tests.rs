#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, press_key,
    wait_for_c2s, LegacyEconomyHarness,
};
use jx2_app::keycodes::KeyCode;
use jx2_protocol::{
    C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, S2cPlayerAttrSync, S2cSyncTaskValue,
    ServerPacket,
};
use jx2_screens::host::{
    ScreenHost, LEGACY_CHAT_PANEL_HASH, LEGACY_FAIR_HASH, LEGACY_FAIR_HELP_HASH,
    LEGACY_MOMENTUM_HASH,
};
use jx2_ui::{render::FontMetrics, Widget, WidgetFlags, WndClass, LEGACY_F3_FRAME_HASH};

fn harness() -> LegacyEconomyHarness {
    enter_legacy_economy_world(
        &legacy_data_dir().expect("Legacy PAKs required for progression screens"),
    )
}
fn is_open(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}
fn widget<'a>(host: &'a ScreenHost, hash: u32, name: &str) -> &'a Widget {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("Missing screen {hash:#x}"));
    screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .unwrap_or_else(|| panic!("Missing {name} on {hash:#x}"))
}

#[test]
fn chat_toolbar_meridian_and_friends_buttons_route_to_screens() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnMeridian",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, 0xe044_acb4));
    press_key(&mut h.host, KeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(!is_open(&h.host, 0xe044_acb4));
    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnHaoYou",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, 0x701d_2957));
}

#[test]
fn momentum_hud_opens_on_positive_s2c_and_closes_on_zero() {
    let mut h = harness();
    for value in [80, 42, 0] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
                attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
                value,
            }),
        );
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        assert_eq!(is_open(&h.host, LEGACY_MOMENTUM_HASH), value > 0);
        if value > 0 {
            let w = widget(&h.host, LEGACY_MOMENTUM_HASH, "Momentum");
            assert_eq!(w.class, WndClass::WndText);
            assert_eq!((w.local.width, w.local.height), (23, 22));
            assert_eq!(w.props.get_text("$Text").unwrap(), value.to_string());
        }
    }
}

#[test]
fn fair_screen_and_help_load_real_pak_bind_view_and_emit_c2s_0x55_0x06() {
    let mut h = harness();
    let metrics = FontMetrics::new(&h.fonts);
    for (task_id, value) in [(3510, 2), (3230, 3)] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::SyncTaskValue(S2cSyncTaskValue { task_id, value }),
        );
    }
    press_key(&mut h.host, KeyCode::F3, &mut h.now_ms, &metrics);
    click_widget(
        &mut h.host,
        LEGACY_F3_FRAME_HASH,
        "LevelUpFairBtn",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_FAIR_HASH));
    for name in ["txtTitle", "txtLv", "txtLvVal", "txtAttrValue_0"] {
        let w = widget(&h.host, LEGACY_FAIR_HASH, name);
        assert!(w.local.width > 0 && w.local.height > 0, "{name}");
    }
    for name in ["SomeDefine", "HigestTip", "AnimationPath"] {
        assert!(
            widget(&h.host, LEGACY_FAIR_HASH, name)
                .flags
                .contains(WidgetFlags::HIDDEN),
            "{name}"
        );
    }
    let text = widget(&h.host, LEGACY_FAIR_HASH, "txtLvVal")
        .props
        .get_text("$Text")
        .unwrap();
    assert!(text.contains("Lv.2") && text.contains("Star.3"), "{text}");
    click_widget(
        &mut h.host,
        LEGACY_FAIR_HASH,
        "btnHelp",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_open(&h.host, LEGACY_FAIR_HELP_HASH));
    let main = widget(&h.host, LEGACY_FAIR_HELP_HASH, "Main").id;
    for (name, height) in [("txtInfo1", 105), ("txtInfo2", 65), ("txtInfo3", 160)] {
        let w = widget(&h.host, LEGACY_FAIR_HELP_HASH, name);
        assert_eq!(w.parent, Some(main));
        assert_eq!(w.class, WndClass::WndText);
        assert_eq!(w.local.height, height);
    }
    click_widget(
        &mut h.host,
        LEGACY_FAIR_HELP_HASH,
        "btnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!is_open(&h.host, LEGACY_FAIR_HELP_HASH));
    for (button, params) in [("btnInfo", (0, 2)), ("btnUpLevel_0", (1, 0))] {
        click_widget(
            &mut h.host,
            LEGACY_FAIR_HASH,
            button,
            &mut h.now_ms,
            &metrics,
        );
        wait_for_c2s(&mut h.host,&h.c2s_rx,&mut h.now_ms,|packet|matches!(packet,ClientPacket::Notify(C2sNotifyEnvelope::Big(b)) if b.sub_opcode==C2sNotifyBig::SUB_FAIR_ACTION&&(b.param1,b.param2)==params)).unwrap_or_else(||panic!("Missing Fair action from {button}"));
    }
}
