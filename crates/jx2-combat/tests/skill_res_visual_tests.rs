use std::path::Path;

use jx2_combat::{resolve_skill_ani_name, SkillResourceEntry, SkillSfxSlot, SkillTable};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const REAL_DISK_DIR: &str = r"D:\Games\Volam\Client-2021-Offline";

fn decode_gbk(bytes: &[u8]) -> String {
    jx2_data::encoding::decode_text(bytes)
}

#[test]
fn parses_animation_sfx_and_blade_columns_by_header_name() {
    let header = [
        "ID",
        "Name",
        "AniPlaySpeed",
        "AniBurstSkillOnHorse",
        "AniEndSkillOnHorse",
        "AniBurstSkillNotOnHorse",
        "AniEndSkillNotOnHorse",
        "LauncherBurstSFX_1",
        "LauncherBurstSFXPos_1",
        "LauncherBurstSFXWaittime_1",
        "LauncherBurstSFX_2",
        "LauncherBurstSFXPos_2",
        "LauncherBurstSFXWaittime_2",
        "LauncherEndSFX",
        "LauncherEndSFXPos",
        "LauncherEndSFXWaittime",
        "TargetSFX",
        "TargetSFXPos",
        "PersistSFX_1",
        "PersistSFXPos_1",
        "PersistSFX_2",
        "PersistSFXPos_2",
        "Blade",
        "BladeAni",
        "BladeMtl",
        "BlurNum",
        "BlurInterval",
    ]
    .join("\t");

    let row1 = [
        "100",
        "TestSkill",
        "150",
        "horse_burst",
        "horse_end",
        ":combo_a,combo_b",
        "*end_verbatim02",
        r"fx\b1.3e",
        "1",
        "-3",
        r"fx\b2.3e",
        "2",
        "12",
        r"fx\end.3e",
        "3",
        "4",
        r"fx\tgt.3e",
        "4",
        r"fx\p1.3e",
        "5",
        r"fx\p2.3e",
        "6",
        "sword.blade",
        "std.ani",
        "white.mtl",
        "10",
        "500",
    ]
    .join("\t");

    let row2 = [
        "101",
        "DefaultSpeed",
        "",
        "",
        "",
        "walk_cast",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ]
    .join("\t");

    let tsv = format!("{header}\n{row1}\n{row2}\n");
    let mut table = SkillTable::empty();
    table.load_skill_res_bytes(tsv.as_bytes());

    let e100 = table.resource_entry(100).expect("row 100 parsed");
    assert_eq!(e100.ani_play_speed, 150);
    assert_eq!(e100.ani_burst_on_horse, "horse_burst");
    assert_eq!(e100.ani_end_on_horse, "horse_end");
    assert_eq!(e100.ani_burst_not_on_horse, ":combo_a,combo_b");
    assert_eq!(e100.ani_end_not_on_horse, "*end_verbatim02");
    assert_eq!(
        e100.launcher_burst_sfx[0],
        SkillSfxSlot {
            raw_path: br"fx\b1.3e".to_vec(),
            pos: 1,
            waittime_ticks: 3,
        }
    );
    assert_eq!(
        e100.launcher_burst_sfx[1],
        SkillSfxSlot {
            raw_path: br"fx\b2.3e".to_vec(),
            pos: 2,
            waittime_ticks: 12,
        }
    );
    assert_eq!(
        e100.launcher_end_sfx,
        SkillSfxSlot {
            raw_path: br"fx\end.3e".to_vec(),
            pos: 3,
            waittime_ticks: 4,
        }
    );
    assert_eq!(
        e100.target_sfx,
        SkillSfxSlot {
            raw_path: br"fx\tgt.3e".to_vec(),
            pos: 4,
            waittime_ticks: 0,
        }
    );
    assert_eq!(
        e100.persist_sfx[0],
        SkillSfxSlot {
            raw_path: br"fx\p1.3e".to_vec(),
            pos: 5,
            waittime_ticks: 0,
        }
    );
    assert_eq!(
        e100.persist_sfx[1],
        SkillSfxSlot {
            raw_path: br"fx\p2.3e".to_vec(),
            pos: 6,
            waittime_ticks: 0,
        }
    );
    assert_eq!(e100.blade, "sword.blade");
    assert_eq!(e100.blade_ani, "std.ani");
    assert_eq!(e100.blade_mtl, "white.mtl");
    assert_eq!(e100.blur_num, 10);
    assert_eq!(e100.blur_interval, 500);

    let e101 = table.resource_entry(101).expect("row 101 parsed");
    assert_eq!(e101.ani_play_speed, 100);
    assert_eq!(e101.ani_burst_not_on_horse, "walk_cast");
}

