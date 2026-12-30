use std::sync::Arc;

use super::{DrawItem, DrawList, DrawStats, SpriteKey, UiQuad, UiTextCmd};
use crate::geometry::RectI;
use crate::layout::WndClass;
use crate::tree::{UiTree, Widget, WidgetId};
use crate::widgets::edit::EditOverlay;

/// Thêm nền + viền các ô của `WndObjectMatrix`/`WndRoomMatrix`.
///
/// Ô có nền `HaveBgColor` vẽ quad đặc; viền vẽ 1 px mỗi cạnh bằng cùng pixel `SOLID`.
pub fn append_matrix_cells(
    list: &mut DrawList,
    widget: WidgetId,
    cells: &[crate::widgets::object_matrix::MatrixCell],
    background: Option<[u8; 3]>,
    border: [u8; 4],
    scissor: RectI,
) {
    for cell in cells {
        if let Some(color) = background {
            list.items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: cell.rect,
                tint: [color[0], color[1], color[2], 255],
                scissor,
                stretch: true,
                src: None,
            }));
            list.stats.quads += 1;
        }
        let edges = [
            RectI::new(cell.rect.x, cell.rect.y, cell.rect.width, 1),
            RectI::new(
                cell.rect.x,
                cell.rect.y + cell.rect.height - 1,
                cell.rect.width,
                1,
            ),
            RectI::new(cell.rect.x, cell.rect.y, 1, cell.rect.height),
            RectI::new(
                cell.rect.x + cell.rect.width - 1,
                cell.rect.y,
                1,
                cell.rect.height,
            ),
        ];
        for edge in edges {
            list.items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: edge,
                tint: border,
                scissor,
                stretch: true,
                src: None,
            }));
            list.stats.quads += 1;
        }
    }
}

/// Thêm thumb của thanh cuộn (quad đặc) vào draw list.
///
/// `range` là `(begin, end)` **tương đối so với gốc `rect`** — vì `SlideBegin/SlideEnd`
/// trong dữ liệu là toạ độ trong phạm vi widget thanh cuộn (`0..height`), không phải
/// toạ độ màn hình.
pub fn append_scroll_thumb(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    axis: crate::widgets::scroll::ScrollAxis,
    range: (i32, i32),
    color: [u8; 4],
    scissor: RectI,
) {
    let (begin, end) = (range.0.min(range.1), range.0.max(range.1));
    let length = (end - begin).max(1);
    let dst = match axis {
        crate::widgets::scroll::ScrollAxis::Vertical => {
            RectI::new(rect.x, rect.y + begin, rect.width.max(1), length)
        }
        crate::widgets::scroll::ScrollAxis::Horizontal => {
            RectI::new(rect.x + begin, rect.y, length, rect.height.max(1))
        }
    };
    list.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst,
        tint: color,
        scissor,
        stretch: true,
        src: None,
    }));
    list.stats.quads += 1;
}

