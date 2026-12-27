use std::path::{Path, PathBuf};

use slotmap::Key;

use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    hash_npc_template_name, FiveElementSeries, NpcKind, NpcTableParser, NpcTemplate,
    NpcTemplateTable, WorldError, WorldState,
};

fn get_client_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("JX2_CLIENT_DIR") {
        let p = PathBuf::from(dir);
        if p.exists() {
            return Some(p);
        }
    }
    let default_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
    if default_path.exists() {
        Some(default_path)
    } else {
        None
    }
}

fn load_real_vfs(client_path: &Path) -> VirtualFileSystem {
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);

    // Load settings_c.pak (priority 1), then settings.pak (priority 2)
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let p = data_dir.join(pak_name);
        if p.exists() {
            if let Ok(archive) = PakArchive::open(&p) {
                vfs.add_package(archive);
            }
        }
    }
    vfs
}

fn make_synthetic_table() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 5;
    table.player_run_speed = 14;

    table.insert(NpcTemplate {
        template_id: 4,
        name: "Cọc gỗ".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 120,
        walk_speed: 0, // Legitimate stationary dummy
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "木人桩".to_string(),
        replace_res: String::new(),
    });

    table.insert(NpcTemplate {
        template_id: 1,
        name: "Player Archetype".to_string(),
        kind: NpcKind::Player,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 500,
        walk_speed: 5,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "std_man".to_string(),
        replace_res: String::new(),
    });

    table
}

#[test]
fn real_settings_npcs_txt_loads_templates_and_populates_spawned_entity() {
    let Some(client_dir) = get_client_dir() else {
        eprintln!("Skipping real assets test: client directory not found");
        return;
    };

    let vfs = load_real_vfs(&client_dir);
    let mut world = WorldState::from_vfs(&vfs).expect("WorldState::from_vfs must succeed");

    assert!(
        world.templates.len() > 100,
        "Should load hundreds of NPC templates, loaded {}",
        world.templates.len()
    );

    // AC-2: Template 4 decodes to TCVN3 name containing "Cọc gỗ" (木人桩),
    // kind == NpcKind::MonsterLow, non-empty GBK npc_res_type, a non-panicking life_max,
    // legitimate stationary walk_speed == 0, series_def == Metal (0=Không/Metal), series_atk == Metal.
    let t4 = world
        .templates
        .get(4)
        .cloned()
        .expect("Template 4 must exist");
    assert!(
        t4.name.to_lowercase().contains("cọc gỗ"),
        "Template 4 name expected to contain 'cọc gỗ', got '{}'",
        t4.name
    );
    assert_eq!(
        t4.kind,
        NpcKind::MonsterLow,
        "Template 4 kind must be MonsterLow (3)"
    );
    assert_eq!(
        t4.npc_res_type, "木人桩",
        "Template 4 npc_res_type must be 木人桩"
    );
    assert_eq!(
        t4.walk_speed, 0,
        "Template 4 stationary walk_speed must be 0 (Finding 2)"
    );
    assert_eq!(
        t4.series_def,
        FiveElementSeries::Metal,
        "Template 4 series_def must be read from Col 2"
    );
    assert_eq!(
        t4.series_atk,
        FiveElementSeries::Metal,
        "Template 4 series_atk must be read from Col 3 (Finding 1 & 9)"
    );

    // Spawn an entity from real template 4
    let dw_id = 10042;
    let setting_idx = (4u32 << 16) | 10u32;
    let key = world
        .spawn_from_setting_idx(dw_id, setting_idx, Some((1000, 2000)))
        .expect("Spawn from real template 4");

    let entity = world.get(key).expect("Entity must be retrievable by key");
    assert_eq!(entity.template_id, 4);
    assert_eq!(entity.level, 10);
    assert_eq!(entity.kind, NpcKind::MonsterLow);
    assert_eq!(entity.npc_res_type, t4.npc_res_type);
    assert_eq!(entity.walk_speed, 0);
    assert_eq!((entity.mps_pos().x, entity.mps_pos().y), (1000, 2000));
    assert_eq!(entity.life_percent, 100);
    assert_eq!(entity.doing, 1); // Stand
    assert_eq!(entity.custom_camp, Some(0)); // NPC base reset at VA 0x0048eec5.
}

