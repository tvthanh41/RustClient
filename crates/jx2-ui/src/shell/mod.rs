//! `DawnUiShell` — "scene" của UI: giữ các màn hình đang mở, định tuyến sự kiện tới
//! đúng màn hình/control, gộp draw list nhiều tầng và xử lý `UiAction`.
//!
//! ## Kiến trúc
//! ```text
//!  UiEvent ──► DawnUiShell::handle
//!                 ├── chọn đích: đang kéo > đang giữ chuột > hit-test (trên → dưới,
//!                 │              dừng ở mốc modal gần nhất) > màn hình trên cùng
//!                 ├── bring-to-front (MouseDown trái trên màn hình non-modal bên dưới)
//!                 └── màn hình đích:
//!                       ├── UiTree::dispatch     (capture/bubble + kéo cửa sổ Moveable)
//!                       ├── ScrollInteraction    (kéo thumb / wheel)
//!                       ├── EditInteraction      (focus, gõ, caret)
//!                       └── ButtonInteraction    (hover/press/click → UiAction)
//!  UiAction  ──► shell: OpenScreen → mở (non-modal), PlaySound → SfxSink,
//!                       RunScript → hàng đợi cho FEAT-18, PageChanged → log
//! ```
//!
//! ## Một nguồn sự thật
//! `screens: Vec<OpenScreen>` là **nguồn duy nhất** về thứ tự + định danh màn hình.
//! Không còn `ScreenStack` song song: mọi lỗi "đóng nhầm màn hình" trước đây đến từ
//! việc hai cấu trúc lưu cùng một sự thật rồi lệch nhau, và từ việc so sánh màn hình
//! bằng `WidgetId` (chỉ duy nhất trong một cây — gốc của mọi layout đều là
//! `WidgetId(0,0)`). Màn hình được so sánh bằng [`ScreenId`].
//!
//! Trạng thái tương tác (`buttons`/`edits`/`scrolls`) nằm **trong từng `OpenScreen`**
//! vì chúng giữ `WidgetId`, mà `WidgetId` chỉ có nghĩa trong đúng một cây.
//!
//! ## SmartEsc
//! `Esc` theo thứ tự: nhường ô nhập đang focus → huỷ kéo/capture (không đóng) → đóng
//! **một** màn hình trên cùng nếu `closable`.

pub mod cursor;
pub mod loader;
pub mod modal;

use std::collections::VecDeque;

use crate::error::UiError;
use crate::event::{MouseButton, UiAction, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::interaction::ButtonInteraction;
use crate::layout::LayoutDoc;
use crate::render::draw_list::{
    append_edit_overlay, append_matrix_cells, append_scroll_thumb, append_tooltip,
    build_draw_list_at, DrawList,
};
use crate::render::SpriteDimensions;
use crate::tree::{UiTree, WidgetId};
use crate::widgets::clipboard::ClipboardSink;
use crate::widgets::edit::{EditInteraction, FixedMetrics, TextMetrics};
use crate::widgets::scroll::{thumb_button, ScrollInteraction};
use crate::widgets::tooltip::{measure_tooltip_size, place_tooltip, tip_text, TooltipManager};
use cursor::CursorKind;
use loader::LayoutLoader;
use modal::ScreenId;

/// Bề rộng ký tự mặc định khi shell **không** có bộ font (chạy headless/test).
///
/// Production nên dùng [`DawnUiShell::draw_list_with`] / [`DawnUiShell::handle_with`]
/// với [`crate::render::FontMetrics`] để caret/tooltip đo bằng font ASF thật.
pub const DEFAULT_CHAR_WIDTH: i32 = 7;

/// Stacking layer for an open screen in [`DawnUiShell`].
///
/// `Hud` screens are strictly partitioned at the front prefix of `screens`,
/// always below all `Normal` and `Modal` screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenLayer {
    /// Persistent world HUD layer, strictly below all `Normal` and `Modal` screens.
    Hud,
    /// Standard interactive window layer.
    #[default]
    Normal,
    /// Modal barrier layer blocking input to all screens below it.
    Modal,
}

/// Một màn hình đã dựng cây, kèm **trạng thái tương tác riêng của nó**.
///
/// `WidgetId` chỉ duy nhất trong một cây, nên hover/press/capture/focus/kéo **phải**
/// sống cùng màn hình: để chung ở shell sẽ lẫn `WidgetId` của hai màn hình khác nhau.
#[derive(Debug)]
pub struct OpenScreen {
    /// Định danh màn hình (duy nhất trong shell).
    pub id: ScreenId,
    /// Widget gốc của cây.
    pub root: WidgetId,
    /// Hash layout (`0` nếu dựng tay).
    pub hash: u32,
    /// Cây widget.
    pub tree: UiTree,
    /// Stacking layer; invariant: `modal == (layer == ScreenLayer::Modal)`.
    pub layer: ScreenLayer,
    /// Đang là modal (chặn input của mọi màn hình bên dưới).
    pub modal: bool,
    /// Cho phép `Esc` đóng.
    pub closable: bool,
    /// Máy trạng thái nút của **màn hình này**.
    pub(crate) buttons: ButtonInteraction,
    /// Máy trạng thái ô nhập của **màn hình này**.
    pub(crate) edits: EditInteraction,
    /// Bindings cuộn của **màn hình này**.
    pub(crate) scrolls: ScrollInteraction,
    /// Caret có hiện ở lượt `tick` trước (để phát hiện đảo pha).
    caret_visible: bool,
}

impl OpenScreen {
    /// Bindings cuộn của màn hình này.
    pub fn scrolls(&self) -> &ScrollInteraction {
        &self.scrolls
    }

    /// Máy trạng thái nút của màn hình này.
    pub fn buttons(&self) -> &ButtonInteraction {
        &self.buttons
    }

    /// Máy trạng thái ô nhập của màn hình này.
    pub fn edits(&self) -> &EditInteraction {
        &self.edits
    }

    /// Returns the unmasked text value of an edit widget in this screen.
    pub fn edit_value(&self, id: WidgetId) -> String {
        self.edits.value(&self.tree, id)
    }

    /// Clears stored, active, and displayed text for an edit widget in this screen.
    pub fn clear_edit(&mut self, id: WidgetId) {
        self.edits.clear_widget(&mut self.tree, id);
    }

    /// Focuses an edit widget in this screen.
    pub fn focus_edit(&mut self, id: WidgetId, now_ms: u32) -> bool {
        self.edits.focus(&mut self.tree, id, now_ms)
    }

    /// Blurs the currently focused edit widget in this screen, if any.
    pub fn blur_edit(&mut self) -> Option<UiAction> {
        self.edits.blur(&mut self.tree)
    }

    /// Sets the text of an edit widget in this screen.
    pub fn set_edit_text(&mut self, id: WidgetId, text: &str) {
        self.edits.set_text(&mut self.tree, id, text);
    }

    /// Synchronizes a button's `CHECKED` flag with `ButtonInteraction`.
    pub fn set_button_checked(&mut self, id: WidgetId, checked: bool) {
        self.buttons.set_checked(&mut self.tree, id, checked);
    }

