use std::collections::{HashMap, HashSet};

use jx2_vfs::{FindFileMode, VirtualFileSystem};

use crate::data::skill_level::{resolve_level_from_script, SkillLevelData};
use crate::error::CombatError;

const MAX_DEFAULT_ATTRIBS: usize = 20;

/// Per-route F5 skill-branch layout hashes (`0x008fdbe8`, S3 `0x006d4d0e..0x006d5cbb`).
pub const SKILL_BRANCH_HASHES: [u32; 33] = [
    0xdb79_3830,
    0xdb79_3830,
    0xfe3e_39f6,
    0x30f2_4cc2,
    0x4374_2c90,
    0xdb79_3830,
    0xecbe_8125,
    0xdb79_3830,
    0x8dd9_d5b7,
    0x2d4c_9c27,
    0xdb79_3830,
    0xf2ac_33c8,
    0xa0ac_6f7d,
    0xdb79_3830,
    0x0a53_5919,
    0xa23c_e166,
    0xdb79_3830,
    0x72ae_08b6,
    0xfac5_f5d4,
    0xdb79_3830,
    0x30e0_9afd,
    0x948c_7f5e,
    0xdb79_3830,
    0xa8d7_0a7e,
    0xdb79_3830,
    0x1037_d3e0,
    0x1039_95d0,
    0x0447_2208,
    0xdb79_3830,
    0xbceb_6c6e,
    0x0516_33b4,
    0x46ee_a6d8,
    0xe5b7_2c74,
];
/// Common movement skill layout hash (`SkillBox_Jump.SkillId`, S3 `0x006d4eb8..0x006d50f0`).
pub const COMMON_MOVEMENT_SKILL_HASH: u32 = 0xedd1_0ced;
/// Raw GBK prefix `\uimage\技能图标\` concatenated ahead of `skill_res.txt` col 37 (`0x004669b9..0x004669d2`).
const SKILL_ICON_PREFIX_GBK: &[u8] = b"\x5cuimage\x5c\xbc\xbc\xc4\xdc\xcd\xbc\xb1\xea\x5c";
const SKILL_RES_WIN: &str = "\\settings\\skill\\skill_res.txt";
const SKILL_RES_UNIX: &str = "settings/skill/skill_res.txt";

/// Canonical `skills.txt` definition row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillDef {
    pub id: u16,
    pub skill_type: i32,
    pub max_level: i32,
    pub max_expand_level: i32,
}

/// Extended combat columns parsed from `\settings\skill\skills.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillCombatRow {
    pub use_range: i32,
    pub burst_time: i32,
    pub missile_id: u16,
    pub missile_wait_time: i32,
    pub missile_num: i32,
    pub missiles_form: i32,
    pub lvl_set_script_raw: Vec<u8>,
    pub default_attribs: Vec<(String, i32)>,
}

/// Active skill table parsed from `\settings\skill\skills.txt`.
#[derive(Debug, Clone, Default)]
pub struct SkillTable {
    skills: HashMap<u16, SkillDef>,
    combat_rows: HashMap<u16, SkillCombatRow>,
    display_names: HashMap<u16, String>,
    learning_details: HashMap<u16, String>,
    icon_paths: HashMap<u16, Vec<u8>>,
    branch_skills: HashMap<u32, Vec<u16>>,
    common_movement_skill: Option<u16>,
}

struct HeaderColumns {
    id: usize,
    name: Option<usize>,
    skill_type: Option<usize>,
    max_level: Option<usize>,
    max_expand_level: Option<usize>,
    use_range: Option<usize>,
    burst_time: Option<usize>,
    missile_id: Option<usize>,
    missile_wait_time: Option<usize>,
    missile_num: Option<usize>,
    missiles_form: Option<usize>,
    lvl_set_script: Option<usize>,
    default_attribs: [Option<usize>; MAX_DEFAULT_ATTRIBS],
    default_values: [Option<usize>; MAX_DEFAULT_ATTRIBS],
}

