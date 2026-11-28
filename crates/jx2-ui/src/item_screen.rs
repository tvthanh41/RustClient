use std::fmt::Write;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{CombatAction, CombatInputOutcome, CombatInputRouter, GameSession};
use jx2_item::{EquipRequirements, EquipmentSlot, InventoryLocation, ROOM_EQUIP};
use jx2_render::coords::IsometricCamera;

use crate::drag_drop::DRAG_THRESHOLD;
use crate::event::{Modifiers, UiEvent};
use crate::geometry::{PointI, RectI};
use crate::layout::{ini::parse_layout, LayoutDoc};
use crate::shell::{modal::ScreenId, DawnUiShell, OpenScreen, ShellResult};
use crate::tree::UiTree;
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};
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
    let root_height = stats_top + 72 + 16;

    let mut ini = String::new();
    let _ = writeln!(
        ini,
        "[Main]\n._WndType=WndWindow\nLeft=200\nTop=40\nWidth=278\nHeight={root_height}\n\n\
         [Title]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=246\nHeight=20\n$Text=Equipment\n"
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
        "[CharacterStats]\n._WndType=WndWindow\n._Parent=Main\nLeft=16\nTop={stats_top}\nWidth=246\nHeight=72"
    );

    parse_layout(ini.as_bytes(), F3_EQUIPMENT_HASH)
}

/// Per-frame input context passed to [`ItemScreenController::handle_input`].
#[derive(Debug, Clone, Copy)]
pub struct ItemScreenInput<'a> {
    pub event: &'a InputEvent,
    pub modifiers: Modifiers,
    pub cursor: PointI,
    pub now_ms: u32,
    pub equip_requirements: EquipRequirements,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingPress {
    screen_id: ScreenId,
    source: InventoryLocation,
    item_id: u32,
    origin: PointI,
}

/// Controller routing F3/F4 hotkeys, item hover tooltips, and drag-and-drop move intents.
#[derive(Debug)]
pub struct ItemScreenController {
    primary_room: u8,
    tooltips: TooltipManager<(ScreenId, InventoryLocation, u32)>,
    active_press: Option<PendingPress>,
}

impl ItemScreenController {
    /// Creates a controller bound to `primary_room` for the F4 inventory grid.
    pub fn new(primary_room: u8) -> Self {
        Self {
            primary_room,
            tooltips: TooltipManager::default(),
            active_press: None,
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

        let mut result = match &ui_event {
            Some(ev) => shell.handle_with(ev, input.now_ms, metrics),
            None => ShellResult::default(),
        };

        if matches!(input.event, InputEvent::WindowFocusChanged(false)) {
            let prev_hover = self.tooltips.hovered();
            self.tooltips.hide();
            self.active_press = None;
            result.redraw |= prev_hover != self.tooltips.hovered();
            return result;
        }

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
                if let Some((screen_id, source, item_id)) =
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
                                    input.equip_requirements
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

fn confirmed_item_at(session: &GameSession, loc: InventoryLocation) -> Option<u32> {
    if loc.room == ROOM_EQUIP {
        if loc.x != 0 {
            return None;
        }
        return session
            .equipment_view()?
            .equipped(EquipmentSlot::new(loc.y))
            .map(|placed| placed.item.id);
    }
    let view = session.inventory()?.room_view(loc.room)?;
    if loc.x >= view.width || loc.y >= view.height {
        return None;
    }
    let idx = usize::from(loc.y) * usize::from(view.width) + usize::from(loc.x);
    view.cells
        .get(idx)
        .copied()
        .flatten()
        .map(|placed| placed.item.id)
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
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn inventory_cell_rect(tree: &UiTree, x: u16, y: u16) -> Option<RectI> {
    if x >= INVENTORY_GRID_COLS || y >= INVENTORY_GRID_ROWS {
        return None;
    }
    let id = tree.find("ItemGrid")?;
    let grid = tree.widget(id)?;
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
    let rect = widget.absolute.intersect(&widget.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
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
}
