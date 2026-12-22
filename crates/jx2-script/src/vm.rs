use std::cell::{Cell, RefCell};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use jx2_vfs::VirtualFileSystem;
use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Value, VmState};

use crate::error::ScriptError;

const INSTRUCTION_HOOK_INTERVAL: u32 = 1_000;

pub(crate) fn is_safe_vfs_path(path: &str) -> bool {
    !path.contains('\0')
        && !path.contains(':')
        && !path.split(['/', '\\']).any(|seg| seg.trim() == "..")
}

/// Sandboxed client Lua VM mirroring `KLuaScript` (`Engine.dll` `0x100274f0`) with VFS `Include`
/// (`z_unpacked.exe` `0x0057b1c0`) and client no-op `Import` (`0x0057b070`).
/// Intentionally exposed `public API for FEAT-18` (consumed by TASK-18-02 and TASK-18-04).
/// See docs/evidence/lua-vm-and-script-bindings.md §1–§3.
pub struct ScriptVm {
    lua: Lua,
    memory_limit_bytes: usize,
    max_instructions: u32,
    instr_count: Arc<AtomicU32>,
    instr_exceeded: Arc<AtomicBool>,
    bound_vfs: RefCell<Option<Arc<VirtualFileSystem>>>,
}

impl ScriptVm {
    pub const DEFAULT_MEMORY_LIMIT_BYTES: usize = 16 * 1024 * 1024;
    pub const DEFAULT_INSTRUCTION_LIMIT: u32 = 100_000;
    pub const MAX_INCLUDE_DEPTH: usize = 16;

    /// Create a sandboxed VM with default memory (`16 MiB`) and instruction (`100_000`) caps.
    pub fn new() -> Result<Self, ScriptError> {
        Self::with_limits(
            Self::DEFAULT_MEMORY_LIMIT_BYTES,
            Self::DEFAULT_INSTRUCTION_LIMIT,
        )
    }

    /// Create a sandboxed VM with explicit memory and per-run instruction limits.
    pub fn with_limits(memory_bytes: usize, max_instructions: u32) -> Result<Self, ScriptError> {
        let lua = Lua::new_with(
            StdLib::TABLE | StdLib::STRING | StdLib::MATH,
            LuaOptions::default(),
        )?;
        lua.set_memory_limit(memory_bytes)?;

        let globals = lua.globals();
        globals.set("dofile", Value::Nil)?;
        globals.set("loadfile", Value::Nil)?;

        // Client Import (0x0057b070) returns 0 without reading VFS when CALL_SCRIPT_NAME is unset.
        let import_fn = lua.create_function(|_, path: Option<String>| {
            tracing::trace!(path = ?path, "client no-op Import invoked");
            Ok(0i32)
        })?;
        globals.set("Import", import_fn)?;

        crate::compat::install_lua4_globals(&lua)?;

        Ok(Self {
            lua,
            memory_limit_bytes: memory_bytes,
            max_instructions,
            instr_count: Arc::new(AtomicU32::new(0)),
            instr_exceeded: Arc::new(AtomicBool::new(false)),
            bound_vfs: RefCell::new(None),
        })
    }

    /// Bind or clear the VFS used by `Include(path)` during `exec_chunk` and `ShortcutRuntime::exec_script`.
    /// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §4.
    pub fn set_bound_vfs(&self, vfs: Option<Arc<VirtualFileSystem>>) {
        *self.bound_vfs.borrow_mut() = vfs;
    }

    /// Borrow the underlying `mlua::Lua` state.
    pub fn lua(&self) -> &Lua {
        &self.lua
    }

