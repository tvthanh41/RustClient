use crate::event::{MouseButton, UiAction, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::render::SpriteDimensions;
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::edit::{FixedMetrics, TextMetrics};
use crate::widgets::registry::{behavior_for, Behavior};
use crate::widgets::rich_text::{link_target_script, rich_text_spec};
use crate::widgets::text::text_spec;
use crate::widgets::tooltip::tip_text;

use super::{
    hit_test_tree, tooltip_context, CursorKind, DawnUiShell, DynamicTooltipFn, OpenScreen,
    WndClass, DEFAULT_CHAR_WIDTH,
};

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

impl DawnUiShell {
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
        if !self.screens.is_empty() {
            self.dispatch_event(event, now_ms, metrics, &mut result);
        }
        // Events without coordinates can still change the screen under the cursor (B5a).
        self.refresh_cursor();
        result
    }

    fn dispatch_event(
        &mut self,
        event: &UiEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        result: &mut ShellResult,
    ) {
        if self.has_modal() && !matches!(event, UiEvent::FocusLost) {
            result.consumed = true;
        }

        let point = event_point(event);
        if let Some(point) = point {
            self.last_cursor = Some(point);
        }
        // Capture focus before edit dispatch, since Escape can blur the edit.
        let had_edit_focus = self.has_focused_edit();

        if matches!(event, UiEvent::FocusLost) {
            self.handle_focus_lost(event, now_ms, result);
        } else if let Some(target) = self.route(event, point) {
            self.dispatch_to_screen(target, event, now_ms, metrics, had_edit_focus, result);
        } else if matches!(event, UiEvent::MouseMove { .. }) {
            self.clear_hover_except(None, result);
            result.redraw |= self.tooltips.update(None, now_ms);
        }

        self.route_actions(result);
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
    }

    fn handle_focus_lost(&mut self, event: &UiEvent, now_ms: u32, result: &mut ShellResult) {
        self.last_cursor = None;
        for screen in &mut self.screens {
            screen.tree.dispatch(event);
            screen
                .buttons
                .handle(&mut screen.tree, event, now_ms, &mut *self.sfx);
            screen.scrolls.cancel_drag();
            if let Some(action) = screen.edits.blur(&mut screen.tree) {
                result.actions.push(action);
            }
            screen.caret_visible = false;
            screen.hovered_rich_link = None;
        }
        self.tooltips.hide();
        self.tooltip_visible = false;
        self.cursor = CursorKind::Arrow;
        result.redraw = true;
    }

    fn dispatch_to_screen(
        &mut self,
        target: usize,
        event: &UiEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        had_edit_focus: bool,
        result: &mut ShellResult,
    ) {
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

        let point = event_point(event);
        let viewport = self.viewport_rect();
        let screen = &mut self.screens[index];
        let had_pointer_capture = screen.tree.is_dragging()
            || screen.scrolls.is_dragging()
            || screen.tree.captured().is_some()
            || screen.buttons.pressed().is_some();

        // Open popups take precedence over underlying tree widgets.
        let popup_consumed =
            dispatch_open_popup(screen, viewport, event, point, had_pointer_capture, result);
        let mut scroll_changed = false;
        if !popup_consumed {
            let dispatched = screen.tree.dispatch(event);
            if dispatched.target.is_some() || screen.tree.is_dragging() {
                result.redraw = true;
            }
            if dispatched.consumed
                || point.is_some_and(|pos| {
                    hit_test_tree(&screen.tree, pos, self.sprite_dimensions.as_ref()).is_some()
                        || screen_has_open_popup_at(screen, viewport, pos)
                })
                || (had_pointer_capture
                    && matches!(
                        event,
                        UiEvent::MouseMove { .. } | UiEvent::MouseUp { .. } | UiEvent::Wheel { .. }
                    ))
            {
                result.consumed = true;
            }

            if let Some(point) = point {
                scroll_changed = dispatch_scroll(screen, event, point, result);
            }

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

            // B7b: MouseMove keeps button hover in sync with the tree during edit focus.
            let click_blocked_by_edit = screen.edits.focused().is_some()
                && matches!(event, UiEvent::MouseDown { .. } | UiEvent::MouseUp { .. });
            if !click_blocked_by_edit {
                let buttons =
                    screen
                        .buttons
                        .handle(&mut screen.tree, event, now_ms, &mut *self.sfx);
                result.redraw |= buttons.redraw;
                result.actions.extend(buttons.actions);
            }

            if let Some(pos) = point {
                handle_widget_models(
                    screen,
                    event,
                    pos,
                    metrics,
                    self.sprite_dimensions.as_ref(),
                    result,
                );
            }
        }

        let tip = if !popup_consumed
            && screen.buttons.pressed().is_none()
            && !screen.tree.is_dragging()
            && !screen.scrolls.is_dragging()
        {
            tip_target(
                screen,
                point,
                self.last_cursor,
                self.dynamic_tip.as_ref(),
                self.sprite_dimensions.as_ref(),
            )
            .map(|widget| (screen.id, widget))
        } else {
            None
        };
        result.redraw |= self.tooltips.update(tip, now_ms);

        if matches!(event, UiEvent::MouseMove { .. } | UiEvent::MouseDown { .. }) {
            self.clear_hover_except(Some(index), result);
        }
        if scroll_changed {
            self.sync_screen_scrolls(index, false);
            result.redraw = true;
        }
    }

    fn clear_hover_except(&mut self, active: Option<usize>, result: &mut ShellResult) {
        for (index, screen) in self.screens.iter_mut().enumerate() {
            if active == Some(index) {
                continue;
            }
            result.redraw |= screen.tree.clear_hover();
            result.redraw |= screen.buttons.clear_hover(&mut screen.tree);
            result.redraw |= clear_popup_menu_hover(screen);
            result.redraw |= screen.hovered_rich_link.take().is_some();
        }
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

            if screen.tree.tick_timed_states(now_ms) {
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

    /// Routes emitted [`UiAction`] values across open screens and scripts.
    pub fn route_actions(&mut self, result: &mut ShellResult) {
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
                UiAction::PageChanged(page_index) => {
                    let mut changed = false;
                    for screen in self.screens.iter_mut().rev() {
                        let mut matched_screen = false;
                        for binding in &mut screen.page_sets {
                            if page_index < binding.page_widgets.len() {
                                matched_screen = true;
                                if binding.model.activate(page_index).is_some() {
                                    changed = true;
                                }
                            }
                        }
                        if matched_screen {
                            if screen.sync_page_sets() {
                                changed = true;
                            }
                            break;
                        }
                    }
                    if changed {
                        self.tree_revision += 1;
                        result.redraw = true;
                    }
                }
                _ => {}
            }
        }
    }
}

