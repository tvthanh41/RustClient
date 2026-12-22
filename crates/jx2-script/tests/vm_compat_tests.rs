use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_script::{normalize_lua4_bytes, normalize_lua4_chunk, ScriptVm};
use jx2_vfs::{FindFileMode, VfsConfig, VirtualFileSystem};
use mlua::Value;

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempVfsDir {
    path: PathBuf,
}

impl TempVfsDir {
    fn new(label: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "jx2_script_compat_test_{}_{}_{}",
            label,
            std::process::id(),
            id
        ));
        fs::create_dir_all(&dir).expect("temp test dir should be created");
        Self { path: dir }
    }

    fn write_bytes(&self, rel_path: &str, bytes: &[u8]) {
        let full_path = self.path.join(rel_path);
        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent).expect("parent dir should be created");
        }
        fs::write(&full_path, bytes).expect("test script file should be written");
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn table_for_rewrites_bare_tables_and_leaves_iterators_strings_and_comments_untouched() {
    let norm_pairs = normalize_lua4_chunk("for k, v in pairs(tbl) do end")
        .expect("pairs() loop should normalize");
    assert_eq!(norm_pairs, "for k, v in pairs(tbl) do end");

    let norm_ipairs = normalize_lua4_chunk("for i, v in ipairs(arr) do end")
        .expect("ipairs() loop should normalize");
    assert_eq!(norm_ipairs, "for i, v in ipairs(arr) do end");

    let norm_next =
        normalize_lua4_chunk("for k, v in next, tbl do end").expect("next loop should normalize");
    assert_eq!(norm_next, "for k, v in next, tbl do end");

    let norm_custom_iter = normalize_lua4_chunk("for k, v in my_iter, state, init do end")
        .expect("multi-expression custom iterator loop should normalize");
    assert_eq!(norm_custom_iter, "for k, v in my_iter, state, init do end");

    let norm_table_ctor = normalize_lua4_chunk("for k, v in { a = 1, b = 2 } do end")
        .expect("table constructor for-loop should normalize");
    assert_eq!(
        norm_table_ctor,
        "for k, v in pairs({ a = 1, b = 2 }) do end"
    );

    let norm_gmatch = normalize_lua4_chunk(r#"for k, v in string.gmatch(s, "(%w+)=(%w+)") do end"#)
        .expect("string.gmatch loop should normalize");
    assert_eq!(
        norm_gmatch,
        r#"for k, v in string.gmatch(s, "(%w+)=(%w+)") do end"#
    );

    let norm_literal_and_comment = normalize_lua4_chunk(
        "local s = \"for k, v in tbl do\"\n-- for k, v in tbl do\nlocal m = [[for k, v in tbl do]]",
    )
    .expect("strings and comments should normalize");
    assert_eq!(
        norm_literal_and_comment,
        "local s = \"for k, v in tbl do\"\n-- for k, v in tbl do\nlocal m = [[for k, v in tbl do]]"
    );

    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "table_for_exec",
        br#"
            local tbl = { a = 10, b = 20 }
            local sum = 0
            for k, v in tbl do
                sum = sum + v
            end
            assert(sum == 30)

            local sum_pairs = 0
            for k, v in pairs(tbl) do
                sum_pairs = sum_pairs + v
            end
            assert(sum_pairs == 30)

            local arr = { 3, 4, 5 }
            local sum_ipairs = 0
            for i, v in ipairs(arr) do
                sum_ipairs = sum_ipairs + i * v
            end
            assert(sum_ipairs == (1 * 3 + 2 * 4 + 3 * 5))

            local next_tbl = { x = 7 }
            local next_sum = 0
            for k, v in next_tbl do
                next_sum = next_sum + v
            end
            assert(next_sum == 7)

            local lit = "for k, v in tbl do"
            assert(lit == "for k, v in tbl do")

            local function my_iter(state, idx)
                idx = idx + 1
                if idx <= state.max then
                    return idx, state.items[idx]
                end
            end
            local custom_state = { max = 3, items = { 2, 4, 6 } }
            local custom_sum = 0
            for k, v in my_iter, custom_state, 0 do
                custom_sum = custom_sum + k * v
            end
            assert(custom_sum == (1 * 2 + 2 * 4 + 3 * 6))
        "#,
    )
    .expect("Lua 4.0 and Lua 5.4 for-loops must execute cleanly");
}

