use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{GlobalCombatFormulaConfig, LevelExpTable, PlayerRebornTable, PlayerTitleTable};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_attr_tables_{prefix}_{}_{}",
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

#[test]
fn eval_matches_hand_computed_default_dodge() {
    let cfg = GlobalCombatFormulaConfig::default();
    assert_eq!(cfg.dodge(0, 59, [20; 5], 0), 340);
}

#[test]
fn eval_distinct_stats_and_nonzero_reborn() {
    let cfg = GlobalCombatFormulaConfig::default();
    let stats = [10, 25, 30, 40, 50];
    // Dodge: (2*10000 + 60*400 + 10*0 + 25*180 + 30*0 + 40*20 + 50*300)/100 + 17 = 643 + 17 = 660
    assert_eq!(cfg.dodge(2, 59, stats, 17), 660);
    // Hit: (2*8500 + 60*300 + 10*100 + 25*100 + 30*20 + 40*20 + 50*80)/100 + 17 = 439 + 17 = 456
    assert_eq!(cfg.accuracy(2, 59, stats, 17), 456);
}

#[test]
fn accuracy_adds_flat_bonus_after_division() {
    let cfg = GlobalCombatFormulaConfig::default();
    assert_eq!(cfg.accuracy(0, 0, [0; 5], 7), 10);
}

#[test]
fn ini_overrides_and_missing_files_fall_back() {
    let empty_dir = TempVfsDir::new("missing");
    let empty_vfs = VirtualFileSystem::new(&empty_dir.root, FindFileMode::DiskFirst);
    assert_eq!(
        GlobalCombatFormulaConfig::from_vfs(&empty_vfs),
        GlobalCombatFormulaConfig::default()
    );

    let dir = TempVfsDir::new("override");
    dir.write_file(
        "settings/datacfg/gblvar_cfg.ini",
        b"[GlovalVariable]\r\n\
          gblvarTransLife2DogePara=12000;\xd7\xaa\xc9\xfa\r\n\
          gblvarLevel2DogePara=500;no-space comment\r\n\
          gblvarStrength2DogePara=15;inline\r\n\
          gblvarDesterity2DogePara=210 ;spaced comment\r\n\
          gblvarEnergy2DogePara=-10;negative\r\n\
          gblvarVitality2DogePara=25;vit\r\n\
          gblvarObserve2DogePara=330;ins\r\n\
          gblvarTransLife2HitPara=9000;reborn hit\r\n\
          gblvarLevel2HitPara=350;lvl hit\r\n\
          gblvarStrength2HitPara=120;str hit\r\n\
          gblvarDesterity2HitPara=130;dex hit\r\n\
          gblvarEnergy2HitPara=30;eng hit\r\n\
          gblvarVitality2HitPara=40;vit hit\r\n\
          gblvarObserve2HitPara=95;ins hit\r\n",
    );
    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let cfg = GlobalCombatFormulaConfig::from_vfs(&vfs);
    assert_eq!(cfg.dodge, [12000, 500, 15, 210, -10, 25, 330]);
    assert_eq!(cfg.hit, [9000, 350, 120, 130, 30, 40, 95]);

    let partial_dir = TempVfsDir::new("partial_override");
    partial_dir.write_file(
        "settings/datacfg/gblvar_cfg.ini",
        b"[GlovalVariable]\r\n\
          gblvarLevel2DogePara=500;no-space\r\n\
          gblvarObserve2HitPara=95;no-space\r\n\
          gblvarStrength2DogePara=;empty keeps default\r\n",
    );
    let partial_vfs = VirtualFileSystem::new(&partial_dir.root, FindFileMode::DiskFirst);
    let partial = GlobalCombatFormulaConfig::from_vfs(&partial_vfs);
    assert_eq!(partial.dodge[1], 500);
    assert_eq!(
        partial.dodge[2],
        GlobalCombatFormulaConfig::default().dodge[2]
    );
    assert_eq!(partial.hit[6], 95);
    assert_eq!(partial.hit[0], GlobalCombatFormulaConfig::default().hit[0]);
}

