//! Cây widget DawnUI: dựng từ [`LayoutDoc`], tính toạ độ tuyệt đối, cắt clip,
//! hit-test theo z-order và điều phối sự kiện.
//!
//! ## Quan hệ cha–con
//! Quan hệ lấy từ `._Parent` (đã resolve ở Task-10-01). Với các file không khai
//! báo `._Parent`, parser đã gắn con vào `[Main]` (cờ `implicit_parent`) — hành vi
//! **suy luận**, xem `docs/tasks/FEAT-10/RE-FINDINGS.md` §10-U1.
//!
//! ## Z-order
//! Thứ tự khai báo trong file: widget khai báo **sau** nằm trên. Hit-test duyệt con
//! từ **cuối về đầu** nên widget trên cùng được chọn trước.
//!
//! ## Clip
//! Mặc định con **không** bị cắt theo khung cha (dữ liệu thật có trang trí nằm
//! ngoài khung: `Main0` có `Left=-13`). Chỉ các lớp có cờ
//! [`WidgetFlags::CLIPS_CHILDREN`] (scroll panel, list, rich-text) mới cắt nội dung
//! con — đúng mô tả "scissor khi cuộn" của FEAT-10.

pub mod arena;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::event::{DispatchResult, UiEvent, WindowDrag};
use crate::geometry::{PointI, RectI};
use crate::layout::{LayoutDoc, LayoutWarning, WidgetDef, WndClass};
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};
use crate::widgets::{
    DropDownListModel, EffectViewState, ListModel, ModelViewState, PopupButtonMenuModel,
    ProgressState, TreeListModel,
};

pub use arena::{Widget, WidgetArena, WidgetFlags, WidgetId, WidgetState};

/// Hệ toạ độ dùng khi [`UiTree::reparent`] đổi cha của một widget.
///
/// Đây **không** phải chi tiết kỹ thuật: chọn sai hệ toạ độ sẽ làm widget lệch đúng
/// bằng gốc của cha mới. Bản gốc luôn tạo widget con trong **hệ của cha** (`AddChild`
/// rồi `SetPosition` theo toạ độ tương đối), nên khi dựng lại quan hệ cha–con từ dữ
/// liệu phẳng của INI phải dùng [`Self::ParentCoordinates`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReparentFrame {
    /// Giữ nguyên vị trí **tuyệt đối** trên màn hình (dùng khi chỉ muốn đổi z-order).
    PreserveAbsolute,
    /// Giữ nguyên `local` đã khai báo, hiểu nó trong **hệ của cha mới** (dùng khi INI
    /// khai báo toạ độ của widget theo cha thật của nó — ví dụ section `_Scroll` của
    /// danh sách: `Left/Top` tính từ gốc control danh sách, không phải từ `[Main]`).
    ParentCoordinates,
}

/// Timed clear for `KWndFadeOutText` (`PaintWindow 0x00761f70`: `start + duration < now` -> `SetText("")`).
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeOutTextState {
    pub start_ms: u32,
    pub duration_ms: u32,
    pub cleared: bool,
}

impl FadeOutTextState {
    pub fn new(start_ms: u32, duration_ms: u32) -> Self {
        Self {
            start_ms,
            duration_ms,
            cleared: false,
        }
    }

    pub fn should_clear(&self, now_ms: u32) -> bool {
        now_ms > self.start_ms.saturating_add(self.duration_ms)
    }
}

/// Timed auto-hide for `KWndImageEffect` (`0x0077f3d0..0x0077f450`: `_time64 - start > duration` -> `Hide()`).
/// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageEffectState {
    pub start_ms: u32,
    pub duration_ms: u32,
    pub hidden: bool,
}

impl ImageEffectState {
    pub fn new(start_ms: u32, duration_ms: u32) -> Self {
        Self {
            start_ms,
            duration_ms,
            hidden: false,
        }
    }

    pub fn should_hide(&self, now_ms: u32) -> bool {
        now_ms.saturating_sub(self.start_ms) > self.duration_ms
    }
}

/// Toàn bộ cây giao diện của một màn hình (hoặc nhiều cửa sổ độc lập).
#[derive(Debug)]
pub struct UiTree {
    pub(crate) arena: WidgetArena,
    pub(crate) name_index: HashMap<String, WidgetId>,
    pub(crate) roots: Vec<WidgetId>,
    pub(crate) layout_hash: u32,
    pub(crate) warnings: Vec<LayoutWarning>,
    pub(crate) hovered: Option<WidgetId>,
    pub(crate) pressed: Option<WidgetId>,
    pub(crate) captured: Option<WidgetId>,
    pub(crate) focus: Option<WidgetId>,
    pub(crate) drag: Option<WindowDrag>,
    /// Kích thước ở lượt layout trước (phục vụ `FollowSize`).
    pub(crate) last_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Viewport của lượt layout gần nhất.
    pub(crate) last_viewport: Option<crate::layout::engine::LayoutViewport>,
    pub(crate) exact_width_overrides: bool,
    pub(crate) position_variant: Option<usize>,
    pub(crate) scroll_offsets: HashMap<WidgetId, (i32, i32)>,
    pub(crate) sprite_sizes: HashMap<u32, (u16, u16)>,
    pub(crate) progress_states: HashMap<WidgetId, ProgressState>,
    pub(crate) model_view_states: HashMap<WidgetId, ModelViewState>,
    pub(crate) effect_view_states: HashMap<WidgetId, EffectViewState>,
    pub(crate) list_models: HashMap<WidgetId, ListModel>,
    pub(crate) drop_down_lists: HashMap<WidgetId, DropDownListModel>,
    pub(crate) popup_menus: HashMap<WidgetId, PopupButtonMenuModel>,
    pub(crate) tree_lists: HashMap<WidgetId, TreeListModel>,
    pub(crate) fade_out_text_states: HashMap<WidgetId, FadeOutTextState>,
    pub(crate) image_effect_states: HashMap<WidgetId, ImageEffectState>,
    pub(crate) object_box_slots: HashMap<WidgetId, usize>,
}

impl UiTree {
    /// Dựng cây từ một layout đã parse.
    pub fn from_layout(doc: &LayoutDoc) -> Self {
        Self::from_layout_with_resolution_overrides(doc, false)
    }

    pub(crate) fn from_layout_with_resolution_overrides(
        doc: &LayoutDoc,
        exact_width_overrides: bool,
    ) -> Self {
        let mut arena = WidgetArena::new();
        let mut name_index = HashMap::with_capacity(doc.sections.len());
        let (mut variants, variant_sections) = if exact_width_overrides {
            resolution_sections(doc)
        } else {
            (HashMap::new(), HashSet::new())
        };
        let mut ids = vec![None; doc.sections.len()];
        for (index, def) in doc.sections.iter().enumerate() {
            if variant_sections.contains(&index) {
                continue;
            }
            let local = local_rect(def);
            let flags = flags_for(def);
            let mut widget = Widget::new(
                Arc::clone(&def.name),
                def.class.clone(),
                index,
                local,
                def.props().clone(),
            );
            widget.flags = flags;
            if flags.contains(WidgetFlags::DISABLED) {
                widget.state = WidgetState::Disabled;
            }
            if let Some(variants) = variants.remove(&index) {
                widget.resolution_variants = variants;
            }
            let id = arena.insert(widget);
            // Keep first-declared widget on duplicate names to match linear arena scan order.
            name_index
                .entry(def.name.to_ascii_lowercase())
                .or_insert(id);
            ids[index] = Some(id);
        }

        // Nối cây theo `parent_index` (đã resolve, không có chu trình).
        for (index, def) in doc.sections.iter().enumerate() {
            let Some(parent_index) = def.parent_index else {
                continue;
            };
            if let (Some(&Some(parent_id)), Some(child_id)) = (ids.get(parent_index), ids[index]) {
                link_child(&mut arena, parent_id, child_id);
            }
        }

        let roots = doc
            .sections
            .iter()
            .enumerate()
            .filter(|(_, def)| def.parent_index.is_none())
            .filter_map(|(index, _)| ids[index])
            .collect();

        let mut tree = Self {
            arena,
            name_index,
            roots,
            layout_hash: doc.hash,
            warnings: doc.warnings.clone(),
            hovered: None,
            pressed: None,
            captured: None,
            focus: None,
            drag: None,
            last_sizes: HashMap::new(),
            last_viewport: None,
            exact_width_overrides,
            position_variant: None,
            scroll_offsets: HashMap::new(),
            sprite_sizes: HashMap::new(),
            progress_states: HashMap::new(),
            model_view_states: HashMap::new(),
            effect_view_states: HashMap::new(),
            list_models: HashMap::new(),
            drop_down_lists: HashMap::new(),
            popup_menus: HashMap::new(),
            tree_lists: HashMap::new(),
            fade_out_text_states: HashMap::new(),
            image_effect_states: HashMap::new(),
            object_box_slots: HashMap::new(),
        };
        tree.reflow();
        tree.normalize_scroll_parents();
        tree.normalize_component_hierarchy();
        tree
    }

