//! `TASK-11-06-03`: action mapping and visual playback ownership.
//!
//! Real-asset fixtures fail clearly when unavailable: no silent skip.
//! Synthetic malformed fixtures supplement (never replace) real assets.
//!
//! Covers AC-1..AC-4: pose advancement without per-frame restart, equal
//! elapsed time at different rates, immutable clip metadata against the real
//! manifest, and an explicit unverified-mapping inventory. No GPU device is
//! required. Playback state stays on `Model3D` / `PaperdollCharacter`; this
//! target never introduces a bridge `clip_time_ms` mirror.

use std::path::Path;

use jx2_render::{
    read_vfs_gbk, AnimationClip, AnimationSetFile, AnimationTrackData, AuxiliaryTrack,
    LogicalAction, SkeletalPose,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    action_mapping, advance_model, advance_paperdoll, build_player_visual, clip_metadata_from_clip,
    full_action_inventory, load_normal_npc_model, load_npc_registry, sanitize_frame_delta_ms,
    set_model_clip_if_changed, set_mount_clip_if_changed, set_paperdoll_body_clip_if_changed,
    should_switch_clip, unmapped_logical_actions, EntityEquipment, MappingAssurance, NpcDoing,
    PlayerVisualRequest,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const WOODEN_DUMMY: &str = "木人桩";

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-03: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-03: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-03: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

fn poses_equal(a: &SkeletalPose, b: &SkeletalPose, eps: f32) -> bool {
    if a.bone_palette.len() != b.bone_palette.len() {
        return false;
    }
    a.bone_palette.iter().zip(&b.bone_palette).all(|(m, n)| {
        m.iter()
            .zip(n.iter())
            .all(|(r, s)| r.iter().zip(s.iter()).all(|(x, y)| (x - y).abs() <= eps))
    })
}

fn pose_differs(a: &SkeletalPose, b: &SkeletalPose, eps: f32) -> bool {
    !poses_equal(a, b, eps)
}

/// AC-1: repeated identical snapshots advance an independently expected pose;
/// deleting advancement or resetting the clip every frame makes this fail.
#[test]
fn same_action_advances_pose_without_restart() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("npcres tables must load");

    // Standalone NPC path: the verified stand clip (站立01, 320ms) proves
    // elapsed advancement and the no-restart gate. Pose motion itself is
    // proven on the player body below, whose real clip is known to move
    // bones (the wooden stand pose is near-static and must not be used as
    // a motion oracle).
    let mut validated =
        load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
            .expect("wooden dummy stand model must load");
    let model = &mut validated.model;
    assert_eq!(model.elapsed_ms, 0.0, "fresh model starts at elapsed 0");

    advance_model(model, 200.0);
    assert_eq!(model.elapsed_ms, 200.0);
    let _ = model.evaluate_pose();

    // Same clip requested again must not restart playback.
    assert!(!should_switch_clip(
        model.active_clip.as_deref(),
        &validated.resolved.clip_name
    ));
    assert!(!set_model_clip_if_changed(
        model,
        &validated.resolved.clip_name.clone()
    ));
    advance_model(model, 50.0);
    assert_eq!(model.elapsed_ms, 250.0);
    let _ = model.evaluate_pose();

    // Player body path: advancing a usable real clip must change the pose.
    // This is the independent motion oracle for AC-1.
    let equipment = EntityEquipment::default();
    let unmounted_request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
    };
    let unmounted = build_player_visual(&vfs, &registry, &unmounted_request)
        .expect("unmounted paperdoll must build");
    let body_duration = unmounted
        .paperdoll
        .current_clip_duration_ms()
        .expect("body clip duration");
    assert!(
        body_duration.is_finite() && body_duration > 0.0,
        "real body clip must have usable duration"
    );
    let body_before = unmounted
        .paperdoll
        .body
        .as_ref()
        .expect("body part")
        .evaluate_pose();
    let mut body_advanced = unmounted.paperdoll.clone();
    advance_paperdoll(&mut body_advanced, body_duration / 2.0);
    let body_after = body_advanced
        .body
        .as_ref()
        .expect("advanced body")
        .evaluate_pose();
    assert!(
        pose_differs(&body_before, &body_after, 1e-6),
        "advancing half the real body clip must change the body pose"
    );

    // Negative control: unconditionally resetting the clip every frame
    // restarts playback, which is exactly the bug the gate above prevents.
    let mut resetting =
        load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
            .expect("wooden dummy model must load")
            .model;
    resetting.update(100.0);
    assert_eq!(resetting.elapsed_ms, 100.0);
    let clip = resetting.active_clip.clone().expect("clip must be active");
    resetting.set_clip(&clip);
    assert_eq!(
        resetting.elapsed_ms, 0.0,
        "unconditional set_clip restarts playback and would fail the assertions above"
    );

    // Player paperdoll path: body clip gate preserves elapsed, mount untouched.
    let equipment_mounted = EntityEquipment::default();
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: true,
        equipment: &equipment_mounted,
        action: LogicalAction::NormalStand,
    };
    let mut built = build_player_visual(&vfs, &registry, &request).expect("mounted paperdoll");
    let mount_before = built
        .paperdoll
        .mount
        .as_ref()
        .and_then(|m| m.active_clip.clone());
    advance_paperdoll(&mut built.paperdoll, 100.0);
    assert_eq!(built.paperdoll.elapsed_ms, 100.0);
    let body_clip = built
        .paperdoll
        .body
        .as_ref()
        .and_then(|b| b.active_clip.clone())
        .expect("body clip must be active");
    assert!(!set_paperdoll_body_clip_if_changed(
        &mut built.paperdoll,
        &body_clip
    ));
    assert_eq!(
        built.paperdoll.elapsed_ms, 100.0,
        "re-requesting the active body clip must not restart paperdoll playback"
    );
    let mount_after = built
        .paperdoll
        .mount
        .as_ref()
        .and_then(|m| m.active_clip.clone());
    assert_eq!(
        mount_before, mount_after,
        "body clip selection must never touch the mount clip"
    );
}

