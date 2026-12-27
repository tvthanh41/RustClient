//! Integration tests for the 6 client-active PAK NPC tables (`TASK-11-09-03`).

use std::path::Path;

use jx2_data::TabDocument;
use jx2_render::{
    CharacterBodyType, NpcResRegistry, NpcWuxingEntry, NPC_ACTION_ID_TABLE_PATH,
    NPC_BLOOD_TABLE_PATH, NPC_COMMON_ANIM_TABLE_PATH, NPC_STALL_MODEL_LEVEL_TABLE_PATH,
    NPC_TRANSFORM_ACTION_TABLE_PATH, NPC_WUXING_TABLE_PATH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path).expect("open PAK archive");
        vfs.add_package(archive);
    }
    vfs
}

#[test]
fn load_from_vfs_loads_all_six_client_active_tables_with_exact_counts_and_values() {
    let vfs = real_vfs();
    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("NpcResRegistry::load_from_vfs");

    assert_eq!(registry.blood_pop_configs.len(), 11);
    let exp = registry
        .blood_pop_config("EXP_ADD")
        .expect("EXP_ADD section");
    assert_eq!(exp.time, 27);
    assert_eq!(exp.speed, 1);
    assert_eq!(exp.dir, 1);
    assert_eq!(exp.h_offset, -50);
    assert_eq!(exp.alpha, 240);
    assert_eq!(registry.blood_pop_config_for_feedback_kind(5), Some(exp));

    assert_eq!(registry.action_id_table.len(), 208);
    assert_eq!(
        registry.canonical_action_name("空手普通站立"),
        "空手普通站立"
    );

    assert_eq!(registry.transform_actions.len(), 177);
    assert_eq!(registry.transform_action_for("战斗站立"), Some("站立01"));

    assert_eq!(registry.common_anim_ids.len(), 221);
    assert_eq!(registry.common_anim_id("空手普通站立"), Some(1));

    assert_eq!(registry.stall_models.len(), 6);
    for level in 0..=5u8 {
        assert!(registry.stall_models.contains_key(&level));
    }
    let stall = registry
        .resolve_stall_model(2, CharacterBodyType::StandardMale)
        .expect("stall level 2 StandardMale");
    assert_eq!(stall.mesh, r"\image\player\tanwei002.mesh");
    assert_eq!(stall.ani_dir, r"\image\player\MA_STD\");
    assert!(registry
        .resolve_stall_model(99, CharacterBodyType::StandardMale)
        .is_none());

    assert!(registry.npc_wuxing.len() > 300);
    assert_eq!(
        registry.npc_wuxing_for("Cọc gỗ"),
        Some(NpcWuxingEntry {
            attack_pct: [0; 5],
            defense_pct: [0; 5],
        })
    );
    assert!(registry.npc_wuxing_for("STR_G_MAN_STD").is_some());
}

#[test]
fn all_six_table_paths_open_and_match_addendum_headers() {
    use jx2_render::read_vfs_gbk;

    let vfs = real_vfs();
    for path in [
        NPC_BLOOD_TABLE_PATH,
        NPC_ACTION_ID_TABLE_PATH,
        NPC_TRANSFORM_ACTION_TABLE_PATH,
        NPC_COMMON_ANIM_TABLE_PATH,
        NPC_STALL_MODEL_LEVEL_TABLE_PATH,
        NPC_WUXING_TABLE_PATH,
    ] {
        read_vfs_gbk(&vfs, path).unwrap_or_else(|e| panic!("{path} must open from VFS: {e}"));
    }

    let action_tab = TabDocument::parse(&jx2_render::decode_gbk_text(
        &read_vfs_gbk(&vfs, NPC_ACTION_ID_TABLE_PATH).unwrap(),
    ))
    .unwrap();
    assert_eq!(action_tab.row_count(), 210);
    assert_eq!(action_tab.col_count(), 2);

    let transform_tab = TabDocument::parse(&jx2_render::decode_gbk_text(
        &read_vfs_gbk(&vfs, NPC_TRANSFORM_ACTION_TABLE_PATH).unwrap(),
    ))
    .unwrap();
    assert_eq!(transform_tab.row_count(), 178);

    let common_tab = TabDocument::parse(&jx2_render::decode_gbk_text(
        &read_vfs_gbk(&vfs, NPC_COMMON_ANIM_TABLE_PATH).unwrap(),
    ))
    .unwrap();
    assert_eq!(common_tab.row_count(), 224);

    let stall_tab = TabDocument::parse(&jx2_render::decode_gbk_text(
        &read_vfs_gbk(&vfs, NPC_STALL_MODEL_LEVEL_TABLE_PATH).unwrap(),
    ))
    .unwrap();
    assert_eq!(stall_tab.row_count(), 6);
    assert_eq!(stall_tab.col_count(), 13);
}

#[test]
fn synthetic_duplicate_rows_are_first_row_wins() {
    let mut registry = NpcResRegistry::new_empty();

    let action_tab =
        TabDocument::parse("动作\t编号\n重复动作\tFIRST_1\n重复动作\tSECOND_2\n其它动作\tOTHER\n")
            .expect("parse action_id_table fixture");
    registry.parse_action_id_table(&action_tab);
    assert_eq!(registry.action_id_table.len(), 2);
    assert_eq!(registry.canonical_action_name("重复动作"), "FIRST_1");
    assert_eq!(registry.canonical_action_name("未收录动作"), "未收录动作");

    let transform_tab =
        TabDocument::parse("主角动作名称\t怪物动作对应\n死亡\tFIRST_DIE\n死亡\tSECOND_DIE\n")
            .expect("parse transform_actions fixture");
    registry.parse_transform_actions(&transform_tab);
    assert_eq!(registry.transform_actions.len(), 1);
    assert_eq!(registry.transform_action_for("死亡"), Some("FIRST_DIE"));

    let common_tab = TabDocument::parse("Action\n重复动画\n独有动画\n重复动画\n")
        .expect("parse common_anim fixture");
    registry.parse_common_anim_ids(&common_tab);
    assert_eq!(registry.common_anim_ids.len(), 2);
    assert_eq!(registry.common_anim_id("重复动画"), Some(1));
    assert_eq!(registry.common_anim_id("独有动画"), Some(2));
}
