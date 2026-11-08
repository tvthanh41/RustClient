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

use crate::event::UiEvent;
use crate::tree::{UiTree, Widget, WidgetId};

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

/// Thông số thanh cuộn đọc từ widget.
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
    /// Trục (`Type` + hình học).
    pub axis: ScrollAxis,
    /// `WheelDelta` của panel cha (nếu có).
    pub wheel_delta: i32,
    /// `AutoHideSlideButton` (mặc định `true`).
    ///
    /// RE: `KWndScrollBar::Init` (`VA 0x0071722d..0x00717249`) đọc khoá này với
    /// **mặc định `1`** rồi ghi vào bit `0x10` của `[this + 0x194]`; `SetValueRange`
    /// (`VA 0x00717740`) dùng bit đó để `m_SlideBtn.Hide()` khi `max - min <= 0`.
    pub auto_hide_slide_button: bool,
}

/// `true` nếu `id` là thanh cuộn — **tường minh hoặc tổ hợp**.
///
/// Bản gốc không phải thanh cuộn nào cũng khai báo `._WndType=WndScrollBar`: các
/// control danh sách tự tạo thanh con từ chuỗi `"%s_Scroll"` / `"%s_ScrollBar"`
/// (`VA 0x0076d779`, `VA 0x00719...)` rồi `AddChild` nút `"%s_Btn"`. Vì vậy nhận diện
/// theo **bằng chứng dữ liệu**, không chỉ theo lớp:
///
/// 1. lớp `WndScrollBar`;
/// 2. tên kết thúc `_Scroll` / `_ScrollBar` (quy ước của control tổ hợp);
/// 3. có `SlideBegin`/`SlideEnd` (rãnh trượt) — `[menuList_Scroll]` 7..263;
/// 4. có đủ bộ ba `Min`/`Max`/`PageSize`;
/// 5. tên chứa `scroll` (hoặc hậu tố `_Bar` / `_Bar_V` / `_Bar_H`) **và** có nút
///    `<name>_Btn` — `[WndScrollPanel_Bar_V]`, `[FriendScroll]`, `[MessageScroll]`.
///
/// Cố ý **không** nhận theo kiểu "có widget `<name>_Btn`" đơn thuần: dữ liệu thật có
/// 16 cặp `[Card_1]` + `[Card_1_Btn]` (thẻ vật phẩm, `0xD26AFFD8`) **không** phải
/// thanh cuộn — nhận nhầm sẽ kéo nút vào trong ảnh thẻ. Cũng không dùng `Type` một
/// mình: `Type` xuất hiện trên cả `WndEdit`/`WndButton` khác.
pub fn is_scroll_bar(tree: &UiTree, id: WidgetId) -> bool {
    let Some(widget) = tree.widget(id) else {
        return false;
    };
    if matches!(widget.class, crate::layout::WndClass::WndScrollBar) {
        return true;
    }
    let lower = widget.name.to_ascii_lowercase();
    if lower.ends_with("_scroll") || lower.ends_with("_scrollbar") {
        return true;
    }
    let has = |key: &str| widget.props.get_i32(key).is_some();
    if has("SlideBegin") || has("SlideEnd") {
        return true;
    }
    if has("Min") && has("Max") && has("PageSize") {
        return true;
    }
    let named_scroll = lower.contains("scroll")
        || lower.ends_with("_bar")
        || lower.ends_with("_bar_v")
        || lower.ends_with("_bar_h");
    named_scroll && thumb_button(tree, id).is_some()
}

/// Nút con chạy `<bar>_Btn` của thanh cuộn (nếu có).
///
/// Bản gốc: `m_SlideBtn` là thành viên nhúng được `AddChild` (`VA 0x00717180`) và nạp
/// cấu hình INI theo tên `"%s_Btn"` (`VA 0x00717347`). Trên cây Rust, `UiTree::from_layout`
/// chuẩn hoá quan hệ cha–con này (`reparent`), nên tra **con trực tiếp** trước rồi mới
/// tới toàn cây (phòng trường hợp cây dựng tay chưa chuẩn hoá).
pub fn thumb_button(tree: &UiTree, bar: WidgetId) -> Option<WidgetId> {
    let widget = tree.widget(bar)?;
    let expected = format!("{}_Btn", widget.name);
    tree.children(bar)
        .find(|child| child.name.eq_ignore_ascii_case(&expected))
        .map(|child| child.id)
        .or_else(|| tree.find(&expected))
}

