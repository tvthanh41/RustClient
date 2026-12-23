use std::collections::BTreeMap;
use std::fmt;

/// Maximum byte length of `CommandSetting::name` (`szCommand[32]` NUL-terminated, `0x0064c616`).
pub const MAX_COMMAND_NAME_BYTES: usize = 31;
/// Maximum byte length of `CommandSetting::script` (`szDo[128]` NUL-terminated, `0x0064c620`).
pub const MAX_COMMAND_SCRIPT_BYTES: usize = 127;

/// Packed `KShortcutKeyCentre` hotkey (`uKey = (mods << 16) | vk`, `0x00644c25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutKey(pub u32);

impl ShortcutKey {
    pub const MOD_SHIFT: u16 = 0x01;
    pub const MOD_CTRL: u16 = 0x02;
    pub const MOD_ALT: u16 = 0x04;
    pub const MOD_EXT: u16 = 0x08;

    /// Pack modifier flags (`MOD_*`) and a non-zero Windows virtual-key byte.
    pub const fn from_parts(mods: u16, vk: u8) -> Option<Self> {
        if vk == 0 {
            return None;
        }
        Some(Self(((mods as u32) << 16) | (vk as u32)))
    }

    pub const fn mods(self) -> u16 {
        (self.0 >> 16) as u16
    }

    pub const fn vk(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    /// Parse a shortcut specification such as `"ESC"`, `"Shift + LButton"`, or `"+"`.
    pub fn parse(spec: &str) -> Option<Self> {
        let mut rest = spec.trim();
        if rest.is_empty() {
            return None;
        }

        let mut mods: u16 = 0;
        loop {
            rest = rest.trim_start();
            // Preserve literal "+" and "Num+" as primary keys rather than modifier separators.
            if rest == "+" || rest.eq_ignore_ascii_case("num+") {
                break;
            }
            let Some(plus_idx) = rest.find('+') else {
                break;
            };
            let tok = rest[..plus_idx].trim();
            if tok.is_empty() {
                return None;
            }
            let bit = parse_modifier(tok)?;
            if mods & bit != 0 {
                return None;
            }
            mods |= bit;
            rest = &rest[plus_idx + 1..];
            if rest.trim().is_empty() {
                return None;
            }
        }

        let vk = parse_primary_vk(rest.trim())?;
        Self::from_parts(mods, vk)
    }

    /// Format into canonical `"Shift + Ctrl + Alt + <PrimaryName>"` matching `UiConfig.ini`.
    pub fn format_key(self) -> String {
        let Some(primary) = vk_to_name(self.vk()) else {
            return String::new();
        };
        let mods = self.mods();
        let mut parts: Vec<&str> = Vec::with_capacity(5);
        for &(bit, label) in MODIFIER_TABLE {
            if mods & bit != 0 {
                parts.push(label);
            }
        }
        parts.push(&primary);
        parts.join(" + ")
    }
}

impl fmt::Display for ShortcutKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_key())
    }
}

const MODIFIER_TABLE: &[(u16, &str)] = &[
    (ShortcutKey::MOD_SHIFT, "Shift"),
    (ShortcutKey::MOD_CTRL, "Ctrl"),
    (ShortcutKey::MOD_ALT, "Alt"),
    (ShortcutKey::MOD_EXT, "Ext"),
];

// Primary VK names (`0x008fc080`) with legacy parser aliases (`0x00ba304c`).
const NAMED_VKS: &[(u8, &str, Option<&str>)] = &[
    (0x01, "LButton", None),
    (0x02, "RButton", None),
    (0x04, "MButton", None),
    (0x08, "BackSpace", None),
    (0x09, "Tab", None),
    (0x0D, "Enter", None),
    (0x1B, "ESC", None),
    (0x20, "Space", None),
    (0x21, "PageUp", None),
    (0x22, "PageDown", None),
    (0x23, "End", None),
    (0x24, "Home", None),
    (0x25, "Left", None),
    (0x26, "Up", None),
    (0x27, "Right", None),
    (0x28, "Down", None),
    (0x2C, "PrintScreen", None),
    (0x2D, "Insert", None),
    (0x2E, "Delete", Some("Del")),
    (0x6A, "Num*", None),
    (0x6B, "Num+", None),
    (0x6D, "Num-", None),
    (0x6E, "Num.", None),
    (0x6F, "Num/", None),
    (0xBA, ";", None),
    (0xBB, "=", Some("+")),
    (0xBC, ",", None),
    (0xBD, "-", Some("_")),
    (0xBE, ".", None),
    (0xBF, "/", None),
    (0xC0, "`", None),
    // OEM bracket/backslash/quote keys from legacy VK table (see docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §6).
    (0xDB, "[", None),
    (0xDC, "\\", None),
    (0xDD, "]", None),
    (0xDE, "'", None),
];