fn dispatch_open_popup(
    screen: &mut OpenScreen,
    viewport: RectI,
    event: &UiEvent,
    point: Option<PointI>,
    had_pointer_capture: bool,
    result: &mut ShellResult,
) -> bool {
    let consumed = match (event, point) {
        (UiEvent::MouseMove { .. }, Some(pos)) if !had_pointer_capture => {
            handle_open_popups_on_move(screen, viewport, pos, result)
        }
        (
            UiEvent::MouseDown {
                button: MouseButton::Left,
                ..
            },
            Some(pos),
        ) => handle_open_popups_on_click(screen, viewport, pos, result),
        _ => false,
    };
    if !consumed {
        return false;
    }

    result.consumed = true;
    if matches!(event, UiEvent::MouseDown { .. }) {
        if screen.edits.focused().is_some() {
            if let Some(action) = screen.edits.blur(&mut screen.tree) {
                result.actions.push(action);
            }
            result.redraw = true;
        }
    } else {
        result.redraw |= screen.tree.clear_hover();
        result.redraw |= screen.buttons.clear_hover(&mut screen.tree);
        result.redraw |= screen.hovered_rich_link.take().is_some();
    }
    true
}

fn dispatch_scroll(
    screen: &mut OpenScreen,
    event: &UiEvent,
    point: PointI,
    result: &mut ShellResult,
) -> bool {
    let scroll = screen.scrolls.handle(&screen.tree, event, point);
    for &(target, pos) in &scroll.scrolled {
        if screen.scrolls.bar_of(target).is_none()
            && screen
                .tree
                .widget(target)
                .is_some_and(|widget| widget.class == WndClass::WndScrollPanel)
        {
            screen.tree.set_scroll_offset(target, (0, pos));
        }
    }
    result.redraw |= scroll.changed;
    result.consumed |= scroll.changed;
    scroll.changed
}

fn is_widget_model_ready(tree: &UiTree, id: WidgetId) -> bool {
    let Some(w) = tree.widget(id) else {
        return false;
    };
    tree.is_visible(id) && !w.flags.contains(WidgetFlags::DISABLED) && !w.clip.is_empty()
}

