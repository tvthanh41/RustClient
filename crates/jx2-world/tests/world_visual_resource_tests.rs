//! `TASK-11-06-01`: normal-NPC CPU resource loading.
//!
//! Real-asset fixtures fail clearly when unavailable: no silent skip.
//! Synthetic malformed fixtures supplement (never replace) real assets.
//!
//! Covers Tasks 11-06-10 (non-finite geometry gate), 11-06-11 (shared parsed
//! resources), 11-06-12 (independent fixture expectations + provenance) and
//! 11-06-13 (builder-level failure coverage with unique overlay directories).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_render::{hash_gbk_path, LogicalAction};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_fixture_manifest, describe_vfs_provenance, load_normal_npc_model, load_npc_registry,
    wooden_dummy_expectation, NpcResourceKind, NpcVisualCache, NpcVisualError, ValidatedNpcModel,
    WorldError,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const EMPTY_ANI_BYTES: [u8; 12] = [0x4d, 0x49, 0x4e, 0x41, 0, 0, 0, 0, 0, 0, 0, 0];

static OVERLAY_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Unique scratch directory per overlay; removed on drop so concurrent tests
/// never share a fixed overlay path (Task-11-06-13 AC-3).
struct OverlayGuard {
    root: PathBuf,
}

impl OverlayGuard {
    fn new(tag: &str) -> Self {
        let id = OVERLAY_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("jx2_11_06_{tag}_{}_{id}", std::process::id()));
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

fn real_vfs() -> VirtualFileSystem {
    real_vfs_with_order(&["settings_c.pak", "settings.pak", "image.pak"])
}

fn real_vfs_with_order(order: &[&str]) -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in order {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

/// Disk path mirroring `virtual_path` under an overlay root.
fn overlay_disk_path(guard: &OverlayGuard, virtual_path: &str) -> PathBuf {
    virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(guard.path().to_path_buf(), |p, s| p.join(s))
}

/// Writes `bytes` under `guard` mirroring `virtual_path`.
fn write_overlay_file(guard: &OverlayGuard, virtual_path: &str, bytes: &[u8]) {
    let disk_path = overlay_disk_path(guard, virtual_path);
    std::fs::create_dir_all(disk_path.parent().expect("overlay parent")).expect("overlay dirs");
    std::fs::write(&disk_path, bytes).expect("overlay file");
}

/// Writes `bytes` under `root` mirroring `virtual_path`, then returns a
/// `DiskFirst` VFS over `root` plus the three real packages.
fn overlay_vfs_with(guard: &OverlayGuard, virtual_path: &str, bytes: &[u8]) -> VirtualFileSystem {
    write_overlay_file(guard, virtual_path, bytes);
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

/// Byte offset of the first float of bone 0's offset matrix in a real mesh.
fn first_bone_matrix_offset(mesh_bytes: &[u8]) -> usize {
    let bone_off = read_u32_le(mesh_bytes, 0xbc);
    let num_children = read_u32_le(mesh_bytes, bone_off + 4 + 60);
    bone_off + 4 + 64 + num_children * 30
}

/// Zeroes every skeletal/morph clip frame interval in `.ani` bytes so every
/// resolved clip has zero duration while the file still parses. Returns the
/// number of patched clips.
fn zero_all_clip_intervals(ani_bytes: &mut [u8]) -> usize {
    let num_anims = read_u32_le(ani_bytes, 8);
    let mut cursor = 12usize;
    let mut patched = 0;
    for _ in 0..num_anims {
        let anim_type = read_u32_le(ani_bytes, cursor);
        match anim_type {
            10 => {
                let num_bones = read_u32_le(ani_bytes, cursor + 34);
                let num_frames = read_u32_le(ani_bytes, cursor + 34 + 4);
                patch_f32(ani_bytes, cursor + 34 + 8, 0.0);
                patched += 1;
                cursor += 34 + 12 + num_bones * 30 + num_bones * num_frames * 64;
            }
            1 | 2 => {
                let num_verts = read_u32_le(ani_bytes, cursor + 34 + 4);
                let num_frames = read_u32_le(ani_bytes, cursor + 34 + 8);
                patch_f32(ani_bytes, cursor + 34 + 12, 0.0);
                patched += 1;
                cursor += 34 + 4 + 12 + num_verts * 4 + num_verts * num_frames * 12;
            }
            100 => {
                let count1 = read_u32_le(ani_bytes, cursor + 34);
                let count2 = read_u32_le(ani_bytes, cursor + 34 + 4);
                cursor += 34 + 8 + 16 + count1 * count2 * 8;
            }
            other => panic!("unexpected anim_type {other} in test fixture walk"),
        }
    }
    patched
}

/// Only `ValidatedNpcModel` crosses the validated-load boundary toward
/// `SceneQueue`: a rejected load yields no model to admit. This stub stands
/// in for the queue admission in `TASK-11-06-08` and asserts the finite
/// geometry the gate guarantees.
fn admit_to_scene_queue(model: &ValidatedNpcModel) {
    assert!(model.manifest.vertices > 0);
    for v in &model.model.mesh.vertices {
        for x in v.position.iter().chain(v.normal.iter()).chain(v.uv.iter()) {
            assert!(x.is_finite(), "queue admission requires finite geometry");
        }
    }
}

/// AC-1: real NPC resolves, validates geometry/clip, evaluates a real pose.
#[test]
fn real_npc_resources_build_validated_model() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load from real VFS");
    assert!(!registry.character_types.is_empty());
    assert!(!registry.normal_npcs.is_empty());

    let validated = load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("木人桩 must build a validated CPU model");
    let r = &validated.resolved;

    // Archive precedence + hash identity (GBK path hashes, not content digests).
    assert!(
        vfs.contains_hash(hash_gbk_path(&r.mesh_path)),
        "mesh missing"
    );
    assert!(vfs.contains_hash(hash_gbk_path(&r.mtl_path)), "mtl missing");
    assert!(vfs.contains_hash(hash_gbk_path(&r.ani_path)), "ani missing");

    // `set_clip` returning true is insufficient: the clip must resolve.
    assert!(validated.model.get_active_clip().is_some());
    let clip = validated.model.get_active_clip().unwrap();
    assert_eq!(clip.name, "站立01");
    assert!(clip.total_duration_ms() > 0.0);

    // Independent checked-in expectations (not rebuilt from this model).
    wooden_dummy_expectation()
        .check_validated(&validated)
        .expect("fresh load must match independent fixture expectations");

    // Mutating the observed geometry counts or clip duration fails the
    // independent comparison (Task-11-06-12 AC-1).
    let mut changed_geo = wooden_dummy_expectation();
    changed_geo.vertices += 1;
    assert!(
        changed_geo.check_validated(&validated).is_err(),
        "changed vertex count must fail the fixture comparison"
    );
    let mut changed_duration = wooden_dummy_expectation();
    changed_duration.clip_duration_ms += 10.0;
    assert!(
        changed_duration.check_validated(&validated).is_err(),
        "changed clip duration must fail the fixture comparison"
    );

    // Manifest builder agrees with the observed model for the same inputs.
    let provenance = describe_vfs_provenance(&vfs);
    let rebuilt = build_fixture_manifest("木人桩", r, &validated.model, &provenance);
    assert_eq!(rebuilt, validated.manifest);

    // Advancement keeps the pose finite (ownership stays in Model3D).
    let mut advanced = validated.model.clone();
    advanced.update(50.0);
    let pose1 = advanced.evaluate_pose();
    assert_eq!(pose1.bone_palette.len(), 4);
    for mat in &pose1.bone_palette {
        for row in mat {
            for v in row {
                assert!(v.is_finite(), "advanced pose must be finite");
            }
        }
    }

    // Validated models are the only values admitted toward the scene queue.
    admit_to_scene_queue(&validated);
}

/// Task-11-06-12 AC-2/AC-3 and Task-11-06-15: provenance is observed, not assumed.
///
/// Both public loaders report the actual package load order. Two VFS
/// configurations with the same find mode and package count but different
/// order produce manifests that distinguish their true order; a DiskFirst
/// overlay reports `DiskFirst` and never masquerades as package-only.
#[test]
fn fixture_provenance_distinguishes_disk_overlay_from_packages() {
    // Package-only load reports the observed order, which matches the
    // checked-in fixture expectations for the standard order.
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let validated = load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("real load");
    assert_eq!(
        validated.manifest.archive_precedence,
        vec![
            "settings_c.pak".to_string(),
            "settings.pak".to_string(),
            "image.pak".to_string()
        ]
    );
    assert_eq!(validated.manifest.vfs_find_mode, "PakFirst");
    assert_eq!(validated.manifest.package_count, 3);

    // Same packages in a different order, same mode and count: the loader
    // reports the true order (Task-11-06-15 F2 reproduction).
    let reordered_vfs = real_vfs_with_order(&["image.pak", "settings_c.pak", "settings.pak"]);
    let reordered_registry =
        load_npc_registry(&reordered_vfs).expect("reordered registry must load");
    let reordered = load_normal_npc_model(
        &reordered_vfs,
        &reordered_registry,
        "木人桩",
        LogicalAction::NormalStand,
    )
    .expect("reordered load");
    assert_eq!(
        reordered.manifest.archive_precedence,
        vec![
            "image.pak".to_string(),
            "settings_c.pak".to_string(),
            "settings.pak".to_string()
        ]
    );
    assert_eq!(reordered.manifest.vfs_find_mode, "PakFirst");
    assert_eq!(reordered.manifest.package_count, 3);

    // The independent expectations match the standard order and fail the
    // reordered manifest on precedence; a reordered expectation passes it.
    wooden_dummy_expectation()
        .check_validated(&validated)
        .expect("standard order matches fixture");
    assert!(
        wooden_dummy_expectation()
            .check_validated(&reordered)
            .is_err(),
        "default expectations must not match a reordered package set"
    );
    const REORDERED: &[&str] = &["image.pak", "settings_c.pak", "settings.pak"];
    let mut reordered_expectation = wooden_dummy_expectation();
    reordered_expectation.archive_precedence = REORDERED;
    reordered_expectation
        .check_validated(&reordered)
        .expect("reordered expectations match the reordered load");

    // Same bytes through a DiskFirst overlay report DiskFirst with the same
    // observed package order: the fixed package list is never presented as
    // an observed package-only configuration.
    let mesh_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").expect("mesh bytes");
    let guard = OverlayGuard::new("provenance");
    let overlay = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", &mesh_bytes);
    let overlay_registry =
        load_npc_registry(&overlay).expect("registry must load from overlay VFS");
    let overlay_validated = load_normal_npc_model(
        &overlay,
        &overlay_registry,
        "木人桩",
        LogicalAction::NormalStand,
    )
    .expect("overlay load with identical bytes");
    assert_eq!(overlay_validated.manifest.vfs_find_mode, "DiskFirst");
    assert_eq!(overlay_validated.manifest.package_count, 3);
    assert_eq!(
        overlay_validated.manifest.archive_precedence,
        validated.manifest.archive_precedence
    );
    // Geometry still matches the independent expectations through the overlay.
    assert_eq!(
        overlay_validated.manifest.vertices,
        validated.manifest.vertices
    );
    assert_eq!(overlay_validated.manifest.faces, validated.manifest.faces);

    // The overlay manifest does NOT satisfy the package-only expectations:
    // provenance mismatch fails instead of silently passing.
    assert!(
        wooden_dummy_expectation()
            .check_validated(&overlay_validated)
            .is_err(),
        "DiskFirst load must not satisfy PakFirst expectations"
    );
}

/// Task-11-06-10: non-finite vertex/bone data is rejected at the validated
/// boundary; a finite control and valid siblings survive every failure.
#[test]
fn non_finite_geometry_rejected_at_validated_boundary() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let mesh_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").expect("mesh bytes");
    let pos_off = read_u32_le(&mesh_bytes, 0x9c);
    let normal_off = read_u32_le(&mesh_bytes, 0xa0);
    let uv_off = read_u32_le(&mesh_bytes, 0xa8);
    let bone_mat_off = first_bone_matrix_offset(&mesh_bytes);

    // Finite positive control: unmutated bytes through the same overlay
    // mechanics build a validated model.
    let control_guard = OverlayGuard::new("finite_control");
    let control_vfs = overlay_vfs_with(&control_guard, r"\image\enemy\001\001.mesh", &mesh_bytes);
    let control_registry = load_npc_registry(&control_vfs).expect("control registry must load");
    let control = load_normal_npc_model(
        &control_vfs,
        &control_registry,
        "木人桩",
        LogicalAction::NormalStand,
    )
    .expect("finite control must validate");
    admit_to_scene_queue(&control);

    let reject_cases: &[(&str, usize, f32, &str)] = &[
        ("nan_position", pos_off, f32::NAN, "non-finite position"),
        (
            "infinite_position",
            pos_off,
            f32::INFINITY,
            "non-finite position",
        ),
        (
            "nan_bone_matrix",
            bone_mat_off,
            f32::NAN,
            "non-finite offset matrix",
        ),
    ];
    for (tag, offset, value, reason_fragment) in reject_cases {
        let mut mutated = mesh_bytes.clone();
        patch_f32(&mut mutated, *offset, *value);
        let guard = OverlayGuard::new(tag);
        let overlay = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", &mutated);
        let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
        match load_normal_npc_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        ) {
            Err(WorldError::NpcVisual(NpcVisualError::InvalidGeometry { reason, .. })) => {
                assert!(
                    reason.contains(reason_fragment),
                    "case {tag}: reason '{reason}' must mention '{reason_fragment}'"
                );
            }
            other => panic!("case {tag}: expected InvalidGeometry, got {other:?}"),
        }
        // No model crosses the boundary on failure, and the valid sibling
        // still loads from the real VFS.
        load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
            .expect("sibling survives non-finite failure");
    }

