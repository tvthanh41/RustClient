use std::sync::Arc;

use jx2_text::{layout_with_inline_pics, SpanKind, ELLIPSIS_TEXT};

use super::overlays::append_list_rows_into;
use super::{
    is_dummy_skipped, rich_text_layout_options, rich_text_vertical_offset, DrawItem, DrawStats,
    InlinePicDrawCtx, SpriteKey, TextMetricsMeasurer, UiQuad, UiTextCmd,
};
use crate::geometry::RectI;
use crate::layout::WndClass;
use crate::tree::{UiTree, Widget, WidgetFlags, WidgetId, WidgetState};
use crate::widgets::button::button_spec;
use crate::widgets::image::{self, image_spec, moving_frame_at, moving_image_spec, tint_of};
use crate::widgets::jigsaw::jigsaw_spec;
use crate::widgets::menus::tree_list_spec;
use crate::widgets::progress::{progress_spec, progress_state_from_props};
use crate::widgets::registry::{behavior_for, is_button_class, is_sprite_class, Behavior};
use crate::widgets::rich_text::rich_text_spec;
use crate::widgets::text::text_spec;

pub(super) fn emit_widget(
    tree: &UiTree,
    id: WidgetId,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    elapsed_ms: u32,
    inline_pics: Option<InlinePicDrawCtx<'_>>,
) {
    if is_dummy_skipped(tree, id) {
        stats.skipped_hidden += 1;
        return;
    }
    let Some(widget) = tree.widget(id) else {
        return;
    };
    let behavior = behavior_for(&widget.class);

    if behavior == Behavior::Progress {
        emit_progress(tree, id, widget, items, stats);
        return;
    }

    // Sprite classes can also emit text, so continue dispatch after the sprite pass.
    if is_sprite_class(&widget.class) {
        emit_sprite(tree, id, widget, items, stats, elapsed_ms);
    }

    if emit_view(tree, id, widget, items, stats, behavior) {
        return;
    }
    if emit_runtime_model(tree, id, widget, items, stats) {
        return;
    }

    let is_button = is_button_class(&widget.class);
    if behavior == Behavior::RichText && !is_button {
        emit_rich_text(id, widget, items, stats, inline_pics);
    } else {
        emit_text(id, widget, items, stats, is_button);
    }
}

fn emit_progress(
    tree: &UiTree,
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
) {
    let scissor = widget.clip;
    if let Some(spec) = progress_spec(widget) {
        if !widget.absolute.is_empty() {
            let state = tree
                .progress_state(id)
                .cloned()
                .unwrap_or_else(|| progress_state_from_props(widget));
            let ratio = state.ratio();
            let fill_w = ((widget.absolute.width as f32) * ratio).round() as i32;
            if fill_w > 0 {
                let fill_rect = RectI::new(
                    widget.absolute.x,
                    widget.absolute.y,
                    fill_w,
                    widget.absolute.height,
                );
                let fill_scissor = scissor.intersect(&fill_rect);
                if let Some(img) = spec.image {
                    items.push(DrawItem::Quad(UiQuad {
                        widget: id,
                        key: img.key,
                        dst: widget.absolute,
                        tint: img.tint,
                        scissor: fill_scissor,
                        stretch: img.stretch,
                        src: None,
                    }));
                    stats.quads += 1;
                } else {
                    items.push(DrawItem::Quad(UiQuad {
                        widget: id,
                        key: SpriteKey::SOLID,
                        dst: fill_rect,
                        tint: state.color.unwrap_or(spec.color),
                        scissor: fill_scissor,
                        stretch: true,
                        src: None,
                    }));
                    stats.quads += 1;
                }
            }
            if spec.shadow_mask && ratio < 1.0 {
                let rem_w = (widget.absolute.width - fill_w).max(0);
                if rem_w > 0 {
                    let rem_rect = RectI::new(
                        widget.absolute.x + fill_w,
                        widget.absolute.y,
                        rem_w,
                        widget.absolute.height,
                    );
                    items.push(DrawItem::Quad(UiQuad {
                        widget: id,
                        key: SpriteKey::SOLID,
                        dst: rem_rect,
                        tint: [0, 0, 0, 140],
                        scissor: scissor.intersect(&rem_rect),
                        stretch: true,
                        src: None,
                    }));
                    stats.quads += 1;
                }
            }
            if spec.show_label {
                if let Some(label) = state.label.as_deref().filter(|s| !s.trim().is_empty()) {
                    items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text: Arc::from(label),
                        font: spec.font,
                        color: spec.text_color,
                        border: None,
                        rect: widget.absolute,
                        h_align: 1,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    stats.texts += 1;
                }
            }
        }
    }
}