    /// Chuẩn hoá quan hệ cha–con của **thanh cuộn tổ hợp** ngay khi dựng cây.
    ///
    /// `// BẤT BIẾN: (1) <bar>_Btn là CON của <bar>; (2) <prefix>_Scroll /`
    /// `// <prefix>_ScrollBar là CON của <prefix> (nếu <prefix> tồn tại); (3) toạ độ`
    /// `// của thanh cuộn được hiểu trong hệ của cha MỘT KHI nó nằm gọn trong khung cha.`
    ///
    /// Khớp bản gốc: `KWndScrollBar::KWndScrollBar` (`VA 0x00717100`) tạo `m_SlideBtn`
    /// rồi `this->AddChild(&this->m_SlideBtn)` (`VA 0x00717180`); `KWndScrollTreeList::Init`
    /// (`VA 0x0076d779`) tạo thanh con `"%s_Scroll"` **bên trong control danh sách** —
    /// nên `Left`/`Top` của section `_Scroll` do engine sinh ra là toạ độ **tương đối
    /// với danh sách**.
    ///
    /// Nhưng INI của JX2 là **phẳng**: phần lớn section ghi `Left/Top` theo gốc `[Main]`
    /// (không có `._Parent`). Vì vậy phải phân biệt hai hệ bằng dữ liệu, không áp đặt:
    /// nếu `local` khai báo **nằm gọn trong khung cha** (dung sai 2 px, cha có kích
    /// thước > 0) thì đó là hệ của cha, ngược lại là hệ phẳng ⇒ giữ toạ độ tuyệt đối.
    ///
    /// Bằng chứng `0x76CBE8C8`: `[menuList_Scroll]` khai báo `Left=90, Top=18`, khung
    /// `[menuList]` là `105×300` ⇒ `(90, 18, 15, 263)` nằm gọn ⇒ đọc trong hệ
    /// `[menuList]` `(16, 84)` cho ra thanh ở `(106, 102)`: đúng **cột** nút
    /// `[btnTreeScrollUp]` (`x=106`) và **dưới** nút mũi tên (kết thúc `y=103`).
    /// Giữ tuyệt đối sẽ cho `(98, 88)` — lệch 8 px ngang / 14 px dọc (lỗi lần 2).
    ///
    /// Trả số quan hệ đã sửa.
    fn normalize_scroll_parents(&mut self) -> usize {
        let mut moved = 0usize;
        // (1) `<prefix>_Scroll` / `<prefix>_ScrollBar` ⇒ con của `<prefix>`.
        let composites: Vec<(WidgetId, String)> = self
            .arena
            .iter()
            .filter_map(|widget| {
                let name = widget.name.as_ref();
                let lower = name.to_ascii_lowercase();
                let prefix = lower
                    .strip_suffix("_scrollbar")
                    .or_else(|| lower.strip_suffix("_scroll"))?;
                if prefix.is_empty() {
                    return None;
                }
                Some((widget.id, name[..prefix.len()].to_string()))
            })
            .collect();
        for (child, prefix) in composites {
            let Some(parent) = self.find(&prefix) else {
                continue;
            };
            let (Some(authored), Some(parent_rect)) = (
                self.arena.get(child).map(|widget| widget.local),
                self.arena.get(parent).map(|widget| widget.absolute),
            ) else {
                continue;
            };
            // Chỉ coi `Left/Top` là toạ độ trong hệ cha khi nó thực sự vừa khung cha.
            let fits_parent = parent_rect.width > 0
                && parent_rect.height > 0
                && authored.x >= -2
                && authored.y >= -2
                && authored.x + authored.width <= parent_rect.width + 2
                && authored.y + authored.height <= parent_rect.height + 2;
            let frame = if fits_parent {
                ReparentFrame::ParentCoordinates
            } else {
                ReparentFrame::PreserveAbsolute
            };
            if self.reparent(child, parent, frame) {
                moved += 1;
            }
        }
        // (2) `<bar>_Btn` ⇒ con của `<bar>` (chỉ khi `<bar>` đúng là thanh cuộn).
        // Nút con chạy do `ScrollInteraction::sync_tree` đặt vị trí sau đó, chỉ cần
        // quan hệ cha–con đúng nên dùng hệ của cha cho nhất quán.
        let thumbs: Vec<(WidgetId, String)> = self
            .arena
            .iter()
            .filter_map(|widget| {
                let bar_name = crate::widgets::scroll::thumb_parent_name(widget.name.as_ref())?;
                if bar_name.is_empty() {
                    return None;
                }
                Some((widget.id, bar_name.to_string()))
            })
            .collect();
        for (button, bar_name) in thumbs {
            let Some(bar) = self.find(&bar_name) else {
                continue;
            };
            if !crate::widgets::scroll::is_scroll_bar(self, bar) {
                continue;
            }
            if self.reparent(button, bar, ReparentFrame::ParentCoordinates) {
                moved += 1;
            }
        }
        if moved > 0 {
            self.reflow();
        }
        moved
    }

