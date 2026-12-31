use std::collections::HashMap;

use jx2_data::{decode_text, load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError, IniDocument};
use jx2_vfs::Vfs;

use crate::ItemKey;

pub const SKILLS_COMPOSE_TAB_PATH: &str = r"\settings\skill\skills_compose.txt";
pub const SKILLS_COMPOSE_TYPE_TAB_PATH: &str = r"\settings\skill\skills_compose_type.txt";
pub const SKILLS_GATHER_TAB_PATH: &str = r"\settings\skill\skills_gather.txt";
pub const SKILLS_GATHER_EXP_TAB_PATH: &str = r"\settings\skill\skills_gather_exp.txt";
pub const SKILLS_COMPOSE_EXP_TAB_PATH: &str = r"\settings\skill\skills_compose_exp.txt";
pub const GATHER_TOOL_TAB_PATH: &str = r"\settings\skill\gather_tool.txt";
pub const GATHER_MAP_INI_PATH: &str = r"\settings\skill\gather_map.ini";
pub const COMPOSE_RECIPE_TAB_PATH: &str = r"\settings\skill\compose\recipe.txt";
pub const COMPOSE_PRICE_TAB_PATH: &str = r"\settings\item\composeprice.txt";
pub const COMPOSE_RATE_TAB_PATH: &str = r"\settings\item\composerate.txt";
pub const SILING_MOUNT_BASEITEM_TAB_PATH: &str =
    r"\settings\item\compose\siling_mount_baseitem.txt";
pub const SILING_MOUNT_CHANCE_TAB_PATH: &str = r"\settings\item\compose\siling_mount_chance.txt";
pub const SILING_MOUNT_CHANCE_DESC_TAB_PATH: &str =
    r"\settings\item\compose\siling_mount_chance_desc.txt";
pub const SILING_MOUNT_MATERIAL_TAB_PATH: &str =
    r"\settings\item\compose\siling_mount_material.txt";

#[derive(Debug, thiserror::Error)]
pub enum CraftCatalogError {
    #[error("cannot load crafting table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
}

/// Row from `\settings\skill\skills_compose.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeSkillDef {
    pub id: u32,
    pub name: String,
    pub belong: u32,
    pub icon: String,
    pub desc: String,
    pub level_exp_file: String,
    pub bgm_file: String,
}

/// Row from `\settings\skill\skills_gather.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherSkillDef {
    pub id: u32,
    pub name: String,
    pub action: String,
    pub item_exp: i32,
    pub height_change: i32,
    pub time_ticks: u32,
    pub belong: u32,
    pub left_stuff: String,
    pub icon: String,
    pub gather_list_file: String,
    pub drop_rate_file: String,
    pub exp_setting_file: String,
    pub desc: String,
}

/// Row from `\settings\skill\gather_tool.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherToolDef {
    pub item_key: ItemKey,
    pub gather_id: u32,
    pub name: String,
}

/// One map block from `\settings\skill\gather_map.ini` (`[Data]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherMapEntry {
    pub index: u32,
    pub map_id: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub level_costs: Vec<(u8, u32)>,
}

/// Ingredient or tool requirement inside `\settings\skill\compose\recipe.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeIngredient {
    pub key: ItemKey,
    pub count: u32,
}

/// Row from `\settings\skill\compose\recipe.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftRecipeDef {
    pub id: u32,
    pub name: String,
    pub belong_skill_id: u32,
    pub produce: ItemKey,
    pub secondary_produce: Option<(ItemKey, u32)>,
    pub stuffs: Vec<RecipeIngredient>,
    pub tool: Option<RecipeIngredient>,
    pub need_more: u32,
    pub level: u16,
    pub stamina_cost: u32,
    pub exp_gain: u32,
    pub recipe_detail: u32,
    pub make_time_ticks: u32,
    pub equip_type: u32,
    pub identify: bool,
}

/// Siling mount compose tables (`\settings\item\compose\siling_mount_*.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilingMountBaseItem {
    pub base_key: ItemKey,
    pub check_script: String,
    pub product_script: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilingMountMaterial {
    pub material_g: i32,
    pub material_d: i32,
    pub material_p: i32,
    pub material_key: Option<ItemKey>,
    pub cost: u32,
    pub max_cost: u32,
    pub failure_lost_chance: u32,
    pub add_chance_per_unit: u32,
    pub add_chance_limit: u32,
    pub need: bool,
}

