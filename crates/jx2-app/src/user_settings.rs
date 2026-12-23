use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jx2_vfs::resolve_or_default_child;

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// `UserData/uiCommon.ini` (`[Login]` saved selections + `[Options]` `option_00..option_10`).
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.2.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UiCommonConfig {
    pub login: Vec<(String, String)>,
    pub options: [u8; 11],
}

/// Per-role `UserData/<role_dir>/UiConfig.ini` (legacy 8-section schema; public API for FEAT-03).
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.3.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoleUiConfig {
    /// `[Main] Scheme=` value (UTF-8/ASCII; note: raw GBK bytes like `\xB5\xDA\xC8\xFD\xB0\xE6` in legacy files decode lossily to U+FFFD on save).
    pub scheme: String,
    pub show_life: i32,
    pub show_name: i32,
    pub pk: String,
    pub right_skill_id: u32,
    pub right_skill_level: u32,
    pub left_skill_id: u32,
    pub left_skill_level: u32,
    pub cur_line: u32,
    pub bar1: u32,
    pub bar2: u32,
    pub bar3: u32,
    /// Complete raw `[ScriptAuto]` section bytes (including `[ScriptAuto]` header line) or empty.
    pub script_auto_raw: Vec<u8>,
    /// Verbatim raw bytes of all other sections (`[ShortSkill]`, `[AutoMove]`, `[IbLastPay]`, `[UIMaster]`, ...).
    pub extra_sections_raw: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiCommonSection {
    Other,
    Login,
    Options,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoleUiSection {
    None,
    Main,
    Player,
    QuickBar,
    ScriptAuto,
    Extra,
}

fn write_bytes_atomic(path: &Path, payload: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    if let Err(err) = fs::write(&tmp_path, payload) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

fn normalize_raw_section(mut raw: Vec<u8>) -> Vec<u8> {
    while raw.ends_with(b"\n\n") || raw.ends_with(b"\r\n\r\n") || raw.ends_with(b"\n\r\n") {
        if raw.ends_with(b"\r\n") {
            raw.truncate(raw.len() - 2);
        } else {
            raw.pop();
        }
    }
    if !raw.is_empty() && !raw.ends_with(b"\n") {
        raw.push(b'\n');
    }
    raw
}

fn append_raw_section(out: &mut Vec<u8>, raw: &[u8]) {
    if raw.is_empty() {
        return;
    }
    if !out.is_empty() && !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    if !out.is_empty() && !out.ends_with(b"\n\n") {
        out.push(b'\n');
    }
    out.extend_from_slice(raw);
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
}

fn parse_section_header(line: &[u8]) -> Option<&[u8]> {
    let trimmed = line.trim_ascii();
    if trimmed.len() >= 2 && trimmed.starts_with(b"[") && trimmed.ends_with(b"]") {
        Some(trimmed[1..trimmed.len() - 1].trim_ascii())
    } else {
        None
    }
}

fn split_key_value_bytes(line: &[u8]) -> Option<(&[u8], &[u8])> {
    let eq_pos = line.iter().position(|&b| b == b'=')?;
    let key = line[..eq_pos].trim_ascii();
    let val = line[eq_pos + 1..].trim_ascii();
    Some((key, val))
}

fn parse_ascii_int<T: std::str::FromStr>(bytes: &[u8]) -> Option<T> {
    std::str::from_utf8(bytes).ok()?.trim().parse().ok()
}

impl UiCommonConfig {
    pub fn parse_str(text: &str) -> Self {
        let mut cfg = Self::default();
        let mut section = UiCommonSection::Other;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                let name = trimmed[1..trimmed.len() - 1].trim();
                section = if name.eq_ignore_ascii_case("Login") {
                    UiCommonSection::Login
                } else if name.eq_ignore_ascii_case("Options") {
                    UiCommonSection::Options
                } else {
                    UiCommonSection::Other
                };
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
                continue;
            };
            let key = raw_key.trim();
            let val = raw_val.trim();
            match section {
                UiCommonSection::Login => {
                    if key.is_empty() {
                        continue;
                    }
                    cfg.set_login(key, val);
                }
                UiCommonSection::Options => {
                    const PREFIX: &str = "option_";
                    if key.is_ascii()
                        && key.len() == PREFIX.len() + 2
                        && key[..PREFIX.len()].eq_ignore_ascii_case(PREFIX)
                    {
                        if let [tens @ b'0'..=b'9', ones @ b'0'..=b'9'] =
                            &key.as_bytes()[PREFIX.len()..]
                        {
                            let index = usize::from(tens - b'0') * 10 + usize::from(ones - b'0');
                            cfg.set_option(index, u8::from(val != "0" && !val.is_empty()));
                        }
                    }
                }
                UiCommonSection::Other => {}
            }
        }
        cfg
    }

    pub fn to_ini_string(&self) -> String {
        let mut out = String::from("[Login]\n");
        for (k, v) in &self.login {
            let _ = writeln!(out, "{k}={v}");
        }
        out.push_str("\n[Options]\n");
        for (i, &val) in self.options.iter().enumerate() {
            let v = u8::from(val != 0);
            let _ = writeln!(out, "option_{i:02}={v}");
        }
        out
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        fs::read_to_string(path).map(|s| Self::parse_str(&s))
    }

    pub fn load_or_default(path: &Path) -> Self {
        Self::load(path).unwrap_or_default()
    }

    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        write_bytes_atomic(path, self.to_ini_string().as_bytes())
    }

    pub fn option(&self, index: usize) -> u8 {
        self.options.get(index).copied().unwrap_or(0)
    }

    pub fn set_option(&mut self, index: usize, value: u8) {
        if let Some(slot) = self.options.get_mut(index) {
            *slot = u8::from(value != 0);
        }
    }

    pub fn get_login(&self, key: &str) -> Option<&str> {
        self.login
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    pub fn set_login(&mut self, key: &str, value: impl Into<String>) {
        if let Some((_, existing)) = self
            .login
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
        {
            *existing = value.into();
        } else {
            self.login.push((key.to_string(), value.into()));
        }
    }
}

impl RoleUiConfig {
    pub fn path_in_role_dir(role_dir: &Path) -> PathBuf {
        resolve_or_default_child(role_dir, "UiConfig.ini")
    }

    pub fn parse_bytes(raw: &[u8]) -> Self {
        let mut cfg = Self::default();
        let mut section = RoleUiSection::None;

        for (line_idx, line) in raw.split_inclusive(|&b| b == b'\n').enumerate() {
            let header_check = if line_idx == 0 {
                line.strip_prefix(UTF8_BOM).unwrap_or(line)
            } else {
                line
            };
            if let Some(name) = parse_section_header(header_check) {
                if name.eq_ignore_ascii_case(b"Main") {
                    section = RoleUiSection::Main;
                } else if name.eq_ignore_ascii_case(b"Player") {
                    section = RoleUiSection::Player;
                } else if name.eq_ignore_ascii_case(b"QuickBar") {
                    section = RoleUiSection::QuickBar;
                } else if name.eq_ignore_ascii_case(b"ScriptAuto") {
                    section = RoleUiSection::ScriptAuto;
                    cfg.script_auto_raw.extend_from_slice(header_check);
                } else {
                    section = RoleUiSection::Extra;
                    cfg.extra_sections_raw.extend_from_slice(header_check);
                }
                continue;
            }

            match section {
                RoleUiSection::ScriptAuto => {
                    cfg.script_auto_raw.extend_from_slice(line);
                }
                RoleUiSection::Extra => {
                    cfg.extra_sections_raw.extend_from_slice(line);
                }
                RoleUiSection::Main | RoleUiSection::Player | RoleUiSection::QuickBar => {
                    let trimmed = header_check.trim_ascii();
                    if trimmed.is_empty() || trimmed.starts_with(b";") || trimmed.starts_with(b"#")
                    {
                        continue;
                    }
                    let Some((key, val)) = split_key_value_bytes(trimmed) else {
                        continue;
                    };
                    match section {
                        RoleUiSection::Main => {
                            if key.eq_ignore_ascii_case(b"Scheme") {
                                cfg.scheme = String::from_utf8_lossy(val).into_owned();
                            }
                        }
                        RoleUiSection::Player => {
                            if key.eq_ignore_ascii_case(b"ShowLife") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.show_life = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"ShowName") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.show_name = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"PK") {
                                cfg.pk = String::from_utf8_lossy(val).into_owned();
                            } else if key.eq_ignore_ascii_case(b"RightSkillId") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.right_skill_id = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"RightSkillLevel") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.right_skill_level = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"LeftSkillId") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.left_skill_id = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"LeftSkillLevel") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.left_skill_level = v;
                                }
                            }
                        }
                        RoleUiSection::QuickBar => {
                            if key.eq_ignore_ascii_case(b"CurLine") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.cur_line = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"bar1") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.bar1 = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"bar2") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.bar2 = v;
                                }
                            } else if key.eq_ignore_ascii_case(b"bar3") {
                                if let Some(v) = parse_ascii_int(val) {
                                    cfg.bar3 = v;
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                RoleUiSection::None => {}
            }
        }

        cfg.script_auto_raw = normalize_raw_section(cfg.script_auto_raw);
        cfg.extra_sections_raw = normalize_raw_section(cfg.extra_sections_raw);
        cfg
    }

    pub fn to_ini_bytes(&self) -> Vec<u8> {
        let mut out = format!(
            "[Main]\nScheme={}\n\n[Player]\nShowLife={}\nShowName={}\nPK={}\nRightSkillId={}\nRightSkillLevel={}\nLeftSkillId={}\nLeftSkillLevel={}\n\n[QuickBar]\nCurLine={}\nbar1={}\nbar2={}\nbar3={}\n",
            self.scheme,
            self.show_life,
            self.show_name,
            self.pk,
            self.right_skill_id,
            self.right_skill_level,
            self.left_skill_id,
            self.left_skill_level,
            self.cur_line,
            self.bar1,
            self.bar2,
            self.bar3,
        )
        .into_bytes();

        append_raw_section(&mut out, &self.script_auto_raw);
        append_raw_section(&mut out, &self.extra_sections_raw);
        out
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        fs::read(path).map(|b| Self::parse_bytes(&b))
    }

    pub fn load_or_default(path: &Path) -> Self {
        Self::load(path).unwrap_or_default()
    }

    pub fn with_script_auto(mut self, bytes: Vec<u8>) -> Self {
        self.script_auto_raw = normalize_raw_section(bytes);
        self
    }

    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        write_bytes_atomic(path, &self.to_ini_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "jx2_user_settings_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn ui_common_roundtrip_preserves_login_and_options() {
        let dir = unique_temp_dir("ui_common");
        let path = dir.join("uiCommon.ini");
        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);

        let mut cfg = UiCommonConfig::default();
        cfg.set_login("LastSelRegion0", "0");
        cfg.set_login("LastSelServer0", "1");
        cfg.set_login("LastSelName0", "Shiina Eopi");
        cfg.set_login("SelServerRegion", "0");
        cfg.set_login("LastGameServer", "Shiina Eopi");
        // Updating case-insensitively preserves original stored key casing and order.
        cfg.set_login("lastselserver0", "0");

        let expected_opts = [0, 1, 0, 1, 0, 0, 1, 1, 1, 0, 1];
        for (i, &val) in expected_opts.iter().enumerate() {
            cfg.set_option(i, val);
        }
        cfg.set_option(99, 1);
        assert_eq!(cfg.option(99), 0);

        cfg.save_atomic(&path).expect("save uiCommon.ini");
        assert!(!tmp_path.exists(), "leftover .tmp file after save_atomic");

        let loaded = UiCommonConfig::load(&path).expect("load uiCommon.ini");
        assert_eq!(loaded, cfg);
        assert_eq!(loaded.options, expected_opts);
        assert_eq!(
            loaded.login,
            vec![
                ("LastSelRegion0".to_string(), "0".to_string()),
                ("LastSelServer0".to_string(), "0".to_string()),
                ("LastSelName0".to_string(), "Shiina Eopi".to_string()),
                ("SelServerRegion".to_string(), "0".to_string()),
                ("LastGameServer".to_string(), "Shiina Eopi".to_string()),
            ]
        );
        assert_eq!(loaded.get_login("lastgamEsErVeR"), Some("Shiina Eopi"));

        let malformed = "[Login]\n=orphan\nValidKey=ok\n\n\
                         [Options]\noption_+1=1\noption_ 1=1\noption_1x=1\noption_02=1\n";
        let parsed_malformed = UiCommonConfig::parse_str(malformed);
        assert_eq!(parsed_malformed.get_login(""), None);
        assert_eq!(parsed_malformed.login.len(), 1);
        assert_eq!(parsed_malformed.get_login("ValidKey"), Some("ok"));
        assert_eq!(parsed_malformed.option(1), 0);
        assert_eq!(parsed_malformed.option(2), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn role_ui_config_roundtrip_preserves_script_auto_and_unknown_sections() {
        let dir = unique_temp_dir("role_ui");
        let path = RoleUiConfig::path_in_role_dir(&dir);
        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);

        let mut raw_input = Vec::new();
        raw_input.extend_from_slice(
            b"[Main]\nScheme=Classic\n\n\
              [Player]\nShowLife=8\nShowName=16\nPK=0,0\nRightSkillId=1234\nRightSkillLevel=5\nLeftSkillId=1886\nLeftSkillLevel=7\n\n\
              [QuickBar]\nCurLine=0\nbar1=1\nbar2=2\nbar3=3\n\n\
              [ScriptAuto]\nVersion=5\n0=Old(",
        );
        raw_input.extend_from_slice(b"\xB5\xDA\xC8\xFD");
        raw_input.extend_from_slice(b")\n\n");
        let expected_extra = b"[ShortSkill]\nShortcutSkill_0=101\n\n[UIMaster]\nChkOpenRecive=1\n";
        raw_input.extend_from_slice(expected_extra);

        let parsed = RoleUiConfig::parse_bytes(&raw_input);
        assert_eq!(parsed.scheme, "Classic");
        assert_eq!(parsed.show_life, 8);
        assert_eq!(parsed.show_name, 16);
        assert_eq!(parsed.pk, "0,0");
        assert_eq!(parsed.right_skill_id, 1234);
        assert_eq!(parsed.right_skill_level, 5);
        assert_eq!(parsed.left_skill_id, 1886);
        assert_eq!(parsed.left_skill_level, 7);
        assert_eq!(parsed.cur_line, 0);
        assert_eq!(parsed.bar1, 1);
        assert_eq!(parsed.bar2, 2);
        assert_eq!(parsed.bar3, 3);
        assert_eq!(
            parsed.script_auto_raw,
            b"[ScriptAuto]\nVersion=5\n0=Old(\xB5\xDA\xC8\xFD)\n"
        );
        assert_eq!(parsed.extra_sections_raw, expected_extra);

        let replacement_script_auto =
            b"[ScriptAuto]\nVersion=5\n0=New(\xB5\xDA\xC8\xFD)\n".to_vec();
        let updated = parsed.with_script_auto(replacement_script_auto.clone());
        updated.save_atomic(&path).expect("save UiConfig.ini");
        assert!(!tmp_path.exists(), "leftover .tmp file after save_atomic");

        let reloaded = RoleUiConfig::load(&path).expect("load UiConfig.ini");
        assert_eq!(reloaded.scheme, "Classic");
        assert_eq!(reloaded.show_life, 8);
        assert_eq!(reloaded.show_name, 16);
        assert_eq!(reloaded.pk, "0,0");
        assert_eq!(reloaded.right_skill_id, 1234);
        assert_eq!(reloaded.right_skill_level, 5);
        assert_eq!(reloaded.left_skill_id, 1886);
        assert_eq!(reloaded.left_skill_level, 7);
        assert_eq!(reloaded.cur_line, 0);
        assert_eq!(reloaded.bar1, 1);
        assert_eq!(reloaded.bar2, 2);
        assert_eq!(reloaded.bar3, 3);
        assert_eq!(reloaded.script_auto_raw, replacement_script_auto);
        assert_eq!(reloaded.extra_sections_raw, expected_extra);

        let mut overwritten = reloaded;
        overwritten.bar2 = 42;
        overwritten
            .save_atomic(&path)
            .expect("overwrite UiConfig.ini");
        assert!(!tmp_path.exists(), "leftover .tmp file after overwrite");
        let reloaded_after_overwrite =
            RoleUiConfig::load(&path).expect("reload overwritten UiConfig.ini");
        assert_eq!(reloaded_after_overwrite.bar2, 42);
        assert_eq!(reloaded_after_overwrite.right_skill_id, 1234);
        assert_eq!(reloaded_after_overwrite.right_skill_level, 5);

        let mut bom_crlf = vec![0xEF, 0xBB, 0xBF];
        for &b in &raw_input {
            if b == b'\n' {
                bom_crlf.push(b'\r');
            }
            bom_crlf.push(b);
        }
        let parsed_bom = RoleUiConfig::parse_bytes(&bom_crlf);
        assert_eq!(parsed_bom.scheme, "Classic");
        assert_eq!(parsed_bom.show_life, 8);
        assert_eq!(parsed_bom.show_name, 16);
        assert_eq!(parsed_bom.pk, "0,0");
        assert_eq!(parsed_bom.right_skill_id, 1234);
        assert_eq!(parsed_bom.right_skill_level, 5);
        assert_eq!(parsed_bom.left_skill_id, 1886);
        assert_eq!(parsed_bom.left_skill_level, 7);
        assert_eq!(parsed_bom.cur_line, 0);
        assert_eq!(parsed_bom.bar1, 1);
        assert_eq!(parsed_bom.bar2, 2);
        assert_eq!(parsed_bom.bar3, 3);

        let _ = fs::remove_dir_all(&dir);
    }
}