#[test]
fn real_assets_preserve_raw_kinds_and_five_elements() {
    let Some(client_dir) = get_client_dir() else {
        eprintln!("Skipping real assets test: client directory not found");
        return;
    };

    let vfs = load_real_vfs(&client_dir);
    let world = WorldState::from_vfs(&vfs).expect("WorldState::from_vfs must succeed");

    // Finding 3: Raw kinds 2, 10, 11, 14 exist in the shipped npcs.txt
    let mut found_kind2 = 0;
    let mut found_kind10 = 0;
    let mut found_kind11 = 0;
    let mut found_kind14 = 0;

    for id in 1..=world.templates.len() as u16 {
        if let Some(t) = world.templates.get(id) {
            match t.kind {
                NpcKind::Kind2 => {
                    found_kind2 += 1;
                    assert_eq!(t.kind.to_raw(), 2);
                    assert_eq!(t.kind.relation_index(), Some(2));
                }
                NpcKind::Kind10 => {
                    found_kind10 += 1;
                    assert_eq!(t.kind.to_raw(), 10);
                    assert_eq!(t.kind.relation_index(), Some(10));
                }
                NpcKind::Kind11 => {
                    found_kind11 += 1;
                    assert_eq!(t.kind.to_raw(), 11);
                    assert_eq!(t.kind.relation_index(), Some(11));
                }
                NpcKind::Kind14 => {
                    found_kind14 += 1;
                    assert_eq!(t.kind.to_raw(), 14);
                    assert_eq!(t.kind.relation_index(), Some(14));
                }
                _ => {}
            }
        }
    }

    assert!(found_kind2 > 0, "Kind 2 must exist in npcs.txt");
    assert!(found_kind10 > 0, "Kind 10 must exist in npcs.txt");
    assert!(found_kind11 > 0, "Kind 11 must exist in npcs.txt");
    assert!(found_kind14 > 0, "Kind 14 must exist in npcs.txt");
}

#[test]
fn player_setting_ini_loads_walk_and_run_speeds() {
    let Some(client_dir) = get_client_dir() else {
        eprintln!("Skipping real assets test: client directory not found");
        return;
    };

    let vfs = load_real_vfs(&client_dir);

    // Finding 4: Standalone parser without INI returns default 8/8
    let raw_bytes = vfs
        .read_file("\\settings\\npcs.txt")
        .expect("Read npcs.txt");
    let standalone_table =
        jx2_world::NpcTableParser::parse(&raw_bytes).expect("Parse npcs.txt standalone");
    assert_eq!(
        standalone_table.player_walk_speed, 8,
        "Standalone parser must yield engine default 8"
    );
    assert_eq!(
        standalone_table.player_run_speed, 8,
        "Standalone parser must yield engine default 8"
    );

    // from_vfs loads player_setting.ini and overrides speeds to 5 and 14
    let table = NpcTemplateTable::from_vfs(&vfs).expect("Load templates from VFS");
    assert_eq!(
        table.player_walk_speed, 5,
        "Player walk speed must be 5 from player_setting.ini"
    );
    assert_eq!(
        table.player_run_speed, 14,
        "Player run speed must be 14 from player_setting.ini"
    );
}

#[test]
fn spawn_from_setting_idx_decodes_template_id_and_level() {
    let table = make_synthetic_table();
    let mut world = WorldState::new(table);

    // AC-3: spawn_from_setting_idx(dw_id, 0x0004_000A) creates entity with template_id == 4, level == 10, kind == MonsterLow
    let dw_id = 999;
    let setting_idx = 0x0004_000A; // template 4, level 10
    let key = world
        .spawn_from_setting_idx(dw_id, setting_idx, Some((500, 600)))
        .expect("spawn_from_setting_idx must succeed");

    let ent = world.get(key).expect("Entity must exist");
    assert_eq!(ent.key, key);
    assert_eq!(ent.dw_id, 999);
    assert_eq!(ent.template_id, 4);
    assert_eq!(ent.level, 10);
    assert_eq!(ent.kind, NpcKind::MonsterLow);
    assert_eq!(ent.name, "Cọc gỗ");
    assert_eq!(ent.npc_res_type, "木人桩");
    assert_eq!(ent.walk_speed, 0); // Stationary dummy
    assert_eq!(ent.run_speed, 12); // fallback for non-player
    assert_eq!(ent.jump_speed, 20); // fallback jump speed
    assert_eq!(ent.life_percent, 100);
    assert_eq!(ent.doing, 1); // Stand
    assert_eq!((ent.mps_pos().x, ent.mps_pos().y), (500, 600));
}

