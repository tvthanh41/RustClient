//! `TASK-11-06-02`: player body selection, paperdoll composition and mount sockets.
//!
//! Real-asset fixtures fail clearly when the client folder or packages are
//! unavailable: there is no silent skip and no early return.
//!
//! The expectations are independent of the builder: identity comes from the
//! canonical factory table, part/socket expectations from the registry plus
//! `PaperdollCharacter`'s documented socket names (`s_rider`/`Bone01` on the
//! mount, `S_HL`/`S_HR` on the body).

use std::path::Path;

use jx2_render::{CharacterBodyType, LogicalAction, NpcResRegistry, PaperdollCharacter};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    body_type_for_figure, build_player_visual, load_npc_registry, select_player_body,
    sex_for_figure, EntityEquipment, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind,
    PlayerNormalSyncMirror, PlayerVisualRequest, WorldEntity, MAX_VERIFIED_FIGURE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

fn real_registry(vfs: &VirtualFileSystem) -> NpcResRegistry {
    load_npc_registry(vfs).expect("TASK-11-06-02: 人物类型/npcres tables must load")
}

/// Authoritative player entity (kind `Player`, `figure`/`sex` from `0x23`).
fn player_entity() -> WorldEntity {
    WorldEntity {
        key: slotmap::KeyData::default().into(),
        dw_id: 10_001,
        template_id: 1,
        level: 42,
        sex: 1,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 0,
        current_camp: 0,
        name: "TestHero".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        stall_name: String::new(),
        secondary_name: String::new(),
        npc_res_type: "标准男主角".into(),
        walk_speed: 8,
        run_speed: 16,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        target_mps: None,
        spatial: MapCellCoord::default(),
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
    }
}

/// AC-1: the four verified figures select the four body templates, and an
/// out-of-range/ambiguous identity has an explicit, reported fallback.
#[test]
fn player_body_selection_covers_identity_and_unknown_figure() {
    let verified = [
        (0u8, 1u8, CharacterBodyType::StandardMale),
        (1, 1, CharacterBodyType::MuscularMale),
        (2, 2, CharacterBodyType::SexyFemale),
        (3, 2, CharacterBodyType::PetiteFemale),
    ];

    for (figure, sex, expected) in verified {
        assert_eq!(body_type_for_figure(figure), Some(expected));
        let selection = select_player_body(figure, sex);
        assert_eq!(selection.body_type, expected, "figure {figure}");
        assert!(!selection.unknown_figure, "figure {figure} is verified");
        assert_eq!(selection.figure, figure);
        assert_eq!(selection.wire_sex, sex);
        assert_eq!(selection.implied_sex, sex_for_figure(figure));
        assert!(!selection.sex_conflict);
    }

    // The explicit visual fallback uses the factory's default identity bytes.
    for figure in [MAX_VERIFIED_FIGURE + 1, 9, 0x7f, 0xff] {
        let selection = select_player_body(figure, 1);
        assert_eq!(
            selection.body_type,
            CharacterBodyType::StandardMale,
            "figure {figure} must fall back to figure 0"
        );
        assert!(
            selection.unknown_figure,
            "figure {figure} must report fallback"
        );
        assert_eq!(selection.figure, figure, "raw figure is preserved");
        assert_eq!(selection.implied_sex, 1);
        assert!(!selection.sex_conflict);
    }

    // A disagreeing sex byte is reported, never used to pick the body: the
    // factory derives sex from the figure id.
    let conflicting = select_player_body(2, 1);
    assert_eq!(conflicting.body_type, CharacterBodyType::SexyFemale);
    assert!(!conflicting.unknown_figure);
    assert_eq!(conflicting.wire_sex, 1, "wire sex is preserved raw");
    assert_eq!(conflicting.implied_sex, 2);
    assert!(conflicting.sex_conflict);

    // Real resources: every verified identity exists as a player entry with a
    // resolvable declared default loadout.
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    for (figure, _sex, expected) in verified {
        let entry = registry
            .character_types
            .get(expected.as_str())
            .unwrap_or_else(|| panic!("missing 人物类型 row '{}'", expected.as_str()));
        assert!(entry.is_player, "{} must be a 主角 row", expected.as_str());
        for table in [
            &entry.head_table,
            &entry.body_table,
            &entry.leg_table,
            &entry.mount_table,
        ] {
            assert!(
                !table.is_empty(),
                "{} must reference an equipment table",
                expected.as_str()
            );
        }

        let selection = select_player_body(figure, sex_for_figure(figure));
        let resolved = registry
            .resolve_default_player_paperdoll(
                &vfs,
                selection.body_type,
                false,
                None,
                LogicalAction::NormalStand,
            )
            .unwrap_or_else(|e| panic!("{} default loadout: {e}", expected.as_str()));
        assert!(
            resolved.body.is_some(),
            "{} must resolve a body part",
            expected.as_str()
        );
    }
}

