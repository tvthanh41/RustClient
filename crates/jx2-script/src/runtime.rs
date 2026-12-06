use std::cell::{Ref, RefCell};
use std::rc::Rc;

use jx2_vfs::VirtualFileSystem;
use mlua::{MultiValue, Table, Value};

use crate::actions::{MouseBindingKind, ScriptHostCommand};
use crate::error::ScriptError;
use crate::shortcut::{parse_script_auto_ini_bytes, ShortcutKey, ShortcutRegistry};
use crate::vm::ScriptVm;

const AUTOEXEC_VFS_PATH: &str = "\\Ui\\autoexec.lua";

/// Pairs `ScriptVm` with `ShortcutRegistry` and registers `0x008fbce8` Lua globals.
/// Intentionally exposed `public API for FEAT-18` (consumed by `jx2-screens` in TASK-18-06/07/08).
/// See `docs/evidence/shortcut-key-centre-and-esc.md` §1–§3 and Addendum (2026-12-05).
pub struct ShortcutRuntime {
    vm: ScriptVm,
    registry: Rc<RefCell<ShortcutRegistry>>,
    outbox: Rc<RefCell<Vec<ScriptHostCommand>>>,
}

impl ShortcutRuntime {
    /// Create a runtime with a sandboxed `ScriptVm`, empty `ShortcutRegistry`, and `0x008fbce8` Lua bindings.
    pub fn new() -> Result<Self, ScriptError> {
        let vm = ScriptVm::new()?;
        let registry = Rc::new(RefCell::new(ShortcutRegistry::new()));
        let outbox = Rc::new(RefCell::new(Vec::new()));

        let globals = vm.lua().globals();
        register_registry_mutators(vm.lua(), &globals, &registry)?;
        register_host_emitters(vm.lua(), &globals, &outbox)?;
        register_script_auto_compat(vm.lua(), &globals)?;

        Ok(Self {
            vm,
            registry,
            outbox,
        })
    }

    pub fn registry(&self) -> Ref<'_, ShortcutRegistry> {
        self.registry.borrow()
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
                ob.borrow_mut()
                    .push(ScriptHostCommand::OpenWindow { target });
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

fn register_script_auto_compat(lua: &mlua::Lua, globals: &Table) -> Result<(), ScriptError> {
    for name in ["GetRecentPlayerName", "GetCurrentChannelName"] {
        globals.set(name, lua.create_function(|_, _: MultiValue| Ok(""))?)?;
    }

    for name in [
        "SetEmote",
        "ShowWindow",
        "SetChatFontSize",
        "SetChannelTextColor",
        "SetMeTextColor",
        "SetFriendTextColor",
        "SetStrangerTextColor",
        "ShowTopScore",
    ] {
        globals.set(name, lua.create_function(|_, _: MultiValue| Ok(()))?)?;
    }

    Ok(())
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
                    target: "system".to_owned()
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
