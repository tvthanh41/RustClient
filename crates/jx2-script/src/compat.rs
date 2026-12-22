use mlua::Lua;

use crate::error::ScriptError;

const VARARG_PREAMBLE: &[u8] = b" local arg = {...}; arg.n = select('#', ...);";

// Also installs `foreach`, `foreachi`, `dostring`, `unpack`, `call`, `strbyte`, `strchar`, `strrep`, math shims,
// `PI`, `getglobal`/`setglobal`/`globals`, safe UTC `date`/`clock`, numeric `tag()`, and decoupled tag methods.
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

foreach = function(t, f) for k, v in pairs(t) do local r = f(k, v); if r ~= nil then return r end end end
foreachi = function(t, f) local n = getn(t); for i = 1, n do local r = f(i, t[i]); if r ~= nil then return r end end end
dostring = function(s) local fn, err = load(s, "dostring", "t", _ENV); if not fn then error(err) end; return fn() end
unpack = function(t, i, j) if i == nil then i = 1 end; if j == nil then j = t.n or #t end; return table.unpack(t, i, j) end
call = function(f, ...) if select('#', ...) == 1 and type((...)) == "table" then return f(unpack((...))) end; return f(...) end
strbyte = string.byte; strchar = string.char; strrep = string.rep
sin = math.sin; cos = math.cos; tan = math.tan; asin = math.asin; acos = math.acos; atan = math.atan
atan2 = function(y, x) return math.atan(y, x) end
sqrt = math.sqrt; log = math.log; log10 = math.log10 or function(x) return math.log(x, 10) end
exp = math.exp; deg = math.deg; rad = math.rad; min = math.min; max = math.max; randomseed = math.randomseed; PI = math.pi
local __lua4_globals = _ENV
getglobal = function(n) return __lua4_globals[n] end
setglobal = function(n, v) __lua4_globals[n] = v end
globals = function() return __lua4_globals end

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
        if event == "gettable" or event == "index" then
            if methods.gettable ~= nil or methods.index ~= nil then
                mt.__index = mt.__index or function(tbl, key)
                    local m = tag_methods[t]
                    local fn = m.gettable or m.index
                    if fn then return fn(tbl, key) end
                end
            else
                mt.__index = nil
            end
        elseif event == "settable" or event == "newindex" then
            if methods.settable ~= nil or methods.newindex ~= nil then
                mt.__newindex = mt.__newindex or function(tbl, key, val)
                    local m = tag_methods[t]
                    local fn = m.settable or m.newindex
                    if fn then return fn(tbl, key, val) end
                end
            else
                mt.__newindex = nil
            end
        else
            local mm = event_to_mm[event]
            if mm ~= nil then
                mt[mm] = method
            end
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
        local tp = type(val)
        if tp == "table" then
            local mt = getmetatable(val)
            if type(mt) == "table" and mt.__lua4_tag ~= nil then
                return mt.__lua4_tag
            end
            return 3
        elseif tp == "nil" then
            return 0
        elseif tp == "number" or tp == "boolean" then
            return 1
        elseif tp == "string" then
            return 2
        elseif tp == "function" then
            return 4
        else
            return 5
        end
    end
end
"#;

/// Normalizes legacy Lua 4.0 syntax (`for k, v in tbl do`, implicit vararg `arg`, creation-time `%upvalue` snapshots)
/// at the byte level so raw TCVN3/GBK bytes (`0x80..=0xFF`) in string literals pass through verbatim.
/// See docs/evidence/lua-vm-and-script-bindings.md §3.4, §4 (`U-18-1`), and docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §4.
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

/// Installs Lua 4.0 global stdlib shims, numeric `tag()`, decoupled tag methods, safe UTC `date`/`clock`,
/// and sandboxed no-op `openfile`/`write`/`closefile`.
/// See docs/evidence/lua-vm-and-script-bindings.md §3.4 and docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §4.
pub fn install_lua4_globals(lua: &Lua) -> Result<(), ScriptError> {
    lua.load(LUA4_GLOBALS_PREAMBLE)
        .set_name("jx2_lua4_globals")
        .exec()?;

    let globals = lua.globals();
    let start_instant = std::time::Instant::now();
    globals.set(
        "clock",
        lua.create_function(move |_, ()| Ok(start_instant.elapsed().as_secs_f64()))?,
    )?;
    globals.set(
        "date",
        lua.create_function(|_, (fmt, ts): (Option<String>, Option<i64>)| {
            let secs = ts.unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0)
            });
            let format_str = fmt.as_deref().unwrap_or("%Y-%m-%d %H:%M:%S");
            Ok(format_utc_timestamp(format_str, secs))
        })?,
    )?;
    Ok(())
}