#[test]
fn vararg_functions_receive_implicit_arg_table_and_count() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "vararg_collect",
        br#"
            function collect(a, ...)
                return a, arg.n, arg[1], arg[2]
            end
            local r1, r2, r3, r4 = collect("x", 10, 20)
            assert(r1 == "x" and r2 == 2 and r3 == 10 and r4 == 20)

            local anon = function(...)
                return arg.n, arg[1]
            end
            local n1, v1 = anon("only")
            assert(n1 == 1 and v1 == "only")

            local empty_n = anon()
            assert(empty_n == 0)

            local function with_trailing_nil(...)
                return arg.n
            end
            assert(with_trailing_nil(1, nil, 3) == 3)
        "#,
    )
    .expect("implicit arg vararg table should work for named and anonymous functions");
}

#[test]
fn lua4_global_stdlib_shims_and_sandboxed_io_noops_work() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "lua4_globals",
        br#"
            local t = { 30, 10, 20 }
            assert(getn(t) == 3)
            tinsert(t, 40)
            assert(getn(t) == 4 and t[4] == 40)
            local removed = tremove(t, 2)
            assert(removed == 10 and getn(t) == 3)
            sort(t)
            assert(t[1] == 20 and t[2] == 30 and t[3] == 40)

            local with_n = { n = 5, 1, 2 }
            assert(getn(with_n) == 5)

            local i, j = strfind("hello world", "world")
            assert(i == 7 and j == 11)
            assert(strlen("abcd") == 4)
            assert(strsub("abcdef", 2, 4) == "bcd")
            assert(strlower("JX2") == "jx2")
            assert(strupper("jx2") == "JX2")
            assert(format("%s-%02d", "item", 7) == "item-07")
            local replaced, count = gsub("a-b-c", "-", "_")
            assert(replaced == "a_b_c" and count == 2)

            assert(abs(-9) == 9)
            assert(floor(3.8) == 3)
            assert(ceil(3.2) == 4)
            assert(mod(10, 3) == 1)
            local r = random(1, 10)
            assert(r >= 1 and r <= 10)

            assert(openfile("secret.txt", "w") == nil)
            assert(write("ignored") == nil)
            assert(closefile("ignored") == nil)
        "#,
    )
    .expect("all Lua 4.0 stdlib shims and I/O no-ops should succeed");
}

