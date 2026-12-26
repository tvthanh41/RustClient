use std::cell::{Ref, RefCell, RefMut};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;
use mlua::{MultiValue, Table, Value};

use crate::actions::{MouseBindingKind, ScriptHostCommand};
use crate::error::ScriptError;
use crate::shortcut::{parse_script_auto_ini_bytes, ShortcutKey, ShortcutRegistry};
use crate::vm::ScriptVm;

const AUTOEXEC_VFS_PATH: &str = "\\Ui\\autoexec.lua";

/// Emote macro entry registered via `SetEmote`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmoteBinding {
    pub key: String,
    pub command: String,
    pub message: String,
    pub extra: Option<String>,
    pub flag: i32,
}

/// Sound effect invocation recorded via `PlaySFX`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayedSfxEvent {
    pub sfx_id: i32,
    pub param1: i32,
    pub param2: i32,
    pub loop_flag: bool,
    pub name: Option<String>,
}

/// Runtime UI/chat configuration state mutated by `0x008fbce8` `ScriptAuto` globals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeUiState {
    pub recent_player_name: String,
    pub current_channel_name: String,
    pub chat_font_size: i32,
    pub channel_text_colors: BTreeMap<String, (String, String)>,
    pub me_text_color: Option<(String, String)>,
    pub friend_text_color: Option<(String, String)>,
    pub stranger_text_color: Option<(String, String)>,
    pub emotes: BTreeMap<String, EmoteBinding>,
    pub window_visibility: BTreeMap<String, bool>,
    pub top_score_shown_count: u32,
}

impl Default for RuntimeUiState {
    fn default() -> Self {
        Self {
            recent_player_name: String::new(),
            current_channel_name: String::new(),
            chat_font_size: 12,
            channel_text_colors: BTreeMap::new(),
            me_text_color: None,
            friend_text_color: None,
            stranger_text_color: None,
            emotes: BTreeMap::new(),
            window_visibility: BTreeMap::new(),
            top_score_shown_count: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TabFileData {
    rows: Vec<Vec<String>>,
    col_count: usize,
}

impl TabFileData {
    fn parse(bytes: &[u8]) -> Self {
        let mut rows = Vec::new();
        let mut col_count = 0usize;
        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }
            let cols: Vec<String> = line
                .split(|&b| b == b'\t')
                .map(lua_bytes_to_string)
                .collect();
            col_count = col_count.max(cols.len());
            rows.push(cols);
        }
        Self { rows, col_count }
    }

    fn get(&self, row_1based: i32, col: &TabColLookup) -> Option<&str> {
        let row_idx = usize::try_from(row_1based.checked_sub(1)?).ok()?;
        let row = self.rows.get(row_idx)?;
        let col_idx = match col {
            TabColLookup::Index(idx_1based) => usize::try_from(idx_1based.checked_sub(1)?).ok()?,
            TabColLookup::Name(name) => {
                let header = self.rows.first()?;
                header
                    .iter()
                    .position(|h| h == name)
                    .or_else(|| header.iter().position(|h| h.eq_ignore_ascii_case(name)))?
            }
        };
        row.get(col_idx).map(String::as_str)
    }
}

enum TabColLookup {
    Index(i32),
    Name(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct IniFileData {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniFileData {
    fn parse(bytes: &[u8]) -> Self {
        let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut current = String::new();
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = lua_bytes_to_string(raw_line.strip_suffix(b"\r").unwrap_or(raw_line));
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }
            if let Some(sec) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                current = sec.trim().to_ascii_lowercase();
                sections.entry(current.clone()).or_default();
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                sections
                    .entry(current.clone())
                    .or_default()
                    .insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        Self { sections }
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .get(&section.trim().to_ascii_lowercase())
            .and_then(|sec| sec.get(&key.trim().to_ascii_lowercase()))
            .map(String::as_str)
    }
}

/// World/VFS state owned by [`ShortcutRuntime`] for `KLuaScript` globals (`TabFile_*`, `IniFile_*`,
/// `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`).
#[derive(Debug, Default)]
pub struct LuaScriptWorldState {
    vfs: Option<Arc<VirtualFileSystem>>,
    registered_tab_bytes: BTreeMap<String, Vec<u8>>,
    registered_ini_bytes: BTreeMap<String, Vec<u8>>,
    tab_files: BTreeMap<String, TabFileData>,
    ini_files: BTreeMap<String, IniFileData>,
    pub player_pos: (i32, i32, i32),
    pub say_log: Vec<String>,
    pub talk_log: Vec<Vec<String>>,
    pub local_news: Vec<String>,
    pub played_sfx: Vec<PlayedSfxEvent>,
    pub subsystem_open: BTreeMap<i32, bool>,
    pub special_system_open: BTreeMap<i32, bool>,
    pub task_values: BTreeMap<i32, i32>,
    pub popur_points: i32,
    pub client_input_prompts: Vec<String>,
    pub pending_client_number: i32,
    pub book_reads: Vec<(String, i32)>,
    pub exchanged_popur_points: i32,
    pub chat_log: Vec<(String, String)>,
    pub window_updates: BTreeMap<String, bool>,
    pub reload_ui_requests: u32,
    pub vm_script_queue: Vec<String>,
}

impl LuaScriptWorldState {
    pub fn tab_file_row_count(&self, key: &str) -> Option<usize> {
        self.tab_files
            .get(&normalize_resource_key(key))
            .map(|t| t.rows.len())
    }

    pub fn ini_file_value(&self, key: &str, section: &str, entry: &str) -> Option<&str> {
        self.ini_files
            .get(&normalize_resource_key(key))
            .and_then(|ini| ini.get(section, entry))
    }

    fn resolve_bytes(&self, path: &str, is_ini: bool) -> Option<Vec<u8>> {
        if !crate::vm::is_safe_vfs_path(path) {
            return None;
        }
        let norm = normalize_resource_key(path);
        let registered = if is_ini {
            self.registered_ini_bytes.get(&norm)
        } else {
            self.registered_tab_bytes.get(&norm)
        };
        if let Some(bytes) = registered {
            return Some(bytes.clone());
        }
        let vfs = self.vfs.as_ref()?;
        vfs.read_file(path).ok()
    }
}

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

fn register_registry_mutators(
    lua: &mlua::Lua,
    globals: &Table,
    registry: &Rc<RefCell<ShortcutRegistry>>,
) -> Result<(), ScriptError> {
    let reg = Rc::clone(registry);
    globals.set(
        "AddCommand",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() != 3 {
                return Ok(());
            }
            let (Some(key_str), Some(name_str), Some(script_str)) = (
                value_to_string(&args[0]),
                value_to_string(&args[1]),
                value_to_string(&args[2]),
            ) else {
                return Ok(());
            };

            let parsed_key = match parse_optional_key(&key_str) {
                Ok(key) => key,
                Err(()) => return Ok(()),
            };
            reg.borrow_mut()
                .add_command(parsed_key, &name_str, &script_str);
            Ok(())
        })?,
    )?;