    /// Execute raw script bytes directly without UTF-8 re-encoding so TCVN3/GBK bytes (`0x80..=0xFF`)
    /// are preserved verbatim.
    pub fn exec_chunk(&self, name: &str, raw_bytes: &[u8]) -> Result<(), ScriptError> {
        if let Some(vfs) = self.bound_vfs.borrow().clone() {
            return self.exec_bytes_with_vfs(Some(vfs.as_ref()), name, raw_bytes);
        }
        let normalized = crate::compat::normalize_lua4_bytes(raw_bytes)?;
        self.prepare_run();
        let _hook_guard = HookGuard(&self.lua);
        self.lua
            .load(normalized.as_slice())
            .set_name(name)
            .exec()
            .map_err(|err| self.map_lua_error(err))
    }

    /// Load and execute a script from VFS with scoped `Include(path)` support.
    pub fn load_vfs_script(&self, vfs: &VirtualFileSystem, path: &str) -> Result<(), ScriptError> {
        let bytes = vfs.read_file(path).map_err(|source| ScriptError::Vfs {
            path: path.to_string(),
            source,
        })?;
        self.exec_bytes_with_vfs(Some(vfs), path, &bytes)
    }

    /// Execute raw Lua 4.0/5.4 bytes with optional VFS-backed `Include(path)` (`MAX_INCLUDE_DEPTH = 16`).
    /// When `vfs` is `None`, `Include` returns `0` so caller-installed fallback globals apply.
    /// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md §6.
    pub fn exec_bytes_with_vfs(
        &self,
        vfs: Option<&VirtualFileSystem>,
        name: &str,
        raw_bytes: &[u8],
    ) -> Result<(), ScriptError> {
        let normalized = crate::compat::normalize_lua4_bytes(raw_bytes)?;
        self.prepare_run();
        let _hook_guard = HookGuard(&self.lua);
        let depth = Cell::new(0usize);
        let scope_result = self.lua.scope(|scope| {
            let include_fn = scope.create_function(|lua, include_path: String| {
                let Some(vfs) = vfs else {
                    return Ok(0i32);
                };
                let next_depth = depth.get() + 1;
                if next_depth > Self::MAX_INCLUDE_DEPTH {
                    return Err(wrap_script_error(ScriptError::IncludeDepthExceeded {
                        path: include_path,
                        max_depth: Self::MAX_INCLUDE_DEPTH,
                    }));
                }
                if !is_safe_vfs_path(&include_path) {
                    return Err(wrap_script_error(ScriptError::Vfs {
                        path: include_path,
                        source: jx2_vfs::VfsError::FileNotFound("unsafe relative path".to_owned()),
                    }));
                }
                depth.set(next_depth);
                let _depth_guard = DepthGuard(&depth);
                let nested_bytes = vfs.read_file(&include_path).map_err(|source| {
                    wrap_script_error(ScriptError::Vfs {
                        path: include_path.clone(),
                        source,
                    })
                })?;
                let normalized_nested = crate::compat::normalize_lua4_bytes(&nested_bytes)
                    .map_err(wrap_script_error)?;
                lua.load(normalized_nested.as_slice())
                    .set_name(&include_path)
                    .exec()?;
                Ok(1i32)
            })?;
            self.lua.globals().set("Include", include_fn)?;
            self.lua.load(normalized.as_slice()).set_name(name).exec()
        });
        let _ = self.lua.globals().set("Include", Value::Nil);
        scope_result.map_err(|err| self.map_lua_error(err))
    }

    /// Runs a closure against the underlying `mlua::Lua` state under this VM's instruction hook.
    pub fn with_instruction_limit<T, F>(&self, f: F) -> Result<T, ScriptError>
    where
        F: FnOnce(&Lua) -> mlua::Result<T>,
    {
        self.prepare_run();
        let _hook_guard = HookGuard(&self.lua);
        f(&self.lua).map_err(|err| self.map_lua_error(err))
    }