    // Non-finite normals and UVs are sanitized during `MeshFile::parse`
    // (docs/evidence/mesh-nonfinite-vertex-sanitization.md §2–§3) and pass
    // scene admission with finite defaults.
    {
        let mut mutated = mesh_bytes.clone();
        patch_f32(&mut mutated, normal_off, f32::NAN);
        let guard = OverlayGuard::new("nan_normal");
        let overlay = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", &mutated);
        let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
        let sanitized = load_normal_npc_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("nan_normal must be sanitized and accepted");
        assert_eq!(sanitized.model.mesh.vertices[0].normal, [0.0, 1.0, 0.0]);
        admit_to_scene_queue(&sanitized);
    }
    {
        let mut mutated = mesh_bytes.clone();
        patch_f32(&mut mutated, uv_off, f32::INFINITY);
        let guard = OverlayGuard::new("infinite_uv");
        let overlay = overlay_vfs_with(&guard, r"\image\enemy\001\001.mesh", &mutated);
        let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
        let sanitized = load_normal_npc_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("infinite_uv must be sanitized and accepted");
        let uv0 = sanitized.model.mesh.vertices[0].uv;
        assert_eq!(uv0[0], 0.0);
        assert!(uv0[1].is_finite());
        assert_eq!(uv0[1], control.model.mesh.vertices[0].uv[1]);
        admit_to_scene_queue(&sanitized);
    }
}

