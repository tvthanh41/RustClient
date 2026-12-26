use std::path::Path;

use jx2_item::{
    is_monthly_vip_card_active, parse_buysell_cell, parse_ib_day_limit_epoch, unix_secs_to_yyyymm,
    IbShopCatalog, ItemKey, ShopCatalog, ShopCatalogError, VipCardEntry, DEFAULT_COIN_ITEM_KEY,
    IB_SHOP_DAY_LIMIT_BUFFER_SECS,
};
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

#[test]
fn ib_shop_day_limit_parser_and_boundary_purchase_gate() {
    assert_eq!(parse_ib_day_limit_epoch("1970,01,01"), Some(0));
    assert_eq!(parse_ib_day_limit_epoch("2024,02,29"), Some(1_709_164_800));
    assert_eq!(parse_ib_day_limit_epoch("2026,12,31"), Some(1_798_675_200));
    assert_eq!(parse_ib_day_limit_epoch("2025,02,29"), None);
    assert_eq!(parse_ib_day_limit_epoch("0"), None);
    assert_eq!(parse_ib_day_limit_epoch(""), None);
    assert_eq!(parse_ib_day_limit_epoch("2026,13,01"), None);
    assert_eq!(parse_ib_day_limit_epoch("2026,01,01,00"), None);

    let dl = 1_798_675_200;
    let ib_tsv = concat!(
        "Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Count\tTimeLimit\tDayLimit\tExpMulriple\tJinJuanMulriple\r\n",
        "1\t0\t1\t1\tLimited\tInfo\t6\t2\t1\t10\t1\t10\t50\t0\t2026,12,31\t0\t0\r\n",
        "1\t0\t2\t1\tPermanent\tInfo\t6\t2\t1\t11\t1\t10\t50\t0\t0\t0\t0\r\n",
    );
    let catalog = IbShopCatalog::from_bytes(ib_tsv.as_bytes(), None, None, None)
        .expect("parse synthetic ib.txt");
    let limited = &catalog.items[0];
    let permanent = &catalog.items[1];

    assert_eq!(limited.day_limit_epoch, Some(dl));
    assert!(limited.is_purchasable_at(dl - IB_SHOP_DAY_LIMIT_BUFFER_SECS - 1));
    assert!(!limited.is_purchasable_at(dl - IB_SHOP_DAY_LIMIT_BUFFER_SECS));
    assert!(!limited.is_purchasable_at(dl - IB_SHOP_DAY_LIMIT_BUFFER_SECS + 1));

    assert_eq!(permanent.day_limit_epoch, None);
    assert!(permanent.is_purchasable_at(dl));
}

#[test]
fn ib_shop_effective_expiry_and_multipliers_parse_from_tsv() {
    let ib_tsv = concat!(
        "Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Count\tTimeLimit\tDayLimit\tExpMulriple\tJinJuanMulriple\r\n",
        "1\t0\t1\t1\tPerm\tInfo\t6\t2\t1\t10\t1\t10\t50\t0\t0\t2\t3\r\n",
        "1\t0\t2\t1\tRelOnly\tInfo\t6\t2\t1\t11\t1\t10\t50\t7\t0\t2\t3\r\n",
        "1\t0\t3\t1\tDayOnly\tInfo\t6\t2\t1\t12\t1\t10\t50\t0\t2026,12,31\t2\t3\r\n",
        "1\t0\t4\t1\tBoth\tInfo\t6\t2\t1\t13\t1\t10\t50\t7\t2026,12,31\t2\t3\r\n",
    );
    let catalog = IbShopCatalog::from_bytes(ib_tsv.as_bytes(), None, None, None)
        .expect("parse synthetic ib.txt");
    assert_eq!(catalog.items.len(), 4);

    let dl = 1_798_675_200;
    let now_early = dl - 10 * 86_400; // rel (dl - 3d) < dl
    let now_late = dl - 2 * 86_400; // dl < rel (dl + 5d)

    for item in &catalog.items {
        assert_eq!(item.exp_multiple, 2);
        assert_eq!(item.jinjuan_multiple, 3);
    }

    assert_eq!(catalog.items[0].effective_expiry_epoch(now_early), None);
    assert_eq!(
        catalog.items[1].effective_expiry_epoch(now_early),
        Some(now_early + 7 * 86_400)
    );
    assert_eq!(catalog.items[2].effective_expiry_epoch(now_early), Some(dl));
    assert_eq!(
        catalog.items[3].effective_expiry_epoch(now_early),
        Some(now_early + 7 * 86_400)
    );
    assert_eq!(catalog.items[3].effective_expiry_epoch(now_late), Some(dl));
}

#[test]
fn real_ib_shop_catalog_loads_159_rows_with_want_type_10() {
    let vfs = real_client_vfs();
    let catalog = IbShopCatalog::from_vfs(&vfs).expect("load real ib.txt from VFS");
    assert_eq!(catalog.items.len(), 159);
    assert_eq!(catalog.coin_key, DEFAULT_COIN_ITEM_KEY);
    assert!(
        catalog.items.iter().all(|item| item.want_type == 10),
        "expected every shipped ib.txt row to have want_type == 10"
    );
}

#[test]
fn vip_card_active_evaluation_enforces_id_switch_and_duration_boundaries() {
    let make_card = |id, enabled, duration_days| VipCardEntry {
        id,
        enabled,
        name: format!("Card {id}"),
        item_key: ItemKey {
            genre: 2,
            detail: 1,
            particular: id as u16,
        },
        start_time: String::new(),
        end_time: String::new(),
        duration_days,
    };
    let catalog = IbShopCatalog {
        vip_cards: vec![
            make_card(1, true, 30),
            make_card(2, false, 30),
            make_card(3, true, 0),
        ],
        ..IbShopCatalog::default()
    };

    let act: i64 = 1_700_000_000;
    assert_eq!(catalog.active_vip_card(1, act, act).map(|c| c.id), Some(1));
    assert!(catalog.has_active_vip_card(1, act, act + 30 * 86_400 - 1));
    assert!(!catalog.has_active_vip_card(1, act, act + 30 * 86_400));
    assert!(!catalog.has_active_vip_card(1, act, act - 1));
    assert!(!catalog.has_active_vip_card(1, 0, act));
    assert!(!catalog.has_active_vip_card(1, -1, act));
    assert!(catalog.active_vip_card(0, act, act).is_none());
    assert!(catalog.active_vip_card(99, act, act).is_none());
    assert!(catalog.active_vip_card(2, act, act).is_none());
    assert!(catalog.active_vip_card(3, act, act).is_none());

    assert_eq!(unix_secs_to_yyyymm(0), Some(197001));
    assert_eq!(unix_secs_to_yyyymm(1_709_164_800), Some(202402));
    assert_eq!(unix_secs_to_yyyymm(1_798_675_200), Some(202612));
    assert_eq!(unix_secs_to_yyyymm(-1), None);
    assert!(is_monthly_vip_card_active(202612, 1_798_675_200));
    assert!(!is_monthly_vip_card_active(202611, 1_798_675_200));
}

#[test]
fn real_vip_card_table_evaluates_all_12_zodiac_cards() {
    let catalog = IbShopCatalog::from_vfs(&real_client_vfs()).expect("load real vip_card.txt");
    assert_eq!(catalog.vip_cards.len(), 12);
    let card = catalog.vip_card(1).expect("card ID 1 exists");
    assert_eq!(card.duration_days, 30);
    let act: i64 = 1_700_000_000;
    assert!(catalog.has_active_vip_card(1, act, act + 100));
    assert!(!catalog.has_active_vip_card(1, act, act + 30 * 86_400));
}
