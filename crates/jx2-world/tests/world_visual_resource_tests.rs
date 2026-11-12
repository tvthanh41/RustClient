//! `TASK-11-06-01`: normal-NPC CPU resource loading.
//!
//! Real-asset fixtures fail clearly when unavailable: no silent skip.
//! Synthetic malformed fixtures supplement (never replace) real assets.

use std::path::Path;

use jx2_render::{hash_gbk_path, LogicalAction};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_fixture_manifest, load_normal_npc_model, load_npc_registry, NpcResourceKind,
    NpcVisualError, WorldError,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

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

    // Independently recorded expectations (cross-checked with npcres_tests).
    assert_eq!(r.mesh_path, r"\image\enemy\001\001.mesh");
    assert_eq!(r.mtl_path, r"\image\enemy\001\001a.Mtl");
    assert_eq!(r.ani_path, r"\image\enemy\001\001a.Ani");
    assert_eq!(r.clip_name, "站立01");

    // Archive precedence + hash identity.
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

    // Usable geometry + fixture manifest agreement.
    let m = &validated.manifest;
    assert_eq!(m.display_type, "木人桩");
    assert_eq!(m.mesh_path, r.mesh_path);
    assert_eq!(m.mtl_path, r.mtl_path);
    assert_eq!(m.ani_path, r.ani_path);
    assert_eq!(m.clip_name, "站立01");
    assert_eq!(m.mesh_hash, hash_gbk_path(&r.mesh_path));
    assert_eq!(m.mtl_hash, hash_gbk_path(&r.mtl_path));
    assert_eq!(m.ani_hash, hash_gbk_path(&r.ani_path));
    assert_eq!(
        m.archive_precedence,
        vec![
            "settings_c.pak".to_string(),
            "settings.pak".to_string(),
            "image.pak".to_string()
        ]
    );
    assert!(m.vertices > 0, "mesh has no vertices");
    assert!(m.faces > 0, "mesh has no faces");
    assert_eq!(m.bones, 4, "001.mesh skeleton must have 4 bones");
    assert!(m.clip_duration_ms > 0.0);
    assert!(r.scale > 0.0 && r.height > 0.0);

    // Independently checked pose: frame 0 of the idle clip is the bind pose.
    let pose0 = validated.model.evaluate_pose();
    assert_eq!(pose0.bone_palette.len(), 4);
    for (i, mat) in pose0.bone_palette.iter().enumerate() {
        assert!((mat[0][0] - 1.0).abs() < 1e-2, "bone {i} diag[0]");
        assert!((mat[1][1] - 1.0).abs() < 1e-2, "bone {i} diag[1]");
        assert!((mat[2][2] - 1.0).abs() < 1e-2, "bone {i} diag[2]");
        assert!((mat[3][3] - 1.0).abs() < 1e-2, "bone {i} diag[3]");
        assert!(
            mat[3][0].abs() < 1e-2 && mat[3][1].abs() < 1e-2 && mat[3][2].abs() < 1e-2,
            "bone {i} translation"
        );
        for row in mat {
            for v in row {
                assert!(v.is_finite(), "bone {i} pose must be finite");
            }
        }
    }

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

    // Manifest builder agrees with the observed model.
    let rebuilt = build_fixture_manifest("木人桩", r, &validated.model);
    assert_eq!(rebuilt, *m);
}

/// AC-2: missing/truncated/unknown-clip failures are typed; sibling survives.
#[test]
fn missing_or_corrupt_npc_resource_isolated() {
    let vfs = real_vfs();
    let registry = load_npc_registry(&vfs).expect("registry must load");

    // Valid sibling control.
    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("valid sibling must survive");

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

    // 2. Missing mesh file -> Missing(Mesh), sibling still loads.
    let mut missing_mesh = registry.clone();
    let base = missing_mesh
        .character_types
        .get("木人桩")
        .expect("木人桩 entry")
        .clone();
    missing_mesh.character_types.insert(
        "缺失NPC_11_06_01".to_string(),
        jx2_render::CharacterTypeEntry {
            display_type: "缺失NPC_11_06_01".to_string(),
            ..base
        },
    );
    let mut npc_entry = missing_mesh
        .normal_npcs
        .get("木人桩")
        .expect("木人桩 npc entry")
        .clone();
    npc_entry.display_type = "缺失NPC_11_06_01".to_string();
    npc_entry.mesh = "不存在_11_06_01.mesh".to_string();
    missing_mesh
        .normal_npcs
        .insert("缺失NPC_11_06_01".to_string(), npc_entry);
    match load_normal_npc_model(
        &vfs,
        &missing_mesh,
        "缺失NPC_11_06_01",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::Missing { kind, .. })) => {
            assert_eq!(kind, NpcResourceKind::Mesh);
        }
        other => panic!("expected Missing(Mesh), got {other:?}"),
    }
    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives missing-mesh failure");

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

    // 4b. Builder maps a truncated on-disk mesh to typed Corrupt(Mesh).
    let overlay_root = std::env::temp_dir().join("jx2_11_06_01_corrupt_mesh");
    let overlay_mesh = overlay_root
        .join("image")
        .join("enemy")
        .join("001")
        .join("001.mesh");
    std::fs::create_dir_all(overlay_mesh.parent().expect("overlay parent")).expect("overlay dirs");
    std::fs::write(&overlay_mesh, &mesh_bytes[..mesh_bytes.len() / 2]).expect("overlay mesh");
    let mut overlay_vfs = VirtualFileSystem::new(&overlay_root, jx2_vfs::FindFileMode::DiskFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak = PakArchive::open(Path::new(REAL_CLIENT_DIR).join("data").join(pak_name))
            .unwrap_or_else(|e| panic!("overlay open {pak_name}: {e}"));
        overlay_vfs.add_package(pak);
    }
    match load_normal_npc_model(
        &overlay_vfs,
        &registry,
        "木人桩",
        LogicalAction::NormalStand,
    ) {
        Err(WorldError::NpcVisual(NpcVisualError::Corrupt { kind, path, .. })) => {
            assert_eq!(kind, NpcResourceKind::Mesh);
            assert_eq!(path, r"\image\enemy\001\001.mesh");
        }
        other => panic!("expected Corrupt(Mesh), got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&overlay_root);
    load_normal_npc_model(&vfs, &registry, "木人桩", LogicalAction::NormalStand)
        .expect("sibling survives truncated-fixture failures");
}
