use mlua::Lua;

use crate::error::ScriptError;

const VARARG_PREAMBLE: &[u8] = b" local arg = {...}; arg.n = select('#', ...);";

const LUA4_GLOBALS_PREAMBLE: &str = r#"
getn = function(t)
    if type(t.n) == "number" then
        return t.n
    end
    return #t
end
tinsert = function(t, ...)
    local argc = select('#', ...)
    if type(t.n) == "number" then
        local n = t.n
        if argc == 1 then
            local val = ...
            n = n + 1
            t[n] = val
            t.n = n
            return
        elseif argc == 2 then
            local pos, val = ...
            for i = n, pos, -1 do
                t[i + 1] = t[i]
            end
            t[pos] = val
            t.n = n + 1
            return
        end
    end
    return table.insert(t, ...)
end
tremove = function(t, pos)
    if type(t.n) == "number" then
        local n = t.n
        if n <= 0 then
            return nil
        end
        local idx = pos
        if idx == nil then
            idx = n
        end
        if idx < 1 or idx > n then
            return nil
        end
        local removed = t[idx]
        for i = idx, n - 1 do
            t[i] = t[i + 1]
        end
        t[n] = nil
        t.n = n - 1
        return removed
    end
    if pos == nil then
        return table.remove(t)
    end
    return table.remove(t, pos)
end
sort = table.sort

strfind = string.find
strlen = string.len
strsub = string.sub
strlower = string.lower
strupper = string.upper
format = string.format
gsub = string.gsub

abs = math.abs
floor = math.floor
ceil = math.ceil
mod = function(a, b)
    return a % b
end
random = math.random

openfile = function(...)
    return nil
end
write = function(...)
    return nil
end
closefile = function(...)
    return nil
end

do
    local next_tag = 100
    local tag_mts = {}
    local tag_methods = {}
    local event_to_mm = {
        index = "__index",
        gettable = "__index",
        settable = "__newindex",
        newindex = "__newindex",
        add = "__add",
        sub = "__sub",
        mul = "__mul",
        div = "__div",
        pow = "__pow",
        unm = "__unm",
        concat = "__concat",
        lt = "__lt",
        le = "__le",
        eq = "__eq",
        ["function"] = "__call",
    }
    newtag = function()
        next_tag = next_tag + 1
        local t = next_tag
        tag_mts[t] = { __lua4_tag = t }
        tag_methods[t] = {}
        return t
    end
    settag = function(tbl, t)
        if type(tbl) == "table" and tag_mts[t] ~= nil then
            setmetatable(tbl, tag_mts[t])
        end
        return tbl
    end
    settagmethod = function(t, event, method)
        local methods = tag_methods[t]
        local mt = tag_mts[t]
        if methods == nil or mt == nil then
            return nil
        end
        local prev = methods[event]
        methods[event] = method
        local mm = event_to_mm[event]
        if mm ~= nil then
            mt[mm] = method
        end
        return prev
    end
    gettagmethod = function(t, event)
        local methods = tag_methods[t]
        if methods == nil then
            return nil
        end
        return methods[event]
    end
    tag = function(val)
        if type(val) == "table" then
            local mt = getmetatable(val)
            if type(mt) == "table" and mt.__lua4_tag ~= nil then
                return mt.__lua4_tag
            end
        end
        return type(val)
    end
end
"#;

/// Normalizes legacy Lua 4.0 syntax (`for k, v in tbl do`, implicit vararg `arg`, `%upvalue` -> lexical)
/// at the byte level so raw TCVN3/GBK bytes (`0x80..=0xFF`) in string literals pass through verbatim.
/// See docs/evidence/lua-vm-and-script-bindings.md §3.4, §4 (`U-18-1`), and Addendum (2026-12-05).
pub fn normalize_lua4_bytes(raw: &[u8]) -> Result<Vec<u8>, ScriptError> {
    let mut scanner = Scanner::new(raw);
    scanner.scan_range(0, raw.len(), false)?;
    Ok(scanner.out)
}

