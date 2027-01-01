use std::sync::atomic::{AtomicUsize, Ordering};

use jx2_item::{
    BookAppendixCatalog, EnhanceCatalog, EquipEligibilityContext, ItemAttributeTables, ItemCatalog,
    ItemInstance, ItemKey, ItemPermissionContext, RawItemDetails,
};
use jx2_ui::item_screen::{
    build_item_tooltip_lines, draw_item_tooltip_lines, format_vietnamese_price,
    split_affix_rich_text, ItemTooltipInput, TooltipLine,
};
use jx2_ui::render::DrawItem;
use jx2_ui::widgets::FixedMetrics;
use jx2_ui::{DrawList, PointI, WidgetId};
use jx2_vfs::{FindFileMode, Vfs};

#[test]
fn format_vietnamese_price_cases() {
    assert_eq!(format_vietnamese_price(40_000), "Giá: 4 vàng");
    assert_eq!(
        format_vietnamese_price(12_345),
        "Giá: 1 vàng 23 bạc 45 đồng"
    );
    assert_eq!(format_vietnamese_price(0), "Giá: 0 đồng");
    assert_eq!(format_vietnamese_price(100), "Giá: 1 bạc");
    assert_eq!(format_vietnamese_price(99), "Giá: 99 đồng");
    assert_eq!(format_vietnamese_price(10_005), "Giá: 1 vàng 5 đồng");
    assert_eq!(format_vietnamese_price(-10), "Giá: 0 đồng");
}

#[test]
fn split_affix_rich_text_splits_enter_and_colors() {
    let fallback = [130, 214, 165];
    let rows = split_affix_rich_text("<color=Blue2>Sinh lực +5<color><enter>Nội lực +3", fallback);
    assert_eq!(
        rows,
        vec![
            ("Sinh lực +5".to_string(), [76, 151, 255]),
            ("Nội lực +3".to_string(), fallback),
        ]
    );

    // Without an explicit `<color>` reset, `RichText` keeps `Blue2` across `<enter>`.
    let unclosed = split_affix_rich_text("<color=Blue2>Sinh lực +5<enter>Nội lực +3", fallback);
    assert_eq!(
        unclosed,
        vec![
            ("Sinh lực +5".to_string(), [76, 151, 255]),
            ("Nội lực +3".to_string(), [76, 151, 255]),
        ]
    );
}

#[test]
fn split_affix_rich_text_plain_uses_fallback() {
    let fallback = [156, 161, 170];
    assert_eq!(
        split_affix_rich_text("Thể lực +12", fallback),
        vec![("Thể lực +12".to_string(), fallback)]
    );
    assert!(split_affix_rich_text("   <enter>  ", fallback).is_empty());
}

fn load_empty_attribute_tables() -> ItemAttributeTables {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "jx2_ui_empty_attr_tables_{}_{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed),
    ));
    let item_dir = root.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&enhance_dir).expect("create temp enhance dir");
    std::fs::write(item_dir.join("item_attribute.txt"), "ID\tName\r\n")
        .expect("write empty item_attribute.txt");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n",
    )
    .expect("write empty weapon_enhance.txt");
    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load empty attribute tables");
    let _ = std::fs::remove_dir_all(&root);
    tables
}

fn make_catalog_row(overrides: &[(usize, &str)], len: usize) -> String {
    let mut cols: Vec<&str> = vec![""; len];
    for &(idx, val) in overrides {
        cols[idx] = val;
    }
    cols.join("\t")
}

fn base_player() -> EquipEligibilityContext {
    EquipEligibilityContext {
        level: 50,
        reborn_count: Some(0),
        equip_level_reduction: 0,
        sex: 1,
        figure: 0,
        route: 2,
        allowed_weapon_mask: u32::MAX,
        pk_mode: Some(0),
        slot_lock_mask: Some(0),
        faction_reputation: Some(0),
        task_6b3_state: Some(0),
        costume_appearance_valid: Some((true, true)),
    }
}

