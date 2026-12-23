//! `TASK-11-06-02`: player body selection, paperdoll composition and mount sockets.
//!
//! Real-asset fixtures fail clearly when the client folder or packages are
//! unavailable: there is no silent skip and no early return.
//!
//! The expectations are independent of the builder: identity comes from the
//! canonical factory table, part/socket expectations from the registry plus
//! `PaperdollCharacter`'s documented socket names (`s_rider`/`Bone01` on the
//! mount, `S_HL`/`S_HR` on the body).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_render::{
    read_vfs_gbk, AnimationSetFile, CharacterBodyType, LogicalAction, NpcResRegistry,
    PaperdollCharacter, PlayerEquipmentIds,
};

mod player_equip_common;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    body_type_for_figure, build_player_visual, load_npc_registry, select_player_body,
    sex_for_figure, EntityEquipment, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind,
    PlayerNormalSyncMirror, PlayerPartKind, PlayerVisualError, PlayerVisualRequest, WorldEntity,
    WorldError, MAX_VERIFIED_FIGURE,
};

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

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

/// Unique scratch directory per overlay, removed on drop so concurrent tests
/// never share a fixed overlay path.
struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_11_06_02_{tag}_{}_{id}", std::process::id()));
        if root.exists() {
            let _ = std::fs::remove_dir_all(&root);
        }
        std::fs::create_dir_all(&root).expect("overlay scratch dir");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for OverlayGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn overlay_disk_path(guard: &OverlayGuard, virtual_path: &str) -> PathBuf {
    virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(guard.path().to_path_buf(), |p, s| p.join(s))
}

/// Serves `bytes` at `virtual_path` through a `DiskFirst` overlay plus the three
/// real packages, keeping every other asset real.
fn overlay_vfs_with(guard: &OverlayGuard, virtual_path: &str, bytes: &[u8]) -> VirtualFileSystem {
    let disk_path = overlay_disk_path(guard, virtual_path);
    std::fs::create_dir_all(disk_path.parent().expect("overlay parent")).expect("overlay dirs");
    std::fs::write(&disk_path, bytes).expect("overlay file");
    let mut vfs = VirtualFileSystem::new(guard.path(), FindFileMode::DiskFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak = PakArchive::open(Path::new(REAL_CLIENT_DIR).join("data").join(pak_name))
            .unwrap_or_else(|e| panic!("overlay open {pak_name}: {e}"));
        vfs.add_package(pak);
    }
    vfs
}

fn read_u32_le(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]) as usize
}

