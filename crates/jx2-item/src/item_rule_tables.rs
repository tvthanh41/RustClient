use std::collections::{BTreeMap, HashMap};

use jx2_data::{
    decode_text_with, load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError, IniDocument, TextEncoding,
};
use jx2_vfs::Vfs;

/// `\settings\item\*` display/rule paths (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §3.2).
pub const ABRADE_RATE_INI_PATH: &str = r"\settings\item\abrade_rate.ini"; // 0x0087462c
pub const ADDENDA_SFX_TAB_PATH: &str = r"\settings\item\addendasfx.txt"; // unanchored in R-07
pub const BOOK_APPENDIX_TAB_PATH: &str = r"\settings\item\book_appendix.txt"; // unanchored in R-07
pub const FU_INFO_TAB_PATH: &str = r"\settings\item\fu_info.txt"; // unanchored in R-07
pub const ITEM_ATTR_MATCH_TAB_PATH: &str = r"\settings\item\item_attr_match.txt"; // 0x008765b0
pub const ITEM_EFFECT_TAB_PATH: &str = r"\settings\item\item_effect.txt"; // 0x0086143c
pub const ITEM_EXTEND_DISPLAY_TAB_PATH: &str = r"\settings\item\item_extend_display.txt"; // unanchored in R-07
pub const ITEM_INHESION_ATTR_TAB_PATH: &str = r"\settings\item\item_inhesion_attr.txt"; // 0x008764ac (AES)
pub const ITEM_KNIFE_STONE_TAB_PATH: &str = r"\settings\item\item_knife_stone.txt"; // 0x008777b2
pub const ITEM_SETTING_INI_PATH: &str = r"\settings\item\item_setting.ini"; // 0x0087490c
pub const ITEMATTR_EXT_TAB_PATH: &str = r"\settings\item\itemattr_ext.txt"; // 0x00874ae4
pub const ITEMVALUE_TAB_PATH: &str = r"\settings\item\itemvalue.txt"; // 0x00874aa0