#[test]
fn template_preview_without_tables() {
    let header = vec!["Col"; 28].join("\t");
    let weapon_row = make_catalog_row(
        &[
            (0, "Thanh Long Kiem"),
            (1, "0"),
            (2, "2"),
            (3, "101"),
            (4, "0"), // zero weight must still render
            (5, "25000"),
            (9, "100;150"),
            (10, "40;60"),
            (14, "79"),
            (20, "Bao kiem truyen thuyet"),
            (27, "2"),
        ],
        28,
    );
    let pill_row = make_catalog_row(
        &[
            (0, "Kim Sang Duoc"),
            (1, "1"),
            (2, "0"),
            (3, "1"),
            (4, "1"),
            (5, "500"),
            (15, "30"), // 30s consumable duration
            (20, "Hoi phuc sinh luc"),
        ],
        28,
    );
    let jue_row = make_catalog_row(
        &[
            (0, "Yeu Quyet Doc Lap"),
            (1, "2"),
            (2, "6"),
            (3, "50"),
            (4, "0"),
            (5, "1000"),
            (7, "77"),
            (20, "Mo ta yeu quyet"),
        ],
        28,
    );
    let tsv = format!("{header}\n{weapon_row}\n{pill_row}\n{jue_row}\n");
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(tsv.as_bytes());

    // Weapon template preview without tables, instance, or player context, with panel offer price override.
    let weapon_key = ItemKey {
        genre: 0,
        detail: 2,
        particular: 101,
    };
    let lines = build_item_tooltip_lines(&ItemTooltipInput {
        key: weapon_key,
        template: catalog.get(weapon_key),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: None,
        permission_ctx: None,
        skill_name: None,
        panel_price: Some(12_345),
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
    assert_eq!(texts[0], "Thanh Long Kiem");
    assert!(texts.iter().any(|t| t == "Ngoại công: 100-150"));
    assert!(texts.iter().any(|t| t == "Nội công: 40-60"));
    assert!(texts.iter().any(|t| t == "Nặng: 0"));
    assert!(texts.iter().any(|t| t == "Cần: 0 chuyển 79 cấp"));
    assert!(
        lines
            .iter()
            .find(|l| l.plain_text() == "Cần: 0 chuyển 79 cấp")
            .unwrap()
            .first_color()
            == Some([220, 220, 220]),
        "template preview must not color base requirement red"
    );
    assert!(texts
        .iter()
        .any(|t| t == &format!("Yêu cầu lưu phái: {}", jx2_app::route_name(2))));
    assert!(texts.iter().any(|t| t == "Bao kiem truyen thuyet"));
    assert!(texts.iter().any(|t| t == "Giá: 1 vàng 23 bạc 45 đồng"));
    assert!(!texts.iter().any(|t| t.starts_with("Độ bền:")));

    // Absent tables (`tables: None`) vs present tables with empty affixes (`tables: Some(...)`).
    let empty_tables = load_empty_attribute_tables();
    let lines_with_empty_tables = build_item_tooltip_lines(&ItemTooltipInput {
        key: weapon_key,
        template: catalog.get(weapon_key),
        instance: None,
        equipped: false,
        tables: Some(&empty_tables),
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: None,
        permission_ctx: None,
        skill_name: None,
        panel_price: Some(12_345),
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    assert_eq!(
        lines_with_empty_tables
            .iter()
            .map(TooltipLine::plain_text)
            .collect::<Vec<_>>(),
        texts,
        "present tables with empty affixes must match absent-tables template preview"
    );

    // Instance with missing `RawItemDetails` (`details: None`) works with and without tables.
    let inst_no_details =
        ItemInstance::new(10, weapon_key, None, None, None).expect("instance without details");
    for tables_opt in [None, Some(&empty_tables)] {
        let no_det_lines = build_item_tooltip_lines(&ItemTooltipInput {
            key: weapon_key,
            template: catalog.get(weapon_key),
            instance: Some(&inst_no_details),
            equipped: false,
            tables: tables_opt,
            item_catalog: Some(&catalog),
            book_appendices: None,
            player: None,
            permission_ctx: None,
            skill_name: None,
            panel_price: Some(12_345),
            book_affinity_bonus: None,
            enhance_catalog: None,
        });
        let no_det_texts: Vec<String> = no_det_lines.iter().map(TooltipLine::plain_text).collect();
        assert_eq!(no_det_texts[0], "Thanh Long Kiem");
        assert_eq!(
            no_det_lines[0].first_color(),
            Some([238, 224, 196]),
            "instance without details must not be colored unidentified"
        );
        assert!(no_det_texts.iter().any(|t| t == "Ngoại công: 100-150"));
        assert!(no_det_texts.iter().any(|t| t == "Nặng: 0"));
        assert!(no_det_texts.iter().any(|t| t == "Bao kiem truyen thuyet"));
        assert!(no_det_texts
            .iter()
            .any(|t| t == "Giá: 1 vàng 23 bạc 45 đồng"));
        assert!(!no_det_texts.iter().any(|t| t.starts_with("Độ bền:")));
    }

    // Consumable template preview shows positive duration without attribute tables.
    let pill_key = ItemKey {
        genre: 1,
        detail: 0,
        particular: 1,
    };
    let pill_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key: pill_key,
        template: catalog.get(pill_key),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: None,
        permission_ctx: None,
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let pill_texts: Vec<String> = pill_lines.iter().map(TooltipLine::plain_text).collect();
    assert!(pill_texts.iter().any(|t| t == "Thời gian duy trì: 30 giây"));
    assert!(pill_texts.iter().any(|t| t == "Nặng: 1"));
    assert!(pill_texts.iter().any(|t| t == "Hoi phuc sinh luc"));
    assert!(pill_texts.iter().any(|t| t == "Giá: 5 bạc"));

    // Standalone yếu quyết (2, 6, p) uses common template path without book header/affinities.
    let jue_key = ItemKey {
        genre: 2,
        detail: 6,
        particular: 50,
    };
    let jue_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key: jue_key,
        template: catalog.get(jue_key),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: None,
        permission_ctx: None,
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let jue_texts: Vec<String> = jue_lines.iter().map(TooltipLine::plain_text).collect();
    assert_eq!(jue_texts[0], "Yeu Quyet Doc Lap");
    assert!(jue_texts.iter().any(|t| t == "Mo ta yeu quyet"));
    assert!(!jue_texts.iter().any(|t| t.starts_with("Cấp:")));
    assert!(!jue_texts.iter().any(|t| t.starts_with("Bảng phụ lục:")));
}

#[test]
fn item_permissions_and_requirements() {
    let header = vec!["Col"; 28].join("\t");
    let cap_row = make_catalog_row(
        &[
            (0, "Hoang Kim Quan"),
            (1, "0"),
            (2, "103"),
            (3, "202"),
            (4, "5"),
            (5, "10000"),
            (14, "120"), // 1 chuyển 20 cấp
            (15, "1"),   // Nam
            (16, "2"),   // required_figure = 2 - 1 = 1 (Nam khôi ngô)
            (20, "Mu hoang kim"),
            (25, "1"), // denies sell and trade unless runtime override
            (26, "0"), // allows drop
            (27, "3"), // route 3
        ],
        28,
    );
    let tsv = format!("{header}\n{cap_row}\n");
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(tsv.as_bytes());
    let key = ItemKey {
        genre: 0,
        detail: 103,
        particular: 202,
    };
    let template = catalog.get(key).expect("cap template");

    // Unmet player: level 50 reborn 0, reduction 10 -> effective 110 (1 chuyển 10 cấp), figure 0 != 1, route 2 != 3.
    let unmet_player = EquipEligibilityContext {
        level: 50,
        reborn_count: Some(0),
        equip_level_reduction: 10,
        figure: 0,
        route: 2,
        ..base_player()
    };
    let lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: Some(template),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: Some(&unmet_player),
        permission_ctx: Some(ItemPermissionContext {
            item_flags: Some(0x1),
            player_state_ae: None,
            item_flag_c00: None,
            can_split: Some(false),
        }),
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let lv_line = lines
        .iter()
        .find(|l| l.plain_text() == "Cần: 1 chuyển 10 cấp")
        .expect("effective level line");
    assert_eq!(lv_line.first_color(), Some([235, 90, 90]));
    let fig_line = lines
        .iter()
        .find(|l| l.plain_text() == "Yêu cầu hình thể: Nam khôi ngô")
        .expect("figure line");
    assert_eq!(fig_line.first_color(), Some([235, 90, 90]));
    let route_line = lines
        .iter()
        .find(|l| l.plain_text() == format!("Yêu cầu lưu phái: {}", jx2_app::route_name(3)))
        .expect("mismatching route must be shown");
    assert_eq!(route_line.first_color(), Some([235, 90, 90]));

    // Permissions row: Bán tiệm (gray), Giao dịch (gray), Vứt bỏ (normal), Tách (gray) on one row without literal markup.
    let perm_line = lines
        .iter()
        .find(|l| l.plain_text() == "Bán tiệm, Giao dịch, Vứt bỏ, Tách")
        .expect("permissions line in legacy order");
    assert!(
        !perm_line.plain_text().contains("<color"),
        "no literal markup allowed"
    );
    let color_of = |tok: &str| {
        perm_line
            .spans
            .iter()
            .find(|s| s.text == tok)
            .map(|s| s.color)
            .expect("permission token span")
    };
    assert_eq!(color_of("Bán tiệm"), [156, 161, 170]);
    assert_eq!(color_of("Giao dịch"), [156, 161, 170]);
    assert_eq!(color_of("Vứt bỏ"), [220, 220, 220]);
    assert_eq!(color_of("Tách"), [156, 161, 170]);

    // Verify inline span drawing measures and places each span on the same row without clipping or overlap.
    let mut draw = DrawList::default();
    let metrics = FixedMetrics { per_char: 7 };
    let rect = draw_item_tooltip_lines(
        &mut draw,
        WidgetId::new(0, 0),
        PointI::new(10, 10),
        (800, 600),
        &lines,
        [130, 140, 160, 255],
        &metrics,
    );
    let perm_cmds: Vec<_> = draw
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text(cmd)
                if matches!(
                    cmd.text.as_ref(),
                    "Bán tiệm" | "Giao dịch" | "Vứt bỏ" | "Tách"
                ) =>
            {
                Some(cmd)
            }
            _ => None,
        })
        .collect();
    assert_eq!(perm_cmds.len(), 4);
    let row_y = perm_cmds[0].rect.y;
    for pair in perm_cmds.windows(2) {
        assert_eq!(pair[1].rect.y, row_y, "all permission spans share one row");
        assert!(
            pair[1].rect.x >= pair[0].rect.x + pair[0].rect.width,
            "inline spans must not overlap"
        );
    }
    let last = perm_cmds.last().unwrap();
    assert!(
        last.rect.x + last.rect.width <= rect.x + rect.width,
        "inline spans must not clip outside tooltip box"
    );

    // Met player: level 10 reborn 1 with reduction 10 -> combined 110 >= 110; matching figure 1; matching route 3 hidden.
    let met_player = EquipEligibilityContext {
        level: 10,
        reborn_count: Some(1),
        equip_level_reduction: 10,
        figure: 1,
        route: 3,
        ..base_player()
    };
    let met_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: Some(template),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: Some(&met_player),
        permission_ctx: None,
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    assert_eq!(
        met_lines
            .iter()
            .find(|l| l.plain_text() == "Cần: 1 chuyển 10 cấp")
            .unwrap()
            .first_color(),
        Some([220, 220, 220])
    );
    assert_eq!(
        met_lines
            .iter()
            .find(|l| l.plain_text() == "Yêu cầu hình thể: Nam khôi ngô")
            .unwrap()
            .first_color(),
        Some([220, 220, 220])
    );
    assert!(
        !met_lines
            .iter()
            .any(|l| l.plain_text().starts_with("Yêu cầu lưu phái:")),
        "matching route must be hidden when player context is present"
    );

    // Exact level-requirement boundary: combined == eff - 1 (109 < 110 -> red) vs combined == eff (110 == 110 -> normal).
    let just_below_player = EquipEligibilityContext {
        level: 9,
        reborn_count: Some(1),
        equip_level_reduction: 10,
        figure: 1,
        route: 3,
        ..base_player()
    };
    let just_below_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: Some(template),
        instance: None,
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: None,
        player: Some(&just_below_player),
        permission_ctx: None,
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    assert_eq!(
        just_below_lines
            .iter()
            .find(|l| l.plain_text() == "Cần: 1 chuyển 10 cấp")
            .expect("boundary eff line")
            .first_color(),
        Some([235, 90, 90]),
        "combined == eff - 1 must be colored unmet red"
    );

    // Level-requirement clamp boundary: equip_level_reduction >= base_lv clamps effective requirement to 1 (0 chuyển 1 cấp).
    for reduction in [120i16, 150i16] {
        let clamped_player = EquipEligibilityContext {
            level: 1,
            reborn_count: Some(0),
            equip_level_reduction: reduction,
            figure: 1,
            route: 3,
            ..base_player()
        };
        let clamped_lines = build_item_tooltip_lines(&ItemTooltipInput {
            key,
            template: Some(template),
            instance: None,
            equipped: false,
            tables: None,
            item_catalog: Some(&catalog),
            book_appendices: None,
            player: Some(&clamped_player),
            permission_ctx: None,
            skill_name: None,
            panel_price: None,
            book_affinity_bonus: None,
            enhance_catalog: None,
        });
        assert_eq!(
            clamped_lines
                .iter()
                .find(|l| l.plain_text() == "Cần: 0 chuyển 1 cấp")
                .expect("clamped level requirement line")
                .first_color(),
            Some([220, 220, 220])
        );
    }

    // Permission differences between two instances sharing the exact same template (via `ItemPermissionContext::from_item`).
    let make_flagged_inst = |id: u32, flags: u32| {
        let mut fields = [0u8; 81];
        fields[0x15..0x19].copy_from_slice(&flags.to_le_bytes());
        ItemInstance::new(
            id,
            key,
            None,
            None,
            Some(RawItemDetails {
                fields,
                custom_tail: Vec::new(),
            }),
        )
        .expect("flagged instance")
    };
    let inst_normal = make_flagged_inst(1, 0x1);
    let inst_locked = make_flagged_inst(2, 0x1 | 0x10);
    let inst_trade_override = make_flagged_inst(3, 0x1 | 0x20);
    let perm_color = |inst: &ItemInstance, token: &str| {
        let out = build_item_tooltip_lines(&ItemTooltipInput {
            key,
            template: Some(template),
            instance: Some(inst),
            equipped: false,
            tables: None,
            item_catalog: Some(&catalog),
            book_appendices: None,
            player: None,
            permission_ctx: None,
            skill_name: None,
            panel_price: None,
            book_affinity_bonus: None,
            enhance_catalog: None,
        });
        out.iter()
            .find(|l| l.plain_text().contains("Bán tiệm"))
            .expect("permissions row")
            .spans
            .iter()
            .find(|s| s.text == token)
            .expect("token span")
            .color
    };
    // Normal instance on col25=1, col26=0: trade denied (gray), drop allowed (normal).
    assert_eq!(perm_color(&inst_normal, "Giao dịch"), [156, 161, 170]);
    assert_eq!(perm_color(&inst_normal, "Vứt bỏ"), [220, 220, 220]);
    // Locked instance (0x1 | 0x10) on the same template: drop also becomes denied (gray).
    assert_eq!(perm_color(&inst_locked, "Giao dịch"), [156, 161, 170]);
    assert_eq!(perm_color(&inst_locked, "Vứt bỏ"), [156, 161, 170]);
    // Trade-override instance (0x1 | 0x20) on the same template: trade becomes allowed (normal), sell stays denied (gray).
    assert_eq!(
        perm_color(&inst_trade_override, "Giao dịch"),
        [220, 220, 220]
    );
    assert_eq!(
        perm_color(&inst_trade_override, "Bán tiệm"),
        [156, 161, 170]
    );
}

#[test]
fn book_tooltip_uses_instance_and_socket_names() {
    let header = vec!["Col"; 30].join("\t");
    let main_book = make_catalog_row(
        &[
            (0, "Chiem Y Pho"),
            (1, "0"),
            (2, "107"), // 0x6b main book
            (3, "30051"),
            (4, "1"),
            (5, "50000"),
            (7, "420"), // miji_skill_id
            (20, "Bi kip tuyet hoc"),
            (24, "70"), // required_level for book
            (25, "0;60"),
            (26, "0"),
        ],
        30,
    );
    let sub_book = make_catalog_row(
        &[
            (0, "Chiem Y Phu Ban"),
            (1, "0"),
            (2, "112"), // 0x70 sub-book
            (3, "30052"),
            (4, "1"),
            (5, "30000"),
            (7, "420"), // miji_skill_id
            (20, "Mat tich phu"),
            (24, "70"),
            (25, "0;60"),
            (26, "0"),
        ],
        30,
    );
    let jue_a = make_catalog_row(
        &[
            (0, "Yeu Quyet Ngoai 1"),
            (1, "2"),
            (2, "6"),
            (3, "101"),
            (7, "11"), // addenda_id = 11 (type 1)
        ],
        30,
    );
    let jue_b = make_catalog_row(
        &[
            (0, "Yeu Quyet Ho Tro"),
            (1, "2"),
            (2, "6"),
            (3, "102"),
            (7, "12"), // addenda_id = 12 (type 3)
        ],
        30,
    );
    let jue_c = make_catalog_row(
        &[
            (0, "Yeu Quyet Ngoai 2"),
            (1, "2"),
            (2, "6"),
            (3, "103"),
            (7, "13"), // addenda_id = 13 (type 1)
        ],
        30,
    );
    let tsv = format!("{header}\n{main_book}\n{sub_book}\n{jue_a}\n{jue_b}\n{jue_c}\n");
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(tsv.as_bytes());

    let addenda_tsv = concat!(
        "ID\tType\tDisc\n",
        "11\t1\tF5_ONLY_EFFECT_11\n",
        "12\t3\tF5_ONLY_EFFECT_12\n",
        "13\t1\tF5_ONLY_EFFECT_13\n",
    );
    let mut level_up_tsv = String::from("Level\t30051\t30052\n");
    for lv in 2..=99 {
        let req = if lv == 10 { 2500 } else { 100 };
        level_up_tsv.push_str(&format!("{lv}\t{req}\t{req}\n"));
    }
    let book_catalog = BookAppendixCatalog::from_optional_bytes(
        Some(addenda_tsv.as_bytes()),
        Some(level_up_tsv.as_bytes()),
    )
    .expect("book appendix catalog");

    let key = ItemKey {
        genre: 0,
        detail: 0x6b,
        particular: 30051,
    };
    let mut fields = [0u8; 81];
    fields[0..4].copy_from_slice(&1234u32.to_le_bytes()); // practice = 1234
    fields[4] = 9; // current level = 9 -> next_level = 10 -> practice req 2500
    fields[9..13].copy_from_slice(&[80, 75, 60, 55]); // 4 affinities
    fields[13] = 4; // page_count = 4
    fields[14] = 7; // book_skill_level = 7
    fields[0x15] = 0x1; // identified
                        // Sockets: slot 0 = 101 (type 1), slot 1 = 0 (gap!), slot 2 = 102 (type 3), slot 3 = 103 (type 1).
    fields[0x1a..0x1c].copy_from_slice(&101u16.to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&0u16.to_le_bytes());
    fields[0x1e..0x20].copy_from_slice(&102u16.to_le_bytes());
    fields[0x20..0x22].copy_from_slice(&103u16.to_le_bytes());
    let instance = ItemInstance::new(
        77,
        key,
        None,
        None,
        Some(RawItemDetails {
            fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("book instance");

    let skill_lookup = |id: u16| (id == 420).then_some("Giang Long Chuong");

    // Equipped with bonus +5.
    let lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&instance),
        equipped: true,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: Some(5),
        enhance_catalog: None,
    });
    let texts: Vec<String> = lines.iter().map(TooltipLine::plain_text).collect();
    assert!(texts.iter().any(|t| t == "Cấp: 9"));
    assert!(texts.iter().any(|t| t == "Luyện: 1234/2500"));
    assert!(texts.iter().any(|t| t == "Bảng phụ lục: 4/4"));
    let mastery = lines
        .iter()
        .find(|l| l.plain_text() == "Tâm pháp võ công Giang Long Chuong lĩnh hội được 7 thành.")
        .expect("mastery line");
    assert!(mastery
        .spans
        .iter()
        .any(|s| s.text == "Giang Long Chuong" && s.color == [249, 193, 21]));
    assert!(mastery
        .spans
        .iter()
        .any(|s| s.text == "7" && s.color == [100, 100, 255]));

    // Check 4 HBlue affinity rows with equipped +5% bonus and Gold socketed names grouped by type in slot order.
    let aff0_idx = texts
        .iter()
        .position(|t| t == "Công kích ngoại công chủ động tăng 80%+5%")
        .expect("affinity 0");
    assert_eq!(lines[aff0_idx].first_color(), Some([100, 100, 255]));
    assert_eq!(texts[aff0_idx + 1], "Yeu Quyet Ngoai 1");
    assert_eq!(lines[aff0_idx + 1].first_color(), Some([249, 193, 21]));
    assert_eq!(texts[aff0_idx + 2], "Yeu Quyet Ngoai 2");
    assert_eq!(lines[aff0_idx + 2].first_color(), Some([249, 193, 21]));

    let aff2_idx = texts
        .iter()
        .position(|t| t == "Hỗ trợ tấn công tăng 60%+5%")
        .expect("affinity 2");
    assert_eq!(texts[aff2_idx + 1], "Yeu Quyet Ho Tro");
    assert_eq!(lines[aff2_idx + 1].first_color(), Some([249, 193, 21]));

    // F5 effect descriptions must remain separate and absent from item tooltip.
    assert!(!texts.iter().any(|t| t.contains("F5_ONLY_EFFECT")));

    // Unequipped book omits the equipped-only affinity bonus suffix.
    let unequipped_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&instance),
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: Some(5),
        enhance_catalog: None,
    });
    let unequipped_texts: Vec<String> = unequipped_lines
        .iter()
        .map(TooltipLine::plain_text)
        .collect();
    assert!(unequipped_texts
        .iter()
        .any(|t| t == "Công kích ngoại công chủ động tăng 80%"));
    assert!(!unequipped_texts.iter().any(|t| t.contains("+5%")));

    // Gap at slot 3 (only slot 0 and slot 2 populated) -> used = 3, and level 99 keeps stored practice over 0.
    let mut gapped = instance.clone();
    let gf = &mut gapped.details.as_mut().unwrap().fields;
    gf[4] = 99;
    gf[0x20..0x22].copy_from_slice(&0u16.to_le_bytes());
    let gapped_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&gapped),
        equipped: false,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let gapped_texts: Vec<String> = gapped_lines.iter().map(TooltipLine::plain_text).collect();
    assert!(gapped_texts.iter().any(|t| t == "Cấp: 99"));
    assert!(gapped_texts.iter().any(|t| t == "Luyện: 1234/0"));
    assert!(gapped_texts.iter().any(|t| t == "Bảng phụ lục: 3/4"));

    // Negative signed bonus (`-3%`) on equipped book, and explicit `book_affinity_bonus: None` omitting any suffix.
    let neg_bonus_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&instance),
        equipped: true,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: Some(-3),
        enhance_catalog: None,
    });
    let neg_texts: Vec<String> = neg_bonus_lines
        .iter()
        .map(TooltipLine::plain_text)
        .collect();
    assert!(neg_texts
        .iter()
        .any(|t| t == "Công kích ngoại công chủ động tăng 80%-3%"));
    assert!(neg_texts
        .iter()
        .any(|t| t == "Hỗ trợ phòng ngự tăng 55%-3%"));

    let none_bonus_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&instance),
        equipped: true,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: None,
    });
    let none_bonus_texts: Vec<String> = none_bonus_lines
        .iter()
        .map(TooltipLine::plain_text)
        .collect();
    assert!(none_bonus_texts
        .iter()
        .any(|t| t == "Công kích ngoại công chủ động tăng 80%"));
    assert!(!none_bonus_texts
        .iter()
        .any(|t| t.contains("%+") || t.contains("%-")));

    // `page_count == 0` omits `Bảng phụ lục:` and all four affinity/socket rows.
    let mut zero_pages = instance.clone();
    zero_pages.details.as_mut().unwrap().fields[13] = 0;
    let zero_page_texts: Vec<String> = build_item_tooltip_lines(&ItemTooltipInput {
        key,
        template: catalog.get(key),
        instance: Some(&zero_pages),
        equipped: true,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: Some(5),
        enhance_catalog: None,
    })
    .iter()
    .map(TooltipLine::plain_text)
    .collect();
    assert!(!zero_page_texts
        .iter()
        .any(|t| t.starts_with("Bảng phụ lục:")));
    assert!(!zero_page_texts
        .iter()
        .any(|t| t.starts_with("Công kích ngoại công chủ động tăng")));
    assert!(!zero_page_texts.iter().any(|t| t == "Yeu Quyet Ngoai 1"));

    // Missing or empty `skill_name` omits the mastery line.
    let empty_skill_lookup = |_id: u16| Some("");
    for use_empty in [false, true] {
        let no_skill_texts: Vec<String> = build_item_tooltip_lines(&ItemTooltipInput {
            key,
            template: catalog.get(key),
            instance: Some(&instance),
            equipped: false,
            tables: None,
            item_catalog: Some(&catalog),
            book_appendices: Some(&book_catalog),
            player: None,
            permission_ctx: None,
            skill_name: if use_empty {
                Some(&empty_skill_lookup)
            } else {
                None
            },
            panel_price: None,
            book_affinity_bonus: None,
            enhance_catalog: None,
        })
        .iter()
        .map(TooltipLine::plain_text)
        .collect();
        assert!(!no_skill_texts
            .iter()
            .any(|t| t.starts_with("Tâm pháp võ công")));
    }

    // Sub-book (`detail == 0x70`) renders full book header, affinities, socketed names, and allowed `Giao dịch` despite `col[25] = "0;60"`.
    let sub_key = ItemKey {
        genre: 0,
        detail: 0x70,
        particular: 30052,
    };
    let sub_instance = ItemInstance::new(
        78,
        sub_key,
        None,
        None,
        Some(RawItemDetails {
            fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("sub-book instance");
    let sub_lines = build_item_tooltip_lines(&ItemTooltipInput {
        key: sub_key,
        template: catalog.get(sub_key),
        instance: Some(&sub_instance),
        equipped: true,
        tables: None,
        item_catalog: Some(&catalog),
        book_appendices: Some(&book_catalog),
        player: None,
        permission_ctx: None,
        skill_name: Some(&skill_lookup),
        panel_price: None,
        book_affinity_bonus: Some(5),
        enhance_catalog: None,
    });
    let sub_texts: Vec<String> = sub_lines.iter().map(TooltipLine::plain_text).collect();
    assert_eq!(sub_texts[0], "Chiem Y Phu Ban");
    assert!(sub_texts.iter().any(|t| t == "Cấp: 9"));
    assert!(sub_texts.iter().any(|t| t == "Luyện: 1234/2500"));
    assert!(sub_texts.iter().any(|t| t == "Bảng phụ lục: 4/4"));
    assert!(sub_texts
        .iter()
        .any(|t| t == "Tâm pháp võ công Giang Long Chuong lĩnh hội được 7 thành."));
    assert!(sub_texts
        .iter()
        .any(|t| t == "Công kích ngoại công chủ động tăng 80%+5%"));
    assert!(sub_texts.iter().any(|t| t == "Yeu Quyet Ngoai 1"));
    let sub_perm_line = sub_lines
        .iter()
        .find(|l| l.plain_text() == "Bán tiệm, Giao dịch, Vứt bỏ")
        .expect("sub-book permissions line");
    let sub_trade_color = sub_perm_line
        .spans
        .iter()
        .find(|s| s.text == "Giao dịch")
        .expect("Giao dịch span")
        .color;
    assert_eq!(
        sub_trade_color,
        [220, 220, 220],
        "book col[25] = 0;60 must be zeroed so Giao dịch is Allowed"
    );
}

#[test]
fn tooltip_renders_expire_time_from_resolved_attributes() {
    let tables = load_empty_attribute_tables();
    let key = ItemKey {
        genre: 0,
        detail: 3,
        particular: 30207,
    };
    let tooltip = |expire_time: u32| {
        let mut fields = [0; 0x51];
        fields[0x15..0x19].copy_from_slice(&1u32.to_le_bytes());
        fields[0x22..0x26].copy_from_slice(&expire_time.to_le_bytes());
        let instance = ItemInstance::new(
            1,
            key,
            None,
            None,
            Some(RawItemDetails {
                fields,
                custom_tail: Vec::new(),
            }),
        )
        .expect("equipment instance");
        build_item_tooltip_lines(&ItemTooltipInput {
            key,
            template: None,
            instance: Some(&instance),
            equipped: false,
            tables: Some(&tables),
            item_catalog: None,
            book_appendices: None,
            player: None,
            permission_ctx: None,
            skill_name: None,
            panel_price: None,
            book_affinity_bonus: None,
            enhance_catalog: None,
        })
    };

    for (timestamp, expected_text) in [
        (1_700_000_000, "Có hiệu lực đến 2023-11-14 22 giờ"),
        (1_709_164_800, "Có hiệu lực đến 2024-2-29 0 giờ"),
    ] {
        assert!(tooltip(timestamp).iter().any(|line| {
            line.plain_text() == expected_text && line.first_color() == Some([255, 170, 144])
        }));
    }

    for timestamp in [0, u32::MAX] {
        assert!(!tooltip(timestamp)
            .iter()
            .any(|line| line.plain_text().starts_with("Có hiệu lực đến")));
    }
}

#[test]
fn tooltip_renders_bagua_suit_name_from_enhance_catalog() {
    let tables = load_empty_attribute_tables();
    let key = ItemKey {
        genre: 0,
        detail: 3,
        particular: 30207,
    };
    let mut fields = [0; 0x51];
    fields[0x15..0x19].copy_from_slice(&1u32.to_le_bytes());
    fields[0x1e..0x22].copy_from_slice(&42u32.to_le_bytes());
    let sub_item = ItemInstance::new(2, key, None, None, None).expect("attached item");
    let instance = ItemInstance::new(
        1,
        key,
        None,
        None,
        Some(RawItemDetails {
            fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("equipment instance")
    .with_attached_sub_items(vec![sub_item]);
    let suit_name = "Thiên Địa Bát Quái";
    let mut catalog = EnhanceCatalog::default();
    catalog.suit_names.insert(42, suit_name.to_string());

    let mut input = ItemTooltipInput {
        key,
        template: None,
        instance: Some(&instance),
        equipped: false,
        tables: Some(&tables),
        item_catalog: None,
        book_appendices: None,
        player: None,
        permission_ctx: None,
        skill_name: None,
        panel_price: None,
        book_affinity_bonus: None,
        enhance_catalog: Some(&catalog),
    };
    assert!(build_item_tooltip_lines(&input).iter().any(|line| {
        line.plain_text() == suit_name && line.first_color() == Some([249, 193, 21])
    }));

    input.enhance_catalog = None;
    assert!(!build_item_tooltip_lines(&input)
        .iter()
        .any(|line| line.plain_text() == suit_name));
}