    let reg = Rc::clone(registry);
    globals.set(
        "RemoveCommand",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() != 2 {
                return Ok(());
            }
            let (Some(key_str), Some(name_str)) =
                (value_to_string(&args[0]), value_to_string(&args[1]))
            else {
                return Ok(());
            };
            let parsed_key = match parse_optional_key(&key_str) {
                Ok(key) => key,
                Err(()) => return Ok(()),
            };
            reg.borrow_mut().remove_command(parsed_key, &name_str);
            Ok(())
        })?,
    )?;

    let reg = Rc::clone(registry);
    globals.set(
        "RegisterFunctionAlias",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() < 2 {
                return Ok(());
            }
            let (Some(alias), Some(fn_name)) =
                (value_to_string(&args[0]), value_to_string(&args[1]))
            else {
                return Ok(());
            };
            let limit = args.get(2).and_then(value_to_i32);
            let mut defaults = Vec::new();
            for val in args.iter().skip(3) {
                if let Some(max_defaults) = limit {
                    if max_defaults <= 0 || defaults.len() >= max_defaults as usize {
                        break;
                    }
                }
                if let Some(expr) = value_to_expr_string(val) {
                    defaults.push(expr);
                }
            }
            reg.borrow_mut().register_alias(&alias, &fn_name, defaults);
            Ok(())
        })?,
    )?;

    let reg = Rc::clone(registry);
    globals.set(
        "SetPhrase",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() < 2 {
                return Ok(());
            }
            let Some(idx) = value_to_i32(&args[0]).and_then(|n| usize::try_from(n).ok()) else {
                return Ok(());
            };
            let Some(text) = value_to_string(&args[1]) else {
                return Ok(());
            };
            reg.borrow_mut().set_phrase(idx, &text);
            Ok(())
        })?,
    )?;

    let reg = Rc::clone(registry);
    globals.set(
        "BanChannel",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(channel) = args.front().and_then(value_to_string) {
                reg.borrow_mut().ban_channel(&channel);
            }
            Ok(())
        })?,
    )?;

    Ok(())
}

