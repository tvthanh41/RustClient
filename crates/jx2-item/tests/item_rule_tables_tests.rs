use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_item::{
    ItemRuleItemSpec, ItemRuleTables, ItemRuleTablesError, ABRADE_RATE_INI_PATH,
    ADDENDA_SFX_TAB_PATH, BOOK_APPENDIX_TAB_PATH, FU_INFO_TAB_PATH, ITEMATTR_EXT_TAB_PATH,
    ITEMVALUE_TAB_PATH, ITEM_ATTR_MATCH_TAB_PATH, ITEM_EFFECT_TAB_PATH,
    ITEM_EXTEND_DISPLAY_TAB_PATH, ITEM_INHESION_ATTR_TAB_PATH, ITEM_KNIFE_STONE_TAB_PATH,
    ITEM_SETTING_INI_PATH,
};
use jx2_vfs::{FindFileMode, Vfs};

fn temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_fixture(root: &Path, name: &str, bytes: &[u8]) {
    let path = root.join("settings").join("item").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn loads_all_12_item_rule_tables_from_fixtures() {
    let root = temp_dir("jx2_item_rule_all");
    write_fixture(
        &root,
        "abrade_rate.ini",
        b"[Repair]\r\nItemPriceScale=100\r\nMagicPriceScale=50\r\nWarningBaseline=10\r\n[Attack]\r\nSlot0=5\r\n[Defend]\r\nSlot0=4\r\n[Move]\r\nSlot0=3\r\n",
    );
    write_fixture(
        &root,
        "addendasfx.txt",
        b"AddendaId\tAttr\tSfxId\tSfxPos\r\n1\tFire\t42\t2\r\n",
    );
    write_fixture(
        &root,
        "book_appendix.txt",
        b"AppendixID\tRoute\tItemAttr1\tRate1\tNeedExp1\tItemAttr2\tRate2\tNeedExp2\r\n1\t2\t10\t50%\t100\t20\t25%\t200\r\n",
    );
    write_fixture(
        &root,
        "fu_info.txt",
        b"Name\tDetailType\tMapId\tRevivePosIdx\tBeFightState\r\nCityFu\t1\t100\t2\t1\r\n",
    );
    write_fixture(
        &root,
        "item_attr_match.txt",
        b"ID\tF1\tF2\tF3\tF4\tExtra\tExtraList\r\n10\t1;2\t3\t\t4\t9\t5;6\r\n",
    );
    write_fixture(
        &root,
        "item_effect.txt",
        b"ID\tEFFECT_PATH\tEFFECT_TYPE\tSIZE\tOFFSET\tCOLOR\tFRAME\tLOOP\tREMARK\r\n1\t\\eff\\a.spr\t2\t10,10\t0,0\t0xFFFF0000\t8\t1\tred\r\n",
    );
    write_fixture(
        &root,
        "item_extend_display.txt",
        b"G\tD\tP\tITEM_COLOR\tITEM_EFFECT\r\n0\t100\t1\tgold\t3\r\n",
    );
    write_fixture(
        &root,
        "item_inhesion_attr.txt",
        b"G\tD\tP\tA1\tL1\tA2\tL2\tA3\tL3\tColor\tRemark\r\n0\t101\t2\t11\t1\t22\t2\t\t\tblue\tnote\r\n",
    );
    write_fixture(
        &root,
        "item_knife_stone.txt",
        b"EnhanceLevel\tNeedItemGene\tNeedItemSub\tNeedItemDetail\tNeedItemNum\tNeedMoney\r\n1\t2\t1\t3\t4\t500\r\n",
    );
    write_fixture(
        &root,
        "item_setting.ini",
        b"[Attribute]\r\nAttributeArea=10\r\nGreen=20\r\nPurple=30\r\n[Repair]\r\nWaveRate=25\r\nBaGuaComposeRate=35\r\nAttrTransformRate=45\r\nBaGuaDeposeRate=55\r\n",
    );
    write_fixture(
        &root,
        "itemattr_ext.txt",
        b"Genre\tDetail\tParticular\tDesc\tATTR_XIUWEI\t\r\n0\t102\t3\tdesc\t50\t\r\n",
    );
    write_fixture(
        &root,
        "itemvalue.txt",
        b"Genre\tDetail\tParticular\tValue\tValueMax\r\n0\t103\t4\t100\t900\r\n",
    );

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemRuleTables::from_vfs(&vfs).expect("load all 12 fixtures");

    assert_eq!(tables.abrade_rate().unwrap().item_price_scale, 100);
    assert_eq!(tables.addenda_sfx()[0].sfx_id, 42);
    assert_eq!(tables.book_appendix()[0].slots.len(), 2);
    assert!(tables.fu_info()[0].be_fight_state);
    assert_eq!(tables.item_attr_match()[0].attr_id, 10);
    assert_eq!(tables.item_effect()[0].color, "0xFFFF0000");
    assert_eq!(tables.item_extend_display()[0].item_color, "gold");
    assert_eq!(tables.item_inhesion_attr()[0].attrs.len(), 2);
    assert_eq!(tables.item_knife_stone()[0].need_money, 500);
    assert_eq!(tables.item_setting().unwrap().wave_rate, 25);
    assert_eq!(tables.itemattr_ext()[0].attr_xiuwei, 50);
    assert_eq!(tables.itemvalue()[0].value_max, 900);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn parses_positional_tcvn3_header_tables() {
    let root = temp_dir("jx2_item_rule_pos");
    // TCVN3 bytes in header columns (non-UTF8 / prose) must be accepted positionally.
    let mut match_bytes = Vec::new();
    match_bytes.extend_from_slice(
        b"\xB5\xC0\t\xB5\xC1\t\xB5\xC2\t\xB5\xC3\t\xB5\xC4\t\xB5\xC5\t\xB5\xC6\r\n",
    );
    match_bytes.extend_from_slice(b"10\t1;2;3\t4\t\t5;6\t99\t7;8\r\n");
    match_bytes.extend_from_slice(b"20\t10\t20\t30\t40\t\t100;200\r\n");
    write_fixture(&root, "item_attr_match.txt", &match_bytes);

    let mut inhesion_bytes = Vec::new();
    inhesion_bytes
        .extend_from_slice(b"\xA1\t\xA2\t\xA3\t\xA4\t\xA5\t\xA6\t\xA7\t\xA8\t\xA9\t\xAA\t\xAB\r\n");
    inhesion_bytes.extend_from_slice(b"0\t10\t1\t100\t2\t\t\t\t\tred\tnote1\r\n");
    inhesion_bytes.extend_from_slice(b"0\t10\t2\t101\t1\t102\t2\t103\t3\t\t\r\n");
    write_fixture(&root, "item_inhesion_attr.txt", &inhesion_bytes);

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemRuleTables::from_vfs(&vfs).expect("load positional tables");

    let m = tables.item_attr_match();
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].filters, [vec![1, 2, 3], vec![4], vec![], vec![5, 6]]);
    assert_eq!(m[0].extra, Some(99));
    assert_eq!(m[0].extra_list, vec![7, 8]);
    assert_eq!(m[1].extra, None);
    assert_eq!(m[1].extra_list, vec![100, 200]);

    let inh = tables.item_inhesion_attr();
    assert_eq!(inh.len(), 2);
    assert_eq!(inh[0].attrs.len(), 1);
    assert_eq!(inh[0].attrs[0].attr_id, 100);
    assert_eq!(inh[0].attrs[0].attr_lv, 2);
    assert_eq!(inh[0].color.as_deref(), Some("red"));
    assert_eq!(inh[0].remark.as_deref(), Some("note1"));
    assert_eq!(inh[1].attrs.len(), 3);
    assert_eq!(inh[1].color, None);
    assert_eq!(inh[1].remark, None);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn skips_row2_description_in_addendasfx_and_item_effect_gbk() {
    let root = temp_dir("jx2_item_rule_row2");
    write_fixture(
        &root,
        "addendasfx.txt",
        b"AddendaId\tAttr\tSfxId\tSfxPos\r\n\xC3\xE8\tdesc\tdesc\tdesc\r\n5\tIce\t77\t1\r\n",
    );

    // Raw GBK for "武器" = CE E4 C6 F7, "特效" = CC D8 D0 A7.
    let mut effect_bytes = Vec::new();
    effect_bytes.extend_from_slice(
        b"ID\tEFFECT_PATH\tEFFECT_TYPE\tSIZE\tOFFSET\tCOLOR\tFRAME\tLOOP\tREMARK\r\n",
    );
    effect_bytes.extend_from_slice(b"\xCE\xE4\xC6\xF7\tdesc\t\t\t\t\t\t\t\r\n");
    effect_bytes.extend_from_slice(
        b"9\t\\eff\\\xCE\xE4\xC6\xF7.spr\t1\t1,1\t0,0\t0xFFFFFFFF\t4\t0\t\xCC\xD8\xD0\xA7\r\n",
    );
    write_fixture(&root, "item_effect.txt", &effect_bytes);

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemRuleTables::from_vfs(&vfs).expect("load row2 tables");

    assert_eq!(tables.addenda_sfx().len(), 1);
    assert_eq!(tables.addenda_sfx()[0].addenda_id, 5);
    assert_eq!(tables.addenda_sfx()[0].sfx_id, 77);

    assert_eq!(tables.item_effect().len(), 1);
    assert_eq!(tables.item_effect()[0].id, 9);
    assert_eq!(tables.item_effect()[0].effect_path, r"\eff\武器.spr");
    assert_eq!(tables.item_effect()[0].remark, "特效");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn parses_abrade_rate_and_item_setting_inis() {
    let root = temp_dir("jx2_item_rule_ini");
    write_fixture(
        &root,
        "abrade_rate.ini",
        b"[Repair]\r\nItemPriceScale=120\r\nMagicPriceScale=60\r\nWarningBaseline=15\r\n\
[Attack]\r\nWeapon=10\r\n[Defend]\r\nCloth=20\r\n[Move]\r\nShoe=30\r\n",
    );

    let mut setting_bytes = Vec::new();
    setting_bytes.extend_from_slice(b"; \xCE\xE4\xC6\xF7\r\n");
    setting_bytes.extend_from_slice(
        b"[Attribute]\r\nAttributeArea=12\r\nGreen=24\r\nPurple=36\r\n\
[Repair]\r\nNoDecRepair=2,1,3,1\r\nIncRepair=2,1,4,2\r\nIncRepair_1=2,1,5,3\r\nDestroyRepair=2,1,6,4\r\n\
WaveRate=11\r\nBaGuaComposeRate=22\r\nAttrTransformRate=33\r\nBaGuaDeposeRate=44\r\n",
    );
    write_fixture(&root, "item_setting.ini", &setting_bytes);

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemRuleTables::from_vfs(&vfs).expect("load ini tables");

    let abrade = tables.abrade_rate().expect("abrade_rate present");
    assert_eq!(abrade.item_price_scale, 120);
    assert_eq!(abrade.magic_price_scale, 60);
    assert_eq!(abrade.warning_baseline, 15);
    assert_eq!(abrade.attack.get("Weapon"), Some(&10));
    assert_eq!(abrade.defend.get("Cloth"), Some(&20));
    assert_eq!(abrade.move_rates.get("Shoe"), Some(&30));

    let setting = tables.item_setting().expect("item_setting present");
    assert_eq!(setting.attribute_area, 12);
    assert_eq!(setting.green, 24);
    assert_eq!(setting.purple, 36);
    assert_eq!(
        setting.no_dec_repair,
        Some(ItemRuleItemSpec {
            genre: 2,
            detail: 1,
            particular: 3,
            count: 1,
        })
    );
    assert_eq!(
        setting.inc_repair,
        Some(ItemRuleItemSpec {
            genre: 2,
            detail: 1,
            particular: 4,
            count: 2,
        })
    );
    assert_eq!(
        setting.inc_repair_1,
        Some(ItemRuleItemSpec {
            genre: 2,
            detail: 1,
            particular: 5,
            count: 3,
        })
    );
    assert_eq!(
        setting.destroy_repair,
        Some(ItemRuleItemSpec {
            genre: 2,
            detail: 1,
            particular: 6,
            count: 4,
        })
    );
    assert_eq!(setting.wave_rate, 11);
    assert_eq!(setting.bagua_compose_rate, 22);
    assert_eq!(setting.attr_transform_rate, 33);
    assert_eq!(setting.bagua_depose_rate, 44);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn missing_tables_return_empty_and_surface_txt_excluded() {
    let root = temp_dir("jx2_item_rule_empty");
    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let tables = ItemRuleTables::from_vfs(&vfs).expect("missing tables ok");

    assert!(tables.abrade_rate().is_none());
    assert!(tables.item_setting().is_none());
    assert!(tables.addenda_sfx().is_empty());
    assert!(tables.book_appendix().is_empty());
    assert!(tables.fu_info().is_empty());
    assert!(tables.item_attr_match().is_empty());
    assert!(tables.item_effect().is_empty());
    assert!(tables.item_extend_display().is_empty());
    assert!(tables.item_inhesion_attr().is_empty());
    assert!(tables.item_knife_stone().is_empty());
    assert!(tables.itemattr_ext().is_empty());
    assert!(tables.itemvalue().is_empty());

    for path in [
        ABRADE_RATE_INI_PATH,
        ADDENDA_SFX_TAB_PATH,
        BOOK_APPENDIX_TAB_PATH,
        FU_INFO_TAB_PATH,
        ITEM_ATTR_MATCH_TAB_PATH,
        ITEM_EFFECT_TAB_PATH,
        ITEM_EXTEND_DISPLAY_TAB_PATH,
        ITEM_INHESION_ATTR_TAB_PATH,
        ITEM_KNIFE_STONE_TAB_PATH,
        ITEM_SETTING_INI_PATH,
        ITEMATTR_EXT_TAB_PATH,
        ITEMVALUE_TAB_PATH,
    ] {
        assert!(
            !path.to_ascii_lowercase().contains("surface.txt"),
            "surface.txt must stay excluded: {path}"
        );
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn malformed_table_returns_error() {
    let root_a = temp_dir("jx2_item_rule_bad_val");
    write_fixture(
        &root_a,
        "itemvalue.txt",
        b"Genre\tDetail\tParticular\tValue\r\n0\t1\t2\t10\r\n",
    );
    let err_a = ItemRuleTables::from_vfs(&Vfs::new(&root_a, FindFileMode::DiskFirst)).unwrap_err();
    assert!(
        matches!(err_a, ItemRuleTablesError::Schema { path, .. } if path == ITEMVALUE_TAB_PATH),
        "unexpected error: {err_a:?}"
    );
    let _ = fs::remove_dir_all(&root_a);

    let root_b = temp_dir("jx2_item_rule_bad_match");
    write_fixture(
        &root_b,
        "item_attr_match.txt",
        b"A\tB\tC\tD\r\n1\t2\t3\t4\r\n",
    );
    let err_b = ItemRuleTables::from_vfs(&Vfs::new(&root_b, FindFileMode::DiskFirst)).unwrap_err();
    assert!(
        matches!(err_b, ItemRuleTablesError::Schema { path, .. } if path == ITEM_ATTR_MATCH_TAB_PATH),
        "unexpected error: {err_b:?}"
    );
    let _ = fs::remove_dir_all(&root_b);

    let root_c = temp_dir("jx2_item_rule_bad_ini");
    write_fixture(&root_c, "abrade_rate.ini", b"[Attack]\r\nSlot0=1\r\n");
    let err_c = ItemRuleTables::from_vfs(&Vfs::new(&root_c, FindFileMode::DiskFirst)).unwrap_err();
    assert!(
        matches!(err_c, ItemRuleTablesError::Schema { path, .. } if path == ABRADE_RATE_INI_PATH),
        "unexpected error: {err_c:?}"
    );
    let _ = fs::remove_dir_all(&root_c);
}

#[test]
fn real_pak_loads_item_rule_tables() {
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_dir.exists() {
        return;
    }

    let mut vfs = Vfs::new(client_dir, FindFileMode::PakFirst);
    let data_dir = client_dir.join("data");
    for pak in [
        "update_c.pak",
        "update.pak",
        "settings_c.pak",
        "settings.pak",
        "shiina.pak",
    ] {
        let p = data_dir.join(pak);
        if p.exists() {
            vfs.load_package(&p)
                .unwrap_or_else(|e| panic!("failed to load {}: {e}", p.display()));
        }
    }

    let tables = ItemRuleTables::from_vfs(&vfs).expect("load real PAK item rule tables");
    let abrade = tables.abrade_rate().expect("abrade_rate.ini present");
    assert_eq!(abrade.attack.len(), 11);
    assert_eq!(abrade.defend.len(), 11);
    assert_eq!(abrade.move_rates.len(), 11);
    let setting = tables.item_setting().expect("item_setting.ini present");
    assert_eq!(
        setting.inc_repair_1,
        Some(ItemRuleItemSpec {
            genre: 2,
            detail: 0,
            particular: 1064,
            count: 2,
        })
    );
    assert_eq!(setting.bagua_compose_rate, 10);
    assert_eq!(setting.bagua_depose_rate, 100);
    assert_eq!(tables.addenda_sfx().len(), 4);
    assert_eq!(tables.book_appendix().len(), 22);
    assert_eq!(tables.fu_info().len(), 104);
    assert_eq!(tables.item_attr_match().len(), 368);
    assert_eq!(tables.item_effect().len(), 15);
    assert_eq!(tables.item_extend_display().len(), 465);
    assert_eq!(tables.item_inhesion_attr().len(), 11_987);
    assert_eq!(tables.item_knife_stone().len(), 16);
    assert_eq!(tables.itemattr_ext().len(), 2);
    assert_eq!(tables.itemvalue().len(), 1_467);
}
