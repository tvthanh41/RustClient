//! Nhóm **nút bấm**: `WndButton`, `WndLabeledBtn`, `WndLabeledButton`,
//! `WndPureTextBtn`, `WndHelpButton`, `WndFlashLabeledButton`.
//!
//! Sáu lớp dùng **chung một bộ quy tắc** vì dữ liệu giống nhau (đo trên `ui.pak`):
//! `Image`, `Up/Down/Over/OverFrame/DisableFrame`, `$Label`/`$Text`, `LabelYOffset`,
//! `Color/OverColor/CheckedColor/DisableColor`, `BorderColor/OverBorderColor`,
//! `CheckBox`/`CheckOver`, `$Tip`, `NoOverSound`, `SendHoldMsg`, `Script`, `IgnoreClick`.
//!
//! ## Thứ tự ưu tiên khung (theo đặc tả Task-10-06 §2.1)
//! `Disabled` → `Down` → `Over`/`OverFrame` (hoặc `CheckOver` khi đã chọn) → `Up` → `Frame`.
//! `DisableFrame=-1` (rất phổ biến) = "không có khung disable".

use std::sync::Arc;

use crate::script_action::{parse_script, ScriptAction};
use crate::tree::{Widget, WidgetFlags, WidgetState};

/// Trạng thái hiển thị của nút sau khi gộp cờ + trạng thái chuột.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVisual {
    /// Bình thường.
    Normal,
    /// Chuột đang trên nút.
    Hover,
    /// Chuột đang giữ trên nút.
    Pressed,
    /// Bị vô hiệu.
    Disabled,
}

/// Nhãn chữ của nút (đã áp màu theo trạng thái).
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonLabel {
    /// Nội dung.
    pub text: Arc<str>,
    /// Cỡ font.
    pub font: u16,
    /// Màu chữ.
    pub color: [u8; 3],
    /// Màu viền.
    pub border: Option<[u8; 3]>,
    /// Căn ngang (nút mặc định **giữa** = 1).
    pub h_align: u8,
    /// Căn dọc (nút mặc định **giữa** = 1).
    pub v_align: u8,
    /// `LabelYOffset` — **khoảng chèn từ mép trên** của nút (không phải độ lệch
    /// thêm vào vị trí căn giữa).
    ///
    /// Đo trên 495 nút có nhãn: `LabelYOffset ≈ (Height − Font) / 2` ở **76%** mẫu
    /// (±1 px), ví dụ `(offset 3, H 19, font 12)`, `(3, 20, 12)`, `(4, 22, 12)`.
    /// Vì vậy khi khoá này **có mặt**, nhãn được vẽ từ mép trên + offset; khi
    /// **thiếu**, nhãn mới căn giữa theo `VAlign`.
    pub y_offset: Option<i32>,
}

/// Thông số đầy đủ của một nút.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonSpec {
    /// Trạng thái hiển thị.
    pub visual: ButtonVisual,
    /// Nhãn (nếu có).
    pub label: Option<ButtonLabel>,
    /// Là nút toggle (`CheckBox=1`, 230 mẫu).
    pub checkbox: bool,
    /// Đang được chọn.
    pub checked: bool,
    /// Tooltip (`$Tip`).
    pub tip: Option<Arc<str>>,
    /// Hành động từ `Script=`.
    pub script: Option<ScriptAction>,
    /// Chuỗi `Script=` gốc (để chuyển tiếp khi cần).
    pub script_raw: Option<Arc<str>>,
    /// Dedicated `KWndHelpButton` `"Script"` value (`0x0074f7b0` `[+0x22c]`), `None` for other button classes.
    /// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.4).
    pub help_script: Option<Arc<str>>,
    /// `IgnoreClick=1` — vẫn hover nhưng không phát click.
    pub ignore_click: bool,
    /// `NoOverSound=1` — không phát âm thanh hover.
    pub no_over_sound: bool,
    /// `SendHoldMsg=1` — lặp hành động khi giữ chuột.
    pub send_hold: bool,
    /// Chu kỳ lặp (`SendMsgInterval`, mặc định 1000 ms — U21).
    pub hold_interval_ms: u32,
}

/// Thời gian lặp mặc định khi thiếu `SendMsgInterval` (U21: dữ liệu thật dùng 1000–15000 ms).
pub const DEFAULT_HOLD_INTERVAL_MS: u32 = 1000;

/// Trạng thái hiển thị hiện tại của widget.
pub fn visual_state(widget: &Widget) -> ButtonVisual {
    if widget.flags.contains(WidgetFlags::DISABLED) || widget.state == WidgetState::Disabled {
        return ButtonVisual::Disabled;
    }
    match widget.state {
        WidgetState::Pressed => ButtonVisual::Pressed,
        WidgetState::Hover => ButtonVisual::Hover,
        _ => ButtonVisual::Normal,
    }
}

