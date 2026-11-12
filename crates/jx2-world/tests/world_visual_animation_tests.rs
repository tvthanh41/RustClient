//! `TASK-11-06-03`: action mapping and visual playback ownership.
//!
//! Real-asset fixtures fail clearly when unavailable: no silent skip.
//! Synthetic malformed fixtures supplement (never replace) real assets.
//!
//! Covers AC-1..AC-4: pose advancement without per-frame restart, equal
//! elapsed time at different rates, immutable clip metadata against
//! independently recorded expectations, and an explicit unverified-mapping
//! inventory. No GPU device is required. Playback state stays on `Model3D` /
//! `PaperdollCharacter`; this target never introduces a bridge `clip_time_ms`
//! mirror.
//!
//! Independent expectations below were recorded from the real PakFirst VFS
//! (`settings_c.pak`, `settings.pak`, `image.pak`) on `2026-11-12`
//! (`TASK-11-06-20`): they are checked-in constants, never derived from the
//! metadata output under test. A runtime-generated manifest is observed
//! output, not an independent expectation.

use std::path::Path;

use jx2_render::{
    read_vfs_gbk, AnimationClip, AnimationSetFile, AnimationTrackData, AuxiliaryTrack,
    LogicalAction, SkeletalPose, SkeletalTrack, VertexMorphTrack,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    action_mapping, advance_model, advance_paperdoll, build_player_visual, clip_metadata_from_clip,
    full_action_inventory, load_normal_npc_model, load_npc_registry, sanitize_frame_delta_ms,
    set_model_clip_if_changed, set_mount_clip_if_changed, set_paperdoll_body_clip_if_changed,
    should_switch_clip, unmapped_logical_actions, wooden_dummy_expectation, EntityEquipment,
    MappingAssurance, NpcDoing, PlayerVisualRequest, VisualClipMetadata,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const WOODEN_DUMMY: &str = "木人桩";

/// Float tolerance for independently recorded millisecond facts.
const EPS_MS: f32 = 0.5;
/// Float tolerance for independently recorded frame-interval facts.
const EPS_INTERVAL: f32 = 1e-3;
/// Float tolerance for independently recorded pose components.
const EPS_POSE: f32 = 1e-3;

/// Independently recorded wooden stand clip facts (`TASK-11-06-20`):
/// `\image\enemy\001\001a.Ani`, clip `站立01`: 2 frames, 160ms interval,
/// 320ms duration, speed 100.
const WOODEN_STAND_CLIP: &str = "站立01";
const WOODEN_STAND_FRAMES: u32 = 2;
const WOODEN_STAND_INTERVAL_MS: f32 = 160.0;
const WOODEN_STAND_DURATION_MS: f32 = 320.0;
const WOODEN_STAND_SPEED: u32 = 100;

/// Independently recorded unmounted player stand body facts (`TASK-11-06-21`
/// L1): `\image\player\MA_STD\单手类普通站立.ani`, clip `单手类普通站立`:
/// 8 frames, 160ms interval, 1280ms duration, speed 100.
const PLAYER_STAND_BODY_CLIP: &str = "单手类普通站立";
const PLAYER_STAND_BODY_FRAMES: u32 = 8;
const PLAYER_STAND_BODY_INTERVAL_MS: f32 = 160.0;
const PLAYER_STAND_BODY_DURATION_MS: f32 = 1280.0;

/// Independently recorded mounted stand facts: body
/// (`\image\player\MA_STD\骑马单手类站立.ani`) and mount
/// (`\image\player\RD_HORSE\骑马单手类站立.ani`) both carry clip
/// `骑马单手类站立`: 16 frames, 160ms interval, 2560ms duration, speed 100.
/// The two source files differ even though the clip values coincide.
const MOUNTED_STAND_CLIP: &str = "骑马单手类站立";
const MOUNTED_STAND_FRAMES: u32 = 16;
const MOUNTED_STAND_INTERVAL_MS: f32 = 160.0;
const MOUNTED_STAND_DURATION_MS: f32 = 2560.0;

/// Independently recorded mounted walk clip name for the changed-clip
/// isolation test: `骑马单手类行走` (16 frames, 60ms interval, 960ms
/// duration). Requesting it on a Stand-loaded paperdoll does not load the
/// Walk ANI; resource transitions belong to `TASK-11-06-08`.
const MOUNTED_WALK_CLIP: &str = "骑马单手类行走";

/// Independently recorded unmounted stand body pose components at elapsed 0
/// (bind-adjacent frame 0): bone 0 rotation row 0 and translation.
const BODY_T0_R0: [f32; 4] = [0.999403, 0.020583, 0.027752, 0.000000];
const BODY_T0_TRANS: [f32; 4] = [2.610018, 1.857224, 23.505325, 1.000000];
/// Independently recorded unmounted stand body pose at half duration
/// (640ms = frame 4 exactly): bone 0 rotation row 0 and translation.
const BODY_THALF_R0: [f32; 4] = [0.999291, 0.014696, 0.034654, 0.000000];
const BODY_THALF_TRANS: [f32; 4] = [1.078065, 1.714371, 21.615974, 1.000000];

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

// TODO(FEAT-11-06-22): Reject missing/unequal palettes and non-finite components.
fn max_palette_diff(a: &SkeletalPose, b: &SkeletalPose) -> f32 {
    a.bone_palette
        .iter()
        .zip(&b.bone_palette)
        .flat_map(|(m, n)| {
            m.iter()
                .zip(n.iter())
                .flat_map(|(r, s)| r.iter().zip(s.iter()).map(|(x, y)| (x - y).abs()))
        })
        .fold(0.0f32, f32::max)
}

fn assert_row4_near(actual: &[[f32; 4]; 4], row: usize, expected: [f32; 4], what: &str) {
    for (lane, (got, want)) in actual[row].iter().zip(expected.iter()).enumerate() {
        assert!(
            (got - want).abs() <= EPS_POSE,
            "{what} row {row} lane {lane}: got {got}, want {want}"
        );
    }
}

/// Strict field-by-field comparison against independent expectations.
/// Duration-only checks pass `4 x 80ms` for a real `2 x 160ms` clip; this
/// comparison does not.
fn metadata_matches_expected(
    actual: &VisualClipMetadata,
    action: LogicalAction,
    clip: &str,
    frames: u32,
    interval_ms: f32,
    duration_ms: f32,
    speed: u32,
) -> bool {
    actual.action == action
        && actual.clip_name == clip
        && actual.num_frames == frames
        && (actual.frame_interval_ms - interval_ms).abs() <= EPS_INTERVAL
        && (actual.total_duration_ms - duration_ms).abs() <= EPS_MS
        && actual.speed_percent == speed
}

fn skeletal_clip(name: &str, num_frames: u32, frame_interval: f32) -> AnimationClip {
    AnimationClip {
        name: name.to_string(),
        anim_type: 10,
        track: AnimationTrackData::Skeletal(SkeletalTrack {
            bone_names: Vec::new(),
            num_frames,
            frame_interval,
            matrices: Vec::new(),
        }),
    }
}

/// AC-1: repeated identical snapshots advance an independently expected pose;
/// deleting advancement or resetting the clip every frame makes this fail.
#[test]
fn same_action_advances_pose_without_restart() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("npcres tables must load");

    // Standalone NPC path: the verified stand clip proves elapsed advancement
    // and the no-restart gate. Pose motion itself is proven on the player
    // body below, whose real clip is known to move bones (the wooden stand
    // pose is near-static and must not be used as a motion oracle).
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

    // Real changed-clip selection succeeds with validated resources: the
    // wooden stand ANI carries both clips, so Stand <-> Hurt switches stay
    // inside the loaded set (`TASK-11-06-21` L3).
    assert!(set_model_clip_if_changed(model, "被击01"));
    assert_eq!(model.active_clip.as_deref(), Some("被击01"));
    assert_eq!(
        model.elapsed_ms, 0.0,
        "a real clip switch restarts playback by design"
    );
    let hurt_clip = model
        .get_active_clip()
        .expect("hurt clip must resolve in the loaded set");
    assert_eq!(hurt_clip.name, "被击01");
    advance_model(model, 100.0);
    assert_eq!(model.elapsed_ms, 100.0);
    assert!(set_model_clip_if_changed(model, WOODEN_STAND_CLIP));
    assert_eq!(model.active_clip.as_deref(), Some(WOODEN_STAND_CLIP));
    assert_eq!(model.elapsed_ms, 0.0);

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

    // Player body path: advancing half the real stand clip must reach the
    // independently recorded pose (`TASK-11-06-21` L2).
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
        (body_duration - PLAYER_STAND_BODY_DURATION_MS).abs() <= EPS_MS,
        "real body duration {body_duration} must match the independent expectation"
    );
    let body_before = unmounted
        .paperdoll
        .body
        .as_ref()
        .expect("body part")
        .evaluate_pose();
    assert_row4_near(
        &body_before.bone_palette[0],
        0,
        BODY_T0_R0,
        "stand body t0 bone0 rotation",
    );
    assert_row4_near(
        &body_before.bone_palette[0],
        3,
        BODY_T0_TRANS,
        "stand body t0 bone0 translation",
    );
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
    assert_row4_near(
        &body_after.bone_palette[0],
        0,
        BODY_THALF_R0,
        "stand body half-duration bone0 rotation",
    );
    assert_row4_near(
        &body_after.bone_palette[0],
        3,
        BODY_THALF_TRANS,
        "stand body half-duration bone0 translation",
    );

    // Breaking part synchronization diverges from the golden pose, proving
    // the oracle is sensitive to the sync the helper owns.
    let mut desynced = unmounted.paperdoll.clone();
    advance_paperdoll(&mut desynced, body_duration / 2.0);
    desynced.body.as_mut().expect("desync body").elapsed_ms = 0.0;
    let desynced_pose = desynced
        .body
        .as_ref()
        .expect("desynced body")
        .evaluate_pose();
    assert!(
        pose_differs(&body_after, &desynced_pose, 1e-6),
        "a desynchronized body part must not match the golden advanced pose"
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
    let mount_elapsed_before = built
        .paperdoll
        .mount
        .as_ref()
        .map(|m| m.elapsed_ms)
        .unwrap_or(0.0);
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
    assert_eq!(
        built.paperdoll.mount.as_ref().map(|m| m.elapsed_ms),
        Some(mount_elapsed_before + 100.0),
        "body gate must preserve mount playback time"
    );

    // TODO(FEAT-11-06-22): Exercise successful preloaded player/mount switches.
    // Changed body clip on a mounted paperdoll preserves the mount clip and
    // time. The Walk name is real (validated in the Walk ANI) but the
    // Stand-loaded set cannot resolve it; resource transitions belong to
    // `TASK-11-06-08` (review C1). Isolation, not loading, is asserted here.
    let mut switched = built.paperdoll.clone();
    let mount_clip_before = switched.mount.as_ref().and_then(|m| m.active_clip.clone());
    let mount_time_before = switched.mount.as_ref().map(|m| m.elapsed_ms).unwrap_or(0.0);
    assert!(set_paperdoll_body_clip_if_changed(
        &mut switched,
        MOUNTED_WALK_CLIP
    ));
    assert_eq!(
        switched
            .body
            .as_ref()
            .and_then(|b| b.active_clip.clone())
            .as_deref(),
        Some(MOUNTED_WALK_CLIP)
    );
    assert_eq!(
        switched.mount.as_ref().and_then(|m| m.active_clip.clone()),
        mount_clip_before,
        "body switching must preserve the mount clip"
    );
    assert_eq!(
        switched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(mount_time_before),
        "body switching must preserve mount playback time"
    );
    assert!(
        switched
            .body
            .as_ref()
            .and_then(|b| b.get_active_clip())
            .is_none(),
        "the Walk name is unresolved in the Stand-loaded set; 08 owns loading it"
    );

    // Changed mount clip preserves the body clip and time under the same
    // preloaded-set contract.
    let mut mswitched = built.paperdoll.clone();
    let body_clip_before = mswitched.body.as_ref().and_then(|b| b.active_clip.clone());
    let body_time_before = mswitched.body.as_ref().map(|m| m.elapsed_ms).unwrap_or(0.0);
    assert!(set_mount_clip_if_changed(&mut mswitched, MOUNTED_WALK_CLIP));
    assert_eq!(
        mswitched
            .mount
            .as_ref()
            .and_then(|m| m.active_clip.clone())
            .as_deref(),
        Some(MOUNTED_WALK_CLIP)
    );
    assert_eq!(
        mswitched.body.as_ref().and_then(|b| b.active_clip.clone()),
        body_clip_before,
        "mount switching must preserve the body clip"
    );
    assert_eq!(
        mswitched.body.as_ref().map(|m| m.elapsed_ms),
        Some(body_time_before),
        "mount switching must preserve body playback time"
    );
    assert!(
        mswitched
            .mount
            .as_ref()
            .and_then(|m| m.get_active_clip())
            .is_none(),
        "the Walk name is unresolved in the Stand-loaded mount set; 08 owns loading it"
    );
}

