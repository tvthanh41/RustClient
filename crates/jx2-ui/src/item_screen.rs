use std::fmt::Write;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{
    CombatAction, CombatInputOutcome, CombatInputRouter, GameSession, LocalStatAllocationState,
};
use jx2_item::{
    resolve_item_attributes, DurabilityCondition, EquipRequirements, EquipmentSlot,
    InventoryLocation, ItemAffixState, ItemAttributeContext, ItemAttributeTables, ItemDurability,
    ItemInstance, ItemKey, ItemTemplate, PlacedItem, ROOM_BAG, ROOM_EQUIP,
};
use jx2_render::coords::IsometricCamera;

use crate::drag_drop::DRAG_THRESHOLD;
use crate::event::{Modifiers, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::layout::{ini::parse_layout, LayoutDoc};
use crate::render::draw_list::{append_solid_box, DrawItem, DrawList, SpriteKey, UiTextCmd};
use crate::render::screen_style::{append_panel, push_sprite, root_art_index, INSET, PANEL_EDGE};
use crate::shell::{modal::ScreenId, DawnUiShell, OpenScreen, ShellResult};
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};
use crate::widgets::tooltip::{
    measure_tooltip_size, place_tooltip, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y,
};
use crate::widgets::{TextMetrics, TooltipManager};

/// Layout hash for the F3 Equipment window.
pub const F3_EQUIPMENT_HASH: u32 = 0x4a58_3203;
/// Layout hash for the F4 Inventory window.
pub const F4_INVENTORY_HASH: u32 = 0x4a58_3204;

pub(crate) const INVENTORY_GRID_COLS: u16 = 5;
pub(crate) const INVENTORY_GRID_ROWS: u16 = 12;

const EQUIP_COLUMNS: usize = 4;

/// Builds `[F3, F4]` DawnUI layout documents for the equipment and inventory screens.
pub fn item_screen_layouts(slots: &[EquipmentSlot]) -> [LayoutDoc; 2] {
    [build_f3_layout(slots), build_f4_layout()]
}

fn build_f4_layout() -> LayoutDoc {
    let ini = "\
[Main]
._WndType=WndWindow
Left=20
Top=40
Width=150
Height=342

[Title]
._WndType=WndText
._Parent=Main
Left=16
Top=10
Width=118
Height=20
Font=16
Color=226,237,250
$Text=Inventory

[ItemGrid]
._WndType=WndRoomMatrix
._Parent=Main
Left=16
Top=38
Width=118
Height=286
HUnits=5
VUnits=12
UnitBorder=2
";
    parse_layout(ini.as_bytes(), F4_INVENTORY_HASH)
}

fn build_f3_layout(slots: &[EquipmentSlot]) -> LayoutDoc {
    let mut indices: Vec<u8> = slots.iter().map(|slot| slot.index()).collect();
    indices.sort_unstable();
    indices.dedup();

    let rows = indices.len().div_ceil(EQUIP_COLUMNS) as i32;
    let stats_top = 46 + 36 * rows;
    let alloc_top = stats_top + 74;
    let root_height = stats_top + 178;

    let mut ini = String::new();
    let _ = writeln!(
        ini,
        "[Main]\n._WndType=WndWindow\nLeft=200\nTop=40\nWidth=278\nHeight={root_height}\n\n\
         [Title]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=246\nHeight=20\nFont=16\nColor=226,237,250\n$Text=Equipment\n"
    );

    for (i, index) in indices.iter().enumerate() {
        let col = (i % EQUIP_COLUMNS) as i32;
        let row = (i / EQUIP_COLUMNS) as i32;
        let left = 16 + col * 60;
        let top = 38 + row * 36;
        let _ = writeln!(
            ini,
            "[EquipSlot{index}]\n._WndType=WndObjectBox\n._Parent=Main\nLeft={left}\nTop={top}\nWidth=52\nHeight=30\n"
        );
    }

    let _ = writeln!(
        ini,
        "[CharacterStats]\n._WndType=WndWindow\n._Parent=Main\nLeft=16\nTop={stats_top}\nWidth=246\nHeight=72\n\n\
         [StatAllocation]\n._WndType=WndWindow\n._Parent=Main\nLeft=16\nTop={alloc_top}\nWidth=246\nHeight=96"
    );

    parse_layout(ini.as_bytes(), F3_EQUIPMENT_HASH)
}

/// Default per-stat allocation cap for non-reborn characters (`0x15e`).
pub const DEFAULT_STAT_CAP: i32 = 350;
/// Anti-addiction fatigue threshold in seconds blocking stat allocation (`0x4650` = 18,000 s).
pub const FATIGUE_LOCK_SECS: u32 = 0x4650;

const STAT_COUNT: usize = 5;
const STAT_LABELS: [&str; STAT_COUNT] = ["Str", "Vit", "Dex", "Eng", "Ins"];

/// Action emitted by [`StatAllocationDraft`] for screen host dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatAllocationAction {
    #[default]
    None,
    FatigueBlocked,
    Confirm {
        deltas: [i16; STAT_COUNT],
    },
    Cancel,
}

/// Two-phase local draft state machine matching `KUiPlayerAttributePad` (`0x007337c0..0x007345e1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatAllocationDraft {
    /// `None` when idle (`-1` in legacy); `Some(n)` when staging points locally.
    pub draft_remain: Option<i32>,
    pub draft_base: [i32; STAT_COUNT],
    pub fatigue_warning: bool,
    pub shift_bulk_stat: Option<usize>,
}

impl StatAllocationDraft {
    /// Returns `true` when `+`/`-` allocation controls are visible (`0x00733900`).
    #[must_use]
    pub fn controls_visible(state: &LocalStatAllocationState) -> bool {
        state.external_injury <= 0 && state.internal_injury <= 0
    }

