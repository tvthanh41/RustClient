use std::cell::RefCell;
use std::rc::Rc;

use mlua::{MultiValue, Table};

use crate::actions::ScriptHostCommand;
use crate::error::ScriptError;

use super::state::{IniFileData, LuaScriptWorldState, PlayedSfxEvent, TabColLookup, TabFileData};
use super::value_conv::{
    normalize_resource_key, value_to_bool, value_to_expr_string, value_to_i32, value_to_string,
};

#[derive(Clone, Copy)]
pub(super) enum TextColorTarget {
    Me,
    Friend,
    Stranger,
}

pub(super) fn parse_text_color_pair(args: &MultiValue, start: usize) -> Option<(String, String)> {
    let a = args.get(start).and_then(value_to_expr_string)?;
    let b = args.get(start + 1).and_then(value_to_expr_string);
    let c = args.get(start + 2).and_then(value_to_expr_string);
    match (b, c) {
        (Some(b), Some(c)) => Some((format!("{a},{b},{c}"), "0,0,0".to_owned())),
        (Some(b), None) => Some((a, b)),
        (None, _) => Some((a, "0,0,0".to_owned())),
    }
}

pub(super) fn register_kluascript_globals(
    lua: &mlua::Lua,
    globals: &Table,
    world_state: &Rc<RefCell<LuaScriptWorldState>>,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
) -> Result<(), ScriptError> {
    register_tab_ini_globals(lua, globals, world_state)?;
    register_dialog_pos_sfx_globals(lua, globals, world_state, outbox)?;
    register_bit_byte_globals(lua, globals)?;
    register_world_ui_task_globals(lua, globals, world_state)
}

fn register_tab_ini_globals(
    lua: &mlua::Lua,
    globals: &Table,
    world_state: &Rc<RefCell<LuaScriptWorldState>>,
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

    Ok(())
}

fn register_dialog_pos_sfx_globals(
    lua: &mlua::Lua,
    globals: &Table,
    world_state: &Rc<RefCell<LuaScriptWorldState>>,
    outbox: &Rc<RefCell<Vec<ScriptHostCommand>>>,
) -> Result<(), ScriptError> {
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

    Ok(())
}

fn register_bit_byte_globals(lua: &mlua::Lua, globals: &Table) -> Result<(), ScriptError> {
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

    Ok(())
}

fn register_world_ui_task_globals(
    lua: &mlua::Lua,
    globals: &Table,
    world_state: &Rc<RefCell<LuaScriptWorldState>>,
) -> Result<(), ScriptError> {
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
