//! Kéo–thả vật phẩm giữa các ô (`WndObjectMatrix`/`WndObjectBox`).
//!
//! ## Mô hình (U2 — chưa đối chứng bằng client gốc)
//! - Nhấn trong ô **có vật phẩm** ⇒ `Armed`; di chuyển quá **ngưỡng 4 px** ⇒ `Dragging`.
//!   Dưới ngưỡng thì khi nhả coi như **click** (không phải kéo).
//! - `Dragging` ⇒ bám icon "ghost" theo con trỏ; ghost **không** nằm trong cây widget
//!   nên không tham gia hit-test.
//! - Nhả trên ô đích: `DropTarget::can_accept` quyết định `Moved`/`Swapped`/`Rejected`.
//! - Nhả ngoài mọi đích hoặc `Esc` ⇒ `Cancelled` — **không** phát `ItemMove` (không mất đồ).
//!
//! Khoá `AcceptDrop`/`DragImage` **không có** trong `ui.pak` ⇒ hành vi do code quyết
//! định, không cấu hình bằng INI (đúng như RE-FINDINGS ghi).

use std::sync::Arc;

use crate::geometry::{PointI, RectI};
use crate::tree::WidgetId;

/// Ngưỡng di chuyển để coi là kéo (px) — U2, giả thuyết 4 px.
pub const DRAG_THRESHOLD: i32 = 4;

/// Độ mờ của icon ghost (0..255) — U2, giả thuyết.
pub const GHOST_ALPHA: u8 = 200;

/// Tham chiếu một ô (matrix + toạ độ ô).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotRef {
    /// Widget matrix chứa ô.
    pub matrix: WidgetId,
    /// Cột.
    pub col: u16,
    /// Hàng.
    pub row: u16,
}

impl SlotRef {
    /// Tạo tham chiếu ô.
    pub const fn new(matrix: WidgetId, col: u16, row: u16) -> Self {
        Self { matrix, col, row }
    }
}

/// Ảnh ghost bám con trỏ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragIcon {
    /// Đường dẫn sprite (byte GBK gốc chưa băm).
    pub image: Arc<str>,
    /// Khung sprite.
    pub frame: u16,
    /// Kích thước hiển thị.
    pub size: (i32, i32),
    /// Độ mờ.
    pub alpha: u8,
}

impl DragIcon {
    /// Tạo icon ghost.
    pub fn new(image: impl Into<Arc<str>>, size: (i32, i32)) -> Self {
        Self {
            image: image.into(),
            frame: 0,
            size,
            alpha: GHOST_ALPHA,
        }
    }

    /// Khung ghost quanh con trỏ (giữ tâm ở con trỏ).
    pub fn ghost_rect(&self, cursor: PointI) -> RectI {
        RectI::new(
            cursor.x - self.size.0 / 2,
            cursor.y - self.size.1 / 2,
            self.size.0.max(1),
            self.size.1.max(1),
        )
    }
}

/// Pha kéo–thả.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragPhase {
    /// Không kéo.
    Idle,
    /// Đã nhấn trong ô nhưng chưa vượt ngưỡng.
    Armed {
        /// Ô nguồn.
        source: SlotRef,
        /// Điểm nhấn ban đầu.
        start: PointI,
    },
    /// Đang kéo.
    Dragging {
        /// Ô nguồn.
        source: SlotRef,
        /// Icon bám con trỏ.
        icon: DragIcon,
        /// Vị trí con trỏ.
        at: PointI,
    },
}

/// Kết quả một lần thả.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropResult {
    /// Đã chuyển vật phẩm sang ô đích.
    Moved,
    /// Đã hoán đổi hai ô.
    Swapped,
    /// Đích từ chối.
    Rejected,
    /// Huỷ (ngoài đích/Esc) — dữ liệu không đổi.
    Cancelled,
}

/// Đích nhận thả.
pub trait DropTarget {
    /// Ô tại toạ độ (nếu có).
    fn hit_slot(&self, point: PointI) -> Option<SlotRef>;
    /// Có nhận vật phẩm từ `source` vào `slot` không.
    fn can_accept(&self, source: &SlotRef, slot: &SlotRef) -> bool;
    /// Thực hiện thả.
    fn on_drop(&mut self, source: &SlotRef, slot: &SlotRef) -> DropResult;
}

/// Máy trạng thái kéo–thả.
#[derive(Debug, Clone)]
pub struct DragManager {
    phase: DragPhase,
    /// Ô đích đang trỏ tới (để highlight).
    hover: Option<SlotRef>,
    /// Icon giữ lại từ lúc `Armed` tới lúc vượt ngưỡng.
    pending_icon: Option<DragIcon>,
    threshold: i32,
}

