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
        let (col_revive_time, mut col_attack_rating, col_crit, col_defense) = (9usize, 12, 13, 14);
        let (col_phys_atk, col_magic_atk, col_agility) = (15usize, 16, 17);
        let (col_phys_def, col_phys_res, col_magic_def, col_magic_res, col_attack_radius) =
            (18usize, 19, 20, 21, 22);
        let (
            mut col_level,
            mut col_attack_interval,
            mut col_boss,
            mut col_turn_when_talk,
            mut col_recover_life,
            mut col_boss_cfg,
        ) = (39usize, 42, 43, 44, 45, 46);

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
            } else if gbk_lower == "命中值" || tcvn3_lower == "attackrating" {
                col_attack_rating = idx;
            } else if tcvn3_lower == "cấp" || tcvn3_lower == "level" {
                col_level = idx;
            } else if tcvn3_lower.contains("mỗi công kích") || tcvn3_lower == "attackinterval" {
                col_attack_interval = idx;
            } else if tcvn3_lower.starts_with("boss?") || tcvn3_lower == "boss" {
                col_boss = idx;
            } else if tcvn3_lower.starts_with("chuyển động khi đối thoại")
                || tcvn3_lower == "turnwhentalk"
            {
                col_turn_when_talk = idx;
            } else if tcvn3_lower.contains("hồi máu") || tcvn3_lower == "recoverlife" {
                col_recover_life = idx;
            } else if tcvn3_lower == "bosscfg" {
                col_boss_cfg = idx;
            } else if tcvn3_lower == "name" || tcvn3_lower == "tên npc" || idx == 0 {
                col_name = idx;
            }
        }

        let mut templates = HashMap::new();
        let mut templates_by_hash: HashMap<u32, u16> = HashMap::new();
        let mut client_stats: HashMap<u16, NpcClientStats> = HashMap::new();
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
            let boss_cfg = cells.get(col_boss_cfg).map_or_else(String::new, |c| {
                gbk_to_utf8(c)
                    .unwrap_or_else(|| decode_gbk_lossy(c))
                    .trim()
                    .to_string()
            });
            client_stats.insert(
                template_id,
                NpcClientStats {
                    revive_time: parse_i32_cell(&cells, col_revive_time),
                    attack_rating: parse_i32_cell(&cells, col_attack_rating),
                    crit_unused: parse_i32_cell(&cells, col_crit),
                    defense: parse_i32_cell(&cells, col_defense),
                    phys_attack_range: parse_semicolon_range_cell(&cells, col_phys_atk),
                    magic_attack_range: parse_semicolon_range_cell(&cells, col_magic_atk),
                    agility_unused: parse_i32_cell(&cells, col_agility),
                    physical_defense: parse_i32_cell(&cells, col_phys_def),
                    physical_resist_pct: parse_i32_cell(&cells, col_phys_res),
                    magic_defense: parse_i32_cell(&cells, col_magic_def),
                    magic_resist_pct: parse_i32_cell(&cells, col_magic_res),
                    attack_radius: parse_i32_cell(&cells, col_attack_radius),
                    level: parse_u16_cell(&cells, col_level),
                    attack_interval: parse_u16_cell(&cells, col_attack_interval),
                    boss_flag: parse_u8_cell(&cells, col_boss),
                    turn_when_talk: parse_default_true_bool_cell(&cells, col_turn_when_talk),
                    recover_life: parse_default_true_bool_cell(&cells, col_recover_life),
                    boss_cfg,
                },
            );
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
            client_stats,
            replace_names: HashMap::new(),
            string_table: HashMap::new(),
            player_reaction_budgets,
            player_walk_speed: 8, // Default Kingsoft engine fallback when player_setting.ini is not loaded
            player_run_speed: 8, // Default Kingsoft engine fallback when player_setting.ini is not loaded
        })
    }
}

/// Client-relevant template columns parsed from `\settings\npcs.txt` (`9, 12..=22, 39, 42..=46`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (§4, Addendum 2026-12-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcClientStats {
    pub revive_time: i32,               // col 9
    pub attack_rating: i32,             // col 12 (`命中值`)
    pub crit_unused: i32,               // col 13
    pub defense: i32,                   // col 14 (`Né tránh`)
    pub phys_attack_range: (i32, i32),  // col 15 (`"min;max"`, `0x005b332f`)
    pub magic_attack_range: (i32, i32), // col 16 (`"min;max"`, `0x005b337e`)
    pub agility_unused: i32,            // col 17
    pub physical_defense: i32,          // col 18
    pub physical_resist_pct: i32,       // col 19
    pub magic_defense: i32,             // col 20
    pub magic_resist_pct: i32,          // col 21
    pub attack_radius: i32,             // col 22 (`Phạm vi`)
    pub level: u16,                     // col 39 (`Cấp`)
    pub attack_interval: u16,           // col 42
    pub boss_flag: u8,                  // col 43 (`Boss?`)
    pub turn_when_talk: bool,           // col 44 (empty => `true`, `"0"` => `false`)
    pub recover_life: bool,             // col 45 (empty => `true`, `"0"` => `false`)
    pub boss_cfg: String,               // col 46 (`BossCfg`, GBK)
}

