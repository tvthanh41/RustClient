use std::collections::HashMap;
use tracing::warn;

use jx2_text::{decode_gbk_lossy, gbk_to_utf8, tcvn3_to_utf8};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{FiveElementSeries, NpcKind, NpcTemplate, WorldEntity};
use crate::error::WorldError;

/// Kingsoft `g_FileName2Id` (`z_unpacked.exe 0x00405e40`) over raw name bytes: lowercase ASCII,
/// signed-`i8` sign extension, stop at NUL, no slash rewrite. See docs/evidence/npc-template-hash-lookup.md §1.
#[must_use]
pub fn hash_npc_template_name(raw_name_bytes: &[u8]) -> u32 {
    if raw_name_bytes.first().copied().unwrap_or(0) == 0 {
        return 0;
    }
    let mut id: u32 = 0;
    for (idx, &raw_byte) in raw_name_bytes.iter().enumerate() {
        if raw_byte == 0 {
            break;
        }
        let b = raw_byte.to_ascii_lowercase();
        let i = (idx as u32).wrapping_add(1);
        let signed = i32::from(b as i8) as u32;
        let rem = id.wrapping_add(i.wrapping_mul(signed)) % 0x8000_000b;
        id = rem.wrapping_mul(0xffff_ffef);
    }
    id ^ 0x1234_5678
}

/// Parser for Kingsoft's `KTabFile` format used in `\settings\npcs.txt`.
pub struct NpcTableParser;

impl NpcTableParser {
    /// Parses raw byte content of `\settings\npcs.txt`.
    ///
    /// Respects KTabFile format rules:
    /// - Physical line 0 is the column header.
    /// - Physical lines 1..7 are the value-legend block (`0=NPC chiến đấu`, `1=Kim`, ...).
    /// - Data starts at the first line where column 10 (`NpcResType`) is non-empty and column 1 (`Kind`) parses as an integer.
    /// - That first data row is treated as KTabFile row 1 (skipped, matching engine NPC template init).
    /// - Loaded data rows begin at row 2, with `template_id = row - 1`.
    /// - Name is decoded via TCVN3; `NpcResType` and `ReplaceRes` are decoded via GBK.
    pub fn parse(bytes: &[u8]) -> Result<NpcTemplateTable, WorldError> {
        let mut lines = bytes.split(|&b| b == b'\n');

        // Locate header line
        let header_line = loop {
            match lines.next() {
                Some(raw) => {
                    let trimmed = trim_cr(raw);
                    if !trimmed.is_empty() {
                        break trimmed;
                    }
                }
                None => {
                    return Err(WorldError::MalformedNpcTable {
                        line: 0,
                        reason: "empty npc table file".to_string(),
                    });
                }
            }
        };

        // Determine column indices from header
        let header_cells: Vec<&[u8]> = header_line.split(|&b| b == b'\t').collect();
        let mut col_name = 0usize;
        let mut col_kind = 1usize;
        let mut col_series_def = 2usize;
        let mut col_series_atk = 3usize;
        let mut col_life_max = 4usize;
        let mut col_walk_speed = 5usize;
        let mut col_npc_res_type = 10usize;
        let mut col_replace_res = 11usize;

        for (idx, cell) in header_cells.iter().enumerate() {
            let tcvn3_lower = tcvn3_to_utf8(cell).trim().to_lowercase();
            let gbk_lower = decode_gbk_lossy(cell).trim().to_lowercase();

            if tcvn3_lower.contains("npcres") || gbk_lower.contains("npcres") {
                col_npc_res_type = idx;
            } else if tcvn3_lower.contains("loại hình")
                || tcvn3_lower.contains("lo¹i h×nh")
                || tcvn3_lower == "kind"
            {
                col_kind = idx;
            } else if tcvn3_lower.contains("thay thế")
                || tcvn3_lower.contains("thay thÕ")
                || gbk_lower.contains("更换资源")
                || gbk_lower.contains("武器资源")
                || tcvn3_lower.contains("replaceres")
            {
                col_replace_res = idx;
            } else if tcvn3_lower.contains("ngũ hành phòng ngự")
                || tcvn3_lower.contains("ngò hµnh phßng ngù")
            {
                col_series_def = idx;
            } else if tcvn3_lower.contains("ngũ hành tấn công")
                || tcvn3_lower.contains("ngò hµnh tÊn c«ng")
            {
                col_series_atk = idx;
            } else if tcvn3_lower.contains("sinh lực")
                || tcvn3_lower.contains("sinh lùc")
                || tcvn3_lower == "life"
            {
                col_life_max = idx;
            } else if tcvn3_lower.contains("tốc độ di chuyển")
                || tcvn3_lower.contains("tèc ®é di chuyÓn")
                || tcvn3_lower == "walkspeed"
            {
                col_walk_speed = idx;
            } else if tcvn3_lower == "name" || tcvn3_lower == "tên npc" || idx == 0 {
                col_name = idx;
            }
        }

        let mut templates = HashMap::new();
        let mut templates_by_hash: HashMap<u32, u16> = HashMap::new();
        let mut player_reaction_budgets: [Option<(i8, i8, i8)>; 4] = [None; 4];
        let mut in_data = false;
        let mut ktab_row = 0usize;
        let mut malformed_count = 0usize;

        for raw_line in lines {
            let trimmed = trim_cr(raw_line);
            if trimmed.is_empty() {
                continue;
            }

            let cells: Vec<&[u8]> = trimmed.split(|&b| b == b'\t').collect();

            if !in_data {
                // Check if this row is the start of the data block
                if cells.len() > col_npc_res_type && cells.len() > col_kind {
                    let res_str = gbk_to_utf8(cells[col_npc_res_type])
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|| {
                            decode_gbk_lossy(cells[col_npc_res_type]).trim().to_string()
                        });
                    let kind_str = tcvn3_to_utf8(cells[col_kind]);
                    if !res_str.is_empty() && kind_str.trim().parse::<i32>().is_ok() {
                        in_data = true;
                        ktab_row = 1;
                        if col_name < cells.len() {
                            let row_name = tcvn3_to_utf8(cells[col_name]);
                            if let Some(slot) = player_reaction_slot(row_name.trim()) {
                                let hurt = parse_i8_cell(&cells, 6);
                                let dodge = parse_i8_cell(&cells, 7);
                                let block = parse_i8_cell(&cells, 8);
                                player_reaction_budgets[slot] = Some((hurt, block, dodge));
                            }
                        }
                        // KTabFile row 1 (e.g. STR_G_MAN_STD) is skipped by KNpcTemplate::Init
                        continue;
                    }
                }
                // Still in the header/legend block, skip
                continue;
            }

            // In data block
            ktab_row += 1;
            let template_id = (ktab_row - 1) as u16;

            // Check for completely blank row (e.g. template 202)
            let is_all_empty = cells
                .iter()
                .all(|c| c.iter().all(|b| b.is_ascii_whitespace()));
            if is_all_empty {
                malformed_count += 1;
                warn!("NpcTableParser: skipped empty row at template {template_id}");
                continue;
            }

            let name = if col_name < cells.len() {
                tcvn3_to_utf8(cells[col_name]).trim().to_string()
            } else {
                String::new()
            };
            // TODO(FEAT-11-01B): Some rows use localization keys (e.g. `STR_G_MAN_STD`);
            // resolution through `npc_replace_name_*.txt` is deferred to downstream tasks.

            let kind = if col_kind < cells.len() {
                let s = tcvn3_to_utf8(cells[col_kind]);
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    NpcKind::Unknown
                } else {
                    match trimmed.parse::<i32>() {
                        Ok(k) => NpcKind::from_raw(k),
                        Err(_) => {
                            malformed_count += 1;
                            warn!(
                                "NpcTableParser: invalid kind '{trimmed}' at template {template_id}"
                            );
                            NpcKind::Unknown
                        }
                    }
                }
            } else {
                NpcKind::Unknown
            };

