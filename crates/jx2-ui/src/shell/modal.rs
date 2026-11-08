//! Ngăn xếp modal + `SmartEsc`.
//!
//! ## Vì sao cần (lỗi gốc FEAT-18)
//! `Ui/autoexec.lua` gán `Esc` **vô điều kiện** ⇒ 2 cửa sổ modal tranh nhau và
//! Dumper Unit tắt game. `SmartEsc` ở đây chỉ đóng **modal trên cùng** nếu modal đó
//! cho phép (`closable`), và chỉ khi không có capture chuột/đang kéo.

use crate::tree::WidgetId;

/// Định danh màn hình (duy nhất trong shell).
///
/// Không dùng `WidgetId` làm định danh màn hình: `WidgetId` chỉ duy nhất **trong một
/// cây**, nên widget gốc của hai layout khác nhau đều là `WidgetId(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScreenId(pub u64);

/// Một màn hình đang mở.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenInstance {
    /// Định danh màn hình.
    pub id: ScreenId,
    /// Widget gốc của màn hình.
    pub root: WidgetId,
    /// Hash layout (0 nếu tạo tay).
    pub hash: u32,
    /// Có phải modal (chặn input xuống dưới).
    pub modal: bool,
    /// Cho phép `Esc` đóng.
    pub closable: bool,
}

/// Ngăn xếp màn hình.
#[derive(Debug, Default)]
pub struct ScreenStack {
    screens: Vec<ScreenInstance>,
    next_id: u64,
}

impl ScreenStack {
    /// Ngăn xếp rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Số màn hình.
    pub fn len(&self) -> usize {
        self.screens.len()
    }

    /// Không có màn hình.
    pub fn is_empty(&self) -> bool {
        self.screens.is_empty()
    }

    /// Mở thêm màn hình (lên trên cùng); trả định danh mới.
    pub fn push(&mut self, root: WidgetId, hash: u32, modal: bool, closable: bool) -> ScreenId {
        let id = ScreenId(self.next_id);
        self.next_id += 1;
        self.screens.push(ScreenInstance {
            id,
            root,
            hash,
            modal,
            closable,
        });
        id
    }

    /// Màn hình trên cùng.
    pub fn top(&self) -> Option<ScreenInstance> {
        self.screens.last().copied()
    }

    /// Toàn bộ ngăn xếp (dưới → trên).
    pub fn screens(&self) -> &[ScreenInstance] {
        &self.screens
    }

    /// Có modal nào đang mở.
    pub fn has_modal(&self) -> bool {
        self.screens.iter().any(|screen| screen.modal)
    }

    /// Màn hình `screen` có được nhận input không.
    ///
    /// Khi có modal, **chỉ** modal trên cùng nhận input (không xuyên qua).
    pub fn accepts_input(&self, screen: ScreenId) -> bool {
        let Some(top) = self.screens.last() else {
            return false;
        };
        if !top.modal {
            return true;
        }
        screen == top.id
    }

    /// `SmartEsc`: đóng đúng **một** màn hình trên cùng nếu được phép.
    ///
    /// Trả màn hình vừa đóng (nếu có).
    pub fn smart_esc(&mut self, dragging: bool, captured: bool) -> Option<ScreenInstance> {
        if dragging || captured {
            return None;
        }
        let top = self.screens.last()?;
        if !top.closable {
            return None;
        }
        self.screens.pop()
    }

    /// Đóng màn hình trên cùng bất kể `closable` (dùng cho nút Close).
    pub fn pop(&mut self) -> Option<ScreenInstance> {
        self.screens.pop()
    }

    /// Xoá màn hình theo widget gốc (khi widget bị huỷ).
    pub fn remove_root(&mut self, root: WidgetId) -> bool {
        if let Some(index) = self.screens.iter().position(|screen| screen.root == root) {
            self.screens.remove(index);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(stack: &mut ScreenStack, root: u32, modal: bool, closable: bool) -> ScreenId {
        stack.push(WidgetId::new(root, 0), root, modal, closable)
    }

    #[test]
    fn modal_blocks_input_to_screens_below() {
        let mut stack = ScreenStack::new();
        let base = open(&mut stack, 1, false, true);
        assert!(stack.accepts_input(base), "không modal: màn hình nền nhận");

        let modal = open(&mut stack, 2, true, true);
        assert!(stack.accepts_input(modal));
        assert!(
            !stack.accepts_input(base),
            "modal phải chặn input phía dưới"
        );
    }

    #[test]
    fn two_modals_only_topmost_gets_input() {
        let mut stack = ScreenStack::new();
        let base = open(&mut stack, 1, false, true);
        let lower = open(&mut stack, 2, true, true);
        let top = open(&mut stack, 3, true, true);
        assert!(stack.accepts_input(top));
        assert!(!stack.accepts_input(lower), "modal dưới bị chặn");
        assert!(!stack.accepts_input(base));
    }

    #[test]
    fn screen_ids_are_unique_across_trees() {
        let mut stack = ScreenStack::new();
        let first = stack.push(WidgetId::new(0, 0), 1, false, true);
        let second = stack.push(WidgetId::new(0, 0), 2, true, true);
        assert_ne!(first, second, "cùng WidgetId(0,0) nhưng khác màn hình");
        assert!(!stack.accepts_input(first));
        assert!(stack.accepts_input(second));
    }

    #[test]
    fn smart_esc_closes_exactly_one() {
        let mut stack = ScreenStack::new();
        open(&mut stack, 1, false, true);
        open(&mut stack, 2, true, true);
        open(&mut stack, 3, true, true);
        assert_eq!(stack.smart_esc(false, false).map(|s| s.hash), Some(3));
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.smart_esc(false, false).map(|s| s.hash), Some(2));
        assert_eq!(stack.len(), 1);
        assert!(stack.top().is_some());
    }

    #[test]
    fn smart_esc_respects_closable_and_drag() {
        let mut stack = ScreenStack::new();
        open(&mut stack, 1, true, false);
        assert!(stack.smart_esc(false, false).is_none(), "không closable");

        stack.pop();
        open(&mut stack, 2, true, true);
        assert!(
            stack.smart_esc(true, false).is_none(),
            "đang kéo: không đóng"
        );
        assert!(
            stack.smart_esc(false, true).is_none(),
            "đang capture: không đóng"
        );
        assert!(stack.smart_esc(false, false).is_some());
    }

    #[test]
    fn empty_stack_is_safe() {
        let mut stack = ScreenStack::new();
        assert!(stack.top().is_none());
        assert!(stack.smart_esc(false, false).is_none());
        assert!(!stack.has_modal());
        assert!(!stack.accepts_input(ScreenId(0)));
    }
}