fn patch_f32(bytes: &mut [u8], offset: usize, value: f32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn patch_u32_le(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Byte offset just past the clip whose header starts at `cursor`.
///
/// Mirrors `AnimationSetFile::parse`'s walk so a clip's own fields can be
/// located in real bytes without decoding its GBK name.
fn clip_end_offset(bytes: &[u8], cursor: usize) -> usize {
    match read_u32_le(bytes, cursor) as u32 {
        10 => {
            let bones = read_u32_le(bytes, cursor + 34);
            let frames = read_u32_le(bytes, cursor + 38);
            cursor + 34 + 12 + bones * 30 + bones * frames * 64
        }
        1 | 2 => {
            let verts = read_u32_le(bytes, cursor + 38);
            let frames = read_u32_le(bytes, cursor + 42);
            cursor + 34 + 4 + 12 + verts * 4 + verts * frames * 12
        }
        100 => {
            let count1 = read_u32_le(bytes, cursor + 34);
            let count2 = read_u32_le(bytes, cursor + 38);
            cursor + 34 + 8 + 16 + count1 * count2 * 8
        }
        other => panic!("unexpected anim_type {other} in test fixture walk"),
    }
}

/// `(frame_count_offset, frame_interval_offset)` of the clip at `index`.
fn clip_timing_offsets(bytes: &[u8], index: usize) -> (usize, usize) {
    let mut cursor = 12usize;
    for _ in 0..index {
        cursor = clip_end_offset(bytes, cursor);
    }
    match read_u32_le(bytes, cursor) as u32 {
        10 => (cursor + 38, cursor + 42),
        1 | 2 => (cursor + 42, cursor + 46),
        other => panic!("clip {index} carries no frame timing (anim_type {other})"),
    }
}

/// Byte offset of the first float of bone 0's offset matrix in a real mesh.
fn first_bone_matrix_offset(mesh_bytes: &[u8]) -> usize {
    let bone_off = read_u32_le(mesh_bytes, 0xbc);
    let num_children = read_u32_le(mesh_bytes, bone_off + 4 + 60);
    bone_off + 4 + 64 + num_children * 30
}

/// Registry whose `标准男主角` row references an absent table for one slot.
///
/// This is the state `NpcResRegistry::load_from_vfs` produces when a referenced
/// part table is absent: the table read fails and is skipped, so the slot
/// resolves to `None` instead of failing the registry load.
fn registry_with_missing_part(registry: &NpcResRegistry, slot: PlayerPartKind) -> NpcResRegistry {
    let mut mutated = registry.clone();
    let entry = mutated
        .character_types
        .get_mut(CharacterBodyType::StandardMale.as_str())
        .expect("标准男主角 row");
    let missing = format!("__missing_{slot}.txt");
    let orig_table = match slot {
        PlayerPartKind::Head => std::mem::replace(&mut entry.head_table, missing),
        PlayerPartKind::Body => std::mem::replace(&mut entry.body_table, missing),
        PlayerPartKind::Leg => std::mem::replace(&mut entry.leg_table, missing),
        PlayerPartKind::Mount => std::mem::replace(&mut entry.mount_table, missing),
        other => panic!("not a loadout slot: {other}"),
    };
    mutated.equipment_part_rows.remove(&orig_table);
    mutated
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
        route: 0,
        current_camp: 0,
        name: "TestHero".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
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
        action_durations: Default::default(),
        duration_fallbacks: 0,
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
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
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
    let mut armed = player_entity();
    player_equip_common::arm_with_dual_sabers(&mut armed, &registry);
    let equipment = armed.equipment;

    let unmounted = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            equipment: &equipment,
            action: LogicalAction::NormalStand,
            skill_clip: None,
            speed_percent_override: None,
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
            skill_clip: None,
            speed_percent_override: None,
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
        ids: Default::default(),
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
                skill_clip: None,
                speed_percent_override: None,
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
        .resolve_player_paperdoll_by_ids(
            &vfs,
            raw_visual.selection.body_type,
            &PlayerEquipmentIds {
                show_coat: true,
                ..PlayerEquipmentIds::default()
            },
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
            skill_clip: None,
            speed_percent_override: None,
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

/// `TASK-11-06-17`: an unresolved required part is a failed build, not an
/// incomplete-but-successful paperdoll; weapon sides stay legitimately optional.
#[test]
fn player_missing_required_parts_are_errors() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let equipment = EntityEquipment::default();
    let request = |mounted: bool| PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
    };

    // Healthy control: unmodified real assets build for all four verified
    // identities, mounted and unmounted. This is the independent expectation
    // the failure cases are compared against.
    for (figure, sex) in [(0u8, 1u8), (1, 1), (2, 2), (3, 2)] {
        for mounted in [false, true] {
            build_player_visual(
                &vfs,
                &registry,
                &PlayerVisualRequest {
                    figure,
                    sex,
                    mounted,
                    equipment: &equipment,
                    action: LogicalAction::NormalStand,
                    skill_clip: None,
                    speed_percent_override: None,
                },
            )
            .unwrap_or_else(|e| panic!("healthy build figure {figure} mounted {mounted}: {e}"));
        }
    }

    // Every required character slot must resolve before admission.
    for slot in [
        PlayerPartKind::Head,
        PlayerPartKind::Body,
        PlayerPartKind::Leg,
    ] {
        let broken = registry_with_missing_part(&registry, slot);
        match build_player_visual(&vfs, &broken, &request(false)) {
            Err(WorldError::PlayerVisual(PlayerVisualError::UnresolvedPart {
                body_type,
                part,
            })) => {
                assert_eq!(part, slot, "the failing slot must be named");
                assert_eq!(body_type, CharacterBodyType::StandardMale.as_str());
            }
            other => panic!("slot {slot}: expected UnresolvedPart, got {other:?}"),
        }
        // A valid sibling still builds from the untouched real registry.
        build_player_visual(&vfs, &registry, &request(false)).expect("sibling survives");
    }

    // The mount table is optional while unmounted and required while mounted.
    let broken_mount = registry_with_missing_part(&registry, PlayerPartKind::Mount);
    build_player_visual(&vfs, &broken_mount, &request(false))
        .expect("an unmounted build does not require the mount table");
    match build_player_visual(&vfs, &broken_mount, &request(true)) {
        Err(WorldError::PlayerVisual(PlayerVisualError::UnresolvedPart { part, .. })) => {
            assert_eq!(part, PlayerPartKind::Mount);
        }
        other => panic!("mounted build without a mount table must fail, got {other:?}"),
    }

    // Weapon sides are legitimately optional: clearing weapon rows while a
    // weapon is equipped yields a successful build with no weapon meshes.
    let mut armed_entity = player_entity();
    player_equip_common::arm_with_dual_sabers(&mut armed_entity, &registry);
    let mut no_weapon = registry.clone();
    no_weapon.weapon_rows.clear();
    let unarmed_build = build_player_visual(
        &vfs,
        &no_weapon,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            equipment: &armed_entity.equipment,
            action: LogicalAction::NormalStand,
            skill_clip: None,
            speed_percent_override: None,
        },
    )
    .expect("absent weapon sides must not fail the build");
    assert!(unarmed_build.resolved.left_weapon.is_none());
    assert!(unarmed_build.resolved.right_weapon.is_none());
}

/// `TASK-11-06-18`: non-finite renderer-consumed data is rejected for every
/// player part, including weapons and the mount.
#[test]
fn player_nonfinite_geometry_is_rejected() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let mut armed = player_entity();
    player_equip_common::arm_with_dual_sabers(&mut armed, &registry);
    let equipment = armed.equipment;
    let request = |mounted: bool| PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
    };

    // Real-resource identity comes from a healthy build, not from constructed paths.
    let healthy = build_player_visual(&vfs, &registry, &request(false)).expect("healthy build");
    let body_path = healthy
        .resolved
        .body
        .as_ref()
        .expect("healthy body part")
        .mesh_path
        .clone();
    let weapon_path = healthy
        .resolved
        .right_weapon
        .as_ref()
        .expect("healthy right weapon")
        .mesh_path
        .clone();
    let mounted_healthy =
        build_player_visual(&vfs, &registry, &request(true)).expect("healthy mounted build");
    let mount_path = mounted_healthy
        .resolved
        .mount
        .as_ref()
        .expect("healthy mount part")
        .mesh_path
        .clone();

    let body_bytes = read_vfs_gbk(&vfs, &body_path).expect("body mesh bytes");
    let pos_off = read_u32_le(&body_bytes, 0x9c);
    let normal_off = read_u32_le(&body_bytes, 0xa0);
    let uv_off = read_u32_le(&body_bytes, 0xa8);
    let bone_matrix_off = first_bone_matrix_offset(&body_bytes);

    for (tag, offset, value, reason_fragment) in [
        (
            "nan_body_position",
            pos_off,
            f32::NAN,
            "non-finite position",
        ),
        (
            "inf_body_position",
            pos_off,
            f32::INFINITY,
            "non-finite position",
        ),
        (
            "nan_body_matrix",
            bone_matrix_off,
            f32::NAN,
            "non-finite offset matrix",
        ),
    ] {
        let mut bytes = body_bytes.clone();
        patch_f32(&mut bytes, offset, value);
        let guard = OverlayGuard::new(tag);
        let overlay = overlay_vfs_with(&guard, &body_path, &bytes);
        let overlay_registry = real_registry(&overlay);
        match build_player_visual(&overlay, &overlay_registry, &request(false)) {
            Err(WorldError::PlayerVisual(PlayerVisualError::InvalidGeometry {
                part,
                reason,
                ..
            })) => {
                assert_eq!(part, PlayerPartKind::Body, "case {tag}");
                assert!(
                    reason.contains(reason_fragment),
                    "case {tag}: reason '{reason}' must mention '{reason_fragment}'"
                );
            }
            other => panic!("case {tag}: expected InvalidGeometry, got {other:?}"),
        }
        // No broken model crosses the boundary and a valid sibling still builds.
        build_player_visual(&vfs, &registry, &request(false)).expect("sibling survives");
    }

    // Non-finite normals and UVs are sanitized during `MeshFile::parse`
    // (docs/evidence/mesh-nonfinite-vertex-sanitization.md §2–§3) and pass
    // player visual admission with finite defaults.
    {
        let mut bytes = body_bytes.clone();
        patch_f32(&mut bytes, normal_off, f32::NAN);
        let guard = OverlayGuard::new("nan_body_normal");
        let overlay = overlay_vfs_with(&guard, &body_path, &bytes);
        let overlay_registry = real_registry(&overlay);
        let sanitized = build_player_visual(&overlay, &overlay_registry, &request(false))
            .expect("nan_body_normal must be sanitized and accepted");
        let body = sanitized.paperdoll.body.as_ref().expect("body model");
        assert_eq!(body.mesh.vertices[0].normal, [0.0, 1.0, 0.0]);
        assert!(body
            .mesh
            .vertices
            .iter()
            .all(|v| v.normal.iter().all(|c| c.is_finite())));
    }
    {
        let mut bytes = body_bytes.clone();
        patch_f32(&mut bytes, uv_off, f32::INFINITY);
        let guard = OverlayGuard::new("inf_body_uv");
        let overlay = overlay_vfs_with(&guard, &body_path, &bytes);
        let overlay_registry = real_registry(&overlay);
        let sanitized = build_player_visual(&overlay, &overlay_registry, &request(false))
            .expect("inf_body_uv must be sanitized and accepted");
        let body = sanitized.paperdoll.body.as_ref().expect("body model");
        let healthy_body = healthy.paperdoll.body.as_ref().expect("healthy body model");
        let uv0 = body.mesh.vertices[0].uv;
        assert_eq!(uv0[0], 0.0);
        assert!(uv0[1].is_finite());
        assert_eq!(uv0[1], healthy_body.mesh.vertices[0].uv[1]);
    }

    // Weapon geometry is admitted through the same boundary.
    let weapon_bytes = read_vfs_gbk(&vfs, &weapon_path).expect("weapon mesh bytes");
    let weapon_pos_off = read_u32_le(&weapon_bytes, 0x9c);
    let mut nan_weapon = weapon_bytes.clone();
    patch_f32(&mut nan_weapon, weapon_pos_off, f32::NAN);
    let guard = OverlayGuard::new("nan_weapon_position");
    let overlay = overlay_vfs_with(&guard, &weapon_path, &nan_weapon);
    let overlay_registry = real_registry(&overlay);
    match build_player_visual(&overlay, &overlay_registry, &request(false)) {
        Err(WorldError::PlayerVisual(PlayerVisualError::InvalidGeometry { part, .. })) => {
            // The default single blade resolves one mesh for both hands and the
            // left side is admitted first, so either weapon slot may be named.
            assert!(
                matches!(
                    part,
                    PlayerPartKind::LeftWeapon | PlayerPartKind::RightWeapon
                ),
                "weapon geometry must be rejected on a weapon slot, got {part}"
            );
        }
        other => panic!("expected weapon InvalidGeometry, got {other:?}"),
    }

    // Mount geometry is admitted through the same boundary.
    let mount_bytes = read_vfs_gbk(&vfs, &mount_path).expect("mount mesh bytes");
    let mount_pos_off = read_u32_le(&mount_bytes, 0x9c);
    let mut nan_mount = mount_bytes.clone();
    patch_f32(&mut nan_mount, mount_pos_off, f32::NAN);
    let guard = OverlayGuard::new("nan_mount_position");
    let overlay = overlay_vfs_with(&guard, &mount_path, &nan_mount);
    let overlay_registry = real_registry(&overlay);
    match build_player_visual(&overlay, &overlay_registry, &request(true)) {
        Err(WorldError::PlayerVisual(PlayerVisualError::InvalidGeometry { part, .. })) => {
            assert_eq!(part, PlayerPartKind::Mount);
        }
        other => panic!("expected mount InvalidGeometry, got {other:?}"),
    }

    build_player_visual(&vfs, &registry, &request(true))
        .expect("healthy mounted sibling survives every rejection");
}

