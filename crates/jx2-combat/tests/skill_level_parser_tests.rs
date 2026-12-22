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
    let empty_proc = resolve_level_from_script(26, 1, &def, &row, Some(procedural)).unwrap();
    assert!(empty_proc.base_attribs.is_empty());
    assert!(empty_proc.cost_attribs.is_empty());
    assert!(empty_proc.magic_damage.is_empty());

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

#[test]
fn procedural_get_skill_level_data_evaluates_subset_and_rejects_os_callbacks() {
    let def = SkillDef {
        id: 777,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();

    let script = br#"
Include("\\script\\skill\\skillfunctions.lua")

SKILL_POINTS = {
    mana = {{1, 10}, {10, 55, Conic}},
    range = {{1, 120}, {10, 300, Line}},
}

local function bonus_sum(nLevel)
    local total = 0
    for i = 1, 3 do
        if i <= nLevel then
            total = total + i
        end
    end
    return total
end

function GetSkillLevelData(sType, nIndex, nLevel)
    local suffix = "point"
    if sType == "SKILL_LEVEL_BASE_ATTRIB" then
        if nIndex == 1 then
            local r = math.floor(Link(nLevel, SKILL_POINTS.range))
            return "skill_use_range," .. tostring(math.max(r, 100))
        end
        return -1
    elseif sType == "SKILL_LEVEL_COST_ATTRIB" then
        if nIndex == 1 then
            local val = floor(Link(nLevel, SKILL_POINTS.mana)) + bonus_sum(nLevel)
            return format("cost_mana_%s,%d", suffix, val)
        end
        return -1
    elseif sType == "SKILL_LEVEL_MISSLE_ATTRIB" then
        if nIndex == 1 then
            return "missle_speed," .. tostring(10 + mod(nLevel, 3) * 2)
        end
        return -1
    elseif sType == "SKILL_MAGIC_DAMAGE_ATTRIB" then
        if nIndex == 1 then
            local x = 100 + nLevel * 10
            return format("damage_life,,,,,,,%d,,,,,", x)
        end
        return -1
    end
    return -1
end
"#;

    let lv1 = resolve_level_from_script(777, 1, &def, &row, Some(script)).unwrap();
    assert_eq!(find_attr(&lv1.base_attribs, "skill_use_range"), Some(120));
    assert_eq!(find_attr(&lv1.cost_attribs, "cost_mana_point"), Some(11));
    assert_eq!(find_attr(&lv1.missile_attribs, "missle_speed"), Some(12));
    assert_eq!(lv1.magic_damage.len(), 1);
    assert_eq!(lv1.magic_damage[0].magic, "damage_life");
    assert_eq!(
        find_attr(&lv1.magic_damage[0].damage_factors, "damage_factor_m"),
        Some(110)
    );

    let lv5 = resolve_level_from_script(777, 5, &def, &row, Some(script)).unwrap();
    assert_eq!(find_attr(&lv5.base_attribs, "skill_use_range"), Some(200));
    assert_eq!(find_attr(&lv5.cost_attribs, "cost_mana_point"), Some(26));
    assert_eq!(find_attr(&lv5.missile_attribs, "missle_speed"), Some(14));

    // OS / C callback must still fail with UnsupportedSkillScript.
    let os_script = br#"
function GetSkillLevelData(sType, nIndex, nLevel)
    os.execute("whoami")
    return -1
end
"#;
    let err = resolve_level_from_script(777, 1, &def, &row, Some(os_script)).unwrap_err();
    assert!(matches!(
        err,
        CombatError::UnsupportedSkillScript { skill_id: 777, .. }
    ));
}

#[test]
fn parses_move_type_stop_when_move_effect_radius_series_poison_and_resolves_chains() {
    let tsv = concat!(
        "ID\tType\tSeries\tMoveType\tPoisonFlag\tMissleStopWhenMove\tEffectRadius\t",
        "NextSkillID\tNextSkillWaitTime\tFollowingSkillID\tFollowingSkillBurstMode\tFollowingSkillTargetType\t",
        "SubSkill1ID\tSubSkill2ID\n",
        "10\t1\t2\t0\t1\t1\t96\t11\t6\t12\t1\t2\t13\t14\n",
        "11\t1\t2\t30\t0\t0\t128\t15\t9\t0\t0\t0\t0\t0\n",
        "15\t1\t2\t0\t0\t0\t0\t10\t3\t0\t0\t0\t0\t0\n",
    );
    let table = jx2_combat::SkillTable::parse(tsv.as_bytes());
    let row10 = table.combat_row(10).unwrap();
    assert_eq!(row10.series, 2);
    assert_eq!(row10.move_type, 0);
    assert!(!row10.follow_launcher());
    assert_eq!(row10.poison_flag, 1);
    assert!(row10.missle_stop_when_move);
    assert_eq!(row10.effect_radius, 96);

    let row11 = table.combat_row(11).unwrap();
    assert_eq!(row11.move_type, 30);
    assert!(row11.follow_launcher());
    assert!(!row11.missle_stop_when_move);

    // Cycle-safe NextSkillID chain from 10 -> 11 -> 15 (does not loop back to 10).
    let chain = table.resolve_skill_chain(10).unwrap();
    assert_eq!(chain.root_skill_id, 10);
    assert_eq!(
        chain.next_chain,
        vec![
            jx2_combat::SkillChainStep {
                skill_id: 11,
                wait_time: 6
            },
            jx2_combat::SkillChainStep {
                skill_id: 15,
                wait_time: 9
            },
        ]
    );
    assert_eq!(
        chain.following_skill,
        Some(jx2_combat::FollowingSkillLink {
            skill_id: 12,
            burst_mode: 1,
            target_type: 2,
        })
    );
    assert_eq!(chain.sub_skills, vec![13, 14]);

    // Reverse lookups.
    assert_eq!(table.skills_chaining_to(11), vec![10]);
    assert_eq!(table.skills_chaining_to(12), vec![10]);
    assert_eq!(table.owner_skill_ids(13), vec![10]);
    assert_eq!(table.owner_skill_ids(14), vec![10]);
    assert_eq!(table.skills_chaining_to(10), vec![15]);
}

#[test]
fn all_present_pak_skill_scripts_resolve_without_unsupported_error() {
    let data_dir = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    if !data_dir.is_dir() {
        return;
    }
    let mut vfs = jx2_vfs::VirtualFileSystem::new(
        data_dir.parent().unwrap(),
        jx2_vfs::FindFileMode::PakFirst,
    );
    for pak in [
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "script.pak",
    ] {
        let p = data_dir.join(pak);
        if p.is_file() {
            if let Ok(arc) = jx2_vfs::PakArchive::open(&p) {
                vfs.add_package(arc);
            }
        }
    }
    let table = jx2_combat::SkillTable::from_vfs(&vfs).expect("load SkillTable from PAKs");
    let mut checked = 0usize;
    for id in 1..=u16::MAX {
        let Some(def) = table.get(id) else {
            continue;
        };
        let Some(row) = table.combat_row(id) else {
            continue;
        };
        if row.lvl_set_script_raw.is_empty() {
            continue;
        }
        let Ok(script_bytes) =
            jx2_combat::data::skill_def::read_script_bytes(&vfs, &row.lvl_set_script_raw)
        else {
            continue;
        };
        let level = (def.max_level.clamp(1, 20)) as u8;
        let res = resolve_level_from_script(id, level, def, row, Some(&script_bytes));
        assert!(
            res.is_ok(),
            "skill {id} LvlSetScript failed: {:?}",
            res.unwrap_err()
        );
        checked += 1;
    }
    assert!(
        checked > 1000,
        "expected >1000 PAK skill scripts, checked {checked}"
    );
}

#[test]
fn procedural_lua_supports_sci_notation_pow_precedence_and_assignment_detection() {
    let def = SkillDef {
        id: 778,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();

    let script = br#"
GetSkillLevelData = function(sType, nIndex, nLevel)
    if sType == "SKILL_LEVEL_BASE_ATTRIB" then
        if nIndex == 1 then
            -- 1e3 * 1.5e-2 = 15; -2^2 = -4 => 15 + (-4) = 11
            local v = 1e3 * 1.5e-2 + -2^2 + nLevel
            return "skill_use_range," .. tostring(floor(v))
        end
        return -1
    elseif sType == "SKILL_LEVEL_COST_ATTRIB" then
        if nIndex == 1 then
            local p = -2^2 + 2^1E+1
            return "cost_mana_point," .. tostring(floor(p))
        end
        return -1
    end
    return -1
end
"#;
    let lv1 = resolve_level_from_script(778, 1, &def, &row, Some(script)).unwrap();
    assert_eq!(find_attr(&lv1.base_attribs, "skill_use_range"), Some(12));
    // -2^2 + 2^10 = -4 + 1024 = 1020
    assert_eq!(find_attr(&lv1.cost_attribs, "cost_mana_point"), Some(1020));

    // `local function GetSkillLevelData` must NOT trigger the procedural evaluator.
    let local_fn_script = br#"
local function GetSkillLevelData()
    return -1
end
SKILL = {
    SKILL_LEVEL_BASE_ATTRIB = {},
}
"#;
    let err = resolve_level_from_script(778, 1, &def, &row, Some(local_fn_script)).unwrap_err();
    assert!(matches!(
        err,
        CombatError::UnsupportedSkillScript { skill_id: 778, .. }
    ));
}

#[test]
fn procedural_script_includes_skillfunctions_via_vfs_and_supports_lua4_syntax() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp_root = std::env::temp_dir().join(format!("jx2_proc_vfs_{unique}"));
    let sf_dir = temp_root.join("script").join("skill");
    std::fs::create_dir_all(&sf_dir).unwrap();
    std::fs::write(
        sf_dir.join("skillfunctions.lua"),
        br#"
function CalcScale(base, lvl)
    return base * lvl
end
"#,
    )
    .unwrap();

    let vfs = jx2_vfs::VirtualFileSystem::new(&temp_root, jx2_vfs::FindFileMode::DiskFirst);
    let def = SkillDef {
        id: 779,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();
    let script = br#"
Include("\\script\\skill\\skillfunctions.lua")

local function make_adder(bias)
    return function(x)
        return x + %bias
    end
end

local Counter = { base = 10 }
function Counter:total(tbl)
    local sum = self.base
    for k, v in tbl do
        sum = sum + v
    end
    return sum
end

function GetSkillLevelData(sType, nIndex, nLevel)
    if sType == "SKILL_LEVEL_BASE_ATTRIB" and nIndex == 1 then
        local add5 = make_adder(5)
        local r = add5(CalcScale(20, nLevel))
        return "skill_use_range," .. tostring(r)
    elseif sType == "SKILL_LEVEL_COST_ATTRIB" and nIndex == 1 then
        local c = Counter:total({ a = 3, b = nLevel * 2 })
        return "cost_mana_point," .. tostring(c)
    end
    return -1
end
"#;

    let res = jx2_combat::resolve_level_from_script_with_vfs(
        779,
        3,
        &def,
        &row,
        Some(script),
        Some(&vfs),
    )
    .expect("procedural script with VFS Include and Lua 4.0 syntax should succeed");
    let _ = std::fs::remove_dir_all(&temp_root);

    assert_eq!(find_attr(&res.base_attribs, "skill_use_range"), Some(65));
    assert_eq!(find_attr(&res.cost_attribs, "cost_mana_point"), Some(19));
}

#[test]
fn procedural_script_uses_fallback_link_line_conic_when_vfs_is_none() {
    let def = SkillDef {
        id: 780,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    };
    let row = SkillCombatRow::default();
    let script = br#"
Include("\\script\\skill\\skillfunctions.lua")

function GetSkillLevelData(sType, nIndex, nLevel)
    if sType == "SKILL_LEVEL_BASE_ATTRIB" and nIndex == 1 then
        local r = floor(Link(nLevel, {{1, 10}, {5, 50}}))
        local clamped = min(max(r, 1), 100)
        return Param2String("skill_use_range", clamped)
    elseif sType == "SKILL_LEVEL_COST_ATTRIB" and nIndex == 1 then
        local c = floor(Conic(nLevel, 1, 10, 5, 34))
        return Param2String("cost_mana_point", c)
    end
    return -1
end
"#;

    let res =
        jx2_combat::resolve_level_from_script_with_vfs(780, 3, &def, &row, Some(script), None)
            .expect("procedural script should use fallback globals when VFS is None");
    assert_eq!(find_attr(&res.base_attribs, "skill_use_range"), Some(30));
    assert_eq!(find_attr(&res.cost_attribs, "cost_mana_point"), Some(18));
}
