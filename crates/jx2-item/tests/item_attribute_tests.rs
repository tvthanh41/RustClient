use jx2_item::{
    calc_weapon_enhanced_damage, format_attribute_template, resolve_item_attributes,
    BookItemDetails, DurabilityCondition, EquippedDamage, FormattedItemAffix, ItemAffixState,
    ItemAttributeContext, ItemAttributeTableError, ItemAttributeTables, ItemCatalog,
    ItemDurability, ItemInstance, ItemKey, RawItemDetails, ResolvedItemAffix,
    ResolvedItemAttributes, WeaponEnhancementRow,
};
use jx2_vfs::{FindFileMode, Vfs};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), id));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_attribute_fixture(root: &Path, weapon_enhance_tsv: &str) {
    let item_dir = root.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
    std::fs::write(item_dir.join("item_attribute.txt"), "ID\tName\r\n")
        .expect("write item_attribute.txt");
    std::fs::write(enhance_dir.join("weapon_enhance.txt"), weapon_enhance_tsv)
        .expect("write weapon_enhance.txt");
}

#[test]
fn weapon_enhancement_schema_rejects_bad_rows() {
    // 1. Valid rows [10, 5, 5] and [20, 2, 2] load cleanly; level 20 is capped by the legacy 15-row limit.
    let valid_dir = TempDirGuard::new("jx2_attr_valid");
    write_attribute_fixture(
        &valid_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\t5\t5\r\n20\t2\t2\r\n",
    );
    let valid_vfs = Vfs::new(&valid_dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&valid_vfs).expect("load valid enhancement table");
    assert_eq!(
        tables.weapon_enhancement(10),
        Some(WeaponEnhancementRow {
            out_enhance: 5,
            inter_enhance: 5,
        })
    );
    assert_eq!(tables.weapon_enhancement(20), None);
    assert_eq!(tables.weapon_enhancement(0), None);

    // 2. Missing InterEnhance column -> Schema { row: None, column: "InterEnhance", .. }
    let missing_col_dir = TempDirGuard::new("jx2_attr_missing_col");
    write_attribute_fixture(&missing_col_dir.path, "EnhanceNum\tOutEnhance\r\n10\t5\r\n");
    let missing_col_vfs = Vfs::new(&missing_col_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&missing_col_vfs).expect_err("missing InterEnhance");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: None,
                column: "InterEnhance",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );

    // 3. Unparseable OutEnhance in data row 1 -> Schema { row: Some(1), column: "OutEnhance", .. }
    let bad_cell_dir = TempDirGuard::new("jx2_attr_bad_cell");
    write_attribute_fixture(
        &bad_cell_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\tinvalid\t5\r\n",
    );
    let bad_cell_vfs = Vfs::new(&bad_cell_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&bad_cell_vfs).expect_err("invalid OutEnhance");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: Some(1),
                column: "OutEnhance",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );

    // 4. Duplicate EnhanceNum = 10 in data row 2 -> Schema { row: Some(2), column: "EnhanceNum", .. }
    let dup_dir = TempDirGuard::new("jx2_attr_dup");
    write_attribute_fixture(
        &dup_dir.path,
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n10\t5\t5\r\n10\t6\t6\r\n",
    );
    let dup_vfs = Vfs::new(&dup_dir.path, FindFileMode::DiskFirst);
    let err = ItemAttributeTables::from_vfs(&dup_vfs).expect_err("duplicate EnhanceNum");
    assert!(
        matches!(
            err,
            ItemAttributeTableError::Schema {
                row: Some(2),
                column: "EnhanceNum",
                ..
            }
        ),
        "unexpected error: {err:?}"
    );
}

#[test]
#[ignore]
fn selected_weapon_enhancement_rows_are_raw_terms() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored fixture tests"),
    );

    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load client attribute tables");
    assert_eq!(tables.weapon_enhancement(0), None);
    for level in 1..=15 {
        assert!(
            tables.weapon_enhancement(level).is_some(),
            "expected enhancement row for level {level}"
        );
    }
    for level in 16..=20 {
        assert_eq!(
            tables.weapon_enhancement(level),
            None,
            "expected legacy 15-row cap to hide level {level}"
        );
    }
    assert_eq!(
        tables.weapon_enhancement(10),
        Some(WeaponEnhancementRow {
            out_enhance: 5,
            inter_enhance: 5,
        })
    );
}

