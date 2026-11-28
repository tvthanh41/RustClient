use std::fmt::Write;

use jx2_item::EquipmentSlot;

use crate::geometry::{PointI, RectI};
use crate::layout::{ini::parse_layout, LayoutDoc};
use crate::shell::{DawnUiShell, OpenScreen};
use crate::tree::UiTree;
use crate::widgets::object_matrix::{matrix_spec, MatrixGeometry};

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
#[cfg_attr(not(test), allow(dead_code))]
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
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn equipment_slot_rect(tree: &UiTree, slot: EquipmentSlot) -> Option<RectI> {
    let name = format!("EquipSlot{}", slot.index());
    let id = tree.find(&name)?;
    let widget = tree.widget(id)?;
    let rect = widget.absolute.intersect(&widget.clip);
    (rect.width > 0 && rect.height > 0).then_some(rect)
}

/// Returns the topmost F3 or F4 screen hit at `cursor`, respecting modals and overlapping windows.
#[cfg_attr(not(test), allow(dead_code))]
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
