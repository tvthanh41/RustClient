//! Integration and unit tests for NPC & Character Resource Registry (`NpcResRegistry`).

use std::path::Path;

use jx2_render::{
    build_preview_ortho_view_proj, build_preview_view_proj, build_preview_world_transform,
    CharacterBodyType, CharacterTypeEntry, LogicalAction, NormalNpcEntry, NormalNpcMountEntry,
    NpcResRegistry, PartMeshRef, PlayerEquipmentIds, PlayerEquipmentQuery, PlayerPartKind,
    WeaponEntry,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

// ---------------------------------------------------------------------------
// Unit tests / Synthetic tests (Run in any environment without real files)
// ---------------------------------------------------------------------------

#[test]
fn test_synthetic_normal_npc_resolution() {
    let mut registry = NpcResRegistry::new_empty();

    registry.character_types.insert(
        "木人桩".to_string(),
        CharacterTypeEntry {
            display_type: "木人桩".to_string(),
            is_player: false,
            base_dir: r"\image\enemy\001".to_string(),
            shadow_size: 2,
            height: 130.0,
            scale: 50.0,
            head_table: String::new(),
            body_table: String::new(),
            leg_table: String::new(),
            mount_table: String::new(),
            body_action_dir: String::new(),
            mount_action_dir: String::new(),
        },
    );

    registry.normal_npcs.insert(
        "木人桩".to_string(),
        NormalNpcEntry {
            display_type: "木人桩".to_string(),
            mesh: "001.mesh".to_string(),
            mtl: "001a.Mtl".to_string(),
            ani: "001a.Ani".to_string(),
            slot1: String::new(),
            weapon1: String::new(),
            slot2: String::new(),
            weapon2: String::new(),
            mount: None,
        },
    );

    registry
        .basic_actions
        .insert("普通站立".to_string(), "站立01".to_string());
    registry
        .basic_actions
        .insert("行走".to_string(), "行走01".to_string());

    registry
        .normal_npc_speeds
        .insert(("木人桩".to_string(), "普通站立".to_string()), 100);

    let res = registry
        .resolve_normal_npc("木人桩", LogicalAction::NormalStand)
        .expect("Resolve 木人桩 must succeed");

    assert_eq!(res.mesh_path, r"\image\enemy\001\001.mesh");
    assert_eq!(res.mtl_path, r"\image\enemy\001\001a.Mtl");
    assert_eq!(res.ani_path, r"\image\enemy\001\001a.Ani");
    assert_eq!(res.clip_name, "站立01");
    assert_eq!(res.scale, 50.0);
    assert_eq!(res.height, 130.0);
    assert_eq!(res.speed_percent, 100);

    // Non-existent NPC
    assert!(registry
        .resolve_normal_npc("UnknownNPC", LogicalAction::NormalStand)
        .is_err());
}

#[test]
fn test_synthetic_player_paperdoll_resolution() {
    let mut registry = NpcResRegistry::new_empty();

    registry.character_types.insert(
        "标准男主角".to_string(),
        CharacterTypeEntry {
            display_type: "标准男主角".to_string(),
            is_player: true,
            base_dir: r"\image\player".to_string(),
            shadow_size: 2,
            height: 130.0,
            scale: 60.0,
            head_table: "标准男主角头部.txt".to_string(),
            body_table: "标准男主角躯体.txt".to_string(),
            leg_table: "标准男主角下身.txt".to_string(),
            mount_table: "标准男主角坐骑.txt".to_string(),
            body_action_dir: r"\MA_STD".to_string(),
            mount_action_dir: r"\RD_HORSE".to_string(),
        },
    );

    // Parts
    registry.equipment_parts.insert(
        ("标准男主角头部.txt".into(), "标准男头000".into()),
        ("m2_hd_mod001.mesh".into(), "m2_hd_mod001a.mtl".into()),
    );
    registry.equipment_parts.insert(
        ("标准男主角躯体.txt".into(), "标准男躯干000".into()),
        ("m2_bd_mod001.mesh".into(), "m2_bd_mod001a.mtl".into()),
    );
    registry.equipment_parts.insert(
        ("标准男主角下身.txt".into(), "标准男下身000".into()),
        ("m2_le_mod001.mesh".into(), "m2_le_mod001a.mtl".into()),
    );
    registry.equipment_parts.insert(
        ("标准男主角坐骑.txt".into(), "汗血宝马".into()),
        ("horse01.mesh".into(), "horse01.mtl".into()),
    );

    // Weapons
    registry.weapons.insert(
        "单刀1c".to_string(),
        WeaponEntry {
            weapon_name: "单刀1c".to_string(),
            left_mesh: None,
            left_mtl: None,
            left_ani: None,
            right_mesh: Some(r"\image\item\weapon\wea_bla_003.mesh".to_string()),
            right_mtl: Some(r"\image\item\weapon\wea_bla_003.mtl".to_string()),
            right_ani: None,
        },
    );

    // Unmounted actions
    registry.unmounted_actions.insert(
        ("单刀1c".into(), "普通站立".into()),
        "单手类普通站立".into(),
    );
    registry
        .unmounted_actions
        .insert(("空手".into(), "普通站立".into()), "空手普通站立".into());

    // Mounted actions
    registry.mounted_actions.insert(
        ("单刀1c".into(), "普通站立".into()),
        "单手类骑马站立".into(),
    );

    // Case 1: Unmounted with single blade
    let equip1 = PlayerEquipmentQuery {
        head: Some("标准男头000"),
        body: Some("标准男躯干000"),
        leg: Some("标准男下身000"),
        mount: None,
        weapon: Some("单刀1c"),
    };
    let res = registry
        .resolve_player_paperdoll(
            CharacterBodyType::StandardMale,
            &equip1,
            LogicalAction::NormalStand,
        )
        .expect("Resolve unmounted player must succeed");

    assert_eq!(
        res.head,
        Some(PartMeshRef {
            mesh_path: r"\image\player\m2_hd_mod001.mesh".into(),
            mtl_path: r"\image\player\m2_hd_mod001a.mtl".into(),
        })
    );
    assert_eq!(
        res.body,
        Some(PartMeshRef {
            mesh_path: r"\image\player\m2_bd_mod001.mesh".into(),
            mtl_path: r"\image\player\m2_bd_mod001a.mtl".into(),
        })
    );
    assert_eq!(
        res.leg,
        Some(PartMeshRef {
            mesh_path: r"\image\player\m2_le_mod001.mesh".into(),
            mtl_path: r"\image\player\m2_le_mod001a.mtl".into(),
        })
    );
    assert_eq!(res.mount, None);
    assert_eq!(res.left_weapon, None);
    assert_eq!(
        res.right_weapon,
        Some(PartMeshRef {
            mesh_path: r"\image\item\weapon\wea_bla_003.mesh".into(),
            mtl_path: r"\image\item\weapon\wea_bla_003.mtl".into(),
        })
    );
    assert_eq!(
        res.body_ani_path,
        r"\image\player\MA_STD\单手类普通站立.ani"
    );
    assert_eq!(res.mount_ani_path, None);

    // Case 2: Unarmed (空手)
    let equip_unarmed = PlayerEquipmentQuery {
        head: Some("标准男头000"),
        body: Some("标准男躯干000"),
        leg: None,
        mount: None,
        weapon: Some("空手"),
    };
    let res_unarmed = registry
        .resolve_player_paperdoll(
            CharacterBodyType::StandardMale,
            &equip_unarmed,
            LogicalAction::NormalStand,
        )
        .expect("Resolve unarmed player must succeed");

    assert_eq!(res_unarmed.right_weapon, None);
    assert_eq!(res_unarmed.left_weapon, None);
    assert_eq!(
        res_unarmed.body_ani_path,
        r"\image\player\MA_STD\空手普通站立.ani"
    );

    // Case 3: Mounted with single blade
    let equip_mounted = PlayerEquipmentQuery {
        head: Some("标准男头000"),
        body: Some("标准男躯干000"),
        leg: Some("标准男下身000"),
        mount: Some("汗血宝马"),
        weapon: Some("单刀1c"),
    };
    let res_mounted = registry
        .resolve_player_paperdoll(
            CharacterBodyType::StandardMale,
            &equip_mounted,
            LogicalAction::NormalStand,
        )
        .expect("Resolve mounted player must succeed");

    assert!(res_mounted.mount.is_some());
    assert_eq!(
        res_mounted.body_ani_path,
        r"\image\player\MA_STD\单手类骑马站立.ani"
    );
    assert_eq!(
        res_mounted.mount_ani_path,
        Some(r"\image\player\RD_HORSE\单手类骑马站立.ani".into())
    );
}

// ---------------------------------------------------------------------------
// Real Archive Tests (Run against D:\Games\Volam\Client-2021-Offline-Original)
// ---------------------------------------------------------------------------

#[test]
fn test_real_client_npcres_registry_load_and_lookup() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    // Initialize VFS with settings.pak, settings_c.pak, image.pak
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);

    let pak_files = ["settings_c.pak", "settings.pak", "image.pak"];
    for pak_name in pak_files {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    // AC-1: Load NpcResRegistry from real VFS
    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");

    assert!(!registry.character_types.is_empty());
    assert!(!registry.normal_npcs.is_empty());
    assert!(!registry.basic_actions.is_empty());
    assert!(!registry.weapons.is_empty());
    assert!(!registry.unmounted_actions.is_empty());
    assert!(!registry.mounted_actions.is_empty());

    // AC-2: Resolve normal NPC "木人桩" and "大黄蜂"
    let dummy = registry
        .resolve_normal_npc("木人桩", LogicalAction::NormalStand)
        .expect("Resolve 木人桩");
    assert_eq!(dummy.mesh_path, r"\image\enemy\001\001.mesh");
    assert_eq!(dummy.mtl_path, r"\image\enemy\001\001a.Mtl");
    assert_eq!(dummy.ani_path, r"\image\enemy\001\001a.Ani");
    assert_eq!(dummy.clip_name, "站立01");

    // Verify all 3 files exist in image.pak via GBK hash
    let dummy_mesh_hash = jx2_render::hash_gbk_path(&dummy.mesh_path);
    let dummy_mtl_hash = jx2_render::hash_gbk_path(&dummy.mtl_path);
    let dummy_ani_hash = jx2_render::hash_gbk_path(&dummy.ani_path);
    assert!(
        vfs.contains_hash(dummy_mesh_hash),
        "Mesh {} must exist in VFS",
        dummy.mesh_path
    );
    assert!(
        vfs.contains_hash(dummy_mtl_hash),
        "Mtl {} must exist in VFS",
        dummy.mtl_path
    );
    assert!(
        vfs.contains_hash(dummy_ani_hash),
        "Ani {} must exist in VFS",
        dummy.ani_path
    );

    let bee = registry
        .resolve_normal_npc("大黄蜂", LogicalAction::NormalStand)
        .expect("Resolve 大黄蜂");
    assert_eq!(bee.mesh_path, r"\image\enemy\002\002.mesh");
    assert_eq!(bee.mtl_path, r"\image\enemy\002\002a.Mtl");
    assert_eq!(bee.ani_path, r"\image\enemy\002\002a.Ani");

    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&bee.mesh_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&bee.mtl_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&bee.ani_path)));

    // AC-3: Resolve player "标准男主角" with default equipment
    let default_player = registry
        .resolve_default_player_paperdoll(
            &vfs,
            CharacterBodyType::StandardMale,
            false,
            None,
            LogicalAction::NormalStand,
        )
        .expect("Resolve default player");

    let def_body = default_player.body.as_ref().expect("Default body");
    assert!(def_body.mesh_path.contains("m2_bd_mod"));
    assert!(default_player.right_weapon.is_none());

    let equip_blade = PlayerEquipmentQuery {
        head: Some("标准男头部001"),
        body: Some("标准男躯干000"),
        leg: Some("标准男下身000"),
        mount: None,
        weapon: Some("单刀1c"),
    };
    let player = registry
        .resolve_player_paperdoll(
            CharacterBodyType::StandardMale,
            &equip_blade,
            LogicalAction::NormalStand,
        )
        .expect("Resolve 标准男主角");

    let head = player.head.expect("Head mesh");
    assert_eq!(head.mesh_path, r"\image\player\m2_hd_mod001.mesh");
    assert_eq!(head.mtl_path, r"\image\player\m2_hd_mod001a.mtl");
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&head.mesh_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&head.mtl_path)));

    let head_row0 = registry
        .resolve_player_part_by_row(0, PlayerPartKind::Head, 0)
        .expect("Row 0 head mesh");
    assert_eq!(head_row0.mesh_path, r"\image\player\m2_hd_mod001.mesh");
    assert_eq!(head_row0.mtl_path, r"\image\player\m2_hd_mod001a.mtl");
    assert_eq!(
        registry.resolve_player_part_by_row(0, PlayerPartKind::Head, 0xFFFF),
        None
    );

    let body = player.body.expect("Body mesh");
    assert_eq!(body.mesh_path, r"\image\player\m2_bd_mod001.mesh");
    assert_eq!(body.mtl_path, r"\image\player\m2_bd_mod001a.mtl");
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&body.mesh_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&body.mtl_path)));

    let mtl_raw = vfs
        .read_file_by_hash(jx2_render::hash_gbk_path(&body.mtl_path))
        .unwrap();
    let mtl_file = jx2_render::MaterialFile::parse(&mtl_raw).unwrap();
    for (si, subset) in mtl_file.subsets.iter().enumerate() {
        for (ti, stage) in subset.stages.iter().enumerate() {
            println!(
                "Subset {} stage {}: filename='{}', raw_path='{}'",
                si, ti, stage.texture_filename, stage.raw_texture_path
            );
            let candidates = jx2_render::candidate_texture_virtual_paths(&body.mtl_path, stage);
            for c in &candidates {
                let h = jx2_render::hash_gbk_path(c);
                println!("  Candidate: '{}' -> in VFS: {}", c, vfs.contains_hash(h));
            }
        }
    }

    let leg = player.leg.expect("Leg mesh");
    assert_eq!(leg.mesh_path, r"\image\player\m2_le_mod001.mesh");
    assert_eq!(leg.mtl_path, r"\image\player\m2_le_mod001a.mtl");
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&leg.mesh_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&leg.mtl_path)));

    let weapon = player.right_weapon.expect("Right weapon");
    assert_eq!(weapon.mesh_path, r"\image\item\weapon\wea_bla_003.mesh");
    assert_eq!(weapon.mtl_path, r"\image\item\weapon\wea_bla_003.mtl");
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&weapon.mesh_path)));
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&weapon.mtl_path)));

    assert_eq!(
        player.body_ani_path,
        r"\image\player\MA_STD\单手类普通站立.ani"
    );
    assert!(
        vfs.contains_hash(jx2_render::hash_gbk_path(&player.body_ani_path)),
        "Player ani {} must exist in VFS",
        player.body_ani_path
    );

    // Unarmed test: 空手
    let equip_unarmed = PlayerEquipmentQuery {
        head: Some("标准男头部001"),
        body: Some("标准男躯干000"),
        leg: Some("标准男下身000"),
        mount: None,
        weapon: Some("空手"),
    };
    let unarmed = registry
        .resolve_player_paperdoll(
            CharacterBodyType::StandardMale,
            &equip_unarmed,
            LogicalAction::NormalStand,
        )
        .expect("Resolve unarmed player");

    assert_eq!(unarmed.right_weapon, None);
    assert_eq!(unarmed.left_weapon, None);
    assert_eq!(
        unarmed.body_ani_path,
        r"\image\player\MA_STD\空手普通站立.ani"
    );
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&unarmed.body_ani_path)));

    // Attack1 & Attack2 resolution tests with blade (单刀1c)
    let atk1_res = registry
        .resolve_default_player_paperdoll(
            &vfs,
            CharacterBodyType::StandardMale,
            false,
            Some("单刀1c"),
            LogicalAction::Attack1,
        )
        .expect("Resolve Attack1 player");
    assert_eq!(
        atk1_res.body_ani_path,
        r"\image\player\MA_STD\单手类剑攻击00.ani"
    );
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&atk1_res.body_ani_path)));

    let atk2_res = registry
        .resolve_default_player_paperdoll(
            &vfs,
            CharacterBodyType::StandardMale,
            false,
            Some("单刀1c"),
            LogicalAction::Attack2,
        )
        .expect("Resolve Attack2 player");
    assert_eq!(
        atk2_res.body_ani_path,
        r"\image\player\MA_STD\单手类剑攻击01.ani"
    );
    assert!(vfs.contains_hash(jx2_render::hash_gbk_path(&atk2_res.body_ani_path)));

    // Duplicate-row first-match resolution ("山贼头目" row 357 vs duplicate row 1297).
    let bandit_boss = registry
        .resolve_normal_npc("山贼头目", LogicalAction::Attack1)
        .expect("Resolve 山贼头目 Attack1");
    assert_eq!(bandit_boss.mesh_path, r"\image\enemy\086\086.mesh");
    assert_eq!(bandit_boss.mtl_path, r"\image\enemy\086\086b.Mtl");
    assert_eq!(bandit_boss.ani_path, r"\image\enemy\086\086b.Ani");
    assert_eq!(bandit_boss.clip_name, "攻击00");
    assert_eq!(bandit_boss.speed_percent, 150);
}

