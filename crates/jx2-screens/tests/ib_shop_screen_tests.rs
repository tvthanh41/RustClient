#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, legacy_data_dir, press_key, wait_for_c2s,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, IbShopWireComponent,
    ProtocolDispatcher, S2cIbShopPageEntry, S2cIbShopPageSync, S2cIbShopSortEntry,
    S2cIbShopSortListSync, S2cNpcTagValueSync, S2cOpenIbShopSync, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cSyncTaskValue, ServerPacket,
};
use jx2_screens::host::{
    extract_vip_level_thresholds, format_ib_last_pay_ini, parse_ib_last_pay_ini, IbLastPayEntry,
    IbShopTab, ScreenHost, LEGACY_IB_FRAME_HASH, LEGACY_IB_MAIN_BUTTON_HASH, LEGACY_IB_NAV_HASH,
    LEGACY_IB_OTHER_TYPE_HASH, LEGACY_IB_PREVIEW_HASH, LEGACY_IB_RESULT_HASH,
    LEGACY_IB_SILVER_HASH, LEGACY_SHOP_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH,
    LEGACY_STORAGE_PANEL_HASH, LEGACY_STORAGE_PW_ASK_HASH, LEGACY_STORAGE_PW_SET_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::{DrawItem, ScreenLayer, WidgetFlags, LEGACY_F4_INVENTORY_HASH};
use jx2_world::NpcDoing;

fn open_ib_child_pad_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell()
        .screens()
        .iter()
        .map(|s| s.hash)
        .filter(|h| {
            matches!(
                *h,
                LEGACY_IB_NAV_HASH
                    | LEGACY_IB_OTHER_TYPE_HASH
                    | LEGACY_IB_SILVER_HASH
                    | LEGACY_IB_RESULT_HASH
            )
        })
        .collect()
}

fn feed_server_packet(host: &mut ScreenHost, pkt: &ServerPacket, now_ms: &mut u32) {
    let mut d = ProtocolDispatcher::new();
    let frame = d.encode_s2c(pkt).expect("encode s2c packet").to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&frame));
    *now_ms += 16;
    host.tick(*now_ms);
}

fn feed_general_sort(host: &mut ScreenHost, now_ms: &mut u32) {
    feed_server_packet(
        host,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: vec![
                S2cIbShopSortEntry {
                    page_count: 0,
                    name: "Silver".into(),
                    desc: String::new(),
                },
                S2cIbShopSortEntry {
                    page_count: 2,
                    name: "General".into(),
                    desc: String::new(),
                },
            ],
        }),
        now_ms,
    );
}

fn is_ib_frame_open(host: &ScreenHost) -> bool {
    host.shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_IB_OTHER_TYPE_HASH || s.hash == 0x7049_267f)
}

fn btn_open_flags(host: &ScreenHost) -> WidgetFlags {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_IB_MAIN_BUTTON_HASH)
        .expect("KUiIbMainButton must be open");
    let id = screen.tree.find("BtnOpen").expect("BtnOpen must exist");
    screen.tree.widget(id).expect("BtnOpen widget").flags
}

fn btn_new_serv_flags(host: &ScreenHost) -> WidgetFlags {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_IB_MAIN_BUTTON_HASH)
        .expect("KUiIbMainButton must be open");
    let id = screen
        .tree
        .find("BtnNewServ")
        .expect("BtnNewServ must exist");
    screen.tree.widget(id).expect("BtnNewServ widget").flags
}

fn lock_remain_text(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_IB_MAIN_BUTTON_HASH)
        .expect("KUiIbMainButton must be open");
    let id = screen
        .tree
        .find("txtLockRemainTime")
        .expect("txtLockRemainTime must exist");
    screen
        .tree
        .widget(id)
        .expect("txtLockRemainTime widget")
        .props
        .get_text("$Text")
        .unwrap_or_default()
        .into_owned()
}

