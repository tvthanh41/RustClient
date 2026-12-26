use std::path::Path;

use jx2_item::{ItemKey, ProgressionCatalog};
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
fn real_pak_progression_catalog_loads_all_22_tables() {
    let vfs = real_client_vfs();
    let catalog = ProgressionCatalog::load_from_vfs(&vfs);

    assert_eq!(catalog.faction_bounce(99).unwrap().bonuses.len(), 165);

    let life1 = catalog.life_level_inc(1).expect("life_level_inc(1)");
    assert_eq!(life1.none_life, 50);
    assert_eq!(life1.scholar_life, 100);
    assert_eq!(life1.hero_life, 75);
    assert_eq!(life1.hermit_mana, 16);

    assert_eq!(catalog.muti_exp_info(50).unwrap().exp, 86_726);
    assert_eq!(catalog.muti_exp_info(99).unwrap().exp, 514_304);

    assert!(!catalog.reputation(0).unwrap().title.is_empty());
    assert!(!catalog.reputation(15).unwrap().title.is_empty());
    assert_eq!(catalog.reputation(16), None);

    assert!(catalog.route_uniform(0).is_some());
    assert!(catalog.route_uniform(10).is_some());
    assert_eq!(catalog.route_uniform(11), None);

    let rep1 = catalog
        .reputation_level_limit(1)
        .expect("reputation_level_limit(1)");
    assert_eq!(rep1.max_reputation, Some(500));
    assert_eq!(rep1.max_faction_reputation, Some(20_000));
    assert_eq!(rep1.daily_faction_normal, 500);
    assert_eq!(rep1.daily_faction_high, 1000);

    let rep76 = catalog
        .reputation_level_limit(76)
        .expect("reputation_level_limit(76)");
    assert!(rep76.max_reputation.is_some());
    assert_eq!(rep76.max_faction_reputation, None);

    let rep99 = catalog
        .reputation_level_limit(99)
        .expect("reputation_level_limit(99)");
    assert_eq!(rep99.max_reputation, None);
    assert_eq!(rep99.max_faction_reputation, None);

    let xvx0 = catalog.xvx_rank(0).expect("xvx_rank(0)");
    assert_eq!(xvx0.record, "XVX_RANK_LOCAL");
    assert_eq!(xvx0.max_rank_count, 30);
    assert_eq!(xvx0.update_interval, 300);
    assert!(!xvx0.is_global_rank);

    let xvx1 = catalog.xvx_rank(1).expect("xvx_rank(1)");
    assert_eq!(xvx1.record, "XVX_RANK_GLOBAL");
    assert_eq!(xvx1.max_rank_count, 100);
    assert_eq!(xvx1.update_interval, 900);
    assert!(xvx1.is_global_rank);

    assert_eq!(catalog.pet_book_consume_speed(1), Some(5));
    assert_eq!(catalog.gu_setting().init_life, 10_000);
    assert_eq!(catalog.left_pearl_quench_max(8), Some(30));
}

#[test]
fn empty_vfs_progression_catalog_returns_none_without_panicking() {
    let empty_dir =
        std::env::temp_dir().join(format!("jx2_progression_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    std::fs::create_dir_all(&empty_dir).unwrap();
    let empty_vfs = VirtualFileSystem::new(&empty_dir, FindFileMode::DiskFirst);

    let catalog = ProgressionCatalog::load_from_vfs(&empty_vfs);
    let key = ItemKey {
        genre: 2,
        detail: 102,
        particular: 208,
    };

    assert_eq!(catalog.pet_feed_effect(key), None);
    assert_eq!(catalog.pet_feed_interactive(0), None);
    assert_eq!(catalog.pet_level_up(1), None);
    assert_eq!(catalog.pet_level_up_exp(1, 1), None);
    assert_eq!(catalog.pet_attenuation_for_vitality(50), None);
    assert_eq!(catalog.pet_book_consume_speed(1), None);
    assert_eq!(catalog.pet_compose_rate(1, 1), None);
    assert_eq!(catalog.pet_compose_rate_level(1, 1), None);
    assert_eq!(catalog.gu_matrix_title_for_life(0), None);
    assert_eq!(catalog.left_pearl_suit(1, 1), None);
    assert_eq!(catalog.left_pearl_attr(1), None);
    assert_eq!(catalog.left_pearl_quench(1), None);
    assert_eq!(catalog.left_pearl_quench_max(1), None);
    assert_eq!(catalog.left_pearl_disassembly(0, 1), None);
    assert!(!catalog.left_pearl_disassembly_whitelisted(key));
    assert_eq!(catalog.faction_bounce(1), None);
    assert_eq!(catalog.life_level_inc(1), None);
    assert_eq!(catalog.muti_exp_info(1), None);
    assert_eq!(catalog.reputation(0), None);
    assert_eq!(catalog.reputation_level_limit(1), None);
    assert_eq!(catalog.route_uniform(0), None);
    assert_eq!(catalog.xvx_rank(0), None);

    let _ = std::fs::remove_dir_all(&empty_dir);
}
