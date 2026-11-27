use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::CombatError;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
use jx2_world::{WorldError, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_combat_skill_params_{prefix}_{}_{}",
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

fn write_minimal_world_simulation_files(dir: &TempVfsDir) {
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
}

fn build_synthetic_pak(entries: &[(u32, &[u8])]) -> PakArchive {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut payload = Vec::new();
    let mut index_records = Vec::with_capacity(sorted.len());

    for (hash, bytes) in sorted {
        let offset = data_offset + payload.len() as u32;
        let size = bytes.len() as u32;
        payload.extend_from_slice(bytes);
        index_records.push((hash, offset, size, size));
    }

    let index_offset = data_offset + payload.len() as u32;
    let count = index_records.len() as u32;

    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(&payload);

    for (hash, offset, u_size, c_size) in index_records {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&u_size.to_le_bytes());
        buf.extend_from_slice(&c_size.to_le_bytes());
    }

    PakArchive::from_bytes(buf).expect("build synthetic PAK archive")
}

const SKILL_26_SCRIPT: &[u8] = br#"--Skill 26: Golden Bell
Include("\\script\\skill\\skillfunctions.lua")

SKILL = {
	SKILL_LEVEL_BASE_ATTRIB =
	{
	{"skill_sub_skill1_probability",{{1,0},{4,0},{5,8},{9,12},{10,15}}},
	{"skill_sub_skill1_factor",{{1,0},{4,0},{5,10},{9,18},{10,20}}},
	{"skill_effect_persist_time",{{1,180},{10,180}}},
	{"skill_display_persist_time",{{1,180},{10,180}}},
	},
	SKILL_LEVEL_COST_ATTRIB =
	{
	{"cost_mana_point",{{1,5},{10,8}}}
	},
	SKILL_LEVEL_MISSLE_ATTRIB =
	{
	},
	SKILL_MAGIC_DAMAGE_ATTRIB =
	{
	},
	SKILL_MAGIC_STATE_ATTRIB =
	{
	{magic="state_o_defence_point_add",
	damage_factor_b={{1,25},{10,70}},
	},
	},
	SKILL_MAGIC_IMME_ATTRIB =
	{
	},
}
"#;

#[test]
fn world_catalog_resolves_level_six_and_rejects_missing_script() {
    let temp_dir = TempVfsDir::new("resolve_level_six");
    write_minimal_world_simulation_files(&temp_dir);

    // Raw GBK path for `\script\skill\金钟罩\金钟罩.lua` (invalid UTF-8, must hash via raw bytes).
    let gbk_skill_26_path: &[u8] =
        b"\\script\\skill\\\xbd\xf0\xd6\xd3\xd5\xd6\\\xbd\xf0\xd6\xd3\xd5\xd6.lua";

    let mut skills_tsv = Vec::new();
    skills_tsv.extend_from_slice(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n",
    );
    skills_tsv.extend_from_slice(b"26\tGoldenBell\t2\t10\t\t");
    skills_tsv.extend_from_slice(gbk_skill_26_path);
    skills_tsv.extend_from_slice(b"\tskill_interrupt_rate\t10\n");
    skills_tsv.extend_from_slice(
        b"27\tMissingScriptSkill\t1\t7\t7\t\\script\\skill\\does_not_exist.lua\t\t\n",
    );

    let skills_txt_hash = jx2_vfs::hash_bytes(b"\\settings\\skill\\skills.txt");
    let skill_26_hash = jx2_vfs::hash_bytes(gbk_skill_26_path);
    let pak = build_synthetic_pak(&[
        (skills_txt_hash, &skills_tsv),
        (skill_26_hash, SKILL_26_SCRIPT),
    ]);

    let mut vfs = VirtualFileSystem::new(&temp_dir.root, FindFileMode::PakFirst);
    vfs.add_package(pak);

    let sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    for (level, expected_mana) in [(1, 5), (6, 6), (10, 8)] {
        let resolved = sim
            .resolve_skill_level(26, level)
            .expect("VFS is attached to WorldSimulation")
            .unwrap_or_else(|e| panic!("skill 26 level {level} must resolve: {e}"));
        assert_eq!(resolved.cost_mana(), expected_mana);
    }

    let err_lvl_zero = sim.resolve_skill_level(26, 0).unwrap().unwrap_err();
    assert!(
        matches!(
            err_lvl_zero,
            WorldError::Combat(CombatError::InvalidSkillLevel {
                skill_id: 26,
                level: 0
            })
        ),
        "expected InvalidSkillLevel for level 0, got: {err_lvl_zero}"
    );

    let err_lvl_over = sim.resolve_skill_level(26, 11).unwrap().unwrap_err();
    assert!(
        matches!(
            err_lvl_over,
            WorldError::Combat(CombatError::InvalidSkillLevel {
                skill_id: 26,
                level: 11
            })
        ),
        "expected InvalidSkillLevel for level > MaxExpandLevel, got: {err_lvl_over}"
    );

    let err_unknown = sim.resolve_skill_level(999, 1).unwrap().unwrap_err();
    assert!(
        matches!(
            err_unknown,
            WorldError::Combat(CombatError::InvalidSkillLevel {
                skill_id: 999,
                level: 1
            })
        ),
        "expected InvalidSkillLevel for unknown skill_id, got: {err_unknown}"
    );

    let err_missing_script = sim.resolve_skill_level(27, 1).unwrap().unwrap_err();
    assert!(
        matches!(
            err_missing_script,
            WorldError::Combat(CombatError::UnsupportedSkillScript { skill_id: 27, .. })
        ),
        "expected UnsupportedSkillScript for skill 27, got: {err_missing_script}"
    );
}