#[test]
fn dw_id_index_and_generation_after_slot_reuse() {
    let table = make_synthetic_table();
    let mut world = WorldState::new(table);

    // Spawn first entity
    let key1 = world
        .spawn_from_setting_idx(1001, 0x0004_0001, None)
        .expect("Spawn entity 1");
    assert_eq!(world.get_by_dw_id(1001), Some(key1));
    assert!(world.get(key1).is_some());

    // Remove first entity
    let removed = world.remove_remote_by_dw_id(1001).expect("Remove entity 1");
    assert_eq!(removed.dw_id, 1001);
    assert_eq!(world.get_by_dw_id(1001), None);
    assert!(
        world.get(key1).is_none(),
        "Old key1 must be None after removal"
    );

    // Spawn a second entity which reuses the same SlotMap slot
    let key2 = world
        .spawn_from_setting_idx(1002, 0x0004_0002, None)
        .expect("Spawn entity 2");

    // Finding 10: Explicitly prove slot reuse and generation bumping
    let d1 = key1.data().as_ffi();
    let d2 = key2.data().as_ffi();
    let slot_idx1 = d1 as u32;
    let slot_idx2 = d2 as u32;
    let gen1 = d1 >> 32;
    let gen2 = d2 >> 32;

    assert_eq!(
        slot_idx1, slot_idx2,
        "key2 must reuse the exact same slot index as key1"
    );
    assert_ne!(gen1, gen2, "key2 must have a bumped generation counter");
    assert_ne!(
        key1, key2,
        "Generations must differ even though underlying slot index is reused"
    );
    assert!(
        world.get(key1).is_none(),
        "Stale key1 must still return None"
    );
    assert!(
        world.get(key2).is_some(),
        "New key2 must return active entity"
    );
    assert_eq!(world.get_by_dw_id(1002), Some(key2));
}

#[test]
fn remove_remote_never_removes_local_player() {
    let table = make_synthetic_table();
    let mut world = WorldState::new(table);

    // Spawn local player
    let local_key = world
        .spawn_from_setting_idx(100, 0x0001_0050, None)
        .expect("Spawn local player");
    world.set_local_player(local_key);

    // Spawn a remote entity
    let remote_key = world
        .spawn_from_setting_idx(200, 0x0004_0005, None)
        .expect("Spawn remote NPC");

    // AC-5: Attempting to remove local player via remove_remote_by_dw_id returns None and leaves slot intact
    let remove_attempt = world.remove_remote_by_dw_id(100);
    assert!(
        remove_attempt.is_none(),
        "remove_remote_by_dw_id must return None for local player"
    );
    assert!(
        world.get(local_key).is_some(),
        "Local player entity must remain untouched"
    );
    assert_eq!(
        world.get_by_dw_id(100),
        Some(local_key),
        "dw_id index for local player must remain"
    );

    // Removing remote entity succeeds
    let remote_removed = world.remove_remote_by_dw_id(200);
    assert!(remote_removed.is_some(), "Remote NPC removal must succeed");
    assert!(world.get(remote_key).is_none());
}

#[test]
fn invalid_and_duplicate_dw_id_are_rejected() {
    let table = make_synthetic_table();
    let mut world = WorldState::new(table);

    // AC-6: dw_id == 0 is rejected with InvalidEntityId
    let err_zero = world.spawn_from_setting_idx(0, 0x0004_0001, None);
    assert!(
        matches!(err_zero, Err(WorldError::InvalidEntityId)),
        "Expected InvalidEntityId for dw_id == 0, got {:?}",
        err_zero
    );

    // Spawn valid entity
    world
        .spawn_from_setting_idx(555, 0x0004_0001, None)
        .expect("Valid spawn");

    // Duplicate dw_id is rejected with DuplicateEntityId
    let err_dup = world.spawn_from_setting_idx(555, 0x0004_0002, None);
    assert!(
        matches!(err_dup, Err(WorldError::DuplicateEntityId(555))),
        "Expected DuplicateEntityId(555), got {:?}",
        err_dup
    );
}

