use std::collections::HashMap;
use std::path::Path;

use jx2_data::{decode_text, load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError, IniDocument};
use jx2_vfs::Vfs;

use crate::ItemKey;

/// Virtual path to the shop-to-goods mapping table (`KBuySell::Init`, `170` shop rows).
pub const BUYSELL_TAB_PATH: &str = r"\settings\buysell.txt";

/// Virtual path to the goods definition table (`KBuySell::Init`, `4,490` entries).
pub const GOODS_TAB_PATH: &str = r"\settings\goods.txt";

/// Virtual path to the Imperial Bureau (IBShop) catalog (`\settings\item\ib.txt`).
pub const IB_TAB_PATH: &str = r"\settings\item\ib.txt";

/// Virtual path to IBShop category metadata (`\settings\item\ibsort.ini`).
pub const IB_SORT_INI_PATH: &str = r"\settings\item\ibsort.ini";

/// Virtual path to VIP card configuration (`\settings\vip_card.txt`, `KVipCardConfig::Init`).
pub const VIP_CARD_TAB_PATH: &str = r"\settings\vip_card.txt";

/// `KPlayerTask` slot (`3236`) storing the active VIP card ID (`z_unpacked.exe 0x00444310`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` Addendum (2026-12-18).
pub const VIP_CARD_ID_TASK_ID: u16 = 0x0ca4;

/// `KPlayerTask` slot (`3237`) storing the VIP card activation Unix timestamp (`z_unpacked.exe 0x00444340`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` Addendum (2026-12-18).
pub const VIP_CARD_ACTIVATE_TIME_TASK_ID: u16 = 0x0ca5;

/// `KPlayerTask` slot (`3368`) storing the monthly VIP `YYYYMM` value (`z_unpacked.exe 0x00444290`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` Addendum (2026-12-18).
pub const VIP_CARD_MONTHLY_YM_TASK_ID: u16 = 0x0d28;

/// Virtual path to the coin item key definition (`\settings\item\coin.txt`).
pub const COIN_TAB_PATH: &str = r"\settings\item\coin.txt";

/// Default coin item key `(2, 1, 198)` verified in `\settings\item\coin.txt` (`z_unpacked.exe VA 0x008603ae`).
pub const DEFAULT_COIN_ITEM_KEY: ItemKey = ItemKey {
    genre: 2,
    detail: 1,
    particular: 198,
};

/// Safety buffer before `DayLimit` (`0x708` = 30 minutes) enforced by `SO2GameSvrD` (`0x0097af42..0x0097afa8`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` §2.4.
pub const IB_SHOP_DAY_LIMIT_BUFFER_SECS: i64 = 1_800;

/// Errors returned when loading or parsing `\settings\buysell.txt` and `\settings\goods.txt`.
#[derive(Debug, thiserror::Error)]
pub enum ShopCatalogError {
    #[error("cannot load shop table {path}: {source}")]
    Table {
        path: String,
        #[source]
        source: DataError,
    },
    #[error("cannot read shop table file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid shop catalog row {path}:{line} ({reason})")]
    Row {
        path: String,
        line: usize,
        reason: String,
    },
}

/// One row from `\settings\goods.txt` indexed by 0-based `goods_id` (`TSV line - 2`).
///
/// Column 5 (`level`) is skipped to match `KBuySell::Init` (`SO2GameSvrD 0x006fc740..0x006fc822`).
/// When `coin > 0`, `price_copper` is zeroed (`SO2GameSvrD 0x006fc8ba..0x006fc8c1`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GoodsEntry {
    pub goods_id: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub series: u8,
    pub price_copper: u32,
    pub faction_repute: u32,
    pub coin: u32,
    pub name: String,
}

impl GoodsEntry {
    #[must_use]
    pub const fn item_key(&self) -> ItemKey {
        ItemKey {
            genre: self.genre,
            detail: self.detail,
            particular: self.particular,
        }
    }
}

/// One resolved slot in a merchant shop row (`m_SellItem[shop_id][buy_idx]`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShopGoodsEntry {
    pub buy_idx: u8,
    pub goods_id: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub series: u8,
    pub price_copper: u32,
    pub coin: u32,
    pub faction_repute: u32,
    pub name: String,
}

