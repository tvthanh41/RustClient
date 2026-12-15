use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::data::skill_def::{SkillCombatRow, SkillDef};
use crate::error::CombatError;

/// Curve interpolation mode used by `skillfunctions.lua` `Link(x, points)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveKind {
    Line,
    Conic,
}

/// Control point `(level, value, curve)` in a declarative skill attribute curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurvePoint {
    pub level: i32,
    pub value: i32,
    pub curve: CurveKind,
}

/// Resolved damage and probability factors for one magic attribute entry at a skill level.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MagicFactorEntry {
    pub magic: String,
    pub damage_factors: Vec<(String, i32)>,
    pub probability_factors: Vec<(String, i32)>,
}

/// Resolved per-level combat attributes and magic factor entries for a skill.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillLevelData {
    pub skill_id: u16,
    pub level: u8,
    pub base_attribs: Vec<(String, i32)>,
    pub cost_attribs: Vec<(String, i32)>,
    pub missile_attribs: Vec<(String, i32)>,
    pub magic_damage: Vec<MagicFactorEntry>,
    pub magic_state: Vec<MagicFactorEntry>,
    pub magic_imme: Vec<MagicFactorEntry>,
}

impl SkillLevelData {
    /// Looks up a resolved integer attribute across base, cost, and missile attribute groups.
    #[must_use]
    pub fn attr_value(&self, key: &str) -> Option<i32> {
        self.base_attribs
            .iter()
            .chain(self.cost_attribs.iter())
            .chain(self.missile_attribs.iter())
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
    }

    /// Returns the resolved `"cost_mana_point"` attribute, defaulting to `0` when absent.
    #[must_use]
    pub fn cost_mana(&self) -> i32 {
        self.attr_value("cost_mana_point").unwrap_or(0)
    }
}

// Legacy attribute registries from `z_unpacked.exe` (`0x0059ba80` / `0x884350`, `0x884670`, `0x884b30`).
const BASE_ATTRIB_KEYS: &[&str] = &[
    "skill_valid_object",
    "skill_interrupt_rate",
    "skill_use_range",
    "skill_effect_radius",
    "skill_effect_void_radius",
    "skill_move_param",
    "skill_gaslimit",
    "skill_cast_in_city",
    "skill_sub_skill1_probability",
    "skill_sub_skill1_factor",
    "skill_sub_skill2_probability",
    "skill_sub_skill2_factor",
    "skill_skill_rate_add_per_gas",
    "skill_burst_speed_percent",
    "skill_ankylose_speed_percent",
    "skill_burst_time",
    "skill_ankylose_time",
    "skill_cast_interval",
    "skill_cast_effect_time",
    "skill_effect_persist_time",
    "skill_nextskill_wait_time",
    "skill_diffuse_interval",
    "skill_need_practice",
    "skill_level_practice",
    "skill_display_persist_time",
];

const COST_ATTRIB_KEYS: &[&str] = &[
    "cost_mana_point",
    "cost_mana_percent",
    "cost_mana_per_second",
    "cost_mana_point_pk",
    "cost_mana_percent_pk",
    "cost_mana_per_second_pk",
    "cost_stamina_point",
    "cost_stamina_point_pk",
    "cost_life_point",
    "cost_life_percent",
    "cost_life_per_second",
    "cost_gas_point",
    "cost_gas_percent",
    "cost_spirit",
    "cost_momentum",
    "cost_love_degree",
    "cost_tianzi",
    "cost_lingli_point",
    "cost_usable_id_1",
    "cost_usable_id_2",
    "cost_usable_id_3",
    "cost_usable_id_4",
    "cost_usable_id_5",
    "cost_usable_num_1",
    "cost_usable_num_2",
    "cost_usable_num_3",
    "cost_usable_num_4",
    "cost_usable_num_5",
    "cost_goods_id",
    "cost_other_id_1",
    "cost_other_id_2",
    "cost_other_id_3",
    "cost_other_id_4",
    "cost_goods_num",
    "cost_other_num_1",
    "cost_other_num_2",
    "cost_other_num_3",
    "cost_other_num_4",
];

const MISSILE_ATTRIB_KEYS: &[&str] = &[
    "skill_missle_num",
    "missle_generate_data",
    "skill_missle_waittime",
    "skill_param1",
    "skill_param2",
    "missle_vanish_after_collide",
    "skill_damage_attenuation_fac",
    "missle_damage_interval",
    "missle_collide_skill_id",
    "missle_vanish_skill_id",
    "missle_fly_timing_skill_id",
    "missle_fly_timing_cycle",
    "missle_life_time",
    "missle_height",
    "missle_speed",
    "missle_z_speed",
    "missle_z_acceleration",
    "missle_collide_range_w",
    "missle_collide_range_h",
    "missle_damage_range_w",
    "missle_damage_range_h",
    "missle_param1",
    "missle_param2",
    "missle_move_kind",
];

const DEFAULT_DAMAGE_FACTORS: &[(&str, i32)] = &[
    ("damage_factor_a", 0),
    ("damage_factor_b", 0),
    ("damage_factor_c", 0),
    ("damage_factor_d", 0),
    ("damage_factor_e", 0),
    ("damage_factor_f", 0),
    ("damage_factor_m", 0),
    ("damage_factor_x", 0),
    ("damage_factor_y", 0),
    ("damage_factor_z", 0),
    ("damage_factor_h", 0),
];

const DEFAULT_PROBABILITY_FACTORS: &[(&str, i32)] = &[
    ("probability_factor_a", 0),
    ("probability_factor_b", 0),
    ("probability_factor_c", 0),
    ("probability_factor_d", 100),
    ("probability_factor_x", 100),
];

/// Evaluates `skillfunctions.lua` `Link(level, points)` with `floor` truncation (L5).
#[must_use]
pub fn eval_link(level: i32, points: &[CurvePoint]) -> i32 {
    if points.len() < 2 {
        return -1;
    }

    if level < points[0].level {
        return eval_segment(level, points[0], points[1], points[0].curve);
    }

    let last = points.len() - 1;
    if level > points[last].level {
        return eval_segment(level, points[last - 1], points[last], points[last].curve);
    }

    // Default to the first pair if points are non-monotonic, matching Lua's `c = 2`.
    let mut right_idx = 1;
    for i in 1..points.len() {
        if level >= points[i - 1].level && level <= points[i].level {
            right_idx = i;
            break;
        }
    }

    eval_segment(
        level,
        points[right_idx - 1],
        points[right_idx],
        points[right_idx].curve,
    )
}

fn eval_segment(x: i32, p1: CurvePoint, p2: CurvePoint, curve: CurveKind) -> i32 {
    match curve {
        CurveKind::Line => {
            if p1.value == p2.value || p1.level == p2.level {
                return p2.value;
            }
            let x = f64::from(x);
            let x1 = f64::from(p1.level);
            let y1 = f64::from(p1.value);
            let x2 = f64::from(p2.level);
            let y2 = f64::from(p2.value);
            ((y2 - y1) * (x - x1) / (x2 - x1) + y1).floor() as i32
        }
        CurveKind::Conic => {
            if p1.level < 0 || p2.level < 0 {
                return 0;
            }
            if p1.value == p2.value {
                return p2.value;
            }
            let x = f64::from(x);
            let x1 = f64::from(p1.level);
            let y1 = f64::from(p1.value);
            let x2 = f64::from(p2.level);
            let y2 = f64::from(p2.value);
            let denom = x1 * x1 - x2 * x2;
            if denom == 0.0 {
                return p2.value;
            }
            (x * x * (y1 - y2) / denom + y1 - (y1 - y2) * x1 * x1 / denom).floor() as i32
        }
    }
}

/// Resolves the verified static defaults and level callback values for a skill. Legacy anchor: 0x0059b140.
pub fn resolve_level_from_script(
    skill_id: u16,
    level: u8,
    def: &SkillDef,
    row: &SkillCombatRow,
    script_bytes: Option<&[u8]>,
) -> Result<SkillLevelData, CombatError> {
    if level == 0 || i32::from(level) > def.max_expand_level {
        return Err(CombatError::InvalidSkillLevel { skill_id, level });
    }

    let mut data = SkillLevelData {
        skill_id,
        level,
        ..SkillLevelData::default()
    };

    for (key, value) in &row.default_attribs {
        if BASE_ATTRIB_KEYS.contains(&key.as_str()) {
            upsert_attrib(&mut data.base_attribs, key.clone(), *value);
        } else if COST_ATTRIB_KEYS.contains(&key.as_str()) {
            upsert_attrib(&mut data.cost_attribs, key.clone(), *value);
        } else if MISSILE_ATTRIB_KEYS.contains(&key.as_str()) {
            upsert_attrib(&mut data.missile_attribs, key.clone(), *value);
        }
    }

    match script_bytes {
        Some(bytes) => parse_declarative_script(skill_id, level, bytes, &mut data)?,
        None if row
            .lvl_set_script_raw
            .iter()
            .any(|b| !b.is_ascii_whitespace()) =>
        {
            return Err(CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "missing script bytes for non-empty LvlSetScript".to_string(),
            });
        }
        None => {}
    }

    Ok(data)
}

fn upsert_attrib(target: &mut Vec<(String, i32)>, key: String, value: i32) {
    if let Some((_, existing)) = target.iter_mut().find(|(k, _)| k == &key) {
        *existing = value;
    } else {
        target.push((key, value));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Ident(String),
    Str(String),
    Int(i32),
    LBrace,
    RBrace,
    LParen,
    RParen,
    Equals,
    Comma,
    Semi,
}

/// Advances `start` (pointing at `--`) past a Lua line or `--[[ ... ]]` block comment,
/// preserving GBK double-byte sequences so trail bytes never spoof `]]`.
fn skip_lua_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    if i + 1 < bytes.len() && bytes[i] == b'[' && bytes[i + 1] == b'[' {
        i += 2;
        while i < bytes.len() {
            if bytes[i] >= 0x81 {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if bytes[i] == b']' && i + 1 < bytes.len() && bytes[i + 1] == b']' {
                return i + 2;
            }
            i += 1;
        }
        i
    } else {
        while i < bytes.len() && bytes[i] != b'\n' {
            i += 1;
        }
        i
    }
}

/// Scans raw Lua bytes (outside comments and quoted strings) for global
/// `function GetSkillLevelData` or `GetSkillLevelData = function`, ignoring `local` declarations.
fn has_procedural_get_skill_level_data(bytes: &[u8]) -> bool {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PrevTok {
        Other,
        Local,
        Function,
        GlobalGetSkillLevelData,
        GlobalGetSkillLevelDataEq,
    }

    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let mut prev = PrevTok::Other;
    let mut after_member_op = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i = skip_lua_comment(bytes, i);
            continue;
        }
        if b == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            prev = PrevTok::Other;
            after_member_op = false;
            match scan_long_string(0, bytes, i) {
                Ok((_, next_i)) => i = next_i,
                Err(_) => break,
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            prev = PrevTok::Other;
            after_member_op = false;
            match scan_quoted_string(0, bytes, i, b) {
                Ok((_, next_i)) => i = next_i,
                Err(_) => break,
            }
            continue;
        }
        if b >= 0x81 {
            prev = PrevTok::Other;
            after_member_op = false;
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &bytes[start..i];
            if !after_member_op {
                if prev == PrevTok::Function && ident == b"GetSkillLevelData" {
                    return true;
                }
                if ident == b"local" {
                    prev = PrevTok::Local;
                } else if ident == b"function" {
                    if prev == PrevTok::GlobalGetSkillLevelDataEq {
                        return true;
                    }
                    prev = if prev == PrevTok::Local {
                        PrevTok::Other
                    } else {
                        PrevTok::Function
                    };
                } else if ident == b"GetSkillLevelData" {
                    prev = if prev == PrevTok::Local {
                        PrevTok::Other
                    } else {
                        PrevTok::GlobalGetSkillLevelData
                    };
                } else {
                    prev = PrevTok::Other;
                }
            } else {
                prev = PrevTok::Other;
            }
            after_member_op = false;
            continue;
        }
        if b == b'=' {
            if bytes.get(i + 1) == Some(&b'=') {
                prev = PrevTok::Other;
                i += 2;
            } else {
                prev = if prev == PrevTok::GlobalGetSkillLevelData {
                    PrevTok::GlobalGetSkillLevelDataEq
                } else {
                    PrevTok::Other
                };
                i += 1;
            }
            after_member_op = false;
            continue;
        }
        if matches!(b, b'~' | b'<' | b'>') && bytes.get(i + 1) == Some(&b'=') {
            prev = PrevTok::Other;
            after_member_op = false;
            i += 2;
            continue;
        }
        prev = PrevTok::Other;
        after_member_op = matches!(b, b'.' | b':');
        if b.is_ascii_digit() {
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }

    false
}

