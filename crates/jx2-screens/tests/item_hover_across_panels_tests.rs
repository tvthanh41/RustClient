//! `TASK-22-73B`: Shared Vietnamese item tooltip hover coverage across Storage, Shop,
//! Equip Shop, Trade (self and partner), Stall (seller and buyer), and QuickBar (type 5),
//! including offer prices, hover delay, stale hover removal, and modal overlap.

#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c,
    find_real_spr_item_key, legacy_data_dir, make_item_sync, press_key, PARTNER_DW_ID,
};
use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_item::{
    EquipShopCatalog, ItemKey, ROOM_BAG, ROOM_STALL_BUY, ROOM_STALL_SELL, ROOM_STORAGE,
    ROOM_TRADE_PARTNER, ROOM_TRADE_SELF,
};
use jx2_protocol::item::S2cItemRemove;
use jx2_protocol::{
    NpcMinFlags, S2cChatChannel, S2cNpcMinSync, S2cOpenSaleSync, S2cOpenStoreBoxSync,
    S2cOpenUiSync, S2cPlayerShowChat, S2cTradeStartSync, ServerPacket,
};
use jx2_screens::equip_shop_panel::{EQUIP_SHOP_PANEL_HASH, LEGACY_EQUIP_SHOP_HASH};
use jx2_screens::host::{
    ScreenHost, ITEM_LINK_TOOLTIP_DRAW_TAG, LEGACY_QUICKBAR_HASH, LEGACY_SHOP_PANEL_HASH,
    LEGACY_STALL_BUY_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH, LEGACY_STORAGE_PANEL_HASH,
    LEGACY_STORAGE_PW_SET_HASH, LEGACY_TRADE_PANEL_HASH,
};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::tooltip::DEFAULT_TOOLTIP_DELAY_MS;

fn move_mouse(host: &mut ScreenHost, x: i32, y: i32, now_ms: u32, metrics: &FontMetrics) {
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (x as f64, y as f64),
            logical: (x as f32, y as f32),
        },
        now_ms,
        metrics,
    );
}

fn draw_texts_for_widget(
    host: &mut ScreenHost,
    now_ms: u32,
    metrics: &FontMetrics,
    widget: jx2_ui::WidgetId,
) -> Vec<String> {
    let dl = host.draw_list(now_ms, metrics);
    dl.texts()
        .filter(|t| t.widget == widget)
        .map(|t| t.text.to_string())
        .collect()
}

fn format_vn_copper(copper: u32) -> String {
    let gold = copper / 10_000;
    let silver = (copper % 10_000) / 100;
    let rem = copper % 100;
    let mut parts = Vec::new();
    if gold > 0 {
        parts.push(format!("{gold} vàng"));
    }
    if silver > 0 {
        parts.push(format!("{silver} bạc"));
    }
    if rem > 0 || parts.is_empty() {
        parts.push(format!("{rem} đồng"));
    }
    parts.join(" ")
}

fn find_second_item_key(host: &mut ScreenHost, avoid: ItemKey) -> (ItemKey, String) {
    let catalog = host
        .world_session_mut()
        .expect("world session")
        .item_catalog()
        .expect("item catalog");
    for detail in 0u8..15 {
        for particular in 1u16..300 {
            let key = ItemKey {
                genre: 0,
                detail,
                particular,
            };
            if key == avoid {
                continue;
            }
            if let Some(tpl) = catalog.get(key) {
                if !tpl.name().trim().is_empty() && tpl.price().unwrap_or(0) > 0 {
                    return (key, tpl.name().to_owned());
                }
            }
        }
    }
    panic!("expected a second real item template in catalog");
}