#[test]
fn modulo_allowed_format_strings_ignored_and_upvalue_transpiled() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "modulo_and_format",
        br#"
            local r = 10 % 3
            assert(r == 1)
            local a, b = 17, 5
            assert((a % b) == 2)
            local fmt = "%s %d"
            assert(format(fmt, "ok", 1) == "ok 1")
            -- %upvalue inside comment must be ignored
            local long_str = [[%upvalue inside long string]]
            assert(strlen(long_str) > 0)
        "#,
    )
    .expect("modulo and % inside strings/comments must execute cleanly");

    vm.exec_chunk(
        "upvalue_exec",
        br#"
            local x = 41
            function f() return %x + 1 end
            assert(f() == 42)

            local called = 0
            local cb = function(delta) called = called + (delta or 1) end
            local inv = function() %cb() end
            inv()
            assert(called == 1)

            local tbl = {}
            local setter = function(k, v) %tbl[k] = v end
            setter("key", 99)
            assert(tbl["key"] == 99)

            local M = {}
            function M:apply(v) %cb(v) end
            M:apply(4)
            assert(called == 5)
        "#,
    )
    .expect("transpiled Lua 4.0 %upvalue syntax must execute as lexical upvalues");

    let norm_non_vararg = normalize_lua4_chunk("function(a, b) return a % b end")
        .expect("non-vararg function with modulo should normalize");
    assert_eq!(norm_non_vararg, "function(a, b) return a % b end");

    // Creation-time %upvalue snapshots, nested/local/method captures, and multiline modulo.
    vm.exec_chunk(
        "upvalue_snapshots_and_multiline_modulo",
        br#"
            local x = 10
            local snap = function() return %x end
            x = 99
            assert(snap() == 10)

            local fns = {}
            for i = 1, 3 do
                fns[i] = function() return %i end
            end
            assert(fns[1]() == 1 and fns[2]() == 2 and fns[3]() == 3)

            local outer_val = 5
            local outer_capturing = function()
                local first = %outer_val
                local inner = function() return %outer_val + 1 end
                return first, inner
            end
            outer_val = 50
            local fv, inner_cap = outer_capturing()
            assert(fv == 5 and inner_cap() == 6)

            local non_cap_val = 7
            local outer_non_capturing = function()
                local inner = function() return %non_cap_val end
                return inner
            end
            local inner_non_cap = outer_non_capturing()
            non_cap_val = 70
            assert(inner_non_cap() == 7)

            local base = 20
            local function local_fn(delta)
                return %base + delta
            end
            base = 200
            assert(local_fn(3) == 23)

            local Obj = {}
            local tag_num = 12
            function Obj:read()
                return %tag_num
            end
            tag_num = 999
            assert(Obj:read() == 12)

            local a, b = 17, 5
            local mod_fn = function()
                local r1 = %a % b
                local r2 = %a % %b
                return r1, r2
            end
            local r1, r2 = mod_fn()
            assert(r1 == 2 and r2 == 2)

            local m1 = a
%b
            assert(m1 == 2)
            local m2 = a -- note
%b
            assert(m2 == 2)
        "#,
    )
    .expect("Lua 4.0 %upvalue snapshots and multiline modulo must execute cleanly");
}

