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
            page: page.max(0),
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
    /// RE: `KWndScrollBar::Init` (`VA 0x0071722d..0x00717249`) đọc khoá này, **mặc định
    /// `1`**, ghi vào bit `0x10` của `[this + 0x194]`; `SetValueRange` (`VA 0x00717740`)
    /// chỉ `Hide()` khi **phạm vi rỗng** (`max - min <= 0`).
    pub auto_hide_slide_button: bool,
}

/// `true` nếu `id` là thanh cuộn — **tường minh hoặc tổ hợp**.
///
/// Bản gốc không phải thanh cuộn nào cũng khai báo `._WndType=WndScrollBar`: control
/// danh sách tự tạo thanh con từ chuỗi `"%s_Scroll"`/`"%s_ScrollBar"` (`VA 0x0076d779`)
/// rồi `AddChild` nút `"%s_Btn"`. Vì vậy nhận diện theo **bằng chứng dữ liệu**:
///
/// 1. lớp `WndScrollBar`;
/// 2. tên kết thúc `_Scroll` / `_ScrollBar`;
/// 3. có `SlideBegin`/`SlideEnd` (rãnh trượt) — `[menuList_Scroll]` 7..263;
/// 4. có đủ bộ ba `Min`/`Max`/`PageSize`;
/// 5. tên chứa `scroll` (hoặc hậu tố `_Bar`/`_Bar_V`/`_Bar_H`) **và** có nút `_Btn`.
///
/// Cố ý **không** nhận theo kiểu "có widget `<name>_Btn`" đơn thuần: dữ liệu thật có
/// 16 cặp `[Card_1]` + `[Card_1_btn]` (thẻ vật phẩm, `0xD26AFFD8`) không phải thanh cuộn.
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
/// cấu hình INI theo tên `"%s_Btn"` (`VA 0x00717347`). `UiTree::from_layout` chuẩn hoá
/// quan hệ này, nên tra **con trực tiếp** trước rồi mới tới toàn cây.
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
/// Dữ liệu thật dùng **cả hai** kiểu hoa/thường (`[scrollListData_Btn]` 60 nút,
/// `[Card_1_btn]` 16 thẻ) nên so khớp không phân biệt hoa/thường.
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
/// `Type != 0` bật bit `0x1` (dọc) — chốt U26. Hình học được ưu tiên vì dữ liệu thật có
/// thanh `300×0` (`0x6890F23A [RankList_scrollList]`, `Type=1`) không thể là thanh dọc
/// (chiều cao 0 là hệ quả của engine `Dock` chưa `Measure` — B8, không phải ý đồ).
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

fn is_scroll_target_class(class: &crate::layout::WndClass) -> bool {
    matches!(
        class,
        crate::layout::WndClass::WndScrollPanel
            | crate::layout::WndClass::WndList
            | crate::layout::WndClass::WndList2
            | crate::layout::WndClass::WndList3
            | crate::layout::WndClass::WndTreeList
            | crate::layout::WndClass::WndScrollTreeList
    )
}

/// Resolves the scrollable content widget controlled by `bar` (parent, `<prefix>_Scroll`/`_ScrollBar`, or overlapping sibling).
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.1).
pub fn scroll_target_for(tree: &UiTree, bar: WidgetId) -> Option<WidgetId> {
    let bar_widget = tree.widget(bar)?;
    if let Some(parent_id) = bar_widget.parent {
        if tree
            .widget(parent_id)
            .is_some_and(|w| is_scroll_target_class(&w.class))
        {
            return Some(parent_id);
        }
    }
    let lower = bar_widget.name.to_ascii_lowercase();
    for suffix in ["_scrollbar", "_scroll"] {
        if let Some(prefix_len) = lower.strip_suffix(suffix).map(str::len) {
            if let Some(id) = tree.find(&bar_widget.name[..prefix_len]) {
                if id != bar
                    && tree
                        .widget(id)
                        .is_some_and(|w| is_scroll_target_class(&w.class))
                {
                    return Some(id);
                }
            }
        }
    }
    tree.arena()
        .iter()
        .find(|w| {
            w.id != bar
                && w.parent == bar_widget.parent
                && is_scroll_target_class(&w.class)
                && !w.absolute.intersect(&bar_widget.absolute).is_empty()
        })
        .map(|w| w.id)
}

