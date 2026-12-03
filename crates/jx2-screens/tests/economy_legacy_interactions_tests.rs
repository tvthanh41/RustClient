//! Integration tests for legacy economy `WndEdit` inputs, F4-to-Trade bag cell offering,
//! and F4 sort confirmation (`0x6c932e86`) coexistence with Trade Invite (`0x6c932e87`).
//! Shared fixtures: `economy_legacy_common`.

mod economy_legacy_common;

use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use economy_legacy_common::{
    click_point_no_tick, click_widget, click_widget_no_tick, enter_legacy_economy_world,
    feed_world_s2c, find_real_spr_item_key, legacy_data_dir, make_item_sync, press_key, type_ascii,
    wait_for_c2s, LegacyEconomyHarness, PARTNER_DW_ID,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::{ROOM_BAG, ROOM_STALL_SELL, ROOM_STORAGE, ROOM_TRADE_SELF};
use jx2_protocol::{
    C2sBoxOperation, C2sTradeCmd, C2sTradeStateChange, ClientPacket, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cTradeApplySync, S2cTradeStartSync, ServerPacket, StallItemPrice,
};
use jx2_screens::host::{
    ScreenHost, LEGACY_SHOP_BUY_MODAL_HASH, LEGACY_SHOP_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH,
    LEGACY_STALL_PRICE_MODAL_HASH, LEGACY_STORAGE_DEPOSIT_HASH, LEGACY_STORAGE_PANEL_HASH,
    LEGACY_STORAGE_PW_SET_HASH, LEGACY_TRADE_INVITE_HASH, LEGACY_TRADE_PANEL_HASH,
};
use jx2_ui::render::{build_draw_list, FontMetrics};
use jx2_ui::{LEGACY_F4_INVENTORY_HASH, LEGACY_PROMPT_HASH};

fn replace_edit_ascii(
    host: &mut ScreenHost,
    hash: u32,
    widget_name: &str,
    text: &str,
    now_ms: &mut u32,
    metrics: &FontMetrics,
) {
    click_widget(host, hash, widget_name, now_ms, metrics);
    press_key(host, AppKeyCode::End, now_ms, metrics);
    for _ in 0..32 {
        press_key(host, AppKeyCode::Backspace, now_ms, metrics);
    }
    type_ascii(host, text, now_ms, metrics);
}

fn collect_c2s_count(
    host: &mut ScreenHost,
    rx: &mpsc::Receiver<ClientPacket>,
    now_ms: &mut u32,
    expected: usize,
) -> Vec<ClientPacket> {
    let mut out = Vec::with_capacity(expected);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && out.len() < expected {
        *now_ms += 16;
        host.tick(*now_ms);
        while let Ok(pkt) = rx.try_recv() {
            out.push(pkt);
        }
        if out.len() < expected {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    out
}

#[test]
fn legacy_trade_edit_enter_ok_lock_and_f4_bag_cell_offer() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy interaction test: data dir not found");
        return;
    };
    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        source,
        fonts,
        c2s_rx,
        mut now_ms,
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

    let (real_item_key, _) = find_real_spr_item_key(&mut host, &source);
    feed_world_s2c(
        &mut host,
        &make_item_sync(5001, real_item_key, ROOM_BAG, 0, 0, 0),
    );
    feed_world_s2c(
        &mut host,
        &make_item_sync(5002, real_item_key, ROOM_BAG, 2, 1, 0),
    );
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, PARTNER_DW_ID)),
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

    // Open F4 alongside unlocked Trade and click occupied bag cell (2, 1) -> PutItem to ROOM_TRADE_SELF.
    press_key(&mut host, AppKeyCode::F4, &mut now_ms, &metrics);
    let f4_cell_2_1 = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_INVENTORY_HASH)
            .expect("F4 inventory must open alongside Trade");
        let box_id = f4.tree.find("ItemBox").expect("F4 ItemBox");
        let box_rect = f4.tree.widget(box_id).unwrap().absolute;
        (
            box_rect.x + 2 * box_rect.width / 5 + box_rect.width / 10,
            box_rect.y + box_rect.height / 7 + box_rect.height / 14,
        )
    };
    while c2s_rx.try_recv().is_ok() {}
    click_point_no_tick(
        &mut host,
        f4_cell_2_1.0,
        f4_cell_2_1.1,
        &mut now_ms,
        &metrics,
    );
    host.tick(now_ms);
    let put_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::Trade(C2sTradeCmd::PutItem(_)))
    })
    .expect("clicking occupied F4 bag cell must emit C2sTradeCmd::PutItem");
    match put_pkt {
        ClientPacket::Trade(C2sTradeCmd::PutItem(p)) => {
            assert_eq!(p.room, ROOM_BAG);
            assert_eq!((p.src_x, p.src_y), (2, 1));
            assert_eq!((p.dst_x, p.dst_y), (0, 0));
        }
        other => panic!("unexpected packet: {other:?}"),
    }
    feed_world_s2c(
        &mut host,
        &make_item_sync(5002, real_item_key, ROOM_TRADE_SELF, 0, 0, 0),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(
        host.world_session_mut()
            .unwrap()
            .trade_view()
            .self_items
            .iter()
            .any(|entry| entry.item.id == 5002 && entry.x == 0 && entry.y == 0),
        "offered bag item must populate ROOM_TRADE_SELF (0, 0)"
    );

    // Type into SelfMoneyGold + press Enter -> C2sTradeCmd::MoneySync without locking.
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "SelfMoneyGold",
        "3",
        &mut now_ms,
        &metrics,
    );
    press_key(&mut host, AppKeyCode::Enter, &mut now_ms, &metrics);
    let enter_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::Trade(C2sTradeCmd::MoneySync(_)))
    })
    .expect("Enter in SelfMoneyGold must emit C2sTradeCmd::MoneySync");
    assert!(matches!(
        enter_pkt,
        ClientPacket::Trade(C2sTradeCmd::MoneySync(m)) if m.trade_money == 30_000
    ));
    assert!(
        !host.world_session_mut().unwrap().trade_view().self_locked,
        "Enter on SelfMoneyGold must not lock the trade offer"
    );

    // Edit SelfMoneyGold/SelfMoneySilver + click OkBtn -> MoneySync followed by StateChange(STATE_LOCK).
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "SelfMoneyGold",
        "5",
        &mut now_ms,
        &metrics,
    );
    replace_edit_ascii(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "SelfMoneySilver",
        "25",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_TRADE_PANEL_HASH,
        "OkBtn",
        &mut now_ms,
        &metrics,
    );
    let trade_pkts: Vec<ClientPacket> = collect_c2s_count(&mut host, &c2s_rx, &mut now_ms, 2)
        .into_iter()
        .filter(|pkt| matches!(pkt, ClientPacket::Trade(_)))
        .collect();
    assert_eq!(
        trade_pkts.len(),
        2,
        "OkBtn after editing silver must emit MoneySync then StateChange(Lock), got {trade_pkts:?}"
    );
    assert!(matches!(
        &trade_pkts[0],
        ClientPacket::Trade(C2sTradeCmd::MoneySync(m)) if m.trade_money == 52_500
    ));
    assert!(matches!(
        &trade_pkts[1],
        ClientPacket::Trade(C2sTradeCmd::StateChange(s)) if s.new_state == C2sTradeStateChange::STATE_LOCK
    ));
    assert!(
        host.world_session_mut().unwrap().trade_view().self_locked,
        "OkBtn must latch self_locked"
    );
}