fn minimal_mana_script(mana: i32) -> Vec<u8> {
    format!(
        "SKILL = {{\n\
         \tSKILL_LEVEL_BASE_ATTRIB = {{}},\n\
         \tSKILL_LEVEL_COST_ATTRIB = {{\n\
         \t\t{{\"cost_mana_point\",{{{{1,{mana}}},{{10,{mana}}}}}}}\n\
         \t}},\n\
         \tSKILL_LEVEL_MISSLE_ATTRIB = {{}},\n\
         \tSKILL_MAGIC_DAMAGE_ATTRIB = {{}},\n\
         \tSKILL_MAGIC_STATE_ATTRIB = {{}},\n\
         \tSKILL_MAGIC_IMME_ATTRIB = {{}},\n\
         }}\n"
    )
    .into_bytes()
}

fn build_mode_precedence_simulation(mode: FindFileMode) -> (TempVfsDir, WorldSimulation) {
    let temp_dir = TempVfsDir::new(match mode {
        FindFileMode::DiskFirst => "disk_first",
        FindFileMode::PakFirst => "pak_first",
    });
    write_minimal_world_simulation_files(&temp_dir);

    // Short-CJK GBK path `\script\skill\唐门\心眼.lua`: all non-ASCII bytes are in 0xC3..=0xDB,
    // which auto-detection misclassifies as TCVN3 unless decoded explicitly as GBK.
    let gbk_tangmen_path: &[u8] = b"\\script\\skill\\\xcc\xc6\xc3\xc5\\\xd0\xc4\xd1\xdb.lua";
    let gbk_pak_only_path: &[u8] =
        b"\\script\\skill\\\xbd\xf0\xd6\xd3\xd5\xd6\\\xbd\xf0\xd6\xd3\xd5\xd6.lua";
    let gbk_disk_only_path: &[u8] = b"\\script\\skill\\\xcc\xc6\xc3\xc5\\disk_only.lua";

    let pak_override_script = minimal_mana_script(10);
    let pak_only_script = minimal_mana_script(15);
    let disk_override_script = minimal_mana_script(42);
    let disk_only_script = minimal_mana_script(77);

    temp_dir.write_file("script/skill/唐门/心眼.lua", &disk_override_script);
    temp_dir.write_file("script/skill/唐门/disk_only.lua", &disk_only_script);

    let mut skills_tsv = Vec::new();
    skills_tsv.extend_from_slice(
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n",
    );
    skills_tsv.extend_from_slice(b"40\tTangmenBoth\t2\t10\t10\t");
    skills_tsv.extend_from_slice(gbk_tangmen_path);
    skills_tsv.extend_from_slice(b"\t\t\n");
    skills_tsv.extend_from_slice(b"41\tPakOnlySkill\t2\t10\t10\t");
    skills_tsv.extend_from_slice(gbk_pak_only_path);
    skills_tsv.extend_from_slice(b"\t\t\n");
    skills_tsv.extend_from_slice(b"42\tDiskOnlySkill\t2\t10\t10\t");
    skills_tsv.extend_from_slice(gbk_disk_only_path);
    skills_tsv.extend_from_slice(b"\t\t\n");

    let skills_txt_hash = jx2_vfs::hash_bytes(b"\\settings\\skill\\skills.txt");
    let pak = build_synthetic_pak(&[
        (skills_txt_hash, &skills_tsv),
        (jx2_vfs::hash_bytes(gbk_tangmen_path), &pak_override_script),
        (jx2_vfs::hash_bytes(gbk_pak_only_path), &pak_only_script),
    ]);

    let mut vfs = VirtualFileSystem::new(&temp_dir.root, mode);
    vfs.add_package(pak);

    let sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    (temp_dir, sim)
}

