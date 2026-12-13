//! `TASK-11-06-72`: NPC template resource corpus classifier and manifest tests.
//!
//! Real-asset fixtures fail loudly via `assert!` when unavailable: no silent skip.

use std::collections::HashSet;
use std::path::Path;

use jx2_render::{CharacterBodyType, LogicalAction};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_player_visual, classify_npc_resource_corpus, load_npc_registry, wooden_dummy_expectation,
    EntityEquipment, FiveElementSeries, NpcCorpusStatus, NpcKind, NpcTemplate, NpcTemplateTable,
    PlayerVisualRequest, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> VirtualFileSystem {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-72: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-72: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-72: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    vfs
}

fn figure_and_sex_for_body(body_type: CharacterBodyType) -> (u8, u8) {
    match body_type {
        CharacterBodyType::StandardMale => (0, 1),
        CharacterBodyType::MuscularMale => (1, 1),
        CharacterBodyType::SexyFemale => (2, 2),
        CharacterBodyType::PetiteFemale => (3, 2),
    }
}

#[test]
fn resource_corpus_has_explicit_support_classification() {
    let vfs = real_vfs();
    let templates =
        NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt template table must load from real VFS");
    let registry = load_npc_registry(&vfs).expect("NpcResRegistry must load from real VFS");

    let report =
        classify_npc_resource_corpus(&vfs, &registry, &templates, LogicalAction::NormalStand);

    assert_eq!(report.entries.len(), templates.len());
    assert_eq!(report.total_classified(), templates.len());
    assert_eq!(report.provenance.packages, NPC_FIXTURE_ARCHIVE_PRECEDENCE);
    assert!(report.supported > 0, "expected at least one supported NPC");
    assert_eq!(
        report.other_error, 0,
        "unexpected unclassified errors in corpus report"
    );

    // Deterministic ascending `template_id` ordering across `report.entries`.
    for pair in report.entries.windows(2) {
        assert!(
            pair[0].template_id < pair[1].template_id,
            "entries not strictly ascending: {} vs {}",
            pair[0].template_id,
            pair[1].template_id
        );
    }

    // `template_id == 4` ("木人桩") must be Supported and match `wooden_dummy_expectation()`.
    let expected = wooden_dummy_expectation();
    let dummy_entry = report
        .entries
        .iter()
        .find(|entry| entry.template_id == 4)
        .expect("template_id 4 (木人桩) must be present in npcs.txt");
    assert_eq!(dummy_entry.npc_res_type, expected.display_type);
    match &dummy_entry.status {
        NpcCorpusStatus::Supported {
            mesh_path,
            mtl_path,
            ani_path,
            clip_name,
            vertices,
            faces,
            bones,
        } => {
            assert_eq!(mesh_path, expected.mesh_path);
            assert_eq!(mtl_path, expected.mtl_path);
            assert_eq!(ani_path, expected.ani_path);
            assert_eq!(clip_name, expected.clip_name);
            assert_eq!(*vertices, expected.vertices);
            assert_eq!(*faces, expected.faces);
            assert_eq!(*bones, expected.bones);
        }
        other => panic!("template_id 4 must be Supported, got {other:?}"),
    }

    // Every `PlayerBodyType` referenced in the corpus builds cleanly via `build_player_visual`.
    let default_equipment = EntityEquipment::default();
    let mut verified_body_types = HashSet::new();
    for entry in &report.entries {
        if let NpcCorpusStatus::PlayerBodyType { body_type } = entry.status {
            if verified_body_types.insert(body_type) {
                let (figure, sex) = figure_and_sex_for_body(body_type);
                let req = PlayerVisualRequest {
                    figure,
                    sex,
                    mounted: false,
                    equipment: &default_equipment,
                    action: LogicalAction::NormalStand,
                    skill_clip: None,
                    speed_percent_override: None,
                };
                let model = build_player_visual(&vfs, &registry, &req).unwrap_or_else(|e| {
                    panic!(
                        "PlayerBodyType {body_type:?} (template {}) must build cleanly: {e}",
                        entry.template_id
                    )
                });
                assert_eq!(model.selection.body_type, body_type);
            }
        }
    }
    assert!(
        !verified_body_types.is_empty(),
        "expected at least one PlayerBodyType entry in npcs.txt corpus"
    );

    // Synthetic unknown-res-type template increments `missing_registry_entry` without incrementing `supported`.
    let mut augmented = templates.clone();
    let synthetic_id = u16::MAX;
    assert!(
        augmented.get(synthetic_id).is_none(),
        "synthetic template_id {synthetic_id} unexpectedly exists"
    );
    augmented.insert(NpcTemplate {
        template_id: synthetic_id,
        name: "SyntheticMissingNpc".to_string(),
        kind: NpcKind::Monster,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 100,
        walk_speed: 8,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "__synthetic_missing_npc_res__".to_string(),
        replace_res: String::new(),
    });

    let augmented_report =
        classify_npc_resource_corpus(&vfs, &registry, &augmented, LogicalAction::NormalStand);
    assert_eq!(augmented_report.entries.len(), augmented.len());
    assert_eq!(augmented_report.total_classified(), augmented.len());
    assert_eq!(augmented_report.supported, report.supported);
    assert_eq!(
        augmented_report.missing_registry_entry,
        report.missing_registry_entry + 1
    );
    let synthetic_entry = augmented_report
        .entries
        .last()
        .expect("augmented report must contain synthetic entry");
    assert_eq!(synthetic_entry.template_id, synthetic_id);
    assert_eq!(
        synthetic_entry.status,
        NpcCorpusStatus::MissingRegistryEntry
    );
}

#[test]
fn corpus_classification_is_deterministic_across_runs() {
    let vfs = real_vfs();
    let templates =
        NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt template table must load from real VFS");
    let registry = load_npc_registry(&vfs).expect("NpcResRegistry must load from real VFS");

    let report1 =
        classify_npc_resource_corpus(&vfs, &registry, &templates, LogicalAction::NormalStand);
    let report2 =
        classify_npc_resource_corpus(&vfs, &registry, &templates, LogicalAction::NormalStand);
    assert_eq!(report1, report2);
}
