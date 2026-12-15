use std::path::Path;

use jx2_item::{
    CraftCatalog, EnhanceActionMode, EnhanceCatalog, EquipEnhanceKind, IbShopCatalog,
    ItemAttributeTables, ItemCatalog, ItemKey, DEFAULT_COIN_ITEM_KEY,
};
use jx2_vfs::{FindFileMode, Vfs};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_client_vfs() -> Vfs {
    let client_root = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_root.exists(),
        "real client folder missing: {}",
        client_root.display()
    );
    let mut vfs = Vfs::new(client_root, FindFileMode::PakFirst);
    for pak in [
        "update_c.pak",
        "update.pak",
        "settings_c.pak",
        "settings.pak",
        "shiina.pak",
    ] {
        let p = client_root.join("data").join(pak);
        if p.exists() {
            vfs.load_package(p).expect("load pak");
        }
    }
    vfs
}

#[test]
fn real_pak_loads_enhance_bagua_gem_suit_weaponeffect_craft_and_ibshop_tables() {
    let vfs = real_client_vfs();

    let enhance = EnhanceCatalog::from_vfs(&vfs).expect("load EnhanceCatalog");
    for kind in [
        EquipEnhanceKind::Weapon,
        EquipEnhanceKind::Cap,
        EquipEnhanceKind::Cloth,
        EquipEnhanceKind::Shoe,
        EquipEnhanceKind::Cape,
        EquipEnhanceKind::Badge,
        EquipEnhanceKind::Foot,
    ] {
        let rows = enhance
            .equip_enhance
            .get(&kind)
            .unwrap_or_else(|| panic!("missing enhance table for {kind:?}"));
        assert!(!rows.is_empty(), "empty enhance table for {kind:?}");
        assert!(rows.contains_key(&1), "missing level 1 for {kind:?}");
    }
    assert!(enhance
        .enhance_step(
            ItemKey {
                genre: 0,
                detail: 100,
                particular: 1
            },
            1
        )
        .is_some());
    assert!(!enhance.lucky_enhance.is_empty());
    assert!(!enhance.armory_advance.is_empty());
    assert!(!enhance.armory_level.is_empty());
    assert!(!enhance.armory_quality.is_empty());
    assert!(!enhance.armory_rebuild.is_empty());
    assert!(!enhance.cut_block_level.is_empty());
    assert!(!enhance.pet_sword_level.is_empty());

    assert!(!enhance.ba_gua_attr_active.is_empty());
    assert!(!enhance.ba_gua_suits.is_empty());
    assert!(!enhance.ba_gua_raw_stones.is_empty());
    assert!(!enhance.ba_gua_scatter.is_empty());
    assert!(!enhance.ba_gua_take_out_rates.is_empty());
    assert!(!enhance.lingshi_attrs.is_empty());
    assert!(!enhance.stonelim.is_empty());
    assert!(!enhance.epurate_odds.is_empty());
    assert!(!enhance.epurate_types.is_empty());
    assert!(!enhance.twin_diagrams.is_empty());

    assert!(!enhance.gems.is_empty());
    assert!(!enhance.common_enhance_gem.is_empty());
    assert!(!enhance.common_enhance_embroidery.is_empty());
    assert!(!enhance.common_enhance_unbind.is_empty());
    assert!(!enhance.attr_transforms.is_empty());
    assert!(!enhance.suit_names.is_empty());
    assert!(!enhance.suit_attributes.is_empty());
    // `\settings\magicdesc.ini` is absent in the client VFS and must resolve to None.
    assert!(enhance.magic_desc.is_none());

    assert!(!enhance.legacy_weapon_effects.is_empty());
    assert!(!enhance.weapon_effects.is_empty());
    assert!(!enhance.weapon_effect_active_info.is_empty());
    assert!(!enhance.weapon_effect_attributes.is_empty());
    assert!(!enhance.weapon_effect_matches.is_empty());
    assert!(!enhance.weapon_effect_displays.is_empty());

    let attr_tables = ItemAttributeTables::from_vfs(&vfs).expect("load ItemAttributeTables");
    assert!(attr_tables
        .equip_enhancement(EquipEnhanceKind::Cap, 1)
        .is_some());
    assert!(attr_tables.magic_desc().is_none());

    let craft = CraftCatalog::from_vfs(&vfs).expect("load CraftCatalog");
    assert!(!craft.compose_skills.is_empty());
    assert!(!craft.compose_types.is_empty());
    assert!(!craft.gather_skills.is_empty());
    assert!(!craft.gather_tools.is_empty());
    assert!(!craft.gather_maps.is_empty());
    assert!(craft.recipes.len() > 700);
    assert!(craft.recipe(1).is_some());
    assert!(!craft.compose_prices.is_empty());
    assert!(!craft.compose_rates.is_empty());
    assert!(!craft.siling_base_items.is_empty());
    assert!(!craft.siling_chances.is_empty());
    assert!(!craft.siling_chance_descs.is_empty());
    assert!(!craft.siling_materials.is_empty());
    assert!(
        craft.siling_materials.iter().any(|m| m.is_silver_cost()),
        "expected MaterialG=-1 silver-cost row in real siling_mount_material.txt"
    );

    let ib = IbShopCatalog::from_vfs(&vfs).expect("load IbShopCatalog");
    assert_eq!(ib.coin_key, DEFAULT_COIN_ITEM_KEY);
    assert!(!ib.sorts.is_empty());
    assert!(!ib.items.is_empty());
    assert_eq!(ib.vip_cards.len(), 12);
    assert!(ib.find_item(1, 1, 0).is_some());

    let item_cat = ItemCatalog::from_vfs(&vfs).expect("load ItemCatalog");
    assert!(!item_cat.is_empty());
}