/// UTF-8 convenience wrapper over [`normalize_lua4_bytes`] for tests and UTF-8 sources.
pub fn normalize_lua4_chunk(source: &str) -> Result<String, ScriptError> {
    let bytes = normalize_lua4_bytes(source.as_bytes())?;
    String::from_utf8(bytes)
        .map_err(|err| ScriptError::Lua(mlua::Error::RuntimeError(err.to_string())))
}

/// Installs Lua 4.0 global stdlib shims (`getn`, `tinsert`, `tremove`, `sort`, `strfind`,
/// `strlen`, `strsub`, `strlower`, `strupper`, `format`, `gsub`, `abs`, `floor`, `ceil`,
/// `mod`, `random`, `newtag`, `settag`, `settagmethod`, `gettagmethod`, `tag`, and
/// sandboxed no-op `openfile`/`write`/`closefile`).
/// See docs/evidence/lua-vm-and-script-bindings.md §3.4.
pub fn install_lua4_globals(lua: &Lua) -> Result<(), ScriptError> {
    lua.load(LUA4_GLOBALS_PREAMBLE)
        .set_name("jx2_lua4_globals")
        .exec()?;
    Ok(())
}

struct Scanner<'a> {
    raw: &'a [u8],
    out: Vec<u8>,
}

impl<'a> Scanner<'a> {
    fn new(raw: &'a [u8]) -> Self {
        Self {
            raw,
            out: Vec::with_capacity(raw.len() + raw.len() / 16),
        }
    }

    fn scan_range(
        &mut self,
        start: usize,
        end: usize,
        initial_expr_value: bool,
    ) -> Result<(), ScriptError> {
        let mut pos = start;
        let mut prev_is_expr_value = initial_expr_value;

        while pos < end {
            let b = self.raw[pos];

            if is_ascii_whitespace(b) {
                let next = skip_whitespace(self.raw, pos, end);
                if self.raw[pos..next]
                    .iter()
                    .any(|&c| c == b'\n' || c == b'\r')
                {
                    prev_is_expr_value = false;
                }
                self.out.extend_from_slice(&self.raw[pos..next]);
                pos = next;
                continue;
            }

            if b == b'-' && pos + 1 < end && self.raw[pos + 1] == b'-' {
                let next = consume_comment(self.raw, pos, end);
                if self.raw[pos..next]
                    .iter()
                    .any(|&c| c == b'\n' || c == b'\r')
                {
                    prev_is_expr_value = false;
                }
                self.out.extend_from_slice(&self.raw[pos..next]);
                pos = next;
                continue;
            }

            if b == b'"' || b == b'\'' {
                let next = consume_short_string(self.raw, pos, end);
                self.out.extend_from_slice(&self.raw[pos..next]);
                pos = next;
                prev_is_expr_value = true;
                continue;
            }

            if b == b'[' {
                if let Some((eq_count, body_start)) = match_long_bracket_open(self.raw, pos, end) {
                    let next = consume_long_bracket_body(self.raw, body_start, end, eq_count);
                    self.out.extend_from_slice(&self.raw[pos..next]);
                    pos = next;
                    prev_is_expr_value = true;
                    continue;
                }
            }

            if b == b'%' {
                if !prev_is_expr_value && pos + 1 < end && is_ident_start(self.raw[pos + 1]) {
                    // Strip Lua 4.0 '%' upvalue prefix so Lua 5.4 resolves it as a lexical upvalue.
                    pos += 1;
                    continue;
                }
                self.out.push(b);
                pos += 1;
                prev_is_expr_value = false;
                continue;
            }

            if is_ident_start(b) {
                let ident_end = consume_ident(self.raw, pos, end);
                let ident = &self.raw[pos..ident_end];

                if ident == b"for" {
                    if let Some(m) = try_match_table_for(self.raw, ident_end, end) {
                        if !starts_with_known_iterator(&self.raw[m.expr_start..m.expr_end]) {
                            self.out.extend_from_slice(&self.raw[pos..m.expr_start]);
                            self.out.extend_from_slice(b"pairs(");
                            self.scan_range(m.expr_start, m.expr_end, false)?;
                            self.out.push(b')');
                            self.out.extend_from_slice(&self.raw[m.expr_end..m.do_end]);
                            pos = m.do_end;
                            prev_is_expr_value = false;
                            continue;
                        }
                    }
                    self.out.extend_from_slice(ident);
                    pos = ident_end;
                    prev_is_expr_value = false;
                    continue;
                }

                if ident == b"function" {
                    if let Some((close_end, is_vararg)) =
                        try_parse_function_header(self.raw, ident_end, end)
                    {
                        self.out.extend_from_slice(&self.raw[pos..close_end]);
                        if is_vararg {
                            self.out.extend_from_slice(VARARG_PREAMBLE);
                        }
                        pos = close_end;
                        prev_is_expr_value = false;
                        continue;
                    }
                    self.out.extend_from_slice(ident);
                    pos = ident_end;
                    prev_is_expr_value = false;
                    continue;
                }

                self.out.extend_from_slice(ident);
                pos = ident_end;
                prev_is_expr_value =
                    matches!(ident, b"true" | b"false" | b"nil") || !is_lua_keyword(ident);
                continue;
            }

            if b.is_ascii_digit()
                || (b == b'.' && pos + 1 < end && self.raw[pos + 1].is_ascii_digit())
            {
                let next = consume_number(self.raw, pos, end);
                self.out.extend_from_slice(&self.raw[pos..next]);
                pos = next;
                prev_is_expr_value = true;
                continue;
            }

            if b == b'.' {
                if pos + 2 < end && self.raw[pos + 1] == b'.' && self.raw[pos + 2] == b'.' {
                    self.out.extend_from_slice(b"...");
                    pos += 3;
                    prev_is_expr_value = true;
                    continue;
                }
                if pos + 1 < end && self.raw[pos + 1] == b'.' {
                    self.out.extend_from_slice(b"..");
                    pos += 2;
                    prev_is_expr_value = false;
                    continue;
                }
            }

            self.out.push(b);
            pos += 1;
            prev_is_expr_value = matches!(b, b')' | b']' | b'}');
        }

        Ok(())
    }
}

