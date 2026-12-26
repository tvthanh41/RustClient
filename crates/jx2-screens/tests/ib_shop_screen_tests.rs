#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, legacy_data_dir, press_key, wait_for_c2s,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, S2cOpenIbShopSync,
    S2cOpenSaleSync, S2cOpenStoreBoxSync, S2cSyncTaskValue, ServerPacket,
};
use jx2_screens::host::{
    ScreenHost, LEGACY_IB_MAIN_BUTTON_HASH, LEGACY_SHOP_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH,
    LEGACY_STORAGE_PANEL_HASH, LEGACY_STORAGE_PW_ASK_HASH, LEGACY_STORAGE_PW_SET_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::{ScreenLayer, WidgetFlags, LEGACY_F4_INVENTORY_HASH};
use jx2_world::NpcDoing;

const LEGACY_IB_OTHER_TYPE_HASH: u32 = 0x17d5_67eb;

fn feed_server_packet(host: &mut ScreenHost, pkt: &ServerPacket, now_ms: &mut u32) {
    let mut d = ProtocolDispatcher::new();
    let frame = d.encode_s2c(pkt).expect("encode s2c packet").to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(session.feed_network_frame(&frame));
    *now_ms += 16;
    host.tick(*now_ms);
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