    /// Sets a scrollbar's position and repositions its `<bar>_Btn` thumb on the CPU.
    pub fn set_scroll_pos(
        &mut self,
        bar: WidgetId,
        pos: i32,
        dimensions: Option<&mut dyn SpriteDimensions>,
    ) {
        if let Some(model) = self.scrolls.model_mut(bar) {
            model.set_pos(pos);
        }
        self.scrolls.sync_tree(&mut self.tree, dimensions);
    }

    /// Updates a scrollbar's range, page size, and position, then repositions `<bar>_Btn`.
    pub fn set_scroll_range(
        &mut self,
        bar: WidgetId,
        min: i32,
        max: i32,
        page: i32,
        pos: i32,
        dimensions: Option<&mut dyn SpriteDimensions>,
    ) {
        self.scrolls
            .set_range(&mut self.tree, bar, (min, max), page, pos, dimensions);
    }
}

/// Kết quả xử lý sự kiện của shell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShellResult {
    /// Hành động phát ra (đã định tuyến một phần).
    pub actions: Vec<UiAction>,
    /// Cần vẽ lại.
    pub redraw: bool,
    /// Màn hình đã mở (để tầng trên nạp/giải phóng tài nguyên).
    pub opened: Option<u32>,
    /// Màn hình đã đóng.
    pub closed: Option<u32>,
    /// Lệnh script cần chạy (chuyển cho FEAT-18).
    pub scripts: Vec<String>,
    /// `true` if the UI consumed the input event (should not fall through to the game world).
    pub consumed: bool,
}

/// Kết quả một lần `Esc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EscOutcome {
    /// Không làm gì (ô nhập đang focus, hoặc không còn màn hình đóng được).
    Ignored,
    /// Đã huỷ kéo/capture — **không** đóng màn hình.
    CancelledInteraction,
    /// Đã đóng màn hình có hash này.
    Closed(u32),
}

/// "Scene" UI.
pub struct DawnUiShell {
    loader: LayoutLoader,
    /// Nguồn sự thật duy nhất: thứ tự dưới → trên.
    screens: Vec<OpenScreen>,
    next_screen_id: u64,
    tooltips: TooltipManager<(ScreenId, WidgetId)>,
    tooltip_visible: bool,
    clipboard: Box<dyn ClipboardSink>,
    sfx: Box<dyn crate::audio::SfxSink>,
    scripts: VecDeque<String>,
    viewport: (i32, i32),
    cursor: CursorKind,
    /// Vị trí con trỏ gần nhất; `None` khi chưa có sự kiện chuột hoặc đã `FocusLost`.
    last_cursor: Option<PointI>,
    /// Nguồn kích thước `.spr` để điền `Width=0`/`Height=0` **trên CPU** (B1).
    sprite_dimensions: Option<Box<dyn SpriteDimensions>>,
    last_now_ms: u32,
    frames: u64,
    /// Monotonic revision bumped on screen open/close/reload or layout mutation.
    tree_revision: u64,
}

impl std::fmt::Debug for DawnUiShell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DawnUiShell")
            .field("screens", &self.screens.len())
            .field("viewport", &self.viewport)
            .finish()
    }
}

impl DawnUiShell {
    /// Tạo shell với bộ nạp layout và kích thước khung nhìn.
    pub fn new(
        loader: LayoutLoader,
        viewport: (i32, i32),
        clipboard: Box<dyn ClipboardSink>,
    ) -> Self {
        Self {
            loader,
            screens: Vec::new(),
            next_screen_id: 0,
            tooltips: TooltipManager::default(),
            tooltip_visible: false,
            clipboard,
            sfx: Box::new(crate::audio::NoopSfx),
            scripts: VecDeque::new(),
            viewport,
            cursor: CursorKind::Arrow,
            last_cursor: None,
            sprite_dimensions: None,
            last_now_ms: 0,
            frames: 0,
            tree_revision: 0,
        }
    }

    /// Attach a UI sound-effect sink for button hover/click events.
    pub fn set_sfx_sink(&mut self, sink: Box<dyn crate::audio::SfxSink>) {
        self.sfx = sink;
    }

    /// Gắn nguồn tra kích thước canvas `.spr` (khớp `GetImageParam` của bản gốc).
    ///
    /// Bắt buộc gọi **trước** khi mở màn hình để nút `Width=0`/`Height=0` có vùng
    /// bấm thật (Task-10-12 B1). Gọi sau cũng được: các màn hình đang mở sẽ được
    /// điền kích thước lại.
    pub fn set_sprite_dimensions(&mut self, dimensions: Box<dyn SpriteDimensions>) {
        self.sprite_dimensions = Some(dimensions);
        self.refresh_natural_sizes();
    }

    /// Điền lại kích thước tự nhiên cho mọi màn hình đang mở (idempotent).
    fn refresh_natural_sizes(&mut self) {
        if self.sprite_dimensions.is_none() {
            return;
        }
        let viewport = self.viewport;
        let mut relayout = Vec::new();
        if let Some(dimensions) = self.sprite_dimensions.as_mut() {
            for (index, screen) in self.screens.iter_mut().enumerate() {
                if screen.tree.resolve_natural_sizes(dimensions.as_mut()) > 0 {
                    relayout.push(index);
                }
            }
        }
        let had_relayout = !relayout.is_empty();
        for index in relayout {
            self.screens[index]
                .tree
                .apply_layout(crate::layout::engine::LayoutViewport::new(
                    viewport.0, viewport.1,
                ));
        }
        // Bố cục/kích thước đổi ⇒ dựng lại mô hình cuộn và đặt lại con chạy
        // (Task-10-14 S5: `set_sprite_dimensions` gọi sau `open` vẫn đúng).
        for index in 0..self.screens.len() {
            self.sync_screen_scrolls(index, true);
        }
        if had_relayout {
            self.tree_revision += 1;
        }
    }

    /// Updates a scrollbar's range, page size, and position on `screen_id` using
    /// the shell's configured [`SpriteDimensions`].
    pub fn set_scroll_range(
        &mut self,
        screen_id: ScreenId,
        bar: WidgetId,
        min: i32,
        max: i32,
        page: i32,
        pos: i32,
    ) -> bool {
        let dimensions = self
            .sprite_dimensions
            .as_mut()
            .map(|dims| dims.as_mut() as &mut dyn SpriteDimensions);
        let Some(screen) = self.screens.iter_mut().find(|s| s.id == screen_id) else {
            return false;
        };
        screen.set_scroll_range(bar, min, max, page, pos, dimensions);
        self.tree_revision += 1;
        true
    }

    /// Dựng lại (tuỳ chọn) và đồng bộ mô hình cuộn + `<bar>_Btn` của màn hình `index`.
    ///
    /// `// BẤT BIẾN CPU == GPU: chỉ nơi này được đổi vị trí/cờ của nút con chạy.`
    fn sync_screen_scrolls(&mut self, index: usize, rebind: bool) {
        // Tách borrow: `sprite_dimensions` và `screens` là hai field khác nhau, còn
        // `scrolls`/`tree` là hai field của cùng một `OpenScreen`.
        let dimensions = self
            .sprite_dimensions
            .as_mut()
            .map(|dims| dims.as_mut() as &mut dyn SpriteDimensions);
        let Some(screen) = self.screens.get_mut(index) else {
            return;
        };
        let OpenScreen { scrolls, tree, .. } = screen;
        if rebind {
            scrolls.rebind(tree);
        }
        scrolls.sync_tree(tree, dimensions);
    }