#[test]
#[ignore]
fn selected_update_c_resolves_real_affixes_and_weapons() {
    let root = PathBuf::from(
        std::env::var("JX2_ITEM_TEST_CLIENT_ROOT")
            .expect("JX2_ITEM_TEST_CLIENT_ROOT must be set for ignored fixture tests"),
    );

    let mut vfs = Vfs::new(&root, FindFileMode::PakFirst);
    vfs.load_package(root.join("data").join("update_c.pak"))
        .expect("load update_c.pak");
    vfs.load_package(root.join("data").join("settings_c.pak"))
        .expect("load settings_c.pak");

    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load client attribute tables");
    let catalog = ItemCatalog::from_vfs(&vfs).expect("load client catalog");

    let dual_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let dual_template = catalog.get(dual_key).expect("weapon (0, 0, 1)");
    assert_eq!(dual_template.outer_damage(), Some((10, 20)));
    assert_eq!(dual_template.inner_damage(), Some((9, 17)));

    // Real 54-col item_attribute.txt row ID=4: fixed curve 1000;0, min_lv=7, max_lv=7.
    let dual_item = ItemInstance::new(
        1,
        dual_key,
        None,
        None,
        Some(make_raw_details(
            [(4, 7, 0), (4, 0, 0), (4, 8, 0)],
            0x1,
            10,
            40,
            40,
        )),
    )
    .expect("dual weapon item");
    let resolved_dual = resolve_item_attributes(
        &tables,
        Some(dual_template),
        &dual_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(resolved_dual.enhancement_level, Some(10));
    assert_eq!(
        resolved_dual.affixes,
        vec![ResolvedItemAffix {
            name: "state_defend_neili_suck".to_string(),
            value: 100,
            state: ItemAffixState::Active,
        }]
    );
    assert_eq!(
        resolved_dual.formatted_affixes,
        vec![FormattedItemAffix {
            text: "Hút nội miễn dịch".to_string(),
            state: ItemAffixState::Active,
        }]
    );
    assert_eq!(
        resolved_dual.equipped_damage,
        EquippedDamage::Active {
            outer: (20, 31),
            inner: (19, 28),
        }
    );

    // Real 54-col rows with `/1` placeholders: ID=1 ("Thể lực +/1") and ID=6 ("Tỷ lệ sát thương tuyệt đối /1%").
    let placeholder_item = ItemInstance::new(
        4,
        dual_key,
        None,
        None,
        Some(make_raw_details(
            [(1, 7, 0), (6, 7, 0), (0, 0, 0)],
            0x1,
            0,
            40,
            40,
        )),
    )
    .expect("placeholder affix item");
    let resolved_placeholder = resolve_item_attributes(
        &tables,
        Some(dual_template),
        &placeholder_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(resolved_placeholder.affixes.len(), 2);
    assert_eq!(
        resolved_placeholder.affixes[0].name,
        "state_stamina_max_point_add"
    );
    assert_eq!(resolved_placeholder.affixes[1].name, "state_balance_damage");
    assert_eq!(
        resolved_placeholder.formatted_affixes,
        vec![
            FormattedItemAffix {
                text: format!("Thể lực +{}", resolved_placeholder.affixes[0].value),
                state: ItemAffixState::Active,
            },
            FormattedItemAffix {
                text: format!(
                    "Tỷ lệ sát thương tuyệt đối {}%",
                    resolved_placeholder.affixes[1].value
                ),
                state: ItemAffixState::Active,
            },
        ]
    );

    // Unidentified item suppresses both enhancement_level and affixes.
    let unid_item = ItemInstance::new(
        2,
        dual_key,
        None,
        None,
        Some(make_raw_details(
            [(4, 7, 0), (0, 0, 0), (0, 0, 0)],
            0x0,
            10,
            40,
            40,
        )),
    )
    .expect("unidentified weapon");
    let resolved_unid = resolve_item_attributes(
        &tables,
        Some(dual_template),
        &unid_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(true),
        },
    );
    assert_eq!(resolved_unid.enhancement_level, None);
    assert!(resolved_unid.affixes.is_empty());
    assert!(resolved_unid.formatted_affixes.is_empty());
    assert_eq!(
        resolved_unid.equipped_damage,
        EquippedDamage::Active {
            outer: (10, 20),
            inner: (9, 17),
        }
    );

    // Outer-only weapon (0, 5, 27) has empty cols[10]; missing inner defaults to (0, 0).
    let outer_only_key = ItemKey {
        genre: 0,
        detail: 5,
        particular: 27,
    };
    let outer_only_template = catalog.get(outer_only_key).expect("weapon (0, 5, 27)");
    assert_eq!(outer_only_template.outer_damage(), Some((10, 20)));
    assert_eq!(outer_only_template.inner_damage(), None);

    let outer_only_item = ItemInstance::new(
        3,
        outer_only_key,
        None,
        None,
        Some(make_raw_details([(0, 0, 0); 3], 0x1, 10, 40, 40)),
    )
    .expect("outer-only weapon");
    let resolved_outer_only = resolve_item_attributes(
        &tables,
        Some(outer_only_template),
        &outer_only_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved_outer_only.equipped_damage,
        EquippedDamage::Active {
            outer: (20, 31),
            inner: (0, 0),
        }
    );
}

const BINARY_ENHANCE_PCTS: [i32; 15] = [1, 1, 3, 4, 5, 6, 10, 5, 5, 5, 3, 3, 3, 2, 2];

fn build_weapon_enhance_tsv() -> String {
    let mut tsv = String::from("EnhanceNum\tOutEnhance\tInterEnhance\r\n");
    for (idx, pct) in BINARY_ENHANCE_PCTS.iter().enumerate() {
        let _ = writeln!(tsv, "{}\t{pct}\t{pct}\r", idx + 1);
    }
    tsv
}

fn build_item_attribute_header(col_count: usize) -> String {
    let mut header_cols: Vec<String> = (0..col_count).map(|i| format!("Col{i}")).collect();
    header_cols[0] = "ID".to_string();
    format!("{}\r\n", header_cols.join("\t"))
}

fn build_item_attribute_row(
    col_count: usize,
    id: u16,
    sub0: Option<(i32, &str, &str)>,
    sub1: Option<(i32, &str, &str)>,
    min_lv: &str,
    is_fixed: i32,
) -> String {
    let mut cols = vec![String::new(); col_count];
    cols[0] = id.to_string();
    for (k, sub) in [sub0, sub1].into_iter().enumerate() {
        if let Some((trigger, key, curve)) = sub {
            let base = 8 + k * 4;
            cols[base] = "10".to_string();
            cols[base + 1] = trigger.to_string();
            cols[base + 2] = key.to_string();
            cols[base + 3] = curve.to_string();
        }
    }
    cols[col_count - 2] = min_lv.to_string();
    cols[col_count - 1] = is_fixed.to_string();
    let mut line = cols.join("\t");
    line.push_str("\r\n");
    line
}

fn make_raw_details(
    affixes: [(u16, u16, u16); 3],
    flags: u32,
    enhance: u8,
    max_dur: u16,
    cur_dur: u16,
) -> RawItemDetails {
    let mut fields = [0u8; 0x51];
    for (i, (id, lv, seed)) in affixes.into_iter().enumerate() {
        let raw_lv = ((lv & 0x1f) << 11) | (seed & 0x7ff);
        fields[0x09 + i * 2..0x0b + i * 2].copy_from_slice(&id.to_le_bytes());
        fields[0x0f + i * 2..0x11 + i * 2].copy_from_slice(&raw_lv.to_le_bytes());
    }
    fields[0x15..0x19].copy_from_slice(&flags.to_le_bytes());
    fields[0x19] = enhance;
    fields[0x1a..0x1c].copy_from_slice(&max_dur.to_le_bytes());
    fields[0x1c..0x1e].copy_from_slice(&cur_dur.to_le_bytes());
    RawItemDetails {
        fields,
        custom_tail: Vec::new(),
    }
}

#[test]
fn weapon_enhance_compounding_matches_binary() {
    let dir = TempDirGuard::new("jx2_attr_enhance_compounding");
    write_attribute_fixture(&dir.path, &build_weapon_enhance_tsv());
    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load enhancement table");

    assert_eq!(calc_weapon_enhanced_damage(10, 20, 0, &tables), (10, 20));
    assert_eq!(calc_weapon_enhanced_damage(10, 20, 10, &tables), (20, 31));
    assert_eq!(calc_weapon_enhanced_damage(10, 20, 15, &tables), (25, 36));
    assert_eq!(calc_weapon_enhanced_damage(10, 20, 20, &tables), (25, 36));

    assert_eq!(calc_weapon_enhanced_damage(50, 100, 10, &tables), (75, 151));
    assert_eq!(calc_weapon_enhanced_damage(50, 100, 15, &tables), (83, 169));

    assert_eq!(
        calc_weapon_enhanced_damage(100, 120, 10, &tables),
        (151, 181)
    );
    assert_eq!(
        calc_weapon_enhanced_damage(100, 120, 15, &tables),
        (169, 202)
    );
}

#[test]
fn enhanced_item_matches_verified_fixture() {
    let dir = TempDirGuard::new("jx2_attr_resolved_fixture");
    let item_dir = dir.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");

    let mut attr_tsv = build_item_attribute_header(30);
    // ID 100 (fixed passive): lv 3 with min_lv 1, curve 100;50 => hi=200 => (200/10)=20
    attr_tsv.push_str(&build_item_attribute_row(
        30,
        100,
        Some((0, "damage_percent", "100;50")),
        None,
        "1;10",
        1,
    ));
    // ID 200 (random triggered): lv 3, seed 42, min_lv 1, curve 100;50 => hi=200, lo=150,
    // seed' = 42*3877+29573 = 192407, r = 192407 % 50 = 7 => (150+7)/10 + 1 = 16
    attr_tsv.push_str(&build_item_attribute_row(
        30,
        200,
        Some((1, "attack_speed", "100;50")),
        None,
        "1;10",
        0,
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");

    let mut weapon_cols = vec![""; 19];
    weapon_cols[0] = "StarterSword";
    weapon_cols[1] = "0";
    weapon_cols[2] = "0";
    weapon_cols[3] = "1";
    weapon_cols[7] = "40";
    weapon_cols[9] = "10;20";
    weapon_cols[10] = "9;17";
    let weapon_tsv = format!(
        "Name\tGenre\tDetail\tParticular\tWeight\tPrice\tReserved\tDurability\tReserved2\tOuter\tInner\r\n{}\r\n",
        weapon_cols.join("\t")
    );
    std::fs::write(item_dir.join("weapon.txt"), weapon_tsv).expect("write weapon.txt");

    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load attribute tables");
    let catalog = ItemCatalog::from_vfs(&vfs).expect("load item catalog");
    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let template = catalog.get(weapon_key).expect("weapon template");
    assert_eq!(template.outer_damage(), Some((10, 20)));
    assert_eq!(template.inner_damage(), Some((9, 17)));

    let affixes = [(100, 3, 0), (200, 3, 42), (9999, 1, 0)];
    let base_item = ItemInstance::new(
        1,
        weapon_key,
        None,
        None,
        Some(make_raw_details(affixes, 0x1, 0, 40, 40)),
    )
    .expect("base item");

    let resolved_base_unknown_trigger = resolve_item_attributes(
        &tables,
        Some(template),
        &base_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved_base_unknown_trigger,
        ResolvedItemAttributes {
            durability: ItemDurability::Known {
                current: 40,
                maximum: 40,
                condition: DurabilityCondition::Serviceable,
            },
            enhancement_level: None,
            affixes: vec![
                ResolvedItemAffix {
                    name: "damage_percent".to_string(),
                    value: 20,
                    state: ItemAffixState::Active,
                },
                ResolvedItemAffix {
                    name: "attack_speed".to_string(),
                    value: 16,
                    state: ItemAffixState::Unknown,
                },
            ],
            formatted_affixes: vec![
                FormattedItemAffix {
                    text: "damage_percent: +20".to_string(),
                    state: ItemAffixState::Active,
                },
                FormattedItemAffix {
                    text: "attack_speed: +16".to_string(),
                    state: ItemAffixState::Unknown,
                },
            ],
            equipped_damage: EquippedDamage::Active {
                outer: (10, 20),
                inner: (9, 17),
            },
            luck: Some(0),
            expire_time: None,
            has_expire_flag: false,
            generator_param: Some([0; 28]),
            random_seed: Some(0),
            extra_param: Some([0; 6]),
            lingqi: Some(0),
            max_lingqi: Some(0),
            lingshi_max_dur: None,
            bagua_suit_id: None,
            armory_param: None,
            gu: None,
            pet: None,
        }
    );

    let plus10_item = ItemInstance::new(
        2,
        weapon_key,
        None,
        None,
        Some(make_raw_details(affixes, 0x1, 10, 40, 40)),
    )
    .expect("+10 item");
    let resolved_plus10_inactive_trigger = resolve_item_attributes(
        &tables,
        Some(template),
        &plus10_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(false),
        },
    );
    assert_eq!(resolved_plus10_inactive_trigger.enhancement_level, Some(10));
    assert_eq!(
        resolved_plus10_inactive_trigger.affixes[1].state,
        ItemAffixState::Inactive
    );
    assert_eq!(
        resolved_plus10_inactive_trigger.equipped_damage,
        EquippedDamage::Active {
            outer: (20, 31),
            inner: (19, 28),
        }
    );

    let resolved_plus10_active_trigger = resolve_item_attributes(
        &tables,
        Some(template),
        &plus10_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(true),
        },
    );
    assert_eq!(
        resolved_plus10_active_trigger.affixes[1].state,
        ItemAffixState::Active
    );

    let broken_item = ItemInstance::new(
        3,
        weapon_key,
        None,
        None,
        Some(make_raw_details(affixes, 0x1, 10, 40, 0)),
    )
    .expect("broken item");
    let resolved_broken = resolve_item_attributes(
        &tables,
        Some(template),
        &broken_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(true),
        },
    );
    assert_eq!(
        resolved_broken.durability,
        ItemDurability::Known {
            current: 0,
            maximum: 40,
            condition: DurabilityCondition::Broken,
        }
    );
    assert_eq!(resolved_broken.equipped_damage, EquippedDamage::Disabled);
    assert!(resolved_broken
        .affixes
        .iter()
        .all(|a| a.state == ItemAffixState::Inactive));

    // Books (0/0x6b main book and 0/0x70 sub-book) reuse affix & durability bytes for affinities,
    // pages, mastery and socketed yếu quyết IDs: resolve_item_attributes must suppress durability
    // and affixes while preserving raw details for BookItemDetails::from_raw.
    let mut book_raw = make_raw_details(affixes, 0x1, 0, 100, 200);
    book_raw.fields[0x00..0x04].copy_from_slice(&500u32.to_le_bytes()); // practice
    book_raw.fields[0x04] = 75; // book level
    book_raw.fields[0x1e..0x20].copy_from_slice(&301u16.to_le_bytes()); // socket 2
    book_raw.fields[0x20..0x22].copy_from_slice(&402u16.to_le_bytes()); // socket 3

    // Positive control: the exact same bytes on ordinary equipment resolve real durability and affixes.
    let control_equip =
        ItemInstance::new(4, weapon_key, None, None, Some(book_raw.clone())).expect("control");
    let resolved_control = resolve_item_attributes(
        &tables,
        Some(template),
        &control_equip,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved_control.durability,
        ItemDurability::Known {
            current: 200,
            maximum: 100,
            condition: DurabilityCondition::Serviceable,
        }
    );
    assert_eq!(resolved_control.affixes.len(), 2);
    assert_eq!(resolved_control.formatted_affixes.len(), 2);

    for (idx, detail) in [0x6bu8, 0x70u8].into_iter().enumerate() {
        let book = ItemInstance::new(
            5 + idx as u32,
            ItemKey {
                genre: 0,
                detail,
                particular: 1,
            },
            None,
            None,
            Some(book_raw.clone()),
        )
        .expect("book item");
        let resolved_book = resolve_item_attributes(
            &tables,
            None,
            &book,
            ItemAttributeContext {
                equipped: true,
                trigger_active: Some(true),
            },
        );
        assert_eq!(resolved_book.durability, ItemDurability::Unknown);
        assert!(resolved_book.affixes.is_empty());
        assert!(resolved_book.formatted_affixes.is_empty());
        assert_eq!(resolved_book.equipped_damage, EquippedDamage::Disabled);

        let decoded = BookItemDetails::from_raw(book.details.as_ref().expect("book raw details"));
        assert_eq!(decoded.practice, 500);
        assert_eq!(decoded.level, 75);
        assert_eq!(decoded.affinities, [100, 0, 200, 0]);
        assert_eq!(decoded.page_count, 0x0f);
        assert_eq!(decoded.book_skill_level, 0x27);
        assert_eq!(decoded.socketed_jue_particulars, [100, 200, 301, 402]);
    }
}