impl Default for NpcClientStats {
    fn default() -> Self {
        Self {
            revive_time: 0,
            attack_rating: 0,
            crit_unused: 0,
            defense: 0,
            phys_attack_range: (0, 0),
            magic_attack_range: (0, 0),
            agility_unused: 0,
            physical_defense: 0,
            physical_resist_pct: 0,
            magic_defense: 0,
            magic_resist_pct: 0,
            attack_radius: 0,
            level: 0,
            attack_interval: 0,
            boss_flag: 0,
            turn_when_talk: true,
            recover_life: true,
            boss_cfg: String::new(),
        }
    }
}

/// Table of NPC templates loaded from `\settings\npcs.txt` and speeds from `\settings\player\player_setting.ini`.
#[derive(Debug, Clone)]
pub struct NpcTemplateTable {
    templates: HashMap<u16, NpcTemplate>,
    templates_by_hash: HashMap<u32, u16>,
    client_stats: HashMap<u16, NpcClientStats>,
    replace_names: HashMap<String, (String, String)>,
    string_table: HashMap<String, String>,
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
            client_stats: HashMap::new(),
            replace_names: HashMap::new(),
            string_table: HashMap::new(),
            player_reaction_budgets: [None; 4],
            player_walk_speed: 8,
            player_run_speed: 8,
        }
    }

    /// Loads the NPC template table and player settings from the given VFS.
    ///
    /// Routes `\settings\npcs.txt` through `jx2_data::load_tab_bytes_from_vfs` so
    /// AES-256-CBC payloads guarded by `xx_config.ini` (`Switch=1`, `update_c.pak`)
    /// decrypt seamlessly alongside plaintext tables (`settings_c.pak`, `settings.pak`).
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let npcs_bytes = jx2_data::load_tab_bytes_from_vfs(vfs, "\\settings\\npcs.txt")
            .or_else(|_| jx2_data::load_tab_bytes_from_vfs(vfs, "settings/npcs.txt"))?;

        let mut table = NpcTableParser::parse(&npcs_bytes)?;

        if let (Ok(old_bytes), Ok(new_bytes)) = (
            jx2_data::load_tab_bytes_from_vfs(vfs, "\\settings\\npc\\npc_replace_name_old.txt")
                .or_else(|_| {
                    jx2_data::load_tab_bytes_from_vfs(vfs, "settings/npc/npc_replace_name_old.txt")
                }),
            jx2_data::load_tab_bytes_from_vfs(vfs, "\\settings\\npc\\npc_replace_name_new.txt")
                .or_else(|_| {
                    jx2_data::load_tab_bytes_from_vfs(vfs, "settings/npc/npc_replace_name_new.txt")
                }),
        ) {
            table.replace_names = Self::parse_replace_name_pair(&old_bytes, &new_bytes);
        }

        if let Ok(str_bytes) = jx2_data::load_tab_bytes_from_vfs(vfs, "\\settings\\StringTable.txt")
            .or_else(|_| jx2_data::load_tab_bytes_from_vfs(vfs, "settings/StringTable.txt"))
            .or_else(|_| jx2_data::load_tab_bytes_from_vfs(vfs, "\\settings\\stringtable.txt"))
            .or_else(|_| jx2_data::load_tab_bytes_from_vfs(vfs, "settings/stringtable.txt"))
        {
            table.string_table = Self::parse_string_table(&str_bytes);
        }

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

    /// Parses row-aligned `\settings\npc\npc_replace_name_old.txt` (GBK) and
    /// `npc_replace_name_new.txt` (TCVN3) pairs (`0x00496380`).
    #[must_use]
    pub fn parse_replace_name_pair(
        old_bytes: &[u8],
        new_bytes: &[u8],
    ) -> HashMap<String, (String, String)> {
        let mut map = HashMap::new();
        let old_lines = old_bytes.split(|&b| b == b'\n').skip(1);
        let new_lines = new_bytes.split(|&b| b == b'\n').skip(1);
        for (old_raw, new_raw) in old_lines.zip(new_lines) {
            let old_trimmed = trim_cr(old_raw);
            let new_trimmed = trim_cr(new_raw);
            if old_trimmed.is_empty() || new_trimmed.is_empty() {
                continue;
            }
            let mut old_cols = old_trimmed.split(|&b| b == b'\t');
            let mut new_cols = new_trimmed.split(|&b| b == b'\t');
            let old_name = old_cols
                .next()
                .map(|c| {
                    gbk_to_utf8(c)
                        .unwrap_or_else(|| decode_gbk_lossy(c))
                        .trim()
                        .to_string()
                })
                .unwrap_or_default();
            if old_name.is_empty() {
                continue;
            }
            let new_name = new_cols
                .next()
                .map(|c| tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            let new_temp = new_cols
                .next()
                .map(|c| tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            if !new_name.is_empty() {
                map.entry(old_name).or_insert((new_name, new_temp));
            }
        }
        map
    }

    /// Parses `\settings\StringTable.txt` (`<KEY>\t<TCVN3_TEXT>`) for `LOC_*`/`STR_*` localization keys.
    #[must_use]
    pub fn parse_string_table(bytes: &[u8]) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let mut saw_non_empty = false;
        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_cr(raw_line);
            let line = if !saw_non_empty {
                line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line)
            } else {
                line
            };
            if line.is_empty() {
                continue;
            }
            let is_first = !saw_non_empty;
            saw_non_empty = true;
            let mut cols = line.split(|&b| b == b'\t');
            let key = cols
                .next()
                .map(|c| tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            let val = cols
                .next()
                .map(|c| tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            if is_first
                && key.eq_ignore_ascii_case("enum_core")
                && val.eq_ignore_ascii_case("string")
            {
                continue;
            }
            if !key.is_empty() && !val.is_empty() {
                map.entry(key).or_insert(val);
            }
        }
        map
    }

    /// Returns parsed client-relevant stats for `template_id` (`npcs.txt` cols `9, 12..=22, 39, 42..=46`).
    #[must_use]
    pub fn client_stats(&self, template_id: u16) -> Option<&NpcClientStats> {
        self.client_stats.get(&template_id)
    }

    /// Resolves a replacement `(new_name, new_temp)` pair from `npc_replace_name_{old,new}.txt`.
    #[must_use]
    pub fn replace_name_for(&self, old_name: &str) -> Option<(&str, &str)> {
        self.replace_names
            .get(old_name)
            .map(|(name, temp)| (name.as_str(), temp.as_str()))
    }

    /// Replaces the loaded `npc_replace_name` mapping table.
    pub fn set_replace_names(&mut self, map: HashMap<String, (String, String)>) {
        self.replace_names = map;
    }

    /// Replaces the loaded `StringTable` localization map.
    pub fn set_string_table(&mut self, map: HashMap<String, String>) {
        self.string_table = map;
    }

    /// Resolves a localization key (`LOC_*`/`STR_*`) or replaced NPC name to its localized display string.
    #[must_use]
    pub fn resolve_display_name<'a>(&'a self, raw_name: &'a str) -> &'a str {
        if let Some((replaced, _)) = self.replace_names.get(raw_name) {
            return self
                .string_table
                .get(replaced.as_str())
                .map(String::as_str)
                .unwrap_or(replaced.as_str());
        }
        if let Some(localized) = self.string_table.get(raw_name) {
            return self
                .replace_names
                .get(localized.as_str())
                .map(|(replaced, _)| replaced.as_str())
                .unwrap_or(localized.as_str());
        }
        raw_name
    }

    /// Number of loaded `npc_replace_name` mappings.
    #[must_use]
    pub fn replace_name_count(&self) -> usize {
        self.replace_names.len()
    }

    /// Returns the effective `npc_res_type`, falling back to `replace_res` when empty.
    #[must_use]
    pub fn effective_res_type(&self, template_id: u16) -> Option<&str> {
        let tpl = self.get(template_id)?;
        if !tpl.npc_res_type.is_empty() {
            Some(tpl.npc_res_type.as_str())
        } else if !tpl.replace_res.is_empty() {
            Some(tpl.replace_res.as_str())
        } else {
            None
        }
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
fn parse_i32_cell(cells: &[&[u8]], col: usize) -> i32 {
    cells
        .get(col)
        .map(|c| tcvn3_to_utf8(c))
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0)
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
fn parse_u16_cell(cells: &[&[u8]], col: usize) -> u16 {
    parse_i32_cell(cells, col).clamp(0, i32::from(u16::MAX)) as u16
}

#[inline]
fn parse_u8_cell(cells: &[&[u8]], col: usize) -> u8 {
    parse_i32_cell(cells, col).clamp(0, i32::from(u8::MAX)) as u8
}

#[inline]
fn parse_semicolon_range_cell(cells: &[&[u8]], col: usize) -> (i32, i32) {
    let Some(raw) = cells.get(col) else {
        return (0, 0);
    };
    let text = tcvn3_to_utf8(raw);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (0, 0);
    }
    if let Some((lo, hi)) = trimmed.split_once(';') {
        (
            lo.trim().parse::<i32>().unwrap_or(0),
            hi.trim().parse::<i32>().unwrap_or(0),
        )
    } else {
        let v = trimmed.parse::<i32>().unwrap_or(0);
        (v, v)
    }
}

#[inline]
fn parse_default_true_bool_cell(cells: &[&[u8]], col: usize) -> bool {
    let Some(raw) = cells.get(col) else {
        return true;
    };
    let text = tcvn3_to_utf8(raw);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed.parse::<i32>().unwrap_or(1) != 0
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}