#[test]
fn ib_main_button_spawns_on_world_entry_and_tears_down_on_exit_to_sel_game() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_IB_MAIN_BUTTON_HASH)
        .expect("KUiIbMainButton (0xafbd6ec0) must spawn on world entry");
    assert_eq!(screen.layer, ScreenLayer::Hud);
    assert!(btn_new_serv_flags(&h.host).contains(WidgetFlags::HIDDEN));
    assert!(!btn_open_flags(&h.host).contains(WidgetFlags::DISABLED));
    assert!(h.host.can_open_ib_shop());

    h.host.return_to_login_from_world();
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_IB_MAIN_BUTTON_HASH));
}

#[test]
fn ib_main_button_btn_open_opens_ibshop_and_queues_sort_request() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_ib_frame_open(&h.host));

    let expected = ClientPacket::Notify(C2sNotifyEnvelope::Standard(
        C2sNotify::ib_shop_request_sorts(),
    ));
    let got = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        pkt == &expected
    });
    assert!(got.is_some(), "expected C2S 0x26 sub 0x23 sort request");
}

#[test]
fn ib_shop_can_open_gate_blocks_and_auto_closes_on_conflicting_screens_and_death() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    type OpenConflictFn = fn(&mut ScreenHost, &mut u32, &FontMetrics);
    let cases: [(&str, u32, OpenConflictFn); 4] = [
        ("F4", LEGACY_F4_INVENTORY_HASH, |host, now_ms, m| {
            press_key(host, AppKeyCode::F4, now_ms, m);
        }),
        ("KUiShop", LEGACY_SHOP_PANEL_HASH, |host, now_ms, _m| {
            feed_server_packet(
                host,
                &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
                    shop_id: 1,
                    price_rate: 100,
                }),
                now_ms,
            );
        }),
        (
            "KUiStoreBox",
            LEGACY_STORAGE_PANEL_HASH,
            |host, now_ms, _m| {
                feed_server_packet(
                    host,
                    &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
                    now_ms,
                );
            },
        ),
        (
            "KUiStall",
            LEGACY_STALL_MANAGE_PANEL_HASH,
            |host, now_ms, _m| {
                assert!(host.open_stall_manage(), "open_stall_manage should succeed");
                *now_ms += 16;
                host.tick(*now_ms);
            },
        ),
    ];

    for (label, conflicting_hash, open_fn) in cases {
        assert!(h.host.can_open_ib_shop(), "expected allowed before {label}");
        click_widget(
            &mut h.host,
            LEGACY_IB_MAIN_BUTTON_HASH,
            "BtnOpen",
            &mut h.now_ms,
            &metrics,
        );
        assert!(
            is_ib_frame_open(&h.host),
            "IBShop should open before {label}"
        );

        open_fn(&mut h.host, &mut h.now_ms, &metrics);
        assert!(
            h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == conflicting_hash),
            "{label} (0x{conflicting_hash:08x}) should be open"
        );
        assert!(!h.host.can_open_ib_shop(), "{label} must block IBShop");
        assert!(
            btn_open_flags(&h.host).contains(WidgetFlags::DISABLED),
            "{label} must disable BtnOpen"
        );
        assert!(
            !is_ib_frame_open(&h.host),
            "{label} must auto-close IBShop on tick"
        );

        feed_server_packet(
            &mut h.host,
            &ServerPacket::OpenIbShopSync(S2cOpenIbShopSync::new(1)),
            &mut h.now_ms,
        );
        assert!(
            !is_ib_frame_open(&h.host),
            "{label} must block S2C 0x32 sub 0x24"
        );

        press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
        assert!(
            !h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == conflicting_hash),
            "{label} should close on Escape"
        );
        // Opening storage also auto-opens companion F4 inventory; dismiss it before the next case.
        if !h.host.can_open_ib_shop()
            && h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
        {
            press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
        }
        assert!(
            h.host.can_open_ib_shop(),
            "IBShop allowed after closing {label}"
        );
        assert!(!btn_open_flags(&h.host).contains(WidgetFlags::DISABLED));
    }

    // Open IBShop, then set local player doing to Death.
    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    assert!(is_ib_frame_open(&h.host));
    {
        let session = h.host.world_session_mut().expect("world session");
        let lp = session.sim.world.local_player.expect("local player");
        session.sim.world.get_mut(lp).expect("lp entity").doing = NpcDoing::Death;
    }
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(!h.host.can_open_ib_shop());
    assert!(btn_open_flags(&h.host).contains(WidgetFlags::DISABLED));
    assert!(!is_ib_frame_open(&h.host));

    feed_server_packet(
        &mut h.host,
        &ServerPacket::OpenIbShopSync(S2cOpenIbShopSync::new(1)),
        &mut h.now_ms,
    );
    assert!(!is_ib_frame_open(&h.host));
}

