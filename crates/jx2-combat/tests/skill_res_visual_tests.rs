use std::path::Path;

use jx2_combat::{
    resolve_combat_sound_path, resolve_skill_ani_name, SkillResourceEntry, SkillSfxSlot,
    SkillSoundSlot, SkillTable, COMBAT_SOUND_PREFIX_GBK,
};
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

    // Skill 26: LauncherBurstSound_1/2 + waittime 27.
    assert_eq!(
        decode_gbk(&s26.launcher_burst_sound[0].raw_path),
        r"少林\金钟罩A.wav"
    );
    assert_eq!(s26.launcher_burst_sound[0].waittime_ticks, 0);
    assert_eq!(
        decode_gbk(&s26.launcher_burst_sound[1].raw_path),
        r"少林\金钟罩B.wav"
    );
    assert_eq!(s26.launcher_burst_sound[1].waittime_ticks, 27);

    // Skill 44: LauncherBurstSound_2 with negative waittime -1.
    assert_eq!(
        decode_gbk(&s44.launcher_burst_sound[0].raw_path),
        r"少林\如来神掌A1.wav"
    );
    assert_eq!(
        decode_gbk(&s44.launcher_burst_sound[1].raw_path),
        r"少林\如来神掌A2.wav"
    );
    assert_eq!(s44.launcher_burst_sound[1].waittime_ticks, -1);

    // Skill 9: trailing `-` random variant (`普通\琴攻击03.wav-`), verified against sound.pak.
    let s9 = skills.resource_entry(9).expect("skill 9 entry");
    let (s9_v0, s9_loop) =
        resolve_combat_sound_path(&s9.launcher_burst_sound[0].raw_path, false, 0)
            .expect("skill 9 sound v0");
    let (s9_v2, _) = resolve_combat_sound_path(&s9.launcher_burst_sound[0].raw_path, false, 5)
        .expect("skill 9 sound v2");
    assert!(!s9_loop);
    assert_eq!(decode_gbk(&s9_v0), r"\sound\技能音效\普通\琴攻击00.wav");
    assert_eq!(decode_gbk(&s9_v2), r"\sound\技能音效\普通\琴攻击02.wav");

    // Skill 70: `,` crit split.
    let s70 = skills.resource_entry(70).expect("skill 70 entry");
    let (s70_norm, s70_loop) =
        resolve_combat_sound_path(&s70.launcher_burst_sound[0].raw_path, false, 0)
            .expect("skill 70 normal");
    let (s70_crit, _) = resolve_combat_sound_path(&s70.launcher_burst_sound[0].raw_path, true, 0)
        .expect("skill 70 crit");
    assert!(!s70_loop);
    assert_eq!(
        decode_gbk(&s70_norm),
        r"\sound\技能音效\唐门\暴雨梨花针A.wav"
    );
    assert_eq!(
        decode_gbk(&s70_crit),
        r"\sound\技能音效\唐门\暴雨梨花针B.wav"
    );

    // Skill 91: trailing `+` looping flag + waittime 18.
    let s91 = skills.resource_entry(91).expect("skill 91 entry");
    assert_eq!(s91.launcher_burst_sound[0].waittime_ticks, 18);
    let (s91_path, s91_loop) =
        resolve_combat_sound_path(&s91.launcher_burst_sound[0].raw_path, false, 0)
            .expect("skill 91 sound");
    assert!(s91_loop);
    assert_eq!(decode_gbk(&s91_path), r"\sound\技能音效\峨嵋\随意曲.wav");

    // Leading-backslash relative sub-paths (e.g. missle_res.txt ID 667/669) still prepend `\sound\技能音效\`.
    let (m667_path, m667_loop) =
        resolve_combat_sound_path(b"\\\xc6\xe4\xcb\xfb\\\xc5\xda\xbb\xf7.wav", false, 0)
            .expect("missile 667 sound");
    let (m669_path, m669_loop) =
        resolve_combat_sound_path(b"\\\xc6\xe4\xcb\xfb\\\xbb\xf0\xd1\xe6.wav", false, 0)
            .expect("missile 669 sound");
    assert!(!m667_loop);
    assert!(!m669_loop);
    assert_eq!(decode_gbk(&m667_path), r"\sound\技能音效\其他\炮击.wav");
    assert_eq!(decode_gbk(&m669_path), r"\sound\技能音效\其他\火焰.wav");

    // Verify resolved GBK bytes actually hit `sound.pak` when present.
    let sound_pak = data_dir.join("sound.pak");
    if sound_pak.exists() {
        if let Ok(archive) = PakArchive::open(&sound_pak) {
            vfs.add_package(archive);
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&s9_v0)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&s9_v2)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&s70_norm)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&s70_crit)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&s91_path)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&m667_path)));
            assert!(vfs.contains_hash(jx2_vfs::hash_bytes(&m669_path)));
        }
    }
}

