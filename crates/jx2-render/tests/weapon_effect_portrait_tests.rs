use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_render::{
    parse_portrait_ini, parse_weapon_effect_active_info, read_vfs_gbk, NpcResRegistry,
    PortraitConfig, WeaponEffectActiveEntry, PORTRAIT_INI_PATH, WEAPON_EFFECT_ACTIVE_INFO_PATH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

#[test]
fn weapon_effect_active_info_parses_columns_and_first_row_wins() {
    let tsv = b"WeaponDetailType\tActiveAniOnHorse\tActiveAniNotOnHorse\tActiveSoundDelay\tActiveEffectDelay\r\n\
101\t\\effect\\horse_first.3e\t\\effect\\foot_first.3e\t120\t250\r\n\
101\t\\effect\\horse_dup.3e\t\\effect\\foot_dup.3e\t999\t888\r\n\
102\t   \t\\effect\\foot_only.3e\t50\t\r\n\
bad\tignored\tignored\t10\t20\r\n";

    let map = parse_weapon_effect_active_info(tsv);
    assert_eq!(map.len(), 2);
    assert_eq!(
        map.get(&101),
        Some(&WeaponEffectActiveEntry {
            weapon_detail_type: 101,
            active_ani_on_horse: r"\effect\horse_first.3e".to_string(),
            active_ani_not_on_horse: r"\effect\foot_first.3e".to_string(),
            active_sound_delay: 120,
            active_effect_delay: 250,
        })
    );

    let mut registry = NpcResRegistry::new_empty();
    registry.weapon_effect_active = map;

    assert_eq!(
        registry
            .weapon_effect_active(101)
            .map(|e| e.active_sound_delay),
        Some(120)
    );
    assert_eq!(
        registry.weapon_effect_active_ani(101, true),
        Some(r"\effect\horse_first.3e")
    );
    assert_eq!(
        registry.weapon_effect_active_ani(101, false),
        Some(r"\effect\foot_first.3e")
    );

    assert_eq!(registry.weapon_effect_active_ani(102, true), None);
    assert_eq!(
        registry.weapon_effect_active_ani(102, false),
        Some(r"\effect\foot_only.3e")
    );
    assert_eq!(registry.weapon_effect_active_ani(999, true), None);
    assert_eq!(registry.weapon_effect_active_ani(999, false), None);
    assert!(registry.weapon_effect_active(999).is_none());
    assert!(parse_weapon_effect_active_info(b"").is_empty());
}

struct TempPortraitDir(std::path::PathBuf);

impl TempPortraitDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("jx2_portrait_vfs_test_{}_{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("settings")).expect("create temp settings dir");
        Self(dir)
    }
}

impl Drop for TempPortraitDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_minimal_required_npcres_tables(root: &Path) {
    let npcres_dir = root.join("settings").join("npcres");
    std::fs::create_dir_all(&npcres_dir).expect("create npcres dir");

    let char_types = "人物显示类型\t人物类型\t资源文件路经\t阴影大小\t高度\t缩放比例\t头部\t躯体\t下身\t坐骑\t躯体基本动作\t坐骑基本动作\r\n\
木人桩\t普通\t\\image\\enemy\\001\t2\t130\t50\t\t\t\t\t\\MA_STD\t\\RD_HORSE\r\n";
    let normal_npcs = "Npc显示类型\t模型\t贴图\t动画\t插槽1\t武器名称1\t插槽2\t武器名称2\r\n\
木人桩\t001.mesh\t001a.Mtl\t001a.Ani\t\t\t\t\r\n";
    let npc_info = "NPC显示类型\t动画名\t速度\r\n木人桩\t站立01\t100\r\n";
    let basic_actions = "基础动作\t马下动作名\t马上动作名\r\n普通站立\t站立01\t骑马站立\r\n";
    let weapons = "Weapon\t左手模型\t左手材质\t左手动画\t右手模型\t右手材质\t右手动画\r\n";
    let actions = "武器显示类型\t站立\r\n";

