use std::path::Path;

use jx2_item::{parse_buysell_cell, ItemKey, ShopCatalog, ShopCatalogError};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const REAL_SETTINGS_DIR: &str = r"D:\Games\Volam\Dev2021\GameServer2021\settings";

fn real_client_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "settings.pak",
        "settings_c.pak",
        "shiina.pak",
    ] {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive =
                PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    vfs
}

#[test]
fn real_buysell_and_goods_parse_via_vfs_and_loose_settings_dir() {
    let vfs = real_client_vfs();
    let vfs_catalog = ShopCatalog::from_vfs(&vfs).expect("load buysell.txt/goods.txt from VFS");

    assert_eq!(vfs_catalog.shop_count(), 170);
    assert_eq!(vfs_catalog.goods_count(), 4_490);
    assert!(!vfs_catalog.is_empty());

    let settings_path = Path::new(REAL_SETTINGS_DIR);
    assert!(
        settings_path.exists(),
        "loose settings dir missing: {REAL_SETTINGS_DIR}"
    );
    let loose_catalog =
        ShopCatalog::from_settings_dir(settings_path).expect("load loose settings directory");
    assert_eq!(vfs_catalog, loose_catalog);

    // Shop 0 (TSV line 2) has 37 items; cell 1 -> goods_id 0.
    let shop0 = vfs_catalog.shop_items(0).expect("shop 0 exists");
    assert_eq!(shop0.len(), 37);
    assert_eq!(shop0[0].buy_idx, 0);
    assert_eq!(shop0[0].goods_id, 0);
    assert_eq!(
        shop0[0].item_key(),
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        }
    );
    assert_eq!(shop0[0].series, 0);
    assert_eq!(shop0[0].price_copper, 8);
    assert_eq!(shop0[0].coin, 0);
    assert_eq!(shop0[0].faction_repute, 0);
    assert_eq!(shop0[0].name, "Hiệp Thiếu Hộ Uyển");

    // Trailing empty cells in buysell.txt (buy_idx >= 37) are omitted without shifting indices.
    assert_eq!(shop0[36].buy_idx, 36);
    assert_eq!(shop0[36].goods_id, 36);
    assert!(vfs_catalog.shop_item(0, 37).is_none());

    // Interior empty rows (shop_id 27 & 28, TSV lines 29 & 30) stay empty without shifting later shops.
    assert!(vfs_catalog
        .shop_items(27)
        .expect("shop 27 exists")
        .is_empty());
    assert!(vfs_catalog
        .shop_items(28)
        .expect("shop 28 exists")
        .is_empty());
    let shop169 = vfs_catalog.shop_items(169).expect("shop 169 exists");
    assert_eq!(shop169[0].buy_idx, 0);
    assert_eq!(shop169[0].goods_id, 4194);
    assert!(vfs_catalog.shop_items(170).is_none());

    // Shop 52 resolves coin > 0 items (`Bạch Câu Hoàn`, cell 1113 -> goods_id 1112) with price_copper == 0.
    let shop52 = vfs_catalog.shop_items(52).expect("shop 52 exists");
    assert_eq!(shop52.len(), 3);
    assert_eq!(shop52[0].buy_idx, 0);
    assert_eq!(shop52[0].goods_id, 1112);
    assert_eq!(shop52[0].coin, 1);
    assert_eq!(shop52[0].price_copper, 0);
    assert_eq!(shop52[0].name, "Bạch Câu Hoàn");

    // Verify faction_repute column 8 preservation on goods_id 1376.
    let rep_item = vfs_catalog.goods_entry(1376).expect("goods_id 1376 exists");
    assert_eq!(rep_item.price_copper, 90_000);
    assert_eq!(rep_item.faction_repute, 150);
    assert_eq!(rep_item.coin, 0);
    assert_eq!(rep_item.name, "Hỗn Nguyên đao");
}

