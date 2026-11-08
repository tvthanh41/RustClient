//! `DawnUiShell` — "scene" của UI: giữ các màn hình đang mở, định tuyến sự kiện tới
//! control, gộp draw list và xử lý `UiAction`.
//!
//! ## Kiến trúc
//! ```text
//!  UiEvent ──► DawnUiShell::handle
//!                 ├── ScreenStack (modal chặn input phía dưới)
//!                 ├── ScrollInteraction (kéo thumb / wheel)
//!                 ├── EditInteraction   (focus, gõ, caret)
//!                 ├── DragManager       (kéo–thả ô vật phẩm)
//!                 └── ButtonInteraction (hover/press/click → UiAction)
//!  UiAction  ──► shell: OpenScreen → mở màn hình mới, PlaySound → SfxSink,
//!                       RunScript → hàng đợi cho FEAT-18, PageChanged → log
//! ```
//!
//! ## SmartEsc
//! `Esc` chỉ đóng **một** màn hình trên cùng, và **không** đóng khi đang kéo/capture
//! hay khi ô nhập đang focus (để `Esc` của ô nhập xử lý trước) — đây là cách tránh lỗi
//! "2 modal tranh nhau" của `autoexec.lua` (FEAT-18).

pub mod cursor;
pub mod loader;
pub mod modal;

use std::collections::VecDeque;

use crate::event::{UiAction, UiEvent};
use crate::interaction::ButtonInteraction;
use crate::layout::LayoutDoc;
use crate::render::draw_list::{build_draw_list_at, DrawList};
use crate::tree::{UiTree, WidgetId};
use crate::widgets::clipboard::ClipboardSink;
use crate::widgets::edit::EditInteraction;
use crate::widgets::scroll::{scroll_bar_spec, ScrollInteraction};
use crate::widgets::tooltip::TooltipManager;
use cursor::CursorKind;
use loader::LayoutLoader;
use modal::ScreenStack;

/// Một màn hình đã dựng cây.
#[derive(Debug)]
pub struct OpenScreen {
    /// Định danh màn hình.
    pub id: modal::ScreenId,
    /// Widget gốc.
    pub root: WidgetId,
    /// Hash layout.
    pub hash: u32,
    /// Cây widget.
    pub tree: UiTree,
    /// Đang là modal.
    pub modal: bool,
    /// Cho phép `Esc` đóng.
    pub closable: bool,
}

/// Kết quả xử lý sự kiện của shell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShellResult {
    /// Hành động phát ra (đã định tuyến một phần).
    pub actions: Vec<UiAction>,
    /// Cần vẽ lại.
    pub redraw: bool,
    /// Màn hình đã mở/đóng (để tầng trên nạp/giải phóng tài nguyên).
    pub opened: Option<u32>,
    /// Màn hình đã đóng.
    pub closed: Option<u32>,
    /// Lệnh script cần chạy (chuyển cho FEAT-18).
    pub scripts: Vec<String>,
}

