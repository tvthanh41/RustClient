use std::path::Path;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;

use crate::ItemKey;

/// Virtual path to the shop-to-goods mapping table (`KBuySell::Init`, `170` shop rows).
pub const BUYSELL_TAB_PATH: &str = r"\settings\buysell.txt";

/// Virtual path to the goods definition table (`KBuySell::Init`, `4,490` entries).
pub const GOODS_TAB_PATH: &str = r"\settings\goods.txt";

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
