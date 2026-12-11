use std::collections::HashMap;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;

use crate::catalog::parse_c_atoi;
use crate::{ItemCatalog, ItemInstance, ItemKey, RawItemDetails};

/// Virtual path to the appendix attribute table (`\settings\item\AddendaAttribute.txt`).
pub const ADDENDA_ATTRIBUTE_TAB_PATH: &str = r"\settings\item\AddendaAttribute.txt";

/// Virtual path to the book level-up practice table (`\settings\item\book_level_up.txt`).
pub const BOOK_LEVEL_UP_TAB_PATH: &str = r"\settings\item\book_level_up.txt";

const ADDENDA_FIELD_SLOTS: usize = 10;
const ADDENDA_DEFAULT_RATE: i32 = 100;

/// Errors returned when loading or validating book appendix / level-up tables.
#[derive(Debug, thiserror::Error)]
pub enum BookAppendixCatalogError {
    #[error("cannot load book table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("invalid schema in {path} (row {row:?}, column {column}): {reason}")]
    Schema {
        path: &'static str,
        row: Option<usize>,
        column: String,
        reason: String,
    },
}

/// Decoded book-specific fields from `RawItemDetails` (`genre=0, detail=0x6b | 0x70`, `0x004e6987..0x004e6c55`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookItemDetails {
    pub practice: u32,
    pub level: u8,
    pub affinities: [u8; 4],
    pub page_count: u8,
    pub book_skill_level: u8,
    pub socketed_jue_particulars: [u16; 4],
}

impl BookItemDetails {
    /// Extracts book practice, level, affinities, page count, skill level, and 4 socketed `yếu quyết` particulars.
    #[must_use]
    pub fn from_raw(raw: &RawItemDetails) -> Self {
        let f = &raw.fields;
        Self {
            practice: u32::from_le_bytes([f[0], f[1], f[2], f[3]]),
            level: f[4] & 0x7f,
            affinities: [f[9], f[10], f[11], f[12]],
            page_count: f[13],
            book_skill_level: f[14],
            socketed_jue_particulars: [
                u16::from_le_bytes([f[0x1a], f[0x1b]]),
                u16::from_le_bytes([f[0x1c], f[0x1d]]),
                u16::from_le_bytes([f[0x1e], f[0x1f]]),
                u16::from_le_bytes([f[0x20], f[0x21]]),
            ],
        }
    }
}

/// One row from `\settings\item\AddendaAttribute.txt` (`0x005cfa40`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddendaEntry {
    pub id: i32,
    pub addenda_type: i32,
    pub disc: String,
    pub values: [i32; ADDENDA_FIELD_SLOTS],
    pub value_fixups: [i32; ADDENDA_FIELD_SLOTS],
    pub rates: [i32; ADDENDA_FIELD_SLOTS],
    pub rate_fixups: [i32; ADDENDA_FIELD_SLOTS],
    pub times: [i32; ADDENDA_FIELD_SLOTS],
    pub time_fixups: [i32; ADDENDA_FIELD_SLOTS],
}

/// Resolved appendix entry for one socketed `yếu quyết` slot on an equipped book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBookAppendix {
    pub slot: u8,
    pub jue_particular: u16,
    pub addenda_id: i32,
    pub addenda_type: u8,
    pub icon_path: Option<Vec<u8>>,
    pub description: String,
}

/// Catalog of `AddendaAttribute.txt` entries and `book_level_up.txt` practice curves.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookAppendixCatalog {
    addenda: HashMap<i32, AddendaEntry>,
    level_up_practice: HashMap<i32, Vec<i32>>,
}