fn is_popup_interactive(tree: &UiTree, id: WidgetId) -> bool {
    tree.widget(id)
        .is_some_and(|w| tree.is_visible(id) && !w.flags.contains(WidgetFlags::DISABLED))
}

pub(super) fn screen_has_open_popup_at(
    screen: &OpenScreen,
    viewport: RectI,
    point: PointI,
) -> bool {
    screen.tree.arena().iter().any(|w| {
        if !is_popup_interactive(&screen.tree, w.id) {
            return false;
        }
        if let Some(dd) = screen.tree.drop_down_list(w.id) {
            if dd.expanded
                && !dd.items.is_empty()
                && dd.popup_rect_in(w.absolute, viewport).contains(point)
            {
                return true;
            }
        }
        if let Some(menu) = screen.tree.popup_button_menu(w.id) {
            if menu.open
                && !menu.items.is_empty()
                && menu.menu_rect_in(w.absolute, viewport).contains(point)
            {
                return true;
            }
        }
        false
    })
}

fn clear_popup_menu_hover(screen: &mut OpenScreen) -> bool {
    let menu_ids: Vec<WidgetId> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            screen
                .tree
                .popup_button_menu(w.id)
                .filter(|m| m.hovered.is_some())
                .map(|_| w.id)
        })
        .collect();
    let mut changed = false;
    for id in menu_ids {
        if let Some(menu) = screen.tree.popup_button_menu_mut(id) {
            if menu.hovered.take().is_some() {
                changed = true;
            }
        }
    }
    changed
}

fn handle_open_popups_on_move(
    screen: &mut OpenScreen,
    viewport: RectI,
    pos: PointI,
    result: &mut ShellResult,
) -> bool {
    let menu_ids: Vec<(WidgetId, bool, RectI)> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            screen
                .tree
                .popup_button_menu(w.id)
                .filter(|m| m.open)
                .map(|_| (w.id, is_popup_interactive(&screen.tree, w.id), w.absolute))
        })
        .collect();
    for (id, ready, bounds) in menu_ids {
        if let Some(menu) = screen.tree.popup_button_menu_mut(id) {
            let next = if ready {
                menu.hit_test_in(bounds, viewport, pos)
            } else {
                None
            };
            if menu.hovered != next {
                menu.hovered = next;
                result.redraw = true;
            }
        }
    }
    screen_has_open_popup_at(screen, viewport, pos)
}

fn handle_open_popups_on_click(
    screen: &mut OpenScreen,
    viewport: RectI,
    pos: PointI,
    result: &mut ShellResult,
) -> bool {
    let popup_ids: Vec<(WidgetId, RectI)> = screen
        .tree
        .arena()
        .iter()
        .filter_map(|w| {
            if !is_popup_interactive(&screen.tree, w.id) {
                return None;
            }
            let is_open_dd = screen
                .tree
                .drop_down_list(w.id)
                .is_some_and(|dd| dd.expanded && !dd.items.is_empty());
            let is_open_menu = screen
                .tree
                .popup_button_menu(w.id)
                .is_some_and(|m| m.open && !m.items.is_empty());
            (is_open_dd || is_open_menu).then_some((w.id, w.absolute))
        })
        .collect();

    for (id, bounds) in popup_ids.into_iter().rev() {
        if let Some(dd) = screen.tree.drop_down_list_mut(id) {
            if dd.expanded && dd.select_at_in(bounds, viewport, pos).is_some() {
                result.redraw = true;
                result.consumed = true;
                return true;
            }
        }
        if let Some(menu) = screen.tree.popup_button_menu_mut(id) {
            if menu.open {
                if let Some(idx) = menu.hit_test_in(bounds, viewport, pos) {
                    if let Some(item) = menu.items.get(idx) {
                        if item.enabled {
                            if let Some(action) = &item.action {
                                result.actions.push(UiAction::RunScript(action.clone()));
                            }
                        }
                    }
                    result.redraw = true;
                    result.consumed = true;
                    return true;
                }
            }
        }
    }
    false
}

