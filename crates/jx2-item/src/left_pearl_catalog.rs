use std::collections::BTreeMap;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8};
use jx2_vfs::Vfs;

use crate::ItemKey;

// See docs/evidence/character-progression-systems-parity.md (§3.1, Addendum 2026-12-18).
pub const LEFT_PEARL_SUIT_PATH: &str = r"\settings\item\left_pearl\left_pearl_suit.txt";
pub const LEFT_PEARL_ATTR_PATH: &str = r"\settings\item\left_pearl\left_pearl_attr.txt"; // plaintext
pub const LEFT_PEARL_QUENCH_PATH: &str = r"\settings\item\left_pearl\left_pearl_quench.txt";
pub const LEFT_PEARL_QUENCH_MAX_PATH: &str =
    r"\settings\item\left_pearl\left_pearl_quenchmaxnum.txt";
pub const LEFT_PEARL_DISASSEMBLY_PATH: &str =
    r"\settings\item\left_pearl\left_pearl_disassembly.txt";
pub const LEFT_PEARL_DISASSEMBLY_WHITELIST_PATH: &str =
    r"\settings\item\left_pearl\left_pearl_disassembly_whitelist.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftPearlSuitRow {
    pub suit_id: i32,
    pub name: String,
    pub permutation: Vec<i32>,
    pub suit_lv: i32,
    pub color_tag: String,
    pub attr_id_1: Option<i32>,
    pub attr_lv_1: Option<i32>,
    pub attr_id_2: Option<i32>,
    pub attr_lv_2: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftPearlAttrLevel {
    /// Raw trimmed value: integer, pipe-delimited (`"920|930|1000"`), or semicolon pair (`"100;40"`).
    pub value: String,
    pub probability: i32,
    pub time: i32,
}

impl LeftPearlAttrLevel {
    #[must_use]
    pub fn value_as_i32(&self) -> Option<i32> {
        self.value.parse::<i32>().ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftPearlAttrRow {
    pub attr_id: i32,
    pub attribute: String,
    pub event_type: i32,
    pub description: String,
    pub levels: [Option<LeftPearlAttrLevel>; 8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftPearlQuenchTier {
    pub money_need: i32,
    pub item_need: Option<(ItemKey, u32)>,
    pub success_rate: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftPearlQuenchRow {
    pub quench_num: i32,
    pub tiers: [Option<LeftPearlQuenchTier>; 8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftPearlDisassemblyRow {
    pub quench_num: i32,
    pub pearl_level: i32,
    pub item_num: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftPearlWhitelistRule {
    pub genre: u8,
    pub detail: u8,
    /// Specific particular ID, or `-1` wildcard matching any particular for `(genre, detail)`.
    pub particular: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftPearlRuleCatalog {
    suits: BTreeMap<(i32, i32), LeftPearlSuitRow>,
    attrs: BTreeMap<i32, LeftPearlAttrRow>,
    quenches: BTreeMap<i32, LeftPearlQuenchRow>,
    quench_max: BTreeMap<i32, i32>,
    disassemblies: BTreeMap<(i32, i32), LeftPearlDisassemblyRow>,
    whitelist: Vec<LeftPearlWhitelistRule>,
}

impl LeftPearlRuleCatalog {
    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Self {
        let suits = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_SUIT_PATH)
            .map(|b| parse_suits(&b))
            .unwrap_or_default();
        let attrs = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_ATTR_PATH)
            .map(|b| parse_attrs(&b))
            .unwrap_or_default();
        let quenches = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_QUENCH_PATH)
            .map(|b| parse_quenches(&b))
            .unwrap_or_default();
        let quench_max = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_QUENCH_MAX_PATH)
            .map(|b| parse_quench_max(&b))
            .unwrap_or_default();
        let disassemblies = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_DISASSEMBLY_PATH)
            .map(|b| parse_disassemblies(&b))
            .unwrap_or_default();
        let whitelist = load_tab_bytes_from_vfs(vfs, LEFT_PEARL_DISASSEMBLY_WHITELIST_PATH)
            .map(|b| parse_whitelist(&b))
            .unwrap_or_default();

        Self {
            suits,
            attrs,
            quenches,
            quench_max,
            disassemblies,
            whitelist,
        }
    }

    #[must_use]
    pub fn suit(&self, suit_id: i32, suit_lv: i32) -> Option<&LeftPearlSuitRow> {
        self.suits.get(&(suit_id, suit_lv))
    }

    #[must_use]
    pub fn attr(&self, attr_id: i32) -> Option<&LeftPearlAttrRow> {
        self.attrs.get(&attr_id)
    }

    #[must_use]
    pub fn quench(&self, quench_num: i32) -> Option<&LeftPearlQuenchRow> {
        self.quenches.get(&quench_num)
    }

    #[must_use]
    pub fn quench_max(&self, pearl_level: i32) -> Option<i32> {
        self.quench_max.get(&pearl_level).copied()
    }

    #[must_use]
    pub fn disassembly(
        &self,
        quench_num: i32,
        pearl_level: i32,
    ) -> Option<&LeftPearlDisassemblyRow> {
        self.disassemblies.get(&(quench_num, pearl_level))
    }

    #[must_use]
    pub fn is_disassembly_whitelisted(&self, key: ItemKey) -> bool {
        self.whitelist.iter().any(|r| {
            r.genre == key.genre
                && r.detail == key.detail
                && (r.particular == -1 || r.particular == i32::from(key.particular))
        })
    }
}

fn tsv_rows(bytes: &[u8]) -> impl Iterator<Item = Vec<&[u8]>> {
    bytes.split(|&b| b == b'\n').filter_map(|raw_line| {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.iter().all(|b| b.is_ascii_whitespace()) {
            return None;
        }
        Some(line.split(|&b| b == b'\t').collect())
    })
}

fn trimmed_cell(cols: &[&[u8]], idx: usize) -> Option<String> {
    let raw = cols.get(idx)?;
    Some(tcvn3_to_utf8(raw).trim().to_string())
}

fn parse_cell<T: std::str::FromStr>(cols: &[&[u8]], idx: usize) -> Option<T> {
    let raw = cols.get(idx)?;
    std::str::from_utf8(raw).ok()?.trim().parse::<T>().ok()
}

fn decode_cell(cols: &[&[u8]], idx: usize) -> String {
    cols.get(idx)
        .map(|raw| tcvn3_to_utf8(raw))
        .unwrap_or_default()
}

fn parse_csv_i32_list(raw: &str) -> Vec<i32> {
    raw.split(',')
        .filter_map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<i32>().ok()
            }
        })
        .collect()
}

fn parse_item_need(raw: &str) -> Option<(ItemKey, u32)> {
    let mut parts = raw.split(';').map(str::trim);
    let genre = parts.next()?.parse::<u8>().ok()?;
    let detail = parts.next()?.parse::<u8>().ok()?;
    let particular = parts.next()?.parse::<u16>().ok()?;
    let count = parts.next()?.parse::<u32>().ok()?;
    Some((
        ItemKey {
            genre,
            detail,
            particular,
        },
        count,
    ))
}

fn parse_suits(bytes: &[u8]) -> BTreeMap<(i32, i32), LeftPearlSuitRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes) {
        let Some(suit_id) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let suit_lv = parse_cell::<i32>(&cols, 3).unwrap_or(0);
        let permutation = trimmed_cell(&cols, 2)
            .map(|s| parse_csv_i32_list(&s))
            .unwrap_or_default();
        // Cols 9..54 (AttrID3_*/AttrLv3_*/AttrID4/AttrLv4) are intentionally skipped.
        out.insert(
            (suit_id, suit_lv),
            LeftPearlSuitRow {
                suit_id,
                name: decode_cell(&cols, 1),
                permutation,
                suit_lv,
                color_tag: trimmed_cell(&cols, 4).unwrap_or_default(),
                attr_id_1: parse_cell::<i32>(&cols, 5),
                attr_lv_1: parse_cell::<i32>(&cols, 6),
                attr_id_2: parse_cell::<i32>(&cols, 7),
                attr_lv_2: parse_cell::<i32>(&cols, 8),
            },
        );
    }
    out
}