impl BookAppendixCatalog {
    /// Loads `\settings\item\AddendaAttribute.txt` and `\settings\item\book_level_up.txt` from `Vfs`.
    ///
    /// Missing tables (`DataError::FileNotFound`) resolve to an empty catalog fallback.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, BookAppendixCatalogError> {
        let addenda_bytes = match load_tab_bytes_from_vfs(vfs, ADDENDA_ATTRIBUTE_TAB_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(BookAppendixCatalogError::Table {
                    path: ADDENDA_ATTRIBUTE_TAB_PATH,
                    source,
                });
            }
        };
        let level_up_bytes = match load_tab_bytes_from_vfs(vfs, BOOK_LEVEL_UP_TAB_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(BookAppendixCatalogError::Table {
                    path: BOOK_LEVEL_UP_TAB_PATH,
                    source,
                });
            }
        };
        Self::from_optional_bytes(addenda_bytes.as_deref(), level_up_bytes.as_deref())
    }

    /// Parses optional raw TSV byte slices for `AddendaAttribute.txt` and `book_level_up.txt`.
    pub fn from_optional_bytes(
        addenda_bytes: Option<&[u8]>,
        book_level_up_bytes: Option<&[u8]>,
    ) -> Result<Self, BookAppendixCatalogError> {
        let addenda = match addenda_bytes {
            Some(bytes) => parse_addenda_table(bytes)?,
            None => HashMap::new(),
        };
        let level_up_practice = match book_level_up_bytes {
            Some(bytes) => parse_book_level_up_table(bytes)?,
            None => HashMap::new(),
        };
        Ok(Self {
            addenda,
            level_up_practice,
        })
    }

    /// Looks up an `AddendaAttribute.txt` entry by `AddendaId` (`0x005d0200`).
    #[must_use]
    pub fn get_addenda(&self, addenda_id: i32) -> Option<&AddendaEntry> {
        self.addenda.get(&addenda_id)
    }

    /// Number of loaded `AddendaAttribute.txt` entries.
    #[must_use]
    pub fn addenda_count(&self) -> usize {
        self.addenda.len()
    }

    /// Returns the practice required to reach `current_level + 1` (`0x0041f4fa -> 0x00572150`).
    ///
    /// Returns `0` when `current_level >= 100`, and `i32::MAX` when `current_level + 1 <= 0`
    /// or `particular` is absent from `book_level_up.txt`.
    #[must_use]
    pub fn next_level_practice(&self, particular: u16, current_level: u8) -> i32 {
        let next_level = i32::from(current_level) + 1;
        if next_level <= 0 {
            return i32::MAX;
        }
        if next_level >= 100 {
            return 0;
        }
        let Some(curve) = self.level_up_practice.get(&i32::from(particular)) else {
            return i32::MAX;
        };
        // `curve` stores required practice at index `next_level` (`2..=99`; `curve[1] == 0`).
        curve
            .get(usize::try_from(next_level).unwrap_or(usize::MAX))
            .copied()
            .unwrap_or(0)
    }
}

fn parse_addenda_table(
    bytes: &[u8],
) -> Result<HashMap<i32, AddendaEntry>, BookAppendixCatalogError> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut lines = bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .filter(|line| !line.is_empty());

    let Some(header_line) = lines.next() else {
        return Ok(HashMap::new());
    };
    let headers: Vec<&[u8]> = header_line.split(|&b| b == b'\t').collect();
    let find_col = |name: &str| -> Option<usize> {
        headers
            .iter()
            .position(|col| col.trim_ascii() == name.as_bytes())
    };
    let id_col = find_col("ID").ok_or_else(|| BookAppendixCatalogError::Schema {
        path: ADDENDA_ATTRIBUTE_TAB_PATH,
        row: None,
        column: "ID".to_owned(),
        reason: "missing column".to_owned(),
    })?;
    let disc_col = find_col("Disc");
    let type_col = find_col("Type");

    let value_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Value{}", i + 1)));
    let value_fixup_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Value{}Fixup", i + 1)));
    let rate_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Rate{}", i + 1)));
    let rate_fixup_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Rate{}Fixup", i + 1)));
    let time_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Time{}", i + 1)));
    let time_fixup_cols: [Option<usize>; ADDENDA_FIELD_SLOTS] =
        std::array::from_fn(|i| find_col(&format!("Time{}Fixup", i + 1)));

    let mut entries = HashMap::new();
    for line in lines {
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let id = cols.get(id_col).map(|c| parse_c_atoi(c)).unwrap_or(0);
        if id <= 0 {
            continue;
        }
        let addenda_type = type_col
            .and_then(|c| cols.get(c))
            .map(|b| parse_c_atoi(b))
            .unwrap_or(0);
        let disc = disc_col
            .and_then(|c| cols.get(c))
            .map(|b| tcvn3_to_utf8(b))
            .unwrap_or_default();

        let parse_arr = |col_indices: &[Option<usize>; ADDENDA_FIELD_SLOTS], default: i32| {
            std::array::from_fn(|i| {
                col_indices[i]
                    .and_then(|c| cols.get(c))
                    .map(|b| b.trim_ascii())
                    .filter(|b| !b.is_empty())
                    .map(parse_c_atoi)
                    .unwrap_or(default)
            })
        };

        let entry = AddendaEntry {
            id,
            addenda_type,
            disc,
            values: parse_arr(&value_cols, 0),
            value_fixups: parse_arr(&value_fixup_cols, 0),
            rates: parse_arr(&rate_cols, ADDENDA_DEFAULT_RATE),
            rate_fixups: parse_arr(&rate_fixup_cols, 0),
            times: parse_arr(&time_cols, 0),
            time_fixups: parse_arr(&time_fixup_cols, 0),
        };
        // First-wins matches legacy std::map::insert at 0x005d00c9 -> 0x005d0320.
        entries.entry(id).or_insert(entry);
    }

    Ok(entries)
}