fn tokenize_lua_bytes(skill_id: u16, bytes: &[u8]) -> Result<Vec<Token>, CombatError> {
    let mut tokens = Vec::new();
    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Line and block comments (handling GBK lead bytes so trail bytes never spoof `]]`).
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i = skip_lua_comment(bytes, i);
            continue;
        }

        match b {
            b'{' => {
                tokens.push(Token::LBrace);
                i += 1;
            }
            b'}' => {
                tokens.push(Token::RBrace);
                i += 1;
            }
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            b'=' => {
                tokens.push(Token::Equals);
                i += 1;
            }
            b',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            b';' => {
                tokens.push(Token::Semi);
                i += 1;
            }
            b'"' | b'\'' => {
                let (s, next_i) = scan_quoted_string(skill_id, bytes, i, b)?;
                tokens.push(Token::Str(s));
                i = next_i;
            }
            b'-' | b'+' | b'0'..=b'9' => {
                let (val, next_i) = scan_integer(skill_id, bytes, i)?;
                tokens.push(Token::Int(val));
                i = next_i;
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let ident = String::from_utf8_lossy(&bytes[start..i]).into_owned();
                tokens.push(Token::Ident(ident));
            }
            _ => {
                return Err(CombatError::UnsupportedSkillScript {
                    skill_id,
                    reason: format!("unexpected byte 0x{b:02x} at offset {i}"),
                });
            }
        }
    }

    Ok(tokens)
}

fn scan_quoted_string(
    skill_id: u16,
    bytes: &[u8],
    start: usize,
    quote: u8,
) -> Result<(String, usize), CombatError> {
    let mut raw = Vec::new();
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        // Consume GBK double-byte characters intact so a 0x5C trail byte is not treated as `\`.
        if b >= 0x81 {
            raw.push(b);
            if i + 1 < bytes.len() {
                raw.push(bytes[i + 1]);
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if b == b'\\' {
            i += 1;
            if i >= bytes.len() {
                return Err(CombatError::UnsupportedSkillScript {
                    skill_id,
                    reason: "unterminated escape in string literal".to_string(),
                });
            }
            let esc = match bytes[i] {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                other => other,
            };
            raw.push(esc);
            i += 1;
            continue;
        }
        if b == quote {
            return Ok((String::from_utf8_lossy(&raw).into_owned(), i + 1));
        }
        raw.push(b);
        i += 1;
    }
    Err(CombatError::UnsupportedSkillScript {
        skill_id,
        reason: "unterminated string literal".to_string(),
    })
}

fn scan_integer(skill_id: u16, bytes: &[u8], start: usize) -> Result<(i32, usize), CombatError> {
    let mut i = start;
    let negative = if bytes[i] == b'-' {
        i += 1;
        true
    } else if bytes[i] == b'+' {
        i += 1;
        false
    } else {
        false
    };

    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    let digit_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digit_start {
        return Err(CombatError::UnsupportedSkillScript {
            skill_id,
            reason: format!("expected integer digits at offset {start}"),
        });
    }
    if i < bytes.len() && bytes[i] == b'.' {
        return Err(CombatError::UnsupportedSkillScript {
            skill_id,
            reason: "non-integer numeric literal is not supported".to_string(),
        });
    }

    let digits = std::str::from_utf8(&bytes[digit_start..i]).map_err(|_| {
        CombatError::UnsupportedSkillScript {
            skill_id,
            reason: "invalid integer literal".to_string(),
        }
    })?;
    let magnitude = digits
        .parse::<i64>()
        .map_err(|_| CombatError::UnsupportedSkillScript {
            skill_id,
            reason: format!("integer literal out of range: {digits}"),
        })?;
    let signed = if negative { -magnitude } else { magnitude };
    let val = i32::try_from(signed).map_err(|_| CombatError::UnsupportedSkillScript {
        skill_id,
        reason: format!("i32 integer overflow: {signed}"),
    })?;
    Ok((val, i))
}

fn parse_declarative_script(
    skill_id: u16,
    level: u8,
    bytes: &[u8],
    out: &mut SkillLevelData,
) -> Result<(), CombatError> {
    if has_procedural_get_skill_level_data(bytes) {
        return eval_procedural_get_skill_level_data(skill_id, level, bytes, out);
    }

    let tokens = tokenize_lua_bytes(skill_id, bytes)?;

    let mut parser = Parser {
        skill_id,
        level: i32::from(level),
        tokens: &tokens,
        pos: 0,
    };
    parser.parse_file(out)
}

struct Parser<'a> {
    skill_id: u16,
    level: i32,
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, reason: impl Into<String>) -> CombatError {
        CombatError::UnsupportedSkillScript {
            skill_id: self.skill_id,
            reason: reason.into(),
        }
    }

    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&'a Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn eat_sep(&mut self) {
        while matches!(self.peek(), Some(Token::Comma | Token::Semi)) {
            self.pos += 1;
        }
    }

    fn expect_lbrace(&mut self) -> Result<(), CombatError> {
        match self.next() {
            Some(Token::LBrace) => Ok(()),
            other => Err(self.err(format!("expected '{{', found {other:?}"))),
        }
    }

    fn expect_equals(&mut self) -> Result<(), CombatError> {
        match self.next() {
            Some(Token::Equals) => Ok(()),
            other => Err(self.err(format!("expected '=', found {other:?}"))),
        }
    }

    fn expect_ident(&mut self) -> Result<String, CombatError> {
        match self.next() {
            Some(Token::Ident(s)) => Ok(s.clone()),
            other => Err(self.err(format!("expected identifier, found {other:?}"))),
        }
    }

    fn expect_str(&mut self) -> Result<String, CombatError> {
        match self.next() {
            Some(Token::Str(s)) => Ok(s.clone()),
            other => Err(self.err(format!("expected string literal, found {other:?}"))),
        }
    }

    fn expect_int(&mut self) -> Result<i32, CombatError> {
        match self.next() {
            Some(Token::Int(v)) => Ok(*v),
            other => Err(self.err(format!("expected integer literal, found {other:?}"))),
        }
    }

    fn parse_file(&mut self, out: &mut SkillLevelData) -> Result<(), CombatError> {
        let mut found_skill_table = false;

        while let Some(tok) = self.peek().cloned() {
            match tok {
                Token::Semi => {
                    self.pos += 1;
                }
                Token::Ident(name) if name == "Include" => {
                    self.pos += 1;
                    if !matches!(self.next(), Some(Token::LParen)) {
                        return Err(self.err("expected '(' after Include"));
                    }
                    let _ = self.expect_str()?;
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(self.err("expected ')' after Include argument"));
                    }
                }
                Token::Ident(name) if name == "SKILL" => {
                    if found_skill_table {
                        return Err(self.err("duplicate SKILL table definition"));
                    }
                    self.pos += 1;
                    self.expect_equals()?;
                    self.parse_skill_table(out)?;
                    found_skill_table = true;
                }
                other => {
                    return Err(self.err(format!(
                        "unsupported top-level construct before/after SKILL table: {other:?}"
                    )));
                }
            }
        }

        if !found_skill_table {
            return Err(self.err("missing `SKILL = { ... }` table"));
        }

        Ok(())
    }

    fn parse_skill_table(&mut self, out: &mut SkillLevelData) -> Result<(), CombatError> {
        self.expect_lbrace()?;
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RBrace) {
                self.pos += 1;
                return Ok(());
            }
            let section = self.expect_ident()?;
            self.expect_equals()?;
            match section.as_str() {
                "SKILL_LEVEL_BASE_ATTRIB" => self.parse_attrib_group(&mut out.base_attribs)?,
                "SKILL_LEVEL_COST_ATTRIB" => self.parse_attrib_group(&mut out.cost_attribs)?,
                "SKILL_LEVEL_MISSLE_ATTRIB" => self.parse_attrib_group(&mut out.missile_attribs)?,
                "SKILL_MAGIC_DAMAGE_ATTRIB" => self.parse_magic_group(&mut out.magic_damage)?,
                "SKILL_MAGIC_STATE_ATTRIB" => self.parse_magic_group(&mut out.magic_state)?,
                "SKILL_MAGIC_IMME_ATTRIB" => self.parse_magic_group(&mut out.magic_imme)?,
                other => return Err(self.err(format!("unknown SKILL section `{other}`"))),
            }
            self.eat_sep();
        }
        Err(self.err("unclosed SKILL table"))
    }

    fn parse_attrib_group(&mut self, target: &mut Vec<(String, i32)>) -> Result<(), CombatError> {
        self.expect_lbrace()?;
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RBrace) {
                self.pos += 1;
                return Ok(());
            }
            self.expect_lbrace()?;
            let key = self.expect_str()?;
            if !matches!(self.next(), Some(Token::Comma | Token::Semi)) {
                return Err(self.err("expected ',' after attribute name"));
            }
            let points = self.parse_curve_points()?;
            self.eat_sep();
            if !matches!(self.next(), Some(Token::RBrace)) {
                return Err(self.err("expected '}' after attribute entry"));
            }
            let value = eval_link(self.level, &points);
            upsert_attrib(target, key, value);
            self.eat_sep();
        }
        Err(self.err("unclosed attribute group"))
    }

    fn parse_magic_group(&mut self, target: &mut Vec<MagicFactorEntry>) -> Result<(), CombatError> {
        self.expect_lbrace()?;
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RBrace) {
                self.pos += 1;
                return Ok(());
            }
            self.expect_lbrace()?;
            let mut magic_name: Option<String> = None;
            let mut damage_factors: Vec<(String, i32)> = DEFAULT_DAMAGE_FACTORS
                .iter()
                .map(|(k, v)| ((*k).to_string(), *v))
                .collect();
            let mut probability_factors: Vec<(String, i32)> = DEFAULT_PROBABILITY_FACTORS
                .iter()
                .map(|(k, v)| ((*k).to_string(), *v))
                .collect();

            while let Some(inner) = self.peek() {
                if matches!(inner, Token::RBrace) {
                    self.pos += 1;
                    break;
                }
                let field = self.expect_ident()?;
                self.expect_equals()?;
                if field == "magic" {
                    magic_name = Some(self.expect_str()?);
                } else if DEFAULT_DAMAGE_FACTORS.iter().any(|(k, _)| *k == field) {
                    let points = self.parse_curve_points()?;
                    upsert_attrib(&mut damage_factors, field, eval_link(self.level, &points));
                } else if DEFAULT_PROBABILITY_FACTORS.iter().any(|(k, _)| *k == field) {
                    let points = self.parse_curve_points()?;
                    upsert_attrib(
                        &mut probability_factors,
                        field,
                        eval_link(self.level, &points),
                    );
                } else {
                    return Err(self.err(format!("unknown magic entry field `{field}`")));
                }
                self.eat_sep();
            }

            let Some(magic) = magic_name else {
                return Err(self.err("magic entry missing `magic = \"...\"`"));
            };
            target.push(MagicFactorEntry {
                magic,
                damage_factors,
                probability_factors,
            });
            self.eat_sep();
        }
        Err(self.err("unclosed magic group"))
    }

    fn parse_curve_points(&mut self) -> Result<Vec<CurvePoint>, CombatError> {
        self.expect_lbrace()?;
        let mut points = Vec::new();
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RBrace) {
                self.pos += 1;
                return Ok(points);
            }
            self.expect_lbrace()?;
            let pt_level = self.expect_int()?;
            if !matches!(self.next(), Some(Token::Comma | Token::Semi)) {
                return Err(self.err("expected ',' between point level and value"));
            }
            let pt_value = self.expect_int()?;

            let mut curve = CurveKind::Line;
            if matches!(self.peek(), Some(Token::Comma | Token::Semi)) {
                self.pos += 1;
                if !matches!(self.peek(), Some(Token::RBrace)) {
                    let curve_ident = self.expect_ident()?;
                    curve = match curve_ident.as_str() {
                        "Line" => CurveKind::Line,
                        "Conic" => CurveKind::Conic,
                        other => return Err(self.err(format!("unknown curve kind `{other}`"))),
                    };
                    self.eat_sep();
                }
            }

            if !matches!(self.next(), Some(Token::RBrace)) {
                return Err(self.err("expected '}' at end of curve point"));
            }
            points.push(CurvePoint {
                level: pt_level,
                value: pt_value,
                curve,
            });
            self.eat_sep();
        }
        Err(self.err("unclosed curve point list"))
    }
}