    /// Returns `true` when anti-addiction fatigue blocks client stat staging (`0x00734160`).
    #[must_use]
    pub fn is_fatigued(state: &LocalStatAllocationState) -> bool {
        state.anti_addiction.kind != 0 && state.anti_addiction.value_lo >= FATIGUE_LOCK_SECS
    }

    /// Effective per-stat allocation cap (`350` default or positive reborn override).
    #[must_use]
    pub fn stat_cap(state: &LocalStatAllocationState) -> i32 {
        state
            .reborn_stat_cap
            .filter(|&cap| cap > 0)
            .unwrap_or(DEFAULT_STAT_CAP)
    }

    /// Stages `+count` points onto stat `idx` locally without mutating confirmed stats or sending packets.
    pub fn on_add(
        &mut self,
        state: &LocalStatAllocationState,
        idx: usize,
        count: i32,
    ) -> StatAllocationAction {
        if idx >= STAT_COUNT || count <= 0 || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };

        let current_remain = self.draft_remain.unwrap_or(confirmed_remain);
        let current_stat = if self.draft_remain.is_some() {
            self.draft_base[idx]
        } else {
            state.confirmed_base_stats[idx]
        };
        let cap = Self::stat_cap(state);
        let room_to_cap = (cap - current_stat).max(0);
        let add = count.min(current_remain).min(room_to_cap);
        if add > 0 {
            if self.draft_remain.is_none() {
                self.draft_base = state.confirmed_base_stats;
            }
            self.draft_remain = Some(current_remain - add);
            self.draft_base[idx] += add;
        }
        self.shift_bulk_stat = None;
        StatAllocationAction::None
    }

    /// Unstages 1 point from stat `idx`; cancels the draft if all staged points are undone (`0x007342e0`).
    pub fn on_sub(&mut self, state: &LocalStatAllocationState, idx: usize) -> StatAllocationAction {
        if idx >= STAT_COUNT || !Self::controls_visible(state) {
            return StatAllocationAction::None;
        }
        if Self::is_fatigued(state) {
            self.fatigue_warning = true;
            return StatAllocationAction::FatigueBlocked;
        }
        self.fatigue_warning = false;
        let Some(remain) = self.draft_remain else {
            return StatAllocationAction::None;
        };
        let Some(confirmed_remain) = state.confirmed_remain_points else {
            return StatAllocationAction::None;
        };
        if self.draft_base[idx] > state.confirmed_base_stats[idx] {
            self.draft_base[idx] -= 1;
            let next_remain = remain + 1;
            self.draft_remain = Some(next_remain);
            if next_remain >= confirmed_remain {
                return self.on_cancel();
            }
        }
        StatAllocationAction::None
    }

    /// Clears any active local draft and returns [`StatAllocationAction::Cancel`] when drafting (`0x00734080`).
    pub fn on_cancel(&mut self) -> StatAllocationAction {
        self.shift_bulk_stat = None;
        self.fatigue_warning = false;
        if self.draft_remain.take().is_some() {
            self.draft_base = [0; STAT_COUNT];
            StatAllocationAction::Cancel
        } else {
            StatAllocationAction::None
        }
    }

    /// Finalizes staged positive deltas and clears local draft (`0x00734400`).
    pub fn on_confirm(&mut self, state: &LocalStatAllocationState) -> StatAllocationAction {
        let Some(draft_remain) = self.draft_remain.take() else {
            return StatAllocationAction::None;
        };
        let draft_base = std::mem::take(&mut self.draft_base);
        self.fatigue_warning = false;
        self.shift_bulk_stat = None;

        let Some(confirmed_remain) = state.confirmed_remain_points.filter(|&r| r > 0) else {
            return StatAllocationAction::None;
        };
        if draft_remain >= confirmed_remain {
            return StatAllocationAction::None;
        }
        let mut deltas = [0i16; STAT_COUNT];
        for (idx, delta) in deltas.iter_mut().enumerate() {
            let diff =
                (draft_base[idx] - state.confirmed_base_stats[idx]).clamp(0, i32::from(i16::MAX));
            *delta = diff as i16;
        }
        if deltas.iter().any(|&d| d > 0) {
            StatAllocationAction::Confirm { deltas }
        } else {
            StatAllocationAction::None
        }
    }
}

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

const TOOLTIP_FONT: u16 = 12;
const FALLBACK_ITEM_MARKER_TINT: [u8; 4] = [208, 176, 96, 255];

pub struct ItemScreenAppearance<Icon, Overlay> {
    pub icon: Icon,
    pub overlay: Overlay,
}

/// Controller routing F3/F4 hotkeys, item hover tooltips, and drag-and-drop move intents.
#[derive(Debug)]
pub struct ItemScreenController {
    primary_room: u8,
    tooltips: TooltipManager<(ScreenId, InventoryLocation, u32)>,
    active_press: Option<PendingPress>,
    last_cursor: Option<PointI>,
    stat_draft: StatAllocationDraft,
    pending_stat_action: StatAllocationAction,
    shift_bulk_input: String,
}

impl ItemScreenController {
    /// Creates a controller bound to `primary_room` for the F4 inventory grid.
    pub fn new(primary_room: u8) -> Self {
        Self {
            primary_room,
            tooltips: TooltipManager::default(),
            active_press: None,
            last_cursor: None,
            stat_draft: StatAllocationDraft::default(),
            pending_stat_action: StatAllocationAction::None,
            shift_bulk_input: String::new(),
        }
    }

    /// Drains the queued F3 stat-allocation action for host packet dispatch.
    pub fn take_stat_action(&mut self) -> StatAllocationAction {
        std::mem::take(&mut self.pending_stat_action)
    }