#[test]
fn test_duplicate_rows_preserve_first_row_across_npcres_tables() {
    let mut registry = NpcResRegistry::new_empty();

    let char_types_tab = jx2_data::TabDocument::parse(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n\
         山贼头目\t普通Npc\t\\image\\enemy\\086\t2\t200\t100\t\t\t\t\t\t\n\
         山贼头目\t普通Npc\t\\image\\enemy\\999\t3\t120\t55\t\t\t\t\t\t\n",
    )
    .expect("parse character_types");
    registry.parse_character_types(&char_types_tab);
    let char_entry = registry
        .character_types
        .get("山贼头目")
        .expect("山贼头目 character type");
    assert_eq!(char_entry.base_dir, r"\image\enemy\086");
    assert_eq!(char_entry.scale, 100.0);
    assert_eq!(char_entry.height, 200.0);

    let normal_npcs_tab = jx2_data::TabDocument::parse(
        "Npc显示类型\t模型\t贴图\t动画\t插槽1\t武器名称1\t插槽2\t武器名称2\n\
         山贼头目\t086.mesh\t086b.Mtl\t086b.Ani\t\t\t\t\n\
         山贼头目\t999.mesh\t999a.Mtl\t999a.Ani\t\t\t\t\n",
    )
    .expect("parse normal_npcs");
    registry.parse_normal_npcs(&normal_npcs_tab);
    let npc_entry = registry
        .normal_npcs
        .get("山贼头目")
        .expect("山贼头目 normal npc");
    assert_eq!(npc_entry.mesh, "086.mesh");
    assert_eq!(npc_entry.mtl, "086b.Mtl");
    assert_eq!(npc_entry.ani, "086b.Ani");

    // Row 1 leaves 攻击2 empty while duplicate row 2 fills 攻击2 = 175 and overwrites 攻击1 = 100;
    // whole-row skipping must keep 攻击1 = 150 and leave 攻击2 unpopulated.
    let speeds_tab = jx2_data::TabDocument::parse(
        "NPC显示类型\t普通站立\t攻击1\t攻击2\n\
         山贼头目\t100\t150\t\n\
         山贼头目\t100\t100\t175\n",
    )
    .expect("parse normal_npc_speeds");
    registry.parse_normal_npc_speeds(&speeds_tab);
    assert_eq!(
        registry
            .normal_npc_speeds
            .get(&("山贼头目".to_string(), "攻击1".to_string()))
            .copied(),
        Some(150)
    );
    assert_eq!(
        registry
            .normal_npc_speeds
            .get(&("山贼头目".to_string(), "攻击2".to_string()))
            .copied(),
        None
    );

    let part_tab = jx2_data::TabDocument::parse(
        "装备显示类型\t模型\t贴图\n\
         标准男头001\tm2_hd_mod001.mesh\tm2_hd_mod001a.mtl\n\
         标准男头001\tm2_hd_dup999.mesh\tm2_hd_dup999a.mtl\n",
    )
    .expect("parse part_table");
    registry.parse_part_table("标准男主角头部.txt", &part_tab);
    assert_eq!(
        registry
            .equipment_parts
            .get(&("标准男主角头部.txt".to_string(), "标准男头001".to_string())),
        Some(&(
            "m2_hd_mod001.mesh".to_string(),
            "m2_hd_mod001a.mtl".to_string()
        ))
    );
}