#[test]
fn missing_details_remain_unknown() {
    let dir = TempDirGuard::new("jx2_attr_missing_details");
    write_attribute_fixture(&dir.path, &build_weapon_enhance_tsv());
    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load tables");

    let item = ItemInstance::new(
        10,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        None,
    )
    .expect("item without details");

    assert_eq!(
        resolve_item_attributes(
            &tables,
            None,
            &item,
            ItemAttributeContext {
                equipped: true,
                trigger_active: Some(true),
            },
        ),
        ResolvedItemAttributes {
            durability: ItemDurability::Unknown,
            enhancement_level: None,
            affixes: Vec::new(),
            formatted_affixes: Vec::new(),
            equipped_damage: EquippedDamage::Unknown,
            luck: None,
            expire_time: None,
            has_expire_flag: false,
            generator_param: None,
            random_seed: None,
            extra_param: None,
            lingqi: None,
            max_lingqi: None,
            lingshi_max_dur: None,
            bagua_suit_id: None,
            armory_param: None,
            gu: None,
            pet: None,
        }
    );

    assert_eq!(
        resolve_item_attributes(
            &tables,
            None,
            &item,
            ItemAttributeContext {
                equipped: false,
                trigger_active: None,
            },
        ),
        ResolvedItemAttributes {
            durability: ItemDurability::Unknown,
            enhancement_level: None,
            affixes: Vec::new(),
            formatted_affixes: Vec::new(),
            equipped_damage: EquippedDamage::Disabled,
            luck: None,
            expire_time: None,
            has_expire_flag: false,
            generator_param: None,
            random_seed: None,
            extra_param: None,
            lingqi: None,
            max_lingqi: None,
            lingshi_max_dur: None,
            bagua_suit_id: None,
            armory_param: None,
            gu: None,
            pet: None,
        }
    );
}