/// Task-11-06-14: resources rejected by model validation never become cache
/// hits. Repairing the file at the same path and retrying with the same VFS
/// and cache succeeds; an unknown clip keeps healthy shared parses.
#[test]
fn rejected_resources_evict_retry_succeeds() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let mesh_path = r"\image\enemy\001\001.mesh";
    let ani_path = r"\image\enemy\001\001a.Ani";
    let mesh_bytes = jx2_render::read_vfs_gbk(&vfs, mesh_path).expect("mesh bytes");
    let ani_bytes = jx2_render::read_vfs_gbk(&vfs, ani_path).expect("ani bytes");
    let pos_off = read_u32_le(&mesh_bytes, 0x9c);

    // 1. NaN geometry rejected through the cache leaves nothing behind.
    let guard = OverlayGuard::new("retry_nan");
    let mut nan_mesh = mesh_bytes.clone();
    patch_f32(&mut nan_mesh, pos_off, f32::NAN);
    let overlay = overlay_vfs_with(&guard, mesh_path, &nan_mesh);
    let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
    let mut cache = NpcVisualCache::new();
    match cache.load_model(
        &overlay,
        &overlay_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::InvalidGeometry { .. })) => {}
        other => panic!("expected InvalidGeometry, got {other:?}"),
    }
    assert_eq!(cache.mesh_count(), 0, "rejected mesh must not be cached");

    // Repair the file at the identical path; the same cache/VFS retries clean.
    std::fs::write(overlay_disk_path(&guard, mesh_path), &mesh_bytes).expect("repair mesh");
    let repaired = cache
        .load_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("repaired mesh must validate");
    assert_eq!(repaired.manifest.vertices, 176);
    for v in &repaired.model.mesh.vertices {
        for x in &v.position {
            assert!(x.is_finite(), "repaired vertex data must be finite");
        }
    }
    assert_eq!(cache.mesh_count(), 1);

    // 2. Empty geometry is the analogous assemble-stage retry path.
    let empty_guard = OverlayGuard::new("retry_empty");
    let mut empty_mesh = mesh_bytes.clone();
    empty_mesh[0x90..0x94].copy_from_slice(&0u32.to_le_bytes());
    empty_mesh[0x94..0x98].copy_from_slice(&0u32.to_le_bytes());
    let empty_overlay = overlay_vfs_with(&empty_guard, mesh_path, &empty_mesh);
    let empty_registry =
        load_npc_registry(&empty_overlay).expect("empty overlay registry must load");
    let mut empty_cache = NpcVisualCache::new();
    match empty_cache.load_model(
        &empty_overlay,
        &empty_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::EmptyGeometry { .. })) => {}
        other => panic!("expected EmptyGeometry, got {other:?}"),
    }
    assert_eq!(empty_cache.mesh_count(), 0);
    std::fs::write(overlay_disk_path(&empty_guard, mesh_path), &mesh_bytes)
        .expect("repair empty mesh");
    empty_cache
        .load_model(
            &empty_overlay,
            &empty_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("repaired empty mesh must validate");

    // 3. Zero-duration animation is the animation/pose retry path: the file
    // parses, the clip resolves, and InvalidPose rejects it.
    let ani_guard = OverlayGuard::new("retry_pose");
    let mut flat_ani = ani_bytes.clone();
    assert!(
        zero_all_clip_intervals(&mut flat_ani) > 0,
        "fixture must contain skeletal/morph clips"
    );
    let parsed = jx2_render::AnimationSetFile::parse(&flat_ani).expect("mutated ani parses");
    assert_eq!(
        parsed
            .find_clip("站立01")
            .expect("idle clip")
            .total_duration_ms(),
        0.0,
        "mutation must zero the resolved clip duration"
    );
    let ani_overlay = overlay_vfs_with(&ani_guard, ani_path, &flat_ani);
    let ani_registry = load_npc_registry(&ani_overlay).expect("ani registry must load");
    let mut ani_cache = NpcVisualCache::new();
    match ani_cache.load_model(
        &ani_overlay,
        &ani_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::InvalidPose { .. })) => {}
        other => panic!("expected InvalidPose, got {other:?}"),
    }
    assert_eq!(ani_cache.animation_count(), 0);
    std::fs::write(overlay_disk_path(&ani_guard, ani_path), &ani_bytes).expect("repair ani");
    ani_cache
        .load_model(
            &ani_overlay,
            &ani_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("repaired animation must validate");

    // 4. UnknownClip (only possible on an empty .ani) is not a resource
    // problem: healthy mesh/material/animation parses stay shared in the same cache.
    let empty_ani_guard = OverlayGuard::new("empty_ani_14");
    let empty_ani_overlay = overlay_vfs_with(
        &empty_ani_guard,
        r"\image\enemy\001\empty_001a.Ani",
        &EMPTY_ANI_BYTES,
    );
    let mut clip_cache = NpcVisualCache::new();
    let first = clip_cache
        .load_model(
            &empty_ani_overlay,
            &registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("first cached load");
    let mut unknown_clip = registry.clone();
    unknown_clip
        .basic_actions
        .insert("普通站立".to_string(), "不存在的clip_11_06_14".to_string());
    unknown_clip
        .normal_npcs
        .get_mut("木人桩")
        .expect("木人桩 entry")
        .ani = "empty_001a.Ani".to_string();
    match clip_cache.load_model(
        &empty_ani_overlay,
        &unknown_clip,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::UnknownClip {
            clip, available, ..
        })) => {
            assert_eq!(clip, "不存在的clip_11_06_14");
            assert_eq!(available, 0);
        }
        other => panic!("expected UnknownClip, got {other:?}"),
    }
    assert_eq!(
        clip_cache.mesh_count(),
        1,
        "empty ani must not discard healthy shared mesh"
    );
    let sibling = clip_cache
        .load_model(
            &empty_ani_overlay,
            &registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("sibling reuses healthy parses");
    assert!(
        std::sync::Arc::ptr_eq(&first.model.mesh, &sibling.model.mesh),
        "unknown clip must not discard healthy shared resources"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            first.model.anim_set.as_ref().expect("anim"),
            sibling.model.anim_set.as_ref().expect("anim")
        ),
        "unknown clip must not discard healthy shared animation"
    );

    // A valid sibling from the real VFS stays usable throughout.
    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives retry sequence");
}

