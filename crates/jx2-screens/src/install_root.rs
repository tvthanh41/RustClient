use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use jx2_app::config::AppConfig;
use jx2_vfs::{
    resolve_case_insensitive_child, resolve_case_insensitive_rel_path, resolve_or_default_child,
    resolve_package_ini,
};

use crate::bishop_session::{RealmCatalog, RealmEntry, RealmRegion, TopServerEntry};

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

    /// Resolves `UserData/uiCommon.ini` case-insensitively (or defaults to `UserData/uiCommon.ini`).
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.2.
    pub fn ui_common_ini_path(&self) -> PathBuf {
        resolve_or_default_child(&self.user_data_dir(), "uiCommon.ini")
    }

    /// Resolves `UserData/<role_dir>/UiConfig.ini` case-insensitively (public API for FEAT-03).
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §4.3.
    pub fn role_ui_config_path(&self, role_dir: &str) -> PathBuf {
        let role_path = resolve_or_default_child(&self.user_data_dir(), role_dir);
        resolve_or_default_child(&role_path, "UiConfig.ini")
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

fn decode_connectings_bytes(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.strip_prefix('\u{feff}').unwrap_or(text).to_string(),
        Err(_) => jx2_text::tcvn3_to_utf8(bytes).into_owned(),
    }
}

fn parse_socket_addr(raw_addr: &str, default_port: u16) -> Option<SocketAddr> {
    if let Ok(sock) = raw_addr.parse::<SocketAddr>() {
        Some(sock)
    } else if let Ok(ip) = raw_addr.parse::<IpAddr>() {
        Some(SocketAddr::new(ip, default_port))
    } else {
        None
    }
}

/// Parses `settings/connectings.ini` raw bytes into a [`RealmCatalog`].
///
/// Decodes valid UTF-8 directly and falls back to `jx2_text::tcvn3_to_utf8` for TCVN3 bytes
/// (never `String::from_utf8_lossy`). Explicitly ignores `[TopRegion_*]` and drops dangling
/// `[TopServers]` references. See `docs/evidence/login-server-select-and-connect-info.md` §3 & Addendum §5.
pub fn parse_connectings_catalog(bytes: &[u8], default_port: u16) -> RealmCatalog {
    enum Section {
        Ignored,
        List,
        Region(usize),
        TopServers,
    }

    #[derive(Default)]
    struct RawServerEntry {
        title: Option<String>,
        address: Option<String>,
    }

    #[derive(Default)]
    struct RawTopServer {
        title: Option<String>,
        target: Option<(usize, usize)>,
    }

    let content = decode_connectings_bytes(bytes);
    let mut section = Section::Ignored;
    let mut region_names: BTreeMap<usize, String> = BTreeMap::new();
    let mut region_entries: BTreeMap<usize, BTreeMap<usize, RawServerEntry>> = BTreeMap::new();
    let mut top_entries: BTreeMap<usize, RawTopServer> = BTreeMap::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let name = trimmed[1..trimmed.len() - 1].trim();
            section = if name.eq_ignore_ascii_case("list") {
                Section::List
            } else if name.eq_ignore_ascii_case("topservers") {
                Section::TopServers
            } else if name
                .get(..7)
                .is_some_and(|p| p.eq_ignore_ascii_case("region_"))
            {
                name[7..]
                    .parse::<usize>()
                    .map(Section::Region)
                    .unwrap_or(Section::Ignored)
            } else {
                Section::Ignored
            };
            continue;
        }
        let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();

        match section {
            Section::Ignored => {}
            Section::List => {
                if key
                    .get(..7)
                    .is_some_and(|p| p.eq_ignore_ascii_case("region_"))
                {
                    if let Ok(region_idx) = key[7..].parse::<usize>() {
                        let cleaned = strip_color_tags(val);
                        if !cleaned.is_empty() {
                            region_names.insert(region_idx, cleaned);
                        }
                    }
                }
            }
            Section::Region(region_idx) => {
                let Some((idx_str, field)) = key.split_once('_') else {
                    continue;
                };
                let Ok(item_idx) = idx_str.parse::<usize>() else {
                    continue;
                };
                let slot = region_entries
                    .entry(region_idx)
                    .or_default()
                    .entry(item_idx)
                    .or_default();
                if field.eq_ignore_ascii_case("title") {
                    slot.title = Some(val.to_string());
                } else if field.eq_ignore_ascii_case("address") {
                    slot.address = Some(val.to_string());
                }
            }
            Section::TopServers => {
                let Some((idx_str, field)) = key.split_once('_') else {
                    continue;
                };
                let Ok(top_idx) = idx_str.parse::<usize>() else {
                    continue;
                };
                let slot = top_entries.entry(top_idx).or_default();
                if field.eq_ignore_ascii_case("title") {
                    slot.title = Some(val.to_string());
                } else if field.eq_ignore_ascii_case("server") {
                    if let Some((r_str, s_str)) = val.split_once(',') {
                        if let (Ok(r_idx), Ok(s_idx)) =
                            (r_str.trim().parse::<usize>(), s_str.trim().parse::<usize>())
                        {
                            slot.target = Some((r_idx, s_idx));
                        }
                    }
                }
            }
        }
    }

    let total_regions = region_entries.len();
    let mut regions = Vec::new();
    let mut ini_region_to_pos: BTreeMap<usize, (usize, BTreeMap<usize, usize>)> = BTreeMap::new();

    for (region_idx, items) in region_entries {
        let mut servers = Vec::new();
        let mut ini_item_to_pos = BTreeMap::new();

        for (item_idx, raw) in items {
            let Some(raw_addr) = raw
                .address
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let Some(addr) = parse_socket_addr(&raw_addr, default_port) else {
                continue;
            };
            let cleaned = raw
                .title
                .as_deref()
                .map(strip_color_tags)
                .unwrap_or_default();
            let name = if cleaned.is_empty() {
                raw_addr
            } else {
                cleaned
            };
            let server_pos = servers.len();
            ini_item_to_pos.insert(item_idx, server_pos);
            servers.push(RealmEntry {
                id: format!("region_{region_idx}_{item_idx}"),
                name,
                addr,
            });
        }

        if servers.is_empty() {
            continue;
        }
        let region_name = region_names.get(&region_idx).cloned().unwrap_or_else(|| {
            if region_names.is_empty() && total_regions == 1 {
                RealmCatalog::DEFAULT_REGION_NAME.to_string()
            } else {
                format!("Region {region_idx}")
            }
        });
        let region_pos = regions.len();
        ini_region_to_pos.insert(region_idx, (region_pos, ini_item_to_pos));
        regions.push(RealmRegion {
            index: region_idx,
            name: region_name,
            servers,
        });
    }

    let mut top_servers = Vec::new();
    for raw in top_entries.into_values() {
        let Some((ini_region_idx, ini_server_idx)) = raw.target else {
            continue;
        };
        let Some((region_pos, item_map)) = ini_region_to_pos.get(&ini_region_idx) else {
            continue;
        };
        let Some(&server_pos) = item_map.get(&ini_server_idx) else {
            continue;
        };
        let mut entry = regions[*region_pos].servers[server_pos].clone();
        if let Some(cleaned) = raw
            .title
            .as_deref()
            .map(strip_color_tags)
            .filter(|s| !s.is_empty())
        {
            entry.name = cleaned;
        }
        top_servers.push(TopServerEntry {
            region_index: *region_pos,
            server_index: server_pos,
            entry,
        });
    }

    RealmCatalog {
        regions,
        top_servers,
    }
}