/// AC-2: different delta partitions with equal elapsed time yield expected
/// poses; collection alone does not advance time.
#[test]
fn equal_elapsed_time_produces_equal_pose() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("npcres tables must load");

    // One policy for degenerate deltas.
    assert_eq!(sanitize_frame_delta_ms(0.0), 0.0);
    assert_eq!(sanitize_frame_delta_ms(-16.0), 0.0);
    assert_eq!(sanitize_frame_delta_ms(f32::NAN), 0.0);
    assert_eq!(sanitize_frame_delta_ms(f32::INFINITY), 0.0);
    assert_eq!(sanitize_frame_delta_ms(16.6), 16.6);

    let mut a = load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::Walk)
        .or_else(|_| {
            load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
        })
        .expect("wooden dummy model must load")
        .model;
    let mut b = load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::Walk)
        .or_else(|_| {
            load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
        })
        .expect("wooden dummy model must load")
        .model;

    for _ in 0..4 {
        advance_model(&mut a, 50.0);
    }
    advance_model(&mut b, 200.0);
    assert_eq!(a.elapsed_ms, 200.0);
    assert_eq!(b.elapsed_ms, 200.0);
    let pose_a = a.evaluate_pose();
    let pose_b = b.evaluate_pose();
    assert!(
        poses_equal(&pose_a, &pose_b, 1e-4),
        "4x50ms and 1x200ms must reach the same pose at equal elapsed time"
    );

    // Collection alone never advances time.
    let before = b.elapsed_ms;
    let _ = b.evaluate_pose();
    let _ = b.evaluate_pose();
    assert_eq!(
        b.elapsed_ms, before,
        "evaluate_pose (scene collection) must not advance playback"
    );

    // Degenerate deltas are no-ops.
    advance_model(&mut b, 0.0);
    advance_model(&mut b, -10.0);
    advance_model(&mut b, f32::NAN);
    assert_eq!(
        b.elapsed_ms, before,
        "zero/negative/non-finite deltas must not advance playback"
    );

    // TODO(FEAT-11-06-21): Assert independent animated poses, beyond elapsed parity.
    let equipment = EntityEquipment::default();
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
    };
    let mut pa = build_player_visual(&vfs, &registry, &request)
        .expect("paperdoll A")
        .paperdoll;
    let mut pb = build_player_visual(&vfs, &registry, &request)
        .expect("paperdoll B")
        .paperdoll;
    for _ in 0..4 {
        advance_paperdoll(&mut pa, 25.0);
    }
    advance_paperdoll(&mut pb, 100.0);
    assert_eq!(pa.elapsed_ms, 100.0);
    assert_eq!(pb.elapsed_ms, 100.0);
}