#[test]
fn enhance_action_mode_matches_verified_notify_sub_opcodes() {
    let expected = [
        (0i8, 0x0fu8),
        (1, 0x2b),
        (2, 0x2c),
        (3, 0x4c),
        (-1, 0x2d),
        (-3, 0x48),
        (-4, 0x49),
    ];
    for (mode_code, sub) in expected {
        let mode = EnhanceActionMode::from_mode_code(mode_code).expect("valid enhance mode");
        assert_eq!(mode.notify_sub_opcode(), sub);
        assert_ne!(sub, 0x1f, "0x1f is Gu/Co Trung, never item enhance");
    }
    assert!(EnhanceActionMode::from_mode_code(99).is_none());
}

#[test]
fn optional_magicdesc_and_synthetic_ibshop_vip_card_parse_cleanly() {
    let temp_root = std::env::temp_dir().join(format!("jx2_parity_02b_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_root);
    let settings_dir = temp_root.join("settings");
    let item_dir = settings_dir.join("item");
    let enhance_dir = item_dir.join("enhance");
    std::fs::create_dir_all(&enhance_dir).unwrap();

    std::fs::write(
        item_dir.join("item_attribute.txt"),
        "ID\tName\r\n1\tTest\r\n",
    )
    .unwrap();
    std::fs::write(
        enhance_dir.join("weapon_enhance.txt"),
        "EnhanceNum\tOutEnhance\tInterEnhance\r\n1\t5\t5\r\n",
    )
    .unwrap();
    std::fs::write(
        settings_dir.join("magicdesc.ini"),
        "[Main]\r\nstate_life_max=Max HP +/1\r\n",
    )
    .unwrap();
    std::fs::write(
        item_dir.join("ib.txt"),
        "Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
         1\t1\t1\t1\tTestScroll\t100 Xu\t6\t2\t1\t50001\t1\t10\t\t\t\t100\t0\t0\r\n",
    )
    .unwrap();
    std::fs::write(
        settings_dir.join("vip_card.txt"),
        "ID\tSwitch\tName\tG\tD\tP\tStartTime\tEndTime\tTime\r\n\
         Desc\tFlag\tName\tG\tD\tP\tStart\tEnd\tDays\r\n\
         1\t1\tVIPCard\t2\t1\t30955\t\t\t30\r\n",
    )
    .unwrap();

    let vfs = Vfs::new(&temp_root, FindFileMode::DiskFirst);
    let attr = ItemAttributeTables::from_vfs(&vfs).expect("load attr tables with magicdesc.ini");
    assert_eq!(
        attr.magic_desc().and_then(|m| m.get("state_life_max")),
        Some("Max HP +/1")
    );

    let ib = IbShopCatalog::from_vfs(&vfs).expect("load synthetic ibshop");
    assert_eq!(ib.coin_key, DEFAULT_COIN_ITEM_KEY);
    assert_eq!(ib.vip_cards.len(), 1);
    assert_eq!(ib.vip_cards[0].duration_days, 30);
    let item = ib.find_item(1, 1, 0).expect("slot 0");
    assert_eq!(item.want_count, 100);

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn tsv_fixes_gbk_active_ani_lucky_comments_and_siling_silver_row() {
    let temp_root = std::env::temp_dir().join(format!("jx2_parity_02b_tsv_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_root);
    let settings_dir = temp_root.join("settings");
    let enhance_dir = settings_dir.join("item").join("enhance");
    let weap_dir = settings_dir.join("weaponeffect");
    let compose_dir = settings_dir.join("item").join("compose");
    std::fs::create_dir_all(&enhance_dir).unwrap();
    std::fs::create_dir_all(&weap_dir).unwrap();
    std::fs::create_dir_all(&compose_dir).unwrap();

    // 1. lucky_enhance.txt with `#`-prefixed comment row containing numbers.
    std::fs::write(
        enhance_dir.join("lucky_enhance.txt"),
        "FromMinEnhanceLevel\tFromMaxEnhanceLevel\tToMinEnhanceLevel\tToMaxEnhanceLevel\tSoulLocked\tToEnhanceLevel\tChance\r\n\
         #comment\t0\t0\t0\t0\t99\t50\r\n\
         \t#indented\t0\t0\t0\t88\t10\r\n\
         0\t7\t0\t7\t0\t8\t75.5\r\n",
    )
    .unwrap();

    // 2. weapon_effect_active_info.txt with GBK bytes ("骑马攻击" = C6 EF C2 ED B9 A5 BB F7).
    let mut weap_bytes = b"WeaponDetailType\tActiveAniOnHorse\tActiveAniNotOnHorse\tActiveSoundDelay\tActiveEffectDelay\r\n1\t".to_vec();
    weap_bytes.extend_from_slice(&[0xC6, 0xEF, 0xC2, 0xED]); // "骑马" in GBK
    weap_bytes.push(b'\t');
    weap_bytes.extend_from_slice(&[0xB2, 0xBD, 0xD0, 0xD0]); // "步行" in GBK
    weap_bytes.extend_from_slice(b"\t10\t20\r\n");
    std::fs::write(weap_dir.join("weapon_effect_active_info.txt"), weap_bytes).unwrap();

    // 3. siling_mount_material.txt with MaterialG=-1 silver row and item row.
    std::fs::write(
        compose_dir.join("siling_mount_material.txt"),
        "MaterialG\tMaterialD\tMaterialP\tCost\tMaxCost\tFailureLostChance\tAddChancePerUnit\tAddChanceLimit\tNeed\r\n\
         -1\t-1\t-1\t10000\t10000\t0\t0\t0\t1\r\n\
         2\t1\t500\t5\t10\t20\t5\t50\t0\r\n",
    )
    .unwrap();

    let vfs = Vfs::new(&temp_root, FindFileMode::DiskFirst);
    let enhance = EnhanceCatalog::from_vfs(&vfs).expect("load synthetic EnhanceCatalog");
    assert_eq!(enhance.lucky_enhance.len(), 1);
    assert_eq!(enhance.lucky_enhance[0].to_enhance_level, 8);
    let active = enhance
        .weapon_effect_active_info
        .get(&1)
        .expect("weapon detail 1");
    assert_eq!(active.active_ani_on_horse, "骑马");
    assert_eq!(active.active_ani_not_on_horse, "步行");

    let craft = CraftCatalog::from_vfs(&vfs).expect("load synthetic CraftCatalog");
    assert_eq!(craft.siling_materials.len(), 2);
    assert!(craft.siling_materials[0].is_silver_cost());
    assert_eq!(craft.siling_materials[0].material_g, -1);
    assert_eq!(craft.siling_materials[0].material_key, None);
    assert_eq!(craft.siling_materials[0].cost, 10000);
    assert!(!craft.siling_materials[1].is_silver_cost());
    assert_eq!(
        craft.siling_materials[1].material_key,
        Some(ItemKey {
            genre: 2,
            detail: 1,
            particular: 500
        })
    );

    let _ = std::fs::remove_dir_all(&temp_root);
}