impl SilingMountMaterial {
    #[must_use]
    pub const fn is_silver_cost(&self) -> bool {
        self.material_g == -1
    }
}

/// Aggregated Life-Skill gather, compose, recipe, price/rate, and Siling mount tables.
#[derive(Debug, Clone, Default)]
pub struct CraftCatalog {
    pub compose_skills: HashMap<u32, ComposeSkillDef>,
    pub compose_types: HashMap<u32, String>,
    pub gather_skills: HashMap<u32, GatherSkillDef>,
    pub gather_level_exp: HashMap<u16, u32>,
    pub compose_level_exp: HashMap<u16, u32>,
    pub gather_tools: Vec<GatherToolDef>,
    pub gather_maps: Vec<GatherMapEntry>,
    pub recipes: Vec<CraftRecipeDef>,
    recipes_by_id: HashMap<u32, usize>,
    pub compose_prices: Vec<u32>,
    pub compose_rates: Vec<Vec<u32>>,
    pub siling_base_items: Vec<SilingMountBaseItem>,
    pub siling_chances: HashMap<ItemKey, u32>,
    pub siling_chance_descs: Vec<(u32, String)>,
    pub siling_materials: Vec<SilingMountMaterial>,
}

impl CraftCatalog {
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, CraftCatalogError> {
        let mut catalog = Self::default();

        if let Some(bytes) = load_optional(vfs, SKILLS_COMPOSE_TAB_PATH)? {
            catalog.compose_skills = parse_compose_skills(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SKILLS_COMPOSE_TYPE_TAB_PATH)? {
            catalog.compose_types = parse_compose_types(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SKILLS_GATHER_TAB_PATH)? {
            catalog.gather_skills = parse_gather_skills(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SKILLS_GATHER_EXP_TAB_PATH)? {
            catalog.gather_level_exp = parse_level_up_exp(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SKILLS_COMPOSE_EXP_TAB_PATH)? {
            catalog.compose_level_exp = parse_level_up_exp(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, GATHER_TOOL_TAB_PATH)? {
            catalog.gather_tools = parse_gather_tools(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, GATHER_MAP_INI_PATH)? {
            catalog.gather_maps = parse_gather_map_ini(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, COMPOSE_RECIPE_TAB_PATH)? {
            catalog.recipes = parse_recipes(&bytes);
            for (idx, r) in catalog.recipes.iter().enumerate() {
                catalog.recipes_by_id.insert(r.id, idx);
            }
        }
        if let Some(bytes) = load_optional(vfs, COMPOSE_PRICE_TAB_PATH)? {
            catalog.compose_prices = parse_compose_prices(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, COMPOSE_RATE_TAB_PATH)? {
            catalog.compose_rates = parse_compose_rates(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SILING_MOUNT_BASEITEM_TAB_PATH)? {
            catalog.siling_base_items = parse_siling_base_items(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SILING_MOUNT_CHANCE_TAB_PATH)? {
            catalog.siling_chances = parse_siling_chances(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SILING_MOUNT_CHANCE_DESC_TAB_PATH)? {
            catalog.siling_chance_descs = parse_siling_chance_descs(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SILING_MOUNT_MATERIAL_TAB_PATH)? {
            catalog.siling_materials = parse_siling_materials(&bytes);
        }

        Ok(catalog)
    }

    #[must_use]
    pub fn recipe(&self, recipe_id: u32) -> Option<&CraftRecipeDef> {
        let &idx = self.recipes_by_id.get(&recipe_id)?;
        self.recipes.get(idx)
    }

    #[must_use]
    pub fn recipes_for_skill(&self, belong_skill_id: u32) -> Vec<&CraftRecipeDef> {
        self.recipes
            .iter()
            .filter(|r| r.belong_skill_id == belong_skill_id)
            .collect()
    }

    #[must_use]
    pub fn compose_price_for_index(&self, idx: usize) -> Option<u32> {
        self.compose_prices.get(idx).copied()
    }

    /// Look up a compose skill definition by `ID` (`skills_compose.txt`; evidence §2.1).
    #[must_use]
    pub fn compose_skill(&self, skill_id: u32) -> Option<&ComposeSkillDef> {
        self.compose_skills.get(&skill_id)
    }

    /// Look up a compose sub-type name by `Type` (`skills_compose_type.txt`; evidence §2.1).
    #[must_use]
    pub fn compose_type(&self, type_id: u32) -> Option<&str> {
        self.compose_types.get(&type_id).map(String::as_str)
    }

    /// Look up a gather skill definition by `ID` (`skills_gather.txt`; evidence §2.1).
    #[must_use]
    pub fn gather_skill(&self, skill_id: u32) -> Option<&GatherSkillDef> {
        self.gather_skills.get(&skill_id)
    }

    #[must_use]
    pub fn gather_up_exp(&self, level: u16) -> Option<u32> {
        self.gather_level_exp.get(&level).copied()
    }

    #[must_use]
    pub fn compose_up_exp(&self, level: u16) -> Option<u32> {
        self.compose_level_exp.get(&level).copied()
    }

    /// Return all gather tools matching `gather_id` (`gather_tool.txt`; evidence §2.1).
    #[must_use]
    pub fn gather_tools_for_skill(&self, gather_id: u32) -> Vec<&GatherToolDef> {
        self.gather_tools
            .iter()
            .filter(|t| t.gather_id == gather_id)
            .collect()
    }

    /// Look up a gather tool by `(Gene, Sub, Detail)` key (`gather_tool.txt`; evidence §2.1).
    #[must_use]
    pub fn gather_tool_for_item(&self, key: ItemKey) -> Option<&GatherToolDef> {
        self.gather_tools.iter().find(|t| t.item_key == key)
    }

    /// Look up gather map metadata by `mapid` (`gather_map.ini`; evidence §2.1).
    #[must_use]
    pub fn gather_map_for_map_id(&self, map_id: u32) -> Option<&GatherMapEntry> {
        self.gather_maps.iter().find(|e| e.map_id == map_id)
    }

    /// Return a row of the 9×10 headerless tier/slot matrix (`composerate.txt`; evidence §2.1).
    #[must_use]
    pub fn compose_rate_row(&self, row_idx: usize) -> Option<&[u32]> {
        self.compose_rates.get(row_idx).map(Vec::as_slice)
    }

    /// Look up Siling mount base item scripts by `(BaseG, BaseD, BaseP)` (evidence §2.1).
    #[must_use]
    pub fn siling_base_item(&self, base_key: ItemKey) -> Option<&SilingMountBaseItem> {
        self.siling_base_items
            .iter()
            .find(|item| item.base_key == base_key)
    }

    /// Look up base Siling mount compose chance by `(BaseG, BaseD, BaseP)` (evidence §2.1).
    #[must_use]
    pub fn siling_chance(&self, base_key: ItemKey) -> Option<u32> {
        self.siling_chances.get(&base_key).copied()
    }

    /// Return the description for the lowest upper bound `high >= chance` (`siling_mount_chance_desc.txt`; evidence §2.1).
    #[must_use]
    pub fn siling_chance_desc(&self, chance: u32) -> Option<&str> {
        self.siling_chance_descs
            .iter()
            .filter(|(high, _)| chance <= *high)
            .min_by_key(|(high, _)| *high)
            .map(|(_, desc)| desc.as_str())
    }

    /// Return all Siling mount material/silver cost rows (`siling_mount_material.txt`; evidence §2.1).
    #[must_use]
    pub fn siling_materials(&self) -> &[SilingMountMaterial] {
        &self.siling_materials
    }
}

/// Validation error for crafting / Bagua C2S parameter blocks (evidence §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CraftParamError {
    #[error("bagua compose requires at least one non-zero item id")]
    NoItems,
}

/// Typed parameter block for `C2sBaGuaSuit::Sub2` (`z_unpacked.exe 0x0050c450`, 66 B:
/// `+0x06..+0x16` 4×`u32` params, `+0x1a..+0x42` 10×`u32` item IDs; evidence §1 Claim 4, §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BaGuaComposeArgs {
    pub params: [u32; 4],
    pub item_ids: [u32; 10],
}

impl BaGuaComposeArgs {
    #[must_use]
    pub const fn new(params: [u32; 4], item_ids: [u32; 10]) -> Self {
        Self { params, item_ids }
    }

    pub fn validate(&self) -> Result<(), CraftParamError> {
        if self.item_ids.iter().any(|&id| id != 0) {
            Ok(())
        } else {
            Err(CraftParamError::NoItems)
        }
    }
}

fn load_optional(vfs: &Vfs, path: &'static str) -> Result<Option<Vec<u8>>, CraftCatalogError> {
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(CraftCatalogError::Table { path, source }),
    }
}

fn split_tsv_lines(bytes: &[u8]) -> impl Iterator<Item = Vec<&[u8]>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .filter(|line| !line.trim_ascii().is_empty())
        .map(|line| line.split(|&b| b == b'\t').collect())
}

fn header_index_map(header: &[&[u8]]) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(header.len());
    for (idx, col) in header.iter().enumerate() {
        let name = tcvn3_to_utf8(col.trim_ascii()).trim().to_string();
        if !name.is_empty() {
            map.entry(name).or_insert(idx);
        }
    }
    map
}

fn cell_opt<'a>(row: &'a [&'a [u8]], map: &HashMap<String, usize>, col: &str) -> Option<&'a [u8]> {
    let idx = *map.get(col)?;
    row.get(idx).copied().map(<[u8]>::trim_ascii)
}

fn cell_i32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<i32> {
    let b = cell_opt(row, map, col).filter(|c| !c.is_empty())?;
    std::str::from_utf8(b).ok()?.parse::<i32>().ok()
}

fn cell_u32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u32> {
    cell_i32(row, map, col).and_then(|v| u32::try_from(v).ok())
}

fn cell_u16(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u16> {
    cell_i32(row, map, col).and_then(|v| u16::try_from(v).ok())
}

fn cell_u8(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u8> {
    cell_i32(row, map, col).and_then(|v| u8::try_from(v).ok())
}

fn cell_tcvn3(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| tcvn3_to_utf8(b).trim().to_string())
        .unwrap_or_default()
}

fn cell_auto(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| decode_text(b).trim().to_string())
        .unwrap_or_default()
}

fn parse_level_up_exp(bytes: &[u8]) -> HashMap<u16, u32> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let columns = header_index_map(&header);
    let (Some(&level), Some(&up_exp)) = (columns.get("level"), columns.get("upexp")) else {
        return HashMap::new();
    };
    rows.filter_map(|row| {
        let level = std::str::from_utf8(row.get(level)?.trim_ascii())
            .ok()?
            .parse()
            .ok()?;
        let up_exp = std::str::from_utf8(row.get(up_exp)?.trim_ascii())
            .ok()?
            .parse()
            .ok()?;
        Some((level, up_exp))
    })
    .collect()
}

fn parse_compose_skills(bytes: &[u8]) -> HashMap<u32, ComposeSkillDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        out.entry(id).or_insert(ComposeSkillDef {
            id,
            name: cell_tcvn3(&row, &map, "Name"),
            belong: cell_u32(&row, &map, "Belong").unwrap_or(0),
            icon: cell_auto(&row, &map, "Icon"),
            desc: cell_tcvn3(&row, &map, "Desc"),
            level_exp_file: cell_auto(&row, &map, "LevelExp"),
            bgm_file: cell_auto(&row, &map, "BGM"),
        });
    }
    out
}

fn parse_compose_types(bytes: &[u8]) -> HashMap<u32, String> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(ty) = cell_u32(&row, &map, "Type") else {
            continue;
        };
        out.entry(ty)
            .or_insert_with(|| cell_tcvn3(&row, &map, "Name"));
    }
    out
}

fn parse_gather_skills(bytes: &[u8]) -> HashMap<u32, GatherSkillDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        out.entry(id).or_insert(GatherSkillDef {
            id,
            name: cell_tcvn3(&row, &map, "Name"),
            action: cell_auto(&row, &map, "Action"),
            item_exp: cell_i32(&row, &map, "ItemExp").unwrap_or(0),
            height_change: cell_i32(&row, &map, "HeightChange").unwrap_or(0),
            time_ticks: cell_u32(&row, &map, "Time").unwrap_or(0),
            belong: cell_u32(&row, &map, "Belong").unwrap_or(0),
            left_stuff: cell_auto(&row, &map, "LeftStuff"),
            icon: cell_auto(&row, &map, "Icon"),
            gather_list_file: cell_auto(&row, &map, "GatherListFile"),
            drop_rate_file: cell_auto(&row, &map, "DropRateFile"),
            exp_setting_file: cell_auto(&row, &map, "ExpSettingFile"),
            desc: cell_tcvn3(&row, &map, "Desc"),
        });
    }
    out
}

fn parse_gather_tools(bytes: &[u8]) -> Vec<GatherToolDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let (Some(genre), Some(detail), Some(particular), Some(gather_id)) = (
            cell_u8(&row, &map, "Gene"),
            cell_u8(&row, &map, "Sub"),
            cell_u16(&row, &map, "Detail"),
            cell_u32(&row, &map, "GatherID"),
        ) else {
            continue;
        };
        out.push(GatherToolDef {
            item_key: ItemKey {
                genre,
                detail,
                particular,
            },
            gather_id,
            name: cell_auto(&row, &map, "Name"),
        });
    }
    out
}