/// Loads `settings/connectings.ini` raw bytes into a [`RealmCatalog`], applying `BISHOP_ADDR`
/// override and localhost fallback identically to [`load_login_realms`].
pub fn load_login_catalog(
    install_root: &InstallRoot,
    config: &AppConfig,
    env_bishop_addr: Option<&str>,
) -> RealmCatalog {
    let default_port = game_serv_port(config);
    let mut catalog = install_root
        .connectings_ini_path()
        .and_then(|path| fs::read(path).ok())
        .map(|bytes| parse_connectings_catalog(&bytes, default_port))
        .unwrap_or_default();

    let env_entry = env_bishop_addr
        .and_then(|s| s.trim().parse::<SocketAddr>().ok())
        .map(|addr| RealmEntry {
            id: "env".to_string(),
            name: "LOCAL REALM".to_string(),
            addr,
        });

    let mut seen_addrs = HashSet::new();
    if let Some(ref entry) = env_entry {
        seen_addrs.insert(entry.addr);
    }

    for region in &mut catalog.regions {
        region.servers.retain(|s| seen_addrs.insert(s.addr));
    }
    catalog.regions.retain(|region| !region.servers.is_empty());

    if let Some(entry) = env_entry {
        if let Some(first) = catalog.regions.first_mut() {
            first.servers.insert(0, entry);
        } else {
            catalog.regions.push(RealmRegion {
                index: 0,
                name: RealmCatalog::DEFAULT_REGION_NAME.to_string(),
                servers: vec![entry],
            });
        }
    }

    if !catalog.top_servers.is_empty() {
        let mut resolved_tops = Vec::with_capacity(catalog.top_servers.len());
        for top in catalog.top_servers {
            let located = catalog
                .regions
                .iter()
                .enumerate()
                .find_map(|(r_pos, region)| {
                    region
                        .servers
                        .iter()
                        .position(|s| s.id == top.entry.id)
                        .map(|s_pos| (r_pos, s_pos))
                })
                .or_else(|| {
                    catalog
                        .regions
                        .iter()
                        .enumerate()
                        .find_map(|(r_pos, region)| {
                            region
                                .servers
                                .iter()
                                .position(|s| s.addr == top.entry.addr)
                                .map(|s_pos| (r_pos, s_pos))
                        })
                });
            if let Some((region_index, server_index)) = located {
                resolved_tops.push(TopServerEntry {
                    region_index,
                    server_index,
                    entry: top.entry,
                });
            }
        }
        catalog.top_servers = resolved_tops;
    }

    if catalog.regions.is_empty() {
        return RealmCatalog::from_flat(vec![RealmEntry {
            id: "local".to_string(),
            name: "LOCAL REALM".to_string(),
            addr: SocketAddr::from(([127, 0, 0, 1], default_port)),
        }]);
    }

    catalog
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