#[test]
fn test_resolve_player_part_by_row() {
    let mut registry = NpcResRegistry::new_empty();

    let head_tab = jx2_data::TabDocument::parse(
        "装备显示类型\t模型\t贴图\n\
         标准男头部000\tm2_hd_mod001.mesh\tm2_hd_mod001a.mtl\n\
         标准男头部001\tm2_hd_mod002.mesh\tm2_hd_mod002a.mtl\n",
    )
    .expect("parse head table");
    registry.parse_part_table("标准男主角头部.txt", &head_tab);

    let body_tab = jx2_data::TabDocument::parse(
        "装备显示类型\t模型\t贴图\n\
         性感女躯干000\tf1_bd_mod001.mesh\tf1_bd_mod001a.mtl\n",
    )
    .expect("parse body table");
    registry.parse_part_table("性感女主角躯体.txt", &body_tab);

    let leg_tab = jx2_data::TabDocument::parse(
        "装备显示类型\t模型\t贴图\n\
         娇小女下身000\tf2_le_mod001.mesh\tf2_le_mod001a.mtl\n",
    )
    .expect("parse leg table");
    registry.parse_part_table("娇小女主角下身.txt", &leg_tab);

    assert_eq!(
        registry.resolve_player_part_by_row(0, PlayerPartKind::Head, 0),
        Some(PartMeshRef {
            mesh_path: r"\image\player\m2_hd_mod001.mesh".into(),
            mtl_path: r"\image\player\m2_hd_mod001a.mtl".into(),
        })
    );
    assert_eq!(
        registry.resolve_player_part_by_row(0, PlayerPartKind::Head, 1),
        Some(PartMeshRef {
            mesh_path: r"\image\player\m2_hd_mod002.mesh".into(),
            mtl_path: r"\image\player\m2_hd_mod002a.mtl".into(),
        })
    );
    assert_eq!(
        registry.resolve_player_part_by_row(2, PlayerPartKind::Body, 0),
        Some(PartMeshRef {
            mesh_path: r"\image\player\f1_bd_mod001.mesh".into(),
            mtl_path: r"\image\player\f1_bd_mod001a.mtl".into(),
        })
    );
    assert_eq!(
        registry.resolve_player_part_by_row(3, PlayerPartKind::Leg, 0),
        Some(PartMeshRef {
            mesh_path: r"\image\player\f2_le_mod001.mesh".into(),
            mtl_path: r"\image\player\f2_le_mod001a.mtl".into(),
        })
    );

    // 0xFFFF sentinel, out-of-bounds row, and invalid body_type all resolve to None.
    assert_eq!(
        registry.resolve_player_part_by_row(0, PlayerPartKind::Head, 0xFFFF),
        None
    );
    assert_eq!(
        registry.resolve_player_part_by_row(0, PlayerPartKind::Head, 99),
        None
    );
    assert_eq!(
        registry.resolve_player_part_by_row(4, PlayerPartKind::Head, 0),
        None
    );
}

