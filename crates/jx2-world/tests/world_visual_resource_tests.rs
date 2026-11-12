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
    WorldError, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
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

/// Writes `bytes` under `root` mirroring `virtual_path`, then returns a
/// `DiskFirst` VFS over `root` plus the three real packages.
fn overlay_vfs_with(guard: &OverlayGuard, virtual_path: &str, bytes: &[u8]) -> VirtualFileSystem {
    let relative: PathBuf = virtual_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .collect();
    let disk_path = guard.path().join(relative);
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

/// Byte offset of the first float of bone 0's offset matrix in a real mesh.
fn first_bone_matrix_offset(mesh_bytes: &[u8]) -> usize {
    let bone_off = read_u32_le(mesh_bytes, 0xbc);
    let num_children = read_u32_le(mesh_bytes, bone_off + 4 + 60);
    bone_off + 4 + 64 + num_children * 30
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
    let declared: Vec<String> = NPC_FIXTURE_ARCHIVE_PRECEDENCE
        .iter()
        .map(|s| s.to_string())
        .collect();
    let rebuilt = build_fixture_manifest("木人桩", r, &validated.model, &declared, &provenance);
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

/// Task-11-06-12 AC-2/AC-3: provenance is explicit and observed, not assumed.
#[test]
fn fixture_provenance_distinguishes_disk_overlay_from_packages() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");

    // Package-only load reports PakFirst with the declared package order.
    let validated = load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("real load");
    assert_eq!(validated.manifest.vfs_find_mode, "PakFirst");
    assert_eq!(validated.manifest.package_count, 3);
    assert_eq!(
        validated.manifest.archive_precedence,
        NPC_FIXTURE_ARCHIVE_PRECEDENCE
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    );

    // Same bytes through a DiskFirst overlay report DiskFirst with the
    // caller-declared overlay-first order: the fixed package list is never
    // presented as the observed configuration.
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
        overlay_validated.manifest.archive_precedence, validated.manifest.archive_precedence,
        "same declared fixture order, different observed find mode"
    );
    // Geometry still matches the independent expectations through the overlay.
    assert_eq!(
        overlay_validated.manifest.vertices,
        validated.manifest.vertices
    );
    assert_eq!(overlay_validated.manifest.faces, validated.manifest.faces);

    // The overlay manifest does NOT satisfy the package-only expectations:
    // provenance mismatch fails instead of silently passing.
    let mut package_only = wooden_dummy_expectation();
    package_only.vfs_find_mode = "PakFirst";
    assert!(
        package_only.check_validated(&overlay_validated).is_err(),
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

    let cases: &[(&str, usize, f32, &str)] = &[
        ("nan_position", pos_off, f32::NAN, "non-finite position"),
        (
            "infinite_position",
            pos_off,
            f32::INFINITY,
            "non-finite position",
        ),
        ("nan_normal", normal_off, f32::NAN, "non-finite normal"),
        ("infinite_uv", uv_off, f32::INFINITY, "non-finite uv"),
        (
            "nan_bone_matrix",
            bone_mat_off,
            f32::NAN,
            "non-finite offset matrix",
        ),
    ];
    for (tag, offset, value, reason_fragment) in cases {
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

    // 3. Unknown clip -> UnknownClip (set_clip alone is not proof).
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
    match load_normal_npc_model(&vfs, &unknown_clip, "木人桩", LogicalAction::NormalStand) {
        Err(WorldError::NpcVisual(NpcVisualError::UnknownClip { clip, .. })) => {
            assert_eq!(clip, "不存在的clip_11_06_01");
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
