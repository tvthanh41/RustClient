use std::collections::HashMap;

use jx2_vfs::VirtualFileSystem;

use crate::data::skill_def::{read_script_bytes, SkillCombatRow, SkillTable};
use crate::data::skill_level::{
    resolve_level_from_script, resolve_level_from_script_with_vfs, MagicFactorEntry, SkillLevelData,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnpackKind {
    None,
    Hi16Unsigned,
    Lo16Signed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArithOp {
    Mul(i32),
    Div(i32),
    Add(i32),
    Sub(i32),
}

struct EvalResult {
    text: String,
    is_zero_or_missing: bool,
}

/// Player combat stats used to evaluate `CalcMagicAttrib` (`0x004a0950`) and sub-skill proc rates (`0x00463d96`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkillTooltipPlayerContext {
    /// `[Str, Dex, Eng, Vit, Ins]` (`attr[0x12..0x16]`).
    pub effective_stats: [i32; 5],
    pub outer_attack: (i32, i32),
    pub inner_attack: (i32, i32),
    pub weapon_outer_attack: (i32, i32),
    pub weapon_inner_attack: (i32, i32),
    /// `attr[0x9f]` (`fatal_strike`).
    pub fatal_strike: i32,
}

/// Formats a rich-text skill hover tooltip matching `KSkillResManager::GetSkillDesc` (`0x004638d0`)
/// and its `[=...]` / `{...}` evaluator (`0x004642f0`) using default player stats.
#[must_use]
pub fn format_skill_tooltip(
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    skill_id: u16,
    level: u8,
    max_level: i32,
    show_next_level: bool,
) -> Option<String> {
    format_skill_tooltip_with_context(
        skills,
        vfs,
        skill_id,
        level,
        max_level,
        show_next_level,
        &SkillTooltipPlayerContext::default(),
    )
}

/// Formats a rich-text skill hover tooltip matching `KSkillResManager::GetSkillDesc` (`0x004638d0`)
/// and its `[=...]` / `{...}` evaluator (`0x004642f0`) with player combat context.
#[must_use]
pub fn format_skill_tooltip_with_context(
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    skill_id: u16,
    level: u8,
    max_level: i32,
    show_next_level: bool,
    player: &SkillTooltipPlayerContext,
) -> Option<String> {
    let entry = skills.resource_entry(skill_id)?;

    let mut out = String::new();
    let name_color = if entry.name_color.is_empty() {
        "White"
    } else {
        entry.name_color.as_str()
    };
    out.push_str(&format!(
        "<color={name_color}>{}\t{}",
        entry.name, entry.skill_type_text
    ));

    if !entry.desc.is_empty() {
        out.push_str("\n\n<color=White>");
        out.push_str(&entry.desc);
    }

    if level == 0 {
        out.push_str("\n\n<color=Red>Chưa lĩnh hội được");
    } else {
        out.push_str(&format!("\n\nLuyện đến: cấp {level}"));
        if max_level > 0 && i32::from(level) >= max_level {
            out.push_str(" <color=Red>(Cao nhất)");
        }
    }

    let eval_level = level.max(1);
    let mut cache: HashMap<u16, Option<SkillLevelData>> = HashMap::new();
    let primary_row = skills.combat_row(skill_id);
    let primary_data = resolve_skill_level_cached(skills, vfs, skill_id, eval_level, &mut cache);

    if !entry.effect_desc.is_empty() {
        out.push_str("\n\n");
        let interpolated = interpolate_effect_desc(
            &entry.effect_desc,
            skills,
            vfs,
            eval_level,
            primary_data.as_ref(),
            primary_row,
            player,
            &mut cache,
        );
        out.push_str(&interpolated);
    }

    let owner_id = if entry.sub_skill_owner_id > 0 {
        entry.sub_skill_owner_id
    } else {
        skill_id
    };
    let sub1_prefix = if entry.sub_skill2_name.is_empty() {
        "* "
    } else {
        "Chiêu 1: "
    };
    append_sub_skill(
        &mut out,
        sub1_prefix,
        name_color,
        &entry.sub_skill1_name,
        &entry.sub_skill1_desc,
        owner_id,
        "skill_sub_skill1_probability",
        "skill_sub_skill1_factor",
        skills,
        vfs,
        eval_level,
        primary_data.as_ref(),
        primary_row,
        player,
        &mut cache,
    );
    append_sub_skill(
        &mut out,
        "Chiêu 2: ",
        name_color,
        &entry.sub_skill2_name,
        &entry.sub_skill2_desc,
        owner_id,
        "skill_sub_skill2_probability",
        "skill_sub_skill2_factor",
        skills,
        vfs,
        eval_level,
        primary_data.as_ref(),
        primary_row,
        player,
        &mut cache,
    );

    if show_next_level && level > 0 && i32::from(level) < max_level && !entry.effect_desc.is_empty()
    {
        let next_level = level.saturating_add(1);
        let mut next_cache: HashMap<u16, Option<SkillLevelData>> = HashMap::new();
        let next_data =
            resolve_skill_level_cached(skills, vfs, skill_id, next_level, &mut next_cache);
        let next_desc = interpolate_effect_desc(
            &entry.effect_desc,
            skills,
            vfs,
            next_level,
            next_data.as_ref(),
            primary_row,
            player,
            &mut next_cache,
        );
        out.push_str("<color=Gray>\n\nCấp kế tiếp\n\n");
        out.push_str(&replace_white_with_gray(&next_desc));
    }

    Some(out)
}

#[allow(clippy::too_many_arguments)]
fn append_sub_skill(
    out: &mut String,
    prefix: &str,
    name_color: &str,
    sub_name: &str,
    sub_desc: &str,
    owner_id: u16,
    prob_attr: &str,
    factor_attr: &str,
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    eval_level: u8,
    primary_data: Option<&SkillLevelData>,
    primary_row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
    cache: &mut HashMap<u16, Option<SkillLevelData>>,
) {
    if sub_name.is_empty() && sub_desc.is_empty() {
        return;
    }
    let owner_data = resolve_skill_level_cached(skills, vfs, owner_id, eval_level, cache);
    let prob = owner_data
        .as_ref()
        .and_then(|d| d.attr_value(prob_attr))
        .unwrap_or(0);
    let factor = owner_data
        .as_ref()
        .and_then(|d| d.attr_value(factor_attr))
        .unwrap_or(0);
    let sub_prob =
        (prob as f64 + (f64::from(player.fatal_strike) / 100.0) * f64::from(factor)) as i32;
    if sub_prob <= 0 {
        return;
    }

    out.push_str(&format!(
        "\n\n<color=Gold>{prefix}<color={name_color}>{sub_name}<color=Blue0>"
    ));
    if !sub_desc.is_empty() {
        out.push('\n');
        let interpolated = interpolate_effect_desc(
            sub_desc,
            skills,
            vfs,
            eval_level,
            primary_data,
            primary_row,
            player,
            cache,
        );
        out.push_str(&interpolated);
    }
    out.push_str(&format!(
        "\n<color=White>Tỷ lệ xuất hiện <color=Blue0>{sub_prob}%"
    ));
}

fn replace_white_with_gray(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let needle = "<color=white>";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find(needle) {
        let match_start = cursor + rel;
        out.push_str(&input[cursor..match_start]);
        out.push_str("<color=Gray>");
        cursor = match_start + needle.len();
    }
    out.push_str(&input[cursor..]);
    out
}

fn resolve_skill_level_cached(
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    skill_id: u16,
    level: u8,
    cache: &mut HashMap<u16, Option<SkillLevelData>>,
) -> Option<SkillLevelData> {
    if let Some(cached) = cache.get(&skill_id) {
        return cached.clone();
    }
    let resolved = resolve_skill_level(skills, vfs, skill_id, level);
    cache.insert(skill_id, resolved.clone());
    resolved
}

fn resolve_skill_level(
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    skill_id: u16,
    level: u8,
) -> Option<SkillLevelData> {
    let def = skills.get(skill_id)?;
    let row = skills.combat_row(skill_id)?;
    if level == 0 || i32::from(level) > def.max_expand_level {
        return None;
    }
    if !row.lvl_set_script_raw.is_empty() {
        if let Some(vfs) = vfs {
            if let Ok(script_bytes) = read_script_bytes(vfs, &row.lvl_set_script_raw) {
                if let Ok(data) = resolve_level_from_script_with_vfs(
                    skill_id,
                    level,
                    def,
                    row,
                    Some(&script_bytes),
                    Some(vfs),
                ) {
                    return Some(data);
                }
            }
        }
    }
    // Preserve skills.txt default_attribs when VFS is absent or script resolution fails.
    let fallback_row = SkillCombatRow {
        lvl_set_script_raw: Vec::new(),
        ..row.clone()
    };
    resolve_level_from_script(skill_id, level, def, &fallback_row, None).ok()
}

#[allow(clippy::too_many_arguments)]
fn interpolate_effect_desc(
    template: &str,
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    eval_level: u8,
    primary_data: Option<&SkillLevelData>,
    primary_row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
    cache: &mut HashMap<u16, Option<SkillLevelData>>,
) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(open_idx) = rest.find('{') {
        let (before, after_open) = rest.split_at(open_idx);
        let (rendered_before, _) = interpolate_segment(
            before,
            skills,
            vfs,
            eval_level,
            primary_data,
            primary_row,
            player,
            cache,
        );
        out.push_str(&rendered_before);

        if let Some(close_idx) = after_open[1..].find('}') {
            let block = &after_open[1..1 + close_idx];
            let (rendered_block, any_zero_or_missing) = interpolate_segment(
                block,
                skills,
                vfs,
                eval_level,
                primary_data,
                primary_row,
                player,
                cache,
            );
            if !any_zero_or_missing {
                out.push_str(&rendered_block);
            }
            rest = &after_open[1 + close_idx + 1..];
        } else {
            let (rendered_tail, _) = interpolate_segment(
                after_open,
                skills,
                vfs,
                eval_level,
                primary_data,
                primary_row,
                player,
                cache,
            );
            out.push_str(&rendered_tail);
            rest = "";
            break;
        }
    }

    if !rest.is_empty() {
        let (rendered_tail, _) = interpolate_segment(
            rest,
            skills,
            vfs,
            eval_level,
            primary_data,
            primary_row,
            player,
            cache,
        );
        out.push_str(&rendered_tail);
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn interpolate_segment(
    segment: &str,
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    eval_level: u8,
    primary_data: Option<&SkillLevelData>,
    primary_row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
    cache: &mut HashMap<u16, Option<SkillLevelData>>,
) -> (String, bool) {
    let mut out = String::with_capacity(segment.len());
    let mut any_zero_or_missing = false;
    let mut rest = segment;

    while let Some(start_idx) = rest.find("[=") {
        out.push_str(&rest[..start_idx]);
        let after_prefix = &rest[start_idx + 2..];
        let Some(end_idx) = after_prefix.find(']') else {
            out.push_str(&rest[start_idx..]);
            rest = "";
            break;
        };
        let expr = &after_prefix[..end_idx];
        let eval = eval_expr(
            expr,
            skills,
            vfs,
            eval_level,
            primary_data,
            primary_row,
            player,
            cache,
        );
        if eval.is_zero_or_missing {
            any_zero_or_missing = true;
        }
        out.push_str(&eval.text);
        rest = &after_prefix[end_idx + 1..];
    }

    out.push_str(rest);
    (out, any_zero_or_missing)
}

#[allow(clippy::too_many_arguments)]
fn eval_expr(
    raw_expr: &str,
    skills: &SkillTable,
    vfs: Option<&VirtualFileSystem>,
    eval_level: u8,
    primary_data: Option<&SkillLevelData>,
    primary_row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
    cache: &mut HashMap<u16, Option<SkillLevelData>>,
) -> EvalResult {
    let (core_raw, lookup_map) = match raw_expr.split_once('?') {
        Some((core, map_str)) => (core.trim(), Some(map_str)),
        None => (raw_expr.trim(), None),
    };

    let (target_data_owned, target_row_override, expr) =
        if let Some((prefix, rest)) = core_raw.split_once('=') {
            if let Ok(other_skill_id) = prefix.trim().parse::<u16>() {
                (
                    Some(resolve_skill_level_cached(
                        skills,
                        vfs,
                        other_skill_id,
                        eval_level,
                        cache,
                    )),
                    Some(skills.combat_row(other_skill_id)),
                    rest.trim(),
                )
            } else {
                (None, None, core_raw)
            }
        } else {
            (None, None, core_raw)
        };

    let target_data = match &target_data_owned {
        Some(opt) => opt.as_ref(),
        None => primary_data,
    };
    let target_row = target_row_override.unwrap_or(primary_row);

    let (var_part, arith_op) = split_arith_op(expr);
    let (var_clean, unpack) = strip_unpack_op(var_part);

    let raw_val = if let Some((base, ss)) = var_clean.split_once("&ss_") {
        let Some(packed) = resolve_var(base.trim(), eval_level, target_data, target_row, player)
        else {
            return EvalResult {
                text: if lookup_map.is_some() {
                    String::new()
                } else {
                    "0".to_owned()
                },
                is_zero_or_missing: true,
            };
        };
        let state_id = (packed & 0xFFFF) as u16;
        let param_hi16 = (packed >> 16) & 0xFFFF;
        let resolved = if ss == "t" {
            skills
                .special_states()
                .resolve_duration(state_id, param_hi16)
        } else if let Some(first) = ss.as_bytes().first().copied().filter(u8::is_ascii_digit) {
            let idx = usize::from(first - b'0');
            let is_prob = ss.as_bytes().get(1) == Some(&b'p');
            skills
                .special_states()
                .resolve_attribute(state_id, param_hi16, idx)
                .map(|(v, p)| if is_prob { p } else { v })
        } else {
            None
        };
        let Some(val) = resolved else {
            return EvalResult {
                text: if lookup_map.is_some() {
                    String::new()
                } else {
                    "0".to_owned()
                },
                is_zero_or_missing: true,
            };
        };
        val
    } else {
        let Some(val) = resolve_var(
            var_clean.trim(),
            eval_level,
            target_data,
            target_row,
            player,
        ) else {
            let text = if lookup_map.is_some() {
                String::new()
            } else {
                "0".to_owned()
            };
            return EvalResult {
                text,
                is_zero_or_missing: true,
            };
        };
        val
    };

    let unpacked = match unpack {
        UnpackKind::None => raw_val,
        UnpackKind::Hi16Unsigned => (raw_val >> 16) & 0xFFFF,
        UnpackKind::Lo16Signed => i32::from(raw_val as i16),
    };

    let fval = match arith_op {
        None => unpacked as f32,
        Some(ArithOp::Mul(rhs)) => (unpacked as f32) * (rhs as f32),
        Some(ArithOp::Div(rhs)) => {
            if rhs == 0 {
                0.0
            } else {
                (unpacked as f32) / (rhs as f32)
            }
        }
        Some(ArithOp::Add(rhs)) => (unpacked as f32) + (rhs as f32),
        Some(ArithOp::Sub(rhs)) => (unpacked as f32) - (rhs as f32),
    };

    let is_zero = fval.abs() <= 1e-6;

    if let Some(map_str) = lookup_map {
        let key = fval as i32;
        for entry in map_str.split(',') {
            if let Some((k_str, val_str)) = entry.split_once(':') {
                if k_str.trim().parse::<i32>() == Ok(key) && !val_str.is_empty() {
                    return EvalResult {
                        text: val_str.to_owned(),
                        is_zero_or_missing: is_zero,
                    };
                }
            }
        }
    }

    let text = if (fval - fval.trunc()).abs() > 1e-6 {
        format!("{fval:.1}")
    } else {
        format!("{}", fval as i32)
    };

    EvalResult {
        text,
        is_zero_or_missing: is_zero,
    }
}

fn split_arith_op(expr: &str) -> (&str, Option<ArithOp>) {
    for (ch, ctor) in [
        ('*', ArithOp::Mul as fn(i32) -> ArithOp),
        ('/', ArithOp::Div as fn(i32) -> ArithOp),
        ('+', ArithOp::Add as fn(i32) -> ArithOp),
        ('-', ArithOp::Sub as fn(i32) -> ArithOp),
    ] {
        if let Some(idx) = expr.find(ch) {
            let lhs = &expr[..idx];
            let rhs_str = expr[idx + 1..].trim();
            let op = rhs_str.parse::<i32>().ok().map(ctor);
            return (lhs.trim(), op);
        }
    }
    (expr.trim(), None)
}

fn strip_unpack_op(var_part: &str) -> (String, UnpackKind) {
    if var_part.contains('<') {
        (var_part.replace('<', ""), UnpackKind::Hi16Unsigned)
    } else if var_part.contains('>') {
        (var_part.replace('>', ""), UnpackKind::Lo16Signed)
    } else {
        (var_part.to_owned(), UnpackKind::None)
    }
}

fn resolve_var(
    var: &str,
    eval_level: u8,
    data: Option<&SkillLevelData>,
    row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
) -> Option<i32> {
    if let Some(data) = data {
        if let Some(rest) = var.strip_prefix("damage_") {
            return resolve_magic_slot(rest, &data.magic_damage, eval_level, row, player);
        }
        if let Some(rest) = var.strip_prefix("state_") {
            return resolve_magic_slot(rest, &data.magic_state, eval_level, row, player);
        }
        if let Some(rest) = var.strip_prefix("imme_") {
            return resolve_magic_slot(rest, &data.magic_imme, eval_level, row, player);
        }
        if let Some(val) = data.attr_value(var) {
            return Some(val);
        }
    }

    resolve_row_fallback_attr(var, row?)
}

fn resolve_row_fallback_attr(var: &str, row: &SkillCombatRow) -> Option<i32> {
    let fallback = match var {
        "skill_use_range" => row.use_range,
        "skill_burst_time" => row.burst_time,
        "skill_missle_num" => row.missile_num,
        "skill_missle_waittime" => row.missile_wait_time,
        "skill_valid_object" => i32::try_from(row.valid_object).unwrap_or(i32::MAX),
        _ => return None,
    };
    (fallback != 0).then_some(fallback)
}

fn resolve_magic_slot(
    suffix: &str,
    entries: &[MagicFactorEntry],
    eval_level: u8,
    target_row: Option<&SkillCombatRow>,
    player: &SkillTooltipPlayerContext,
) -> Option<i32> {
    let (idx_str, is_prob) = match suffix.strip_suffix('p') {
        Some(idx) => (idx, true),
        None => (suffix, false),
    };
    let idx: usize = idx_str.parse().ok()?;
    let entry = entries.get(idx)?;

    let factor = |factors: &[(String, i32)], key: &str, default: i32| -> i32 {
        factors
            .iter()
            .find(|(k, _)| k == key)
            .map_or(default, |(_, v)| *v)
    };

    let (base_atk, weapon_atk) = match target_row.map_or(0, |r| r.damage_type) {
        0 => (
            (player.outer_attack.0 + player.outer_attack.1) / 2,
            (player.weapon_outer_attack.0 + player.weapon_outer_attack.1) / 2,
        ),
        1 => (
            (player.inner_attack.0 + player.inner_attack.1) / 2,
            (player.weapon_inner_attack.0 + player.weapon_inner_attack.1) / 2,
        ),
        _ => (0, 0),
    };

    if is_prob {
        let pa = factor(&entry.probability_factors, "probability_factor_a", 0);
        let pc = factor(&entry.probability_factors, "probability_factor_c", 0);
        let pd = factor(&entry.probability_factors, "probability_factor_d", 100);
        let px = factor(&entry.probability_factors, "probability_factor_x", 100);
        let term = (base_atk * pa) / 100 + (i32::from(eval_level) * pc) / 100;
        return Some(((term * pd) / 100 + px).max(0));
    }

    let a = factor(&entry.damage_factors, "damage_factor_a", 0);
    let b = factor(&entry.damage_factors, "damage_factor_b", 0);
    let c = factor(&entry.damage_factors, "damage_factor_c", 0);
    let d = factor(&entry.damage_factors, "damage_factor_d", 0);
    let e = factor(&entry.damage_factors, "damage_factor_e", 0);
    let f = factor(&entry.damage_factors, "damage_factor_f", 0);
    let x = factor(&entry.damage_factors, "damage_factor_x", 0);
    let y = factor(&entry.damage_factors, "damage_factor_y", 0);
    let z = factor(&entry.damage_factors, "damage_factor_z", 0);
    let m = factor(&entry.damage_factors, "damage_factor_m", 0);

    let s = &player.effective_stats;
    // Exact `0x004a0978` permutation: a=Str[0], b=Vit[3], c=Dex[1], d=Eng[2], e=Ins[4].
    let stat_sum = (s[0] * a) / 100
        + (s[3] * b) / 100
        + (s[1] * c) / 100
        + (s[2] * d) / 100
        + (s[4] * e) / 100;
    let total = ((base_atk * x) / 100) as f64
        + (1.0 + (f64::from(eval_level) * f64::from(y)) / 100.0) * (stat_sum as f64)
        + ((weapon_atk * f) / 100) as f64
        + (z as f64);
    let val = total as i32;
    Some(if m > 0 { val.min(m) } else { val })
}