#[test]
fn test_preview_camera_and_world_transform_wgsl_column_major() {
    fn mul_mat4_vec4_col_major(m: &[[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * v[3],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * v[3],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * v[3],
            m[0][3] * v[0] + m[1][3] * v[1] + m[2][3] * v[2] + m[3][3] * v[3],
        ]
    }

    let vp = build_preview_view_proj(
        [0.0, 200.0, -400.0],
        [0.0, 130.0, 0.0],
        1.0,
        45f32.to_radians(),
        10.0,
        5000.0,
    );

    let clip = mul_mat4_vec4_col_major(&vp, [0.0, 130.0, 0.0, 1.0]);
    assert!(clip[3] > 0.0, "clip.w must be positive, got {}", clip[3]);
    let ndc_x = clip[0] / clip[3];
    let ndc_y = clip[1] / clip[3];
    let ndc_z = clip[2] / clip[3];
    assert!(ndc_x.abs() < 1e-5, "expected ndc_x ~= 0.0, got {ndc_x}");
    assert!(ndc_y.abs() < 1e-5, "expected ndc_y ~= 0.0, got {ndc_y}");
    assert!(
        (0.0..1.0).contains(&ndc_z),
        "expected ndc_z in [0, 1), got {ndc_z}"
    );

    // Point to the right (+X) and above (+Y) target should project to positive NDC X and Y.
    let clip_right_up = mul_mat4_vec4_col_major(&vp, [20.0, 150.0, 0.0, 1.0]);
    assert!(clip_right_up[0] / clip_right_up[3] > 0.0);
    assert!(clip_right_up[1] / clip_right_up[3] > 0.0);

    // World transform: yaw = PI flips X and Z, applies uniform scale and Y translation.
    let world = build_preview_world_transform(std::f32::consts::PI, 1.9, 12.5);
    let transformed = mul_mat4_vec4_col_major(&world, [1.0, 10.0, 2.0, 1.0]);
    assert!((transformed[0] - (-1.9)).abs() < 1e-4);
    assert!((transformed[1] - (19.0 + 12.5)).abs() < 1e-4);
    assert!((transformed[2] - (-3.8)).abs() < 1e-4);
    assert!((transformed[3] - 1.0).abs() < 1e-5);
}

#[test]
fn test_preview_ortho_view_proj_man_strong_bounds() {
    fn mul_mat4_vec4_col_major(m: &[[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * v[3],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * v[3],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * v[3],
            m[0][3] * v[0] + m[1][3] * v[1] + m[2][3] * v[2] + m[3][3] * v[3],
        ]
    }

    let ortho_height = 250.0;
    let aspect = 158.0 / 280.0;
    let vp = build_preview_ortho_view_proj(
        [0.0, 170.0, -400.0],
        [0.0, 100.0, 0.0],
        ortho_height * aspect,
        ortho_height,
        10.0,
        5000.0,
    );

    let target_clip = mul_mat4_vec4_col_major(&vp, [0.0, 100.0, 0.0, 1.0]);
    assert!((target_clip[3] - 1.0).abs() < 1e-6);
    assert!(target_clip[0].abs() < 1e-5);
    assert!(target_clip[1].abs() < 1e-5);
    assert!((0.0..1.0).contains(&target_clip[2]));

    let foot_clip = mul_mat4_vec4_col_major(&vp, [0.0, 0.0, 0.0, 1.0]);
    let foot_ndc_y = foot_clip[1] / foot_clip[3];
    assert!(
        (-1.0..0.0).contains(&foot_ndc_y),
        "foot ndc_y must be in (-1, 0), got {foot_ndc_y}"
    );
    let expected_foot_ndc_y = (-100.0 * (400.0 / 400.0_f32.hypot(70.0))) / (ortho_height * 0.5);
    assert!(
        (foot_ndc_y - expected_foot_ndc_y).abs() < 1e-4,
        "expected foot_ndc_y ~= {expected_foot_ndc_y}, got {foot_ndc_y}"
    );

    let head_clip = mul_mat4_vec4_col_major(&vp, [0.0, 200.6, 0.0, 1.0]);
    let head_ndc_y = head_clip[1] / head_clip[3];
    assert!(
        (0.0..1.0).contains(&head_ndc_y),
        "ManStrong head ndc_y must be in (0, 1), got {head_ndc_y}"
    );

    for shoulder_x in [-70.2, 70.2] {
        let shoulder_clip = mul_mat4_vec4_col_major(&vp, [shoulder_x, 140.0, 0.0, 1.0]);
        let shoulder_ndc_x = shoulder_clip[0] / shoulder_clip[3];
        assert!(
            (-1.0..1.0).contains(&shoulder_ndc_x),
            "ManStrong shoulder x={shoulder_x} ndc_x must be in (-1, 1), got {shoulder_ndc_x}"
        );
    }
}

#[test]
fn basic_actions_parse_shipped_headers() {
    let tab = jx2_data::TabDocument::parse(
        "基础动作\t马下动作名\t马上动作名\n普通站立\t站立01\t骑马空手站立\n",
    )
    .expect("parse shipped basic_actions tab");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_basic_actions(&tab);

    assert_eq!(registry.basic_actions["普通站立"], "站立01");
    assert_eq!(registry.mounted_basic_actions["普通站立"], "骑马空手站立");
}

#[test]
fn basic_actions_still_parse_legacy_headers() {
    let tab = jx2_data::TabDocument::parse("Doing\t动画名\n普通站立\t站立01\n")
        .expect("parse legacy basic_actions tab");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_basic_actions(&tab);

    assert_eq!(registry.basic_actions["普通站立"], "站立01");
    assert!(registry.mounted_basic_actions.is_empty());
}

#[test]
fn real_shiina_basic_action_table_is_not_empty() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["shiina.pak", "settings_c.pak", "settings.pak", "image.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");
    assert!(
        registry.basic_actions.len() >= 15 - 1,
        "expected >= 14 basic_actions, got {}",
        registry.basic_actions.len()
    );
    assert_eq!(registry.basic_actions["奔跑"], "行走02");
}

#[test]
fn parse_weapons_uses_positional_columns_for_duplicate_material_header() {
    let mut tsv = String::from(
        "Weapon\t左手模型文件\t左手贴图文件\t左手动作\t右手模型文件\t左手贴图文件\t右手动作\n",
    );
    tsv.push_str(
        "双持测试\tl_mesh.mesh\tl_mtl.mtl\tl_ani.ani\tr_mesh.mesh\tr_mtl.mtl\tr_ani.ani\n",
    );
    for i in 0..600 {
        tsv.push_str(&format!("filler_{i}\tm{i}.mesh\tt{i}.mtl\t\t\t\t\n"));
    }
    tsv.push_str("tail_weapon_601\ttail_l.mesh\ttail_l.mtl\t\ttail_r.mesh\ttail_r.mtl\t\n");

    let tab = jx2_data::TabDocument::parse(&tsv).expect("parse weapons tab");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_weapons(&tab);

    let w = registry.weapons.get("双持测试").expect("双持测试 present");
    assert_eq!(w.left_mesh.as_deref(), Some("l_mesh.mesh"));
    assert_eq!(w.left_mtl.as_deref(), Some("l_mtl.mtl"));
    assert_eq!(w.left_ani.as_deref(), Some("l_ani.ani"));
    assert_eq!(w.right_mesh.as_deref(), Some("r_mesh.mesh"));
    assert_eq!(w.right_mtl.as_deref(), Some("r_mtl.mtl"));
    assert_eq!(w.right_ani.as_deref(), Some("r_ani.ani"));
    assert_ne!(w.left_mtl, w.right_mtl);

    assert!(registry.weapons.contains_key("tail_weapon_601"));
}

#[test]
fn armed_npc_resolves_left_and_right_weapons_by_pair() {
    let mut registry = NpcResRegistry::new_empty();
    registry.character_types.insert(
        "带刀守卫".to_string(),
        CharacterTypeEntry {
            display_type: "带刀守卫".to_string(),
            is_player: false,
            base_dir: r"\image\npc\guard".to_string(),
            shadow_size: 2,
            height: 180.0,
            scale: 100.0,
            head_table: String::new(),
            body_table: String::new(),
            leg_table: String::new(),
            mount_table: String::new(),
            body_action_dir: String::new(),
            mount_action_dir: String::new(),
        },
    );
    registry.normal_npcs.insert(
        "带刀守卫".to_string(),
        NormalNpcEntry {
            display_type: "带刀守卫".to_string(),
            mesh: "guard.mesh".to_string(),
            mtl: "guard.mtl".to_string(),
            ani: "guard.ani".to_string(),
            slot1: "S_HL".to_string(),
            weapon1: "WeaponA".to_string(),
            slot2: "S_HR".to_string(),
            weapon2: "WeaponA".to_string(),
            mount: None,
        },
    );
    registry.weapons.insert(
        "WeaponA".to_string(),
        WeaponEntry {
            weapon_name: "WeaponA".to_string(),
            left_mesh: Some(r"\image\item\left.mesh".to_string()),
            left_mtl: Some(r"\image\item\left.mtl".to_string()),
            left_ani: Some(r"\image\item\left.ani".to_string()),
            right_mesh: Some(r"\image\item\right.mesh".to_string()),
            right_mtl: Some(r"\image\item\right.mtl".to_string()),
            right_ani: Some(r"\image\item\right.ani".to_string()),
        },
    );

    let resolved = registry
        .resolve_normal_npc("带刀守卫", LogicalAction::NormalStand)
        .expect("resolve armed npc");
    assert_eq!(resolved.weapons.len(), 2);
    assert_eq!(resolved.weapons[0].socket_name, "S_HL");
    assert_eq!(resolved.weapons[0].mesh_path, r"\image\item\left.mesh");
    assert_eq!(resolved.weapons[0].mtl_path, r"\image\item\left.mtl");
    assert_eq!(
        resolved.weapons[0].ani_path.as_deref(),
        Some(r"\image\item\left.ani")
    );
    assert_eq!(resolved.weapons[1].socket_name, "S_HR");
    assert_eq!(resolved.weapons[1].mesh_path, r"\image\item\right.mesh");
    assert_eq!(resolved.weapons[1].mtl_path, r"\image\item\right.mtl");
    assert_eq!(
        resolved.weapons[1].ani_path.as_deref(),
        Some(r"\image\item\right.ani")
    );
}

#[test]
fn mounted_npc_resolves_mount_and_mounted_clip() {
    let mut registry = NpcResRegistry::new_empty();
    for (name, mount) in [("骑兵", Some("horse01".to_string())), ("步兵", None)] {
        registry.character_types.insert(
            name.to_string(),
            CharacterTypeEntry {
                display_type: name.to_string(),
                is_player: false,
                base_dir: r"\image\npc\soldier".to_string(),
                shadow_size: 2,
                height: 180.0,
                scale: 100.0,
                head_table: String::new(),
                body_table: String::new(),
                leg_table: String::new(),
                mount_table: String::new(),
                body_action_dir: String::new(),
                mount_action_dir: String::new(),
            },
        );
        registry.normal_npcs.insert(
            name.to_string(),
            NormalNpcEntry {
                display_type: name.to_string(),
                mesh: "soldier.mesh".to_string(),
                mtl: "soldier.mtl".to_string(),
                ani: "soldier.ani".to_string(),
                slot1: String::new(),
                weapon1: String::new(),
                slot2: String::new(),
                weapon2: String::new(),
                mount,
            },
        );
    }
    registry.normal_npc_mounts.insert(
        "horse01".to_string(),
        NormalNpcMountEntry {
            horse_name: "horse01".to_string(),
            mesh_path: r"\image\player\RD_HORSE_001.mesh".to_string(),
            mtl_path: r"..\RD_HORSE_001a.mtl".to_string(),
            ani_dir: r"\image\player\RD_HORSE\".to_string(),
        },
    );
    registry
        .basic_actions
        .insert("普通站立".to_string(), "站立01".to_string());
    registry
        .mounted_basic_actions
        .insert("普通站立".to_string(), "骑马空手站立".to_string());

    let mounted = registry
        .resolve_normal_npc("骑兵", LogicalAction::NormalStand)
        .expect("resolve mounted npc");
    let mount_ref = mounted.mount.as_ref().expect("mount must be Some");
    assert_eq!(mount_ref.mesh_path, r"\image\player\RD_HORSE_001.mesh");
    assert_eq!(mount_ref.mtl_path, r"..\RD_HORSE_001a.mtl");
    assert_eq!(
        mount_ref.ani_path,
        r"\image\player\RD_HORSE\骑马空手站立.Ani"
    );
    assert_eq!(mounted.clip_name, "骑马空手站立");

    let unmounted = registry
        .resolve_normal_npc("步兵", LogicalAction::NormalStand)
        .expect("resolve unmounted npc");
    assert_eq!(unmounted.mount, None);
    assert_eq!(unmounted.clip_name, "站立01");
}

#[test]
fn weapon_rows_follow_table_row_order() {
    let tsv = concat!(
        "Weapon\t左手模型文件\t左手贴图文件\t左手动作\t右手模型文件\t左手贴图文件\t右手动作\n",
        "空手\t\t\t\t\t\t\n",
        "\t\t\t\t\t\t\n",
        "单刀1c\tl.mesh\tl.mtl\t\tr.mesh\tr.mtl\t\n",
        "双刀2a\tl2.mesh\tl2.mtl\t\tr2.mesh\tr2.mtl\t\n",
    );
    let tab = jx2_data::TabDocument::parse(tsv).expect("parse weapons");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_weapons(&tab);

    assert_eq!(registry.weapon_rows.len(), 4);
    assert_eq!(registry.weapon_rows[0].weapon_name, "空手");
    assert_eq!(registry.weapon_rows[1].weapon_name, "");
    assert_eq!(registry.weapon_rows[2].weapon_name, "单刀1c");
    assert_eq!(registry.weapon_rows[3].weapon_name, "双刀2a");
}

#[test]
fn weapon_hand_mode_selects_sockets() {
    let tsv = concat!(
        "Weapon\t左手模型文件\t左手贴图文件\t左手动作\t右手模型文件\t左手贴图文件\t右手动作\n",
        "空手\t\t\t\t\t\t\n",
        "单刀1c\tl.mesh\tl.mtl\t\tr.mesh\tr.mtl\t\n",
    );
    let tab = jx2_data::TabDocument::parse(tsv).expect("parse weapons");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_weapons(&tab);

    let m0 = registry.resolve_weapon_by_row(1, 0);
    assert_eq!(m0.weapon_name.as_deref(), Some("单刀1c"));
    assert_eq!(m0.left, None);
    assert!(m0.right.is_some());

    let m1 = registry.resolve_weapon_by_row(1, 1);
    assert!(m1.left.is_some());
    assert_eq!(m1.right, None);

    let m2 = registry.resolve_weapon_by_row(1, 2);
    assert!(m2.left.is_some());
    assert!(m2.right.is_some());

    let m3 = registry.resolve_weapon_by_row(1, 3);
    assert_eq!(m3.weapon_name.as_deref(), Some("单刀1c"));
    assert_eq!(m3.left, None);
    assert_eq!(m3.right, None);

    for bad_row in [0, -1, 99] {
        let res = registry.resolve_weapon_by_row(bad_row, 2);
        assert_eq!(res.weapon_name, None);
        assert_eq!(res.left, None);
        assert_eq!(res.right, None);
    }
}

#[test]
fn mount_row_zero_is_unmounted_and_row_resolves() {
    let mut registry = NpcResRegistry::new_empty();
    registry.character_types.insert(
        "标准男主角".to_string(),
        CharacterTypeEntry {
            display_type: "标准男主角".to_string(),
            is_player: true,
            base_dir: r"\image\player".to_string(),
            shadow_size: 2,
            height: 170.0,
            scale: 100.0,
            head_table: "标准男主角头部.txt".to_string(),
            body_table: "标准男主角躯体.txt".to_string(),
            leg_table: "标准男主角下身.txt".to_string(),
            mount_table: "标准男主角骑马.txt".to_string(),
            body_action_dir: r"\m1\动作".to_string(),
            mount_action_dir: r"\m1\骑马动作".to_string(),
        },
    );
    let mount_tab = jx2_data::TabDocument::parse(concat!(
        "装备显示类型\t模型\t贴图\n",
        "马00\t\t\n",
        "汗血宝马\thorse01.mesh\thorse01.mtl\n",
    ))
    .expect("parse mount table");
    registry.parse_part_table("标准男主角骑马.txt", &mount_tab);

    assert_eq!(
        registry.resolve_mount_by_row(CharacterBodyType::StandardMale, 0),
        None
    );
    assert_eq!(
        registry.resolve_mount_by_row(CharacterBodyType::StandardMale, -1),
        None
    );
    let mounted = registry
        .resolve_mount_by_row(CharacterBodyType::StandardMale, 1)
        .expect("row 1 mount must resolve");
    assert_eq!(mounted.mesh_path, r"\image\player\horse01.mesh");
    assert_eq!(mounted.mtl_path, r"\image\player\horse01.mtl");
}

#[test]
fn coat_override_and_suppression() {
    let mut registry = NpcResRegistry::new_empty();
    registry.character_types.insert(
        "标准男主角".to_string(),
        CharacterTypeEntry {
            display_type: "标准男主角".to_string(),
            is_player: true,
            base_dir: r"\image\player".to_string(),
            shadow_size: 2,
            height: 170.0,
            scale: 100.0,
            head_table: "标准男主角头部.txt".to_string(),
            body_table: "标准男主角躯体.txt".to_string(),
            leg_table: "标准男主角下身.txt".to_string(),
            mount_table: "标准男主角骑马.txt".to_string(),
            body_action_dir: r"\m1\动作".to_string(),
            mount_action_dir: r"\m1\骑马动作".to_string(),
        },
    );
    let head_tab =
        jx2_data::TabDocument::parse("装备显示类型\t模型\t贴图\n头0\th0.mesh\th0.mtl\n").unwrap();
    let body_tab = jx2_data::TabDocument::parse(
        "装备显示类型\t模型\t贴图\n躯0\tb0.mesh\tb0.mtl\n外装1\tb1.mesh\tb1.mtl\n",
    )
    .unwrap();
    let leg_tab =
        jx2_data::TabDocument::parse("装备显示类型\t模型\t贴图\n腿0\tl0.mesh\tl0.mtl\n").unwrap();
    registry.parse_part_table("标准男主角头部.txt", &head_tab);
    registry.parse_part_table("标准男主角躯体.txt", &body_tab);
    registry.parse_part_table("标准男主角下身.txt", &leg_tab);

    let vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);

    let equip_coat = PlayerEquipmentIds {
        head: 0,
        body: 0,
        leg: 0,
        coat_body: 1,
        show_coat: true,
        ..Default::default()
    };
    let res_coat = registry
        .resolve_player_paperdoll_by_ids(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip_coat,
            LogicalAction::NormalStand,
        )
        .expect("coat override");
    assert_eq!(
        res_coat.body.as_ref().map(|p| p.mesh_path.as_str()),
        Some(r"\image\player\b1.mesh")
    );

    let equip_suppressed = PlayerEquipmentIds {
        head: 0,
        body: 0,
        leg: 0,
        coat_body: -1,
        show_coat: true,
        ..Default::default()
    };
    let res_suppressed = registry
        .resolve_player_paperdoll_by_ids(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip_suppressed,
            LogicalAction::NormalStand,
        )
        .expect("coat suppression");
    assert_eq!(res_suppressed.body, None);

    let equip_hidden_coat = PlayerEquipmentIds {
        head: 0,
        body: 0,
        leg: 0,
        coat_body: 1,
        show_coat: false,
        ..Default::default()
    };
    let res_base = registry
        .resolve_player_paperdoll_by_ids(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip_hidden_coat,
            LogicalAction::NormalStand,
        )
        .expect("show_coat false uses base");
    assert_eq!(
        res_base.body.as_ref().map(|p| p.mesh_path.as_str()),
        Some(r"\image\player\b0.mesh")
    );
}