#[test]
fn template_not_found_is_reported() {
    let table = make_synthetic_table();
    let mut world = WorldState::new(table);

    let err = world.spawn_from_setting_idx(1, 0x9999_0001, None);
    assert!(
        matches!(err, Err(WorldError::TemplateNotFound(0x9999))),
        "Expected TemplateNotFound(0x9999), got {:?}",
        err
    );
}

#[test]
fn live_name_hashes_match_evidence() {
    assert_eq!(
        hash_npc_template_name(&jx2_data::utf8_to_tcvn3("Cái Bang chưởng môn")),
        0x58e3_7c65
    );
    assert_eq!(
        hash_npc_template_name(&jx2_data::utf8_to_tcvn3("Cái Bang phó chưởng môn")),
        0xf399_f100
    );
    assert_eq!(
        hash_npc_template_name(&jx2_data::utf8_to_tcvn3("Chưởng dược Tây Nam")),
        0x618c_dd24
    );
}

#[test]
fn resolve_by_setting_idx_prefers_hash_over_row() {
    let mut table = make_synthetic_table();
    table.insert(NpcTemplate {
        template_id: 20,
        name: "Cái Bang chưởng môn".to_string(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 1000,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "caibang_zhangmen".to_string(),
        replace_res: String::new(),
    });
    table.insert(NpcTemplate {
        template_id: 0x58e3,
        name: "Row Decoy".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Wood,
        series_atk: FiveElementSeries::Wood,
        life_max: 100,
        walk_speed: 5,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "decoy".to_string(),
        replace_res: String::new(),
    });

    let (tpl, matched_by_hash) = table
        .resolve_by_setting_idx(0x58e3_7c65)
        .expect("hash lookup must succeed");
    assert!(matched_by_hash);
    assert_eq!(tpl.template_id, 20);
    assert_eq!(tpl.npc_res_type, "caibang_zhangmen");

    let (fallback_tpl, fallback_matched_by_hash) = table
        .resolve_by_setting_idx(0x0004_0005)
        .expect("legacy row fallback must succeed");
    assert!(!fallback_matched_by_hash);
    assert_eq!(fallback_tpl.template_id, 4);
}

#[test]
fn npc_table_parser_indexes_tcvn3_names_by_hash_first_wins() {
    let mut tsv = Vec::new();
    tsv.extend_from_slice(
        b"Name\tKind\tSeriesDef\tSeriesAtk\tLifeMax\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\r\n",
    );
    // KTabFile row 1 is skipped by NpcTableParser::parse.
    tsv.extend_from_slice(b"STR_G_MAN_STD\t1\t\t\t\t\t\t\t\t\tstd_man\r\n");

    let rows: &[(&str, u32, u16, &str)] = &[
        ("Cái Bang chưởng môn", 0x58e3_7c65, 1, "caibang_zhangmen"),
        (
            "Cái Bang phó chưởng môn",
            0xf399_f100,
            2,
            "caibang_fuzhangmen",
        ),
        ("Chưởng dược Tây Nam", 0x618c_dd24, 3, "xinan_yaodian"),
    ];
    for &(name, _, _, res_type) in rows {
        tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3(name));
        tsv.extend_from_slice(format!("\t6\t\t\t\t\t\t\t\t\t{res_type}\r\n").as_bytes());
    }
    // Duplicate name at template_id 4 must lose to template_id 1 (first-wins).
    tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Cái Bang chưởng môn"));
    tsv.extend_from_slice(b"\t6\t\t\t\t\t\t\t\t\tduplicate_caibang\r\n");

    let table = NpcTableParser::parse(&tsv).expect("TCVN3 TSV must parse");
    assert_eq!(
        table.get(4).expect("duplicate row must exist").npc_res_type,
        "duplicate_caibang"
    );

    for &(_, hash, expected_id, expected_res) in rows {
        let (tpl, matched_by_hash) = table
            .resolve_by_setting_idx(hash)
            .expect("live hash must resolve via parsed table");
        assert!(matched_by_hash);
        assert_eq!(tpl.template_id, expected_id);
        assert!(!tpl.npc_res_type.is_empty());
        assert_eq!(tpl.npc_res_type, expected_res);
    }
}

