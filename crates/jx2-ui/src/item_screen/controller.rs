use super::binding::{
    apply_f3_tab_gating, hide_widget_by_name, set_f3_attr2_open, set_widget_class_and_script,
};
use super::constants::SCRIPT_F3_TABS;
use super::f3_tab0::{append_f3_elements, append_f3_exp_labels, append_f3_identity};
use super::f3_tab1_base::append_f3_tab1_base_info;
use super::f3_tab2_pet::append_f3_tab2_pet_info;
use super::f3_tab3_4_social::{append_f3_tab3_master_prentice_info, append_f3_tab4_marriage_info};
use super::geometry::{
    confirmed_item_at, confirmed_placed_at, equipment_slot_widget_id, inventory_cell_rect_for_page,
    inventory_grid_info_for_page,
};
use super::stat_alloc::f3_stat_accepts_input;
use super::tooltip::TOOLTIP_FONT;
use super::{
    build_item_tooltip_lines_for_session, draw_item_tooltip_lines, equipment_slot_rect,
    is_f3_screen_hash, is_f4_screen_hash, topmost_item_screen, StatAllocationAction,
    StatAllocationDraft, EXT_BAG_BASE_ROW, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH,
    INVENTORY_GRID_COLS, INVENTORY_GRID_ROWS, LEGACY_F3_FRAME_HASH, LEGACY_F4_EXT_BAG_HASH,
    LEGACY_F4_INVENTORY_HASH, SCRIPT_F3_CLOSE_ATTR2, SCRIPT_F3_OPEN_ATTR2,
};
use crate::drag_drop::DRAG_THRESHOLD;
use crate::event::{Modifiers, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::layout::{RawValue, WndClass};
use crate::render::draw_list::{
    append_solid_box, DrawItem, DrawList, SpriteKey, UiQuad, UiTextCmd,
};
use crate::shell::modal::ScreenId;
use crate::shell::{DawnUiShell, OpenScreen, ShellResult};
use crate::tree::{WidgetFlags, WidgetId};
use crate::widgets::{TextMetrics, TooltipManager};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{CombatAction, CombatInputOutcome, CombatInputRouter, GameSession};
use jx2_item::{
    EquipRequirements, EquipmentSlot, InventoryLocation, ItemAttributeTables, ItemTemplate,
    ROOM_BAG, ROOM_EQUIP,
};
use jx2_render::coords::IsometricCamera;
use std::sync::Arc;

/// Per-frame input context passed to [`ItemScreenController::handle_input`].
#[derive(Debug, Clone, Copy)]
pub struct ItemScreenInput<'a> {
    pub event: &'a InputEvent,
    pub modifiers: Modifiers,
    pub cursor: PointI,
    pub now_ms: u32,
    pub equip_requirements: Option<EquipRequirements>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingPress {
    screen_id: ScreenId,
    source: InventoryLocation,
    item_id: u32,
    origin: PointI,
}

const FALLBACK_ITEM_MARKER_TINT: [u8; 4] = [208, 176, 96, 255];

/// Controller routing F3/F4 hotkeys, item hover tooltips, and drag-and-drop move intents.
#[derive(Debug)]
pub struct ItemScreenController {
    primary_room: u8,
    ext_bag_page: usize,
    active_f3_tab: u8,
    f3_master_prentice_enabled: bool,
    f3_marriage_enabled: bool,
    tooltips: TooltipManager<(ScreenId, InventoryLocation, u32)>,
    active_press: Option<PendingPress>,
    last_cursor: Option<PointI>,
    pub(super) stat_draft: StatAllocationDraft,
    pub(super) pending_stat_action: StatAllocationAction,
    pub(super) shift_bulk_input: String,
    pub(super) title_dropdown_open: bool,
    pub(super) selected_f3_pet_slot: Option<usize>,
}

impl ItemScreenController {
    /// Creates a controller bound to `primary_room` for the F4 inventory grid.
    pub fn new(primary_room: u8) -> Self {
        Self {
            primary_room,
            ext_bag_page: 0,
            active_f3_tab: 0,
            f3_master_prentice_enabled: false,
            f3_marriage_enabled: false,
            tooltips: TooltipManager::default(),
            active_press: None,
            last_cursor: None,
            stat_draft: StatAllocationDraft::default(),
            pending_stat_action: StatAllocationAction::None,
            shift_bulk_input: String::new(),
            title_dropdown_open: false,
            selected_f3_pet_slot: None,
        }
    }

    /// Returns the currently active legacy F3 tab index (`0..=4`).
    pub fn active_f3_tab(&self) -> u8 {
        self.active_f3_tab
    }

    /// Sets whether F3 Tab 3 (`Sư đồ`) is enabled, updating `BtnInfoPad_3` gating on `screen`.
    pub fn set_f3_master_prentice_enabled(
        &mut self,
        screen: Option<&mut OpenScreen>,
        enabled: bool,
    ) {
        self.f3_master_prentice_enabled = enabled;
        self.refresh_f3_tab_gating(screen, 3, enabled);
    }

    /// Returns whether F3 Tab 4 (`Kết hôn`) is enabled.
    pub fn f3_marriage_enabled(&self) -> bool {
        self.f3_marriage_enabled
    }

    /// Sets whether F3 Tab 4 (`Kết hôn`) is enabled, updating `BtnInfoPad_4` gating on `screen`.
    pub fn set_f3_marriage_enabled(&mut self, screen: Option<&mut OpenScreen>, enabled: bool) {
        self.f3_marriage_enabled = enabled;
        self.refresh_f3_tab_gating(screen, 4, enabled);
    }

    fn refresh_f3_tab_gating(
        &mut self,
        screen: Option<&mut OpenScreen>,
        gated_tab: u8,
        enabled: bool,
    ) {
        let was_gated_tab = self.active_f3_tab == gated_tab;
        if !enabled && was_gated_tab {
            self.active_f3_tab = 0;
        }
        if let Some(screen) = screen {
            if screen.hash == LEGACY_F3_FRAME_HASH {
                apply_f3_tab_gating(
                    screen,
                    self.f3_master_prentice_enabled,
                    self.f3_marriage_enabled,
                );
                if !enabled && was_gated_tab {
                    self.set_f3_tab(screen, 0);
                }
            }
        }
    }

    /// Switches the active legacy F3 tab (`0..=4`), toggling `BtnInfoPad_0..4` check states,
    /// `WndTitle` text from the active pad's `$WndTitle`, and Tab 0 vs `TabPage_1..4` visibility.
    pub fn set_f3_tab(&mut self, screen: &mut OpenScreen, tab: u8) {
        let mut tab = tab.min(4);
        if (tab == 3 && !self.f3_master_prentice_enabled) || (tab == 4 && !self.f3_marriage_enabled)
        {
            tab = 0;
        }
        self.active_f3_tab = tab;
        if tab != 0 {
            self.stat_draft.shift_bulk_stat = None;
            self.shift_bulk_input.clear();
            hide_widget_by_name(screen, "AttributePad2");
        }
        if tab != 1 {
            self.set_title_dropdown_open(screen, false);
        }
        if screen.hash != LEGACY_F3_FRAME_HASH {
            return;
        }
        for (i, script) in SCRIPT_F3_TABS.iter().enumerate() {
            let name = format!("BtnInfoPad_{i}");
            set_widget_class_and_script(screen, &name, WndClass::WndLabeledBtn, Some(script));
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.remove(WidgetFlags::DISABLED);
                }
                screen.set_button_checked(id, i as u8 == tab);
            }
        }
        apply_f3_tab_gating(
            screen,
            self.f3_master_prentice_enabled,
            self.f3_marriage_enabled,
        );
        let show_tab0 = tab == 0;
        let attr2_open = show_tab0
            && screen
                .tree
                .find("AttributePad2")
                .and_then(|id| screen.tree.widget(id))
                .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN));
        for name in [
            "Main",
            "AttributePad",
            "LevelUpBtn",
            "LevelUpFairBtn",
            "btnLeftPearl",
        ] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !show_tab0);
                }
            }
        }
        set_f3_attr2_open(screen, show_tab0, attr2_open);
        for idx in (0..=12).chain(17..=28) {
            let name = format!("Obj_{idx}");
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, !show_tab0);
                }
            }
        }
        for idx in 1..=4u8 {
            let name = format!("TabPage_{idx}");
            if let Some(id) = screen.tree.find(&name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(WidgetFlags::HIDDEN, idx != tab);
                }
            }
        }
        let tab_root_name = match tab {
            0 => "Main",
            1 => "TabPage_1",
            2 => "TabPage_2",
            3 => "TabPage_3",
            _ => "TabPage_4",
        };
        let active_title = screen
            .tree
            .find(tab_root_name)
            .and_then(|id| screen.tree.widget(id))
            .and_then(|w| w.props.get_text("$WndTitle"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(title) = active_title {
            if let Some(id) = screen.tree.find("WndTitle") {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Text", RawValue::text(title));
                }
            }
        }
    }

    /// Returns the currently selected F4 inventory room ID.
    pub fn primary_room(&self) -> u8 {
        self.primary_room
    }

    /// Returns the currently hovered item target, if any.
    pub fn hovered_item(&self) -> Option<(ScreenId, InventoryLocation, u32)> {
        self.tooltips.hovered()
    }

    /// Returns the item target whose delayed tooltip is visible at `now_ms`.
    pub fn visible_tooltip(&self, now_ms: u32) -> Option<(ScreenId, InventoryLocation, u32)> {
        self.tooltips.visible(now_ms)
    }

    /// Switches the F4 primary room to a configured `5×12` room, rejecting `ROOM_EQUIP`.
    pub fn select_bag_room(&mut self, session: &GameSession, room: u8) -> bool {
        if room == ROOM_EQUIP {
            return false;
        }
        let Some(view) = session.inventory().and_then(|inv| inv.room_view(room)) else {
            return false;
        };
        if u16::from(view.width) != INVENTORY_GRID_COLS
            || u16::from(view.height) != INVENTORY_GRID_ROWS
        {
            return false;
        }
        if self.primary_room != room {
            self.primary_room = room;
            self.ext_bag_page = 0;
            self.tooltips.hide();
            self.active_press = None;
        }
        true
    }

    /// Total ext-bag pages (`KUiExBag` `0x006ff005..0x006ff058`; `core-ui-stage2-integration-closure.md` §6).
    #[must_use]
    pub fn ext_bag_pages(&self, session: &GameSession, visible_rows: usize) -> usize {
        let rows = visible_rows.max(1);
        session
            .inventory()
            .and_then(|inv| inv.room_view(self.primary_room))
            .map(|v| {
                usize::from(v.height)
                    .saturating_sub(usize::from(EXT_BAG_BASE_ROW))
                    .div_ceil(rows)
                    .max(1)
            })
            .unwrap_or(1)
    }

    pub fn step_ext_bag_page(&mut self, delta: isize, pages: usize) -> bool {
        let next = (self.ext_bag_page as isize + delta).clamp(0, pages.saturating_sub(1) as isize)
            as usize;
        let changed = next != self.ext_bag_page;
        self.ext_bag_page = next;
        changed
    }

    #[must_use]
    pub fn ext_bag_page(&self) -> usize {
        self.ext_bag_page
    }

    /// Routes F3, F4 and item pointer intents for the app host.
    pub fn handle_input(
        &mut self,
        shell: &mut DawnUiShell,
        session: &mut GameSession,
        router: &CombatInputRouter,
        camera: &IsometricCamera,
        metrics: &dyn TextMetrics,
        input: ItemScreenInput<'_>,
    ) -> ShellResult {
        let ui_event =
            UiEvent::from_input_with_modifiers(input.event, input.cursor, input.modifiers);
        let pointer = ui_event
            .as_ref()
            .and_then(UiEvent::position)
            .unwrap_or(input.cursor);

        if matches!(input.event, InputEvent::WindowFocusChanged(false)) {
            let mut result = match &ui_event {
                Some(ev) => shell.handle_with(ev, input.now_ms, metrics),
                None => ShellResult::default(),
            };
            let prev_hover = self.tooltips.hovered();
            self.tooltips.hide();
            self.active_press = None;
            self.last_cursor = None;
            self.stat_draft.shift_bulk_stat = None;
            self.shift_bulk_input.clear();
            result.redraw |= prev_hover != self.tooltips.hovered();
            return result;
        }
        self.last_cursor = Some(pointer);

        // Intercept bulk key/char input before shell.handle_with so SmartEsc cannot close F3.
        if self.stat_draft.shift_bulk_stat.is_some() {
            if !f3_stat_accepts_input(shell) {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
            } else if let Some(result) = self.handle_shift_bulk_input(session, input.event) {
                return result;
            }
        }

        let mut result = match &ui_event {
            Some(ev) => shell.handle_with(ev, input.now_ms, metrics),
            None => ShellResult::default(),
        };

        self.handle_attr2_scripts(shell, &mut result);
        self.handle_screen_hotkeys(shell, session, router, camera, input, &mut result);
        self.handle_item_pointer(shell, session, pointer, input, &mut result);
        if self
            .active_press
            .is_some_and(|press| !shell.accepts_input(press.screen_id))
        {
            self.active_press = None;
        }

        let hit = if self.active_press.is_some() {
            None
        } else {
            self.item_hit_at(shell, session, pointer)
        };
        let prev_hover = self.tooltips.hovered();
        self.tooltips.update(hit, input.now_ms);
        result.redraw |= prev_hover != self.tooltips.hovered();

        result
    }

    fn handle_attr2_scripts(&self, shell: &mut DawnUiShell, result: &mut ShellResult) {
        if result
            .scripts
            .iter()
            .any(|s| s == SCRIPT_F3_OPEN_ATTR2 || s == SCRIPT_F3_CLOSE_ATTR2)
        {
            let mut open_attr2 = None;
            result.scripts.retain(|s| {
                if s == SCRIPT_F3_OPEN_ATTR2 {
                    open_attr2 = Some(true);
                    false
                } else if s == SCRIPT_F3_CLOSE_ATTR2 {
                    open_attr2 = Some(false);
                    false
                } else {
                    true
                }
            });
            if let Some(show) = open_attr2 {
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                {
                    set_f3_attr2_open(screen, self.active_f3_tab == 0, show);
                }
                result.consumed = true;
                result.redraw = true;
            }
        }
    }
    fn handle_screen_hotkeys(
        &mut self,
        shell: &mut DawnUiShell,
        session: &mut GameSession,
        router: &CombatInputRouter,
        camera: &IsometricCamera,
        input: ItemScreenInput<'_>,
        result: &mut ShellResult,
    ) {
        if matches!(
            input.event,
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. }
        ) {
            if let Some(action @ CombatAction::OpenScreen(3 | 4)) =
                router.route(input.event, input.modifiers, result.consumed)
            {
                if let CombatInputOutcome::ScreenRequested(screen) =
                    session.handle_combat_action(action, camera, None, None)
                {
                    let hash = match screen {
                        3 => {
                            if shell.loader().by_hash(LEGACY_F3_FRAME_HASH).is_some() {
                                LEGACY_F3_FRAME_HASH
                            } else {
                                F3_EQUIPMENT_HASH
                            }
                        }
                        4 => {
                            if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                                LEGACY_F4_INVENTORY_HASH
                            } else {
                                F4_INVENTORY_HASH
                            }
                        }
                        _ => unreachable!(),
                    };
                    if shell.open(hash) {
                        if hash == LEGACY_F3_FRAME_HASH {
                            self.active_f3_tab = 0;
                        }
                        result.opened = Some(hash);
                        result.redraw = true;
                        result.consumed = true;
                    }
                }
            }
        }
    }
    fn handle_item_pointer(
        &mut self,
        shell: &mut DawnUiShell,
        session: &mut GameSession,
        pointer: PointI,
        input: ItemScreenInput<'_>,
        result: &mut ShellResult,
    ) {
        match input.event {
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                if self.handle_f3_stat_click(shell, session, pointer, input.modifiers)
                    || self.handle_f3_tab2_pet_click(shell, session, pointer, result)
                {
                    self.active_press = None;
                    result.consumed = true;
                    result.redraw = true;
                } else if let Some((screen_id, source, item_id)) =
                    self.item_hit_at(shell, session, pointer)
                {
                    self.active_press = Some(PendingPress {
                        screen_id,
                        source,
                        item_id,
                        origin: pointer,
                    });
                    result.consumed = true;
                } else {
                    self.active_press = None;
                }
            }
            InputEvent::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                if let Some(press) = self.active_press.take() {
                    let dx = (pointer.x - press.origin.x).abs();
                    let dy = (pointer.y - press.origin.y).abs();
                    if (dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD)
                        && shell.accepts_input(press.screen_id)
                        && confirmed_item_at(session, press.source) == Some(press.item_id)
                    {
                        if let Some((_, target)) = self.location_at(shell, pointer) {
                            if target != press.source {
                                let requirements = if target.room == ROOM_EQUIP {
                                    input.equip_requirements.unwrap_or_else(|| {
                                        session.evaluate_equip_requirements(
                                            press.item_id,
                                            EquipmentSlot::new(target.y),
                                        )
                                    })
                                } else {
                                    EquipRequirements::Unknown
                                };
                                let _ =
                                    session.request_item_move(press.item_id, target, requirements);
                                result.consumed = true;
                            }
                        }
                    }
                }
            }
            InputEvent::MouseUp {
                button: MouseButton::Right,
                ..
            } if self.active_press.is_none() && !input.modifiers.shift => {
                if let Some((_, loc, item_id)) = self.item_hit_at(shell, session, pointer) {
                    if loc.room == ROOM_BAG
                        && topmost_item_screen(shell, pointer)
                            .is_some_and(|screen| is_f4_screen_hash(screen.hash))
                        && session.request_use_bag_item(item_id)
                    {
                        result.redraw = true;
                    }
                }
            }
            _ => {}
        }
    }
    /// Builds the combined UI draw list with F4 bag cells, F3 equipment slots, and delayed item tooltips.
    pub fn draw_list(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> DrawList {
        self.draw_list_with_screen_overlay(shell, session, tables, now_ms, metrics, |_, _| {})
    }

    /// Builds the combined UI draw list, invoking `overlay` once per open screen in shell z-order.
    pub fn draw_list_with_screen_overlay(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        mut overlay: impl FnMut(&OpenScreen, &mut DrawList),
    ) -> DrawList {
        let mut list = shell.draw_list_with_overlays(now_ms, metrics, |screen, part| {
            if is_f4_screen_hash(screen.hash) {
                self.draw_f4_overlay(screen, part, session);
            } else if is_f3_screen_hash(screen.hash) {
                self.draw_f3_overlay(screen, part, session, metrics);
                self.append_f3_character_stats(screen, session, part);
                self.append_f3_stat_allocation(screen, session, part);
            }
            overlay(screen, part);
        });
        self.append_item_tooltip(&mut list, shell, session, tables, now_ms, metrics);
        list
    }

    fn draw_f4_overlay(&self, screen: &OpenScreen, part: &mut DrawList, session: &GameSession) {
        prepend_item_panel_background(screen, part);
        let Some((_, _, base_rows)) = inventory_grid_info_for_page(&screen.tree, screen.hash, 0)
        else {
            return;
        };
        let pages = if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            self.ext_bag_pages(session, usize::from(base_rows))
        } else {
            1
        };
        let page = if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            self.ext_bag_page.min(pages.saturating_sub(1))
        } else {
            0
        };
        let Some((grid_id, y_offset, visible_rows)) =
            inventory_grid_info_for_page(&screen.tree, screen.hash, page)
        else {
            return;
        };
        let Some(grid_widget) = screen.tree.widget(grid_id) else {
            return;
        };
        if grid_widget.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }
        let Some(view) = session
            .inventory()
            .and_then(|inv| inv.room_view(self.primary_room))
        else {
            return;
        };
        let catalog = session.item_catalog();

        let y_end = y_offset
            .saturating_add(visible_rows)
            .min(u16::from(view.height));
        for y in y_offset..y_end {
            for x in 0..u16::from(view.width) {
                let idx = usize::from(y) * usize::from(view.width) + usize::from(x);
                let Some(placed) = view.cells.get(idx).copied().flatten() else {
                    continue;
                };
                let Some(dst) = inventory_cell_rect_for_page(&screen.tree, screen.hash, x, y, page)
                else {
                    continue;
                };
                let template = catalog.and_then(|c| c.get(placed.item.key));
                push_item_marker_quad(part, grid_id, dst, template);

                if let Some(qty) = placed.item.quantity() {
                    part.items.push(DrawItem::Text(UiTextCmd {
                        widget: grid_id,
                        text: Arc::from(qty.get().to_string()),
                        font: TOOLTIP_FONT,
                        color: [255, 255, 255],
                        border: Some([0, 0, 0]),
                        rect: dst,
                        h_align: 2,
                        v_align: 2,
                        multiline: false,
                        row_space: 0,
                        scissor: dst,
                    }));
                    part.stats.texts += 1;
                }
            }
        }

        if screen.hash == LEGACY_F4_INVENTORY_HASH {
            let mut seen_ids = std::collections::HashSet::new();
            let mut carry_weight: i64 = 0;
            for placed in view.cells.iter().flatten() {
                if !seen_ids.insert(placed.item.id) {
                    continue;
                }
                let unit_weight = catalog
                    .and_then(|c| c.get(placed.item.key))
                    .and_then(|t| t.weight())
                    .unwrap_or(0)
                    .max(0);
                let qty = i64::from(placed.item.quantity().map_or(1, |q| q.get()));
                carry_weight += i64::from(unit_weight) * qty;
            }
            Self::draw_inventory_fields(screen, part, session, carry_weight);
        } else if screen.hash == F4_INVENTORY_HASH {
            Self::draw_free_cells(screen, part, grid_widget, view.free_cells());
        } else if screen.hash == LEGACY_F4_EXT_BAG_HASH {
            Self::draw_page_label(screen, part, page, pages);
        }
    }
    fn draw_inventory_fields(
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        carry_weight: i64,
    ) {
        let denom = session.silver_ledger().bag_denomination();
        // See docs/evidence/f4-inventory-coin-and-currency-display.md §2.
        let ib_gold_coin = session.local_ib_gold_coin();
        let jin_juan = session.quest_store().task_value(3138);
        let yin_juan = session.quest_store().task_value(3139);
        // See docs/evidence/core-ui-stage2-integration-closure.md (§6, attr[0x17]).
        let max_carry_weight = session.max_carry_weight().unwrap_or(0).max(0);
        let weight_text = if max_carry_weight > 0 {
            format!("{carry_weight}/{max_carry_weight}")
        } else {
            carry_weight.to_string()
        };
        let fields = [
            ("TxtWeight", weight_text, false, [190, 190, 190], 0u8, 0u8),
            (
                "TxtGold",
                denom.gold.to_string(),
                false,
                [255, 188, 0],
                2u8,
                0u8,
            ),
            (
                "TxtSilver",
                denom.silver.to_string(),
                false,
                [255, 255, 255],
                2u8,
                0u8,
            ),
            (
                "TxtCopper",
                denom.copper.to_string(),
                false,
                [167, 203, 140],
                2u8,
                0u8,
            ),
            (
                "txtLowYinPiao",
                ib_gold_coin.to_string(),
                true,
                [40, 245, 230],
                0u8,
                1u8,
            ),
            (
                "txtJinJuan",
                jin_juan.to_string(),
                true,
                [40, 245, 230],
                0u8,
                1u8,
            ),
            (
                "txtYinJuan",
                yin_juan.to_string(),
                true,
                [40, 245, 230],
                0u8,
                1u8,
            ),
        ];
        for (name, value, is_prefix, fallback_color, fallback_h_align, fallback_v_align) in fields {
            let Some(wid) = screen.tree.find(name) else {
                continue;
            };
            let Some(w) = screen.tree.widget(wid) else {
                continue;
            };
            let scissor = w.absolute.intersect(&w.clip);
            if scissor.is_empty() {
                continue;
            }
            let text = if is_prefix {
                match w.props.get_text("$PrefixText") {
                    Some(prefix) if !prefix.is_empty() => {
                        // KWndTextPrefix::BuildPrefix uses one ASCII space (0x0068aa69).
                        if prefix.ends_with(' ') {
                            format!("{prefix}{value}")
                        } else {
                            format!("{prefix} {value}")
                        }
                    }
                    _ => value,
                }
            } else {
                value
            };
            let font = w
                .props
                .get_i32("Font")
                .map(|v| v.clamp(1, 200) as u16)
                .unwrap_or(12);
            let color = w.props.get_color("Color").unwrap_or(fallback_color);
            let border = Some(w.props.get_color("BorderColor").unwrap_or([0, 0, 0]));
            let h_align = w
                .props
                .get_i32("HAlign")
                .map(|v| v.clamp(0, 2) as u8)
                .unwrap_or(fallback_h_align);
            let v_align = w
                .props
                .get_i32("VAlign")
                .map(|v| v.clamp(0, 2) as u8)
                .unwrap_or(fallback_v_align);
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: wid,
                text: Arc::from(text),
                font,
                color,
                border,
                rect: w.absolute,
                h_align,
                v_align,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }
    fn draw_free_cells(
        screen: &OpenScreen,
        part: &mut DrawList,
        grid_widget: &crate::tree::Widget,
        free_cells: usize,
    ) {
        if let Some(main_widget) = screen.tree.widget(screen.root) {
            let label_rect = RectI::new(
                grid_widget.absolute.x,
                grid_widget.absolute.bottom(),
                grid_widget.absolute.width,
                (main_widget.absolute.bottom() - grid_widget.absolute.bottom()).max(12),
            )
            .intersect(&main_widget.clip);
            if !label_rect.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: screen.root,
                    text: Arc::from(format!("Free: {}", free_cells)),
                    font: TOOLTIP_FONT,
                    color: [220, 220, 220],
                    border: None,
                    rect: label_rect,
                    h_align: 0,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor: label_rect,
                }));
                part.stats.texts += 1;
            }
        }
    }
    fn draw_page_label(screen: &OpenScreen, part: &mut DrawList, page: usize, pages: usize) {
        let label = format!("{}/{}", page + 1, pages);
        if let Some((wid, w)) = screen
            .tree
            .find("TxtPageIndex")
            .and_then(|wid| screen.tree.widget(wid).map(|w| (wid, w)))
        {
            let scissor = w.absolute.intersect(&w.clip);
            if !scissor.is_empty() {
                part.items.push(DrawItem::Text(UiTextCmd {
                    widget: wid,
                    text: Arc::from(label),
                    font: 12,
                    color: [255, 255, 255],
                    border: Some([0, 0, 0]),
                    rect: w.absolute,
                    h_align: 1,
                    v_align: 1,
                    multiline: false,
                    row_space: 0,
                    scissor,
                }));
                part.stats.texts += 1;
            }
        }
    }
    fn draw_f3_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        metrics: &dyn TextMetrics,
    ) {
        prepend_item_panel_background(screen, part);
        if has_legacy_image(screen) {
            append_f3_identity(screen, part, session);
            if self.active_f3_tab == 1 {
                append_f3_tab1_base_info(screen, part, session, metrics, self.title_dropdown_open);
                return;
            }
            if self.active_f3_tab == 2 {
                append_f3_tab2_pet_info(screen, part, session, self.selected_f3_pet_slot);
                return;
            }
            if self.active_f3_tab == 3 {
                append_f3_tab3_master_prentice_info(screen, part, session);
                return;
            }
            if self.active_f3_tab == 4 {
                append_f3_tab4_marriage_info(screen, part, session);
                return;
            }
            if self.active_f3_tab != 0 {
                return;
            }
            append_f3_exp_labels(screen, part, session);
            append_f3_elements(screen, part, session);
            self.append_f3_legacy_text_attrs(screen, part, session, metrics);
        }
        let Some(equip) = session.equipment_view() else {
            return;
        };
        let catalog = session.item_catalog();

        for (slot, placed) in equip.iter() {
            let Some(widget_id) = equipment_slot_widget_id(&screen.tree, slot) else {
                continue;
            };
            let Some(widget) = screen.tree.widget(widget_id) else {
                continue;
            };
            if widget.flags.contains(WidgetFlags::HIDDEN) {
                continue;
            }
            let Some(dst) = equipment_slot_rect(&screen.tree, slot) else {
                continue;
            };
            let template = catalog.and_then(|c| c.get(placed.item.key));
            push_item_marker_quad(part, widget_id, dst, template);
        }
    }

    fn append_item_tooltip(
        &self,
        list: &mut DrawList,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) {
        let Some((screen_id, loc, item_id)) = self.tooltips.visible(now_ms) else {
            return;
        };
        let Some(cursor) = self.last_cursor else {
            return;
        };
        let Some(screen) = shell.screens().iter().find(|s| s.id == screen_id) else {
            return;
        };
        if !shell.accepts_input(screen_id) {
            return;
        }
        if topmost_item_screen(shell, cursor).is_none_or(|top| top.id != screen_id) {
            return;
        }

        let Some((tooltip_widget, cell_rect)) = self.tooltip_anchor(screen, loc) else {
            return;
        };
        if !cell_rect.contains(cursor) {
            return;
        }

        let Some(placed) = confirmed_placed_at(session, loc) else {
            return;
        };
        if placed.item.id != item_id {
            return;
        }

        let lines = build_item_tooltip_lines_for_session(
            session,
            placed.item.key,
            Some(&placed.item),
            loc.room == ROOM_EQUIP,
            tables,
            None,
        );
        draw_item_tooltip_lines(
            list,
            tooltip_widget,
            cursor,
            shell.viewport(),
            &lines,
            [130, 140, 160, 255],
            metrics,
        );
    }
}

