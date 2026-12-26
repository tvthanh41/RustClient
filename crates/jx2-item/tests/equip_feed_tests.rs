use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_item::{
    EquipFeedCatalog, EquipFeedCatalogError, EquipFeedItemCount,
    COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH, EQUIP_EVOLUTION_TAB_PATH,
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
    let path = root
        .join("settings")
        .join("item")
        .join("equip_feed")
        .join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn loads_all_8_equip_feed_tables_from_fixtures() {
    let root = temp_dir("jx2_equip_feed_all");
    write_fixture(
        &root,
        "equip_evolution.txt",
        b"LineId\tGroupId\tType\tName\tMainG\tMainD\tMainP\tMainN\tGainG\tGainD\tGainP\tGainN\tNeed1G\tNeed1D\tNeed1P\tNeed1N\tNeed2G\tNeed2D\tNeed2P\tNeed2N\tNeedMoney\tDesc1\tDesc2\tDesc3\tremark\r\n\
1\t10\t2\tEvoA\t0\t100\t1\t1\t0\t100\t2\t1\t2\t1\t1\t5\t2\t1\t2\t3\t1000\tD1\tD2\tD3\tNote\r\n",
    );
    write_fixture(
        &root,
        "equip_feed_grow.txt",
        b"ID\tName\tEquipWorth\tAttrGroup1\tGrowStep1\tGrowLvUp1\tAttrGroup2\tGrowStep2\tGrowLvUp2\r\n\
11\tGrowA\t50\t100\t2\t5\t200\t3\t6\r\n",
    );
    write_fixture(
        &root,
        "equip_feed_unlock.txt",
        b"ID\tName\tEquipWorth\tUnlockLv1\tAttrGroup1\tAttrLv1\r\n\
21\tUnlockA\t60\t5\t300\t1\r\n",
    );
    write_fixture(
        &root,
        "equip_feed_exp.txt",
        b"ID\tName\tLvUpExp1\tFeedExpLv1\tFeedExpEnhance1\r\n\
31\tExpA\t100\t20\t5\r\n",
    );
    write_fixture(
        &root,
        "equip_feed_attr_group.txt",
        b"LineId\tName\tGroupID\tAttrId\tAttrLv\tRate\tAttrWorth\tConflictGroupID\r\n\
41\tAttrA\t10\t7\t2\t100\t15\t3\r\n",
    );
    write_fixture(
        &root,
        "common_enhance_ef_feed.txt",
        b"EnhanceID\tSuccessRate\tMoneyRate\tItem_Count\tItem_GDP\tStuff_1_Need\tStuff_1_Count\tStuff_1_GDP\tSampleItem_1\tStuffName_1\r\n\
1\t100\t1.5\t1\t0,100,1\t1\t2\t2,1,1\t0,1,1\tMat1\r\n",
    );
    write_fixture(
        &root,
        "common_enhance_ef_reset_grow.txt",
        b"EnhanceID\tSuccessRate\tItem_Count\tItem_GDP\tStuff_1_Need\tStuff_1_Count\tStuff_1_GDP\tSampleItem_1\tStuffName_1\r\n\
1\t100\t1\t0,100,1\t1\t4\t2,1,9\t0,1,9\tResetG\r\n",
    );
    write_fixture(
        &root,
        "common_enhance_ef_reset_unlock.txt",
        b"EnhanceID\tSuccessRate\tItem_Count\tItem_GDP\tStuff_1_Need\tStuff_1_Count\tStuff_1_GDP\tSampleItem_1\tStuffName_1\r\n\
2\t90\t1\t0,100,2\t1\t5\t2,1,10\t0,1,10\tResetU\r\n",
    );

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let catalog = EquipFeedCatalog::from_vfs(&vfs).expect("load all 8 fixtures");

    assert_eq!(catalog.equip_evolution().len(), 1);
    let evo = &catalog.equip_evolution()[0];
    assert_eq!(
        evo.main_item,
        EquipFeedItemCount {
            genre: 0,
            detail: 100,
            particular: 1,
            count: 1
        }
    );
    assert_eq!(evo.needs.len(), 2);

    assert_eq!(catalog.grow()[0].slots.len(), 2);
    assert_eq!(catalog.unlock()[0].slots[0].unlock_lv, 5);
    assert_eq!(catalog.exp()[0].lv_up_exp[0], Some(100));
    assert_eq!(catalog.attr_group()[0].group_id, 10);
    assert_eq!(catalog.common_enhance_ef_feed()[0].money_rate, 1.5);
    assert_eq!(catalog.common_enhance_ef_reset_grow()[0].enhance_id, 1);
    assert_eq!(catalog.common_enhance_ef_reset_unlock()[0].enhance_id, 2);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn skips_unuse_rows_2_to_10_in_equip_feed_tables() {
    let root = temp_dir("jx2_equip_feed_unuse");
    let unuse_rows = (2..=10)
        .map(|i| format!("unuse line({i})\tunused\r\n"))
        .collect::<String>();

    write_fixture(
        &root,
        "equip_feed_grow.txt",
        format!("ID\tName\tEquipWorth\tAttrGroup1\tGrowStep1\tGrowLvUp1\r\n{unuse_rows}11\tValidGrow\t10\t1\t1\t1\r\n").as_bytes(),
    );
    write_fixture(
        &root,
        "equip_feed_unlock.txt",
        format!("ID\tName\tEquipWorth\tUnlockLv1\tAttrGroup1\tAttrLv1\r\n{unuse_rows}12\tValidUnlock\t20\t1\t2\t1\r\n").as_bytes(),
    );
    write_fixture(
        &root,
        "equip_feed_exp.txt",
        format!("ID\tName\tLvUpExp1\r\n{unuse_rows}13\tValidExp\t50\r\n").as_bytes(),
    );
    write_fixture(
        &root,
        "equip_feed_attr_group.txt",
        format!("LineId\tName\tGroupID\tAttrId\r\n{unuse_rows}14\tValidAttr\t7\t9\r\n").as_bytes(),
    );

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let catalog = EquipFeedCatalog::from_vfs(&vfs).expect("skip unuse rows");

    assert_eq!(catalog.grow().len(), 1);
    assert_eq!(catalog.grow()[0].id, 11);
    assert_eq!(catalog.unlock().len(), 1);
    assert_eq!(catalog.unlock()[0].id, 12);
    assert_eq!(catalog.exp().len(), 1);
    assert_eq!(catalog.exp()[0].id, 13);
    assert_eq!(catalog.attr_group().len(), 1);
    assert_eq!(catalog.attr_group()[0].line_id, 14);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn handles_reset_grow_utf16_stub_and_full_table() {
    let root = temp_dir("jx2_equip_feed_stub");
    write_fixture(
        &root,
        "common_enhance_ef_reset_grow.txt",
        &[0xFF, 0xFE, 0x45],
    );

    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let stub_catalog = EquipFeedCatalog::from_vfs(&vfs).expect("stub yields empty table");
    assert!(stub_catalog.common_enhance_ef_reset_grow().is_empty());

    write_fixture(
        &root,
        "common_enhance_ef_reset_grow.txt",
        b"EnhanceID\tSuccessRate\tItem_Count\tItem_GDP\tStuff_1_Need\tStuff_1_Count\tStuff_1_GDP\tSampleItem_1\tStuffName_1\r\n\
7\t85\t1\t0,102,3\t1\t6\t2,1,5\t0,1,5\tStone\r\n",
    );
    let full_catalog = EquipFeedCatalog::from_vfs(&vfs).expect("full reset_grow parses");
    assert_eq!(full_catalog.common_enhance_ef_reset_grow().len(), 1);
    let row = &full_catalog.common_enhance_ef_reset_grow()[0];
    assert_eq!(row.enhance_id, 7);
    assert_eq!(row.item_gdp, "0,102,3");
    assert_eq!(row.stuff_1_count, 6);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn missing_tables_return_empty_collections() {
    let root = temp_dir("jx2_equip_feed_empty");
    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let catalog = EquipFeedCatalog::from_vfs(&vfs).expect("missing tables are optional");

    assert!(catalog.equip_evolution().is_empty());
    assert!(catalog.grow().is_empty());
    assert!(catalog.unlock().is_empty());
    assert!(catalog.exp().is_empty());
    assert!(catalog.attr_group().is_empty());
    assert!(catalog.common_enhance_ef_feed().is_empty());
    assert!(catalog.common_enhance_ef_reset_grow().is_empty());
    assert!(catalog.common_enhance_ef_reset_unlock().is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn malformed_table_returns_error() {
    let root = temp_dir("jx2_equip_feed_bad");
    write_fixture(
        &root,
        "equip_evolution.txt",
        b"GroupId\tType\tMainG\tMainD\tMainP\tMainN\r\n1\t2\t0\t100\t1\t1\r\n",
    );
    let vfs = Vfs::new(&root, FindFileMode::DiskFirst);
    let err = EquipFeedCatalog::from_vfs(&vfs).expect_err("missing LineId must fail");
    assert!(matches!(
        err,
        EquipFeedCatalogError::Schema {
            path: EQUIP_EVOLUTION_TAB_PATH,
            ..
        }
    ));

    let root_reset = temp_dir("jx2_equip_feed_bad_reset");
    write_fixture(
        &root_reset,
        "common_enhance_ef_reset_grow.txt",
        b"BadCol\r\n1\r\n",
    );
    let vfs_reset = Vfs::new(&root_reset, FindFileMode::DiskFirst);
    let err_reset =
        EquipFeedCatalog::from_vfs(&vfs_reset).expect_err("malformed reset_grow must fail");
    assert!(matches!(
        err_reset,
        EquipFeedCatalogError::Schema {
            path: COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH,
            ..
        }
    ));

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&root_reset);
}

#[test]
fn real_pak_loads_equip_feed_tables() {
    let client_root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_root.exists() {
        return;
    }

    let mut vfs = Vfs::new(client_root, FindFileMode::PakFirst);
    for pak in [
        "update_c.pak",
        "update.pak",
        "settings_c.pak",
        "settings.pak",
        "shiina.pak",
    ] {
        let path = client_root.join("data").join(pak);
        if path.exists() {
            vfs.load_package(&path)
                .unwrap_or_else(|e| panic!("failed to load {}: {e}", path.display()));
        }
    }

    let catalog = EquipFeedCatalog::from_vfs(&vfs).expect("load real PAK equip_feed tables");
    assert_eq!(catalog.equip_evolution().len(), 321);
    assert_eq!(catalog.grow().len(), 161);
    assert_eq!(catalog.unlock().len(), 111);
    assert_eq!(catalog.exp().len(), 17);
    assert_eq!(catalog.attr_group().len(), 3906);
    assert_eq!(catalog.common_enhance_ef_feed().len(), 9);
    assert_eq!(catalog.common_enhance_ef_reset_unlock().len(), 9);
    assert!(catalog.common_enhance_ef_reset_grow().is_empty());
}