    fn prepare_run(&self) {
        self.instr_count.store(0, Ordering::Relaxed);
        self.instr_exceeded.store(false, Ordering::Relaxed);

        let instr_count = Arc::clone(&self.instr_count);
        let instr_exceeded = Arc::clone(&self.instr_exceeded);
        let max_instructions = self.max_instructions;

        self.lua.set_hook(
            HookTriggers::new().every_nth_instruction(INSTRUCTION_HOOK_INTERVAL),
            move |_lua, _debug| {
                let prev = instr_count.fetch_add(INSTRUCTION_HOOK_INTERVAL, Ordering::Relaxed);
                let used = prev.saturating_add(INSTRUCTION_HOOK_INTERVAL);
                if used > max_instructions {
                    instr_exceeded.store(true, Ordering::Relaxed);
                    Err(mlua::Error::RuntimeError(
                        "instruction limit exceeded".into(),
                    ))
                } else {
                    Ok(VmState::Continue)
                }
            },
        );
    }

    fn map_lua_error(&self, err: mlua::Error) -> ScriptError {
        if self.instr_exceeded.load(Ordering::Relaxed) {
            return ScriptError::InstructionLimitExceeded {
                limit: self.max_instructions,
            };
        }
        if is_memory_error(&err) {
            return ScriptError::MemoryLimitExceeded {
                limit_bytes: self.memory_limit_bytes,
            };
        }
        if let Some(script_err) = extract_boxed_script_error(&err) {
            return script_err;
        }
        ScriptError::Lua(err)
    }
}

struct HookGuard<'a>(&'a Lua);

impl Drop for HookGuard<'_> {
    fn drop(&mut self) {
        self.0.remove_hook();
    }
}

struct DepthGuard<'a>(&'a Cell<usize>);

impl Drop for DepthGuard<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

#[derive(Debug)]
struct BoxedScriptError(Mutex<Option<ScriptError>>);

impl fmt::Display for BoxedScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(err) => fmt::Display::fmt(err, f),
                None => f.write_str("script error"),
            },
            Err(_) => f.write_str("script error"),
        }
    }
}

impl std::error::Error for BoxedScriptError {}

fn wrap_script_error(err: ScriptError) -> mlua::Error {
    mlua::Error::external(BoxedScriptError(Mutex::new(Some(err))))
}

fn extract_boxed_script_error(err: &mlua::Error) -> Option<ScriptError> {
    match err {
        mlua::Error::ExternalError(ext) => ext
            .downcast_ref::<BoxedScriptError>()
            .and_then(|boxed| boxed.0.lock().ok())
            .and_then(|mut guard| guard.take()),
        mlua::Error::CallbackError { cause, .. } | mlua::Error::WithContext { cause, .. } => {
            extract_boxed_script_error(cause)
        }
        _ => None,
    }
}

fn is_memory_error(err: &mlua::Error) -> bool {
    match err {
        mlua::Error::MemoryError(_) => true,
        mlua::Error::CallbackError { cause, .. } | mlua::Error::WithContext { cause, .. } => {
            is_memory_error(cause)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_vm_executes_allowed_stdlib_and_returns_zero_from_import() {
        let vm = ScriptVm::new().expect("default VM should initialize");
        vm.exec_chunk(
            "unit_basic",
            b"assert(table.concat({'a', 'b'}) == 'ab'); assert(string.len('abc') == 3); assert(math.abs(-5) == 5); assert(Import('x') == 0)",
        )
        .expect("allowed stdlib and Import should execute");
    }

    #[test]
    fn raw_bytes_survive_chunk_execution_without_utf8_expansion() {
        let vm = ScriptVm::new().expect("default VM should initialize");
        let mut script = b"RAW_VAL = \"".to_vec();
        script.extend_from_slice(&[0xC6, 0xD0, 0xFF]);
        script.extend_from_slice(b"\"; assert(#RAW_VAL == 3)");
        vm.exec_chunk("raw_bytes", &script)
            .expect("raw high-bit bytes must keep byte length 3");
        let raw: mlua::String = vm
            .lua()
            .globals()
            .get("RAW_VAL")
            .expect("RAW_VAL should be set");
        assert_eq!(raw.as_bytes(), &[0xC6, 0xD0, 0xFF]);
    }
}