#[test]
fn default_paperdoll_without_weapon_is_unarmed() {
    let mut registry = NpcResRegistry::new_empty();
    registry.character_types.insert(
        "标准男主角".to_string(),
        CharacterTypeEntry {
            display_type: "标准男主角".to_string(),
            is_player: true,
            base_dir: r"\image\player".to_string(),
            shadow_size: 2,
            height: 170.0,
            scale: 100.0,
            head_table: "标准男主角头部.txt".to_string(),
            body_table: "标准男主角躯体.txt".to_string(),
            leg_table: "标准男主角下身.txt".to_string(),
            mount_table: "标准男主角骑马.txt".to_string(),
            body_action_dir: r"\m1\动作".to_string(),
            mount_action_dir: r"\m1\骑马动作".to_string(),
        },
    );
    let weapons_tab = jx2_data::TabDocument::parse(concat!(
        "Weapon\t左手模型文件\t左手贴图文件\t左手动作\t右手模型文件\t左手贴图文件\t右手动作\n",
        "单刀1c\tl.mesh\tl.mtl\t\tr.mesh\tr.mtl\t\n",
    ))
    .unwrap();
    registry.parse_weapons(&weapons_tab);

    let vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
    let res = registry
        .resolve_default_player_paperdoll(
            &vfs,
            CharacterBodyType::StandardMale,
            false,
            None,
            LogicalAction::NormalStand,
        )
        .expect("default unarmed");
    assert_eq!(res.left_weapon, None);
    assert_eq!(res.right_weapon, None);
}