#[test]
fn item_hover_across_panels() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping item_hover_across_panels: legacy data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    let (item_a_key, _) = find_real_spr_item_key(&mut h.host, &h.source);
    let item_a_name = h
        .host
        .world_session_mut()
        .unwrap()
        .item_catalog()
        .unwrap()
        .get(item_a_key)
        .unwrap()
        .name()
        .to_owned();
    let (item_b_key, item_b_name) = find_second_item_key(&mut h.host, item_a_key);
    assert_ne!(item_a_name, item_b_name);

    // -------------------------------------------------------------------------
    // 1. Storage: hover delay, Vietnamese tooltip, modal overlap, stale removal
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6101, item_a_key, ROOM_STORAGE, 0, 0, 0),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 0x0002 }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (storage_root, storage_cell_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STORAGE_PANEL_HASH)
            .expect("legacy storage panel open");
        let grid = screen
            .tree
            .widget(screen.tree.find("ItemBox").expect("Storage ItemBox"))
            .unwrap()
            .absolute;
        (screen.root, (grid.x + 14, grid.y + 14))
    };

    let t0 = h.now_ms + 10;
    move_mouse(
        &mut h.host,
        storage_cell_pt.0,
        storage_cell_pt.1,
        t0,
        &metrics,
    );
    let before_delay = draw_texts_for_widget(
        &mut h.host,
        t0 + DEFAULT_TOOLTIP_DELAY_MS - 1,
        &metrics,
        storage_root,
    );
    assert!(
        !before_delay.contains(&item_a_name),
        "Storage tooltip must not appear before hover delay"
    );

    let t_ready = t0 + DEFAULT_TOOLTIP_DELAY_MS;
    let at_delay = draw_texts_for_widget(&mut h.host, t_ready, &metrics, storage_root);
    assert!(
        at_delay.contains(&item_a_name),
        "Storage tooltip must show item name after delay; got {at_delay:?}"
    );
    assert!(
        at_delay
            .iter()
            .any(|t| t.starts_with("Nặng:") || t.starts_with("Giá:") || t.starts_with("Cần:")),
        "Storage tooltip must include Vietnamese detail lines; got {at_delay:?}"
    );

    // Modal overlap hides tooltip.
    h.now_ms = t_ready + 16;
    click_widget(
        &mut h.host,
        LEGACY_STORAGE_PANEL_HASH,
        "BtnPassword",
        &mut h.now_ms,
        &metrics,
    );
    assert!(h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PW_SET_HASH));
    let t_modal = h.now_ms + 10;
    move_mouse(
        &mut h.host,
        storage_cell_pt.0,
        storage_cell_pt.1,
        t_modal,
        &metrics,
    );
    let during_modal = draw_texts_for_widget(
        &mut h.host,
        t_modal + DEFAULT_TOOLTIP_DELAY_MS + 16,
        &metrics,
        storage_root,
    );
    assert!(
        !during_modal.contains(&item_a_name),
        "Blocking modal must suppress panel item tooltip"
    );
    h.now_ms = t_modal + DEFAULT_TOOLTIP_DELAY_MS + 32;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);
    assert!(!h
        .host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_STORAGE_PW_SET_HASH));

    // Re-hover, then remove item -> stale hover yields no tooltip.
    let t1 = h.now_ms + 10;
    move_mouse(
        &mut h.host,
        storage_cell_pt.0,
        storage_cell_pt.1,
        t1,
        &metrics,
    );
    let t1_ready = t1 + DEFAULT_TOOLTIP_DELAY_MS;
    assert!(
        draw_texts_for_widget(&mut h.host, t1_ready, &metrics, storage_root).contains(&item_a_name)
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 6101 }),
    );
    let after_remove = draw_texts_for_widget(&mut h.host, t1_ready + 16, &metrics, storage_root);
    assert!(
        !after_remove.contains(&item_a_name),
        "Removing hovered storage item must suppress stale tooltip"
    );
    h.now_ms = t1_ready + 32;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // -------------------------------------------------------------------------
    // 2. Merchant Shop: actual offer price (price_rate = 150%)
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::OpenSaleSync(S2cOpenSaleSync {
            shop_id: 1,
            price_rate: 150,
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (shop_item_name, shop_offer_price) = {
        let session = h.host.world_session_mut().unwrap();
        let view = session.merchant_shop_view();
        let first = view.page_items.first().expect("shop page item 0");
        let key = ItemKey {
            genre: first.genre,
            detail: first.detail,
            particular: first.particular,
        };
        let name = session
            .item_catalog()
            .unwrap()
            .get(key)
            .unwrap()
            .name()
            .to_owned();
        (name, first.unit_price_copper)
    };
    let (shop_root, shop_cell_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SHOP_PANEL_HASH)
            .expect("legacy shop panel open");
        let grid = screen
            .tree
            .widget(screen.tree.find("ItemBox").expect("Shop ItemBox"))
            .unwrap()
            .absolute;
        (screen.root, (grid.x + 14, grid.y + 14))
    };

    let t_shop = h.now_ms + 10;
    move_mouse(
        &mut h.host,
        shop_cell_pt.0,
        shop_cell_pt.1,
        t_shop,
        &metrics,
    );
    let shop_texts = draw_texts_for_widget(
        &mut h.host,
        t_shop + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        shop_root,
    );
    assert!(
        shop_texts.contains(&shop_item_name),
        "Shop hover must show merchant item name; got {shop_texts:?}"
    );
    if shop_offer_price > 0 {
        let expected_price = format!("Giá: {}", format_vn_copper(shop_offer_price));
        assert!(
            shop_texts.contains(&expected_price),
            "Shop hover must show actual offer price {expected_price:?}; got {shop_texts:?}"
        );
    }
    h.now_ms = t_shop + DEFAULT_TOOLTIP_DELAY_MS + 16;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // -------------------------------------------------------------------------
    // 3. Equip Shop: award item template preview
    // -------------------------------------------------------------------------
    let shop_tsv = b"ID\tRemark\tGood_0\n3\tHover Shop\t101\n";
    let goods_tsv = format!(
        "ID\tTitle\tAwrdItem\tNeedSex\tNeedBody\tNeedRoute\tAwardTimes\tGlobalMsg\tExchangeMode\tTimeLimitHours\n\
         101\tAward Row\t{};{};{};1\t0\t0\t0\t\t\t30028\t0\n",
        item_b_key.genre, item_b_key.detail, item_b_key.particular
    );
    let exchange_tsv = concat!(
        "ID\tType\tTitle\tRemark\tBaguaFlag\tSpecialOpStr\tSpecialOpDesc\tBangdingFlag\tBatchNum\tLimitTaskValue_0\tLimitTaskValue_1\tCostTaskValue_0\tLimitDesc\tCostItem_0\tCostItem_1\tCostItem_2\tCostItem_3\tCostItem_4\tCostVMoney_0\tCostVMoney_1\tCostVMoney_2\n",
        "30028\t0\tSpirit Stone\t\t\t\t\t\t1\t\t\t\t\t\t\t\t\t\t1;50000\t\t\n",
    );
    let equip_catalog =
        EquipShopCatalog::from_bytes(shop_tsv, goods_tsv.as_bytes(), exchange_tsv.as_bytes())
            .expect("parse synthetic equip shop catalog");
    h.host
        .world_session_mut()
        .unwrap()
        .configure_equip_shop_catalog(equip_catalog);
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
            8,
            0,
            "Open([[EquipShop]], 3, [[Hover Shop]]);",
        )),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let eq_root = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_EQUIP_SHOP_HASH || s.hash == EQUIP_SHOP_PANEL_HASH)
        .expect("equip shop panel open")
        .root;
    let eq_row_pt = {
        let dl = h.host.draw_list(h.now_ms, &metrics);
        let row_cmd = dl
            .texts()
            .find(|t| t.text.as_ref() == "Award Row")
            .expect("Award Row rendered in equip shop");
        let c = row_cmd.rect.center();
        (c.x, c.y)
    };
    let t_eq = h.now_ms + 10;
    move_mouse(&mut h.host, eq_row_pt.0, eq_row_pt.1, t_eq, &metrics);
    let eq_texts = draw_texts_for_widget(
        &mut h.host,
        t_eq + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        eq_root,
    );
    assert!(
        eq_texts.contains(&item_b_name),
        "Equip Shop hover must render award item Vietnamese tooltip; got {eq_texts:?}"
    );
    h.now_ms = t_eq + DEFAULT_TOOLTIP_DELAY_MS + 16;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // -------------------------------------------------------------------------
    // 4. Trade: both self and partner item grids
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TradeStartSync(S2cTradeStartSync::new(60, PARTNER_DW_ID)),
    );
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6201, item_a_key, ROOM_TRADE_SELF, 0, 0, 0),
    );
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6202, item_b_key, ROOM_TRADE_PARTNER, 0, 0, 0),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (trade_root, self_pt, partner_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_TRADE_PANEL_HASH)
            .expect("legacy trade panel open");
        let self_box = screen
            .tree
            .widget(screen.tree.find("SelfItemsBox").expect("SelfItemsBox"))
            .unwrap()
            .absolute;
        let other_box = screen
            .tree
            .widget(screen.tree.find("OtherItemsBox").expect("OtherItemsBox"))
            .unwrap()
            .absolute;
        (
            screen.root,
            (self_box.x + 14, self_box.y + 14),
            (other_box.x + 14, other_box.y + 14),
        )
    };
    let t_tr1 = h.now_ms + 10;
    move_mouse(&mut h.host, self_pt.0, self_pt.1, t_tr1, &metrics);
    let trade_self_texts = draw_texts_for_widget(
        &mut h.host,
        t_tr1 + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        trade_root,
    );
    assert!(
        trade_self_texts.contains(&item_a_name),
        "Trade self hover must render self item tooltip; got {trade_self_texts:?}"
    );

    let t_tr2 = t_tr1 + DEFAULT_TOOLTIP_DELAY_MS + 16;
    move_mouse(&mut h.host, partner_pt.0, partner_pt.1, t_tr2, &metrics);
    let trade_partner_texts = draw_texts_for_widget(
        &mut h.host,
        t_tr2 + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        trade_root,
    );
    assert!(
        trade_partner_texts.contains(&item_b_name),
        "Trade partner hover must render partner item tooltip; got {trade_partner_texts:?}"
    );
    h.now_ms = t_tr2 + DEFAULT_TOOLTIP_DELAY_MS + 16;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // -------------------------------------------------------------------------
    // 5. Stall (seller and buyer): actual stall offer price
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6301, item_a_key, ROOM_STALL_SELL, 0, 0, 123_456),
    );
    assert!(h.host.open_stall_manage(), "open_stall_manage must succeed");
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (seller_root, seller_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_MANAGE_PANEL_HASH)
            .expect("legacy seller stall panel open");
        let box_abs = screen
            .tree
            .widget(screen.tree.find("StallItemBox").expect("StallItemBox"))
            .unwrap()
            .absolute;
        (screen.root, (box_abs.x + 14, box_abs.y + 14))
    };
    let t_sell = h.now_ms + 10;
    move_mouse(&mut h.host, seller_pt.0, seller_pt.1, t_sell, &metrics);
    let seller_texts = draw_texts_for_widget(
        &mut h.host,
        t_sell + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        seller_root,
    );
    assert!(
        seller_texts.contains(&item_a_name),
        "Seller stall hover must render item name; got {seller_texts:?}"
    );
    assert!(
        seller_texts
            .iter()
            .any(|t| t == "Giá: 12 vàng 34 bạc 56 đồng"),
        "Seller stall hover must show stall offer price; got {seller_texts:?}"
    );
    h.now_ms = t_sell + DEFAULT_TOOLTIP_DELAY_MS + 16;
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // Buyer stall
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: PARTNER_DW_ID,
            life_percent: 100,
            dir: 0,
            flags: NpcMinFlags {
                bit14: false,
                bit15: true,
                value3: 1,
                flag2: 2,
                camp_raw: 1,
                bit28: false,
                bit29: false,
                bit30: false,
            },
        }),
    );
    h.host
        .world_session_mut()
        .unwrap()
        .stall_inspect(PARTNER_DW_ID)
        .expect("stall_inspect must succeed");
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 1)),
    );
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6302, item_b_key, ROOM_STALL_BUY, 0, 0, 250_000),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (buyer_root, buyer_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_STALL_BUY_PANEL_HASH)
            .expect("legacy buyer stall panel open");
        let box_abs = screen
            .tree
            .widget(screen.tree.find("StallItemBox").expect("StallItemBox"))
            .unwrap()
            .absolute;
        (screen.root, (box_abs.x + 14, box_abs.y + 14))
    };
    let t_buy = h.now_ms + 10;
    move_mouse(&mut h.host, buyer_pt.0, buyer_pt.1, t_buy, &metrics);
    let buyer_texts = draw_texts_for_widget(
        &mut h.host,
        t_buy + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        buyer_root,
    );
    assert!(
        buyer_texts.contains(&item_b_name),
        "Buyer stall hover must render item name; got {buyer_texts:?}"
    );
    assert!(
        buyer_texts.iter().any(|t| t == "Giá: 25 vàng"),
        "Buyer stall hover must show stall offer price; got {buyer_texts:?}"
    );
    // Click dismisses panel tooltip immediately.
    h.now_ms = t_buy + DEFAULT_TOOLTIP_DELAY_MS + 16;
    click_point_no_tick(&mut h.host, 4, 4, &mut h.now_ms, &metrics);
    let after_click = draw_texts_for_widget(&mut h.host, h.now_ms + 16, &metrics, buyer_root);
    assert!(
        !after_click.contains(&item_b_name),
        "Clicking must dismiss active panel item tooltip"
    );
    press_key(&mut h.host, AppKeyCode::Escape, &mut h.now_ms, &metrics);

    // -------------------------------------------------------------------------
    // 6. QuickBar (type 5): exact owned item only (no template substitution)
    // -------------------------------------------------------------------------
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6401, item_a_key, ROOM_BAG, 0, 0, 0),
    );
    feed_world_s2c(
        &mut h.host,
        &make_item_sync(6402, item_a_key, ROOM_BAG, 1, 0, 0),
    );
    assert!(h
        .host
        .world_session_mut()
        .unwrap()
        .assign_quickbar(0, 0, 5, 0, 6401)
        .is_some());
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let (qb_root, qb_slot0_pt) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .expect("legacy quickbar open");
        let slot0 = screen
            .tree
            .widget(screen.tree.find("MainBox_0").expect("MainBox_0"))
            .unwrap()
            .absolute;
        (screen.root, (slot0.x + 14, slot0.y + 14))
    };
    let t_qb = h.now_ms + 10;
    move_mouse(&mut h.host, qb_slot0_pt.0, qb_slot0_pt.1, t_qb, &metrics);
    let qb_texts = draw_texts_for_widget(
        &mut h.host,
        t_qb + DEFAULT_TOOLTIP_DELAY_MS,
        &metrics,
        qb_root,
    );
    assert!(
        qb_texts.contains(&item_a_name),
        "QuickBar type-5 item hover must render Vietnamese tooltip; got {qb_texts:?}"
    );

    // Remove exact item 6401 while 6402 (same template) stays in bag -> no tooltip substitution.
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 6401 }),
    );
    let qb_after_remove = draw_texts_for_widget(
        &mut h.host,
        t_qb + DEFAULT_TOOLTIP_DELAY_MS + 16,
        &metrics,
        qb_root,
    );
    assert!(
        !qb_after_remove.contains(&item_a_name),
        "QuickBar must never substitute a different owned item with the same template"
    );

    // -------------------------------------------------------------------------
    // 7. Skill-tooltip suppression while an item tooltip is active
    // -------------------------------------------------------------------------
    let skill_name = {
        let session = h.host.world_session_mut().unwrap();
        let (id, name) = (1u16..2000)
            .find_map(|id| {
                let name = session.skill_display_name(id)?;
                (!name.trim().is_empty()).then(|| (id, name.to_owned()))
            })
            .expect("at least one named skill in loaded table");
        session.sim.world.local_skills.apply_learned_level(id, 3);
        assert!(session.assign_quickbar(0, 0, 4, 0, i32::from(id)).is_some());
        name
    };
    h.now_ms = t_qb + DEFAULT_TOOLTIP_DELAY_MS + 32;
    h.host.tick(h.now_ms);

    // Hovering QuickBar skill slot 0 without an active item tooltip renders the skill tooltip.
    h.now_ms += 16;
    move_mouse(
        &mut h.host,
        qb_slot0_pt.0,
        qb_slot0_pt.1,
        h.now_ms,
        &metrics,
    );
    let dl_skill_only = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_skill_only
            .texts()
            .any(|t| t.text.as_ref().contains(&skill_name)),
        "Hovering QuickBar skill slot without an active item tooltip must render skill tooltip"
    );

    // Activate a chat item-link tooltip, then hover QuickBar skill slot 0 -> skill tooltip must be suppressed.
    let link_token = format!(
        "<item={},{},{}>[{item_a_name}]</item>",
        item_a_key.genre, item_a_key.detail, item_a_key.particular
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "Smith".to_string(),
            channel_id: 1,
            message: format!("Inspect {link_token}"),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let expected_link = format!("[{item_a_name}]");
    let link_center = {
        let dl = h.host.draw_list(h.now_ms, &metrics);
        let center = dl
            .texts()
            .find(|t| t.text.as_ref() == expected_link && t.color == [255, 215, 64])
            .expect("rendered gold chat item link")
            .rect
            .center();
        center
    };
    click_point_no_tick(
        &mut h.host,
        link_center.x,
        link_center.y,
        &mut h.now_ms,
        &metrics,
    );
    h.now_ms += 16;
    move_mouse(
        &mut h.host,
        qb_slot0_pt.0,
        qb_slot0_pt.1,
        h.now_ms,
        &metrics,
    );
    let dl_suppressed = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_suppressed
            .texts()
            .any(|t| t.widget == ITEM_LINK_TOOLTIP_DRAW_TAG && t.text.as_ref() == item_a_name),
        "Active item-link tooltip must remain visible"
    );
    assert!(
        !dl_suppressed
            .texts()
            .any(|t| t.text.as_ref().contains(&skill_name)),
        "Active item tooltip must suppress skill hover tooltip"
    );
    // Dismiss item tooltip -> hovering QuickBar skill slot 0 renders skill tooltip again.
    click_point_no_tick(&mut h.host, 4, 4, &mut h.now_ms, &metrics);
    h.now_ms += 16;
    move_mouse(
        &mut h.host,
        qb_slot0_pt.0,
        qb_slot0_pt.1,
        h.now_ms,
        &metrics,
    );
    let dl_restored = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_restored
            .texts()
            .any(|t| t.text.as_ref().contains(&skill_name)),
        "Dismissing item tooltip must restore skill hover tooltip"
    );
}