#[test]
fn template_table_parses_ai_drop_replace_names_and_propagates_to_entity() {
    // 47-column npcs.txt row verifying client stats (cols 9, 12, 15, 16, 39, 42..=46),
    // col 3 (series_atk), col 4 (life_max), and col 11 (replace_res).
    let mut cols = vec![String::new(); 47];
    cols[0] = "Name".to_string();
    cols[1] = "Kind".to_string();
    cols[2] = "SeriesDef".to_string();
    cols[3] = "SeriesAtk".to_string();
    cols[4] = "Life".to_string();
    cols[5] = "WalkSpeed".to_string();
    cols[10] = "NpcResType".to_string();
    cols[11] = "ReplaceRes".to_string();
    let header = cols.join("\t");

    let mut row1 = vec![String::new(); 47];
    row1[0] = "STR_G_MAN_STD".to_string();
    row1[1] = "5".to_string();
    row1[10] = "std_man".to_string();

    let mut row2 = vec![String::new(); 47];
    row2[0] = "ReplaceTestNpc".to_string();
    row2[1] = "3".to_string();
    row2[2] = "1".to_string();
    row2[3] = "3".to_string(); // Fire
    row2[4] = "4200".to_string();
    row2[5] = "7".to_string();
    row2[10] = String::new();
    row2[11] = "fallback_npc_res".to_string();
    row2[9] = "720".to_string();
    row2[12] = "70".to_string();
    row2[15] = "90;106".to_string();
    row2[16] = "40".to_string();
    row2[39] = "60".to_string();
    row2[42] = "21".to_string();
    row2[43] = "2".to_string();
    row2[44] = "0".to_string();
    row2[45] = String::new();
    row2[46] = r"\settings\npc\boss_setting\test.ini".to_string();

    let tsv = format!("{header}\r\n{}\r\n{}\r\n", row1.join("\t"), row2.join("\t"));
    let table = NpcTableParser::parse(tsv.as_bytes()).expect("extended npcs table");
    let stats = table
        .client_stats(1)
        .expect("template 1 client stats parsed");
    assert_eq!(stats.revive_time, 720);
    assert_eq!(stats.attack_rating, 70);
    assert_eq!(stats.phys_attack_range, (90, 106));
    assert_eq!(stats.magic_attack_range, (40, 40));
    assert_eq!(stats.level, 60);
    assert_eq!(stats.attack_interval, 21);
    assert_eq!(stats.boss_flag, 2);
    assert!(!stats.turn_when_talk);
    assert!(stats.recover_life);
    assert_eq!(stats.boss_cfg, r"\settings\npc\boss_setting\test.ini");
    assert_eq!(table.effective_res_type(1), Some("fallback_npc_res"));

    let mut world = WorldState::new(table);
    let key = world
        .spawn_from_setting_idx(88, 1 << 16, Some((100, 200)))
        .expect("spawn succeeds");
    let ent = world.get(key).unwrap();
    assert_eq!(ent.npc_res_type, "fallback_npc_res");

    // Verify npc_replace_name_old (GBK) -> npc_replace_name_new (TCVN3) & StringTable parsing.
    let old_tsv = b"name\ttemp\r\nBossOld\tOldTemp\r\n";
    let mut new_tsv = Vec::new();
    new_tsv.extend_from_slice(b"name\ttemp\r\n");
    new_tsv.extend_from_slice(&jx2_data::utf8_to_tcvn3("Tên mới"));
    new_tsv.extend_from_slice(b"\tNewTemp\r\n");
    let rep_map = NpcTemplateTable::parse_replace_name_pair(old_tsv, &new_tsv);
    assert_eq!(
        rep_map.get("BossOld"),
        Some(&("Tên mới".to_string(), "NewTemp".to_string()))
    );

    let str_tbl = NpcTemplateTable::parse_string_table(
        b"\xef\xbb\xbfenum_core\tstring\r\nSTR_G_MAN_STD\tStandard Man\r\nLOC_BOSS_TITLE\tBoss Title\r\n",
    );
    assert!(!str_tbl.contains_key("enum_core"));
    assert_eq!(
        str_tbl.get("STR_G_MAN_STD").map(String::as_str),
        Some("Standard Man")
    );
    assert_eq!(
        str_tbl.get("LOC_BOSS_TITLE").map(String::as_str),
        Some("Boss Title")
    );

    let mut named_table = NpcTableParser::parse(tsv.as_bytes()).expect("named npcs table");
    named_table.set_replace_names(NpcTemplateTable::parse_replace_name_pair(
        b"name\ttemp\r\nReplaceTestNpc\tOld\r\n",
        b"name\ttemp\r\nLOC_REPLACED_BOSS\tNew\r\n",
    ));
    named_table.set_string_table(NpcTemplateTable::parse_string_table(
        b"enum_core\tstring\r\nLOC_REPLACED_BOSS\tLocalized Boss\r\n",
    ));
    let mut named_world = WorldState::new(named_table);
    let named_key = named_world
        .spawn_from_setting_idx(99, 1 << 16, Some((100, 200)))
        .expect("spawn succeeds");
    assert_eq!(named_world.get(named_key).unwrap().name, "Localized Boss");
}

