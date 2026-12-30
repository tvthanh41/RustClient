use super::*;

fn synthetic_player_registry() -> NpcResRegistry {
    let mut registry = NpcResRegistry::default();
    registry.character_types.insert(
        CharacterBodyType::StandardMale.as_str().to_string(),
        CharacterTypeEntry {
            display_type: CharacterBodyType::StandardMale.as_str().to_string(),
            is_player: true,
            base_dir: r"\image\player".to_string(),
            shadow_size: 1,
            height: 150.0,
            scale: 100.0,
            head_table: String::new(),
            body_table: String::new(),
            leg_table: String::new(),
            mount_table: String::new(),
            body_action_dir: r"\ani\body".to_string(),
            mount_action_dir: r"\ani\mount".to_string(),
        },
    );
    registry.unmounted_actions.insert(
        (
            "空手".to_string(),
            LogicalAction::NormalStand.as_str().to_string(),
        ),
        "空手普通站立".to_string(),
    );
    registry.unmounted_actions.insert(
        (
            "单刀1c".to_string(),
            LogicalAction::Run.as_str().to_string(),
        ),
        "单手类跑步".to_string(),
    );
    registry.mounted_actions.insert(
        (
            "空手".to_string(),
            LogicalAction::NormalStand.as_str().to_string(),
        ),
        "骑马空手站立".to_string(),
    );
    registry.weapon_rows = vec![
        WeaponEntry::default(),
        WeaponEntry {
            weapon_name: "单刀1c".to_string(),
            ..WeaponEntry::default()
        },
    ];
    registry
}

#[test]
fn resolve_player_action_with_clip_override_skips_equipment_part_scan() {
    let registry = synthetic_player_registry();
    let vfs = VirtualFileSystem::new(std::path::PathBuf::new(), jx2_vfs::FindFileMode::PakFirst);

    let unmounted = registry
        .resolve_player_action_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            1,
            false,
            LogicalAction::Run,
            None,
        )
        .expect("unmounted weapon action resolves");
    assert_eq!(
        unmounted.body_ani_path,
        r"\image\player\ani\body\单手类跑步.ani"
    );
    assert_eq!(unmounted.mount_ani_path, None);
    assert_eq!(unmounted.speed_percent, 100);

    // Mounted resolution works directly from `is_mounted = true` without needing `equipment_parts`.
    let mounted = registry
        .resolve_player_action_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            0,
            true,
            LogicalAction::NormalStand,
            None,
        )
        .expect("mounted action resolves");
    assert_eq!(
        mounted.body_ani_path,
        r"\image\player\ani\body\骑马空手站立.ani"
    );
    assert_eq!(
        mounted.mount_ani_path.as_deref(),
        Some(r"\image\player\ani\mount\骑马空手站立.ani")
    );

    // Missing clip override falls back cleanly to default action paths without panicking or VFS reads.
    let fallback = registry
        .resolve_player_action_with_clip_override(
            &vfs,
            CharacterBodyType::StandardMale,
            0,
            false,
            LogicalAction::NormalStand,
            Some("missing_skill_clip"),
        )
        .expect("fallback action resolves");
    assert_eq!(
        fallback.body_ani_path,
        r"\image\player\ani\body\空手普通站立.ani"
    );
    assert_eq!(fallback.mount_ani_path, None);

    // Unknown body type returns an error.
    let err = NpcResRegistry::default().resolve_player_action_with_clip_override(
        &vfs,
        CharacterBodyType::StandardMale,
        0,
        false,
        LogicalAction::NormalStand,
        None,
    );
    assert!(err.is_err());
}

#[test]
fn shadow_ini_and_decorate_model_info_parse() {
    assert_eq!(
        shadow_ini_path_for_size(1),
        Some(r"\settings\npcres\shadow_s.ini")
    );
    assert_eq!(
        shadow_ini_path_for_size(5),
        Some(r"\settings\npcres\shadow_long.ini")
    );
    assert_eq!(shadow_ini_path_for_size(0), None);

    let shadow_ini =
        b"[Board]\nType=1\nSize=75.0\nRotation=0.5\nColor=160,10,20,30\n[FileNames]\nFileName0=\\image\\player\\Texture\\Shadow.png\n";
    let cfg = ShadowConfig::parse_ini(shadow_ini, 2);
    assert_eq!(cfg.shadow_type, 1);
    assert!((cfg.size - 75.0).abs() < 1e-4);
    assert!((cfg.rotation - 0.5).abs() < 1e-4);
    assert_eq!(cfg.color, [160, 10, 20, 30]);
    assert_eq!(cfg.file_name, r"\image\player\Texture\Shadow.png");

    let deco_ini = b"[TestDeco]\nTrans=1,2,3,4,5,6,7,8,9\nSoltName=S_HR\nMeshName=a.mesh\nMtlName=a.mtl\nAniName=a.ani\n[AltDeco]\nSlotName=S_HL\n";
    let decos = parse_decorate_model_info_ini(deco_ini);
    let td = decos.get("TestDeco").expect("TestDeco");
    assert_eq!(td.slot_name, "S_HR");
    assert_eq!(td.trans, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    assert_eq!(decos.get("AltDeco").unwrap().slot_name, "S_HL");
}
