use std::collections::BTreeMap;
use std::sync::Arc;

use jx2_vfs::VirtualFileSystem;

use super::value_conv::{lua_bytes_to_string, normalize_resource_key};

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
pub(super) struct TabFileData {
    pub(super) rows: Vec<Vec<String>>,
    pub(super) col_count: usize,
}

impl TabFileData {
    pub(super) fn parse(bytes: &[u8]) -> Self {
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

    pub(super) fn get(&self, row_1based: i32, col: &TabColLookup) -> Option<&str> {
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

pub(super) enum TabColLookup {
    Index(i32),
    Name(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct IniFileData {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniFileData {
    pub(super) fn parse(bytes: &[u8]) -> Self {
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

    pub(super) fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .get(&section.trim().to_ascii_lowercase())
            .and_then(|sec| sec.get(&key.trim().to_ascii_lowercase()))
            .map(String::as_str)
    }
}

/// World/VFS state owned by [`ShortcutRuntime`](super::ShortcutRuntime) for `KLuaScript` globals (`TabFile_*`, `IniFile_*`,
/// `Say`, `Talk`, `GetPos`, `PlaySFX`, `AddLocalNews`).
#[derive(Debug, Default)]
pub struct LuaScriptWorldState {
    pub(super) vfs: Option<Arc<VirtualFileSystem>>,
    pub(super) registered_tab_bytes: BTreeMap<String, Vec<u8>>,
    pub(super) registered_ini_bytes: BTreeMap<String, Vec<u8>>,
    pub(super) tab_files: BTreeMap<String, TabFileData>,
    pub(super) ini_files: BTreeMap<String, IniFileData>,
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

    pub(super) fn resolve_bytes(&self, path: &str, is_ini: bool) -> Option<Vec<u8>> {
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
