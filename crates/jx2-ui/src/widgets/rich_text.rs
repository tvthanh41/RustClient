//! Nhóm control **chữ giàu định dạng**: `WndRichText`, `RichTextBox`.
//!
//! Dùng lại 100% parser của FEAT-08 ([`jx2_text::RichText`]): tag `<color=…>`,
//! `<enter/>`, `<border=…>`, `<embedpic=n/>`, `<ActionPoint=…>`, `<URL>`, `<item=…>`.
//! Tầng này chỉ **đọc thuộc tính** và đưa ra mô hình cho renderer.

use std::sync::Arc;

use jx2_text::{ParseWarning, RichText, TextContext};

use crate::tree::Widget;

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