/// Widget đang ở trạng thái "đã chọn".
pub fn is_checked(widget: &Widget) -> bool {
    widget.flags.contains(WidgetFlags::CHECKED)
}

fn color_or(widget: &Widget, key: &str, fallback: [u8; 3]) -> [u8; 3] {
    widget.props.get_color(key).unwrap_or(fallback)
}

fn border_of(widget: &Widget, key: &str, fallback: Option<[u8; 3]>) -> Option<[u8; 3]> {
    widget.props.get_color(key).or(fallback)
}

/// Màu nhãn theo trạng thái (thứ tự: disabled → hover → checked → thường).
fn label_colors(
    widget: &Widget,
    visual: ButtonVisual,
    checked: bool,
) -> ([u8; 3], Option<[u8; 3]>) {
    let base = color_or(widget, "Color", [255, 255, 255]);
    let base_border = widget.props.get_color("BorderColor");

    match visual {
        ButtonVisual::Disabled => (color_or(widget, "DisableColor", base), base_border),
        ButtonVisual::Hover | ButtonVisual::Pressed => {
            // Khi đã chọn: ưu tiên `OverColor` nếu có, nếu không giữ `CheckedColor`.
            let hover_color = color_or(widget, "OverColor", [0, 0, 0]);
            let hover_border = widget.props.get_color("OverBorderColor");
            let has_hover_color = widget.props.get_color("OverColor").is_some();
            if checked && !has_hover_color {
                (
                    color_or(widget, "CheckedColor", base),
                    border_of(widget, "CheckedBorderColor", base_border),
                )
            } else {
                (
                    if has_hover_color { hover_color } else { base },
                    hover_border.or(base_border),
                )
            }
        }
        ButtonVisual::Normal => {
            if checked {
                (
                    color_or(widget, "CheckedColor", base),
                    border_of(widget, "CheckedBorderColor", base_border),
                )
            } else {
                (base, base_border)
            }
        }
    }
}