/// Thêm các dòng danh sách (nền chọn + chữ) vào draw list.
pub fn append_list_rows(
    list: &mut DrawList,
    widget: WidgetId,
    rows: &[crate::widgets::list::ListRow],
    font: u16,
    h_align: u8,
    v_align: u8,
    scissor: RectI,
) {
    append_list_rows_into(
        &mut list.items,
        &mut list.stats,
        widget,
        rows,
        font,
        h_align,
        v_align,
        scissor,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn append_list_rows_into(
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    widget: WidgetId,
    rows: &[crate::widgets::list::ListRow],
    font: u16,
    h_align: u8,
    v_align: u8,
    scissor: RectI,
) {
    for row in rows {
        if let Some(background) = row.background {
            items.push(DrawItem::Quad(UiQuad {
                widget,
                key: SpriteKey::SOLID,
                dst: row.rect,
                tint: [background[0], background[1], background[2], 200],
                scissor,
                stretch: true,
                src: None,
            }));
            stats.quads += 1;
        }
        items.push(DrawItem::Text(UiTextCmd {
            widget,
            text: std::sync::Arc::from(row.text.as_str()),
            font,
            color: row.color,
            border: row.border,
            rect: row.rect,
            h_align,
            v_align,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        stats.texts += 1;
    }
}

/// Thêm lớp phủ của ô nhập (nền vùng chọn + caret) vào cuối draw list.
///
/// Dùng pixel trắng [`SpriteKey::SOLID`] nên đi chung atlas với sprite — không cần
/// pipeline riêng cho hình chữ nhật đặc.
pub fn append_edit_overlay(list: &mut DrawList, widget: WidgetId, overlay: &EditOverlay) {
    let rect = overlay.rect;
    // Nền vùng chọn (nếu có chọn khối).
    if let Some((x0, x1)) = overlay.selection {
        let left = x0.min(x1);
        let width = (x1 - x0).abs().max(1);
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(left, rect.y + 2, width, (rect.height - 4).max(1)),
            tint: overlay.selection_color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
    // Caret 1 px.
    if overlay.caret_visible {
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(overlay.caret_x, rect.y + 2, 1, (rect.height - 4).max(1)),
            tint: overlay.caret_color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
    // Active IME preedit text + 1 px underline.
    if let Some(pre) = &overlay.preedit {
        let width = pre.width.max(1);
        list.items.push(DrawItem::Text(UiTextCmd {
            widget,
            text: Arc::from(pre.text.as_str()),
            font: pre.font,
            color: [pre.color[0], pre.color[1], pre.color[2]],
            border: None,
            rect: RectI::new(pre.x, rect.y, width, rect.height),
            h_align: 0,
            v_align: 0,
            multiline: false,
            row_space: 0,
            scissor: overlay.scissor,
        }));
        list.stats.texts += 1;

        let underline_y = rect.y + (rect.height - 2).max(0);
        list.items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst: RectI::new(pre.x, underline_y, width, 1),
            tint: pre.color,
            scissor: overlay.scissor,
            stretch: true,
            src: None,
        }));
        list.stats.quads += 1;
    }
}

/// Vẽ một hộp chữ nhật đặc 1 px viền quanh `rect` (nền + viền) — dùng cho tooltip.
///
/// Đi chung atlas sprite qua [`SpriteKey::SOLID`] nên không cần pipeline riêng.
pub fn append_solid_box(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    background: [u8; 4],
    border: [u8; 4],
    scissor: RectI,
) {
    append_solid_box_into(
        &mut list.items,
        &mut list.stats,
        widget,
        rect,
        background,
        border,
        scissor,
    );
}

fn append_solid_box_into(
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    widget: WidgetId,
    rect: RectI,
    background: [u8; 4],
    border: [u8; 4],
    scissor: RectI,
) {
    if rect.is_empty() {
        return;
    }
    let mut push = |dst: RectI, tint: [u8; 4]| {
        items.push(DrawItem::Quad(UiQuad {
            widget,
            key: SpriteKey::SOLID,
            dst,
            tint,
            scissor,
            stretch: true,
            src: None,
        }));
        stats.quads += 1;
    };
    // Nền.
    push(rect, background);
    // Viền 1 px (4 cạnh) — vẽ sau nền nên nằm trên.
    push(RectI::new(rect.x, rect.y, rect.width, 1), border);
    push(
        RectI::new(rect.x, rect.y + rect.height - 1, rect.width, 1),
        border,
    );
    push(RectI::new(rect.x, rect.y, 1, rect.height), border);
    push(
        RectI::new(rect.x + rect.width - 1, rect.y, 1, rect.height),
        border,
    );
}

/// Thêm hộp tooltip (nền + viền + chữ) vào **cuối** draw list.
///
/// Trả `true` nếu đã thêm. Chữ được cắt trong hộp nên tooltip dài không tràn ra
/// ngoài khung.
pub fn append_tooltip(
    list: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    text: Arc<str>,
    font: u16,
    color: [u8; 3],
) -> bool {
    if rect.is_empty() || text.is_empty() {
        return false;
    }
    let plain = crate::widgets::tooltip::plain_tip_text(&text);
    if plain.trim().is_empty() {
        return false;
    }
    append_solid_box(
        list,
        widget,
        rect,
        [18, 20, 28, 235],
        [130, 140, 160, 255],
        rect,
    );
    list.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text,
        font,
        color,
        border: None,
        rect: rect.deflate(
            crate::widgets::tooltip::TOOLTIP_PADDING_X,
            crate::widgets::tooltip::TOOLTIP_PADDING_Y,
            crate::widgets::tooltip::TOOLTIP_PADDING_X,
            crate::widgets::tooltip::TOOLTIP_PADDING_Y,
        ),
        h_align: 0,
        v_align: 0,
        multiline: true,
        row_space: crate::widgets::tooltip::TOOLTIP_ROW_SPACE,
        scissor: rect,
    }));
    list.stats.texts += 1;
    true
}

/// Emits open dropdown and popup-menu overlays clamped to `viewport` above tree/overlays.
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§3: KWndDropDownList 0x007880f0, KWndPopupButtonMenu 0x0075a4c0).
pub fn append_open_popups(tree: &UiTree, viewport: RectI, list: &mut DrawList) {
    for widget in tree.arena().iter() {
        let id = widget.id;
        // Intentionally ignore `widget.clip.is_empty()` so clipped/collapsed parents do not suppress open popups.
        if !tree.is_visible(id) {
            continue;
        }
        match widget.class {
            WndClass::WndDropDownList => append_dropdown_popup(tree, widget, viewport, list),
            WndClass::WndPopupButtonMenu | WndClass::WndPopupButtonList => {
                append_popup_button_menu(tree, widget, viewport, list);
            }
            _ => {}
        }
    }
}