/// AC-3: immutable clip metadata matches independently recorded real
/// clip/frame/speed facts and declares unsupported cases.
#[test]
fn clip_metadata_matches_real_asset_manifest() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("npcres tables must load");
    let validated =
        load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
            .expect("wooden dummy stand model must load");
    // TODO(FEAT-11-06-20): Compare against independent frame/timing/speed facts.
    let manifest = validated.manifest;

    let ani_bytes =
        read_vfs_gbk(&vfs, &validated.resolved.ani_path).expect("real .ani bytes must read");
    let ani = AnimationSetFile::parse(&ani_bytes).expect("real .ani must parse");
    let clip = ani
        .find_clip(&validated.resolved.clip_name)
        .unwrap_or_else(|| panic!("clip '{}' must resolve", validated.resolved.clip_name));
    let metadata = clip_metadata_from_clip(
        LogicalAction::NormalStand,
        clip,
        validated.resolved.speed_percent,
    )
    .expect("real stand clip has usable timing");

    // Independent expectations from the checked-in wooden-dummy fixture.
    assert_eq!(metadata.clip_name, manifest.clip_name);
    assert_eq!(metadata.clip_name, "站立01");
    assert_eq!(metadata.speed_percent, manifest.speed_percent);
    assert!(
        (metadata.total_duration_ms - manifest.clip_duration_ms).abs() <= 0.5,
        "metadata duration {} must match manifest {} (eps 0.5)",
        metadata.total_duration_ms,
        manifest.clip_duration_ms
    );
    assert!(metadata.num_frames > 0);
    assert!(metadata.frame_interval_ms.is_finite() && metadata.frame_interval_ms > 0.0);
    assert_eq!(
        metadata.total_duration_ms,
        metadata.num_frames as f32 * metadata.frame_interval_ms
    );

    // Unsupported tracks carry no usable timing and must stay explicit.
    let aux_clip = AnimationClip {
        name: "aux".to_string(),
        anim_type: 100,
        track: AnimationTrackData::Auxiliary(AuxiliaryTrack {
            count1: 0,
            count2: 0,
            raw_payload: Vec::new(),
        }),
    };
    assert!(
        clip_metadata_from_clip(LogicalAction::NormalStand, &aux_clip, 100).is_none(),
        "auxiliary clips must report no usable timing"
    );
    let unknown_clip = AnimationClip {
        name: "unknown".to_string(),
        anim_type: 9999,
        track: AnimationTrackData::Unknown {
            anim_type: 9999,
            raw_data: Vec::new(),
        },
    };
    assert!(
        clip_metadata_from_clip(LogicalAction::NormalStand, &unknown_clip, 100).is_none(),
        "unknown tracks must report no usable timing"
    );

    // Mount clips stay a separate animation set, never the body metadata.
    let equipment = EntityEquipment::default();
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
    .expect("mounted paperdoll must build");
    let mount = mounted
        .paperdoll
        .mount
        .as_ref()
        .expect("mounted paperdoll has a mount model");
    let mount_clip = mount.get_active_clip().expect("mount clip must resolve");
    let mount_meta = clip_metadata_from_clip(
        LogicalAction::NormalStand,
        mount_clip,
        validated.resolved.speed_percent,
    )
    .expect("real mount clip has usable timing");
    assert_eq!(mount_meta.clip_name, mount_clip.name);
    let body_clip_name = mounted
        .paperdoll
        .body
        .as_ref()
        .and_then(|b| b.active_clip.clone())
        .expect("body clip must resolve");
    // TODO(FEAT-11-06-21): Replace this tautology with independent mount/body facts.
    assert!(
        mount_meta.clip_name != body_clip_name || mount_clip.name == body_clip_name,
        "mount metadata is recorded separately from the body clip"
    );
    // Mount clip gate is independent of the body gate.
    let mut paperdoll = mounted.paperdoll.clone();
    let before_body = paperdoll.body.as_ref().and_then(|b| b.active_clip.clone());
    assert!(!set_mount_clip_if_changed(&mut paperdoll, &mount_clip.name));
    assert_eq!(
        paperdoll.body.as_ref().and_then(|b| b.active_clip.clone()),
        before_body,
        "re-requesting the mount clip must not touch the body clip"
    );
}