#[test]
fn real_npcs_txt_parses_client_columns_and_wires_hash_spawn_level() {
    let Some(client_dir) = get_client_dir() else {
        eprintln!("Skipping real assets test: client directory not found");
        return;
    };
    let data_dir = client_dir.join("data");
    assert!(data_dir.join("settings_c.pak").exists());

    let vfs = load_real_vfs(&client_dir);
    let raw_npcs = jx2_data::load_tab_bytes_from_vfs(&vfs, r"\settings\npcs.txt")
        .expect("settings_c.pak npcs.txt");
    let table = NpcTableParser::parse(&raw_npcs).expect("parse settings_c.pak npcs.txt");

    let t4 = table.client_stats(4).expect("template 4 client stats");
    assert_eq!(t4.revive_time, 720);
    assert_eq!(t4.attack_rating, 70);
    assert_eq!(t4.level, 1);
    assert_eq!(t4.attack_interval, 36);
    assert_eq!(t4.boss_flag, 0);
    assert!(t4.turn_when_talk);
    assert!(t4.recover_life);
    assert!(t4.boss_cfg.is_empty());

    let t71 = table.client_stats(71).expect("template 71 client stats");
    assert_eq!(t71.level, 60);
    assert_eq!(t71.attack_interval, 21);
    assert_eq!(t71.boss_flag, 2);
    assert_eq!(t71.boss_cfg, r"\settings\npc\boss_setting\武松.ini");

    let t1404 = table
        .client_stats(1404)
        .expect("template 1404 client stats");
    assert_eq!(t1404.level, 95);
    assert_eq!(t1404.attack_interval, 27);
    assert_eq!(t1404.boss_flag, 1);
    assert!(!t1404.turn_when_talk);
    assert!(t1404.recover_life);
    assert_eq!(
        t1404.boss_cfg,
        r"\settings\npc\boss_setting\lanhua_viet.ini"
    );

    let hash = hash_npc_template_name(&jx2_data::utf8_to_tcvn3("Võ Tòng"));
    let mut world = WorldState::new(table);
    let key = world
        .spawn_from_setting_idx(7100, hash, Some((100, 200)))
        .expect("hash spawn");
    assert_eq!(world.get(key).unwrap().level, 60);
    assert_eq!(world.npc_client_stats(key).unwrap().boss_flag, 2);
}

#[test]
fn real_update_c_pak_npcs_txt_decrypts_via_from_vfs() {
    let dir = Path::new(r"D:\Games\Volam\Client-2021-Offline\data");
    if !dir.join("update_c.pak").exists() || !dir.join("settings_c.pak").exists() {
        return;
    }
    let mut vfs = VirtualFileSystem::new(dir, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "shiina.pak",
    ] {
        let p = dir.join(pak_name);
        if p.exists() {
            if let Ok(arc) = PakArchive::open(&p) {
                vfs.add_package(arc);
            }
        }
    }
    let table = NpcTemplateTable::from_vfs(&vfs).expect("encrypted update_c.pak npcs.txt decrypts");
    assert!(!table.is_empty());
    assert!(table.replace_name_count() > 0);
}