#[test]
fn synthetic_buysell_and_goods_enforce_cell_offset_level_skip_and_coin_price_zeroing() {
    assert_eq!(parse_buysell_cell(b"").unwrap(), -1);
    assert_eq!(parse_buysell_cell(b"  ").unwrap(), -1);
    assert_eq!(parse_buysell_cell(b"0").unwrap(), -1);
    assert_eq!(parse_buysell_cell(b"-1").unwrap(), -1);
    assert_eq!(parse_buysell_cell(b"1").unwrap(), 0);
    assert_eq!(parse_buysell_cell(b"42").unwrap(), 41);

    let mut goods_tsv = Vec::new();
    goods_tsv.extend_from_slice(
        b"Genre\tDetail\tParticular\tSeries\tLevel\tPrice\tOption\tRepute\tCoin\tLog\tName\r\n",
    );
    goods_tsv.extend_from_slice(b"0\t0\t10\t2\t99\t1500\t0\t25\t0\t0\t");
    goods_tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Hiệp Thiếu Hộ Uyển"));
    goods_tsv.extend_from_slice(b"\r\n");
    goods_tsv.extend_from_slice(b"2\t1\t270\t0\t50\t99999\t0\t0\t5\t0\t");
    goods_tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Bạch Câu Hoàn"));
    goods_tsv.extend_from_slice(b"\r\n");
    goods_tsv.extend_from_slice(b"1\t2\t3\t1\t10\t250\t0\t \t0\t0\t");
    goods_tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Thần Nông Đơn"));
    goods_tsv.extend_from_slice(b"\r\n");
    let buysell_tsv = concat!(
        "Item1\tItem2\tItem3\r\n",
        "1\t\t2\r\n",
        "\r\n",
        "3\t1\t\r\n",
    );

    let catalog = ShopCatalog::from_bytes(buysell_tsv.as_bytes(), &goods_tsv)
        .expect("parse synthetic shop catalog");
    assert_eq!(catalog.shop_count(), 3);
    assert_eq!(catalog.goods_count(), 3);

    // Shop 0 has a gap at buy_idx=1: cell[0]=1 -> goods_id 0, cell[1] empty -> omitted, cell[2]=2 -> goods_id 1.
    assert!(catalog.shop_item(0, 1).is_none());
    let shop0 = catalog.shop_items(0).unwrap();
    assert_eq!(shop0.len(), 2);
    assert_eq!(shop0[0].buy_idx, 0);
    assert_eq!(shop0[0].goods_id, 0);
    assert_eq!(shop0[0].series, 2);
    assert_eq!(shop0[0].price_copper, 1500);
    assert_eq!(shop0[0].faction_repute, 25);
    assert_eq!(shop0[0].coin, 0);
    assert_eq!(shop0[0].name, "Hiệp Thiếu Hộ Uyển");

    // Coin > 0 zeroes price_copper even when col 6 (`99999`) is non-zero.
    assert_eq!(shop0[1].buy_idx, 2);
    assert_eq!(shop0[1].goods_id, 1);
    assert_eq!(shop0[1].coin, 5);
    assert_eq!(shop0[1].price_copper, 0);
    assert_eq!(shop0[1].name, "Bạch Câu Hoàn");

    // Empty interior shop 1 does not shift shop 2.
    assert!(catalog.shop_items(1).unwrap().is_empty());
    let shop2 = catalog.shop_items(2).unwrap();
    assert_eq!(shop2.len(), 2);
    assert_eq!(shop2[0].buy_idx, 0);
    assert_eq!(shop2[0].goods_id, 2);
    assert_eq!(shop2[0].faction_repute, 0);
    assert_eq!(shop2[0].price_copper, 250);
    assert_eq!(shop2[0].name, "Thần Nông Đơn");
    assert_eq!(shop2[1].buy_idx, 1);
    assert_eq!(shop2[1].goods_id, 0);

    // Missing files return None for optional VFS load and Err for required load.
    let empty_dir = std::env::temp_dir().join(format!("jx2_shop_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    std::fs::create_dir_all(&empty_dir).unwrap();
    let empty_vfs = VirtualFileSystem::new(&empty_dir, FindFileMode::DiskFirst);
    assert!(ShopCatalog::from_vfs_optional(&empty_vfs)
        .unwrap()
        .is_none());
    assert!(matches!(
        ShopCatalog::from_vfs(&empty_vfs),
        Err(ShopCatalogError::Table { .. })
    ));
    let _ = std::fs::remove_dir_all(&empty_dir);
}
