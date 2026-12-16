use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_script::{ScriptError, ScriptVm};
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
            "jx2_script_test_{}_{}_{}",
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
fn instruction_limit_trips_and_resets_for_subsequent_chunk() {
    let vm = ScriptVm::new().expect("default VM should initialize");

    let err = vm
        .exec_chunk("infinite_loop", b"while true do end")
        .expect_err("infinite loop must hit instruction limit");
    assert!(
        matches!(
            err,
            ScriptError::InstructionLimitExceeded {
                limit: ScriptVm::DEFAULT_INSTRUCTION_LIMIT
            }
        ),
        "unexpected error: {err:?}"
    );

    vm.exec_chunk("valid_followup", b"RECOVERED = 42")
        .expect("subsequent valid chunk must succeed after budget reset");
    let recovered: i64 = vm
        .lua()
        .globals()
        .get("RECOVERED")
        .expect("RECOVERED global should exist");
    assert_eq!(recovered, 42);
}

#[test]
fn memory_limit_rejects_runaway_string_doubling() {
    let limit_bytes = 2 * 1024 * 1024;
    let vm = ScriptVm::with_limits(limit_bytes, ScriptVm::DEFAULT_INSTRUCTION_LIMIT)
        .expect("2 MiB VM should initialize");

    let err = vm
        .exec_chunk(
            "oom_doubling",
            b"local s = \"aaaaaaaa\"; while true do s = s .. s end",
        )
        .expect_err("runaway string doubling must hit memory limit");
    assert!(
        matches!(err, ScriptError::MemoryLimitExceeded { limit_bytes: l } if l == limit_bytes),
        "unexpected error: {err:?}"
    );
}

#[test]
fn dangerous_stdlib_and_file_loaders_are_nil() {
    let vm = ScriptVm::new().expect("default VM should initialize");
    let globals = vm.lua().globals();

    for name in [
        "os",
        "io",
        "package",
        "debug",
        "coroutine",
        "dofile",
        "loadfile",
    ] {
        let val: Value = globals.get(name).expect("global lookup should not error");
        assert!(
            matches!(val, Value::Nil),
            "global '{name}' must be nil, got {val:?}"
        );
    }

    vm.exec_chunk(
        "nil_checks",
        b"assert(os == nil and io == nil and package == nil and debug == nil and coroutine == nil and dofile == nil and loadfile == nil)",
    )
    .expect("Lua-side nil checks must pass");
}

#[test]
fn import_returns_zero_without_reading_vfs_or_defining_functions() {
    let dir = TempVfsDir::new("import_noop");
    dir.write_bytes(
        "script/ui/uimanage.lua",
        b"function Open() return 999 end; UIMANAGE_LOADED = true",
    );
    dir.write_bytes(
        "main.lua",
        b"IMPORT_RET = Import(\"\\\\script\\\\ui\\\\uimanage.lua\")",
    );

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: dir.path.clone(),
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("VFS init should succeed");

    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.load_vfs_script(&vfs, "\\main.lua")
        .expect("main.lua calling Import should succeed");

    let globals = vm.lua().globals();
    let import_ret: i32 = globals.get("IMPORT_RET").expect("IMPORT_RET should be set");
    assert_eq!(import_ret, 0);

    let open_fn: Value = globals.get("Open").expect("Open lookup should succeed");
    assert!(matches!(open_fn, Value::Nil), "Import must not define Open");

    let loaded: Value = globals
        .get("UIMANAGE_LOADED")
        .expect("UIMANAGE_LOADED lookup should succeed");
    assert!(
        matches!(loaded, Value::Nil),
        "Import must not execute uimanage.lua from VFS"
    );
}