fn parse_modifier(token: &str) -> Option<u16> {
    MODIFIER_TABLE
        .iter()
        .find(|&&(_, name)| name.eq_ignore_ascii_case(token))
        .map(|&(bit, _)| bit)
}

fn parse_primary_vk(token: &str) -> Option<u8> {
    if token.is_empty() {
        return None;
    }

    if token.len() == 1 {
        let b = token.as_bytes()[0];
        if b.is_ascii_digit() {
            return Some(b);
        }
        if b.is_ascii_alphabetic() {
            return Some(b.to_ascii_uppercase());
        }
    }

    if let Some(&(vk, _, _)) = NAMED_VKS.iter().find(|&&(_, canonical, alias)| {
        canonical.eq_ignore_ascii_case(token)
            || alias.is_some_and(|a| a.eq_ignore_ascii_case(token))
    }) {
        return Some(vk);
    }

    if let Some(rest) = strip_ascii_prefix(token, "Num") {
        if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
            return Some(0x60 + (rest.as_bytes()[0] - b'0'));
        }
    }

    if let Some(rest) = strip_ascii_prefix(token, "F") {
        if !rest.is_empty() && !rest.starts_with('0') && rest.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(n) = rest.parse::<u8>() {
                if (1..=24).contains(&n) {
                    return Some(0x6F + n);
                }
            }
        }
    }

    None
}

fn vk_to_name(vk: u8) -> Option<String> {
    if let Some(&(_, canonical, _)) = NAMED_VKS.iter().find(|&&(code, _, _)| code == vk) {
        return Some(canonical.to_owned());
    }
    match vk {
        b'0'..=b'9' | b'A'..=b'Z' => Some((vk as char).to_string()),
        0x60..=0x69 => Some(format!("Num{}", vk - 0x60)),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => None,
    }
}

fn strip_ascii_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &s[prefix.len()..])
}

/// Entry in `KShortcutKeyCentre`'s `COMMAND_SETTING` table (`0x00ba13b0`, stride `0xa4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSetting {
    pub key: Option<ShortcutKey>,
    pub name: String,
    pub script: String,
}

impl CommandSetting {
    pub fn new(key: Option<ShortcutKey>, name: &str, script: &str) -> Self {
        Self {
            key,
            name: truncate_utf8_bytes(name, MAX_COMMAND_NAME_BYTES),
            script: truncate_utf8_bytes(script, MAX_COMMAND_SCRIPT_BYTES),
        }
    }

    pub fn key(&self) -> Option<ShortcutKey> {
        self.key
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn script(&self) -> &str {
        &self.script
    }
}

/// Registered slash-command alias (`RegisterFunctionAlias`, `0x00ba2fc8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionAlias {
    pub alias: String,
    pub fn_name: String,
    pub default_args: Vec<String>,
}

impl FunctionAlias {
    pub fn alias(&self) -> &str {
        &self.alias
    }

    pub fn fn_name(&self) -> &str {
        &self.fn_name
    }

    pub fn default_args(&self) -> &[String] {
        &self.default_args
    }
}

/// Parsed `[ScriptAuto]` and `[ShortcutSet]` version metadata from `UiConfig.ini` (`0x006445b0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptAutoSection {
    pub version: Option<i32>,
    pub min_version: i32,
    pub statements: Vec<String>,
}

impl Default for ScriptAutoSection {
    fn default() -> Self {
        Self {
            version: None,
            min_version: 1,
            statements: Vec::new(),
        }
    }
}

impl ScriptAutoSection {
    pub fn version(&self) -> Option<i32> {
        self.version
    }

    pub fn min_version(&self) -> i32 {
        self.min_version
    }

    pub fn statements(&self) -> &[String] {
        &self.statements
    }

    /// Returns `true` when `[ScriptAuto].Version >= [ShortcutSet].Version` (`0x00644639`).
    pub fn is_applicable(&self) -> bool {
        self.version.unwrap_or(0) >= self.min_version
    }
}

/// Raw-byte `[ScriptAuto]` and `[ShortcutSet]` section parsed from legacy TCVN3 `UiConfig.ini` (`0x006445b0`).
/// Preserves single-byte `0x80..=0xFF` literals verbatim for `mlua::Lua::load(&[u8])`.
/// See `docs/evidence/shortcut-key-centre-and-esc.md` Addendum (2026-12-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptAutoBytesSection {
    pub version: Option<i32>,
    pub min_version: i32,
    pub statements: Vec<Vec<u8>>,
}