const GROUP_NAMES: [&str; 6] = [
    "SKILL_LEVEL_BASE_ATTRIB",
    "SKILL_LEVEL_COST_ATTRIB",
    "SKILL_LEVEL_MISSLE_ATTRIB",
    "SKILL_MAGIC_DAMAGE_ATTRIB",
    "SKILL_MAGIC_STATE_ATTRIB",
    "SKILL_MAGIC_IMME_ATTRIB",
];

const MAX_PROC_GROUP_INDEX: usize = 256;
const MAX_VM_STEPS: usize = 100_000;

fn eval_procedural_get_skill_level_data(
    skill_id: u16,
    level: u8,
    bytes: &[u8],
    out: &mut SkillLevelData,
) -> Result<(), CombatError> {
    let tokens = proc_tokenize(skill_id, bytes)?;
    let mut parser = ProcParser {
        skill_id,
        tokens: &tokens,
        pos: 0,
    };
    let stmts = parser.parse_chunk(&[])?;
    let mut vm = ProcVm::new(skill_id);
    vm.exec_block(&stmts)?;

    let func =
        vm.get_global("GetSkillLevelData")
            .ok_or_else(|| CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "missing `GetSkillLevelData` function".to_string(),
            })?;

    let lvl_val = LuaVal::Num(f64::from(level));
    for (group_idx, &group_name) in GROUP_NAMES.iter().enumerate() {
        for index in 1..=MAX_PROC_GROUP_INDEX {
            let res = vm.call_value(
                &func,
                vec![
                    LuaVal::Str(group_name.to_string()),
                    LuaVal::Num(index as f64),
                    lvl_val.clone(),
                ],
            )?;
            match res {
                LuaVal::Num(n) if (n + 1.0).abs() < 1e-9 => break,
                LuaVal::Str(text) => {
                    apply_procedural_group_string(skill_id, group_idx, &text, out)?;
                }
                other => {
                    return Err(CombatError::UnsupportedSkillScript {
                        skill_id,
                        reason: format!(
                            "unexpected return value from GetSkillLevelData({group_name}, {index}, {level}): {}",
                            other.type_name()
                        ),
                    });
                }
            }
        }
    }

    Ok(())
}

fn apply_procedural_group_string(
    skill_id: u16,
    group_idx: usize,
    raw: &str,
    out: &mut SkillLevelData,
) -> Result<(), CombatError> {
    let mut parts = raw.split(',');
    let first = parts.next().map(str::trim).unwrap_or("");
    if first.is_empty() {
        return Err(CombatError::UnsupportedSkillScript {
            skill_id,
            reason: format!("empty attribute key in GetSkillLevelData result: {raw:?}"),
        });
    }

    if group_idx < 3 {
        let val_str = parts.next().map(str::trim).unwrap_or("0");
        let val = parse_lua_i32(skill_id, val_str)?;
        let target = match group_idx {
            0 => &mut out.base_attribs,
            1 => &mut out.cost_attribs,
            _ => &mut out.missile_attribs,
        };
        upsert_attrib(target, first.to_string(), val);
        return Ok(());
    }

    let mut damage_factors: Vec<(String, i32)> = DEFAULT_DAMAGE_FACTORS
        .iter()
        .map(|(k, v)| ((*k).to_string(), *v))
        .collect();
    let mut probability_factors: Vec<(String, i32)> = DEFAULT_PROBABILITY_FACTORS
        .iter()
        .map(|(k, v)| ((*k).to_string(), *v))
        .collect();

    let nums: Vec<&str> = parts.map(str::trim).collect();
    let dmg_limit = if nums.len() > 15 { 11 } else { 10 };
    for (idx, cell) in nums.iter().enumerate() {
        if cell.is_empty() {
            continue;
        }
        let val = parse_lua_i32(skill_id, cell)?;
        if idx < dmg_limit {
            if let Some((_, slot)) = damage_factors.get_mut(idx) {
                *slot = val;
            }
        } else if let Some((_, slot)) = probability_factors.get_mut(idx - dmg_limit) {
            *slot = val;
        }
    }

    let entry = MagicFactorEntry {
        magic: first.to_string(),
        damage_factors,
        probability_factors,
    };
    match group_idx {
        3 => out.magic_damage.push(entry),
        4 => out.magic_state.push(entry),
        _ => out.magic_imme.push(entry),
    }
    Ok(())
}

fn parse_lua_i32(skill_id: u16, raw: &str) -> Result<i32, CombatError> {
    if let Ok(v) = raw.parse::<i32>() {
        return Ok(v);
    }
    if let Ok(f) = raw.parse::<f64>() {
        if f.is_finite() {
            return Ok(f.trunc() as i32);
        }
    }
    Err(CombatError::UnsupportedSkillScript {
        skill_id,
        reason: format!("expected numeric attribute value, got {raw:?}"),
    })
}

#[derive(Debug, Clone, PartialEq)]
enum ProcToken {
    Ident(String),
    Kw(Kw),
    Str(String),
    Num(f64),
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Semi,
    Dot,
    Concat,
    Colon,
    Assign,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Hash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kw {
    Local,
    Function,
    End,
    If,
    Then,
    Elseif,
    Else,
    For,
    Do,
    In,
    While,
    Repeat,
    Until,
    Return,
    Break,
    And,
    Or,
    Not,
    True,
    False,
    Nil,
}

fn proc_tokenize(skill_id: u16, bytes: &[u8]) -> Result<Vec<ProcToken>, CombatError> {
    let mut tokens = Vec::new();
    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i = skip_lua_comment(bytes, i);
            continue;
        }
        if b == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            let (s, next_i) = scan_long_string(skill_id, bytes, i)?;
            tokens.push(ProcToken::Str(s));
            i = next_i;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let (s, next_i) = scan_quoted_string(skill_id, bytes, i, b)?;
            tokens.push(ProcToken::Str(s));
            i = next_i;
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
        {
            let (num, next_i) = scan_proc_number(skill_id, bytes, i)?;
            tokens.push(ProcToken::Num(num));
            i = next_i;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = String::from_utf8_lossy(&bytes[start..i]).into_owned();
            let tok = match ident.as_str() {
                "local" => ProcToken::Kw(Kw::Local),
                "function" => ProcToken::Kw(Kw::Function),
                "end" => ProcToken::Kw(Kw::End),
                "if" => ProcToken::Kw(Kw::If),
                "then" => ProcToken::Kw(Kw::Then),
                "elseif" => ProcToken::Kw(Kw::Elseif),
                "else" => ProcToken::Kw(Kw::Else),
                "for" => ProcToken::Kw(Kw::For),
                "do" => ProcToken::Kw(Kw::Do),
                "in" => ProcToken::Kw(Kw::In),
                "while" => ProcToken::Kw(Kw::While),
                "repeat" => ProcToken::Kw(Kw::Repeat),
                "until" => ProcToken::Kw(Kw::Until),
                "return" => ProcToken::Kw(Kw::Return),
                "break" => ProcToken::Kw(Kw::Break),
                "and" => ProcToken::Kw(Kw::And),
                "or" => ProcToken::Kw(Kw::Or),
                "not" => ProcToken::Kw(Kw::Not),
                "true" => ProcToken::Kw(Kw::True),
                "false" => ProcToken::Kw(Kw::False),
                "nil" => ProcToken::Kw(Kw::Nil),
                _ => ProcToken::Ident(ident),
            };
            tokens.push(tok);
            continue;
        }