fn register_host_emitters(
    lua: &mlua::Lua,
    globals: &Table,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
) -> Result<(), ScriptError> {
    let ob = Rc::clone(outbox);
    globals.set(
        "Open",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(target) = args.front().and_then(value_to_string) {
                let trailing = args
                    .iter()
                    .skip(1)
                    .filter_map(value_to_expr_string)
                    .collect::<Vec<_>>();
                ob.borrow_mut().push(ScriptHostCommand::OpenWindow {
                    target,
                    args: trailing,
                });
            }
            Ok(())
        })?,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "Focus",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(target) = args.front().and_then(value_to_string) {
                if target.eq_ignore_ascii_case("commandline") {
                    ob.borrow_mut().push(ScriptHostCommand::FocusCommandLine);
                }
            }
            Ok(())
        })?,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "Switch",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(target) = args.front().and_then(value_to_string) {
                let mode = args.get(1).and_then(value_to_i32);
                ob.borrow_mut()
                    .push(ScriptHostCommand::SwitchToggle { target, mode });
            }
            Ok(())
        })?,
    )?;

    register_value_emitters(
        lua,
        globals,
        outbox,
        &[
            ("ShortcutSkill", ScriptHostCommand::ShortcutSkill),
            (
                "DirectShortcutSkill",
                ScriptHostCommand::DirectShortcutSkill,
            ),
            ("ShortcutUseItem", ScriptHostCommand::ShortcutUseItem),
            ("TurnTo", ScriptHostCommand::TurnTo),
            ("SayPhrase", ScriptHostCommand::SayPhrase),
        ],
        value_to_u8,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "ShortcutUseItemByPage",
        lua.create_function(move |_, args: MultiValue| {
            if let (Some(slot), Some(page)) = (
                args.front().and_then(value_to_u8),
                args.get(1).and_then(value_to_u8),
            ) {
                ob.borrow_mut()
                    .push(ScriptHostCommand::ShortcutUseItemByPage { slot, page });
            }
            Ok(())
        })?,
    )?;

    let mouse_emitters = [
        ("Mouse_Action", MouseBindingKind::Action),
        ("Mouse_Force0", MouseBindingKind::Force0),
        ("Mouse_Force1", MouseBindingKind::Force1),
        ("Mouse_MoveTo", MouseBindingKind::MoveTo),
        ("Mouse_Menu", MouseBindingKind::Menu),
        ("Mouse_Emote_Menu", MouseBindingKind::EmoteMenu),
        ("Mouse_Say", MouseBindingKind::Say),
    ];
    for (name, kind) in mouse_emitters {
        let ob = Rc::clone(outbox);
        globals.set(
            name,
            lua.create_function(move |_, _: MultiValue| {
                ob.borrow_mut().push(ScriptHostCommand::MouseAction(kind));
                Ok(())
            })?,
        )?;
    }

    let ob = Rc::clone(outbox);
    globals.set(
        "MoveTo",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(dir64) = args.front().and_then(value_to_u8) {
                let mode = args.get(1).and_then(value_to_i32).unwrap_or(0);
                ob.borrow_mut()
                    .push(ScriptHostCommand::MoveTo { dir64, mode });
            }
            Ok(())
        })?,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "Zoom",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(dir) = args.front().and_then(value_to_string) {
                if dir.eq_ignore_ascii_case("in") {
                    ob.borrow_mut().push(ScriptHostCommand::ZoomIn);
                } else if dir.eq_ignore_ascii_case("out") {
                    ob.borrow_mut().push(ScriptHostCommand::ZoomOut);
                }
            }
            Ok(())
        })?,
    )?;

    register_value_emitters(
        lua,
        globals,
        outbox,
        &[
            ("TravelChatTab", ScriptHostCommand::TravelChatTab),
            ("TravelChannel", ScriptHostCommand::TravelChannel),
        ],
        value_to_i32,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "SayEmote",
        lua.create_function(move |_, args: MultiValue| {
            let target = args.front().and_then(value_to_string).unwrap_or_default();
            let channel = args.get(1).and_then(value_to_string).unwrap_or_default();
            if let Some(emote_id) = args.get(2).and_then(value_to_i32_or_parse) {
                ob.borrow_mut().push(ScriptHostCommand::SayEmote {
                    target,
                    channel,
                    emote_id,
                });
            }
            Ok(())
        })?,
    )?;

    for fn_name in ["InviteTeam", "JoinTeam", "CreateTeam", "Trade"] {
        let ob = Rc::clone(outbox);
        let owned_name = fn_name.to_owned();
        globals.set(
            fn_name,
            lua.create_function(move |_, args: MultiValue| {
                let target = args
                    .front()
                    .and_then(value_to_string)
                    .filter(|s| !s.is_empty());
                ob.borrow_mut().push(ScriptHostCommand::SocialAction {
                    fn_name: owned_name.clone(),
                    target,
                });
                Ok(())
            })?,
        )?;
    }

    register_value_emitters(
        lua,
        globals,
        outbox,
        &[
            ("SetFullWindow", ScriptHostCommand::SetFullWindow),
            ("Set3D", ScriptHostCommand::Set3D),
        ],
        value_to_bool,
    )?;

    for (name, cmd) in [
        ("PickNearest", ScriptHostCommand::PickNearest),
        ("ClearMessage", ScriptHostCommand::ClearMessage),
        ("PrintScreen", ScriptHostCommand::PrintScreen),
        ("HoldCursor", ScriptHostCommand::HoldCursor),
        (
            "SwitchPrivateMsgMode",
            ScriptHostCommand::SwitchPrivateMsgMode,
        ),
        ("SwitchScreen", ScriptHostCommand::SwitchScreen),
        ("WeaponEffectActive", ScriptHostCommand::WeaponEffectActive),
        ("ExitGame", ScriptHostCommand::ExitGame),
        ("Exit", ScriptHostCommand::ExitToLogin),
    ] {
        let ob = Rc::clone(outbox);
        let cmd = cmd.clone();
        globals.set(
            name,
            lua.create_function(move |_, _: MultiValue| {
                ob.borrow_mut().push(cmd.clone());
                Ok(())
            })?,
        )?;
    }

    Ok(())
}

