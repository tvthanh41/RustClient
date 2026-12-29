#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{click_widget, enter_legacy_economy_world, legacy_data_dir, press_key};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_screens::host::{LEGACY_LARGE_MSG_HASH, LEGACY_POP_FRAME_HASH};
use jx2_ui::{DrawItem, WidgetFlags, WndClass};

fn widget_flag_hidden(
    h: &economy_legacy_common::LegacyEconomyHarness,
    screen_hash: u32,
    name: &str,
) -> bool {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .expect("screen open");
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn widget_disabled(
    h: &economy_legacy_common::LegacyEconomyHarness,
    screen_hash: u32,
    name: &str,
) -> bool {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .expect("screen open");
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::DISABLED)
}

fn text_prop(
    h: &economy_legacy_common::LegacyEconomyHarness,
    screen_hash: u32,
    name: &str,
) -> String {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .expect("screen open");
    let id = screen.tree.find(name).expect("widget exists");
    screen
        .tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .map(|t| t.to_string())
        .unwrap_or_default()
}

#[test]
fn pop_frame_loads_ui_pak_strips_config_sections_clamps_scroll_and_renders_pop_tables() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = jx2_ui::render::FontMetrics::new(&h.fonts);
    assert!(h
        .host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F7\", \"\", \"Open([[pop]])\")\n1=AddCommand(\"F8\", \"\", \"Open([[LargeMsg]])\")\n2=AddCommand(\"F9\", \"\", \"Open([[SysNotice]])\")\n"
        )
        .expect("apply shortcut ini"));

    press_key(&mut h.host, AppKeyCode::F7, &mut h.now_ms, &metrics);
    assert_eq!(
        h.host.shell().screens().last().map(|s| s.hash),
        Some(LEGACY_POP_FRAME_HASH)
    );
    assert_eq!(LEGACY_POP_FRAME_HASH, 0x3c63_d8e0);

    let (scroll_abs, up_abs, down_abs, main_y) = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_POP_FRAME_HASH)
            .unwrap();
        assert!(screen.tree.find("intTable").is_none(), "intTable stripped");
        assert!(screen.tree.find("strTable").is_none(), "strTable stripped");
        let rect_of = |name: &str| {
            let id = screen
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("{name} missing"));
            screen.tree.widget(id).unwrap().absolute
        };
        let main_y = rect_of("main").y;
        (
            rect_of("popListScroll"),
            rect_of("btnListScrollUp"),
            rect_of("btnListScrollDown"),
            main_y,
        )
    };

    for proto in [
        "bigBtn",
        "bigTitle",
        "popTitle",
        "popValue",
        "popBtnPrize",
        "popProgressBack",
        "popProgress",
    ] {
        assert!(
            widget_flag_hidden(&h, LEGACY_POP_FRAME_HASH, proto),
            "{proto} must be hidden"
        );
    }

    assert!(
        scroll_abs.intersect(&up_abs).is_empty(),
        "popListScroll {scroll_abs:?} overlaps up {up_abs:?}"
    );
    assert!(
        scroll_abs.intersect(&down_abs).is_empty(),
        "popListScroll {scroll_abs:?} overlaps down {down_abs:?}"
    );

    let (family_name, entry1_name, entry2_name) = {
        let pop = h.host.world_session_mut().unwrap().pop_tables();
        assert_eq!(pop.family_count(), 2);
        assert_eq!(pop.entry_count(), 7);
        let e1 = pop.entry(1).unwrap();
        let e2 = pop.entry(2).unwrap();
        assert_eq!(e1.mother_id, 2);
        (
            pop.family(2).unwrap().name.clone(),
            e1.name.clone(),
            e2.name.clone(),
        )
    };

    let find_row_y = |h: &economy_legacy_common::LegacyEconomyHarness,
                      needle: &str|
     -> Option<i32> {
        h.host
            .draw_list(h.now_ms, &metrics)
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Text(t) if t.text.contains(needle) && t.text.contains(&family_name) => {
                    Some(t.rect.y)
                }
                _ => None,
            })
    };

    assert_eq!(find_row_y(&h, &entry1_name), Some(main_y + 58));

    click_widget(
        &mut h.host,
        LEGACY_POP_FRAME_HASH,
        "btnListScrollDown",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(
        find_row_y(&h, &entry2_name),
        Some(main_y + 58),
        "top visible row advances to entry 2"
    );
    assert_eq!(find_row_y(&h, &entry1_name), None, "entry 1 scrolled off");

    click_widget(
        &mut h.host,
        LEGACY_POP_FRAME_HASH,
        "btnListScrollUp",
        &mut h.now_ms,
        &metrics,
    );
    assert_eq!(find_row_y(&h, &entry1_name), Some(main_y + 58));

    press_key(&mut h.host, AppKeyCode::F7, &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_POP_FRAME_HASH),
        "F7 toggles KUiPopFrame closed"
    );
}