    /// Stages a Shift-bulk `+count` stat increment into `stat_draft` against the session's confirmed state without mutating confirmed stats.
    pub fn apply_shift_bulk(&mut self, session: &GameSession, idx: usize, count: i32) {
        self.shift_bulk_input.clear();
        let Some(state) = session.local_stat_allocation_state() else {
            self.stat_draft.shift_bulk_stat = None;
            return;
        };
        let action = self.stat_draft.on_add(&state, idx, count);
        self.queue_stat_action(action);
    }

    fn queue_stat_action(&mut self, action: StatAllocationAction) {
        if action != StatAllocationAction::None {
            self.pending_stat_action = action;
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
            self.tooltips.hide();
            self.active_press = None;
        }
        true
    }

    fn handle_shift_bulk_input(
        &mut self,
        session: &GameSession,
        event: &InputEvent,
    ) -> Option<ShellResult> {
        let mut result = ShellResult {
            consumed: true,
            ..ShellResult::default()
        };
        match event {
            InputEvent::CharReceived(ch) if ch.is_ascii_digit() => {
                if self.shift_bulk_input.len() < 4 {
                    self.shift_bulk_input.push(*ch);
                }
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code:
                    KeyCode::Num0
                    | KeyCode::Num1
                    | KeyCode::Num2
                    | KeyCode::Num3
                    | KeyCode::Num4
                    | KeyCode::Num5
                    | KeyCode::Num6
                    | KeyCode::Num7
                    | KeyCode::Num8
                    | KeyCode::Num9
                    | KeyCode::Numpad0
                    | KeyCode::Numpad1
                    | KeyCode::Numpad2
                    | KeyCode::Numpad3
                    | KeyCode::Numpad4
                    | KeyCode::Numpad5
                    | KeyCode::Numpad6
                    | KeyCode::Numpad7
                    | KeyCode::Numpad8
                    | KeyCode::Numpad9,
                ..
            } => Some(result),
            InputEvent::KeyDown {
                code: KeyCode::Backspace,
                ..
            } => {
                self.shift_bulk_input.pop();
                result.redraw = true;
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat,
            } => {
                if !is_repeat {
                    if let Some(idx) = self.stat_draft.shift_bulk_stat.take() {
                        if let Ok(count) = self.shift_bulk_input.parse::<i32>() {
                            if count > 0 {
                                self.apply_shift_bulk(session, idx, count);
                            }
                        }
                        self.shift_bulk_input.clear();
                    }
                    result.redraw = true;
                }
                Some(result)
            }
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat,
            } => {
                if !is_repeat {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    result.redraw = true;
                }
                Some(result)
            }
            _ => None,
        }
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
                        3 => F3_EQUIPMENT_HASH,
                        4 => F4_INVENTORY_HASH,
                        _ => unreachable!(),
                    };
                    if shell.open(hash) {
                        result.opened = Some(hash);
                        result.redraw = true;
                        result.consumed = true;
                    }
                }
            }
        }

        match input.event {
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                if self.handle_f3_stat_click(shell, session, pointer, input.modifiers) {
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
                            .is_some_and(|screen| screen.hash == F4_INVENTORY_HASH)
                        && session.request_use_bag_item(item_id)
                    {
                        result.redraw = true;
                    }
                }
            }
            _ => {}
        }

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
        overlay: impl FnMut(&OpenScreen, &mut DrawList),
    ) -> DrawList {
        self.draw_list_with_appearance(
            shell,
            session,
            tables,
            now_ms,
            metrics,
            ItemScreenAppearance {
                icon: |_, template: Option<&ItemTemplate>| item_sprite_key(template),
                overlay,
            },
        )
    }

    /// Draws the item screens with caller-supplied icons and additional screen content.
    pub fn draw_list_with_appearance(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        tables: Option<&ItemAttributeTables>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        appearance: ItemScreenAppearance<
            impl Fn(ItemKey, Option<&ItemTemplate>) -> SpriteKey,
            impl FnMut(&OpenScreen, &mut DrawList),
        >,
    ) -> DrawList {
        let ItemScreenAppearance { icon, mut overlay } = appearance;
        let mut list = shell.draw_list_with_overlays(now_ms, metrics, |screen, part| {
            match screen.hash {
                F4_INVENTORY_HASH => self.draw_f4_overlay(screen, part, session, &icon),
                F3_EQUIPMENT_HASH => {
                    self.draw_f3_overlay(screen, part, session, &icon);
                    self.append_f3_character_stats(screen, session, part);
                    self.append_f3_stat_allocation(screen, session, part);
                }
                _ => {}
            }
            overlay(screen, part);
        });
        self.append_item_tooltip(&mut list, shell, session, tables, now_ms, metrics);
        list
    }

    fn draw_f4_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        icon: &impl Fn(ItemKey, Option<&ItemTemplate>) -> SpriteKey,
    ) {
        prepend_item_panel_background(screen, part);
        let Some(grid_id) = screen.tree.find("ItemGrid") else {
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

        for y in 0..u16::from(view.height) {
            for x in 0..u16::from(view.width) {
                let idx = usize::from(y) * usize::from(view.width) + usize::from(x);
                let Some(placed) = view.cells.get(idx).copied().flatten() else {
                    continue;
                };
                let Some(dst) = inventory_cell_rect(&screen.tree, x, y) else {
                    continue;
                };
                let template = catalog.and_then(|c| c.get(placed.item.key));
                push_item_marker_quad(part, grid_id, dst, icon(placed.item.key, template));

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
                    text: Arc::from(format!("Free: {}", view.free_cells())),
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

    fn draw_f3_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        session: &GameSession,
        icon: &impl Fn(ItemKey, Option<&ItemTemplate>) -> SpriteKey,
    ) {
        prepend_item_panel_background(screen, part);
        let Some(equip) = session.equipment_view() else {
            return;
        };
        let catalog = session.item_catalog();

        for (slot, placed) in equip.iter() {
            let slot_name = format!("EquipSlot{}", slot.index());
            let Some(widget_id) = screen.tree.find(&slot_name) else {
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
            push_item_marker_quad(part, widget_id, dst, icon(placed.item.key, template));
        }
    }

    fn append_f3_character_stats(
        &self,
        screen: &OpenScreen,
        session: &GameSession,
        part: &mut DrawList,
    ) {
        const STATS_FONT: u16 = 12;
        const STATS_COLOR: [u8; 3] = [238, 224, 196];
        const STATS_ROW_HEIGHT: i32 = 14;

        let Some(stats_id) = screen.tree.find("CharacterStats") else {
            return;
        };
        let Some(widget) = screen.tree.widget(stats_id) else {
            return;
        };
        if widget.flags.contains(WidgetFlags::HIDDEN) {
            return;
        }
        let panel_clip = widget.absolute.intersect(&widget.clip);
        if panel_clip.is_empty() {
            return;
        }

        let dmg = session.local_character_damage();
        let rows = [("Outer damage", dmg.outer), ("Inner damage", dmg.inner)];

        for (idx, (label, range)) in rows.into_iter().enumerate() {
            let row_rect = RectI::new(
                widget.absolute.x,
                widget.absolute.y + (idx as i32) * STATS_ROW_HEIGHT,
                widget.absolute.width,
                STATS_ROW_HEIGHT,
            );
            let scissor = row_rect.intersect(&panel_clip);
            if scissor.is_empty() {
                continue;
            }
            let text = match range {
                Some((min, max)) => format!("{label} {min}-{max}"),
                None => format!("{label} \u{2014}"),
            };
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: stats_id,
                text: Arc::from(text),
                font: STATS_FONT,
                color: STATS_COLOR,
                border: None,
                rect: row_rect,
                h_align: 0,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor,
            }));
            part.stats.texts += 1;
        }
    }

    fn handle_f3_stat_click(
        &mut self,
        shell: &DawnUiShell,
        session: &GameSession,
        pointer: PointI,
        modifiers: Modifiers,
    ) -> bool {
        let Some(screen) = topmost_item_screen(shell, pointer) else {
            return false;
        };
        if screen.hash != F3_EQUIPMENT_HASH {
            return false;
        }
        let Some((_, panel_rect)) = f3_stat_panel(screen) else {
            return false;
        };
        if !panel_rect.contains(pointer) {
            return false;
        }
        let state = session.local_stat_allocation_state();
        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let geom = StatAllocationGeometry::new(panel_rect);
        let Some(hit) = stat_allocation_hit(&geom, controls_visible, pointer) else {
            return false;
        };

        match hit {
            StatHit::Add(idx) => {
                if modifiers.shift {
                    if let Some(state) = state.as_ref() {
                        if StatAllocationDraft::is_fatigued(state) {
                            self.stat_draft.fatigue_warning = true;
                            self.pending_stat_action = StatAllocationAction::FatigueBlocked;
                        } else {
                            self.stat_draft.fatigue_warning = false;
                            self.stat_draft.shift_bulk_stat = Some(idx);
                            self.shift_bulk_input.clear();
                        }
                    }
                } else {
                    self.stat_draft.shift_bulk_stat = None;
                    self.shift_bulk_input.clear();
                    if let Some(state) = state.as_ref() {
                        let action = self.stat_draft.on_add(state, idx, 1);
                        self.queue_stat_action(action);
                    }
                }
            }
            StatHit::Sub(idx) => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_sub(state, idx);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Confirm => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                if let Some(state) = state.as_ref() {
                    let action = self.stat_draft.on_confirm(state);
                    self.queue_stat_action(action);
                }
            }
            StatHit::Cancel => {
                self.stat_draft.shift_bulk_stat = None;
                self.shift_bulk_input.clear();
                let action = self.stat_draft.on_cancel();
                self.queue_stat_action(action);
            }
        }
        true
    }

    fn append_f3_stat_allocation(
        &self,
        screen: &OpenScreen,
        session: &GameSession,
        part: &mut DrawList,
    ) {
        const STAT_COLOR: [u8; 3] = [238, 224, 196];
        const DRAFT_COLOR: [u8; 3] = [148, 224, 168];
        const WARN_COLOR: [u8; 3] = [240, 110, 110];
        const BTN_FILL: [u8; 4] = [28, 34, 48, 255];
        const BTN_DISABLED_FILL: [u8; 4] = [20, 24, 34, 255];
        const BTN_BORDER: [u8; 4] = [104, 118, 142, 255];
        const BTN_TEXT: [u8; 3] = [235, 235, 235];
        const BTN_DISABLED_TEXT: [u8; 3] = [120, 128, 140];

        let Some((alloc_id, panel_clip)) = f3_stat_panel(screen) else {
            return;
        };
        let geom = StatAllocationGeometry::new(panel_clip);
        let state = session.local_stat_allocation_state();
        let drafting = self.stat_draft.draft_remain.is_some();

        let remain_text = match (self.stat_draft.draft_remain, state.as_ref()) {
            (Some(r), _) => format!("Remain: {r}"),
            (None, Some(s)) => match s.confirmed_remain_points {
                Some(r) => format!("Remain: {r}"),
                None => "Remain: \u{2014}".to_string(),
            },
            (None, None) => "Remain: \u{2014}".to_string(),
        };
        push_stat_text(
            part,
            alloc_id,
            &remain_text,
            if drafting { DRAFT_COLOR } else { STAT_COLOR },
            geom.header_remain,
            0,
            panel_clip,
        );

        if self.stat_draft.fatigue_warning {
            push_stat_text(
                part,
                alloc_id,
                "Fatigue lock",
                WARN_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        } else if let Some(bulk_idx) = self.stat_draft.shift_bulk_stat {
            let label = STAT_LABELS.get(bulk_idx).copied().unwrap_or("?");
            let bulk_text = format!("Bulk {label}: {}_", self.shift_bulk_input);
            push_stat_text(
                part,
                alloc_id,
                &bulk_text,
                DRAFT_COLOR,
                geom.header_status,
                2,
                panel_clip,
            );
        }

        let controls_visible = state
            .as_ref()
            .is_some_and(StatAllocationDraft::controls_visible);
        let label_color = if drafting { DRAFT_COLOR } else { STAT_COLOR };
        for (i, label) in STAT_LABELS.iter().enumerate() {
            let line = if drafting {
                format!("{label}: {}", self.stat_draft.draft_base[i])
            } else if let Some(s) = state.as_ref() {
                format!("{label}: {}", s.effective_stats[i])
            } else {
                format!("{label}: \u{2014}")
            };
            push_stat_text(
                part,
                alloc_id,
                &line,
                label_color,
                geom.stat_labels[i],
                0,
                panel_clip,
            );

            if controls_visible {
                for (btn_rect, btn_label) in
                    [(geom.sub_buttons[i], "-"), (geom.add_buttons[i], "+")]
                {
                    append_solid_box(part, alloc_id, btn_rect, BTN_FILL, BTN_BORDER, panel_clip);
                    push_stat_text(part, alloc_id, btn_label, BTN_TEXT, btn_rect, 1, panel_clip);
                }
            }
        }

        let can_confirm = matches!(
            (self.stat_draft.draft_remain, state.as_ref().and_then(|s| s.confirmed_remain_points)),
            (Some(draft), Some(confirmed)) if confirmed > 0 && draft < confirmed
        );
        let confirm_fill = if can_confirm {
            BTN_FILL
        } else {
            BTN_DISABLED_FILL
        };
        let confirm_text = if can_confirm {
            BTN_TEXT
        } else {
            BTN_DISABLED_TEXT
        };
        append_solid_box(
            part,
            alloc_id,
            geom.confirm_button,
            confirm_fill,
            BTN_BORDER,
            panel_clip,
        );
        push_stat_text(
            part,
            alloc_id,
            "Confirm",
            confirm_text,
            geom.confirm_button,
            1,
            panel_clip,
        );

        let cancel_fill = if drafting {
            BTN_FILL
        } else {
            BTN_DISABLED_FILL
        };
        let cancel_text = if drafting {
            BTN_TEXT
        } else {
            BTN_DISABLED_TEXT
        };
        append_solid_box(
            part,
            alloc_id,
            geom.cancel_button,
            cancel_fill,
            BTN_BORDER,
            panel_clip,
        );
        push_stat_text(
            part,
            alloc_id,
            "Cancel",
            cancel_text,
            geom.cancel_button,
            1,
            panel_clip,
        );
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

        let (tooltip_widget, cell_rect) = match screen.hash {
            F4_INVENTORY_HASH if loc.room == self.primary_room => {
                let Some(widget_id) = screen.tree.find("ItemGrid") else {
                    return;
                };
                let Some(rect) =
                    inventory_cell_rect(&screen.tree, u16::from(loc.x), u16::from(loc.y))
                else {
                    return;
                };
                (widget_id, rect)
            }
            F3_EQUIPMENT_HASH if loc.room == ROOM_EQUIP && loc.x == 0 => {
                let slot = EquipmentSlot::new(loc.y);
                let slot_name = format!("EquipSlot{}", slot.index());
                let Some(widget_id) = screen.tree.find(&slot_name) else {
                    return;
                };
                let Some(rect) = equipment_slot_rect(&screen.tree, slot) else {
                    return;
                };
                (widget_id, rect)
            }
            _ => return,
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

        let template = session
            .item_catalog()
            .and_then(|catalog| catalog.get(placed.item.key));
        let lines = build_item_tooltip_lines(placed, template, tables, loc.room == ROOM_EQUIP);
        let joined = lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        let tooltip_rect = place_tooltip_clamped(cursor, shell.viewport(), &joined, metrics);

        append_solid_box(
            list,
            tooltip_widget,
            tooltip_rect,
            [18, 20, 28, 235],
            [130, 140, 160, 255],
            tooltip_rect,
        );
        let line_height = i32::from(TOOLTIP_FONT);
        let text_w = (tooltip_rect.width - TOOLTIP_PADDING_X * 2).max(0);
        for (row_idx, line) in lines.iter().enumerate() {
            let row_rect = RectI::new(
                tooltip_rect.x + TOOLTIP_PADDING_X,
                tooltip_rect.y + TOOLTIP_PADDING_Y + (row_idx as i32) * line_height,
                text_w,
                line_height,
            );
            list.items.push(DrawItem::Text(UiTextCmd {
                widget: tooltip_widget,
                text: Arc::from(line.text.as_str()),
                font: TOOLTIP_FONT,
                color: line.color,
                border: None,
                rect: row_rect,
                h_align: 0,
                v_align: 0,
                multiline: false,
                row_space: 0,
                scissor: tooltip_rect,
            }));
            list.stats.texts += 1;
        }
    }

    fn location_at(
        &self,
        shell: &DawnUiShell,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation)> {
        let screen = topmost_item_screen(shell, cursor)?;
        let loc = match screen.hash {
            F4_INVENTORY_HASH => {
                let (x, y) = inventory_cell_at(&screen.tree, cursor)?;
                InventoryLocation {
                    room: self.primary_room,
                    x: x as u8,
                    y: y as u8,
                }
            }
            F3_EQUIPMENT_HASH => equipment_slot_at(&screen.tree, cursor)?.location(),
            _ => return None,
        };
        Some((screen.id, loc))
    }

    fn item_hit_at(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation, u32)> {
        let (screen_id, loc) = self.location_at(shell, cursor)?;
        let item_id = confirmed_item_at(session, loc)?;
        Some((screen_id, loc, item_id))
    }
}

struct TooltipLine {
    text: String,
    color: [u8; 3],
}

fn place_tooltip_clamped(
    cursor: PointI,
    viewport: (i32, i32),
    text: &str,
    metrics: &dyn TextMetrics,
) -> RectI {
    let (raw_w, raw_h) = measure_tooltip_size(text, TOOLTIP_FONT, metrics);
    let vp_w = viewport.0.max(1);
    let vp_h = viewport.1.max(1);
    // place_tooltip assumes size fits inside viewport and clamps coordinates against max - size.
    let clamped_size = (raw_w.min(vp_w), raw_h.min(vp_h));
    place_tooltip(cursor, clamped_size, RectI::new(0, 0, vp_w, vp_h))
}

fn item_sprite_key(template: Option<&ItemTemplate>) -> SpriteKey {
    template
        .and_then(ItemTemplate::resource_path)
        .filter(|path| !path.is_empty())
        .map(|path| SpriteKey::from_path_bytes(path, 0))
        .unwrap_or(SpriteKey::SOLID)
}

fn prepend_item_panel_background(screen: &OpenScreen, part: &mut DrawList) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    let clip = root.absolute.intersect(&root.clip);
    if clip.is_empty() || root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }

    let mut background = DrawList::default();
    let root_art = root_art_index(part, root.id);
    if root_art.is_none() {
        append_panel(&mut background, root.id, root.absolute, clip);
    }
    if screen.hash == F3_EQUIPMENT_HASH {
        for slot in screen.tree.arena().iter().filter(|widget| {
            widget.name.starts_with("EquipSlot") && !widget.flags.contains(WidgetFlags::HIDDEN)
        }) {
            let clip = slot.absolute.intersect(&slot.clip).intersect(&clip);
            let has_art = part
                .quads()
                .any(|quad| quad.widget == slot.id && quad.key != SpriteKey::SOLID);
            if !clip.is_empty() && !has_art {
                append_solid_box(
                    &mut background,
                    slot.id,
                    slot.absolute,
                    INSET,
                    PANEL_EDGE,
                    clip,
                );
            }
        }
    }
    let insert_at = root_art.map_or(0, |index| index + 1);
    part.items.splice(insert_at..insert_at, background.items);
    part.stats.quads += background.stats.quads;
}

