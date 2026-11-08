//! Cuộn: `WndScrollBar` + `WndScrollPanel` dùng chung một [`ScrollModel`].
//!
//! ## Mô hình (U4 — giả thuyết có bằng chứng)
//! `SlideBegin`/`SlideEnd` là **toạ độ pixel của rãnh trượt** trên trục (đo được `4..248`,
//! khớp chiều cao panel ~250 px ở nhiều layout); `Min`/`Max` là phạm vi **đơn vị nội dung**
//! (`Min=0` ở 60/60 mẫu); `PageSize` là số đơn vị hiển thị trên một trang.
//!
//! ```text
//! ratio      = (pos - min) / (max - min)
//! thumb_len  = clamp((slide_end - slide_begin) * page / (max - min), MIN_THUMB, track)
//! thumb_pos  = slide_begin + ratio * (track - thumb_len)
//! ```
//! Kéo thumb ⇒ nghịch đảo: `pos = min + (px - slide_begin) / (track - thumb_len) * (max - min)`.
//!
//! ## U4b — `WheelDelta`
//! Dữ liệu thật có `WheelDelta=12`, tài liệu gốc ghi "mặc định 120, phải > 0, nhỏ hơn =
//! cuộn nhanh hơn". Task giữ `wheel_delta` **cấu hình được**, mặc định **120**, và quy
//! ước 1 nấc wheel cuộn `wheel_step_delta()` đơn vị nội dung (mặc định = 1).

use crate::tree::Widget;

/// Trục cuộn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAxis {
    /// Thẳng đứng (mặc định khi `Type` chưa rõ).
    Vertical,
    /// Nằm ngang.
    Horizontal,
}

/// `WheelDelta` mặc định theo tài liệu gốc (U4b).
pub const DEFAULT_WHEEL_DELTA: i32 = 120;

/// Chiều dài tối thiểu của thumb (px) để vẫn kéo được.
pub const MIN_THUMB_LEN: i32 = 8;

/// Máy trạng thái cuộn dùng chung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollModel {
    /// Đơn vị nội dung nhỏ nhất (thường 0).
    pub min: i32,
    /// Đơn vị nội dung lớn nhất.
    pub max: i32,
    /// Số đơn vị hiển thị trên một trang (`PageSize`).
    pub page: i32,
    /// Vị trí hiện tại (đơn vị nội dung).
    pub pos: i32,
    /// Rãnh trượt `(begin, end)` theo pixel trên trục.
    pub slide: (i32, i32),
    /// Trục cuộn.
    pub axis: ScrollAxis,
    /// `WheelDelta`.
    pub wheel_delta: i32,
}

impl Default for ScrollModel {
    fn default() -> Self {
        Self {
            min: 0,
            max: 0,
            page: 1,
            pos: 0,
            slide: (0, 0),
            axis: ScrollAxis::Vertical,
            wheel_delta: DEFAULT_WHEEL_DELTA,
        }
    }
}

impl ScrollModel {
    /// Tạo mô hình cuộn.
    pub fn new(min: i32, max: i32, page: i32, slide: (i32, i32), axis: ScrollAxis) -> Self {
        let mut model = Self {
            min,
            max,
            page: page.max(1),
            pos: min,
            slide,
            axis,
            wheel_delta: DEFAULT_WHEEL_DELTA,
        };
        model.clamp_pos();
        model
    }

    /// Đặt `WheelDelta` (phải > 0; ngược lại giữ mặc định — U4b).
    pub fn with_wheel_delta(mut self, wheel_delta: i32) -> Self {
        self.wheel_delta = if wheel_delta > 0 {
            wheel_delta
        } else {
            DEFAULT_WHEEL_DELTA
        };
        self
    }

    /// Số đơn vị nội dung tối đa có thể cuộn tới (đã trừ phần hiển thị).
    pub fn max_pos(&self) -> i32 {
        (self.max - self.page).max(self.min)
    }