    /// Chuẩn hoá phân cấp cha-con cho các layout component theo tiền tố và container (Task-10-13 B8).
    ///
    /// Dữ liệu INI của Kingsoft là phẳng: các control bên trong container không khai báo
    /// `._Parent` mà dùng chung tiền tố tên `<Prefix>_*` (ví dụ `Search_wndLayOut` chứa `Search_txtName`,
    /// `RankFilter_wndRect` chứa `RankFilter_imgBkg`, `Layout_wndMain` chứa các `Layout_wnd*`).
    /// Khi gặp các layout có layout engine (`LayOut_Type`), ta chuẩn hoá quan hệ này để các
    /// control con được xếp vào đúng panel của nó thay vì dồn hết lên `[Main]`.
    fn normalize_component_hierarchy(&mut self) -> usize {
        // Chỉ chạy cho các layout có ít nhất một container bật layout engine.
        let has_layout_engine = self.arena.iter().any(|w| w.props.contains("LayOut_Type"));
        if !has_layout_engine {
            return 0;
        }

        let mut moved = 0usize;

        // 1. Nếu có Layout_wndMain: chuyển các Layout_wnd* (trừ chính nó) thành con của Layout_wndMain.
        if let Some(wnd_main) = self.find("Layout_wndMain") {
            let layout_containers: Vec<WidgetId> = self
                .arena
                .iter()
                .filter(|w| {
                    w.id != wnd_main && w.name.to_ascii_lowercase().starts_with("layout_wnd")
                })
                .map(|w| w.id)
                .collect();
            for child in layout_containers {
                if self.reparent(child, wnd_main, ReparentFrame::ParentCoordinates) {
                    moved += 1;
                }
            }
        }

        // 2. Chuyển các control có tiền tố <prefix>_* vào container chính của nó.
        let containers: Vec<(String, WidgetId)> = self
            .arena
            .iter()
            .filter_map(|w| {
                let name = w.name.as_ref();
                let lower = name.to_ascii_lowercase();
                if lower.ends_with("_wndlayout")
                    || lower.ends_with("_jigsawbkg")
                    || lower.ends_with("_wndrect")
                    || lower == "layout_wndmain"
                {
                    let prefix = name.split('_').next()?;
                    Some((prefix.to_ascii_lowercase(), w.id))
                } else {
                    None
                }
            })
            .collect();

        for (prefix, container_id) in containers {
            let prefix_pattern = format!("{prefix}_");
            let candidates: Vec<WidgetId> = self
                .arena
                .iter()
                .filter(|w| {
                    if w.id == container_id {
                        return false;
                    }
                    let lower = w.name.to_ascii_lowercase();
                    if !lower.starts_with(&prefix_pattern) {
                        return false;
                    }
                    if lower.ends_with("_wndlayout") || lower.ends_with("_wndmain") {
                        return false;
                    }
                    // Chỉ chuyển nếu cha hiện tại là root [Main]
                    w.parent.is_some_and(|p| {
                        self.arena
                            .get(p)
                            .is_some_and(|pw| pw.name.as_ref().eq_ignore_ascii_case("Main"))
                    })
                })
                .map(|w| w.id)
                .collect();

            for child in candidates {
                if self.reparent(child, container_id, ReparentFrame::ParentCoordinates) {
                    moved += 1;
                }
            }
        }

        // 3. Xử lý các widget đặc thù trong layout 0x8EFD473E:
        // - btnHelp, btnClose, txtTitle -> con của Layout_wndTitle
        if let Some(title_bar) = self.find("Layout_wndTitle") {
            for name in ["btnHelp", "btnClose", "txtTitle"] {
                if let Some(child) = self.find(name) {
                    let is_under_main =
                        self.arena
                            .get(child)
                            .and_then(|w| w.parent)
                            .is_some_and(|p| {
                                self.arena
                                    .get(p)
                                    .is_some_and(|pw| pw.name.as_ref().eq_ignore_ascii_case("Main"))
                            });
                    if is_under_main
                        && self.reparent(child, title_bar, ReparentFrame::ParentCoordinates)
                    {
                        moved += 1;
                    }
                }
            }
        }
        // - btnConfirm, btnCancel -> con của Layout_wndRibbon
        if let Some(ribbon) = self.find("Layout_wndRibbon") {
            for name in ["btnConfirm", "btnCancel"] {
                if let Some(child) = self.find(name) {
                    let is_under_main =
                        self.arena
                            .get(child)
                            .and_then(|w| w.parent)
                            .is_some_and(|p| {
                                self.arena
                                    .get(p)
                                    .is_some_and(|pw| pw.name.as_ref().eq_ignore_ascii_case("Main"))
                            });
                    if is_under_main
                        && self.reparent(child, ribbon, ReparentFrame::ParentCoordinates)
                    {
                        moved += 1;
                    }
                }
            }
        }

        if moved > 0 {
            self.reflow();
        }
        moved
    }

    /// Chuyển `child` sang `new_parent` — xem [`ReparentFrame`] để chọn hệ toạ độ.
    ///
    /// Nối vào cuối danh sách con (z-order trên cùng) — tương đương `AddChild` của bản
    /// gốc. Từ chối nếu tạo chu trình hoặc quan hệ không đổi. Trả `true` nếu đã chuyển.
    pub fn reparent(
        &mut self,
        child: WidgetId,
        new_parent: WidgetId,
        frame: ReparentFrame,
    ) -> bool {
        let Some(widget) = self.arena.get(child) else {
            return false;
        };
        if child == new_parent || widget.parent == Some(new_parent) {
            return false;
        }
        // Chống chu trình: `new_parent` không được nằm trong nhánh của `child`.
        let mut cursor = Some(new_parent);
        while let Some(id) = cursor {
            if id == child {
                return false;
            }
            cursor = self.arena.get(id).and_then(|widget| widget.parent);
        }
        let absolute = widget.absolute;
        let authored_local = widget.local;
        let old_parent = widget.parent;
        match old_parent {
            Some(parent) => self.unlink_child(parent, child),
            None => self.roots.retain(|id| *id != child),
        }
        link_child(&mut self.arena, new_parent, child);
        let parent_origin = self
            .arena
            .get(new_parent)
            .map(|widget| widget.absolute)
            .unwrap_or_else(|| RectI::new(0, 0, 0, 0));
        let local = match frame {
            ReparentFrame::PreserveAbsolute => RectI::new(
                absolute.x - parent_origin.x,
                absolute.y - parent_origin.y,
                authored_local.width,
                authored_local.height,
            ),
            ReparentFrame::ParentCoordinates => authored_local,
        };
        if let Some(widget) = self.arena.get_mut(child) {
            widget.local = local;
        }
        true
    }

    /// Mã băm entry `ui.pak` nguồn.
    pub fn layout_hash(&self) -> u32 {
        self.layout_hash
    }

    /// Cảnh báo dữ liệu kế thừa từ parser.
    pub fn warnings(&self) -> &[LayoutWarning] {
        &self.warnings
    }

    /// Số widget sống.
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// Cây rỗng.
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Truy cập arena (đọc).
    pub fn arena(&self) -> &WidgetArena {
        &self.arena
    }

    /// Truy cập arena (ghi) — chỉ dùng trong test dựng widget thủ công.
    #[cfg(test)]
    pub(crate) fn arena_mut(&mut self) -> &mut WidgetArena {
        &mut self.arena
    }

    /// Widget theo định danh.
    pub fn widget(&self, id: WidgetId) -> Option<&Widget> {
        self.arena.get(id)
    }

    /// Stores the logical slot index associated with a `WndObjectBox` widget.
    pub fn set_object_box_slot(&mut self, widget_id: WidgetId, slot: usize) {
        self.object_box_slots.insert(widget_id, slot);
    }

    /// Returns the logical slot index associated with a `WndObjectBox` widget, if set.
    pub fn object_box_slot(&self, widget_id: WidgetId) -> Option<usize> {
        self.object_box_slots.get(&widget_id).copied()
    }

    /// Returns the `(col, row)` cell inside a `WndObjectMatrix` or `WndRoomMatrix` at `point`.
    pub fn matrix_cell_at(&self, widget_id: WidgetId, point: PointI) -> Option<(usize, usize)> {
        let widget = self.widget(widget_id)?;
        let spec = matrix_spec(widget)?;
        let geometry = MatrixGeometry::new(widget.absolute, &spec)?;
        geometry
            .slot_at(point)
            .map(|(col, row)| (usize::from(col), usize::from(row)))
    }

    /// Widget theo định danh (có thể sửa — tầng control dùng để đổi trạng thái).
    pub fn widget_mut(&mut self, id: WidgetId) -> Option<&mut Widget> {
        self.arena.get_mut(id)
    }

    /// Danh sách cửa sổ gốc theo thứ tự khai báo (cuối = trên cùng).
    pub fn roots(&self) -> &[WidgetId] {
        &self.roots
    }

    /// Cửa sổ gốc đầu tiên (thường là `[Main]`).
    pub fn root(&self) -> Option<WidgetId> {
        self.roots.first().copied()
    }