/// Task-11-06-16 AC-2 (F3 repro): an empty mesh retained through an unknown
/// clip is evicted once EmptyGeometry proves it invalid, and the same
/// cache/VFS recovers after the file is repaired.
#[test]
fn warm_empty_mesh_evicts_on_proof_and_repairs() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let mesh_path = r"\image\enemy\001\001.mesh";
    let mesh_bytes = jx2_render::read_vfs_gbk(&vfs, mesh_path).expect("mesh bytes");

    // Serve an empty (zero-count) mesh that still parses.
    let guard = OverlayGuard::new("warm_empty");
    let mut empty_mesh = mesh_bytes.clone();
    empty_mesh[0x90..0x94].copy_from_slice(&0u32.to_le_bytes());
    empty_mesh[0x94..0x98].copy_from_slice(&0u32.to_le_bytes());
    let overlay = overlay_vfs_with(&guard, mesh_path, &empty_mesh);
    write_overlay_file(&guard, r"\image\enemy\001\empty_001a.Ani", &EMPTY_ANI_BYTES);
    let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");

    // Cold unknown-clip request on a distinct zero-clip .ani retains the (empty) mesh parse.
    let mut unknown_clip = overlay_registry.clone();
    unknown_clip
        .basic_actions
        .insert("普通站立".to_string(), "不存在的clip_11_06_16".to_string());
    unknown_clip
        .normal_npcs
        .get_mut("木人桩")
        .expect("木人桩 entry")
        .ani = "empty_001a.Ani".to_string();
    let mut cache = NpcVisualCache::new();
    match cache.load_model(
        &overlay,
        &unknown_clip,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::UnknownClip {
            clip, available, ..
        })) => {
            assert_eq!(clip, "不存在的clip_11_06_16");
            assert_eq!(available, 0);
        }
        other => panic!("expected UnknownClip, got {other:?}"),
    }
    assert_eq!(cache.mesh_count(), 1, "unknown clip retains parses");

    // The corrected registry proves the retained mesh invalid; attribution
    // evicts it even though this load did not introduce it.
    match cache.load_model(
        &overlay,
        &overlay_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::EmptyGeometry { .. })) => {}
        other => panic!("expected EmptyGeometry, got {other:?}"),
    }
    assert_eq!(cache.mesh_count(), 0, "proven-invalid mesh must be evicted");

    // Repair the file at the identical path; the same cache/VFS recovers
    // with finite, nonempty actual geometry.
    std::fs::write(overlay_disk_path(&guard, mesh_path), &mesh_bytes).expect("repair mesh");
    let repaired = cache
        .load_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("repaired mesh must validate");
    assert_eq!(repaired.manifest.vertices, 176);
    assert_eq!(repaired.manifest.faces, 156);
    assert_eq!(repaired.manifest.bones, 4);
    for v in &repaired.model.mesh.vertices {
        for x in &v.position {
            assert!(x.is_finite(), "repaired vertex data must be finite");
        }
    }
    assert_eq!(cache.mesh_count(), 1);

    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives warm-cache recovery");
}