    /// Phạm vi nội dung có cuộn được không.
    pub fn is_active(&self) -> bool {
        self.max > self.min && self.page < self.max - self.min && self.track_len() > 0
    }

    /// Chiều dài rãnh trượt (px).
    pub fn track_len(&self) -> i32 {
        (self.slide.1 - self.slide.0).max(0)
    }

    /// Tỉ lệ vị trí `0.0..=1.0` **trong khoảng cuộn được** (`min..=max_pos`).
    ///
    /// Dùng mốc `max_pos` (chứ không phải `max`) để thumb chạm đúng cuối rãnh khi
    /// cuộn tới dòng cuối.
    pub fn ratio(&self) -> f32 {
        let span = (self.max_pos() - self.min).max(1);
        let value = (self.pos - self.min).clamp(0, span);
        value as f32 / span as f32
    }

    /// Kẹp `pos` vào `[min, max_pos]`.
    pub fn clamp_pos(&mut self) {
        self.pos = self.pos.clamp(self.min, self.max_pos());
    }

    /// Đặt vị trí (kẹp biên).
    pub fn set_pos(&mut self, pos: i32) {
        self.pos = pos;
        self.clamp_pos();
    }

    /// Cuộn thêm `delta` đơn vị nội dung; trả vị trí mới.
    pub fn scroll_by(&mut self, delta: i32) -> i32 {
        self.set_pos(self.pos.saturating_add(delta));
        self.pos
    }

    /// Số đơn vị nội dung mỗi nấc wheel.
    ///
    /// U4b: với `WheelDelta=12` (dữ liệu thật) ⇒ 1 nấc = 1 đơn vị; nếu sau này đối
    /// soát cho thấy tỉ lệ 1/10 thì chỉ cần chỉnh hàm này.
    pub fn wheel_step(&self) -> i32 {
        1
    }

    /// Cuộn theo wheel: `notches` dương = xuống/phải.
    pub fn scroll_wheel(&mut self, notches: i32) -> i32 {
        self.scroll_by(notches.saturating_mul(self.wheel_step()))
    }

    /// Chiều dài thumb (px).
    pub fn thumb_len(&self) -> i32 {
        if !self.is_active() {
            return self.track_len();
        }
        let span = (self.max - self.min).max(1);
        let ratio = self.page as f32 / span as f32;
        let raw = (self.track_len() as f32 * ratio).round() as i32;
        raw.clamp(MIN_THUMB_LEN.min(self.track_len()), self.track_len())
    }

    /// Vị trí bắt đầu của thumb (px, tuyệt đối theo trục).
    pub fn thumb_pos(&self) -> i32 {
        if !self.is_active() {
            return self.slide.0.min(self.slide.1);
        }
        let free = (self.track_len() - self.thumb_len()).max(0);
        self.slide.0 + (self.ratio() * free as f32).round() as i32
    }

    /// Khoảng thumb `(begin, end)` theo pixel.
    pub fn thumb_range(&self) -> (i32, i32) {
        let begin = self.thumb_pos();
        (begin, begin + self.thumb_len())
    }

    /// Đổi toạ độ pixel trên trục thành vị trí nội dung.
    pub fn pos_at(&self, pixel: i32) -> i32 {
        let free = (self.track_len() - self.thumb_len()).max(0);
        if free <= 0 {
            return self.min;
        }
        let offset = (pixel - self.slide.0.min(self.slide.1)).clamp(0, free);
        let span = (self.max_pos() - self.min).max(1);
        (self.min + ((offset as f32 / free as f32) * span as f32).round() as i32)
            .clamp(self.min, self.max_pos())
    }

    /// Kéo thumb tới toạ độ pixel (đã trừ điểm bấm bên trong thumb).
    pub fn drag_to(&mut self, pixel: i32) {
        self.set_pos(self.pos_at(pixel));
    }
}

