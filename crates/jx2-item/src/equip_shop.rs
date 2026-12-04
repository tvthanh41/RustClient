use std::collections::HashMap;
use std::path::Path;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;

use crate::ItemKey;

/// Virtual path to the equipment shop index (`g_FileNameHash = 0xdac15156`).
pub const EQUIP_SHOP_TAB_PATH: &str = r"\settings\item\equip_shop\equip_shop.txt";

/// Virtual path to the equipment shop goods table (`g_FileNameHash = 0x8a31ed02`).
pub const EQUIP_SHOP_GOODS_TAB_PATH: &str = r"\settings\item\equip_shop\equip_shop_goods.txt";

/// Virtual path to the equipment shop exchange table (`g_FileNameHash = 0x2bdf6c67`).
pub const EQUIP_SHOP_EXCHANGE_TAB_PATH: &str = r"\settings\item\equip_shop\equip_shop_exchange.txt";

/// Errors returned when loading or parsing `equip_shop*.txt` catalogs.
#[derive(Debug, thiserror::Error)]
pub enum EquipShopCatalogError {
    #[error("cannot load equip shop table {path}: {source}")]
    Table {
        path: String,
        #[source]
        source: DataError,
    },
    #[error("cannot read equip shop table file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid equip shop catalog {path}:{line} ({reason})")]
    Row {
        path: String,
        line: usize,
        reason: String,
    },
}

/// Semicolon-separated `(genre;detail;particular;count)` item specification used by
/// `AwrdItem` and `CostItem_0..4` in `equip_shop_goods.txt` / `equip_shop_exchange.txt`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipShopItemSpec {
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub count: u32,
}

impl EquipShopItemSpec {
    #[must_use]
    pub const fn item_key(&self) -> ItemKey {
        ItemKey {
            genre: self.genre,
            detail: self.detail,
            particular: self.particular,
        }
    }
}

/// Virtual-currency cost entry parsed from `CostVMoney_0..2` (`type;amount`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipShopVMoneyCost {
    pub money_type: u32,
    pub amount: u32,
}

/// One row from `\settings\item\equip_shop\equip_shop_exchange.txt`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EquipShopExchange {
    pub id: u16,
    pub title: String,
    pub limit_desc: String,
    pub batch_num: u16,
    pub cost_items: Vec<EquipShopItemSpec>,
    pub cost_vmoneys: Vec<EquipShopVMoneyCost>,
    pub cost_task_value: Option<String>,
}

/// One row from `\settings\item\equip_shop\equip_shop_goods.txt`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EquipShopGood {
    pub id: u32,
    pub title: String,
    pub award_item: Option<EquipShopItemSpec>,
    pub exchange_mode_ids: Vec<u16>,
    pub time_limit_hours: u32,
}

/// One shop row from `\settings\item\equip_shop\equip_shop.txt`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EquipShopDef {
    pub id: u32,
    pub remark: String,
    pub good_ids: Vec<u32>,
}

/// Client-side `KUiEquipShop` catalog loaded from `equip_shop.txt`, `equip_shop_goods.txt`,
/// and `equip_shop_exchange.txt` via the VFS/AES tab loader.
///
/// See `docs/evidence/storage-merchant-screen-contract.md` Addendum (2026-12-04).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EquipShopCatalog {
    shops: HashMap<u32, EquipShopDef>,
    goods: HashMap<u32, EquipShopGood>,
    exchanges: HashMap<u16, EquipShopExchange>,
}