fn parse_gather_map_ini(bytes: &[u8]) -> Vec<GatherMapEntry> {
    let text = decode_text(bytes);
    let Ok(ini) = IniDocument::parse(&text) else {
        return Vec::new();
    };
    let count = ini.get_int("Data", "Count").unwrap_or(0).max(0) as u32;
    let mut out = Vec::new();
    for idx in 1..=count {
        let Some(map_id) = ini
            .get_int("Data", &format!("mapid{idx}"))
            .and_then(|v| u32::try_from(v).ok())
        else {
            continue;
        };
        let origin_x = ini.get_int("Data", &format!("originX{idx}")).unwrap_or(0);
        let origin_y = ini.get_int("Data", &format!("originY{idx}")).unwrap_or(0);
        let mut level_costs = Vec::new();
        for lv_idx in 1u8..=8 {
            if let Some(lv) = ini
                .get_int("Data", &format!("maplevel{idx}_{lv_idx}"))
                .and_then(|v| u8::try_from(v).ok())
            {
                let cost = ini
                    .get_int("Data", &format!("FailEndureCost{idx}_{lv_idx}"))
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0);
                level_costs.push((lv, cost));
            }
        }
        out.push(GatherMapEntry {
            index: idx,
            map_id,
            origin_x,
            origin_y,
            level_costs,
        });
    }
    out
}

