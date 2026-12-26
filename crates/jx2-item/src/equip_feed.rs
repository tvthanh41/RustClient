use std::collections::HashMap;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;

/// `\settings\item\equip_feed\*.txt` paths (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §3.1).
pub const EQUIP_EVOLUTION_TAB_PATH: &str = r"\settings\item\equip_feed\equip_evolution.txt"; // 0x0086351c
pub const EQUIP_FEED_GROW_TAB_PATH: &str = r"\settings\item\equip_feed\equip_feed_grow.txt"; // 0x008793e8
pub const EQUIP_FEED_UNLOCK_TAB_PATH: &str = r"\settings\item\equip_feed\equip_feed_unlock.txt"; // 0x0087944c
pub const EQUIP_FEED_EXP_TAB_PATH: &str = r"\settings\item\equip_feed\equip_feed_exp.txt"; // 0x008794b0
pub const EQUIP_FEED_ATTR_GROUP_TAB_PATH: &str =
    r"\settings\item\equip_feed\equip_feed_attr_group.txt"; // 0x00879510
pub const COMMON_ENHANCE_EF_FEED_TAB_PATH: &str =
    r"\settings\item\equip_feed\common_enhance_ef_feed.txt"; // 0x00878e78
pub const COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH: &str =
    r"\settings\item\equip_feed\common_enhance_ef_reset_grow.txt"; // 0x00879138
pub const COMMON_ENHANCE_EF_RESET_UNLOCK_TAB_PATH: &str =
    r"\settings\item\equip_feed\common_enhance_ef_reset_unlock.txt"; // 0x008790c4