#[test]
fn ib_shop_s2c_0x32_0x24_opens_when_allowed() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    assert!(h.host.can_open_ib_shop());

    feed_server_packet(
        &mut h.host,
        &ServerPacket::OpenIbShopSync(S2cOpenIbShopSync::new(1)),
        &mut h.now_ms,
    );
    assert!(is_ib_frame_open(&h.host));

    let expected = ClientPacket::Notify(C2sNotifyEnvelope::Standard(
        C2sNotify::ib_shop_request_sorts(),
    ));
    let got = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        pkt == &expected
    });
    assert!(got.is_some(), "expected C2S 0x26 sub 0x23 sort request");
}

#[test]
fn ib_main_button_syncs_lock_remain_time_and_btn_lock_store_opens_lock_modal() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    feed_server_packet(
        &mut h.host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x339,
            value: 3661,
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x33b,
            value: 0,
        }),
        &mut h.now_ms,
    );
    assert_eq!(lock_remain_text(&h.host), "01:01:01");

    feed_server_packet(
        &mut h.host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x33b,
            value: 1,
        }),
        &mut h.now_ms,
    );
    assert_eq!(lock_remain_text(&h.host), "+01:01:01");

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnLockStore",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host.shell().screens().iter().any(|s| matches!(
            s.hash,
            LEGACY_STORAGE_PW_SET_HASH | LEGACY_STORAGE_PW_ASK_HASH
        )),
        "BtnLockStore must open the storage lock/password modal"
    );
}

#[test]
fn ib_frame_normalizes_mainhead_and_mounts_navigation_pad_on_open() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );

    let frame_idx = h
        .host
        .shell()
        .screens()
        .iter()
        .position(|s| s.hash == LEGACY_IB_FRAME_HASH)
        .expect("KUiIbFrame (0x7049267f) must be mounted");
    let nav_idx = h
        .host
        .shell()
        .screens()
        .iter()
        .position(|s| s.hash == LEGACY_IB_NAV_HASH)
        .expect("KUiNavigationPad (0xe5a4fab7) must be mounted");
    assert!(
        nav_idx > frame_idx,
        "child pad must sit above KUiIbFrame (nav={nav_idx}, frame={frame_idx})"
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Navigation));

    let frame = &h.host.shell().screens()[frame_idx];
    let root_widget = frame.tree.widget(frame.root).expect("frame root widget");
    assert_eq!(root_widget.name.as_ref(), "MainHead");
    let frame_x = root_widget.absolute.x;
    let frame_y = root_widget.absolute.y;

    for hidden_name in ["MainHead_01", "VipLevelToExp"] {
        let id = frame
            .tree
            .find(hidden_name)
            .unwrap_or_else(|| panic!("{hidden_name} must exist in KUiIbFrame"));
        assert!(
            frame
                .tree
                .widget(id)
                .expect("widget")
                .flags
                .contains(WidgetFlags::HIDDEN),
            "{hidden_name} must be hidden"
        );
    }

    let doc = h
        .host
        .shell()
        .loader()
        .by_hash(LEGACY_IB_FRAME_HASH)
        .expect("LEGACY_IB_FRAME_HASH doc");
    let thresholds = extract_vip_level_thresholds(doc);
    assert!(!thresholds.is_empty(), "VipLevelToExp thresholds expected");
    assert_eq!(thresholds[0], (1, 30000));

    let nav = &h.host.shell().screens()[nav_idx];
    let nav_root = nav.tree.widget(nav.root).expect("nav root widget");
    assert_eq!(
        (nav_root.absolute.x, nav_root.absolute.y),
        (frame_x + 177, frame_y + 78),
        "IB_导航 must be positioned frame-relative at (+177, +78)"
    );
}

