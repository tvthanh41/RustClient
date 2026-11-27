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

/// Scans raw Lua bytes (outside comments and quoted strings) for `function GetSkillLevelData`,
/// tolerating procedural Lua operators so overrides always report the procedural-override reason.
fn has_procedural_get_skill_level_data(bytes: &[u8]) -> bool {
    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let mut prev_was_function = false;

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
        if b == b'"' || b == b'\'' {
            prev_was_function = false;
            match scan_quoted_string(0, bytes, i, b) {
                Ok((_, next_i)) => i = next_i,
                Err(_) => break,
            }
            continue;
        }
        if b >= 0x81 {
            prev_was_function = false;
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
            if prev_was_function && ident == b"GetSkillLevelData" {
                return true;
            }
            prev_was_function = ident == b"function";
            continue;
        }
        prev_was_function = false;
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
        return Err(CombatError::UnsupportedSkillScript {
            skill_id,
            reason: "procedural `function GetSkillLevelData` override is not supported".to_string(),
        });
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