impl Default for DragManager {
    fn default() -> Self {
        Self::new(DRAG_THRESHOLD)
    }
}

impl DragManager {
    /// Tạo với ngưỡng tuỳ chọn.
    pub fn new(threshold: i32) -> Self {
        Self {
            phase: DragPhase::Idle,
            hover: None,
            pending_icon: None,
            threshold: threshold.max(1),
        }
    }

    /// Pha hiện tại.
    pub fn phase(&self) -> &DragPhase {
        &self.phase
    }

    /// Ô đích đang trỏ.
    pub fn hover(&self) -> Option<SlotRef> {
        self.hover
    }

    /// Đang kéo thật sự (đã vượt ngưỡng).
    pub fn is_dragging(&self) -> bool {
        matches!(self.phase, DragPhase::Dragging { .. })
    }

    /// Đã nhấn trong ô (chưa chắc kéo).
    pub fn is_armed(&self) -> bool {
        matches!(self.phase, DragPhase::Armed { .. })
    }

    /// Bắt đầu nhấn trong ô có vật phẩm.
    pub fn begin(&mut self, source: SlotRef, at: PointI, icon: DragIcon) {
        self.phase = DragPhase::Armed { source, start: at };
        self.pending_icon = Some(icon);
    }

    /// Cập nhật khi di chuyển: vượt ngưỡng ⇒ chuyển sang `Dragging`.
    ///
    /// Trả `true` nếu vừa chuyển sang kéo.
    pub fn update(&mut self, at: PointI) -> bool {
        match self.phase.clone() {
            DragPhase::Armed { source, start } => {
                let dx = (at.x - start.x).abs();
                let dy = (at.y - start.y).abs();
                if dx.max(dy) >= self.threshold {
                    let icon = self
                        .pending_icon
                        .clone()
                        .unwrap_or_else(|| DragIcon::new("", (16, 16)));
                    self.phase = DragPhase::Dragging { source, icon, at };
                    return true;
                }
                false
            }
            DragPhase::Dragging { source, icon, .. } => {
                self.phase = DragPhase::Dragging { source, icon, at };
                false
            }
            DragPhase::Idle => false,
        }
    }

    /// Cập nhật ô đích đang trỏ (để highlight).
    pub fn set_hover(&mut self, slot: Option<SlotRef>) {
        self.hover = slot;
    }

    /// Nhả chuột.
    ///
    /// - Chưa vượt ngưỡng ⇒ `None` (coi như click, tầng trên tự xử lý).
    /// - Đang kéo ⇒ trả kết quả thả.
    pub fn release(&mut self, target: Option<&mut dyn DropTarget>) -> Option<DropResult> {
        let phase = std::mem::replace(&mut self.phase, DragPhase::Idle);
        let hover = self.hover.take();
        self.pending_icon = None;
        match phase {
            DragPhase::Dragging { source, .. } => {
                let (Some(target), Some(slot)) = (target, hover) else {
                    return Some(DropResult::Cancelled);
                };
                if !target.can_accept(&source, &slot) {
                    return Some(DropResult::Rejected);
                }
                Some(target.on_drop(&source, &slot))
            }
            DragPhase::Armed { .. } | DragPhase::Idle => None,
        }
    }

    /// Huỷ kéo (Esc hoặc mất focus).
    pub fn cancel(&mut self) -> bool {
        let was = self.is_dragging();
        self.phase = DragPhase::Idle;
        self.hover = None;
        self.pending_icon = None;
        was
    }

    /// Icon đang giữ (dùng cho test).
    pub fn pending_icon(&self) -> Option<&DragIcon> {
        self.pending_icon.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(col: u16, row: u16) -> SlotRef {
        SlotRef::new(WidgetId::new(1, 0), col, row)
    }

    struct Target {
        accept: bool,
        slot: Option<SlotRef>,
        drops: usize,
    }

    impl DropTarget for Target {
        fn hit_slot(&self, _point: PointI) -> Option<SlotRef> {
            self.slot
        }

        fn can_accept(&self, _source: &SlotRef, _slot: &SlotRef) -> bool {
            self.accept
        }

        fn on_drop(&mut self, _source: &SlotRef, _slot: &SlotRef) -> DropResult {
            self.drops += 1;
            DropResult::Moved
        }
    }

    #[test]
    fn below_threshold_is_a_click_not_drag() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        assert!(drag.is_armed() && !drag.is_dragging());
        assert!(!drag.update(PointI::new(13, 13)), "3 px < ngưỡng");
        let mut target = Target {
            accept: true,
            slot: Some(slot(1, 0)),
            drops: 0,
        };
        assert_eq!(drag.release(Some(&mut target)), None, "coi như click");
        assert_eq!(target.drops, 0);
    }