            let series_def = if col_series_def < cells.len() {
                let s = tcvn3_to_utf8(cells[col_series_def]);
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    FiveElementSeries::Unknown
                } else {
                    match trimmed.parse::<i32>() {
                        Ok(sd) => FiveElementSeries::from_raw(sd),
                        Err(_) => {
                            malformed_count += 1;
                            warn!("NpcTableParser: invalid series_def '{trimmed}' at template {template_id}");
                            FiveElementSeries::Unknown
                        }
                    }
                }
            } else {
                FiveElementSeries::Unknown
            };

            let series_atk = if col_series_atk < cells.len() {
                let s = tcvn3_to_utf8(cells[col_series_atk]);
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    FiveElementSeries::Unknown
                } else {
                    match trimmed.parse::<i32>() {
                        Ok(sa) => FiveElementSeries::from_raw(sa),
                        Err(_) => {
                            malformed_count += 1;
                            warn!("NpcTableParser: invalid series_atk '{trimmed}' at template {template_id}");
                            FiveElementSeries::Unknown
                        }
                    }
                }
            } else {
                FiveElementSeries::Unknown
            };

            let life_max = if col_life_max < cells.len() {
                let s = tcvn3_to_utf8(cells[col_life_max]);
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    0
                } else {
                    match trimmed.parse::<u32>() {
                        Ok(v) => v,
                        Err(_) => {
                            // Support floats e.g. "13928745.6" or log warning
                            if let Ok(f) = trimmed.parse::<f64>() {
                                f as u32
                            } else {
                                malformed_count += 1;
                                warn!("NpcTableParser: invalid life_max '{trimmed}' at template {template_id}");
                                0
                            }
                        }
                    }
                }
            } else {
                0
            };

            let walk_speed = if col_walk_speed < cells.len() {
                let s = tcvn3_to_utf8(cells[col_walk_speed]);
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    8 // Documented fallback when walk speed cell is empty
                } else {
                    match trimmed.parse::<u16>() {
                        Ok(sp) => sp, // Preserves legitimate walk_speed == 0!
                        Err(_) => {
                            malformed_count += 1;
                            warn!("NpcTableParser: invalid walk_speed '{trimmed}' at template {template_id}");
                            8
                        }
                    }
                }
            } else {
                8
            };

            // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md: columns 6/7/8 hold
            // Hurt/Dodge/Block frame budgets (`+0x4f/+0x50/+0x51`).
            let hurt_frames = parse_i8_cell(&cells, 6);
            let dodge_frames = parse_i8_cell(&cells, 7);
            let block_frames = parse_i8_cell(&cells, 8);
            if ktab_row <= 4 {
                if let Some(slot) = player_reaction_slot(&name) {
                    player_reaction_budgets[slot] = Some((hurt_frames, block_frames, dodge_frames));
                }
            }

            // TODO(FEAT-11-01B): col 24 AI type and col 38 drop count are unparsed and deferred to combat/AI tasks.

            let npc_res_type = if col_npc_res_type < cells.len() {
                gbk_to_utf8(cells[col_npc_res_type])
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| decode_gbk_lossy(cells[col_npc_res_type]).trim().to_string())
            } else {
                String::new()
            };

            let replace_res = if col_replace_res < cells.len() {
                gbk_to_utf8(cells[col_replace_res])
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| decode_gbk_lossy(cells[col_replace_res]).trim().to_string())
            } else {
                String::new()
            };

            let template = NpcTemplate {
                template_id,
                name,
                kind,
                series_def,
                series_atk,
                life_max,
                walk_speed,
                hurt_frames,
                dodge_frames,
                block_frames,
                npc_res_type,
                replace_res,
            };

            let name_hash =
                hash_npc_template_name(cells.get(col_name).copied().unwrap_or_default());
            if name_hash != 0 {
                templates_by_hash.entry(name_hash).or_insert(template_id);
            }
            templates.insert(template_id, template);
        }

        if templates.is_empty() {
            warn!("NpcTableParser: parsed 0 templates from npc table");
        } else if malformed_count > 0 {
            warn!("NpcTableParser: recovered from {malformed_count} malformed rows/cells");
        }

        Ok(NpcTemplateTable {
            templates,
            templates_by_hash,
            player_reaction_budgets,
            player_walk_speed: 8, // Default Kingsoft engine fallback when player_setting.ini is not loaded
            player_run_speed: 8, // Default Kingsoft engine fallback when player_setting.ini is not loaded
        })
    }
}