fn parse_recipe_ingredient(
    row: &[&[u8]],
    map: &HashMap<String, usize>,
    g_col: &str,
    d_col: &str,
    p_col: &str,
    n_col: &str,
) -> Option<RecipeIngredient> {
    let count = cell_u32(row, map, n_col).unwrap_or(0);
    if count == 0 {
        return None;
    }
    let genre = cell_u8(row, map, g_col)?;
    let detail = cell_u8(row, map, d_col)?;
    let particular = cell_u16(row, map, p_col)?;
    Some(RecipeIngredient {
        key: ItemKey {
            genre,
            detail,
            particular,
        },
        count,
    })
}

fn parse_recipes(bytes: &[u8]) -> Vec<CraftRecipeDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        let produce = ItemKey {
            genre: cell_u8(&row, &map, "ProduceGenre").unwrap_or(0),
            detail: cell_u8(&row, &map, "ProduceSub").unwrap_or(0),
            particular: cell_u16(&row, &map, "ProduceDetail").unwrap_or(0),
        };
        let sec_rate = cell_u32(&row, &map, "SecProduceRate").unwrap_or(0);
        let secondary_produce = if sec_rate > 0 {
            Some((
                ItemKey {
                    genre: cell_u8(&row, &map, "SecProduceGenre").unwrap_or(0),
                    detail: cell_u8(&row, &map, "SecProduceSub").unwrap_or(0),
                    particular: cell_u16(&row, &map, "SecProduceDetail").unwrap_or(0),
                },
                sec_rate,
            ))
        } else {
            None
        };
        let mut stuffs = Vec::new();
        for idx in 1..=4 {
            if let Some(ing) = parse_recipe_ingredient(
                &row,
                &map,
                &format!("Stuff{idx}Genre"),
                &format!("Stuff{idx}Sub"),
                &format!("Stuff{idx}Detail"),
                &format!("Stuff{idx}Num"),
            ) {
                stuffs.push(ing);
            }
        }
        let tool =
            parse_recipe_ingredient(&row, &map, "ToolGenre", "ToolSub", "ToolDetail", "ToolNum");
        out.push(CraftRecipeDef {
            id,
            name: cell_tcvn3(&row, &map, "Name"),
            belong_skill_id: cell_u32(&row, &map, "Belong").unwrap_or(0),
            produce,
            secondary_produce,
            stuffs,
            tool,
            need_more: cell_u32(&row, &map, "NeedMore").unwrap_or(0),
            level: cell_u16(&row, &map, "Level").unwrap_or(0),
            stamina_cost: cell_u32(&row, &map, "StaminaCost").unwrap_or(0),
            exp_gain: cell_u32(&row, &map, "ExpGain").unwrap_or(0),
            recipe_detail: cell_u32(&row, &map, "RecipeDetail").unwrap_or(0),
            make_time_ticks: cell_u32(&row, &map, "MakeTime").unwrap_or(0),
            equip_type: cell_u32(&row, &map, "EquipType").unwrap_or(0),
            identify: cell_i32(&row, &map, "Identify").unwrap_or(0) != 0,
        });
    }
    out
}