#[test]
fn ib_frame_switches_child_pads_and_closes_all_children_on_frame_close() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Navigation));
    assert_eq!(open_ib_child_pad_hashes(&h.host), vec![LEGACY_IB_NAV_HASH]);

    feed_general_sort(&mut h.host, &mut h.now_ms);
    click_widget(
        &mut h.host,
        LEGACY_IB_NAV_HASH,
        "BtnShop_0",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::OtherType(1)));
    assert_eq!(
        open_ib_child_pad_hashes(&h.host),
        vec![LEGACY_IB_OTHER_TYPE_HASH]
    );
    let expected_sort1 = ClientPacket::Notify(C2sNotifyEnvelope::Standard(
        C2sNotify::ib_shop_request_page(1, 1),
    ));
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            pkt == &expected_sort1
        })
        .is_some(),
        "expected C2S 0x26/0x21 for sort=1 page=1"
    );

    assert!(h.host.ib_shop_switch_tab(IbShopTab::Silver));
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Silver));
    assert_eq!(
        open_ib_child_pad_hashes(&h.host),
        vec![LEGACY_IB_SILVER_HASH]
    );
    let expected_sort0 = ClientPacket::Notify(C2sNotifyEnvelope::Standard(
        C2sNotify::ib_shop_request_page(0, 0),
    ));
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            pkt == &expected_sort0
        })
        .is_some(),
        "expected C2S 0x26/0x21 for sort=0 page=0"
    );

    click_widget(
        &mut h.host,
        LEGACY_IB_FRAME_HASH,
        "BtnNavigation",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Navigation));
    assert_eq!(open_ib_child_pad_hashes(&h.host), vec![LEGACY_IB_NAV_HASH]);

    click_widget(
        &mut h.host,
        LEGACY_IB_FRAME_HASH,
        "BtnCurPay",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::CurPay));
    assert_eq!(
        open_ib_child_pad_hashes(&h.host),
        vec![LEGACY_IB_OTHER_TYPE_HASH]
    );

    click_widget(
        &mut h.host,
        LEGACY_IB_FRAME_HASH,
        "BtnLastPay",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::LastPay));
    assert_eq!(
        open_ib_child_pad_hashes(&h.host),
        vec![LEGACY_IB_OTHER_TYPE_HASH]
    );
    let frame_idx = h
        .host
        .shell()
        .screens()
        .iter()
        .position(|s| s.hash == LEGACY_IB_FRAME_HASH)
        .expect("frame open");
    let other_idx = h
        .host
        .shell()
        .screens()
        .iter()
        .position(|s| s.hash == LEGACY_IB_OTHER_TYPE_HASH)
        .expect("other type open");
    assert!(
        other_idx > frame_idx,
        "LEGACY_IB_OTHER_TYPE_HASH z-order must exceed LEGACY_IB_FRAME_HASH"
    );

    assert!(h.host.ib_shop_switch_tab(IbShopTab::Result));
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Result));
    assert_eq!(
        open_ib_child_pad_hashes(&h.host),
        vec![LEGACY_IB_RESULT_HASH]
    );
    let result_screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_IB_RESULT_HASH)
        .expect("result pad open");
    assert!(
        result_screen.tree.find("OutputResult").is_some(),
        "synthesized [OutputResult] must exist on IB_交易结果"
    );

    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(!is_ib_frame_open(&h.host));
    assert!(
        open_ib_child_pad_hashes(&h.host).is_empty(),
        "closing KUiIbFrame via SmartEsc must close all child pads"
    );
}

