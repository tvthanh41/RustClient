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

mod dispatch;
mod draw;
mod screen;

pub use self::dispatch::ShellResult;
pub use self::screen::{DynamicTooltipFn, OpenScreen, PageSetBinding, ScreenLayer, TooltipContext};

use std::collections::VecDeque;

use crate::error::UiError;
use crate::geometry::{PointI, RectI};
use crate::interaction::ButtonInteraction;
use crate::layout::{LayoutDoc, WndClass};
use crate::render::SpriteDimensions;
use crate::tree::{UiTree, WidgetId};
use crate::widgets::clipboard::ClipboardSink;
use crate::widgets::edit::EditInteraction;
use crate::widgets::page_set::PageSetModel;
use crate::widgets::scroll::ScrollInteraction;
use crate::widgets::tooltip::TooltipManager;
use cursor::CursorKind;
use dispatch::screen_has_open_popup_at;
use loader::LayoutLoader;
use modal::ScreenId;

/// Bề rộng ký tự mặc định khi shell **không** có bộ font (chạy headless/test).
///
/// Production nên dùng [`DawnUiShell::draw_list_with`] / [`DawnUiShell::handle_with`]
/// với [`crate::render::FontMetrics`] để caret/tooltip đo bằng font ASF thật.
pub const DEFAULT_CHAR_WIDTH: i32 = 7;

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
    /// Nguồn kích thước `.spr` để điền `Width=0`/`Height=0` **trên CPU** (B1) và đọc pixel-alpha hit-test cho `Trans != 0`.
    sprite_dimensions: Option<std::cell::RefCell<Box<dyn SpriteDimensions>>>,
    last_now_ms: u32,
    frames: u64,
    /// Monotonic revision bumped on screen open/close/reload or layout mutation.
    tree_revision: u64,
    /// Optional dynamic tooltip resolver queried by `tip_target` and `draw_list_with_overlays`.
    dynamic_tip: Option<DynamicTooltipFn>,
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
            dynamic_tip: None,
        }
    }

    /// Sets an optional dynamic tooltip resolver (default `None`) queried for hovered widgets.
    pub fn set_dynamic_tooltip_resolver(&mut self, resolver: Option<DynamicTooltipFn>) {
        self.dynamic_tip = resolver;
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
        self.sprite_dimensions = Some(std::cell::RefCell::new(dimensions));
        self.refresh_natural_sizes();
    }

    /// Điền lại kích thước tự nhiên cho mọi màn hình đang mở (idempotent).
    fn refresh_natural_sizes(&mut self) {
        if self.sprite_dimensions.is_none() {
            return;
        }
        let viewport = self.viewport;
        let mut relayout = Vec::new();
        if let Some(cell) = self.sprite_dimensions.as_mut() {
            for (index, screen) in self.screens.iter_mut().enumerate() {
                if screen.tree.resolve_natural_sizes(cell.get_mut().as_mut()) > 0 {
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
            .map(|cell| cell.get_mut().as_mut() as &mut dyn SpriteDimensions);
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
            .map(|cell| cell.get_mut().as_mut() as &mut dyn SpriteDimensions);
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

    /// Returns the focused edit's absolute rect and password flag for OS IME placement.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §7.
    #[must_use]
    pub fn ime_state(&self) -> Option<(RectI, bool)> {
        for screen in self.screens.iter().rev() {
            let Some(id) = screen.edits.focused() else {
                continue;
            };
            let Some(widget) = screen.tree.widget(id) else {
                continue;
            };
            return Some((widget.absolute, screen.edits.state().is_password()));
        }
        None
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
            if let Some(cell) = self.sprite_dimensions.as_mut() {
                screen.tree.resolve_natural_sizes(cell.get_mut().as_mut());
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
        screen.page_sets = collect_page_sets(&screen.tree);
        screen.caret_visible = false;
        screen.hovered_rich_link = None;
        screen.sync_page_sets();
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
        if let Some(cell) = self.sprite_dimensions.as_mut() {
            tree.resolve_natural_sizes(cell.get_mut().as_mut());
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
        let page_sets = collect_page_sets(&tree);
        let mut open = OpenScreen {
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
            page_sets,
            caret_visible: false,
            hovered_rich_link: None,
        };
        open.sync_page_sets();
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

    /// Lấy và xoá các lệnh script đang chờ.
    pub fn drain_scripts(&mut self) -> Vec<String> {
        self.scripts.drain(..).collect()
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

    fn viewport_rect(&self) -> RectI {
        RectI::new(0, 0, self.viewport.0.max(1), self.viewport.1.max(1))
    }

    /// Màn hình dưới con trỏ (trên → dưới, dừng ở mốc modal).
    fn screen_at(&self, point: PointI) -> Option<usize> {
        let floor = self.input_floor();
        let viewport = self.viewport_rect();
        (floor..self.screens.len()).rev().find(|index| {
            let screen = &self.screens[*index];
            hit_test_tree(&screen.tree, point, self.sprite_dimensions.as_ref()).is_some()
                || screen_has_open_popup_at(screen, viewport, point)
        })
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
        if screen.hovered_rich_link.is_some() {
            return CursorKind::Hand;
        }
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
}

fn collect_page_sets(tree: &UiTree) -> Vec<PageSetBinding> {
    let mut bindings = Vec::new();
    for widget in tree.arena().iter() {
        if widget.class != WndClass::WndPageSet {
            continue;
        }
        let page_widgets: Vec<WidgetId> = tree
            .children(widget.id)
            .filter(|c| c.class == WndClass::WndPage)
            .map(|c| c.id)
            .collect();
        if page_widgets.is_empty() {
            continue;
        }
        let mut model = PageSetModel::new();
        for (idx, _) in page_widgets.iter().enumerate() {
            model.add_page(idx as u32);
        }
        bindings.push(PageSetBinding {
            widget: widget.id,
            model,
            page_widgets,
        });
    }
    bindings
}

fn hit_test_tree(
    tree: &UiTree,
    point: PointI,
    dims: Option<&std::cell::RefCell<Box<dyn SpriteDimensions>>>,
) -> Option<WidgetId> {
    match dims {
        Some(cell) => tree.hit_test_with_alpha(point, cell.borrow_mut().as_mut()),
        None => tree.hit_test(point),
    }
}

fn tooltip_context(screen: &OpenScreen, widget_id: WidgetId, cursor: PointI) -> TooltipContext {
    TooltipContext {
        cursor,
        matrix_cell: screen.tree.matrix_cell_at(widget_id, cursor),
        object_box_slot: screen.tree.object_box_slot(widget_id),
    }
}

#[cfg(test)]
mod tests;
