pub mod compat;
pub mod error;
pub mod shortcut;
pub mod vm;

pub use compat::{install_lua4_globals, normalize_lua4_bytes, normalize_lua4_chunk};
pub use error::ScriptError;
pub use shortcut::{
    parse_script_auto_ini, CommandSetting, FunctionAlias, ScriptAutoSection, ShortcutKey,
    ShortcutRegistry, MAX_COMMAND_NAME_BYTES, MAX_COMMAND_SCRIPT_BYTES,
};
pub use vm::ScriptVm;