    /// Duyệt con trực tiếp theo thứ tự khai báo.
    pub fn children(&self, id: WidgetId) -> Children<'_> {
        Children {
            arena: &self.arena,
            next: self.arena.get(id).and_then(|widget| widget.first_child),
            reverse: false,
        }
    }

    /// Duyệt con trực tiếp từ trên xuống (z-order giảm dần).
    pub fn children_rev(&self, id: WidgetId) -> Children<'_> {
        Children {
            arena: &self.arena,
            next: self.arena.get(id).and_then(|widget| widget.last_child),
            reverse: true,
        }
    }

    /// Tìm widget theo tên section (không phân biệt hoa thường).
    pub fn find(&self, name: &str) -> Option<WidgetId> {
        crate::layout::model::with_ascii_lowercase(name, |lowered| {
            self.name_index.get(lowered).copied()
        })
    }

    /// Cửa sổ gốc chứa widget.
    pub fn root_of(&self, id: WidgetId) -> Option<WidgetId> {
        let mut current = Some(id);
        let mut guard = 0;
        let mut last = None;
        while let Some(widget_id) = current {
            let widget = self.arena.get(widget_id)?;
            last = Some(widget_id);
            if widget.parent.is_none() {
                return Some(widget_id);
            }
            current = widget.parent;
            guard += 1;
            if guard > 4096 {
                return None;
            }
        }
        last
    }

    /// Tính lại toạ độ tuyệt đối và clip cho toàn bộ cây.
    pub fn reflow(&mut self) {
        let roots = self.roots.clone();
        for root in roots {
            self.compute_geometry(root, None, RectI::UNBOUNDED, 0);
        }
    }

    /// Tính lại toạ độ cho một nhánh (sau khi kéo/di chuyển cửa sổ).
    pub fn reflow_subtree(&mut self, id: WidgetId) {
        let Some(widget) = self.arena.get(id) else {
            return;
        };
        let (parent_origin, parent_clip) = match widget.parent {
            Some(parent) => match self.arena.get(parent) {
                Some(parent_widget) => {
                    let origin = if parent_widget.class == WndClass::WndScrollPanel {
                        let (sx, sy) = self.scroll_offset(parent);
                        parent_widget.absolute.translate(-sx, -sy)
                    } else {
                        parent_widget.absolute
                    };
                    let child_clip = if parent_widget.flags.contains(WidgetFlags::CLIPS_CHILDREN) {
                        parent_widget.clip.intersect(&parent_widget.absolute)
                    } else {
                        parent_widget.clip
                    };
                    (Some(origin), child_clip)
                }
                None => (None, RectI::UNBOUNDED),
            },
            None => (None, RectI::UNBOUNDED),
        };
        self.compute_geometry(id, parent_origin, parent_clip, 0);
    }

    fn compute_geometry(
        &mut self,
        id: WidgetId,
        parent_origin: Option<RectI>,
        inherited_clip: RectI,
        depth: usize,
    ) {
        if depth > 128 {
            return;
        }
        let Some(widget) = self.arena.get(id) else {
            return;
        };

        let absolute = match parent_origin {
            Some(origin) => widget.local.translate(origin.x, origin.y),
            None => widget.local,
        };
        let clips_children = widget.flags.contains(WidgetFlags::CLIPS_CHILDREN);
        let clip = match parent_origin {
            // Roots only self-clip when they declare `CLIPS_CHILDREN`; otherwise `UNBOUNDED`
            // so overflow decorations (`Left=-13`) remain visible.
            None => {
                if clips_children {
                    absolute
                } else {
                    RectI::UNBOUNDED
                }
            }
            Some(_) => inherited_clip,
        };
        let child_clip = if clips_children {
            clip.intersect(&absolute)
        } else {
            clip
        };
        let child_origin = if widget.class == WndClass::WndScrollPanel {
            let (sx, sy) = self.scroll_offset(id);
            absolute.translate(-sx, -sy)
        } else {
            absolute
        };
        let first_child = widget.first_child;

        if let Some(widget) = self.arena.get_mut(id) {
            widget.absolute = absolute;
            widget.clip = clip;
        }

        let mut child = first_child;
        while let Some(child_id) = child {
            let next = self.arena.get(child_id).and_then(|w| w.next_sibling);
            self.compute_geometry(child_id, Some(child_origin), child_clip, depth + 1);
            child = next;
        }
    }

    /// Sets the scroll offset `(x, y)` for a `WndScrollPanel` and reflows its subtree on CPU.
    pub fn set_scroll_offset(&mut self, id: WidgetId, offset: (i32, i32)) {
        if offset == (0, 0) {
            self.scroll_offsets.remove(&id);
        } else {
            self.scroll_offsets.insert(id, offset);
        }
        self.reflow_subtree(id);
    }

    /// Returns the active scroll offset `(x, y)` for a widget (default `(0, 0)`).
    pub fn scroll_offset(&self, id: WidgetId) -> (i32, i32) {
        self.scroll_offsets.get(&id).copied().unwrap_or((0, 0))
    }

    /// Records a resolved natural sprite size `(width, height)` for `hash`.
    pub fn set_sprite_size(&mut self, hash: u32, size: (u16, u16)) {
        self.sprite_sizes.insert(hash, size);
    }

    /// Returns cached natural sprite `(width, height)` for `hash`, if resolved.
    pub fn sprite_size(&self, hash: u32) -> Option<(u16, u16)> {
        self.sprite_sizes.get(&hash).copied()
    }

    pub fn set_progress_state(&mut self, id: WidgetId, state: ProgressState) {
        self.progress_states.insert(id, state);
    }

    pub fn progress_state(&self, id: WidgetId) -> Option<&ProgressState> {
        self.progress_states.get(&id)
    }

    pub fn set_model_view_state(&mut self, id: WidgetId, state: ModelViewState) {
        self.model_view_states.insert(id, state);
    }

    pub fn model_view_state(&self, id: WidgetId) -> Option<&ModelViewState> {
        self.model_view_states.get(&id)
    }

    pub fn model_view_state_mut(&mut self, id: WidgetId) -> Option<&mut ModelViewState> {
        self.model_view_states.get_mut(&id)
    }

    pub fn set_effect_view_state(&mut self, id: WidgetId, state: EffectViewState) {
        self.effect_view_states.insert(id, state);
    }

    pub fn effect_view_state(&self, id: WidgetId) -> Option<&EffectViewState> {
        self.effect_view_states.get(&id)
    }

    pub fn effect_view_state_mut(&mut self, id: WidgetId) -> Option<&mut EffectViewState> {
        self.effect_view_states.get_mut(&id)
    }

    pub fn set_list_model(&mut self, id: WidgetId, model: ListModel) {
        self.list_models.insert(id, model);
    }

    pub fn list_model(&self, id: WidgetId) -> Option<&ListModel> {
        self.list_models.get(&id)
    }

    pub fn list_model_mut(&mut self, id: WidgetId) -> Option<&mut ListModel> {
        self.list_models.get_mut(&id)
    }

    pub fn set_drop_down_list(&mut self, id: WidgetId, model: DropDownListModel) {
        self.drop_down_lists.insert(id, model);
    }

    pub fn drop_down_list(&self, id: WidgetId) -> Option<&DropDownListModel> {
        self.drop_down_lists.get(&id)
    }

    pub fn drop_down_list_mut(&mut self, id: WidgetId) -> Option<&mut DropDownListModel> {
        self.drop_down_lists.get_mut(&id)
    }

    pub fn set_popup_button_menu(&mut self, id: WidgetId, model: PopupButtonMenuModel) {
        self.popup_menus.insert(id, model);
    }

    pub fn popup_button_menu(&self, id: WidgetId) -> Option<&PopupButtonMenuModel> {
        self.popup_menus.get(&id)
    }

    pub fn popup_button_menu_mut(&mut self, id: WidgetId) -> Option<&mut PopupButtonMenuModel> {
        self.popup_menus.get_mut(&id)
    }

    pub fn set_tree_list(&mut self, id: WidgetId, model: TreeListModel) {
        self.tree_lists.insert(id, model);
    }

    pub fn tree_list(&self, id: WidgetId) -> Option<&TreeListModel> {
        self.tree_lists.get(&id)
    }

    pub fn tree_list_mut(&mut self, id: WidgetId) -> Option<&mut TreeListModel> {
        self.tree_lists.get_mut(&id)
    }

    pub fn set_fade_out_text_state(&mut self, id: WidgetId, state: FadeOutTextState) {
        self.fade_out_text_states.insert(id, state);
    }

    pub fn fade_out_text_state(&self, id: WidgetId) -> Option<&FadeOutTextState> {
        self.fade_out_text_states.get(&id)
    }

    pub fn fade_out_text_state_mut(&mut self, id: WidgetId) -> Option<&mut FadeOutTextState> {
        self.fade_out_text_states.get_mut(&id)
    }

    pub fn set_image_effect_state(&mut self, id: WidgetId, state: ImageEffectState) {
        self.image_effect_states.insert(id, state);
    }

    pub fn image_effect_state(&self, id: WidgetId) -> Option<&ImageEffectState> {
        self.image_effect_states.get(&id)
    }

    pub fn image_effect_state_mut(&mut self, id: WidgetId) -> Option<&mut ImageEffectState> {
        self.image_effect_states.get_mut(&id)
    }

    /// Advances timed `KWndFadeOutText` and `KWndImageEffect` states; returns `true` if any widget changed.
    /// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.2, §2.3).
    pub fn tick_timed_states(&mut self, now_ms: u32) -> bool {
        let mut changed = false;
        let expired_texts: Vec<WidgetId> = self
            .fade_out_text_states
            .iter()
            .filter(|(_, state)| !state.cleared && state.should_clear(now_ms))
            .map(|(&id, _)| id)
            .collect();
        for id in expired_texts {
            if let Some(state) = self.fade_out_text_states.get_mut(&id) {
                state.cleared = true;
            }
            if let Some(widget) = self.arena.get_mut(id) {
                widget
                    .props
                    .insert("$Text", crate::layout::RawValue::text(String::new()));
                changed = true;
            }
        }
        let expired_effects: Vec<WidgetId> = self
            .image_effect_states
            .iter()
            .filter(|(_, state)| !state.hidden && state.should_hide(now_ms))
            .map(|(&id, _)| id)
            .collect();
        for id in expired_effects {
            if let Some(state) = self.image_effect_states.get_mut(&id) {
                state.hidden = true;
            }
            if let Some(widget) = self.arena.get_mut(id) {
                widget.flags.insert(WidgetFlags::HIDDEN);
                changed = true;
            }
        }
        changed
    }

    /// Di chuyển widget (toạ độ tương đối) và tính lại nhánh.
    pub fn set_local_rect(&mut self, id: WidgetId, rect: RectI) {
        if let Some(widget) = self.arena.get_mut(id) {
            widget.local = rect;
        }
        self.reflow_subtree(id);
    }

    /// Chạy layout engine (`Dock`/`Stack`/`Canvas`, đa độ phân giải) rồi tính lại
    /// toạ độ tuyệt đối/clip.
    ///
    /// Đây là API chính để shell gọi mỗi khi mở màn hình hoặc đổi kích thước.
    pub fn apply_layout(
        &mut self,
        viewport: crate::layout::engine::LayoutViewport,
    ) -> crate::layout::engine::LayoutReport {
        crate::layout::engine::apply_layout(self, viewport)
    }

    /// Active position variant slot (`0` = `1024x768`, `1` = `1280x800`, `2` = `1920x1080`).
    pub fn position_variant(&self) -> Option<usize> {
        self.position_variant
    }

    pub(crate) fn select_resolution_variants(
        &mut self,
        viewport: crate::layout::engine::LayoutViewport,
    ) {
        let selected = match (viewport.width, viewport.height) {
            (_, 768 | 709) => Some(0),
            (1280, _) => Some(1),
            (_, 1080 | 999) => Some(2),
            _ => None,
        };
        // `_01..03` Left/Top are hardcoded for these exact sizes only (evidence §1.2, §2).
        self.position_variant = match (viewport.width, viewport.height) {
            (1024, 768) => Some(0),
            (1280, 800) => Some(1),
            (1920, 1080) => Some(2),
            _ => None,
        };
        for widget in self.arena.iter_mut() {
            let next = selected.filter(|&slot| widget.resolution_variants[slot].is_some());
            if widget.active_resolution_variant == next {
                continue;
            }
            let previous_image = widget.image_path().map(<[u8]>::to_vec);
            widget.active_resolution_variant = next;
            if previous_image.as_deref() != widget.image_path() {
                if widget.props.get_i32("Width").unwrap_or_default() <= 0 {
                    widget.local.width = 0;
                }
                if widget
                    .props
                    .get_i32("Height")
                    .or_else(|| widget.props.get_i32("Heigh"))
                    .unwrap_or_default()
                    <= 0
                {
                    widget.local.height = 0;
                }
            }
        }
    }

    /// Điền kích thước **tự nhiên** của `.spr` cho widget đang có một trục `<= 0`.
    ///
    /// Tương ứng `KWndImage::Init` của client gốc (`z_unpacked.exe`
    /// `VA 0x006910dc..0x0069113b`): nếu `Width == 0` thì lấy `ImageParam.nWidth`,
    /// nếu `Height == 0` thì lấy `ImageParam.nHeight`. Nhờ vậy **layout, hit-test và
    /// bước vẽ dùng cùng một kích thước** — không còn cảnh nút `[X]`/`[?]` hiện ra mà
    /// không bấm được (Task-10-12 B1).
    ///
    /// Bỏ qua widget không có `Image=` và `Jigsaw2` có `Segment` (khung khai báo là
    /// chủ ý: `0x2B542C79 [Main]` phải giữ `470×400`, không lấy theo `.spr`).
    ///
    /// Trả số widget đã được điền kích thước.
    pub fn resolve_natural_sizes(
        &mut self,
        dims: &mut dyn crate::render::SpriteDimensions,
    ) -> usize {
        use crate::widgets::image::image_spec;
        use crate::widgets::jigsaw::jigsaw_spec;

        let ids: Vec<WidgetId> = self.arena.iter().map(|widget| widget.id).collect();
        let mut resolved = 0usize;
        for id in ids {
            let Some(widget) = self.arena.get(id) else {
                continue;
            };
            let local = widget.local;
            let is_jigsaw = jigsaw_spec(widget).is_some();
            if !is_jigsaw && local.width > 0 && local.height > 0 {
                continue;
            }
            let Some(spec) = image_spec(widget) else {
                continue;
            };
            let natural = if let Some(cached) = self.sprite_sizes.get(&spec.key.hash).copied() {
                Some(cached)
            } else if let Some(size) = dims.canvas_size(spec.key.hash) {
                self.sprite_sizes.insert(spec.key.hash, size);
                Some(size)
            } else {
                None
            };
            let Some((natural_width, natural_height)) = natural else {
                continue;
            };
            if local.width > 0 && local.height > 0 {
                continue;
            }
            // `Jigsaw2` có `Segment` ⇒ khung khai báo quyết định, không theo `.spr`.
            if jigsaw_spec(widget)
                .map(|jigsaw| jigsaw.segment.is_some())
                .unwrap_or(false)
            {
                continue;
            }
            let width = if local.width <= 0 {
                i32::from(natural_width)
            } else {
                local.width
            };
            let height = if local.height <= 0 {
                i32::from(natural_height)
            } else {
                local.height
            };
            if let Some(widget) = self.arena.get_mut(id) {
                widget.local.width = width;
                widget.local.height = height;
                resolved += 1;
            }
        }
        if resolved > 0 {
            self.reflow();
        }
        resolved
    }

    /// Viewport của lượt layout gần nhất.
    pub fn last_viewport(&self) -> Option<crate::layout::engine::LayoutViewport> {
        self.last_viewport
    }

    /// Kích thước ghi nhận ở lượt layout trước (dùng cho `FollowSize`).
    pub(crate) fn last_sizes(&self) -> &HashMap<WidgetId, (i32, i32)> {
        &self.last_sizes
    }

    pub(crate) fn forget_size(&mut self, id: WidgetId) {
        self.last_sizes.remove(&id);
    }

    pub(crate) fn record_size(&mut self, id: WidgetId, size: (i32, i32)) {
        self.last_sizes.insert(id, size);
    }

    pub(crate) fn set_last_viewport(&mut self, viewport: crate::layout::engine::LayoutViewport) {
        self.last_viewport = Some(viewport);
    }

    /// Returns `true` when `id` and every ancestor lack `HIDDEN` and `DUMMY` flags.
    pub fn is_visible(&self, id: WidgetId) -> bool {
        let mut current = Some(id);
        let mut guard = 0usize;
        while let Some(wid) = current {
            let Some(widget) = self.arena.get(wid) else {
                return false;
            };
            if widget.is_hidden() {
                return false;
            }
            current = widget.parent;
            guard += 1;
            if guard > 4096 {
                return false;
            }
        }
        true
    }

    /// Chuột đang ở toạ độ `point` thì widget nào nhận (sâu nhất, trên cùng)?
    ///
    /// Hàm **không cấp phát bộ nhớ** (duyệt danh sách liên kết).
    ///
    /// Quy tắc loại trừ:
    /// - `Hide`/`DummyWnd`: cả cây con không nhận.
    /// - `Disable`/`Penetrable`/`Virtual`: widget không nhận nhưng **con vẫn nhận**.
    /// - Widget kích thước 0 hoặc ngoài `clip` không nhận.
    /// - `IgnoreClick`: vẫn được trả về (để còn hover), tầng control tự bỏ qua click.
    pub fn hit_test(&self, point: PointI) -> Option<WidgetId> {
        for root in self.roots.iter().rev() {
            if let Some(hit) = self.hit_subtree(*root, point, 0) {
                return Some(hit);
            }
        }
        None
    }

    fn hit_subtree(&self, id: WidgetId, point: PointI, depth: usize) -> Option<WidgetId> {
        if depth > 128 {
            return None;
        }
        let widget = self.arena.get(id)?;
        if !widget.clip.contains(point) {
            return None;
        }
        if widget
            .flags
            .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
        {
            return None;
        }
        if widget.flags.contains(WidgetFlags::CLIPS_CHILDREN) && !widget.absolute.contains(point) {
            return None;
        }

        let mut child = widget.last_child;
        while let Some(child_id) = child {
            if let Some(hit) = self.hit_subtree(child_id, point, depth + 1) {
                return Some(hit);
            }
            child = self.arena.get(child_id).and_then(|w| w.prev_sibling);
        }

        if !widget.absolute.contains(point)
            || widget
                .flags
                .intersects(WidgetFlags::DISABLED | WidgetFlags::PENETRABLE | WidgetFlags::VIRTUAL)
        {
            return None;
        }
        Some(id)
    }

    /// Hit-test chỉ xét **widget tương tác** — dùng cho tầng control (nút, ô nhập…).
    ///
    /// Khác [`UiTree::hit_test`]: widget **không tương tác** (ảnh trang trí, nhãn…)
    /// được coi là "xuyên qua", nên nút nằm dưới một lớp ảnh vẫn bấm được. Vẫn duyệt
    /// con trước để widget tương tác nằm trên thắng.
    pub fn hit_test_interactive(&self, point: PointI) -> Option<WidgetId> {
        for root in self.roots.iter().rev() {
            if let Some(hit) = self.hit_subtree_interactive(*root, point, 0) {
                return Some(hit);
            }
        }
        None
    }

    fn hit_subtree_interactive(
        &self,
        id: WidgetId,
        point: PointI,
        depth: usize,
    ) -> Option<WidgetId> {
        if depth > 128 {
            return None;
        }
        let widget = self.arena.get(id)?;
        if !widget.clip.contains(point) {
            return None;
        }
        if widget
            .flags
            .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
        {
            return None;
        }
        if widget.flags.contains(WidgetFlags::CLIPS_CHILDREN) && !widget.absolute.contains(point) {
            return None;
        }

        let mut child = widget.last_child;
        while let Some(child_id) = child {
            if let Some(hit) = self.hit_subtree_interactive(child_id, point, depth + 1) {
                return Some(hit);
            }
            child = self.arena.get(child_id).and_then(|w| w.prev_sibling);
        }

        if widget.absolute.contains(point)
            && widget.flags.contains(WidgetFlags::INTERACTIVE)
            && !widget
                .flags
                .intersects(WidgetFlags::DISABLED | WidgetFlags::PENETRABLE | WidgetFlags::VIRTUAL)
        {
            return Some(id);
        }
        None
    }

    fn widget_passes_alpha(
        widget: &Widget,
        point: PointI,
        dims: &mut dyn crate::render::SpriteDimensions,
    ) -> bool {
        let Some(spec) = crate::widgets::image::image_spec(widget) else {
            return true;
        };
        if !spec.trans {
            return true;
        }
        let local_x = point.x - widget.absolute.x;
        let local_y = point.y - widget.absolute.y;
        !matches!(dims.pixel_alpha(spec.key, local_x, local_y), Some(0))
    }

    /// Alpha-aware hit-test honoring `KWndImage::PtInWindow` (`0x00691230..0x0069129d`, `Trans != 0`).
    /// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.5).
    pub fn hit_test_with_alpha(
        &self,
        point: PointI,
        dims: &mut dyn crate::render::SpriteDimensions,
    ) -> Option<WidgetId> {
        for root in self.roots.iter().rev() {
            if let Some(hit) = self.hit_subtree_alpha(*root, point, 0, dims) {
                return Some(hit);
            }
        }
        None
    }

    fn hit_subtree_alpha(
        &self,
        id: WidgetId,
        point: PointI,
        depth: usize,
        dims: &mut dyn crate::render::SpriteDimensions,
    ) -> Option<WidgetId> {
        if depth > 128 {
            return None;
        }
        let widget = self.arena.get(id)?;
        if !widget.clip.contains(point)
            || widget
                .flags
                .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
            || (widget.flags.contains(WidgetFlags::CLIPS_CHILDREN)
                && !widget.absolute.contains(point))
        {
            return None;
        }
        let mut child = widget.last_child;
        while let Some(child_id) = child {
            if let Some(hit) = self.hit_subtree_alpha(child_id, point, depth + 1, dims) {
                return Some(hit);
            }
            child = self.arena.get(child_id).and_then(|w| w.prev_sibling);
        }
        if !widget.absolute.contains(point)
            || widget
                .flags
                .intersects(WidgetFlags::DISABLED | WidgetFlags::PENETRABLE | WidgetFlags::VIRTUAL)
            || !Self::widget_passes_alpha(widget, point, dims)
        {
            return None;
        }
        Some(id)
    }

    /// Điều phối một sự kiện: cập nhật hover/press/capture, kéo cửa sổ, trả về
    /// đường đi capture/bubble cho tầng control xử lý tiếp.
    pub fn dispatch(&mut self, event: &UiEvent) -> DispatchResult {
        self.prune_state();
        let mut result = DispatchResult::default();

        match event {
            UiEvent::MouseMove { pos } => {
                self.update_hover(*pos);
                if self.drag.is_some() {
                    self.drag_move(*pos);
                }
                let target = self.captured.or(self.hovered);
                self.fill_paths(&mut result, target);
            }
            UiEvent::MouseDown { pos, button } => {
                self.update_hover(*pos);
                let hit = self.hit_test(*pos);
                self.pressed = hit;
                self.captured = hit;
                self.set_pressed_state(hit);
                // Chỉ bắt đầu kéo cửa sổ khi điểm nhấn **không** trúng control tương
                // tác nào. Dùng `hit_test_interactive` (không phải `hit`) để một
                // `WndImage` trang trí nằm trên nút không biến cú bấm nút thành kéo
                // cửa sổ (Task-10-12 B2b).
                if *button == jx2_app::input::MouseButton::Left
                    && self.hit_test_interactive(*pos).is_none()
                {
                    if let Some(window) = self.drag_candidate(hit) {
                        self.begin_drag(window, *pos);
                    }
                }
                self.fill_paths(&mut result, hit);
            }
            UiEvent::MouseUp { pos, .. } => {
                self.end_drag();
                let hit = self.hit_test(*pos);
                self.update_hover(*pos);
                self.release_pressed();
                self.captured = None;
                self.fill_paths(&mut result, hit);
            }
            UiEvent::Wheel { pos, .. } => {
                let hit = self.hit_test(*pos);
                self.fill_paths(&mut result, hit);
            }
            UiEvent::Key { .. } | UiEvent::TextInput(_) | UiEvent::ImePreedit { .. } => {
                self.fill_paths(&mut result, self.focus);
            }
            UiEvent::FocusLost => {
                self.drag = None;
                self.captured = None;
                self.release_pressed();
                // Mất focus OS: bỏ luôn hover, nếu không nút đang trỏ sẽ sáng mãi
                // cho tới lần `MouseMove` kế tiếp.
                self.clear_hover();
            }
        }

        result
    }

    /// Widget đang được trỏ chuột.
    pub fn hovered(&self) -> Option<WidgetId> {
        self.hovered
    }

    /// Bỏ trạng thái hover (khi con trỏ rời màn hình này sang màn hình khác).
    ///
    /// Cần cho shell đa màn hình: chỉ màn hình dưới con trỏ mới được giữ `Hover`;
    /// nếu không, nút ở màn hình bị che sẽ sáng mãi.
    ///
    /// Trả `true` nếu có thay đổi trạng thái hiển thị.
    pub fn clear_hover(&mut self) -> bool {
        let Some(old) = self.hovered.take() else {
            return false;
        };
        if let Some(widget) = self.arena.get_mut(old) {
            // Giữ `Pressed` nếu widget vẫn đang thực sự bị nhấn; còn lại trả về Normal
            // (kể cả trạng thái `Pressed` cũ đã mồ côi sau khi mất capture).
            if self.pressed != Some(old) && widget.state != WidgetState::Normal {
                widget.state = WidgetState::Normal;
            }
        }
        true
    }

    /// Huỷ kéo cửa sổ + nhả capture/press (dùng cho `Esc` và `FocusLost` toàn shell).
    ///
    /// Trả `true` nếu trước đó có trạng thái cần huỷ.
    pub fn cancel_drag_and_capture(&mut self) -> bool {
        let had = self.drag.is_some() || self.captured.is_some() || self.pressed.is_some();
        self.drag = None;
        self.captured = None;
        self.release_pressed();
        had
    }

    /// Nhả `Pressed` **đúng cách**: trả state widget về `Normal`/`Hover` rồi mới xoá id.
    ///
    /// `// BẤT BIẾN: luôn khôi phục state của widget đang giữ self.pressed TRƯỚC khi`
    /// `// gán self.pressed = None.` Đây là **nơi duy nhất** được xoá `self.pressed`;
    /// nếu viết `self.pressed = None; self.clear_pressed_state();` thì lệnh thứ hai
    /// thành no-op và widget kẹt `Pressed` vĩnh viễn (Task-10-11 bug #11 tái phát ở
    /// `cancel_drag_and_capture` — Task-10-12 B4).
    fn release_pressed(&mut self) {
        self.clear_pressed_state();
        self.pressed = None;
    }

    /// Widget đang giữ chuột (mouse capture).
    pub fn captured(&self) -> Option<WidgetId> {
        self.captured
    }

    /// Widget đang được nhấn giữ.
    pub fn pressed(&self) -> Option<WidgetId> {
        self.pressed
    }

    /// Widget đang có focus bàn phím.
    pub fn focus(&self) -> Option<WidgetId> {
        self.focus
    }

    /// Đặt focus bàn phím (bỏ qua nếu widget không tồn tại).
    pub fn set_focus(&mut self, id: Option<WidgetId>) {
        self.focus = id.filter(|widget_id| self.arena.contains(*widget_id));
    }

    /// Xoá một nhánh khỏi cây; trả về số widget đã xoá.
    ///
    /// Mọi `WidgetId` trong nhánh trở thành không hợp lệ (tăng thế hệ) và trạng
    /// thái hover/press/capture/focus/kéo liên quan được dọn an toàn.
    pub fn remove_subtree(&mut self, id: WidgetId) -> usize {
        if !self.arena.contains(id) {
            return 0;
        }

        let parent = self.arena.get(id).and_then(|widget| widget.parent);
        match parent {
            Some(parent_id) => self.unlink_child(parent_id, id),
            None => self.roots.retain(|root| *root != id),
        }

        let mut stack = vec![id];
        let mut removed = 0;
        while let Some(current) = stack.pop() {
            let mut child = self
                .arena
                .get(current)
                .and_then(|widget| widget.first_child);
            while let Some(child_id) = child {
                let next = self
                    .arena
                    .get(child_id)
                    .and_then(|widget| widget.next_sibling);
                stack.push(child_id);
                child = next;
            }
            if let Some(removed_widget) = self.arena.remove(current) {
                self.scroll_offsets.remove(&current);
                self.progress_states.remove(&current);
                self.model_view_states.remove(&current);
                self.effect_view_states.remove(&current);
                self.list_models.remove(&current);
                self.drop_down_lists.remove(&current);
                self.popup_menus.remove(&current);
                self.tree_lists.remove(&current);
                self.fade_out_text_states.remove(&current);
                self.image_effect_states.remove(&current);
                self.object_box_slots.remove(&current);
                let lowered = removed_widget.name.to_ascii_lowercase();
                if self.name_index.get(&lowered) == Some(&current) {
                    self.name_index.remove(&lowered);
                    if let Some(replacement) = self
                        .arena
                        .iter()
                        .find(|w| w.name.as_ref().eq_ignore_ascii_case(&lowered))
                    {
                        self.name_index.insert(lowered, replacement.id);
                    }
                }
                removed += 1;
            }
        }

        self.prune_state();
        removed
    }

    fn unlink_child(&mut self, parent: WidgetId, child: WidgetId) {
        let (prev, next) = match self.arena.get(child) {
            Some(widget) => (widget.prev_sibling, widget.next_sibling),
            None => return,
        };
        let (first, last) = match self.arena.get(parent) {
            Some(widget) => (widget.first_child, widget.last_child),
            None => return,
        };

        if let Some(prev_id) = prev {
            if let Some(widget) = self.arena.get_mut(prev_id) {
                widget.next_sibling = next;
            }
        }
        if let Some(next_id) = next {
            if let Some(widget) = self.arena.get_mut(next_id) {
                widget.prev_sibling = prev;
            }
        }
        if first == Some(child) {
            if let Some(widget) = self.arena.get_mut(parent) {
                widget.first_child = next;
            }
        }
        if last == Some(child) {
            if let Some(widget) = self.arena.get_mut(parent) {
                widget.last_child = prev;
            }
        }
        if let Some(widget) = self.arena.get_mut(child) {
            widget.parent = None;
            widget.prev_sibling = None;
            widget.next_sibling = None;
        }
    }

    fn update_hover(&mut self, point: PointI) {
        let hit = self.hit_test(point);
        if hit == self.hovered {
            return;
        }
        if let Some(old) = self.hovered {
            if let Some(widget) = self.arena.get_mut(old) {
                if widget.state == WidgetState::Hover {
                    widget.state = WidgetState::Normal;
                }
            }
        }
        if let Some(new) = hit {
            let pressed = self.pressed == Some(new);
            if let Some(widget) = self.arena.get_mut(new) {
                widget.state = if pressed {
                    WidgetState::Pressed
                } else {
                    WidgetState::Hover
                };
            }
        }
        self.hovered = hit;
    }

    fn set_pressed_state(&mut self, id: Option<WidgetId>) {
        if let Some(id) = id {
            if let Some(widget) = self.arena.get_mut(id) {
                widget.state = WidgetState::Pressed;
            }
        }
    }

    fn clear_pressed_state(&mut self) {
        if let Some(id) = self.pressed {
            if let Some(widget) = self.arena.get_mut(id) {
                widget.state = if self.hovered == Some(id) {
                    WidgetState::Hover
                } else {
                    WidgetState::Normal
                };
            }
        }
    }

    fn fill_paths(&self, result: &mut DispatchResult, target: Option<WidgetId>) {
        let Some(target) = target else {
            return;
        };
        if !self.arena.contains(target) {
            return;
        }
        result.target = Some(target);
        let mut chain = Vec::new();
        let mut current = Some(target);
        let mut guard = 0;
        while let Some(id) = current {
            chain.push(id);
            current = self.arena.get(id).and_then(|widget| widget.parent);
            guard += 1;
            if guard > 4096 {
                break;
            }
        }
        result.capture_path = chain.iter().rev().copied().collect();
        result.bubble_path = chain;
    }

    pub(crate) fn prune_state(&mut self) {
        let valid = |arena: &WidgetArena, id: Option<WidgetId>| {
            id.filter(|widget_id| arena.contains(*widget_id))
        };
        self.hovered = valid(&self.arena, self.hovered);
        self.pressed = valid(&self.arena, self.pressed);
        self.captured = valid(&self.arena, self.captured);
        self.focus = valid(&self.arena, self.focus);
        if let Some(drag) = &self.drag {
            if !self.arena.contains(drag.window) {
                self.drag = None;
            }
        }
    }
}