#[test]
fn large_msg_loads_ui_pak_promotes_widgets_and_traverses_chain_without_breaking_alerts() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = jx2_ui::render::FontMetrics::new(&h.fonts);
    assert!(h
        .host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F7\", \"\", \"Open([[pop]])\")\n1=AddCommand(\"F8\", \"\", \"Open([[LargeMsg]])\")\n2=AddCommand(\"F9\", \"\", \"Open([[SysNotice]])\")\n"
        )
        .expect("apply shortcut ini"));

    press_key(&mut h.host, AppKeyCode::F8, &mut h.now_ms, &metrics);
    assert_eq!(
        h.host.shell().screens().last().map(|s| s.hash),
        Some(LEGACY_LARGE_MSG_HASH)
    );
    assert_eq!(LEGACY_LARGE_MSG_HASH, 0x75dd_6f86);

    {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LARGE_MSG_HASH)
            .unwrap();
        let class_of = |name: &str| {
            let id = screen
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("{name} missing"));
            screen.tree.widget(id).unwrap().class.clone()
        };
        assert_eq!(class_of("m_txtTitle"), WndClass::WndText);
        assert_eq!(class_of("m_msgDetailInfo"), WndClass::WndText);
        assert_eq!(class_of("m_btnPreMsg"), WndClass::WndLabeledBtn);
        assert_eq!(class_of("m_btnNextMsg"), WndClass::WndLabeledBtn);
    }

    assert!(text_prop(&h, LEGACY_LARGE_MSG_HASH, "m_txtTitle").contains("#3"));
    assert!(widget_disabled(&h, LEGACY_LARGE_MSG_HASH, "m_btnPreMsg"));
    assert!(!widget_disabled(&h, LEGACY_LARGE_MSG_HASH, "m_btnNextMsg"));
    let body3 = text_prop(&h, LEGACY_LARGE_MSG_HASH, "m_msgDetailInfo");
    assert!(!body3.is_empty());
    assert!(!body3.contains("<enter/>") && !body3.contains("<color"));

    click_widget(
        &mut h.host,
        LEGACY_LARGE_MSG_HASH,
        "m_btnNextMsg",
        &mut h.now_ms,
        &metrics,
    );
    assert!(text_prop(&h, LEGACY_LARGE_MSG_HASH, "m_txtTitle").contains("#4"));
    assert!(!widget_disabled(&h, LEGACY_LARGE_MSG_HASH, "m_btnPreMsg"));
    assert!(!widget_disabled(&h, LEGACY_LARGE_MSG_HASH, "m_btnNextMsg"));

    click_widget(
        &mut h.host,
        LEGACY_LARGE_MSG_HASH,
        "m_btnPreMsg",
        &mut h.now_ms,
        &metrics,
    );
    assert!(text_prop(&h, LEGACY_LARGE_MSG_HASH, "m_txtTitle").contains("#3"));

    click_widget(
        &mut h.host,
        LEGACY_LARGE_MSG_HASH,
        "m_btnClose",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LARGE_MSG_HASH),
        "m_btnClose closes KUiLargeMsg"
    );

    const ALERTS_NOTICE_HASHES: [u32; 2] = [0xd89b_d846, 0x9910_4a54];
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| ALERTS_NOTICE_HASHES.contains(&s.hash)),
        "AlertsUiState notice screen must not be open before SysNotice"
    );

    press_key(&mut h.host, AppKeyCode::F9, &mut h.now_ms, &metrics);
    assert!(
        !h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LARGE_MSG_HASH),
        "SysNotice must not open KUiLargeMsg"
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| ALERTS_NOTICE_HASHES.contains(&s.hash)),
        "AlertsUiState opens its notice screen for SysNotice"
    );
}