/// Thông số `WndScrollBar` đọc từ widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollBarSpec {
    /// `Min`.
    pub min: i32,
    /// `Max`.
    pub max: i32,
    /// `PageSize`.
    pub page: i32,
    /// `SlideBegin`.
    pub slide_begin: i32,
    /// `SlideEnd`.
    pub slide_end: i32,
    /// Trục (`Type`).
    pub axis: ScrollAxis,
    /// `WheelDelta` của panel cha (nếu có).
    pub wheel_delta: i32,
}

/// Đọc `WndScrollBar`; `None` nếu không phải lớp này.
pub fn scroll_bar_spec(widget: &Widget) -> Option<ScrollBarSpec> {
    if !matches!(widget.class, crate::layout::WndClass::WndScrollBar) {
        return None;
    }
    Some(ScrollBarSpec {
        min: widget.props.get_i32("Min").unwrap_or(0),
        max: widget.props.get_i32("Max").unwrap_or(0),
        page: widget.props.get_i32("PageSize").unwrap_or(1),
        slide_begin: widget.props.get_i32("SlideBegin").unwrap_or(0),
        slide_end: widget
            .props
            .get_i32("SlideEnd")
            .unwrap_or_else(|| widget.absolute.height.max(0)),
        // U26: `Type` 1/2 chưa chốt trục; dữ liệu thanh dọc chiếm đa số ⇒ mặc định dọc.
        axis: match widget.props.get_i32("Type") {
            Some(2) => ScrollAxis::Horizontal,
            _ => ScrollAxis::Vertical,
        },
        wheel_delta: widget
            .props
            .get_i32("WheelDelta")
            .unwrap_or(DEFAULT_WHEEL_DELTA),
    })
}

impl ScrollBarSpec {
    /// Tạo [`ScrollModel`] từ spec.
    pub fn model(&self) -> ScrollModel {
        ScrollModel::new(
            self.min,
            self.max,
            self.page,
            (self.slide_begin, self.slide_end),
            self.axis,
        )
        .with_wheel_delta(self.wheel_delta)
    }
}

/// Thông số `WndScrollPanel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollPanelSpec {
    /// `WheelDelta` (mặc định 120).
    pub wheel_delta: i32,
}