impl HeaderColumns {
    fn from_header_line(header_line: &[u8]) -> Option<Self> {
        let mut col_id = None;
        let mut name_col = None;
        let mut skill_type = None;
        let mut max_level = None;
        let mut max_expand_level = None;
        let mut use_range = None;
        let mut burst_time = None;
        let mut missile_id = None;
        let mut missile_wait_time = None;
        let mut missile_num = None;
        let mut missiles_form = None;
        let mut lvl_set_script = None;
        let mut default_attribs = [None; MAX_DEFAULT_ATTRIBS];
        let mut default_values = [None; MAX_DEFAULT_ATTRIBS];

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let name = String::from_utf8_lossy(cell);
            let trimmed = name.trim();
            match trimmed {
                "ID" => col_id = Some(idx),
                "Name" => name_col = Some(idx),
                "Type" => skill_type = Some(idx),
                "MaxLevel" => max_level = Some(idx),
                "MaxExpandLevel" => max_expand_level = Some(idx),
                "UseRange" => use_range = Some(idx),
                "BurstTime" => burst_time = Some(idx),
                "MissleID" => missile_id = Some(idx),
                "MissleWaitTime" => missile_wait_time = Some(idx),
                "MissleNum" => missile_num = Some(idx),
                "MisslesForm" => missiles_form = Some(idx),
                "LvlSetScript" => lvl_set_script = Some(idx),
                _ => {
                    if let Some(rest) = trimmed.strip_prefix("DefaultAttrib") {
                        if let Ok(n) = rest.parse::<usize>() {
                            if (1..=MAX_DEFAULT_ATTRIBS).contains(&n) {
                                default_attribs[n - 1] = Some(idx);
                            }
                        }
                    } else if let Some(rest) = trimmed.strip_prefix("DefaultValue") {
                        if let Ok(n) = rest.parse::<usize>() {
                            if (1..=MAX_DEFAULT_ATTRIBS).contains(&n) {
                                default_values[n - 1] = Some(idx);
                            }
                        }
                    }
                }
            }
        }

        Some(Self {
            id: col_id?,
            name: name_col,
            skill_type,
            max_level,
            max_expand_level,
            use_range,
            burst_time,
            missile_id,
            missile_wait_time,
            missile_num,
            missiles_form,
            lvl_set_script,
            default_attribs,
            default_values,
        })
    }
}

