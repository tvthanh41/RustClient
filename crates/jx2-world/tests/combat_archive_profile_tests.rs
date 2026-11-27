use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::{CombatError, SkillTable};
use jx2_data::aes_tab::encode_hex_aes256_cbc;
use jx2_data::{default_client_tab_aes_key, load_tab_bytes_from_vfs, DataError};
use jx2_vfs::{
    hash_virtual_path, FindFileMode, PakArchive, VfsConfig, VirtualFileSystem, MAGIC_PACK,
    PAK_HEADER_SIZE,
};
use jx2_world::{WorldError, WorldSimulation, WorldState};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_combat_archive_profile_{prefix}_{}_{}",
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

fn write_minimal_world_simulation_disk_files(dir: &TempVfsDir) {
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

fn build_synthetic_pak(entries: &[(&str, &[u8])]) -> PakArchive {
    let mut hashed: Vec<(u32, &[u8])> = entries
        .iter()
        .map(|(path, bytes)| (hash_virtual_path(path), *bytes))
        .collect();
    hashed.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut payload = Vec::new();
    let mut index_records = Vec::with_capacity(hashed.len());

    for (hash, bytes) in hashed {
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

fn build_stacked_vfs(root: &Path, upper: PakArchive, lower: PakArchive) -> Arc<VirtualFileSystem> {
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    vfs.add_package(upper);
    vfs.add_package(lower);
    Arc::new(vfs)
}

fn resolve_client_dir() -> PathBuf {
    std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Client-2021-Offline-Original")
        })
}

#[test]
fn original_archive_profile_loads_the_selected_skill_payload() {
    // 1. Synthetic update_c.pak-shaped VFS: xx_config.ini Switch=1 + AES-256-CBC hex payloads
    // stacked above a lower plaintext layer; corrupt ciphertext fails without fallback.
    let temp_dir = TempVfsDir::new("synthetic_update_c");
    write_minimal_world_simulation_disk_files(&temp_dir);

    let lower_xx_config = b"[Main]\r\nSwitch=0\r\n";
    let lower_skills = concat!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\n",
        "26\tLowerTrap\t2\t10\t\t999\t9\t77\n",
    );
    let lower_missles = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "11\tLowerMissile\t0\t10\t0\t10\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    );
    let lower_missle_res = "ID\tFlySFX\n11\tlower.3e\n";
    let lower_titles = "SkillID\tSkillLevel\tTitle\n26\t1\tLowerTitle\n";

    let build_lower_pak = || {
        build_synthetic_pak(&[
            (r"\settings\xx_config.ini", lower_xx_config),
            (r"\settings\skill\skills.txt", lower_skills.as_bytes()),
            (r"\settings\skill\missles.txt", lower_missles.as_bytes()),
            (
                r"\settings\skill\missle_res.txt",
                lower_missle_res.as_bytes(),
            ),
            (
                r"\settings\skill\skill_state_titles.txt",
                lower_titles.as_bytes(),
            ),
        ])
    };

    let upper_xx_config = concat!(
        "[Main]\r\nSwitch=1\r\n",
        "[FilePath_X]\r\n",
        "X_1=\\settings\\skill\\skills.txt\r\n",
        "X_2=\\settings\\skill\\missles.txt\r\n",
        "X_3=\\settings\\skill\\skill_state_titles.txt\r\n",
        "Count=3\r\n",
    );
    let key = default_client_tab_aes_key();
    let enc_skills = encode_hex_aes256_cbc(
        concat!(
            "ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\n",
            "26\tGoldenBell\t2\t10\t\t1800\t37\t0\n",
        )
        .as_bytes(),
        &key,
    );
    let enc_missles = encode_hex_aes256_cbc(
        concat!(
            "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
            "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
            "AutoExplode\tMoveKind\tDamageNumLimit\n",
            "11\tUpperMissile\t0\t15\t0\t50\t0\t0\t1\t1\t1\t1\t0\t0\t0\t1\t-1\n",
        )
        .as_bytes(),
        &key,
    );
    let enc_titles =
        encode_hex_aes256_cbc(b"SkillID\tSkillLevel\tTitle\n26\t1\tUpperTitle\n", &key);

    let upper_pak = build_synthetic_pak(&[
        (r"\settings\xx_config.ini", upper_xx_config.as_bytes()),
        (r"\settings\skill\skills.txt", &enc_skills),
        (r"\settings\skill\missles.txt", &enc_missles),
        (r"\settings\skill\skill_state_titles.txt", &enc_titles),
    ]);

    let sim = WorldSimulation::new(build_stacked_vfs(
        &temp_dir.root,
        upper_pak,
        build_lower_pak(),
    ))
    .expect("WorldSimulation::new must decrypt upper update_c-shaped PAK");
    assert_eq!(sim.world.skills.len(), 1);
    let row26 = sim
        .world
        .skills
        .combat_row(26)
        .expect("encrypted skill 26 must load");
    assert_eq!(row26.use_range, 1800);
    assert_eq!(row26.burst_time, 37);
    assert_eq!(row26.missile_id, 0);
    assert_eq!(
        sim.world
            .missile_table
            .get_def(11)
            .expect("encrypted missile 11")
            .speed,
        50
    );
    assert_eq!(sim.world.status_titles.get(26, 1), Some("UpperTitle"));

    // Corrupt ciphertext in upper PAK must fail with DecryptionFailed and NOT fall back to lower plaintext.
    let mut bad_hex = enc_skills.clone();
    let last_idx = bad_hex.len() - 1;
    bad_hex[last_idx] = if bad_hex[last_idx] == b'0' {
        b'1'
    } else {
        b'0'
    };

    for (label, upper_corrupt) in [
        (
            "skills.txt",
            build_synthetic_pak(&[
                (r"\settings\xx_config.ini", upper_xx_config.as_bytes()),
                (r"\settings\skill\skills.txt", &bad_hex),
                (r"\settings\skill\missles.txt", &enc_missles),
                (r"\settings\skill\skill_state_titles.txt", &enc_titles),
            ]),
        ),
        (
            "missles.txt",
            build_synthetic_pak(&[
                (r"\settings\xx_config.ini", upper_xx_config.as_bytes()),
                (r"\settings\skill\skills.txt", &enc_skills),
                (r"\settings\skill\missles.txt", b"CORRUPT_NOT_HEX"),
                (r"\settings\skill\skill_state_titles.txt", &enc_titles),
            ]),
        ),
        (
            "skill_state_titles.txt",
            build_synthetic_pak(&[
                (r"\settings\xx_config.ini", upper_xx_config.as_bytes()),
                (r"\settings\skill\skills.txt", &enc_skills),
                (r"\settings\skill\missles.txt", &enc_missles),
                (
                    r"\settings\skill\skill_state_titles.txt",
                    b"CORRUPT_NOT_HEX",
                ),
            ]),
        ),
    ] {
        let err = match WorldSimulation::new(build_stacked_vfs(
            &temp_dir.root,
            upper_corrupt,
            build_lower_pak(),
        )) {
            Ok(_) => panic!("corrupt {label} must fail without falling back to lower plaintext"),
            Err(err) => err,
        };
        assert!(
            matches!(
                err,
                WorldError::Combat(CombatError::Data(DataError::DecryptionFailed(_)))
            ),
            "expected DecryptionFailed for corrupt {label}, got {err:?}"
        );
    }

    // 2. Explicit plaintext settings.pak fixture still loads 2,418 accepted IDs when present on disk.
    let client_dir = resolve_client_dir();
    let settings_pak = client_dir.join("data/settings.pak");
    if settings_pak.is_file() {
        let mut settings_vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
        for pak_name in ["settings_c.pak", "settings.pak"] {
            let p = client_dir.join("data").join(pak_name);
            let archive =
                PakArchive::open(&p).unwrap_or_else(|e| panic!("open {}: {e}", p.display()));
            settings_vfs.add_package(archive);
        }
        let settings_skills = SkillTable::from_vfs(&settings_vfs)
            .expect("load SkillTable from explicit settings.pak");
        assert_eq!(settings_skills.len(), 2_418);
    }

    // 3. Real Original package.ini profile on disk: WorldState::from_vfs loads decoded update_c.pak
    // skills.txt (2,234 IDs), plaintext missles.txt (478 IDs), and skill_res.txt (646,450 bytes).
    if client_dir.join("data/update_c.pak").is_file() {
        let vfs = VirtualFileSystem::init(VfsConfig {
            root_dir: client_dir,
            package_ini_name: "package.ini".to_string(),
            find_mode: FindFileMode::PakFirst,
        })
        .expect("init Original package.ini VFS");

        let skill_res_bytes = load_tab_bytes_from_vfs(&vfs, r"\settings\skill\skill_res.txt")
            .expect("decrypt Original skill_res.txt");
        assert_eq!(skill_res_bytes.len(), 646_450);

        let world = WorldState::from_vfs(&vfs)
            .expect("WorldState::from_vfs must load Original package.ini profile");
        assert_eq!(world.skills.len(), 2_234);

        let row26 = world
            .skills
            .combat_row(26)
            .expect("skill 26 must exist in Original update_c.pak");
        assert_eq!(row26.use_range, 1_800);
        assert_eq!(row26.burst_time, 37);
        assert_eq!(row26.missile_id, 0);

        assert_eq!(world.missile_table.len(), 478);
    }
}