#[test]
fn lua4_stdlib_date_clock_numeric_tag_and_decoupled_tag_methods() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    let ud = vm
        .lua()
        .create_any_userdata(())
        .expect("userdata creation should succeed");
    vm.lua()
        .globals()
        .set("__test_ud", ud)
        .expect("set __test_ud global");

    vm.exec_chunk(
        "lua4_stdlib_and_tags",
        br#"
            assert(os == nil)

            local map_sum = 0
            foreach({ a = 2, b = 3 }, function(k, v) map_sum = map_sum + v end)
            assert(map_sum == 5)
            local found = foreach({ a = 10, b = 20 }, function(k, v) if v == 20 then return k end end)
            assert(found == "b")

            local seq = { n = 3, 4, 5, 6 }
            local seq_sum = 0
            foreachi(seq, function(i, v) seq_sum = seq_sum + i * v end)
            assert(seq_sum == (1 * 4 + 2 * 5 + 3 * 6))
            local stop_i = foreachi(seq, function(i, v) if v == 5 then return i end end)
            assert(stop_i == 2)

            assert(dostring("return 6 * 7") == 42)
            local u1, u2, u3 = unpack({ 10, 20, 30 })
            assert(u1 == 10 and u2 == 20 and u3 == 30)
            local u_sub1, u_sub2 = unpack({ 10, 20, 30, 40 }, 2, 3)
            assert(u_sub1 == 20 and u_sub2 == 30)
            local u_n1, u_n2 = unpack({ n = 2, "x", "y", "z" })
            assert(u_n1 == "x" and u_n2 == "y")

            local function add3(p, q, r) return p + q + r end
            assert(call(add3, { 1, 2, 3 }) == 6)
            assert(call(add3, 4, 5, 6) == 15)

            assert(strbyte("A") == 65)
            assert(strchar(65, 66) == "AB")
            assert(strrep("ha", 3) == "hahaha")

            assert(abs(sin(0)) < 1e-9)
            assert(abs(cos(0) - 1) < 1e-9)
            assert(abs(tan(0)) < 1e-9)
            assert(abs(asin(0)) < 1e-9)
            assert(abs(acos(1)) < 1e-9)
            assert(abs(atan(0)) < 1e-9)
            assert(abs(atan2(1, 1) - PI / 4) < 1e-9)
            assert(sqrt(16) == 4)
            assert(abs(log(exp(1)) - 1) < 1e-9)
            assert(abs(log10(100) - 2) < 1e-9)
            assert(abs(deg(rad(90)) - 90) < 1e-9)
            assert(min(3, 1, 2) == 1)
            assert(max(3, 1, 2) == 3)
            randomseed(1234)
            assert(type(random(1, 100)) == "number")

            setglobal("__jx2_dyn_global", 123)
            assert(getglobal("__jx2_dyn_global") == 123)
            assert(globals()["__jx2_dyn_global"] == 123)

            assert(date("%Y-%m-%d", 0) == "1970-01-01")
            assert(date("%H:%M:%S %w %%", 0) == "00:00:00 4 %")
            assert(strlen(date()) == 19)
            assert(clock() >= 0)

            assert(tag(nil) == 0)
            assert(tag(42) == 1)
            assert(tag(true) == 1)
            assert(tag("hi") == 2)
            assert(tag({}) == 3)
            assert(tag(function() end) == 4)
            assert(tag(__test_ud) == 5)

            local custom = newtag()
            local o = settag({}, custom)
            assert(tag(o) == custom)

            local gt = function(tbl, k) return "gt:" .. k end
            local ix = function(tbl, k) return "ix:" .. k end
            settagmethod(custom, "index", ix)
            assert(gettagmethod(custom, "index") == ix)
            assert(gettagmethod(custom, "gettable") == nil)
            assert(o.foo == "ix:foo")
            settagmethod(custom, "gettable", gt)
            assert(gettagmethod(custom, "index") == ix)
            assert(gettagmethod(custom, "gettable") == gt)
            assert(o.foo == "gt:foo")
            settagmethod(custom, "gettable", nil)
            assert(o.foo == "ix:foo")
            settagmethod(custom, "index", nil)
            assert(o.foo == nil)

            local log_set = {}
            local st = function(tbl, k, v) %log_set.last = "st:" .. k .. "=" .. v end
            local ni = function(tbl, k, v) %log_set.last = "ni:" .. k .. "=" .. v end
            settagmethod(custom, "newindex", ni)
            assert(gettagmethod(custom, "newindex") == ni)
            assert(gettagmethod(custom, "settable") == nil)
            o.bar = 1
            assert(log_set.last == "ni:bar=1")
            settagmethod(custom, "settable", st)
            assert(gettagmethod(custom, "newindex") == ni)
            assert(gettagmethod(custom, "settable") == st)
            o.bar = 2
            assert(log_set.last == "st:bar=2")
            settagmethod(custom, "settable", nil)
            o.bar = 3
            assert(log_set.last == "ni:bar=3")
            settagmethod(custom, "newindex", nil)
            o.bar = 4
            assert(o.bar == 4 and log_set.last == "ni:bar=3")
        "#,
    )
    .expect("Lua 4.0 stdlib, date/clock, numeric tag(), and decoupled tag methods should pass");
}