fn push_item_marker_quad(part: &mut DrawList, widget: WidgetId, dst: RectI, key: SpriteKey) {
    let tint = if key == SpriteKey::SOLID {
        FALLBACK_ITEM_MARKER_TINT
    } else {
        [255, 255, 255, 255]
    };
    push_sprite(part, widget, key, dst, tint, dst);
}

fn raw_enhancement_level(item: &ItemInstance) -> Option<u8> {
    let details = item.details.as_ref()?;
    let flags = u32::from_le_bytes([
        details.fields[0x15],
        details.fields[0x16],
        details.fields[0x17],
        details.fields[0x18],
    ]);
    let identified = (flags & 0x1) != 0;
    let enhance = details.fields[0x19];
    (identified && enhance > 0).then_some(enhance)
}

fn build_item_tooltip_lines(
    placed: &PlacedItem,
    template: Option<&ItemTemplate>,
    tables: Option<&ItemAttributeTables>,
    equipped: bool,
) -> Vec<TooltipLine> {
    let resolved = tables.map(|t| {
        resolve_item_attributes(
            t,
            template,
            &placed.item,
            ItemAttributeContext {
                equipped,
                trigger_active: None,
            },
        )
    });
    let enhance = match &resolved {
        Some(r) => r.enhancement_level,
        None => raw_enhancement_level(&placed.item),
    };
    let base_name = template
        .map(ItemTemplate::name)
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown item");
    let title = match enhance {
        Some(level) => format!("[+{level}] {base_name}"),
        None => base_name.to_string(),
    };
    let mut lines = vec![TooltipLine {
        text: title,
        color: [238, 224, 196],
    }];

    if let Some(resolved) = resolved {
        if let ItemDurability::Known {
            current,
            maximum,
            condition,
        } = resolved.durability
        {
            let color = if condition == DurabilityCondition::Broken {
                [235, 90, 90]
            } else {
                [220, 220, 220]
            };
            lines.push(TooltipLine {
                text: format!("Durability {current}/{maximum}"),
                color,
            });
        }
        for affix in resolved.affixes {
            let color = match affix.state {
                ItemAffixState::Active => [130, 214, 165],
                ItemAffixState::Inactive | ItemAffixState::Unknown => [156, 161, 170],
            };
            let text = if affix.value >= 0 {
                format!("{}: +{}", affix.name, affix.value)
            } else {
                format!("{}: {}", affix.name, affix.value)
            };
            lines.push(TooltipLine { text, color });
        }
        if let Some(price) = template.and_then(ItemTemplate::price).filter(|&p| p > 0) {
            lines.push(TooltipLine {
                text: format!("Price: {price}"),
                color: [220, 200, 140],
            });
        }
    }

    lines
}