fn emit_sprite(
    tree: &UiTree,
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    elapsed_ms: u32,
) {
    let scissor = widget.clip;
    if let Some(spec) = moving_image_spec(widget) {
        if let Some(key) = moving_frame_at(&spec, elapsed_ms) {
            let dst = widget.absolute.translate(spec.offset.0, spec.offset.1);
            items.push(DrawItem::Quad(UiQuad {
                widget: id,
                key,
                dst,
                tint: tint_of(widget),
                scissor,
                stretch: spec.stretch,
                src: None,
            }));
            stats.quads += 1;
        }
    } else if let Some(spec) = jigsaw_spec(widget) {
        let tint = tint_of(widget);
        let resolved = tree
            .sprite_size(spec.key.hash)
            .map(|(w, h)| (u32::from(w), u32::from(h)));
        let slices = if let Some(img_size) = resolved {
            spec.nine_slice_quads(widget.absolute, img_size)
        } else if spec.anchor.0 > 0 || spec.anchor.1 > 0 {
            let inferred = match spec.segment {
                Some(seg) => (
                    (seg.x + seg.width + spec.anchor.0.max(0)).max(1) as u32,
                    (seg.y + seg.height + spec.anchor.1.max(0)).max(1) as u32,
                ),
                None => (
                    widget.absolute.width.max(spec.anchor.0 * 2 + 1) as u32,
                    widget.absolute.height.max(spec.anchor.1 * 2 + 1) as u32,
                ),
            };
            spec.nine_slice_quads(widget.absolute, inferred)
        } else {
            Vec::new()
        };

        if !slices.is_empty() {
            for (dst, src) in slices {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: spec.key,
                    dst,
                    tint,
                    scissor,
                    stretch: true,
                    src: Some(src),
                }));
                stats.quads += 1;
            }
        } else {
            items.push(DrawItem::Quad(UiQuad {
                widget: id,
                key: spec.key,
                dst: widget.absolute,
                tint,
                scissor,
                stretch: spec.stretch,
                src: spec.segment,
            }));
            stats.quads += 1;
        }
    } else if let Some(mut spec) = image_spec(widget) {
        if matches!(widget.class, WndClass::WndFlashLabeledButton)
            && (widget.props.get_bool("Flash").unwrap_or(false)
                || widget.props.get_i32("_FlashSpeed").is_some())
            && widget.state == WidgetState::Normal
            && !widget.flags.contains(WidgetFlags::DISABLED)
        {
            let speed = widget
                .props
                .get_i32("_FlashSpeed")
                .filter(|v| *v > 0)
                .unwrap_or(500) as u32;
            if (elapsed_ms / speed) % 2 == 1 {
                if let Some(over) = widget
                    .props
                    .get_i32("Over")
                    .or_else(|| widget.props.get_i32("OverFrame"))
                    .filter(|f| *f >= 0)
                {
                    spec.key.frame = image::clamp_frame(over);
                }
            }
        }
        items.push(DrawItem::Quad(UiQuad {
            widget: id,
            key: spec.key,
            dst: widget.absolute,
            tint: spec.tint,
            scissor,
            stretch: spec.stretch,
            src: None,
        }));
        stats.quads += 1;
    } else if matches!(widget.class, WndClass::WndShadow) && !widget.absolute.is_empty() {
        let rgb = widget.props.get_color("Color").unwrap_or([0, 0, 0]);
        let alpha = widget
            .props
            .get_i32("Alpha")
            .or_else(|| {
                widget
                    .props
                    .get_i32("Trans")
                    .filter(|t| (2..=255).contains(t))
            })
            .map(|a| a.clamp(0, 255) as u8)
            .unwrap_or(128);
        items.push(DrawItem::Quad(UiQuad {
            widget: id,
            key: SpriteKey::SOLID,
            dst: widget.absolute,
            tint: [rgb[0], rgb[1], rgb[2], alpha],
            scissor,
            stretch: true,
            src: None,
        }));
        stats.quads += 1;
    }
}