/// `TASK-11-06-19`: an animated part whose selected clip carries no usable
/// frame timing is a failed build, even though the renderer falls back to a
/// finite bind pose for such a clip.
#[test]
fn player_invalid_animation_timing_is_rejected() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let equipment = EntityEquipment::default();
    let request = |mounted: bool| PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
    };

    // Healthy control: the untouched real clip has positive, finite timing and
    // advancing the paperdoll actually changes the body pose. Both facts are
    // read from the parsed file and the built model, not assumed.
    let healthy = build_player_visual(&vfs, &registry, &request(false)).expect("healthy build");
    let body = healthy
        .paperdoll
        .body
        .as_ref()
        .expect("healthy build must carry a body part");
    let body_clip = body
        .get_active_clip()
        .expect("healthy body must resolve its clip")
        .name
        .clone();
    let body_duration = healthy
        .paperdoll
        .current_clip_duration_ms()
        .expect("healthy body clip duration");
    assert!(
        body_duration.is_finite() && body_duration > 0.0,
        "healthy clip '{body_clip}' must have positive finite duration, got {body_duration}"
    );
    let body_bytes = read_vfs_gbk(&vfs, &healthy.resolved.body_ani_path).expect("body ani bytes");
    let body_parsed = AnimationSetFile::parse(&body_bytes).expect("real body ani parses");
    let body_index = body_parsed
        .clips
        .iter()
        .position(|clip| clip.name == body_clip)
        .expect("selected body clip exists in its own file");
    assert_eq!(
        body_duration,
        body_parsed.clips[body_index].total_duration_ms(),
        "the built duration must come from the parsed clip"
    );

    let before = body.evaluate_pose().bone_palette.clone();
    let mut advanced = healthy.paperdoll.clone();
    advanced.update(body_duration / 2.0);
    let after = advanced
        .body
        .as_ref()
        .expect("advanced body")
        .evaluate_pose()
        .bone_palette;
    assert!(
        before.iter().zip(after.iter()).any(|(a, b)| a != b),
        "advancing a usable clip '{body_clip}' must change the body pose"
    );

    // Every unusable timing shape is rejected with body/part context. Each
    // fixture is the real `.ani` with the selected clip's timing bytes changed;
    // the empty-frame case also stops the set at that clip because the parser
    // derives the next clip's offset from the frame count.
    let (body_frames_off, body_interval_off) = clip_timing_offsets(&body_bytes, body_index);
    let body_cases: [(&str, f32, &str); 4] = [
        ("zero_interval", 0.0, "frame interval is non-positive"),
        ("negative_interval", -16.0, "frame interval is non-positive"),
        ("nan_interval", f32::NAN, "frame interval is non-finite"),
        (
            "inf_interval",
            f32::INFINITY,
            "frame interval is non-finite",
        ),
    ];
    for (tag, value, fragment) in body_cases {
        let mut bytes = body_bytes.clone();
        patch_f32(&mut bytes, body_interval_off, value);
        let guard = OverlayGuard::new(tag);
        let overlay = overlay_vfs_with(&guard, &healthy.resolved.body_ani_path, &bytes);
        let overlay_registry = real_registry(&overlay);
        match build_player_visual(&overlay, &overlay_registry, &request(false)) {
            Err(WorldError::PlayerVisual(PlayerVisualError::InvalidAnimationTiming {
                body_type,
                part,
                clip,
                reason,
            })) => {
                assert_eq!(
                    part,
                    PlayerPartKind::Body,
                    "case {tag} must blame the body animation"
                );
                assert_eq!(clip, body_clip, "case {tag}");
                assert_eq!(body_type, CharacterBodyType::StandardMale.as_str());
                assert!(
                    reason.contains(fragment),
                    "case {tag}: reason '{reason}' must mention '{fragment}'"
                );
            }
            other => panic!("case {tag}: expected InvalidAnimationTiming, got {other:?}"),
        }
        // No broken model crosses the boundary and a valid sibling still builds.
        build_player_visual(&vfs, &registry, &request(false)).expect("sibling survives");
    }

    // Empty frame range: the parser accepts a zero frame count, and
    // `evaluate_pose` then returns the bind pose for a clip with no frames.
    let mut no_frames = body_bytes.clone();
    patch_u32_le(&mut no_frames, 8, (body_index + 1) as u32);
    patch_u32_le(&mut no_frames, body_frames_off, 0);
    let guard = OverlayGuard::new("empty_frame_range");
    let overlay = overlay_vfs_with(&guard, &healthy.resolved.body_ani_path, &no_frames);
    let overlay_registry = real_registry(&overlay);
    match build_player_visual(&overlay, &overlay_registry, &request(false)) {
        Err(WorldError::PlayerVisual(PlayerVisualError::InvalidAnimationTiming {
            part,
            reason,
            ..
        })) => {
            assert_eq!(part, PlayerPartKind::Body);
            assert!(
                reason.contains("has no frames"),
                "empty frame range reason: '{reason}'"
            );
        }
        other => panic!("expected InvalidAnimationTiming for an empty frame range, got {other:?}"),
    }

    // The mount animation is gated on its own path, not through the rider's.
    let mounted_healthy =
        build_player_visual(&vfs, &registry, &request(true)).expect("healthy mounted build");
    let mount = mounted_healthy
        .paperdoll
        .mount
        .as_ref()
        .expect("healthy mounted build must carry a mount part");
    let mount_clip = mount
        .get_active_clip()
        .expect("healthy mount must resolve its clip")
        .name
        .clone();
    let mount_duration = mount
        .get_active_clip()
        .map(|clip| clip.total_duration_ms())
        .expect("mount clip duration");
    assert!(
        mount_duration.is_finite() && mount_duration > 0.0,
        "healthy mount clip '{mount_clip}' must have positive finite duration, got {mount_duration}"
    );
    let mount_ani_path = mounted_healthy
        .resolved
        .mount_ani_path
        .clone()
        .expect("mounted build must resolve a mount animation path");
    let mount_bytes = read_vfs_gbk(&vfs, &mount_ani_path).expect("mount ani bytes");
    let mount_parsed = AnimationSetFile::parse(&mount_bytes).expect("real mount ani parses");
    let mount_index = mount_parsed
        .clips
        .iter()
        .position(|clip| clip.name == mount_clip)
        .expect("selected mount clip exists in its own file");
    let (_, mount_interval_off) = clip_timing_offsets(&mount_bytes, mount_index);
    for (tag, value, fragment) in [
        (
            "mount_zero_interval",
            0.0f32,
            "frame interval is non-positive",
        ),
        (
            "mount_negative_interval",
            -8.0,
            "frame interval is non-positive",
        ),
        (
            "mount_nan_interval",
            f32::NAN,
            "frame interval is non-finite",
        ),
    ] {
        let mut bytes = mount_bytes.clone();
        patch_f32(&mut bytes, mount_interval_off, value);
        let guard = OverlayGuard::new(tag);
        let overlay = overlay_vfs_with(&guard, &mount_ani_path, &bytes);
        let overlay_registry = real_registry(&overlay);
        match build_player_visual(&overlay, &overlay_registry, &request(true)) {
            Err(WorldError::PlayerVisual(PlayerVisualError::InvalidAnimationTiming {
                part,
                clip,
                reason,
                ..
            })) => {
                assert_eq!(
                    part,
                    PlayerPartKind::Mount,
                    "case {tag} must blame the mount animation"
                );
                assert_eq!(clip, mount_clip, "case {tag}");
                assert!(
                    reason.contains(fragment),
                    "case {tag}: reason '{reason}' must mention '{fragment}'"
                );
            }
            other => panic!("case {tag}: expected InvalidAnimationTiming, got {other:?}"),
        }
        build_player_visual(&vfs, &registry, &request(true))
            .expect("mounted sibling survives every rejection");
    }

    // Static weapon parts stay legitimate: they have no animation set.
    build_player_visual(&vfs, &registry, &request(false))
        .expect("static weapons must not require animation timing");
}