/// Task-11-06-16 AC-3: a damaged animation retained through an unknown clip
/// is evicted once InvalidPose proves it invalid, while the healthy mesh and
/// material stay shared; repair recovers and genuine unknown clips keep
/// sharing.
#[test]
fn warm_invalid_animation_evicts_on_proof_and_repairs() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let ani_path = r"\image\enemy\001\001a.Ani";
    let ani_bytes = jx2_render::read_vfs_gbk(&vfs, ani_path).expect("ani bytes");

    // Audit every interval-bearing clip: the walker must patch exactly the
    // skeletal/morph clips, and the resolved idle clip must read zero.
    let real_set = jx2_render::AnimationSetFile::parse(&ani_bytes).expect("real ani parses");
    let interval_clips = real_set
        .clips
        .iter()
        .filter(|c| c.is_skeletal() || c.is_morph())
        .count();
    assert!(interval_clips >= 1, "fixture must carry interval clips");
    let guard = OverlayGuard::new("warm_pose");
    let mut flat_ani = ani_bytes.clone();
    assert_eq!(
        zero_all_clip_intervals(&mut flat_ani),
        interval_clips,
        "walker must audit every interval-bearing clip"
    );
    let parsed = jx2_render::AnimationSetFile::parse(&flat_ani).expect("mutated ani parses");
    assert_eq!(
        parsed
            .find_clip("站立01")
            .expect("idle clip")
            .total_duration_ms(),
        0.0
    );

    let overlay = overlay_vfs_with(&guard, ani_path, &flat_ani);
    let mut empty_mesh =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").expect("mesh");
    empty_mesh[0x90..0x94].copy_from_slice(&0u32.to_le_bytes());
    empty_mesh[0x94..0x98].copy_from_slice(&0u32.to_le_bytes());
    write_overlay_file(&guard, r"\image\enemy\001\empty_001.mesh", &empty_mesh);
    write_overlay_file(&guard, r"\image\enemy\001\empty_001a.Ani", &EMPTY_ANI_BYTES);
    let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");

    // Warm flat_ani and material in cache via EmptyGeometry (which evicts only the empty mesh).
    let mut warm_ani_registry = overlay_registry.clone();
    warm_ani_registry
        .normal_npcs
        .get_mut("木人桩")
        .expect("木人桩 entry")
        .mesh = "empty_001.mesh".to_string();
    let mut cache = NpcVisualCache::new();
    match cache.load_model(
        &overlay,
        &warm_ani_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::EmptyGeometry { .. })) => {}
        other => panic!("expected EmptyGeometry, got {other:?}"),
    }
    assert_eq!(cache.mesh_count(), 0, "empty warmup mesh must be evicted");
    assert_eq!(cache.material_count(), 1, "healthy material retained warm");
    assert_eq!(cache.animation_count(), 1, "flat_ani retained warm");

    // The corrected registry proves the retained animation invalid: only
    // the animation is evicted, the healthy mesh and material stay shared.
    match cache.load_model(
        &overlay,
        &overlay_registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::InvalidPose { .. })) => {}
        other => panic!("expected InvalidPose, got {other:?}"),
    }
    assert_eq!(
        cache.animation_count(),
        0,
        "proven-invalid animation evicted"
    );
    assert_eq!(cache.mesh_count(), 1, "healthy mesh preserved");
    assert_eq!(cache.material_count(), 1, "healthy material preserved");

    // Repair the file at the identical path; the same cache/VFS recovers.
    std::fs::write(overlay_disk_path(&guard, ani_path), &ani_bytes).expect("repair ani");
    let repaired = cache
        .load_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("repaired animation must validate");
    assert!(
        repaired
            .model
            .get_active_clip()
            .unwrap()
            .total_duration_ms()
            > 0.0
    );
    let mut advanced = repaired.model.clone();
    advanced.update(50.0);
    for mat in &advanced.evaluate_pose().bone_palette {
        for row in mat {
            for v in row {
                assert!(v.is_finite(), "repaired pose must be finite");
            }
        }
    }

    // A genuine zero-clip .ani on the same cache fails with UnknownClip { available: 0 }
    // while keeping the repaired mesh and animation shared.
    let mut unknown_clip = overlay_registry.clone();
    unknown_clip
        .basic_actions
        .insert("普通站立".to_string(), "不存在的clip_11_06_16".to_string());
    unknown_clip
        .normal_npcs
        .get_mut("木人桩")
        .expect("木人桩 entry")
        .ani = "empty_001a.Ani".to_string();
    match cache.load_model(
        &overlay,
        &unknown_clip,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::UnknownClip { available: 0, .. })) => {}
        other => panic!("expected UnknownClip {{ available: 0 }}, got {other:?}"),
    }
    let sibling = cache
        .load_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        )
        .expect("sibling reuses healthy parses");
    assert!(
        std::sync::Arc::ptr_eq(&repaired.model.mesh, &sibling.model.mesh),
        "genuine unknown clip must not discard healthy sharing"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            repaired.model.anim_set.as_ref().expect("anim"),
            sibling.model.anim_set.as_ref().expect("anim")
        ),
        "repaired animation stays shared"
    );

    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives warm-cache recovery");
}