    /// Bộ nạp layout.
    pub fn loader(&self) -> &LayoutLoader {
        &self.loader
    }

    pub fn loader_mut(&mut self) -> &mut LayoutLoader {
        &mut self.loader
    }

    /// Các màn hình đang mở (dưới → trên).
    pub fn screens(&self) -> &[OpenScreen] {
        &self.screens
    }

    /// Truy cập có thể sửa vào các màn hình đang mở.
    pub fn screens_mut(&mut self) -> &mut [OpenScreen] {
        &mut self.screens
    }

    /// Đổi vị trí toạ độ cửa sổ theo hash màn hình.
    pub fn set_screen_position(&mut self, hash: u32, pos: PointI) -> bool {
        let Some(screen) = self.screens.iter_mut().find(|s| s.hash == hash) else {
            return false;
        };
        let Some(root) = screen.tree.root() else {
            return false;
        };
        let mut rect = screen
            .tree
            .widget(root)
            .map(|w| w.local)
            .unwrap_or_default();
        rect.x = pos.x;
        rect.y = pos.y;
        screen.tree.set_local_rect(root, rect);
        screen.tree.reflow();
        self.tree_revision += 1;
        true
    }

    /// Con trỏ hiện tại.
    pub fn cursor(&self) -> CursorKind {
        self.cursor
    }

    /// Số frame đã xử lý (`handle` + `tick`).
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Monotonic revision bumped whenever screens open, close, reload, or mutate layout.
    pub fn tree_revision(&self) -> u64 {
        self.tree_revision
    }

    /// Thời điểm của lượt xử lý gần nhất.
    pub fn last_now_ms(&self) -> u32 {
        self.last_now_ms
    }

    /// Kích thước khung nhìn.
    pub fn viewport(&self) -> (i32, i32) {
        self.viewport
    }

    /// Có modal nào đang mở.
    pub fn has_modal(&self) -> bool {
        self.screens.iter().any(|screen| screen.modal)
    }

    /// Returns `true` if any open screen currently has a focused edit control.
    pub fn has_focused_edit(&self) -> bool {
        self.screens
            .iter()
            .any(|screen| screen.edits.focused().is_some())
    }

    /// Returns `true` if any open screen currently has an active IME preedit composition.
    pub fn has_active_ime_preedit(&self) -> bool {
        self.screens
            .iter()
            .any(|screen| screen.edits.has_active_preedit())
    }

    /// Returns `true` if a modal is open or a top-to-bottom hit test hits a widget on an open screen.
    pub fn is_input_consumed_at(&self, point: PointI) -> bool {
        self.has_modal() || self.screen_at(point).is_some()
    }

    /// Màn hình `id` có được nhận input không.
    ///
    /// Mốc chặn là **modal trên cùng**: mọi màn hình bên dưới nó bị chặn hoàn toàn.
    pub fn accepts_input(&self, id: ScreenId) -> bool {
        let Some(index) = self.screen_index(id) else {
            return false;
        };
        index >= self.input_floor()
    }

    /// Đổi kích thước khung nhìn (layout lại mọi màn hình).
    pub fn resize(&mut self, viewport: (i32, i32)) {
        self.viewport = viewport;
        let layout_viewport = crate::layout::engine::LayoutViewport::new(viewport.0, viewport.1);
        for screen in &mut self.screens {
            screen.tree.select_resolution_variants(layout_viewport);
            if let Some(dimensions) = self.sprite_dimensions.as_deref_mut() {
                screen.tree.resolve_natural_sizes(dimensions);
            }
            if let Some(root) = screen.tree.root() {
                if let Some(widget) = screen.tree.widget(root) {
                    let rect = widget.local;
                    let natural_width = widget.props.get_i32("Width").filter(|&size| size > 0);
                    let natural_height = widget
                        .props
                        .get_i32("Height")
                        .or_else(|| widget.props.get_i32("Heigh"))
                        .filter(|&size| size > 0);
                    let auto_align = widget.props.get_bool("AutoAglin").unwrap_or(false);
                    let width = natural_width.unwrap_or(rect.width).min(viewport.0).max(1);
                    let height = natural_height.unwrap_or(rect.height).min(viewport.1).max(1);
                    // Auto-aligned roots are re-anchored from authored props in apply_layout (evidence §1.3).
                    let (x, y) = if auto_align {
                        (rect.x, rect.y)
                    } else {
                        (
                            rect.x.clamp(0, (viewport.0 - width).max(0)),
                            rect.y.clamp(0, (viewport.1 - height).max(0)),
                        )
                    };
                    screen
                        .tree
                        .set_local_rect(root, crate::geometry::RectI::new(x, y, width, height));
                }
                screen.tree.apply_layout(layout_viewport);
            }
        }
        // Bố cục đổi ⇒ `ScrollAxis`/`SlideEnd` mặc định và toạ độ `<bar>_Btn` phải khớp
        // lại; giữ nguyên `pos` đang cuộn.
        for index in 0..self.screens.len() {
            self.sync_screen_scrolls(index, true);
        }
        self.tree_revision += 1;
    }

    /// Mở màn hình theo hash (non-modal). Trả `false` nếu không tìm thấy layout.
    pub fn open(&mut self, hash: u32) -> bool {
        self.open_full(hash, false, true)
    }

    /// Mở màn hình modal.
    pub fn open_modal(&mut self, hash: u32) -> bool {
        self.open_full(hash, true, true)
    }

    /// Opens a screen in the requested [`ScreenLayer`] without duplicating its hash.
    ///
    /// Z-Order Partitioning Invariant:
    /// - `ScreenLayer::Hud` screens stay strictly in the front prefix before the first
    ///   non-`Hud` screen.
    /// - `ScreenLayer::Normal` and `ScreenLayer::Modal` preserve Z-Order Invariants 2 & 3.
    pub fn open_in_layer(
        &mut self,
        hash: u32,
        layer: ScreenLayer,
        closable: bool,
    ) -> Result<(), UiError> {
        let doc = self
            .loader
            .by_hash(hash)
            .cloned()
            .ok_or(UiError::EntryNotFound { hash })?;
        if let Some(index) = self.screens.iter().position(|screen| screen.hash == hash) {
            let current_layer = self.screens[index].layer;
            match layer {
                ScreenLayer::Modal => {
                    self.screens[index].layer = ScreenLayer::Modal;
                    self.screens[index].modal = true;
                    self.screens[index].closable = closable;
                    let screen = self.screens.remove(index);
                    self.screens.push(screen);
                }
                ScreenLayer::Normal => {
                    // Never downgrade an already-open Modal via Normal re-open (Z-Order Invariant 3).
                    if current_layer == ScreenLayer::Hud {
                        self.screens[index].layer = ScreenLayer::Normal;
                        self.screens[index].modal = false;
                        self.screens[index].closable = closable;
                        let screen = self.screens.remove(index);
                        self.screens.push(screen);
                    } else {
                        if current_layer == ScreenLayer::Normal {
                            self.screens[index].closable = closable;
                        }
                        let floor = self.input_floor();
                        if index < floor {
                            let screen = self.screens.remove(index);
                            self.screens.push(screen);
                        } else {
                            self.move_to_top(index);
                        }
                    }
                }
                ScreenLayer::Hud => {
                    self.screens[index].layer = ScreenLayer::Hud;
                    self.screens[index].modal = false;
                    self.screens[index].closable = closable;
                    if current_layer == ScreenLayer::Hud {
                        self.move_to_top(index);
                    } else {
                        let screen = self.screens.remove(index);
                        let insert_at = self.first_non_hud_index();
                        self.screens.insert(insert_at, screen);
                    }
                }
            }
            self.refresh_cursor();
            return Ok(());
        }
        self.push_doc(&doc, layer, closable)?;
        self.refresh_cursor();
        Ok(())
    }

