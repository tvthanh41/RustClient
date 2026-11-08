//! Tooltip: hiện sau khi chuột đứng yên trên widget có `$Tip`.
//!
//! Thời gian chờ mặc định **500 ms** (U13 — chưa đo được từ client gốc), vị trí
//! dưới–phải con trỏ, tự lật khi sát biên phải/dưới để **không tràn màn hình**.

use crate::geometry::{PointI, RectI};
use crate::tree::WidgetId;

/// Thời gian chờ mặc định trước khi hiện tooltip (ms).
pub const DEFAULT_TOOLTIP_DELAY_MS: u32 = 500;

/// Khoảng lệch giữa con trỏ và tooltip (px).
pub const TOOLTIP_CURSOR_GAP: i32 = 18;

/// Quản lý trạng thái tooltip.
#[derive(Debug, Clone)]
pub struct TooltipManager {
    hovered: Option<WidgetId>,
    since_ms: u32,
    delay_ms: u32,
}

impl Default for TooltipManager {
    fn default() -> Self {
        Self::new(DEFAULT_TOOLTIP_DELAY_MS)
    }
}

impl TooltipManager {
    /// Tạo với thời gian chờ tuỳ chọn.
    pub fn new(delay_ms: u32) -> Self {
        Self {
            hovered: None,
            since_ms: 0,
            delay_ms,
        }
    }

    /// Thời gian chờ hiện tại.
    pub fn delay_ms(&self) -> u32 {
        self.delay_ms
    }

    /// Đặt lại thời gian chờ.
    pub fn set_delay_ms(&mut self, delay_ms: u32) {
        self.delay_ms = delay_ms;
    }

    /// Widget đang được theo dõi.
    pub fn hovered(&self) -> Option<WidgetId> {
        self.hovered
    }

    /// Cập nhật khi chuột vào/ra widget có tooltip.
    ///
    /// Trả `true` nếu tooltip **vừa bị tắt** (dùng để vẽ lại).
    pub fn update(&mut self, hovered: Option<WidgetId>, now_ms: u32) -> bool {
        let was_visible = self.visible(now_ms).is_some();
        if hovered != self.hovered {
            self.hovered = hovered;
            self.since_ms = now_ms;
        }
        was_visible && self.visible(now_ms).is_none()
    }

    /// Tooltip có đang hiện không (tại thời điểm `now_ms`).
    ///
    /// Chỉ phụ thuộc **thời gian** kể từ lúc bắt đầu hover, không phụ thuộc việc
    /// [`TooltipManager::update`] đã được gọi lại hay chưa (nhờ vậy test và vòng lặp
    /// frame đều cho cùng kết quả).
    pub fn visible(&self, now_ms: u32) -> Option<WidgetId> {
        let hovered = self.hovered?;
        if now_ms.saturating_sub(self.since_ms) < self.delay_ms {
            return None;
        }
        Some(hovered)
    }

    /// Buộc ẩn ngay (khi rời chuột, bấm chuột, mất focus).
    pub fn hide(&mut self) {
        self.hovered = None;
        self.since_ms = 0;
    }

    /// Thời điểm bắt đầu hover (ms) — dùng cho test.
    pub fn since_ms(&self) -> u32 {
        self.since_ms
    }
}

/// Tính vị trí tooltip: dưới–phải con trỏ, lật khi tràn biên.
pub fn place_tooltip(cursor: PointI, size: (i32, i32), viewport: RectI) -> RectI {
    let (width, height) = (size.0.max(1), size.1.max(1));
    let max_x = viewport.x + viewport.width;
    let max_y = viewport.y + viewport.height;

    let mut x = cursor.x + TOOLTIP_CURSOR_GAP;
    let mut y = cursor.y + TOOLTIP_CURSOR_GAP;

    // Lật sang trái/phải.
    if x + width > max_x {
        x = cursor.x - TOOLTIP_CURSOR_GAP - width;
    }
    // Lật lên/xuống.
    if y + height > max_y {
        y = cursor.y - TOOLTIP_CURSOR_GAP - height;
    }

    // Vẫn tràn (màn hình nhỏ) ⇒ kẹp vào trong viewport.
    let x = x.clamp(viewport.x, (max_x - width).max(viewport.x));
    let y = y.clamp(viewport.y, (max_y - height).max(viewport.y));

    RectI::new(x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(index: u32) -> WidgetId {
        WidgetId::new(index, 0)
    }

    #[test]
    fn tooltip_appears_only_after_delay() {
        let mut manager = TooltipManager::new(500);
        manager.update(Some(id(1)), 0);
        assert_eq!(manager.visible(0), None);
        assert_eq!(manager.visible(499), None);
        assert_eq!(manager.visible(500), Some(id(1)));
    }

    #[test]
    fn leaving_hides_immediately() {
        let mut manager = TooltipManager::new(500);
        manager.update(Some(id(1)), 0);
        manager.update(Some(id(1)), 600);
        assert!(manager.visible(600).is_some());
        let hid = manager.update(None, 601);
        assert!(hid, "phải báo vừa ẩn");
        assert_eq!(manager.visible(601), None);
    }

    #[test]
    fn moving_to_another_widget_restarts_delay() {
        let mut manager = TooltipManager::new(500);
        manager.update(Some(id(1)), 0);
        manager.update(Some(id(1)), 600);
        manager.update(Some(id(2)), 700);
        assert_eq!(manager.visible(700), None, "đổi widget ⇒ chờ lại");
        assert_eq!(manager.visible(1200), Some(id(2)));
    }

    #[test]
    fn no_hover_never_visible() {
        let mut manager = TooltipManager::default();
        manager.update(None, 0);
        assert_eq!(manager.visible(10_000), None);
    }

    #[test]
    fn place_below_right_by_default() {
        let viewport = RectI::new(0, 0, 1280, 720);
        let rect = place_tooltip(PointI::new(100, 100), (200, 50), viewport);
        assert_eq!(rect, RectI::new(118, 118, 200, 50));
    }

    #[test]
    fn place_flips_at_right_and_bottom_edges() {
        let viewport = RectI::new(0, 0, 1280, 720);

        let right = place_tooltip(PointI::new(1200, 100), (200, 50), viewport);
        assert!(right.x + right.width <= 1280, "không tràn phải: {right:?}");
        assert!(right.x < 1200, "lật sang trái con trỏ");

        let bottom = place_tooltip(PointI::new(100, 700), (200, 50), viewport);
        assert!(
            bottom.y + bottom.height <= 720,
            "không tràn dưới: {bottom:?}"
        );
        assert!(bottom.y < 700, "lật lên trên con trỏ");

        let corner = place_tooltip(PointI::new(1270, 715), (400, 200), viewport);
        assert!(corner.x >= 0 && corner.x + corner.width <= 1280);
        assert!(corner.y >= 0 && corner.y + corner.height <= 720);
    }

    #[test]
    fn place_clamps_when_tooltip_larger_than_viewport() {
        let viewport = RectI::new(0, 0, 100, 60);
        let rect = place_tooltip(PointI::new(50, 30), (300, 200), viewport);
        assert_eq!(rect.x, 0);
        assert_eq!(rect.y, 0);
    }

    #[test]
    fn hide_clears_state() {
        let mut manager = TooltipManager::new(0);
        manager.update(Some(id(3)), 5);
        assert_eq!(manager.visible(5), Some(id(3)));
        manager.hide();
        assert_eq!(manager.visible(5), None);
        assert!(manager.hovered().is_none());
    }
}
