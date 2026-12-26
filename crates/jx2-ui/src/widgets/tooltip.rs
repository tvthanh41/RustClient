//! Tooltip: hiện sau khi chuột đứng yên trên widget có `$Tip`.
//!
//! Thời gian chờ mặc định **400 ms** matching Win32 `WM_MOUSEHOVER` / `HOVER_DEFAULT`,
//! vị trí dưới–phải con trỏ, tự lật khi sát biên phải/dưới để **không tràn màn hình**.

use std::sync::Arc;

use jx2_text::layout::{layout, LayoutOptions, TextMeasurer, WrapMode};
use jx2_text::{RichText, TextContext};

use crate::geometry::{PointI, RectI};
use crate::tree::{Widget, WidgetId};
use crate::widgets::edit::TextMetrics;

/// Legacy `KMouseOver` (`0x007156f0`, `0x00638e77`) triggers on Win32 `WM_MOUSEHOVER` (`0x02a1`),
/// whose default hover timeout is `HOVER_DEFAULT = 400 ms`.
pub const DEFAULT_TOOLTIP_DELAY_MS: u32 = 400;

/// Legacy `KMouseOver` (`0x00715800..0x007162b8`) wrap bounds and spacing.
pub const TOOLTIP_MIN_WIDTH: i32 = 156;
pub const TOOLTIP_MAX_WIDTH: i32 = 300;
pub const TOOLTIP_ROW_SPACE: i32 = 1;

/// Horizontal padding inside tooltip box (px), matching legacy `Indent = 6` (`0x00715800..0x007162b8`).
pub const TOOLTIP_PADDING_X: i32 = 6;
/// Vertical padding inside tooltip box (px).
pub const TOOLTIP_PADDING_Y: i32 = 3;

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

/// Văn bản hiển thị thật của một chuỗi `$Tip` (đã bóc thẻ rich-text).
pub fn plain_tip_text(text: &str) -> String {
    // Bóc thẻ rich-text (`<color=gold>`, `<enter>`…) để **không** đo cả ký tự thẻ.
    let rich = jx2_text::RichText::parse(text, &jx2_text::TextContext::default());
    rich.spans
        .iter()
        .map(|span| span.text.as_str())
        .collect::<String>()
}

/// Chuỗi `$Tip` của widget (nếu có và không rỗng).
///
/// Trước đây chỉ đọc `button_spec().tip` nên bỏ sót **252** section `$Tip=` không
/// thuộc họ button trong `ui.pak` (Task-10-12 B6).
pub fn tip_text(widget: &Widget) -> Option<Arc<str>> {
    let tip = widget.props.get_text("$Tip")?;
    let trimmed = tip.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(Arc::from(trimmed))
}

struct MetricsTextMeasurer<'a> {
    metrics: &'a dyn TextMetrics,
    font: u16,
}

impl TextMeasurer for MetricsTextMeasurer<'_> {
    fn advance(&self, code: u32) -> f32 {
        let Some(ch) = char::from_u32(code) else {
            return 0.0;
        };
        let mut buf = [0u8; 4];
        self.metrics.advance(ch.encode_utf8(&mut buf), self.font) as f32
    }

    fn line_height(&self) -> f32 {
        f32::from(self.font.max(1))
    }

    fn glyph_present(&self, _code: u32) -> bool {
        true
    }
}