#[derive(Debug, thiserror::Error)]
pub enum EquipFeedCatalogError {
    #[error("cannot load equip_feed table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("invalid schema in {path}: {reason}")]
    Schema { path: &'static str, reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipFeedItemCount {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipEvolutionRow {
    pub line_id: i32,
    pub group_id: Option<i32>,
    pub evolution_type: i32,
    pub name: String,
    pub main_item: EquipFeedItemCount,
    pub gain_item: Option<EquipFeedItemCount>,
    pub needs: Vec<EquipFeedItemCount>,
    pub need_money: Option<i32>,
    pub descs: [String; 3],
    pub remark: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipFeedGrowSlot {
    pub attr_group: i32,
    pub grow_step: i32,
    pub grow_lv_up: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipFeedGrowRow {
    pub id: i32,
    pub name: String,
    pub equip_worth: i32,
    pub slots: Vec<EquipFeedGrowSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipFeedUnlockSlot {
    pub unlock_lv: i32,
    pub attr_group: i32,
    pub attr_lv: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipFeedUnlockRow {
    pub id: i32,
    pub name: String,
    pub equip_worth: i32,
    pub slots: Vec<EquipFeedUnlockSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipFeedExpRow {
    pub id: i32,
    pub name: String,
    pub lv_up_exp: [Option<i32>; 15],
    pub feed_exp_lv: [Option<i32>; 15],
    pub feed_exp_enhance: [Option<i32>; 15],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipFeedAttrGroupRow {
    pub line_id: i32,
    pub name: String,
    pub group_id: i32,
    pub attr_id: Option<i32>,
    pub attr_lv: Option<i32>,
    pub rate: Option<i32>,
    pub attr_worth: Option<i32>,
    pub conflict_group_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommonEnhanceEfFeedRow {
    pub enhance_id: i32,
    pub success_rate: i32,
    pub money_rate: f32,
    pub item_count: i32,
    pub item_gdp: String,
    pub stuff_1_need: Option<i32>,
    pub stuff_1_count: Option<i32>,
    pub stuff_1_gdp: Option<String>,
    pub sample_item_1: Option<String>,
    pub stuff_name_1: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonEnhanceEfResetRow {
    pub enhance_id: i32,
    pub success_rate: i32,
    pub item_count: i32,
    pub item_gdp: String,
    pub stuff_1_need: i32,
    pub stuff_1_count: i32,
    pub stuff_1_gdp: String,
    pub sample_item_1: String,
    pub stuff_name_1: String,
}

pub type CommonEnhanceEfResetGrowRow = CommonEnhanceEfResetRow;
pub type CommonEnhanceEfResetUnlockRow = CommonEnhanceEfResetRow;

/// Read-only catalog of all 8 `\settings\item\equip_feed\*.txt` tables (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §3.1).
#[derive(Debug, Clone, Default)]
pub struct EquipFeedCatalog {
    equip_evolution: Vec<EquipEvolutionRow>,
    grow: Vec<EquipFeedGrowRow>,
    unlock: Vec<EquipFeedUnlockRow>,
    exp: Vec<EquipFeedExpRow>,
    attr_group: Vec<EquipFeedAttrGroupRow>,
    common_enhance_ef_feed: Vec<CommonEnhanceEfFeedRow>,
    common_enhance_ef_reset_grow: Vec<CommonEnhanceEfResetGrowRow>,
    common_enhance_ef_reset_unlock: Vec<CommonEnhanceEfResetUnlockRow>,
}

impl EquipFeedCatalog {
    /// Loads all 8 `equip_feed` tables via `load_tab_bytes_from_vfs` (handles AES-256-CBC).
    /// Missing files and `common_enhance_ef_reset_grow.txt`'s 3-byte `FF FE 45` stub yield empty vecs; schema errors return `Err`.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, EquipFeedCatalogError> {
        let mut c = Self::default();
        if let Some(b) = load_optional(vfs, EQUIP_EVOLUTION_TAB_PATH)? {
            c.equip_evolution = parse_equip_evolution(&b, EQUIP_EVOLUTION_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, EQUIP_FEED_GROW_TAB_PATH)? {
            c.grow = parse_equip_feed_grow(&b, EQUIP_FEED_GROW_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, EQUIP_FEED_UNLOCK_TAB_PATH)? {
            c.unlock = parse_equip_feed_unlock(&b, EQUIP_FEED_UNLOCK_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, EQUIP_FEED_EXP_TAB_PATH)? {
            c.exp = parse_equip_feed_exp(&b, EQUIP_FEED_EXP_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, EQUIP_FEED_ATTR_GROUP_TAB_PATH)? {
            c.attr_group = parse_equip_feed_attr_group(&b, EQUIP_FEED_ATTR_GROUP_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, COMMON_ENHANCE_EF_FEED_TAB_PATH)? {
            c.common_enhance_ef_feed =
                parse_common_enhance_ef_feed(&b, COMMON_ENHANCE_EF_FEED_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH)? {
            c.common_enhance_ef_reset_grow =
                parse_common_enhance_ef_reset(&b, COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH, true)?;
        }
        if let Some(b) = load_optional(vfs, COMMON_ENHANCE_EF_RESET_UNLOCK_TAB_PATH)? {
            c.common_enhance_ef_reset_unlock =
                parse_common_enhance_ef_reset(&b, COMMON_ENHANCE_EF_RESET_UNLOCK_TAB_PATH, false)?;
        }
        Ok(c)
    }

    pub fn equip_evolution(&self) -> &[EquipEvolutionRow] {
        &self.equip_evolution
    }

    pub fn grow(&self) -> &[EquipFeedGrowRow] {
        &self.grow
    }

    pub fn unlock(&self) -> &[EquipFeedUnlockRow] {
        &self.unlock
    }

    pub fn exp(&self) -> &[EquipFeedExpRow] {
        &self.exp
    }

    pub fn attr_group(&self) -> &[EquipFeedAttrGroupRow] {
        &self.attr_group
    }

    pub fn common_enhance_ef_feed(&self) -> &[CommonEnhanceEfFeedRow] {
        &self.common_enhance_ef_feed
    }

    pub fn common_enhance_ef_reset_grow(&self) -> &[CommonEnhanceEfResetGrowRow] {
        &self.common_enhance_ef_reset_grow
    }

    pub fn common_enhance_ef_reset_unlock(&self) -> &[CommonEnhanceEfResetUnlockRow] {
        &self.common_enhance_ef_reset_unlock
    }
}

fn load_optional(vfs: &Vfs, path: &'static str) -> Result<Option<Vec<u8>>, EquipFeedCatalogError> {
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(EquipFeedCatalogError::Table { path, source }),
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

fn cell_f32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<f32> {
    let b = cell_opt(row, map, col).filter(|c| !c.is_empty())?;
    std::str::from_utf8(b).ok()?.parse::<f32>().ok()
}

fn cell_str_tcvn3(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| tcvn3_to_utf8(b).trim().to_string())
        .unwrap_or_default()
}

fn cell_opt_str_tcvn3(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<String> {
    let b = cell_opt(row, map, col).filter(|c| !c.is_empty())?;
    let s = tcvn3_to_utf8(b).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn is_unuse_row(row: &[&[u8]]) -> bool {
    row.first()
        .map(|c| c.trim_ascii())
        .is_some_and(|c| c.len() >= 5 && c[..5].eq_ignore_ascii_case(b"unuse"))
}

// Shipped update_c.pak contains a 3-byte UTF-16LE stub (`FF FE 45`) instead of a TSV table.
fn is_reset_grow_stub(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() <= 4
}

fn parse_header<'a>(
    lines: &mut impl Iterator<Item = Vec<&'a [u8]>>,
    path: &'static str,
    required: &[&str],
) -> Result<HashMap<String, usize>, EquipFeedCatalogError> {
    let header = lines.next().ok_or_else(|| EquipFeedCatalogError::Schema {
        path,
        reason: "missing header row".to_string(),
    })?;
    let map = header_index_map(&header);
    for &col in required {
        if !map.contains_key(col) {
            return Err(EquipFeedCatalogError::Schema {
                path,
                reason: format!("missing required column '{col}'"),
            });
        }
    }
    Ok(map)
}

fn parse_gdpn(
    row: &[&[u8]],
    map: &HashMap<String, usize>,
    prefix: &str,
) -> Option<EquipFeedItemCount> {
    let genre = cell_i32(row, map, &format!("{prefix}G"))?;
    let detail = cell_i32(row, map, &format!("{prefix}D"))?;
    let particular = cell_i32(row, map, &format!("{prefix}P"))?;
    let count = cell_i32(row, map, &format!("{prefix}N"))?;
    Some(EquipFeedItemCount {
        genre,
        detail,
        particular,
        count,
    })
}

fn parse_equip_evolution(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<EquipEvolutionRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &["LineId", "Type", "MainG", "MainD", "MainP", "MainN"],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(line_id) = cell_i32(&row, &map, "LineId") else {
            continue;
        };
        let Some(main_item) = parse_gdpn(&row, &map, "Main") else {
            continue;
        };
        let mut needs = Vec::new();
        for i in 1..=5 {
            if let Some(need) = parse_gdpn(&row, &map, &format!("Need{i}")) {
                needs.push(need);
            }
        }
        rows.push(EquipEvolutionRow {
            line_id,
            group_id: cell_i32(&row, &map, "GroupId"),
            evolution_type: cell_i32(&row, &map, "Type").unwrap_or(0),
            name: cell_str_tcvn3(&row, &map, "Name"),
            main_item,
            gain_item: parse_gdpn(&row, &map, "Gain"),
            needs,
            need_money: cell_i32(&row, &map, "NeedMoney"),
            descs: [
                cell_str_tcvn3(&row, &map, "Desc1"),
                cell_str_tcvn3(&row, &map, "Desc2"),
                cell_str_tcvn3(&row, &map, "Desc3"),
            ],
            remark: cell_str_tcvn3(&row, &map, "remark"),
        });
    }
    Ok(rows)
}

fn parse_equip_feed_grow(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<EquipFeedGrowRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["ID", "EquipWorth"])?;
    let mut rows = Vec::new();
    for row in lines {
        if is_unuse_row(&row) {
            continue;
        }
        let Some(id) = cell_i32(&row, &map, "ID") else {
            continue;
        };
        let mut slots = Vec::new();
        for i in 1..=3 {
            if let Some(attr_group) = cell_i32(&row, &map, &format!("AttrGroup{i}")) {
                slots.push(EquipFeedGrowSlot {
                    attr_group,
                    grow_step: cell_i32(&row, &map, &format!("GrowStep{i}")).unwrap_or(0),
                    grow_lv_up: cell_i32(&row, &map, &format!("GrowLvUp{i}")).unwrap_or(0),
                });
            }
        }
        rows.push(EquipFeedGrowRow {
            id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            equip_worth: cell_i32(&row, &map, "EquipWorth").unwrap_or(0),
            slots,
        });
    }
    Ok(rows)
}

fn parse_equip_feed_unlock(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<EquipFeedUnlockRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["ID", "EquipWorth"])?;
    let mut rows = Vec::new();
    for row in lines {
        if is_unuse_row(&row) {
            continue;
        }
        let Some(id) = cell_i32(&row, &map, "ID") else {
            continue;
        };
        let mut slots = Vec::new();
        for i in 1..=3 {
            if let Some(unlock_lv) = cell_i32(&row, &map, &format!("UnlockLv{i}")) {
                slots.push(EquipFeedUnlockSlot {
                    unlock_lv,
                    attr_group: cell_i32(&row, &map, &format!("AttrGroup{i}")).unwrap_or(0),
                    attr_lv: cell_i32(&row, &map, &format!("AttrLv{i}")).unwrap_or(0),
                });
            }
        }
        rows.push(EquipFeedUnlockRow {
            id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            equip_worth: cell_i32(&row, &map, "EquipWorth").unwrap_or(0),
            slots,
        });
    }
    Ok(rows)
}

fn parse_equip_feed_exp(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<EquipFeedExpRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["ID", "LvUpExp1"])?;
    let mut rows = Vec::new();
    for row in lines {
        if is_unuse_row(&row) {
            continue;
        }
        let Some(id) = cell_i32(&row, &map, "ID") else {
            continue;
        };
        rows.push(EquipFeedExpRow {
            id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            lv_up_exp: std::array::from_fn(|i| cell_i32(&row, &map, &format!("LvUpExp{}", i + 1))),
            feed_exp_lv: std::array::from_fn(|i| {
                cell_i32(&row, &map, &format!("FeedExpLv{}", i + 1))
            }),
            feed_exp_enhance: std::array::from_fn(|i| {
                cell_i32(&row, &map, &format!("FeedExpEnhance{}", i + 1))
            }),
        });
    }
    Ok(rows)
}

fn parse_equip_feed_attr_group(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<EquipFeedAttrGroupRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["LineId", "GroupID"])?;
    let mut rows = Vec::new();
    for row in lines {
        if is_unuse_row(&row) {
            continue;
        }
        let Some(line_id) = cell_i32(&row, &map, "LineId") else {
            continue;
        };
        let group_id = cell_i32(&row, &map, "GroupID").unwrap_or(0);
        rows.push(EquipFeedAttrGroupRow {
            line_id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            group_id,
            attr_id: cell_i32(&row, &map, "AttrId"),
            attr_lv: cell_i32(&row, &map, "AttrLv"),
            rate: cell_i32(&row, &map, "Rate"),
            attr_worth: cell_i32(&row, &map, "AttrWorth"),
            conflict_group_id: cell_i32(&row, &map, "ConflictGroupID"),
        });
    }
    Ok(rows)
}

fn parse_common_enhance_ef_feed(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<CommonEnhanceEfFeedRow>, EquipFeedCatalogError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["EnhanceID", "SuccessRate", "Item_GDP"])?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(enhance_id) = cell_i32(&row, &map, "EnhanceID") else {
            continue;
        };
        rows.push(CommonEnhanceEfFeedRow {
            enhance_id,
            success_rate: cell_i32(&row, &map, "SuccessRate").unwrap_or(0),
            money_rate: cell_f32(&row, &map, "MoneyRate").unwrap_or(0.0),
            item_count: cell_i32(&row, &map, "Item_Count").unwrap_or(0),
            item_gdp: cell_str_tcvn3(&row, &map, "Item_GDP"),
            stuff_1_need: cell_i32(&row, &map, "Stuff_1_Need"),
            stuff_1_count: cell_i32(&row, &map, "Stuff_1_Count"),
            stuff_1_gdp: cell_opt_str_tcvn3(&row, &map, "Stuff_1_GDP"),
            sample_item_1: cell_opt_str_tcvn3(&row, &map, "SampleItem_1"),
            stuff_name_1: cell_str_tcvn3(&row, &map, "StuffName_1"),
        });
    }
    Ok(rows)
}

fn parse_common_enhance_ef_reset(
    bytes: &[u8],
    path: &'static str,
    allow_stub: bool,
) -> Result<Vec<CommonEnhanceEfResetRow>, EquipFeedCatalogError> {
    if allow_stub && is_reset_grow_stub(bytes) {
        return Ok(Vec::new());
    }
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["EnhanceID", "SuccessRate", "Item_GDP"])?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(enhance_id) = cell_i32(&row, &map, "EnhanceID") else {
            continue;
        };
        rows.push(CommonEnhanceEfResetRow {
            enhance_id,
            success_rate: cell_i32(&row, &map, "SuccessRate").unwrap_or(0),
            item_count: cell_i32(&row, &map, "Item_Count").unwrap_or(0),
            item_gdp: cell_str_tcvn3(&row, &map, "Item_GDP"),
            stuff_1_need: cell_i32(&row, &map, "Stuff_1_Need").unwrap_or(0),
            stuff_1_count: cell_i32(&row, &map, "Stuff_1_Count").unwrap_or(0),
            stuff_1_gdp: cell_str_tcvn3(&row, &map, "Stuff_1_GDP"),
            sample_item_1: cell_str_tcvn3(&row, &map, "SampleItem_1"),
            stuff_name_1: cell_str_tcvn3(&row, &map, "StuffName_1"),
        });
    }
    Ok(rows)
}