#[test]
fn affix_gating_clamping_and_54_col_layout() {
    let dir = TempDirGuard::new("jx2_attr_54col_gating");
    let item_dir = dir.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");

    let mut attr_tsv = build_item_attribute_header(54);
    // ID 4 (54-col): fixed, single-value level range "7" => min_lv=7, max_lv=7; lv 7 => 100
    attr_tsv.push_str(&build_item_attribute_row(
        54,
        4,
        Some((0, "state_defend_neili_suck", "1000;0")),
        None,
        "7",
        1,
    ));
    // ID 5 (54-col): out-of-range min_lv=9 => defaults to 1; max_lv=3 => clamped to 7
    attr_tsv.push_str(&build_item_attribute_row(
        54,
        5,
        Some((0, "clamped_attr", "100;50")),
        None,
        "9;3",
        1,
    ));
    // ID 6 (54-col): max_lv=200 => clamped to 100
    attr_tsv.push_str(&build_item_attribute_row(
        54,
        6,
        Some((0, "high_cap_attr", "100;10")),
        None,
        "1;200",
        1,
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_tsv).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");

    let mut outer_only_cols = vec![""; 19];
    outer_only_cols[0] = "OuterOnlyStaff";
    outer_only_cols[1] = "0";
    outer_only_cols[2] = "5";
    outer_only_cols[3] = "27";
    outer_only_cols[7] = "40";
    outer_only_cols[9] = "10;20";

    let mut no_dmg_cols = vec![""; 19];
    no_dmg_cols[0] = "NoDamageWeapon";
    no_dmg_cols[1] = "0";
    no_dmg_cols[2] = "0";
    no_dmg_cols[3] = "99";
    no_dmg_cols[7] = "40";

    let weapon_tsv = format!(
        "Name\tGenre\tDetail\tParticular\tWeight\tPrice\tReserved\tDurability\tReserved2\tOuter\tInner\r\n{}\r\n{}\r\n",
        outer_only_cols.join("\t"),
        no_dmg_cols.join("\t")
    );
    std::fs::write(item_dir.join("weapon.txt"), weapon_tsv).expect("write weapon.txt");

    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load 54-col attribute tables");
    let catalog = ItemCatalog::from_vfs(&vfs).expect("load catalog");

    let outer_only_key = ItemKey {
        genre: 0,
        detail: 5,
        particular: 27,
    };
    let outer_only_tmpl = catalog.get(outer_only_key).expect("outer-only template");
    let no_dmg_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 99,
    };
    let no_dmg_tmpl = catalog.get(no_dmg_key).expect("no-damage template");

    // Identified: ID=4@7 emits 100; ID=4@0 and ID=4@8 are skipped; ID=5@7 uses min_lv=1 => (100+6*50)/10=40.
    let item = ItemInstance::new(
        1,
        outer_only_key,
        None,
        None,
        Some(make_raw_details(
            [(4, 7, 0), (4, 0, 0), (5, 7, 0)],
            0x1,
            10,
            40,
            40,
        )),
    )
    .expect("identified outer-only");
    let resolved = resolve_item_attributes(
        &tables,
        Some(outer_only_tmpl),
        &item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved.affixes,
        vec![
            ResolvedItemAffix {
                name: "state_defend_neili_suck".to_string(),
                value: 100,
                state: ItemAffixState::Active,
            },
            ResolvedItemAffix {
                name: "clamped_attr".to_string(),
                value: 40,
                state: ItemAffixState::Active,
            },
        ]
    );
    assert_eq!(
        resolved.equipped_damage,
        EquippedDamage::Active {
            outer: (20, 31),
            inner: (0, 0),
        }
    );

    // ID=4@8 exceeds max_lv=7 (skipped); ID=5@8 exceeds clamped max_lv=7 (skipped); ID=6@31 passes clamped max_lv=100.
    let level_bounds_item = ItemInstance::new(
        2,
        outer_only_key,
        None,
        None,
        Some(make_raw_details(
            [(4, 8, 0), (5, 8, 0), (6, 31, 0)],
            0x1,
            0,
            40,
            40,
        )),
    )
    .expect("level bounds item");
    let resolved_bounds = resolve_item_attributes(
        &tables,
        Some(outer_only_tmpl),
        &level_bounds_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved_bounds.affixes,
        vec![ResolvedItemAffix {
            name: "high_cap_attr".to_string(),
            value: 40,
            state: ItemAffixState::Active,
        }]
    );

    // Unidentified (flags=0): affixes and enhancement_level are gated, base damage remains Active.
    let unid_item = ItemInstance::new(
        3,
        outer_only_key,
        None,
        None,
        Some(make_raw_details(
            [(4, 7, 0), (5, 7, 0), (6, 7, 0)],
            0x0,
            10,
            40,
            40,
        )),
    )
    .expect("unidentified item");
    let resolved_unid = resolve_item_attributes(
        &tables,
        Some(outer_only_tmpl),
        &unid_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(true),
        },
    );
    assert_eq!(resolved_unid.enhancement_level, None);
    assert!(resolved_unid.affixes.is_empty());
    assert!(resolved_unid.formatted_affixes.is_empty());
    assert_eq!(
        resolved_unid.equipped_damage,
        EquippedDamage::Active {
            outer: (10, 20),
            inner: (0, 0),
        }
    );

    // Weapon with both outer_damage=None and inner_damage=None returns EquippedDamage::Unknown.
    let no_dmg_item = ItemInstance::new(
        4,
        no_dmg_key,
        None,
        None,
        Some(make_raw_details([(0, 0, 0); 3], 0x1, 0, 40, 40)),
    )
    .expect("no-damage weapon");
    let resolved_no_dmg = resolve_item_attributes(
        &tables,
        Some(no_dmg_tmpl),
        &no_dmg_item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(resolved_no_dmg.equipped_damage, EquippedDamage::Unknown);
}