impl SkillTable {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            skills: HashMap::new(),
            combat_rows: HashMap::new(),
            display_names: HashMap::new(),
            learning_details: HashMap::new(),
            icon_paths: HashMap::new(),
            branch_skills: HashMap::new(),
            common_movement_skill: None,
        }
    }

    /// Initializes the world skill catalog from the selected profile. Legacy anchor: 0x0046c051.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let bytes = super::load_tab_bytes_with_fallback(
            vfs,
            "\\settings\\skill\\skills.txt",
            "settings/skill/skills.txt",
        )?;
        let mut table = Self::parse_raw_bytes(&bytes);
        if let Ok(detail_bytes) = vfs.read_file_by_hash(0x8371_fe2b) {
            table.learning_details = parse_learning_details(&detail_bytes);
        }
        match super::load_tab_bytes_with_fallback(vfs, SKILL_RES_WIN, SKILL_RES_UNIX) {
            Ok(res_bytes) => {
                table.icon_paths = parse_skill_res_icons(&res_bytes);
            }
            Err(CombatError::Data(jx2_data::DataError::FileNotFound(_))) => {}
            Err(err) => return Err(err),
        }
        let mut loaded_hashes = HashSet::new();
        for &hash in &SKILL_BRANCH_HASHES {
            if !loaded_hashes.insert(hash) {
                continue;
            }
            let Ok(branch_bytes) = vfs.read_file_by_hash(hash) else {
                continue;
            };
            let Ok(doc) = jx2_data::IniDocument::parse(&String::from_utf8_lossy(&branch_bytes))
            else {
                continue;
            };
            let Some(skill_num) = doc
                .get_u32("Main", "SkillNum")
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| n <= doc.sections().len())
            else {
                continue;
            };
            let mut ids = Vec::with_capacity(skill_num);
            for idx in 0..skill_num {
                let Some(skill_id) = doc
                    .get_u32(&format!("SkillBox_{idx}"), "SkillId")
                    .and_then(|id| u16::try_from(id).ok())
                    .filter(|&id| id > 0)
                else {
                    continue;
                };
                if !ids.contains(&skill_id) {
                    ids.push(skill_id);
                }
            }
            table.branch_skills.insert(hash, ids);
        }
        if let Ok(move_bytes) = vfs.read_file_by_hash(COMMON_MOVEMENT_SKILL_HASH) {
            if let Ok(doc) = jx2_data::IniDocument::parse(&String::from_utf8_lossy(&move_bytes)) {
                table.common_movement_skill = doc
                    .get_u32("SkillBox_Jump", "SkillId")
                    .and_then(|id| u16::try_from(id).ok())
                    .filter(|&id| id > 0);
            }
        }
        Ok(table)
    }

    /// Loads verified combat skill definition rows using the selected VFS profile. Legacy anchor: 0x0046c010.
    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Self::empty();
        };

        let Some(cols) = HeaderColumns::from_header_line(header_line) else {
            return Self::empty();
        };

        let mut skills = HashMap::new();
        let mut combat_rows = HashMap::new();
        let mut display_names = HashMap::new();

        for raw in lines {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let id = parse_cell_i32(&cells, cols.id, -1);
            if id <= 0 || id >= 0x10000 {
                continue;
            }
            let id_u16 = id as u16;
            if let Some(name_idx) = cols.name {
                if let Some(raw_name) = cells.get(name_idx).copied() {
                    let trimmed_name = trim_ascii_whitespace(raw_name);
                    if !trimmed_name.is_empty() {
                        let decoded = jx2_data::encoding::decode_text(trimmed_name);
                        let clean_name = decoded.trim();
                        if !clean_name.is_empty() {
                            display_names.insert(id_u16, clean_name.to_owned());
                        }
                    }
                }
            }
            let skill_type = cols
                .skill_type
                .map_or(-2, |idx| parse_cell_i32(&cells, idx, -2));
            let type_mod = skill_type % 100;
            if type_mod <= -2 || type_mod >= 51 {
                continue;
            }

            let max_level = cols
                .max_level
                .map_or(20, |idx| parse_cell_i32(&cells, idx, 20));
            let max_expand_level = cols
                .max_expand_level
                .map_or(max_level, |idx| parse_cell_i32(&cells, idx, max_level));

            let missile_id_raw = cols
                .missile_id
                .map_or(0, |idx| parse_cell_i32(&cells, idx, 0));
            let missile_id = u16::try_from(missile_id_raw).unwrap_or(0);

            let lvl_set_script_raw = cols
                .lvl_set_script
                .and_then(|idx| cells.get(idx).copied())
                .map(|raw_cell| trim_ascii_whitespace(raw_cell).to_vec())
                .unwrap_or_default();

            let mut default_attribs = Vec::new();
            for i in 0..MAX_DEFAULT_ATTRIBS {
                let Some(attr_idx) = cols.default_attribs[i] else {
                    continue;
                };
                let Some(raw_attr) = cells.get(attr_idx).copied() else {
                    continue;
                };
                let trimmed_attr = trim_ascii_whitespace(raw_attr);
                if trimmed_attr.is_empty() {
                    continue;
                }
                let attr_name = String::from_utf8_lossy(trimmed_attr).into_owned();
                let value =
                    cols.default_values[i].map_or(0, |val_idx| parse_cell_i32(&cells, val_idx, 0));
                default_attribs.push((attr_name, value));
            }

            skills.insert(
                id_u16,
                SkillDef {
                    id: id_u16,
                    skill_type,
                    max_level,
                    max_expand_level,
                },
            );
            combat_rows.insert(
                id_u16,
                SkillCombatRow {
                    use_range: cols
                        .use_range
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    burst_time: cols
                        .burst_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missile_id,
                    missile_wait_time: cols
                        .missile_wait_time
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missile_num: cols
                        .missile_num
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    missiles_form: cols
                        .missiles_form
                        .map_or(0, |idx| parse_cell_i32(&cells, idx, 0)),
                    lvl_set_script_raw,
                    default_attribs,
                },
            );
        }

        Self {
            skills,
            combat_rows,
            display_names,
            learning_details: HashMap::new(),
            icon_paths: HashMap::new(),
            branch_skills: HashMap::new(),
            common_movement_skill: None,
        }
    }

    /// Parses `\settings\skill\skills.txt` with acceptance bounds:
    /// `0 < ID < 0x10000` and `-2 < (Type % 100) < 51`.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        Self::parse_raw_bytes(bytes)
    }

    pub fn insert(&mut self, skill: SkillDef) {
        self.skills.insert(skill.id, skill);
    }

    #[must_use]
    pub fn get(&self, id: u16) -> Option<&SkillDef> {
        self.skills.get(&id)
    }

    #[must_use]
    pub fn combat_row(&self, id: u16) -> Option<&SkillCombatRow> {
        self.combat_rows.get(&id)
    }

    /// Returns the localized `skills.txt` display name for `skill_id` (`0x0046c3a4..0x0046c420`).
    #[must_use]
    pub fn display_name(&self, skill_id: u16) -> Option<&str> {
        self.display_names.get(&skill_id).map(String::as_str)
    }

    /// Returns the formatted `0x8371_fe2b` learning description for `skill_id` (`0x004627be`, `0x006d7180`).
    #[must_use]
    pub fn learning_details(&self, skill_id: u16) -> Option<&str> {
        self.learning_details.get(&skill_id).map(String::as_str)
    }

    /// Returns the raw GBK `.spr` path (`\uimage\技能图标\` + `skill_res.txt` col 37) for `skill_id`.
    #[must_use]
    pub fn icon_path_bytes(&self, skill_id: u16) -> Option<&[u8]> {
        self.icon_paths.get(&skill_id).map(Vec::as_slice)
    }

    /// Returns the F5 layout hash for `route`, defaulting to the no-route layout (`0xdb793830`).
    #[must_use]
    pub fn branch_layout_hash(route: u8) -> u32 {
        SKILL_BRANCH_HASHES
            .get(usize::from(route))
            .copied()
            .unwrap_or(SKILL_BRANCH_HASHES[0])
    }

    /// Returns the ordered skill IDs for `route` (`0..=32`) from the loaded S3 branch layout (`0x008fdbe8`).
    #[must_use]
    pub fn branch_skill_ids(&self, route: u8) -> Option<&[u16]> {
        let &hash = SKILL_BRANCH_HASHES.get(usize::from(route))?;
        self.branch_skills.get(&hash).map(Vec::as_slice)
    }

    /// Returns the common movement skill ID (`SkillBox_Jump.SkillId` in `0xedd1_0ced`).
    #[must_use]
    pub fn common_movement_skill_id(&self) -> Option<u16> {
        self.common_movement_skill
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Checks whether `skill_id` and `skill_level` are valid (`1 <= skill_level <= MaxExpandLevel`).
    #[must_use]
    pub fn is_valid_skill_level(&self, skill_id: u16, skill_level: u8) -> bool {
        if skill_id == 0 || skill_level == 0 {
            return false;
        }
        self.skills
            .get(&skill_id)
            .is_some_and(|def| i32::from(skill_level) <= def.max_expand_level)
    }

    /// Resolves the verified static defaults and level callback values for a skill. Legacy anchor: 0x0059b140.
    pub fn resolve_level(
        &self,
        vfs: &VirtualFileSystem,
        skill_id: u16,
        level: u8,
    ) -> Result<SkillLevelData, CombatError> {
        let Some(def) = self.skills.get(&skill_id) else {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        };
        let Some(row) = self.combat_rows.get(&skill_id) else {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        };
        if level == 0 || i32::from(level) > def.max_expand_level {
            return Err(CombatError::InvalidSkillLevel { skill_id, level });
        }

        if row.lvl_set_script_raw.is_empty() {
            return resolve_level_from_script(skill_id, level, def, row, None);
        }

        let script_bytes = read_script_bytes(vfs, &row.lvl_set_script_raw).map_err(|_| {
            CombatError::UnsupportedSkillScript {
                skill_id,
                reason: "missing LvlSetScript".into(),
            }
        })?;
        resolve_level_from_script(skill_id, level, def, row, Some(&script_bytes))
    }
}