fn item_sprite_key(template: Option<&ItemTemplate>) -> SpriteKey {
    template
        .and_then(ItemTemplate::resource_path)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID)
}

pub(super) fn has_legacy_image(screen: &OpenScreen) -> bool {
    matches!(
        screen.hash,
        LEGACY_F3_FRAME_HASH | LEGACY_F4_INVENTORY_HASH | LEGACY_F4_EXT_BAG_HASH
    )
}

pub(super) fn widget_image_sprite(screen: &OpenScreen, name: &str) -> Option<SpriteKey> {
    let id = screen.tree.find(name)?;
    let path = screen.tree.widget(id)?.image_path()?;
    (!path.is_empty()).then(|| SpriteKey::from_path_bytes(path, 0))
}

fn prepend_item_panel_background(screen: &OpenScreen, part: &mut DrawList) {
    if has_legacy_image(screen) {
        return;
    }
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    let clip = root.absolute.intersect(&root.clip);
    if clip.is_empty() || root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let mut background = DrawList::default();
    let border = [104, 118, 142, 255];
    append_solid_box(
        &mut background,
        root.id,
        root.absolute,
        [20, 24, 34, 255],
        border,
        clip,
    );
    if screen.hash == F3_EQUIPMENT_HASH {
        for slot in screen.tree.arena().iter().filter(|widget| {
            widget.name.starts_with("EquipSlot") && !widget.flags.contains(WidgetFlags::HIDDEN)
        }) {
            let clip = slot.absolute.intersect(&slot.clip).intersect(&clip);
            if !clip.is_empty() {
                append_solid_box(
                    &mut background,
                    slot.id,
                    slot.absolute,
                    [12, 16, 24, 255],
                    border,
                    clip,
                );
            }
        }
    }
    part.items.splice(0..0, background.items);
    part.stats.quads += background.stats.quads;
}

fn push_item_marker_quad(
    part: &mut DrawList,
    widget: WidgetId,
    dst: RectI,
    template: Option<&ItemTemplate>,
) {
    let key = item_sprite_key(template);
    let tint = if key == SpriteKey::SOLID {
        FALLBACK_ITEM_MARKER_TINT
    } else {
        [255, 255, 255, 255]
    };
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key,
        dst,
        tint,
        scissor: dst,
        stretch: true,
        src: None,
    }));
    part.stats.quads += 1;
}