#[test]
fn ib_preview_shell_opens_rotates_and_closes_without_closing_frame() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    feed_general_sort(&mut h.host, &mut h.now_ms);
    click_widget(
        &mut h.host,
        LEGACY_IB_NAV_HASH,
        "BtnShop_0",
        &mut h.now_ms,
        &metrics,
    );
    let (key, _) = economy_legacy_common::find_real_spr_item_key(&mut h.host, &h.source);
    let mut entry = make_ib_item("Preview", "", key.particular, 1);
    if let IbShopWireComponent::Item { genre, detail, .. } = &mut entry.gives[0] {
        *genre = key.genre;
        *detail = key.detail;
    }
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![entry],
        }),
        &mut h.now_ms,
    );
    click_widget(
        &mut h.host,
        LEGACY_IB_OTHER_TYPE_HASH,
        "ItemImg_0",
        &mut h.now_ms,
        &metrics,
    );
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_IB_PREVIEW_HASH));
    assert_eq!(h.host.ib_shop_preview_yaw_step(), Some(0));

    click_widget(
        &mut h.host,
        LEGACY_IB_PREVIEW_HASH,
        "BtnTurnLeft",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_preview_yaw_step(), Some(-1));

    click_widget(
        &mut h.host,
        LEGACY_IB_PREVIEW_HASH,
        "BtnTurnRight",
        &mut h.now_ms,
        &metrics,
    );
    click_widget(
        &mut h.host,
        LEGACY_IB_PREVIEW_HASH,
        "BtnTurnRight",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(h.host.ib_shop_preview_yaw_step(), Some(1));

    click_widget(
        &mut h.host,
        LEGACY_IB_PREVIEW_HASH,
        "BtnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_IB_PREVIEW_HASH));
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_IB_FRAME_HASH),
        "closing KUiIbPreview must leave KUiIbFrame open"
    );
}

fn widget_prop_text(host: &ScreenHost, screen_hash: u32, widget_name: &str, key: &str) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .unwrap_or_else(|| panic!("screen 0x{screen_hash:08x} must be open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} must exist on 0x{screen_hash:08x}"));
    screen
        .tree
        .widget(id)
        .expect("widget must exist")
        .props
        .get_text(key)
        .unwrap_or_default()
        .into_owned()
}

fn widget_hidden(host: &ScreenHost, screen_hash: u32, widget_name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .unwrap_or_else(|| panic!("screen 0x{screen_hash:08x} must be open"));
    let id = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("widget {widget_name} must exist on 0x{screen_hash:08x}"));
    screen
        .tree
        .widget(id)
        .expect("widget must exist")
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn make_ib_item(name: &str, desc: &str, particular: u16, cost: u32) -> S2cIbShopPageEntry {
    S2cIbShopPageEntry {
        label_type: 0,
        flag_b: 0,
        name: name.into(),
        desc: desc.into(),
        wants: vec![IbShopWireComponent::Currency {
            kind: 10,
            count: cost,
        }],
        gives: vec![IbShopWireComponent::Item {
            genre: 2,
            detail: 1,
            particular,
            count: 1,
            param: 0,
            time_limit: 0,
            exp_mul: 0,
            jinjuan_mul: 0,
        }],
    }
}

fn seed_player_and_gold_coin(
    host: &mut ScreenHost,
    bag_silver: i32,
    gold_coin: u32,
    now_ms: &mut u32,
) {
    let player_id = economy_legacy_common::LOCAL_DW_ID;
    feed_server_packet(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 45,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 128,
            map_y: 128,
            state_flags: 0x0001,
            bag_silver,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "IbTester".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
        now_ms,
    );
    feed_server_packet(
        host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![
                (0x59, (gold_coin & 0xffff) as u16),
                (0x5a, (gold_coin >> 16) as u16),
            ],
        }),
        now_ms,
    );
}

