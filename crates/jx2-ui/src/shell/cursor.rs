//! Con trỏ chuột theo kết quả hit-test.

use crate::geometry::PointI;
use crate::tree::{UiTree, WidgetId};
use crate::widgets::button::button_spec;
use crate::widgets::edit::edit_spec;
use crate::widgets::registry::is_interactive_class;

/// Loại con trỏ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorKind {
    /// Mũi tên mặc định.
    #[default]
    Arrow,
    /// Bàn tay (bấm được).
    Hand,
    /// Con nháy văn bản (ô nhập).
    Text,
    /// Bốn mũi tên (đang kéo).
    SizeAll,
    /// Cấm (đích không nhận thả).
    Forbidden,
}

impl CursorKind {
    /// Mã chuẩn để tầng hiển thị đổi con trỏ.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Hand => "Hand",
            Self::Text => "Text",
            Self::SizeAll => "SizeAll",
            Self::Forbidden => "Forbidden",
        }
    }
}

/// Chọn con trỏ theo widget dưới chuột.
pub fn cursor_for(tree: &UiTree, point: PointI, dragging: bool) -> CursorKind {
    if dragging {
        return CursorKind::SizeAll;
    }
    let Some(id) = tree.hit_test_interactive(point) else {
        return CursorKind::Arrow;
    };
    cursor_for_widget(tree, id)
}

/// Chọn con trỏ cho một widget cụ thể.
pub fn cursor_for_widget(tree: &UiTree, id: WidgetId) -> CursorKind {
    let Some(widget) = tree.widget(id) else {
        return CursorKind::Arrow;
    };
    if edit_spec(widget).is_some() {
        return CursorKind::Text;
    }
    if button_spec(widget).is_some() || is_interactive_class(&widget.class) {
        return CursorKind::Hand;
    }
    CursorKind::Arrow
}