#[test]
fn parses_skill_res_audio_columns_25_to_30() {
    let header = [
        "ID",
        "LauncherBurstSound_1",
        "LauncherBurstSoundWaittime_1",
        "LauncherBurstSound_2",
        "LauncherBurstSoundWaittime_2",
        "TargetSound",
        "PersistSound",
    ]
    .join("\t");

    let row1 = [
        "200",
        r"shaolin\burst1.wav",
        "18",
        r"shaolin\burst2.wav+",
        "-1",
        r"shaolin\hit_a.wav,shaolin\hit_b.wav",
        r"shaolin\aura.wav+",
    ]
    .join("\t");

    let row2 = ["201", "", "", "", "", "", ""].join("\t");

    let tsv = format!("{header}\n{row1}\n{row2}\n");
    let mut table = SkillTable::empty();
    table.load_skill_res_bytes(tsv.as_bytes());

    let e200 = table.resource_entry(200).expect("row 200 parsed");
    assert_eq!(
        e200.launcher_burst_sound[0],
        SkillSoundSlot {
            raw_path: br"shaolin\burst1.wav".to_vec(),
            waittime_ticks: 18,
        }
    );
    assert_eq!(
        e200.launcher_burst_sound[1],
        SkillSoundSlot {
            raw_path: br"shaolin\burst2.wav+".to_vec(),
            waittime_ticks: -1,
        }
    );
    assert_eq!(
        e200.target_sound,
        SkillSoundSlot {
            raw_path: br"shaolin\hit_a.wav,shaolin\hit_b.wav".to_vec(),
            waittime_ticks: 0,
        }
    );
    assert_eq!(
        e200.persist_sound,
        SkillSoundSlot {
            raw_path: br"shaolin\aura.wav+".to_vec(),
            waittime_ticks: 0,
        }
    );

    let e201 = table.resource_entry(201).expect("row 201 parsed");
    assert_eq!(
        e201.launcher_burst_sound,
        [SkillSoundSlot::default(), SkillSoundSlot::default()]
    );
    assert_eq!(e201.target_sound, SkillSoundSlot::default());
    assert_eq!(e201.persist_sound, SkillSoundSlot::default());
}

