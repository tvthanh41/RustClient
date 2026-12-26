use std::path::Path;

use jx2_combat::{
    format_skill_tooltip, format_skill_tooltip_with_context, SkillTable, SkillTooltipPlayerContext,
    SpecialStateTable,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const REAL_DISK_DIR: &str = r"D:\Games\Volam\Client-2021-Offline";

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
    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tDefaultAttrib1\tDefaultValue1\tDefaultAttrib2\tDefaultValue2\n\
        26\tKim Chung Trao\t2\t10\t10\tskill_cast_interval\t36\tskill_sub_skill1_probability\t25\n";
    let res_tsv = make_synthetic_skill_res_tsv(&[
        "26\tKim Chung Trao\tHo tro\t<color=White>Gian cach [=skill_cast_interval/18] giay\t\tTam phap phong ngu\tGold\tChiêu 1\tTang giap\t\t",
    ]);

    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    let unlearned = format_skill_tooltip(&table, None, 26, 0, 10, true).expect("tooltip");
    assert!(unlearned.contains("<color=Gold>Kim Chung Trao\tHo tro"));
    assert!(unlearned.contains("\n\n<color=White>Tam phap phong ngu"));
    assert!(unlearned.contains("\n\n<color=Red>Chưa lĩnh hội được"));
    assert!(unlearned.contains("Gian cach 2 giay"));
    assert!(!unlearned.contains("Cấp kế tiếp"));
    assert!(!unlearned.contains("(Cao nhất)"));
    assert!(unlearned.contains("* <color=Gold>Chiêu 1"), "{unlearned}");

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
        {magic="imme_life_percent_add", damage_factor_z={{1,35},{2,50}}, probability_factor_x={{1,80},{2,90}}},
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

#[test]
fn synthetic_tooltip_evaluates_calc_magic_attrib_damage_types_stats_and_prob_factors() {
    let dir = std::env::temp_dir().join("jx2_combat_tooltip_calc_magic");
    let script_dir = dir.join("script").join("skill");
    std::fs::create_dir_all(&script_dir).unwrap();
    std::fs::write(
        script_dir.join("test_calc.lua"),
        br#"SKILL = {
    SKILL_LEVEL_BASE_ATTRIB = {},
    SKILL_LEVEL_COST_ATTRIB = {},
    SKILL_LEVEL_MISSLE_ATTRIB = {},
    SKILL_MAGIC_DAMAGE_ATTRIB = {
        {
            magic="damage_life",
            damage_factor_a={{1,10},{5,10}},
            damage_factor_b={{1,20},{5,20}},
            damage_factor_c={{1,30},{5,30}},
            damage_factor_d={{1,40},{5,40}},
            damage_factor_e={{1,50},{5,50}},
            damage_factor_f={{1,50},{5,50}},
            damage_factor_x={{1,150},{5,150}},
            damage_factor_y={{1,10},{5,10}},
            damage_factor_z={{1,25},{5,25}},
            probability_factor_a={{1,20},{5,20}},
            probability_factor_c={{1,500},{5,500}},
            probability_factor_d={{1,50},{5,50}},
            probability_factor_x={{1,10},{5,10}},
        },
        {
            magic="damage_life",
            damage_factor_x={{1,100},{5,100}},
            damage_factor_z={{1,500},{5,500}},
            damage_factor_m={{1,200},{5,200}},
        },
    },
    SKILL_MAGIC_STATE_ATTRIB = {},
    SKILL_MAGIC_IMME_ATTRIB = {},
}"#,
    )
    .unwrap();

    let skills_tsv =
        b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tDamageType\tValidObject\tLvlSetScript\n\
        401\tOuterSkill\t1\t5\t5\t0\t12\t\\script\\skill\\test_calc.lua\n\
        402\tInnerSkill\t1\t5\t5\t1\t0\t\\script\\skill\\test_calc.lua\n\
        403\tFixedSkill\t1\t5\t5\t2\t0\t\\script\\skill\\test_calc.lua\n";
    let res_tsv = make_synthetic_skill_res_tsv(&[
        "401\tOuterSkill\tActive\t<color=White>D0:[=damage_0] D1:[=damage_1] P0:[=damage_0p] VO:[=skill_valid_object]\t\t\tGold\t\t\t\t",
        "402\tInnerSkill\tActive\t<color=White>D0:[=damage_0] P0:[=damage_0p]\t\t\tGold\t\t\t\t",
        "403\tFixedSkill\tActive\t<color=White>D0:[=damage_0] P0:[=damage_0p]\t\t\tGold\t\t\t\t",
    ]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);

    // effective_stats: [Str=100, Dex=100, Eng=100, Vit=100, Ins=100]
    // stat_sum = (100*10)/100 + (100*20)/100 + (100*30)/100 + (100*40)/100 + (100*50)/100 = 150
    // At lv2: (1 + 2*10/100) * 150 = 1.2 * 150 = 180
    // Outer: base_atk=110, weapon_atk=40 -> (110*150)/100 + 180 + (40*50)/100 + 25 = 165 + 180 + 20 + 25 = 390
    // Outer prob: term = (110*20)/100 + (2*500)/100 = 22 + 10 = 32; (32*50)/100 + 10 = 26
    // D1 capped by m=200: (110*100)/100 + 500 = 610 -> min(200) = 200
    let player = SkillTooltipPlayerContext {
        effective_stats: [100, 100, 100, 100, 100],
        outer_attack: (100, 120),
        inner_attack: (200, 220),
        weapon_outer_attack: (30, 50),
        weapon_inner_attack: (60, 80),
        fatal_strike: 0,
    };
    let vfs = VirtualFileSystem::new(&dir, FindFileMode::DiskFirst);

    let tip401 = format_skill_tooltip_with_context(&table, Some(&vfs), 401, 2, 5, false, &player)
        .expect("401");
    assert!(tip401.contains("D0:390 D1:200 P0:26 VO:12"), "{tip401}");

    // Inner: base_atk=210, weapon_atk=70 -> (210*150)/100 + 180 + (70*50)/100 + 25 = 315 + 180 + 35 + 25 = 555
    // Inner prob: term = (210*20)/100 + 10 = 52; (52*50)/100 + 10 = 36
    let tip402 = format_skill_tooltip_with_context(&table, Some(&vfs), 402, 2, 5, false, &player)
        .expect("402");
    assert!(tip402.contains("D0:555 P0:36"), "{tip402}");

    // Fixed: base_atk=0, weapon_atk=0 -> 0 + 180 + 0 + 25 = 205
    // Fixed prob: term = 0 + 10 = 10; (10*50)/100 + 10 = 15
    let tip403 = format_skill_tooltip_with_context(&table, Some(&vfs), 403, 2, 5, false, &player)
        .expect("403");
    assert!(tip403.contains("D0:205 P0:15"), "{tip403}");

    // Verify 0x004a0978 permutation individually: b=Vit[3], c=Dex[1], d=Eng[2], e=Ins[4]
    let perm_player = SkillTooltipPlayerContext {
        effective_stats: [100, 200, 300, 400, 500],
        ..Default::default()
    };
    // lv1: 1.1 * (10 + 400*20/100 + 200*30/100 + 300*40/100 + 500*50/100)
    // = 1.1 * (10 + 80 + 60 + 120 + 250) = 1.1 * 520 = 572; + 25 = 597
    let tip_perm =
        format_skill_tooltip_with_context(&table, Some(&vfs), 403, 1, 5, false, &perm_player)
            .expect("403 perm");
    assert!(tip_perm.contains("D0:597 "), "{tip_perm}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn synthetic_tooltip_sub_skill_owner_fatal_strike_and_zero_suppression() {
    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\t\
        DefaultAttrib1\tDefaultValue1\tDefaultAttrib2\tDefaultValue2\t\
        DefaultAttrib3\tDefaultValue3\tDefaultAttrib4\tDefaultValue4\n\
        501\tDualSub\t1\t5\t5\t\
        skill_sub_skill1_probability\t10\tskill_sub_skill1_factor\t20\t\
        skill_sub_skill2_probability\t0\tskill_sub_skill2_factor\t0\n\
        502\tOwnerSub\t1\t5\t5\t\
        skill_sub_skill1_probability\t30\tskill_sub_skill1_factor\t34\t\t\t\t\n\
        503\tChildSub\t1\t5\t5\t\t\t\t\t\t\t\t\n";
    let res_tsv = b"ID\tName\tType\tEffectDesc\tIcon\tDesc\tNameColor\t\
        SubSkill1Name\tSubSkill1Desc\tSubSkill2Name\tSubSkill2Desc\tSubSkillOwnerID\n\
        501\tDualSub\tActive\t\t\t\tGold\tSubOne\tDescOne\tSubTwo\tDescTwo\t0\n\
        503\tChildSub\tActive\t\t\t\tGold\tOnlySub\tOnlyDesc\t\t\t502\n";
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(res_tsv);

    let player = SkillTooltipPlayerContext {
        fatal_strike: 50,
        ..Default::default()
    };

    // 501: Sub2 has prob 0 -> suppressed; Sub1 has Sub2Name non-empty -> "Chiêu 1: ", 10 + 0.5*20 = 20%
    let tip501 =
        format_skill_tooltip_with_context(&table, None, 501, 1, 5, false, &player).expect("501");
    assert!(
        tip501.contains("<color=Gold>Chiêu 1: <color=Gold>SubOne<color=Blue0>"),
        "{tip501}"
    );
    assert!(
        tip501.contains("Tỷ lệ xuất hiện <color=Blue0>20%"),
        "{tip501}"
    );
    assert!(!tip501.contains("SubTwo"), "{tip501}");

    // 503: Sub2Name empty -> "* ", SubSkillOwnerID=502 -> 30 + 0.5*34 = 47%
    let tip503 =
        format_skill_tooltip_with_context(&table, None, 503, 1, 5, false, &player).expect("503");
    assert!(
        tip503.contains("<color=Gold>* <color=Gold>OnlySub<color=Blue0>"),
        "{tip503}"
    );
    assert!(
        tip503.contains("Tỷ lệ xuất hiện <color=Blue0>47%"),
        "{tip503}"
    );
}

#[test]
fn real_pak_skill_tooltips_evaluate_calc_magic_and_sub_skill_proc_rates() {
    let client_dir = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_dir.join("data");
    if !data_dir.is_dir() {
        return;
    }

    let mut vfs = VirtualFileSystem::new(REAL_DISK_DIR, FindFileMode::PakFirst);
    for pak_name in ["settings.pak", "script.pak", "update_c.pak", "shiina.pak"] {
        let pak_path = data_dir.join(pak_name);
        if pak_path.is_file() {
            let archive = PakArchive::open(&pak_path).expect("open pak");
            vfs.add_package(archive);
        }
    }

    let skills = SkillTable::from_vfs(&vfs).expect("load skills.txt");

    // ID 105: Thông Tý Quyền lv5 -> SubSkillOwnerID 334, outer_attack (100,120), fatal_strike 50
    let player_105 = SkillTooltipPlayerContext {
        outer_attack: (100, 120),
        fatal_strike: 50,
        ..Default::default()
    };
    let tip105 =
        format_skill_tooltip_with_context(&skills, Some(&vfs), 105, 5, 5, false, &player_105)
            .expect("skill 105");
    assert!(
        tip105.contains("Lực tấn công cơ bản <color=Blue1>165"),
        "{tip105}"
    );
    assert!(tip105.contains("* <color=Gold>Tí Tảo Tứ Hải"), "{tip105}");
    assert!(
        tip105.contains("Tỷ lệ xuất hiện <color=Blue0>47%"),
        "{tip105}"
    );

    // ID 112: Túy Quyền lv1 -> damage_1p (damage_knockback) probability_factor_x = {{1,40},{7,100}}
    let tip112 =
        format_skill_tooltip_with_context(&skills, Some(&vfs), 112, 1, 10, false, &player_105)
            .expect("skill 112");
    assert!(!tip112.contains("[="), "{tip112}");
    assert!(tip112.contains("<color=Blue0>40%<color=White>"), "{tip112}");
    assert!(
        !tip112.contains("<color=Blue0>100%<color=White>"),
        "{tip112}"
    );

    // ID 742: Huyễn Thần quyết sub-skill gating and proc scaling across lv1, lv3, lv6
    let tip742_lv1 = format_skill_tooltip(&skills, Some(&vfs), 742, 1, 6, false).expect("742 lv1");
    assert!(!tip742_lv1.contains("Tỷ lệ xuất hiện"), "{tip742_lv1}");

    let tip742_lv3 = format_skill_tooltip(&skills, Some(&vfs), 742, 3, 6, false).expect("742 lv3");
    assert!(tip742_lv3.contains("Chiêu 1: "), "{tip742_lv3}");
    assert!(
        tip742_lv3.contains("Tỷ lệ xuất hiện <color=Blue0>8%"),
        "{tip742_lv3}"
    );
    assert!(tip742_lv3.contains("Chiêu 2: "), "{tip742_lv3}");
    assert!(
        tip742_lv3.contains("Tỷ lệ xuất hiện <color=Blue0>2%"),
        "{tip742_lv3}"
    );

    let tip742_lv6 = format_skill_tooltip(&skills, Some(&vfs), 742, 6, 6, false).expect("742 lv6");
    assert!(tip742_lv6.contains("Chiêu 1: "), "{tip742_lv6}");
    assert!(
        tip742_lv6.contains("Tỷ lệ xuất hiện <color=Blue0>15%"),
        "{tip742_lv6}"
    );
    assert!(tip742_lv6.contains("Chiêu 2: "), "{tip742_lv6}");
    assert!(
        tip742_lv6.contains("Tỷ lệ xuất hiện <color=Blue0>5%"),
        "{tip742_lv6}"
    );
}

#[test]
fn special_state_ss_tokens_resolve_duration_value_prob_and_enhance_bitmask() {
    let dir = std::env::temp_dir().join("jx2_combat_tooltip_special_state");
    let script_dir = dir.join("script").join("skill");
    std::fs::create_dir_all(&script_dir).unwrap();

    let packed_0: i32 = (150 << 16) | 1;
    let packed_1: i32 = (200 << 16) | 2;
    let packed_2: i32 = 150 << 16; // state_id == 0

    std::fs::write(
        script_dir.join("test_special_state.lua"),
        format!(
            r#"SKILL = {{
    SKILL_LEVEL_BASE_ATTRIB = {{}},
    SKILL_LEVEL_COST_ATTRIB = {{}},
    SKILL_LEVEL_MISSLE_ATTRIB = {{}},
    SKILL_MAGIC_DAMAGE_ATTRIB = {{}},
    SKILL_MAGIC_STATE_ATTRIB = {{
        {{magic="state_special_a", damage_factor_z={{{{1,{packed_0}}},{{5,{packed_0}}}}}}},
        {{magic="state_special_b", damage_factor_z={{{{1,{packed_1}}},{{5,{packed_1}}}}}}},
        {{magic="state_special_zero", damage_factor_z={{{{1,{packed_2}}},{{5,{packed_2}}}}}}},
    }},
    SKILL_MAGIC_IMME_ATTRIB = {{}},
}}"#
        ),
    )
    .unwrap();

    let ss_tsv = concat!(
        "AttributeCount\tEventType\tTargetType\tTime\tTimeEnhance\t",
        "Attribute_0\tValue_0\tProbability_0\tEnhance_0\t",
        "Attribute_1\tValue_1\tProbability_1\tEnhance_1\t",
        "Attribute_2\tValue_2\tProbability_2\tEnhance_2\t",
        "Attribute_3\tValue_3\tProbability_3\tEnhance_3\t",
        "Attribute_4\tValue_4\tProbability_4\tEnhance_4\r\n",
        "5\tlife_damage_2_magic\t\t10\t1\t",
        "attr_a\t200\t40\t3\t",
        "attr_b\t196708\t\t4\t",
        "attr_c\t131127\t0\t8\t",
        "attr_d\t77\t20\t1\t",
        "attr_e\t120\t25\t2\r\n",
        "0\ton_hit\t1\t12\t\t",
        "\t\t\t\t",
        "\t\t\t\t",
        "\t\t\t\t",
        "\t\t\t\t",
        "\t\t\t\r\n",
    );
    let special_states = SpecialStateTable::parse_raw_bytes(ss_tsv.as_bytes());
    let entry1 = special_states.get(1).expect("state 1");
    assert_eq!(entry1.event_type, "life_damage_2_magic");
    assert_eq!(entry1.target_type, 0);
    assert_eq!(entry1.attribs[0].attribute, "attr_a");
    assert_eq!(special_states.resolve_attribute(1, 150, 3), Some((77, 30)));
    assert_eq!(special_states.resolve_attribute(1, 150, 4), Some((180, 25)));
    assert_eq!(special_states.resolve_attribute(1, 150, 5), None);

    let skills_tsv = b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tLvlSetScript\n\
        601\tSpecialStateSkill\t1\t5\t5\t\\script\\skill\\test_special_state.lua\n";
    let res_tsv = make_synthetic_skill_res_tsv(&["601\tSpecialStateSkill\tActive\t\
         <color=White>T0:[=state_0&ss_t] V0:[=state_0&ss_0] P0:[=state_0&ss_0p] \
         V1:[=state_0&ss_1] V2:[=state_0&ss_2] V3:[=state_0&ss_3] \
         V4:[=state_0&ss_4] P4:[=state_0&ss_4p] \
         T1:[=state_1&ss_t] Z2:[=state_2&ss_0] OOR:[=state_0&ss_9]\t\t\tWhite\t\t\t\t"]);
    let mut table = SkillTable::parse(skills_tsv);
    table.load_skill_res_bytes(&res_tsv);
    table.set_special_states(special_states);

    let vfs = VirtualFileSystem::new(&dir, FindFileMode::DiskFirst);
    let tip = format_skill_tooltip(&table, Some(&vfs), 601, 1, 5, false).expect("tooltip");
    assert!(
        tip.contains("T0:15 V0:300 P0:60 V1:196758 V2:196663 V3:77 V4:180 P4:25 T1:12 Z2:0 OOR:0"),
        "tip={tip}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