#[test]
fn ib_shop_s2c_sync_populates_widgets_vip_balances_and_removes_synthetic_overlay() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    seed_player_and_gold_coin(&mut h.host, 12_345, 777, &mut h.now_ms);
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: vec![
                S2cIbShopSortEntry {
                    page_count: 1,
                    name: "Silver".into(),
                    desc: String::new(),
                },
                S2cIbShopSortEntry {
                    page_count: 2,
                    name: "General".into(),
                    desc: String::new(),
                },
            ],
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![make_ib_item("DragonPill", "Boosts Qi", 50001, 120)],
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 0,
            sort: 0,
            entries: vec![make_ib_item("SilverScroll", "Exchange 1k", 50002, 10)],
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0xc3f,
            value: 1,
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0xc40,
            value: 45_000,
        }),
        &mut h.now_ms,
    );

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    assert!(h.host.ib_shop_switch_tab(IbShopTab::OtherType(1)));
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_FRAME_HASH, "TxtVipLevel", "$Text"),
        "VIP 1"
    );
    let thresholds = h
        .host
        .shell()
        .loader()
        .by_hash(LEGACY_IB_FRAME_HASH)
        .map(extract_vip_level_thresholds)
        .unwrap_or_default();
    let next_target = thresholds
        .iter()
        .find(|&&(lvl, _)| lvl == 2)
        .map(|&(_, exp)| exp)
        .expect("VIP_2 threshold must exist in KUiIbFrame [VipLevelToExp]");
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_FRAME_HASH, "TxtVipExp", "$Text"),
        format!("45000/{next_target}")
    );
    let frame_balance = widget_prop_text(&h.host, LEGACY_IB_FRAME_HASH, "txtResult", "$Text");
    assert!(
        frame_balance.contains("777"),
        "KUiIbFrame txtResult should contain Account Gold Coin 777: {frame_balance}"
    );

    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "ItemName", "$Text"),
        "DragonPill"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtItemType_0", "$Text"),
        "DragonPill"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtDesCount_0", "$Text"),
        "0"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPrice_0", "$Text"),
        "Boosts Qi"
    );
    assert_eq!(
        widget_prop_text(
            &h.host,
            LEGACY_IB_OTHER_TYPE_HASH,
            "editSrcCount_0",
            "$Text"
        ),
        "0"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPage", "$Text"),
        "1/1"
    );
    assert!(
        widget_hidden(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "NoItemMsg"),
        "NoItemMsg must be hidden when page has items"
    );

    let draw_list = h.host.draw_list(h.now_ms, &metrics);
    for item in &draw_list.items {
        if let DrawItem::Text(cmd) = item {
            assert!(
                !cmd.text.contains("Xu: ") && !cmd.text.contains("> [0]"),
                "synthetic debug overlay text leaked into DrawList: {}",
                cmd.text
            );
        }
    }

    assert!(h.host.ib_shop_switch_tab(IbShopTab::Silver));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let silver_balance = widget_prop_text(&h.host, LEGACY_IB_SILVER_HASH, "txtResult", "$Text");
    assert!(
        silver_balance.contains("12345"),
        "KUiSilverPad txtResult should contain live Bag Silver 12345: {silver_balance}"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_SILVER_HASH, "txtItem_00", "$Label"),
        "SilverScroll"
    );
}