/// Reads a skill script from `vfs` using raw GBK path bytes for PAK hash lookup and decoded path for disk lookup.
pub fn read_script_bytes(vfs: &VirtualFileSystem, raw_path: &[u8]) -> Result<Vec<u8>, CombatError> {
    let hash = jx2_vfs::hash_bytes(raw_path);
    let decoded = match std::str::from_utf8(raw_path) {
        Ok(s) => std::borrow::Cow::Borrowed(s),
        Err(_) => std::borrow::Cow::Owned(jx2_data::decode_text_with(
            raw_path,
            jx2_data::TextEncoding::Gbk,
        )),
    };

    let result = match vfs.find_mode() {
        FindFileMode::DiskFirst => vfs
            .read_file(&decoded)
            .or_else(|_| vfs.read_file_by_hash(hash)),
        FindFileMode::PakFirst => vfs
            .read_file_by_hash(hash)
            .or_else(|_| vfs.read_file(&decoded)),
    };

    result.map_err(CombatError::Vfs)
}

fn parse_skill_res_icons(bytes: &[u8]) -> HashMap<u16, Vec<u8>> {
    let mut lines = bytes.split(|&b| b == b'\n');
    let Some(header_line) = lines.find_map(|raw| {
        let trimmed = trim_cr(raw);
        (!trimmed.is_empty()).then_some(trimmed)
    }) else {
        return HashMap::new();
    };

    let mut id_col = None;
    let mut icon_col = None;
    for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
        match String::from_utf8_lossy(cell).trim() {
            "ID" => id_col = Some(idx),
            "Icon" => icon_col = Some(idx),
            _ => {}
        }
    }
    let id_col = id_col.unwrap_or(0);
    let Some(icon_col) = icon_col else {
        return HashMap::new();
    };

    let mut icons = HashMap::new();
    for raw in lines {
        let line = trim_cr(raw);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let id = parse_cell_i32(&cells, id_col, -1);
        if id <= 0 || id >= 0x10000 {
            continue;
        }
        let Some(raw_icon) = cells.get(icon_col).copied().map(trim_ascii_whitespace) else {
            continue;
        };
        if raw_icon.is_empty() {
            continue;
        }
        let full_path = if raw_icon.starts_with(b"\\") || raw_icon.starts_with(b"/") {
            raw_icon.to_vec()
        } else {
            let mut buf = Vec::with_capacity(SKILL_ICON_PREFIX_GBK.len() + raw_icon.len());
            buf.extend_from_slice(SKILL_ICON_PREFIX_GBK);
            buf.extend_from_slice(raw_icon);
            buf
        };
        icons.entry(id as u16).or_insert(full_path);
    }
    icons
}

