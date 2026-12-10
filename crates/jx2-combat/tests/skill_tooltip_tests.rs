use std::path::Path;

use jx2_combat::{format_skill_tooltip, SkillTable};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const REAL_DISK_DIR: &str = r"D:\Games\Volam\Client-2021-Offline";

fn make_synthetic_skills_tsv(rows: &[&str]) -> Vec<u8> {
    let mut out =
        String::from("ID\tName\tType\tMaxLevel\tMaxExpandLevel\tDefaultAttrib1\tDefaultValue1\n");
    for r in rows {
        out.push_str(r);
        out.push('\n');
    }
    out.into_bytes()
}

fn make_synthetic_skill_res_tsv(rows: &[&str]) -> Vec<u8> {
    let mut out = String::from(
        "ID\tName\tType\tEffectDesc\tIcon\tDesc\tNameColor\tSubSkill1Name\tSubSkill1Desc\tSubSkill2Name\tSubSkill2Desc\n",
    );
    for r in rows {
        out.push_str(r);
        out.push('\n');
    }
    out.into_bytes()
}

#[test]
fn synthetic_tooltip_unlearned_learned_and_max_level_headers() {
    let skills_tsv =
        make_synthetic_skills_tsv(&["26\tKim Chung Trao\t2\t10\t10\tskill_cast_interval\t36"]);
    let res_tsv = make_synthetic_skill_res_tsv(&[
        "26\tKim Chung Trao\tHo tro\t<color=White>Gian cach [=skill_cast_interval/18] giay\t\tTam phap phong ngu\tGold\tChiêu 1\tTang giap\t\t",
    ]);

    let mut table = SkillTable::parse(&skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    let unlearned = format_skill_tooltip(&table, None, 26, 0, 10, true).expect("tooltip");
    assert!(unlearned.contains("<color=Gold>Kim Chung Trao\tHo tro"));
    assert!(unlearned.contains("\n\n<color=White>Tam phap phong ngu"));
    assert!(unlearned.contains("\n\n<color=Red>Chưa lĩnh hội được"));
    assert!(unlearned.contains("Gian cach 2 giay"));
    assert!(!unlearned.contains("Cấp kế tiếp"));
    assert!(!unlearned.contains("(Cao nhất)"));
    assert!(unlearned.contains("Chiêu 1:"));

    let learned = format_skill_tooltip(&table, None, 26, 1, 10, true).expect("tooltip");
    assert!(learned.contains("\n\nLuyện đến: cấp 1"));
    assert!(!learned.contains("(Cao nhất)"));
    assert!(learned.contains("<color=Gray>\n\nCấp kế tiếp\n\n"));
    assert!(learned.contains("<color=Gray>Gian cach 2 giay"));

    let maxed = format_skill_tooltip(&table, None, 26, 10, 10, true).expect("tooltip");
    assert!(maxed.contains("\n\nLuyện đến: cấp 10 <color=Red>(Cao nhất)"));
    assert!(!maxed.contains("Cấp kế tiếp"));
}

#[test]
fn synthetic_tooltip_evaluates_cross_skill_unpack_lookup_imme_prob_and_float() {
    let res_tsv = make_synthetic_skill_res_tsv(&["100\tTestSkill\tActive\t\
         <color=White>Cross:[=200=cost_mana_point] \
         Hi16:[=skill_param1<] Lo16:[=skill_param2>] \
         Map:[=skill_valid_object?1:Kim,2:Moc] \
         Float:[=skill_cast_interval/18] \
         {OptZero:[=cost_momentum]} \
         {OptNonZero:[=cost_mana_point]}\t\t\tWhite\t\t\t\t"]);

    let packed_hi16: i32 = (42 << 16) | 7;
    let packed_lo16_neg: i32 = (5 << 16) | ((-12i16 as u16) as i32);
    let skills_tsv = format!(
        "ID\tName\tType\tMaxLevel\tMaxExpandLevel\t\
         DefaultAttrib1\tDefaultValue1\t\
         DefaultAttrib2\tDefaultValue2\t\
         DefaultAttrib3\tDefaultValue3\t\
         DefaultAttrib4\tDefaultValue4\t\
         DefaultAttrib5\tDefaultValue5\n\
         100\tTestSkill\t1\t10\t10\t\
         skill_param1\t{packed_hi16}\t\
         skill_param2\t{packed_lo16_neg}\t\
         skill_valid_object\t2\t\
         skill_cast_interval\t27\t\
         cost_mana_point\t15\n\
         200\tOtherSkill\t1\t10\t10\t\
         cost_mana_point\t88\t\t\t\t\t\t\t\t\n"
    );
    let mut table = SkillTable::parse(skills_tsv.as_bytes());
    table.load_skill_res_bytes(&res_tsv);

    let tip = format_skill_tooltip(&table, None, 100, 1, 10, false).expect("tooltip");
    assert!(tip.contains("Cross:88"), "tip={tip}");
    assert!(tip.contains("Hi16:42"), "tip={tip}");
    assert!(tip.contains("Lo16:-12"), "tip={tip}");
    assert!(tip.contains("Map:Moc"), "tip={tip}");
    assert!(tip.contains("Float:1.5"), "tip={tip}");
    assert!(!tip.contains("OptZero"), "tip={tip}");
    assert!(tip.contains("OptNonZero:15"), "tip={tip}");
    assert!(!tip.contains('{') && !tip.contains('}'));
    assert!(!tip.contains("[="));
}

#[test]
fn synthetic_tooltip_evaluates_imme_and_trailing_p_from_lua_script() {
    let dir = std::env::temp_dir().join("jx2_combat_tooltip_test");
    let script_dir = dir.join("script").join("skill");
    std::fs::create_dir_all(&script_dir).unwrap();
    let script_path = script_dir.join("test_imme.lua");
    std::fs::write(
        &script_path,
        br#"SKILL = {
    SKILL_LEVEL_BASE_ATTRIB = {},
    SKILL_LEVEL_COST_ATTRIB = {{"cost_mana_point",{{1,12},{2,18}}}},
    SKILL_LEVEL_MISSLE_ATTRIB = {},
    SKILL_MAGIC_DAMAGE_ATTRIB = {},
    SKILL_MAGIC_STATE_ATTRIB = {},
    SKILL_MAGIC_IMME_ATTRIB = {
        {magic="imme_life_percent_add", damage_factor_z={{1,35},{2,50}}, probability_factor_d={{1,80},{2,90}}},
    },
}"#,
    )
    .unwrap();

    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\n\
        301\tImmeSkill\t1\t5\t5\t\\script\\skill\\test_imme.lua\n";
    let res_tsv = make_synthetic_skill_res_tsv(&[
        "301\tImmeSkill\tActive\t<color=White>Heal [=imme_0]% prob [=imme_0p]% mana [=cost_mana_point]\t\t\tGold\t\t\t\t",
    ]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    let vfs = VirtualFileSystem::new(&dir, FindFileMode::DiskFirst);
    let tip = format_skill_tooltip(&table, Some(&vfs), 301, 1, 5, true).expect("tooltip");
    assert!(tip.contains("Heal 35% prob 80% mana 12"), "tip={tip}");
    assert!(tip.contains("Cấp kế tiếp"), "tip={tip}");
    assert!(tip.contains("Heal 50% prob 90% mana 18"), "tip={tip}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn synthetic_tooltip_clamps_magic_z_with_damage_factor_m_and_handles_neg_unpack_ss() {
    let dir = std::env::temp_dir().join("jx2_combat_tooltip_m_neg_ss");
    let script_dir = dir.join("script").join("skill");
    std::fs::create_dir_all(&script_dir).unwrap();
    let packed_lo16_72: i32 = (9 << 16) | 72;
    std::fs::write(
        script_dir.join("test_edge.lua"),
        format!(
            r#"SKILL = {{
    SKILL_LEVEL_BASE_ATTRIB = {{}},
    SKILL_LEVEL_COST_ATTRIB = {{}},
    SKILL_LEVEL_MISSLE_ATTRIB = {{}},
    SKILL_MAGIC_DAMAGE_ATTRIB = {{}},
    SKILL_MAGIC_STATE_ATTRIB = {{
        {{magic="state_vertigo_immune", damage_factor_z={{{{1,50}},{{5,50}}}}, damage_factor_f={{{{1,10}},{{5,10}}}}, damage_factor_m={{{{1,30}},{{5,30}}}}}},
        {{magic="state_o_defence_point_add", damage_factor_z={{{{1,50}},{{5,50}}}}, damage_factor_f={{{{1,10}},{{5,10}}}}}},
        {{magic="state_move_speed_percent_add", damage_factor_z={{{{1,-18}},{{5,-18}}}}}},
        {{magic="state_slow", damage_factor_z={{{{1,{packed_lo16_72}}},{{5,{packed_lo16_72}}}}}}},
    }},
    SKILL_MAGIC_IMME_ATTRIB = {{}},
}}"#
        ),
    )
    .unwrap();

    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\n\
        302\tEdgeSkill\t1\t5\t5\t\\script\\skill\\test_edge.lua\n";
    let res_tsv = make_synthetic_skill_res_tsv(&["302\tEdgeSkill\tActive\t\
         <color=White>CapM:[=state_0] UnclampedF:[=state_1] \
         NegMul:[=state_2*-1] NegDiv:[=state_2/-1] \
         UnpackDiv:[=state_3>/18] \
         SsOut:[=state_0&ss_1] {SsDrop:[=state_0&ss_1]}\t\t\tWhite\t\t\t\t"]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    let vfs = VirtualFileSystem::new(&dir, FindFileMode::DiskFirst);
    let tip = format_skill_tooltip(&table, Some(&vfs), 302, 1, 5, false).expect("tooltip");
    assert!(tip.contains("CapM:30"), "tip={tip}");
    assert!(tip.contains("UnclampedF:50"), "tip={tip}");
    assert!(tip.contains("NegMul:18"), "tip={tip}");
    assert!(tip.contains("NegDiv:18"), "tip={tip}");
    assert!(tip.contains("UnpackDiv:4"), "tip={tip}");
    assert!(tip.contains("SsOut:0"), "tip={tip}");
    assert!(!tip.contains("SsDrop"), "tip={tip}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn synthetic_tooltip_lookup_map_miss_and_empty_fall_through_without_dropping_block() {
    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\t\
        DefaultAttrib1\tDefaultValue1\t\
        DefaultAttrib2\tDefaultValue2\t\
        DefaultAttrib3\tDefaultValue3\t\
        DefaultAttrib4\tDefaultValue4\n\
        303\tMapFallback\t1\t5\t5\t\
        skill_param1\t50\t\
        skill_param2\t50\t\
        skill_valid_object\t75\t\
        cost_mana_point\t0\n";
    let res_tsv = make_synthetic_skill_res_tsv(&["303\tMapFallback\tActive\t\
         <color=White>{Miss:[=skill_param1?75: ]} \
         {Empty:[=skill_param2?50:]} \
         {SpaceHit:[=skill_valid_object?75: ]} \
         {ZeroDrop:[=cost_mana_point?0:Zero]}\t\t\tWhite\t\t\t\t"]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    let tip = format_skill_tooltip(&table, None, 303, 1, 5, false).expect("tooltip");
    assert!(tip.contains("Miss:50"), "tip={tip}");
    assert!(tip.contains("Empty:50"), "tip={tip}");
    assert!(tip.contains("SpaceHit: "), "tip={tip}");
    assert!(!tip.contains("ZeroDrop"), "tip={tip}");
}

#[test]
fn synthetic_tooltip_uses_combat_row_column_defaults_and_falls_back_to_default_attribs() {
    let dir = std::env::temp_dir().join("jx2_combat_tooltip_row_defaults");
    let script_dir = dir.join("script").join("skill");
    std::fs::create_dir_all(&script_dir).unwrap();
    std::fs::write(
        script_dir.join("override_burst.lua"),
        br#"SKILL = {
    SKILL_LEVEL_BASE_ATTRIB = {{"skill_burst_time",{{1,54},{5,54}}}},
    SKILL_LEVEL_COST_ATTRIB = {},
    SKILL_LEVEL_MISSLE_ATTRIB = {},
    SKILL_MAGIC_DAMAGE_ATTRIB = {},
    SKILL_MAGIC_STATE_ATTRIB = {},
    SKILL_MAGIC_IMME_ATTRIB = {},
}"#,
    )
    .unwrap();

    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleNum\tMissleWaitTime\tLvlSetScript\tDefaultAttrib1\tDefaultValue1\n\
        401\tRowDefaults\t1\t5\t5\t600\t181\t3\t36\t\\script\\skill\\missing_script.lua\tskill_cast_interval\t36\n\
        402\tLuaOverride\t1\t5\t5\t500\t181\t1\t18\t\\script\\skill\\override_burst.lua\t\t\n";
    let res_tsv = make_synthetic_skill_res_tsv(&[
        "401\tRowDefaults\tActive\t\
         <color=White>Range:[=skill_use_range] Burst:[=skill_burst_time] \
         Num:[=skill_missle_num] Wait:[=skill_missle_waittime] \
         Cast:[=skill_cast_interval/18] CrossBurst:[=402=skill_burst_time/18]\t\t\tWhite\t\t\t\t",
        "402\tLuaOverride\tActive\t<color=White>Burst:[=skill_burst_time/18]\t\t\tWhite\t\t\t\t",
    ]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    // Without VFS, skill 401 still retains DefaultAttrib1 and SkillCombatRow column defaults.
    let tip_no_vfs = format_skill_tooltip(&table, None, 401, 1, 5, false).expect("tooltip");
    assert!(
        tip_no_vfs.contains("Range:600 Burst:181 Num:3 Wait:36 Cast:2 CrossBurst:10.1"),
        "tip_no_vfs={tip_no_vfs}"
    );

    // With VFS, skill 401 keeps defaults when its script is missing, while skill 402 uses Lua override (54 / 18 = 3).
    let vfs = VirtualFileSystem::new(&dir, FindFileMode::DiskFirst);
    let tip_with_vfs = format_skill_tooltip(&table, Some(&vfs), 401, 1, 5, false).expect("tooltip");
    assert!(
        tip_with_vfs.contains("Range:600 Burst:181 Num:3 Wait:36 Cast:2 CrossBurst:3"),
        "tip_with_vfs={tip_with_vfs}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_pak_skill_res_tooltips_interpolate_cleanly_for_key_skills() {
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

    for (skill_id, expected_name) in [
        (20u16, "Khinh công"),
        (26u16, "Kim Chung Tráo"),
        (32u16, "Dịch Cân Kinh"),
        (61u16, "Độc Thích Cốt"),
        (103u16, "Hỗn Thiên Khí Công"),
        (104u16, "Cái Bang Chưởng Pháp"),
        (107u16, "Bá Vương Quyền"),
        (742u16, "Huyễn Thần quyết"),
        (2328u16, "Ngự Long Chưởng pháp"),
    ] {
        let entry = skills
            .resource_entry(skill_id)
            .unwrap_or_else(|| panic!("missing resource_entry for skill {skill_id}"));
        assert_eq!(entry.name, expected_name);

        let max_level = skills.get(skill_id).map_or(10, |d| d.max_level);

        let unlearned = format_skill_tooltip(&skills, Some(&vfs), skill_id, 0, max_level, true)
            .expect("unlearned tooltip");
        assert!(unlearned.contains("Chưa lĩnh hội được"));
        assert!(!unlearned.contains("Cấp kế tiếp"));
        assert!(
            !unlearned.contains("[="),
            "raw expr in {skill_id}: {unlearned}"
        );
        assert!(
            !unlearned.contains('{') && !unlearned.contains('}'),
            "raw braces in {skill_id}: {unlearned}"
        );

        if max_level > 1 {
            let learned = format_skill_tooltip(&skills, Some(&vfs), skill_id, 1, max_level, true)
                .expect("learned tooltip");
            assert!(learned.contains("Luyện đến: cấp 1"));
            assert!(learned.contains("<color=Gray>\n\nCấp kế tiếp\n\n"));
            assert!(!learned.contains("[="), "raw expr in {skill_id}: {learned}");
            assert!(
                !learned.contains('{') && !learned.contains('}'),
                "raw braces in {skill_id}: {learned}"
            );
        }

        if max_level > 0 {
            let maxed = format_skill_tooltip(
                &skills,
                Some(&vfs),
                skill_id,
                max_level as u8,
                max_level,
                true,
            )
            .expect("maxed tooltip");
            assert!(maxed.contains("(Cao nhất)"));
            assert!(!maxed.contains("Cấp kế tiếp"));
        }
    }

    // Concrete interpolated stat assertions across lv1 and Cấp kế tiếp (lv2).
    let tip26 = format_skill_tooltip(&skills, Some(&vfs), 26, 1, 10, true).expect("skill 26");
    assert!(
        tip26.contains("Tiêu hao nội lực <color=Red1>5 <color=White>điểm"),
        "{tip26}"
    );
    assert!(
        tip26.contains("Điểm Vô cụ tăng <color=Blue1>15<color=White> điểm"),
        "{tip26}"
    );
    assert!(
        tip26.contains("thời gian thọ thương rút ngắn <color=Blue1>32%"),
        "{tip26}"
    );
    assert!(
        tip26.contains("Duy trì <color=Green1>300 <color=White>giây"),
        "{tip26}"
    );
    assert!(
        tip26.contains("Giãn cách xuất chiêu <color=Green1>60 <color=White>giây"),
        "{tip26}"
    );
    assert!(
        tip26.contains("Điểm Vô cụ tăng <color=Blue1>22<color=Gray> điểm"),
        "{tip26}"
    );
    assert!(
        tip26.contains("thời gian thọ thương rút ngắn <color=Blue1>50%"),
        "{tip26}"
    );

    let tip103 = format_skill_tooltip(&skills, Some(&vfs), 103, 1, 10, true).expect("skill 103");
    assert!(
        tip103.contains("sinh lực hồi phục tăng <color=Blue1>20<color=White> điểm"),
        "{tip103}"
    );
    assert!(
        tip103.contains("Phòng thủ ngoại công tăng <color=Blue1>3 <color=White>điểm"),
        "{tip103}"
    );
    assert!(
        tip103.contains("sinh lực hồi phục tăng <color=Blue1>30<color=Gray> điểm"),
        "{tip103}"
    );
    assert!(
        tip103.contains("Phòng thủ ngoại công tăng <color=Blue1>5 <color=Gray>điểm"),
        "{tip103}"
    );

    let tip104 = format_skill_tooltip(&skills, Some(&vfs), 104, 1, 10, true).expect("skill 104");
    assert!(
        tip104.contains("Lực tấn công Hộ thủ tăng <color=Blue1>7%"),
        "{tip104}"
    );
    assert!(
        tip104.contains("Sát thương Hộ thủ tăng <color=Blue1>20<color=White> điểm"),
        "{tip104}"
    );
    assert!(
        tip104.contains("Lực tấn công Hộ thủ tăng <color=Blue1>8%"),
        "{tip104}"
    );
    assert!(
        tip104.contains("Sát thương Hộ thủ tăng <color=Blue1>23<color=Gray> điểm"),
        "{tip104}"
    );

    let tip742 = format_skill_tooltip(&skills, Some(&vfs), 742, 1, 6, true).expect("skill 742");
    assert!(
        tip742.contains("Tấn công có <color=Blue1> xác suất   thuộc tính"),
        "{tip742}"
    );
    assert!(
        tip742.contains("Mọi tấn công có <color=Blue1>75% lực đánh,   hiệu quả thuộc tính đối âm"),
        "{tip742}"
    );
}
