use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{S2cNpcMedSync, S2cSyncWorld};
use jx2_protocol::ProtocolDispatcher;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcKind, SkillCombatRow, SkillDef, SkillTable, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_combat_skill_catalog_{prefix}_{}_{}",
            std::process::id(),
            seq
        ));
        if root.exists() {
            let _ = fs::remove_dir_all(&root);
        }
        fs::create_dir_all(&root).expect("create temp VFS root");
        Self { root }
    }

    fn write_file(&self, rel: &str, bytes: &[u8]) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp VFS file");
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_minimal_world_simulation_files(dir: &TempVfsDir, skills_tsv: &[u8]) {
    dir.write_file("settings/npcs.txt", b"Name\tKind\n");
    dir.write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    dir.write_file(
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        dir.write_file(npcres_file, b"ID\n");
    }
    dir.write_file("settings/skill/skills.txt", skills_tsv);
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

#[test]
fn world_loads_skill_catalog_and_uses_it_for_npc_med_sync() {
    // (a) Synthetic skills.txt with duplicate ID (last wins), invalid type (51),
    // blank MaxExpandLevel (defaults to MaxLevel), DefaultAttrib1, and raw GBK LvlSetScript bytes.
    let gbk_script_path: &[u8] =
        b"\\script\\skill\\\xc6\xd5\xcd\xa8\xb9\xa5\xbb\xf7\\\xc6\xd5\xcd\xa8\xb9\xa5\xbb\xf7.lua";
    let mut skills_tsv = Vec::new();
    skills_tsv.extend_from_slice(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n",
    );
    skills_tsv.extend_from_slice(b"1\tBasicAttack\t-1\t2\t\t96\t17\t74\t2\t1\t1\t");
    skills_tsv.extend_from_slice(gbk_script_path);
    skills_tsv.extend_from_slice(b"\tskill_interrupt_rate\t10\n");
    skills_tsv.extend_from_slice(
        b"24\tDupFirst\t1\t3\t4\t100\t10\t12\t1\t1\t1\t\\script\\skill\\first.lua\tskill_cast_interval\t20\n",
    );
    skills_tsv.extend_from_slice(
        b"24\tDupSecond\t1\t5\t7\t300\t18\t49\t3\t2\t4\t\\script\\skill\\second.lua\tskill_cast_interval\t54\n",
    );
    skills_tsv.extend_from_slice(b"102\tInvalidType51\t51\t5\t5\t100\t10\t0\t0\t0\t0\t\t\t\n");

    let parsed = SkillTable::parse_raw_bytes(&skills_tsv);
    assert_eq!(parsed.len(), 2);
    assert!(parsed.get(102).is_none(), "Type=51 must be rejected");
    assert_eq!(
        parsed.get(1).copied(),
        Some(SkillDef {
            id: 1,
            skill_type: -1,
            style1: 0,
            route: 0,
            max_level: 2,
            max_expand_level: 2,
        })
    );
    assert_eq!(
        parsed.combat_row(1),
        Some(&SkillCombatRow {
            use_range: 96,
            burst_time: 17,
            missile_id: 74,
            missile_wait_time: 2,
            missile_num: 1,
            missiles_form: 1,
            lvl_set_script_raw: gbk_script_path.to_vec(),
            default_attribs: vec![("skill_interrupt_rate".to_string(), 10)],
            ..SkillCombatRow::default()
        })
    );
    assert_eq!(
        parsed.get(24).copied(),
        Some(SkillDef {
            id: 24,
            skill_type: 1,
            style1: 0,
            route: 0,
            max_level: 5,
            max_expand_level: 7,
        })
    );
    assert_eq!(
        parsed.combat_row(24),
        Some(&SkillCombatRow {
            use_range: 300,
            burst_time: 18,
            missile_id: 49,
            missile_wait_time: 3,
            missile_num: 2,
            missiles_form: 4,
            lvl_set_script_raw: b"\\script\\skill\\second.lua".to_vec(),
            default_attribs: vec![("skill_cast_interval".to_string(), 54)],
            ..SkillCombatRow::default()
        })
    );

    // (b) WorldSimulation::new + WorldSyncHandler::on_npc_med_sync (0x7e)
    let temp_dir = TempVfsDir::new("med_sync");
    write_minimal_world_simulation_files(&temp_dir, &skills_tsv);
    let vfs = Arc::new(VirtualFileSystem::new(
        &temp_dir.root,
        FindFileMode::DiskFirst,
    ));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");
    assert_eq!(sim.world.skills.len(), 2);

    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        })))
    );

    // Reject level == 0
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 8001,
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            related_id: 0,
            word_param: 1,
            byte_param1: 0,
            byte_param2: 0,
        })))
    );
    assert!(sim.world.get_by_dw_id(8001).is_none());

    // Reject level > MaxExpandLevel (skill 1 has MaxExpandLevel == 2)
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 8002,
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            related_id: 0,
            word_param: 1,
            byte_param1: 3,
            byte_param2: 0,
        })))
    );
    assert!(sim.world.get_by_dw_id(8002).is_none());

    // Accept valid (id=1, level=2) and (id=24, level=7)
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 8003,
            mps_x: 64,
            mps_y: 64,
            life_percent: 90,
            dir: 1,
            related_id: 0,
            word_param: 1,
            byte_param1: 2,
            byte_param2: 0,
        })))
    );
    let key_8003 = sim
        .world
        .get_by_dw_id(8003)
        .expect("valid (1, 2) must spawn kind-14 entity");
    assert_eq!(
        sim.world.get(key_8003).expect("entity 8003").kind,
        NpcKind::Kind14
    );

    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 8004,
            mps_x: 96,
            mps_y: 96,
            life_percent: 80,
            dir: 2,
            related_id: 0,
            word_param: 24,
            byte_param1: 7,
            byte_param2: 0,
        })))
    );
    assert!(sim.world.get_by_dw_id(8004).is_some());

    // (c) When Client-2021-Offline-Original/data/settings.pak exists on disk,
    // mounting settings_c.pak + settings.pak yields all 2,418 accepted IDs
    // (including Type == -1 rows such as ID 1 under signed remainder -2 < Type % 100 < 51).
    let client_dir = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Client-2021-Offline-Original")
        });
    let settings_pak_path = client_dir.join("data/settings.pak");
    if settings_pak_path.exists() {
        let mut real_vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
        for pak_name in ["settings_c.pak", "settings.pak"] {
            let p = client_dir.join("data").join(pak_name);
            let archive = PakArchive::open(&p)
                .unwrap_or_else(|e| panic!("failed to open {}: {e}", p.display()));
            real_vfs.add_package(archive);
        }
        let real_table =
            SkillTable::from_vfs(&real_vfs).expect("SkillTable::from_vfs on settings.pak");
        assert_eq!(real_table.len(), 2_418);

        let row1 = real_table
            .combat_row(1)
            .expect("skill ID 1 must exist in real settings.pak");
        assert_eq!(row1.use_range, 96);
        assert_eq!(row1.burst_time, 17);
        assert_eq!(row1.missile_id, 74);
        assert!(
            row1.default_attribs
                .iter()
                .any(|(k, v)| k == "skill_interrupt_rate" && *v == 10),
            "expected skill_interrupt_rate == 10 in {:?}",
            row1.default_attribs
        );
        assert_eq!(jx2_vfs::hash_bytes(&row1.lvl_set_script_raw), 0x06e2458a);
        assert_eq!(row1.weapon_limit, 32768);
        assert_eq!(row1.horse_limit, 1);
        assert!(!row1.cast_in_city);
        assert!(row1.cast_in_left_key);
        assert!(!real_table.cast_in_city(1));
        assert_eq!(real_table.default_normal_skill_for_weapon(None), 1);

        let row2 = real_table
            .combat_row(2)
            .expect("skill ID 2 must exist in real settings.pak");
        assert_eq!(row2.weapon_limit, 1);
        assert_eq!(row2.horse_limit, 1);
        assert!(!row2.cast_in_city);
        assert!(row2.cast_in_left_key);
        assert_eq!(real_table.default_normal_skill_for_weapon(Some(0)), 2);

        let row107 = real_table
            .combat_row(107)
            .expect("skill ID 107 must exist in real settings.pak");
        assert!(real_table.is_left_selectable(107));
        assert!(real_table.is_right_selectable(107));
        assert_eq!(row107.horse_limit, 1);
        assert_eq!(row107.weapon_limit, 1);
        assert!(!row107.cast_in_city);
        assert!(!real_table.cast_in_city(107));

        assert!(real_table.cast_in_city(105));
        assert!(!real_table.is_left_selectable(105));
        assert!(real_table.is_right_selectable(105));

        assert!(!real_table.is_left_selectable(113));
        assert!(real_table.is_right_selectable(113));

        assert!(!real_table.is_left_selectable(103));
        assert!(!real_table.is_right_selectable(103));
    }
}
