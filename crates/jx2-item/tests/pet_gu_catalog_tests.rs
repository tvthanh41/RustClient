use std::path::Path;

use jx2_item::{GuCatalog, GuSetting, ItemKey, PetCatalog, PetSettings};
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
fn real_pak_pet_and_gu_tables_parse_expected_values() {
    let vfs = real_client_vfs();
    let pet = PetCatalog::load_from_vfs(&vfs);
    let gu = GuCatalog::load_from_vfs(&vfs);

    let feed = pet
        .feed_effect(ItemKey {
            genre: 2,
            detail: 97,
            particular: 10,
        })
        .expect("pet feed row (2,97,10)");
    assert_eq!(feed.vitality, 1000);
    assert_eq!(feed.interactive_1, Some(0));
    assert_eq!(feed.probability_1, 90);
    assert_eq!(feed.interactive_2, Some(1));
    assert_eq!(feed.probability_2, 10);

    let interactive = pet.feed_interactive(0).expect("feed interactive row 0");
    assert_eq!(interactive.ani_speed, 100);
    assert_eq!(interactive.effect_wait_time, 0);
    assert_eq!(interactive.sound_wait_time, 0);
    assert_eq!(interactive.word_wait_time, 26);
    assert!(!interactive.word.is_empty());

    assert_eq!(pet.level_up_exp(2, 1), Some(10));
    assert_eq!(pet.level_up_exp(2, 19), Some(100));
    assert_eq!(pet.level_up_exp(2, 0), None);

    let settings = pet.settings();
    assert_eq!(settings.vitality_decrease_speed, 3240);
    assert_eq!(settings.exp_increase_speed, 18);
    assert_eq!(settings.max_distance, 1500);
    assert!(settings.train_items.contains(&ItemKey {
        genre: 2,
        detail: 97,
        particular: 12,
    }));
    assert_eq!(pet.attenuation_for_vitality(1000), Some(90));
    assert_eq!(pet.attenuation_for_vitality(5000), Some(50));

    assert_eq!(pet.book_consume_speed(1), Some(5));
    assert_eq!(pet.book_consume_speed(9), Some(1));
    assert_eq!(pet.book_consume_speed(99), None);

    assert_eq!(pet.compose_rate(2, 1), Some(8000));
    assert_eq!(pet.compose_rate(2, 2), Some(2000));
    assert_eq!(pet.compose_rate(2, 0), None);
    assert_eq!(pet.compose_rate(2, 11), None);

    assert_eq!(pet.compose_rate_level(1, 24), Some(6000));
    assert_eq!(pet.compose_rate_level(2, 1), Some(7000));
    assert_eq!(pet.compose_rate_level(1, 9999), None);

    let gu_setting = gu.setting();
    assert_eq!(gu_setting.init_life, 10000);
    assert_eq!(gu_setting.init_vitality, 10000);
    assert_eq!(gu_setting.init_produce_interval, 10);
    assert_eq!(gu_setting.vitality_reduce_interval, 20);

    assert_eq!(gu.matrix_title_for_life(10000).unwrap().min_life, 10000);
    assert_eq!(gu.matrix_title_for_life(27000).unwrap().min_life, 27000);
    assert_eq!(gu.matrix_title_for_life(9999), None);
}

#[test]
fn empty_vfs_returns_defaults_without_panicking() {
    let empty_dir = std::env::temp_dir().join(format!("jx2_pet_gu_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    std::fs::create_dir_all(&empty_dir).unwrap();
    let empty_vfs = VirtualFileSystem::new(&empty_dir, FindFileMode::DiskFirst);

    let pet = PetCatalog::load_from_vfs(&empty_vfs);
    let gu = GuCatalog::load_from_vfs(&empty_vfs);

    assert_eq!(
        pet.feed_effect(ItemKey {
            genre: 2,
            detail: 97,
            particular: 10,
        }),
        None
    );
    assert_eq!(pet.feed_interactive(0), None);
    assert_eq!(pet.level_up(2), None);
    assert_eq!(pet.level_up_exp(2, 1), None);
    assert_eq!(pet.settings(), &PetSettings::default());
    assert_eq!(pet.attenuation_for_vitality(1000), None);
    assert_eq!(pet.book_consume_speed(1), None);
    assert_eq!(pet.compose_rate(2, 1), None);
    assert_eq!(pet.compose_rate_level(1, 24), None);

    assert_eq!(gu.setting(), &GuSetting::default());
    assert_eq!(gu.matrix_title_for_life(10000), None);

    let _ = std::fs::remove_dir_all(&empty_dir);
}