/// Task-11-06-11: one cache shares immutable parses within a VFS context while
/// playback state stays per-model; failures never poison the cache and a
/// second VFS context never aliases the first.
#[test]
fn parsed_resources_shared_within_vfs_context() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");
    let mut cache = NpcVisualCache::new();

    let mut first = cache
        .load_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("first cached load");
    let second = cache
        .load_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("second cached load");

    // Identical files share all three allocations.
    assert!(
        std::sync::Arc::ptr_eq(&first.model.mesh, &second.model.mesh),
        "mesh must be shared"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            first.model.material.as_ref().expect("material"),
            second.model.material.as_ref().expect("material")
        ),
        "material must be shared"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            first.model.anim_set.as_ref().expect("anim"),
            second.model.anim_set.as_ref().expect("anim")
        ),
        "animation set must be shared"
    );
    assert_eq!(cache.mesh_count(), 1);
    assert_eq!(cache.material_count(), 1);
    assert_eq!(cache.animation_count(), 1);

    // Playback state stays independent: advancing one model leaves the other.
    first.model.update(50.0);
    assert!(first.model.elapsed_ms > 0.0);
    assert_eq!(second.model.elapsed_ms, 0.0);
    assert!(
        std::sync::Arc::ptr_eq(&first.model.mesh, &second.model.mesh),
        "sharing survives independent playback"
    );

    // A second action resolving to the same files shares the allocations too.
    let mut walk_registry = registry.clone();
    walk_registry
        .basic_actions
        .insert("行走".to_string(), "站立01".to_string());
    let mut walked = cache
        .load_model(&vfs, &walk_registry, "木人桩", LogicalAction::Walk)
        .expect("walk load with shared clip");
    assert!(std::sync::Arc::ptr_eq(
        &first.model.mesh,
        &walked.model.mesh
    ));
    assert!(std::sync::Arc::ptr_eq(
        first.model.material.as_ref().expect("material"),
        walked.model.material.as_ref().expect("material")
    ));
    assert!(std::sync::Arc::ptr_eq(
        first.model.anim_set.as_ref().expect("anim"),
        walked.model.anim_set.as_ref().expect("anim")
    ));
    walked.model.update(25.0);
    assert_eq!(second.model.elapsed_ms, 0.0);

    // Failure isolation: a broken entry through the same cache fails typed,
    // the sibling still shares the cached parses, and a retry succeeds.
    let mut broken = registry.clone();
    let mut npc_entry = broken
        .normal_npcs
        .get("木人桩")
        .expect("木人桩 npc entry")
        .clone();
    npc_entry.mesh = "不存在_11_06_11.mesh".to_string();
    broken.character_types.insert(
        "损坏_11_06_11".to_string(),
        broken.character_types["木人桩"].clone(),
    );
    let mut broken_npc = npc_entry.clone();
    broken_npc.display_type = "损坏_11_06_11".to_string();
    broken
        .normal_npcs
        .insert("损坏_11_06_11".to_string(), broken_npc);
    match cache.load_model(&vfs, &broken, "损坏_11_06_11", LogicalAction::NormalStand) {
        Err(WorldError::NpcVisual(NpcVisualError::Missing { kind, .. })) => {
            assert_eq!(kind, NpcResourceKind::Mesh);
        }
        other => panic!("expected Missing(Mesh), got {other:?}"),
    }
    assert_eq!(cache.mesh_count(), 1, "failure must not poison the cache");
    let sibling = cache
        .load_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives cached failure");
    assert!(std::sync::Arc::ptr_eq(
        &first.model.mesh,
        &sibling.model.mesh
    ));

    // A separate VFS context uses a separate cache: a truncated overlay mesh
    // fails there while this context's model stays valid (no aliasing).
    let mesh_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").expect("mesh bytes");
    let guard = OverlayGuard::new("cache_isolation");
    let overlay = overlay_vfs_with(
        &guard,
        r"\image\enemy\001\001.mesh",
        &mesh_bytes[..mesh_bytes.len() / 2],
    );
    let mut overlay_cache = NpcVisualCache::new();
    match overlay_cache.load_model(&overlay, &registry, "木人桩", LogicalAction::NormalStand) {
        Err(WorldError::NpcVisual(NpcVisualError::Corrupt { kind, .. })) => {
            assert_eq!(kind, NpcResourceKind::Mesh);
        }
        other => panic!("expected Corrupt(Mesh), got {other:?}"),
    }
    assert_eq!(overlay_cache.mesh_count(), 0);
    assert!(first.model.evaluate_pose().bone_palette.len() == 4);
}