/// AC-2: different delta partitions with equal elapsed time produce the
/// independently expected poses; collection alone never advances time.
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

    // Standalone NPC partitions reach the same palette.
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
    let collected_once = b.evaluate_pose();
    let collected_twice = b.evaluate_pose();
    assert_eq!(
        b.elapsed_ms, before,
        "evaluate_pose (scene collection) must not advance playback"
    );
    assert!(
        poses_equal(&collected_once, &collected_twice, 0.0),
        "repeated collection must preserve the pose bit-for-bit"
    );

    // Degenerate deltas are no-ops.
    advance_model(&mut b, 0.0);
    advance_model(&mut b, -10.0);
    advance_model(&mut b, f32::NAN);
    assert_eq!(
        b.elapsed_ms, before,
        "zero/negative/non-finite deltas must not advance playback"
    );

    // Player partitions reach the independently expected moving pose on
    // head, body and leg (`TASK-11-06-21` L2).
    let equipment = EntityEquipment::default();
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
    };
    let base = build_player_visual(&vfs, &registry, &request)
        .expect("paperdoll must build")
        .paperdoll;
    let mut pa = base.clone();
    let mut pb = base.clone();
    for _ in 0..8 {
        advance_paperdoll(&mut pa, 80.0);
    }
    advance_paperdoll(&mut pb, 640.0);
    assert_eq!(pa.elapsed_ms, 640.0);
    assert_eq!(pb.elapsed_ms, 640.0);
    for part_name in ["head", "body", "leg"] {
        let pose_of = |c: &jx2_render::PaperdollCharacter| match part_name {
            "head" => c.head.as_ref().expect("head").evaluate_pose(),
            "body" => c.body.as_ref().expect("body").evaluate_pose(),
            _ => c.leg.as_ref().expect("leg").evaluate_pose(),
        };
        let qa = pose_of(&pa);
        let qb = pose_of(&pb);
        assert_eq!(
            max_palette_diff(&qa, &qb),
            0.0,
            "{part_name}: 8x80ms and 1x640ms must reach identical palettes"
        );
    }
    // The partition pose is the golden half-duration pose, not just an
    // equal counter.
    let golden_body = pb.body.as_ref().expect("partition body").evaluate_pose();
    assert_row4_near(
        &golden_body.bone_palette[0],
        0,
        BODY_THALF_R0,
        "partition body bone0 rotation must match the golden pose",
    );
    assert_row4_near(
        &golden_body.bone_palette[0],
        3,
        BODY_THALF_TRANS,
        "partition body bone0 translation must match the golden pose",
    );

    // Restarting clips every frame diverges from the golden pose, proving
    // the partition test is sensitive to the no-restart gate.
    let mut restarted = base.clone();
    for _ in 0..8 {
        let clip = restarted
            .body
            .as_ref()
            .and_then(|b| b.active_clip.clone())
            .expect("restart body clip");
        restarted.set_clip(&clip);
        restarted.update(80.0);
    }
    let restarted_pose = restarted
        .body
        .as_ref()
        .expect("restarted body")
        .evaluate_pose();
    assert!(
        pose_differs(&golden_body, &restarted_pose, 1e-6),
        "per-frame clip restarts must not reach the golden partition pose"
    );

    // Degenerate deltas are no-ops on the paperdoll path as well.
    let mut pc = base.clone();
    advance_paperdoll(&mut pc, 0.0);
    advance_paperdoll(&mut pc, -5.0);
    advance_paperdoll(&mut pc, f32::INFINITY);
    assert_eq!(
        pc.elapsed_ms, 0.0,
        "degenerate paperdoll deltas must not advance playback"
    );
    assert!(
        poses_equal(
            &pc.body.as_ref().expect("pc body").evaluate_pose(),
            &base.body.as_ref().expect("base body").evaluate_pose(),
            0.0
        ),
        "degenerate paperdoll deltas must preserve the pose bit-for-bit"
    );
}