impl ShopGoodsEntry {
    #[must_use]
    pub const fn item_key(&self) -> ItemKey {
        ItemKey {
            genre: self.genre,
            detail: self.detail,
            particular: self.particular,
        }
    }
}

/// Converts a single `buysell.txt` TSV cell into a 0-based `goods_id` (`cell - 1`) or `-1` when empty.
pub fn parse_buysell_cell(cell: &[u8]) -> Result<i32, String> {
    let trimmed = cell.trim_ascii();
    if trimmed.is_empty() {
        return Ok(-1);
    }
    let text = std::str::from_utf8(trimmed)
        .map_err(|_| "non-UTF-8 integer cell in buysell.txt".to_owned())?;
    let value = text
        .parse::<i32>()
        .map_err(|_| format!("invalid integer cell `{text}`"))?;
    if value > 0 {
        Ok(value - 1)
    } else {
        Ok(-1)
    }
}

/// Authoritative client/server merchant catalog parsed from `buysell.txt` and `goods.txt`.
///
/// See `docs/evidence/storage-merchant-screen-contract.md` §3.3 (`KBuySell::Init`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShopCatalog {
    goods: Vec<GoodsEntry>,
    shop_entries: Vec<Vec<ShopGoodsEntry>>,
}

impl ShopCatalog {
    /// Loads `\settings\buysell.txt` and `\settings\goods.txt` from `Vfs`.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ShopCatalogError> {
        let buysell_bytes = load_tab_bytes_from_vfs(vfs, BUYSELL_TAB_PATH).map_err(|source| {
            ShopCatalogError::Table {
                path: BUYSELL_TAB_PATH.to_owned(),
                source,
            }
        })?;
        let goods_bytes = load_tab_bytes_from_vfs(vfs, GOODS_TAB_PATH).map_err(|source| {
            ShopCatalogError::Table {
                path: GOODS_TAB_PATH.to_owned(),
                source,
            }
        })?;
        Self::from_bytes(&buysell_bytes, &goods_bytes)
    }

    /// Loads `ShopCatalog` from `Vfs`, returning `Ok(None)` when either table is absent.
    pub fn from_vfs_optional(vfs: &Vfs) -> Result<Option<Self>, ShopCatalogError> {
        let buysell_bytes = match load_tab_bytes_from_vfs(vfs, BUYSELL_TAB_PATH) {
            Ok(bytes) => bytes,
            Err(DataError::FileNotFound(_)) => return Ok(None),
            Err(source) => {
                return Err(ShopCatalogError::Table {
                    path: BUYSELL_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        let goods_bytes = match load_tab_bytes_from_vfs(vfs, GOODS_TAB_PATH) {
            Ok(bytes) => bytes,
            Err(DataError::FileNotFound(_)) => return Ok(None),
            Err(source) => {
                return Err(ShopCatalogError::Table {
                    path: GOODS_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        Self::from_bytes(&buysell_bytes, &goods_bytes).map(Some)
    }

    /// Loads `buysell.txt` and `goods.txt` from a loose `settings` directory on disk.
    pub fn from_settings_dir(settings_dir: impl AsRef<Path>) -> Result<Self, ShopCatalogError> {
        let dir = settings_dir.as_ref();
        Self::from_paths(dir.join("buysell.txt"), dir.join("goods.txt"))
    }

    /// Loads `buysell.txt` and `goods.txt` from explicit filesystem paths.
    pub fn from_paths(
        buysell_path: impl AsRef<Path>,
        goods_path: impl AsRef<Path>,
    ) -> Result<Self, ShopCatalogError> {
        let buysell_ref = buysell_path.as_ref();
        let goods_ref = goods_path.as_ref();
        let buysell_bytes = std::fs::read(buysell_ref).map_err(|source| ShopCatalogError::Io {
            path: buysell_ref.display().to_string(),
            source,
        })?;
        let goods_bytes = std::fs::read(goods_ref).map_err(|source| ShopCatalogError::Io {
            path: goods_ref.display().to_string(),
            source,
        })?;
        Self::from_bytes(&buysell_bytes, &goods_bytes)
    }

    /// Parses raw TSV bytes for `buysell.txt` and `goods.txt`.
    pub fn from_bytes(buysell_bytes: &[u8], goods_bytes: &[u8]) -> Result<Self, ShopCatalogError> {
        let goods = parse_goods_bytes(goods_bytes)?;
        let lines = split_tsv_lines(buysell_bytes);
        let mut shop_entries = Vec::with_capacity(lines.len().saturating_sub(1));

        for (shop_idx, line) in lines.iter().skip(1).enumerate() {
            let line_num = shop_idx + 2;
            let mut entries = Vec::new();
            for (col_idx, cell) in line.split(|&b| b == b'\t').enumerate() {
                let goods_id_raw =
                    parse_buysell_cell(cell).map_err(|reason| ShopCatalogError::Row {
                        path: BUYSELL_TAB_PATH.to_owned(),
                        line: line_num,
                        reason,
                    })?;
                if goods_id_raw < 0 {
                    continue;
                }
                let buy_idx = u8::try_from(col_idx).map_err(|_| ShopCatalogError::Row {
                    path: BUYSELL_TAB_PATH.to_owned(),
                    line: line_num,
                    reason: format!("buy_idx {col_idx} exceeds u8::MAX"),
                })?;
                let goods_idx = goods_id_raw as usize;
                let Some(def) = goods.get(goods_idx) else {
                    return Err(ShopCatalogError::Row {
                        path: BUYSELL_TAB_PATH.to_owned(),
                        line: line_num,
                        reason: format!(
                            "goods_id {goods_id_raw} (cell {}) out of bounds for {} goods",
                            goods_id_raw + 1,
                            goods.len()
                        ),
                    });
                };
                entries.push(ShopGoodsEntry {
                    buy_idx,
                    goods_id: def.goods_id,
                    genre: def.genre,
                    detail: def.detail,
                    particular: def.particular,
                    series: def.series,
                    price_copper: def.price_copper,
                    coin: def.coin,
                    faction_repute: def.faction_repute,
                    name: def.name.clone(),
                });
            }
            shop_entries.push(entries);
        }

        Ok(Self {
            goods,
            shop_entries,
        })
    }

    #[must_use]
    pub fn shop_count(&self) -> usize {
        self.shop_entries.len()
    }

    #[must_use]
    pub fn goods_count(&self) -> usize {
        self.goods.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shop_entries.is_empty() && self.goods.is_empty()
    }

    #[must_use]
    pub fn goods(&self) -> &[GoodsEntry] {
        &self.goods
    }

    #[must_use]
    pub fn goods_entry(&self, goods_id: usize) -> Option<&GoodsEntry> {
        self.goods.get(goods_id)
    }

    #[must_use]
    pub fn shop_items(&self, shop_id: u16) -> Option<&[ShopGoodsEntry]> {
        self.shop_entries
            .get(usize::from(shop_id))
            .map(Vec::as_slice)
    }

    #[must_use]
    pub fn shop_item(&self, shop_id: u16, buy_idx: u8) -> Option<&ShopGoodsEntry> {
        self.shop_items(shop_id)?
            .iter()
            .find(|entry| entry.buy_idx == buy_idx)
    }
}

/// Splits TSV lines without discarding empty interior rows (`shop_id = 27, 28` in `buysell.txt`).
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

fn parse_goods_bytes(bytes: &[u8]) -> Result<Vec<GoodsEntry>, ShopCatalogError> {
    let lines = split_tsv_lines(bytes);
    if lines.is_empty() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::with_capacity(lines.len().saturating_sub(1));
    for (idx, line) in lines.iter().enumerate().skip(1) {
        let line_num = idx + 1;
        let goods_id = u32::try_from(idx - 1).map_err(|_| ShopCatalogError::Row {
            path: GOODS_TAB_PATH.to_owned(),
            line: line_num,
            reason: "goods_id exceeds u32::MAX".to_owned(),
        })?;
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();

        let genre = parse_u8_cell(cols.first().copied(), line_num, "genre")?;
        let detail = parse_u8_cell(cols.get(1).copied(), line_num, "detail")?;
        let particular = parse_u16_cell(cols.get(2).copied(), line_num, "particular")?;
        let series = parse_u8_cell(cols.get(3).copied(), line_num, "series")?;
        // Col 5 (`cols[4]`, `level`) is intentionally skipped per `KBuySell::Init` (`0x006fc740..0x006fc822`).
        let raw_price = parse_u32_cell(cols.get(5).copied(), line_num, "price")?;
        let faction_repute = parse_u32_cell(cols.get(7).copied(), line_num, "faction_repute")?;
        let coin = parse_u32_cell(cols.get(8).copied(), line_num, "coin")?;
        let price_copper = if coin > 0 { 0 } else { raw_price };
        let name = cols.get(10).copied().map(tcvn3_to_utf8).unwrap_or_default();

        entries.push(GoodsEntry {
            goods_id,
            genre,
            detail,
            particular,
            series,
            price_copper,
            faction_repute,
            coin,
            name,
        });
    }

    Ok(entries)
}

fn parse_i32_cell(cell: Option<&[u8]>, line: usize, field: &str) -> Result<i32, ShopCatalogError> {
    let Some(raw) = cell.map(<[u8]>::trim_ascii).filter(|c| !c.is_empty()) else {
        return Ok(0);
    };
    let text = std::str::from_utf8(raw).map_err(|_| ShopCatalogError::Row {
        path: GOODS_TAB_PATH.to_owned(),
        line,
        reason: format!("non-UTF-8 integer in {field}"),
    })?;
    text.parse::<i32>().map_err(|_| ShopCatalogError::Row {
        path: GOODS_TAB_PATH.to_owned(),
        line,
        reason: format!("invalid integer `{text}` in {field}"),
    })
}

/// IBShop sort/tab entry parsed from `\settings\item\ibsort.ini`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IbSortCategory {
    pub sort_id: u8,
    pub name: String,
    pub description: String,
}

/// One product entry parsed from `\settings\item\ib.txt`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IbShopItem {
    pub sort: u8,
    pub page: u8,
    pub pos: u16,
    pub x: u8,
    pub y: u8,
    pub name: String,
    pub info: String,
    pub give_type: u8,
    pub give_item: ItemKey,
    pub give_count: u32,
    pub want_type: u8,
    pub want_item: Option<ItemKey>,
    pub want_count: u32,
    /// Relative item duration in days (`TimeLimit` column; multiplied by `86_400` seconds on grant).
    pub time_limit_days: u32,
    /// Absolute expiry cutoff parsed from `DayLimit` (`"YYYY,MM,DD"` -> `00:00:00` UTC epoch seconds; `None` if absent/0).
    pub day_limit_epoch: Option<i64>,
    /// Experience multiplier (`ExpMulriple` column / `S2C 0x71` Type 6 `+0x14`).
    pub exp_multiple: u32,
    /// JinJuan multiplier (`JinJuanMulriple` column / `S2C 0x71` Type 6 `+0x18`).
    pub jinjuan_multiple: u32,
}

/// Parses an `ib.txt` `DayLimit` date (`"YYYY,MM,DD"`) into `00:00:00` UTC Unix epoch seconds.
/// Returns `None` for empty, `"0"`, or malformed/out-of-range calendar dates (`SO2GameSvrD 0x00977626`).
#[must_use]
pub fn parse_ib_day_limit_epoch(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "0" {
        return None;
    }
    let mut parts = trimmed.split(',');
    let year: i64 = parts.next()?.trim().parse().ok()?;
    let month: u32 = parts.next()?.trim().parse().ok()?;
    let day: u32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || year < 1970 || !(1..=12).contains(&month) {
        return None;
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > max_day {
        return None;
    }
    // Howard Hinnant civil-from-date days since 1970-01-01 (no external date crate).
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days.checked_mul(86_400)
}

impl IbShopItem {
    /// Returns `true` if the item passes `SO2GameSvrD`'s `DayLimit > now + 1800` purchase gate (`0x0097af42..0x0097afa8`).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.4 (public library API for `TASK-14-09-03`).
    #[must_use]
    pub fn is_purchasable_at(&self, unix_now_secs: i64) -> bool {
        self.day_limit_epoch
            .is_none_or(|dl| dl > unix_now_secs.saturating_add(IB_SHOP_DAY_LIMIT_BUFFER_SECS))
    }

    /// Computes granted item expiry (`SO2GameSvrD 0x009791e4..0x009792ab`): `min(now + time_limit_days * 86400, day_limit_epoch)` when both are active, or `None` if permanent.
    #[must_use]
    pub fn effective_expiry_epoch(&self, unix_now_secs: i64) -> Option<i64> {
        let rel = (self.time_limit_days > 0).then(|| {
            unix_now_secs.saturating_add(i64::from(self.time_limit_days).saturating_mul(86_400))
        });
        match (rel, self.day_limit_epoch) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }
}

/// One VIP card row parsed from `\settings\vip_card.txt`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VipCardEntry {
    pub id: u32,
    pub enabled: bool,
    pub name: String,
    pub item_key: ItemKey,
    pub start_time: String,
    pub end_time: String,
    pub duration_days: u32,
}

/// Converts non-negative UTC Unix epoch seconds to `YYYYMM` (`year * 100 + month`),
/// matching `z_unpacked.exe 0x004442d7..0x004442ea`.
#[must_use]
pub fn unix_secs_to_yyyymm(unix_secs: i64) -> Option<i32> {
    if unix_secs < 0 {
        return None;
    }
    let z = unix_secs / 86_400 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);
    i32::try_from(year.checked_mul(100)?.checked_add(m)?).ok()
}

/// Evaluates the monthly VIP card task `0x0d28` (`YYYYMM == current_yyyymm`, `z_unpacked.exe 0x00444290`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` Addendum (2026-12-18).
#[must_use]
pub fn is_monthly_vip_card_active(monthly_yyyymm: i32, unix_now_secs: i64) -> bool {
    monthly_yyyymm > 0 && unix_secs_to_yyyymm(unix_now_secs) == Some(monthly_yyyymm)
}

/// Loaded IBShop (`ib.txt`, `ibsort.ini`), VIP card (`vip_card.txt`), and Coin (`coin.txt`) catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IbShopCatalog {
    pub coin_key: ItemKey,
    pub sorts: Vec<IbSortCategory>,
    pub items: Vec<IbShopItem>,
    pub vip_cards: Vec<VipCardEntry>,
}

impl Default for IbShopCatalog {
    fn default() -> Self {
        Self {
            coin_key: DEFAULT_COIN_ITEM_KEY,
            sorts: Vec::new(),
            items: Vec::new(),
            vip_cards: Vec::new(),
        }
    }
}

impl IbShopCatalog {
    /// Loads `\settings\item\ib.txt`, `\settings\item\ibsort.ini`, `\settings\vip_card.txt`,
    /// and optional `\settings\item\coin.txt` from `Vfs`.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ShopCatalogError> {
        let ib_bytes = load_tab_bytes_from_vfs(vfs, IB_TAB_PATH).map_err(|source| {
            ShopCatalogError::Table {
                path: IB_TAB_PATH.to_owned(),
                source,
            }
        })?;
        let ibsort_bytes = match load_tab_bytes_from_vfs(vfs, IB_SORT_INI_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(ShopCatalogError::Table {
                    path: IB_SORT_INI_PATH.to_owned(),
                    source,
                })
            }
        };
        let vip_bytes = match load_tab_bytes_from_vfs(vfs, VIP_CARD_TAB_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(ShopCatalogError::Table {
                    path: VIP_CARD_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        let coin_bytes = match load_tab_bytes_from_vfs(vfs, COIN_TAB_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(ShopCatalogError::Table {
                    path: COIN_TAB_PATH.to_owned(),
                    source,
                })
            }
        };
        Self::from_bytes(
            &ib_bytes,
            ibsort_bytes.as_deref(),
            vip_bytes.as_deref(),
            coin_bytes.as_deref(),
        )
    }

    pub fn from_vfs_optional(vfs: &Vfs) -> Result<Option<Self>, ShopCatalogError> {
        match load_tab_bytes_from_vfs(vfs, IB_TAB_PATH) {
            Ok(_) => Self::from_vfs(vfs).map(Some),
            Err(DataError::FileNotFound(_)) => Ok(None),
            Err(source) => Err(ShopCatalogError::Table {
                path: IB_TAB_PATH.to_owned(),
                source,
            }),
        }
    }

    pub fn from_bytes(
        ib_bytes: &[u8],
        ibsort_bytes: Option<&[u8]>,
        vip_bytes: Option<&[u8]>,
        coin_bytes: Option<&[u8]>,
    ) -> Result<Self, ShopCatalogError> {
        let coin_key = coin_bytes
            .and_then(parse_coin_txt)
            .unwrap_or(DEFAULT_COIN_ITEM_KEY);
        let sorts = ibsort_bytes.map(parse_ibsort_ini).unwrap_or_default();
        let items = parse_ib_items(ib_bytes);
        let vip_cards = vip_bytes.map(parse_vip_cards).unwrap_or_default();
        Ok(Self {
            coin_key,
            sorts,
            items,
            vip_cards,
        })
    }

    #[must_use]
    pub fn items_for(&self, sort: u8, page: u8) -> Vec<&IbShopItem> {
        self.items
            .iter()
            .filter(|item| item.sort == sort && item.page == page)
            .collect()
    }

    #[must_use]
    pub fn pages_for_sort(&self, sort: u8) -> Vec<u8> {
        let mut pages: Vec<u8> = self
            .items
            .iter()
            .filter(|item| item.sort == sort)
            .map(|item| item.page)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }

    #[must_use]
    pub fn find_item(&self, sort: u8, page: u8, pos: u16) -> Option<&IbShopItem> {
        self.items
            .iter()
            .find(|item| item.sort == sort && item.page == page && item.pos == pos)
    }

    /// Looks up a VIP card definition by `ID` (`KVipCardConfig::Find`, `z_unpacked.exe 0x00444100`).
    #[must_use]
    pub fn vip_card(&self, card_id: u32) -> Option<&VipCardEntry> {
        if card_id == 0 {
            return None;
        }
        self.vip_cards.iter().find(|card| card.id == card_id)
    }

    /// Returns the active VIP card when `card_id` resolves to an enabled card with `duration_days > 0`,
    /// `activate_time_secs > 0`, and `0 <= unix_now_secs - activate_time_secs < duration_days * 86_400`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §4.1 & Addendum (2026-12-18) (`0x004441a0`).
    #[must_use]
    pub fn active_vip_card(
        &self,
        card_id: u32,
        activate_time_secs: i64,
        unix_now_secs: i64,
    ) -> Option<&VipCardEntry> {
        if activate_time_secs <= 0 || unix_now_secs < activate_time_secs {
            return None;
        }
        let card = self.vip_card(card_id)?;
        if !card.enabled || card.duration_days == 0 {
            return None;
        }
        let elapsed = unix_now_secs.checked_sub(activate_time_secs)?;
        let limit = i64::from(card.duration_days).saturating_mul(86_400);
        (elapsed < limit).then_some(card)
    }

    /// Returns `true` when the player has an active `vip_card.txt` card (`z_unpacked.exe 0x004441a0`).
    #[must_use]
    pub fn has_active_vip_card(
        &self,
        card_id: u32,
        activate_time_secs: i64,
        unix_now_secs: i64,
    ) -> bool {
        self.active_vip_card(card_id, activate_time_secs, unix_now_secs)
            .is_some()
    }
}

fn parse_coin_txt(bytes: &[u8]) -> Option<ItemKey> {
    let lines = split_tsv_lines(bytes);
    let data = lines.get(1)?;
    let cols: Vec<&[u8]> = data.split(|&b| b == b'\t').collect();
    let genre = std::str::from_utf8(cols.first()?.trim_ascii())
        .ok()?
        .parse::<u8>()
        .ok()?;
    let detail = std::str::from_utf8(cols.get(1)?.trim_ascii())
        .ok()?
        .parse::<u8>()
        .ok()?;
    let particular = std::str::from_utf8(cols.get(2)?.trim_ascii())
        .ok()?
        .parse::<u16>()
        .ok()?;
    Some(ItemKey {
        genre,
        detail,
        particular,
    })
}

fn parse_ibsort_ini(bytes: &[u8]) -> Vec<IbSortCategory> {
    let text = decode_text(bytes);
    let Ok(ini) = IniDocument::parse(&text) else {
        return Vec::new();
    };
    let Some(section) = ini.section("Main") else {
        return Vec::new();
    };
    let mut by_id: HashMap<u8, (String, String)> = HashMap::new();
    for (k, v) in section {
        if let Some(id_str) = k.strip_suffix("_Name") {
            if let Ok(sort_id) = id_str.trim().parse::<u8>() {
                by_id.entry(sort_id).or_default().0 = v.clone();
            }
        } else if let Some(id_str) = k.strip_suffix("_Desc") {
            if let Ok(sort_id) = id_str.trim().parse::<u8>() {
                by_id.entry(sort_id).or_default().1 = v.clone();
            }
        }
    }
    let mut out: Vec<IbSortCategory> = by_id
        .into_iter()
        .map(|(sort_id, (name, description))| IbSortCategory {
            sort_id,
            name,
            description,
        })
        .collect();
    out.sort_by_key(|c| c.sort_id);
    out
}

fn parse_ib_items(bytes: &[u8]) -> Vec<IbShopItem> {
    let lines = split_tsv_lines(bytes);
    let Some(header) = lines.first() else {
        return Vec::new();
    };
    let cols_hdr: Vec<String> = header
        .split(|&b| b == b'\t')
        .map(|c| tcvn3_to_utf8(c.trim_ascii()).trim().to_string())
        .collect();
    let idx_of = |name: &str| cols_hdr.iter().position(|c| c == name);
    let mut per_page_pos: HashMap<(u8, u8), u16> = HashMap::new();
    let mut items = Vec::new();

    for line in lines.iter().skip(1) {
        if line.trim_ascii().is_empty() {
            continue;
        }
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let get_u32 = |name: &str| -> Option<u32> {
            let idx = idx_of(name)?;
            let raw = std::str::from_utf8(cols.get(idx)?.trim_ascii()).ok()?;
            raw.parse::<i32>().ok().and_then(|v| u32::try_from(v).ok())
        };
        let get_str = |name: &str| -> String {
            idx_of(name)
                .and_then(|idx| cols.get(idx))
                .map(|b| tcvn3_to_utf8(b).trim().to_string())
                .unwrap_or_default()
        };

        let Some(sort) = get_u32("Sort").and_then(|v| u8::try_from(v).ok()) else {
            continue;
        };
        let Some(page) = get_u32("Page").and_then(|v| u8::try_from(v).ok()) else {
            continue;
        };
        let x = get_u32("X").and_then(|v| u8::try_from(v).ok()).unwrap_or(1);
        let y = get_u32("Y").and_then(|v| u8::try_from(v).ok()).unwrap_or(1);
        let pos_entry = per_page_pos.entry((sort, page)).or_insert(0);
        let pos = *pos_entry;
        *pos_entry = pos.saturating_add(1);

        let give_item = ItemKey {
            genre: get_u32("GiveItem1Genre")
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0),
            detail: get_u32("GiveItem1Detail")
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0),
            particular: get_u32("GiveItem1Particular")
                .and_then(|v| u16::try_from(v).ok())
                .unwrap_or(0),
        };
        let want_item = match (
            get_u32("WantItem1Genre").and_then(|v| u8::try_from(v).ok()),
            get_u32("WantItem1Detail").and_then(|v| u8::try_from(v).ok()),
            get_u32("WantItem1Particular").and_then(|v| u16::try_from(v).ok()),
        ) {
            (Some(genre), Some(detail), Some(particular)) => Some(ItemKey {
                genre,
                detail,
                particular,
            }),
            _ => None,
        };

        items.push(IbShopItem {
            sort,
            page,
            pos,
            x,
            y,
            name: get_str("Description"),
            info: get_str("Information"),
            give_type: get_u32("GiveItem1Type")
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0),
            give_item,
            give_count: get_u32("GiveItem1Count").unwrap_or(1),
            want_type: get_u32("WantItem1Type")
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0),
            want_item,
            want_count: get_u32("WantItem1Count").unwrap_or(0),
            time_limit_days: get_u32("TimeLimit").unwrap_or(0),
            day_limit_epoch: parse_ib_day_limit_epoch(&get_str("DayLimit")),
            exp_multiple: get_u32("ExpMulriple").unwrap_or(0),
            jinjuan_multiple: get_u32("JinJuanMulriple").unwrap_or(0),
        });
    }
    items
}