/// AC-2: missing/truncated/unknown-clip failures are typed; sibling survives.
#[test]
fn missing_or_corrupt_npc_resource_isolated() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");

    // Valid sibling control.
    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("valid sibling must survive");

    // Registry initialization failure is separate from per-entity failure.
    let empty_root = OverlayGuard::new("empty_registry");
    let empty_vfs = VirtualFileSystem::new(empty_root.path(), FindFileMode::PakFirst);
    match load_npc_registry(&empty_vfs) {
        Err(WorldError::Render(_)) => {}
        other => panic!("expected Render registry failure, got {other:?}"),
    }

    // 1. Unknown display type -> Missing(RegistryEntry), no panic.
    match load_normal_npc_model(
        &vfs,
        &registry,
        "不存在的NPC_11_06_01",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::Missing { kind, .. })) => {
            assert_eq!(kind, NpcResourceKind::RegistryEntry);
        }
        other => panic!("expected Missing(RegistryEntry), got {other:?}"),
    }

    // 2. Missing mesh/material/animation files -> typed Missing; sibling loads.
    for (tag, kind, mutate) in [
        ("缺失Mesh_11_06_13", NpcResourceKind::Mesh, "mesh" as &str),
        ("缺失Mtl_11_06_13", NpcResourceKind::Material, "mtl"),
        ("缺失Ani_11_06_13", NpcResourceKind::Animation, "ani"),
    ] {
        let mut broken = registry.clone();
        let base = broken
            .character_types
            .get("木人桩")
            .expect("木人桩 entry")
            .clone();
        broken.character_types.insert(tag.to_string(), base);
        let mut npc_entry = broken
            .normal_npcs
            .get("木人桩")
            .expect("木人桩 npc entry")
            .clone();
        npc_entry.display_type = tag.to_string();
        let missing_path = format!("不存在_11_06_13.{mutate}");
        match mutate {
            "mesh" => npc_entry.mesh = missing_path.clone(),
            "mtl" => npc_entry.mtl = missing_path.clone(),
            _ => npc_entry.ani = missing_path.clone(),
        }
        broken.normal_npcs.insert(tag.to_string(), npc_entry);
        // The resolved path joins the entry base dir with the file name.
        let expected_path = format!(r"\image\enemy\001\{missing_path}");
        match load_normal_npc_model(&vfs, &broken, tag, LogicalAction::NormalStand) {
            Err(WorldError::NpcVisual(NpcVisualError::Missing {
                kind: got, path, ..
            })) => {
                assert_eq!(got, kind, "case {tag}");
                assert_eq!(path, expected_path, "case {tag}");
            }
            other => panic!("case {tag}: expected Missing({kind:?}), got {other:?}"),
        }
        load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
            .expect("sibling survives missing-file failure");
    }

    // 3. Zero-clip .ani -> UnknownClip { available: 0 } (set_clip alone is not proof).
    let mut unknown_clip = registry.clone();
    unknown_clip
        .basic_actions
        .insert("普通站立".to_string(), "不存在的clip_11_06_01".to_string());
    let check_model = jx2_render::Model3D::new(
        std::sync::Arc::new(
            jx2_render::MeshFile::parse(
                &jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").unwrap(),
            )
            .unwrap(),
        ),
        None,
        None,
    );
    assert!(
        check_model.get_active_clip().is_none(),
        "no clip set yet resolves nothing"
    );
    let empty_ani_guard = OverlayGuard::new("empty_ani_01");
    let empty_ani_overlay = overlay_vfs_with(
        &empty_ani_guard,
        r"\image\enemy\001\001a.Ani",
        &EMPTY_ANI_BYTES,
    );
    match load_normal_npc_model(
        &empty_ani_overlay,
        &unknown_clip,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::UnknownClip {
            clip, available, ..
        })) => {
            assert_eq!(clip, "不存在的clip_11_06_01");
            assert_eq!(available, 0);
        }
        other => panic!("expected UnknownClip, got {other:?}"),
    }

    // 4. Truncated mesh/material/animation bytes fail typed parses; sibling loads.
    let mesh_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001.mesh").expect("mesh bytes");
    assert!(jx2_render::MeshFile::parse(&mesh_bytes[..mesh_bytes.len() / 2]).is_err());
    let mtl_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001a.Mtl").expect("mtl bytes");
    assert!(jx2_render::MaterialFile::parse(&mtl_bytes[..mtl_bytes.len() / 2]).is_err());
    let ani_bytes =
        jx2_render::read_vfs_gbk(&vfs, r"\image\enemy\001\001a.Ani").expect("ani bytes");
    assert!(jx2_render::AnimationSetFile::parse(&ani_bytes[..ani_bytes.len() / 2]).is_err());
    assert!(jx2_render::MeshFile::parse(&[]).is_err());

    // 4b. Builder maps truncated on-disk mesh/material/animation to typed
    // Corrupt(kind) with the exact path, each in a unique overlay directory.
    for (tag, virtual_path, full_bytes, kind) in [
        (
            "corrupt_mesh",
            r"\image\enemy\001\001.mesh" as &str,
            mesh_bytes.clone(),
            NpcResourceKind::Mesh,
        ),
        (
            "corrupt_mtl",
            r"\image\enemy\001\001a.Mtl",
            mtl_bytes.clone(),
            NpcResourceKind::Material,
        ),
        (
            "corrupt_ani",
            r"\image\enemy\001\001a.Ani",
            ani_bytes.clone(),
            NpcResourceKind::Animation,
        ),
    ] {
        let guard = OverlayGuard::new(tag);
        let overlay = overlay_vfs_with(&guard, virtual_path, &full_bytes[..full_bytes.len() / 2]);
        let overlay_registry = load_npc_registry(&overlay).expect("overlay registry must load");
        match load_normal_npc_model(
            &overlay,
            &overlay_registry,
            "木人桩",
            LogicalAction::NormalStand,
        ) {
            Err(WorldError::NpcVisual(NpcVisualError::Corrupt {
                kind: got, path, ..
            })) => {
                assert_eq!(got, kind, "case {tag}");
                assert_eq!(path, virtual_path, "case {tag}");
            }
            other => panic!("case {tag}: expected Corrupt({kind:?}), got {other:?}"),
        }
        load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
            .expect("sibling survives truncated-fixture failures");
    }
}