struct TableForMatch {
    expr_start: usize,
    expr_end: usize,
    do_end: usize,
}

fn try_match_table_for(raw: &[u8], after_for: usize, end: usize) -> Option<TableForMatch> {
    let mut p = skip_ws_and_comments(raw, after_for, end);
    if p >= end || !is_ident_start(raw[p]) {
        return None;
    }
    p = consume_ident(raw, p, end);
    p = skip_ws_and_comments(raw, p, end);
    if p >= end || raw[p] != b',' {
        return None;
    }
    p = skip_ws_and_comments(raw, p + 1, end);
    if p >= end || !is_ident_start(raw[p]) {
        return None;
    }
    p = consume_ident(raw, p, end);
    p = skip_ws_and_comments(raw, p, end);
    if p >= end || !is_ident_start(raw[p]) {
        return None;
    }
    let in_end = consume_ident(raw, p, end);
    if &raw[p..in_end] != b"in" {
        return None;
    }

    let expr_start = skip_ws_and_comments(raw, in_end, end);
    if expr_start >= end {
        return None;
    }

    let mut q = expr_start;
    let mut bracket_depth = 0usize;
    let mut block_depth = 0usize;
    let mut last_token_end = expr_start;

    while q < end {
        let b = raw[q];
        if is_ascii_whitespace(b) {
            q = skip_whitespace(raw, q, end);
            continue;
        }
        if b == b'-' && q + 1 < end && raw[q + 1] == b'-' {
            q = consume_comment(raw, q, end);
            continue;
        }
        if b == b'"' || b == b'\'' {
            q = consume_short_string(raw, q, end);
            last_token_end = q;
            continue;
        }
        if b == b'[' {
            if let Some((eq_count, body_start)) = match_long_bracket_open(raw, q, end) {
                q = consume_long_bracket_body(raw, body_start, end, eq_count);
                last_token_end = q;
                continue;
            }
        }
        if is_ident_start(b) {
            let id_end = consume_ident(raw, q, end);
            let ident = &raw[q..id_end];
            if bracket_depth == 0 && block_depth == 0 && ident == b"do" {
                if last_token_end == expr_start {
                    return None;
                }
                return Some(TableForMatch {
                    expr_start,
                    expr_end: last_token_end,
                    do_end: id_end,
                });
            }
            if matches!(ident, b"do" | b"if" | b"function") {
                block_depth += 1;
            } else if ident == b"end" {
                if block_depth == 0 && bracket_depth == 0 {
                    return None;
                }
                block_depth = block_depth.saturating_sub(1);
            }
            q = id_end;
            last_token_end = q;
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && q + 1 < end && raw[q + 1].is_ascii_digit()) {
            q = consume_number(raw, q, end);
            last_token_end = q;
            continue;
        }
        match b {
            b'(' | b'[' | b'{' => bracket_depth += 1,
            b')' | b']' | b'}' => {
                if bracket_depth == 0 {
                    return None;
                }
                bracket_depth -= 1;
            }
            b',' | b';' if bracket_depth == 0 && block_depth == 0 => return None,
            _ => {}
        }
        q += 1;
        last_token_end = q;
    }

    None
}

