use super::geometry::equipment_slot_at;
use super::stat_alloc::{stat_allocation_hit, StatAllocationGeometry, StatHit};
use super::tooltip::{place_tooltip_clamped, TOOLTIP_FONT};
use super::{
    bind_legacy_f3_widgets, bind_legacy_f4_widgets, build_item_tooltip_lines,
    compose_legacy_f3_layout, equipment_slot_rect, f3_equip_slot_at, f4_bag_cell_at,
    inventory_cell_at, inventory_cell_rect, item_screen_layouts, prepare_legacy_f4_layout,
    topmost_item_screen, ItemScreenController, ItemTooltipInput, TooltipLine, F3_EQUIPMENT_HASH,
    F4_INVENTORY_HASH, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH,
    LEGACY_F3_TAB2_PET_HASH, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH,
};
use crate::event::UiEvent;
use crate::geometry::{PointI, RectI};
use crate::layout::ini::parse_layout;
use crate::layout::{RawValue, WndClass};
use crate::shell::DawnUiShell;
use crate::tree::{UiTree, WidgetFlags};
use crate::widgets::tooltip::measure_tooltip_size;
use jx2_app::input::MouseButton;
use jx2_item::{
    EquipmentSlot, InventoryLocation, ItemAttributeTables, ItemInstance, ItemTemplate, PlacedItem,
    ROOM_BAG, ROOM_EQUIP,
};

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

#[test]
fn legacy_f3_drag_keeps_attribute_pad_attached_and_hittable() {
    let frame = parse_layout(
        b"[MainHead]\n._WndType=WndImage\nLeft=1\nTop=55\nWidth=380\nHeight=500\nMoveable=1\n",
        LEGACY_F3_FRAME_HASH,
    );
    let equip = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=10\nTop=57\nWidth=360\nHeight=400\nDummyWnd=1\n\
          [AttributePad]\nLeft=368\nTop=-58\nWidth=178\nHeight=506\nDummyWnd=1\n\
          [AddAttrBtns]\n._WndType=WndButton\n._Parent=AttributePad\nLeft=124\nTop=320\nWidth=13\nHeight=13\n\
          [BtnAttribPointModifyOK]\n._WndType=WndButton\n._Parent=AttributePad\nLeft=135\nTop=410\nWidth=22\nHeight=15\n\
          [TxtCurLevelExp]\n._WndType=WndText\nLeft=18\nTop=388\nWidth=255\nHeight=14\n$PrefixText=Cur:\n\
          [TxtNextLevelExp]\n._WndType=WndText\nLeft=18\nTop=406\nWidth=255\nHeight=14\n$PrefixText=Next:\n",
        LEGACY_F3_EQUIP_HASH,
    );
    let composed = compose_legacy_f3_layout(&frame, &equip, [None; 4]);
    let loader = LayoutLoader::from_docs(vec![composed]);
    let mut shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));
    assert!(shell.open(LEGACY_F3_FRAME_HASH));
    {
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_f3_widgets(screen, |_| true);
        assert_eq!(screen.tree.roots().len(), 1);
        let head = screen.tree.find("MainHead").unwrap();
        let attr = screen.tree.find("AttributePad").unwrap();
        assert_eq!(screen.tree.root_of(attr), Some(head));
        assert_eq!(
            screen.tree.widget(attr).unwrap().absolute,
            RectI::new(379, 54, 178, 506)
        );
    }

    // Drag MainHead by (+40, +25) and verify AttributePad + AddAttrBtns follow and stay hittable.
    let metrics = crate::widgets::FixedMetrics { per_char: 7 };
    shell.handle_with(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 70),
            button: MouseButton::Left,
        },
        10,
        &metrics,
    );
    shell.handle_with(
        &UiEvent::MouseMove {
            pos: PointI::new(60, 95),
        },
        20,
        &metrics,
    );
    shell.handle_with(
        &UiEvent::MouseUp {
            pos: PointI::new(60, 95),
            button: MouseButton::Left,
        },
        30,
        &metrics,
    );

    let screen = &shell.screens()[0];
    let head_abs = screen
        .tree
        .widget(screen.tree.find("MainHead").unwrap())
        .unwrap()
        .absolute;
    let attr_abs = screen
        .tree
        .widget(screen.tree.find("AttributePad").unwrap())
        .unwrap()
        .absolute;
    let add_abs = screen
        .tree
        .widget(screen.tree.find("AddAttrBtns").unwrap())
        .unwrap()
        .absolute;
    let ok_abs = screen
        .tree
        .widget(screen.tree.find("BtnAttribPointModifyOK").unwrap())
        .unwrap()
        .absolute;
    assert_eq!(head_abs, RectI::new(41, 80, 380, 500));
    assert_eq!(attr_abs, RectI::new(419, 79, 178, 506));
    assert_eq!(add_abs, RectI::new(543, 399, 13, 13));
    assert_eq!(
        screen.tree.hit_test(add_abs.center()),
        screen.tree.find("AttributePad")
    );
    assert_eq!(
        screen.tree.hit_test(ok_abs.center()),
        screen.tree.find("BtnAttribPointModifyOK")
    );
}