fn parse_learning_details(bytes: &[u8]) -> HashMap<u16, String> {
    let mut lines = bytes.split(|&b| b == b'\n');
    let Some(_) = lines.find_map(|raw| {
        let trimmed = trim_cr(raw);
        (!trimmed.is_empty()).then_some(trimmed)
    }) else {
        return HashMap::new();
    };

    let mut details = HashMap::new();
    for raw in lines {
        let line = trim_cr(raw);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id_bytes) = cells.first().copied().map(trim_ascii_whitespace) else {
            continue;
        };
        let Ok(id_str) = std::str::from_utf8(id_bytes) else {
            continue;
        };
        let Ok(skill_id) = id_str.parse::<u16>() else {
            continue;
        };
        if skill_id == 0 {
            continue;
        }

        let mut pieces = Vec::new();
        for col_idx in 2..=5 {
            let Some(raw_piece) = cells.get(col_idx).copied() else {
                continue;
            };
            let trimmed_piece = trim_ascii_whitespace(raw_piece);
            if trimmed_piece.is_empty() {
                continue;
            }
            let decoded = jx2_data::encoding::decode_text(trimmed_piece);
            let clean = decoded.trim();
            if !clean.is_empty() {
                pieces.push(clean.to_owned());
            }
        }
        if !pieces.is_empty() {
            details.insert(skill_id, pieces.join("\n"));
        }
    }
    details
}

fn parse_cell_i32(cells: &[&[u8]], idx: usize, default: i32) -> i32 {
    let Some(raw) = cells.get(idx) else {
        return default;
    };
    let s = String::from_utf8_lossy(raw);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return default;
    }
    trimmed.parse::<i32>().unwrap_or(default)
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

#[inline]
fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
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
