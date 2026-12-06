use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use jx2_app::config::AppConfig;
use jx2_vfs::{
    resolve_case_insensitive_child, resolve_case_insensitive_rel_path, resolve_or_default_child,
    resolve_package_ini,
};

use crate::bishop_session::RealmEntry;

pub const DEFAULT_GAME_SERV_PORT: u16 = 32489;

/// Resolved client installation root and optional `data/` directory.
/// See docs/evidence/client-startup-and-install-layout.md §1–§2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallRoot {
    root_dir: PathBuf,
    data_dir: Option<PathBuf>,
}

fn non_empty_path(raw: Option<PathBuf>) -> Option<PathBuf> {
    raw.filter(|path| !path.as_os_str().to_string_lossy().trim().is_empty())
}

fn has_file_ci(dir: &Path, name: &str) -> bool {
    resolve_case_insensitive_child(dir, name).is_some_and(|p| p.is_file())
}

fn find_data_dir(root: &Path) -> Option<PathBuf> {
    if let Some(data_dir) = resolve_case_insensitive_child(root, "data").filter(|p| p.is_dir()) {
        return Some(data_dir);
    }
    ["font.pak", "shiina.pak", "ui.pak"]
        .into_iter()
        .any(|name| has_file_ci(root, name))
        .then(|| root.to_path_buf())
}

fn has_root_config_markers(dir: &Path) -> bool {
    resolve_package_ini(dir).is_some() || has_file_ci(dir, "config.ini")
}

fn has_client_markers(dir: &Path) -> bool {
    has_root_config_markers(dir)
        || resolve_case_insensitive_child(dir, "data").is_some_and(|p| p.is_dir())
}

impl InstallRoot {
    pub fn resolve(
        env_client_dir: Option<PathBuf>,
        env_data_dir: Option<PathBuf>,
        exe_dir: Option<PathBuf>,
        cwd: PathBuf,
    ) -> Self {
        if let Some(root_dir) = non_empty_path(env_client_dir) {
            let data_dir = find_data_dir(&root_dir);
            return Self { root_dir, data_dir };
        }
        if let Some(dir) = non_empty_path(env_data_dir) {
            let leaf_is_data = dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("data"));
            if leaf_is_data {
                let parent = dir
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| cwd.clone());
                if has_root_config_markers(&parent) {
                    return Self {
                        root_dir: parent,
                        data_dir: Some(dir),
                    };
                }
            }
            let data_dir = find_data_dir(&dir).or_else(|| Some(dir.clone()));
            return Self {
                root_dir: dir,
                data_dir,
            };
        }
        if let Some(root_dir) = non_empty_path(exe_dir).filter(|d| has_client_markers(d)) {
            let data_dir = find_data_dir(&root_dir);
            return Self { root_dir, data_dir };
        }
        let data_dir = find_data_dir(&cwd);
        Self {
            root_dir: cwd,
            data_dir,
        }
    }

    pub fn from_process_env() -> Self {
        let env_client_dir = std::env::var_os("JX2_CLIENT_DIR").map(PathBuf::from);
        let env_data_dir = std::env::var_os("JX2_DATA_DIR").map(PathBuf::from);
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::resolve(env_client_dir, env_data_dir, exe_dir, cwd)
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn data_dir(&self) -> Option<&Path> {
        self.data_dir.as_deref()
    }

    pub fn config_ini_path(&self) -> PathBuf {
        resolve_or_default_child(&self.root_dir, "config.ini")
    }

    pub fn user_data_dir(&self) -> PathBuf {
        resolve_or_default_child(&self.root_dir, "UserData")
    }

    pub fn shortcuts_ini_path(&self) -> PathBuf {
        resolve_or_default_child(&self.user_data_dir(), "shortcuts.ini")
    }

    pub fn logs_dir(&self) -> PathBuf {
        resolve_or_default_child(&self.root_dir, "logs")
    }

    pub fn package_ini(&self) -> Option<(PathBuf, String)> {
        resolve_package_ini(&self.root_dir).map(|(_, name)| (self.root_dir.clone(), name))
    }

    pub fn font_dir(&self) -> Option<PathBuf> {
        [self.data_dir.as_deref(), Some(self.root_dir.as_path())]
            .into_iter()
            .flatten()
            .find(|dir| has_file_ci(dir, "font.pak"))
            .map(Path::to_path_buf)
    }

    pub fn legacy_pak_dir(&self) -> Option<PathBuf> {
        [self.data_dir.as_deref(), Some(self.root_dir.as_path())]
            .into_iter()
            .flatten()
            .find(|dir| has_file_ci(dir, "shiina.pak") || has_file_ci(dir, "ui.pak"))
            .map(Path::to_path_buf)
    }

    pub fn connectings_ini_path(&self) -> Option<PathBuf> {
        resolve_case_insensitive_rel_path(&self.root_dir, "settings/connectings.ini")
            .filter(|p| p.is_file())
    }
}