        let next = bytes.get(i + 1).copied();
        match (b, next) {
            (b'=', Some(b'=')) => {
                tokens.push(ProcToken::Eq);
                i += 2;
            }
            (b'~', Some(b'=')) | (b'!', Some(b'=')) => {
                tokens.push(ProcToken::Neq);
                i += 2;
            }
            (b'<', Some(b'=')) => {
                tokens.push(ProcToken::Le);
                i += 2;
            }
            (b'>', Some(b'=')) => {
                tokens.push(ProcToken::Ge);
                i += 2;
            }
            (b'.', Some(b'.')) => {
                tokens.push(ProcToken::Concat);
                i += 2;
            }
            (b'{', _) => {
                tokens.push(ProcToken::LBrace);
                i += 1;
            }
            (b'}', _) => {
                tokens.push(ProcToken::RBrace);
                i += 1;
            }
            (b'(', _) => {
                tokens.push(ProcToken::LParen);
                i += 1;
            }
            (b')', _) => {
                tokens.push(ProcToken::RParen);
                i += 1;
            }
            (b'[', _) => {
                tokens.push(ProcToken::LBracket);
                i += 1;
            }
            (b']', _) => {
                tokens.push(ProcToken::RBracket);
                i += 1;
            }
            (b',', _) => {
                tokens.push(ProcToken::Comma);
                i += 1;
            }
            (b';', _) => {
                tokens.push(ProcToken::Semi);
                i += 1;
            }
            (b'.', _) => {
                tokens.push(ProcToken::Dot);
                i += 1;
            }
            (b':', _) => {
                tokens.push(ProcToken::Colon);
                i += 1;
            }
            (b'=', _) => {
                tokens.push(ProcToken::Assign);
                i += 1;
            }
            (b'<', _) => {
                tokens.push(ProcToken::Lt);
                i += 1;
            }
            (b'>', _) => {
                tokens.push(ProcToken::Gt);
                i += 1;
            }
            (b'+', _) => {
                tokens.push(ProcToken::Plus);
                i += 1;
            }
            (b'-', _) => {
                tokens.push(ProcToken::Minus);
                i += 1;
            }
            (b'*', _) => {
                tokens.push(ProcToken::Star);
                i += 1;
            }
            (b'/', _) => {
                tokens.push(ProcToken::Slash);
                i += 1;
            }
            (b'%', _) => {
                tokens.push(ProcToken::Percent);
                i += 1;
            }
            (b'^', _) => {
                tokens.push(ProcToken::Caret);
                i += 1;
            }
            (b'#', _) => {
                tokens.push(ProcToken::Hash);
                i += 1;
            }
            _ => {
                return Err(CombatError::UnsupportedSkillScript {
                    skill_id,
                    reason: format!("unexpected byte 0x{b:02x} at offset {i}"),
                });
            }
        }
    }

    Ok(tokens)
}

fn scan_long_string(
    skill_id: u16,
    bytes: &[u8],
    start: usize,
) -> Result<(String, usize), CombatError> {
    let mut i = start + 2;
    if i < bytes.len() && bytes[i] == b'\n' {
        i += 1;
    } else if i + 1 < bytes.len() && bytes[i] == b'\r' && bytes[i + 1] == b'\n' {
        i += 2;
    }
    let body_start = i;
    while i < bytes.len() {
        if bytes[i] >= 0x81 {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == b']' && i + 1 < bytes.len() && bytes[i + 1] == b']' {
            let s = String::from_utf8_lossy(&bytes[body_start..i]).into_owned();
            return Ok((s, i + 2));
        }
        i += 1;
    }
    Err(CombatError::UnsupportedSkillScript {
        skill_id,
        reason: "unterminated [[...]] string literal".to_string(),
    })
}

fn scan_proc_number(
    skill_id: u16,
    bytes: &[u8],
    start: usize,
) -> Result<(f64, usize), CombatError> {
    let mut i = start;
    if bytes[i] == b'0' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'x' | b'X') {
        i += 2;
        let hex_start = i;
        while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
            i += 1;
        }
        let hex_str = std::str::from_utf8(&bytes[hex_start..i]).map_err(|_| {
            CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "invalid hex literal".to_string(),
            }
        })?;
        let val =
            i64::from_str_radix(hex_str, 16).map_err(|_| CombatError::UnsupportedSkillScript {
                skill_id,
                reason: format!("invalid hex literal: 0x{hex_str}"),
            })?;
        return Ok((val as f64, i));
    }

    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' && bytes.get(i + 1) != Some(&b'.') {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
        i += 1;
        if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        if i >= bytes.len() || !bytes[i].is_ascii_digit() {
            let bad = String::from_utf8_lossy(&bytes[start..i]);
            return Err(CombatError::UnsupportedSkillScript {
                skill_id,
                reason: format!("invalid exponent in number literal: {bad}"),
            });
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    let num_str =
        std::str::from_utf8(&bytes[start..i]).map_err(|_| CombatError::UnsupportedSkillScript {
            skill_id,
            reason: "invalid number literal".to_string(),
        })?;
    let val = num_str
        .parse::<f64>()
        .map_err(|_| CombatError::UnsupportedSkillScript {
            skill_id,
            reason: format!("invalid number literal: {num_str}"),
        })?;
    Ok((val, i))
}

#[derive(Debug, Clone)]
enum ProcStmt {
    LocalAssign(Vec<String>, Vec<ProcExpr>),
    Assign(Vec<ProcLValue>, Vec<ProcExpr>),
    FuncDecl {
        path: Vec<String>,
        params: Vec<String>,
        body: Vec<ProcStmt>,
        is_local: bool,
    },
    If {
        branches: Vec<(ProcExpr, Vec<ProcStmt>)>,
        else_body: Option<Vec<ProcStmt>>,
    },
    NumericFor {
        var: String,
        start: ProcExpr,
        stop: ProcExpr,
        step: Option<ProcExpr>,
        body: Vec<ProcStmt>,
    },
    GenericFor {
        vars: Vec<String>,
        iter_exprs: Vec<ProcExpr>,
        body: Vec<ProcStmt>,
    },
    While {
        cond: ProcExpr,
        body: Vec<ProcStmt>,
    },
    Repeat {
        body: Vec<ProcStmt>,
        cond: ProcExpr,
    },
    Return(Vec<ProcExpr>),
    Break,
    Expr(ProcExpr),
}

#[derive(Debug, Clone)]
enum ProcLValue {
    Var(String),
    Index(ProcExpr, ProcExpr),
    Field(ProcExpr, String),
}

#[derive(Debug, Clone)]
enum ProcTableField {
    Positional(ProcExpr),
    Named(String, ProcExpr),
    Keyed(ProcExpr, ProcExpr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnaryOp {
    Neg,
    Not,
    Len,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Concat,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone)]
enum ProcExpr {
    Nil,
    Bool(bool),
    Num(f64),
    Str(String),
    Var(String),
    Table(Vec<ProcTableField>),
    Index(Box<ProcExpr>, Box<ProcExpr>),
    Field(Box<ProcExpr>, String),
    Unary(UnaryOp, Box<ProcExpr>),
    Binary(BinOp, Box<ProcExpr>, Box<ProcExpr>),
    Call(Box<ProcExpr>, Vec<ProcExpr>),
    FuncLit {
        params: Vec<String>,
        body: Vec<ProcStmt>,
    },
}

struct ProcParser<'a> {
    skill_id: u16,
    tokens: &'a [ProcToken],
    pos: usize,
}

impl<'a> ProcParser<'a> {
    fn err(&self, reason: impl Into<String>) -> CombatError {
        CombatError::UnsupportedSkillScript {
            skill_id: self.skill_id,
            reason: reason.into(),
        }
    }

