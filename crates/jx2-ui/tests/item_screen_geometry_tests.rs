use jx2_item::EquipmentSlot;
use jx2_ui::widgets::object_matrix::{matrix_spec, MatrixGeometry};
use jx2_ui::{item_screen_layouts, PointI, RectI, UiTree, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH};

#[test]
fn f4_inventory_grid_geometry_and_gap_hit_testing() {
    let [f3, f4] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(12)]);
    assert_eq!(f3.hash, F3_EQUIPMENT_HASH);
    assert_eq!(f4.hash, F4_INVENTORY_HASH);

    let tree = UiTree::from_layout(&f4);
    let grid_id = tree.find("ItemGrid").expect("ItemGrid widget");
    let grid = tree.widget(grid_id).expect("ItemGrid widget data");
    let spec = matrix_spec(grid).expect("MatrixSpec");
    assert_eq!(spec.background, None);

    let geometry = MatrixGeometry::new(grid.absolute, &spec).expect("MatrixGeometry");
    let cell_0_0 = geometry
        .slot_rect(0, 0)
        .expect("cell (0, 0)")
        .intersect(&grid.clip);
    let cell_4_11 = geometry
        .slot_rect(4, 11)
        .expect("cell (4, 11)")
        .intersect(&grid.clip);

    assert_eq!(cell_0_0, RectI::new(36, 78, 22, 22));
    assert_eq!(cell_4_11, RectI::new(132, 342, 22, 22));

    let gap = PointI::new(58, 79);
    let hit_any = (0..12).any(|y| {
        (0..5).any(|x| {
            geometry
                .slot_rect(x, y)
                .map(|r| r.intersect(&grid.clip).contains(gap))
                .unwrap_or(false)
        })
    });
    assert!(!hit_any, "gap point (58, 79) must hit no cell");
}

#[test]
fn f3_equipment_slots_and_character_stats_geometry() {
    let [f3, _] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(12)]);
    let tree = UiTree::from_layout(&f3);

    let slot2_id = tree.find("EquipSlot2").expect("EquipSlot2");
    let slot12_id = tree.find("EquipSlot12").expect("EquipSlot12");
    let stats_id = tree.find("CharacterStats").expect("CharacterStats");

    let slot2 = tree.widget(slot2_id).unwrap();
    let slot12 = tree.widget(slot12_id).unwrap();
    let stats = tree.widget(stats_id).unwrap();

    assert_eq!(
        slot2.absolute.intersect(&slot2.clip),
        RectI::new(216, 78, 52, 30)
    );
    assert_eq!(
        slot12.absolute.intersect(&slot12.clip),
        RectI::new(276, 78, 52, 30)
    );
    assert_eq!(
        stats.absolute.intersect(&stats.clip),
        RectI::new(216, 122, 246, 72)
    );
}
