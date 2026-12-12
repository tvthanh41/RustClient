use jx2_combat::{
    eval_link, resolve_level_from_script, CombatError, CurveKind, CurvePoint, SkillCombatRow,
    SkillDef,
};

const SKILL_1_SCRIPT: &[u8] = br#"--Skill 1: Normal Attack
Include("\\script\\skill\\skillfunctions.lua")

SKILL = {
	SKILL_LEVEL_BASE_ATTRIB =
	{
	},
	SKILL_LEVEL_COST_ATTRIB =
	{
	},
	SKILL_LEVEL_MISSLE_ATTRIB =
	{
	{"missle_damage_interval",{{1,-1},{7,-1}}},
	},
	SKILL_MAGIC_DAMAGE_ATTRIB =
	{
	{magic="damage_life",
	damage_factor_x={{1,100},{2,100}},
	}
	},
	SKILL_MAGIC_STATE_ATTRIB =
	{
	},
	SKILL_MAGIC_IMME_ATTRIB =
	{
	},
}
"#;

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
	{magic="state_vertigo_immune",
	damage_factor_z={{1,10},{10,30}},
	damage_factor_m={{1,30},{10,30}},
	},
	{magic="state_physic_damage_rebound",
	damage_factor_z={{1,10},{10,10}},
	},
	{magic="state_magic_damage_rebound",
	damage_factor_z={{1,10},{10,10}},
	},
	},
	SKILL_MAGIC_IMME_ATTRIB =
	{
	},
}
"#;

fn find_attr(attrs: &[(String, i32)], key: &str) -> Option<i32> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
}