#[test]
fn legacy_seller_stall_price_modal_edit_and_banner_flush_on_open() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy interaction test: data dir not found");
        return;
    };
    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        source,
        fonts,
        c2s_rx,
        mut now_ms,
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

    let (real_item_key, _) = find_real_spr_item_key(&mut host, &source);
    feed_world_s2c(
        &mut host,
        &make_item_sync(6001, real_item_key, ROOM_STALL_SELL, 0, 0, 0),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host.open_stall_manage(), "open_stall_manage must succeed");
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH));

    // Open 0xd05ea8b1 price modal, edit TxtGold/TxtSilver, and submit via BtnOK -> C2sStallMarkPrice.
    click_widget_no_tick(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnMarkPrice",
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH));
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_STALL_PRICE_MODAL_HASH,
        "TxtGold",
        "2",
        &mut now_ms,
        &metrics,
    );
    replace_edit_ascii(
        &mut host,
        LEGACY_STALL_PRICE_MODAL_HASH,
        "TxtSilver",
        "50",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_STALL_PRICE_MODAL_HASH,
        "BtnOK",
        &mut now_ms,
        &metrics,
    );
    let mark_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::StallMarkPrice(_))
    })
    .expect("BtnOK on 0xd05ea8b1 must emit C2sStallMarkPrice");
    match mark_pkt {
        ClientPacket::StallMarkPrice(p) => {
            assert_eq!(p.items, vec![StallItemPrice::new(6001, 25_000)]);
        }
        other => panic!("unexpected packet: {other:?}"),
    }
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STALL_PRICE_MODAL_HASH),
        "BtnOK must close 0xd05ea8b1 price modal"
    );

    // Edit EdtSellAdv banner and click BtnSwitchStall directly -> flush StallSetSellAdv before StallSetSellState(1).
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "EdtSellAdv",
        "Rare Blades",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_STALL_MANAGE_PANEL_HASH,
        "BtnSwitchStall",
        &mut now_ms,
        &metrics,
    );
    let stall_pkts: Vec<ClientPacket> = collect_c2s_count(&mut host, &c2s_rx, &mut now_ms, 2)
        .into_iter()
        .filter(|pkt| {
            matches!(
                pkt,
                ClientPacket::StallSetSellAdv(_) | ClientPacket::StallSetSellState(_)
            )
        })
        .collect();
    assert_eq!(
        stall_pkts.len(),
        2,
        "BtnSwitchStall must flush StallSetSellAdv before StallSetSellState, got {stall_pkts:?}"
    );
    assert!(
        matches!(
            &stall_pkts[0],
            ClientPacket::StallSetSellAdv(adv) if adv.adv == "Rare Blades"
        ),
        "expected StallSetSellAdv(\"Rare Blades\"), got {:?}",
        stall_pkts[0]
    );
    assert!(matches!(
        &stall_pkts[1],
        ClientPacket::StallSetSellState(st) if st.open_flag == 1
    ));
}