/// Đọc thông số nút; `None` nếu lớp không phải nút.
pub fn button_spec(widget: &Widget) -> Option<ButtonSpec> {
    if !crate::widgets::registry::is_button_class(&widget.class) {
        return None;
    }
    let visual = visual_state(widget);
    let checked = is_checked(widget);

    let label_text = widget
        .props
        .get_text("$Label")
        .or_else(|| widget.props.get_text("$Text"));
    let (color, border) = label_colors(widget, visual, checked);

    let label = label_text.and_then(|text| {
        if text.trim().is_empty() {
            return None;
        }
        Some(ButtonLabel {
            text: Arc::from(text.as_ref()),
            font: widget
                .props
                .get_i32("Font")
                .map(|value| value.clamp(1, 200) as u16)
                .unwrap_or(12),
            color,
            border,
            h_align: widget
                .props
                .get_i32("HAlign")
                .map(|value| value.clamp(0, 2) as u8)
                .unwrap_or(1),
            v_align: widget
                .props
                .get_i32("VAlign")
                .map(|value| value.clamp(0, 2) as u8)
                .unwrap_or(1),
            y_offset: widget.props.get_i32("LabelYOffset"),
        })
    });

    let script_raw: Option<Arc<str>> = widget
        .props
        .get_text("Script")
        .filter(|text| !text.trim().is_empty())
        .map(|raw| Arc::from(raw.as_ref()));
    let script = script_raw.as_deref().map(parse_script);
    let help_script = if matches!(widget.class, crate::layout::WndClass::WndHelpButton) {
        script_raw.clone()
    } else {
        None
    };

    Some(ButtonSpec {
        visual,
        label,
        checkbox: widget.props.get_bool("CheckBox").unwrap_or(false),
        checked,
        tip: widget
            .props
            .get_text("$Tip")
            .filter(|text| !text.trim().is_empty())
            .map(|text| Arc::from(text.as_ref())),
        script,
        script_raw,
        help_script,
        ignore_click: widget.flags.contains(WidgetFlags::IGNORE_CLICK)
            || widget.props.get_bool("IgnoreClick").unwrap_or(false),
        no_over_sound: widget.props.get_bool("NoOverSound").unwrap_or(false),
        send_hold: widget.props.get_bool("SendHoldMsg").unwrap_or(false),
        hold_interval_ms: widget
            .props
            .get_i32("SendMsgInterval")
            .filter(|value| *value > 0)
            .map(|value| value as u32)
            .unwrap_or(DEFAULT_HOLD_INTERVAL_MS),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::{PropertyBag, RawValue, WndClass};

    fn button(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        let mut widget = Widget::new(
            "Btn",
            WndClass::WndLabeledBtn,
            0,
            RectI::new(0, 0, 60, 24),
            props,
        );
        widget.flags = WidgetFlags::INTERACTIVE;
        widget
    }

    #[test]
    fn label_defaults_to_centered() {
        let spec = button_spec(&button(&[("$Label", "OK")])).unwrap();
        let label = spec.label.unwrap();
        assert_eq!(label.text.as_ref(), "OK");
        assert_eq!(label.h_align, 1, "nút mặc định căn giữa");
        assert_eq!(label.v_align, 1);
        assert_eq!(label.font, 12);
        assert_eq!(label.y_offset, None);
    }

    #[test]
    fn label_colors_follow_state() {
        let mut w = button(&[
            ("$Label", "OK"),
            ("Color", "166,255,202"),
            ("BorderColor", "0,0,0"),
            ("OverColor", "255,255,0"),
            ("OverBorderColor", "9,9,9"),
            ("CheckedColor", "1,2,3"),
            ("DisableColor", "7,7,7"),
            ("LabelYOffset", "3"),
        ]);

        let normal = button_spec(&w).unwrap().label.unwrap();
        assert_eq!(normal.color, [166, 255, 202]);
        assert_eq!(normal.border, Some([0, 0, 0]));
        assert_eq!(normal.y_offset, Some(3));

        w.state = WidgetState::Hover;
        let hover = button_spec(&w).unwrap().label.unwrap();
        assert_eq!(hover.color, [255, 255, 0]);
        assert_eq!(hover.border, Some([9, 9, 9]));

        w.state = WidgetState::Normal;
        w.flags.insert(WidgetFlags::CHECKED);
        let checked = button_spec(&w).unwrap().label.unwrap();
        assert_eq!(checked.color, [1, 2, 3], "CheckedColor khi đã chọn");

        w.state = WidgetState::Hover;
        let checked_hover = button_spec(&w).unwrap().label.unwrap();
        assert_eq!(
            checked_hover.color,
            [255, 255, 0],
            "hover thắng CheckedColor khi có OverColor"
        );

        w.state = WidgetState::Normal;
        w.flags.remove(WidgetFlags::CHECKED);
        w.flags.insert(WidgetFlags::DISABLED);
        let disabled = button_spec(&w).unwrap().label.unwrap();
        assert_eq!(disabled.color, [7, 7, 7]);
    }

    #[test]
    fn checked_without_over_color_keeps_checked_color_on_hover() {
        let mut w = button(&[
            ("$Label", "x"),
            ("Color", "10,10,10"),
            ("CheckedColor", "20,20,20"),
        ]);
        w.flags.insert(WidgetFlags::CHECKED);
        w.state = WidgetState::Hover;
        assert_eq!(button_spec(&w).unwrap().label.unwrap().color, [20, 20, 20]);
    }

    #[test]
    fn checkbox_and_tooltip_and_script_flags() {
        let spec = button(&[
            ("$Label", "C"),
            ("CheckBox", "1"),
            ("$Tip", "bật/tắt"),
            ("Script", r#"Open("help", "x")"#),
            ("NoOverSound", "1"),
            ("SendHoldMsg", "1"),
            ("SendMsgInterval", "3000"),
            ("IgnoreClick", "1"),
        ]);
        let spec = button_spec(&spec).unwrap();
        assert!(spec.checkbox);
        assert_eq!(spec.tip.as_deref(), Some("bật/tắt"));
        assert!(spec.script.as_ref().unwrap().is_open_screen());
        assert!(spec.no_over_sound);
        assert!(spec.send_hold);
        assert_eq!(spec.hold_interval_ms, 3000);
        assert!(spec.ignore_click);
    }

    #[test]
    fn hold_interval_defaults_when_missing_or_zero() {
        assert_eq!(
            button_spec(&button(&[("$Label", "x")]))
                .unwrap()
                .hold_interval_ms,
            DEFAULT_HOLD_INTERVAL_MS
        );
        assert_eq!(
            button_spec(&button(&[("$Label", "x"), ("SendMsgInterval", "0")]))
                .unwrap()
                .hold_interval_ms,
            DEFAULT_HOLD_INTERVAL_MS
        );
    }

    #[test]
    fn empty_label_is_none_but_icon_button_still_valid() {
        let spec = button_spec(&button(&[("$Label", "  ")])).unwrap();
        assert!(spec.label.is_none());
        assert_eq!(spec.visual, ButtonVisual::Normal);
    }

    #[test]
    fn visual_state_priority() {
        let mut w = button(&[]);
        assert_eq!(visual_state(&w), ButtonVisual::Normal);
        w.state = WidgetState::Hover;
        assert_eq!(visual_state(&w), ButtonVisual::Hover);
        w.state = WidgetState::Pressed;
        assert_eq!(visual_state(&w), ButtonVisual::Pressed);
        w.flags.insert(WidgetFlags::DISABLED);
        assert_eq!(visual_state(&w), ButtonVisual::Disabled);
    }

    #[test]
    fn script_only_from_property_not_empty() {
        assert!(button_spec(&button(&[("Script", "   ")]))
            .unwrap()
            .script
            .is_none());
    }
}