#[test]
fn ib_shop_cart_reconciles_on_s2c_0x71_and_checkout_emits_per_unit_packets_and_last_pay_ini() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    seed_player_and_gold_coin(&mut h.host, 50_000, 1_000, &mut h.now_ms);
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts: vec![
                S2cIbShopSortEntry {
                    page_count: 1,
                    name: "Silver".into(),
                    desc: String::new(),
                },
                S2cIbShopSortEntry {
                    page_count: 2,
                    name: "General".into(),
                    desc: String::new(),
                },
            ],
        }),
        &mut h.now_ms,
    );
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![
                make_ib_item("ValidItem", "Kept", 50011, 50),
                make_ib_item("StaleItem", "Removed", 50012, 80),
            ],
        }),
        &mut h.now_ms,
    );

    click_widget(
        &mut h.host,
        LEGACY_IB_MAIN_BUTTON_HASH,
        "BtnOpen",
        &mut h.now_ms,
        &metrics,
    );
    assert!(h.host.ib_shop_add_to_cart(1, 1, 0, 2));
    assert!(h.host.ib_shop_add_to_cart(1, 1, 1, 1));

    // Updated S2C 0x71 removes StaleItem (pos=1) and reprices ValidItem (pos=0) from 50 -> 75.
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![make_ib_item("ValidItem", "Repriced", 50011, 75)],
        }),
        &mut h.now_ms,
    );

    assert!(h.host.ib_shop_switch_tab(IbShopTab::CurPay));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPrice_0", "$Text"),
        "Repriced"
    );
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPage", "$Text"),
        "1/1"
    );
    let cur_pay_balance = widget_prop_text(&h.host, LEGACY_IB_FRAME_HASH, "txtResult", "$Text");
    assert!(
        cur_pay_balance.contains("-150") && !cur_pay_balance.contains("-230"),
        "KUiIbFrame txtResult must reflect only surviving cart cost (-150, not -230): {cur_pay_balance}"
    );

    // Drain any prior outbound packets (e.g., sort/page requests) before confirm.
    while h.c2s_rx.try_recv().is_ok() {}
    if let Some(session) = h.host.world_session_mut() {
        let _ = session.drain_outbound_packets();
    }

    let confirm_owner = [
        LEGACY_IB_FRAME_HASH,
        LEGACY_IB_OTHER_TYPE_HASH,
        LEGACY_IB_SILVER_HASH,
    ]
    .into_iter()
    .find(|&hash| {
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == hash && s.tree.find("BtnConfirm").is_some())
    })
    .expect("BtnConfirm must exist on an open IBShop screen");
    click_widget(
        &mut h.host,
        confirm_owner,
        "BtnConfirm",
        &mut h.now_ms,
        &metrics,
    );
    let expected_pkt = ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
        0x00,
        u32::from_le_bytes([1, 1, 0, 0]),
        75,
    )));
    let mut matched = Vec::new();
    for _ in 0..2 {
        let got = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
            pkt == &expected_pkt
        });
        assert!(
            got.is_some(),
            "expected per-unit C2S 0x55/0x00 with price 75"
        );
        matched.push(got.unwrap());
    }
    assert_eq!(matched.len(), 2);

    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Result));
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_IB_RESULT_HASH));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let result_text = widget_prop_text(&h.host, LEGACY_IB_RESULT_HASH, "OutputResult", "$Text");
    assert_eq!(result_text, "Purchased ValidItem x2 (150 Xu)");
    for forbidden in ["C2S", "0x55", "sub 0x", "sort=", "page=", "pos="] {
        assert!(
            !result_text.contains(forbidden),
            "OutputResult must not expose {forbidden:?}: {result_text}"
        );
    }
    assert!(
        !result_text.contains("failed"),
        "OutputResult must not report failed items after stale cart reconciliation: {result_text}"
    );

    let exported = h.host.export_ib_last_pay_ini().expect("exported ini");
    let parsed = parse_ib_last_pay_ini(&exported);
    assert_eq!(
        parsed,
        vec![IbLastPayEntry {
            index: 0,
            page: 1,
            class_no: 1,
            buy_count: 2,
            want_count: 75,
        }]
    );
    let reformatted = format_ib_last_pay_ini(&parsed);
    assert_eq!(parse_ib_last_pay_ini(&reformatted), parsed);

    assert!(h.host.ib_shop_switch_tab(IbShopTab::LastPay));
    assert!(h.host.load_ib_last_pay_ini(&reformatted));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPrice_0", "$Text"),
        "Repriced"
    );
    assert_eq!(
        widget_prop_text(
            &h.host,
            LEGACY_IB_OTHER_TYPE_HASH,
            "editSrcCount_0",
            "$Text"
        ),
        "0"
    );

    // The product tab must submit every cart line, even when the selected row differs.
    feed_server_packet(
        &mut h.host,
        &ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![
                make_ib_item("First", "", 50011, 75),
                make_ib_item("Second", "", 50012, 80),
            ],
        }),
        &mut h.now_ms,
    );
    assert!(h.host.ib_shop_switch_tab(IbShopTab::OtherType(1)));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        widget_prop_text(&h.host, LEGACY_IB_OTHER_TYPE_HASH, "txtPrice_1", "$Text"),
        "80 Xu"
    );
    for button in ["btnInsCount_1", "btnInsCount_0"] {
        click_widget(
            &mut h.host,
            LEGACY_IB_OTHER_TYPE_HASH,
            button,
            &mut h.now_ms,
            &metrics,
        );
    }
    click_widget(
        &mut h.host,
        confirm_owner,
        "BtnConfirm",
        &mut h.now_ms,
        &metrics,
    );
    let purchases = parse_ib_last_pay_ini(&h.host.export_ib_last_pay_ini().unwrap());
    assert_eq!(
        purchases
            .iter()
            .map(|entry| (entry.index, entry.want_count))
            .collect::<Vec<_>>(),
        [(1, 80), (0, 75)]
    );
}
