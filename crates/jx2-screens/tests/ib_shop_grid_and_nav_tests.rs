#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, legacy_data_dir, wait_for_c2s, LegacyEconomyHarness,
};
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, S2cIbShopSortEntry,
    S2cIbShopSortListSync, ServerPacket,
};
use jx2_screens::host::{
    IbShopTab, LEGACY_IB_FRAME_HASH as FRAME, LEGACY_IB_MAIN_BUTTON_HASH, LEGACY_IB_NAV_HASH as NAV,
};
use jx2_ui::{render::FontMetrics, DrawItem, Widget, WidgetFlags};

const NAMES: [&str; 13] = [
    "Ngân Trang",
    "Lạc Viên",
    "Bách Thú",
    "Trân Bảo",
    "Thời Trang",
    "Vũ Khí",
    "Quân Cơ",
    "Đạo Cụ",
    "Bảo Vật",
    "",
    "",
    "",
    "Thái Hoa",
];
fn click(h: &mut LegacyEconomyHarness, hash: u32, name: &str) {
    click_widget(
        &mut h.host,
        hash,
        name,
        &mut h.now_ms,
        &FontMetrics::new(&h.fonts),
    );
}
fn widget<'a>(h: &'a LegacyEconomyHarness, hash: u32, name: &str) -> &'a Widget {
    let tree = &h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap()
        .tree;
    tree.widget(tree.find(name).unwrap_or_else(|| panic!("missing {name}")))
        .unwrap()
}
fn expect_request(h: &mut LegacyEconomyHarness, request: C2sNotify) {
    let expected = ClientPacket::Notify(C2sNotifyEnvelope::Standard(request));
    assert!(
        wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| p == &expected).is_some(),
        "missing {expected:?}"
    );
}
fn sync(h: &mut LegacyEconomyHarness, active: &[usize]) {
    sync_pages(h, active, 2);
}
fn sync_pages(h: &mut LegacyEconomyHarness, active: &[usize], page_count: u32) {
    let sorts = NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| S2cIbShopSortEntry {
            page_count: if !active.contains(&i) {
                0
            } else if i == 0 {
                1
            } else {
                page_count
            },
            name: (*name).into(),
            desc: format!("Category {i}"),
        })
        .collect();
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(&ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
            sorts,
        }))
        .unwrap();
    assert!(h
        .host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&frame));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
}
fn open() -> Option<LegacyEconomyHarness> {
    let mut h = enter_legacy_economy_world(&legacy_data_dir()?);
    click(&mut h, LEGACY_IB_MAIN_BUTTON_HASH, "BtnOpen");
    expect_request(&mut h, C2sNotify::ib_shop_request_sorts());
    sync(&mut h, &[1, 2, 3, 4, 5, 6, 7, 8, 12]);
    Some(h)
}
#[test]
fn ib_frame_populates_dynamic_tabs_filters_empty_sorts_and_scrolls() {
    let Some(mut h) = open() else { return };
    assert!(widget(&h, FRAME, "BtnInfoPad")
        .flags
        .contains(WidgetFlags::HIDDEN));
    let frame = h.host.shell().loader().by_hash(FRAME).unwrap();
    assert_eq!(
        frame.section("BtnPadInfo").unwrap().get_i32("MaxCount"),
        Some(6)
    );
    let left = widget(&h, FRAME, "BtnInfoPad_0").absolute.x;
    for i in 0..6 {
        let w = widget(&h, FRAME, &format!("BtnInfoPad_{i}"));
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(w.props.get_text("$Label").unwrap(), NAMES[i + 1]);
        assert_eq!(w.absolute.x, left + 81 * i as i32);
    }
    assert!(widget(&h, FRAME, "BtnForward")
        .flags
        .contains(WidgetFlags::DISABLED));
    for _ in 0..3 {
        click(&mut h, FRAME, "BtnBack");
    }
    assert_eq!(
        widget(&h, FRAME, "BtnInfoPad_5")
            .props
            .get_text("$Label")
            .unwrap(),
        "Thái Hoa"
    );
    assert!(widget(&h, FRAME, "BtnBack")
        .flags
        .contains(WidgetFlags::DISABLED));
    for _ in 0..3 {
        click(&mut h, FRAME, "BtnForward");
    }
    assert_eq!(
        widget(&h, FRAME, "BtnInfoPad_0")
            .props
            .get_text("$Label")
            .unwrap(),
        "Lạc Viên"
    );
    click(&mut h, FRAME, "BtnInfoPad_1");
    expect_request(&mut h, C2sNotify::ib_shop_request_page(2, 1));
    assert!(widget(&h, FRAME, "BtnInfoPad_1")
        .flags
        .contains(WidgetFlags::CHECKED));
    sync(&mut h, &[12]);
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::OtherType(12)));
    sync(&mut h, &[]);
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Navigation));
    assert!(widget(&h, FRAME, "BtnInfoPad_0")
        .flags
        .contains(WidgetFlags::HIDDEN));
}
#[test]
fn ib_nav_populates_shop_icon_banners_and_clicking_opens_page_1() {
    let Some(mut h) = open() else { return };
    let doc = h.host.shell().loader().by_hash(NAV).unwrap();
    let base = doc
        .section("ImgInterval")
        .unwrap()
        .get_bytes("Path")
        .unwrap();
    let conversion = doc.section("Conversion").unwrap();
    let origin = widget(&h, NAV, "BtnShop_0").absolute;
    for (i, id) in [1, 2, 3, 4, 5, 6, 7, 8, 12].into_iter().enumerate() {
        let w = widget(&h, NAV, &format!("BtnShop_{i}"));
        assert!(!w.flags.contains(WidgetFlags::HIDDEN));
        assert_eq!(
            (w.absolute.x, w.absolute.y),
            (
                origin.x + 205 * (i as i32 % 3),
                origin.y + 82 * (i as i32 / 3)
            )
        );
        let file = conversion.get_bytes(&format!("shop_icon_{id}")).unwrap();
        let image = w.props.get_bytes("Image").unwrap();
        assert!(
            image.starts_with(base) && image.ends_with(file),
            "wrong image for {id}: {image:?} base {base:?} file {file:?}"
        );
        assert_eq!(w.props.get_text("$Label").unwrap(), "");
        assert_eq!(w.props.get_text("$Tip").unwrap(), format!("Category {id}"));
    }
    for i in 9..14 {
        assert!(widget(&h, NAV, &format!("BtnShop_{i}"))
            .flags
            .contains(WidgetFlags::HIDDEN));
    }
    assert!(widget(&h, NAV, "BtnShop")
        .flags
        .contains(WidgetFlags::HIDDEN));
    click(&mut h, NAV, "BtnShop_0");
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::OtherType(1)));
    expect_request(&mut h, C2sNotify::ib_shop_request_page(1, 1));
}
#[test]
fn ib_sort_zero_tab_opens_silver_pad() {
    let Some(mut h) = open() else { return };
    sync(&mut h, &[0]);
    click(&mut h, FRAME, "BtnInfoPad_0");
    assert_eq!(h.host.ib_shop_active_tab(), Some(IbShopTab::Silver));
}
#[test]
fn ib_frame_txt_result_renders_rich_text_without_literal_tags() {
    let Some(h) = open() else { return };
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == FRAME)
        .unwrap();
    let id = screen.tree.find("txtResult").unwrap();
    let rect = widget(&h, FRAME, "txtResult").absolute;
    let list = h.host.draw_list(h.now_ms, &FontMetrics::new(&h.fonts));
    let mut text = String::new();
    let mut colors = std::collections::BTreeSet::new();
    for item in &list.items {
        if let DrawItem::Text(cmd) = item {
            if cmd.widget == id && cmd.rect.y >= rect.y && cmd.rect.y < rect.y + rect.height {
                text.push_str(&cmd.text);
                colors.insert(cmd.color);
            }
        }
    }
    assert!(!text.contains("<color="));
    assert!(text.contains("(-0)"), "balance: {text:?}");
    assert!(colors.contains(&[0, 255, 255]));
    assert!(colors.contains(&[255, 0, 0]));
}

