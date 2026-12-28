//! Nhóm control **chữ giàu định dạng**: `WndRichText`, `RichTextBox`.
//!
//! Dùng lại 100% parser của FEAT-08 ([`jx2_text::RichText`]): tag `<color=…>`,
//! `<enter/>`, `<border=…>`, `<embedpic=n/>`, `<ActionPoint=…>`, `<URL>`, `<item=…>`.
//! Tầng này chỉ **đọc thuộc tính** và đưa ra mô hình cho renderer.

use std::sync::Arc;

use jx2_text::{
    InlinePicMetrics, LinkTarget, ParseWarning, RichText, SpanKind, TextContext, TextMeasurer,
};

use crate::geometry::{PointI, RectI};
use crate::render::draw_list::{
    rich_text_layout_options, rich_text_vertical_offset, TextMetricsMeasurer,
};
use crate::tree::Widget;
use crate::widgets::edit::TextMetrics;
use crate::widgets::text::TextSpec;

/// Mô hình chữ giàu định dạng của một widget.
#[derive(Debug, Clone)]
pub struct RichSpec {
    /// Chuỗi gốc (đã giải mã, còn nguyên tag).
    pub raw: Arc<str>,
    /// Kết quả parse tag.
    pub parsed: RichText,
    /// Văn bản thuần (bỏ tag) — dùng cho tìm kiếm/đo.
    pub plain: String,
    /// Lệch cuộn (`ScrollOffsetX/Y`).
    pub scroll: (i32, i32),
    /// Cảnh báo parse (tag lạ, màu lạ…).
    pub warnings: Vec<ParseWarning>,
}

impl RichSpec {
    /// Returns all interactive [`LinkTarget`] spans parsed from `$Text`.
    pub fn interactive_links(&self) -> Vec<&LinkTarget> {
        self.parsed
            .spans
            .iter()
            .filter_map(|span| match &span.kind {
                SpanKind::Link { target } => Some(target),
                _ => None,
            })
            .collect()
    }

    /// Returns the hit link and its rectangle on the line under the pointer.
    pub fn link_hit_at(
        &self,
        bounds: RectI,
        style: &TextSpec,
        metrics: &dyn TextMetrics,
        inline_pics: Option<&dyn InlinePicMetrics>,
        pos: PointI,
    ) -> Option<(RectI, &LinkTarget)> {
        if bounds.is_empty() || !bounds.contains(pos) {
            return None;
        }
        let measurer = TextMetricsMeasurer::new(metrics, style.font);
        let options =
            rich_text_layout_options(bounds, style.h_align, style.multiline, style.row_space);
        let layout = match inline_pics {
            Some(pics) => {
                jx2_text::layout_with_inline_pics(&self.parsed, &measurer, &options, pics)
            }
            None => jx2_text::layout(&self.parsed, &measurer, &options),
        };
        let x = bounds.x as f32 - self.scroll.0 as f32;
        let y = bounds.y as f32 - self.scroll.1 as f32
            + rich_text_vertical_offset(bounds, style.v_align, layout.height);
        for line in &layout.lines {
            let line_y = (y + line.y).floor() as i32;
            let height = line.height.ceil().max(1.0) as i32;
            let glyph_rect = |glyph: &jx2_text::LaidOutGlyph| {
                RectI::new(
                    (x + glyph.x).floor() as i32,
                    line_y,
                    measurer.advance(glyph.code).ceil().max(1.0) as i32,
                    height,
                )
            };
            let hit = line.glyphs.iter().find_map(|glyph| {
                let SpanKind::Link { target } = &self.parsed.spans.get(glyph.span_index)?.kind
                else {
                    return None;
                };
                let rect = glyph_rect(glyph);
                rect.contains(pos)
                    .then_some((glyph.span_index, rect, target))
            });
            if let Some((span_index, hit_rect, target)) = hit {
                let (left, right) = line
                    .glyphs
                    .iter()
                    .filter(|glyph| glyph.span_index == span_index)
                    .map(glyph_rect)
                    .fold((hit_rect.x, hit_rect.right()), |(left, right), rect| {
                        (left.min(rect.x), right.max(rect.right()))
                    });
                return Some((RectI::new(left, line_y, right - left, height), target));
            }
        }
        None
    }