fn confirmed_placed_at(session: &GameSession, loc: InventoryLocation) -> Option<&PlacedItem> {
    if loc.room == ROOM_EQUIP {
        if loc.x != 0 {
            return None;
        }
        return session
            .equipment_view()?
            .equipped(EquipmentSlot::new(loc.y));
    }
    let view = session.inventory()?.room_view(loc.room)?;
    if loc.x >= view.width || loc.y >= view.height {
        return None;
    }
    let idx = usize::from(loc.y) * usize::from(view.width) + usize::from(loc.x);
    view.cells.get(idx).copied().flatten()
}

fn confirmed_item_at(session: &GameSession, loc: InventoryLocation) -> Option<u32> {
    confirmed_placed_at(session, loc).map(|placed| placed.item.id)
}

fn equipment_slot_at(tree: &UiTree, cursor: PointI) -> Option<EquipmentSlot> {
    let hit = tree.hit_test(cursor)?;
    let name = tree.widget(hit)?.name.as_ref();
    let idx = name.strip_prefix("EquipSlot")?.parse::<u8>().ok()?;
    let slot = EquipmentSlot::new(idx);
    equipment_slot_rect(tree, slot)?
        .contains(cursor)
        .then_some(slot)
}

/// Returns the clipped screen-space rect for F4 inventory cell `(x, y)`.
pub(crate) fn inventory_cell_rect(tree: &UiTree, x: u16, y: u16) -> Option<RectI> {
    if x >= INVENTORY_GRID_COLS || y >= INVENTORY_GRID_ROWS {
        return None;
    }
    let id = tree.find("ItemGrid")?;
    let grid = tree.widget(id)?;
    if grid.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let spec = matrix_spec(grid)?;
    let geometry = MatrixGeometry::new(grid.absolute, &spec)?;
    let rect = geometry.slot_rect(x, y)?.intersect(&grid.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

/// Returns the F4 inventory cell `(x, y)` containing `cursor`, excluding border gaps.
pub(crate) fn inventory_cell_at(tree: &UiTree, cursor: PointI) -> Option<(u16, u16)> {
    for y in 0..INVENTORY_GRID_ROWS {
        for x in 0..INVENTORY_GRID_COLS {
            if let Some(rect) = inventory_cell_rect(tree, x, y) {
                if rect.contains(cursor) {
                    return Some((x, y));
                }
            }
        }
    }
    None
}

/// Returns the clipped screen-space rect for an F3 `EquipSlot{index}` widget.
pub(crate) fn equipment_slot_rect(tree: &UiTree, slot: EquipmentSlot) -> Option<RectI> {
    let name = format!("EquipSlot{}", slot.index());
    let id = tree.find(&name)?;
    let widget = tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = widget.absolute.intersect(&widget.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

#[derive(Debug, Clone, Copy)]
struct StatAllocationGeometry {
    header_remain: RectI,
    header_status: RectI,
    stat_labels: [RectI; STAT_COUNT],
    sub_buttons: [RectI; STAT_COUNT],
    add_buttons: [RectI; STAT_COUNT],
    confirm_button: RectI,
    cancel_button: RectI,
}

impl StatAllocationGeometry {
    fn new(panel: RectI) -> Self {
        let mut stat_labels = [RectI::default(); STAT_COUNT];
        let mut sub_buttons = [RectI::default(); STAT_COUNT];
        let mut add_buttons = [RectI::default(); STAT_COUNT];
        for i in 0..STAT_COUNT {
            let row_y = panel.y + 14 + (i as i32) * 13;
            stat_labels[i] = RectI::new(panel.x + 4, row_y, 184, 13);
            sub_buttons[i] = RectI::new(panel.x + 194, row_y, 20, 12);
            add_buttons[i] = RectI::new(panel.x + 218, row_y, 20, 12);
        }
        Self {
            header_remain: RectI::new(panel.x + 4, panel.y, 92, 14),
            header_status: RectI::new(panel.x + 98, panel.y, (panel.width - 102).max(0), 14),
            stat_labels,
            sub_buttons,
            add_buttons,
            confirm_button: RectI::new(panel.x + 4, panel.y + 80, 114, 15),
            cancel_button: RectI::new(panel.x + 128, panel.y + 80, 114, 15),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatHit {
    Add(usize),
    Sub(usize),
    Confirm,
    Cancel,
}

fn stat_allocation_hit(
    geom: &StatAllocationGeometry,
    controls_visible: bool,
    cursor: PointI,
) -> Option<StatHit> {
    if controls_visible {
        for i in 0..STAT_COUNT {
            if geom.sub_buttons[i].contains(cursor) {
                return Some(StatHit::Sub(i));
            }
            if geom.add_buttons[i].contains(cursor) {
                return Some(StatHit::Add(i));
            }
        }
    }
    if geom.confirm_button.contains(cursor) {
        return Some(StatHit::Confirm);
    }
    if geom.cancel_button.contains(cursor) {
        return Some(StatHit::Cancel);
    }
    None
}

fn f3_stat_panel(screen: &OpenScreen) -> Option<(WidgetId, RectI)> {
    let id = screen.tree.find("StatAllocation")?;
    let widget = screen.tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let rect = widget.absolute.intersect(&widget.clip);
    (!rect.is_empty()).then_some((id, rect))
}

fn f3_stat_accepts_input(shell: &DawnUiShell) -> bool {
    if shell.has_focused_edit() {
        return false;
    }
    shell.screens().iter().rev().any(|screen| {
        shell.accepts_input(screen.id)
            && screen.hash == F3_EQUIPMENT_HASH
            && f3_stat_panel(screen).is_some()
    })
}

fn push_stat_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: &str,
    color: [u8; 3],
    rect: RectI,
    h_align: u8,
    panel_clip: RectI,
) {
    let scissor = rect.intersect(&panel_clip);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(text),
        font: TOOLTIP_FONT,
        color,
        border: None,
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

/// Returns the topmost F3 or F4 screen hit at `cursor`, respecting modals and overlapping windows.
pub(crate) fn topmost_item_screen(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return (screen.hash == F3_EQUIPMENT_HASH || screen.hash == F4_INVENTORY_HASH)
                .then_some(screen);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::loader::LayoutLoader;
    use crate::widgets::MemoryClipboard;

    fn test_shell() -> DawnUiShell {
        let [f3, f4] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(12)]);
        let extra = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=30\nWidth=200\nHeight=200\n",
            0x9999_0001,
        );
        let loader = LayoutLoader::from_docs(vec![f3, f4, extra]);
        DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()))
    }

    #[test]
    fn f4_cell_rect_and_gap_hit_testing() {
        let [_, f4] = item_screen_layouts(&[]);
        let tree = UiTree::from_layout(&f4);
        assert_eq!(
            inventory_cell_rect(&tree, 0, 0),
            Some(RectI::new(36, 78, 22, 22))
        );
        assert_eq!(
            inventory_cell_rect(&tree, 4, 11),
            Some(RectI::new(132, 342, 22, 22))
        );
        assert_eq!(inventory_cell_at(&tree, PointI::new(36, 78)), Some((0, 0)));
        assert_eq!(inventory_cell_at(&tree, PointI::new(58, 79)), None);
        assert_eq!(inventory_cell_rect(&tree, 5, 0), None);
    }

    #[test]
    fn f3_slot_rects_sorted_and_deduped() {
        let [f3, _] = item_screen_layouts(&[
            EquipmentSlot::new(12),
            EquipmentSlot::new(2),
            EquipmentSlot::new(12),
        ]);
        let tree = UiTree::from_layout(&f3);
        assert_eq!(
            equipment_slot_rect(&tree, EquipmentSlot::new(2)),
            Some(RectI::new(216, 78, 52, 30))
        );
        assert_eq!(
            equipment_slot_rect(&tree, EquipmentSlot::new(12)),
            Some(RectI::new(276, 78, 52, 30))
        );
    }

    #[test]
    fn topmost_item_screen_respects_overlapping_windows_and_modals() {
        let mut shell = test_shell();
        shell.open(F4_INVENTORY_HASH);
        shell.open(F3_EQUIPMENT_HASH);

        assert_eq!(
            topmost_item_screen(&shell, PointI::new(40, 80)).map(|s| s.hash),
            Some(F4_INVENTORY_HASH)
        );
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            Some(F3_EQUIPMENT_HASH)
        );

        // Non-modal window overlapping F4 blocks hits under it.
        shell.open(0x9999_0001);
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(40, 80)).map(|s| s.hash),
            None
        );
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            Some(F3_EQUIPMENT_HASH)
        );

        // Modal blocks all screens below it.
        shell.open_modal(0x9999_0001);
        assert_eq!(
            topmost_item_screen(&shell, PointI::new(220, 80)).map(|s| s.hash),
            None
        );
    }

    #[test]
    fn clamped_tooltip_rect_stays_within_tiny_viewport() {
        let vp = (40, 20);
        let metrics = crate::widgets::FixedMetrics { per_char: 7 };
        let text = "Very long item title\nSecond line";
        let (raw_w, raw_h) = measure_tooltip_size(text, TOOLTIP_FONT, &metrics);
        assert!(raw_w > vp.0 && raw_h > vp.1);

        let rect = place_tooltip_clamped(PointI::new(10, 10), vp, text, &metrics);
        assert!(rect.x >= 0 && rect.right() <= vp.0);
        assert!(rect.y >= 0 && rect.bottom() <= vp.1);
        assert_eq!((rect.width, rect.height), vp);

        let zero_rect = place_tooltip_clamped(PointI::new(10, 10), (0, -5), text, &metrics);
        assert_eq!(zero_rect, RectI::new(0, 0, 1, 1));
    }

    #[test]
    fn hidden_grid_and_equip_slot_return_no_rect() {
        let [f3, f4] = item_screen_layouts(&[EquipmentSlot::new(2)]);
        let mut f4_tree = UiTree::from_layout(&f4);
        let grid_id = f4_tree.find("ItemGrid").expect("ItemGrid");
        f4_tree
            .widget_mut(grid_id)
            .expect("grid widget")
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert_eq!(inventory_cell_rect(&f4_tree, 0, 0), None);
        assert_eq!(inventory_cell_at(&f4_tree, PointI::new(40, 80)), None);

        let mut f3_tree = UiTree::from_layout(&f3);
        let slot_id = f3_tree.find("EquipSlot2").expect("EquipSlot2");
        f3_tree
            .widget_mut(slot_id)
            .expect("slot widget")
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert_eq!(equipment_slot_rect(&f3_tree, EquipmentSlot::new(2)), None);
        assert_eq!(equipment_slot_at(&f3_tree, PointI::new(220, 80)), None);
    }

    #[test]
    fn f3_stat_allocation_panel_geometry_and_hitboxes_fit() {
        let slots: Vec<EquipmentSlot> = (0..36).map(EquipmentSlot::new).collect();
        let [f3, _] = item_screen_layouts(&slots);
        let tree = UiTree::from_layout(&f3);
        let root = tree.widget(tree.find("Main").expect("Main")).unwrap();
        let stats = tree
            .widget(tree.find("CharacterStats").expect("CharacterStats"))
            .unwrap();
        let alloc = tree
            .widget(tree.find("StatAllocation").expect("StatAllocation"))
            .unwrap();

        assert_eq!(root.absolute.height, 548);
        assert_eq!(root.absolute.bottom(), 588);
        assert_eq!(stats.absolute.height, 72);
        assert_eq!(alloc.absolute.y, stats.absolute.bottom() + 2);
        assert_eq!(alloc.absolute.width, 246);
        assert_eq!(alloc.absolute.height, 96);
        assert!(alloc.absolute.bottom() <= root.absolute.bottom());

        let geom = StatAllocationGeometry::new(alloc.absolute);
        assert_eq!(
            stat_allocation_hit(&geom, true, geom.add_buttons[0].center()),
            Some(StatHit::Add(0))
        );
        assert_eq!(
            stat_allocation_hit(&geom, true, geom.sub_buttons[1].center()),
            Some(StatHit::Sub(1))
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.add_buttons[0].center()),
            None
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.confirm_button.center()),
            Some(StatHit::Confirm)
        );
        assert_eq!(
            stat_allocation_hit(&geom, false, geom.cancel_button.center()),
            Some(StatHit::Cancel)
        );
    }
}
