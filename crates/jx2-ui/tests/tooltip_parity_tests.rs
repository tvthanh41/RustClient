//! Parity tests for `KMouseOver` tooltip delay, word-wrap sizing, and rich-text preservation.

use std::sync::Arc;

use jx2_ui::render::{append_tooltip, DrawList};
use jx2_ui::widgets::edit::FixedMetrics;
use jx2_ui::widgets::tooltip::{
    measure_tooltip_size, TooltipManager, DEFAULT_TOOLTIP_DELAY_MS, TOOLTIP_MAX_WIDTH,
    TOOLTIP_MIN_WIDTH, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y, TOOLTIP_ROW_SPACE,
};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI, RectI, UiEvent, WidgetId};

#[test]
fn tooltip_default_delay_matches_mousehover_400ms() {
    assert_eq!(DEFAULT_TOOLTIP_DELAY_MS, 400);
    let mut manager = TooltipManager::default();
    let id = WidgetId::new(1, 0);
    manager.update(Some(id), 0);
    assert_eq!(manager.visible(399), None);
    assert_eq!(manager.visible(400), Some(id));
}

#[test]
fn tooltip_wraps_at_max_300_and_respects_min_156() {
    let metrics = FixedMetrics { per_char: 10 };
    let font = 12;

    let short = measure_tooltip_size("Hi", font, &metrics);
    assert_eq!(
        short,
        (
            TOOLTIP_MIN_WIDTH,
            i32::from(font) + TOOLTIP_ROW_SPACE + TOOLTIP_PADDING_Y * 2
        )
    );
    assert_eq!(short, (156, 19));

    let long_tip =
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen";
    assert!(long_tip.len() >= 80);
    let wrapped = measure_tooltip_size(long_tip, font, &metrics);
    assert_eq!(wrapped.0, TOOLTIP_MAX_WIDTH);
    assert_eq!(wrapped.0, 300);
    assert!(
        wrapped.1 > 19,
        "long tip must wrap to multiple lines: {wrapped:?}"
    );

    let plain_wide = measure_tooltip_size("01234567890123456789", font, &metrics);
    let tagged_wide =
        measure_tooltip_size("<color=gold>01234567890123456789</color>", font, &metrics);
    assert_eq!(plain_wide.0, 20 * 10 + TOOLTIP_PADDING_X * 2);
    assert_eq!(plain_wide.0, 212);
    assert_eq!(tagged_wide.0, plain_wide.0);
}

#[test]
fn tooltip_preserves_rich_text_color_tags() {
    let mut list = DrawList::default();
    let rect = RectI::new(10, 10, 156, 19);
    let widget = WidgetId::new(1, 0);

    let added = append_tooltip(
        &mut list,
        widget,
        rect,
        Arc::from("<color=gold>Kim</color>"),
        12,
        [255, 255, 255],
    );
    assert!(added);
    let cmd = list.texts().next().expect("must emit UiTextCmd");
    assert_eq!(cmd.text.as_ref(), "<color=gold>Kim</color>");
    assert_eq!(cmd.row_space, 1);
    assert!(cmd.multiline);

    let mut empty_list = DrawList::default();
    let added_empty = append_tooltip(
        &mut empty_list,
        widget,
        rect,
        Arc::from("<color=gold>   </color>"),
        12,
        [255, 255, 255],
    );
    assert!(!added_empty);
    assert!(empty_list.is_empty());
}

#[test]
fn dynamic_tooltip_receives_matrix_cell_and_object_box_slot() {
    let doc = parse_layout(
        b"[Main]\nWidth=200\nHeight=100\n\
          [Grid]\n._Parent=Main\n._WndType=WndObjectMatrix\nLeft=10\nTop=10\nWidth=64\nHeight=64\nHUnits=2\nVUnits=2\nUnitBorder=0\n\
          [Slot]\n._Parent=Main\n._WndType=WndObjectBox\nLeft=90\nTop=10\nWidth=32\nHeight=32\n",
        0xDEAD_1702,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (1024, 768),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0xDEAD_1702));

    let slot_id = shell.screens()[0].tree.find("Slot").unwrap();
    shell.screens_mut()[0].set_object_box_slot(slot_id, 7);

    shell.set_dynamic_tooltip_resolver(Some(Box::new(|_, _, ctx| {
        Some(format!(
            "cell={:?},slot={:?}",
            ctx.matrix_cell, ctx.object_box_slot
        ))
    })));

    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(58, 26),
        },
        0,
    );
    shell.tick(400);
    let draw = shell.draw_list(400);
    assert!(
        draw.texts()
            .any(|t| t.text.as_ref() == "cell=Some((1, 0)),slot=None"),
        "expected matrix cell tooltip in draw list, got: {:?}",
        draw.texts().map(|t| t.text.as_ref()).collect::<Vec<_>>()
    );

    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(106, 26),
        },
        400,
    );
    shell.tick(800);
    let draw = shell.draw_list(800);
    assert!(
        draw.texts()
            .any(|t| t.text.as_ref() == "cell=None,slot=Some(7)"),
        "expected object box slot tooltip in draw list, got: {:?}",
        draw.texts().map(|t| t.text.as_ref()).collect::<Vec<_>>()
    );
}