type ResolutionSections = HashMap<usize, [Option<crate::layout::PropertyBag>; 3]>;

fn resolution_sections(doc: &LayoutDoc) -> (ResolutionSections, HashSet<usize>) {
    let by_name: HashMap<_, _> = doc
        .sections
        .iter()
        .enumerate()
        .rev()
        .map(|(index, def)| (def.name.to_ascii_lowercase(), index))
        .collect();
    let mut variants = ResolutionSections::new();
    let mut variant_sections = HashSet::new();
    for (index, def) in doc.sections.iter().enumerate() {
        if def.type_declared || def.parent.is_some() {
            continue;
        }
        let Some((base, suffix)) = def.name.rsplit_once('_') else {
            continue;
        };
        let slot = match suffix {
            "01" => 0,
            "02" => 1,
            "03" => 2,
            _ => continue,
        };
        let Some(&base_index) = by_name.get(&base.to_ascii_lowercase()) else {
            continue;
        };
        if doc.sections[base_index].get_bool("AutoAglin") == Some(true) {
            variants.entry(base_index).or_default()[slot] = Some(def.props().clone());
            variant_sections.insert(index);
        }
    }
    (variants, variant_sections)
}

/// Iterator con trực tiếp (xuôi hoặc ngược z-order).
pub struct Children<'a> {
    arena: &'a WidgetArena,
    next: Option<WidgetId>,
    reverse: bool,
}

