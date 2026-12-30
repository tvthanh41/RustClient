use super::ItemScreenController;
use super::{
    is_f3_screen_hash, is_f4_screen_hash, EXT_BAG_BASE_ROW, INVENTORY_GRID_COLS,
    INVENTORY_GRID_ROWS, LEGACY_F4_EXT_BAG_HASH,
};
#[cfg(test)]
use super::{F4_INVENTORY_HASH, LEGACY_F4_INVENTORY_HASH};
use crate::geometry::{PointI, RectI};
use crate::shell::modal::ScreenId;
use crate::shell::{DawnUiShell, OpenScreen};
use crate::tree::{UiTree, WidgetFlags, WidgetId};
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};
use jx2_app::GameSession;
use jx2_item::{EquipmentSlot, InventoryLocation, PlacedItem, ROOM_EQUIP};

/// Returns `(widget_id, dst_rect, scissor_rect)` for the legacy F3 3D paperdoll viewport
/// (`RoleImg`, falling back to `SelfImage`) when Tab 0 `[Main]` is visible.
#[must_use]
pub fn f3_paperdoll_rect(tree: &UiTree) -> Option<(WidgetId, RectI, RectI)> {
    if let Some(main_id) = tree.find("Main") {
        if tree
            .widget(main_id)
            .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
        {
            return None;
        }
    }
    for name in ["RoleImg", "SelfImage"] {
        let Some(id) = tree.find(name) else {
            continue;
        };
        let Some(w) = tree.widget(id) else {
            continue;
        };
        if w.absolute.width <= 0 || w.absolute.height <= 0 {
            continue;
        }
        let scissor = w.absolute.intersect(&w.clip);
        if scissor.is_empty() {
            continue;
        }
        return Some((id, w.absolute, scissor));
    }
    None
}

/// Returns `(widget_id, dst_rect, scissor_rect)` for F3 Tab 2 `TabPage_2_PetView` when visible.
#[must_use]
pub fn f3_pet_view_rect(tree: &UiTree) -> Option<(WidgetId, RectI, RectI)> {
    if tree
        .find("TabPage_2")
        .and_then(|id| tree.widget(id))
        .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
    {
        return None;
    }
    let id = tree.find("TabPage_2_PetView")?;
    let w = tree.widget(id)?;
    if w.flags.contains(WidgetFlags::HIDDEN) || w.absolute.width <= 0 || w.absolute.height <= 0 {
        return None;
    }
    let scissor = w.absolute.intersect(&w.clip);
    (!scissor.is_empty()).then_some((id, w.absolute, scissor))
}