/// Tên thanh cuộn của một widget nút con chạy: bỏ hậu tố `_Btn` / `_btn`.
///
/// Dữ liệu thật dùng **cả hai** kiểu hoa/thường: `[scrollListData_Btn]` (60 nút) và
/// `[Card_1_btn]` (16 thẻ vật phẩm). So khớp phải không phân biệt hoa/thường, nếu không
/// sẽ bỏ sót nút và để lại đúng "nút ma" mà Task-10-14 S1 phải diệt.
pub fn thumb_parent_name(name: &str) -> Option<&str> {
    let suffix = name.len().checked_sub(4)?;
    if name.is_char_boundary(suffix) && name[suffix..].eq_ignore_ascii_case("_btn") {
        Some(&name[..suffix])
    } else {
        None
    }
}

/// Trục của thanh cuộn: **hình học trước**, rồi `Type`, rồi tỉ lệ khung.
///
/// RE `KWndScrollBar::Init` (`VA 0x00717202`): `Type == 0` tắt bit `0x1` (ngang),
/// `Type != 0` bật bit `0x1` (dọc) — chốt U26. Hình học được ưu tiên vì dữ liệu thật
/// có thanh `300×0` (`0x6890F23A [RankList_scrollList]`, `Type=1`) không thể là thanh
/// dọc; chiều cao 0 là hệ quả của engine `Dock` chưa `Measure` (B8), không phải ý đồ.
fn scroll_axis_of(widget: &Widget) -> ScrollAxis {
    let (width, height) = (widget.absolute.width, widget.absolute.height);
    if height <= 0 && width > 0 {
        return ScrollAxis::Horizontal;
    }
    if width <= 0 && height > 0 {
        return ScrollAxis::Vertical;
    }
    if let Some(kind) = widget.props.get_i32("Type") {
        return if kind == 0 {
            ScrollAxis::Horizontal
        } else {
            ScrollAxis::Vertical
        };
    }
    if width > height.saturating_mul(2) {
        ScrollAxis::Horizontal
    } else {
        ScrollAxis::Vertical
    }
}