fn starts_with_known_iterator(expr: &[u8]) -> bool {
    let end = expr.len();
    let p = skip_ws_and_comments(expr, 0, end);
    if p >= end || !is_ident_start(expr[p]) {
        return false;
    }
    let id_end = consume_ident(expr, p, end);
    let first = &expr[p..id_end];

    if first == b"next" {
        return true;
    }

    let after_first = skip_ws_and_comments(expr, id_end, end);
    if matches!(first, b"pairs" | b"ipairs" | b"gmatch") {
        return after_first < end && expr[after_first] == b'(';
    }

    if first == b"string" && after_first < end && expr[after_first] == b'.' {
        let member_start = skip_ws_and_comments(expr, after_first + 1, end);
        if member_start < end && is_ident_start(expr[member_start]) {
            let member_end = consume_ident(expr, member_start, end);
            if &expr[member_start..member_end] == b"gmatch" {
                let after_member = skip_ws_and_comments(expr, member_end, end);
                return after_member < end && expr[after_member] == b'(';
            }
        }
    }

    false
}

fn try_parse_function_header(raw: &[u8], after_func: usize, end: usize) -> Option<(usize, bool)> {
    let mut p = skip_ws_and_comments(raw, after_func, end);

    if p < end && is_ident_start(raw[p]) {
        p = consume_ident(raw, p, end);
        loop {
            let q = skip_ws_and_comments(raw, p, end);
            if q < end && raw[q] == b'.' {
                let next_id = skip_ws_and_comments(raw, q + 1, end);
                if next_id < end && is_ident_start(raw[next_id]) {
                    p = consume_ident(raw, next_id, end);
                    continue;
                }
                return None;
            }
            p = q;
            break;
        }
        if p < end && raw[p] == b':' {
            let method_id = skip_ws_and_comments(raw, p + 1, end);
            if method_id < end && is_ident_start(raw[method_id]) {
                p = consume_ident(raw, method_id, end);
                p = skip_ws_and_comments(raw, p, end);
            } else {
                return None;
            }
        }
    }

    if p >= end || raw[p] != b'(' {
        return None;
    }
    p += 1;

    let mut last_was_vararg = false;
    while p < end {
        p = skip_ws_and_comments(raw, p, end);
        if p >= end {
            return None;
        }
        if raw[p] == b')' {
            return Some((p + 1, last_was_vararg));
        }
        if p + 2 < end && &raw[p..p + 3] == b"..." {
            last_was_vararg = true;
            p += 3;
            continue;
        }
        if is_ident_start(raw[p]) {
            last_was_vararg = false;
            p = consume_ident(raw, p, end);
            continue;
        }
        if raw[p] == b',' {
            last_was_vararg = false;
            p += 1;
            continue;
        }
        return None;
    }

    None
}

fn is_ascii_whitespace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0B | 0x0C)
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_lua_keyword(ident: &[u8]) -> bool {
    matches!(
        ident,
        b"and"
            | b"break"
            | b"do"
            | b"else"
            | b"elseif"
            | b"end"
            | b"false"
            | b"for"
            | b"function"
            | b"goto"
            | b"if"
            | b"in"
            | b"local"
            | b"nil"
            | b"not"
            | b"or"
            | b"repeat"
            | b"return"
            | b"then"
            | b"true"
            | b"until"
            | b"while"
    )
}

