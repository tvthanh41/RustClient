mod bindings_kluascript;
mod bindings_shortcut;
mod state;
mod value_conv;

#[cfg(test)]
mod tests;

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;
use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;

#[cfg(test)]
use crate::actions::MouseBindingKind;
use crate::actions::ScriptHostCommand;
use crate::error::ScriptError;
use crate::shortcut::{parse_script_auto_ini_bytes, ShortcutKey, ShortcutRegistry};
use crate::vm::ScriptVm;

use bindings_kluascript::register_kluascript_globals;
use bindings_shortcut::{
    register_host_emitters, register_registry_mutators, register_script_auto_compat,
};
pub use state::{EmoteBinding, LuaScriptWorldState, PlayedSfxEvent, RuntimeUiState};
use value_conv::normalize_resource_key;

const AUTOEXEC_VFS_PATH: &str = "\\Ui\\autoexec.lua";

/// Pairs `ScriptVm` with `ShortcutRegistry` and registers `0x008fbce8` + `0x008fa040` Lua globals.
/// Intentionally exposed `public API for FEAT-18` (consumed by `jx2-screens` in TASK-18-06/07/08).
/// See `docs/evidence/shortcut-key-centre-and-esc.md` §1–§3 and Addendum (2026-12-05).
pub struct ShortcutRuntime {
    vm: ScriptVm,
    registry: Rc<RefCell<ShortcutRegistry>>,
    outbox: Rc<RefCell<Vec<ScriptHostCommand>>>,
    ui_state: Rc<RefCell<RuntimeUiState>>,
    world_state: Rc<RefCell<LuaScriptWorldState>>,
}

impl ShortcutRuntime {
    /// Create a runtime with a sandboxed `ScriptVm`, empty `ShortcutRegistry`, and `0x008fbce8` Lua bindings.
    pub fn new() -> Result<Self, ScriptError> {
        let vm = ScriptVm::new()?;
        let registry = Rc::new(RefCell::new(ShortcutRegistry::new()));
        let outbox = Rc::new(RefCell::new(Vec::new()));
        let ui_state = Rc::new(RefCell::new(RuntimeUiState::default()));
        let world_state = Rc::new(RefCell::new(LuaScriptWorldState::default()));

        let globals = vm.lua().globals();
        register_registry_mutators(vm.lua(), &globals, &registry)?;
        register_host_emitters(vm.lua(), &globals, &outbox)?;
        register_script_auto_compat(vm.lua(), &globals, &ui_state, &outbox)?;
        register_kluascript_globals(vm.lua(), &globals, &world_state, &outbox)?;

        Ok(Self {
            vm,
            registry,
            outbox,
            ui_state,
            world_state,
        })
    }