#[test]
fn legacy_storage_deposit_edit_and_password_set_validation() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy interaction test: data dir not found");
        return;
    };
    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        fonts,
        c2s_rx,
        mut now_ms,
        ..
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PANEL_HASH));

    // Deposit modal (0x39e0499c): edit EditGold/EditSilver + OkBtn -> C2sExchangeMoney.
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
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_STORAGE_DEPOSIT_HASH,
        "EditGold",
        "4",
        &mut now_ms,
        &metrics,
    );
    replace_edit_ascii(
        &mut host,
        LEGACY_STORAGE_DEPOSIT_HASH,
        "EditSilver",
        "50",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_STORAGE_DEPOSIT_HASH,
        "OkBtn",
        &mut now_ms,
        &metrics,
    );
    let ex_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::ExchangeMoney(_))
    })
    .expect("OkBtn on 0x39e0499c must emit C2sExchangeMoney");
    match ex_pkt {
        ClientPacket::ExchangeMoney(ex) => {
            assert_eq!(ex.src_room, ROOM_BAG);
            assert_eq!(ex.dst_room, ROOM_STORAGE);
            assert_eq!(ex.amount, 45_000);
        }
        other => panic!("unexpected packet: {other:?}"),
    }
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STORAGE_DEPOSIT_HASH),
        "OkBtn must close 0x39e0499c deposit modal"
    );

    // Password Set modal (0x248f22a9): mismatch -> 0 packets + error banner; match -> C2sBoxOperation.
    while c2s_rx.try_recv().is_ok() {}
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
    replace_edit_ascii(
        &mut host,
        LEGACY_STORAGE_PW_SET_HASH,
        "NewPassword",
        "123456",
        &mut now_ms,
        &metrics,
    );
    replace_edit_ascii(
        &mut host,
        LEGACY_STORAGE_PW_SET_HASH,
        "NewPassConfirm",
        "654321",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_STORAGE_PW_SET_HASH,
        "Confirm",
        &mut now_ms,
        &metrics,
    );
    for _ in 0..4 {
        now_ms += 16;
        host.tick(now_ms);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        c2s_rx.try_recv().is_err(),
        "mismatched NewPassword/NewPassConfirm must emit 0 C2S packets"
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_STORAGE_PW_SET_HASH),
        "0x248f22a9 must remain open after password mismatch"
    );
    let draw = host.draw_list(now_ms, &metrics);
    assert!(
        draw.texts()
            .any(|t| t.text.contains("New password confirmation does not match")),
        "0x248f22a9 mismatch must render error banner in draw_list"
    );

    replace_edit_ascii(
        &mut host,
        LEGACY_STORAGE_PW_SET_HASH,
        "NewPassConfirm",
        "123456",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_STORAGE_PW_SET_HASH,
        "Confirm",
        &mut now_ms,
        &metrics,
    );
    let box_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::BoxOperation(_))
    })
    .expect("matching NewPassword/NewPassConfirm must emit C2sBoxOperation");
    match box_pkt {
        ClientPacket::BoxOperation(op) => {
            assert_eq!(op.op_code, C2sBoxOperation::OP_SET_PASSWORD);
        }
        other => panic!("unexpected packet: {other:?}"),
    }
}