#[test]
fn disk_first_prefers_short_cjk_gbk_disk_override_and_falls_back_to_pak() {
    let (_temp_dir, sim) = build_mode_precedence_simulation(FindFileMode::DiskFirst);

    let both = sim
        .resolve_skill_level(40, 1)
        .expect("VFS is attached")
        .expect("DiskFirst must resolve loose disk override via GBK path");
    assert_eq!(both.cost_mana(), 42);

    let pak_only = sim
        .resolve_skill_level(41, 1)
        .expect("VFS is attached")
        .expect("DiskFirst must fall back to PAK via raw GBK hash_bytes");
    assert_eq!(pak_only.cost_mana(), 15);
}

#[test]
fn pak_first_prefers_pak_and_falls_back_to_short_cjk_gbk_disk_file() {
    let (_temp_dir, sim) = build_mode_precedence_simulation(FindFileMode::PakFirst);

    let both = sim
        .resolve_skill_level(40, 1)
        .expect("VFS is attached")
        .expect("PakFirst must resolve PAK entry via raw GBK hash_bytes");
    assert_eq!(both.cost_mana(), 10);

    let disk_only = sim
        .resolve_skill_level(42, 1)
        .expect("VFS is attached")
        .expect("PakFirst must fall back to loose disk file via GBK path");
    assert_eq!(disk_only.cost_mana(), 77);
}

#[test]
fn empty_lvl_set_script_resolves_static_tsv_defaults() {
    let temp_dir = TempVfsDir::new("empty_lvl_set_script");
    write_minimal_world_simulation_files(&temp_dir);

    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\t\
        DefaultAttrib1\tDefaultValue1\tDefaultAttrib2\tDefaultValue2\tDefaultAttrib3\tDefaultValue3\n\
        28\tStaticDefaultsOnly\t1\t5\t5\t\t\
        skill_interrupt_rate\t25\tcost_mana_point\t12\tmissle_speed\t30\n";

    let skills_txt_hash = jx2_vfs::hash_bytes(b"\\settings\\skill\\skills.txt");
    let pak = build_synthetic_pak(&[(skills_txt_hash, skills_tsv)]);

    let mut vfs = VirtualFileSystem::new(&temp_dir.root, FindFileMode::PakFirst);
    vfs.add_package(pak);

    let sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    let resolved = sim
        .resolve_skill_level(28, 3)
        .expect("VFS is attached")
        .expect("empty LvlSetScript must resolve static TSV defaults");
    assert_eq!(resolved.skill_id, 28);
    assert_eq!(resolved.level, 3);
    assert_eq!(resolved.attr_value("skill_interrupt_rate"), Some(25));
    assert_eq!(resolved.cost_mana(), 12);
    assert_eq!(resolved.attr_value("missle_speed"), Some(30));
    assert!(resolved.magic_damage.is_empty());
    assert!(resolved.magic_state.is_empty());
    assert!(resolved.magic_imme.is_empty());
}

#[test]
fn read_script_bytes_returns_vfs_error_on_miss() {
    let temp_dir = TempVfsDir::new("read_script_bytes_miss");
    let vfs = VirtualFileSystem::new(&temp_dir.root, FindFileMode::PakFirst);
    let err = jx2_combat::data::skill_def::read_script_bytes(&vfs, b"\\script\\skill\\missing.lua")
        .unwrap_err();
    assert!(
        matches!(err, CombatError::Vfs(_)),
        "expected CombatError::Vfs on missing script, got: {err}"
    );
}
