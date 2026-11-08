//! Kéo cửa sổ bằng chuột (`Moveable=1`).
//!
//! Hành vi mô phỏng cửa sổ DawnUI gốc (chưa có mã máy để đối chiếu — suy luận từ
//! dữ liệu, xem `docs/tasks/FEAT-10/RE-FINDINGS.md` §10-U2):
//!
//! - Chỉ cửa sổ có `Moveable=1` mới kéo được.
//! - Nhấn chuột lên **vùng không tương tác** (nền ảnh, nhãn chữ, chính cửa sổ) rồi
//!   di chuyển ⇒ cửa sổ dời theo đúng delta con trỏ.
//! - Nhấn lên control tương tác (nút, ô nhập…) ⇒ không kéo cửa sổ.
//! - Khi đang kéo, mọi sự kiện chuột vẫn thuộc cửa sổ (mouse capture) kể cả khi con
//!   trỏ ra ngoài biên.

use crate::geometry::PointI;
use crate::tree::{UiTree, WidgetFlags, WidgetId};

/// Trạng thái kéo cửa sổ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowDrag {
    /// Cửa sổ đang bị kéo.
    pub window: WidgetId,
    /// Vị trí con trỏ ở lần cập nhật gần nhất.
    pub last: PointI,
}

impl UiTree {
    /// Cửa sổ có thể kéo được từ điểm nhấn `hit` hay không.
    ///
    /// Trả `None` nếu: không có widget dưới chuột, cửa sổ không `Moveable`, hoặc
    /// trên đường từ widget tới cửa sổ có control tương tác (nút/ô nhập…).
    pub(crate) fn drag_candidate(&self, hit: Option<WidgetId>) -> Option<WidgetId> {
        let hit = hit?;
        let root = self.root_of(hit)?;
        if !self.arena.get(root)?.flags.contains(WidgetFlags::MOVEABLE) {
            return None;
        }

        let mut current = Some(hit);
        let mut guard = 0;
        while let Some(id) = current {
            let widget = self.arena.get(id)?;
            if widget.flags.contains(WidgetFlags::INTERACTIVE) {
                return None;
            }
            if id == root {
                break;
            }
            current = widget.parent;
            guard += 1;
            if guard > 4096 {
                return None;
            }
        }
        Some(root)
    }

    /// Bắt đầu kéo cửa sổ.
    pub(crate) fn begin_drag(&mut self, window: WidgetId, pos: PointI) {
        if !self.arena.contains(window) {
            return;
        }
        self.drag = Some(WindowDrag { window, last: pos });
    }

    /// Cập nhật kéo theo vị trí con trỏ; trả `true` nếu đang kéo.
    pub(crate) fn drag_move(&mut self, pos: PointI) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        let dx = pos.x.saturating_sub(drag.last.x);
        let dy = pos.y.saturating_sub(drag.last.y);
        drag.last = pos;
        let window = drag.window;
        if dx == 0 && dy == 0 {
            return true;
        }
        let Some(widget) = self.arena.get_mut(window) else {
            self.drag = None;
            return false;
        };
        widget.local.x = widget.local.x.saturating_add(dx);
        widget.local.y = widget.local.y.saturating_add(dy);
        self.reflow_subtree(window);
        true
    }

    /// Kết thúc kéo; trả `true` nếu trước đó đang kéo.
    pub(crate) fn end_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// Đang kéo cửa sổ hay không.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Cửa sổ đang bị kéo.
    pub fn dragging_window(&self) -> Option<WidgetId> {
        self.drag.map(|drag| drag.window)
    }

    /// Vị trí tương đối hiện tại của một cửa sổ.
    pub fn window_position(&self, window: WidgetId) -> Option<PointI> {
        self.arena
            .get(window)
            .map(|widget| PointI::new(widget.local.x, widget.local.y))
    }

    /// Đặt vị trí cửa sổ và tính lại nhánh.
    pub fn set_window_position(&mut self, window: WidgetId, position: PointI) {
        if let Some(widget) = self.arena.get_mut(window) {
            widget.local.x = position.x;
            widget.local.y = position.y;
        }
        self.reflow_subtree(window);
    }
}