    /// Opens a screen with modal/closable flags by delegating to [`Self::open_in_layer`].
    pub fn open_full(&mut self, hash: u32, modal: bool, closable: bool) -> bool {
        let layer = if modal {
            ScreenLayer::Modal
        } else {
            ScreenLayer::Normal
        };
        self.open_in_layer(hash, layer, closable).is_ok()
    }

    /// Rebuilds an already-open screen in place from the current layout in [`Self::loader`],
    /// preserving its `ScreenId`, z-order, modal/closable flags, and window position.
    pub fn reload_open_screen(&mut self, hash: u32) -> bool {
        let Some(index) = self.screens.iter().position(|s| s.hash == hash) else {
            return false;
        };
        let Some(doc) = self.loader.by_hash(hash).cloned() else {
            return false;
        };
        let prev_pos = self.screens[index]
            .tree
            .widget(self.screens[index].root)
            .map(|w| PointI::new(w.local.x, w.local.y));
        let Some((mut tree, root)) = self.build_tree_from_doc(&doc) else {
            return false;
        };
        if let Some(pos) = prev_pos {
            if let Some(w) = tree.widget(root) {
                if w.local.x != pos.x || w.local.y != pos.y {
                    let rect =
                        crate::geometry::RectI::new(pos.x, pos.y, w.local.width, w.local.height);
                    tree.set_local_rect(root, rect);
                }
            }
        }
        let mut scrolls = ScrollInteraction::new();
        scrolls.rebind(&tree);
        let screen = &mut self.screens[index];
        screen.tree = tree;
        screen.root = root;
        screen.buttons = ButtonInteraction::new();
        screen.edits = EditInteraction::new();
        screen.scrolls = scrolls;
        screen.caret_visible = false;
        self.sync_screen_scrolls(index, false);
        self.tree_revision += 1;
        self.refresh_cursor();
        true
    }

    fn build_tree_from_doc(&mut self, doc: &LayoutDoc) -> Option<(UiTree, WidgetId)> {
        let mut tree =
            UiTree::from_layout_with_resolution_overrides(doc, self.loader.exact_width_overrides);
        let viewport = crate::layout::engine::LayoutViewport::new(self.viewport.0, self.viewport.1);
        tree.select_resolution_variants(viewport);
        if let Some(dimensions) = self.sprite_dimensions.as_mut() {
            tree.resolve_natural_sizes(dimensions.as_mut());
        }
        let root = tree.root()?;
        let natural = tree
            .widget(root)
            .map(|widget| widget.local)
            .unwrap_or(crate::geometry::RectI::new(10, 10, 320, 240));
        let width = natural.width.clamp(1, self.viewport.0.max(1));
        let height = natural.height.clamp(1, self.viewport.1.max(1));
        tree.set_local_rect(
            root,
            crate::geometry::RectI::new(natural.x, natural.y, width, height),
        );
        tree.apply_layout(viewport);
        Some((tree, root))
    }

    fn push_doc(
        &mut self,
        doc: &LayoutDoc,
        layer: ScreenLayer,
        closable: bool,
    ) -> Result<(), UiError> {
        let Some((tree, root)) = self.build_tree_from_doc(doc) else {
            return Err(UiError::EmptyLayout { hash: doc.hash });
        };

        // Tự gắn các thanh cuộn tìm thấy trong màn hình (tường minh + tổ hợp).
        let mut scrolls = ScrollInteraction::new();
        scrolls.rebind(&tree);

        let id = ScreenId(self.next_screen_id);
        self.next_screen_id += 1;
        let open = OpenScreen {
            id,
            root,
            hash: doc.hash,
            tree,
            layer,
            modal: layer == ScreenLayer::Modal,
            closable,
            buttons: ButtonInteraction::new(),
            edits: EditInteraction::new(),
            scrolls,
            caret_visible: false,
        };
        let index = match layer {
            ScreenLayer::Hud => {
                let insert_at = self.first_non_hud_index();
                self.screens.insert(insert_at, open);
                insert_at
            }
            ScreenLayer::Normal | ScreenLayer::Modal => {
                self.screens.push(open);
                self.screens.len() - 1
            }
        };
        // Đặt `<bar>_Btn` vào rãnh ngay trên CPU (không chờ tới lần vẽ đầu).
        self.sync_screen_scrolls(index, false);
        self.tree_revision += 1;
        Ok(())
    }

    /// Đóng màn hình trên cùng (bất kể `closable` — dùng cho nút Close).
    pub fn close_top(&mut self) -> Option<u32> {
        let closed = self.screens.pop().map(|screen| screen.hash);
        if closed.is_some() {
            // Tooltip trỏ vào widget của màn hình vừa đóng ⇒ bỏ ngay.
            self.tooltips.hide();
            self.tooltip_visible = false;
            self.tree_revision += 1;
            self.refresh_cursor();
        }
        closed
    }

    /// Đóng màn hình theo định danh.
    pub fn close(&mut self, id: ScreenId) -> Option<u32> {
        let index = self.screen_index(id)?;
        self.tooltips.hide();
        self.tooltip_visible = false;
        let closed = self.screens.remove(index).hash;
        self.tree_revision += 1;
        self.refresh_cursor();
        Some(closed)
    }

    /// `SmartEsc` của shell: `Esc` chỉ đóng **một** màn hình, và không đóng khi ô nhập
    /// đang focus hoặc đang kéo/capture.
    pub fn smart_esc(&mut self) -> Option<u32> {
        let outcome = self.escape();
        self.refresh_cursor();
        match outcome {
            EscOutcome::Closed(hash) => Some(hash),
            _ => None,
        }
    }

    /// Xử lý một sự kiện; trả kết quả + hành động phát ra.
    ///
    /// Dùng thước đo mặc định ([`FixedMetrics`]) — xem [`Self::handle_with`].
    pub fn handle(&mut self, event: &UiEvent, now_ms: u32) -> ShellResult {
        self.handle_with(
            event,
            now_ms,
            &FixedMetrics {
                per_char: DEFAULT_CHAR_WIDTH,
            },
        )
    }