/// AC-3: immutable clip metadata matches independently recorded real
/// clip/frame/speed facts and declares unsupported cases.
#[test]
fn clip_metadata_matches_real_asset_manifest() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("npcres tables must load");

    // Wooden stand: exact independent expectations, never derived from the
    // metadata output under test (`TASK-11-06-20` M1).
    let validated =
        load_normal_npc_model(&vfs, &registry, WOODEN_DUMMY, LogicalAction::NormalStand)
            .expect("wooden dummy stand model must load");
    let fixture = wooden_dummy_expectation();
    assert_eq!(
        validated.resolved.clip_name, WOODEN_STAND_CLIP,
        "resolved clip must be the independently expected one"
    );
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
    assert!(
        metadata_matches_expected(
            &metadata,
            LogicalAction::NormalStand,
            WOODEN_STAND_CLIP,
            WOODEN_STAND_FRAMES,
            WOODEN_STAND_INTERVAL_MS,
            WOODEN_STAND_DURATION_MS,
            WOODEN_STAND_SPEED,
        ),
        "metadata {metadata:?} must match the independent stand expectations"
    );
    // The checked-in fixture agrees on the independently recorded duration
    // and speed; it is reused where appropriate, never generated from output.
    assert_eq!(fixture.speed_percent, WOODEN_STAND_SPEED);
    assert!((fixture.clip_duration_ms - WOODEN_STAND_DURATION_MS).abs() <= EPS_MS);
    assert_eq!(fixture.clip_name, WOODEN_STAND_CLIP);

    // A duration-only check would accept a wrong 4 x 80ms report for the
    // real 2 x 160ms clip; the exact comparison below rejects it, along
    // with a wrong duration and a wrong speed.
    assert!(
        !metadata_matches_expected(
            &metadata,
            LogicalAction::NormalStand,
            WOODEN_STAND_CLIP,
            4,
            80.0,
            WOODEN_STAND_DURATION_MS,
            WOODEN_STAND_SPEED,
        ),
        "4 x 80ms must not match the real 2 x 160ms clip"
    );
    assert!(
        !metadata_matches_expected(
            &metadata,
            LogicalAction::NormalStand,
            WOODEN_STAND_CLIP,
            WOODEN_STAND_FRAMES,
            WOODEN_STAND_INTERVAL_MS,
            999.0,
            WOODEN_STAND_SPEED,
        ),
        "a wrong duration must not match"
    );
    assert!(
        !metadata_matches_expected(
            &metadata,
            LogicalAction::NormalStand,
            WOODEN_STAND_CLIP,
            WOODEN_STAND_FRAMES,
            WOODEN_STAND_INTERVAL_MS,
            WOODEN_STAND_DURATION_MS,
            50,
        ),
        "a wrong speed must not match"
    );
    assert!(
        !metadata_matches_expected(
            &metadata,
            LogicalAction::Walk,
            WOODEN_STAND_CLIP,
            WOODEN_STAND_FRAMES,
            WOODEN_STAND_INTERVAL_MS,
            WOODEN_STAND_DURATION_MS,
            WOODEN_STAND_SPEED,
        ),
        "a wrong action must not match"
    );

    // Body and mount metadata use the player/mount's own clip, timing and
    // declared playback speed (`TASK-11-06-21` L1). The old tautology
    // (`a != b || a == b`) and the standalone NPC speed input are gone.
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
    let player_speed = mounted.resolved.speed_percent;
    let body_ani_bytes =
        read_vfs_gbk(&vfs, &mounted.resolved.body_ani_path).expect("real body .ani must read");
    let body_ani = AnimationSetFile::parse(&body_ani_bytes).expect("real body .ani must parse");
    let mount_ani_path = mounted
        .resolved
        .mount_ani_path
        .as_deref()
        .expect("mounted build has a mount ANI");
    let mount_ani_bytes = read_vfs_gbk(&vfs, mount_ani_path).expect("real mount .ani must read");
    let mount_ani = AnimationSetFile::parse(&mount_ani_bytes).expect("real mount .ani must parse");
    assert_ne!(
        mounted.resolved.body_ani_path, mount_ani_path,
        "body and mount metadata must come from different source files"
    );
    let body_clip = body_ani
        .find_clip(MOUNTED_STAND_CLIP)
        .expect("mounted body clip must resolve in the body ANI");
    let mount_clip = mount_ani
        .find_clip(MOUNTED_STAND_CLIP)
        .expect("mount clip must resolve in the mount ANI");
    let body_meta = clip_metadata_from_clip(LogicalAction::NormalStand, body_clip, player_speed)
        .expect("real mounted body clip has usable timing");
    let mount_meta = clip_metadata_from_clip(LogicalAction::NormalStand, mount_clip, player_speed)
        .expect("real mount clip has usable timing");
    assert!(
        metadata_matches_expected(
            &body_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            MOUNTED_STAND_INTERVAL_MS,
            MOUNTED_STAND_DURATION_MS,
            player_speed,
        ),
        "body metadata {body_meta:?} must match the body ANI facts"
    );
    assert!(
        metadata_matches_expected(
            &mount_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            MOUNTED_STAND_INTERVAL_MS,
            MOUNTED_STAND_DURATION_MS,
            player_speed,
        ),
        "mount metadata {mount_meta:?} must match the mount ANI facts"
    );
    // TODO(FEAT-11-06-22): Distinguish the actual mounted body/mount inputs;
    // their equal metadata still pass when swapped. This unmounted-body
    // comparison only proves that a different build has different timing.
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
    .expect("unmounted paperdoll must build");
    let unmounted_body_bytes = read_vfs_gbk(&vfs, &unmounted.resolved.body_ani_path)
        .expect("unmounted body .ani must read");
    let unmounted_body_ani =
        AnimationSetFile::parse(&unmounted_body_bytes).expect("unmounted body .ani parses");
    let unmounted_body_clip = unmounted_body_ani
        .find_clip(PLAYER_STAND_BODY_CLIP)
        .expect("unmounted body clip resolves");
    let unmounted_body_meta = clip_metadata_from_clip(
        LogicalAction::NormalStand,
        unmounted_body_clip,
        unmounted.resolved.speed_percent,
    )
    .expect("unmounted body clip has usable timing");
    assert!(
        metadata_matches_expected(
            &unmounted_body_meta,
            LogicalAction::NormalStand,
            PLAYER_STAND_BODY_CLIP,
            PLAYER_STAND_BODY_FRAMES,
            PLAYER_STAND_BODY_INTERVAL_MS,
            PLAYER_STAND_BODY_DURATION_MS,
            unmounted.resolved.speed_percent,
        ),
        "unmounted body metadata must match its own ANI facts"
    );
    assert!(
        (unmounted_body_meta.total_duration_ms - mount_meta.total_duration_ms).abs() > EPS_MS,
        "unmounted body (1280ms) and mount (2560ms) timings differ, so interchanging them fails"
    );
    assert!(
        !metadata_matches_expected(
            &mount_meta,
            LogicalAction::NormalStand,
            PLAYER_STAND_BODY_CLIP,
            PLAYER_STAND_BODY_FRAMES,
            PLAYER_STAND_BODY_INTERVAL_MS,
            PLAYER_STAND_BODY_DURATION_MS,
            unmounted.resolved.speed_percent,
        ),
        "mount metadata must not match the unmounted body expectations"
    );

    // Malformed timing coverage for the helper (`TASK-11-06-20` AC-3).
    // Every rejection branch is exercised; a healthy real-clip control
    // succeeds alongside them.
    assert!(
        clip_metadata_from_clip(LogicalAction::NormalStand, &metadata_healthy_control(), 100)
            .is_some(),
        "healthy synthetic skeletal clip must succeed"
    );
    assert!(
        clip_metadata_from_clip(
            LogicalAction::NormalStand,
            &skeletal_clip("empty", 0, 160.0),
            100
        )
        .is_none(),
        "zero frames must be rejected"
    );
    for (tag, interval) in [
        ("zero", 0.0f32),
        ("negative", -16.0),
        ("nan", f32::NAN),
        ("infinite", f32::INFINITY),
    ] {
        assert!(
            clip_metadata_from_clip(
                LogicalAction::NormalStand,
                &skeletal_clip("bad-interval", 8, interval),
                100
            )
            .is_none(),
            "{tag} frame interval must be rejected"
        );
    }
    assert!(
        clip_metadata_from_clip(
            LogicalAction::NormalStand,
            &skeletal_clip("overflow", u32::MAX, 1e30),
            100
        )
        .is_none(),
        "duration overflow to infinity must be rejected"
    );
    let morph_empty = AnimationClip {
        name: "morph-empty".to_string(),
        anim_type: 1,
        track: AnimationTrackData::VertexMorph(VertexMorphTrack {
            vertex_indices: Vec::new(),
            num_frames: 0,
            frame_interval: 160.0,
            positions: Vec::new(),
        }),
    };
    assert!(
        clip_metadata_from_clip(LogicalAction::NormalStand, &morph_empty, 100).is_none(),
        "zero-frame morph clips must be rejected"
    );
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
}

fn metadata_healthy_control() -> AnimationClip {
    skeletal_clip("healthy", 8, 160.0)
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

    // Sit and Jump mappings remain explicitly approximate.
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
    // Walk is the FSM target even though the client handler ends in Stand
    // plus separate pathfinding (TODO(FEAT-11-06A)); the mapping does not
    // invent combat.
    let walk = action_mapping(NpcDoing::Walk);
    assert_eq!(walk.action, LogicalAction::Walk);
}