    #[test]
    fn crossing_threshold_starts_dragging() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        assert!(drag.update(PointI::new(14, 10)), "4 px = ngưỡng");
        assert!(drag.is_dragging());
        match drag.phase() {
            DragPhase::Dragging { source, .. } => assert_eq!(*source, slot(0, 0)),
            other => panic!("pha sai: {other:?}"),
        }
    }

    #[test]
    fn drop_on_accepting_target_moves() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        drag.update(PointI::new(20, 20));
        drag.set_hover(Some(slot(2, 1)));
        let mut target = Target {
            accept: true,
            slot: Some(slot(2, 1)),
            drops: 0,
        };
        assert_eq!(drag.release(Some(&mut target)), Some(DropResult::Moved));
        assert_eq!(target.drops, 1);
        assert!(!drag.is_dragging());
    }

    #[test]
    fn drop_on_rejecting_target_is_rejected() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        drag.update(PointI::new(20, 20));
        drag.set_hover(Some(slot(1, 1)));
        let mut target = Target {
            accept: false,
            slot: Some(slot(1, 1)),
            drops: 0,
        };
        assert_eq!(drag.release(Some(&mut target)), Some(DropResult::Rejected));
        assert_eq!(target.drops, 0, "không được đổi dữ liệu");
    }

    #[test]
    fn drop_outside_cancels_without_touching_data() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        drag.update(PointI::new(40, 40));
        assert_eq!(drag.release(None), Some(DropResult::Cancelled));
        let mut target = Target {
            accept: true,
            slot: None,
            drops: 0,
        };
        // Đích không có ô dưới con trỏ ⇒ huỷ.
        let mut drag2 = DragManager::default();
        drag2.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        drag2.update(PointI::new(50, 50));
        assert_eq!(
            drag2.release(Some(&mut target)),
            Some(DropResult::Cancelled)
        );
        assert_eq!(target.drops, 0);
    }

    #[test]
    fn escape_cancels_drag() {
        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            PointI::new(10, 10),
            DragIcon::new("x.spr", (16, 16)),
        );
        drag.update(PointI::new(30, 30));
        assert!(drag.cancel());
        assert!(!drag.is_dragging());
        assert!(drag.hover().is_none());
        assert!(!drag.cancel(), "huỷ lần hai không báo");
    }

    #[test]
    fn ghost_rect_is_centered_and_not_hit_testable() {
        let icon = DragIcon::new("item.spr", (20, 10));
        let rect = icon.ghost_rect(PointI::new(100, 100));
        assert_eq!(rect, RectI::new(90, 95, 20, 10));
        assert!(rect.contains(PointI::new(100, 100)));
        // Ghost không phải widget: không có id nào để hit-test.
        assert_eq!(icon.alpha, GHOST_ALPHA);
    }

    #[test]
    fn ghost_does_not_change_hit_test_of_tree() {
        use crate::geometry::PointI as P;
        use crate::parse_layout;
        use crate::UiTree;
        let mut tree = UiTree::from_layout(&parse_layout(
            b"[Main]\nWidth=200\nHeight=200\n[Box]\n._WndType=WndObjectBox\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=30\n",
            1,
        ));
        let root = tree.root().unwrap();
        tree.set_local_rect(root, RectI::new(0, 0, 200, 200));
        tree.apply_layout(crate::LayoutViewport::new(200, 200));
        let before = tree.hit_test_interactive(P::new(20, 20));

        let mut drag = DragManager::default();
        drag.begin(
            slot(0, 0),
            P::new(20, 20),
            DragIcon::new("ghost.spr", (40, 40)),
        );
        drag.update(P::new(60, 60));
        // Đang kéo, ghost phủ lên vùng khác — hit-test không đổi (ghost không phải widget).
        let after = tree.hit_test_interactive(P::new(20, 20));
        assert_eq!(before, after);
    }

    #[test]
    fn icon_kept_between_arm_and_drag() {
        let icon = DragIcon::new("kept.spr", (8, 8));
        let mut drag = DragManager::new(2);
        drag.begin(slot(0, 0), PointI::new(0, 0), icon.clone());
        assert!(drag.pending_icon().is_some());
        drag.update(PointI::new(5, 0));
        match drag.phase() {
            DragPhase::Dragging { icon: kept, .. } => assert_eq!(*kept, icon),
            other => panic!("pha sai: {other:?}"),
        }
    }
}
