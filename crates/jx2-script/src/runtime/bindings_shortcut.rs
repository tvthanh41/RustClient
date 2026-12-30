use std::cell::RefCell;
use std::rc::Rc;

use mlua::{MultiValue, Table, Value};

use crate::actions::{MouseBindingKind, ScriptHostCommand};
use crate::error::ScriptError;
use crate::shortcut::ShortcutRegistry;

use super::bindings_kluascript::{parse_text_color_pair, TextColorTarget};
use super::state::{EmoteBinding, RuntimeUiState};
use super::value_conv::{
    parse_optional_key, value_to_bool, value_to_expr_string, value_to_i32, value_to_i32_or_parse,
    value_to_string, value_to_u8,
};

pub(super) fn register_registry_mutators(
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

pub(super) fn register_host_emitters(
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

pub(super) type ValueEmitter<T> = (&'static str, fn(T) -> ScriptHostCommand);

pub(super) fn register_value_emitters<T: 'static>(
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

pub(super) fn register_script_auto_compat(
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