/// "Scene" UI.
pub struct DawnUiShell {
    loader: LayoutLoader,
    screens: Vec<OpenScreen>,
    stack: ScreenStack,
    buttons: ButtonInteraction,
    edits: EditInteraction,
    scrolls: ScrollInteraction,
    tooltips: TooltipManager,
    clipboard: Box<dyn ClipboardSink>,
    scripts: VecDeque<String>,
    viewport: (i32, i32),
    cursor: CursorKind,
    frames: u64,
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
            stack: ScreenStack::new(),
            buttons: ButtonInteraction::new(),
            edits: EditInteraction::new(),
            scrolls: ScrollInteraction::new(),
            tooltips: TooltipManager::default(),
            clipboard,
            scripts: VecDeque::new(),
            viewport,
            cursor: CursorKind::Arrow,
            frames: 0,
        }
    }

    /// Bộ nạp layout.
    pub fn loader(&self) -> &LayoutLoader {
        &self.loader
    }

    /// Các màn hình đang mở (dưới → trên).
    pub fn screens(&self) -> &[OpenScreen] {
        &self.screens
    }

    /// Ngăn xếp màn hình.
    pub fn stack(&self) -> &ScreenStack {
        &self.stack
    }

    /// Con trỏ hiện tại.
    pub fn cursor(&self) -> CursorKind {
        self.cursor
    }

    /// Số frame đã xử lý.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Đổi kích thước khung nhìn (layout lại mọi màn hình).
    pub fn resize(&mut self, viewport: (i32, i32)) {
        self.viewport = viewport;
        for screen in &mut self.screens {
            if let Some(root) = screen.tree.root() {
                let rect = screen.tree.widget(root).map(|widget| widget.local);
                if let Some(rect) = rect {
                    let width = rect.width.min(viewport.0).max(1);
                    let height = rect.height.min(viewport.1).max(1);
                    screen.tree.set_local_rect(
                        root,
                        crate::geometry::RectI::new(rect.x, rect.y, width, height),
                    );
                }
                screen
                    .tree
                    .apply_layout(crate::layout::engine::LayoutViewport::new(
                        viewport.0, viewport.1,
                    ));
            }
        }
    }

    /// Mở màn hình theo hash. Trả `false` nếu không tìm thấy layout.
    pub fn open(&mut self, hash: u32) -> bool {
        self.open_full(hash, false, true)
    }

    /// Mở màn hình modal.
    pub fn open_modal(&mut self, hash: u32) -> bool {
        self.open_full(hash, true, true)
    }

    /// Mở màn hình với cờ modal/closable.
    pub fn open_full(&mut self, hash: u32, modal: bool, closable: bool) -> bool {
        let Some(doc) = self.loader.by_hash(hash).cloned() else {
            return false;
        };
        self.push_doc(&doc, modal, closable);
        true
    }

    fn push_doc(&mut self, doc: &LayoutDoc, modal: bool, closable: bool) {
        let mut tree = UiTree::from_layout(doc);
        let Some(root) = tree.root() else {
            return;
        };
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
        tree.apply_layout(crate::layout::engine::LayoutViewport::new(
            self.viewport.0,
            self.viewport.1,
        ));

        // Tự gắn các thanh cuộn tìm thấy trong màn hình.
        for widget in tree.arena().iter() {
            if let Some(spec) = scroll_bar_spec(widget) {
                let bar = widget.id;
                let model = spec.model();
                self.scrolls.bind(
                    crate::widgets::scroll::ScrollBinding { bar, target: bar },
                    model,
                );
            }
        }

        let id = self.stack.push(root, doc.hash, modal, closable);
        self.screens.push(OpenScreen {
            id,
            root,
            hash: doc.hash,
            tree,
            modal,
            closable,
        });
    }

    /// Đóng màn hình trên cùng.
    pub fn close_top(&mut self) -> Option<u32> {
        let instance = self.stack.pop()?;
        if let Some(index) = self
            .screens
            .iter()
            .position(|screen| screen.root == instance.root)
        {
            self.screens.remove(index);
        }
        Some(instance.hash)
    }

    /// `SmartEsc` của shell.
    pub fn smart_esc(&mut self) -> Option<u32> {
        // Ô nhập đang focus ⇒ để ô nhập xử lý Esc trước.
        if self.edits.focused().is_some() {
            return None;
        }
        let dragging = self.scrolls.is_dragging();
        let captured = self
            .screens
            .last()
            .and_then(|screen| screen.tree.captured())
            .is_some();
        let instance = self.stack.smart_esc(dragging, captured)?;
        if let Some(index) = self
            .screens
            .iter()
            .position(|screen| screen.root == instance.root)
        {
            self.screens.remove(index);
        }
        Some(instance.hash)
    }

    /// Xử lý một sự kiện; trả kết quả + hành động phát ra.
    pub fn handle(&mut self, event: &UiEvent, now_ms: u32) -> ShellResult {
        self.frames += 1;
        let mut result = ShellResult::default();

        // Tách màn hình trên cùng ra khỏi `Vec` để tránh xung đột borrow với
        // các trường khác của shell; cuối hàm đẩy lại.
        let Some(mut screen) = self.screens.pop() else {
            return result;
        };

        let point = match event {
            UiEvent::MouseDown { pos, .. }
            | UiEvent::MouseUp { pos, .. }
            | UiEvent::MouseMove { pos }
            | UiEvent::Wheel { pos, .. } => Some(*pos),
            _ => None,
        };

        // 1. Cuộn (kéo thumb/wheel) chạy trước để không bị widget khác nuốt sự kiện.
        if let Some(point) = point {
            let scroll = self.scrolls.handle(&screen.tree, event, point);
            if scroll.changed {
                result.redraw = true;
            }
        }

        // 2. Ô nhập (focus/gõ/commit).
        let edit = self.edits.handle(
            &mut screen.tree,
            event,
            now_ms,
            &crate::widgets::edit::FixedMetrics { per_char: 7 },
            self.clipboard.as_mut(),
        );
        result.redraw |= edit.changed;
        result.actions.extend(edit.actions);

        // 3. Nút (click/hover) — không chạy khi ô nhập đang focus.
        if self.edits.focused().is_none() {
            let buttons =
                self.buttons
                    .handle(&mut screen.tree, event, now_ms, &mut crate::audio::NoopSfx);
            result.redraw |= buttons.redraw;
            result.actions.extend(buttons.actions);
        }

        // 3b. Tooltip: cập nhật widget đang trỏ (chỉ khi có tip).
        let tip_target = self.buttons.hovered_with_tip(&screen.tree);
        self.tooltips.update(tip_target, now_ms);
        self.screens.push(screen);

        // 4. Định tuyến hành động.
        for action in result.actions.clone() {
            match action {
                UiAction::OpenScreen(name) => {
                    if let Some(hash) = self.loader.find(None, &name).map(|doc| doc.hash) {
                        if self.open_full(hash, true, true) {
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

        // 5. `Esc` khi không có ô nhập focus ⇒ SmartEsc.
        if matches!(
            event,
            UiEvent::Key {
                code: jx2_app::keycodes::KeyCode::Escape,
                pressed: true,
                ..
            }
        ) && self.edits.focused().is_none()
        {
            if let Some(hash) = self.smart_esc() {
                result.closed = Some(hash);
                result.redraw = true;
            }
        }

        // 7. Cập nhật con trỏ.
        if let Some(point) = point {
            if let Some(screen) = self.screens.last() {
                self.cursor = cursor::cursor_for(&screen.tree, point, self.scrolls.is_dragging());
            }
        } else if matches!(event, UiEvent::FocusLost) {
            self.cursor = CursorKind::Arrow;
        }

        result
    }

    /// Lấy và xoá các lệnh script đang chờ.
    pub fn drain_scripts(&mut self) -> Vec<String> {
        self.scripts.drain(..).collect()
    }

    /// Dựng draw list của **màn hình trên cùng** (kèm lớp phủ cuộn/ô nhập).
    pub fn draw_list(&self, now_ms: u32) -> DrawList {
        let Some(screen) = self.screens.last() else {
            return DrawList::default();
        };
        let mut list = build_draw_list_at(&screen.tree, now_ms);
        for widget in screen.tree.arena().iter() {
            // Lưới ô vật phẩm: nền + viền từng ô.
            if let Some(spec) = crate::widgets::object_matrix::matrix_spec(widget) {
                if let Some(geometry) =
                    crate::widgets::object_matrix::MatrixGeometry::new(widget.absolute, &spec)
                {
                    let cells = crate::widgets::object_matrix::matrix_cells(&geometry);
                    crate::render::draw_list::append_matrix_cells(
                        &mut list,
                        widget.id,
                        &cells,
                        spec.background,
                        [16, 34, 48, 255],
                        widget.clip,
                    );
                }
            }
            if let Some(model) = self.scrolls.model(widget.id) {
                if model.is_active() {
                    crate::render::draw_list::append_scroll_thumb(
                        &mut list,
                        widget.id,
                        widget.absolute,
                        model.axis,
                        model.thumb_range(),
                        [220, 220, 220, 255],
                        widget.clip,
                    );
                }
            }
        }
        list
    }

    /// Điểm vào tooltip: trả widget cần hiện tooltip tại thời điểm `now_ms`.
    pub fn hovered_tip(&self, now_ms: u32) -> Option<WidgetId> {
        self.tooltips.visible(now_ms)
    }
}