impl<'a> Iterator for Children<'a> {
    type Item = &'a Widget;

    fn next(&mut self) -> Option<Self::Item> {
        let id = self.next?;
        let widget = self.arena.get(id)?;
        self.next = if self.reverse {
            widget.prev_sibling
        } else {
            widget.next_sibling
        };
        Some(widget)
    }
}

fn local_rect(def: &WidgetDef) -> RectI {
    let pos = def.get_csv("Pos");
    let size = def.get_csv("Size");
    let left = def
        .get_i32("Left")
        .or_else(|| pos.as_ref().and_then(|v| v.first().copied()))
        .unwrap_or(0);
    let top = def
        .get_i32("Top")
        .or_else(|| pos.as_ref().and_then(|v| v.get(1).copied()))
        .unwrap_or(0);
    let width = def
        .get_i32("Width")
        .or_else(|| size.as_ref().and_then(|v| v.first().copied()))
        .unwrap_or(0);
    // Dữ liệu thật có khoá gõ sai `Heigh` (31 lần) — chấp nhận làm phương án dự phòng.
    let height = def
        .get_i32("Height")
        .or_else(|| def.get_i32("Heigh"))
        .or_else(|| size.as_ref().and_then(|v| v.get(1).copied()))
        .unwrap_or(0);
    RectI::new(left, top, width, height)
}

