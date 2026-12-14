//! Nhóm control **văn bản**: `WndText`, `WndPrefixText`, và phần chữ của nút/ô nhập.
//!
//! Quy tắc đọc thuộc tính (đo trên `ui.pak`, RE-FINDINGS §6.5):
//! - `$Text` is the main content; buttons use `$Label`; `$PrefixText` is prepended only for `WndPrefixText` (see `docs/evidence/role-select-wire-and-3d-preview.md`).
//! - `$…` đã được parser giải mã và **giữ nguyên khoảng trắng** (U17).
//! - `Font` defaults to 12; `Color` defaults to white; `BorderColor`/`FontBorderColor` default to black (`Some([0, 0, 0])`) on `WndText`/`WndPrefixText`/`WndRichText` when omitted (`Button`/`Edit` stay `None`).
//! - `HAlign`: 0 trái / 1 giữa / 2 phải; `VAlign`: 0 trên / 1 giữa / 2 dưới.
//! - `MaxLen` (ô nhập) cắt theo **ký tự Unicode**, không theo byte.
//! - `Password=1` ⇒ hiển thị mặt nạ.

use std::sync::Arc;

use crate::layout::WndClass;
use crate::tree::Widget;
use crate::widgets::registry::{behavior_for, Behavior};

/// Ký tự mặt nạ cho ô mật khẩu.
///
/// Client gốc dùng glyph riêng của font ASF; ở đây dùng `'*'` (ASCII) để chắc chắn
/// có trong mọi bộ font — **giả thuyết**, sẽ đối chiếu ảnh ở Task-10-07.
pub const PASSWORD_MASK: char = '*';

/// Thông số vẽ chữ của một widget.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSpec {
    /// Nội dung hiển thị (đã ghép prefix, đã áp `MaxLen`/mặt khẩu).
    pub text: Arc<str>,
    /// Cỡ font (chiều cao ô).
    pub font: u16,
    /// Màu chữ.
    pub color: [u8; 3],
    /// Màu viền (nếu có).
    pub border: Option<[u8; 3]>,
    /// Căn ngang 0..2.
    pub h_align: u8,
    /// Căn dọc 0..2.
    pub v_align: u8,
    /// Cho phép nhiều dòng.
    pub multiline: bool,
    /// Khoảng cách dòng thêm (px).
    pub row_space: i32,
    /// Đang ở chế độ mật khẩu.
    pub password: bool,
    /// Giới hạn ký tự (`MaxLen`).
    pub max_len: Option<usize>,
    /// Lệch cuộn ngang/dọc (cho `WndRichText` và danh sách).
    pub scroll: (i32, i32),
    /// Giá trị thô `Type` (ô nhập) — ngữ nghĩa chưa chốt (U14).
    pub edit_type: Option<i32>,
}

/// Cắt chuỗi theo **số ký tự Unicode**.
pub fn apply_max_len(text: &str, max_len: Option<usize>) -> String {
    match max_len {
        Some(limit) if limit > 0 => text.chars().take(limit).collect(),
        _ => text.to_string(),
    }
}

/// Thay mọi ký tự bằng mặt nạ (giữ nguyên `<enter/>`? — không, hiển thị thô).
pub fn apply_password(text: &str) -> String {
    text.chars().map(|_| PASSWORD_MASK).collect()
}

/// Khoá chứa nội dung chính theo lớp.
fn content_key(class: &WndClass) -> Option<&'static str> {
    match behavior_for(class) {
        Behavior::Text | Behavior::RichText | Behavior::PrefixText | Behavior::Edit => {
            Some("$Text")
        }
        Behavior::Button => Some("$Label"),
        _ => None,
    }
}

