//! Map search, NPC search, and map traffic overlay config loaders
//! (`\settings\map_search.ini`, `\settings\npc_search.ini`, `\settings\map_traffic.ini`).

use std::collections::BTreeMap;

use jx2_data::{tcvn3_to_utf8, DataError, IniDocument};
use jx2_vfs::{Vfs, VfsError};

pub const MAP_SEARCH_PATH: &str = r"\settings\map_search.ini";
pub const NPC_SEARCH_PATH: &str = r"\settings\npc_search.ini";
pub const MAP_TRAFFIC_PATH: &str = r"\settings\map_traffic.ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSearchEntry {
    pub map_id: u16,
    pub name: String,
    pub pinyin: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcSearchEntry {
    pub map_id: u16,
    pub name: String,
    pub pinyin: String,
    pub cell: (i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapTrafficKind {
    Portal {
        target_point: (i32, i32),
        target_map_id: u16,
    },
    Label {
        content: String,
    },
    /// `_Type = 2` `.spr` marker on minimap/world map (`0x00681dcc`, `0x00710aec`).
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    Sprite {
        path: String,
    },
    Other {
        kind: i32,
        target_point: Option<(i32, i32)>,
        target_map_id: Option<u16>,
        content: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTrafficEntry {
    pub map_id: u16,
    pub index: u32,
    pub point: (i32, i32),
    pub kind: MapTrafficKind,
}

#[derive(Debug, Clone, Default)]
pub struct WorldSearchCatalog {
    maps: Vec<MapSearchEntry>,
    npcs_by_map: BTreeMap<u16, Vec<NpcSearchEntry>>,
    traffic_by_map: BTreeMap<u16, Vec<MapTrafficEntry>>,
}

impl WorldSearchCatalog {
    /// Loads optional `map_search.ini`, `npc_search.ini`, and `map_traffic.ini` from the VFS.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, DataError> {
        let mut catalog = Self::default();
        if let Some(bytes) = read_optional_vfs_bytes(vfs, MAP_SEARCH_PATH)? {
            catalog.parse_map_search_bytes(&bytes);
        }
        if let Some(bytes) = read_optional_vfs_bytes(vfs, NPC_SEARCH_PATH)? {
            catalog.parse_npc_search_bytes(&bytes);
        }
        if let Some(bytes) = read_optional_vfs_bytes(vfs, MAP_TRAFFIC_PATH)? {
            catalog.parse_map_traffic_bytes(&bytes);
        }
        Ok(catalog)
    }

    pub fn parse_map_search_bytes(&mut self, bytes: &[u8]) {
        #[derive(Default)]
        struct PartialMap {
            id: Option<u16>,
            name: String,
            pinyin: String,
        }

        let Ok(doc) = parse_tcvn3_ini(bytes) else {
            return;
        };
        self.maps.clear();
        for (_sec, kvs) in doc.sections() {
            let mut grouped: BTreeMap<u32, PartialMap> = BTreeMap::new();
            for (key, val) in kvs {
                let Some((idx, suffix)) = split_numeric_prefix(key) else {
                    continue;
                };
                let entry = grouped.entry(idx).or_default();
                if suffix.eq_ignore_ascii_case("id") {
                    entry.id = val.trim().parse::<u16>().ok().filter(|&id| id > 0);
                } else if suffix.eq_ignore_ascii_case("cn") {
                    entry.name = val.trim().to_string();
                } else if suffix.eq_ignore_ascii_case("py") {
                    entry.pinyin = val.trim().to_string();
                }
            }
            for (_, item) in grouped {
                let Some(map_id) = item.id else {
                    continue;
                };
                if item.name.is_empty() && item.pinyin.is_empty() {
                    continue;
                }
                self.maps.push(MapSearchEntry {
                    map_id,
                    name: item.name,
                    pinyin: item.pinyin,
                });
            }
        }
    }

    pub fn parse_npc_search_bytes(&mut self, bytes: &[u8]) {
        #[derive(Default)]
        struct PartialNpc {
            name: String,
            pinyin: String,
            cell: Option<(i32, i32)>,
        }

        let Ok(doc) = parse_tcvn3_ini(bytes) else {
            return;
        };
        self.npcs_by_map.clear();
        for (sec_name, kvs) in doc.sections() {
            let Ok(map_id) = sec_name.trim().parse::<u16>() else {
                continue;
            };
            if map_id == 0 {
                continue;
            }
            let mut grouped: BTreeMap<u32, PartialNpc> = BTreeMap::new();
            for (key, val) in kvs {
                let Some((idx, suffix)) = split_numeric_prefix(key) else {
                    continue;
                };
                let entry = grouped.entry(idx).or_default();
                if suffix.eq_ignore_ascii_case("cn") {
                    entry.name = val.trim().to_string();
                } else if suffix.eq_ignore_ascii_case("py") {
                    entry.pinyin = val.trim().to_string();
                } else if suffix.eq_ignore_ascii_case("pos") {
                    entry.cell = parse_coord_pair(val);
                }
            }
            let bucket = self.npcs_by_map.entry(map_id).or_default();
            for (_, item) in grouped {
                let Some(cell) = item.cell else {
                    continue;
                };
                if item.name.is_empty() && item.pinyin.is_empty() {
                    continue;
                }
                bucket.push(NpcSearchEntry {
                    map_id,
                    name: item.name,
                    pinyin: item.pinyin,
                    cell,
                });
            }
        }
    }

    pub fn parse_map_traffic_bytes(&mut self, bytes: &[u8]) {
        #[derive(Default)]
        struct PartialTraffic {
            kind: Option<i32>,
            point: Option<(i32, i32)>,
            target_point: Option<(i32, i32)>,
            target_map_id: Option<u16>,
            content: String,
        }

        let Ok(doc) = parse_tcvn3_ini(bytes) else {
            return;
        };
        self.traffic_by_map.clear();
        for (sec_name, kvs) in doc.sections() {
            let Ok(map_id) = sec_name.trim().parse::<u16>() else {
                continue;
            };
            if map_id == 0 {
                continue;
            }
            let mut grouped: BTreeMap<u32, PartialTraffic> = BTreeMap::new();
            for (key, val) in kvs {
                let Some((prefix, suffix)) = key.split_once('_') else {
                    continue;
                };
                let Ok(idx) = prefix.trim().parse::<u32>() else {
                    continue;
                };
                let entry = grouped.entry(idx).or_default();
                let suffix = suffix.trim();
                if suffix.eq_ignore_ascii_case("Type") {
                    entry.kind = val.trim().parse::<i32>().ok();
                } else if suffix.eq_ignore_ascii_case("Point") {
                    entry.point = parse_coord_pair(val);
                } else if suffix.eq_ignore_ascii_case("TargetPoint") {
                    entry.target_point = parse_coord_pair(val);
                } else if suffix.eq_ignore_ascii_case("Index") {
                    entry.target_map_id = val.trim().parse::<u16>().ok().filter(|&id| id > 0);
                } else if suffix.eq_ignore_ascii_case("Content") {
                    entry.content = val.trim().to_string();
                }
            }
            let bucket = self.traffic_by_map.entry(map_id).or_default();
            for (index, item) in grouped {
                let Some(point) = item.point else {
                    continue;
                };
                let kind_id = item.kind.unwrap_or(0);
                let kind = match kind_id {
                    0 => match (item.target_point, item.target_map_id) {
                        (Some(target_point), Some(target_map_id)) => MapTrafficKind::Portal {
                            target_point,
                            target_map_id,
                        },
                        _ => MapTrafficKind::Other {
                            kind: kind_id,
                            target_point: item.target_point,
                            target_map_id: item.target_map_id,
                            content: item.content,
                        },
                    },
                    1 => MapTrafficKind::Label {
                        content: item.content,
                    },
                    2 => MapTrafficKind::Sprite { path: item.content },
                    _ => MapTrafficKind::Other {
                        kind: kind_id,
                        target_point: item.target_point,
                        target_map_id: item.target_map_id,
                        content: item.content,
                    },
                };
                bucket.push(MapTrafficEntry {
                    map_id,
                    index,
                    point,
                    kind,
                });
            }
        }
    }

    #[must_use]
    pub fn map_count(&self) -> usize {
        self.maps.len()
    }

    #[must_use]
    pub fn npc_count(&self) -> usize {
        self.npcs_by_map.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn traffic_count(&self) -> usize {
        self.traffic_by_map.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn map_by_id(&self, map_id: u16) -> Option<&MapSearchEntry> {
        self.maps.iter().find(|entry| entry.map_id == map_id)
    }

    #[must_use]
    pub fn search_maps(&self, query: &str) -> Vec<&MapSearchEntry> {
        let needle = query.trim().to_lowercase();
        self.maps
            .iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry.name.to_lowercase().contains(&needle)
                    || entry.pinyin.to_lowercase().contains(&needle)
            })
            .collect()
    }

    #[must_use]
    pub fn search_npcs(&self, map_id: Option<u16>, query: &str) -> Vec<&NpcSearchEntry> {
        let needle = query.trim().to_lowercase();
        let matches = |entry: &&NpcSearchEntry| {
            needle.is_empty()
                || entry.name.to_lowercase().contains(&needle)
                || entry.pinyin.to_lowercase().contains(&needle)
        };
        if let Some(id) = map_id {
            self.npcs_by_map
                .get(&id)
                .map(|entries| entries.iter().filter(matches).collect())
                .unwrap_or_default()
        } else {
            self.npcs_by_map
                .values()
                .flat_map(|entries| entries.iter())
                .filter(matches)
                .collect()
        }
    }

    #[must_use]
    pub fn traffic_for_map(&self, map_id: u16) -> &[MapTrafficEntry] {
        self.traffic_by_map
            .get(&map_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

fn read_optional_vfs_bytes(vfs: &Vfs, path: &str) -> Result<Option<Vec<u8>>, DataError> {
    match vfs.read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(VfsError::FileNotFound(_)) => {
            let slash_path = path.trim_start_matches(['/', '\\']).replace('\\', "/");
            if slash_path != path {
                match vfs.read(&slash_path) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(VfsError::FileNotFound(_)) => Ok(None),
                    Err(VfsError::Io(err)) => Err(DataError::Io(err)),
                    Err(err) => Err(DataError::FileNotFound(format!("{path}: {err}"))),
                }
            } else {
                Ok(None)
            }
        }
        Err(VfsError::Io(err)) => Err(DataError::Io(err)),
        Err(err) => Err(DataError::FileNotFound(format!("{path}: {err}"))),
    }
}

fn parse_tcvn3_ini(bytes: &[u8]) -> Result<IniDocument, DataError> {
    let text = match std::str::from_utf8(bytes) {
        Ok(utf8) => utf8.to_string(),
        Err(_) => tcvn3_to_utf8(bytes),
    };
    IniDocument::parse(&text)
}

fn split_numeric_prefix(key: &str) -> Option<(u32, &str)> {
    let trimmed = key.trim();
    let digit_end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if digit_end == 0 {
        return None;
    }
    let idx = trimmed[..digit_end].parse::<u32>().ok()?;
    let suffix = trimmed[digit_end..].trim();
    (!suffix.is_empty()).then_some((idx, suffix))
}

fn parse_coord_pair(raw: &str) -> Option<(i32, i32)> {
    let mut parts = raw
        .trim()
        .split([',', ';'])
        .filter(|s| !s.trim().is_empty());
    let x = parts.next()?.trim().parse::<i32>().ok()?;
    let y = parts.next()?.trim().parse::<i32>().ok()?;
    Some((x, y))
}