/// AC-2: mounting reports the root-anchor fallback for the real default mount;
/// weapons sit on the body hand sockets; the logical action is unchanged.
#[test]
fn mounted_player_uses_rider_and_weapon_sockets() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let equipment = EntityEquipment::default();

    let unmounted = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            equipment: &equipment,
            action: LogicalAction::NormalStand,
        },
    )
    .expect("unmounted player paperdoll");

    let mounted = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: true,
            equipment: &equipment,
            action: LogicalAction::NormalStand,
        },
    )
    .expect("mounted player paperdoll");

    // Mounting is a model swap, not an action change: both builds are given
    // `LogicalAction::NormalStand` and the identity is unchanged. The body
    // animation follows the registry's own table for that action — the mounted
    // table (`有坐骑行为关联表`) while riding, the unmounted table otherwise.
    assert!(unmounted.paperdoll.mount.is_none());
    let mount = mounted
        .paperdoll
        .mount
        .as_ref()
        .expect("mounted paperdoll must carry a mount model");
    assert_eq!(mounted.selection.body_type, unmounted.selection.body_type);
    assert!(mounted.resolved.mount_ani_path.is_some());
    assert_ne!(
        mounted.resolved.body_ani_path, unmounted.resolved.body_ani_path,
        "a mounted body plays the riding action table, not the on-foot one"
    );

    let action_column = LogicalAction::NormalStand.as_str();
    let lookup = |table: &std::collections::HashMap<(String, String), String>| {
        table
            .get(&("单刀1c".to_string(), action_column.to_string()))
            .unwrap_or_else(|| panic!("action table must hold 单刀1c/{action_column}"))
            .clone()
    };
    let mounted_action = lookup(&registry.mounted_actions);
    let unmounted_action = lookup(&registry.unmounted_actions);
    assert!(
        mounted
            .resolved
            .body_ani_path
            .ends_with(&format!("{mounted_action}.ani")),
        "mounted body animation '{}' must come from the mounted table ({mounted_action})",
        mounted.resolved.body_ani_path
    );
    assert!(
        unmounted
            .resolved
            .body_ani_path
            .ends_with(&format!("{unmounted_action}.ani")),
        "unmounted body animation '{}' must come from the unmounted table ({unmounted_action})",
        unmounted.resolved.body_ani_path
    );

    let body_clip = mounted
        .paperdoll
        .body
        .as_ref()
        .and_then(|body| body.get_active_clip())
        .map(|clip| clip.name.clone())
        .expect("mounted body clip");
    assert_eq!(body_clip, mounted_action);

    // Mount clips are separate: `PaperdollCharacter::set_clip` never touches
    // the mount, so the mount must own its clip explicitly.
    let mount_clip = mount
        .get_active_clip()
        .map(|clip| clip.name.clone())
        .expect("mount must have its own clip");
    assert_eq!(mount_clip, mounted_action);

    // Rider anchor: every real mount row probed from the mount table exposes no
    // `s_rider`/`Bone01` socket (horse meshes `RD_HORSE_*`/`zuoji-*`/`ma_0*`
    // report an empty socket list), so `PaperdollCharacter::update` anchors the
    // character parts at the paperdoll root transform. The composition must
    // report that fallback instead of presenting it as a verified seat socket.
    assert!(
        mount.mesh.sockets.iter().all(|socket| {
            !socket.name.eq_ignore_ascii_case("s_rider")
                && !socket.name.eq_ignore_ascii_case("Bone01")
        }),
        "fixture assumption broken: the declared default mount gained a rider socket"
    );
    assert_eq!(mounted.mount.rider_socket, None);
    assert!(mounted.mount.rider_anchor_is_root);
    assert_eq!(
        mounted.mount.mount_mesh_path,
        mounted.resolved.mount.as_ref().unwrap().mesh_path
    );
    assert_eq!(mounted.mount.mount_clip, mounted_action);
    for (label, part) in [
        ("head", &mounted.paperdoll.head),
        ("body", &mounted.paperdoll.body),
        ("leg", &mounted.paperdoll.leg),
    ] {
        let part = part
            .as_ref()
            .unwrap_or_else(|| panic!("mounted {label} part"));
        assert_eq!(
            part.world_transform, mounted.paperdoll.world_transform,
            "{label} anchors at the root transform because no rider socket exists"
        );
    }

    // Unmounted parts stay on the root transform and nothing is reported as mounted.
    let unmounted_body = unmounted
        .paperdoll
        .body
        .as_ref()
        .expect("unmounted body part");
    assert_eq!(
        unmounted_body.world_transform,
        unmounted.paperdoll.world_transform
    );
    assert_eq!(unmounted.mount.rider_socket, None);
    assert!(!unmounted.mount.rider_anchor_is_root);
    assert!(unmounted.mount.mount_mesh_path.is_empty());
    assert!(unmounted.mount.mount_clip.is_empty());

    // Weapons attach to the body's hand sockets with the exact socket matrix.
    let body = mounted.paperdoll.body.as_ref().expect("mounted body part");
    let right_socket = body
        .get_socket_world_matrix("S_HR")
        .expect("body mesh must provide socket S_HR");
    let left_socket = body
        .get_socket_world_matrix("S_HL")
        .expect("body mesh must provide socket S_HL");
    let right_weapon = mounted
        .paperdoll
        .right_weapon
        .as_ref()
        .expect("declared default loadout must resolve a right weapon");
    let left_weapon = mounted
        .paperdoll
        .left_weapon
        .as_ref()
        .expect("declared default loadout must resolve a left weapon");
    assert_eq!(right_weapon.world_transform, right_socket);
    assert_eq!(left_weapon.world_transform, left_socket);

    for part in [&mounted.paperdoll.head, &mounted.paperdoll.body] {
        for matrix in part.as_ref().unwrap().evaluate_pose().bone_palette {
            for row in matrix {
                for value in row {
                    assert!(value.is_finite(), "pose must stay finite");
                }
            }
        }
    }
}