fn parse_book_level_up_table(
    bytes: &[u8],
) -> Result<HashMap<i32, Vec<i32>>, BookAppendixCatalogError> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut lines = bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .filter(|line| !line.is_empty());

    let Some(header_line) = lines.next() else {
        return Ok(HashMap::new());
    };
    let header_cols: Vec<&[u8]> = header_line.split(|&b| b == b'\t').collect();
    if header_cols.len() <= 1 {
        return Ok(HashMap::new());
    }

    let mut col_particulars = Vec::with_capacity(header_cols.len() - 1);
    for (offset, col) in header_cols[1..].iter().enumerate() {
        let col_idx = offset + 1;
        let raw = std::str::from_utf8(col.trim_ascii()).map_err(|_| {
            BookAppendixCatalogError::Schema {
                path: BOOK_LEVEL_UP_TAB_PATH,
                row: Some(1),
                column: format!("col[{col_idx}]"),
                reason: "non-UTF-8 book particular header".to_owned(),
            }
        })?;
        let trimmed = raw.trim();
        let particular =
            trimmed
                .parse::<i32>()
                .map_err(|err| BookAppendixCatalogError::Schema {
                    path: BOOK_LEVEL_UP_TAB_PATH,
                    row: Some(1),
                    column: trimmed.to_owned(),
                    reason: format!("invalid book particular header '{trimmed}': {err}"),
                })?;
        col_particulars.push((col_idx, particular));
    }

    let mut curves_by_col: Vec<Vec<i32>> = vec![vec![0; 100]; col_particulars.len()];
    for (row_offset, line) in lines.enumerate() {
        let target_level = row_offset + 2;
        if target_level >= 100 {
            break;
        }
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        for (slot, &(col_idx, _)) in col_particulars.iter().enumerate() {
            let val = cols.get(col_idx).map(|c| parse_c_atoi(c)).unwrap_or(0);
            curves_by_col[slot][target_level] = val;
        }
    }

    let mut curves = HashMap::with_capacity(col_particulars.len());
    for ((_, particular), curve) in col_particulars.into_iter().zip(curves_by_col) {
        // First-wins matches legacy std::map::insert at 0x00572920.
        curves.entry(particular).or_insert(curve);
    }
    Ok(curves)
}

#[derive(Clone, Copy)]
enum BitSlice {
    Hi16,
    Lo16,
}

#[derive(Clone, Copy)]
enum ExprOp {
    Add,
    Sub,
    Mul,
    Div,
}

/// Formats `entry.disc` for the given effective affinity percentage (`0x0060fef0..0x0061075f`).
#[must_use]
pub fn format_addenda_description(entry: &AddendaEntry, pct: i32) -> String {
    let mut out = String::with_capacity(entry.disc.len());
    let mut rest = entry.disc.as_str();
    while !rest.is_empty() {
        let Some(open) = rest.find('[') else {
            out.push_str(rest);
            break;
        };
        if open > 0 {
            out.push_str(&rest[..open]);
            rest = &rest[open..];
            continue;
        }
        let Some(close) = rest[1..].find(']').map(|idx| idx + 1) else {
            out.push_str(rest);
            break;
        };
        let token = &rest[..=close];
        rest = &rest[close + 1..];
        format_addenda_token(entry, token, pct, &mut out);
    }
    out
}

fn format_addenda_token(entry: &AddendaEntry, token: &str, pct: i32, out: &mut String) {
    let Some(inner) = token.strip_prefix('[') else {
        out.push_str(token);
        return;
    };
    let mut start = 0usize;
    for (idx, ch) in inner.char_indices() {
        match ch {
            '=' => start = idx + 1,
            '?' => {
                if idx > start {
                    out.push_str(&eval_addenda_expr(entry, &inner[start..idx], pct).to_string());
                }
                start = idx + 1;
            }
            ']' => {
                if idx > start {
                    out.push_str(&eval_addenda_expr(entry, &inner[start..idx], pct).to_string());
                }
                return;
            }
            _ => {}
        }
    }
    if inner.len() > start {
        out.push_str(&eval_addenda_expr(entry, &inner[start..], pct).to_string());
    }
}