impl EquipShopCatalog {
    /// Loads all three `equip_shop*.txt` tables from `Vfs` (supporting both plain TSV and
    /// `update_c.pak` AES-256-CBC encrypted tables via `xx_config.ini`).
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, EquipShopCatalogError> {
        let shop_bytes = load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_TAB_PATH).map_err(|source| {
            EquipShopCatalogError::Table {
                path: EQUIP_SHOP_TAB_PATH.to_owned(),
                source,
            }
        })?;
        let goods_bytes =
            load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_GOODS_TAB_PATH).map_err(|source| {
                EquipShopCatalogError::Table {
                    path: EQUIP_SHOP_GOODS_TAB_PATH.to_owned(),
                    source,
                }
            })?;
        let exchange_bytes =
            load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_EXCHANGE_TAB_PATH).map_err(|source| {
                EquipShopCatalogError::Table {
                    path: EQUIP_SHOP_EXCHANGE_TAB_PATH.to_owned(),
                    source,
                }
            })?;
        Self::from_bytes(&shop_bytes, &goods_bytes, &exchange_bytes)
    }

    /// Loads `EquipShopCatalog` from `Vfs`, returning `Ok(None)` when any table is absent.
    pub fn from_vfs_optional(vfs: &Vfs) -> Result<Option<Self>, EquipShopCatalogError> {
        let shop_bytes = match load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_TAB_PATH) {
            Ok(bytes) => bytes,
            Err(DataError::FileNotFound(_)) => return Ok(None),
            Err(source) => {
                return Err(EquipShopCatalogError::Table {
                    path: EQUIP_SHOP_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        let goods_bytes = match load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_GOODS_TAB_PATH) {
            Ok(bytes) => bytes,
            Err(DataError::FileNotFound(_)) => return Ok(None),
            Err(source) => {
                return Err(EquipShopCatalogError::Table {
                    path: EQUIP_SHOP_GOODS_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        let exchange_bytes = match load_tab_bytes_from_vfs(vfs, EQUIP_SHOP_EXCHANGE_TAB_PATH) {
            Ok(bytes) => bytes,
            Err(DataError::FileNotFound(_)) => return Ok(None),
            Err(source) => {
                return Err(EquipShopCatalogError::Table {
                    path: EQUIP_SHOP_EXCHANGE_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        Self::from_bytes(&shop_bytes, &goods_bytes, &exchange_bytes).map(Some)
    }

    /// Loads `equip_shop*.txt` from a loose directory (e.g. `settings/item/equip_shop`).
    pub fn from_dir(dir: impl AsRef<Path>) -> Result<Self, EquipShopCatalogError> {
        let root = dir.as_ref();
        Self::from_paths(
            root.join("equip_shop.txt"),
            root.join("equip_shop_goods.txt"),
            root.join("equip_shop_exchange.txt"),
        )
    }

    /// Loads `equip_shop*.txt` from explicit filesystem paths.
    pub fn from_paths(
        shop_path: impl AsRef<Path>,
        goods_path: impl AsRef<Path>,
        exchange_path: impl AsRef<Path>,
    ) -> Result<Self, EquipShopCatalogError> {
        let shop_ref = shop_path.as_ref();
        let goods_ref = goods_path.as_ref();
        let exchange_ref = exchange_path.as_ref();
        let shop_bytes = std::fs::read(shop_ref).map_err(|source| EquipShopCatalogError::Io {
            path: shop_ref.display().to_string(),
            source,
        })?;
        let goods_bytes = std::fs::read(goods_ref).map_err(|source| EquipShopCatalogError::Io {
            path: goods_ref.display().to_string(),
            source,
        })?;
        let exchange_bytes =
            std::fs::read(exchange_ref).map_err(|source| EquipShopCatalogError::Io {
                path: exchange_ref.display().to_string(),
                source,
            })?;
        Self::from_bytes(&shop_bytes, &goods_bytes, &exchange_bytes)
    }

    /// Parses raw TSV bytes for `equip_shop.txt`, `equip_shop_goods.txt`, and `equip_shop_exchange.txt`.
    pub fn from_bytes(
        shop_bytes: &[u8],
        goods_bytes: &[u8],
        exchange_bytes: &[u8],
    ) -> Result<Self, EquipShopCatalogError> {
        let shops = parse_shops_bytes(shop_bytes)?;
        let goods = parse_goods_bytes(goods_bytes)?;
        let exchanges = parse_exchange_bytes(exchange_bytes)?;
        Ok(Self {
            shops,
            goods,
            exchanges,
        })
    }

    #[must_use]
    pub fn shop_count(&self) -> usize {
        self.shops.len()
    }

    #[must_use]
    pub fn goods_count(&self) -> usize {
        self.goods.len()
    }

    #[must_use]
    pub fn exchange_count(&self) -> usize {
        self.exchanges.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shops.is_empty() && self.goods.is_empty() && self.exchanges.is_empty()
    }

    #[must_use]
    pub fn shop(&self, shop_id: u32) -> Option<&EquipShopDef> {
        self.shops.get(&shop_id)
    }

    #[must_use]
    pub fn good(&self, good_id: u32) -> Option<&EquipShopGood> {
        self.goods.get(&good_id)
    }

    #[must_use]
    pub fn exchange(&self, exchange_id: u16) -> Option<&EquipShopExchange> {
        self.exchanges.get(&exchange_id)
    }

    /// Resolves all valid goods listed in `shop_id` in table order.
    #[must_use]
    pub fn shop_goods(&self, shop_id: u32) -> Vec<&EquipShopGood> {
        let Some(shop) = self.shops.get(&shop_id) else {
            return Vec::new();
        };
        shop.good_ids
            .iter()
            .filter_map(|id| self.goods.get(id))
            .collect()
    }

    /// Resolves all valid exchange modes attached to `good_id` in table order.
    #[must_use]
    pub fn good_exchanges(&self, good_id: u32) -> Vec<&EquipShopExchange> {
        let Some(good) = self.goods.get(&good_id) else {
            return Vec::new();
        };
        good.exchange_mode_ids
            .iter()
            .filter_map(|id| self.exchanges.get(id))
            .collect()
    }
}

fn split_tsv_lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = bytes
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .collect();
    if bytes.ends_with(b"\n") {
        let _ = lines.pop();
    }
    lines
}

fn is_ignorable_row(line: &[u8]) -> bool {
    let trimmed = line.trim_ascii();
    trimmed.is_empty() || trimmed.starts_with(b"--") || trimmed.starts_with(b"//")
}

fn build_header_map(header_line: &[u8]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
        let raw = cell.trim_ascii();
        if raw.is_empty() {
            continue;
        }
        let name = String::from_utf8_lossy(raw)
            .trim_start_matches('\u{feff}')
            .to_ascii_lowercase();
        if !name.is_empty() {
            map.entry(name).or_insert(idx);
        }
    }
    map
}

fn parse_u32_opt(cell: Option<&[u8]>) -> Option<u32> {
    let raw = cell?.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    std::str::from_utf8(raw).ok()?.parse::<u32>().ok()
}

fn parse_u16_opt(cell: Option<&[u8]>) -> Option<u16> {
    let raw = cell?.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    std::str::from_utf8(raw).ok()?.parse::<u16>().ok()
}

fn parse_tcvn3_opt(cell: Option<&[u8]>) -> String {
    cell.map(<[u8]>::trim_ascii)
        .filter(|b| !b.is_empty())
        .map(tcvn3_to_utf8)
        .unwrap_or_default()
}

fn parse_item_spec(cell: Option<&[u8]>) -> Option<EquipShopItemSpec> {
    let raw = cell?.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    let text = std::str::from_utf8(raw).ok()?;
    let parts: Vec<&str> = text.split(';').map(str::trim).collect();
    if parts.len() < 3 || parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() {
        return None;
    }
    let genre = parts[0].parse::<u8>().ok()?;
    let detail = parts[1].parse::<u8>().ok()?;
    let particular = parts[2].parse::<u16>().ok()?;
    let count = parts
        .get(3)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    Some(EquipShopItemSpec {
        genre,
        detail,
        particular,
        count,
    })
}

fn parse_vmoney_cost(cell: Option<&[u8]>) -> Option<EquipShopVMoneyCost> {
    let raw = cell?.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    let text = std::str::from_utf8(raw).ok()?;
    let mut parts = text.split(';').map(str::trim);
    let money_type = parts
        .next()
        .filter(|s| !s.is_empty())?
        .parse::<u32>()
        .ok()?;
    let amount = parts
        .next()
        .filter(|s| !s.is_empty())?
        .parse::<u32>()
        .ok()?;
    if amount == 0 {
        return None;
    }
    Some(EquipShopVMoneyCost { money_type, amount })
}

fn parse_exchange_mode_list(cell: Option<&[u8]>) -> Vec<u16> {
    let Some(raw) = cell.map(<[u8]>::trim_ascii).filter(|b| !b.is_empty()) else {
        return Vec::new();
    };
    let Ok(text) = std::str::from_utf8(raw) else {
        return Vec::new();
    };
    text.split(';')
        .filter_map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                return None;
            }
            trimmed.parse::<u16>().ok().filter(|&id| id > 0)
        })
        .collect()
}

fn parse_shops_bytes(bytes: &[u8]) -> Result<HashMap<u32, EquipShopDef>, EquipShopCatalogError> {
    let lines = split_tsv_lines(bytes);
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let headers = build_header_map(lines[0]);
    let id_col = headers
        .get("id")
        .copied()
        .ok_or_else(|| EquipShopCatalogError::Row {
            path: EQUIP_SHOP_TAB_PATH.to_owned(),
            line: 1,
            reason: "missing `ID` column".to_owned(),
        })?;
    let remark_col = headers.get("remark").copied();
    let mut good_cols: Vec<(usize, usize)> = lines[0]
        .split(|&b| b == b'\t')
        .enumerate()
        .filter_map(|(idx, cell)| {
            let name = String::from_utf8_lossy(cell.trim_ascii()).to_ascii_lowercase();
            let suffix = name.strip_prefix("good_")?;
            let order = suffix.parse::<usize>().ok()?;
            Some((order, idx))
        })
        .collect();
    good_cols.sort_unstable_by_key(|&(order, _)| order);

    let mut shops = HashMap::new();
    for line in lines.iter().skip(1) {
        if is_ignorable_row(line) {
            continue;
        }
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id) = parse_u32_opt(cols.get(id_col).copied()) else {
            continue;
        };
        let remark = remark_col
            .map(|c| parse_tcvn3_opt(cols.get(c).copied()))
            .unwrap_or_default();
        let mut good_ids = Vec::new();
        for &(_, col_idx) in &good_cols {
            if let Some(good_id) = parse_u32_opt(cols.get(col_idx).copied()).filter(|&v| v > 0) {
                good_ids.push(good_id);
            }
        }
        shops.insert(
            id,
            EquipShopDef {
                id,
                remark,
                good_ids,
            },
        );
    }
    Ok(shops)
}

fn parse_goods_bytes(bytes: &[u8]) -> Result<HashMap<u32, EquipShopGood>, EquipShopCatalogError> {
    let lines = split_tsv_lines(bytes);
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let headers = build_header_map(lines[0]);
    let id_col = headers
        .get("id")
        .copied()
        .ok_or_else(|| EquipShopCatalogError::Row {
            path: EQUIP_SHOP_GOODS_TAB_PATH.to_owned(),
            line: 1,
            reason: "missing `ID` column".to_owned(),
        })?;
    let title_col = headers.get("title").copied();
    let award_col = headers.get("awrditem").copied();
    let exchange_col = headers.get("exchangemode").copied();
    let time_limit_col = headers.get("timelimithours").copied();

    let mut goods = HashMap::new();
    for line in lines.iter().skip(1) {
        if is_ignorable_row(line) {
            continue;
        }
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id) = parse_u32_opt(cols.get(id_col).copied()).filter(|&v| v > 0) else {
            continue;
        };
        let title = title_col
            .map(|c| parse_tcvn3_opt(cols.get(c).copied()))
            .unwrap_or_default();
        let award_item = award_col.and_then(|c| parse_item_spec(cols.get(c).copied()));
        let exchange_mode_ids = exchange_col
            .map(|c| parse_exchange_mode_list(cols.get(c).copied()))
            .unwrap_or_default();
        let time_limit_hours = time_limit_col
            .and_then(|c| parse_u32_opt(cols.get(c).copied()))
            .unwrap_or(0);
        goods.insert(
            id,
            EquipShopGood {
                id,
                title,
                award_item,
                exchange_mode_ids,
                time_limit_hours,
            },
        );
    }
    Ok(goods)
}

fn parse_exchange_bytes(
    bytes: &[u8],
) -> Result<HashMap<u16, EquipShopExchange>, EquipShopCatalogError> {
    let lines = split_tsv_lines(bytes);
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let headers = build_header_map(lines[0]);
    let id_col = headers
        .get("id")
        .copied()
        .ok_or_else(|| EquipShopCatalogError::Row {
            path: EQUIP_SHOP_EXCHANGE_TAB_PATH.to_owned(),
            line: 1,
            reason: "missing `ID` column".to_owned(),
        })?;
    let title_col = headers.get("title").copied();
    let limit_desc_col = headers.get("limitdesc").copied();
    let batch_num_col = headers.get("batchnum").copied();
    let cost_task_col = headers.get("costtaskvalue_0").copied();
    let cost_item_cols: Vec<usize> = (0..=4)
        .filter_map(|i| headers.get(&format!("costitem_{i}")).copied())
        .collect();
    let cost_vmoney_cols: Vec<usize> = (0..=2)
        .filter_map(|i| headers.get(&format!("costvmoney_{i}")).copied())
        .collect();

    let mut exchanges = HashMap::new();
    for line in lines.iter().skip(1) {
        if is_ignorable_row(line) {
            continue;
        }
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id) = parse_u16_opt(cols.get(id_col).copied()).filter(|&v| v > 0) else {
            continue;
        };
        let title = title_col
            .map(|c| parse_tcvn3_opt(cols.get(c).copied()))
            .unwrap_or_default();
        let limit_desc = limit_desc_col
            .map(|c| parse_tcvn3_opt(cols.get(c).copied()))
            .unwrap_or_default();
        let batch_num = batch_num_col
            .and_then(|c| parse_u16_opt(cols.get(c).copied()))
            .filter(|&v| v > 0)
            .unwrap_or(1);
        let cost_items = cost_item_cols
            .iter()
            .filter_map(|&c| parse_item_spec(cols.get(c).copied()))
            .collect();
        let cost_vmoneys = cost_vmoney_cols
            .iter()
            .filter_map(|&c| parse_vmoney_cost(cols.get(c).copied()))
            .collect();
        let cost_task_value = cost_task_col
            .and_then(|c| cols.get(c).copied())
            .map(<[u8]>::trim_ascii)
            .filter(|b| !b.is_empty())
            .map(tcvn3_to_utf8);

        exchanges.insert(
            id,
            EquipShopExchange {
                id,
                title,
                limit_desc,
                batch_num,
                cost_items,
                cost_vmoneys,
                cost_task_value,
            },
        );
    }
    Ok(exchanges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_data::aes_tab::{
        default_client_tab_aes_key, encode_hex_aes256_cbc, XX_CONFIG_VIRTUAL_PATH,
    };
    use jx2_vfs::{FindFileMode, VirtualFileSystem};

    #[test]
    fn loads_aes256_cbc_encrypted_equip_shop_tables_from_vfs() {
        let shop_raw = b"ID\tRemark\tGood_0\tGood_1\n3\tAES Shop\t101\t102\n";
        let goods_raw = concat!(
            "ID\tTitle\tAwrdItem\tExchangeMode\tTimeLimitHours\n",
            "101\tDragon Helm\t0;103;231;1\t30028;30033\t0\n",
            "102\tPhoenix Robe\t0;100;232;1\t30033\t24\n",
        )
        .as_bytes();
        let exchange_raw = concat!(
            "ID\tTitle\tLimitDesc\tBatchNum\tCostItem_0\tCostVMoney_0\tCostTaskValue_0\n",
            "--comment line\n",
            "30028\tSpirit Stone\tLv80+\t5\t2;1;30368;300\t\t\n",
            "30033\tFragment\t\t1\t2;1;30368;200\t1;50000\t100;5\n",
        )
        .as_bytes();

        let key = default_client_tab_aes_key();
        let temp_dir =
            std::env::temp_dir().join(format!("jx2_item_equip_shop_aes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let equip_dir = temp_dir.join("settings").join("item").join("equip_shop");
        std::fs::create_dir_all(&equip_dir).expect("create temp equip_shop dir");
        let xx_ini = format!(
            "[Main]\nSwitch=1\n[FilePath_X]\nCount=3\nX_1={EQUIP_SHOP_TAB_PATH}\nX_2={EQUIP_SHOP_GOODS_TAB_PATH}\nX_3={EQUIP_SHOP_EXCHANGE_TAB_PATH}\n"
        );
        std::fs::write(
            temp_dir.join(XX_CONFIG_VIRTUAL_PATH.trim_start_matches('\\')),
            xx_ini.as_bytes(),
        )
        .expect("write xx_config.ini");
        std::fs::write(
            equip_dir.join("equip_shop.txt"),
            encode_hex_aes256_cbc(shop_raw, &key),
        )
        .expect("write encrypted equip_shop.txt");
        std::fs::write(
            equip_dir.join("equip_shop_goods.txt"),
            encode_hex_aes256_cbc(goods_raw, &key),
        )
        .expect("write encrypted equip_shop_goods.txt");
        std::fs::write(
            equip_dir.join("equip_shop_exchange.txt"),
            encode_hex_aes256_cbc(exchange_raw, &key),
        )
        .expect("write encrypted equip_shop_exchange.txt");

        let vfs = VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst);
        let cat = EquipShopCatalog::from_vfs(&vfs).expect("decrypt AES equip_shop*.txt");
        assert_eq!(cat.shop_count(), 1);
        assert_eq!(cat.goods_count(), 2);
        assert_eq!(cat.exchange_count(), 2);
        assert_eq!(cat.shop_goods(3).len(), 2);
        assert_eq!(cat.shop_goods(3)[0].title, "Dragon Helm");
        assert_eq!(cat.good_exchanges(101).len(), 2);
        assert_eq!(cat.good_exchanges(102)[0].cost_vmoneys[0].amount, 50000);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
