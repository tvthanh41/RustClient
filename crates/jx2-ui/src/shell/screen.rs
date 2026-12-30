use crate::event::UiAction;
use crate::geometry::{PointI, RectI};
use crate::interaction::ButtonInteraction;
use crate::render::SpriteDimensions;
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::edit::EditInteraction;
use crate::widgets::page_set::PageSetModel;
use crate::widgets::scroll::ScrollInteraction;
use crate::widgets::{
    DropDownListModel, EffectViewState, ListModel, ModelViewState, PopupButtonMenuModel,
    ProgressState, TreeListModel,
};

use super::modal::ScreenId;

/// Stacking layer for an open screen in [`DawnUiShell`](super::DawnUiShell).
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

/// Hover context passed to [`DynamicTooltipFn`] for cell/slot-aware widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooltipContext {
    pub cursor: PointI,
    pub matrix_cell: Option<(usize, usize)>,
    pub object_box_slot: Option<usize>,
}

/// Optional dynamic tooltip resolver queried per hovered widget and [`TooltipContext`].
pub type DynamicTooltipFn = Box<dyn Fn(&OpenScreen, WidgetId, TooltipContext) -> Option<String>>;

/// Binds a [`PageSetModel`] to its ordered page [`WidgetId`]s inside an [`OpenScreen`].
#[derive(Debug, Clone)]
pub struct PageSetBinding {
    pub widget: WidgetId,
    pub model: PageSetModel,
    pub page_widgets: Vec<WidgetId>,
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
    /// Registered page-set bindings toggled on [`UiAction::PageChanged`].
    pub(crate) page_sets: Vec<PageSetBinding>,
    /// Caret có hiện ở lượt `tick` trước (để phát hiện đảo pha).
    pub(super) caret_visible: bool,
    pub(super) hovered_rich_link: Option<(WidgetId, RectI, jx2_text::LinkTarget)>,
}

impl OpenScreen {
    pub fn hovered_rich_link(&self) -> Option<(WidgetId, RectI, &jx2_text::LinkTarget)> {
        self.hovered_rich_link
            .as_ref()
            .map(|(id, rect, target)| (*id, *rect, target))
    }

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

    /// Sets the `Value` frame on a `KWndValueImage` (`image_spec` reads `Value`).
    /// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§1.1 #35).
    pub fn set_value_image_frame(&mut self, id: WidgetId, frame: u16) -> bool {
        let Some(widget) = self.tree.widget_mut(id) else {
            return false;
        };
        if widget.class != crate::layout::WndClass::WndValueImage {
            return false;
        }
        widget
            .props
            .insert("Value", crate::layout::RawValue::text(frame.to_string()));
        true
    }

    /// Stores the logical slot index associated with a `WndObjectBox` widget in this screen.
    pub fn set_object_box_slot(&mut self, id: WidgetId, slot: usize) {
        self.tree.set_object_box_slot(id, slot);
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

    /// Registers a `PageSetModel` for `set_widget` with ordered child `page_widgets` and syncs visibility.
    pub fn register_page_set(
        &mut self,
        set_widget: WidgetId,
        page_widgets: Vec<WidgetId>,
    ) -> usize {
        let mut model = PageSetModel::new();
        for (idx, _) in page_widgets.iter().enumerate() {
            model.add_page(idx as u32);
        }
        self.page_sets.push(PageSetBinding {
            widget: set_widget,
            model,
            page_widgets,
        });
        self.sync_page_sets();
        self.page_sets.len() - 1
    }

    /// Registered page-set bindings on this screen.
    pub fn page_sets(&self) -> &[PageSetBinding] {
        &self.page_sets
    }

    /// Activates page `index` on the first registered page set (or matching `set_widget`) and syncs `HIDDEN`.
    pub fn activate_page(&mut self, index: usize) -> Option<UiAction> {
        let mut emitted = None;
        for binding in &mut self.page_sets {
            if let Some(action) = binding.model.activate(index) {
                emitted = Some(action);
                break;
            }
        }
        if emitted.is_some() {
            self.sync_page_sets();
        }
        emitted
    }

    /// Synchronizes `WidgetFlags::HIDDEN` for all registered page sets on this screen.
    pub fn sync_page_sets(&mut self) -> bool {
        let mut changed = false;
        for binding in &self.page_sets {
            for (idx, &wid) in binding.page_widgets.iter().enumerate() {
                let hide = !binding.model.is_visible(idx);
                if let Some(w) = self.tree.widget_mut(wid) {
                    if w.flags.contains(WidgetFlags::HIDDEN) != hide {
                        w.flags.set(WidgetFlags::HIDDEN, hide);
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.tree.reflow();
        }
        changed
    }

    pub fn set_scroll_offset(&mut self, id: WidgetId, offset: (i32, i32)) {
        self.tree.set_scroll_offset(id, offset);
    }

    pub fn set_progress(&mut self, id: WidgetId, state: ProgressState) {
        self.tree.set_progress_state(id, state);
    }

    pub fn set_model_view(&mut self, id: WidgetId, state: ModelViewState) {
        self.tree.set_model_view_state(id, state);
    }

    pub fn set_effect_view(&mut self, id: WidgetId, state: EffectViewState) {
        self.tree.set_effect_view_state(id, state);
    }

    pub fn set_list_model(&mut self, id: WidgetId, model: ListModel) {
        self.tree.set_list_model(id, model);
    }

    pub fn set_drop_down_list(&mut self, id: WidgetId, model: DropDownListModel) {
        self.tree.set_drop_down_list(id, model);
    }

    pub fn set_popup_button_menu(&mut self, id: WidgetId, model: PopupButtonMenuModel) {
        self.tree.set_popup_button_menu(id, model);
    }

    pub fn set_tree_list(&mut self, id: WidgetId, model: TreeListModel) {
        self.tree.set_tree_list(id, model);
    }
}