#[test]
fn resolve_skill_ani_name_handles_star_0n_pipe_comma_and_colon() {
    // 1. `*` verbatim bypasses `0N` expansion.
    let star_entry = SkillResourceEntry {
        ani_burst_not_on_horse: "*攻击01".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&star_entry, false, false, 0, false, false, 1, 0, 5),
        Some("攻击01".to_string())
    );

    // 2. `0N` expands trailing digits modulo `variant_seed % N`, and `style == 0` splits crit vs normal.
    let normal_entry = SkillResourceEntry {
        ani_burst_not_on_horse: "空手暴击,空手攻击03".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&normal_entry, false, false, 0, true, false, 0, 0, 0),
        Some("空手暴击".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&normal_entry, false, false, 0, false, false, 0, 0, 0),
        Some("空手攻击00".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&normal_entry, false, false, 0, false, false, 0, 0, 1),
        Some("空手攻击01".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&normal_entry, false, false, 0, false, false, 0, 0, 5),
        Some("空手攻击02".to_string())
    );

    // `00` does not truncate preceding commas (e.g. skill 17 `双持匕首攻击00,双持匕首攻击01`).
    let zero_zero_entry = SkillResourceEntry {
        ani_burst_not_on_horse: "双持匕首攻击00,双持匕首攻击01".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&zero_zero_entry, false, false, 0, true, false, 0, 0, 7),
        Some("双持匕首攻击00".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&zero_zero_entry, false, false, 0, false, false, 0, 0, 7),
        Some("双持匕首攻击01".to_string())
    );

    // 3. `|` weapon-variant split + `:` multi-phase combo.
    let pipe_combo_entry = SkillResourceEntry {
        ani_burst_not_on_horse: ":刀易筋经,刀易筋经|:棍易筋经,棍易筋经|".to_string(),
        ani_burst_on_horse: "|".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&pipe_combo_entry, false, false, 0, false, false, 1, 0, 0),
        Some("刀易筋经".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&pipe_combo_entry, false, false, 1, false, false, 1, 1, 0),
        Some("棍易筋经".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&pipe_combo_entry, false, false, 2, false, false, 1, 0, 0),
        None
    );
    assert_eq!(
        resolve_skill_ani_name(&pipe_combo_entry, true, false, 0, false, false, 1, 0, 0),
        None
    );

    // 4. `:` combo stages.
    let combo_entry = SkillResourceEntry {
        ani_burst_not_on_horse: ":如来神掌_动作组合1起跳,如来神掌_动作组合1发掌".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&combo_entry, false, false, 0, false, false, 1, 0, 0),
        Some("如来神掌_动作组合1起跳".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&combo_entry, false, false, 0, false, false, 1, 1, 0),
        Some("如来神掌_动作组合1发掌".to_string())
    );

    // 5. `style == 0xb` (11) self vs target buff clip, and generic style fallback to index 0.
    let buff_entry = SkillResourceEntry {
        ani_burst_not_on_horse: "self_cast,target_cast".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&buff_entry, false, false, 0, false, true, 11, 0, 0),
        Some("self_cast".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&buff_entry, false, false, 0, false, false, 11, 0, 0),
        Some("target_cast".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&buff_entry, false, false, 0, false, false, 2, 0, 0),
        Some("self_cast".to_string())
    );

    // 6. Mounted / end stage selection.
    let stage_entry = SkillResourceEntry {
        ani_burst_on_horse: "h_burst".to_string(),
        ani_end_on_horse: "h_end".to_string(),
        ani_burst_not_on_horse: "f_burst".to_string(),
        ani_end_not_on_horse: "f_end".to_string(),
        ..Default::default()
    };
    assert_eq!(
        resolve_skill_ani_name(&stage_entry, false, false, 0, false, false, 1, 0, 0),
        Some("f_burst".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&stage_entry, false, true, 0, false, false, 1, 0, 0),
        Some("f_end".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&stage_entry, true, false, 0, false, false, 1, 0, 0),
        Some("h_burst".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(&stage_entry, true, true, 0, false, false, 1, 0, 0),
        Some("h_end".to_string())
    );
}