#[test]
fn real_weapon_row_19_resolves_one_side_by_hand_mode() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");
    let mode0 = registry.resolve_weapon_by_row(19, 0);
    assert_eq!(mode0.left, None);
    assert!(
        mode0.right.is_some(),
        "real weapon row 19 must have right-hand mesh in hand_mode 0"
    );

    let mode1 = registry.resolve_weapon_by_row(19, 1);
    assert!(
        mode1.left.is_some(),
        "real weapon row 19 must have left-hand mesh in hand_mode 1"
    );
    assert_eq!(mode1.right, None);
}

#[test]
fn test_logical_action_is_looping_partition() {
    let looping_actions = [
        LogicalAction::FightStand,
        LogicalAction::GuardStand,
        LogicalAction::NormalStand,
        LogicalAction::Walk,
        LogicalAction::Run,
    ];
    for action in looping_actions {
        assert!(action.is_looping(), "{action:?} must loop");
    }

    let one_shot_actions = [
        LogicalAction::Hurt,
        LogicalAction::Block,
        LogicalAction::Dodge,
        LogicalAction::Knockback,
        LogicalAction::Knockdown,
        LogicalAction::Death,
        LogicalAction::GetUp,
        LogicalAction::Attack1,
        LogicalAction::Attack2,
        LogicalAction::CritAttack,
    ];
    for action in one_shot_actions {
        assert!(!action.is_looping(), "{action:?} must not loop");
    }
}

