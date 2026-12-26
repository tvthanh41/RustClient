use std::path::Path;

use jx2_item::{ItemKey, LeftPearlRuleCatalog};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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
        "settings_c.pak",
        "settings.pak",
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
fn real_pak_left_pearl_six_tables_decrypt_and_parse() {
    let vfs = real_client_vfs();
    let catalog = LeftPearlRuleCatalog::load_from_vfs(&vfs);

    let suit = catalog.suit(1, 1).expect("suit(1, 1)");
    assert_eq!(suit.permutation, vec![2, 3, 7, 9, 12, 15, 16]);
    assert_eq!(suit.color_tag, "<color=Green>");
    assert_eq!(suit.attr_id_1, Some(14786));
    assert_eq!(suit.attr_lv_1, Some(1));
    assert_eq!(suit.attr_id_2, Some(14787));
    assert_eq!(suit.attr_lv_2, Some(1));

    let attr1 = catalog.attr(1).expect("attr(1)");
    assert_eq!(attr1.attribute, "state_p_attack_percent_add");
    assert_eq!(attr1.levels[0].as_ref().unwrap().value, "40");
    assert_eq!(attr1.levels[0].as_ref().unwrap().value_as_i32(), Some(40));
    assert_eq!(attr1.levels[7].as_ref().unwrap().value, "300");

    assert!(catalog
        .attr(25)
        .unwrap()
        .levels
        .iter()
        .flatten()
        .any(|l| l.value == "920|930|1000" && l.value_as_i32().is_none()));
    assert!(catalog
        .attr(100)
        .unwrap()
        .levels
        .iter()
        .flatten()
        .any(|l| l.value == "100;40" && l.value_as_i32().is_none()));

    let quench1_tier0 = catalog.quench(1).unwrap().tiers[0].expect("quench(1).tiers[0]");
    assert_eq!(quench1_tier0.money_need, 10);
    assert_eq!(
        quench1_tier0.item_need,
        Some((
            ItemKey {
                genre: 2,
                detail: 102,
                particular: 215,
            },
            20,
        ))
    );
    assert_eq!(quench1_tier0.success_rate, 2000);

    let quench30_tier7 = catalog.quench(30).unwrap().tiers[7].expect("quench(30).tiers[7]");
    assert_eq!(quench30_tier7.money_need, 300);
    assert_eq!(quench30_tier7.success_rate, 10000);

    assert_eq!(catalog.quench_max(1), Some(20));
    assert_eq!(catalog.quench_max(8), Some(30));
    assert_eq!(catalog.quench_max(99), None);

    assert_eq!(catalog.disassembly(0, 1).unwrap().item_num, 10);
    assert_eq!(catalog.disassembly(30, 8).unwrap().item_num, 250);
    assert_eq!(catalog.disassembly(99, 99), None);

    assert!(catalog.is_disassembly_whitelisted(ItemKey {
        genre: 2,
        detail: 102,
        particular: 208,
    }));
    assert!(catalog.is_disassembly_whitelisted(ItemKey {
        genre: 0,
        detail: 122,
        particular: 42,
    }));
    assert!(!catalog.is_disassembly_whitelisted(ItemKey {
        genre: 9,
        detail: 9,
        particular: 9,
    }));
}

#[test]
fn empty_vfs_returns_empty_left_pearl_catalog() {
    let empty_dir =
        std::env::temp_dir().join(format!("jx2_left_pearl_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    std::fs::create_dir_all(&empty_dir).unwrap();
    let empty_vfs = VirtualFileSystem::new(&empty_dir, FindFileMode::DiskFirst);

    let catalog = LeftPearlRuleCatalog::load_from_vfs(&empty_vfs);

    assert_eq!(catalog.suit(1, 1), None);
    assert_eq!(catalog.attr(1), None);
    assert_eq!(catalog.quench(1), None);
    assert_eq!(catalog.quench_max(1), None);
    assert_eq!(catalog.disassembly(0, 1), None);
    assert!(!catalog.is_disassembly_whitelisted(ItemKey {
        genre: 2,
        detail: 102,
        particular: 208,
    }));

    let _ = std::fs::remove_dir_all(&empty_dir);
}