type ValueEmitter<T> = (&'static str, fn(T) -> ScriptHostCommand);

fn register_value_emitters<T: 'static>(
    lua: &mlua::Lua,
    globals: &Table,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
    entries: &[ValueEmitter<T>],
    extract: fn(&Value) -> Option<T>,
) -> Result<(), ScriptError> {
    for &(name, ctor) in entries {
        let ob = Rc::clone(outbox);
        globals.set(
            name,
            lua.create_function(move |_, args: MultiValue| {
                if let Some(val) = args.front().and_then(extract) {
                    ob.borrow_mut().push(ctor(val));
                }
                Ok(())
            })?,
        )?;
    }
    Ok(())
}

fn register_script_auto_compat(
    lua: &mlua::Lua,
    globals: &Table,
    ui_state: &Rc<RefCell<RuntimeUiState>>,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
) -> Result<(), ScriptError> {
    let st = Rc::clone(ui_state);
    globals.set(
        "GetRecentPlayerName",
        lua.create_function(move |_, _: MultiValue| Ok(st.borrow().recent_player_name.clone()))?,
    )?;

    let st = Rc::clone(ui_state);
    globals.set(
        "GetCurrentChannelName",
        lua.create_function(move |_, _: MultiValue| Ok(st.borrow().current_channel_name.clone()))?,
    )?;

    let st = Rc::clone(ui_state);
    globals.set(
        "SetEmote",
        lua.create_function(move |_, args: MultiValue| {
            let Some(key) = args.front().and_then(value_to_expr_string) else {
                return Ok(());
            };
            let command = args.get(1).and_then(value_to_string).unwrap_or_default();
            let message = args.get(2).and_then(value_to_string).unwrap_or_default();
            let extra = args.get(3).and_then(value_to_string);
            let flag = args.get(4).and_then(value_to_i32).unwrap_or(-1);
            st.borrow_mut().emotes.insert(
                key.clone(),
                EmoteBinding {
                    key,
                    command,
                    message,
                    extra,
                    flag,
                },
            );
            Ok(())
        })?,
    )?;

    let st = Rc::clone(ui_state);
    globals.set(
        "ShowWindow",
        lua.create_function(move |_, args: MultiValue| {
            if let (Some(name), Some(visible)) = (
                args.front().and_then(value_to_string),
                args.get(1).and_then(value_to_bool),
            ) {
                st.borrow_mut().window_visibility.insert(name, visible);
            }
            Ok(())
        })?,
    )?;

    let st = Rc::clone(ui_state);
    globals.set(
        "SetChatFontSize",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(size) = args.front().and_then(value_to_i32) {
                st.borrow_mut().chat_font_size = size.clamp(8, 32);
            }
            Ok(())
        })?,
    )?;

    let st = Rc::clone(ui_state);
    globals.set(
        "SetChannelTextColor",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(channel) = args.front().and_then(value_to_string) {
                if let Some((fg, border)) = parse_text_color_pair(&args, 1) {
                    st.borrow_mut()
                        .channel_text_colors
                        .insert(channel, (fg, border));
                }
            }
            Ok(())
        })?,
    )?;

    for (name, selector) in [
        ("SetMeTextColor", TextColorTarget::Me),
        ("SetFriendTextColor", TextColorTarget::Friend),
        ("SetStrangerTextColor", TextColorTarget::Stranger),
    ] {
        let st = Rc::clone(ui_state);
        globals.set(
            name,
            lua.create_function(move |_, args: MultiValue| {
                if let Some(pair) = parse_text_color_pair(&args, 0) {
                    let mut state = st.borrow_mut();
                    match selector {
                        TextColorTarget::Me => state.me_text_color = Some(pair),
                        TextColorTarget::Friend => state.friend_text_color = Some(pair),
                        TextColorTarget::Stranger => state.stranger_text_color = Some(pair),
                    }
                }
                Ok(())
            })?,
        )?;
    }

    let st = Rc::clone(ui_state);
    let ob = Rc::clone(outbox);
    globals.set(
        "ShowTopScore",
        lua.create_function(move |_, _: MultiValue| {
            let mut state = st.borrow_mut();
            state.top_score_shown_count = state.top_score_shown_count.saturating_add(1);
            ob.borrow_mut().push(ScriptHostCommand::OpenWindow {
                target: "topscore".to_owned(),
                args: Vec::new(),
            });
            Ok(())
        })?,
    )?;

    Ok(())
}

#[derive(Clone, Copy)]
enum TextColorTarget {
    Me,
    Friend,
    Stranger,
}

fn parse_text_color_pair(args: &MultiValue, start: usize) -> Option<(String, String)> {
    let a = args.get(start).and_then(value_to_expr_string)?;
    let b = args.get(start + 1).and_then(value_to_expr_string);
    let c = args.get(start + 2).and_then(value_to_expr_string);
    match (b, c) {
        (Some(b), Some(c)) => Some((format!("{a},{b},{c}"), "0,0,0".to_owned())),
        (Some(b), None) => Some((a, b)),
        (None, _) => Some((a, "0,0,0".to_owned())),
    }
}