fn eval_addenda_expr(entry: &AddendaEntry, expr: &str, pct: i32) -> i32 {
    if let Some((op_idx, op)) = expr.char_indices().find_map(|(idx, ch)| match ch {
        '+' => Some((idx, ExprOp::Add)),
        '-' => Some((idx, ExprOp::Sub)),
        '*' => Some((idx, ExprOp::Mul)),
        '/' => Some((idx, ExprOp::Div)),
        _ => None,
    }) {
        let lhs = eval_addenda_operand(entry, &expr[..op_idx], pct);
        let rhs = eval_addenda_operand(entry, &expr[op_idx + 1..], pct);
        match op {
            ExprOp::Add => lhs.wrapping_add(rhs),
            ExprOp::Sub => lhs.wrapping_sub(rhs),
            ExprOp::Mul => lhs.wrapping_mul(rhs),
            ExprOp::Div => {
                if rhs > 0 {
                    lhs.wrapping_div(rhs)
                } else {
                    0
                }
            }
        }
    } else {
        eval_addenda_operand(entry, expr, pct)
    }
}

fn eval_addenda_operand(entry: &AddendaEntry, operand: &str, pct: i32) -> i32 {
    if operand.is_empty() {
        return 0;
    }
    let literal = parse_c_atoi(operand.as_bytes());
    if literal != 0 {
        return literal;
    }
    let mut buf = [0u8; 16];
    let copy_len = operand.len().min(15);
    buf[..copy_len].copy_from_slice(&operand.as_bytes()[..copy_len]);
    let slice_bytes = &buf[..copy_len];
    if slice_bytes.is_empty() {
        return 0;
    }
    let bit_slice = match slice_bytes[slice_bytes.len() - 1] {
        b'<' => Some(BitSlice::Hi16),
        b'>' => Some(BitSlice::Lo16),
        _ => None,
    };
    let Some(digit_pos) = slice_bytes.iter().position(|b| matches!(b, b'1'..=b'9')) else {
        return 0;
    };
    let idx = usize::from(slice_bytes[digit_pos] - b'1');
    let prefix = &slice_bytes[..digit_pos];
    let (mut val, fixup) = match prefix {
        b"Value" => (entry.values[idx], entry.value_fixups[idx]),
        b"Time" => (entry.times[idx], i32::from(entry.time_fixups[idx] != 0)),
        b"Rate" => (entry.rates[idx], i32::from(entry.rate_fixups[idx] != 0)),
        _ => (0, 0),
    };

    match bit_slice {
        Some(BitSlice::Hi16) => val = (val >> 16) & 0xffff,
        Some(BitSlice::Lo16) => val &= 0xffff,
        None => {}
    }

    match fixup {
        0 => val.wrapping_mul(pct) / 100,
        1 => val,
        2 => (val & !0xffff).wrapping_add((val & 0xffff).wrapping_mul(pct) / 100),
        3 => {
            ((((val as u32) & 0xffff_0000).wrapping_mul(pct as u32)) / 100) as i32 + (val & 0xffff)
        }
        4 => {
            let hi = ((((val as u32) & 0xffff_0000).wrapping_mul(pct as u32)) / 100) as i32;
            let lo = (val & 0xffff).wrapping_mul(pct) / 100;
            hi.wrapping_add(lo)
        }
        _ => val,
    }
}

/// Resolves socketed `yếu quyết` appendices for a book item (`0x0041f42b..0x0041f4b6`, `0x00571620`, `0x00572470`).
#[must_use]
pub fn resolve_book_appendices(
    item: &ItemInstance,
    catalog: &ItemCatalog,
    appendix_catalog: &BookAppendixCatalog,
    bonus_0x18a: i32,
) -> Vec<ResolvedBookAppendix> {
    if item.key.genre != 0 || !matches!(item.key.detail, 0x6b | 0x70) {
        return Vec::new();
    }
    let Some(details) = item.details.as_ref().map(BookItemDetails::from_raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(4);
    for (slot_idx, &particular) in details.socketed_jue_particulars.iter().enumerate() {
        // Legacy KItem stores particulars as signed i16 and stops on the first empty/invalid slot.
        if particular == 0 || (particular as i16) <= 0 {
            break;
        }
        let Some(jue_tpl) = catalog.get(ItemKey {
            genre: 2,
            detail: 6,
            particular,
        }) else {
            break;
        };
        let Some(addenda_id) = jue_tpl.addenda_id().filter(|&id| id > 0) else {
            break;
        };
        let Some(entry) = appendix_catalog.get_addenda(addenda_id) else {
            break;
        };
        if !(1..=4).contains(&entry.addenda_type) {
            break;
        }
        let type_idx = usize::try_from(entry.addenda_type - 1).expect("1..=4");
        let pct = i32::from(details.affinities[type_idx]).wrapping_add(bonus_0x18a);
        let description = format_addenda_description(entry, pct);
        out.push(ResolvedBookAppendix {
            slot: slot_idx as u8,
            jue_particular: particular,
            addenda_id,
            addenda_type: entry.addenda_type as u8,
            icon_path: jue_tpl.resource_path().map(<[u8]>::to_vec),
            description,
        });
    }
    out
}