#[test]
fn real_pak_skill_res_parses_animation_sfx_and_blade_fields() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let disk_path = Path::new(REAL_DISK_DIR);
    if !client_path.exists() || !disk_path.exists() {
        return;
    }

    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(disk_path, FindFileMode::DiskFirst);
    for pak_name in ["settings.pak", "script.pak", "shiina.pak", "ui.pak"] {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }

    let skills = SkillTable::from_vfs(&vfs).expect("load SkillTable from real VFS");

    // Skill 1: normal unarmed attack (`空手暴击,空手攻击03`).
    let s1 = skills.resource_entry(1).expect("skill 1 entry");
    assert_eq!(s1.ani_play_speed, 100);
    assert_eq!(
        resolve_skill_ani_name(s1, false, false, 0, false, false, 0, 0, 0),
        Some("空手攻击00".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(s1, false, false, 0, true, false, 0, 0, 0),
        Some("空手暴击".to_string())
    );

    // Skill 20: 轻功 (burst + end).
    let s20 = skills.resource_entry(20).expect("skill 20 entry");
    assert_eq!(
        resolve_skill_ani_name(s20, false, false, 0, false, false, 7, 0, 0),
        Some("轻功-跃起".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(s20, false, true, 0, false, false, 7, 0, 0),
        Some("轻功-落地".to_string())
    );

    // Skill 26: 金钟罩 (burst + LauncherBurstSFX_1 + PersistSFX_1).
    let s26 = skills.resource_entry(26).expect("skill 26 entry");
    assert_eq!(
        resolve_skill_ani_name(s26, false, false, 0, false, false, 2, 0, 0),
        Some("金钟罩(刀)".to_string())
    );
    assert_eq!(
        decode_gbk(&s26.launcher_burst_sfx[0].raw_path),
        r"少林\003_a(金钟罩).3e"
    );
    assert_eq!(
        decode_gbk(&s26.persist_sfx[0].raw_path),
        r"少林\003_b(金钟罩).3e"
    );
    assert_eq!(s26.persist_sfx[0].pos, 1);

    // Skill 44: 如来神掌 (`:` combo + SFX + Blur).
    let s44 = skills.resource_entry(44).expect("skill 44 entry");
    assert_eq!(
        resolve_skill_ani_name(s44, false, false, 0, false, false, 1, 0, 0),
        Some("如来神掌_动作组合1起跳".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(s44, false, false, 0, false, false, 1, 1, 0),
        Some("如来神掌_动作组合1发掌".to_string())
    );
    assert_eq!(
        decode_gbk(&s44.launcher_burst_sfx[0].raw_path),
        r"少林\如来神掌_a1.3e"
    );
    assert_eq!(s44.launcher_burst_sfx[0].pos, 1);
    assert_eq!(s44.launcher_burst_sfx[0].waittime_ticks, 1);
    assert_eq!(s44.blur_num, 10);
    assert_eq!(s44.blur_interval, 500);

    // Skill 3: sword blade trail columns.
    let s3 = skills.resource_entry(3).expect("skill 3 entry");
    assert_eq!(s3.blade, "剑.blade");
    assert_eq!(s3.blade_ani, "标准男.Ani");
    assert_eq!(s3.blade_mtl, "白色1.Mtl");

    // Skill 32: `|` weapon-variant split.
    let s32 = skills.resource_entry(32).expect("skill 32 entry");
    assert_eq!(
        resolve_skill_ani_name(s32, false, false, 0, false, false, 1, 0, 0),
        Some("刀易筋经".to_string())
    );
    assert_eq!(
        resolve_skill_ani_name(s32, false, false, 1, false, false, 1, 0, 0),
        Some("棍易筋经".to_string())
    );

    // Skill 557: `*` verbatim prefix.
    let s557 = skills.resource_entry(557).expect("skill 557 entry");
    assert_eq!(
        resolve_skill_ani_name(s557, false, false, 0, false, false, 1, 0, 0),
        Some("攻击01".to_string())
    );
}