#[test]
fn raw_single_byte_tcvn3_literals_preserve_exact_bytes_and_vfs_include_normalizes() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    let raw_script = b"local s = \"\xB5\xE9\"\nassert(strlen(s) == 2)\nRAW_STR = s";
    vm.exec_chunk("tcvn3_raw", raw_script)
        .expect("raw TCVN3 string must execute with byte length 2");

    let raw_str: mlua::String = vm
        .lua()
        .globals()
        .get("RAW_STR")
        .expect("RAW_STR global should exist");
    assert_eq!(raw_str.as_bytes(), &[0xB5, 0xE9]);

    let dir = TempVfsDir::new("vfs_include_compat");
    let mut nested = b"function sum_var(...) local acc = 0; for k, v in arg do if type(k) == 'number' then acc = acc + v end end; return acc end\n".to_vec();
    nested.extend_from_slice(b"TCVN3_INC = \"\xB5\xE9\"; assert(strlen(TCVN3_INC) == 2)\n");
    dir.write_bytes("inc.lua", &nested);
    dir.write_bytes(
        "entry.lua",
        b"Include(\"\\\\inc.lua\")\nINC_SUM = sum_var(4, 5, 6)",
    );
    dir.write_bytes(
        "up_inc.lua",
        b"local up = 77\nfunction get_up() return %up end",
    );
    dir.write_bytes(
        "entry_up.lua",
        b"Include(\"\\\\up_inc.lua\")\nINC_UP = get_up()",
    );

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: dir.path.clone(),
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("VFS init should succeed");

    vm.load_vfs_script(&vfs, "\\entry.lua")
        .expect("VFS script with Lua 4.0 Include must succeed");
    let inc_sum: i64 = vm
        .lua()
        .globals()
        .get("INC_SUM")
        .expect("INC_SUM should be set");
    assert_eq!(inc_sum, 15);

    vm.load_vfs_script(&vfs, "\\entry_up.lua")
        .expect("VFS Include with %upvalue must transpile and execute");
    let inc_up: i64 = vm
        .lua()
        .globals()
        .get("INC_UP")
        .expect("INC_UP should be set");
    assert_eq!(inc_up, 77);

    let include_after: Value = vm
        .lua()
        .globals()
        .get("Include")
        .expect("Include lookup should succeed");
    assert!(matches!(include_after, Value::Nil));

    // Confirm normalize_lua4_bytes leaves raw 0x80..=0xFF bytes in comments untouched too.
    let raw_comment = b"-- \xB5\xE9\nlocal x = 10 % 3";
    let norm_comment = normalize_lua4_bytes(raw_comment).expect("comment bytes must pass");
    assert_eq!(norm_comment, raw_comment);
}

#[test]
fn tinsert_and_tremove_keep_explicit_n_field_in_sync_with_getn() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.exec_chunk(
        "tinsert_tremove_explicit_n",
        br#"
            local t = { n = 0 }
            tinsert(t, "a")
            tinsert(t, 1, "z")
            assert(getn(t) == 2 and t[1] == "z" and t[2] == "a")
            assert(tremove(t, 1) == "z" and getn(t) == 1 and t[1] == "a")
            assert(tremove(t) == "a" and getn(t) == 0)
            assert(tremove(t) == nil and getn(t) == 0)

            -- Explicit nil value in 3-arg tinsert must shift rather than append the position.
            local t_nil = { n = 2, "x", "y" }
            tinsert(t_nil, 1, nil)
            assert(getn(t_nil) == 3 and t_nil[1] == nil and t_nil[2] == "x" and t_nil[3] == "y")

            -- Out-of-bounds tremove on explicit-n tables must return nil without mutating t or t.n.
            assert(tremove(t_nil, 0) == nil and tremove(t_nil, 4) == nil)
            assert(getn(t_nil) == 3 and t_nil[2] == "x" and t_nil[3] == "y")

            -- Tables without .n preserve Lua 5.4 table.insert(t, pos, nil) behavior.
            local plain = { "p", "q" }
            tinsert(plain, 1, nil)
            assert(plain[1] == nil and plain[2] == "p" and plain[3] == "q")
        "#,
    )
    .expect("tinsert/tremove should keep explicit t.n in sync with getn(t)");
}