fn append_dropdown_popup(tree: &UiTree, widget: &Widget, viewport: RectI, list: &mut DrawList) {
    let id = widget.id;
    let Some(model) = tree.drop_down_list(id) else {
        return;
    };
    let popup = model.popup_rect_in(widget.absolute, viewport);
    let scissor = popup.intersect(&viewport);
    if popup.is_empty() || scissor.is_empty() {
        return;
    }
    append_solid_box_into(
        &mut list.items,
        &mut list.stats,
        id,
        popup,
        model.spec.bg_color,
        [130, 140, 160, 255],
        scissor,
    );
    let row_h = model.spec.row_height.max(1);
    for (idx, item) in model.items.iter().enumerate() {
        let row_rect = RectI::new(popup.x, popup.y + (idx as i32) * row_h, popup.width, row_h);
        let selected = model.selected == Some(idx);
        if selected {
            if let Some(bg) = model.spec.sel_bg {
                list.items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: SpriteKey::SOLID,
                    dst: row_rect,
                    tint: [bg[0], bg[1], bg[2], 210],
                    scissor,
                    stretch: true,
                    src: None,
                }));
                list.stats.quads += 1;
            }
        }
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: id,
            text: Arc::from(item.as_str()),
            font: model.spec.font,
            color: if selected {
                model.spec.sel_color
            } else {
                model.spec.color
            },
            border: model.spec.border,
            rect: row_rect,
            h_align: 0,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    }
}

fn append_popup_button_menu(tree: &UiTree, widget: &Widget, viewport: RectI, list: &mut DrawList) {
    let id = widget.id;
    let Some(model) = tree.popup_button_menu(id) else {
        return;
    };
    let menu_rect = model.menu_rect_in(widget.absolute, viewport);
    let scissor = menu_rect.intersect(&viewport);
    if menu_rect.is_empty() || scissor.is_empty() {
        return;
    }
    append_solid_box_into(
        &mut list.items,
        &mut list.stats,
        id,
        menu_rect,
        model.spec.bg_color,
        model.spec.border_color,
        scissor,
    );
    let row_h = model.spec.item_height.max(1);
    for (idx, item) in model.items.iter().enumerate() {
        let row_rect = RectI::new(
            menu_rect.x,
            menu_rect.y + (idx as i32) * row_h,
            menu_rect.width,
            row_h,
        );
        let color = if !item.enabled {
            model.spec.disabled_color
        } else if model.hovered == Some(idx) {
            model.spec.hover_color
        } else {
            model.spec.color
        };
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: id,
            text: Arc::from(item.label.as_str()),
            font: model.spec.font,
            color,
            border: model.spec.text_border,
            rect: row_rect,
            h_align: 0,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    }
}