impl Default for ScriptAutoBytesSection {
    fn default() -> Self {
        Self {
            version: None,
            min_version: 1,
            statements: Vec::new(),
        }
    }
}

impl ScriptAutoBytesSection {
    pub fn version(&self) -> Option<i32> {
        self.version
    }

    pub fn min_version(&self) -> i32 {
        self.min_version
    }

    pub fn statements(&self) -> &[Vec<u8>] {
        &self.statements
    }

    /// Returns `true` when `[ScriptAuto].Version >= [ShortcutSet].Version` (`0x00644639`).
    pub fn is_applicable(&self) -> bool {
        self.version.unwrap_or(0) >= self.min_version
    }
}

/// Extract `[ScriptAuto]` `Version` and ordered numbered raw-byte Lua statements from
/// `UiConfig.ini` bytes, along with optional `[ShortcutSet]` `Version` (`min_version`, default `1`).
pub fn parse_script_auto_ini_bytes(raw: &[u8]) -> ScriptAutoBytesSection {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Other,
        ScriptAuto,
        ShortcutSet,
    }

    let mut current = Section::Other;
    let mut version: Option<i32> = None;
    let mut min_version: i32 = 1;
    let mut numbered: BTreeMap<usize, Vec<u8>> = BTreeMap::new();

    let mut bytes = raw;
    while let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        bytes = rest;
    }

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = trim_ascii_bytes(raw_line);
        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"#") {
            continue;
        }
        if let Some(sec_name) = line.strip_prefix(b"[").and_then(|s| s.strip_suffix(b"]")) {
            let sec = trim_ascii_bytes(sec_name);
            current = if sec.eq_ignore_ascii_case(b"ScriptAuto") {
                Section::ScriptAuto
            } else if sec.eq_ignore_ascii_case(b"ShortcutSet") {
                Section::ShortcutSet
            } else {
                Section::Other
            };
            continue;
        }
        let Some(eq_idx) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = trim_ascii_bytes(&line[..eq_idx]);
        let val = trim_ascii_bytes(&line[eq_idx + 1..]);

        match current {
            Section::ScriptAuto => {
                if key.eq_ignore_ascii_case(b"Version") {
                    if let Some(v) = std::str::from_utf8(val)
                        .ok()
                        .and_then(|s| s.parse::<i32>().ok())
                    {
                        version = Some(v);
                    }
                } else if !key.is_empty()
                    && key.iter().all(|b| b.is_ascii_digit())
                    && !val.is_empty()
                {
                    if let Some(idx) = std::str::from_utf8(key)
                        .ok()
                        .and_then(|s| s.parse::<usize>().ok())
                    {
                        numbered.insert(idx, val.to_vec());
                    }
                }
            }
            Section::ShortcutSet => {
                if key.eq_ignore_ascii_case(b"Version") {
                    if let Some(v) = std::str::from_utf8(val)
                        .ok()
                        .and_then(|s| s.parse::<i32>().ok())
                    {
                        min_version = v;
                    }
                }
            }
            Section::Other => {}
        }
    }

    ScriptAutoBytesSection {
        version,
        min_version,
        statements: numbered.into_values().collect(),
    }
}

/// Extract `[ScriptAuto]` `Version` and ordered numbered statements from `UiConfig.ini` text,
/// along with optional `[ShortcutSet]` `Version` (`min_version`, default `1`).
pub fn parse_script_auto_ini(ini_text: &str) -> ScriptAutoSection {
    let raw = parse_script_auto_ini_bytes(ini_text.as_bytes());
    ScriptAutoSection {
        version: raw.version,
        min_version: raw.min_version,
        statements: raw
            .statements
            .into_iter()
            .map(|stmt| {
                String::from_utf8(stmt)
                    .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned())
            })
            .collect(),
    }
}

/// Pure-Rust mirror of `KShortcutKeyCentre` command, alias, and phrase tables (`0x00ba13b0`, `0x00ba2fc8`).
/// Intentionally exposed `public API for FEAT-18` (wrapped by `ShortcutRuntime` in TASK-18-04).
/// See docs/evidence/shortcut-key-centre-and-esc.md §1–§3 and Addendum (2026-12-05).
#[derive(Debug, Clone)]
pub struct ShortcutRegistry {
    commands: Vec<CommandSetting>,
    aliases: Vec<FunctionAlias>,
    phrases: [String; 10],
    banned_channels: Vec<String>,
}