/// Tương tác cuộn: kéo thumb, bấm rãnh, lăn chuột.
#[derive(Debug, Default)]
pub struct ScrollInteraction {
    bindings: Vec<ScrollBinding>,
    models: std::collections::HashMap<WidgetId, ScrollModel>,
    /// Vùng bấm của nút con chạy theo thanh cuộn (toạ độ tuyệt đối, gồm cả canvas sprite).
    /// Chỉ được ghi trong [`ScrollInteraction::sync_tree`].
    thumb_hits: std::collections::HashMap<WidgetId, crate::geometry::RectI>,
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
    pub fn rebind(&mut self, tree: &UiTree) {
        let previous: Vec<(WidgetId, i32)> = self
            .models
            .iter()
            .map(|(bar, model)| (*bar, model.pos))
            .collect();
        self.bindings.clear();
        self.models.clear();
        self.thumb_hits.clear();
        for widget in tree.arena().iter() {
            let Some(spec) = scroll_bar_spec(tree, widget.id) else {
                continue;
            };
            let bar = widget.id;
            let mut model = spec.model();
            if let Some((_, pos)) = previous.iter().find(|(id, _)| *id == bar) {
                model.set_pos(*pos);
            }
            let target = scroll_target_for(tree, bar).unwrap_or(bar);
            self.bindings.push(ScrollBinding { bar, target });
            self.models.insert(bar, model);
        }
    }

    /// Updates widget `"Min"`/`"Max"`/`"PageSize"` props and `ScrollModel` as a single
    /// source of truth, then syncs `<bar>_Btn` on the CPU.
    pub fn set_range(
        &mut self,
        tree: &mut UiTree,
        bar: WidgetId,
        (min, max): (i32, i32),
        page: i32,
        pos: i32,
        dimensions: Option<&mut dyn crate::render::SpriteDimensions>,
    ) {
        let max = max.max(min);
        let page = page.max(0);
        if let Some(widget) = tree.widget_mut(bar) {
            widget
                .props
                .insert("Min", crate::layout::RawValue::text(min.to_string()));
            widget
                .props
                .insert("Max", crate::layout::RawValue::text(max.to_string()));
            widget
                .props
                .insert("PageSize", crate::layout::RawValue::text(page.to_string()));
        }
        if let Some(model) = self.models.get_mut(&bar) {
            model.min = min;
            model.max = max;
            model.page = page;
            model.set_pos(pos);
        } else if let Some(spec) = scroll_bar_spec(tree, bar) {
            let mut model = spec.model();
            model.set_pos(pos);
            self.bind(ScrollBinding { bar, target: bar }, model);
        }
        self.sync_tree(tree, dimensions);
    }