#[test]
fn real_pak_player_skill_casts_resolve_distinct_clips_and_fallback_safely() {
    use jx2_combat::SkillTable;
    use jx2_render::IsometricCamera;
    use jx2_world::{
        ActiveCastState, EntityVisualModel, NameColorPalette, NpcCommand, NpcTemplateTable,
        OverheadDisplayOptions, RegionCoord, WorldRenderBridge, WorldState,
    };
    use std::sync::Arc;

    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in [
        "shiina.pak",
        "update.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "image.pak",
    ] {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    let vfs = Arc::new(vfs);

    let templates = NpcTemplateTable::from_vfs(&vfs).expect("load NpcTemplateTable");
    let skills = SkillTable::from_vfs(&vfs).expect("load SkillTable");
    let mut world = WorldState::new(templates).with_skills(skills);
    let active_center = RegionCoord::new(3, 3);
    world.recenter_region_window(active_center);
    let active_mps = (3 * 512 + 128, 3 * 1024 + 128);

    let mut entity = player_entity();
    entity.figure = 0;
    entity.sex = 1;
    let spatial =
        jx2_world::mps_to_map(jx2_world::WorldMpsCoord::new(active_mps.0, active_mps.1, 0));
    entity.spatial = spatial;
    let player_key = world.spawn_entity(entity).expect("spawn player");
    world
        .set_entity_subcell_pos(player_key, spatial)
        .expect("place player in active region");
    assert!(world.bind_local_player_counterpart(player_key, 10_001));

    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("init WorldRenderBridge");
    let camera = IsometricCamera::with_focus(active_mps.0, active_mps.1, 1280, 720);
    let palette = NameColorPalette::from_vfs(&vfs).expect("load NameColorPalette");
    let options = OverheadDisplayOptions::default();

    let active_body_clip = |bridge: &WorldRenderBridge| -> String {
        let inst = bridge.get_visual(player_key).unwrap_or_else(|| {
            panic!(
                "player visual must stay cached and never blacklisted; failure={:?}",
                bridge.failure_for(player_key)
            )
        });
        assert!(bridge.failure_for(player_key).is_none());
        match &inst.model {
            EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => paperdoll
                .body
                .as_ref()
                .and_then(|b| b.active_clip.clone())
                .expect("body must have active clip"),
            other => panic!("expected PlayerPaperdoll, got {other:?}"),
        }
    };

    let start_cast = |world: &mut WorldState, skill_id: u16, doing: NpcDoing| {
        let e = world.get_mut(player_key).expect("player exists");
        let seq = e.allocate_cast_seq();
        let _ = e.apply_command(NpcCommand::Stand);
        assert!(e.apply_command(NpcCommand::Attack {
            target_x: active_mps.0 + 64,
            target_y: active_mps.1,
            frames: Some(18),
        }));
        e.doing = doing;
        e.active_cast = Some(ActiveCastState {
            skill_id,
            skill_level: 1,
            target: jx2_protocol::WireAttackTarget::GroundMps {
                x: active_mps.0 + 64,
                y: active_mps.1,
            },
            release_frame: 6,
            total_frames: 18,
            released: doing == NpcDoing::Cast,
            cooldown_delay_ticks: 0,
            cast_seq: seq,
            chain_depth: 0,
        });
    };

    // 1. Skill 20 (轻功): Burst `轻功-跃起` -> Cast `轻功-落地`.
    start_cast(&mut world, 20, NpcDoing::Attack);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let clip_20_burst = active_body_clip(&bridge);
    assert_eq!(clip_20_burst, "轻功-跃起");

    {
        let e = world.get_mut(player_key).unwrap();
        e.doing = NpcDoing::Cast;
        if let Some(cast) = e.active_cast.as_mut() {
            cast.released = true;
        }
    }
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let clip_20_end = active_body_clip(&bridge);
    assert_eq!(clip_20_end, "轻功-落地");

    // 2. Skill 26 (金钟罩): `金钟罩(刀)` and consecutive cast elapsed_ms reset.
    start_cast(&mut world, 26, NpcDoing::Attack);
    bridge.advance_visuals(&world, 120.0);
    let clip_26 = active_body_clip(&bridge);
    assert_eq!(clip_26, "金钟罩(刀)");
    let elapsed_mid = match &bridge.get_visual(player_key).unwrap().model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => paperdoll.elapsed_ms,
        _ => unreachable!(),
    };
    assert!(elapsed_mid > 0.0, "elapsed_ms must advance mid-cast");

    start_cast(&mut world, 26, NpcDoing::Attack);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let elapsed_recast = match &bridge.get_visual(player_key).unwrap().model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => paperdoll.elapsed_ms,
        _ => unreachable!(),
    };
    assert_eq!(
        elapsed_recast, 0.0,
        "consecutive cast of same skill must reset elapsed_ms to 0.0"
    );

    // 3. Skill 44 (如来神掌): Burst `如来神掌_动作组合1起跳` -> Cast `如来神掌_动作组合1发掌`.
    start_cast(&mut world, 44, NpcDoing::Attack);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let clip_44_burst = active_body_clip(&bridge);
    assert_eq!(clip_44_burst, "如来神掌_动作组合1起跳");

    {
        let e = world.get_mut(player_key).unwrap();
        e.doing = NpcDoing::Cast;
        if let Some(cast) = e.active_cast.as_mut() {
            cast.released = true;
        }
    }
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let clip_44_end = active_body_clip(&bridge);
    assert_eq!(clip_44_end, "如来神掌_动作组合1发掌");

    // 4. Skill 1 (空手): resolves `空手攻击00`/`01`/`02`, distinct from skills 20/26/44.
    start_cast(&mut world, 1, NpcDoing::Attack);
    let _ = bridge.collect_scene(&world, &camera, &palette, &options);
    let clip_1 = active_body_clip(&bridge);
    assert!(
        clip_1.starts_with("空手攻击0"),
        "skill 1 normal attack must resolve 空手攻击0N, got '{clip_1}'"
    );
    assert_ne!(clip_1, clip_20_burst);
    assert_ne!(clip_1, clip_26);
    assert_ne!(clip_1, clip_44_burst);

    // 5. Missing skill clip / alternate body types never delete or blacklist the caster.
    let registry = real_registry(&vfs);
    for (figure, sex) in [(0u8, 1u8), (1, 1), (2, 2), (3, 2)] {
        {
            let e = world.get_mut(player_key).unwrap();
            e.figure = figure;
            e.sex = sex;
        }
        start_cast(&mut world, 26, NpcDoing::Attack);
        let _ = bridge.collect_scene(&world, &camera, &palette, &options);
        assert!(
            bridge.get_visual(player_key).is_some(),
            "figure {figure} casting skill 26 must remain visible (with fallback if needed)"
        );
        assert!(bridge.failure_for(player_key).is_none());

        let eq = world.get(player_key).unwrap().equipment.clone();
        let built_missing = build_player_visual(
            &vfs,
            &registry,
            &PlayerVisualRequest {
                figure,
                sex,
                mounted: false,
                equipment: &eq,
                action: LogicalAction::Attack1,
                skill_clip: Some("不存在的技能动作999".to_string()),
                speed_percent_override: Some(150),
            },
        )
        .expect("missing skill clip must fall back without error");
        assert!(built_missing.paperdoll.body.is_some());
        assert_eq!(built_missing.paperdoll.speed_percent, 150.0);
    }
}