fn emit_view(
    tree: &UiTree,
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    behavior: Behavior,
) -> bool {
    let scissor = widget.clip;
    if behavior == Behavior::ModelView && !widget.absolute.is_empty() {
        if let Some(state) = tree.model_view_state(id) {
            if let Some(tex) = state.texture {
                items.push(DrawItem::ExternalQuad {
                    widget: id,
                    texture: tex,
                    dst: widget.absolute,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    tint: [255, 255, 255, 255],
                    scissor,
                });
                stats.quads += 1;
            } else if image_spec(widget).is_none() {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: SpriteKey::SOLID,
                    dst: widget.absolute,
                    tint: [24, 28, 36, 180],
                    scissor,
                    stretch: true,
                    src: None,
                }));
                stats.quads += 1;
            }
        }
        return true;
    }

    // See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md (§6).
    if behavior == Behavior::EffectView && !widget.absolute.is_empty() {
        if let Some(state) = tree.effect_view_state(id) {
            if let Some(tex) = state.texture {
                items.push(DrawItem::ExternalQuad {
                    widget: id,
                    texture: tex,
                    dst: widget.absolute,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    tint: [255, 255, 255, 255],
                    scissor,
                });
                stats.quads += 1;
            }
        }
        return true;
    }
    false
}

fn emit_runtime_model(
    tree: &UiTree,
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
) -> bool {
    let scissor = widget.clip;
    if matches!(
        widget.class,
        WndClass::WndList | WndClass::WndList2 | WndClass::WndList3
    ) && !widget.absolute.is_empty()
    {
        if let Some(model) = tree.list_model(id) {
            let rows = model.visible_rows(widget.absolute);
            append_list_rows_into(
                items,
                stats,
                id,
                &rows,
                model.spec.font,
                0,
                0,
                scissor.intersect(&widget.absolute),
            );
        }
        return true;
    }

    if matches!(widget.class, WndClass::WndDropDownList) && !widget.absolute.is_empty() {
        if let Some(model) = tree.drop_down_list(id) {
            if image_spec(widget).is_none() {
                items.push(DrawItem::Quad(UiQuad {
                    widget: id,
                    key: SpriteKey::SOLID,
                    dst: widget.absolute,
                    tint: model.spec.bg_color,
                    scissor,
                    stretch: true,
                    src: None,
                }));
                stats.quads += 1;
            }
            if let Some(label) = model.selected_text() {
                items.push(DrawItem::Text(UiTextCmd {
                    widget: id,
                    text: Arc::from(label),
                    font: model.spec.font,
                    color: model.spec.color,
                    border: model.spec.border,
                    rect: widget.absolute,
                    h_align: 0,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: scissor.intersect(&widget.absolute),
                }));
                stats.texts += 1;
            }
        }
        return true;
    }

    if matches!(
        widget.class,
        WndClass::WndPopupButtonMenu | WndClass::WndPopupButtonList
    ) {
        return true;
    }

    if matches!(
        widget.class,
        WndClass::WndTreeList | WndClass::WndScrollTreeList | WndClass::WndTreeItem
    ) && !widget.absolute.is_empty()
    {
        if let Some(model) = tree.tree_list(id) {
            let rows = model.visible_rows(widget.absolute);
            append_list_rows_into(
                items,
                stats,
                id,
                &rows,
                model.spec.font,
                0,
                0,
                scissor.intersect(&widget.absolute),
            );
            return true;
        }
        if matches!(widget.class, WndClass::WndTreeItem) {
            if let (Some(spec), Some(text)) =
                (tree_list_spec(widget), widget.props.get_text("$Text"))
            {
                if !text.trim().is_empty() {
                    items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text: Arc::from(text.as_ref()),
                        font: spec.font,
                        color: spec.color,
                        border: spec.border,
                        rect: widget.absolute,
                        h_align: 0,
                        v_align: 1,
                        multiline: false,
                        row_space: 0,
                        scissor,
                    }));
                    stats.texts += 1;
                }
            }
        }
        return true;
    }
    false
}