fn parse_compose_prices(bytes: &[u8]) -> Vec<u32> {
    let Some(first) = split_tsv_lines(bytes).next() else {
        return Vec::new();
    };
    first
        .iter()
        .filter_map(|c| {
            std::str::from_utf8(c.trim_ascii())
                .ok()?
                .parse::<u32>()
                .ok()
        })
        .collect()
}

fn parse_compose_rates(bytes: &[u8]) -> Vec<Vec<u32>> {
    split_tsv_lines(bytes)
        .map(|row| {
            row.iter()
                .map(|c| {
                    std::str::from_utf8(c.trim_ascii())
                        .ok()
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0)
                })
                .collect()
        })
        .collect()
}

fn parse_siling_base_items(bytes: &[u8]) -> Vec<SilingMountBaseItem> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let (Some(g), Some(d), Some(p)) = (
            cell_u8(&row, &map, "BaseG"),
            cell_u8(&row, &map, "BaseD"),
            cell_u16(&row, &map, "BaseP"),
        ) else {
            continue;
        };
        out.push(SilingMountBaseItem {
            base_key: ItemKey {
                genre: g,
                detail: d,
                particular: p,
            },
            check_script: cell_auto(&row, &map, "CheckScript"),
            product_script: cell_auto(&row, &map, "ProductScript"),
        });
    }
    out
}