fn handle_widget_models(
    screen: &mut OpenScreen,
    event: &UiEvent,
    pos: PointI,
    metrics: &dyn TextMetrics,
    dims: Option<&std::cell::RefCell<Box<dyn SpriteDimensions>>>,
    result: &mut ShellResult,
) {
    if matches!(event, UiEvent::MouseMove { .. }) {
        let next = hit_test_tree(&screen.tree, pos, dims).and_then(|id| {
            let widget = screen.tree.widget(id)?;
            if behavior_for(&widget.class) != Behavior::RichText {
                return None;
            }
            let rich = rich_text_spec(widget)?;
            let style = text_spec(widget)?;
            rich.link_hit_at(widget.absolute, &style, metrics, None, pos)
                .map(|(rect, target)| (id, rect, target.clone()))
        });
        if screen.hovered_rich_link != next {
            screen.hovered_rich_link = next;
            result.redraw = true;
        }
        return;
    }
    if let UiEvent::MouseDown {
        button: MouseButton::Left,
        ..
    } = event
    {
        // 1. Dropdown headers (collapsed or clicking header to collapse), after open popups/buttons.
        if screen.buttons.pressed().is_none() {
            let dropdown_ids: Vec<(WidgetId, RectI, RectI)> = screen
                .tree
                .arena()
                .iter()
                .filter_map(|w| {
                    if !is_widget_model_ready(&screen.tree, w.id) {
                        return None;
                    }
                    screen
                        .tree
                        .drop_down_list(w.id)
                        .map(|_| (w.id, w.absolute, w.clip))
                })
                .collect();
            for (id, bounds, clip) in dropdown_ids.into_iter().rev() {
                if clip.contains(pos) && bounds.contains(pos) {
                    if let Some(dd) = screen.tree.drop_down_list_mut(id) {
                        dd.toggle();
                        result.redraw = true;
                        result.consumed = true;
                        return;
                    }
                }
            }
        }

        // 2. Lists & TreeLists & RichText interactive links via hit_test.
        if let Some(hit) = hit_test_tree(&screen.tree, pos, dims) {
            let Some((class, bounds)) = screen
                .tree
                .widget(hit)
                .map(|w| (w.class.clone(), w.absolute))
            else {
                return;
            };
            if let Some(list) = screen.tree.list_model_mut(hit) {
                if let Some(row) = list
                    .visible_rows(bounds)
                    .into_iter()
                    .find(|r| r.rect.contains(pos))
                {
                    list.select(row.index);
                    result.redraw = true;
                    result.consumed = true;
                    return;
                }
            }
            if let Some(tree_list) = screen.tree.tree_list_mut(hit) {
                if let Some(row) = tree_list
                    .visible_rows(bounds)
                    .into_iter()
                    .find(|r| r.rect.contains(pos))
                {
                    tree_list.select(row.index);
                    tree_list.toggle_expand(row.index, bounds.height);
                    result.redraw = true;
                    result.consumed = true;
                    return;
                }
            }
            if behavior_for(&class) == Behavior::RichText {
                if let Some(widget) = screen.tree.widget(hit) {
                    if let (Some(rich), Some(style)) = (rich_text_spec(widget), text_spec(widget)) {
                        if let Some((_, target)) =
                            rich.link_hit_at(bounds, &style, metrics, None, pos)
                        {
                            result
                                .actions
                                .push(UiAction::RunScript(link_target_script(target)));
                            result.consumed = true;
                        }
                    }
                }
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

/// Widget under the cursor with a dynamic, static, or rich link tooltip.
fn tip_target(
    screen: &OpenScreen,
    point: Option<PointI>,
    last_cursor: Option<PointI>,
    dynamic_tip: Option<&DynamicTooltipFn>,
    dims: Option<&std::cell::RefCell<Box<dyn SpriteDimensions>>>,
) -> Option<WidgetId> {
    let cursor = point.or(last_cursor);
    if let (Some(resolver), Some(pt)) = (dynamic_tip, cursor) {
        if let Some(hit) = hit_test_tree(&screen.tree, pt, dims) {
            let ctx = tooltip_context(screen, hit, pt);
            if resolver(screen, hit, ctx).is_some_and(|text| !text.trim().is_empty()) {
                return Some(hit);
            }
        }
    }
    if let Some(hovered) = screen.buttons.hovered_with_tip(&screen.tree) {
        return Some(hovered);
    }
    let point = cursor?;
    let has_tip = |id: &WidgetId| {
        screen
            .tree
            .widget(*id)
            .map(|widget| tip_text(widget).is_some())
            .unwrap_or(false)
    };
    hit_test_tree(&screen.tree, point, dims)
        .filter(has_tip)
        .or_else(|| screen.hovered_rich_link().map(|(id, _, _)| id))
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