fn register_kluascript_globals(
    lua: &mlua::Lua,
    globals: &Table,
    world_state: &Rc<RefCell<LuaScriptWorldState>>,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
) -> Result<(), ScriptError> {
    let ws = Rc::clone(world_state);
    globals.set(
        "TabFile_Load",
        lua.create_function(move |_, args: MultiValue| {
            let Some(path) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let alias = args
                .get(1)
                .and_then(value_to_string)
                .filter(|s| !s.is_empty());
            let mut state = ws.borrow_mut();
            let Some(bytes) = state.resolve_bytes(&path, false) else {
                return Ok(0i32);
            };
            let parsed = TabFileData::parse(&bytes);
            if let Some(alias_key) = alias {
                state
                    .tab_files
                    .insert(normalize_resource_key(&alias_key), parsed.clone());
            }
            state
                .tab_files
                .insert(normalize_resource_key(&path), parsed);
            Ok(1i32)
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "TabFile_Unload",
        lua.create_function(move |_, args: MultiValue| {
            let Some(key) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let removed = ws
                .borrow_mut()
                .tab_files
                .remove(&normalize_resource_key(&key))
                .is_some();
            Ok(i32::from(removed))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "TabFile_GetRowCount",
        lua.create_function(move |_, args: MultiValue| {
            let Some(key) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let count = ws
                .borrow()
                .tab_files
                .get(&normalize_resource_key(&key))
                .map_or(0, |t| t.rows.len() as i32);
            Ok(count)
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "TabFile_GetColCount",
        lua.create_function(move |_, args: MultiValue| {
            let Some(key) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let count = ws
                .borrow()
                .tab_files
                .get(&normalize_resource_key(&key))
                .map_or(0, |t| t.col_count as i32);
            Ok(count)
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "TabFile_GetData",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() < 3 {
                return Ok(String::new());
            }
            let Some(key) = args.front().and_then(value_to_string) else {
                return Ok(String::new());
            };
            let Some(row) = args.get(1).and_then(value_to_i32) else {
                return Ok(String::new());
            };
            let col_lookup = match args.get(2) {
                Some(v) if value_to_i32(v).is_some() => {
                    TabColLookup::Index(value_to_i32(v).unwrap_or(0))
                }
                Some(v) => match value_to_string(v) {
                    Some(name) => TabColLookup::Name(name),
                    None => return Ok(String::new()),
                },
                None => return Ok(String::new()),
            };
            let default_val = args
                .get(3)
                .and_then(value_to_expr_string)
                .unwrap_or_default();
            let is_number = args.get(4).and_then(value_to_i32).unwrap_or(0) == 1;

            let state = ws.borrow();
            let Some(tab) = state.tab_files.get(&normalize_resource_key(&key)) else {
                return Ok(default_val);
            };
            let val = tab
                .get(row, &col_lookup)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_val.as_str());
            if is_number {
                let trimmed = val.trim();
                Ok(if trimmed.is_empty() {
                    "0".to_owned()
                } else {
                    trimmed.to_owned()
                })
            } else {
                Ok(val.to_owned())
            }
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "IniFile_Load",
        lua.create_function(move |_, args: MultiValue| {
            let Some(path) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let alias = args
                .get(1)
                .and_then(value_to_string)
                .filter(|s| !s.is_empty());
            let mut state = ws.borrow_mut();
            let Some(bytes) = state.resolve_bytes(&path, true) else {
                return Ok(0i32);
            };
            let parsed = IniFileData::parse(&bytes);
            if let Some(alias_key) = alias {
                state
                    .ini_files
                    .insert(normalize_resource_key(&alias_key), parsed.clone());
            }
            state
                .ini_files
                .insert(normalize_resource_key(&path), parsed);
            Ok(1i32)
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "IniFile_Unload",
        lua.create_function(move |_, args: MultiValue| {
            let Some(key) = args.front().and_then(value_to_string) else {
                return Ok(0i32);
            };
            let removed = ws
                .borrow_mut()
                .ini_files
                .remove(&normalize_resource_key(&key))
                .is_some();
            Ok(i32::from(removed))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "IniFile_GetData",
        lua.create_function(move |_, args: MultiValue| {
            if args.len() < 3 {
                return Ok(String::new());
            }
            let (Some(key), Some(section), Some(entry)) = (
                args.front().and_then(value_to_string),
                args.get(1).and_then(value_to_string),
                args.get(2).and_then(value_to_string),
            ) else {
                return Ok(String::new());
            };
            let default_val = args
                .get(3)
                .and_then(value_to_expr_string)
                .unwrap_or_default();
            let state = ws.borrow();
            let val = state
                .ini_files
                .get(&normalize_resource_key(&key))
                .and_then(|ini| ini.get(&section, &entry))
                .unwrap_or(default_val.as_str());
            Ok(val.to_owned())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "Say",
        lua.create_function(move |_, args: MultiValue| {
            let msg = if args.len() >= 2 && value_to_i32(&args[0]).is_some() {
                args.get(1).and_then(value_to_expr_string)
            } else {
                args.front().and_then(value_to_expr_string)
            };
            if let Some(text) = msg {
                ws.borrow_mut().say_log.push(text);
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "Talk",
        lua.create_function(move |_, args: MultiValue| {
            let mut entries = Vec::new();
            if let Some(count) = args.front().and_then(value_to_i32) {
                let take_n = usize::try_from(count.max(0)).unwrap_or(0);
                for val in args.iter().skip(1).take(take_n) {
                    if let Some(s) = value_to_expr_string(val) {
                        entries.push(s);
                    }
                }
            } else {
                for val in args.iter() {
                    if let Some(s) = value_to_expr_string(val) {
                        entries.push(s);
                    }
                }
            }
            if !entries.is_empty() {
                ws.borrow_mut().talk_log.push(entries);
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "GetPos",
        lua.create_function(move |_, _: MultiValue| Ok(ws.borrow().player_pos))?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "PlaySFX",
        lua.create_function(move |_, args: MultiValue| {
            let sfx_id = args.front().and_then(value_to_i32).unwrap_or(0);
            let param1 = args.get(1).and_then(value_to_i32).unwrap_or(0);
            let param2 = args.get(2).and_then(value_to_i32).unwrap_or(0);
            let loop_flag = args.get(3).and_then(value_to_bool).unwrap_or(false);
            let name = args.front().and_then(value_to_string);
            ws.borrow_mut().played_sfx.push(PlayedSfxEvent {
                sfx_id,
                param1,
                param2,
                loop_flag,
                name,
            });
            Ok(0i32)
        })?,
    )?;

    let ob = Rc::clone(outbox);
    globals.set(
        "OpenUi",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(target) = args.front().and_then(value_to_string) {
                ob.borrow_mut().push(ScriptHostCommand::OpenWindow {
                    target,
                    args: Vec::new(),
                });
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "AddLocalNews",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(news) = args.front().and_then(value_to_expr_string) {
                ws.borrow_mut().local_news.push(news);
            }
            Ok(())
        })?,
    )?;

    for name in ["nothing", "no"] {
        globals.set(name, lua.create_function(|_, _: MultiValue| Ok(0i32))?)?;
    }

    let ws = Rc::clone(world_state);
    globals.set(
        "CL_GetWorldPos",
        lua.create_function(move |_, _: MultiValue| {
            let (x, y, map_id) = ws.borrow().player_pos;
            Ok((map_id, x, y))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "GetWorldPos",
        lua.create_function(move |_, _: MultiValue| Ok(ws.borrow().player_pos))?,
    )?;

    globals.set(
        "GetBit",
        lua.create_function(|_, args: MultiValue| {
            if args.len() < 2 {
                return Ok(0i32);
            }
            let (Some(value), Some(bit)) = (value_to_i32(&args[0]), value_to_i32(&args[1])) else {
                return Ok(0i32);
            };
            if (1..=32).contains(&bit) {
                Ok((((value as u32) >> ((bit - 1) as u32)) & 1) as i32)
            } else {
                Ok(0i32)
            }
        })?,
    )?;

    globals.set(
        "GetByte",
        lua.create_function(|_, args: MultiValue| {
            if args.len() < 2 {
                return Ok(0i32);
            }
            let (Some(value), Some(idx)) = (value_to_i32(&args[0]), value_to_i32(&args[1])) else {
                return Ok(0i32);
            };
            if (1..=4).contains(&idx) {
                Ok((((value as u32) >> (((idx - 1) * 8) as u32)) & 0xFF) as i32)
            } else {
                Ok(0i32)
            }
        })?,
    )?;

    globals.set(
        "SetBit",
        lua.create_function(|_, args: MultiValue| {
            let value = args.front().and_then(value_to_i32).unwrap_or(0);
            if args.len() < 3 {
                return Ok(value);
            }
            let (Some(bit), Some(flag)) = (value_to_i32(&args[1]), value_to_i32(&args[2])) else {
                return Ok(value);
            };
            if (1..=32).contains(&bit) {
                let mask = 1u32 << ((bit - 1) as u32);
                let v = value as u32;
                Ok((if flag == 1 { v | mask } else { v & !mask }) as i32)
            } else {
                Ok(value)
            }
        })?,
    )?;

    globals.set(
        "SetByte",
        lua.create_function(|_, args: MultiValue| {
            let value = args.front().and_then(value_to_i32).unwrap_or(0);
            if args.len() < 3 {
                return Ok(value);
            }
            let (Some(idx), Some(byte_val)) = (value_to_i32(&args[1]), value_to_i32(&args[2]))
            else {
                return Ok(value);
            };
            if (1..=4).contains(&idx) {
                let shift = ((idx - 1) * 8) as u32;
                Ok(
                    (((value as u32) & !(0xFFu32 << shift)) | (((byte_val as u32) & 0xFF) << shift))
                        as i32,
                )
            } else {
                Ok(value)
            }
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "IsSubSystemOpen",
        lua.create_function(move |_, args: MultiValue| {
            let Some(id) = args.front().and_then(value_to_i32) else {
                return Ok(0i32);
            };
            Ok(i32::from(
                ws.borrow()
                    .subsystem_open
                    .get(&id)
                    .copied()
                    .unwrap_or(false),
            ))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "IsSpecialSystemOpen",
        lua.create_function(move |_, args: MultiValue| {
            let Some(id) = args.front().and_then(value_to_i32) else {
                return Ok(0i32);
            };
            Ok(i32::from(
                ws.borrow()
                    .special_system_open
                    .get(&id)
                    .copied()
                    .unwrap_or(false),
            ))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "Chat",
        lua.create_function(move |_, args: MultiValue| {
            if let (Some(channel), Some(text)) = (
                args.front().and_then(value_to_expr_string),
                args.get(1).and_then(value_to_expr_string),
            ) {
                ws.borrow_mut().chat_log.push((channel, text));
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "UpdateWindow",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(name) = args.front().and_then(value_to_string) {
                let visible = args.get(1).and_then(value_to_bool).unwrap_or(true);
                ws.borrow_mut().window_updates.insert(name, visible);
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "ReloadUI",
        lua.create_function(move |_, _: MultiValue| {
            let mut state = ws.borrow_mut();
            state.reload_ui_requests = state.reload_ui_requests.saturating_add(1);
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "SendScript2VM",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(text) = args.front().and_then(value_to_expr_string) {
                ws.borrow_mut().vm_script_queue.push(text);
            }
            Ok(())
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "GetTask",
        lua.create_function(move |_, args: MultiValue| {
            let Some(id) = args.front().and_then(value_to_i32) else {
                return Ok(0i32);
            };
            Ok(ws.borrow().task_values.get(&id).copied().unwrap_or(0))
        })?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "GetPopur",
        lua.create_function(move |_, _: MultiValue| Ok(ws.borrow().popur_points))?,
    )?;

    let ws = Rc::clone(world_state);
    globals.set(
        "AskClientForNumber",
        lua.create_function(move |_, args: MultiValue| {
            let mut state = ws.borrow_mut();
            if let Some(prompt) = args.front().and_then(value_to_expr_string) {
                state.client_input_prompts.push(prompt);
            }
            Ok(state.pending_client_number)
        })?,
    )?;

    for name in ["ReadBook", "ReadBookApp"] {
        let ws = Rc::clone(world_state);
        globals.set(
            name,
            lua.create_function(move |_, args: MultiValue| {
                if let Some(id) = args.front().and_then(value_to_i32) {
                    ws.borrow_mut().book_reads.push((name.to_owned(), id));
                }
                Ok(0i32)
            })?,
        )?;
    }

    let ws = Rc::clone(world_state);
    globals.set(
        "ExchangePopurPoint",
        lua.create_function(move |_, args: MultiValue| {
            if let Some(amount) = args.front().and_then(value_to_i32) {
                let mut state = ws.borrow_mut();
                state.exchanged_popur_points = state.exchanged_popur_points.saturating_add(amount);
            }
            Ok(0i32)
        })?,
    )?;

    Ok(())
}

fn normalize_resource_key(path: &str) -> String {
    let mut s = path.trim().replace('/', "\\").to_ascii_lowercase();
    while s.contains("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    if !s.starts_with('\\') {
        s.insert(0, '\\');
    }
    s
}

fn parse_optional_key(spec: &str) -> Result<Option<ShortcutKey>, ()> {
    if spec.trim().is_empty() {
        return Ok(None);
    }
    ShortcutRegistry::parse_key(spec).map(Some).ok_or(())
}

/// Preserve raw TCVN3/GBK single-byte literals (`0x80..=0xFF`) without UTF-8 conversion failure.
fn lua_bytes_to_string(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn value_to_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(lua_bytes_to_string(&s.as_bytes())),
        _ => None,
    }
}

fn value_to_expr_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(lua_bytes_to_string(&s.as_bytes())),
        Value::Integer(i) => Some(i.to_string()),
        Value::Number(f) => Some(f.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn value_to_i32(val: &Value) -> Option<i32> {
    match val {
        Value::Integer(i) => i32::try_from(*i).ok(),
        Value::Number(f) if f.is_finite() => Some(*f as i32),
        _ => None,
    }
}

fn value_to_i32_or_parse(val: &Value) -> Option<i32> {
    value_to_i32(val).or_else(|| value_to_string(val).and_then(|s| s.trim().parse::<i32>().ok()))
}

fn value_to_u8(val: &Value) -> Option<u8> {
    value_to_i32(val).and_then(|n| u8::try_from(n).ok())
}

fn value_to_bool(val: &Value) -> Option<bool> {
    match val {
        Value::Boolean(b) => Some(*b),
        Value::Integer(i) => Some(*i != 0),
        Value::Number(f) if f.is_finite() => Some(*f != 0.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_remove_command_validate_arity_and_keys() {
        let mut rt = ShortcutRuntime::new().expect("runtime init");
        rt.exec_script(
            r#"
            AddCommand("ESC", "", "Open([[system]])")
            AddCommand("F3", "", "Open([[status]])")
            AddCommand("ESC")
            AddCommand("ESC", "", "ignored", "extra")
            AddCommand("BogusKeyName", "", "Open([[bad]])")
            RemoveCommand("BogusKeyName", "")
            RemoveCommand("F3")
            "#,
        )
        .expect("arity/key checks should ignore invalid calls without error");

        let esc = ShortcutRegistry::parse_key("ESC").unwrap();
        let f3 = ShortcutRegistry::parse_key("F3").unwrap();
        assert_eq!(rt.registry().commands().len(), 2);
        assert_eq!(
            rt.registry().find_by_key(esc).map(|c| c.script()),
            Some("Open([[system]])")
        );
        assert_eq!(
            rt.registry().find_by_key(f3).map(|c| c.script()),
            Some("Open([[status]])")
        );

        rt.exec_script(r#"RemoveCommand("F3", "")"#).unwrap();
        assert_eq!(rt.registry().find_by_key(f3), None);
        assert_eq!(rt.registry().commands().len(), 1);
    }

    #[test]
    fn every_host_command_variant_is_emitted_and_forbidden_globals_remain_nil() {
        let mut rt = ShortcutRuntime::new().expect("runtime init");
        let cmds = rt
            .exec_script(
                r#"
                assert(OpenWindow == nil)
                assert(PlaySound == nil)
                Open("system")
                Focus("CommandLine")
                Focus("other")
                Switch("pk")
                Switch("run", 1)
                ShortcutSkill(2)
                DirectShortcutSkill(3)
                ShortcutUseItem(4)
                ShortcutUseItemByPage(5, 2)
                Mouse_Action()
                Mouse_Force0()
                Mouse_Force1()
                Mouse_MoveTo()
                Mouse_Menu()
                Mouse_Emote_Menu()
                Mouse_Say()
                PickNearest()
                MoveTo(24, 1)
                TurnTo(32)
                Zoom("in")
                Zoom("out")
                ClearMessage()
                PrintScreen()
                HoldCursor()
                SwitchPrivateMsgMode()
                TravelChatTab(1)
                TravelChannel(-1)
                SayPhrase(6)
                SayEmote("Alice", "World", 7)
                InviteTeam("Bob")
                JoinTeam()
                CreateTeam("Guild")
                Trade("Carol")
                SwitchScreen()
                SetFullWindow(1)
                Set3D(0)
                WeaponEffectActive()
                ExitGame()
                Exit()
                "#,
            )
            .expect("all host command emitters should execute");

        assert_eq!(
            cmds,
            vec![
                ScriptHostCommand::OpenWindow {
                    target: "system".to_owned(),
                    args: Vec::new(),
                },
                ScriptHostCommand::FocusCommandLine,
                ScriptHostCommand::SwitchToggle {
                    target: "pk".to_owned(),
                    mode: None
                },
                ScriptHostCommand::SwitchToggle {
                    target: "run".to_owned(),
                    mode: Some(1)
                },
                ScriptHostCommand::ShortcutSkill(2),
                ScriptHostCommand::DirectShortcutSkill(3),
                ScriptHostCommand::ShortcutUseItem(4),
                ScriptHostCommand::ShortcutUseItemByPage { slot: 5, page: 2 },
                ScriptHostCommand::MouseAction(MouseBindingKind::Action),
                ScriptHostCommand::MouseAction(MouseBindingKind::Force0),
                ScriptHostCommand::MouseAction(MouseBindingKind::Force1),
                ScriptHostCommand::MouseAction(MouseBindingKind::MoveTo),
                ScriptHostCommand::MouseAction(MouseBindingKind::Menu),
                ScriptHostCommand::MouseAction(MouseBindingKind::EmoteMenu),
                ScriptHostCommand::MouseAction(MouseBindingKind::Say),
                ScriptHostCommand::PickNearest,
                ScriptHostCommand::MoveTo { dir64: 24, mode: 1 },
                ScriptHostCommand::TurnTo(32),
                ScriptHostCommand::ZoomIn,
                ScriptHostCommand::ZoomOut,
                ScriptHostCommand::ClearMessage,
                ScriptHostCommand::PrintScreen,
                ScriptHostCommand::HoldCursor,
                ScriptHostCommand::SwitchPrivateMsgMode,
                ScriptHostCommand::TravelChatTab(1),
                ScriptHostCommand::TravelChannel(-1),
                ScriptHostCommand::SayPhrase(6),
                ScriptHostCommand::SayEmote {
                    target: "Alice".to_owned(),
                    channel: "World".to_owned(),
                    emote_id: 7,
                },
                ScriptHostCommand::SocialAction {
                    fn_name: "InviteTeam".to_owned(),
                    target: Some("Bob".to_owned()),
                },
                ScriptHostCommand::SocialAction {
                    fn_name: "JoinTeam".to_owned(),
                    target: None,
                },
                ScriptHostCommand::SocialAction {
                    fn_name: "CreateTeam".to_owned(),
                    target: Some("Guild".to_owned()),
                },
                ScriptHostCommand::SocialAction {
                    fn_name: "Trade".to_owned(),
                    target: Some("Carol".to_owned()),
                },
                ScriptHostCommand::SwitchScreen,
                ScriptHostCommand::SetFullWindow(true),
                ScriptHostCommand::Set3D(false),
                ScriptHostCommand::WeaponEffectActive,
                ScriptHostCommand::ExitGame,
                ScriptHostCommand::ExitToLogin,
            ]
        );
    }
}
