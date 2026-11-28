use jx2_item::{
    calc_weapon_enhanced_damage, resolve_item_attributes, DurabilityCondition, EquippedDamage,
    ItemAffixState, ItemAttributeContext, ItemAttributeTableError, ItemAttributeTables,
    ItemCatalog, ItemDurability, ItemInstance, ItemKey, RawItemDetails, ResolvedItemAffix,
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
        resolved_dual.equipped_damage,
        EquippedDamage::Active {
            outer: (20, 31),
            inner: (19, 28),
        }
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
            equipped_damage: EquippedDamage::Active {
                outer: (10, 20),
                inner: (9, 17),
            },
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

    let exempt_book = ItemInstance::new(
        4,
        ItemKey {
            genre: 0,
            detail: 0x6b,
            particular: 1,
        },
        None,
        None,
        Some(make_raw_details(affixes, 0x1, 0, 100, 0)),
    )
    .expect("exempt book");
    let resolved_book = resolve_item_attributes(
        &tables,
        None,
        &exempt_book,
        ItemAttributeContext {
            equipped: true,
            trigger_active: None,
        },
    );
    assert_eq!(
        resolved_book.durability,
        ItemDurability::Known {
            current: 0,
            maximum: 100,
            condition: DurabilityCondition::Serviceable,
        }
    );
    assert_eq!(resolved_book.equipped_damage, EquippedDamage::Disabled);
    assert_eq!(resolved_book.affixes[0].state, ItemAffixState::Active);
    assert_eq!(resolved_book.affixes[1].state, ItemAffixState::Unknown);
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
            equipped_damage: EquippedDamage::Unknown,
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
            equipped_damage: EquippedDamage::Disabled,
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