fn format_utc_timestamp(fmt: &str, unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    let wday = (days + 4).rem_euclid(7);

    // Howard Hinnant civil_from_days (proleptic Gregorian calendar, UTC).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    let mut out = String::with_capacity(fmt.len() + 16);
    let mut chars = fmt.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('Y') => out.push_str(&format!("{year:04}")),
            Some('m') => out.push_str(&format!("{month:02}")),
            Some('d') => out.push_str(&format!("{day:02}")),
            Some('H') => out.push_str(&format!("{hour:02}")),
            Some('M') => out.push_str(&format!("{minute:02}")),
            Some('S') => out.push_str(&format!("{second:02}")),
            Some('w') => out.push_str(&format!("{wday}")),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

struct Scanner<'a> {
    raw: &'a [u8],
    out: Vec<u8>,
    enclosing_captures: Vec<Vec<Vec<u8>>>,
}

impl<'a> Scanner<'a> {
    fn new(raw: &'a [u8]) -> Self {
        Self {
            raw,
            out: Vec::with_capacity(raw.len() + raw.len() / 16),
            enclosing_captures: Vec::new(),
        }
    }

    fn emit_function_with_snapshots(
        &mut self,
        decl_start: usize,
        hdr: FunctionHeader,
        is_local: bool,
        end: usize,
    ) -> Result<Option<usize>, ScriptError> {
        let Some((body_end, end_kw_end)) = find_matching_end(self.raw, hdr.close_end, end) else {
            return Ok(None);
        };

        let saved_out =
            std::mem::replace(&mut self.out, Vec::with_capacity(body_end - hdr.close_end));
        self.enclosing_captures.push(Vec::new());
        let scan_res = self.scan_range(hdr.close_end, body_end, false);
        let direct_captures = self.enclosing_captures.pop().unwrap_or_default();
        let body_out = std::mem::replace(&mut self.out, saved_out);
        scan_res?;

        if direct_captures.is_empty() {
            self.out
                .extend_from_slice(&self.raw[decl_start..hdr.close_end]);
            if hdr.is_vararg {
                self.out.extend_from_slice(VARARG_PREAMBLE);
            }
            self.out.extend_from_slice(&body_out);
            self.out.extend_from_slice(&self.raw[body_end..end_kw_end]);
            return Ok(Some(end_kw_end));
        }

        if is_local {
            let (ns, ne) = hdr.name_span.expect("local function must have a name");
            let name = &self.raw[ns..ne];
            self.out.extend_from_slice(b"local ");
            self.out.extend_from_slice(name);
            self.out.extend_from_slice(b"; ");
            self.out.extend_from_slice(name);
            self.out.extend_from_slice(b" = ");
        } else if let Some((ns, ne)) = hdr.name_span {
            self.out.extend_from_slice(&self.raw[ns..ne]);
            if let Some((ms, me)) = hdr.method_span {
                self.out.push(b'.');
                self.out.extend_from_slice(&self.raw[ms..me]);
            }
            self.out.extend_from_slice(b" = ");
        }

        self.out.extend_from_slice(b"(function(");
        for (idx, cap) in direct_captures.iter().enumerate() {
            if idx > 0 {
                self.out.extend_from_slice(b", ");
            }
            self.out.extend_from_slice(b"__lua4_up_");
            self.out.extend_from_slice(cap);
        }
        self.out.extend_from_slice(b") return function(");

        let (ps, pe) = hdr.params_span;
        if hdr.method_span.is_some() {
            let params_empty = skip_ws_and_comments(self.raw, ps, pe) == pe;
            self.out.extend_from_slice(b"self");
            if !params_empty {
                self.out.extend_from_slice(b", ");
                self.out.extend_from_slice(&self.raw[ps..pe]);
            }
        } else {
            self.out.extend_from_slice(&self.raw[ps..pe]);
        }
        self.out.push(b')');
        if hdr.is_vararg {
            self.out.extend_from_slice(VARARG_PREAMBLE);
        }
        self.out.extend_from_slice(&body_out);
        self.out.extend_from_slice(&self.raw[body_end..end_kw_end]);
        self.out.extend_from_slice(b" end)(");

        for (idx, cap) in direct_captures.iter().enumerate() {
            if idx > 0 {
                self.out.extend_from_slice(b", ");
            }
            let captured_enclosing = self
                .enclosing_captures
                .iter()
                .any(|frame| frame.iter().any(|existing| existing == cap));
            if captured_enclosing {
                self.out.extend_from_slice(b"__lua4_up_");
            }
            self.out.extend_from_slice(cap);
        }
        self.out.push(b')');

        Ok(Some(end_kw_end))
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
                self.out.extend_from_slice(&self.raw[pos..next]);
                pos = next;
                continue;
            }