/// Đọc `WndScrollPanel`; `None` nếu không phải lớp này.
pub fn scroll_panel_spec(widget: &Widget) -> Option<ScrollPanelSpec> {
    if !matches!(widget.class, crate::layout::WndClass::WndScrollPanel) {
        return None;
    }
    Some(ScrollPanelSpec {
        wheel_delta: widget
            .props
            .get_i32("WheelDelta")
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_WHEEL_DELTA),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::{PropertyBag, RawValue, WndClass};

    fn bar(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        let mut widget = Widget::new(
            "Bar",
            WndClass::WndScrollBar,
            0,
            RectI::new(0, 0, 20, 200),
            props,
        );
        widget.absolute = RectI::new(0, 0, 20, 200);
        widget
    }

    #[test]
    fn thumb_positions_match_hand_calculation() {
        // (min, max, page, slide) → (thumb_len, thumb_pos)
        let cases = [
            ((0, 10, 1, (0, 200)), (20, 0)),
            ((0, 10, 5, (0, 200)), (100, 0)),
            ((0, 10, 5, (0, 100)), (50, 0)),
            ((0, 20, 10, (0, 200)), (100, 0)),
            ((0, 4, 2, (0, 200)), (100, 0)),
            ((0, 100, 10, (4, 248)), (24, 4)),
        ];
        for ((min, max, page, slide), (expect_len, expect_pos)) in cases {
            let model = ScrollModel::new(min, max, page, slide, ScrollAxis::Vertical);
            assert_eq!(model.thumb_len(), expect_len, "len {min},{max},{page}");
            assert_eq!(model.thumb_pos(), expect_pos, "pos {min},{max},{page}");
        }
    }

    #[test]
    fn thumb_moves_to_end_at_max_pos() {
        let mut model = ScrollModel::new(0, 10, 5, (0, 200), ScrollAxis::Vertical);
        model.set_pos(model.max_pos());
        assert_eq!(model.pos, 5);
        assert_eq!(model.thumb_pos(), 100, "thumb chạm cuối rãnh");
        assert_eq!(model.thumb_range(), (100, 200));
    }

    #[test]
    fn inverse_mapping_round_trips() {
        let mut model = ScrollModel::new(0, 10, 5, (0, 200), ScrollAxis::Vertical);
        for pos in [0, 1, 3, 5] {
            model.set_pos(pos);
            let pixel = model.thumb_pos();
            assert_eq!(model.pos_at(pixel), pos, "pos {pos} ⇄ px {pixel}");
        }
    }

    #[test]
    fn drag_clamps_inside_track() {
        let mut model = ScrollModel::new(0, 10, 5, (0, 200), ScrollAxis::Vertical);
        model.drag_to(-500);
        assert_eq!(model.pos, 0);
        model.drag_to(5000);
        assert_eq!(model.pos, model.max_pos());
    }

    #[test]
    fn wheel_uses_default_delta_and_steps() {
        let mut model = ScrollModel::new(0, 100, 10, (0, 200), ScrollAxis::Vertical);
        assert_eq!(model.wheel_delta, DEFAULT_WHEEL_DELTA);
        model.scroll_wheel(3);
        assert_eq!(model.pos, 3, "3 nấc × 1 đơn vị (U4b)");
        let zero = ScrollModel::new(0, 100, 10, (0, 200), ScrollAxis::Vertical).with_wheel_delta(0);
        assert_eq!(zero.wheel_delta, DEFAULT_WHEEL_DELTA, "0 ⇒ mặc định 120");
    }

    #[test]
    fn degenerate_ranges_are_inactive_without_panic() {
        for (min, max, page, slide) in [
            (0, 0, 1, (0, 100)),
            (5, 5, 1, (0, 100)),
            (0, 10, 1, (100, 40)),
            (0, 10, 20, (0, 100)),
            (0, 10, 10, (0, 100)),
        ] {
            let model = ScrollModel::new(min, max, page, slide, ScrollAxis::Vertical);
            assert!(
                !model.is_active(),
                "phải inactive: {min},{max},{page},{slide:?}"
            );
            assert_eq!(model.thumb_pos(), slide.0.min(slide.1));
            let _ = model.ratio();
        }
    }

    #[test]
    fn spec_reads_real_properties() {
        let widget = bar(&[
            ("Min", "0"),
            ("Max", "9"),
            ("PageSize", "1"),
            ("SlideBegin", "4"),
            ("SlideEnd", "248"),
            ("Type", "1"),
        ]);
        let spec = scroll_bar_spec(&widget).unwrap();
        assert_eq!(spec.min, 0);
        assert_eq!(spec.max, 9);
        assert_eq!(spec.page, 1);
        assert_eq!((spec.slide_begin, spec.slide_end), (4, 248));
        assert_eq!(spec.axis, ScrollAxis::Vertical);
        let model = spec.model();
        assert!(model.is_active());
        assert_eq!(model.thumb_len(), 27);
        assert_eq!(model.thumb_pos(), 4);
    }

    #[test]
    fn scroll_panel_wheel_delta_defaults() {
        let mut props = PropertyBag::new();
        props.insert("WheelDelta", RawValue::text("12".to_string()));
        let widget = Widget::new(
            "Panel",
            WndClass::WndScrollPanel,
            0,
            RectI::new(0, 0, 10, 10),
            props,
        );
        assert_eq!(scroll_panel_spec(&widget).unwrap().wheel_delta, 12);
        assert!(scroll_bar_spec(&widget).is_none());
    }
}