fn csv_any(def: &WidgetDef, key: &str) -> bool {
    def.get_csv(key)
        .map(|values| values.iter().any(|value| *value != 0))
        .unwrap_or(false)
}

fn flags_for(def: &WidgetDef) -> WidgetFlags {
    let mut flags = WidgetFlags::empty();
    flags.set(WidgetFlags::HIDDEN, def.get_bool("Hide").unwrap_or(false));
    flags.set(
        WidgetFlags::DISABLED,
        def.get_bool("Disable").unwrap_or(false),
    );
    flags.set(
        WidgetFlags::DUMMY,
        def.get_bool("DummyWnd").unwrap_or(false),
    );
    flags.set(
        WidgetFlags::VIRTUAL,
        def.get_bool("Virtual").unwrap_or(false),
    );
    flags.set(
        WidgetFlags::PENETRABLE,
        def.get_bool("Penetrable").unwrap_or(false),
    );
    flags.set(
        WidgetFlags::MOVEABLE,
        def.get_bool("Moveable").unwrap_or(false),
    );
    flags.set(WidgetFlags::FOLLOW_MOVE, csv_any(def, "FollowMove"));
    flags.set(WidgetFlags::FOLLOW_SIZE, csv_any(def, "FollowSize"));
    flags.set(
        WidgetFlags::IGNORE_CLICK,
        def.get_bool("IgnoreClick").unwrap_or(false),
    );
    flags.set(
        WidgetFlags::CLICK_EMPTY,
        def.get_bool("EnableClickEmpty").unwrap_or(false),
    );
    flags.set(WidgetFlags::CLIPS_CHILDREN, class_clips(&def.class));
    // Một nguồn sự thật duy nhất: `widgets::registry` (không copy bảng phân loại
    // sang module này — Task-10-12 B7a).
    flags.set(
        WidgetFlags::INTERACTIVE,
        crate::widgets::registry::is_interactive_class(&def.class),
    );
    flags.set(WidgetFlags::DATA_SECTION, is_data_section(def));
    flags
}