    fn peek(&self) -> Option<&'a ProcToken> {
        self.tokens.get(self.pos)
    }

    fn peek_n(&self, n: usize) -> Option<&'a ProcToken> {
        self.tokens.get(self.pos + n)
    }

    fn next(&mut self) -> Option<&'a ProcToken> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, expected: &ProcToken) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &ProcToken, what: &str) -> Result<(), CombatError> {
        if self.eat(expected) {
            Ok(())
        } else {
            Err(self.err(format!("expected {what}, found {:?}", self.peek())))
        }
    }

    fn expect_ident(&mut self) -> Result<String, CombatError> {
        match self.next() {
            Some(ProcToken::Ident(s)) => Ok(s.clone()),
            other => Err(self.err(format!("expected identifier, found {other:?}"))),
        }
    }

    fn at_block_end(&self, terminators: &[Kw]) -> bool {
        match self.peek() {
            None => true,
            Some(ProcToken::Kw(kw)) => terminators.contains(kw),
            _ => false,
        }
    }

    fn parse_chunk(&mut self, terminators: &[Kw]) -> Result<Vec<ProcStmt>, CombatError> {
        let mut stmts = Vec::new();
        while !self.at_block_end(terminators) {
            while self.eat(&ProcToken::Semi) {}
            if self.at_block_end(terminators) {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<ProcStmt, CombatError> {
        match self.peek() {
            Some(ProcToken::Kw(Kw::Local)) => {
                self.pos += 1;
                if self.eat(&ProcToken::Kw(Kw::Function)) {
                    let name = self.expect_ident()?;
                    let (params, body) = self.parse_func_body()?;
                    return Ok(ProcStmt::FuncDecl {
                        path: vec![name],
                        params,
                        body,
                        is_local: true,
                    });
                }
                let mut names = vec![self.expect_ident()?];
                while self.eat(&ProcToken::Comma) {
                    names.push(self.expect_ident()?);
                }
                let exprs = if self.eat(&ProcToken::Assign) {
                    self.parse_expr_list()?
                } else {
                    Vec::new()
                };
                Ok(ProcStmt::LocalAssign(names, exprs))
            }
            Some(ProcToken::Kw(Kw::Function)) => {
                self.pos += 1;
                let mut path = vec![self.expect_ident()?];
                while self.eat(&ProcToken::Dot) {
                    path.push(self.expect_ident()?);
                }
                let (params, body) = self.parse_func_body()?;
                Ok(ProcStmt::FuncDecl {
                    path,
                    params,
                    body,
                    is_local: false,
                })
            }
            Some(ProcToken::Kw(Kw::If)) => {
                self.pos += 1;
                let mut branches = Vec::new();
                let cond = self.parse_expr()?;
                self.expect(&ProcToken::Kw(Kw::Then), "`then`")?;
                let body = self.parse_chunk(&[Kw::Elseif, Kw::Else, Kw::End])?;
                branches.push((cond, body));

                while self.eat(&ProcToken::Kw(Kw::Elseif)) {
                    let c = self.parse_expr()?;
                    self.expect(&ProcToken::Kw(Kw::Then), "`then`")?;
                    let b = self.parse_chunk(&[Kw::Elseif, Kw::Else, Kw::End])?;
                    branches.push((c, b));
                }

                let else_body = if self.eat(&ProcToken::Kw(Kw::Else)) {
                    Some(self.parse_chunk(&[Kw::End])?)
                } else {
                    None
                };
                self.expect(&ProcToken::Kw(Kw::End), "`end`")?;
                Ok(ProcStmt::If {
                    branches,
                    else_body,
                })
            }
            Some(ProcToken::Kw(Kw::For)) => {
                self.pos += 1;
                let first_var = self.expect_ident()?;
                if self.eat(&ProcToken::Assign) {
                    let start = self.parse_expr()?;
                    self.expect(&ProcToken::Comma, "`,`")?;
                    let stop = self.parse_expr()?;
                    let step = if self.eat(&ProcToken::Comma) {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    self.expect(&ProcToken::Kw(Kw::Do), "`do`")?;
                    let body = self.parse_chunk(&[Kw::End])?;
                    self.expect(&ProcToken::Kw(Kw::End), "`end`")?;
                    Ok(ProcStmt::NumericFor {
                        var: first_var,
                        start,
                        stop,
                        step,
                        body,
                    })
                } else {
                    let mut vars = vec![first_var];
                    while self.eat(&ProcToken::Comma) {
                        vars.push(self.expect_ident()?);
                    }
                    self.expect(&ProcToken::Kw(Kw::In), "`in`")?;
                    let iter_exprs = self.parse_expr_list()?;
                    self.expect(&ProcToken::Kw(Kw::Do), "`do`")?;
                    let body = self.parse_chunk(&[Kw::End])?;
                    self.expect(&ProcToken::Kw(Kw::End), "`end`")?;
                    Ok(ProcStmt::GenericFor {
                        vars,
                        iter_exprs,
                        body,
                    })
                }
            }
            Some(ProcToken::Kw(Kw::While)) => {
                self.pos += 1;
                let cond = self.parse_expr()?;
                self.expect(&ProcToken::Kw(Kw::Do), "`do`")?;
                let body = self.parse_chunk(&[Kw::End])?;
                self.expect(&ProcToken::Kw(Kw::End), "`end`")?;
                Ok(ProcStmt::While { cond, body })
            }
            Some(ProcToken::Kw(Kw::Repeat)) => {
                self.pos += 1;
                let body = self.parse_chunk(&[Kw::Until])?;
                self.expect(&ProcToken::Kw(Kw::Until), "`until`")?;
                let cond = self.parse_expr()?;
                Ok(ProcStmt::Repeat { body, cond })
            }
            Some(ProcToken::Kw(Kw::Return)) => {
                self.pos += 1;
                let vals = if self.at_block_end(&[Kw::End, Kw::Else, Kw::Elseif, Kw::Until])
                    || matches!(self.peek(), Some(ProcToken::Semi))
                {
                    Vec::new()
                } else {
                    self.parse_expr_list()?
                };
                self.eat(&ProcToken::Semi);
                Ok(ProcStmt::Return(vals))
            }
            Some(ProcToken::Kw(Kw::Break)) => {
                self.pos += 1;
                self.eat(&ProcToken::Semi);
                Ok(ProcStmt::Break)
            }
            _ => {
                let first = self.parse_suffixed_expr()?;
                if matches!(self.peek(), Some(ProcToken::Assign | ProcToken::Comma)) {
                    let mut targets = vec![self.expr_to_lvalue(first)?];
                    while self.eat(&ProcToken::Comma) {
                        let next_expr = self.parse_suffixed_expr()?;
                        targets.push(self.expr_to_lvalue(next_expr)?);
                    }
                    self.expect(&ProcToken::Assign, "`=`")?;
                    let values = self.parse_expr_list()?;
                    Ok(ProcStmt::Assign(targets, values))
                } else {
                    Ok(ProcStmt::Expr(first))
                }
            }
        }
    }

    fn expr_to_lvalue(&self, expr: ProcExpr) -> Result<ProcLValue, CombatError> {
        match expr {
            ProcExpr::Var(name) => Ok(ProcLValue::Var(name)),
            ProcExpr::Index(base, key) => Ok(ProcLValue::Index(*base, *key)),
            ProcExpr::Field(base, field) => Ok(ProcLValue::Field(*base, field)),
            _ => Err(self.err("invalid assignment target")),
        }
    }

    fn parse_func_body(&mut self) -> Result<(Vec<String>, Vec<ProcStmt>), CombatError> {
        self.expect(&ProcToken::LParen, "`(`")?;
        let mut params = Vec::new();
        if !self.eat(&ProcToken::RParen) {
            loop {
                params.push(self.expect_ident()?);
                if !self.eat(&ProcToken::Comma) {
                    break;
                }
            }
            self.expect(&ProcToken::RParen, "`)`")?;
        }
        let body = self.parse_chunk(&[Kw::End])?;
        self.expect(&ProcToken::Kw(Kw::End), "`end`")?;
        Ok((params, body))
    }

    fn parse_expr_list(&mut self) -> Result<Vec<ProcExpr>, CombatError> {
        let mut list = vec![self.parse_expr()?];
        while self.eat(&ProcToken::Comma) {
            list.push(self.parse_expr()?);
        }
        Ok(list)
    }

    fn parse_expr(&mut self) -> Result<ProcExpr, CombatError> {
        self.parse_bin_expr(0)
    }

    fn binop_prec(tok: &ProcToken) -> Option<(u8, u8, BinOp)> {
        Some(match tok {
            ProcToken::Kw(Kw::Or) => (1, 2, BinOp::Or),
            ProcToken::Kw(Kw::And) => (3, 4, BinOp::And),
            ProcToken::Eq => (5, 6, BinOp::Eq),
            ProcToken::Neq => (5, 6, BinOp::Neq),
            ProcToken::Lt => (5, 6, BinOp::Lt),
            ProcToken::Le => (5, 6, BinOp::Le),
            ProcToken::Gt => (5, 6, BinOp::Gt),
            ProcToken::Ge => (5, 6, BinOp::Ge),
            ProcToken::Concat => (7, 7, BinOp::Concat), // right-associative
            ProcToken::Plus => (8, 9, BinOp::Add),
            ProcToken::Minus => (8, 9, BinOp::Sub),
            ProcToken::Star => (10, 11, BinOp::Mul),
            ProcToken::Slash => (10, 11, BinOp::Div),
            ProcToken::Percent => (10, 11, BinOp::Mod),
            ProcToken::Caret => (13, 13, BinOp::Pow), // right-associative
            _ => return None,
        })
    }

    fn parse_bin_expr(&mut self, min_prec: u8) -> Result<ProcExpr, CombatError> {
        let mut lhs = self.parse_unary_expr()?;
        while let Some(tok) = self.peek() {
            let Some((l_prec, r_prec, op)) = Self::binop_prec(tok) else {
                break;
            };
            if l_prec < min_prec {
                break;
            }
            self.pos += 1;
            let rhs = self.parse_bin_expr(r_prec)?;
            lhs = ProcExpr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary_expr(&mut self) -> Result<ProcExpr, CombatError> {
        // Lua unary operators (`not`, `#`, `-`) have precedence 12: looser than `^` (13) and tighter than `*`/`/`/`%` (10).
        const UNARY_PREC: u8 = 12;
        match self.peek() {
            Some(ProcToken::Minus) => {
                self.pos += 1;
                Ok(ProcExpr::Unary(
                    UnaryOp::Neg,
                    Box::new(self.parse_bin_expr(UNARY_PREC)?),
                ))
            }
            Some(ProcToken::Kw(Kw::Not)) => {
                self.pos += 1;
                Ok(ProcExpr::Unary(
                    UnaryOp::Not,
                    Box::new(self.parse_bin_expr(UNARY_PREC)?),
                ))
            }
            Some(ProcToken::Hash) => {
                self.pos += 1;
                Ok(ProcExpr::Unary(
                    UnaryOp::Len,
                    Box::new(self.parse_bin_expr(UNARY_PREC)?),
                ))
            }
            _ => self.parse_suffixed_expr(),
        }
    }

    fn parse_suffixed_expr(&mut self) -> Result<ProcExpr, CombatError> {
        let mut expr = self.parse_primary_expr()?;
        loop {
            match self.peek() {
                Some(ProcToken::Dot) => {
                    self.pos += 1;
                    let field = self.expect_ident()?;
                    expr = ProcExpr::Field(Box::new(expr), field);
                }
                Some(ProcToken::LBracket) => {
                    self.pos += 1;
                    let key = self.parse_expr()?;
                    self.expect(&ProcToken::RBracket, "`]`")?;
                    expr = ProcExpr::Index(Box::new(expr), Box::new(key));
                }
                Some(ProcToken::LParen) => {
                    self.pos += 1;
                    let args = if self.eat(&ProcToken::RParen) {
                        Vec::new()
                    } else {
                        let a = self.parse_expr_list()?;
                        self.expect(&ProcToken::RParen, "`)`")?;
                        a
                    };
                    expr = ProcExpr::Call(Box::new(expr), args);
                }
                Some(ProcToken::LBrace) => {
                    let tbl = self.parse_table_expr()?;
                    expr = ProcExpr::Call(Box::new(expr), vec![tbl]);
                }
                Some(ProcToken::Str(s)) => {
                    let s = s.clone();
                    self.pos += 1;
                    expr = ProcExpr::Call(Box::new(expr), vec![ProcExpr::Str(s)]);
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary_expr(&mut self) -> Result<ProcExpr, CombatError> {
        match self.next().cloned() {
            Some(ProcToken::Kw(Kw::Nil)) => Ok(ProcExpr::Nil),
            Some(ProcToken::Kw(Kw::True)) => Ok(ProcExpr::Bool(true)),
            Some(ProcToken::Kw(Kw::False)) => Ok(ProcExpr::Bool(false)),
            Some(ProcToken::Num(n)) => Ok(ProcExpr::Num(n)),
            Some(ProcToken::Str(s)) => Ok(ProcExpr::Str(s)),
            Some(ProcToken::Ident(name)) => Ok(ProcExpr::Var(name)),
            Some(ProcToken::LParen) => {
                let inner = self.parse_expr()?;
                self.expect(&ProcToken::RParen, "`)`")?;
                Ok(inner)
            }
            Some(ProcToken::LBrace) => {
                self.pos -= 1;
                self.parse_table_expr()
            }
            Some(ProcToken::Kw(Kw::Function)) => {
                let (params, body) = self.parse_func_body()?;
                Ok(ProcExpr::FuncLit { params, body })
            }
            other => Err(self.err(format!("unexpected token in expression: {other:?}"))),
        }
    }

    fn parse_table_expr(&mut self) -> Result<ProcExpr, CombatError> {
        self.expect(&ProcToken::LBrace, "`{`")?;
        let mut fields = Vec::new();
        while !self.eat(&ProcToken::RBrace) {
            if self.eat(&ProcToken::LBracket) {
                let key = self.parse_expr()?;
                self.expect(&ProcToken::RBracket, "`]`")?;
                self.expect(&ProcToken::Assign, "`=`")?;
                let val = self.parse_expr()?;
                fields.push(ProcTableField::Keyed(key, val));
            } else if matches!(self.peek(), Some(ProcToken::Ident(_)))
                && matches!(self.peek_n(1), Some(ProcToken::Assign))
            {
                let name = self.expect_ident()?;
                self.expect(&ProcToken::Assign, "`=`")?;
                let val = self.parse_expr()?;
                fields.push(ProcTableField::Named(name, val));
            } else {
                fields.push(ProcTableField::Positional(self.parse_expr()?));
            }
            if !self.eat(&ProcToken::Comma) && !self.eat(&ProcToken::Semi) {
                self.expect(&ProcToken::RBrace, "`}`")?;
                break;
            }
        }
        Ok(ProcExpr::Table(fields))
    }
}

#[derive(Debug, Clone)]
enum LuaVal {
    Nil,
    Bool(bool),
    Num(f64),
    Str(String),
    Table(Rc<RefCell<LuaTable>>),
    Builtin(BuiltinFn),
    Closure(Rc<LuaClosure>),
}

impl LuaVal {
    fn type_name(&self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Bool(_) => "boolean",
            Self::Num(_) => "number",
            Self::Str(_) => "string",
            Self::Table(_) => "table",
            Self::Builtin(_) | Self::Closure(_) => "function",
        }
    }

    fn is_truthy(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    fn as_number(&self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(*n),
            Self::Str(s) => s.trim().parse::<f64>().ok(),
            _ => None,
        }
    }

    fn to_lua_string(&self) -> Option<String> {
        match self {
            Self::Str(s) => Some(s.clone()),
            Self::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    Some(format!("{}", *n as i64))
                } else {
                    Some(format!("{n}"))
                }
            }
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
struct LuaTable {
    array: BTreeMap<i64, LuaVal>,
    map: HashMap<String, LuaVal>,
}

impl LuaTable {
    fn get(&self, key: &LuaVal) -> LuaVal {
        match key {
            LuaVal::Num(n) if n.fract() == 0.0 => {
                self.array.get(&(*n as i64)).cloned().unwrap_or(LuaVal::Nil)
            }
            LuaVal::Str(s) => self.map.get(s).cloned().unwrap_or(LuaVal::Nil),
            _ => LuaVal::Nil,
        }
    }

    fn set(&mut self, key: LuaVal, val: LuaVal) {
        match key {
            LuaVal::Num(n) if n.fract() == 0.0 => {
                let idx = n as i64;
                if matches!(val, LuaVal::Nil) {
                    self.array.remove(&idx);
                } else {
                    self.array.insert(idx, val);
                }
            }
            LuaVal::Str(s) => {
                if matches!(val, LuaVal::Nil) {
                    self.map.remove(&s);
                } else {
                    self.map.insert(s, val);
                }
            }
            _ => {}
        }
    }

    fn seq_len(&self) -> usize {
        let mut len = 0usize;
        while self.array.contains_key(&(len as i64 + 1)) {
            len += 1;
        }
        len
    }
}

#[derive(Debug, Clone, Copy)]
enum BuiltinFn {
    Include,
    Floor,
    Ceil,
    Abs,
    Min,
    Max,
    Mod,
    Tonumber,
    Tostring,
    Format,
    Getn,
    Link,
    Line,
    Conic,
    Pairs,
    Ipairs,
}

#[derive(Debug, Clone)]
struct LuaClosure {
    params: Vec<String>,
    body: Vec<ProcStmt>,
    upvalues: Vec<Rc<RefCell<HashMap<String, LuaVal>>>>,
}

enum ControlFlow {
    None,
    Return(Vec<LuaVal>),
    Break,
}

struct ProcVm {
    skill_id: u16,
    globals: HashMap<String, LuaVal>,
    scopes: Vec<Rc<RefCell<HashMap<String, LuaVal>>>>,
    steps: usize,
}

impl ProcVm {
    fn new(skill_id: u16) -> Self {
        let mut globals = HashMap::new();
        for (name, func) in [
            ("Include", BuiltinFn::Include),
            ("floor", BuiltinFn::Floor),
            ("ceil", BuiltinFn::Ceil),
            ("abs", BuiltinFn::Abs),
            ("min", BuiltinFn::Min),
            ("max", BuiltinFn::Max),
            ("mod", BuiltinFn::Mod),
            ("tonumber", BuiltinFn::Tonumber),
            ("tostring", BuiltinFn::Tostring),
            ("format", BuiltinFn::Format),
            ("getn", BuiltinFn::Getn),
            ("Link", BuiltinFn::Link),
            ("Line", BuiltinFn::Line),
            ("Conic", BuiltinFn::Conic),
            ("pairs", BuiltinFn::Pairs),
            ("ipairs", BuiltinFn::Ipairs),
        ] {
            globals.insert(name.to_string(), LuaVal::Builtin(func));
        }

        let math_tbl = Rc::new(RefCell::new(LuaTable::default()));
        {
            let mut m = math_tbl.borrow_mut();
            for (name, func) in [
                ("floor", BuiltinFn::Floor),
                ("ceil", BuiltinFn::Ceil),
                ("abs", BuiltinFn::Abs),
                ("min", BuiltinFn::Min),
                ("max", BuiltinFn::Max),
                ("mod", BuiltinFn::Mod),
                ("fmod", BuiltinFn::Mod),
            ] {
                m.map.insert(name.to_string(), LuaVal::Builtin(func));
            }
        }
        globals.insert("math".to_string(), LuaVal::Table(math_tbl));

        let string_tbl = Rc::new(RefCell::new(LuaTable::default()));
        string_tbl
            .borrow_mut()
            .map
            .insert("format".to_string(), LuaVal::Builtin(BuiltinFn::Format));
        globals.insert("string".to_string(), LuaVal::Table(string_tbl));

        let table_tbl = Rc::new(RefCell::new(LuaTable::default()));
        table_tbl
            .borrow_mut()
            .map
            .insert("getn".to_string(), LuaVal::Builtin(BuiltinFn::Getn));
        globals.insert("table".to_string(), LuaVal::Table(table_tbl));

        Self {
            skill_id,
            globals,
            scopes: Vec::new(),
            steps: 0,
        }
    }

    fn err(&self, reason: impl Into<String>) -> CombatError {
        CombatError::UnsupportedSkillScript {
            skill_id: self.skill_id,
            reason: reason.into(),
        }
    }

    fn tick_step(&mut self) -> Result<(), CombatError> {
        self.steps += 1;
        if self.steps > MAX_VM_STEPS {
            return Err(self.err("procedural GetSkillLevelData exceeded step limit"));
        }
        Ok(())
    }

    fn get_global(&self, name: &str) -> Option<LuaVal> {
        self.globals.get(name).cloned()
    }

    fn get_var(&self, name: &str) -> LuaVal {
        for scope in self.scopes.iter().rev() {
            if let Some(val) = scope.borrow().get(name) {
                return val.clone();
            }
        }
        self.globals.get(name).cloned().unwrap_or(LuaVal::Nil)
    }

    fn set_var(&mut self, name: &str, val: LuaVal) {
        for scope in self.scopes.iter().rev() {
            if scope.borrow().contains_key(name) {
                scope.borrow_mut().insert(name.to_string(), val);
                return;
            }
        }
        self.globals.insert(name.to_string(), val);
    }

    fn set_local(&mut self, name: &str, val: LuaVal) {
        if let Some(scope) = self.scopes.last() {
            scope.borrow_mut().insert(name.to_string(), val);
        } else {
            self.globals.insert(name.to_string(), val);
        }
    }

    fn exec_block(&mut self, stmts: &[ProcStmt]) -> Result<ControlFlow, CombatError> {
        let scope = Rc::new(RefCell::new(HashMap::new()));
        self.scopes.push(scope);
        let res = self.exec_stmts_in_current_scope(stmts);
        self.scopes.pop();
        res
    }

    fn exec_stmts_in_current_scope(
        &mut self,
        stmts: &[ProcStmt],
    ) -> Result<ControlFlow, CombatError> {
        for stmt in stmts {
            self.tick_step()?;
            match self.exec_stmt(stmt)? {
                ControlFlow::None => {}
                cf => return Ok(cf),
            }
        }
        Ok(ControlFlow::None)
    }

    fn exec_stmt(&mut self, stmt: &ProcStmt) -> Result<ControlFlow, CombatError> {
        match stmt {
            ProcStmt::LocalAssign(names, exprs) => {
                let vals = self.eval_expr_list(exprs)?;
                for (idx, name) in names.iter().enumerate() {
                    let v = vals.get(idx).cloned().unwrap_or(LuaVal::Nil);
                    self.set_local(name, v);
                }
            }
            ProcStmt::Assign(targets, exprs) => {
                let vals = self.eval_expr_list(exprs)?;
                for (idx, target) in targets.iter().enumerate() {
                    let v = vals.get(idx).cloned().unwrap_or(LuaVal::Nil);
                    match target {
                        ProcLValue::Var(name) => self.set_var(name, v),
                        ProcLValue::Index(base_e, key_e) => {
                            let base = self.eval_expr(base_e)?;
                            let key = self.eval_expr(key_e)?;
                            let LuaVal::Table(tbl) = base else {
                                return Err(self.err("attempted index assignment on non-table"));
                            };
                            tbl.borrow_mut().set(key, v);
                        }
                        ProcLValue::Field(base_e, field) => {
                            let base = self.eval_expr(base_e)?;
                            let LuaVal::Table(tbl) = base else {
                                return Err(self.err("attempted field assignment on non-table"));
                            };
                            tbl.borrow_mut().set(LuaVal::Str(field.clone()), v);
                        }
                    }
                }
            }
            ProcStmt::FuncDecl {
                path,
                params,
                body,
                is_local,
            } => {
                let closure = LuaVal::Closure(Rc::new(LuaClosure {
                    params: params.clone(),
                    body: body.clone(),
                    upvalues: self.scopes.clone(),
                }));
                if *is_local || path.len() == 1 {
                    if *is_local {
                        self.set_local(&path[0], closure);
                    } else {
                        self.set_var(&path[0], closure);
                    }
                } else {
                    let mut cur = self.get_var(&path[0]);
                    for part in &path[1..path.len() - 1] {
                        let LuaVal::Table(tbl) = cur else {
                            return Err(self.err("function declaration target is not a table"));
                        };
                        cur = tbl.borrow().map.get(part).cloned().unwrap_or(LuaVal::Nil);
                    }
                    let LuaVal::Table(tbl) = cur else {
                        return Err(self.err("function declaration target is not a table"));
                    };
                    tbl.borrow_mut()
                        .map
                        .insert(path[path.len() - 1].clone(), closure);
                }
            }
            ProcStmt::If {
                branches,
                else_body,
            } => {
                let mut taken = false;
                for (cond, body) in branches {
                    if self.eval_expr(cond)?.is_truthy() {
                        taken = true;
                        match self.exec_block(body)? {
                            ControlFlow::None => {}
                            cf => return Ok(cf),
                        }
                        break;
                    }
                }
                if !taken {
                    if let Some(body) = else_body {
                        match self.exec_block(body)? {
                            ControlFlow::None => {}
                            cf => return Ok(cf),
                        }
                    }
                }
            }
            ProcStmt::NumericFor {
                var,
                start,
                stop,
                step,
                body,
            } => {
                let start_n = self
                    .eval_expr(start)?
                    .as_number()
                    .ok_or_else(|| self.err("numeric `for` start must be a number"))?;
                let stop_n = self
                    .eval_expr(stop)?
                    .as_number()
                    .ok_or_else(|| self.err("numeric `for` stop must be a number"))?;
                let step_n = match step {
                    Some(e) => self
                        .eval_expr(e)?
                        .as_number()
                        .ok_or_else(|| self.err("numeric `for` step must be a number"))?,
                    None => 1.0,
                };
                if step_n == 0.0 {
                    return Err(self.err("numeric `for` step cannot be 0"));
                }
                let mut cur = start_n;
                loop {
                    self.tick_step()?;
                    if (step_n > 0.0 && cur > stop_n) || (step_n < 0.0 && cur < stop_n) {
                        break;
                    }
                    let scope = Rc::new(RefCell::new(HashMap::new()));
                    scope.borrow_mut().insert(var.clone(), LuaVal::Num(cur));
                    self.scopes.push(scope);
                    let cf = self.exec_stmts_in_current_scope(body);
                    self.scopes.pop();
                    match cf? {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(v) => return Ok(ControlFlow::Return(v)),
                    }
                    cur += step_n;
                }
            }
            ProcStmt::GenericFor {
                vars,
                iter_exprs,
                body,
            } => {
                let entries = self.eval_generic_for_entries(iter_exprs)?;
                for (k, v) in entries {
                    self.tick_step()?;
                    let scope = Rc::new(RefCell::new(HashMap::new()));
                    if let Some(k_name) = vars.first() {
                        scope.borrow_mut().insert(k_name.clone(), k);
                    }
                    if let Some(v_name) = vars.get(1) {
                        scope.borrow_mut().insert(v_name.clone(), v);
                    }
                    self.scopes.push(scope);
                    let cf = self.exec_stmts_in_current_scope(body);
                    self.scopes.pop();
                    match cf? {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(ret) => return Ok(ControlFlow::Return(ret)),
                    }
                }
            }
            ProcStmt::While { cond, body } => loop {
                self.tick_step()?;
                if !self.eval_expr(cond)?.is_truthy() {
                    break;
                }
                match self.exec_block(body)? {
                    ControlFlow::None => {}
                    ControlFlow::Break => break,
                    ControlFlow::Return(v) => return Ok(ControlFlow::Return(v)),
                }
            },
            ProcStmt::Repeat { body, cond } => loop {
                self.tick_step()?;
                let scope = Rc::new(RefCell::new(HashMap::new()));
                self.scopes.push(scope);
                let cf = self.exec_stmts_in_current_scope(body);
                let cond_res = match cf {
                    Ok(ControlFlow::None) => self.eval_expr(cond),
                    Ok(ControlFlow::Break) => {
                        self.scopes.pop();
                        break;
                    }
                    Ok(ControlFlow::Return(v)) => {
                        self.scopes.pop();
                        return Ok(ControlFlow::Return(v));
                    }
                    Err(e) => {
                        self.scopes.pop();
                        return Err(e);
                    }
                };
                self.scopes.pop();
                if cond_res?.is_truthy() {
                    break;
                }
            },
            ProcStmt::Return(exprs) => {
                let vals = self.eval_expr_list(exprs)?;
                return Ok(ControlFlow::Return(vals));
            }
            ProcStmt::Break => return Ok(ControlFlow::Break),
            ProcStmt::Expr(expr) => {
                let _ = self.eval_expr(expr)?;
            }
        }
        Ok(ControlFlow::None)
    }

    fn eval_generic_for_entries(
        &mut self,
        iter_exprs: &[ProcExpr],
    ) -> Result<Vec<(LuaVal, LuaVal)>, CombatError> {
        let Some(ProcExpr::Call(callee, args)) = iter_exprs.first() else {
            return Err(self.err("unsupported generic `for` iterator"));
        };
        let func = self.eval_expr(callee)?;
        let arg_vals = self.eval_expr_list(args)?;
        let Some(LuaVal::Table(tbl)) = arg_vals.first() else {
            return Err(self.err("iterator expects a table argument"));
        };
        let tbl = tbl.borrow();
        match func {
            LuaVal::Builtin(BuiltinFn::Ipairs) => {
                let mut out = Vec::new();
                let mut i = 1i64;
                while let Some(v) = tbl.array.get(&i) {
                    out.push((LuaVal::Num(i as f64), v.clone()));
                    i += 1;
                }
                Ok(out)
            }
            LuaVal::Builtin(BuiltinFn::Pairs) => {
                let mut out: Vec<(LuaVal, LuaVal)> = tbl
                    .array
                    .iter()
                    .map(|(k, v)| (LuaVal::Num(*k as f64), v.clone()))
                    .collect();
                let mut keys: Vec<&String> = tbl.map.keys().collect();
                keys.sort();
                for k in keys {
                    if let Some(v) = tbl.map.get(k) {
                        out.push((LuaVal::Str(k.clone()), v.clone()));
                    }
                }
                Ok(out)
            }
            _ => Err(self.err("unsupported generic `for` iterator function")),
        }
    }

    fn eval_expr_list(&mut self, exprs: &[ProcExpr]) -> Result<Vec<LuaVal>, CombatError> {
        let mut out = Vec::with_capacity(exprs.len());
        for expr in exprs {
            out.push(self.eval_expr(expr)?);
        }
        Ok(out)
    }

    fn eval_expr(&mut self, expr: &ProcExpr) -> Result<LuaVal, CombatError> {
        match expr {
            ProcExpr::Nil => Ok(LuaVal::Nil),
            ProcExpr::Bool(b) => Ok(LuaVal::Bool(*b)),
            ProcExpr::Num(n) => Ok(LuaVal::Num(*n)),
            ProcExpr::Str(s) => Ok(LuaVal::Str(s.clone())),
            ProcExpr::Var(name) => Ok(self.get_var(name)),
            ProcExpr::Table(fields) => {
                let mut tbl = LuaTable::default();
                let mut next_idx = 1i64;
                for f in fields {
                    match f {
                        ProcTableField::Positional(e) => {
                            let val = self.eval_expr(e)?;
                            tbl.set(LuaVal::Num(next_idx as f64), val);
                            next_idx += 1;
                        }
                        ProcTableField::Named(name, e) => {
                            let val = self.eval_expr(e)?;
                            tbl.set(LuaVal::Str(name.clone()), val);
                        }
                        ProcTableField::Keyed(k_e, v_e) => {
                            let k = self.eval_expr(k_e)?;
                            let v = self.eval_expr(v_e)?;
                            tbl.set(k, v);
                        }
                    }
                }
                Ok(LuaVal::Table(Rc::new(RefCell::new(tbl))))
            }
            ProcExpr::Index(base_e, key_e) => {
                let base = self.eval_expr(base_e)?;
                let key = self.eval_expr(key_e)?;
                let LuaVal::Table(tbl) = base else {
                    return Err(self.err(format!("cannot index {}", base.type_name())));
                };
                let val = tbl.borrow().get(&key);
                Ok(val)
            }
            ProcExpr::Field(base_e, field) => {
                let base = self.eval_expr(base_e)?;
                let LuaVal::Table(tbl) = base else {
                    return Err(self.err(format!(
                        "cannot access field `{field}` on {}",
                        base.type_name()
                    )));
                };
                let val = tbl.borrow().map.get(field).cloned().unwrap_or(LuaVal::Nil);
                Ok(val)
            }
            ProcExpr::Unary(op, inner) => {
                let v = self.eval_expr(inner)?;
                match op {
                    UnaryOp::Neg => {
                        let n = v
                            .as_number()
                            .ok_or_else(|| self.err("unary `-` on non-number"))?;
                        Ok(LuaVal::Num(-n))
                    }
                    UnaryOp::Not => Ok(LuaVal::Bool(!v.is_truthy())),
                    UnaryOp::Len => match v {
                        LuaVal::Str(s) => Ok(LuaVal::Num(s.len() as f64)),
                        LuaVal::Table(tbl) => Ok(LuaVal::Num(tbl.borrow().seq_len() as f64)),
                        _ => Err(self.err("`#` operator on unsupported type")),
                    },
                }
            }
            ProcExpr::Binary(BinOp::And, lhs_e, rhs_e) => {
                let lhs = self.eval_expr(lhs_e)?;
                if !lhs.is_truthy() {
                    Ok(lhs)
                } else {
                    self.eval_expr(rhs_e)
                }
            }
            ProcExpr::Binary(BinOp::Or, lhs_e, rhs_e) => {
                let lhs = self.eval_expr(lhs_e)?;
                if lhs.is_truthy() {
                    Ok(lhs)
                } else {
                    self.eval_expr(rhs_e)
                }
            }
            ProcExpr::Binary(op, lhs_e, rhs_e) => {
                let lhs = self.eval_expr(lhs_e)?;
                let rhs = self.eval_expr(rhs_e)?;
                self.eval_binary(*op, lhs, rhs)
            }
            ProcExpr::Call(callee_e, arg_exprs) => {
                let callee = self.eval_expr(callee_e)?;
                let args = self.eval_expr_list(arg_exprs)?;
                self.call_value(&callee, args).map_err(|err| match err {
                    CombatError::UnsupportedSkillScript { reason, .. }
                        if matches!(callee, LuaVal::Nil) =>
                    {
                        let callee_desc = match callee_e.as_ref() {
                            ProcExpr::Var(name) => name.clone(),
                            ProcExpr::Field(_, f) => f.clone(),
                            _ => "callback".to_string(),
                        };
                        CombatError::UnsupportedSkillScript {
                            skill_id: self.skill_id,
                            reason: format!(
                                "unsupported external/OS callback `{callee_desc}` ({reason})"
                            ),
                        }
                    }
                    other => other,
                })
            }
            ProcExpr::FuncLit { params, body } => Ok(LuaVal::Closure(Rc::new(LuaClosure {
                params: params.clone(),
                body: body.clone(),
                upvalues: self.scopes.clone(),
            }))),
        }
    }

    fn eval_binary(&self, op: BinOp, lhs: LuaVal, rhs: LuaVal) -> Result<LuaVal, CombatError> {
        match op {
            BinOp::Concat => {
                let ls = lhs
                    .to_lua_string()
                    .ok_or_else(|| self.err("cannot concatenate non-string/number"))?;
                let rs = rhs
                    .to_lua_string()
                    .ok_or_else(|| self.err("cannot concatenate non-string/number"))?;
                Ok(LuaVal::Str(format!("{ls}{rs}")))
            }
            BinOp::Eq => Ok(LuaVal::Bool(lua_eq(&lhs, &rhs))),
            BinOp::Neq => Ok(LuaVal::Bool(!lua_eq(&lhs, &rhs))),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let ord = match (&lhs, &rhs) {
                    (LuaVal::Num(a), LuaVal::Num(b)) => a.partial_cmp(b),
                    (LuaVal::Str(a), LuaVal::Str(b)) => Some(a.cmp(b)),
                    _ => {
                        return Err(self.err(format!(
                            "cannot compare {} and {}",
                            lhs.type_name(),
                            rhs.type_name()
                        )));
                    }
                }
                .ok_or_else(|| self.err("NaN comparison"))?;
                let res = match op {
                    BinOp::Lt => ord.is_lt(),
                    BinOp::Le => ord.is_le(),
                    BinOp::Gt => ord.is_gt(),
                    BinOp::Ge => ord.is_ge(),
                    _ => unreachable!(),
                };
                Ok(LuaVal::Bool(res))
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow => {
                let a = lhs
                    .as_number()
                    .ok_or_else(|| self.err("arithmetic on non-number"))?;
                let b = rhs
                    .as_number()
                    .ok_or_else(|| self.err("arithmetic on non-number"))?;
                let out = match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => {
                        if b == 0.0 {
                            return Err(self.err("division by zero"));
                        }
                        a / b
                    }
                    BinOp::Mod => {
                        if b == 0.0 {
                            return Err(self.err("modulo by zero"));
                        }
                        a - (a / b).floor() * b
                    }
                    BinOp::Pow => a.powf(b),
                    _ => unreachable!(),
                };
                Ok(LuaVal::Num(out))
            }
            BinOp::And | BinOp::Or => unreachable!(),
        }
    }

    fn call_value(&mut self, callee: &LuaVal, args: Vec<LuaVal>) -> Result<LuaVal, CombatError> {
        self.tick_step()?;
        match callee {
            LuaVal::Builtin(b) => self.call_builtin(*b, args),
            LuaVal::Closure(c) => {
                let mut saved_scopes = Vec::new();
                std::mem::swap(&mut self.scopes, &mut saved_scopes);
                self.scopes.extend(c.upvalues.iter().cloned());
                let param_scope = Rc::new(RefCell::new(HashMap::new()));
                for (idx, param) in c.params.iter().enumerate() {
                    let val = args.get(idx).cloned().unwrap_or(LuaVal::Nil);
                    param_scope.borrow_mut().insert(param.clone(), val);
                }
                self.scopes.push(param_scope);
                let cf = self.exec_stmts_in_current_scope(&c.body);
                self.scopes = saved_scopes;
                match cf? {
                    ControlFlow::Return(vals) => Ok(vals.into_iter().next().unwrap_or(LuaVal::Nil)),
                    ControlFlow::None | ControlFlow::Break => Ok(LuaVal::Nil),
                }
            }
            other => Err(self.err(format!(
                "attempt to call non-function `{}`",
                other.type_name()
            ))),
        }
    }

    fn call_builtin(&mut self, func: BuiltinFn, args: Vec<LuaVal>) -> Result<LuaVal, CombatError> {
        let num_arg = |i: usize| -> Result<f64, CombatError> {
            args.get(i)
                .and_then(LuaVal::as_number)
                .ok_or_else(|| self.err("expected numeric argument"))
        };
        match func {
            BuiltinFn::Include | BuiltinFn::Pairs | BuiltinFn::Ipairs => Ok(LuaVal::Nil),
            BuiltinFn::Floor => Ok(LuaVal::Num(num_arg(0)?.floor())),
            BuiltinFn::Ceil => Ok(LuaVal::Num(num_arg(0)?.ceil())),
            BuiltinFn::Abs => Ok(LuaVal::Num(num_arg(0)?.abs())),
            BuiltinFn::Min => {
                if args.is_empty() {
                    return Err(self.err("min() requires at least 1 argument"));
                }
                let mut best = num_arg(0)?;
                for idx in 1..args.len() {
                    best = best.min(num_arg(idx)?);
                }
                Ok(LuaVal::Num(best))
            }
            BuiltinFn::Max => {
                if args.is_empty() {
                    return Err(self.err("max() requires at least 1 argument"));
                }
                let mut best = num_arg(0)?;
                for idx in 1..args.len() {
                    best = best.max(num_arg(idx)?);
                }
                Ok(LuaVal::Num(best))
            }
            BuiltinFn::Mod => {
                let a = num_arg(0)?;
                let b = num_arg(1)?;
                if b == 0.0 {
                    return Err(self.err("mod() divisor is zero"));
                }
                Ok(LuaVal::Num(a % b))
            }
            BuiltinFn::Tonumber => Ok(args
                .first()
                .and_then(LuaVal::as_number)
                .map_or(LuaVal::Nil, LuaVal::Num)),
            BuiltinFn::Tostring => {
                let s = match args.first().unwrap_or(&LuaVal::Nil) {
                    LuaVal::Nil => "nil".to_string(),
                    LuaVal::Bool(b) => b.to_string(),
                    v => v
                        .to_lua_string()
                        .unwrap_or_else(|| v.type_name().to_string()),
                };
                Ok(LuaVal::Str(s))
            }
            BuiltinFn::Format => {
                let Some(LuaVal::Str(fmt)) = args.first() else {
                    return Err(self.err("format() requires format string"));
                };
                format_lua_string(self.skill_id, fmt, &args[1..]).map(LuaVal::Str)
            }
            BuiltinFn::Getn => {
                let Some(LuaVal::Table(tbl)) = args.first() else {
                    return Err(self.err("getn() requires table"));
                };
                Ok(LuaVal::Num(tbl.borrow().seq_len() as f64))
            }
            BuiltinFn::Line => {
                let (x, x1, y1, x2, y2) = (
                    num_arg(0)?,
                    num_arg(1)?,
                    num_arg(2)?,
                    num_arg(3)?,
                    num_arg(4)?,
                );
                if y1 == y2 || x1 == x2 {
                    Ok(LuaVal::Num(y2))
                } else {
                    Ok(LuaVal::Num((y2 - y1) * (x - x1) / (x2 - x1) + y1))
                }
            }
            BuiltinFn::Conic => {
                let (x, x1, y1, x2, y2) = (
                    num_arg(0)?,
                    num_arg(1)?,
                    num_arg(2)?,
                    num_arg(3)?,
                    num_arg(4)?,
                );
                if x1 < 0.0 || x2 < 0.0 {
                    Ok(LuaVal::Num(0.0))
                } else if y1 == y2 {
                    Ok(LuaVal::Num(y2))
                } else {
                    let denom = x1 * x1 - x2 * x2;
                    if denom == 0.0 {
                        Ok(LuaVal::Num(y2))
                    } else {
                        Ok(LuaVal::Num(
                            x * x * (y1 - y2) / denom + y1 - (y1 - y2) * x1 * x1 / denom,
                        ))
                    }
                }
            }
            BuiltinFn::Link => self.eval_lua_link(num_arg(0)?, args.get(1)),
        }
    }

    fn eval_lua_link(
        &mut self,
        x: f64,
        points_val: Option<&LuaVal>,
    ) -> Result<LuaVal, CombatError> {
        let Some(LuaVal::Table(tbl)) = points_val else {
            return Err(self.err("Link() expects points table"));
        };
        let len = tbl.borrow().seq_len();
        if len < 2 {
            return Ok(LuaVal::Num(-1.0));
        }

        let mut pts: Vec<(f64, f64, LuaVal)> = Vec::with_capacity(len);
        {
            let tbl_ref = tbl.borrow();
            for idx in 1..=len {
                let LuaVal::Table(pt_tbl) = tbl_ref
                    .array
                    .get(&(idx as i64))
                    .cloned()
                    .unwrap_or(LuaVal::Nil)
                else {
                    return Err(self.err("Link() point entry must be a table"));
                };
                let pt_ref = pt_tbl.borrow();
                let px = pt_ref
                    .array
                    .get(&1)
                    .and_then(LuaVal::as_number)
                    .ok_or_else(|| self.err("Link() point missing level"))?;
                let py = pt_ref
                    .array
                    .get(&2)
                    .and_then(LuaVal::as_number)
                    .ok_or_else(|| self.err("Link() point missing value"))?;
                let curve = pt_ref.array.get(&3).cloned().unwrap_or(LuaVal::Nil);
                pts.push((px, py, curve));
            }
        }

        let (p1, p2, curve_fn) = if x < pts[0].0 {
            (&pts[0], &pts[1], &pts[0].2)
        } else if x > pts[len - 1].0 {
            (&pts[len - 2], &pts[len - 1], &pts[len - 1].2)
        } else {
            let mut right_idx = 1;
            for i in 1..len {
                if x >= pts[i - 1].0 && x <= pts[i].0 {
                    right_idx = i;
                    break;
                }
            }
            (&pts[right_idx - 1], &pts[right_idx], &pts[right_idx].2)
        };

        let call_args = vec![
            LuaVal::Num(x),
            LuaVal::Num(p1.0),
            LuaVal::Num(p1.1),
            LuaVal::Num(p2.0),
            LuaVal::Num(p2.1),
        ];
        match curve_fn {
            LuaVal::Nil => self.call_builtin(BuiltinFn::Line, call_args),
            LuaVal::Builtin(_) | LuaVal::Closure(_) => self.call_value(curve_fn, call_args),
            other => Err(self.err(format!(
                "invalid curve entry in Link(): {}",
                other.type_name()
            ))),
        }
    }
}

fn lua_eq(lhs: &LuaVal, rhs: &LuaVal) -> bool {
    match (lhs, rhs) {
        (LuaVal::Nil, LuaVal::Nil) => true,
        (LuaVal::Bool(a), LuaVal::Bool(b)) => a == b,
        (LuaVal::Num(a), LuaVal::Num(b)) => a == b,
        (LuaVal::Str(a), LuaVal::Str(b)) => a == b,
        (LuaVal::Table(a), LuaVal::Table(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn format_lua_string(skill_id: u16, fmt: &str, args: &[LuaVal]) -> Result<String, CombatError> {
    let mut out = String::with_capacity(fmt.len());
    let bytes = fmt.as_bytes();
    let mut i = 0;
    let mut arg_idx = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            let ch = fmt[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'%' {
            out.push('%');
            i += 1;
            continue;
        }
        let spec_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'.' | b'-' | b'+'))
        {
            i += 1;
        }
        if i >= bytes.len() {
            return Err(CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "unterminated format specifier".to_string(),
            });
        }
        let spec = bytes[i];
        i += 1;
        let val = args.get(arg_idx).unwrap_or(&LuaVal::Nil);
        arg_idx += 1;
        match spec {
            b'd' | b'i' | b'u' => {
                let n = val
                    .as_number()
                    .ok_or_else(|| CombatError::UnsupportedSkillScript {
                        skill_id,
                        reason: "format %d requires number".to_string(),
                    })?;
                out.push_str(&(n.trunc() as i64).to_string());
            }
            b'f' => {
                let n = val
                    .as_number()
                    .ok_or_else(|| CombatError::UnsupportedSkillScript {
                        skill_id,
                        reason: "format %f requires number".to_string(),
                    })?;
                let mod_str = &fmt[spec_start..i - 1];
                if let Some(prec) = mod_str
                    .strip_prefix('.')
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    out.push_str(&format!("{n:.prec$}"));
                } else {
                    out.push_str(&format!("{n:.6}"));
                }
            }
            b's' => {
                let s = val
                    .to_lua_string()
                    .unwrap_or_else(|| val.type_name().to_string());
                out.push_str(&s);
            }
            other => {
                return Err(CombatError::UnsupportedSkillScript {
                    skill_id,
                    reason: format!("unsupported format specifier %{}", other as char),
                });
            }
        }
    }
    Ok(out)
}