fn build_item_attribute_row_bytes(
    col_count: usize,
    id: u16,
    sub0: Option<(i32, &str, &str)>,
    sub1: Option<(i32, &str, &str)>,
    template_utf8: Option<&str>,
    min_lv: &str,
    is_fixed: i32,
) -> Vec<u8> {
    let mut cols: Vec<Vec<u8>> = vec![Vec::new(); col_count];
    cols[0] = id.to_string().into_bytes();
    for (k, sub) in [sub0, sub1].into_iter().enumerate() {
        if let Some((trigger, key, curve)) = sub {
            let base = 8 + k * 4;
            cols[base] = b"10".to_vec();
            cols[base + 1] = trigger.to_string().into_bytes();
            cols[base + 2] = key.as_bytes().to_vec();
            cols[base + 3] = curve.as_bytes().to_vec();
        }
    }
    if let Some(tpl) = template_utf8 {
        cols[20] = jx2_data::utf8_to_tcvn3(tpl);
    }
    cols[col_count - 2] = min_lv.as_bytes().to_vec();
    cols[col_count - 1] = is_fixed.to_string().into_bytes();

    let mut line = Vec::new();
    for (idx, col) in cols.into_iter().enumerate() {
        if idx > 0 {
            line.push(b'\t');
        }
        line.extend_from_slice(&col);
    }
    line.extend_from_slice(b"\r\n");
    line
}