fn emit_rich_text(
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    inline_pics: Option<InlinePicDrawCtx<'_>>,
) {
    let scissor = widget.clip;
    if let (Some(rich), Some(style)) = (rich_text_spec(widget), text_spec(widget)) {
        if !widget.absolute.is_empty() {
            let rect = widget.absolute.translate(-rich.scroll.0, -rich.scroll.1);
            let scissor = scissor.intersect(&widget.absolute);
            items.push(DrawItem::Text(UiTextCmd {
                widget: id,
                text: Arc::clone(&rich.raw),
                font: style.font,
                color: style.color,
                border: style.border,
                rect,
                h_align: style.h_align,
                v_align: style.v_align,
                multiline: style.multiline,
                row_space: style.row_space,
                scissor,
            }));
            stats.texts += 1;

            if let Some((atlas, sizes, metrics)) = inline_pics {
                if rich
                    .parsed
                    .spans
                    .iter()
                    .any(|span| matches!(span.kind, SpanKind::EmbeddedPic { .. }))
                {
                    let measurer = TextMetricsMeasurer::new(metrics, style.font);
                    let options = rich_text_layout_options(
                        rect,
                        style.h_align,
                        style.multiline,
                        style.row_space,
                    );
                    let layout = layout_with_inline_pics(&rich.parsed, &measurer, &options, sizes);
                    let dy = rich_text_vertical_offset(rect, style.v_align, layout.height);
                    for pic in layout.lines.iter().flat_map(|line| &line.inline_pics) {
                        if let Some((entry, _)) = atlas.resolve(pic.index) {
                            items.push(DrawItem::Quad(UiQuad {
                                widget: id,
                                key: entry.sprite_key(),
                                dst: RectI::new(
                                    rect.x + pic.x.round() as i32,
                                    rect.y + (dy + pic.y).round() as i32,
                                    pic.width.round() as i32,
                                    pic.height.round() as i32,
                                ),
                                tint: [255; 4],
                                scissor,
                                stretch: false,
                                src: None,
                            }));
                            stats.quads += 1;
                        }
                    }
                }
            }
        }
    }
}

fn emit_text(
    id: WidgetId,
    widget: &Widget,
    items: &mut Vec<DrawItem>,
    stats: &mut DrawStats,
    is_button: bool,
) {
    let scissor = widget.clip;
    if is_button {
        if let Some(button) = button_spec(widget) {
            if let Some(label) = button.label {
                // `LabelYOffset` = khoảng chèn từ mép TRÊN của nút (đo: 76% mẫu có
                // `offset ≈ (Height − Font)/2`, tức chính là vị trí căn giữa). Vì thế
                // khi khoá có mặt thì neo trên + offset, khi thiếu mới căn giữa.
                let (rect, v_align) = match label.y_offset {
                    Some(offset) => (widget.absolute.translate(0, offset), 0),
                    None => (widget.absolute, label.v_align),
                };
                if !rect.is_empty() {
                    let (text, label_scissor) = if matches!(
                        widget.class,
                        WndClass::WndLabeledBtn
                            | WndClass::WndLabeledButton
                            | WndClass::WndFlashLabeledButton
                    ) {
                        let cell = usize::from(label.font / 2).max(1);
                        let limit = usize::try_from(widget.absolute.width).unwrap_or(0) / cell;
                        let bounds = RectI::new(
                            widget.absolute.x,
                            scissor.y,
                            widget.absolute.width,
                            scissor.height,
                        );
                        (
                            fit_label_text(label.text, limit),
                            bounds.intersect(&scissor),
                        )
                    } else {
                        (label.text, scissor)
                    };
                    items.push(DrawItem::Text(UiTextCmd {
                        widget: id,
                        text,
                        font: label.font,
                        color: label.color,
                        border: label.border,
                        rect,
                        h_align: label.h_align,
                        v_align,
                        multiline: false,
                        row_space: 0,
                        scissor: label_scissor,
                    }));
                    stats.texts += 1;
                }
            }
        }
    } else if let Some(spec) = text_spec(widget) {
        if !widget.absolute.is_empty() {
            items.push(DrawItem::Text(UiTextCmd {
                widget: id,
                text: spec.text,
                font: spec.font,
                color: spec.color,
                border: spec.border,
                rect: widget.absolute,
                h_align: spec.h_align,
                v_align: spec.v_align,
                multiline: spec.multiline,
                row_space: spec.row_space,
                scissor,
            }));
            stats.texts += 1;
        }
    }
}

// Kingsoft half-width cells with `..` suffix of `TGetLimitLenEncodedString`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §2.
fn fit_label_text(text: Arc<str>, limit: usize) -> Arc<str> {
    let units = |c: char| if u32::from(c) < 0x2E80 { 1 } else { 2 };
    if text.contains('<') || text.chars().map(units).sum::<usize>() <= limit {
        return text;
    }
    let budget = limit.saturating_sub(ELLIPSIS_TEXT.len());
    let (mut used, mut fitted) = (0, String::new());
    for c in text.chars() {
        used += units(c);
        if used > budget {
            break;
        }
        fitted.push(c);
    }
    fitted.push_str(ELLIPSIS_TEXT);
    fitted.into()
}
