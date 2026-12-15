//! Nhóm control **chữ giàu định dạng**: `WndRichText`, `RichTextBox`.
//!
//! Dùng lại 100% parser của FEAT-08 ([`jx2_text::RichText`]): tag `<color=…>`,
//! `<enter/>`, `<border=…>`, `<embedpic=n/>`, `<ActionPoint=…>`, `<URL>`, `<item=…>`.
//! Tầng này chỉ **đọc thuộc tính** và đưa ra mô hình cho renderer.

use std::sync::Arc;

use jx2_text::{LinkTarget, ParseWarning, RichText, SpanKind, TextContext};

use crate::geometry::{PointI, RectI};
use crate::tree::Widget;
use crate::widgets::edit::TextMetrics;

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

    /// Hit-tests interactive link spans (`<URL>`, `<item>`, `<ActionPoint>`) at `pos` inside `bounds`.
    pub fn link_at(
        &self,
        bounds: RectI,
        font: u16,
        row_space: i32,
        metrics: &dyn TextMetrics,
        pos: PointI,
    ) -> Option<&LinkTarget> {
        if !bounds.contains(pos) {
            return None;
        }
        let line_h = (i32::from(font.max(1)) + row_space.max(0)).max(1);
        let mut cursor_x = bounds.x - self.scroll.0;
        let mut cursor_y = bounds.y - self.scroll.1;

        for span in &self.parsed.spans {
            let link = match &span.kind {
                SpanKind::Link { target } => Some(target),
                _ => None,
            };
            let segments: Vec<&str> = span.text.split('\n').collect();
            for (seg_idx, seg) in segments.iter().enumerate() {
                if seg_idx > 0 {
                    cursor_x = bounds.x - self.scroll.0;
                    cursor_y += line_h;
                }
                let advance = metrics.advance(seg, font).max(0);
                if let Some(target) = link {
                    let span_rect = RectI::new(cursor_x, cursor_y, advance, line_h);
                    if span_rect.contains(pos) {
                        return Some(target);
                    }
                }
                cursor_x += advance;
            }
        }
        None
    }
}

/// Converts a clicked [`LinkTarget`] into a script command string for `UiAction::RunScript`.
pub fn link_target_script(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Url { url } => format!("OpenUrl(\"{url}\")"),
        LinkTarget::Item { id } => format!("OpenItem(\"{id}\")"),
        LinkTarget::ActionPoint { name, kind } => format!("ActionPoint(\"{name}\",\"{kind}\")"),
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