#[test]
fn legacy_shop_buy_modal_edit_count_step_buttons_and_confirm() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy interaction test: data dir not found");
        return;
    };
    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        fonts,
        c2s_rx,
        mut now_ms,
        ..
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

    feed_world_s2c(
        &mut host,
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 1,
            price_rate: 100,
        }),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SHOP_PANEL_HASH));

    let shop_cell_0 = {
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
        (grid.x + 12, grid.y + 12)
    };
    click_point_no_tick(
        &mut host,
        shop_cell_0.0,
        shop_cell_0.1,
        &mut now_ms,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH));

    // Type "4" into EditCount, step +1, +1 -> 6, step -1 -> 5, then click BtnOK -> PlayerBuyCmd(count=5).
    while c2s_rx.try_recv().is_ok() {}
    replace_edit_ascii(
        &mut host,
        LEGACY_SHOP_BUY_MODAL_HASH,
        "EditCount",
        "4",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_SHOP_BUY_MODAL_HASH,
        "BtnIncrease",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_SHOP_BUY_MODAL_HASH,
        "BtnIncrease",
        &mut now_ms,
        &metrics,
    );
    click_widget(
        &mut host,
        LEGACY_SHOP_BUY_MODAL_HASH,
        "BtnDecrease",
        &mut now_ms,
        &metrics,
    );
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH)
            .unwrap();
        let edit_id = modal.tree.find("EditCount").unwrap();
        assert_eq!(
            modal.edit_value(edit_id),
            "5",
            "EditCount must reflect 4 + 1 + 1 - 1 = 5 after BtnIncrease/BtnDecrease"
        );
    }
    click_widget(
        &mut host,
        LEGACY_SHOP_BUY_MODAL_HASH,
        "BtnOK",
        &mut now_ms,
        &metrics,
    );
    let buy_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::PlayerBuyCmd(_))
    })
    .expect("BtnOK on 0xcbdbe826 must emit C2sPlayerBuyCmd");
    match buy_pkt {
        ClientPacket::PlayerBuyCmd(buy) => {
            assert_eq!(buy.dest_room, ROOM_BAG);
            assert_eq!(buy.count, 5);
        }
        other => panic!("unexpected packet: {other:?}"),
    }
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SHOP_BUY_MODAL_HASH),
        "BtnOK must close 0xcbdbe826 buy modal"
    );
}

