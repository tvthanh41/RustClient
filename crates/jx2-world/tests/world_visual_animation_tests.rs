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

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_render::{
    read_vfs_gbk, AnimationClip, AnimationSetFile, AnimationTrackData, AuxiliaryTrack,
    LogicalAction, PaperdollCharacter, SkeletalPose, SkeletalTrack, VertexMorphTrack,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

mod player_equip_common;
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

/// Strict palette equality for test oracles (`TASK-11-06-22` R3).
///
/// Missing data never compares equal: empty palettes and length mismatches
/// are `false`, even against another empty palette. Any non-finite component
/// in either operand is `false`, including NaN-vs-NaN: a frozen or corrupt
/// part must not pass as an equal valid pose.
fn poses_equal(a: &SkeletalPose, b: &SkeletalPose, eps: f32) -> bool {
    if a.bone_palette.is_empty() || b.bone_palette.is_empty() {
        return false;
    }
    if a.bone_palette.len() != b.bone_palette.len() {
        return false;
    }
    a.bone_palette.iter().zip(&b.bone_palette).all(|(m, n)| {
        m.iter().zip(n.iter()).all(|(r, s)| {
            r.iter().zip(s.iter()).all(|(x, y)| {
                if !x.is_finite() || !y.is_finite() {
                    return false;
                }
                (x - y).abs() <= eps
            })
        })
    })
}

fn pose_differs(a: &SkeletalPose, b: &SkeletalPose, eps: f32) -> bool {
    !poses_equal(a, b, eps)
}

/// Maximum absolute palette difference, or `INFINITY` for incomparable or
/// invalid inputs (`TASK-11-06-22` R3).
///
/// Length mismatches, empty palettes and any non-finite component yield
/// `INFINITY`, so a `== 0.0` assertion fails loudly instead of treating
/// missing or all-NaN data as bit-identical (`f32::max` would otherwise
/// ignore NaN operands and `zip` would silently truncate).
fn max_palette_diff(a: &SkeletalPose, b: &SkeletalPose) -> f32 {
    if a.bone_palette.is_empty() || b.bone_palette.is_empty() {
        return f32::INFINITY;
    }
    if a.bone_palette.len() != b.bone_palette.len() {
        return f32::INFINITY;
    }
    let mut max = 0.0f32;
    for (m, n) in a.bone_palette.iter().zip(&b.bone_palette) {
        for (r, s) in m.iter().zip(n.iter()) {
            for (x, y) in r.iter().zip(s.iter()) {
                if !x.is_finite() || !y.is_finite() {
                    return f32::INFINITY;
                }
                max = max.max((x - y).abs());
            }
        }
    }
    max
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

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Unique scratch directory per overlay, removed on drop.
struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_11_06_22_{tag}_{}_{id}", std::process::id()));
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

/// Disk path mirroring `virtual_path` under an overlay root.
fn overlay_disk_path(guard: &OverlayGuard, virtual_path: &str) -> PathBuf {
    virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(guard.path().to_path_buf(), |p, s| p.join(s))
}

/// Serves `bytes` at `virtual_path` through a `DiskFirst` overlay plus the
/// three real packages, keeping every other asset real.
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

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn patch_f32(bytes: &mut [u8], offset: usize, value: f32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Byte offset just past the clip whose header starts at `cursor`.
///
/// Mirrors `AnimationSetFile::parse`'s walk so a clip's own fields can be
/// located in real bytes without decoding its GBK name.
fn clip_end_offset(bytes: &[u8], cursor: usize) -> usize {
    match read_u32_le(bytes, cursor) {
        10 => {
            let bones = read_u32_le(bytes, cursor + 34) as usize;
            let frames = read_u32_le(bytes, cursor + 38) as usize;
            cursor + 34 + 12 + bones * 30 + bones * frames * 64
        }
        1 | 2 => {
            let verts = read_u32_le(bytes, cursor + 38) as usize;
            let frames = read_u32_le(bytes, cursor + 42) as usize;
            cursor + 34 + 4 + 12 + verts * 4 + verts * frames * 12
        }
        100 => {
            let count1 = read_u32_le(bytes, cursor + 34) as usize;
            let count2 = read_u32_le(bytes, cursor + 38) as usize;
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
    match read_u32_le(bytes, cursor) {
        10 => (cursor + 38, cursor + 42),
        1 | 2 => (cursor + 42, cursor + 46),
        other => panic!("clip {index} carries no frame timing (anim_type {other})"),
    }
}

/// Test-local union of two single-clip real animation sets.
///
/// Real player ANIs carry exactly one clip, so no single loaded set can
/// resolve both Stand and Walk names. Merging the real Stand + Walk clips
/// into one test-local set proves the selection mechanics with fully
/// resolved, playable clips without implementing 08's resource transitions.
fn merged_set(first: &AnimationSetFile, second: &AnimationSetFile) -> AnimationSetFile {
    let mut clips = first.clips.clone();
    for c in &second.clips {
        if !clips.iter().any(|e| e.name == c.name) {
            clips.push(c.clone());
        }
    }
    AnimationSetFile {
        mask: first.mask,
        clips,
    }
}

/// Installs test-local merged animation sets on every part of a paperdoll
/// and rebinds bone maps against the still-active clips.
fn install_merged_sets(
    paperdoll: &mut PaperdollCharacter,
    body_set: &Arc<AnimationSetFile>,
    mount_set: &Arc<AnimationSetFile>,
) {
    for part in [&mut paperdoll.head, &mut paperdoll.body, &mut paperdoll.leg]
        .into_iter()
        .flatten()
    {
        part.anim_set = Some(Arc::clone(body_set));
        part.rebind_bone_map();
    }
    if let Some(mount) = paperdoll.mount.as_mut() {
        mount.anim_set = Some(Arc::clone(mount_set));
        mount.rebind_bone_map();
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
    let mut equipment = EntityEquipment::default();
    player_equip_common::arm_equipment_with_dual_sabers(&mut equipment, &registry);
    // Unset base body (-1) selects the default `m2_bd_mod` mesh recorded in `BODY_T0_R0`/`BODY_THALF_R0`.
    equipment.ids.body = -1;
    let unmounted_request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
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
    let mut equipment_mounted = EntityEquipment::default();
    player_equip_common::arm_equipment_with_dual_sabers(&mut equipment_mounted, &registry);
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: true,
        equipment: &equipment_mounted,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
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

    // Successful changed-clip selection on the paperdoll with test-local
    // merged animation sets (`TASK-11-06-22` R1). Each real ANI carries one
    // clip, so a Stand-loaded set alone cannot resolve Walk names; merging
    // the real Stand + Walk clips into test-local body/mount sets proves the
    // selection mechanics with fully resolved, playable clips. Production
    // resource transitions remain 08's responsibility.
    let walk_built = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: true,
            equipment: &equipment_mounted,
            action: LogicalAction::Walk,
            skill_clip: None,
            speed_percent_override: None,
        },
    )
    .expect("mounted Walk paperdoll must build");
    let stand_body_ani_bytes =
        read_vfs_gbk(&vfs, &built.resolved.body_ani_path).expect("Stand body ANI must read");
    let walk_body_ani_bytes =
        read_vfs_gbk(&vfs, &walk_built.resolved.body_ani_path).expect("Walk body ANI must read");
    let stand_body_ani =
        AnimationSetFile::parse(&stand_body_ani_bytes).expect("Stand body ANI parses");
    let walk_body_ani =
        AnimationSetFile::parse(&walk_body_ani_bytes).expect("Walk body ANI parses");
    let stand_body_clip = stand_body_ani
        .find_clip(MOUNTED_STAND_CLIP)
        .expect("Stand body clip resolves");
    let walk_body_clip = walk_body_ani
        .find_clip(MOUNTED_WALK_CLIP)
        .expect("Walk body clip resolves");
    assert_eq!(
        stand_body_clip
            .as_skeletal()
            .expect("Stand body skeletal")
            .bone_names,
        walk_body_clip
            .as_skeletal()
            .expect("Walk body skeletal")
            .bone_names,
        "merged body set requires one shared skeleton"
    );
    let merged_body = Arc::new(merged_set(&stand_body_ani, &walk_body_ani));
    assert!(merged_body.find_clip(MOUNTED_STAND_CLIP).is_some());
    assert!(merged_body.find_clip(MOUNTED_WALK_CLIP).is_some());

    let stand_mount_ani_path = built
        .resolved
        .mount_ani_path
        .as_deref()
        .expect("Stand mount ANI path");
    let walk_mount_ani_path = walk_built
        .resolved
        .mount_ani_path
        .as_deref()
        .expect("Walk mount ANI path");
    let stand_mount_ani = AnimationSetFile::parse(
        &read_vfs_gbk(&vfs, stand_mount_ani_path).expect("Stand mount ANI must read"),
    )
    .expect("Stand mount ANI parses");
    let walk_mount_ani = AnimationSetFile::parse(
        &read_vfs_gbk(&vfs, walk_mount_ani_path).expect("Walk mount ANI must read"),
    )
    .expect("Walk mount ANI parses");
    assert_eq!(
        stand_mount_ani
            .find_clip(MOUNTED_STAND_CLIP)
            .expect("Stand mount clip resolves")
            .as_skeletal()
            .expect("Stand mount skeletal")
            .bone_names,
        walk_mount_ani
            .find_clip(MOUNTED_WALK_CLIP)
            .expect("Walk mount clip resolves")
            .as_skeletal()
            .expect("Walk mount skeletal")
            .bone_names,
        "merged mount set requires one shared skeleton"
    );
    let merged_mount = Arc::new(merged_set(&stand_mount_ani, &walk_mount_ani));

    // Changed body clip resolves, plays, resets only body playback and
    // preserves the mount clip and time.
    let mut switched = built.paperdoll.clone();
    install_merged_sets(&mut switched, &merged_body, &merged_mount);
    let mount_time_before = switched.mount.as_ref().map(|m| m.elapsed_ms).unwrap_or(0.0);
    let stand_body_pose = switched.body.as_ref().expect("Stand body").evaluate_pose();
    assert!(set_paperdoll_body_clip_if_changed(
        &mut switched,
        MOUNTED_WALK_CLIP
    ));
    for part in ["head", "body", "leg"] {
        let model = match part {
            "head" => switched.head.as_ref().expect("switched head"),
            "body" => switched.body.as_ref().expect("switched body"),
            _ => switched.leg.as_ref().expect("switched leg"),
        };
        assert_eq!(
            model.active_clip.as_deref(),
            Some(MOUNTED_WALK_CLIP),
            "{part} must carry the switched body clip"
        );
        assert!(
            model.get_active_clip().is_some(),
            "{part} Walk clip must resolve in the merged body set"
        );
        assert_eq!(
            model.elapsed_ms, 0.0,
            "{part} playback restarts on a real body switch"
        );
    }
    assert_eq!(
        switched.elapsed_ms, 0.0,
        "paperdoll clock restarts with the body switch"
    );
    assert_eq!(
        switched.mount.as_ref().and_then(|m| m.active_clip.clone()),
        mount_before,
        "body switching must preserve the mount clip"
    );
    assert_eq!(
        switched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(mount_time_before),
        "body switching must preserve mount playback time"
    );
    // The switched Walk body clip plays successfully: advancing moves the
    // pose away from the pre-switch Stand pose.
    advance_paperdoll(&mut switched, 300.0);
    let walk_body_pose = switched.body.as_ref().expect("Walk body").evaluate_pose();
    assert!(
        pose_differs(&stand_body_pose, &walk_body_pose, 1e-6),
        "the switched Walk body clip must play to a new pose"
    );
    // Switching back resolves Stand again and still preserves the mount.
    assert!(set_paperdoll_body_clip_if_changed(
        &mut switched,
        MOUNTED_STAND_CLIP
    ));
    assert!(
        switched
            .body
            .as_ref()
            .and_then(|b| b.get_active_clip())
            .is_some(),
        "switching back to Stand must resolve"
    );
    assert_eq!(
        switched.mount.as_ref().and_then(|m| m.active_clip.clone()),
        mount_before,
        "switching the body back must still preserve the mount clip"
    );

    // Changed mount clip resolves, plays, resets only mount playback and
    // preserves the body clip and time.
    let mut mswitched = built.paperdoll.clone();
    install_merged_sets(&mut mswitched, &merged_body, &merged_mount);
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
    assert!(
        mswitched
            .mount
            .as_ref()
            .and_then(|m| m.get_active_clip())
            .is_some(),
        "the switched Walk mount clip must resolve in the merged mount set"
    );
    assert_eq!(
        mswitched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(0.0),
        "mount playback restarts on a real mount switch"
    );
    assert_eq!(
        mswitched
            .body
            .as_ref()
            .and_then(|b| b.active_clip.clone())
            .as_deref(),
        Some(body_clip.as_str()),
        "mount switching must preserve the body clip"
    );
    assert_eq!(
        mswitched.body.as_ref().map(|m| m.elapsed_ms),
        Some(body_time_before),
        "mount switching must preserve body playback time"
    );
    advance_paperdoll(&mut mswitched, 200.0);
    assert_eq!(
        mswitched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(200.0),
        "the switched Walk mount clip must advance"
    );
    assert!(set_mount_clip_if_changed(
        &mut mswitched,
        MOUNTED_STAND_CLIP
    ));
    assert!(
        mswitched
            .mount
            .as_ref()
            .and_then(|m| m.get_active_clip())
            .is_some(),
        "switching the mount back to Stand must resolve"
    );
    // Same-mount no-restart observed at nonzero elapsed time
    // (`TASK-11-06-23` R4): the mount first advances to 200ms so that an
    // incorrect restart is observable — at elapsed zero a restart is
    // invisible. A restart-on-false regression resets to 0 here and fails
    // the nonzero elapsed-time assertion below.
    advance_paperdoll(&mut mswitched, 200.0);
    assert_eq!(
        mswitched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(200.0),
        "mount must reach the nonzero observation time"
    );
    let mount_pose_200 = mswitched
        .mount
        .as_ref()
        .expect("observed mount")
        .evaluate_pose();
    assert!(!set_mount_clip_if_changed(
        &mut mswitched,
        MOUNTED_STAND_CLIP
    ));
    assert_eq!(
        mswitched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(200.0),
        "re-requesting the active mount clip must preserve nonzero elapsed time"
    );
    let mount_pose_held = mswitched
        .mount
        .as_ref()
        .expect("held mount")
        .evaluate_pose();
    assert!(
        poses_equal(&mount_pose_200, &mount_pose_held, 0.0),
        "re-requesting the active mount clip must preserve the pose bit-for-bit"
    );
    advance_paperdoll(&mut mswitched, 100.0);
    assert_eq!(
        mswitched.mount.as_ref().map(|m| m.elapsed_ms),
        Some(300.0),
        "post-rerequest advancement must continue from 200ms, not restart"
    );
    let mount_pose_300 = mswitched
        .mount
        .as_ref()
        .expect("continued mount")
        .evaluate_pose();
    assert!(
        pose_differs(&mount_pose_200, &mount_pose_300, 1e-6),
        "continued mount advancement must move the pose"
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
    let mut equipment = EntityEquipment::default();
    player_equip_common::arm_equipment_with_dual_sabers(&mut equipment, &registry);
    // Unset base body (-1) selects the default `m2_bd_mod` mesh recorded in `BODY_THALF_R0`.
    equipment.ids.body = -1;
    let request = PlayerVisualRequest {
        figure: 0,
        sex: 1,
        mounted: false,
        equipment: &equipment,
        action: LogicalAction::NormalStand,
        skill_clip: None,
        speed_percent_override: None,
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
    let mut equipment = EntityEquipment::default();
    player_equip_common::arm_equipment_with_dual_sabers(&mut equipment, &registry);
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
    // Unmounted body metadata stays a healthy real-asset control for its own
    // action table; it is not claimed as the mounted seam swap proof.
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

    // Controlled mount-timing overlay at the actual mounted selection seam
    // (`TASK-11-06-22` R2). Only the mount frame interval changes
    // (160ms -> 80ms); every other byte stays real. Body and mount inputs
    // are now distinguishable, so swapping them at the seam fails.
    const OVERLAY_MOUNT_INTERVAL_MS: f32 = 80.0;
    const OVERLAY_MOUNT_DURATION_MS: f32 = 1280.0;
    let guard = OverlayGuard::new("mount-timing");
    let real_mount_bytes = read_vfs_gbk(&vfs, mount_ani_path).expect("real mount ANI must read");
    let (_, mount_interval_off) = clip_timing_offsets(&real_mount_bytes, 0);
    let mut patched_mount_bytes = real_mount_bytes.clone();
    patch_f32(
        &mut patched_mount_bytes,
        mount_interval_off,
        OVERLAY_MOUNT_INTERVAL_MS,
    );
    let overlay = overlay_vfs_with(&guard, mount_ani_path, &patched_mount_bytes);
    let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
    let overlay_mounted = build_player_visual(
        &overlay,
        &overlay_registry,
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
    .expect("overlay mounted paperdoll must build");
    assert_eq!(
        overlay_mounted.resolved.body_ani_path, mounted.resolved.body_ani_path,
        "the overlay changes only the mount ANI"
    );
    let overlay_body_ani = AnimationSetFile::parse(
        &read_vfs_gbk(&overlay, &overlay_mounted.resolved.body_ani_path)
            .expect("overlay body ANI must read"),
    )
    .expect("overlay body ANI parses");
    let overlay_body_clip = overlay_body_ani
        .find_clip(MOUNTED_STAND_CLIP)
        .expect("overlay body clip resolves");
    let overlay_body_meta = clip_metadata_from_clip(
        LogicalAction::NormalStand,
        overlay_body_clip,
        overlay_mounted.resolved.speed_percent,
    )
    .expect("overlay body clip has usable timing");
    let overlay_mount_ani = AnimationSetFile::parse(
        &read_vfs_gbk(&overlay, mount_ani_path).expect("overlay mount ANI must read"),
    )
    .expect("overlay mount ANI parses");
    let overlay_mount_clip = overlay_mount_ani
        .find_clip(MOUNTED_STAND_CLIP)
        .expect("overlay mount clip resolves");
    let overlay_mount_meta = clip_metadata_from_clip(
        LogicalAction::NormalStand,
        overlay_mount_clip,
        overlay_mounted.resolved.speed_percent,
    )
    .expect("overlay mount clip has usable timing");
    assert!(
        metadata_matches_expected(
            &overlay_body_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            MOUNTED_STAND_INTERVAL_MS,
            MOUNTED_STAND_DURATION_MS,
            overlay_mounted.resolved.speed_percent,
        ),
        "overlay body metadata {overlay_body_meta:?} must still match the real body facts"
    );
    assert!(
        metadata_matches_expected(
            &overlay_mount_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            OVERLAY_MOUNT_INTERVAL_MS,
            OVERLAY_MOUNT_DURATION_MS,
            overlay_mounted.resolved.speed_percent,
        ),
        "overlay mount metadata {overlay_mount_meta:?} must match the controlled mount facts"
    );
    assert!(
        (overlay_body_meta.total_duration_ms - overlay_mount_meta.total_duration_ms).abs() > EPS_MS,
        "overlay body (2560ms) and mount (1280ms) timings differ at the seam"
    );
    assert!(
        !metadata_matches_expected(
            &overlay_mount_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            MOUNTED_STAND_INTERVAL_MS,
            MOUNTED_STAND_DURATION_MS,
            overlay_mounted.resolved.speed_percent,
        ),
        "overlay mount metadata (80ms interval) must not match the real body expectations"
    );
    assert!(
        !metadata_matches_expected(
            &overlay_body_meta,
            LogicalAction::NormalStand,
            MOUNTED_STAND_CLIP,
            MOUNTED_STAND_FRAMES,
            OVERLAY_MOUNT_INTERVAL_MS,
            OVERLAY_MOUNT_DURATION_MS,
            overlay_mounted.resolved.speed_percent,
        ),
        "real body metadata must not match the overlay mount expectations"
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

fn finite_pose(bones: usize, fill: f32) -> SkeletalPose {
    SkeletalPose {
        bone_palette: vec![[[fill; 4]; 4]; bones],
        socket_matrices: Vec::new(),
    }
}

fn nan_pose(bones: usize) -> SkeletalPose {
    SkeletalPose {
        bone_palette: vec![[[f32::NAN; 4]; 4]; bones],
        socket_matrices: Vec::new(),
    }
}

/// AC-2 comparator hardening (`TASK-11-06-22` R3): missing or non-finite
/// palette data never compares equal and never reports a zero difference.
/// Controls cover both operand sides; the real-asset partition comparisons
/// above prove the strict comparators still accept valid equal poses.
#[test]
fn palette_comparator_rejects_missing_and_non_finite() {
    let finite = finite_pose(4, 1.0);
    let finite_same = finite_pose(4, 1.0);
    assert!(poses_equal(&finite, &finite_same, 1e-6));
    assert_eq!(max_palette_diff(&finite, &finite_same), 0.0);

    let empty = SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    };
    assert!(
        !poses_equal(&finite, &empty, 1e-6),
        "finite vs missing palette must not compare equal"
    );
    assert!(
        !poses_equal(&empty, &finite, 1e-6),
        "missing vs finite palette must not compare equal"
    );
    assert!(
        !poses_equal(&empty, &empty, 1e-6),
        "missing vs missing palette must not compare equal"
    );
    assert!(
        max_palette_diff(&finite, &empty).is_infinite(),
        "finite vs missing palette must not report a zero difference"
    );
    assert!(
        max_palette_diff(&empty, &finite).is_infinite(),
        "missing vs finite palette must not report a zero difference"
    );

    let short = finite_pose(2, 1.0);
    assert!(
        !poses_equal(&finite, &short, 1e-6),
        "unequal palette lengths must not compare equal"
    );
    assert!(
        max_palette_diff(&finite, &short).is_infinite(),
        "unequal palette lengths must not report a zero difference"
    );

    let nan = nan_pose(4);
    assert!(
        !poses_equal(&finite, &nan, 1e-6),
        "finite vs all-NaN palette must not compare equal"
    );
    assert!(
        !poses_equal(&nan, &finite, 1e-6),
        "all-NaN vs finite palette must not compare equal"
    );
    assert!(
        !poses_equal(&nan, &nan, 1e-6),
        "all-NaN vs all-NaN palette must not compare equal"
    );
    assert!(
        max_palette_diff(&finite, &nan).is_infinite(),
        "finite vs all-NaN palette must not report a zero difference"
    );
    assert!(
        max_palette_diff(&nan, &finite).is_infinite(),
        "all-NaN vs finite palette must not report a zero difference"
    );
    assert!(
        max_palette_diff(&nan, &nan).is_infinite(),
        "all-NaN vs all-NaN palette must not report a zero difference"
    );

    // One corrupt bone poisons the whole comparison in either operand.
    let mut half_nan = finite_pose(4, 1.0);
    half_nan.bone_palette[2][1][3] = f32::NAN;
    assert!(!poses_equal(&finite, &half_nan, 1e-6));
    assert!(!poses_equal(&half_nan, &finite, 1e-6));
    assert!(max_palette_diff(&finite, &half_nan).is_infinite());
    assert!(max_palette_diff(&half_nan, &finite).is_infinite());

    let mut inf_pose = finite_pose(4, 1.0);
    inf_pose.bone_palette[0][0][0] = f32::INFINITY;
    assert!(!poses_equal(&finite, &inf_pose, 1e-6));
    assert!(max_palette_diff(&finite, &inf_pose).is_infinite());
}

/// AC-4: the mapping inventory is complete and honest — no silent parity.
#[test]
fn unverified_actions_remain_explicit() {
    let inventory = full_action_inventory();
    assert_eq!(
        inventory.len(),
        jx2_world::NPC_DOING_STATE_COUNT,
        "all NpcDoing 0..=30 must be inventoried"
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

    // States 5..=12 plus Block/Dodge are promoted to Verified from KNpc::Paint (`0x004a2574`) +
    // 基本动作表.txt; remaining states stay explicit approximations pending
    // full handler-body and action-table proof.
    for entry in &inventory {
        let expected_assurance = if matches!(
            entry.doing,
            NpcDoing::Death
                | NpcDoing::Corpse
                | NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::Hurt
                | NpcDoing::Knockdown
                | NpcDoing::GetUp
                | NpcDoing::Hurt2
                | NpcDoing::Block
                | NpcDoing::Dodge
        ) {
            MappingAssurance::Verified
        } else {
            MappingAssurance::Approximation
        };
        assert_eq!(
            entry.assurance, expected_assurance,
            "{:?} must carry the expected assurance level",
            entry.doing
        );
        assert!(
            !entry.handler_evidence.is_empty() && !entry.note.is_empty(),
            "{:?} must carry evidence and a promotion note",
            entry.doing
        );
    }

    // Verified KNpc::Paint mappings including reaction VAs 0x004a1473/b5/e8; Jump remains an approximation.
    let cast = action_mapping(NpcDoing::Cast);
    assert_eq!(cast.action, LogicalAction::Attack1);
    assert!(cast.handler_evidence.contains("0x004a1827"));
    let knockdown = action_mapping(NpcDoing::Knockdown);
    assert_eq!(knockdown.action, LogicalAction::Knockdown);
    let get_up = action_mapping(NpcDoing::GetUp);
    assert_eq!(get_up.action, LogicalAction::GetUp);
    let hurt = action_mapping(NpcDoing::Hurt);
    assert_eq!(hurt.action, LogicalAction::Hurt);
    assert!(hurt.handler_evidence.contains("0x004a1473"));
    let block = action_mapping(NpcDoing::Block);
    assert_eq!(block.action, LogicalAction::Block);
    assert!(block.handler_evidence.contains("0x004a14b5"));
    let dodge = action_mapping(NpcDoing::Dodge);
    assert_eq!(dodge.action, LogicalAction::Dodge);
    assert!(dodge.handler_evidence.contains("0x004a14e8"));
    let jump = action_mapping(NpcDoing::Jump);
    assert_eq!(jump.action, LogicalAction::Run);
    assert!(!jump.handler_evidence.contains("0x004a14e8"));

    // Renderer targets without a gameplay producer stay unsupported outputs.
    let unmapped = unmapped_logical_actions();
    for expected in [LogicalAction::FightStand, LogicalAction::GuardStand] {
        assert!(
            unmapped.contains(&expected),
            "{expected:?} has no NpcDoing producer and must be listed as unmapped"
        );
    }
    for produced in [
        LogicalAction::NormalStand,
        LogicalAction::Walk,
        LogicalAction::Run,
        LogicalAction::Hurt,
        LogicalAction::Block,
        LogicalAction::Dodge,
        LogicalAction::Knockdown,
        LogicalAction::Death,
        LogicalAction::GetUp,
        LogicalAction::Attack1,
    ] {
        assert!(
            !unmapped.contains(&produced),
            "{produced:?} has a producer and must not be listed as unmapped"
        );
    }

    // cmd-2 Walk deviation and skill visual relevance stay owned elsewhere:
    // Walk is the FSM target even though the client handler ends in Stand
    // plus separate pathfinding (`TODO(FEAT-12-PATHFINDING)`); the mapping does not
    // invent combat.
    let walk = action_mapping(NpcDoing::Walk);
    assert_eq!(walk.action, LogicalAction::Walk);
}