use jx2_protocol::{IbShopWireComponent, S2cIbShopPageEntry, S2cIbShopPageSync};
use jx2_screens::host::{
    format_ib_last_pay_ini, IbLastPayEntry, LEGACY_IB_OTHER_TYPE_HASH as GRID,
    LEGACY_IB_SILVER_HASH as SILVER,
};
use jx2_ui::render::SpriteKey;

fn feed_page(h: &mut LegacyEconomyHarness, sort: u8, page: u8, count: u8) -> SpriteKey {
    let (key, sprite) = economy_legacy_common::find_real_spr_item_key(&mut h.host, &h.source);
    let entries = (0..count)
        .map(|i| S2cIbShopPageEntry {
            label_type: i / 4 + 1,
            flag_b: i % 4 + 1,
            name: format!("Product {page}-{i}"),
            desc: format!("<color=red>{} Xu<color>", 30 + i),
            wants: vec![IbShopWireComponent::Currency {
                kind: 10,
                count: u32::from(30 + i),
            }],
            gives: vec![IbShopWireComponent::Item {
                genre: key.genre,
                detail: key.detail,
                particular: key.particular,
                count: 1,
                param: 0,
                time_limit: 0,
                exp_mul: 2,
                jinjuan_mul: 3,
            }],
        })
        .collect();
    let frame = ProtocolDispatcher::new()
        .encode_s2c(&ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            sort,
            page,
            entries,
        }))
        .unwrap();
    assert!(h
        .host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&frame));
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    sprite
}
fn open_grid() -> Option<(LegacyEconomyHarness, SpriteKey)> {
    let mut h = open()?;
    sync_pages(&mut h, &[1], 4);
    click(&mut h, FRAME, "BtnInfoPad_0");
    expect_request(&mut h, C2sNotify::ib_shop_request_page(1, 1));
    let sprite = feed_page(&mut h, 1, 1, 12);
    Some((h, sprite))
}
fn text(h: &LegacyEconomyHarness, hash: u32, name: &str) -> String {
    widget(h, hash, name)
        .props
        .get_text("$Text")
        .unwrap()
        .into_owned()
}
fn hidden(h: &LegacyEconomyHarness, name: &str) -> bool {
    widget(h, GRID, name).flags.contains(WidgetFlags::HIDDEN)
}
#[test]
fn ib_other_type_renders_12_cards_in_xy_order_with_icons_and_rich_prices() {
    let Some((h, sprite)) = open_grid() else {
        return;
    };
    assert_eq!(text(&h, GRID, "txtPage"), "1/3");
    assert_eq!(text(&h, GRID, "txtCaption"), "Category 1");
    assert_eq!(text(&h, GRID, "txtExpMp_0"), "E2");
    assert_eq!(text(&h, GRID, "txtJJMp_0"), "C3");
    assert_eq!(text(&h, GRID, "BigExpMp"), "Exp x 2");
    assert_eq!(text(&h, GRID, "BigJJMp"), "Coin x 3");
    assert!(hidden(&h, "ImgBig"));
    let tree = &h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == GRID)
        .unwrap()
        .tree;
    let list = h.host.draw_list(h.now_ms, &FontMetrics::new(&h.fonts));
    let origin = widget(&h, GRID, "imgTrade_0").absolute;
    for i in 0..12 {
        let slot = i % 4 * 3 + i / 4;
        let card = format!("imgTrade_{slot}");
        assert!(!hidden(&h, &card));
        let rect = widget(&h, GRID, &card).absolute;
        assert_eq!(
            (rect.x, rect.y),
            (origin.x + i / 4 * 200, origin.y + i % 4 * 82)
        );
        let title = format!("txtItemType_{slot}");
        assert_eq!(text(&h, GRID, &title), format!("Product 1-{i}"));
        assert!(!widget(&h, GRID, &title)
            .flags
            .contains(WidgetFlags::INTERACTIVE));
        let icon = tree.find(&format!("ItemImg_{slot}")).unwrap();
        assert!(
            list.items
                .iter()
                .any(|item| matches!(item,DrawItem::Quad(q) if q.widget==icon && q.key==sprite)),
            "missing icon {slot}"
        );
        let price = tree.find(&format!("txtPrice_{slot}")).unwrap();
        let mut displayed = String::new();
        for item in &list.items {
            if let DrawItem::Text(t) = item {
                if t.widget == price && t.rect.y >= rect.y && t.rect.y < rect.y + 82 {
                    displayed.push_str(&t.text);
                    assert_eq!(t.color, [255, 0, 0]);
                }
            }
        }
        assert_eq!(displayed, format!("{} Xu", 30 + i));
    }
}
#[test]
fn ib_other_type_steppers_update_cart_subtotal_and_frame_balance() {
    let Some((mut h, _)) = open_grid() else {
        return;
    };
    click(&mut h, GRID, "btnInsCount_0");
    assert_eq!(text(&h, GRID, "editSrcCount_0"), "1");
    assert_eq!(text(&h, GRID, "txtDesCount_0"), "30");
    assert!(text(&h, FRAME, "txtResult").contains("-30"));
    click(&mut h, GRID, "btnDecCount_0");
    assert_eq!(text(&h, GRID, "editSrcCount_0"), "0");
    assert!(text(&h, FRAME, "txtResult").contains("-0"));
    click(&mut h, GRID, "btnDecCount_0");
    assert_eq!(text(&h, GRID, "editSrcCount_0"), "0");
    assert!(h.host.ib_shop_add_to_cart(1, 1, 9, 99));
    click(&mut h, GRID, "btnInsCount_5");
    assert_eq!(text(&h, GRID, "editSrcCount_5"), "99");
    assert_eq!(text(&h, GRID, "txtDesCount_5"), "3861");
}
#[test]
fn ib_other_type_clicking_card_updates_left_preview_and_empty_page_hides_cards() {
    let Some((mut h, sprite)) = open_grid() else {
        return;
    };
    click(&mut h, GRID, "imgTrade_5");
    assert_eq!(text(&h, GRID, "ItemName"), "Product 1-9");
    assert!(!hidden(&h, "ImgSmall"));
    assert_eq!(
        SpriteKey::from_path_bytes(
            widget(&h, GRID, "ImgSmall")
                .props
                .get_bytes("Image")
                .unwrap(),
            0
        ),
        sprite
    );
    click(&mut h, GRID, "BtnNextPage");
    expect_request(&mut h, C2sNotify::ib_shop_request_page(1, 2));
    assert!(!hidden(&h, "NoItemMsg"));
    for slot in 0..12 {
        for name in [
            "imgTrade",
            "txtItemType",
            "ItemImg",
            "txtPrice",
            "txtExpMp",
            "txtJJMp",
            "btnDecCount",
            "btnInsCount",
            "editSrcCount",
            "txtDesCount",
        ] {
            assert!(hidden(&h, &format!("{name}_{slot}")));
        }
    }
}
#[test]
fn ib_cur_pay_and_last_pay_paginate_more_than_12_items() {
    let Some((mut h, _)) = open_grid() else {
        return;
    };
    feed_page(&mut h, 1, 2, 2);
    let mut entries = Vec::new();
    for i in 0..14u16 {
        let page = if i < 12 { 1 } else { 2 };
        assert!(h.host.ib_shop_add_to_cart(1, page, i % 12, 1));
        entries.push(IbLastPayEntry {
            index: i % 12,
            page,
            class_no: 1,
            buy_count: 1,
            want_count: 30 + u32::from(i % 12),
        });
    }
    assert!(h
        .host
        .load_ib_last_pay_ini(&format_ib_last_pay_ini(&entries)));
    for tab in ["BtnCurPay", "BtnLastPay"] {
        click(&mut h, FRAME, tab);
        assert_eq!(text(&h, GRID, "txtPage"), "1/2");
        click(&mut h, GRID, "BtnNextPage");
        assert_eq!(text(&h, GRID, "txtPage"), "2/2");
        assert_eq!(text(&h, GRID, "txtItemType_1"), "Product 2-1");
        for slot in 0..12 {
            assert_eq!(hidden(&h, &format!("imgTrade_{slot}")), slot >= 2);
        }
    }
}
#[test]
fn ib_silver_pad_requests_page_zero_and_steps_indexed_counts() {
    let Some(mut h) = open() else { return };
    sync(&mut h, &[0]);
    click(&mut h, FRAME, "BtnInfoPad_0");
    expect_request(&mut h, C2sNotify::ib_shop_request_page(0, 0));
    feed_page(&mut h, 0, 0, 2);
    for idx in 0..2 {
        click(&mut h, SILVER, &format!("btnInsCount_{idx:02}"));
        assert_eq!(text(&h, SILVER, &format!("editSrcCount_{idx:02}")), "1");
        assert_eq!(
            text(&h, SILVER, &format!("txtDecCount_{idx:02}")),
            (30 + idx).to_string()
        );
        click(&mut h, SILVER, &format!("btnDecCount_{idx:02}"));
        assert_eq!(text(&h, SILVER, &format!("editSrcCount_{idx:02}")), "0");
    }
}