#[test]
fn shared_f4_bag_cell_at_handles_legacy_primary_and_ext_bag() {
    let primary = prepare_legacy_f4_layout(&parse_layout(
        b"[MainHead]\nWidth=228\nHeight=400\nLeft=100\nTop=100\n\
          [ItemBox]\n._Parent=MainHead\nLeft=12\nTop=68\nWidth=205\nHeight=246\nHUnits=5\nVUnits=6\nUnitBorder=3\n",
        LEGACY_F4_INVENTORY_HASH,
    ));
    let ext = prepare_legacy_f4_layout(&parse_layout(
        b"[MainHead]\nWidth=223\nHeight=310\nLeft=350\nTop=100\n\
          [ItemBox]\n._Parent=MainHead\nLeft=12\nTop=34\nWidth=205\nHeight=246\nHUnits=5\nVUnits=6\nUnitBorder=3\n",
        LEGACY_F4_EXT_BAG_HASH,
    ));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![primary, ext]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F4_INVENTORY_HASH));
    assert!(shell.open(LEGACY_F4_EXT_BAG_HASH));
    for screen in shell.screens_mut() {
        bind_legacy_f4_widgets(screen);
    }

    // Primary ItemBox cell (0, 0) at (112+10, 168+10) = (122, 178)
    assert_eq!(f4_bag_cell_at(&shell, PointI::new(122, 178)), Some((0, 0)));
    // Extension bag ItemBox cell (0, 6) at (362+10, 134+10) = (372, 144)
    assert_eq!(f4_bag_cell_at(&shell, PointI::new(372, 144)), Some((0, 6)));
}

#[test]
fn shared_f3_equip_slot_at_returns_slot_and_respects_overlap() {
    let [f3, mut f4] = item_screen_layouts(&[EquipmentSlot::new(2), EquipmentSlot::new(5)]);
    let f4_root = f4.root.expect("F4 root section");
    f4.sections[f4_root]
        .explicit
        .insert("Left", RawValue::text("200"));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![f3, f4]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(F3_EQUIPMENT_HASH));
    let slot2_center = {
        let f3_screen = shell
            .screens()
            .iter()
            .find(|s| s.hash == F3_EQUIPMENT_HASH)
            .expect("F3 open");
        let id = f3_screen.tree.find("EquipSlot2").expect("EquipSlot2");
        f3_screen.tree.widget(id).unwrap().absolute.center()
    };
    assert_eq!(
        f3_equip_slot_at(&shell, slot2_center),
        Some(EquipmentSlot::new(2))
    );
    assert_eq!(f3_equip_slot_at(&shell, PointI::new(10, 10)), None);

    assert!(shell.open(F4_INVENTORY_HASH));
    let f4_root_rect = shell
        .screens()
        .iter()
        .find(|s| s.hash == F4_INVENTORY_HASH)
        .and_then(|s| s.tree.widget(s.root))
        .expect("F4 open")
        .absolute;
    assert!(
        f4_root_rect.contains(slot2_center),
        "F4 must overlap EquipSlot2 center to verify occlusion"
    );
    assert_eq!(f3_equip_slot_at(&shell, slot2_center), None);
}