fn parse_vip_cards(bytes: &[u8]) -> Vec<VipCardEntry> {
    let lines = split_tsv_lines(bytes);
    let Some(header) = lines.first() else {
        return Vec::new();
    };
    let cols_hdr: Vec<String> = header
        .split(|&b| b == b'\t')
        .map(|c| tcvn3_to_utf8(c.trim_ascii()).trim().to_string())
        .collect();
    let idx_of = |name: &str| cols_hdr.iter().position(|c| c == name);
    let mut out = Vec::new();
    // Skip row 1 (header) and row 2 (Vietnamese guidance); non-numeric IDs are ignored.
    for line in lines.iter().skip(1) {
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let get_u32 = |name: &str| -> Option<u32> {
            let idx = idx_of(name)?;
            std::str::from_utf8(cols.get(idx)?.trim_ascii())
                .ok()?
                .parse::<u32>()
                .ok()
        };
        let get_str = |name: &str| -> String {
            idx_of(name)
                .and_then(|idx| cols.get(idx))
                .map(|b| tcvn3_to_utf8(b).trim().to_string())
                .unwrap_or_default()
        };
        let Some(id) = get_u32("ID") else {
            continue;
        };
        let (Some(genre), Some(detail), Some(particular)) = (
            get_u32("G").and_then(|v| u8::try_from(v).ok()),
            get_u32("D").and_then(|v| u8::try_from(v).ok()),
            get_u32("P").and_then(|v| u16::try_from(v).ok()),
        ) else {
            continue;
        };
        out.push(VipCardEntry {
            id,
            enabled: get_u32("Switch").unwrap_or(0) != 0,
            name: get_str("Name"),
            item_key: ItemKey {
                genre,
                detail,
                particular,
            },
            start_time: get_str("StartTime"),
            end_time: get_str("EndTime"),
            duration_days: get_u32("Time").unwrap_or(0),
        });
    }
    out
}

fn parse_u8_cell(cell: Option<&[u8]>, line: usize, field: &str) -> Result<u8, ShopCatalogError> {
    let value = parse_i32_cell(cell, line, field)?;
    u8::try_from(value).map_err(|_| ShopCatalogError::Row {
        path: GOODS_TAB_PATH.to_owned(),
        line,
        reason: format!("{field} value {value} out of u8 range"),
    })
}

fn parse_u16_cell(cell: Option<&[u8]>, line: usize, field: &str) -> Result<u16, ShopCatalogError> {
    let value = parse_i32_cell(cell, line, field)?;
    u16::try_from(value).map_err(|_| ShopCatalogError::Row {
        path: GOODS_TAB_PATH.to_owned(),
        line,
        reason: format!("{field} value {value} out of u16 range"),
    })
}

fn parse_u32_cell(cell: Option<&[u8]>, line: usize, field: &str) -> Result<u32, ShopCatalogError> {
    let value = parse_i32_cell(cell, line, field)?;
    u32::try_from(value).map_err(|_| ShopCatalogError::Row {
        path: GOODS_TAB_PATH.to_owned(),
        line,
        reason: format!("{field} value {value} is negative"),
    })
}
