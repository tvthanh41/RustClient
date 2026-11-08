//! Kiểm thử tooltip (Task-10-06): ngưỡng thời gian, ẩn khi rời chuột, không tràn màn hình.

mod common;

use common::open_ui_pak;
use jx2_ui::widgets::button::button_spec;
use jx2_ui::widgets::tooltip::{place_tooltip, TooltipManager, DEFAULT_TOOLTIP_DELAY_MS};
use jx2_ui::{load_all_layouts_from_pak, PointI, RectI, UiTree, WidgetId};

#[test]
fn delay_threshold_and_immediate_hide() {
    let mut manager = TooltipManager::default();
    assert_eq!(manager.delay_ms(), DEFAULT_TOOLTIP_DELAY_MS);

    manager.update(Some(WidgetId::new(1, 0)), 1_000);
    assert_eq!(manager.visible(1_000), None);
    assert_eq!(manager.visible(1_499), None);
    assert_eq!(manager.visible(1_500), Some(WidgetId::new(1, 0)));

    assert!(manager.update(None, 1_501), "rời chuột ⇒ ẩn ngay");
    assert_eq!(manager.visible(1_501), None);
}

#[test]
fn custom_delay_is_respected() {
    let mut manager = TooltipManager::new(50);
    manager.update(Some(WidgetId::new(2, 0)), 0);
    assert_eq!(manager.visible(49), None);
    assert_eq!(manager.visible(50), Some(WidgetId::new(2, 0)));
}

#[test]
fn tooltip_stays_inside_viewport_at_four_corners() {
    let viewport = RectI::new(0, 0, 1024, 768);
    let size = (180, 60);
    for cursor in [
        PointI::new(2, 2),
        PointI::new(1020, 2),
        PointI::new(2, 764),
        PointI::new(1020, 764),
    ] {
        let rect = place_tooltip(cursor, size, viewport);
        assert!(rect.x >= 0, "trái: {rect:?}");
        assert!(rect.y >= 0, "trên: {rect:?}");
        assert!(rect.x + rect.width <= 1024, "phải: {rect:?}");
        assert!(rect.y + rect.height <= 768, "dưới: {rect:?}");
    }
}

#[test]
fn real_buttons_with_tip_exist_and_have_text() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut with_tip = 0usize;
    let mut tips_total_chars = 0usize;
    let mut sample: Vec<String> = Vec::new();
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = button_spec(widget) else {
                continue;
            };
            if let Some(tip) = spec.tip {
                with_tip += 1;
                tips_total_chars += tip.chars().count();
                if sample.len() < 8 {
                    sample.push(tip.to_string());
                }
            }
        }
    }
    println!("nút có $Tip: {with_tip}; tổng {tips_total_chars} ký tự");
    println!("mẫu: {sample:?}");
    assert!(with_tip > 200, "≥ 244 nút có $Tip (đo {with_tip})");
    assert!(tips_total_chars > 0);
}

#[test]
fn hover_over_real_button_with_tip_shows_after_delay() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    // Tìm một layout có nút với $Tip và kích thước cửa sổ hợp lý.
    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        tree.set_local_rect(root, RectI::new(0, 0, 400, 300));
        tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

        let target = tree
            .arena()
            .iter()
            .find(|widget| {
                if button_spec(widget).and_then(|spec| spec.tip).is_none()
                    || widget.absolute.is_empty()
                {
                    return false;
                }
                // Phải thật sự là widget trúng hit-test tại tâm (không bị widget khác che).
                let rect = widget.absolute;
                let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
                tree.hit_test_interactive(center) == Some(widget.id)
            })
            .map(|widget| (widget.id, widget.absolute));

        let Some((id, rect)) = target else {
            continue;
        };

        let mut manager = TooltipManager::default();
        let mut interaction = jx2_ui::ButtonInteraction::new();
        let mut sfx = jx2_ui::NoopSfx;
        let pos = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        interaction.handle(&mut tree, &jx2_ui::UiEvent::MouseMove { pos }, 0, &mut sfx);

        manager.update(interaction.hovered_with_tip(&tree), 0);
        assert_eq!(manager.visible(0), None, "chưa đủ ngưỡng");
        manager.update(interaction.hovered_with_tip(&tree), 600);
        let shown = manager.visible(600);
        assert_eq!(shown, Some(id), "sau 500 ms phải hiện tooltip");
        println!(
            "layout 0x{:08X}: tooltip của [{}] sau 500 ms",
            doc.hash,
            tree.widget(id).unwrap().name
        );

        // Rời chuột ⇒ ẩn.
        interaction.handle(
            &mut tree,
            &jx2_ui::UiEvent::MouseMove {
                pos: PointI::new(2000, 2000),
            },
            700,
            &mut sfx,
        );
        manager.update(interaction.hovered_with_tip(&tree), 700);
        assert_eq!(manager.visible(700), None);
        return;
    }

    eprintln!("không tìm được nút có $Tip trong điều kiện test");
}

#[test]
fn tooltip_position_uses_cursor_and_flips() {
    let viewport = RectI::new(0, 0, 800, 600);
    let near = place_tooltip(PointI::new(100, 100), (120, 40), viewport);
    assert!(near.x > 100 && near.y > 100, "mặc định dưới–phải");

    let flipped = place_tooltip(PointI::new(790, 590), (120, 40), viewport);
    assert!(flipped.x < 790 && flipped.y < 590, "lật khi sát biên");
}