#[test]
fn real_clip_override_resolves_skill_ani_and_falls_back_when_missing() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");
    let equip = PlayerEquipmentIds::default();

    let override_hit = registry
        .resolve_player_paperdoll_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip,
            LogicalAction::Attack1,
            Some("轻功-跃起"),
        )
        .expect("skill clip override");
    assert_eq!(
        override_hit.body_ani_path,
        r"\image\player\MA_STD\轻功-跃起.ani"
    );

    let default_atk = registry
        .resolve_player_paperdoll_by_ids(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip,
            LogicalAction::Attack1,
        )
        .expect("default Attack1");
    let fallback = registry
        .resolve_player_paperdoll_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            &equip,
            LogicalAction::Attack1,
            Some("不存在的技能动作999"),
        )
        .expect("missing skill clip falls back cleanly");
    assert_eq!(fallback.body_ani_path, default_atk.body_ani_path);
}

#[test]
fn normal_npc_row_tracks_zero_based_first_row_wins() {
    let tsv = concat!(
        "Npc显示类型\t模型\t贴图\t动画\t插槽1\t武器名称1\t插槽2\t武器名称2\t坐骑\n",
        "木人桩\t001.mesh\t001.mtl\t001.ani\t\t\t\t\t\n",
        "\t\t\t\t\t\t\t\t\n",
        "野狼\t002.mesh\t002.mtl\t002.ani\t\t\t\t\t\n",
        "木人桩\tdup.mesh\tdup.mtl\tdup.ani\t\t\t\t\t\n",
    );
    let tab = jx2_data::TabDocument::parse(tsv).expect("parse normal npcs tab");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_normal_npcs(&tab);

    assert_eq!(registry.normal_npc_row("木人桩"), Some(0));
    assert_eq!(registry.normal_npc_row("野狼"), Some(2));
    assert_eq!(registry.normal_npc_row("不存在的NPC"), None);
}