    /// Như [`Self::handle`] nhưng đo chữ bằng `metrics` (production: `FontMetrics`).
    pub fn handle_with(
        &mut self,
        event: &UiEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        self.frames += 1;
        self.last_now_ms = now_ms;
        let mut result = ShellResult::default();
        if self.screens.is_empty() {
            return result;
        }
        if self.has_modal() && !matches!(event, UiEvent::FocusLost) {
            result.consumed = true;
        }

        let point = event_point(event);
        if let Some(point) = point {
            self.last_cursor = Some(point);
        }
        // Màn hình vừa đổi vị trí cuộn (nếu có) ⇒ đồng bộ lại `<bar>_Btn` trên CPU sau
        // khi nhả borrow của `screen`.
        let mut scroll_sync: Option<usize> = None;
        // `Esc` phải nhường ô nhập: nếu đang có focus thì **không** đóng màn hình ở
        // cùng một lần bấm (trước đây vừa blur vừa đóng — bug #9).
        let had_edit_focus = self
            .screens
            .iter()
            .any(|screen| screen.edits.focused().is_some());

        if matches!(event, UiEvent::FocusLost) {
            // Rời cửa sổ: không còn vị trí con trỏ hợp lệ.
            self.last_cursor = None;
            for screen in &mut self.screens {
                // `dispatch` dọn capture/kéo/hover, `buttons.handle` dọn máy trạng thái
                // nút, `scrolls.cancel_drag` nhả thumb đang kéo, `edits.blur` commit chữ.
                screen.tree.dispatch(event);
                screen
                    .buttons
                    .handle(&mut screen.tree, event, now_ms, &mut *self.sfx);
                screen.scrolls.cancel_drag();
                if let Some(action) = screen.edits.blur(&mut screen.tree) {
                    result.actions.push(action);
                }
                screen.caret_visible = false;
            }
            self.tooltips.hide();
            self.tooltip_visible = false;
            self.cursor = CursorKind::Arrow;
            result.redraw = true;
        } else if let Some(target) = self.route(event, point) {
            let index = if matches!(
                event,
                UiEvent::MouseDown {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                self.move_to_top(target)
            } else {
                target
            };

            // Nhấn sang màn hình khác ⇒ commit ô nhập của màn hình cũ.
            if matches!(event, UiEvent::MouseDown { .. }) {
                for (other, screen) in self.screens.iter_mut().enumerate() {
                    if other == index || screen.edits.focused().is_none() {
                        continue;
                    }
                    if let Some(action) = screen.edits.blur(&mut screen.tree) {
                        result.actions.push(action);
                    }
                    result.redraw = true;
                }
            }

            let screen = &mut self.screens[index];
            let had_pointer_capture = screen.tree.is_dragging()
                || screen.scrolls.is_dragging()
                || screen.tree.captured().is_some()
                || screen.buttons.pressed().is_some();

            // 1. Cây: capture/bubble + kéo cửa sổ `Moveable=1`.
            let dispatched = screen.tree.dispatch(event);
            if dispatched.target.is_some() || screen.tree.is_dragging() {
                result.redraw = true;
            }
            if dispatched.consumed
                || point.is_some_and(|pos| screen.tree.hit_test(pos).is_some())
                || (had_pointer_capture
                    && matches!(
                        event,
                        UiEvent::MouseMove { .. } | UiEvent::MouseUp { .. } | UiEvent::Wheel { .. }
                    ))
            {
                result.consumed = true;
            }

            // 2. Cuộn trước để widget khác không nuốt sự kiện của thumb.
            if let Some(point) = point {
                let scroll = screen.scrolls.handle(&screen.tree, event, point);
                result.redraw |= scroll.changed;
                if scroll.changed {
                    result.consumed = true;
                    scroll_sync = Some(index);
                }
            }

            // 3. Ô nhập (focus/gõ/commit).
            let edit = screen.edits.handle(
                &mut screen.tree,
                event,
                now_ms,
                metrics,
                self.clipboard.as_mut(),
            );
            let edit_acted = !edit.actions.is_empty();
            result.redraw |= edit.changed;
            result.actions.extend(edit.actions);
            if matches!(
                event,
                UiEvent::Key { .. } | UiEvent::TextInput(_) | UiEvent::ImePreedit { .. }
            ) && (had_edit_focus
                || edit.changed
                || edit_acted
                || screen.edits.focused().is_some())
            {
                result.consumed = true;
            }

            // 4. Nút.
            //
            // B7b: khi ô nhập đang focus, chỉ **chặn click** (`MouseDown`/`MouseUp`),
            // vẫn để `MouseMove` chạy để `ButtonInteraction::hovered` đồng bộ với
            // `WidgetState::Hover` của `UiTree` — nếu chặn cả MouseMove thì nút sáng
            // khung `OverFrame` trong khi máy trạng thái nút không biết gì.
            let edit_focused = screen.edits.focused().is_some();
            let click_blocked_by_edit = edit_focused
                && matches!(event, UiEvent::MouseDown { .. } | UiEvent::MouseUp { .. });
            if !click_blocked_by_edit {
                let buttons =
                    screen
                        .buttons
                        .handle(&mut screen.tree, event, now_ms, &mut *self.sfx);
                result.redraw |= buttons.redraw;
                result.actions.extend(buttons.actions);
            }

            // 5. Tooltip: chỉ theo dõi khi không đang giữ chuột/kéo.
            let last_cursor = self.last_cursor;
            let tip = if screen.buttons.pressed().is_none()
                && !screen.tree.is_dragging()
                && !screen.scrolls.is_dragging()
            {
                tip_target(screen, point, last_cursor).map(|widget| (screen.id, widget))
            } else {
                None
            };
            if self.tooltips.update(tip, now_ms) {
                result.redraw = true;
            }

            // 6. Các màn hình khác phải nhả hover (nút bị che không được sáng).
            if matches!(event, UiEvent::MouseMove { .. } | UiEvent::MouseDown { .. }) {
                for (other, screen) in self.screens.iter_mut().enumerate() {
                    if other == index {
                        continue;
                    }
                    if screen.tree.clear_hover() {
                        result.redraw = true;
                    }
                    if screen.buttons.clear_hover(&mut screen.tree) {
                        result.redraw = true;
                    }
                }
            }
        } else if matches!(event, UiEvent::MouseMove { .. }) {
            // Con trỏ ra ngoài mọi cửa sổ: dọn hover của mọi màn hình nhận input.
            for screen in &mut self.screens {
                if screen.tree.clear_hover() {
                    result.redraw = true;
                }
                if screen.buttons.clear_hover(&mut screen.tree) {
                    result.redraw = true;
                }
            }
            let hid = self.tooltips.update(None, now_ms);
            result.redraw |= hid;
        }

        // 7. Đồng bộ CPU cho con chạy (mô hình cuộn đổi ⇒ vị trí `<bar>_Btn` đổi).
        if let Some(index) = scroll_sync {
            self.sync_screen_scrolls(index, false);
            result.redraw = true;
        }

        // 8. Định tuyến hành động (có thể mở màn hình mới).
        self.route_actions(&mut result);

        // 8. `Esc`: nhường ô nhập ⇒ huỷ kéo ⇒ đóng màn hình trên cùng.
        if is_escape_pressed(event) && !had_edit_focus {
            match self.escape() {
                EscOutcome::Closed(hash) => {
                    result.closed = Some(hash);
                    result.redraw = true;
                    result.consumed = true;
                }
                EscOutcome::CancelledInteraction => {
                    result.redraw = true;
                    result.consumed = true;
                }
                EscOutcome::Ignored => {}
            }
        }

        // 9. Con trỏ chuột — tính lại cả khi sự kiện **không** mang toạ độ (Esc),
        //    vì `Esc` có thể vừa huỷ kéo/vừa đóng màn hình dưới con trỏ (B5a).
        self.refresh_cursor();
        result
    }

    /// Cập nhật theo thời gian: lặp hành động nút giữ chuột (`SendHoldMsg`), nháy caret,
    /// hiện tooltip — **không** cần sự kiện chuột.
    pub fn tick(&mut self, now_ms: u32) -> ShellResult {
        self.frames += 1;
        self.last_now_ms = now_ms;
        let mut result = ShellResult::default();

        for screen in &mut self.screens {
            let ticked = screen
                .buttons
                .tick(&mut screen.tree, now_ms, &mut *self.sfx);
            if ticked.redraw || ticked.clicked.is_some() {
                result.redraw = true;
            }
            result.actions.extend(ticked.actions);

            let caret = screen.edits.caret_visible(now_ms);
            if caret != screen.caret_visible {
                screen.caret_visible = caret;
                result.redraw = true;
            }
        }

        let tooltip = self.tooltips.visible(now_ms).is_some();
        if tooltip != self.tooltip_visible {
            self.tooltip_visible = tooltip;
            result.redraw = true;
        }

        self.route_actions(&mut result);
        result
    }

    /// Lấy và xoá các lệnh script đang chờ.
    pub fn drain_scripts(&mut self) -> Vec<String> {
        self.scripts.drain(..).collect()
    }

    /// Dựng draw list của **mọi** màn hình theo z-order (đáy → đỉnh), kèm lớp phủ ô
    /// nhập và hộp tooltip trên cùng.
    ///
    /// Dùng thước đo mặc định — xem [`Self::draw_list_with`].
    pub fn draw_list(&self, now_ms: u32) -> DrawList {
        self.draw_list_with(
            now_ms,
            &FixedMetrics {
                per_char: DEFAULT_CHAR_WIDTH,
            },
        )
    }

    /// Như [`Self::draw_list`] nhưng đo chữ cho caret/tooltip bằng `metrics`.
    ///
    /// Vẽ **mọi** màn hình theo z-order (đáy → đỉnh), mỗi màn hình kèm lưới ô, thumb
    /// cuộn và lớp phủ ô nhập của chính nó; hộp tooltip nằm trên cùng và được đo bằng
    /// `metrics` (bóc thẻ rich-text trước khi đo).
    pub fn draw_list_with(&self, now_ms: u32, metrics: &dyn TextMetrics) -> DrawList {
        self.draw_list_with_overlays(now_ms, metrics, |_, _| {})
    }

    pub fn draw_list_with_overlays(
        &self,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        mut overlay: impl FnMut(&OpenScreen, &mut DrawList),
    ) -> DrawList {
        let mut list = DrawList::default();
        for screen in &self.screens {
            let mut part = build_draw_list_at(&screen.tree, now_ms);
            for widget in screen.tree.arena().iter() {
                // Lưới ô vật phẩm: nền + viền từng ô.
                if let Some(spec) = crate::widgets::object_matrix::matrix_spec(widget) {
                    if let Some(geometry) =
                        crate::widgets::object_matrix::MatrixGeometry::new(widget.absolute, &spec)
                    {
                        let cells = crate::widgets::object_matrix::matrix_cells(&geometry);
                        append_matrix_cells(
                            &mut part,
                            widget.id,
                            &cells,
                            spec.background,
                            [16, 34, 48, 255],
                            widget.clip,
                        );
                    }
                }
            }
            // Con chạy: nút `<bar>_Btn` là widget thật trên cây (đã được
            // `ScrollInteraction::sync_tree` đặt đúng rãnh) ⇒ nó tự vẽ ở lượt duyệt cây,
            // **kể cả khi thanh không cuộn được** (RE `SetValueRange` chỉ ẩn khi phạm vi
            // rỗng). Chỉ vẽ khối `SOLID` dự phòng cho thanh **không** có nút thật.
            for widget in screen.tree.arena().iter() {
                let Some(model) = screen.scrolls.model(widget.id) else {
                    continue;
                };
                if !model.is_active() || thumb_button(&screen.tree, widget.id).is_some() {
                    continue;
                }
                append_scroll_thumb(
                    &mut part,
                    widget.id,
                    widget.absolute,
                    model.axis,
                    model.thumb_range(),
                    [220, 220, 220, 255],
                    widget.clip,
                );
            }
            // Lớp phủ ô nhập (caret + vùng chọn) của màn hình này.
            if let Some(id) = screen.edits.focused() {
                if let Some(overlay) = screen.edits.overlay(&screen.tree, now_ms, metrics) {
                    append_edit_overlay(&mut part, id, &overlay);
                }
            }
            overlay(screen, &mut part);
            list.extend(part);
        }

        // Tooltip trên đỉnh mọi màn hình.
        if let Some((screen_id, widget_id)) = self.tooltips.visible(now_ms) {
            if let Some(screen) = self.screens.iter().find(|screen| screen.id == screen_id) {
                if let Some(widget) = screen.tree.widget(widget_id) {
                    if let Some(tip) = tip_text(widget) {
                        // Đo bằng **đúng** `metrics` như doc comment của hàm này cam kết,
                        // và bóc thẻ rich-text trước khi đo (B6).
                        let font = widget
                            .props
                            .get_i32("Font")
                            .map(|value| value.clamp(1, 200) as u16)
                            .unwrap_or(12);
                        let (width, height) = measure_tooltip_size(&tip, font, metrics);
                        let viewport =
                            RectI::new(0, 0, self.viewport.0.max(1), self.viewport.1.max(1));
                        let cursor = self.last_cursor.unwrap_or_default();
                        let rect = place_tooltip(cursor, (width, height), viewport);
                        append_tooltip(&mut list, widget_id, rect, tip, font, [235, 235, 235]);
                    }
                }
            }
        }
        list
    }

    /// Widget (và màn hình chứa nó) cần hiện tooltip tại thời điểm `now_ms`.
    pub fn hovered_tip(&self, now_ms: u32) -> Option<(ScreenId, WidgetId)> {
        self.tooltips.visible(now_ms)
    }

    // ---------------------------------------------------------------------
    // Nội bộ
    // ---------------------------------------------------------------------

    fn screen_index(&self, id: ScreenId) -> Option<usize> {
        self.screens.iter().position(|screen| screen.id == id)
    }

    /// Chỉ số đầu tiên được nhận input: màn hình modal trên cùng (nếu có), ngược lại 0.
    fn input_floor(&self) -> usize {
        self.screens
            .iter()
            .rposition(|screen| screen.modal)
            .unwrap_or(0)
    }

    fn first_non_hud_index(&self) -> usize {
        self.screens
            .iter()
            .position(|screen| screen.layer != ScreenLayer::Hud)
            .unwrap_or(self.screens.len())
    }

    /// Moves screen `index` to the top of its z-order segment, preserving:
    /// - `Hud` screens never cross the first non-`Hud` screen.
    /// - Z-Order Invariant 2: `Normal` screens never cross the first `Modal` above them.
    /// - Z-Order Invariant 3: `Modal` screens stay fixed relative to non-modals above them.
    fn move_to_top(&mut self, index: usize) -> usize {
        let Some(layer) = self.screens.get(index).map(|screen| screen.layer) else {
            return index;
        };
        match layer {
            ScreenLayer::Modal => index,
            ScreenLayer::Hud => {
                let ceiling = self.first_non_hud_index();
                if index + 1 >= ceiling {
                    return index;
                }
                let screen = self.screens.remove(index);
                let insert_at = ceiling - 1;
                self.screens.insert(insert_at, screen);
                insert_at
            }
            ScreenLayer::Normal => {
                let ceiling = self.screens[index + 1..]
                    .iter()
                    .position(|screen| screen.layer == ScreenLayer::Modal)
                    .map(|relative| index + 1 + relative)
                    .unwrap_or(self.screens.len());
                if index + 1 >= ceiling {
                    return index;
                }
                let screen = self.screens.remove(index);
                let insert_at = ceiling - 1;
                self.screens.insert(insert_at, screen);
                insert_at
            }
        }
    }

    /// Màn hình đang kéo (cửa sổ hoặc thumb cuộn).
    fn drag_owner(&self) -> Option<usize> {
        self.screens
            .iter()
            .enumerate()
            .rev()
            .find(|(_, screen)| screen.tree.is_dragging() || screen.scrolls.is_dragging())
            .map(|(index, _)| index)
    }

    /// Màn hình đang giữ chuột (capture hoặc nút đang nhấn).
    fn press_owner(&self) -> Option<usize> {
        self.screens
            .iter()
            .enumerate()
            .rev()
            .find(|(_, screen)| {
                screen.tree.captured().is_some() || screen.buttons.pressed().is_some()
            })
            .map(|(index, _)| index)
    }

    /// Màn hình đang có ô nhập focus.
    fn edit_focus_owner(&self) -> Option<usize> {
        self.screens
            .iter()
            .position(|screen| screen.edits.focused().is_some())
    }

    /// Màn hình dưới con trỏ (trên → dưới, dừng ở mốc modal).
    fn screen_at(&self, point: PointI) -> Option<usize> {
        let floor = self.input_floor();
        (floor..self.screens.len())
            .rev()
            .find(|index| self.screens[*index].tree.hit_test(point).is_some())
    }

    /// Chọn màn hình đích cho một sự kiện.
    fn route(&self, event: &UiEvent, point: Option<PointI>) -> Option<usize> {
        match event {
            UiEvent::MouseMove { .. } | UiEvent::Wheel { .. } => self
                .drag_owner()
                .or_else(|| self.press_owner())
                .or_else(|| point.and_then(|point| self.screen_at(point))),
            UiEvent::MouseDown { .. } => point.and_then(|point| self.screen_at(point)),
            UiEvent::MouseUp { .. } => self
                .drag_owner()
                .or_else(|| self.press_owner())
                .or_else(|| point.and_then(|point| self.screen_at(point))),
            UiEvent::Key { .. } | UiEvent::TextInput(_) | UiEvent::ImePreedit { .. } => self
                .edit_focus_owner()
                .or_else(|| self.screens.len().checked_sub(1)),
            UiEvent::FocusLost => None,
        }
    }

    /// Con trỏ cho vị trí `point`.
    ///
    /// `// BẤT BIẾN: đang kéo (cửa sổ hoặc thumb) ⇒ LUÔN SizeAll, bất kể con trỏ đã`
    /// `// ra ngoài khung cửa sổ hay sang màn hình khác.` Vì vậy phải xét `drag_owner`
    /// trước `screen_at` — nếu không, kéo thumb ra ngoài biên sẽ rớt về `Arrow`
    /// (Task-10-12 B5b).
    fn cursor_at(&self, point: PointI) -> CursorKind {
        if self.drag_owner().is_some() {
            return CursorKind::SizeAll;
        }
        let Some(index) = self.screen_at(point) else {
            return CursorKind::Arrow;
        };
        let screen = &self.screens[index];
        let dragging = screen.tree.is_dragging() || screen.scrolls.is_dragging();
        cursor::cursor_for(&screen.tree, point, dragging)
    }

    /// Tính lại `self.cursor` từ vị trí con trỏ gần nhất.
    ///
    /// Gọi ở cuối **mọi** đường thay đổi trạng thái (sự kiện, `close`, `close_top`,
    /// `smart_esc`, `open`), để con trỏ không kẹt `SizeAll`/`Hand`/`Text` sau một sự
    /// kiện **không mang toạ độ chuột** như `Esc` (Task-10-12 B5a).
    fn refresh_cursor(&mut self) {
        self.cursor = match self.last_cursor {
            Some(point) => self.cursor_at(point),
            None => CursorKind::Arrow,
        };
    }

    /// Huỷ mọi tương tác đang giữ (kéo cửa sổ, kéo thumb, nhấn nút).
    fn cancel_interactions(&mut self) -> bool {
        let mut cancelled = false;
        for screen in &mut self.screens {
            if screen.tree.is_dragging()
                || screen.tree.captured().is_some()
                || screen.scrolls.is_dragging()
                || screen.buttons.pressed().is_some()
            {
                cancelled = true;
            }
            screen.tree.cancel_drag_and_capture();
            screen.scrolls.cancel_drag();
            screen.buttons.cancel_press(&mut screen.tree);
        }
        cancelled
    }

    /// `Esc` thật sự (sau khi đã kiểm tra focus ô nhập).
    fn escape(&mut self) -> EscOutcome {
        if self
            .screens
            .iter()
            .any(|screen| screen.edits.focused().is_some())
        {
            return EscOutcome::Ignored;
        }
        // Đang kéo/capture ⇒ `Esc` chỉ huỷ tương tác, chưa đóng màn hình.
        if self.cancel_interactions() {
            return EscOutcome::CancelledInteraction;
        }
        let Some(top) = self.screens.last() else {
            return EscOutcome::Ignored;
        };
        if !top.closable {
            return EscOutcome::Ignored;
        }
        let Some(screen) = self.screens.pop() else {
            return EscOutcome::Ignored;
        };
        self.tooltips.hide();
        self.tooltip_visible = false;
        self.tree_revision += 1;
        EscOutcome::Closed(screen.hash)
    }

    /// Định tuyến `UiAction` phát ra từ control (mở màn hình, xếp script).
    fn route_actions(&mut self, result: &mut ShellResult) {
        for action in result.actions.clone() {
            match action {
                // Màn hình mở bằng script là **non-modal**: modal do người gọi
                // `open_modal` quyết định (mở Túi đồ từ HUD không được chặn HUD).
                UiAction::OpenScreen(name) => {
                    if let Some(hash) = self.loader.find(None, &name).map(|doc| doc.hash) {
                        if self.open_full(hash, false, true) {
                            result.opened = Some(hash);
                        }
                    }
                }
                UiAction::RunScript(script) => {
                    self.scripts.push_back(script.clone());
                    result.scripts.push(script);
                }
                _ => {}
            }
        }
    }
}

/// Toạ độ con trỏ của một sự kiện chuột (nếu có).
fn event_point(event: &UiEvent) -> Option<PointI> {
    match event {
        UiEvent::MouseDown { pos, .. }
        | UiEvent::MouseUp { pos, .. }
        | UiEvent::MouseMove { pos }
        | UiEvent::Wheel { pos, .. } => Some(*pos),
        _ => None,
    }
}

/// Widget dưới con trỏ có `$Tip` không rỗng (nếu có).
///
/// Ưu tiên widget tương tác đang hover (nút), sau đó tới widget bất kỳ dưới con trỏ —
/// `ui.pak` có **252** section `$Tip=` không thuộc họ button (`WndImage`, `WndWindow`,
/// `WndObjectMatrix`, `WndText`…), nên chỉ xét `button_spec().tip` sẽ bỏ sót toàn bộ
/// nhóm này (Task-10-12 B6).
///
/// `// TODO(FEAT-14): tooltip động của ô vật phẩm (WndObjectMatrix) lấy dữ liệu`
/// `// từ runtime (tên vật phẩm), không có trong ui.pak — cần API của FEAT-14.`
fn tip_target(
    screen: &OpenScreen,
    point: Option<PointI>,
    last_cursor: Option<PointI>,
) -> Option<WidgetId> {
    if let Some(hovered) = screen.buttons.hovered_with_tip(&screen.tree) {
        return Some(hovered);
    }
    let point = point.or(last_cursor)?;
    let has_tip = |id: &WidgetId| {
        screen
            .tree
            .widget(*id)
            .map(|widget| tip_text(widget).is_some())
            .unwrap_or(false)
    };
    screen.tree.hit_test(point).filter(has_tip)
}

/// Sự kiện có phải `Esc` vừa nhấn xuống không.
fn is_escape_pressed(event: &UiEvent) -> bool {
    matches!(
        event,
        UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::Escape,
            pressed: true,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::MemoryClipboard;

    fn doc(hash: u32) -> LayoutDoc {
        crate::parse_layout(b"[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=80\n", hash)
    }

    fn shell_with(hashes: &[u32]) -> DawnUiShell {
        let docs = hashes.iter().map(|hash| doc(*hash)).collect();
        DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        )
    }

    fn order(shell: &DawnUiShell) -> Vec<u32> {
        shell.screens.iter().map(|screen| screen.hash).collect()
    }

    #[test]
    fn move_to_top_never_splits_two_modals() {
        let mut shell = shell_with(&[0xA1, 0xB2, 0xC3, 0xD4]);
        assert!(shell.open(0xA1));
        assert!(shell.open(0xB2));
        assert!(shell.open_modal(0xC3));
        assert!(shell.open_modal(0xD4));
        assert_eq!(order(&shell), vec![0xA1, 0xB2, 0xC3, 0xD4]);

        let moved = shell.move_to_top(0);
        assert_eq!(moved, 1);
        assert_eq!(
            order(&shell),
            vec![0xB2, 0xA1, 0xC3, 0xD4],
            "non-modal A chỉ được lên đỉnh phân đoạn, không chui vào giữa 2 modal"
        );
        // Modal giữ nguyên thứ tự trong nhóm modal.
        assert_eq!(shell.move_to_top(2), 2);
        assert_eq!(order(&shell), vec![0xB2, 0xA1, 0xC3, 0xD4]);
    }

    #[test]
    fn move_to_top_reorders_non_modal_above_modal() {
        let mut shell = shell_with(&[0xA1, 0xB2, 0xC3]);
        assert!(shell.open_modal(0xC3));
        assert!(shell.open(0xA1));
        assert!(shell.open(0xB2));
        assert_eq!(order(&shell), vec![0xC3, 0xA1, 0xB2]);
        let moved = shell.move_to_top(1);
        assert_eq!(moved, 2);
        assert_eq!(order(&shell), vec![0xC3, 0xB2, 0xA1]);
    }

    #[test]
    fn hud_layer_stays_strictly_below_normal_and_modal() {
        let mut shell = shell_with(&[0x01, 0x02, 0xA1, 0xC3]);
        assert!(shell.open(0xA1));
        assert!(shell.open_modal(0xC3));
        assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
        assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
        assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1, 0xC3]);
        assert_eq!(shell.screens()[0].layer, ScreenLayer::Hud);
        assert!(!shell.screens()[0].modal);
        assert_eq!(shell.screens()[2].layer, ScreenLayer::Normal);
        assert!(!shell.screens()[2].modal);
        assert_eq!(shell.screens()[3].layer, ScreenLayer::Modal);
        assert!(shell.screens()[3].modal);