impl Default for ShortcutRegistry {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            aliases: Vec::new(),
            phrases: std::array::from_fn(|_| String::new()),
            banned_channels: Vec::new(),
        }
    }
}

impl ShortcutRegistry {
    pub const SCRIPT_AUTO_VERSION: i32 = 5;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn parse_key(spec: &str) -> Option<ShortcutKey> {
        ShortcutKey::parse(spec)
    }

    /// Upsert a command matching `0x00644da0` / `0x0064c560`.
    pub fn add_command(&mut self, key: Option<ShortcutKey>, name: &str, script: &str) {
        if key.is_none() && name.is_empty() {
            return;
        }
        let cmd = CommandSetting::new(key, name, script);
        if let Some(k) = cmd.key {
            if let Some(existing) = self.commands.iter_mut().find(|c| c.key == Some(k)) {
                *existing = cmd;
                return;
            }
        } else if !cmd.name.is_empty() {
            if let Some(existing) = self
                .commands
                .iter_mut()
                .find(|c| !c.name.is_empty() && c.name.eq_ignore_ascii_case(&cmd.name))
            {
                *existing = cmd;
                return;
            }
        }
        self.commands.push(cmd);
    }

    /// Remove commands matching `0x0064c670`, or clear all when `key.is_none() && name.is_empty()`.
    pub fn remove_command(&mut self, key: Option<ShortcutKey>, name: &str) {
        if key.is_none() && name.is_empty() {
            self.commands.clear();
            return;
        }
        if let Some(k) = key {
            self.commands.retain(|c| c.key != Some(k));
        } else {
            let truncated = truncate_utf8_bytes(name, MAX_COMMAND_NAME_BYTES);
            self.commands
                .retain(|c| c.name.is_empty() || !c.name.eq_ignore_ascii_case(&truncated));
        }
    }

    pub fn clear_commands(&mut self) {
        self.commands.clear();
    }

    pub fn find_by_key(&self, key: ShortcutKey) -> Option<&CommandSetting> {
        self.commands.iter().find(|c| c.key == Some(key))
    }

    pub fn find_by_name(&self, name: &str) -> Option<&CommandSetting> {
        if name.is_empty() {
            return None;
        }
        self.commands
            .iter()
            .find(|c| !c.name.is_empty() && c.name.eq_ignore_ascii_case(name))
    }

    pub fn register_alias(&mut self, alias: &str, fn_name: &str, default_args: Vec<String>) {
        if alias.is_empty() || fn_name.is_empty() {
            return;
        }
        if let Some(existing) = self
            .aliases
            .iter_mut()
            .find(|a| a.alias.eq_ignore_ascii_case(alias))
        {
            existing.fn_name = fn_name.to_owned();
            existing.default_args = default_args;
            return;
        }
        self.aliases.push(FunctionAlias {
            alias: alias.to_owned(),
            fn_name: fn_name.to_owned(),
            default_args,
        });
    }

    pub fn set_phrase(&mut self, index: usize, text: &str) -> bool {
        let Some(slot) = self.phrases.get_mut(index) else {
            return false;
        };
        *slot = text.to_owned();
        true
    }

    pub fn phrase(&self, index: usize) -> Option<&str> {
        self.phrases.get(index).map(String::as_str)
    }

    pub fn ban_channel(&mut self, channel: &str) {
        let trimmed = channel.trim();
        if trimmed.is_empty() || self.is_channel_banned(trimmed) {
            return;
        }
        self.banned_channels.push(trimmed.to_owned());
    }

    pub fn is_channel_banned(&self, channel: &str) -> bool {
        let trimmed = channel.trim();
        !trimmed.is_empty()
            && self
                .banned_channels
                .iter()
                .any(|c| c.eq_ignore_ascii_case(trimmed))
    }

    pub fn banned_channels(&self) -> &[String] {
        &self.banned_channels
    }

    pub fn commands(&self) -> &[CommandSetting] {
        &self.commands
    }

    pub fn aliases(&self) -> &[FunctionAlias] {
        &self.aliases
    }

    /// Expand a `/` chat command (`0x00647020` / `0x00646b60`), returning `None` to fall
    /// through to `/Target message` whisper parsing.
    pub fn translate_slash_command(&self, raw_after_slash: &str) -> Option<String> {
        let normalized = raw_after_slash.replace('\u{3000}', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return None;
        }

        if let Some(cmd) = self.find_by_name(trimmed) {
            if !cmd.script.is_empty() {
                return Some(cmd.script.clone());
            }
        }

        let mut tokens = trimmed.split_ascii_whitespace();
        let head = tokens.next()?;
        let alias = self
            .aliases
            .iter()
            .find(|a| a.alias.eq_ignore_ascii_case(head))?;

        let user_args: Vec<&str> = tokens.collect();
        let mut args = Vec::with_capacity(user_args.len().max(alias.default_args.len()));
        for arg in &user_args {
            args.push(quote_lua_string(arg));
        }
        for default_expr in alias.default_args.iter().skip(user_args.len()) {
            args.push(default_expr.clone());
        }
        Some(format!("{}({})", alias.fn_name, args.join(", ")))
    }