            if b == b'-' && pos + 1 < end && self.raw[pos + 1] == b'-' {
                let next = consume_comment(self.raw, pos, end);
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
                    let ident_end = consume_ident(self.raw, pos + 1, end);
                    let ident = &self.raw[pos + 1..ident_end];
                    // Snapshot Lua 4.0 '%upvalue' via enclosing wrapper parameter instead of mutable ref.
                    if let Some(frame) = self.enclosing_captures.last_mut() {
                        if !frame.iter().any(|existing| existing.as_slice() == ident) {
                            frame.push(ident.to_vec());
                        }
                        self.out.extend_from_slice(b"__lua4_up_");
                    }
                    self.out.extend_from_slice(ident);
                    pos = ident_end;
                    prev_is_expr_value = true;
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

                if ident == b"local" {
                    let after_ws = skip_ws_and_comments(self.raw, ident_end, end);
                    if after_ws < end && is_ident_start(self.raw[after_ws]) {
                        let kw_end = consume_ident(self.raw, after_ws, end);
                        if &self.raw[after_ws..kw_end] == b"function" {
                            if let Some(hdr) = try_parse_function_header(self.raw, kw_end, end) {
                                let valid_local_name = hdr.method_span.is_none()
                                    && hdr
                                        .name_span
                                        .is_some_and(|(ns, ne)| !self.raw[ns..ne].contains(&b'.'));
                                if valid_local_name {
                                    let is_vararg = hdr.is_vararg;
                                    let close_end = hdr.close_end;
                                    if let Some(next_pos) =
                                        self.emit_function_with_snapshots(pos, hdr, true, end)?
                                    {
                                        pos = next_pos;
                                        prev_is_expr_value = false;
                                        continue;
                                    }
                                    self.out.extend_from_slice(&self.raw[pos..close_end]);
                                    if is_vararg {
                                        self.out.extend_from_slice(VARARG_PREAMBLE);
                                    }
                                    pos = close_end;
                                    prev_is_expr_value = false;
                                    continue;
                                }
                            }
                        }
                    }
                    self.out.extend_from_slice(ident);
                    pos = ident_end;
                    prev_is_expr_value = false;
                    continue;
                }

                if ident == b"function" {
                    if let Some(hdr) = try_parse_function_header(self.raw, ident_end, end) {
                        let is_vararg = hdr.is_vararg;
                        let close_end = hdr.close_end;
                        if let Some(next_pos) =
                            self.emit_function_with_snapshots(pos, hdr, false, end)?
                        {
                            pos = next_pos;
                            prev_is_expr_value = false;
                            continue;
                        }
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

struct FunctionHeader {
    name_span: Option<(usize, usize)>,
    method_span: Option<(usize, usize)>,
    params_span: (usize, usize),
    close_end: usize,
    is_vararg: bool,
}

fn find_matching_end(raw: &[u8], body_start: usize, end: usize) -> Option<(usize, usize)> {
    let mut p = body_start;
    let mut depth = 1usize;

    while p < end {
        let b = raw[p];
        if is_ascii_whitespace(b) {
            p = skip_whitespace(raw, p, end);
            continue;
        }
        if b == b'-' && p + 1 < end && raw[p + 1] == b'-' {
            p = consume_comment(raw, p, end);
            continue;
        }
        if b == b'"' || b == b'\'' {
            p = consume_short_string(raw, p, end);
            continue;
        }
        if b == b'[' {
            if let Some((eq_count, long_body_start)) = match_long_bracket_open(raw, p, end) {
                p = consume_long_bracket_body(raw, long_body_start, end, eq_count);
                continue;
            }
        }
        if is_ident_start(b) {
            let id_end = consume_ident(raw, p, end);
            let ident = &raw[p..id_end];
            if matches!(ident, b"function" | b"if" | b"do") {
                depth += 1;
            } else if ident == b"end" {
                depth -= 1;
                if depth == 0 {
                    return Some((p, id_end));
                }
            }
            p = id_end;
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && p + 1 < end && raw[p + 1].is_ascii_digit()) {
            p = consume_number(raw, p, end);
            continue;
        }
        p += 1;
    }

    None
}

fn try_parse_function_header(raw: &[u8], after_func: usize, end: usize) -> Option<FunctionHeader> {
    let mut p = skip_ws_and_comments(raw, after_func, end);
    let mut name_span: Option<(usize, usize)> = None;
    let mut method_span: Option<(usize, usize)> = None;

    if p < end && is_ident_start(raw[p]) {
        let name_start = p;
        let mut name_end = consume_ident(raw, p, end);
        loop {
            let q = skip_ws_and_comments(raw, name_end, end);
            if q < end && raw[q] == b'.' {
                let next_id = skip_ws_and_comments(raw, q + 1, end);
                if next_id < end && is_ident_start(raw[next_id]) {
                    name_end = consume_ident(raw, next_id, end);
                    continue;
                }
                return None;
            }
            p = q;
            break;
        }
        name_span = Some((name_start, name_end));

        if p < end && raw[p] == b':' {
            let method_start = skip_ws_and_comments(raw, p + 1, end);
            if method_start < end && is_ident_start(raw[method_start]) {
                let method_end = consume_ident(raw, method_start, end);
                method_span = Some((method_start, method_end));
                p = skip_ws_and_comments(raw, method_end, end);
            } else {
                return None;
            }
        }
    }

    if p >= end || raw[p] != b'(' {
        return None;
    }
    let params_start = p + 1;
    p = params_start;

    let mut last_was_vararg = false;
    while p < end {
        p = skip_ws_and_comments(raw, p, end);
        if p >= end {
            return None;
        }
        if raw[p] == b')' {
            return Some(FunctionHeader {
                name_span,
                method_span,
                params_span: (params_start, p),
                close_end: p + 1,
                is_vararg: last_was_vararg,
            });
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