/// AC-3: unmapped numeric equipment selects the declared default and is
/// reported, never converted into a fabricated slot mapping.
#[test]
fn unmapped_equipment_is_explicit_default() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);

    let plain = EntityEquipment::default();
    let raw = EntityEquipment {
        slots_19_21: [7, 11, 0, 4, 9],
        packed_23: 0x2345,
        param_25: -3,
        equip_byte_27: 6,
        equip_word_28: 12,
        equip_word_2a: 13,
        equip_word_2c: 14,
        extra_slots: [1, 2, 3, 4, 5, 6],
        is_riding: false,
    };
    let raw_before = raw.clone();

    let build = |equipment: &EntityEquipment| {
        build_player_visual(
            &vfs,
            &registry,
            &PlayerVisualRequest {
                figure: 0,
                sex: 1,
                mounted: false,
                equipment,
                action: LogicalAction::NormalStand,
            },
        )
        .expect("declared default player paperdoll")
    };

    let plain_visual = build(&plain);
    let raw_visual = build(&raw);

    assert_eq!(plain_visual.equipment_note.raw_words_present, 0);
    assert!(!plain_visual.equipment_note.unmapped_raw_equipment);

    // 4 nonzero slots_19_21 + packed_23 + param_25 + equip_byte_27 + three
    // equip words + 6 nonzero extra slots.
    assert_eq!(raw_visual.equipment_note.raw_words_present, 16);
    assert!(raw_visual.equipment_note.unmapped_raw_equipment);

    // Raw IDs never select parts: the declared default is used either way.
    assert_eq!(raw_visual.resolved, plain_visual.resolved);
    let declared = registry
        .resolve_default_player_paperdoll(
            &vfs,
            raw_visual.selection.body_type,
            false,
            None,
            LogicalAction::NormalStand,
        )
        .expect("declared default loadout");
    assert_eq!(raw_visual.resolved, declared);

    // The raw equipment stays untouched for FEAT-14 (`TODO(FEAT-14-EQUIP)`).
    assert_eq!(raw, raw_before);
}

/// The entity adapter feeds the builder from the authoritative entity without
/// mutating it (mount state comes from `EntityEquipment::is_riding`, action from
/// `NpcDoing::to_logical_action`).
#[test]
fn request_from_entity_preserves_authoritative_state() {
    let mut entity = player_entity();
    entity.figure = 2;
    entity.sex = 2;
    entity.doing = NpcDoing::Stand;
    entity.equipment.is_riding = true;
    entity.equipment.equip_byte_27 = 5;

    let request = PlayerVisualRequest::from_entity(&entity);
    assert_eq!(request.figure, 2);
    assert_eq!(request.sex, 2);
    assert!(request.mounted);
    assert_eq!(request.action, LogicalAction::NormalStand);
    assert_eq!(request.equipment.equip_byte_27, 5);

    let before = entity.clone();
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let built = build_player_visual(&vfs, &registry, &request).expect("mounted female paperdoll");

    assert_eq!(built.selection.body_type, CharacterBodyType::SexyFemale);
    assert!(built.paperdoll.mount.is_some());
    assert_eq!(entity.doing, before.doing);
    assert_eq!(entity.equipment, before.equipment);
}

/// The mount clip helper must not be mistaken for the gameplay action owner:
/// `PaperdollCharacter::set_clip` is head/body/leg only.
#[test]
fn paperdoll_set_clip_ignores_mount_by_design() {
    let mut paperdoll = PaperdollCharacter::new();
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let built = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: true,
            equipment: &EntityEquipment::default(),
            action: LogicalAction::NormalStand,
        },
    )
    .expect("mounted paperdoll");

    paperdoll.mount = built.paperdoll.mount.clone();
    let mount_clip = paperdoll
        .mount
        .as_ref()
        .and_then(|mount| mount.get_active_clip())
        .map(|clip| clip.name.clone());
    paperdoll.set_clip("__no_such_clip__");
    let after = paperdoll
        .mount
        .as_ref()
        .and_then(|mount| mount.get_active_clip())
        .map(|clip| clip.name.clone());
    assert_eq!(mount_clip, after);
}