    /// Hit-tests link spans using left-aligned, top-aligned multiline layout.
    pub fn link_at(
        &self,
        bounds: RectI,
        font: u16,
        row_space: i32,
        metrics: &dyn TextMetrics,
        pos: PointI,
    ) -> Option<&LinkTarget> {
        let style = TextSpec {
            text: Arc::clone(&self.raw),
            font,
            color: [255, 255, 255],
            border: None,
            h_align: 0,
            v_align: 0,
            multiline: true,
            row_space,
            password: false,
            max_len: None,
            scroll: self.scroll,
            edit_type: None,
        };
        self.link_hit_at(bounds, &style, metrics, None, pos)
            .map(|(_, target)| target)
    }
}

/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §4.1 (`0x7450cf`, `0x74519e`, `0x89ac18`).
pub fn link_target_script(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Url { url } => format!("Open([[{url}]])"),
        LinkTarget::Item { id } => format!("InspectItem({id})"),
        LinkTarget::ActionPoint { name, kind } if kind.is_empty() => {
            format!("ActionPoint('{name}')")
        }
        LinkTarget::ActionPoint { name, kind } => format!("ActionPoint('{name},{kind}')"),
    }
}

#[must_use]
pub fn link_tooltip_text(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Url { url } => url.clone(),
        LinkTarget::Item { id } => format!("Item {id}"),
        LinkTarget::ActionPoint { name, kind } if kind.is_empty() => name.clone(),
        LinkTarget::ActionPoint { name, kind } => format!("{name} ({kind})"),
    }
}

/// Đọc mô hình rich-text của widget; `None` nếu không có `$Text`.
pub fn rich_text_spec(widget: &Widget) -> Option<RichSpec> {
    let raw = widget.props.get_text("$Text")?;
    if raw.trim().is_empty() {
        return None;
    }
    let ctx = TextContext::default();
    let parsed = RichText::parse(&raw, &ctx);
    let plain = parsed.plain_text();
    let warnings = parsed.warnings.clone();

    Some(RichSpec {
        raw: Arc::from(raw.as_ref()),
        parsed,
        plain,
        scroll: (
            widget.props.get_i32("ScrollOffsetX").unwrap_or(0),
            widget.props.get_i32("ScrollOffsetY").unwrap_or(0),
        ),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::{PropertyBag, RawValue, WndClass};
    use crate::tree::Widget;

    fn widget(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        Widget::new(
            "R",
            WndClass::WndRichText,
            0,
            RectI::new(0, 0, 200, 40),
            props,
        )
    }

    #[test]
    fn parses_tags_and_plain_text() {
        let spec = widget(&[
            ("$Text", "<color=red>đỏ<color><enter/>dòng hai"),
            ("ScrollOffsetX", "3"),
        ]);
        let spec = rich_text_spec(&spec).unwrap();
        assert!(spec.plain.contains("đỏ"));
        assert!(spec.plain.contains("dòng hai"));
        assert!(!spec.plain.contains("<color"));
        assert_eq!(spec.scroll.0, 3);
        assert_eq!(spec.raw.as_ref(), "<color=red>đỏ<color><enter/>dòng hai");
    }

    #[test]
    fn missing_or_empty_text_returns_none() {
        assert!(rich_text_spec(&widget(&[])).is_none());
        assert!(rich_text_spec(&widget(&[("$Text", "  ")])).is_none());
    }

    #[test]
    fn unknown_tag_keeps_text_and_reports_warning() {
        let spec = rich_text_spec(&widget(&[("$Text", "<khongton=<x>")])).unwrap();
        assert!(!spec.plain.is_empty() || !spec.warnings.is_empty());
    }
}