    std::fs::write(npcres_dir.join("人物类型.txt"), char_types.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("普通npc资源.txt"), normal_npcs.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("普通npc资源信息.txt"), npc_info.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("基本动作表.txt"), basic_actions.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("武器图形类型表.txt"), weapons.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("无坐骑行为关联表.txt"), actions.as_bytes()).unwrap();
    std::fs::write(npcres_dir.join("有坐骑行为关联表.txt"), actions.as_bytes()).unwrap();
}

#[test]
fn portrait_ini_optional_absent_fallback_and_present_parse() {
    let ini_missing = b"; portrait config\r\n\
[Main]\r\n\
Count=4\r\n\
Width=64\r\n\
Height=64\r\n\
[1]\r\n\
Image=\\ui\\portrait\\p1.spr\r\n\
[2]\r\n\
Image=\\ui\\portrait\\p2.spr\r\n\
[4]\r\n\
Image=\\ui\\portrait\\p4.spr\r\n";

    let cfg = parse_portrait_ini(ini_missing);
    assert_eq!(cfg.count, 4);
    assert_eq!(cfg.width, 64);
    assert_eq!(cfg.height, 64);
    assert_eq!(
        cfg.images,
        vec![
            r"\ui\portrait\p1.spr".to_string(),
            r"\ui\portrait\p2.spr".to_string(),
            String::new(),
            r"\ui\portrait\p4.spr".to_string(),
        ]
    );

    // Case A: synthetic VFS without portrait.ini (and without weapon_effect_active_info.txt).
    let temp = TempPortraitDir::new();
    write_minimal_required_npcres_tables(&temp.0);
    let vfs = VirtualFileSystem::new(&temp.0, FindFileMode::DiskFirst);
    let registry = NpcResRegistry::load_from_vfs(&vfs)
        .expect("load_from_vfs succeeds without portrait.ini or weapon_effect_active_info.txt");
    assert_eq!(registry.portrait_config, PortraitConfig::default());
    assert!(registry.weapon_effect_active.is_empty());

    // Present portrait.ini + weapon_effect_active_info.txt load through VFS.
    std::fs::write(temp.0.join("settings").join("portrait.ini"), ini_missing).unwrap();
    let we_dir = temp.0.join("settings").join("weaponeffect");
    std::fs::create_dir_all(&we_dir).unwrap();
    std::fs::write(
        we_dir.join("weapon_effect_active_info.txt"),
        b"WeaponDetailType\tActiveAniOnHorse\tActiveAniNotOnHorse\tActiveSoundDelay\tActiveEffectDelay\r\n7\th.3e\tf.3e\t10\t20\r\n",
    )
    .unwrap();
    let registry_present = NpcResRegistry::load_from_vfs(&vfs).expect("load_from_vfs with files");
    assert_eq!(registry_present.portrait_config, cfg);
    assert_eq!(
        registry_present.weapon_effect_active_ani(7, true),
        Some("h.3e")
    );

    // Case B: real client PAKs when present (portrait.ini is absent in all shipped PAKs).
    let client_dir = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if client_dir.exists() {
        let mut real_vfs = VirtualFileSystem::new(client_dir, FindFileMode::PakFirst);
        let data_dir = client_dir.join("data");
        for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
            let p = data_dir.join(pak_name);
            if p.exists() {
                if let Ok(archive) = PakArchive::open(&p) {
                    real_vfs.add_package(archive);
                }
            }
        }
        let real_registry = NpcResRegistry::load_from_vfs(&real_vfs)
            .expect("load_from_vfs succeeds against real client PAKs");
        assert_eq!(real_registry.portrait_config, PortraitConfig::default());
        assert!(read_vfs_gbk(&real_vfs, PORTRAIT_INI_PATH).is_err());
        if let Ok(bytes) = read_vfs_gbk(&real_vfs, WEAPON_EFFECT_ACTIVE_INFO_PATH) {
            let expected = parse_weapon_effect_active_info(&bytes);
            assert_eq!(real_registry.weapon_effect_active, expected);
        }
    }
}