#[derive(Debug, thiserror::Error)]
pub enum ItemRuleTablesError {
    #[error("cannot load item rule table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("invalid schema in {path}: {reason}")]
    Schema { path: &'static str, reason: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbradeRateConfig {
    pub item_price_scale: i32,
    pub magic_price_scale: i32,
    pub warning_baseline: i32,
    pub attack: BTreeMap<String, i32>,
    pub defend: BTreeMap<String, i32>,
    pub move_rates: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddendaSfxRow {
    pub addenda_id: i32,
    pub attr: String,
    pub sfx_id: i32,
    pub sfx_pos: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookAppendixAttrSlot {
    pub item_attr: i32,
    pub rate: String,
    pub need_exp: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookAppendixRow {
    pub appendix_id: i32,
    pub route: i32,
    pub slots: Vec<BookAppendixAttrSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuInfoRow {
    pub name: String,
    pub detail_type: i32,
    pub map_id: i32,
    pub revive_pos_idx: i32,
    pub be_fight_state: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemAttrMatchRow {
    pub attr_id: i32,
    pub filters: [Vec<i32>; 4],
    pub extra: Option<i32>,
    pub extra_list: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemEffectRow {
    pub id: i32,
    pub effect_path: String,
    pub effect_type: Option<i32>,
    pub size: String,
    pub offset: String,
    pub color: String,
    pub frame: Option<i32>,
    pub loop_flag: Option<i32>,
    pub remark: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemExtendDisplayRow {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub item_color: String,
    pub item_effect: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemInhesionAttrSlot {
    pub attr_id: i32,
    pub attr_lv: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInhesionAttrRow {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub attrs: Vec<ItemInhesionAttrSlot>,
    pub color: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemKnifeStoneRow {
    pub enhance_level: i32,
    pub need_item_gene: i32,
    pub need_item_sub: i32,
    pub need_item_detail: i32,
    pub need_item_num: i32,
    pub need_money: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemRuleItemSpec {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub count: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemSettingConfig {
    pub attribute_area: i32,
    pub green: i32,
    pub purple: i32,
    pub no_dec_repair: Option<ItemRuleItemSpec>,
    pub inc_repair: Option<ItemRuleItemSpec>,
    pub inc_repair_1: Option<ItemRuleItemSpec>,
    pub destroy_repair: Option<ItemRuleItemSpec>,
    pub wave_rate: i32,
    pub bagua_compose_rate: i32,
    pub attr_transform_rate: i32,
    pub bagua_depose_rate: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemAttrExtRow {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub desc: String,
    pub attr_xiuwei: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemValueRow {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
    pub value: i32,
    pub value_max: i32,
}

/// Read-only catalog of 12 `\settings\item\*` display/rule tables (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §3.2; excludes the surface table per `TASK-14-01-02`).
#[derive(Debug, Clone, Default)]
pub struct ItemRuleTables {
    abrade_rate: Option<AbradeRateConfig>,
    addenda_sfx: Vec<AddendaSfxRow>,
    book_appendix: Vec<BookAppendixRow>,
    fu_info: Vec<FuInfoRow>,
    item_attr_match: Vec<ItemAttrMatchRow>,
    item_effect: Vec<ItemEffectRow>,
    item_extend_display: Vec<ItemExtendDisplayRow>,
    item_inhesion_attr: Vec<ItemInhesionAttrRow>,
    item_knife_stone: Vec<ItemKnifeStoneRow>,
    item_setting: Option<ItemSettingConfig>,
    itemattr_ext: Vec<ItemAttrExtRow>,
    itemvalue: Vec<ItemValueRow>,
}

impl ItemRuleTables {
    /// Loads all 12 tables via `load_tab_bytes_from_vfs` (handles AES-256-CBC for `item_inhesion_attr.txt`).
    /// Missing files yield `None` / empty vecs; schema or INI parse errors return `Err`.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ItemRuleTablesError> {
        let mut t = Self::default();
        if let Some(b) = load_optional(vfs, ABRADE_RATE_INI_PATH)? {
            t.abrade_rate = Some(parse_abrade_rate(&b, ABRADE_RATE_INI_PATH)?);
        }
        if let Some(b) = load_optional(vfs, ADDENDA_SFX_TAB_PATH)? {
            t.addenda_sfx = parse_addenda_sfx(&b, ADDENDA_SFX_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, BOOK_APPENDIX_TAB_PATH)? {
            t.book_appendix = parse_book_appendix(&b, BOOK_APPENDIX_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, FU_INFO_TAB_PATH)? {
            t.fu_info = parse_fu_info(&b, FU_INFO_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_ATTR_MATCH_TAB_PATH)? {
            t.item_attr_match = parse_item_attr_match(&b, ITEM_ATTR_MATCH_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_EFFECT_TAB_PATH)? {
            t.item_effect = parse_item_effect(&b, ITEM_EFFECT_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_EXTEND_DISPLAY_TAB_PATH)? {
            t.item_extend_display = parse_item_extend_display(&b, ITEM_EXTEND_DISPLAY_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_INHESION_ATTR_TAB_PATH)? {
            t.item_inhesion_attr = parse_item_inhesion_attr(&b, ITEM_INHESION_ATTR_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_KNIFE_STONE_TAB_PATH)? {
            t.item_knife_stone = parse_item_knife_stone(&b, ITEM_KNIFE_STONE_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEM_SETTING_INI_PATH)? {
            t.item_setting = Some(parse_item_setting(&b, ITEM_SETTING_INI_PATH)?);
        }
        if let Some(b) = load_optional(vfs, ITEMATTR_EXT_TAB_PATH)? {
            t.itemattr_ext = parse_itemattr_ext(&b, ITEMATTR_EXT_TAB_PATH)?;
        }
        if let Some(b) = load_optional(vfs, ITEMVALUE_TAB_PATH)? {
            t.itemvalue = parse_itemvalue(&b, ITEMVALUE_TAB_PATH)?;
        }
        Ok(t)
    }

    pub fn abrade_rate(&self) -> Option<&AbradeRateConfig> {
        self.abrade_rate.as_ref()
    }

    pub fn addenda_sfx(&self) -> &[AddendaSfxRow] {
        &self.addenda_sfx
    }

    pub fn book_appendix(&self) -> &[BookAppendixRow] {
        &self.book_appendix
    }

    pub fn fu_info(&self) -> &[FuInfoRow] {
        &self.fu_info
    }

    pub fn item_attr_match(&self) -> &[ItemAttrMatchRow] {
        &self.item_attr_match
    }

    pub fn item_effect(&self) -> &[ItemEffectRow] {
        &self.item_effect
    }

    pub fn item_extend_display(&self) -> &[ItemExtendDisplayRow] {
        &self.item_extend_display
    }

    pub fn item_inhesion_attr(&self) -> &[ItemInhesionAttrRow] {
        &self.item_inhesion_attr
    }

    pub fn item_knife_stone(&self) -> &[ItemKnifeStoneRow] {
        &self.item_knife_stone
    }

    pub fn item_setting(&self) -> Option<&ItemSettingConfig> {
        self.item_setting.as_ref()
    }

    pub fn itemattr_ext(&self) -> &[ItemAttrExtRow] {
        &self.itemattr_ext
    }

    pub fn itemvalue(&self) -> &[ItemValueRow] {
        &self.itemvalue
    }
}

fn load_optional(vfs: &Vfs, path: &'static str) -> Result<Option<Vec<u8>>, ItemRuleTablesError> {
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(ItemRuleTablesError::Table { path, source }),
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

fn parse_header<'a>(
    lines: &mut impl Iterator<Item = Vec<&'a [u8]>>,
    path: &'static str,
    required: &[&str],
) -> Result<HashMap<String, usize>, ItemRuleTablesError> {
    let header = lines.next().ok_or_else(|| ItemRuleTablesError::Schema {
        path,
        reason: "missing header row".to_string(),
    })?;
    let map = header_index_map(&header);
    for &col in required {
        if !map.contains_key(col) {
            return Err(ItemRuleTablesError::Schema {
                path,
                reason: format!("missing required column '{col}'"),
            });
        }
    }
    Ok(map)
}

fn cell_opt<'a>(row: &'a [&'a [u8]], map: &HashMap<String, usize>, col: &str) -> Option<&'a [u8]> {
    let idx = *map.get(col)?;
    row.get(idx).copied().map(<[u8]>::trim_ascii)
}

fn cell_i32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<i32> {
    let b = cell_opt(row, map, col).filter(|c| !c.is_empty())?;
    std::str::from_utf8(b).ok()?.parse::<i32>().ok()
}

fn cell_str_tcvn3(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| tcvn3_to_utf8(b).trim().to_string())
        .unwrap_or_default()
}

fn cell_str_gbk(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| decode_text_with(b, TextEncoding::Gbk).trim().to_string())
        .unwrap_or_default()
}

fn pos_opt<'a>(row: &'a [&'a [u8]], idx: usize) -> Option<&'a [u8]> {
    row.get(idx).copied().map(<[u8]>::trim_ascii)
}

fn pos_i32(row: &[&[u8]], idx: usize) -> Option<i32> {
    let b = pos_opt(row, idx).filter(|c| !c.is_empty())?;
    std::str::from_utf8(b).ok()?.parse::<i32>().ok()
}

fn pos_opt_str_tcvn3(row: &[&[u8]], idx: usize) -> Option<String> {
    let b = pos_opt(row, idx).filter(|c| !c.is_empty())?;
    let s = tcvn3_to_utf8(b).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn parse_semicolon_i32s(bytes: &[u8]) -> Vec<i32> {
    let Ok(s) = std::str::from_utf8(bytes.trim_ascii()) else {
        return Vec::new();
    };
    s.split(';')
        .filter_map(|part| {
            let trimmed = part.trim();
            (!trimmed.is_empty()).then(|| trimmed.parse::<i32>().ok())?
        })
        .collect()
}

fn parse_csv_gdpn(s: &str) -> Option<ItemRuleItemSpec> {
    let mut parts = s.split(',').map(str::trim).filter(|p| !p.is_empty());
    let genre = parts.next()?.parse::<i32>().ok()?;
    let detail = parts.next()?.parse::<i32>().ok()?;
    let particular = parts.next()?.parse::<i32>().ok()?;
    let count = parts.next()?.parse::<i32>().ok()?;
    Some(ItemRuleItemSpec {
        genre,
        detail,
        particular,
        count,
    })
}

fn collect_ini_i32_map(doc: &IniDocument, section: &str) -> BTreeMap<String, i32> {
    let mut map = BTreeMap::new();
    if let Some(entries) = doc.section(section) {
        for (k, v) in entries {
            if let Ok(parsed) = v.trim().parse::<i32>() {
                map.insert(k.clone(), parsed);
            }
        }
    }
    map
}

fn parse_abrade_rate(
    bytes: &[u8],
    path: &'static str,
) -> Result<AbradeRateConfig, ItemRuleTablesError> {
    let text = std::str::from_utf8(bytes).map_err(|e| ItemRuleTablesError::Schema {
        path,
        reason: format!("invalid UTF-8: {e}"),
    })?;
    let doc = IniDocument::parse(text).map_err(|e| ItemRuleTablesError::Schema {
        path,
        reason: e.to_string(),
    })?;
    if !doc.has_section("Repair") {
        return Err(ItemRuleTablesError::Schema {
            path,
            reason: "missing required section '[Repair]'".to_string(),
        });
    }
    let item_price_scale =
        doc.get_int("Repair", "ItemPriceScale")
            .ok_or_else(|| ItemRuleTablesError::Schema {
                path,
                reason: "missing required key 'ItemPriceScale' in '[Repair]'".to_string(),
            })?;
    Ok(AbradeRateConfig {
        item_price_scale,
        magic_price_scale: doc.get_int_default("Repair", "MagicPriceScale", 0),
        warning_baseline: doc.get_int_default("Repair", "WarningBaseline", 0),
        attack: collect_ini_i32_map(&doc, "Attack"),
        defend: collect_ini_i32_map(&doc, "Defend"),
        move_rates: collect_ini_i32_map(&doc, "Move"),
    })
}

fn parse_item_setting(
    bytes: &[u8],
    path: &'static str,
) -> Result<ItemSettingConfig, ItemRuleTablesError> {
    let text = decode_text_with(bytes, TextEncoding::Gbk);
    let doc = IniDocument::parse(&text).map_err(|e| ItemRuleTablesError::Schema {
        path,
        reason: e.to_string(),
    })?;
    if !doc.has_section("Attribute") {
        return Err(ItemRuleTablesError::Schema {
            path,
            reason: "missing required section '[Attribute]'".to_string(),
        });
    }
    if !doc.has_section("Repair") {
        return Err(ItemRuleTablesError::Schema {
            path,
            reason: "missing required section '[Repair]'".to_string(),
        });
    }
    Ok(ItemSettingConfig {
        attribute_area: doc.get_int_default("Attribute", "AttributeArea", 0),
        green: doc.get_int_default("Attribute", "Green", 0),
        purple: doc.get_int_default("Attribute", "Purple", 0),
        no_dec_repair: doc.get("Repair", "NoDecRepair").and_then(parse_csv_gdpn),
        inc_repair: doc.get("Repair", "IncRepair").and_then(parse_csv_gdpn),
        inc_repair_1: doc.get("Repair", "IncRepair_1").and_then(parse_csv_gdpn),
        destroy_repair: doc.get("Repair", "DestroyRepair").and_then(parse_csv_gdpn),
        wave_rate: doc.get_int_default("Repair", "WaveRate", 0),
        bagua_compose_rate: doc.get_int_default("Repair", "BaGuaComposeRate", 0),
        attr_transform_rate: doc.get_int_default("Repair", "AttrTransformRate", 0),
        bagua_depose_rate: doc.get_int_default("Repair", "BaGuaDeposeRate", 0),
    })
}

fn parse_addenda_sfx(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<AddendaSfxRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["AddendaId", "Attr", "SfxId", "SfxPos"])?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(addenda_id) = cell_i32(&row, &map, "AddendaId") else {
            continue;
        };
        rows.push(AddendaSfxRow {
            addenda_id,
            attr: cell_str_tcvn3(&row, &map, "Attr"),
            sfx_id: cell_i32(&row, &map, "SfxId").unwrap_or(0),
            sfx_pos: cell_i32(&row, &map, "SfxPos").unwrap_or(0),
        });
    }
    Ok(rows)
}

fn parse_book_appendix(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<BookAppendixRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["AppendixID", "Route"])?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(appendix_id) = cell_i32(&row, &map, "AppendixID") else {
            continue;
        };
        let route = cell_i32(&row, &map, "Route").unwrap_or(0);
        let mut slots = Vec::new();
        for i in 1..=8 {
            let attr_key = format!("ItemAttr{i}");
            let Some(item_attr) = cell_i32(&row, &map, &attr_key) else {
                continue;
            };
            let rate = cell_str_tcvn3(&row, &map, &format!("Rate{i}"));
            let need_exp = cell_i32(&row, &map, &format!("NeedExp{i}")).unwrap_or(0);
            slots.push(BookAppendixAttrSlot {
                item_attr,
                rate,
                need_exp,
            });
        }
        rows.push(BookAppendixRow {
            appendix_id,
            route,
            slots,
        });
    }
    Ok(rows)
}

fn parse_fu_info(bytes: &[u8], path: &'static str) -> Result<Vec<FuInfoRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &[
            "Name",
            "DetailType",
            "MapId",
            "RevivePosIdx",
            "BeFightState",
        ],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(detail_type) = cell_i32(&row, &map, "DetailType") else {
            continue;
        };
        rows.push(FuInfoRow {
            name: cell_str_tcvn3(&row, &map, "Name"),
            detail_type,
            map_id: cell_i32(&row, &map, "MapId").unwrap_or(0),
            revive_pos_idx: cell_i32(&row, &map, "RevivePosIdx").unwrap_or(0),
            be_fight_state: cell_i32(&row, &map, "BeFightState").unwrap_or(0) != 0,
        });
    }
    Ok(rows)
}

fn parse_item_attr_match(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemAttrMatchRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let header = lines.next().ok_or_else(|| ItemRuleTablesError::Schema {
        path,
        reason: "missing header row".to_string(),
    })?;
    if header.len() < 7 {
        return Err(ItemRuleTablesError::Schema {
            path,
            reason: format!("expected at least 7 header columns, got {}", header.len()),
        });
    }
    let mut rows = Vec::new();
    for row in lines {
        let Some(attr_id) = pos_i32(&row, 0) else {
            continue;
        };
        let filters = std::array::from_fn(|i| {
            pos_opt(&row, i + 1)
                .map(parse_semicolon_i32s)
                .unwrap_or_default()
        });
        let extra = pos_i32(&row, 5);
        let extra_list = pos_opt(&row, 6)
            .map(parse_semicolon_i32s)
            .unwrap_or_default();
        rows.push(ItemAttrMatchRow {
            attr_id,
            filters,
            extra,
            extra_list,
        });
    }
    Ok(rows)
}

fn parse_item_effect(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemEffectRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(&mut lines, path, &["ID", "EFFECT_PATH"])?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(id) = cell_i32(&row, &map, "ID") else {
            continue;
        };
        rows.push(ItemEffectRow {
            id,
            effect_path: cell_str_gbk(&row, &map, "EFFECT_PATH"),
            effect_type: cell_i32(&row, &map, "EFFECT_TYPE"),
            size: cell_str_tcvn3(&row, &map, "SIZE"),
            offset: cell_str_tcvn3(&row, &map, "OFFSET"),
            color: cell_str_tcvn3(&row, &map, "COLOR"),
            frame: cell_i32(&row, &map, "FRAME"),
            loop_flag: cell_i32(&row, &map, "LOOP"),
            remark: cell_str_gbk(&row, &map, "REMARK"),
        });
    }
    Ok(rows)
}

fn parse_item_extend_display(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemExtendDisplayRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &["G", "D", "P", "ITEM_COLOR", "ITEM_EFFECT"],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(genre) = cell_i32(&row, &map, "G") else {
            continue;
        };
        let Some(detail) = cell_i32(&row, &map, "D") else {
            continue;
        };
        let Some(particular) = cell_i32(&row, &map, "P") else {
            continue;
        };
        rows.push(ItemExtendDisplayRow {
            genre,
            detail,
            particular,
            item_color: cell_str_tcvn3(&row, &map, "ITEM_COLOR"),
            item_effect: cell_i32(&row, &map, "ITEM_EFFECT").unwrap_or(0),
        });
    }
    Ok(rows)
}

fn parse_item_inhesion_attr(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemInhesionAttrRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let header = lines.next().ok_or_else(|| ItemRuleTablesError::Schema {
        path,
        reason: "missing header row".to_string(),
    })?;
    if header.len() < 11 {
        return Err(ItemRuleTablesError::Schema {
            path,
            reason: format!("expected at least 11 header columns, got {}", header.len()),
        });
    }
    let mut rows = Vec::new();
    for row in lines {
        let Some(genre) = pos_i32(&row, 0) else {
            continue;
        };
        let Some(detail) = pos_i32(&row, 1) else {
            continue;
        };
        let Some(particular) = pos_i32(&row, 2) else {
            continue;
        };
        let mut attrs = Vec::new();
        for &(id_col, lv_col) in &[(3usize, 4usize), (5, 6), (7, 8)] {
            if let Some(attr_id) = pos_i32(&row, id_col) {
                let attr_lv = pos_i32(&row, lv_col).unwrap_or(0);
                attrs.push(ItemInhesionAttrSlot { attr_id, attr_lv });
            }
        }
        rows.push(ItemInhesionAttrRow {
            genre,
            detail,
            particular,
            attrs,
            color: pos_opt_str_tcvn3(&row, 9),
            remark: pos_opt_str_tcvn3(&row, 10),
        });
    }
    Ok(rows)
}

fn parse_item_knife_stone(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemKnifeStoneRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &[
            "EnhanceLevel",
            "NeedItemGene",
            "NeedItemSub",
            "NeedItemDetail",
            "NeedItemNum",
            "NeedMoney",
        ],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(enhance_level) = cell_i32(&row, &map, "EnhanceLevel") else {
            continue;
        };
        rows.push(ItemKnifeStoneRow {
            enhance_level,
            need_item_gene: cell_i32(&row, &map, "NeedItemGene").unwrap_or(0),
            need_item_sub: cell_i32(&row, &map, "NeedItemSub").unwrap_or(0),
            need_item_detail: cell_i32(&row, &map, "NeedItemDetail").unwrap_or(0),
            need_item_num: cell_i32(&row, &map, "NeedItemNum").unwrap_or(0),
            need_money: cell_i32(&row, &map, "NeedMoney").unwrap_or(0),
        });
    }
    Ok(rows)
}

fn parse_itemattr_ext(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemAttrExtRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &["Genre", "Detail", "Particular", "ATTR_XIUWEI"],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(genre) = cell_i32(&row, &map, "Genre") else {
            continue;
        };
        let Some(detail) = cell_i32(&row, &map, "Detail") else {
            continue;
        };
        let Some(particular) = cell_i32(&row, &map, "Particular") else {
            continue;
        };
        rows.push(ItemAttrExtRow {
            genre,
            detail,
            particular,
            desc: cell_str_tcvn3(&row, &map, "Desc"),
            attr_xiuwei: cell_i32(&row, &map, "ATTR_XIUWEI").unwrap_or(0),
        });
    }
    Ok(rows)
}

fn parse_itemvalue(
    bytes: &[u8],
    path: &'static str,
) -> Result<Vec<ItemValueRow>, ItemRuleTablesError> {
    let mut lines = split_tsv_lines(bytes);
    let map = parse_header(
        &mut lines,
        path,
        &["Genre", "Detail", "Particular", "Value", "ValueMax"],
    )?;
    let mut rows = Vec::new();
    for row in lines {
        let Some(genre) = cell_i32(&row, &map, "Genre") else {
            continue;
        };
        let Some(detail) = cell_i32(&row, &map, "Detail") else {
            continue;
        };
        let Some(particular) = cell_i32(&row, &map, "Particular") else {
            continue;
        };
        rows.push(ItemValueRow {
            genre,
            detail,
            particular,
            value: cell_i32(&row, &map, "Value").unwrap_or(0),
            value_max: cell_i32(&row, &map, "ValueMax").unwrap_or(0),
        });
    }
    Ok(rows)
}