/// Real-PAK verification for `TASK-22-66A`: `022.mesh` (`荡刀客`, 6 NaN UVs) and
/// `f2_hd_mod027`/`028.mesh` (8 unreferenced NaN positions) parse with 100% finite
/// vertices and load cleanly through the validated pipeline.
#[test]
fn legacy_nonfinite_pak_meshes_sanitize_and_load_cleanly() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");

    // 1. `荡刀客` (`022.mesh` + `022c.Mtl` + `022c.Ani` + `WQ022c`) via NpcVisualCache::load_model.
    let mut cache = NpcVisualCache::new();
    let validated = cache
        .load_model(&vfs, &registry, "荡刀客", LogicalAction::NormalStand)
        .expect("荡刀客 (022.mesh) must sanitize NaN UVs and validate cleanly");
    assert!(
        validated
            .resolved
            .mesh_path
            .eq_ignore_ascii_case(r"\image\enemy\022\022.mesh"),
        "unexpected mesh path: {}",
        validated.resolved.mesh_path
    );
    assert!(
        validated
            .resolved
            .mtl_path
            .eq_ignore_ascii_case(r"\image\enemy\022\022c.Mtl"),
        "unexpected mtl path: {}",
        validated.resolved.mtl_path
    );
    assert!(
        validated
            .resolved
            .ani_path
            .eq_ignore_ascii_case(r"\image\enemy\022\022c.Ani"),
        "unexpected ani path: {}",
        validated.resolved.ani_path
    );
    assert!(
        validated
            .resolved
            .weapons
            .iter()
            .any(|w| w.mesh_path.to_ascii_lowercase().contains("wq022c")),
        "expected WQ022c weapon in resolved weapons: {:?}",
        validated.resolved.weapons
    );
    assert!(
        !validated.weapons.is_empty(),
        "WQ022c weapon model must attach cleanly"
    );

    let mesh_022 = &validated.model.mesh;
    assert_eq!(mesh_022.vertex_count(), 638);
    assert_eq!(mesh_022.face_count(), 564);
    for (i, v) in mesh_022.vertices.iter().enumerate() {
        assert!(
            v.position.iter().all(|c| c.is_finite())
                && v.normal.iter().all(|c| c.is_finite())
                && v.uv.iter().all(|c| c.is_finite())
                && v.bone_weights.iter().all(|c| c.is_finite()),
            "022.mesh vertex {i} must be 100% finite after sanitization"
        );
    }
    for idx in [349usize, 350, 351, 361, 362, 363] {
        assert_eq!(
            mesh_022.vertices[idx].uv,
            [0.0, 0.0],
            "022.mesh NaN UV vertex {idx} must sanitize to [0.0, 0.0]"
        );
    }
    admit_to_scene_queue(&validated);

    // 2. Player head meshes with 8 unreferenced NaN positions parse 100% finite.
    for head_path in [
        r"\image\player\f2_hd_mod027.mesh",
        r"\image\player\f2_hd_mod028.mesh",
    ] {
        let bytes = jx2_render::read_vfs_gbk(&vfs, head_path)
            .unwrap_or_else(|e| panic!("read {head_path}: {e}"));
        let mesh = jx2_render::MeshFile::parse(&bytes)
            .unwrap_or_else(|e| panic!("parse {head_path}: {e}"));
        assert!(mesh.vertex_count() > 72, "{head_path} vertex count");
        assert!(mesh.face_count() > 0, "{head_path} face count");
        for (i, v) in mesh.vertices.iter().enumerate() {
            assert!(
                v.position.iter().all(|c| c.is_finite())
                    && v.normal.iter().all(|c| c.is_finite())
                    && v.uv.iter().all(|c| c.is_finite())
                    && v.bone_weights.iter().all(|c| c.is_finite()),
                "{head_path} vertex {i} must be 100% finite after sanitization"
            );
        }
        for idx in [19usize, 20, 21, 38, 55, 56, 57, 72] {
            assert_eq!(
                mesh.vertices[idx].position,
                [0.0, 0.0, 0.0],
                "{head_path} unreferenced NaN vertex {idx} must sanitize to origin"
            );
        }
    }
}