    /// Đặt nút con chạy `<bar>_Btn` vào đúng vị trí trong rãnh — **trên CPU**, không ở
    /// tầng vẽ.
    ///
    /// `// BẤT BIẾN CPU == GPU: vị trí/cờ của <bar>_Btn chỉ được ghi ở ĐÂY;`
    /// `// tầng vẽ không được dịch lén DrawItem.` Nhờ vậy `hit_test`, `UiQuad.dst` và
    /// vùng kéo luôn trùng nhau.
    ///
    /// Khớp bản gốc **đã decompile** (`z_unpacked.exe`, `SHA-256 83BA1862…`):
    /// - `SetSlideBtnPos` (`VA 0x00717020`):
    ///   `offset = slide_begin + pos * (slide_end - slide_begin) / range` (range =
    ///   `max - min`, tối thiểu 1), **kẹp** vào `[slide_begin, slide_end]`; sau đó đọc
    ///   **vị trí hiện tại** của nút (`FUN_00639e90` = getter `[this+8]`/`[this+0xc]`) và
    ///   **kích thước** của nút (`FUN_00639ed0` = getter `[this+0x10]`/`[this+0x14]`),
    ///   rồi đặt **tâm** nút tại `offset`: `y = offset - height/2` (dọc) hoặc
    ///   `x = offset - width/2` (ngang) — trục còn lại **giữ nguyên** vị trí đã khai báo.
    ///   ⇒ quãng chạy là **toàn bộ rãnh** và nút canh theo **tâm**, không phải mép trên.
    /// - `SetValueRange` (`VA 0x00717740`) chỉ `Hide()` khi phạm vi rỗng
    ///   (`max - min <= 0`), và chỉ `Show()` khi `max > min` — nên thanh **không cuộn
    ///   được** (`page >= max - min`) vẫn **phải hiện** nút ở đầu rãnh.
    ///
    /// `dimensions` dùng để đo canvas `.spr` của nút ⇒ vùng bấm phủ đúng phần **được vẽ**
    /// (sprite 17×25 cao hơn widget 15×15 trong INI); `None` thì dùng khung widget.
    ///
    /// Trả `true` nếu có thay đổi trên cây.
    pub fn sync_tree(
        &mut self,
        tree: &mut UiTree,
        dimensions: Option<&mut dyn crate::render::SpriteDimensions>,
    ) -> bool {
        let mut dims = dimensions;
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
            // 1. Hiện/ẩn theo RE `SetValueRange`: chỉ ẩn khi **phạm vi rỗng**.
            let mut flags = button_widget.flags;
            let has_range = spec.max > spec.min;
            let visible = has_range || !spec.auto_hide_slide_button;
            flags.set(crate::tree::WidgetFlags::HIDDEN, !visible);
            // 2. Vị trí: RE `SetSlideBtnPos` — quãng chạy đủ rãnh, canh TÂM nút.
            let axis_len = match spec.axis {
                ScrollAxis::Vertical => local.height,
                ScrollAxis::Horizontal => local.width,
            };
            let range = (spec.max - spec.min).max(1);
            let span = spec.slide_end - spec.slide_begin;
            // Bản gốc dùng giá trị `pos` thô; dữ liệu thật có `Min = 0` ở **60/60** thanh
            // nên `pos - min` tương đương và an toàn hơn khi `Min != 0`.
            let relative = model.pos - spec.min;
            let mut offset = spec.slide_begin
                + (i64::from(relative) * i64::from(span) / i64::from(range)) as i32;
            if offset < spec.slide_begin {
                offset = spec.slide_begin;
            }
            if offset > spec.slide_end {
                offset = spec.slide_end;
            }
            let half = axis_len / 2;
            local = match spec.axis {
                ScrollAxis::Vertical => {
                    crate::geometry::RectI::new(local.x, offset - half, bar_local.width, axis_len)
                }
                ScrollAxis::Horizontal => {
                    crate::geometry::RectI::new(offset - half, local.y, axis_len, bar_local.height)
                }
            };
            if local != button_widget.local || flags != button_widget.flags {
                changed = true;
                if let Some(widget) = tree.widget_mut(button) {
                    widget.local = local;
                    widget.flags = flags;
                }
            }
        }
        for binding in &self.bindings {
            if binding.target == binding.bar {
                continue;
            }
            let Some(model) = self.models.get(&binding.bar) else {
                continue;
            };
            if tree
                .widget(binding.target)
                .is_some_and(|w| w.class == crate::layout::WndClass::WndScrollPanel)
            {
                let offset = match model.axis {
                    ScrollAxis::Vertical => (0, model.pos),
                    ScrollAxis::Horizontal => (model.pos, 0),
                };
                if tree.scroll_offset(binding.target) != offset {
                    tree.set_scroll_offset(binding.target, offset);
                    changed = true;
                }
            }
            if let Some(list) = tree.list_model_mut(binding.target) {
                if list.scroll.pos != model.pos {
                    list.scroll.set_pos(model.pos);
                    changed = true;
                }
            }
            if let Some(tree_list) = tree.tree_list_mut(binding.target) {
                if tree_list.scroll.pos != model.pos {
                    tree_list.scroll.set_pos(model.pos);
                    changed = true;
                }
            }
        }
        if changed {
            tree.reflow();
        }
        // 3. Vùng bấm = khung widget ∪ canvas sprite thật (tầng vẽ đặt sprite tại gốc
        //    widget với kích thước canvas — `renderer::quad_destination`). Toạ độ tuyệt
        //    đối chỉ đúng **sau** `reflow`, nên tính ở đây chứ không trong vòng lặp trên.
        let prev_hits = std::mem::take(&mut self.thumb_hits);
        for binding in &self.bindings {
            let bar = binding.bar;
            let Some(button) = thumb_button(tree, bar) else {
                continue;
            };
            let Some(widget) = tree.widget(button) else {
                continue;
            };
            let mut hit = widget.absolute;
            if let Some(dims) = dims.as_deref_mut() {
                if let Some(spec) = crate::widgets::image_spec(widget) {
                    if let Some((width, height)) = dims.canvas_size(spec.key.hash) {
                        hit.width = hit.width.max(i32::from(width));
                        hit.height = hit.height.max(i32::from(height));
                    }
                }
            } else if let Some(prev) = prev_hits.get(&bar) {
                hit.width = hit.width.max(prev.width);
                hit.height = hit.height.max(prev.height);
            }
            self.thumb_hits.insert(bar, hit);
        }
        changed
    }

    /// Vùng bấm của nút con chạy (đã tính trong [`Self::sync_tree`]), nếu có.
    pub fn thumb_hit(&self, bar: WidgetId) -> Option<crate::geometry::RectI> {
        self.thumb_hits.get(&bar).copied()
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
                    tree.is_visible(*bar)
                        && tree
                            .widget(*bar)
                            .map(|widget| widget.absolute.contains(point))
                            .unwrap_or(false)
                }) else {
                    return result;
                };
                let target = self.target_of(bar);
                // Đọc trước khi mượn `model` (tránh mượn `self` cả mut+immut).
                let hit_box = self.thumb_hit(bar);
                if let (Some(widget), Some(model)) = (tree.widget(bar), self.models.get_mut(&bar)) {
                    if !model.is_active() {
                        return result;
                    }
                    let pixel = axis_pixel(model.axis, widget.absolute, point);
                    // (1) Trúng **vùng bấm của nút con chạy thật** ⇒ kéo ngay. Vùng này do
                    // `sync_tree` tính từ khung widget ∪ canvas `.spr` (sprite 17×25 cao
                    // hơn widget 15×15 trong INI), nên bấm nửa dưới con chạy vẫn kéo thay
                    // vì nhảy trang — **không dùng hằng số** (Task-10-14 S1).
                    if let Some(button) = thumb_button(tree, bar) {
                        if let Some(thumb) = tree.widget(button) {
                            if !thumb.is_hidden() {
                                let hit_box = hit_box.unwrap_or(thumb.absolute);
                                if hit_box.contains(point) {
                                    let begin = match model.axis {
                                        ScrollAxis::Vertical => {
                                            thumb.absolute.y - widget.absolute.y
                                        }
                                        ScrollAxis::Horizontal => {
                                            thumb.absolute.x - widget.absolute.x
                                        }
                                    };
                                    self.drag = Some(ThumbDrag {
                                        bar,
                                        grab: pixel - begin,
                                    });
                                    return result;
                                }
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
                    if !tree.is_visible(drag.bar) {
                        self.drag = None;
                    } else {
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
            }
            UiEvent::MouseUp { .. } => {
                if self.drag.take().is_some() {
                    result.changed = true;
                }
            }
            UiEvent::Wheel { .. } => {
                let notches: i32 = match event {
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
                        tree.is_visible(*bar)
                            && tree
                                .widget(*bar)
                                .map(|widget| widget.absolute.contains(point))
                                .unwrap_or(false)
                    })
                    .or_else(|| {
                        let mut current = tree.hit_test_interactive(point);
                        while let Some(id) = current {
                            if let Some(bar) = self.bar_of(id) {
                                if tree.is_visible(bar) {
                                    return Some(bar);
                                }
                            }
                            current = tree.widget(id).and_then(|widget| widget.parent);
                        }
                        None
                    });
                if let Some(bar) = bar {
                    let target = self.target_of(bar);
                    if let Some(model) = self.models.get_mut(&bar) {
                        // Legacy KWndScrollPanel::WndProc (0x00796f50, WM_MOUSEWHEEL 0x20a -> 0x00796d80).
                        // See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.1).
                        let panel_step = target
                            .filter(|id| *id != bar)
                            .and_then(|id| tree.widget(id))
                            .and_then(scroll_panel_spec)
                            .map(|spec| (spec.wheel_delta / DEFAULT_WHEEL_DELTA).max(1));
                        match panel_step {
                            Some(step) => {
                                model.scroll_by(notches.saturating_mul(step));
                            }
                            None => {
                                model.scroll_wheel(notches);
                            }
                        }
                        result.changed = true;
                        if let Some(target) = target {
                            result.scrolled.push((target, model.pos));
                        }
                    }
                } else {
                    let mut current = tree
                        .hit_test_interactive(point)
                        .or_else(|| tree.hit_test(point));
                    while let Some(id) = current {
                        if let Some(spec) = tree.widget(id).and_then(scroll_panel_spec) {
                            let step = (spec.wheel_delta / DEFAULT_WHEEL_DELTA).max(1);
                            let (_, cur_y) = tree.scroll_offset(id);
                            let next_y = cur_y.saturating_add(notches.saturating_mul(step)).max(0);
                            if next_y != cur_y {
                                result.changed = true;
                                result.scrolled.push((id, next_y));
                            }
                            break;
                        }
                        current = tree.widget(id).and_then(|w| w.parent);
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

    /// Dựng cây tối thiểu + chèn widget để dùng API cần `&UiTree`.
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
            "AutoHideSlideButton mặc định true (RE `VA 0x0071722d`)"
        );
        let model = spec.model();
        assert!(model.is_active());
        assert_eq!(model.thumb_len(), 27);
        assert_eq!(model.thumb_pos(), 4);
    }

    #[test]
    fn composite_bar_without_class_is_detected_by_data() {
        // `[menuList_Scroll]` thật (`0x76CBE8C8`): `WndWindow`, không `._WndType`,
        // có `Slide*` + nút `_Btn`; phạm vi 20 đơn vị / trang 20 ⇒ **không cuộn được**
        // nhưng vẫn phải HIỆN con lăn (RE `SetValueRange` chỉ ẩn khi `max-min <= 0`).
        let layout = crate::parse_layout(
            b"[Main]\nWidth=200\nHeight=300\n\
              [menuList_Scroll]\n._Parent=Main\nLeft=90\nTop=18\nWidth=15\nHeight=263\n\
              Min=0\nMax=20\nPageSize=20\nSlideBegin=7\nSlideEnd=263\nType=1\n\
              [menuList_Scroll_Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=15\nHeight=15\n",
            0x1234,
        );
        let mut tree = UiTree::from_layout(&layout);
        let bar = tree.find("menuList_Scroll").unwrap();
        let spec = scroll_bar_spec(&tree, bar).expect("thanh cuộn tổ hợp phải được nhận");
        assert_eq!(spec.axis, ScrollAxis::Vertical);
        assert_eq!((spec.slide_begin, spec.slide_end), (7, 263));
        assert!(
            !spec.model().is_active(),
            "Max=20, PageSize=20 ⇒ không cuộn được"
        );

        let button = thumb_button(&tree, bar).expect("phải thấy nút con chạy");
        assert_eq!(tree.widget(button).unwrap().parent, Some(bar));

        // Đồng bộ ⇒ nút **hiện** và canh tâm ở đầu rãnh, không bị ẩn.
        // (Không assert giá trị trả về: với INI này vị trí sau chuẩn hoá trùng `local`
        // ban đầu `(0, 0)` nên `sync_tree` báo "không đổi" — đúng theo nghĩa hẹp của nó.)
        let mut scrolls = ScrollInteraction::new();
        scrolls.rebind(&tree);
        scrolls.sync_tree(&mut tree, None);
        let thumb = tree.widget(button).unwrap();
        assert!(
            !thumb.flags.contains(crate::tree::WidgetFlags::HIDDEN),
            "phạm vi 20 > 0 ⇒ con lăn phải HIỆN (đây là chỗ bản S1 làm sai)"
        );
        assert_eq!(
            thumb.absolute,
            RectI::new(90, 18 + 7 - 15 / 2, 15, 15),
            "canh TÂM tại `slide_begin` (RE `SetSlideBtnPos`), kích thước giữ như INI"
        );
    }

    #[test]
    fn card_pair_is_not_a_scroll_bar() {
        // `[Card_1]` + `[Card_1_btn]` (`0xD26AFFD8`) — thẻ vật phẩm, không phải thanh cuộn.
        let layout = crate::parse_layout(
            b"[Main]\nWidth=300\nHeight=300\n\
              [Card_1]\n._Parent=Main\nWidth=120\nHeight=90\n\
              [Card_1_Btn]\n._WndType=WndButton\n._Parent=Main\nWidth=20\nHeight=20\n",
            0x1235,
        );
        let tree = UiTree::from_layout(&layout);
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