pub(super) fn confirmed_placed_at(
    session: &GameSession,
    loc: InventoryLocation,
) -> Option<&PlacedItem> {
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

pub(super) fn confirmed_item_at(session: &GameSession, loc: InventoryLocation) -> Option<u32> {
    confirmed_placed_at(session, loc).map(|placed| placed.item.id)
}

pub(super) fn equipment_slot_widget_id(tree: &UiTree, slot: EquipmentSlot) -> Option<WidgetId> {
    let idx = slot.index();
    tree.find(&format!("EquipSlot{idx}"))
        .or_else(|| tree.find(&format!("Obj_{idx}")))
}

pub(super) fn equipment_slot_at(tree: &UiTree, cursor: PointI) -> Option<EquipmentSlot> {
    let hit = tree.hit_test(cursor)?;
    let name = tree.widget(hit)?.name.as_ref();
    let idx = name
        .strip_prefix("EquipSlot")
        .or_else(|| name.strip_prefix("Obj_"))?
        .parse::<u8>()
        .ok()?;
    let slot = EquipmentSlot::new(idx);
    equipment_slot_rect(tree, slot)?
        .contains(cursor)
        .then_some(slot)
}

pub(super) fn inventory_grid_info_for_page(
    tree: &UiTree,
    screen_hash: u32,
    ext_bag_page: usize,
) -> Option<(WidgetId, u16, u16)> {
    let id = tree.find("ItemGrid").or_else(|| tree.find("ItemBox"))?;
    let grid = tree.widget(id)?;
    if grid.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let spec = matrix_spec(grid)?;
    if screen_hash == LEGACY_F4_EXT_BAG_HASH {
        let visible_rows = spec.v_units;
        let page_rows = u16::try_from(ext_bag_page)
            .unwrap_or(u16::MAX)
            .saturating_mul(visible_rows);
        Some((id, EXT_BAG_BASE_ROW.saturating_add(page_rows), visible_rows))
    } else {
        Some((id, 0, spec.v_units.min(INVENTORY_GRID_ROWS)))
    }
}

#[must_use]
pub fn ext_bag_visible_rows(tree: &UiTree) -> Option<usize> {
    inventory_grid_info_for_page(tree, LEGACY_F4_EXT_BAG_HASH, 0)
        .map(|(_, _, rows)| usize::from(rows))
}

pub(super) fn inventory_cell_rect_for_page(
    tree: &UiTree,
    screen_hash: u32,
    x: u16,
    y: u16,
    ext_bag_page: usize,
) -> Option<RectI> {
    if x >= INVENTORY_GRID_COLS {
        return None;
    }
    let (id, y_offset, visible_rows) =
        inventory_grid_info_for_page(tree, screen_hash, ext_bag_page)?;
    if y < y_offset || y >= y_offset.saturating_add(visible_rows) {
        return None;
    }
    let grid = tree.widget(id)?;
    let spec = matrix_spec(grid)?;
    let rect = MatrixGeometry::new(grid.absolute, &spec)?
        .slot_rect(x, y - y_offset)?
        .intersect(&grid.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

fn inventory_cell_at_for_page(
    tree: &UiTree,
    screen_hash: u32,
    cursor: PointI,
    ext_bag_page: usize,
) -> Option<(u16, u16)> {
    let (_, y_offset, visible_rows) =
        inventory_grid_info_for_page(tree, screen_hash, ext_bag_page)?;
    for y in y_offset..y_offset.saturating_add(visible_rows) {
        for x in 0..INVENTORY_GRID_COLS {
            if inventory_cell_rect_for_page(tree, screen_hash, x, y, ext_bag_page)
                .is_some_and(|r| r.contains(cursor))
            {
                return Some((x, y));
            }
        }
    }
    None
}

/// Returns the clipped screen-space rect for F4 inventory cell `(x, y)`.
#[cfg(test)]
pub(crate) fn inventory_cell_rect(tree: &UiTree, x: u16, y: u16) -> Option<RectI> {
    let hash = if tree.find("ItemBox").is_some() {
        LEGACY_F4_INVENTORY_HASH
    } else {
        F4_INVENTORY_HASH
    };
    inventory_cell_rect_for_page(tree, hash, x, y, 0)
}

/// Returns the F4 inventory cell `(x, y)` containing `cursor`, excluding border gaps.
#[cfg(test)]
pub(crate) fn inventory_cell_at(tree: &UiTree, cursor: PointI) -> Option<(u16, u16)> {
    let hash = if tree.find("ItemBox").is_some() {
        LEGACY_F4_INVENTORY_HASH
    } else {
        F4_INVENTORY_HASH
    };
    inventory_cell_at_for_page(tree, hash, cursor, 0)
}

/// Returns the clipped screen-space rect for an F3 `EquipSlot{index}` or `Obj_{index}` widget.
pub(crate) fn equipment_slot_rect(tree: &UiTree, slot: EquipmentSlot) -> Option<RectI> {
    let id = equipment_slot_widget_id(tree, slot)?;
    let widget = tree.widget(id)?;
    if widget.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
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
            return (is_f3_screen_hash(screen.hash) || is_f4_screen_hash(screen.hash))
                .then_some(screen);
        }
    }
    None
}

/// Returns the bag cell `(x, y)` under `cursor` on the topmost visible F4 inventory or extension bag screen.
pub fn f4_bag_cell_at_for_page(
    shell: &DawnUiShell,
    cursor: PointI,
    ext_bag_page: usize,
) -> Option<(u8, u8)> {
    let screen = topmost_item_screen(shell, cursor)?;
    if !is_f4_screen_hash(screen.hash) {
        return None;
    }
    let (x, y) = inventory_cell_at_for_page(&screen.tree, screen.hash, cursor, ext_bag_page)?;
    Some((x as u8, y as u8))
}

/// Returns the bag cell `(x, y)` under `cursor` on page `0` of the topmost visible F4 screen.
pub fn f4_bag_cell_at(shell: &DawnUiShell, cursor: PointI) -> Option<(u8, u8)> {
    f4_bag_cell_at_for_page(shell, cursor, 0)
}

/// Returns the equipment slot under `cursor` on the topmost visible F3 equipment screen.
pub fn f3_equip_slot_at(shell: &DawnUiShell, cursor: PointI) -> Option<EquipmentSlot> {
    let screen = topmost_item_screen(shell, cursor)?;
    if !is_f3_screen_hash(screen.hash) {
        return None;
    }
    equipment_slot_at(&screen.tree, cursor)
}

impl ItemScreenController {
    pub(super) fn location_at(
        &self,
        shell: &DawnUiShell,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation)> {
        let screen = topmost_item_screen(shell, cursor)?;
        let loc = if is_f4_screen_hash(screen.hash) {
            let (x, y) =
                inventory_cell_at_for_page(&screen.tree, screen.hash, cursor, self.ext_bag_page())?;
            InventoryLocation {
                room: self.primary_room(),
                x: x as u8,
                y: y as u8,
            }
        } else if is_f3_screen_hash(screen.hash) {
            equipment_slot_at(&screen.tree, cursor)?.location()
        } else {
            return None;
        };
        Some((screen.id, loc))
    }

    pub(super) fn item_hit_at(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        cursor: PointI,
    ) -> Option<(ScreenId, InventoryLocation, u32)> {
        let (screen_id, loc) = self.location_at(shell, cursor)?;
        let item_id = confirmed_item_at(session, loc)?;
        Some((screen_id, loc, item_id))
    }

    pub(super) fn tooltip_anchor(
        &self,
        screen: &OpenScreen,
        loc: InventoryLocation,
    ) -> Option<(WidgetId, RectI)> {
        if is_f4_screen_hash(screen.hash) && loc.room == self.primary_room() {
            let page = self.ext_bag_page();
            let (widget_id, _, _) = inventory_grid_info_for_page(&screen.tree, screen.hash, page)?;
            let rect = inventory_cell_rect_for_page(
                &screen.tree,
                screen.hash,
                u16::from(loc.x),
                u16::from(loc.y),
                page,
            )?;
            Some((widget_id, rect))
        } else if is_f3_screen_hash(screen.hash) && loc.room == ROOM_EQUIP && loc.x == 0 {
            let slot = EquipmentSlot::new(loc.y);
            Some((
                equipment_slot_widget_id(&screen.tree, slot)?,
                equipment_slot_rect(&screen.tree, slot)?,
            ))
        } else {
            None
        }
    }
}