#[test]
fn template_substitutes_slot_values() {
    let dir = TempDirGuard::new("jx2_attr_template_subst");
    let item_dir = dir.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");

    let mut attr_bytes = build_item_attribute_header(30).into_bytes();
    // ID 10: fixed passive, lv 1 with curve 1200;0 => (1200 / 10) = 120.
    attr_bytes.extend_from_slice(&build_item_attribute_row_bytes(
        30,
        10,
        Some((0, "state_life_max_point_add", "1200;0")),
        None,
        Some("Sinh lực /1"),
        "1;7",
        1,
    ));
    // ID 11: two sub-effects (passive + triggered), values 25 and 40.
    attr_bytes.extend_from_slice(&build_item_attribute_row_bytes(
        30,
        11,
        Some((0, "sub_a", "250;0")),
        Some((1, "sub_b", "400;0")),
        Some("Nội lực +/1, tốc độ +/2%"),
        "1;7",
        1,
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_bytes).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");

    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load attribute tables");

    let item = ItemInstance::new(
        1,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        Some(make_raw_details(
            [(10, 1, 0), (11, 1, 0), (0, 0, 0)],
            0x1,
            0,
            40,
            40,
        )),
    )
    .expect("item");

    // Trigger active -> both slots Active.
    let active = resolve_item_attributes(
        &tables,
        None,
        &item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(true),
        },
    );
    assert_eq!(
        active.formatted_affixes,
        vec![
            FormattedItemAffix {
                text: "Sinh lực 120".to_string(),
                state: ItemAffixState::Active,
            },
            FormattedItemAffix {
                text: "Nội lực +25, tốc độ +40%".to_string(),
                state: ItemAffixState::Active,
            },
        ]
    );

    // Trigger unknown -> passive slot Active, mixed (Active + Unknown) slot Unknown.
    let unknown = resolve_item_attributes(
        &tables,
        None,
        &item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(unknown.formatted_affixes[0].state, ItemAffixState::Active);
    assert_eq!(unknown.formatted_affixes[1].state, ItemAffixState::Unknown);

    // Trigger inactive -> passive slot Active, mixed (Active + Inactive) slot Inactive.
    let inactive = resolve_item_attributes(
        &tables,
        None,
        &item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(false),
        },
    );
    assert_eq!(inactive.formatted_affixes[0].state, ItemAffixState::Active);
    assert_eq!(
        inactive.formatted_affixes[1].state,
        ItemAffixState::Inactive
    );
}