/// Table of NPC templates loaded from `\settings\npcs.txt` and speeds from `\settings\player\player_setting.ini`.
#[derive(Debug, Clone)]
pub struct NpcTemplateTable {
    templates: HashMap<u16, NpcTemplate>,
    templates_by_hash: HashMap<u32, u16>,
    player_reaction_budgets: [Option<(i8, i8, i8)>; 4],
    pub player_walk_speed: u16,
    pub player_run_speed: u16,
}

impl NpcTemplateTable {
    /// Creates an empty table with standard default player speeds.
    pub fn empty() -> Self {
        Self {
            templates: HashMap::new(),
            templates_by_hash: HashMap::new(),
            player_reaction_budgets: [None; 4],
            player_walk_speed: 8,
            player_run_speed: 8,
        }
    }

    /// Loads the NPC template table and player settings from the given VFS.
    ///
    /// Priority follows Kingsoft client conventions:
    /// 1. `settings_c.pak` (54-column localized table)
    /// 2. `settings.pak` (53-column legacy localized table)
    ///
    /// // TODO(FEAT-11-01A): `update_c.pak` contains an ASCII-hex encoded `npcs.txt` payload (`1F8B01CF...`)
    /// which the current VFS returns verbatim. Hex decoding is deferred.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let npcs_bytes = vfs
            .read_file("\\settings\\npcs.txt")
            .or_else(|_| vfs.read_file("settings/npcs.txt"))?;

        let mut table = NpcTableParser::parse(&npcs_bytes)?;

        // Load player speeds from \settings\player\player_setting.ini
        let ini_bytes = vfs
            .read_file("\\settings\\player\\player_setting.ini")
            .or_else(|_| vfs.read_file("settings/player/player_setting.ini"))?;
        let ini_str = String::from_utf8(ini_bytes.clone())
            .unwrap_or_else(|_| tcvn3_to_utf8(&ini_bytes).into_owned());
        let doc = jx2_data::IniDocument::parse(&ini_str)?;
        if let Some(w) = doc.get_int("Main", "Walk") {
            table.player_walk_speed = w as u16;
        }
        if let Some(r) = doc.get_int("Main", "Run") {
            table.player_run_speed = r as u16;
        }