/// Thông số vẽ chữ của widget, `None` nếu lớp không có chữ hoặc nội dung rỗng.
pub fn text_spec(widget: &Widget) -> Option<TextSpec> {
    let class = &widget.class;
    let key = content_key(class)?;

    let main = widget.props.get_text(key);
    // Only KWndPrefixText reads `$PrefixText`; plain KWndText ignores it (see docs/evidence/role-select-wire-and-3d-preview.md).
    let prefix = if *class == WndClass::WndPrefixText {
        widget.props.get_text("$PrefixText")
    } else {
        None
    };
    let mut text = match (prefix, main) {
        (Some(prefix), Some(main)) if !prefix.trim().is_empty() => format!("{prefix}{main}"),
        (_, Some(main)) => main.to_string(),
        (Some(prefix), None) if !prefix.trim().is_empty() => prefix.to_string(),
        _ => return None,
    };
    if text.trim().is_empty() {
        return None;
    }

    let max_len = widget
        .props
        .get_i32("MaxLen")
        .filter(|value| *value > 0)
        .map(|value| value as usize);
    let password = widget.props.get_bool("Password").unwrap_or(false);

    // Với ô nhập: áp giới hạn trước, rồi mặt nạ (đếm đúng số ký tự gốc).
    if behavior_for(class) == Behavior::Edit {
        text = apply_max_len(&text, max_len);
        if password {
            text = apply_password(&text);
        }
    }

    Some(TextSpec {
        text: Arc::from(text.as_str()),
        font: widget
            .props
            .get_i32("Font")
            .map(|value| value.clamp(1, 200) as u16)
            .unwrap_or(12),
        color: widget
            .props
            .get_color("Color")
            .or_else(|| widget.props.get_color("FontColor"))
            .unwrap_or([255, 255, 255]),
        // Default KWndText/KWndPrefixText/KWndRichText borders to black (z_unpacked.exe 0x00689fb8).
        // See docs/evidence/asf-font-rle-border-and-metrics-parity.md.
        border: widget
            .props
            .get_color("BorderColor")
            .or_else(|| widget.props.get_color("FontBorderColor"))
            .or_else(|| {
                matches!(
                    behavior_for(class),
                    Behavior::Text | Behavior::PrefixText | Behavior::RichText
                )
                .then_some([0, 0, 0])
            }),
        h_align: widget
            .props
            .get_i32("HAlign")
            .map(|value| value.clamp(0, 2) as u8)
            .unwrap_or(0),
        v_align: widget
            .props
            .get_i32("VAlign")
            .map(|value| value.clamp(0, 2) as u8)
            .unwrap_or(0),
        multiline: widget.props.get_bool("MultiLine").unwrap_or(false),
        row_space: widget
            .props
            .get_i32("RowSpace")
            .or_else(|| widget.props.get_i32("RowSpacing"))
            .unwrap_or(0),
        password,
        max_len,
        scroll: (
            widget.props.get_i32("ScrollOffsetX").unwrap_or(0),
            widget.props.get_i32("ScrollOffsetY").unwrap_or(0),
        ),
        edit_type: widget.props.get_i32("Type"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::{PropertyBag, RawValue};
    use crate::tree::Widget;

    fn widget(class: WndClass, pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        Widget::new("T", class, 0, RectI::new(0, 0, 100, 20), props)
    }

    #[test]
    fn text_content_from_label_and_text() {
        assert_eq!(
            text_spec(&widget(WndClass::WndText, &[("$Text", "abc")]))
                .unwrap()
                .text
                .as_ref(),
            "abc"
        );
        assert_eq!(
            text_spec(&widget(WndClass::WndLabeledBtn, &[("$Label", "go")]))
                .unwrap()
                .text
                .as_ref(),
            "go"
        );
        assert!(text_spec(&widget(WndClass::WndImage, &[])).is_none());
        assert!(text_spec(&widget(WndClass::WndText, &[("$Text", "   ")])).is_none());
    }

    #[test]
    fn prefix_is_joined_and_keeps_spaces() {
        let spec = text_spec(&widget(
            WndClass::WndPrefixText,
            &[("$PrefixText", "Tên: "), ("$Text", "Kiếm")],
        ))
        .unwrap();
        assert_eq!(spec.text.as_ref(), "Tên: Kiếm");

        let plain = text_spec(&widget(
            WndClass::WndText,
            &[("$PrefixText", "Tên"), ("$Text", "cbtest")],
        ))
        .unwrap();
        assert_eq!(plain.text.as_ref(), "cbtest");
    }

    #[test]
    fn style_properties_with_defaults() {
        let spec = text_spec(&widget(WndClass::WndText, &[("$Text", "x")])).unwrap();
        assert_eq!(spec.font, 12);
        assert_eq!(spec.color, [255, 255, 255]);
        assert_eq!(spec.border, Some([0, 0, 0]));
        assert_eq!(spec.h_align, 0);
        assert_eq!(spec.v_align, 0);
        assert!(!spec.multiline);

        // PrefixText and RichText also default to black border when omitted; Button and Edit stay None.
        assert_eq!(
            text_spec(&widget(WndClass::WndPrefixText, &[("$Text", "x")]))
                .unwrap()
                .border,
            Some([0, 0, 0])
        );
        assert_eq!(
            text_spec(&widget(WndClass::WndRichText, &[("$Text", "x")]))
                .unwrap()
                .border,
            Some([0, 0, 0])
        );
        assert_eq!(
            text_spec(&widget(WndClass::WndLabeledBtn, &[("$Label", "go")]))
                .unwrap()
                .border,
            None
        );
        assert_eq!(
            text_spec(&widget(WndClass::WndEdit, &[("$Text", "x")]))
                .unwrap()
                .border,
            None
        );

        let spec = text_spec(&widget(
            WndClass::WndText,
            &[
                ("$Text", "x"),
                ("Font", "16"),
                ("Color", "166,255,202"),
                ("BorderColor", "10,20,30"),
                ("HAlign", "9"),
                ("VAlign", "2"),
                ("MultiLine", "1"),
                ("RowSpace", "3"),
                ("ScrollOffsetX", "-4"),
            ],
        ))
        .unwrap();
        assert_eq!(spec.font, 16);
        assert_eq!(spec.color, [166, 255, 202]);
        assert_eq!(spec.border, Some([10, 20, 30]));
        assert_eq!(spec.h_align, 2, "giá trị lạ bị kẹp");
        assert_eq!(spec.v_align, 2);
        assert!(spec.multiline);
        assert_eq!(spec.row_space, 3);
        assert_eq!(spec.scroll.0, -4);
    }

    #[test]
    fn max_len_counts_unicode_chars() {
        assert_eq!(apply_max_len("Nguyễn Hoàng", Some(6)), "Nguyễn");
        assert_eq!(apply_max_len("Nguyễn", None), "Nguyễn");
        assert_eq!(
            apply_max_len("Nguyễn", Some(0)),
            "Nguyễn",
            "0 = không giới hạn"
        );
    }

    #[test]
    fn edit_applies_max_len_then_mask() {
        let spec = text_spec(&widget(
            WndClass::WndEdit,
            &[
                ("$Text", "Nguyễn Hoàng"),
                ("MaxLen", "6"),
                ("Password", "1"),
            ],
        ))
        .unwrap();
        assert_eq!(spec.text.chars().count(), 6);
        assert!(spec.text.chars().all(|ch| ch == PASSWORD_MASK));
        assert!(spec.password);
        assert_eq!(spec.max_len, Some(6));
    }

    #[test]
    fn plain_text_is_not_truncated() {
        // `MaxLen` trên WndText chỉ có nghĩa với ô nhập (dữ liệu thật có MaxLen trên WndText).
        let spec = text_spec(&widget(
            WndClass::WndText,
            &[("$Text", "abcdef"), ("MaxLen", "3")],
        ))
        .unwrap();
        assert_eq!(spec.text.as_ref(), "abcdef");
        assert_eq!(spec.max_len, Some(3), "vẫn ghi nhận để tầng trên dùng");
    }

    #[test]
    fn prefix_alone_still_renders() {
        let spec = text_spec(&widget(WndClass::WndPrefixText, &[("$PrefixText", "Hi:")])).unwrap();
        assert_eq!(spec.text.as_ref(), "Hi:");
    }
}