        assert_eq!(shell.move_to_top(0), 1);
        assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1, 0xC3]);
        assert_eq!(shell.move_to_top(1), 1);
        assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1, 0xC3]);
    }

    #[test]
    fn open_in_layer_relocates_without_duplicating_and_errors_on_missing() {
        let mut shell = shell_with(&[0x01, 0x02, 0xA1]);
        assert!(matches!(
            shell.open_in_layer(0xDEAD_BEEF, ScreenLayer::Hud, false),
            Err(UiError::EntryNotFound { hash: 0xDEAD_BEEF })
        ));
        assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
        assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
        assert!(shell.open(0xA1));
        assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1]);

        // Re-opening a HUD relocates it within the HUD prefix, still below Normal.
        assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
        assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1]);

        // Promoting HUD -> Normal moves it above the HUD prefix.
        assert!(shell.open_in_layer(0x02, ScreenLayer::Normal, true).is_ok());
        assert_eq!(order(&shell), vec![0x01, 0xA1, 0x02]);
        assert_eq!(shell.screens()[2].layer, ScreenLayer::Normal);
        assert!(shell.screens()[2].closable);

        // Moving Normal -> Hud relocates it strictly into the HUD prefix.
        assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
        assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1]);
        assert_eq!(shell.screens()[1].layer, ScreenLayer::Hud);
        assert!(!shell.screens()[1].modal);
        assert!(!shell.screens()[1].closable);
    }

    #[test]
    fn set_sfx_sink_routes_button_hover_and_click() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use crate::audio::{RecordingSfx, SfxName, SfxSink};

        struct SharedRecordingSfx(Rc<RefCell<RecordingSfx>>);
        impl SfxSink for SharedRecordingSfx {
            fn play(&mut self, name: &SfxName) {
                self.0.borrow_mut().play(name);
            }
        }

        let layout = crate::parse_layout(
            b"[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=120\n\
              [OkBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=30\n",
            0x5150,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![layout]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let recorded = Rc::new(RefCell::new(RecordingSfx::default()));
        shell.set_sfx_sink(Box::new(SharedRecordingSfx(Rc::clone(&recorded))));
        assert!(shell.open(0x5150));

        let pos = PointI::new(30, 20);
        shell.handle(&UiEvent::MouseMove { pos }, 10);
        shell.handle(
            &UiEvent::MouseDown {
                pos,
                button: MouseButton::Left,
            },
            20,
        );
        shell.handle(
            &UiEvent::MouseUp {
                pos,
                button: MouseButton::Left,
            },
            30,
        );

        assert_eq!(recorded.borrow().hovers(), 1);
        assert_eq!(recorded.borrow().clicks(), 1);
    }
}