pub fn game_serv_port(config: &AppConfig) -> u16 {
    config
        .get_extra_value("server", "gameservport")
        .and_then(|v| v.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_GAME_SERV_PORT)
}

fn strip_color_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let is_color = after
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("<color"))
            || after
                .get(..7)
                .is_some_and(|p| p.eq_ignore_ascii_case("</color"));
        if is_color {
            if let Some(end) = after.find('>') {
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = &after[1..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Parses `[Region_<n>]` `<i_Title>`/`<i_Address>` pairs from `settings/connectings.ini`.
/// Tolerates sparse/mismatched `Count=` entries. See docs/evidence/client-startup-and-install-layout.md §4.
pub fn parse_connectings_ini(content: &str, default_port: u16) -> Vec<RealmEntry> {
    let mut entries: BTreeMap<(u32, u32), (Option<String>, Option<String>)> = BTreeMap::new();
    let mut current_region: Option<u32> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = trimmed[1..trimmed.len() - 1].trim();
            current_region = section
                .get(..7)
                .filter(|p| p.eq_ignore_ascii_case("region_"))
                .and_then(|_| section[7..].parse::<u32>().ok());
            continue;
        }
        let Some(region_idx) = current_region else {
            continue;
        };
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let Some((idx_str, field)) = key.trim().split_once('_') else {
            continue;
        };
        let Ok(item_idx) = idx_str.parse::<u32>() else {
            continue;
        };
        let slot = entries.entry((region_idx, item_idx)).or_default();
        if field.eq_ignore_ascii_case("title") {
            slot.0 = Some(val.trim().to_string());
        } else if field.eq_ignore_ascii_case("address") {
            slot.1 = Some(val.trim().to_string());
        }
    }

    let mut realms = Vec::new();
    for ((region_idx, item_idx), (title, address)) in entries {
        let Some(raw_addr) = address
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let addr = if let Ok(sock) = raw_addr.parse::<SocketAddr>() {
            sock
        } else if let Ok(ip) = raw_addr.parse::<IpAddr>() {
            SocketAddr::new(ip, default_port)
        } else {
            continue;
        };
        let cleaned = title.as_deref().map(strip_color_tags).unwrap_or_default();
        let name = if cleaned.is_empty() {
            raw_addr
        } else {
            cleaned
        };
        realms.push(RealmEntry {
            id: format!("region_{region_idx}_{item_idx}"),
            name,
            addr,
        });
    }
    realms
}

pub fn load_login_realms(
    install_root: &InstallRoot,
    config: &AppConfig,
    env_bishop_addr: Option<&str>,
) -> Vec<RealmEntry> {
    let default_port = game_serv_port(config);
    let mut realms = Vec::new();
    let mut seen_addrs = HashSet::new();

    if let Some(addr) = env_bishop_addr.and_then(|s| s.trim().parse::<SocketAddr>().ok()) {
        seen_addrs.insert(addr);
        realms.push(RealmEntry {
            id: "env".to_string(),
            name: "LOCAL REALM".to_string(),
            addr,
        });
    }
    if let Some(path) = install_root.connectings_ini_path() {
        if let Ok(bytes) = fs::read(path) {
            let text = String::from_utf8_lossy(&bytes);
            for entry in parse_connectings_ini(&text, default_port) {
                if seen_addrs.insert(entry.addr) {
                    realms.push(entry);
                }
            }
        }
    }
    if realms.is_empty() {
        realms.push(RealmEntry {
            id: "local".to_string(),
            name: "LOCAL REALM".to_string(),
            addr: SocketAddr::from(([127, 0, 0, 1], default_port)),
        });
    }
    realms
}