    /// Serialize commands, aliases, and non-empty phrases into `[ScriptAuto]` INI (`Version=5`).
    pub fn to_script_auto_ini(&self) -> String {
        use std::fmt::Write;

        let mut out = format!("[ScriptAuto]\nVersion={}\n", Self::SCRIPT_AUTO_VERSION);
        let mut seq = 0usize;

        for cmd in &self.commands {
            let key_str = cmd.key.map_or_else(String::new, ShortcutKey::format_key);
            let _ = writeln!(
                out,
                "{}=AddCommand({}, {}, {})",
                seq,
                quote_lua_string(&key_str),
                quote_lua_string(&cmd.name),
                quote_lua_string(&cmd.script)
            );
            seq += 1;
        }

        for alias in &self.aliases {
            let mut params = Vec::with_capacity(3 + alias.default_args.len());
            params.push(quote_lua_string(&alias.alias));
            params.push(quote_lua_string(&alias.fn_name));
            params.push(alias.default_args.len().to_string());
            for expr in &alias.default_args {
                params.push(quote_lua_string(expr));
            }
            let _ = writeln!(out, "{}=RegisterFunctionAlias({})", seq, params.join(", "));
            seq += 1;
        }

        for (idx, text) in self.phrases.iter().enumerate() {
            if !text.is_empty() {
                let _ = writeln!(
                    out,
                    "{}=SetPhrase({}, {})",
                    seq,
                    idx,
                    quote_lua_string(text)
                );
                seq += 1;
            }
        }

        out
    }

    /// Serialize commands, aliases, and non-empty phrases into raw-byte `[ScriptAuto]` INI
    /// (`Version=5`), mapping `U+0080..=U+00FF` codepoints back to single bytes.
    pub fn to_script_auto_ini_bytes(&self) -> Vec<u8> {
        let text = self.to_script_auto_ini();
        let mut out = Vec::with_capacity(text.len());
        let mut utf8_buf = [0u8; 4];
        for ch in text.chars() {
            if let Ok(byte) = u8::try_from(ch as u32) {
                out.push(byte);
            } else {
                out.extend_from_slice(ch.encode_utf8(&mut utf8_buf).as_bytes());
            }
        }
        out
    }
}

fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

fn quote_lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) == 0x7F => {
                use std::fmt::Write;
                let _ = write!(out, "\\{:03}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk_table_covers_punctuation_and_numpad_operators() {
        assert_eq!(ShortcutKey::parse("Num*"), ShortcutKey::from_parts(0, 0x6A));
        assert_eq!(ShortcutKey::parse("Num+"), ShortcutKey::from_parts(0, 0x6B));
        assert_eq!(ShortcutKey::parse("Num-"), ShortcutKey::from_parts(0, 0x6D));
        assert_eq!(ShortcutKey::parse("Num."), ShortcutKey::from_parts(0, 0x6E));
        assert_eq!(ShortcutKey::parse("Num/"), ShortcutKey::from_parts(0, 0x6F));
        assert_eq!(
            ShortcutKey::parse("Ctrl + Num+"),
            ShortcutKey::from_parts(ShortcutKey::MOD_CTRL, 0x6B)
        );
        assert_eq!(ShortcutKey::parse(";"), ShortcutKey::from_parts(0, 0xBA));
        assert_eq!(ShortcutKey::parse("_"), ShortcutKey::from_parts(0, 0xBD));
        assert_eq!(ShortcutKey::parse("F24"), ShortcutKey::from_parts(0, 0x87));
        assert_eq!(ShortcutKey::parse("F0"), None);
        assert_eq!(ShortcutKey::parse("F25"), None);
        assert_eq!(ShortcutKey::parse("F01"), None);
        assert_eq!(ShortcutKey::parse("Shift + "), None);
        assert_eq!(ShortcutKey::parse("++"), None);
    }

    #[test]
    fn quote_lua_string_escapes_control_chars_and_quotes() {
        assert_eq!(
            quote_lua_string("a\\b\"c\nd\re\tf\0g"),
            "\"a\\\\b\\\"c\\nd\\re\\tf\\000g\""
        );
    }
}