#[test]
fn resolve_combat_sound_path_handles_prefix_comma_plus_and_dash() {
    assert_eq!(
        COMBAT_SOUND_PREFIX_GBK,
        b"\\sound\\\xbc\xbc\xc4\xdc\xd2\xf4\xd0\xa7\\"
    );

    // Empty / whitespace / bare-slash cells return None.
    assert_eq!(resolve_combat_sound_path(b"", false, 0), None);
    assert_eq!(resolve_combat_sound_path(b"   \t ", true, 0), None);
    assert_eq!(resolve_combat_sound_path(b"+", false, 0), None);
    assert_eq!(resolve_combat_sound_path(b"\\", false, 0), None);
    assert_eq!(resolve_combat_sound_path(b"/", false, 0), None);
    assert_eq!(resolve_combat_sound_path(b"\\\\", false, 0), None);
    assert_eq!(resolve_combat_sound_path(b"/+", false, 0), None);

    // Plain relative path prepends `\sound\技能音效\`.
    let mut expected_plain = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_plain.extend_from_slice(br"fx\slash.wav");
    assert_eq!(
        resolve_combat_sound_path(br" fx\slash.wav ", false, 0),
        Some((expected_plain, false))
    );

    // Leading-slash relative sub-paths strip leading slashes and prepend `\sound\技能音效\`.
    let mut expected_leading_bs = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_leading_bs.extend_from_slice(b"\xc6\xe4\xcb\xfb\\\xc5\xda\xbb\xf7.wav");
    assert_eq!(
        resolve_combat_sound_path(b"\\\xc6\xe4\xcb\xfb\\\xc5\xda\xbb\xf7.wav", false, 0),
        Some((expected_leading_bs, false))
    );
    let mut expected_leading_fs = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_leading_fs.extend_from_slice(b"fx/slash.wav");
    assert_eq!(
        resolve_combat_sound_path(b"/fx/slash.wav+", false, 0),
        Some((expected_leading_fs, true))
    );

    // Already rooted `\sound\` or `/sound/` paths (case-insensitive) are preserved without double prefix.
    assert_eq!(
        resolve_combat_sound_path(br"\sound\custom.wav", false, 0),
        Some((br"\sound\custom.wav".to_vec(), false))
    );
    assert_eq!(
        resolve_combat_sound_path(br"\Sound\Custom.wav", false, 0),
        Some((br"\Sound\Custom.wav".to_vec(), false))
    );
    assert_eq!(
        resolve_combat_sound_path(b"/sound/custom.wav+", false, 0),
        Some((b"/sound/custom.wav".to_vec(), true))
    );
    assert_eq!(
        resolve_combat_sound_path(b"/SOUND/custom.wav", false, 0),
        Some((b"/SOUND/custom.wav".to_vec(), false))
    );

    // Comma `,` crit split: `!crit` -> token 0, `crit` -> token 1; missing token 1 falls back to token 0.
    let mut expected_a = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_a.extend_from_slice(b"hit_a.wav");
    let mut expected_b = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_b.extend_from_slice(b"hit_b.wav");
    assert_eq!(
        resolve_combat_sound_path(b"hit_a.wav, hit_b.wav+", false, 0),
        Some((expected_a.clone(), false))
    );
    assert_eq!(
        resolve_combat_sound_path(b"hit_a.wav, hit_b.wav+", true, 0),
        Some((expected_b, true))
    );
    assert_eq!(
        resolve_combat_sound_path(b"hit_a.wav,", true, 0),
        Some((expected_a, false))
    );

    // Trailing `-` replaces trailing 6 bytes (`<N>.wav-`) with `<seed % N>.wav` (GBK bytes preserved).
    // Raw GBK for `普通\琴攻击03.wav-`.
    let gbk_dash = b"\xc6\xd5\xcd\xa8\\\xc7\xd9\xb9\xa5\xbb\xf703.wav-";
    let mut expected_v0 = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_v0.extend_from_slice(b"\xc6\xd5\xcd\xa8\\\xc7\xd9\xb9\xa5\xbb\xf700.wav");
    let mut expected_v2 = COMBAT_SOUND_PREFIX_GBK.to_vec();
    expected_v2.extend_from_slice(b"\xc6\xd5\xcd\xa8\\\xc7\xd9\xb9\xa5\xbb\xf702.wav");
    assert_eq!(
        resolve_combat_sound_path(gbk_dash, false, 0),
        Some((expected_v0, false))
    );
    assert_eq!(
        resolve_combat_sound_path(gbk_dash, false, 5),
        Some((expected_v2, false))
    );
}