#[test]
fn vfs_include_runs_nested_raw_bytes_and_rejects_cyclic_include() {
    let dir = TempVfsDir::new("vfs_include");
    let mut nested = b"RAW_TCVN3 = \"".to_vec();
    nested.extend_from_slice(&[0xC6, 0xD0, 0xFF]);
    nested.extend_from_slice(b"\"; assert(#RAW_TCVN3 == 3); NESTED_OK = true");

    dir.write_bytes("nested.lua", &nested);
    dir.write_bytes("main.lua", b"Include(\"\\\\nested.lua\")");
    dir.write_bytes("cycle.lua", b"Include(\"\\\\cycle.lua\")");

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: dir.path.clone(),
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("VFS init should succeed");

    let vm = ScriptVm::new().expect("default VM should initialize");
    vm.load_vfs_script(&vfs, "\\main.lua")
        .expect("nested VFS Include with raw bytes should succeed");

    let globals = vm.lua().globals();
    let nested_ok: bool = globals
        .get("NESTED_OK")
        .expect("NESTED_OK should be set by nested.lua");
    assert!(nested_ok);

    let raw: mlua::String = globals
        .get("RAW_TCVN3")
        .expect("RAW_TCVN3 should be set by nested.lua");
    assert_eq!(raw.as_bytes(), &[0xC6, 0xD0, 0xFF]);

    let include_after_ok: Value = globals
        .get("Include")
        .expect("Include lookup should succeed");
    assert!(
        matches!(include_after_ok, Value::Nil),
        "Include must be restored to nil after scope finishes"
    );

    let cycle_err = vm
        .load_vfs_script(&vfs, "\\cycle.lua")
        .expect_err("cyclic self-Include must fail");
    assert!(
        matches!(
            cycle_err,
            ScriptError::IncludeDepthExceeded {
                max_depth: ScriptVm::MAX_INCLUDE_DEPTH,
                ..
            }
        ),
        "unexpected error: {cycle_err:?}"
    );

    let include_after_err: Value = globals
        .get("Include")
        .expect("Include lookup should succeed");
    assert!(
        matches!(include_after_err, Value::Nil),
        "Include must be restored to nil even after Include error"
    );
}

#[test]
fn vfs_include_rejects_traversal_whitespace_drive_prefix_and_nul() {
    let dir = TempVfsDir::new("vfs_include_traversal");
    dir.write_bytes("escape.lua", b"ESCAPED = true");
    let vfs_root = dir.path.join("root");
    fs::create_dir_all(&vfs_root).expect("vfs root dir");

    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("dotdot.lua", b"Include(\"..\\\\escape.lua\")".to_vec()),
        ("ws_dotdot.lua", b"Include(\" .. \\\\escape.lua\")".to_vec()),
        (
            "slash_ws_dotdot.lua",
            b"Include(\" /.. /escape.lua\")".to_vec(),
        ),
        (
            "drive_prefix.lua",
            b"Include(\"C:\\\\escape.lua\")".to_vec(),
        ),
        ("drive_rel.lua", b"Include(\"C:escape.lua\")".to_vec()),
    ];
    let mut nul_script = b"Include(\"nested\\0".to_vec();
    nul_script.extend_from_slice(b".lua\")");
    cases.push(("nul_byte.lua", nul_script));

    for (name, bytes) in &cases {
        fs::write(vfs_root.join(name), bytes).expect("write test script");
    }

    let vfs = VirtualFileSystem::init(VfsConfig {
        root_dir: vfs_root,
        package_ini_name: "package.ini".to_string(),
        find_mode: FindFileMode::DiskFirst,
    })
    .expect("VFS init should succeed");

    let vm = ScriptVm::new().expect("default VM should initialize");
    for (name, _) in &cases {
        let path = format!("\\{name}");
        let err = vm
            .load_vfs_script(&vfs, &path)
            .expect_err(&format!("Include in {name} must be rejected"));
        assert!(
            matches!(err, ScriptError::Vfs { .. }),
            "expected Vfs error for {name}, got {err:?}"
        );
        let escaped: Value = vm.lua().globals().get("ESCAPED").unwrap();
        assert!(
            matches!(escaped, Value::Nil),
            "{name} must not execute escape.lua"
        );
    }
}