fn parse_attrs(bytes: &[u8]) -> BTreeMap<i32, LeftPearlAttrRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes) {
        let Some(attr_id) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let levels = std::array::from_fn(|i| {
            let base = 4 + i * 3;
            let value = trimmed_cell(&cols, base)?;
            if value.is_empty() {
                return None;
            }
            Some(LeftPearlAttrLevel {
                value,
                probability: parse_cell::<i32>(&cols, base + 1).unwrap_or(0),
                time: parse_cell::<i32>(&cols, base + 2).unwrap_or(0),
            })
        });
        out.insert(
            attr_id,
            LeftPearlAttrRow {
                attr_id,
                attribute: trimmed_cell(&cols, 1).unwrap_or_default(),
                event_type: parse_cell::<i32>(&cols, 2).unwrap_or(0),
                description: decode_cell(&cols, 3),
                levels,
            },
        );
    }
    out
}

fn parse_quenches(bytes: &[u8]) -> BTreeMap<i32, LeftPearlQuenchRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes) {
        let Some(quench_num) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let tiers = std::array::from_fn(|i| {
            let base = 1 + i * 3;
            let money_raw = trimmed_cell(&cols, base).unwrap_or_default();
            let item_raw = trimmed_cell(&cols, base + 1).unwrap_or_default();
            let rate_raw = trimmed_cell(&cols, base + 2).unwrap_or_default();
            if money_raw.is_empty() && item_raw.is_empty() && rate_raw.is_empty() {
                return None;
            }
            Some(LeftPearlQuenchTier {
                money_need: money_raw.parse::<i32>().unwrap_or(0),
                item_need: parse_item_need(&item_raw),
                success_rate: rate_raw.parse::<i32>().unwrap_or(0),
            })
        });
        out.insert(quench_num, LeftPearlQuenchRow { quench_num, tiers });
    }
    out
}

fn parse_quench_max(bytes: &[u8]) -> BTreeMap<i32, i32> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes) {
        if let (Some(pearl_level), Some(max_quench)) =
            (parse_cell::<i32>(&cols, 0), parse_cell::<i32>(&cols, 1))
        {
            out.insert(pearl_level, max_quench);
        }
    }
    out
}

fn parse_disassemblies(bytes: &[u8]) -> BTreeMap<(i32, i32), LeftPearlDisassemblyRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes) {
        let (Some(quench_num), Some(pearl_level)) =
            (parse_cell::<i32>(&cols, 0), parse_cell::<i32>(&cols, 1))
        else {
            continue;
        };
        let item_num = parse_cell::<i32>(&cols, 2).unwrap_or(0);
        out.insert(
            (quench_num, pearl_level),
            LeftPearlDisassemblyRow {
                quench_num,
                pearl_level,
                item_num,
            },
        );
    }
    out
}

fn parse_whitelist(bytes: &[u8]) -> Vec<LeftPearlWhitelistRule> {
    let mut out = Vec::new();
    for cols in tsv_rows(bytes) {
        let (Some(genre), Some(detail), Some(particular)) = (
            parse_cell::<u8>(&cols, 0),
            parse_cell::<u8>(&cols, 1),
            parse_cell::<i32>(&cols, 2),
        ) else {
            continue;
        };
        out.push(LeftPearlWhitelistRule {
            genre,
            detail,
            particular,
        });
    }
    out
}
