use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_script::{normalize_lua4_bytes, normalize_lua4_chunk, ScriptError, ScriptVm};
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
fn modulo_allowed_format_strings_ignored_and_upvalue_rejected() {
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

    let err = vm
        .exec_chunk("upvalue_err", b"function f() return %x end")
        .expect_err("Lua 4.0 %upvalue must be rejected");
    assert!(
        matches!(err, ScriptError::UnsupportedLua4Upvalue { offset: 20 }),
        "expected UnsupportedLua4Upvalue at offset 20, got {err:?}"
    );

    let err_anon = vm
        .exec_chunk("upvalue_first_stmt_anon", b"local f = function() %cb() end")
        .expect_err("Lua 4.0 %upvalue as first statement of anonymous function must be rejected");
    assert!(
        matches!(err_anon, ScriptError::UnsupportedLua4Upvalue { offset: 21 }),
        "expected UnsupportedLua4Upvalue at offset 21, got {err_anon:?}"
    );

    let err_params = vm
        .exec_chunk(
            "upvalue_first_stmt_params",
            b"local f = function(k, v) %tbl[k] = v end",
        )
        .expect_err("Lua 4.0 %upvalue as first statement of non-vararg function must be rejected");
    assert!(
        matches!(
            err_params,
            ScriptError::UnsupportedLua4Upvalue { offset: 25 }
        ),
        "expected UnsupportedLua4Upvalue at offset 25, got {err_params:?}"
    );

    let err_method = vm
        .exec_chunk(
            "upvalue_first_stmt_method",
            b"function M:apply(x) %cb(x) end",
        )
        .expect_err("Lua 4.0 %upvalue as first statement of method must be rejected");
    assert!(
        matches!(
            err_method,
            ScriptError::UnsupportedLua4Upvalue { offset: 20 }
        ),
        "expected UnsupportedLua4Upvalue at offset 20, got {err_method:?}"
    );

    let norm_non_vararg = normalize_lua4_chunk("function(a, b) return a % b end")
        .expect("non-vararg function with modulo should normalize");
    assert_eq!(norm_non_vararg, "function(a, b) return a % b end");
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
    dir.write_bytes("bad_inc.lua", b"function bad() return %up end");
    dir.write_bytes("entry_bad.lua", b"Include(\"\\\\bad_inc.lua\")");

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

    let inc_err = vm
        .load_vfs_script(&vfs, "\\entry_bad.lua")
        .expect_err("VFS Include with %upvalue must return UnsupportedLua4Upvalue");
    assert!(
        matches!(inc_err, ScriptError::UnsupportedLua4Upvalue { .. }),
        "expected UnsupportedLua4Upvalue from nested Include, got {inc_err:?}"
    );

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