#[test]
fn level_exp_row_and_columns() {
    let empty_dir = TempVfsDir::new("exp_empty");
    let empty_vfs = VirtualFileSystem::new(&empty_dir.root, FindFileMode::DiskFirst);
    let empty_table = LevelExpTable::from_vfs(&empty_vfs);
    assert_eq!(empty_table.next_level_exp(2, 0), None);

    let dir = TempVfsDir::new("exp_data");
    // Real 25-column uplevel.txt layout:
    // col[0]=Level, then per reborn r in 0..=5:
    //   col[1+r*4]=EXP low, col[2+r*4]=ExpAdd{r} (high), col[3+r*4]=potential, col[4+r*4]=title
    let header = [
        "Level", "Exp", "ExpAdd0", "Prop", "Title0", "Exp1", "ExpAdd1", "Prop1", "Title1", "Exp2",
        "ExpAdd2", "Prop2", "Title2", "Exp3", "ExpAdd3", "Prop3", "Title3", "Exp4", "ExpAdd4",
        "Prop4", "Title4", "Exp5", "ExpAdd5", "Prop5", "Title5",
    ]
    .join("\t");
    let make_row = |lvl: u16,
                    r0_low: i32,
                    r0_high: i32,
                    r0_prop: i32,
                    r1_low: i32,
                    r1_high: i32,
                    r5_low: i32,
                    r5_high: i32| {
        let mut cols = [0i32; 25];
        cols[0] = i32::from(lvl);
        cols[1] = r0_low;
        cols[2] = r0_high;
        cols[3] = r0_prop;
        cols[5] = r1_low;
        cols[6] = r1_high;
        cols[7] = r0_prop + 1;
        cols[21] = r5_low;
        cols[22] = r5_high;
        cols[23] = r0_prop + 5;
        cols.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\t")
    };

    let mut lines = Vec::with_capacity(61);
    lines.push(header);
    lines.push(make_row(0, 10, 0, 5, 20, 0, 30, 0));
    lines.push(make_row(1, 200, 0, 5, 300, 1, 400, 2));
    lines.push(make_row(2, 123_456, 3, 9, 654_321, 4, 777_777, 5));
    for lvl in 3..59 {
        lines.push(make_row(lvl, 1000, 0, 5, 2000, 0, 3000, 0));
    }
    // Level 59 (0-based line 60): potential points = 9 at col[3] must not be read as ExpAdd0.
    lines.push(make_row(59, 2_314_259, 0, 9, 500_000, 1, 800_000, 2));

    dir.write_file("settings/uplevel.txt", lines.join("\r\n").as_bytes());
    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let table = LevelExpTable::from_vfs(&vfs);

    assert_eq!(
        table.next_level_exp(2, 0),
        Some(3 * 2_000_000_000 + 123_456)
    );
    assert_eq!(
        table.next_level_exp(2, 1),
        Some(4 * 2_000_000_000 + 654_321)
    );
    assert_eq!(
        table.next_level_exp(2, 5),
        Some(5 * 2_000_000_000 + 777_777)
    );
    assert_eq!(table.next_level_exp(59, 0), Some(2_314_259));
    assert_eq!(table.next_level_exp(59, 1), Some(2_000_500_000));
    assert_eq!(table.next_level_exp(59, 5), Some(4_000_800_000));
    assert_eq!(table.next_level_exp(0, 0), None);
    assert_eq!(table.next_level_exp(100, 0), None);
    assert_eq!(table.next_level_exp(59, 6), None);
}

#[test]
fn player_title_and_reborn_tables_parse_full_columns() {
    let dir = TempVfsDir::new("title_reborn");
    let title_tsv = concat!(
        "GENRE\tDETAIL_TYPE\tCONTENT\tUNREPLACABLE\tUNREMOVABLE\tVERSION\tEXPIRE\tTYPE\tSCRIPTFILE\tEQUIPFUN\tUNEQUIPFUN\tICONPATH\tREMARK\r\n",
        "10\t200\tGrandmaster\t1\t1\t3\t20261231\tSpecial\tscript.lua\ton_eq\ton_uneq\ticon.spr\tNote\r\n"
    );
    let reborn_tsv = concat!(
        "reborn\tskill_cap\tstat_cap\r\n",
        "1\t8\t450\r\n",
        "5\t11\t650\r\n"
    );
    dir.write_file("settings/player/title.txt", title_tsv.as_bytes());
    dir.write_file("settings/player_reborn.txt", reborn_tsv.as_bytes());
    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);

    let titles = PlayerTitleTable::from_vfs(&vfs);
    assert_eq!(titles.get(10, 200), Some("Grandmaster"));
    let meta = titles.metadata(10, 200).expect("full title metadata");
    assert_eq!(meta.unreplaceable, 1);
    assert_eq!(meta.unremovable, 1);
    assert_eq!(meta.version, 3);
    assert_eq!(
        (meta.expire_year, meta.expire_month, meta.expire_day),
        (2026, 12, 31)
    );
    assert_eq!(meta.title_type, "Special");
    assert_eq!(meta.script_file, "script.lua");
    assert_eq!(meta.equip_fun, "on_eq");
    assert_eq!(meta.unequip_fun, "on_uneq");
    assert_eq!(meta.icon_path, "icon.spr");
    assert_eq!(meta.remark, "Note");

    let reborn = PlayerRebornTable::from_vfs(&vfs);
    assert_eq!(reborn.skill_level_cap(1), Some(8));
    assert_eq!(reborn.stat_cap(1), Some(450));
    assert_eq!(reborn.skill_level_cap(5), Some(11));
    assert_eq!(reborn.stat_cap(5), Some(650));
    assert_eq!(reborn.stat_cap(6), None);
}