    pub fn registry(&self) -> Ref<'_, ShortcutRegistry> {
        self.registry.borrow()
    }

    pub fn ui_state(&self) -> Ref<'_, RuntimeUiState> {
        self.ui_state.borrow()
    }

    pub fn ui_state_mut(&mut self) -> RefMut<'_, RuntimeUiState> {
        self.ui_state.borrow_mut()
    }

    pub fn world_state(&self) -> Ref<'_, LuaScriptWorldState> {
        self.world_state.borrow()
    }

    pub fn world_state_mut(&mut self) -> RefMut<'_, LuaScriptWorldState> {
        self.world_state.borrow_mut()
    }

    pub fn set_recent_player_name(&mut self, name: impl Into<String>) {
        self.ui_state.borrow_mut().recent_player_name = name.into();
    }

    pub fn set_current_channel_name(&mut self, channel: impl Into<String>) {
        self.ui_state.borrow_mut().current_channel_name = channel.into();
    }

    pub fn set_player_pos(&mut self, x: i32, y: i32, map_id: i32) {
        self.world_state.borrow_mut().player_pos = (x, y, map_id);
    }

    /// Update only the map ID component of `world_state.player_pos` `(x, y, map_id)`.
    pub fn set_player_map_id(&mut self, map_id: i32) {
        self.world_state.borrow_mut().player_pos.2 = map_id;
    }

    pub fn bind_vfs(&mut self, vfs: Arc<VirtualFileSystem>) {
        self.vm.set_bound_vfs(Some(Arc::clone(&vfs)));
        self.world_state.borrow_mut().vfs = Some(vfs);
    }

    pub fn unbind_vfs(&mut self) {
        self.vm.set_bound_vfs(None);
        self.world_state.borrow_mut().vfs = None;
    }

    pub fn register_tab_file_bytes(&mut self, path: &str, bytes: &[u8]) {
        self.world_state
            .borrow_mut()
            .registered_tab_bytes
            .insert(normalize_resource_key(path), bytes.to_vec());
    }

    pub fn register_ini_file_bytes(&mut self, path: &str, bytes: &[u8]) {
        self.world_state
            .borrow_mut()
            .registered_ini_bytes
            .insert(normalize_resource_key(path), bytes.to_vec());
    }

    pub fn load_vfs_script(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Vec<ScriptHostCommand>, ScriptError> {
        self.outbox.borrow_mut().clear();
        if let Err(err) = self.vm.load_vfs_script(vfs, path) {
            self.outbox.borrow_mut().clear();
            return Err(err);
        }
        Ok(std::mem::take(&mut *self.outbox.borrow_mut()))
    }

    pub fn load_autoexec_from_vfs(&mut self, vfs: &VirtualFileSystem) -> Result<(), ScriptError> {
        self.outbox.borrow_mut().clear();
        let res = self.vm.load_vfs_script(vfs, AUTOEXEC_VFS_PATH);
        self.outbox.borrow_mut().clear();
        res
    }

    pub fn load_autoexec_bytes(&mut self, raw_bytes: &[u8]) -> Result<(), ScriptError> {
        self.outbox.borrow_mut().clear();
        let res = self.vm.exec_chunk(AUTOEXEC_VFS_PATH, raw_bytes);
        self.outbox.borrow_mut().clear();
        res
    }

    /// Apply `[ScriptAuto]` overrides from `UiConfig.ini` when `Version >= min_version` and non-empty.
    pub fn apply_script_auto_ini(&mut self, ini_text: &str) -> Result<bool, ScriptError> {
        self.apply_script_auto_ini_bytes(ini_text.as_bytes())
    }

    /// Apply `[ScriptAuto]` overrides from raw `UiConfig.ini` bytes (preserving single-byte TCVN3 `0x80..=0xFF`).
    /// See `docs/evidence/shortcut-key-centre-and-esc.md` §3 and Addendum (2026-12-06).
    pub fn apply_script_auto_ini_bytes(&mut self, raw_bytes: &[u8]) -> Result<bool, ScriptError> {
        let section = parse_script_auto_ini_bytes(raw_bytes);
        if !section.is_applicable() || section.statements.is_empty() {
            return Ok(false);
        }

        self.registry.borrow_mut().clear_commands();
        self.outbox.borrow_mut().clear();

        for (idx, stmt) in section.statements.iter().enumerate() {
            let chunk_name = format!("ScriptAuto#{idx}");
            if let Err(err) = self.vm.exec_chunk(&chunk_name, stmt) {
                self.outbox.borrow_mut().clear();
                return Err(err);
            }
        }

        self.outbox.borrow_mut().clear();
        Ok(true)
    }

    pub fn export_script_auto_ini(&self) -> String {
        self.registry.borrow().to_script_auto_ini()
    }

    /// Export `[ScriptAuto]` INI bytes, preserving `0x80..=0xFF` single-byte TCVN3 codepoints.
    pub fn export_script_auto_ini_bytes(&self) -> Vec<u8> {
        self.registry.borrow().to_script_auto_ini_bytes()
    }

    pub fn trigger_key(&mut self, key: ShortcutKey) -> Result<Vec<ScriptHostCommand>, ScriptError> {
        let script = self
            .registry
            .borrow()
            .find_by_key(key)
            .map(|cmd| cmd.script.clone());
        let Some(script) = script else {
            return Ok(Vec::new());
        };
        if script.trim().is_empty() {
            return Ok(Vec::new());
        }
        self.exec_script(&script)
    }

    pub fn exec_script(&mut self, script: &str) -> Result<Vec<ScriptHostCommand>, ScriptError> {
        self.outbox.borrow_mut().clear();
        if script.trim().is_empty() {
            return Ok(Vec::new());
        }
        if let Err(err) = self.vm.exec_chunk("shortcut_script", script.as_bytes()) {
            self.outbox.borrow_mut().clear();
            return Err(err);
        }
        Ok(std::mem::take(&mut *self.outbox.borrow_mut()))
    }

    pub fn exec_slash_command(
        &mut self,
        raw_after_slash: &str,
    ) -> Result<Option<Vec<ScriptHostCommand>>, ScriptError> {
        let script = self
            .registry
            .borrow()
            .translate_slash_command(raw_after_slash);
        let Some(script) = script else {
            return Ok(None);
        };
        self.exec_script(&script).map(Some)
    }
}