fn is_data_section(def: &WidgetDef) -> bool {
    if def.type_declared {
        return false;
    }
    if def.name.as_ref().eq_ignore_ascii_case("Main") {
        return false;
    }
    if def.props().contains("._Parent") {
        return false;
    }
    if def.props().contains("Image")
        || def.props().contains("LayOut_Type")
        || def.props().contains("LayOut_Dock")
        || def.props().contains("LayOut")
        || def.props().contains("Width")
        || def.props().contains("Height")
        || def.props().contains("$Text")
        || def.props().contains("$PrefixText")
        || def.props().contains("Text")
        || def.props().contains("Virtual")
        || def.props().contains("Moveable")
    {
        return false;
    }
    true
}

fn class_clips(class: &WndClass) -> bool {
    matches!(
        class,
        WndClass::WndScrollPanel
            | WndClass::WndRichText
            | WndClass::WndList
            | WndClass::WndList2
            | WndClass::WndList3
            | WndClass::WndTreeList
            | WndClass::WndScrollTreeList
            | WndClass::WndPage
            | WndClass::WndPageSet
            | WndClass::WndButtonList
            | WndClass::WndStackList
            | WndClass::WndListTong
            | WndClass::WndMessageListBox
    )
}

fn link_child(arena: &mut WidgetArena, parent: WidgetId, child: WidgetId) {
    let last = arena.get(parent).and_then(|widget| widget.last_child);
    match last {
        Some(last_id) => {
            if let Some(widget) = arena.get_mut(last_id) {
                widget.next_sibling = Some(child);
            }
            if let Some(widget) = arena.get_mut(child) {
                widget.prev_sibling = Some(last_id);
            }
            if let Some(widget) = arena.get_mut(parent) {
                widget.last_child = Some(child);
            }
        }
        None => {
            if let Some(widget) = arena.get_mut(parent) {
                widget.first_child = Some(child);
                widget.last_child = Some(child);
            }
        }
    }
    if let Some(widget) = arena.get_mut(child) {
        widget.parent = Some(parent);
    }
}