#[test]
fn missing_template_falls_back_to_key_value_line() {
    let dir = TempDirGuard::new("jx2_attr_missing_template");
    let item_dir = dir.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");

    let mut attr_bytes = build_item_attribute_header(30).into_bytes();
    attr_bytes.extend_from_slice(&build_item_attribute_row_bytes(
        30,
        20,
        Some((0, "state_stamina_max_point_add", "500;0")),
        Some((1, "state_attack_speed", "150;0")),
        None,
        "1;7",
        1,
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_bytes).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");

    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load attribute tables");

    let item = ItemInstance::new(
        1,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        Some(make_raw_details(
            [(20, 1, 0), (0, 0, 0), (0, 0, 0)],
            0x1,
            0,
            40,
            40,
        )),
    )
    .expect("item");

    let resolved = resolve_item_attributes(
        &tables,
        None,
        &item,
        ItemAttributeContext {
            equipped: true,
            trigger_active: Some(false),
        },
    );
    assert_eq!(
        resolved.formatted_affixes,
        vec![
            FormattedItemAffix {
                text: "state_stamina_max_point_add: +50".to_string(),
                state: ItemAffixState::Active,
            },
            FormattedItemAffix {
                text: "state_attack_speed: +15".to_string(),
                state: ItemAffixState::Inactive,
            },
        ]
    );
}

#[test]
fn format_attribute_template_leaves_unfilled_placeholders() {
    assert_eq!(
        format_attribute_template("  Sát thương /1 đến /2 (+/3%)  ", &[12]),
        "Sát thương 12 đến /2 (+/3%)"
    );
    assert_eq!(
        format_attribute_template("Tỷ lệ /1% / /2%", &[30, 50]),
        "Tỷ lệ 30% / 50%"
    );
    assert_eq!(
        format_attribute_template("Kháng /1, /2, /3", &[]),
        "Kháng /1, /2, /3"
    );
}

#[test]
fn template_54col_reads_mieu_ta_at_col_44_and_ignores_col_20() {
    let build_header_with_mieu_ta = |col_count: usize, mieu_ta_col: Option<usize>| -> Vec<u8> {
        let mut cols: Vec<Vec<u8>> = (0..col_count)
            .map(|i| format!("Col{i}").into_bytes())
            .collect();
        cols[0] = b"ID".to_vec();
        if let Some(idx) = mieu_ta_col {
            // Trailing space matches the real TCVN3 header "Miêu tả " in update_c.pak/shiina.pak.
            cols[idx] = jx2_data::utf8_to_tcvn3("Miêu tả ");
        }
        let mut line = Vec::new();
        for (idx, col) in cols.into_iter().enumerate() {
            if idx > 0 {
                line.push(b'\t');
            }
            line.extend_from_slice(&col);
        }
        line.extend_from_slice(b"\r\n");
        line
    };

    let build_row_with_template_col = |col_count: usize,
                                       id: u16,
                                       key: &str,
                                       curve: &str,
                                       decoy_col_20: &str,
                                       template_col: usize,
                                       template_utf8: &str|
     -> Vec<u8> {
        let mut cols: Vec<Vec<u8>> = vec![Vec::new(); col_count];
        cols[0] = id.to_string().into_bytes();
        cols[8] = b"10".to_vec();
        cols[9] = b"0".to_vec();
        cols[10] = key.as_bytes().to_vec();
        cols[11] = curve.as_bytes().to_vec();
        cols[20] = jx2_data::utf8_to_tcvn3(decoy_col_20);
        cols[template_col] = jx2_data::utf8_to_tcvn3(template_utf8);
        cols[col_count - 2] = b"1;7".to_vec();
        cols[col_count - 1] = b"1".to_vec();

        let mut line = Vec::new();
        for (idx, col) in cols.into_iter().enumerate() {
            if idx > 0 {
                line.push(b'\t');
            }
            line.extend_from_slice(&col);
        }
        line.extend_from_slice(b"\r\n");
        line
    };

    let make_item = |id: u16| {
        ItemInstance::new(
            1,
            ItemKey {
                genre: 0,
                detail: 0,
                particular: 1,
            },
            None,
            None,
            Some(make_raw_details(
                [(id, 1, 0), (0, 0, 0), (0, 0, 0)],
                0x1,
                0,
                40,
                40,
            )),
        )
        .expect("item")
    };

    // 1. 54-col table with TCVN3 "Miêu tả " header at col 44 ignores decoy text at col 20.
    let dir_header = TempDirGuard::new("jx2_attr_54col_header");
    let item_dir = dir_header.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
    let mut attr_bytes = build_header_with_mieu_ta(54, Some(44));
    attr_bytes.extend_from_slice(&build_row_with_template_col(
        54,
        1,
        "state_stamina_max_point_add",
        "880;0",
        "Sai cột 20 /1",
        44,
        "Thể lực +/1",
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_bytes).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");
    let vfs = Vfs::new(&dir_header.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load 54-col header table");
    let resolved = resolve_item_attributes(
        &tables,
        None,
        &make_item(1),
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved.formatted_affixes,
        vec![FormattedItemAffix {
            text: "Thể lực +88".to_string(),
            state: ItemAffixState::Active,
        }]
    );

    // 2. 54-col table without "Miêu tả" header falls back positionally to col 44.
    let dir_fallback = TempDirGuard::new("jx2_attr_54col_fallback");
    let item_dir = dir_fallback.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
    let mut attr_bytes = build_header_with_mieu_ta(54, None);
    attr_bytes.extend_from_slice(&build_row_with_template_col(
        54,
        6,
        "state_balance_damage",
        "150;0",
        "Sai cột 20 /1",
        44,
        "Tỷ lệ sát thương tuyệt đối /1%",
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_bytes).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");
    let vfs = Vfs::new(&dir_fallback.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load 54-col fallback table");
    let resolved = resolve_item_attributes(
        &tables,
        None,
        &make_item(6),
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved.formatted_affixes,
        vec![FormattedItemAffix {
            text: "Tỷ lệ sát thương tuyệt đối 15%".to_string(),
            state: ItemAffixState::Active,
        }]
    );

    // 3. Header-name detection overrides positional default when "Miêu tả" is at a custom index.
    let dir_custom = TempDirGuard::new("jx2_attr_custom_header_col");
    let item_dir = dir_custom.path.join("settings").join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
    let mut attr_bytes = build_header_with_mieu_ta(30, Some(25));
    attr_bytes.extend_from_slice(&build_row_with_template_col(
        30,
        7,
        "state_life_max_point_add",
        "320;0",
        "Sai cột 20 /1",
        25,
        "Sinh lực +/1",
    ));
    std::fs::write(item_dir.join("item_attribute.txt"), attr_bytes).expect("write item_attribute");
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        build_weapon_enhance_tsv(),
    )
    .expect("write weapon_enhance");
    let vfs = Vfs::new(&dir_custom.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load custom-col table");
    let resolved = resolve_item_attributes(
        &tables,
        None,
        &make_item(7),
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved.formatted_affixes,
        vec![FormattedItemAffix {
            text: "Sinh lực +32".to_string(),
            state: ItemAffixState::Active,
        }]
    );
}

#[test]
fn item_attribute_schema_rejects_empty_and_missing_id() {
    for (suffix, content) in [
        ("empty", ""),
        ("bom_only", "\u{feff}\r\n\r\n"),
        ("missing_id", "Name\tDesc\r\n1\tfoo\r\n"),
    ] {
        let dir = TempDirGuard::new(&format!("jx2_attr_schema_{suffix}"));
        let item_dir = dir.path.join("settings").join("item");
        let enhance_dir = item_dir.join("enhance");
        std::fs::create_dir_all(&enhance_dir).expect("create enhance dir");
        std::fs::write(item_dir.join("item_attribute.txt"), content)
            .expect("write item_attribute.txt");
        std::fs::write(
            enhance_dir.join("weapon_enhance.txt"),
            "EnhanceNum\tOutEnhance\tInterEnhance\r\n1\t1\t1\r\n",
        )
        .expect("write weapon_enhance.txt");

        let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
        let err = ItemAttributeTables::from_vfs(&vfs).expect_err("expected Schema error");
        assert!(
            matches!(
                err,
                ItemAttributeTableError::Schema {
                    row: None,
                    column: "ID",
                    ..
                }
            ),
            "case {suffix}: unexpected error {err:?}"
        );
    }
}

#[test]
fn decodes_remaining_0x31_fields_and_per_genre_remaps() {
    use jx2_item::{GuItemAttributes, PetItemAttributes};

    let dir = TempDirGuard::new("jx2_attr_0x31_remaps");
    write_attribute_fixture(&dir.path, &build_weapon_enhance_tsv());
    let mut attr_tsv = build_item_attribute_header(30);
    attr_tsv.push_str(&build_item_attribute_row(
        30,
        1,
        Some((0, "damage_percent", "200;0")),
        None,
        "1;7",
        1,
    ));
    std::fs::write(
        dir.path
            .join("settings")
            .join("item")
            .join("item_attribute.txt"),
        attr_tsv,
    )
    .expect("write item_attribute.txt");
    let vfs = Vfs::new(&dir.path, FindFileMode::DiskFirst);
    let tables = ItemAttributeTables::from_vfs(&vfs).expect("load tables");

    let mut base_fields = [0u8; 0x51];
    base_fields[0x05..0x09].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    base_fields[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());
    base_fields[0x19] = 9;
    base_fields[0x1a..0x1c].copy_from_slice(&120u16.to_le_bytes());
    base_fields[0x1c..0x1e].copy_from_slice(&45u16.to_le_bytes());
    base_fields[0x1e..0x20].copy_from_slice(&88u16.to_le_bytes());
    base_fields[0x20..0x22].copy_from_slice(&100u16.to_le_bytes());
    base_fields[0x22..0x26].copy_from_slice(&1_700_000_000u32.to_le_bytes());
    for (i, b) in base_fields[0x2b..0x47].iter_mut().enumerate() {
        *b = (i as u8) + 1;
    }
    base_fields[0x47..0x4b].copy_from_slice(&0xdead_beefu32.to_le_bytes());
    base_fields[0x4b..0x51].copy_from_slice(&[10, 20, 30, 40, 50, 60]);

    let standard = ItemInstance::new(
        1,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: base_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("standard equip");
    let res_std = resolve_item_attributes(
        &tables,
        None,
        &standard,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(res_std.luck, Some(0x1234_5678));
    assert_eq!(res_std.enhancement_level, Some(9));
    assert_eq!(res_std.expire_time, Some(1_700_000_000));
    assert!(res_std.has_expire_flag);
    assert_eq!(res_std.random_seed, Some(0xdead_beef));
    assert_eq!(res_std.extra_param, Some([10, 20, 30, 40, 50, 60]));
    assert_eq!(res_std.generator_param.expect("gen")[0], 1);
    assert_eq!(res_std.generator_param.expect("gen")[27], 28);
    assert_eq!(res_std.lingqi, Some(88));
    assert_eq!(res_std.max_lingqi, Some(100));
    assert_eq!(res_std.bagua_suit_id, None);

    // Wire bit 0x10000 maps to internal 0x200000 (not internal 0x10000) and keeps lingqi/max_lingqi.
    let mut wire_bit_fields = base_fields;
    wire_bit_fields[0x15..0x19].copy_from_slice(&0x10001u32.to_le_bytes());
    wire_bit_fields[0x1e..0x22].copy_from_slice(&0x0002_0045u32.to_le_bytes());
    let non_composite_wire_bit = ItemInstance::new(
        2,
        ItemKey {
            genre: 0,
            detail: 100,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: wire_bit_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("non-composite with wire bit 0x10000");
    let res_wire_bit = resolve_item_attributes(
        &tables,
        None,
        &non_composite_wire_bit,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(res_wire_bit.lingqi, Some(0x0045));
    assert_eq!(res_wire_bit.max_lingqi, Some(0x0002));
    assert_eq!(res_wire_bit.bagua_suit_id, None);

    // Composite container (non-empty attached_sub_items / internal 0x10000) switches [0x1e..0x22] to Bagua/Suit ID.
    let bagua = non_composite_wire_bit.with_attached_sub_items(vec![standard.clone()]);
    let res_bagua = resolve_item_attributes(
        &tables,
        None,
        &bagua,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(res_bagua.lingqi, None);
    assert_eq!(res_bagua.max_lingqi, None);
    assert_eq!(res_bagua.bagua_suit_id, Some(0x0002_0045));

    // Armory (0, 0x71..=0x75): max_dur = cur_dur = fields[0x1a..0x1c], armory_param = fields[0x1c..0x1e].
    let armory = ItemInstance::new(
        3,
        ItemKey {
            genre: 0,
            detail: 0x72,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: base_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("armory");
    let res_armory = resolve_item_attributes(
        &tables,
        None,
        &armory,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(
        res_armory.durability,
        ItemDurability::Known {
            current: 120,
            maximum: 120,
            condition: DurabilityCondition::Serviceable,
        }
    );
    assert_eq!(res_armory.armory_param, Some(45));

    // Gu (2, 0x10): lifespan, hunger, 4x u16, 4x u8 packed in [0x1a..0x1e].
    let mut gu_fields = [0u8; 0x51];
    gu_fields[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());
    gu_fields[0x09..0x0b].copy_from_slice(&(-12i16).to_le_bytes());
    gu_fields[0x0b..0x0d].copy_from_slice(&340i16.to_le_bytes());
    gu_fields[0x0d..0x0f].copy_from_slice(&11u16.to_le_bytes());
    gu_fields[0x0f..0x11].copy_from_slice(&22u16.to_le_bytes());
    gu_fields[0x11..0x13].copy_from_slice(&33u16.to_le_bytes());
    gu_fields[0x13..0x15].copy_from_slice(&44u16.to_le_bytes());
    gu_fields[0x1a..0x1e].copy_from_slice(&[1, 2, 3, 4]);
    let gu = ItemInstance::new(
        4,
        ItemKey {
            genre: 2,
            detail: 0x10,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: gu_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("gu");
    let res_gu = resolve_item_attributes(
        &tables,
        None,
        &gu,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(
        res_gu.gu,
        Some(GuItemAttributes {
            lifespan: -12,
            hunger: 340,
            stats: [11, 22, 33, 44],
            packed_params: [2, 1, 4, 3],
        })
    );
    assert!(res_gu.affixes.is_empty());

    // LingShi (2, 0x12): lingqi = fields[0x1e..0x20], max_dur = 1, max_lingqi = 1.
    let lingshi = ItemInstance::new(
        5,
        ItemKey {
            genre: 2,
            detail: 0x12,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: base_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("lingshi");
    let res_ls = resolve_item_attributes(
        &tables,
        None,
        &lingshi,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(res_ls.lingqi, Some(88));
    assert_eq!(res_ls.max_lingqi, Some(1));
    assert_eq!(res_ls.lingshi_max_dur, Some(1));
    assert!(res_ls.affixes.is_empty());

    // Pet (2, 0x14): pet params + affixes.
    let mut pet_fields = [0u8; 0x51];
    pet_fields[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());
    pet_fields[0x09..0x0b].copy_from_slice(&1u16.to_le_bytes());
    pet_fields[0x0f..0x11].copy_from_slice(&((1u16 << 11) | 7u16).to_le_bytes());
    pet_fields[0x1a..0x1c].copy_from_slice(&777u16.to_le_bytes());
    pet_fields[0x1c..0x1e].copy_from_slice(&555u16.to_le_bytes());
    pet_fields[0x1e] = 4;
    pet_fields[0x1f] = 9;
    pet_fields[0x20..0x22].copy_from_slice(&999u16.to_le_bytes());
    let pet = ItemInstance::new(
        6,
        ItemKey {
            genre: 2,
            detail: 0x14,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: pet_fields,
            custom_tail: Vec::new(),
        }),
    )
    .expect("pet");
    let res_pet = resolve_item_attributes(
        &tables,
        None,
        &pet,
        ItemAttributeContext {
            equipped: false,
            trigger_active: None,
        },
    );
    assert_eq!(
        res_pet.pet,
        Some(PetItemAttributes {
            exp_or_dur: 555,
            skill: 777,
            tier: 9,
            param_60: 4,
            param_64: 999,
        })
    );
    assert_eq!(res_pet.affixes.len(), 1);
}