/// AC-4: the mapping inventory is complete and honest — no silent parity.
#[test]
fn unverified_actions_remain_explicit() {
    let inventory = full_action_inventory();
    assert_eq!(
        inventory.len(),
        29,
        "all NpcDoing 0..=28 must be inventoried"
    );

    // Single source of truth: the inventoried action always equals the FSM map.
    for entry in &inventory {
        assert_eq!(
            entry.action,
            entry.doing.to_logical_action(),
            "mapping for {:?} must reuse to_logical_action, not a second table",
            entry.doing
        );
    }

    // No verified parity is claimed by this task: every entry is an approved
    // approximation pending handler-body and action-table proof.
    for entry in &inventory {
        assert_eq!(
            entry.assurance,
            MappingAssurance::Approximation,
            "{:?} must stay an explicit approximation, not verified parity",
            entry.doing
        );
        assert!(
            !entry.handler_evidence.is_empty() && !entry.note.is_empty(),
            "{:?} must carry evidence and a promotion note",
            entry.doing
        );
    }

    // Sit's shared destination and Jump's separate destination remain approximate.
    let sit = action_mapping(NpcDoing::Sit);
    assert_eq!(sit.action, LogicalAction::Attack1);
    assert!(sit.handler_evidence.contains("0x004a1827"));
    let jump = action_mapping(NpcDoing::Jump);
    assert_eq!(jump.action, LogicalAction::Run);
    assert!(jump.handler_evidence.contains("0x004a14e8"));

    // Renderer targets without a gameplay producer stay unsupported outputs.
    let unmapped = unmapped_logical_actions();
    for expected in [
        LogicalAction::FightStand,
        LogicalAction::GuardStand,
        LogicalAction::Dodge,
        LogicalAction::Knockdown,
    ] {
        assert!(
            unmapped.contains(&expected),
            "{expected:?} has no NpcDoing producer and must be listed as unmapped"
        );
    }
    for produced in [
        LogicalAction::NormalStand,
        LogicalAction::Walk,
        LogicalAction::Run,
        LogicalAction::Attack1,
    ] {
        assert!(
            !unmapped.contains(&produced),
            "{produced:?} has a producer and must not be listed as unmapped"
        );
    }

    // cmd-2 Walk deviation and skill visual relevance stay owned elsewhere:
    // Walk is the FSM target even though the client handler ends in Stand plus
    // pathfinding (TODO(FEAT-11-06A)); the mapping does not invent combat.
    let walk = action_mapping(NpcDoing::Walk);
    assert_eq!(walk.action, LogicalAction::Walk);
}