#[test]
fn legacy_f4_sort_confirm_coexists_with_trade_invite_clone() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy economy interaction test: data dir not found");
        return;
    };
    let LegacyEconomyHarness {
        _rt: rt,
        mut host,
        source,
        fonts,
        c2s_rx,
        mut now_ms,
    } = enter_legacy_economy_world(&data_dir);
    let _ = &rt;
    let metrics = FontMetrics::new(&fonts);

    assert!(
        host.shell().loader().by_hash(LEGACY_PROMPT_HASH).is_some(),
        "LEGACY_PROMPT_HASH (0x6c932e86) must be loaded"
    );
    assert!(
        host.shell()
            .loader()
            .by_hash(LEGACY_TRADE_INVITE_HASH)
            .is_some(),
        "LEGACY_TRADE_INVITE_HASH (0x6c932e87) must be loaded alongside 0x6c932e86"
    );

    // Place a gapped item at bag (2, 1) so bag sort has work to perform.
    let (real_item_key, _) = find_real_spr_item_key(&mut host, &source);
    feed_world_s2c(
        &mut host,
        &make_item_sync(5001, real_item_key, ROOM_BAG, 2, 1, 0),
    );
    now_ms += 16;
    host.tick(now_ms);

    // Exercise Trade Invite (0x6c932e87) first and decline it, ensuring 0x6c932e86 stays untouched.
    feed_world_s2c(
        &mut host,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(PARTNER_DW_ID)),
    );
    now_ms += 16;
    host.tick(now_ms);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_TRADE_INVITE_HASH));
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_PROMPT_HASH));
    click_widget(
        &mut host,
        LEGACY_TRADE_INVITE_HASH,
        "SecondBtn",
        &mut now_ms,
        &metrics,
    );
    wait_for_c2s(
        &mut host,
        &c2s_rx,
        &mut now_ms,
        |pkt| matches!(pkt, ClientPacket::Trade(C2sTradeCmd::ReplyStart(r)) if !r.accept),
    )
    .expect("SecondBtn on Trade Invite (0x6c932e87) must emit TradeReplyStart(accept=false)");

    // Open F4 and click SortOutItem -> opens LEGACY_PROMPT_HASH (0x6c932e86), not 0x6c932e87.
    press_key(&mut host, AppKeyCode::F4, &mut now_ms, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F4_INVENTORY_HASH));
    while c2s_rx.try_recv().is_ok() {}
    click_widget(
        &mut host,
        LEGACY_F4_INVENTORY_HASH,
        "SortOutItem",
        &mut now_ms,
        &metrics,
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "SortOutItem must open LEGACY_PROMPT_HASH (0x6c932e86)"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_TRADE_INVITE_HASH),
        "SortOutItem must NOT open LEGACY_TRADE_INVITE_HASH (0x6c932e87)"
    );
    {
        let modal = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PROMPT_HASH)
            .unwrap();
        let draw = build_draw_list(&modal.tree);
        let info_id = modal.tree.find("Info").expect("Info");
        assert!(
            draw.texts()
                .any(|t| t.widget == info_id && t.text.as_ref() == "Sort inventory items?"),
            "0x6c932e86 Info must emit F4 sort prompt text"
        );
    }

    // Confirm via FirstBtn -> closes 0x6c932e86 and emits C2sPlayerMoveItem((2,1) -> (0,0)).
    click_widget(
        &mut host,
        LEGACY_PROMPT_HASH,
        "FirstBtn",
        &mut now_ms,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_PROMPT_HASH),
        "FirstBtn must close LEGACY_PROMPT_HASH (0x6c932e86)"
    );
    let sort_pkt = wait_for_c2s(&mut host, &c2s_rx, &mut now_ms, |pkt| {
        matches!(pkt, ClientPacket::PlayerMoveItem(_))
    })
    .expect("FirstBtn on 0x6c932e86 must emit C2sPlayerMoveItem sort move");
    match sort_pkt {
        ClientPacket::PlayerMoveItem(mv) => {
            assert_eq!(mv.from.room, ROOM_BAG);
            assert_eq!((mv.from.x, mv.from.y), (2, 1));
            assert_eq!(mv.to.room, ROOM_BAG);
            assert_eq!((mv.to.x, mv.to.y), (0, 0));
        }
        other => panic!("unexpected packet: {other:?}"),
    }
}
