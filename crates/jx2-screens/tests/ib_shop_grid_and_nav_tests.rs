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
    let sorts = NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| S2cIbShopSortEntry {
            page_count: if !active.contains(&i) {
                0
            } else if i == 0 {
                1
            } else {
                2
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