#[test]
fn build_item_tooltip_lines_renders_vietnamese_equipment_fixture() {
    use jx2_item::{ItemCatalog, ItemKey, RawItemDetails};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    let tmp = std::env::temp_dir().join(format!("jx2_ui_tooltip_fixture_{}", std::process::id()));
    let item_dir = tmp.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create temp enhance dir");

    let mut header: Vec<&str> = vec!["Col"; 30];
    header[1] = "ID";
    header[20] = "Mi\u{00ea}u t\u{00b6}";
    let mut row: Vec<&str> = vec!["0"; 30];
    row[1] = "1";
    row[9] = "0";
    row[10] = "state_stamina_max_point_add";
    row[11] = "50;10";
    row[20] = "The luc +/1";
    row[28] = "1;10";
    row[29] = "1";
    let attr_tsv = format!("{}\n{}\n", header.join("\t"), row.join("\t"));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv.as_bytes())
        .expect("write item_attribute.txt");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        b"EnhanceNum\tOutEnhance\tInterEnhance\n1\t5\t5\n",
    )
    .expect("write weapon_enhance.txt");

    let vfs = VirtualFileSystem::new(&tmp, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load fixture tables");
    let _ = std::fs::remove_dir_all(&tmp);

    let mut cap_cols: Vec<&str> = vec![""; 28];
    cap_cols[0] = "Chien Cuong Than Du Can";
    cap_cols[1] = "0";
    cap_cols[2] = "103";
    cap_cols[3] = "30157";
    cap_cols[5] = "40000";
    cap_cols[7] = "200";
    cap_cols[8] = "25;17";
    cap_cols[14] = "79";
    cap_cols[15] = "1";
    cap_cols[20] = "Flavor text";
    cap_cols[27] = "2";
    let cap_tsv = format!("{}\n{}\n", vec!["Col"; 28].join("\t"), cap_cols.join("\t"));
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(cap_tsv.as_bytes());
    let key = ItemKey {
        genre: 0,
        detail: 103,
        particular: 30157,
    };
    let template = catalog.get(key).expect("cap template");

    let mut fields = [0u8; 81];
    fields[0x09..0x0b].copy_from_slice(&1u16.to_le_bytes()); // magic_id[0] = 1
    fields[0x0f..0x11].copy_from_slice(&(5u16 << 11).to_le_bytes()); // magic_level[0] = 5
    fields[0x15] = 0x1; // identified
    fields[0x19] = 15; // +15 enhancement
    fields[0x1a..0x1c].copy_from_slice(&200u16.to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&199u16.to_le_bytes());
    let item = ItemInstance::new(
        1,
        key,
        None,
        None,
        Some(RawItemDetails {
            fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("item instance");
    let placed = PlacedItem {
        item,
        location: InventoryLocation {
            room: ROOM_EQUIP,
            x: 0,
            y: 0,
        },
    };

    let call_tooltip = |p: &PlacedItem, tmpl: Option<&ItemTemplate>, eq: bool| {
        build_item_tooltip_lines(&ItemTooltipInput {
            key: p.item.key,
            template: tmpl,
            instance: Some(&p.item),
            equipped: eq,
            tables: Some(&tables),
            item_catalog: Some(&catalog),
            book_appendices: None,
            player: None,
            permission_ctx: None,
            enhance_catalog: None,
            skill_name: None,
            panel_price: None,
            book_affinity_bonus: None,
        })
    };

    let lines = call_tooltip(&placed, Some(template), true);
    let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
    let text_refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(texts[0], "[+15] Chien Cuong Than Du Can");
    assert_eq!(lines[0].first_color(), Some([238, 224, 196]));
    assert!(text_refs.contains(&"Ngoại phòng: +25"));
    assert!(text_refs.contains(&"Nội phòng: +17"));
    assert!(text_refs.contains(&"Độ bền: 199/200"));
    assert!(text_refs.contains(&"Cần: 0 chuyển 79 cấp"));
    assert!(text_refs.contains(&"Yêu cầu giới tính: Nam"));
    assert!(text_refs.contains(&format!("Yêu cầu lưu phái: {}", jx2_app::route_name(2)).as_str()));
    assert!(text_refs.contains(&"Flavor text"));
    assert!(text_refs.contains(&"Giá: 4 vàng"));
    assert!(
        text_refs.iter().all(|t| !t.contains("state_")),
        "tooltip must not expose raw state_* key: {text_refs:?}"
    );
    assert!(lines.iter().any(
        |l| l.plain_text().starts_with("The luc +") && l.first_color() == Some([130, 214, 165])
    ));

    // Unidentified item uses BAttr title colour and hides both affixes and durability.
    let mut unid = placed.clone();
    let unid_fields = &mut unid.item.details.as_mut().unwrap().fields;
    unid_fields[0x15] = 0x0;
    unid_fields[0x1c..0x1e].copy_from_slice(&0u16.to_le_bytes());
    let unid_lines = call_tooltip(&unid, Some(template), false);
    let unid_texts: Vec<String> = unid_lines.iter().map(TooltipLine::plain_text).collect();
    assert_eq!(unid_lines[0].first_color(), Some([72, 141, 255]));
    assert!(
        !unid_texts.iter().any(|t| t.starts_with("Độ bền:")),
        "unidentified item must hide durability: {unid_texts:?}"
    );
    assert!(
        !unid_texts.iter().any(|t| t.starts_with("The luc +")),
        "unidentified item must hide affixes: {unid_texts:?}"
    );

    // Identified broken ordinary equipment preserves red broken durability.
    let mut broken = placed.clone();
    broken.item.details.as_mut().unwrap().fields[0x1c..0x1e].copy_from_slice(&0u16.to_le_bytes());
    let broken_lines = call_tooltip(&broken, Some(template), true);
    assert!(broken_lines
        .iter()
        .any(|l| l.plain_text() == "Độ bền: 0/200" && l.first_color() == Some([235, 90, 90])));
}

#[test]
fn build_item_tooltip_lines_descriptions_books_and_durability_exclusions() {
    use jx2_item::{ItemCatalog, ItemKey, RawItemDetails};
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    let tmp = std::env::temp_dir().join(format!(
        "jx2_ui_tooltip_durability_exclusions_{}",
        std::process::id()
    ));
    let item_dir = tmp.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create temp enhance dir");

    let mut header: Vec<&str> = vec!["Col"; 30];
    header[1] = "ID";
    header[20] = "Mi\u{00ea}u t\u{00b6}";
    let mut row: Vec<&str> = vec!["0"; 30];
    row[1] = "1";
    row[9] = "0";
    row[10] = "state_stamina_max_point_add";
    row[11] = "50;10";
    row[20] = "The luc +/1";
    row[28] = "1;10";
    row[29] = "1";
    let attr_tsv = format!("{}\n{}\n", header.join("\t"), row.join("\t"));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv.as_bytes())
        .expect("write item_attribute.txt");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        b"EnhanceNum\tOutEnhance\tInterEnhance\n1\t5\t5\n",
    )
    .expect("write weapon_enhance.txt");

    let vfs = VirtualFileSystem::new(&tmp, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load fixture tables");
    let _ = std::fs::remove_dir_all(&tmp);

    let make_catalog_row = |name: &str, genre: u8, detail: u8, desc: &str| -> String {
        let mut cols: Vec<String> = vec![String::new(); 21];
        cols[0] = name.to_string();
        cols[1] = genre.to_string();
        cols[2] = detail.to_string();
        cols[3] = "1".to_string();
        cols[20] = desc.to_string();
        cols.join("\t")
    };
    let mut catalog_tsv = format!("{}\n", vec!["Col"; 21].join("\t"));
    for (name, genre, detail, desc) in [
        ("HorseItem", 0u8, 0x69u8, "Swift steed"),
        ("MainBook", 0, 0x6b, "Ancient main manual"),
        ("Detail6cEquip", 0, 0x6c, "Eligible detail 0x6c"),
        ("Detail6dEquip", 0, 0x6d, "Eligible detail 0x6d"),
        ("Detail6eEquip", 0, 0x6e, "Eligible detail 0x6e"),
        ("SubBook", 0, 0x70, "Ancient sub manual"),
        ("Coat77", 0, 0x77, "Ornament 0x77"),
        ("Coat78", 0, 0x78, "Ornament 0x78"),
        ("Coat79", 0, 0x79, "Ornament 0x79"),
        ("LeftPearl", 0, 0x7a, "Left pearl flavor"),
        ("CapEquip", 0, 103, "Cap flavor"),
        ("RingEquip", 0, 102, "Ring flavor"),
        ("UsablePill", 1, 0, "Consumable flavor"),
    ] {
        catalog_tsv.push_str(&make_catalog_row(name, genre, detail, desc));
        catalog_tsv.push('\n');
    }
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(catalog_tsv.as_bytes());

    let make_placed = |genre: u8, detail: u8, flags: u32, cur: u16, max: u16| -> PlacedItem {
        let mut fields = [0u8; 81];
        fields[0x09..0x0b].copy_from_slice(&1u16.to_le_bytes()); // magic_id[0] = 1
        fields[0x0f..0x11].copy_from_slice(&(5u16 << 11).to_le_bytes()); // magic_level[0] = 5
        fields[0x15..0x19].copy_from_slice(&flags.to_le_bytes());
        fields[0x1a..0x1c].copy_from_slice(&max.to_le_bytes());
        fields[0x1c..0x1e].copy_from_slice(&cur.to_le_bytes());
        PlacedItem {
            item: ItemInstance::new(
                1,
                ItemKey {
                    genre,
                    detail,
                    particular: 1,
                },
                None,
                None,
                Some(RawItemDetails {
                    fields,
                    custom_tail: Vec::new(),
                }),
            )
            .expect("item"),
            location: InventoryLocation {
                room: ROOM_EQUIP,
                x: 0,
                y: 0,
            },
        }
    };

    let call_tooltip = |p: &PlacedItem, tmpl: Option<&ItemTemplate>, eq: bool| {
        build_item_tooltip_lines(&ItemTooltipInput {
            key: p.item.key,
            template: tmpl,
            instance: Some(&p.item),
            equipped: eq,
            tables: Some(&tables),
            item_catalog: Some(&catalog),
            book_appendices: None,
            player: None,
            permission_ctx: None,
            enhance_catalog: None,
            skill_name: None,
            panel_price: None,
            book_affinity_bonus: None,
        })
    };

    // Positive controls: eligible equipment including detail 0x6c..=0x6e and cap show description, durability, and affix.
    for (detail, desc) in [
        (0x6cu8, "Eligible detail 0x6c"),
        (0x6d, "Eligible detail 0x6d"),
        (0x6e, "Eligible detail 0x6e"),
        (103, "Cap flavor"),
        (102, "Ring flavor"),
    ] {
        let placed = make_placed(0, detail, 0x1, 199, 200);
        let tmpl = catalog.get(placed.item.key);
        let lines = call_tooltip(&placed, tmpl, true);
        let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
        assert!(
            texts.iter().any(|t| t == desc),
            "detail 0x{detail:x} must show description: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Độ bền: 199/200"),
            "detail 0x{detail:x} must show durability: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.starts_with("The luc +")),
            "detail 0x{detail:x} must resolve affix: {texts:?}"
        );
    }

    // Books (0x6b and 0x70) with the exact same bytes show description but suppress durability and affixes.
    for (detail, desc) in [
        (0x6bu8, "Ancient main manual"),
        (0x70, "Ancient sub manual"),
    ] {
        let placed = make_placed(0, detail, 0x1, 199, 200);
        let tmpl = catalog.get(placed.item.key);
        let lines = call_tooltip(&placed, tmpl, true);
        let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
        assert!(
            texts.iter().any(|t| t == desc),
            "book 0x{detail:x} must show description: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.starts_with("Độ bền:")),
            "book 0x{detail:x} must suppress durability: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.starts_with("The luc +")),
            "book 0x{detail:x} must suppress spurious affixes: {texts:?}"
        );
    }

    // All documented durability-excluded details hide durability while keeping descriptions visible.
    for (detail, desc) in [
        (0x69u8, "Swift steed"),
        (0x77, "Ornament 0x77"),
        (0x78, "Ornament 0x78"),
        (0x79, "Ornament 0x79"),
        (0x7a, "Left pearl flavor"),
    ] {
        let placed = make_placed(0, detail, 0x1, 199, 200);
        let tmpl = catalog.get(placed.item.key);
        let lines = call_tooltip(&placed, tmpl, true);
        let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
        assert!(
            texts.iter().any(|t| t == desc),
            "detail 0x{detail:x} must show description: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.starts_with("Độ bền:")),
            "detail 0x{detail:x} must suppress durability: {texts:?}"
        );
    }

    // Flag 0x10000 suppresses durability even on identified ordinary equipment, while keeping affixes and description.
    let masked = make_placed(0, 103, 0x1 | 0x10000, 199, 200);
    let masked_lines = call_tooltip(&masked, catalog.get(masked.item.key), true);
    let masked_texts: Vec<String> = masked_lines.iter().map(TooltipLine::plain_text).collect();
    assert!(masked_texts.iter().any(|t| t == "Cap flavor"));
    assert!(masked_texts.iter().any(|t| t.starts_with("The luc +")));
    assert!(
        !masked_texts.iter().any(|t| t.starts_with("Độ bền:")),
        "flags & 0x10000 must suppress durability: {masked_texts:?}"
    );

    // Usable consumable (genre 1) shows description and no durability.
    let usable = make_placed(1, 0, 0x1, 199, 200);
    let usable_lines = call_tooltip(&usable, catalog.get(usable.item.key), false);
    assert!(usable_lines
        .iter()
        .any(|l| l.plain_text() == "Consumable flavor"));
    assert!(!usable_lines
        .iter()
        .any(|l| l.plain_text().starts_with("Độ bền:")));

    // Identified broken detail 0x6c shows red durability.
    let broken_6c = make_placed(0, 0x6c, 0x1, 0, 200);
    let broken_6c_lines = call_tooltip(&broken_6c, catalog.get(broken_6c.item.key), true);
    assert!(broken_6c_lines
        .iter()
        .any(|l| l.plain_text() == "Độ bền: 0/200" && l.first_color() == Some([235, 90, 90])));
}

#[test]
fn f3_tab_overlap_gating_wndtitle_and_tab1_prefix_promotion() {
    let frame = parse_layout(
        b"[MainHead]\n._WndType=WndImage\nLeft=1\nTop=55\nWidth=380\nHeight=500\n\
          [WndTitle]\n._Parent=MainHead\nLeft=0\nTop=8\nWidth=340\nHeight=16\n$Text=OldTitle\n\
          [BtnInfoPad_0]\n._WndType=WndLabeledBtn\nLeft=5\nTop=31\nWidth=75\nHeight=20\n$Label=Trang b\xE1\xBB\x8B\n\
          [BtnInfoPad_1]\n._WndType=WndLabeledBtn\nLeft=81\nTop=31\nWidth=75\nHeight=20\n$Label=Tin t\xE1\xBB\xA9c\n\
          [BtnInfoPad_2]\n._WndType=WndLabeledBtn\nLeft=158\nTop=31\nWidth=75\nHeight=20\n$Label=Th\xC3\xBA nu\xC3\xB4i\n\
          [BtnInfoPad_3]\n._WndType=WndLabeledBtn\nLeft=232\nTop=31\nWidth=75\nHeight=20\n$Tip=Th\xC3\xB4ng tin s\xC6\xB0 \xC4\x91\xE1\xBB\x93\n$Label=Th\xC3\xB4ng tin s\xC6\xB0 \xC4\x91\xE1\xBB\x93\n\
          [BtnInfoPad_4]\n._WndType=WndLabeledBtn\nLeft=309\nTop=31\nWidth=75\nHeight=20\n$Tip=Th\xC3\xB4ng tin k\xE1\xBA\xBFt h\xC3\xB4n\n$Label=Th\xC3\xB4ng tin k\xE1\xBA\xBFt h\xC3\xB4n\n",
        LEGACY_F3_FRAME_HASH,
    );
    let equip = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=10\nTop=57\nWidth=360\nHeight=400\nDummyWnd=1\n$WndTitle=Nh\xC3\xA2n v\xE1\xBA\xADt\n\
          [AttributePad]\nLeft=368\nTop=-58\nWidth=178\nHeight=506\nDummyWnd=1\n",
        LEGACY_F3_EQUIP_HASH,
    );
    let tab1 = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=0\nTop=53\nWidth=0\nHeight=0\n$WndTitle=Nh\xC3\xA2n v\xE1\xBA\xADt\n\
          [Name]\n._WndType=WndText\nLeft=118\nTop=166\nWidth=100\nHeight=12\n$Text=T\xC3\xAAn\n\
          [Level]\n._WndType=WndText\nLeft=22\nTop=260\nWidth=170\nHeight=14\n$PrefixText=C\xE1\xBA\xA5p:\n$Text=C\xE1\xBA\xA5p:\n\
          [Tong]\n._WndType=WndText\nLeft=22\nTop=365\nWidth=170\nHeight=15\n$PrefixText=Bang ph\xC3\xA1i:\n$Text=Ch\xC6\xB0a\n\
          [Brother]\n._WndType=WndText\nLeft=39\nTop=308\nWidth=170\nHeight=15\n$PrefixText=K\xE1\xBA\xBFt ngh\xC4\xA9a:\n\
          [TitleList_List]\n._WndType=WndList\nLeft=0\nTop=0\nWidth=50\nHeight=90\n",
        LEGACY_F3_TAB1_BASE_INFO_HASH,
    );
    let tab2 = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=0\nTop=57\nWidth=390\nHeight=388\n$WndTitle=Th\xC3\xB4ng tin b\xE1\xBA\xA1n \xC4\x91\xE1\xBB\x93ng h\xC3\xA0nh\n",
        LEGACY_F3_TAB2_PET_HASH,
    );
    let composed = compose_legacy_f3_layout(&frame, &equip, [Some(&tab1), Some(&tab2), None, None]);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![composed]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F3_FRAME_HASH));

    let mut controller = ItemScreenController::new(ROOM_BAG);
    {
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_f3_widgets(screen, |_| true);
        controller.set_f3_tab(screen, 0);

        // Unsynced & unmarried: BtnInfoPad_3 and BtnInfoPad_4 are hidden; WndTitle updated from Tab 0 $WndTitle.
        let btn3 = screen.tree.find("BtnInfoPad_3").unwrap();
        let btn4 = screen.tree.find("BtnInfoPad_4").unwrap();
        assert!(screen
            .tree
            .widget(btn3)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(screen
            .tree
            .widget(btn4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        let title_id = screen.tree.find("WndTitle").unwrap();
        assert_eq!(
            screen.tree.widget(title_id).unwrap().class,
            WndClass::WndText
        );
        assert_eq!(
            screen
                .tree
                .widget(title_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("Nhân vật")
        );

        // BtnInfoPad_3/4 disambiguated labels + preserved $Tip.
        assert_eq!(
            screen
                .tree
                .widget(btn3)
                .unwrap()
                .props
                .get_text("$Label")
                .as_deref(),
            Some("Sư đồ")
        );
        assert_eq!(
            screen
                .tree
                .widget(btn4)
                .unwrap()
                .props
                .get_text("$Label")
                .as_deref(),
            Some("Kết hôn")
        );
        assert_eq!(
            screen
                .tree
                .widget(btn3)
                .unwrap()
                .props
                .get_text("$Tip")
                .as_deref(),
            Some("Thông tin sư đồ")
        );
        assert_eq!(
            screen
                .tree
                .widget(btn4)
                .unwrap()
                .props
                .get_text("$Tip")
                .as_deref(),
            Some("Thông tin kết hôn")
        );

        // Tab 1 promotion & colliding/internal hiding.
        for promoted in ["TabPage_1_Name", "TabPage_1_Level", "TabPage_1_Tong"] {
            let id = screen.tree.find(promoted).unwrap();
            assert_eq!(
                screen.tree.widget(id).unwrap().class,
                WndClass::WndPrefixText
            );
        }
        for hidden in ["TabPage_1_Brother", "TabPage_1_TitleList_List"] {
            let id = screen.tree.find(hidden).unwrap();
            assert!(screen
                .tree
                .widget(id)
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN));
        }

        // Enable marriage only -> BtnInfoPad_4 compacts to slot 3 (Left=232); then enable Master/Prentice -> BtnInfoPad_4 shifts to slot 4 where MainHead + (380, 40) -> (381, 95) hits it.
        controller.set_f3_marriage_enabled(Some(screen), true);
        assert_eq!(screen.tree.widget(btn4).unwrap().local.x, 232);
        controller.set_f3_master_prentice_enabled(Some(screen), true);
        assert!(!screen
            .tree
            .widget(btn3)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert!(!screen
            .tree
            .widget(btn4)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
        assert_eq!(screen.tree.widget(btn4).unwrap().local.x, 309);
        assert_eq!(
            screen.tree.hit_test_interactive(PointI::new(381, 95)),
            Some(btn4)
        );

        // Switching to Tab 2 updates WndTitle.
        controller.set_f3_tab(screen, 2);
        assert_eq!(
            screen
                .tree
                .widget(title_id)
                .unwrap()
                .props
                .get_text("$Text")
                .as_deref(),
            Some("Thông tin bạn đồng hành")
        );
    }
}