/// Measures tooltip box size with `metrics`, stripping rich-text tags and wrapping inside
/// `[TOOLTIP_MIN_WIDTH, TOOLTIP_MAX_WIDTH]` using `jx2_text::layout`.
pub fn measure_tooltip_size(text: &str, font: u16, metrics: &dyn TextMetrics) -> (i32, i32) {
    let plain = plain_tip_text(text);
    let mut raw_width = 0;
    for line in plain.split('\n') {
        raw_width = raw_width.max(metrics.advance(line, font));
    }
    let width = (raw_width + TOOLTIP_PADDING_X * 2).clamp(TOOLTIP_MIN_WIDTH, TOOLTIP_MAX_WIDTH);
    let max_text_width = (width - TOOLTIP_PADDING_X * 2).max(1) as f32;
    let rich = RichText::parse(text, &TextContext::default());
    let measurer = MetricsTextMeasurer { metrics, font };
    let laid_out = layout(
        &rich,
        &measurer,
        &LayoutOptions {
            max_width: Some(max_text_width),
            word_wrap: true,
            wrap_mode: WrapMode::Pixels,
            row_space: TOOLTIP_ROW_SPACE as f32,
            ..LayoutOptions::default()
        },
    );
    let lines = laid_out.lines.len().max(1) as i32;
    let line_height = i32::from(font.max(1)) + TOOLTIP_ROW_SPACE;
    (width, lines * line_height + TOOLTIP_PADDING_Y * 2)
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
    fn measure_strips_inline_tags_and_uses_metrics() {
        use crate::widgets::edit::FixedMetrics;

        let metrics = FixedMetrics { per_char: 10 };
        let plain = measure_tooltip_size("Đóng", 12, &metrics);
        let tagged = measure_tooltip_size("<color=gold>Đóng</color>", 12, &metrics);
        assert_eq!(
            plain.0, tagged.0,
            "thẻ màu không được cộng vào bề rộng hộp tooltip"
        );
        assert_eq!(
            plain.0, TOOLTIP_MIN_WIDTH,
            "short tooltip width clamps to TOOLTIP_MIN_WIDTH"
        );
        // `<color=gold>Kim` là dữ liệu thật (0x0A535919) — thẻ **không đóng**.
        let open_tag = measure_tooltip_size("<color=gold>Kim", 12, &metrics);
        assert_eq!(open_tag.0, TOOLTIP_MIN_WIDTH);

        let wide_plain = measure_tooltip_size("01234567890123456789", 12, &metrics);
        let wide_tagged =
            measure_tooltip_size("<color=gold>01234567890123456789</color>", 12, &metrics);
        assert_eq!(wide_plain.0, 20 * 10 + TOOLTIP_PADDING_X * 2);
        assert_eq!(wide_tagged.0, wide_plain.0);
    }

    #[test]
    fn measure_counts_lines_and_never_zero() {
        use crate::widgets::edit::FixedMetrics;
        let metrics = FixedMetrics { per_char: 10 };
        let single = measure_tooltip_size("ab", 12, &metrics);
        let multi = measure_tooltip_size("ab\ncd", 12, &metrics);
        assert_eq!(
            multi.1,
            single.1 + 12 + TOOLTIP_ROW_SPACE,
            "each line adds font height plus TOOLTIP_ROW_SPACE"
        );
        let empty = measure_tooltip_size("", 12, &metrics);
        assert_eq!(empty.0, TOOLTIP_MIN_WIDTH);
        assert!(empty.1 >= 12, "empty box still has height");
    }

    #[test]
    fn tip_text_reads_property_for_any_widget_class() {
        use crate::layout::{PropertyBag, RawValue, WndClass};
        use crate::tree::Widget;

        let mut button = Widget::new(
            "Btn",
            WndClass::WndButton,
            0,
            RectI::new(0, 0, 10, 10),
            PropertyBag::new(),
        );
        assert!(tip_text(&button).is_none());

        button
            .props
            .insert("$Tip", RawValue::text("Đóng cửa sổ".to_string()));
        assert_eq!(tip_text(&button).as_deref(), Some("Đóng cửa sổ"));

        // Không thuộc họ button vẫn phải đọc được (252 section thật).
        let mut image = Widget::new(
            "Img",
            WndClass::WndImage,
            1,
            RectI::new(0, 0, 10, 10),
            PropertyBag::new(),
        );
        image.props.insert("$Tip", RawValue::text("  ".to_string()));
        assert!(
            tip_text(&image).is_none(),
            "chuỗi toàn khoảng trắng ⇒ không tip"
        );
    }
}
