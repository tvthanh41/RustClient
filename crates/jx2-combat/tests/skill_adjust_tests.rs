use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_combat::{SkillAdjustAttriType, SkillAdjustTable, SkillTable, DAMAGE_ATTRIB_NAMES};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("jx2_combat_{prefix}_{}_{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn write_file(&self, rel_path: &str, contents: &[u8]) {
        let full = self.0.join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(full, contents).expect("write temp file");
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn parses_all_three_attri_types_multi_skill_ids_and_skips_unknown_damage_attrib() {
    assert_eq!(DAMAGE_ATTRIB_NAMES.len(), 38);
    assert_eq!(
        SkillAdjustTable::lookup_damage_attrib_index("damage_life"),
        Some(10)
    );
    assert_eq!(
        SkillAdjustTable::lookup_damage_attrib_index("damage_bogus"),
        None
    );

    let tsv = b"ID\tSkillID\tAttriType\tAttriContent\tAdjustValue\tAdjustPercent\tNeedSync\n\
        20\t101;102;103\t0\tmagic_attack\t15\t10\t1\n\
        10\t101;104\t1\tskill_cast_interval\t-5\t0\t0\n\
        15\t102;0;105;106\t2\tdamage_life\t\t25\t1\n\
        16\t101\t2\tdamage_bogus\t99\t99\t1\n\
        17\t101\t3\tsome_invalid_type\t1\t1\t0\n\
        0\t101\t0\tzero_id\t1\t1\t0\n\
        \t101\t0\tmissing_id\t1\t1\t0\n\
        10\t101\t0\tdup_id_ignored\t999\t999\t0\n";

    let table = SkillAdjustTable::parse_raw_bytes(tsv);
    assert_eq!(table.len(), 3);
    assert!(!table.is_empty());

    let e20 = table.get(20).expect("id 20");
    assert_eq!(e20.skill_ids, vec![101, 102, 103]);
    assert_eq!(e20.attri_type, SkillAdjustAttriType::MagicAttrib);
    assert_eq!(e20.attri_content, "magic_attack");
    assert_eq!(e20.adjust_value, 15);
    assert_eq!(e20.adjust_percent, 10);
    assert_eq!(e20.apply_to_value(100), 125);

    let e10 = table.get(10).expect("id 10 (first wins)");
    assert_eq!(e10.attri_type, SkillAdjustAttriType::SkillAttrib);
    assert_eq!(e10.attri_content, "skill_cast_interval");
    assert_eq!(e10.adjust_value, -5);
    assert_eq!(e10.adjust_percent, 0);
    assert_eq!(e10.apply_to_value(40), 35);

    let e15 = table.get(15).expect("id 15");
    assert_eq!(e15.attri_type, SkillAdjustAttriType::DamageAttrib(10));
    assert_eq!(e15.skill_ids, vec![102, 105, 106]);
    assert_eq!(e15.adjust_value, 0);
    assert_eq!(e15.adjust_percent, 25);
    assert_eq!(e15.apply_to_value(200), 250);

    assert!(table.get(16).is_none());
    assert!(table.get(17).is_none());
    assert!(table.get(0).is_none());

    let for_101: Vec<u32> = table.entries_for_skill(101).iter().map(|e| e.id).collect();
    assert_eq!(for_101, vec![10, 20]);

    let for_102: Vec<u32> = table.entries_for_skill(102).iter().map(|e| e.id).collect();
    assert_eq!(for_102, vec![15, 20]);

    assert!(table.entries_for_skill(999).is_empty());
}

#[test]
fn skill_table_from_vfs_loads_optional_skill_adjust_table() {
    let skills_tsv = b"ID\tName\tType\tMaxLevel\n\
        101\tTestSkill\t1\t10\n";
    let adjust_tsv = b"ID\tSkillID\tAttriType\tAttriContent\tAdjustValue\tAdjustPercent\n\
        7\t101\t2\tdamage_life\t12\t5\n";

    let dir_absent = TempDirGuard::new("skill_adjust_absent");
    dir_absent.write_file("settings/skill/skills.txt", skills_tsv);
    let vfs_absent = VirtualFileSystem::new(&dir_absent.0, FindFileMode::DiskFirst);
    let table_absent = SkillTable::from_vfs(&vfs_absent).expect("load without skill_adjust.txt");
    assert!(table_absent.skill_adjusts().is_empty());
    assert_eq!(table_absent.skill_adjusts().len(), 0);

    let dir_present = TempDirGuard::new("skill_adjust_present");
    dir_present.write_file("settings/skill/skills.txt", skills_tsv);
    dir_present.write_file("settings/skill/skill_adjust.txt", adjust_tsv);
    let vfs_present = VirtualFileSystem::new(&dir_present.0, FindFileMode::DiskFirst);
    let table_present = SkillTable::from_vfs(&vfs_present).expect("load with skill_adjust.txt");
    assert_eq!(table_present.skill_adjusts().len(), 1);
    let entry = table_present
        .skill_adjusts()
        .get(7)
        .expect("skill_adjust entry 7");
    assert_eq!(entry.attri_type, SkillAdjustAttriType::DamageAttrib(10));
    assert_eq!(entry.skill_ids, vec![101]);
    assert_eq!(entry.adjust_value, 12);
    assert_eq!(entry.adjust_percent, 5);
}