#[test]
fn resolve_stature_height_handles_base_empty_normal_and_special_mounts() {
    let char_tsv = concat!(
        "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\n",
        "标准男主角\t主角\t\\image\\player\t2\t130\t60\t\t\t\t\t\t\n",
        "饿狼\t普通npc\t\\image\\npc\t2\t80\t70\t\t\t\t\t\t\n",
        "箱子\t普通npc\t\\image\\npc\t1\t\t50\t\t\t\t\t\t\n",
    );
    let mut special_tsv = String::from("Name\tAniPath\tHeight\n");
    for row in 0..=75 {
        match row {
            1 => special_tsv.push_str("马01\t\t0\n"),
            46 => special_tsv.push_str("玉麒麟\t\\image\\horse\\qilin\t50\n"),
            49 => special_tsv.push_str("象\t\\image\\horse\\elephant\t100\n"),
            75 => special_tsv.push_str("斑马\t\t50\n"),
            _ => special_tsv.push_str("占位\t\t0\n"),
        }
    }

    let mut registry = NpcResRegistry::new_empty();
    registry.parse_character_types(&jx2_data::TabDocument::parse(char_tsv).expect("char tab"));
    registry.parse_special_mount_heights(
        &jx2_data::TabDocument::parse(&special_tsv).expect("special mount tab"),
    );

    assert_eq!(registry.character_types["箱子"].height, 0.0);
    assert_eq!(registry.resolve_stature_height("标准男主角", false, 0), 130);
    assert_eq!(registry.resolve_stature_height("饿狼", false, 0), 80);
    assert_eq!(registry.resolve_stature_height("箱子", false, 0), 0);
    assert_eq!(registry.resolve_stature_height("未知类型", false, 0), 0);

    // Mounted: +35 base horse offset plus special Height only when AniPath is non-empty.
    assert_eq!(
        registry.resolve_stature_height("标准男主角", true, 1),
        130 + 35
    );
    assert_eq!(
        registry.resolve_stature_height("标准男主角", true, 46),
        130 + 35 + 50
    );
    assert_eq!(
        registry.resolve_stature_height("标准男主角", true, 49),
        130 + 35 + 100
    );
    assert_eq!(
        registry.resolve_stature_height("标准男主角", true, 75),
        130 + 35
    );
    assert!(!registry.special_mount_heights.contains_key(&75));

    // Dismounted with retained horse_id=46 must not add +35 or special height.
    assert_eq!(
        registry.resolve_stature_height("标准男主角", false, 46),
        130
    );
}

#[test]
fn real_pak_stature_heights_match_character_types_and_special_mounts() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");
    assert_eq!(registry.resolve_stature_height("标准男主角", false, 0), 130);
    assert_eq!(registry.resolve_stature_height("饿狼", false, 0), 80);
    assert_eq!(registry.resolve_stature_height("箱子", false, 0), 0);
    assert_eq!(registry.resolve_stature_height("未知类型", false, 0), 0);
    assert_eq!(registry.resolve_stature_height("标准男主角", true, 1), 165);
    assert_eq!(registry.resolve_stature_height("标准男主角", true, 46), 215);
    assert_eq!(registry.resolve_stature_height("标准男主角", true, 49), 265);
    assert_eq!(registry.resolve_stature_height("标准男主角", true, 75), 165);
    assert_eq!(
        registry.resolve_stature_height("标准男主角", false, 46),
        130
    );
}

#[test]
fn parse_normal_npc_mounts_and_mount_column_from_tab_document() {
    let npcs_tsv = concat!(
        "Npc显示类型\t模型\t贴图\t动画\t插槽1\t武器名称1\t插槽2\t武器名称2\t坐骑\n",
        "骑兵\tsoldier.mesh\tsoldier.mtl\tsoldier.ani\t\t\t\t\thorse01\n",
        "未知坐骑兵\tsoldier.mesh\tsoldier.mtl\tsoldier.ani\t\t\t\t\tunknown_horse\n",
    );
    let mounts_tsv = concat!(
        "horse\tmesh\tmtl\tani\n",
        "horse01\t\\image\\player\\RD_HORSE_001.mesh\t..\\RD_HORSE_001a.mtl\t\\image\\player\\RD_HORSE\\\n",
        "horse01\t\\image\\player\\RD_HORSE_DUP.mesh\t..\\RD_HORSE_DUP.mtl\t\\image\\player\\RD_HORSE_DUP\\\n",
    );

    let mut registry = NpcResRegistry::new_empty();
    for disp in ["骑兵", "未知坐骑兵"] {
        registry.character_types.insert(
            disp.to_string(),
            CharacterTypeEntry {
                display_type: disp.to_string(),
                is_player: false,
                base_dir: r"\image\npc\cavalry".to_string(),
                shadow_size: 2,
                height: 180.0,
                scale: 100.0,
                head_table: String::new(),
                body_table: String::new(),
                leg_table: String::new(),
                mount_table: String::new(),
                body_action_dir: String::new(),
                mount_action_dir: String::new(),
            },
        );
    }
    registry
        .basic_actions
        .insert("普通站立".to_string(), "站立01".to_string());
    registry
        .mounted_basic_actions
        .insert("普通站立".to_string(), "骑马空手站立".to_string());

    let npcs_tab = jx2_data::TabDocument::parse(npcs_tsv).expect("parse normal npcs tab");
    let mounts_tab = jx2_data::TabDocument::parse(mounts_tsv).expect("parse normal npc mounts tab");
    registry.parse_normal_npcs(&npcs_tab);
    registry.parse_normal_npc_mounts(&mounts_tab);

    // First-row-wins on duplicate horse name.
    assert_eq!(
        registry.normal_npc_mounts["horse01"].mesh_path,
        r"\image\player\RD_HORSE_001.mesh"
    );

    let mounted = registry
        .resolve_normal_npc("骑兵", LogicalAction::NormalStand)
        .expect("resolve mounted npc");
    assert_eq!(
        mounted.mount.as_ref().map(|m| m.mesh_path.as_str()),
        Some(r"\image\player\RD_HORSE_001.mesh")
    );
    assert_eq!(mounted.clip_name, "骑马空手站立");

    // Unknown horse falls back to unmounted pose without failing resolution.
    let fallback = registry
        .resolve_normal_npc("未知坐骑兵", LogicalAction::NormalStand)
        .expect("resolve unknown-mount npc");
    assert_eq!(fallback.mount, None);
    assert_eq!(fallback.clip_name, "站立01");
}

#[test]
fn parse_weapons_first_row_wins_on_duplicate_names() {
    let tsv = concat!(
        "Weapon\t左手模型文件\t左手贴图文件\t左手动作\t右手模型文件\t右手贴图文件\t右手动作\n",
        "长剑\t\t\t\tfirst.mesh\tfirst.mtl\tfirst.ani\n",
        "长剑\t\t\t\tsecond.mesh\tsecond.mtl\tsecond.ani\n",
    );
    let tab = jx2_data::TabDocument::parse(tsv).expect("parse weapons tab");
    let mut registry = NpcResRegistry::new_empty();
    registry.parse_weapons(&tab);

    let weapon = registry.weapons.get("长剑").expect("长剑 present");
    assert_eq!(weapon.right_mesh.as_deref(), Some("first.mesh"));
    assert_eq!(weapon.right_mtl.as_deref(), Some("first.mtl"));
}

#[test]
fn real_pak_normal_npc_mounts_populated_from_shiina() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        eprintln!("Skipping real client test: client folder not found");
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["shiina.pak", "settings_c.pak", "settings.pak", "image.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            let archive = PakArchive::open(&p).expect("Open PAK archive");
            vfs.add_package(archive);
        }
    }

    let registry = NpcResRegistry::load_from_vfs(&vfs).expect("Load NpcResRegistry from VFS");
    assert!(
        !registry.normal_npc_mounts.is_empty(),
        "expected normal_npc_mounts populated from shiina.pak"
    );
}
