use std::path::Path;

use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcTemplateTable, WorldState};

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
fn world_state_load_progression_tables_populates_catalog_and_helpers() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let vfs = real_client_vfs();

    assert_eq!(world.reputation_title(0), None);

    world.load_progression_tables(&vfs);

    let title0 = world
        .reputation_title(0)
        .expect("reputation_title(0) should be Some");
    assert!(!title0.is_empty());
    assert_eq!(world.reputation_title(16), None);
    assert_eq!(world.life_level_inc(1).unwrap().scholar_life, 100);
    assert_eq!(world.muti_exp_for_level(50), Some(86_726));
    assert_eq!(
        world.progression_tables().pet_book_consume_speed(1),
        Some(5)
    );
    assert_eq!(world.progression_tables().gu_setting().init_life, 10_000);
    assert_eq!(
        world.progression_tables().left_pearl_quench_max(8),
        Some(30)
    );
    assert_eq!(
        world.progression_tables().xvx_rank(1).unwrap().record,
        "XVX_RANK_GLOBAL"
    );
}

#[test]
fn world_state_from_vfs_wires_progression_tables() {
    let vfs = real_client_vfs();
    let world = WorldState::from_vfs(&vfs).expect("WorldState::from_vfs");

    assert_eq!(world.muti_exp_for_level(99), Some(514_304));
    assert_eq!(
        world
            .progression_tables()
            .left_pearl_disassembly(30, 8)
            .unwrap()
            .item_num,
        250
    );
}