fn parse_siling_chances(bytes: &[u8]) -> HashMap<ItemKey, u32> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let (Some(g), Some(d), Some(p), Some(chance)) = (
            cell_u8(&row, &map, "BaseG"),
            cell_u8(&row, &map, "BaseD"),
            cell_u16(&row, &map, "BaseP"),
            cell_u32(&row, &map, "Chance"),
        ) else {
            continue;
        };
        out.insert(
            ItemKey {
                genre: g,
                detail: d,
                particular: p,
            },
            chance,
        );
    }
    out
}

fn parse_siling_chance_descs(bytes: &[u8]) -> Vec<(u32, String)> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(high) = cell_opt(&row, &map, "ChanceHigh")
            .filter(|c| !c.is_empty())
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| (0.0..=f64::from(u32::MAX)).contains(v))
        else {
            continue;
        };
        // Floor fractional ChanceHigh (99.9 -> 99) so all 5 real PAK rows load.
        out.push((high.floor() as u32, cell_tcvn3(&row, &map, "Description")));
    }
    out
}

fn parse_siling_materials(bytes: &[u8]) -> Vec<SilingMountMaterial> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(g) = cell_i32(&row, &map, "MaterialG") else {
            continue;
        };
        let d = cell_i32(&row, &map, "MaterialD").unwrap_or(-1);
        let p = cell_i32(&row, &map, "MaterialP").unwrap_or(-1);
        let material_key = if g >= 0 {
            let (Ok(genre), Ok(detail), Ok(particular)) =
                (u8::try_from(g), u8::try_from(d), u16::try_from(p))
            else {
                continue;
            };
            Some(ItemKey {
                genre,
                detail,
                particular,
            })
        } else {
            None
        };
        out.push(SilingMountMaterial {
            material_g: g,
            material_d: d,
            material_p: p,
            material_key,
            cost: cell_u32(&row, &map, "Cost").unwrap_or(0),
            max_cost: cell_u32(&row, &map, "MaxCost").unwrap_or(0),
            failure_lost_chance: cell_u32(&row, &map, "FailureLostChance").unwrap_or(0),
            add_chance_per_unit: cell_u32(&row, &map, "AddChancePerUnit").unwrap_or(0),
            add_chance_limit: cell_u32(&row, &map, "AddChanceLimit").unwrap_or(0),
            need: cell_i32(&row, &map, "Need").unwrap_or(0) != 0,
        });
    }
    out
}