        Ok(table)
    }

    /// Retrieves an NPC template by its 1-based `template_id`.
    pub fn get(&self, template_id: u16) -> Option<&NpcTemplate> {
        self.templates.get(&template_id)
    }

    /// Returns the number of loaded templates.
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// Returns true if no templates are loaded.
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// Directly inserts a template (useful for tests and synthetic setups).
    pub fn insert(&mut self, template: NpcTemplate) {
        if let Some(slot) = player_reaction_slot(&template.name) {
            self.player_reaction_budgets[slot] = Some((
                template.hurt_frames,
                template.block_frames,
                template.dodge_frames,
            ));
        }
        let h = hash_npc_template_name(&jx2_data::utf8_to_tcvn3(&template.name));
        let template_id = template.template_id;
        self.templates.insert(template_id, template);
        if h != 0 {
            self.templates_by_hash.entry(h).or_insert(template_id);
        }
    }

    /// Returns `(hurt, block, dodge)` reaction frame budgets for `entity`
    /// (see docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md).
    #[must_use]
    pub fn reaction_budgets_for(&self, entity: &WorldEntity) -> Option<(i8, i8, i8)> {
        if let Some(tpl) = self.get(entity.template_id) {
            return Some((tpl.hurt_frames, tpl.block_frames, tpl.dodge_frames));
        }
        if entity.kind == NpcKind::Player && entity.template_id == 0 {
            if let Some(budget) = self
                .player_reaction_budgets
                .get(usize::from(entity.figure))
                .copied()
                .flatten()
            {
                return Some(budget);
            }
            return self.player_reaction_budgets.into_iter().flatten().next();
        }
        None
    }

    /// Resolves `S2C 0x24` `npc_setting_idx` by full 32-bit name hash first (`0x004e3069`); returns
    /// `(template, matched_by_hash)`. Falls back to the legacy `(setting_idx >> 16)` row index for synthetic tests.
    #[must_use]
    pub fn resolve_by_setting_idx(&self, setting_idx: u32) -> Option<(&NpcTemplate, bool)> {
        if let Some(tpl) = self
            .templates_by_hash
            .get(&setting_idx)
            .and_then(|tid| self.templates.get(tid))
        {
            return Some((tpl, true));
        }
        self.get((setting_idx >> 16) as u16).map(|tpl| (tpl, false))
    }

    /// Iterates all loaded templates in ascending `template_id` order.
    pub fn iter(&self) -> Vec<&NpcTemplate> {
        let mut rows: Vec<&NpcTemplate> = self.templates.values().collect();
        rows.sort_by_key(|tpl| tpl.template_id);
        rows
    }

    /// Finds a template by ASCII case-insensitive name (`0x004f6900 -> 0x00405e40(name, 0) -> shiina.dll::k_strlwr` `0x100e3ef0`).
    /// Deterministically returns the lowest `template_id` on duplicate names (`0x005b3ec0` `std::_Tree::insert`).
    pub fn find_by_name(&self, name: &str) -> Option<&NpcTemplate> {
        if name.is_empty() {
            return None;
        }
        self.templates
            .values()
            .filter(|tpl| tpl.name.eq_ignore_ascii_case(name))
            .min_by_key(|tpl| tpl.template_id)
    }

    /// Resolves `KNpc+0x33f4` (`WorldEntity::title`) to an override `npc_res_type`
    /// (`0x004f6900..0x004f6964`), returning `None` when empty, unknown, or blank.
    pub fn res_type_override(&self, title: &str) -> Option<&str> {
        self.find_by_name(title)
            .map(|tpl| tpl.npc_res_type.as_str())
            .filter(|res| !res.is_empty())
    }
}

#[inline]
fn player_reaction_slot(name: &str) -> Option<usize> {
    if name.eq_ignore_ascii_case("STR_G_MAN_STD") {
        Some(0)
    } else if name.eq_ignore_ascii_case("STR_G_MAN_STRONG") {
        Some(1)
    } else if name.eq_ignore_ascii_case("STR_G_WOMAN_SEXY") {
        Some(2)
    } else if name.eq_ignore_ascii_case("STR_G_WOMAN_AMORETTO") {
        Some(3)
    } else {
        None
    }
}

#[inline]
fn parse_i8_cell(cells: &[&[u8]], col: usize) -> i8 {
    cells
        .get(col)
        .map(|c| tcvn3_to_utf8(c))
        .and_then(|s| s.trim().parse::<i32>().ok())
        .map(|v| v.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8)
        .unwrap_or(0)
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}