/// Đọc thanh cuộn từ cây; `None` nếu `id` không phải thanh cuộn (xem [`is_scroll_bar`]).
pub fn scroll_bar_spec(tree: &UiTree, id: WidgetId) -> Option<ScrollBarSpec> {
    if !is_scroll_bar(tree, id) {
        return None;
    }
    let widget = tree.widget(id)?;
    let axis = scroll_axis_of(widget);
    let track = match axis {
        ScrollAxis::Vertical => widget.absolute.height,
        ScrollAxis::Horizontal => widget.absolute.width,
    }
    .max(0);
    Some(ScrollBarSpec {
        min: widget.props.get_i32("Min").unwrap_or(0),
        max: widget.props.get_i32("Max").unwrap_or(0),
        page: widget.props.get_i32("PageSize").unwrap_or(1),
        slide_begin: widget.props.get_i32("SlideBegin").unwrap_or(0),
        slide_end: widget.props.get_i32("SlideEnd").unwrap_or(track),
        axis,
        wheel_delta: widget
            .props
            .get_i32("WheelDelta")
            .unwrap_or(DEFAULT_WHEEL_DELTA),
        auto_hide_slide_button: widget.props.get_bool("AutoHideSlideButton").unwrap_or(true),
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

/// Liên kết thanh cuộn ↔ nội dung (do shell thiết lập).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollBinding {
    /// Thanh cuộn.
    pub bar: WidgetId,
    /// Nội dung được cuộn (list/panel).
    pub target: WidgetId,
}

/// Kết quả xử lý sự kiện cuộn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScrollResult {
    /// Có thay đổi vị trí cuộn.
    pub changed: bool,
    /// Các `(nội dung, vị trí mới)`.
    pub scrolled: Vec<(WidgetId, i32)>,
}

#[derive(Debug, Clone, Copy)]
struct ThumbDrag {
    bar: WidgetId,
    grab: i32,
}

/// Tương tác cuộn: kéo thumb, bấm rãnh, lăn chuột.
#[derive(Debug, Default)]
pub struct ScrollInteraction {
    bindings: Vec<ScrollBinding>,
    models: std::collections::HashMap<WidgetId, ScrollModel>,
    drag: Option<ThumbDrag>,
}

impl ScrollInteraction {
    /// Tạo rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Gắn thanh cuộn với nội dung + mô hình cuộn.
    pub fn bind(&mut self, binding: ScrollBinding, model: ScrollModel) {
        self.models.insert(binding.bar, model);
        self.bindings.retain(|existing| existing.bar != binding.bar);
        self.bindings.push(binding);
    }

    /// Số liên kết.
    pub fn bindings(&self) -> &[ScrollBinding] {
        &self.bindings
    }

    /// Dựng lại toàn bộ liên kết từ cây, **giữ vị trí cuộn** của thanh đã bind trước đó.
    ///
    /// Gọi sau mỗi lần bố cục đổi (`resize`, `set_sprite_dimensions` gọi muộn) để mô
    /// hình khớp kích thước mới mà không nhảy về đầu danh sách.
    pub fn rebind(&mut self, tree: &UiTree) {
        let previous: Vec<(WidgetId, i32)> = self
            .models
            .iter()
            .map(|(bar, model)| (*bar, model.pos))
            .collect();
        self.bindings.clear();
        self.models.clear();
        for widget in tree.arena().iter() {
            let Some(spec) = scroll_bar_spec(tree, widget.id) else {
                continue;
            };
            let bar = widget.id;
            let mut model = spec.model();
            if let Some((_, pos)) = previous.iter().find(|(id, _)| *id == bar) {
                model.set_pos(*pos);
            }
            self.bindings.push(ScrollBinding { bar, target: bar });
            self.models.insert(bar, model);
        }
    }

    /// Đồng bộ **trên CPU** vị trí/cờ của nút con chạy `<bar>_Btn` theo `ScrollModel`.
    ///
    /// `// BẤT BIẾN CPU == GPU: toạ độ và cờ hiển thị của <bar>_Btn chỉ được ghi ở ĐÂY;`
    /// `// tầng vẽ không được dịch lén DrawItem.` Nhờ vậy `hit_test`/`hit_test_interactive`
    /// và `UiQuad.dst` luôn trùng nhau (Task-10-14 S1 — trước đây `translate_subtree_items`
    /// chỉ dịch trên GPU nên còn "nút ma" ở góc `(8, 70)`).
    ///
    /// Khớp bản gốc:
    /// - `KWndScrollBar::SetSlideBtnPos` (`VA 0x00717020..0x007170db`) gọi
    ///   `KWndWindow::SetPosition` **trên widget** `m_SlideBtn`;
    /// - `KWndScrollBar::SetValueRange` (`VA 0x00717740`) gọi `m_SlideBtn.Hide()` khi
    ///   phạm vi cuộn rỗng và `AutoHideSlideButton` bật.
    ///
    /// `dimensions` dùng để lấy **kích thước `.spr` thật** của nút (bản gốc nút con chạy
    /// là một `KWndImage` 17×25, không phải 15×15 khai báo trong INI), nhờ đó vùng kéo
    /// bằng đúng vùng vẽ.
    ///
    /// Trả `true` nếu có thay đổi trên cây.
    pub fn sync_tree(
        &self,
        tree: &mut UiTree,
        mut dimensions: Option<&mut dyn crate::render::SpriteDimensions>,
    ) -> bool {
        let mut changed = false;
        for binding in &self.bindings {
            let bar = binding.bar;
            let (Some(spec), Some(model)) = (scroll_bar_spec(tree, bar), self.models.get(&bar))
            else {
                continue;
            };
            let Some(button) = thumb_button(tree, bar) else {
                continue;
            };
            let Some(bar_local) = tree.widget(bar).map(|widget| widget.local) else {
                continue;
            };
            let Some(button_widget) = tree.widget(button) else {
                continue;
            };
            let mut local = button_widget.local;
            // 1. Kích thước thật theo trục chạy (không nhỏ hơn khai báo ⇒ không co nút).
            if let Some(dims) = dimensions.as_deref_mut() {
                if let Some(image) = crate::widgets::image::image_spec(button_widget) {
                    if let Some((width, height)) = dims.canvas_size(image.key.hash) {
                        match spec.axis {
                            ScrollAxis::Vertical => {
                                local.height = local.height.max(i32::from(height));
                            }
                            ScrollAxis::Horizontal => {
                                local.width = local.width.max(i32::from(width));
                            }
                        }
                    }
                }
            }
            // 2. Cờ hiển thị theo `AutoHideSlideButton`.
            let mut flags = button_widget.flags;
            let active = model.is_active();
            let visible = active || !spec.auto_hide_slide_button;
            flags.set(crate::tree::WidgetFlags::HIDDEN, !visible);
            // 3. Vị trí dọc/ngang rãnh (canh mép thanh cuộn ở trục còn lại).
            let mut next = match spec.axis {
                ScrollAxis::Vertical => {
                    crate::geometry::RectI::new(0, spec.slide_begin, bar_local.width, local.height)
                }
                ScrollAxis::Horizontal => {
                    crate::geometry::RectI::new(spec.slide_begin, 0, local.width, bar_local.height)
                }
            };
            if active {
                let axis_len = match spec.axis {
                    ScrollAxis::Vertical => local.height,
                    ScrollAxis::Horizontal => local.width,
                };
                let free = (spec.slide_end - spec.slide_begin - axis_len).max(0);
                let offset = (model.ratio() * free as f32).round() as i32;
                match spec.axis {
                    ScrollAxis::Vertical => next.y = spec.slide_begin + offset,
                    ScrollAxis::Horizontal => next.x = spec.slide_begin + offset,
                }
            }
            if local != next || flags != button_widget.flags {
                changed = true;
            }
            if let Some(widget) = tree.widget_mut(button) {
                widget.local = next;
                widget.flags = flags;
            }
        }
        if changed {
            tree.reflow();
        }
        changed
    }

    /// Mô hình của thanh cuộn.
    pub fn model(&self, bar: WidgetId) -> Option<&ScrollModel> {
        self.models.get(&bar)
    }

    /// Mô hình (ghi).
    pub fn model_mut(&mut self, bar: WidgetId) -> Option<&mut ScrollModel> {
        self.models.get_mut(&bar)
    }

    /// Đang kéo thumb.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Huỷ kéo thumb (dùng cho `Esc`/`FocusLost`); trả `true` nếu trước đó đang kéo.
    pub fn cancel_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// Nội dung ứng với thanh cuộn.
    pub fn target_of(&self, bar: WidgetId) -> Option<WidgetId> {
        self.bindings
            .iter()
            .find(|binding| binding.bar == bar)
            .map(|binding| binding.target)
    }

    /// Thanh cuộn gắn với nội dung (dùng cho wheel).
    pub fn bar_of(&self, target: WidgetId) -> Option<WidgetId> {
        self.bindings
            .iter()
            .find(|binding| binding.target == target)
            .map(|binding| binding.bar)
    }

    /// Xử lý sự kiện chuột/wheel. `point` là toạ độ màn hình của con trỏ.
    pub fn handle(
        &mut self,
        tree: &UiTree,
        event: &UiEvent,
        point: crate::geometry::PointI,
    ) -> ScrollResult {
        let mut result = ScrollResult::default();

        match event {
            UiEvent::MouseDown {
                button: jx2_app::input::MouseButton::Left,
                ..
            } => {
                let Some(bar) = self.bindings.iter().map(|binding| binding.bar).find(|bar| {
                    tree.widget(*bar)
                        .map(|widget| widget.absolute.contains(point))
                        .unwrap_or(false)
                }) else {
                    return result;
                };
                let target = self.target_of(bar);
                if let (Some(widget), Some(model)) = (tree.widget(bar), self.models.get_mut(&bar)) {
                    if !model.is_active() {
                        return result;
                    }
                    let pixel = axis_pixel(model.axis, widget.absolute, point);
                    // (1) Trúng **vùng nút con chạy thật** ⇒ kéo ngay, không nhảy trang.
                    //
                    // Vùng bấm phải là vùng của chính widget `m_SlideBtn` (bản gốc đặt nó
                    // trên rãnh bằng `SetSlideBtnPos`), vì sprite thật cao hơn
                    // `thumb_range()` (17×25 so với thumb dài 8–15 px). Dùng `thumb_range`
                    // trước như bản cũ làm 20 px dưới của viên con chạy rơi sang PageStep.
                    if let Some(button) = thumb_button(tree, bar) {
                        if let Some(thumb) = tree.widget(button) {
                            if !thumb.is_hidden() && thumb.absolute.contains(point) {
                                let sprite_begin = match model.axis {
                                    ScrollAxis::Vertical => thumb.absolute.y - widget.absolute.y,
                                    ScrollAxis::Horizontal => thumb.absolute.x - widget.absolute.x,
                                };
                                self.drag = Some(ThumbDrag {
                                    bar,
                                    grab: pixel - sprite_begin,
                                });
                                return result;
                            }
                        }
                    }
                    let (begin, end) = model.thumb_range();
                    if pixel >= begin && pixel <= end {
                        self.drag = Some(ThumbDrag {
                            bar,
                            grab: pixel - begin,
                        });
                    } else {
                        // Bấm rãnh: nhảy một trang (giả thuyết — U28).
                        let page = model.page.max(1);
                        let delta = if pixel < begin { -page } else { page };
                        model.scroll_by(delta);
                        result.changed = true;
                        if let Some(target) = target {
                            result.scrolled.push((target, model.pos));
                        }
                    }
                }
            }
            UiEvent::MouseMove { .. } => {
                if let Some(drag) = self.drag {
                    let target = self.target_of(drag.bar);
                    if let (Some(widget), Some(model)) =
                        (tree.widget(drag.bar), self.models.get_mut(&drag.bar))
                    {
                        let pixel = axis_pixel(model.axis, widget.absolute, point) - drag.grab;
                        model.drag_to(pixel);
                        result.changed = true;
                        if let Some(target) = target {
                            result.scrolled.push((target, model.pos));
                        }
                    }
                }
            }
            UiEvent::MouseUp { .. } => {
                if self.drag.take().is_some() {
                    result.changed = true;
                }
            }
            UiEvent::Wheel { .. } => {
                let notches = match event {
                    UiEvent::Wheel { delta, .. } => {
                        if *delta > 0 {
                            -1
                        } else if *delta < 0 {
                            1
                        } else {
                            0
                        }
                    }
                    _ => 0,
                };
                if notches == 0 {
                    return result;
                }
                // Ưu tiên thanh cuộn dưới con trỏ; nếu không thì theo nội dung chứa con trỏ.
                let bar = self
                    .bindings
                    .iter()
                    .map(|binding| binding.bar)
                    .find(|bar| {
                        tree.widget(*bar)
                            .map(|widget| widget.absolute.contains(point))
                            .unwrap_or(false)
                    })
                    .or_else(|| {
                        let mut current = tree.hit_test_interactive(point);
                        while let Some(id) = current {
                            if let Some(bar) = self.bar_of(id) {
                                return Some(bar);
                            }
                            current = tree.widget(id).and_then(|widget| widget.parent);
                        }
                        None
                    });
                if let Some(bar) = bar {
                    let target = self.target_of(bar);
                    if let Some(model) = self.models.get_mut(&bar) {
                        model.scroll_wheel(notches);
                        result.changed = true;
                        if let Some(target) = target {
                            result.scrolled.push((target, model.pos));
                        }
                    }
                }
            }
            _ => {}
        }

        result
    }
}

fn axis_pixel(
    axis: ScrollAxis,
    rect: crate::geometry::RectI,
    point: crate::geometry::PointI,
) -> i32 {
    match axis {
        ScrollAxis::Vertical => point.y - rect.y,
        ScrollAxis::Horizontal => point.x - rect.x,
    }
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

    /// Dựng cây một widget để dùng API cần `&UiTree` (`scroll_bar_spec`).
    fn tree_with(widget: Widget) -> (UiTree, WidgetId) {
        let mut tree = UiTree::from_layout(&crate::parse_layout(b"[Main]\nWidth=1\nHeight=1\n", 0));
        let id = tree.arena_mut().insert(widget);
        (tree, id)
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
        let (tree, id) = tree_with(bar(&[
            ("Min", "0"),
            ("Max", "9"),
            ("PageSize", "1"),
            ("SlideBegin", "4"),
            ("SlideEnd", "248"),
            ("Type", "1"),
        ]));
        let spec = scroll_bar_spec(&tree, id).unwrap();
        assert_eq!(spec.min, 0);
        assert_eq!(spec.max, 9);
        assert_eq!(spec.page, 1);
        assert_eq!((spec.slide_begin, spec.slide_end), (4, 248));
        assert_eq!(spec.axis, ScrollAxis::Vertical);
        assert!(
            spec.auto_hide_slide_button,
            "AutoHideSlideButton mặc định true"
        );
        let model = spec.model();
        assert!(model.is_active());
        assert_eq!(model.thumb_len(), 27);
        assert_eq!(model.thumb_pos(), 4);
    }

    #[test]
    fn composite_bar_without_class_is_detected_by_data() {
        // `[menuList_Scroll]` thật: `WndWindow`, không `._WndType`, có `Slide*` + `_Btn`.
        let tree = crate::parse_layout(
            b"[Main]\nWidth=200\nHeight=300\n\
              [menuList_Scroll]\n._Parent=Main\nLeft=90\nTop=18\nWidth=15\nHeight=263\n\
              Min=0\nMax=20\nPageSize=20\nSlideBegin=7\nSlideEnd=263\nType=1\n\
              [menuList_Scroll_Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=15\nHeight=15\n",
            0x1234,
        );
        let tree = UiTree::from_layout(&tree);
        let list = tree.find("menuList_Scroll").unwrap();
        let spec = scroll_bar_spec(&tree, list).expect("thanh cuộn tổ hợp phải được nhận");
        assert_eq!(spec.axis, ScrollAxis::Vertical);
        assert_eq!((spec.slide_begin, spec.slide_end), (7, 263));
        assert!(
            !spec.model().is_active(),
            "Max=20, PageSize=20 ⇒ không cuộn được"
        );
        // `_Btn` đã được chuẩn hoá thành CON của thanh cuộn.
        let button = thumb_button(&tree, list).expect("phải thấy nút con chạy");
        assert_eq!(
            tree.widget(button).unwrap().parent,
            Some(list),
            "nút phải là con của thanh cuộn trên cây CPU"
        );
    }

    #[test]
    fn card_pair_is_not_a_scroll_bar() {
        // `[Card_1]` + `[Card_1_Btn]` (`0xD26AFFD8`) — không phải thanh cuộn.
        let tree = crate::parse_layout(
            b"[Main]\nWidth=300\nHeight=300\n\
              [Card_1]\n._Parent=Main\nWidth=120\nHeight=90\n\
              [Card_1_Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=20\nHeight=20\n",
            0x1235,
        );
        let tree = UiTree::from_layout(&tree);
        let card = tree.find("Card_1").unwrap();
        assert!(scroll_bar_spec(&tree, card).is_none());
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
        let (tree, id) = tree_with(widget);
        assert!(scroll_bar_spec(&tree, id).is_none());
    }
}