#[test]
fn skill_26_fixture_resolves_exact_levels() {
    let def = SkillDef {
        id: 26,
        skill_type: 2,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow {
        default_attribs: vec![("skill_interrupt_rate".to_string(), 10)],
        ..SkillCombatRow::default()
    };

    for (level, expected_mana) in [(1, 5), (6, 6), (10, 8)] {
        let data = resolve_level_from_script(26, level, &def, &row, Some(SKILL_26_SCRIPT)).unwrap();
        assert_eq!(
            find_attr(&data.cost_attribs, "cost_mana_point"),
            Some(expected_mana)
        );
        assert_eq!(
            find_attr(&data.base_attribs, "skill_effect_persist_time"),
            Some(180)
        );
        assert_eq!(
            find_attr(&data.base_attribs, "skill_display_persist_time"),
            Some(180)
        );
        assert_eq!(
            find_attr(&data.base_attribs, "skill_interrupt_rate"),
            Some(10)
        );
    }

    for (level, expected_prob) in [(4, 0), (5, 8), (7, 10), (10, 15)] {
        let data = resolve_level_from_script(26, level, &def, &row, Some(SKILL_26_SCRIPT)).unwrap();
        assert_eq!(
            find_attr(&data.base_attribs, "skill_sub_skill1_probability"),
            Some(expected_prob)
        );
    }

    let lv6 = resolve_level_from_script(26, 6, &def, &row, Some(SKILL_26_SCRIPT)).unwrap();
    assert_eq!(lv6.magic_state.len(), 4);
    assert_eq!(lv6.magic_state[0].magic, "state_o_defence_point_add");
    assert_eq!(
        find_attr(&lv6.magic_state[0].damage_factors, "damage_factor_b"),
        Some(50)
    );
    assert_eq!(
        find_attr(
            &lv6.magic_state[0].probability_factors,
            "probability_factor_d"
        ),
        Some(100)
    );
    assert_eq!(
        find_attr(
            &lv6.magic_state[0].probability_factors,
            "probability_factor_x"
        ),
        Some(100)
    );
}

#[test]
fn skill_1_fixture_preserves_default_attrib_and_empty_cost() {
    let def = SkillDef {
        id: 1,
        skill_type: -1,
        style1: 0,
        route: 0,
        max_level: 1,
        max_expand_level: 1,
    };
    let row = SkillCombatRow {
        use_range: 96,
        burst_time: 17,
        missile_id: 74,
        default_attribs: vec![("skill_interrupt_rate".to_string(), 10)],
        ..SkillCombatRow::default()
    };

    let data = resolve_level_from_script(1, 1, &def, &row, Some(SKILL_1_SCRIPT)).unwrap();
    assert_eq!(
        find_attr(&data.base_attribs, "skill_interrupt_rate"),
        Some(10)
    );
    assert_eq!(
        find_attr(&data.missile_attribs, "missle_damage_interval"),
        Some(-1)
    );
    assert!(data.cost_attribs.is_empty());
    assert_eq!(data.magic_damage.len(), 1);
    assert_eq!(data.magic_damage[0].magic, "damage_life");
    assert_eq!(
        find_attr(&data.magic_damage[0].damage_factors, "damage_factor_x"),
        Some(100)
    );
}

#[test]
fn script_overrides_matching_default_attrib_key() {
    let def = SkillDef {
        id: 77,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow {
        default_attribs: vec![
            ("skill_interrupt_rate".to_string(), 10),
            ("cost_mana_point".to_string(), 99),
            ("missle_speed".to_string(), 15),
        ],
        ..SkillCombatRow::default()
    };
    let script = br#"
SKILL = {
    SKILL_LEVEL_COST_ATTRIB = { {"cost_mana_point", {{1, 5}, {10, 8}}} },
}
"#;

    let data = resolve_level_from_script(77, 1, &def, &row, Some(script)).unwrap();
    assert_eq!(
        find_attr(&data.base_attribs, "skill_interrupt_rate"),
        Some(10)
    );
    assert_eq!(find_attr(&data.cost_attribs, "cost_mana_point"), Some(5));
    assert_eq!(find_attr(&data.missile_attribs, "missle_speed"), Some(15));
}

#[test]
fn eval_link_handles_line_conic_clamping_and_short_points() {
    assert_eq!(eval_link(1, &[]), -1);
    assert_eq!(
        eval_link(
            1,
            &[CurvePoint {
                level: 1,
                value: 42,
                curve: CurveKind::Line
            }]
        ),
        -1
    );

    let line_pts = [
        CurvePoint {
            level: 2,
            value: 10,
            curve: CurveKind::Line,
        },
        CurvePoint {
            level: 6,
            value: 20,
            curve: CurveKind::Line,
        },
    ];
    // Below lower bound uses first pair with first point's curve.
    assert_eq!(eval_link(0, &line_pts), 5);
    // Inside pair with floor truncation: (20-10)*(3-2)/(6-2)+10 = 12.5 -> 12
    assert_eq!(eval_link(3, &line_pts), 12);
    // Above upper bound uses last pair with last point's curve.
    assert_eq!(eval_link(10, &line_pts), 30);

    let conic_pts = [
        CurvePoint {
            level: 1,
            value: 10,
            curve: CurveKind::Line,
        },
        CurvePoint {
            level: 5,
            value: 130,
            curve: CurveKind::Conic,
        },
    ];
    assert_eq!(eval_link(1, &conic_pts), 10);
    assert_eq!(eval_link(3, &conic_pts), 50);
    assert_eq!(eval_link(5, &conic_pts), 130);
    assert_eq!(eval_link(6, &conic_pts), 185);
    // Lower extrapolation uses points[0].curve (Line): (130-10)*(0-1)/(5-1)+10 = -20.
    assert_eq!(eval_link(0, &conic_pts), -20);

    // Negative x1/x2 in Conic returns 0 per skillfunctions.lua.
    let neg_conic = [
        CurvePoint {
            level: -1,
            value: 10,
            curve: CurveKind::Conic,
        },
        CurvePoint {
            level: 5,
            value: 130,
            curve: CurveKind::Conic,
        },
    ];
    assert_eq!(eval_link(2, &neg_conic), 0);
}

#[test]
fn gbk_comments_and_strings_parse_without_utf8_failure() {
    let def = SkillDef {
        id: 500,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();
    // Includes GBK bytes in line comments and a GBK trail byte 0x5C (`\`) inside a string literal.
    let mut script = Vec::new();
    script.extend_from_slice(b"--\xbc\xbc\xc4\xdc: \xbd\xf0\xd6\xd3\xd5\xd6\n");
    script.extend_from_slice(b"Include(\"\\script\\skill\\skillfunctions.lua\")\n");
    script.extend_from_slice(b"SKILL = {\n");
    script.extend_from_slice(b"  SKILL_LEVEL_BASE_ATTRIB = {\n");
    script.extend_from_slice(b"    {\"skill_use_range\", {{1, 100}, {10, 200}}},\n");
    script.extend_from_slice(b"  },\n");
    script.extend_from_slice(b"  SKILL_MAGIC_DAMAGE_ATTRIB = {\n");
    script.extend_from_slice(
        b"    {magic=\"\x81\\damage\", damage_factor_x={{1, 120}, {10, 120}}},\n",
    );
    script.extend_from_slice(b"  },\n");
    script.extend_from_slice(b"}\n");

    let data = resolve_level_from_script(500, 1, &def, &row, Some(&script)).unwrap();
    assert_eq!(find_attr(&data.base_attribs, "skill_use_range"), Some(100));
    assert_eq!(data.magic_damage.len(), 1);
    assert_eq!(
        find_attr(&data.magic_damage[0].damage_factors, "damage_factor_x"),
        Some(120)
    );
}

#[test]
fn rejects_procedural_script_missing_skill_table_and_invalid_levels() {
    let def = SkillDef {
        id: 26,
        skill_type: 2,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow {
        lvl_set_script_raw: b"\\script\\skill\\custom.lua".to_vec(),
        ..SkillCombatRow::default()
    };

    let err_zero = resolve_level_from_script(26, 0, &def, &row, Some(SKILL_26_SCRIPT)).unwrap_err();
    assert!(matches!(
        err_zero,
        CombatError::InvalidSkillLevel {
            skill_id: 26,
            level: 0
        }
    ));

    let err_over =
        resolve_level_from_script(26, 11, &def, &row, Some(SKILL_26_SCRIPT)).unwrap_err();
    assert!(matches!(
        err_over,
        CombatError::InvalidSkillLevel {
            skill_id: 26,
            level: 11
        }
    ));

    let procedural = br#"
function GetSkillLevelData(sType, nIndex, nLevel)
    return -1
end
"#;
    let err_proc = resolve_level_from_script(26, 1, &def, &row, Some(procedural)).unwrap_err();
    assert!(matches!(
        err_proc,
        CombatError::UnsupportedSkillScript { skill_id: 26, .. }
    ));

    let missing_skill = br#"
Include("\\script\\skill\\skillfunctions.lua")
-- no SKILL table
"#;
    let err_missing =
        resolve_level_from_script(26, 1, &def, &row, Some(missing_skill)).unwrap_err();
    assert!(matches!(
        err_missing,
        CombatError::UnsupportedSkillScript { skill_id: 26, .. }
    ));
}

#[test]
fn none_script_bytes_respects_lvl_set_script_raw() {
    let def = SkillDef {
        id: 88,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };

    let empty_script_row = SkillCombatRow {
        lvl_set_script_raw: Vec::new(),
        default_attribs: vec![
            ("skill_interrupt_rate".to_string(), 10),
            ("cost_mana_point".to_string(), 5),
            ("missle_speed".to_string(), 20),
        ],
        ..SkillCombatRow::default()
    };
    let data = resolve_level_from_script(88, 1, &def, &empty_script_row, None).unwrap();
    assert_eq!(
        find_attr(&data.base_attribs, "skill_interrupt_rate"),
        Some(10)
    );
    assert_eq!(find_attr(&data.cost_attribs, "cost_mana_point"), Some(5));
    assert_eq!(find_attr(&data.missile_attribs, "missle_speed"), Some(20));
    assert!(data.magic_damage.is_empty());
    assert!(data.magic_state.is_empty());
    assert!(data.magic_imme.is_empty());

    let non_empty_script_row = SkillCombatRow {
        lvl_set_script_raw: b"\\script\\skill\\custom.lua".to_vec(),
        ..empty_script_row
    };
    let err = resolve_level_from_script(88, 1, &def, &non_empty_script_row, None).unwrap_err();
    assert!(matches!(
        err,
        CombatError::UnsupportedSkillScript { skill_id: 88, .. }
    ));
}

#[test]
fn rejects_unknown_magic_factor_keys() {
    let def = SkillDef {
        id: 89,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();

    let unknown_dmg = br#"
SKILL = {
    SKILL_MAGIC_DAMAGE_ATTRIB = {
        {magic="damage_life", damage_factor_q={{1, 10}, {10, 20}}},
    },
}
"#;
    let err_dmg = resolve_level_from_script(89, 1, &def, &row, Some(unknown_dmg)).unwrap_err();
    match err_dmg {
        CombatError::UnsupportedSkillScript { skill_id, reason } => {
            assert_eq!(skill_id, 89);
            assert!(
                reason.contains("damage_factor_q"),
                "unexpected reason: {reason}"
            );
        }
        other => panic!("expected UnsupportedSkillScript, got {other:?}"),
    }

    let unknown_prob = br#"
SKILL = {
    SKILL_MAGIC_STATE_ATTRIB = {
        {magic="state_slow", probability_factor_z={{1, 10}, {10, 20}}},
    },
}
"#;
    let err_prob = resolve_level_from_script(89, 1, &def, &row, Some(unknown_prob)).unwrap_err();
    match err_prob {
        CombatError::UnsupportedSkillScript { skill_id, reason } => {
            assert_eq!(skill_id, 89);
            assert!(
                reason.contains("probability_factor_z"),
                "unexpected reason: {reason}"
            );
        }
        other => panic!("expected UnsupportedSkillScript, got {other:?}"),
    }
}

#[test]
fn procedural_get_skill_level_data_with_lua_operators_reports_procedural_reason() {
    let def = SkillDef {
        id: 90,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();

    let procedural_with_ops = br#"
SKILL = {
    SKILL_LEVEL_BASE_ATTRIB = {},
}
function GetSkillLevelData(sType, nIndex, nLevel)
    if sType == "a" .. "b" and nLevel * 2 / 1 > 0 and nIndex[1].x < 5 then
        return 1
    end
    return 0
end
"#;
    let err = resolve_level_from_script(90, 1, &def, &row, Some(procedural_with_ops)).unwrap_err();
    match err {
        CombatError::UnsupportedSkillScript { skill_id, reason } => {
            assert_eq!(skill_id, 90);
            assert!(
                reason.contains("GetSkillLevelData"),
                "expected procedural GetSkillLevelData reason, got: {reason}"
            );
        }
        other => panic!("expected UnsupportedSkillScript, got {other:?}"),
    }

    // Mentioning `function GetSkillLevelData` inside comments or strings must not trigger rejection.
    let commented = br#"
-- function GetSkillLevelData(sType, nIndex, nLevel)
--[[ function GetSkillLevelData ]]
SKILL = {
    SKILL_MAGIC_DAMAGE_ATTRIB = {
        {magic="function GetSkillLevelData", damage_factor_x={{1, 50}, {2, 50}}},
    },
}
"#;
    let ok = resolve_level_from_script(90, 1, &def, &row, Some(commented)).unwrap();
    assert_eq!(ok.magic_damage.len(), 1);
}

#[test]
fn skill_table_parses_limits_lr_selectability_and_default_normal_skills() {
    let tsv = b"ID\tName\tType\tWeaponLimit\tHorseLimit\tCastInCity\tCastInLeftKey\n\
1\tUnarmed\t-1\t32768\t1\t0\t1\n\
2\tGloves\t-1\t1\t1\t0\t1\n\
103\tPassive\t3\t1\t0\t1\t0\n\
105\tRightOnlyCity\t1\t1\t1\t1\t0\n\
107\tCaiBangFist\t1\t1\t1\t0\t1\n\
113\tRightOnlyNoCity\t1\t1\t1\t0\t0\n";

    let table = jx2_combat::SkillTable::parse(tsv);

    let row1 = table.combat_row(1).expect("ID 1");
    assert_eq!(row1.weapon_limit, 32768);
    assert_eq!(row1.horse_limit, 1);
    assert!(!row1.cast_in_city);
    assert!(row1.cast_in_left_key);
    assert!(!table.cast_in_city(1));
    assert_eq!(table.default_normal_skill_for_weapon(None), 1);
    assert!(!table.is_left_selectable(1));
    assert!(!table.is_right_selectable(1));

    let row2 = table.combat_row(2).expect("ID 2");
    assert_eq!(row2.weapon_limit, 1);
    assert_eq!(row2.horse_limit, 1);
    assert!(!row2.cast_in_city);
    assert!(row2.cast_in_left_key);
    assert_eq!(table.default_normal_skill_for_weapon(Some(0)), 2);
    assert_eq!(table.default_normal_skill_for_weapon(Some(5)), 1);
    assert_eq!(table.default_normal_skill_for_weapon(Some(99)), 1);

    let row107 = table.combat_row(107).expect("ID 107");
    assert!(table.is_left_selectable(107));
    assert!(table.is_right_selectable(107));
    assert_eq!(row107.horse_limit, 1);
    assert_eq!(row107.weapon_limit, 1);
    assert!(!row107.cast_in_city);
    assert!(!table.cast_in_city(107));

    assert!(table.cast_in_city(105));
    assert!(!table.is_left_selectable(105));
    assert!(table.is_right_selectable(105));

    assert!(!table.is_left_selectable(113));
    assert!(table.is_right_selectable(113));

    assert!(!table.is_left_selectable(103));
    assert!(!table.is_right_selectable(103));
}

#[test]
fn skill_combat_row_default_allows_all_weapons_foot_and_city_casts() {
    let row = SkillCombatRow::default();
    assert_eq!(row.weapon_limit, -1);
    assert_eq!(row.horse_limit, 0);
    assert!(row.cast_in_city);
    assert!(!row.cast_in_left_key);
}

#[test]
fn skill_table_loads_signed_route_alongside_style1() {
    let raw = b"ID\tType\tStyle1\tRoute\tMaxLevel\tMaxExpandLevel\r\n\
30235\t20\t2\t11\t10\t10\r\n\
30236\t3\t14\t-1\t10\t10\r\n\
30237\t20\t3\t\t10\t15\r\n";
    let table = jx2_combat::SkillTable::parse(raw);
    let s1 = table.get(30235).expect("30235");
    assert_eq!((s1.skill_type, s1.style1, s1.route), (20, 2, 11));
    let s2 = table.get(30236).expect("30236");
    assert_eq!((s2.skill_type, s2.style1, s2.route), (3, 14, -1));
    let s3 = table.get(30237).expect("30237");
    assert_eq!((s3.skill_type, s3.style1, s3.route), (20, 3, 0));
}
