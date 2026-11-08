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
///
/// `K` là định danh widget đang trỏ. Mặc định [`WidgetId`] (dùng trong một cây);
/// shell đa màn hình dùng `(ScreenId, WidgetId)` để cùng một `WidgetId` ở hai màn
/// hình không bị lẫn tooltip.
#[derive(Debug, Clone)]
pub struct TooltipManager<K = WidgetId> {
    hovered: Option<K>,
    since_ms: u32,
    delay_ms: u32,
}

impl<K> Default for TooltipManager<K> {
    fn default() -> Self {
        Self::new(DEFAULT_TOOLTIP_DELAY_MS)
    }
}

impl<K> TooltipManager<K> {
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

impl<K: Copy + PartialEq> TooltipManager<K> {
    /// Widget đang được theo dõi.
    pub fn hovered(&self) -> Option<K> {
        self.hovered
    }

    /// Cập nhật khi chuột vào/ra widget có tooltip.
    ///
    /// Trả `true` nếu tooltip **vừa bị tắt** (dùng để vẽ lại).
    pub fn update(&mut self, hovered: Option<K>, now_ms: u32) -> bool {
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
    pub fn visible(&self, now_ms: u32) -> Option<K> {
        let hovered = self.hovered?;
        if now_ms.saturating_sub(self.since_ms) < self.delay_ms {
            return None;
        }
        Some(hovered)
    }
}

/// Kích thước hộp tooltip ước lượng (rộng, cao).
///
/// Shell chạy headless nên không có bộ font; ước lượng theo bề rộng ký tự:
/// ký tự CJK/toàn khối ≈ 1 em, ký tự Latin ≈ 0.6 em. Đủ để hộp **không cắt chữ**;
/// tầng vẽ thật vẫn layout chữ bằng font ASF.
pub fn estimate_tooltip_size(text: &str, font: u16) -> (i32, i32) {
    let font = i32::from(font.max(1));
    let mut em_tenths = 0i32;
    for ch in text.chars() {
        em_tenths += if is_wide(ch) { 10 } else { 6 };
    }
    let width = (em_tenths * font / 10 + TOOLTIP_PADDING_X * 2).max(8);
    (width, font + TOOLTIP_PADDING_Y * 2)
}

/// Ký tự thường chiếm gần một em (CJK, kana, hangul, ký tự toàn khối).
fn is_wide(ch: char) -> bool {
    matches!(ch as u32,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
    )
}

/// Đệm ngang trong hộp tooltip (px).
pub const TOOLTIP_PADDING_X: i32 = 4;
/// Đệm dọc trong hộp tooltip (px).
pub const TOOLTIP_PADDING_Y: i32 = 3;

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
        let mut manager = TooltipManager::<WidgetId>::default();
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

    #[test]
    fn manager_accepts_any_key_type() {
        // Shell đa màn hình dùng `(ScreenId, WidgetId)`.
        let mut manager: TooltipManager<(u64, WidgetId)> = TooltipManager::new(100);
        manager.update(Some((7, id(2))), 0);
        assert_eq!(manager.visible(99), None);
        assert_eq!(manager.visible(100), Some((7, id(2))));
        assert_eq!(
            manager.visible(100).map(|key| key.1),
            manager.hovered().map(|key| key.1)
        );
    }

    #[test]
    fn estimate_grows_with_text_and_never_zero() {
        let (w_short, h) = estimate_tooltip_size("abc", 12);
        let (w_long, _) = estimate_tooltip_size("abcdefghij", 12);
        assert!(w_long > w_short, "chuỗi dài ⇒ hộp rộng hơn");
        assert!(w_short >= TOOLTIP_PADDING_X * 2);
        assert!(h >= 12);
        let (w_empty, _) = estimate_tooltip_size("", 12);
        assert!(w_empty >= 8, "hộp rỗng vẫn phải có bề rộng tối thiểu");
        // Chữ Hán rộng gần gấp đôi Latin ⇒ hộp phải rộng hơn để không cắt chữ.
        let (w_cjk, _) = estimate_tooltip_size("失去连接", 12);
        let (w_latin, _) = estimate_tooltip_size("abcd", 12);
        assert!(w_cjk > w_latin, "{w_cjk} phải > {w_latin}");
    }
}