fn skip_whitespace(raw: &[u8], mut pos: usize, end: usize) -> usize {
    while pos < end && is_ascii_whitespace(raw[pos]) {
        pos += 1;
    }
    pos
}

fn skip_ws_and_comments(raw: &[u8], mut pos: usize, end: usize) -> usize {
    loop {
        pos = skip_whitespace(raw, pos, end);
        if pos + 1 < end && raw[pos] == b'-' && raw[pos + 1] == b'-' {
            pos = consume_comment(raw, pos, end);
            continue;
        }
        return pos;
    }
}

fn consume_ident(raw: &[u8], mut pos: usize, end: usize) -> usize {
    pos += 1;
    while pos < end && is_ident_continue(raw[pos]) {
        pos += 1;
    }
    pos
}

fn consume_comment(raw: &[u8], pos: usize, end: usize) -> usize {
    if let Some((eq_count, body_start)) = match_long_bracket_open(raw, pos + 2, end) {
        return consume_long_bracket_body(raw, body_start, end, eq_count);
    }
    let mut i = pos + 2;
    while i < end && raw[i] != b'\n' {
        i += 1;
    }
    i
}

fn consume_short_string(raw: &[u8], pos: usize, end: usize) -> usize {
    let quote = raw[pos];
    let mut i = pos + 1;
    while i < end {
        let b = raw[i];
        if b == b'\\' {
            if i + 2 < end && raw[i + 1] == b'\r' && raw[i + 2] == b'\n' {
                i += 3;
            } else {
                i = (i + 2).min(end);
            }
            continue;
        }
        if b == quote {
            return i + 1;
        }
        if b == b'\n' {
            return i;
        }
        i += 1;
    }
    end
}

fn match_long_bracket_open(raw: &[u8], pos: usize, end: usize) -> Option<(usize, usize)> {
    if pos >= end || raw[pos] != b'[' {
        return None;
    }
    let mut eq_count = 0usize;
    let mut i = pos + 1;
    while i < end && raw[i] == b'=' {
        eq_count += 1;
        i += 1;
    }
    if i < end && raw[i] == b'[' {
        Some((eq_count, i + 1))
    } else {
        None
    }
}

fn consume_long_bracket_body(raw: &[u8], body_start: usize, end: usize, eq_count: usize) -> usize {
    let mut i = body_start;
    while i < end {
        if raw[i] == b']' {
            let close_end = i + 2 + eq_count;
            if close_end <= end
                && raw[i + 1..i + 1 + eq_count].iter().all(|&b| b == b'=')
                && raw[i + 1 + eq_count] == b']'
            {
                return close_end;
            }
        }
        i += 1;
    }
    end
}

fn consume_number(raw: &[u8], pos: usize, end: usize) -> usize {
    let mut i = pos;
    let is_hex = i + 1 < end && raw[i] == b'0' && (raw[i + 1] == b'x' || raw[i + 1] == b'X');
    if is_hex {
        i += 2;
        while i < end && (raw[i].is_ascii_hexdigit() || raw[i] == b'.') {
            i += 1;
        }
        if i < end && (raw[i] == b'p' || raw[i] == b'P') {
            i += 1;
            if i < end && (raw[i] == b'+' || raw[i] == b'-') {
                i += 1;
            }
            while i < end && raw[i].is_ascii_digit() {
                i += 1;
            }
        }
        return i;
    }

    while i < end && (raw[i].is_ascii_digit() || raw[i] == b'.') {
        if raw[i] == b'.' && i + 1 < end && raw[i + 1] == b'.' {
            break;
        }
        i += 1;
    }
    if i < end && (raw[i] == b'e' || raw[i] == b'E') {
        i += 1;
        if i < end && (raw[i] == b'+' || raw[i] == b'-') {
            i += 1;
        }
        while i < end && raw[i].is_ascii_digit() {
            i += 1;
        }
    }
    i
}
