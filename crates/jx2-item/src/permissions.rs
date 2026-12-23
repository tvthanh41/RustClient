use crate::{ItemInstance, ItemKey, ItemTemplate};
use jx2_data::{load_tab_bytes_from_vfs, DataError};
use jx2_vfs::Vfs;
use std::collections::HashSet;

pub const EQUIP_RECYCLE_TAB_PATH: &str = r"\settings\item\equip_recycle.txt";
pub const EQUIP_RECYCLE_ENHANCE_TAB_PATH: &str = r"\settings\item\equip_recycle_enhance.txt";

/// Errors returned when loading or parsing equipment recycle/split tables.
#[derive(Debug, thiserror::Error)]
pub enum EquipRecycleTableError {
    #[error("cannot load equip recycle table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("missing required column {column} in {path}")]
    MissingColumn {
        path: &'static str,
        column: &'static str,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EquipRecycleRule {
    genre: (u8, u8),
    detail: (u8, u8),
    particular: (u16, u16),
    enhance_type: u16,
}

impl EquipRecycleRule {
    fn matches(&self, key: ItemKey) -> bool {
        (self.genre.0..=self.genre.1).contains(&key.genre)
            && (self.detail.0..=self.detail.1).contains(&key.detail)
            && (self.particular.0..=self.particular.1).contains(&key.particular)
    }
}

/// Loaded `\settings\item\equip_recycle.txt` and `\settings\item\equip_recycle_enhance.txt`
/// tables used to evaluate `KItem::CanOp(15)` (`can_split`, `z_unpacked.exe 0x004b93fd`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EquipRecycleTable {
    rules: Vec<EquipRecycleRule>,
    enhance_rules: Option<HashSet<(u16, u8)>>,
}

impl EquipRecycleTable {
    /// Loads `\settings\item\equip_recycle.txt` (and optional `equip_recycle_enhance.txt`) from VFS.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, EquipRecycleTableError> {
        let recycle_bytes =
            load_tab_bytes_from_vfs(vfs, EQUIP_RECYCLE_TAB_PATH).map_err(|source| {
                EquipRecycleTableError::Table {
                    path: EQUIP_RECYCLE_TAB_PATH,
                    source,
                }
            })?;
        let enhance_bytes = match load_tab_bytes_from_vfs(vfs, EQUIP_RECYCLE_ENHANCE_TAB_PATH) {
            Ok(bytes) => Some(bytes),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(EquipRecycleTableError::Table {
                    path: EQUIP_RECYCLE_ENHANCE_TAB_PATH,
                    source,
                });
            }
        };
        Self::from_bytes(&recycle_bytes, enhance_bytes.as_deref())
    }

    /// Loads `\settings\item\equip_recycle.txt` (and optional `equip_recycle_enhance.txt`) from VFS,
    /// returning `Ok(None)` when `equip_recycle.txt` is absent (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §1 Claim 4).
    pub fn from_vfs_optional(vfs: &Vfs) -> Result<Option<Self>, EquipRecycleTableError> {
        match Self::from_vfs(vfs) {
            Ok(table) => Ok(Some(table)),
            Err(EquipRecycleTableError::Table {
                path,
                source: DataError::FileNotFound(_),
            }) if path == EQUIP_RECYCLE_TAB_PATH => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Parses raw TSV bytes for `equip_recycle.txt` and optional `equip_recycle_enhance.txt`.
    pub fn from_bytes(
        recycle_bytes: &[u8],
        enhance_bytes: Option<&[u8]>,
    ) -> Result<Self, EquipRecycleTableError> {
        let rules = parse_recycle_rules(recycle_bytes)?;
        let enhance_rules = match enhance_bytes {
            Some(bytes) => Some(parse_enhance_rules(bytes)?),
            None => None,
        };
        Ok(Self {
            rules,
            enhance_rules,
        })
    }

    /// Evaluates whether `(key, enhance)` is splittable/recyclable (`0x004b93fd`).
    #[must_use]
    pub fn can_recycle(&self, key: ItemKey, enhance: u8) -> bool {
        let Some(enhance_rules) = self.enhance_rules.as_ref() else {
            return false;
        };
        let Some(rule) = self.rules.iter().find(|rule| rule.matches(key)) else {
            return false;
        };
        enhance_rules.contains(&(rule.enhance_type, enhance))
    }

    /// Evaluates whether an `ItemInstance` is splittable/recyclable (`[item+0xbb0]` when identified).
    #[must_use]
    pub fn can_recycle_item(&self, item: &ItemInstance) -> bool {
        let enhance = item
            .details
            .as_ref()
            .filter(|d| {
                (u32::from_le_bytes([
                    d.fields[0x15],
                    d.fields[0x16],
                    d.fields[0x17],
                    d.fields[0x18],
                ]) & 0x1)
                    != 0
            })
            .map_or(0, |d| d.fields[0x19]);
        self.can_recycle(item.key, enhance)
    }
}

fn parse_strict_u8(cell: &[u8]) -> Option<u8> {
    let raw = cell.trim_ascii();
    if raw.is_empty() || !raw.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(raw).ok()?.parse::<u8>().ok()
}

fn parse_strict_u16(cell: &[u8]) -> Option<u16> {
    let raw = cell.trim_ascii();
    if raw.is_empty() || !raw.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(raw).ok()?.parse::<u16>().ok()
}

fn parse_strict_range<T: Ord + Copy>(
    cell: &[u8],
    parse_one: fn(&[u8]) -> Option<T>,
) -> Option<(T, T)> {
    let raw = cell.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    if let Some(pos) = raw.iter().position(|&b| b == b';') {
        let a = parse_one(&raw[..pos])?;
        let b = parse_one(&raw[pos + 1..])?;
        Some((a.min(b), a.max(b)))
    } else {
        let v = parse_one(raw)?;
        Some((v, v))
    }
}

fn split_tsv_rows(bytes: &[u8]) -> impl Iterator<Item = Vec<&[u8]>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .map(|line| line.split(|&b| b == b'\t').collect())
}

fn find_header_col(
    cols: &[&[u8]],
    name: &'static str,
    path: &'static str,
) -> Result<usize, EquipRecycleTableError> {
    cols.iter()
        .position(|c| c.trim_ascii() == name.as_bytes())
        .ok_or(EquipRecycleTableError::MissingColumn { path, column: name })
}

fn parse_recycle_rules(bytes: &[u8]) -> Result<Vec<EquipRecycleRule>, EquipRecycleTableError> {
    let mut rows = split_tsv_rows(bytes);
    let Some(header) = rows.next() else {
        return Err(EquipRecycleTableError::MissingColumn {
            path: EQUIP_RECYCLE_TAB_PATH,
            column: "nG",
        });
    };
    let g_col = find_header_col(&header, "nG", EQUIP_RECYCLE_TAB_PATH)?;
    let d_col = find_header_col(&header, "nD", EQUIP_RECYCLE_TAB_PATH)?;
    let p_col = find_header_col(&header, "nP", EQUIP_RECYCLE_TAB_PATH)?;
    let enh_col = header.iter().position(|c| c.trim_ascii() == b"EnhanceType");

    // LoadMainCfg (`0x0043a840`) starts at 1-based row 3, skipping row 2 TCVN3 description.
    let _ = rows.next();

    let mut rules = Vec::new();
    for cols in rows {
        if cols.len() == 1 && cols[0].is_empty() {
            continue;
        }
        let (Some(g), Some(d), Some(p)) = (
            cols.get(g_col)
                .and_then(|b| parse_strict_range(b, parse_strict_u8)),
            cols.get(d_col)
                .and_then(|b| parse_strict_range(b, parse_strict_u8)),
            cols.get(p_col)
                .and_then(|b| parse_strict_range(b, parse_strict_u16)),
        ) else {
            continue;
        };
        let enhance_type = match enh_col.and_then(|c| cols.get(c)) {
            Some(cell) if !cell.trim_ascii().is_empty() => {
                let Some(val) = parse_strict_u16(cell) else {
                    continue;
                };
                val
            }
            _ => 0,
        };
        rules.push(EquipRecycleRule {
            genre: g,
            detail: d,
            particular: p,
            enhance_type,
        });
    }
    Ok(rules)
}

fn parse_enhance_rules(bytes: &[u8]) -> Result<HashSet<(u16, u8)>, EquipRecycleTableError> {
    let mut rows = split_tsv_rows(bytes);
    let Some(header) = rows.next() else {
        return Err(EquipRecycleTableError::MissingColumn {
            path: EQUIP_RECYCLE_ENHANCE_TAB_PATH,
            column: "EnhanceType",
        });
    };
    let type_col = find_header_col(&header, "EnhanceType", EQUIP_RECYCLE_ENHANCE_TAB_PATH)?;
    let enh_col = find_header_col(&header, "Enhance", EQUIP_RECYCLE_ENHANCE_TAB_PATH)?;

    // LoadEnhanceCfg (`0x0043b19b`) starts at 1-based row 3, skipping row 2 TCVN3 description.
    let _ = rows.next();

    let mut set = HashSet::new();
    for cols in rows {
        if cols.len() == 1 && cols[0].is_empty() {
            continue;
        }
        let (Some(t_raw), Some(e_raw)) = (cols.get(type_col), cols.get(enh_col)) else {
            continue;
        };
        let (Some(t), Some(e)) = (parse_strict_u16(t_raw), parse_strict_u8(e_raw)) else {
            continue;
        };
        set.insert((t, e));
    }
    Ok(set)
}

/// Evaluation result for one legacy item permission token (`KItem::CanOp`, `0x004b88d0`).
/// See `docs/evidence/item-tooltip-formatting.md`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemPermissionState {
    Allowed,
    Denied,
    Unknown,
}

/// Runtime inputs for evaluating legacy item permissions (`Bán tiệm`, `Giao dịch`, `Vứt bỏ`, `Tách`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ItemPermissionContext {
    /// Runtime item flags from `RawItemDetails.fields[0x15..0x19]` (`KItem[+0xc14]`).
    /// `None` for template-only previews without an item instance.
    pub item_flags: Option<u32>,
    /// Player state `[player+0xae]` checked when `item_flags & (0x200 | 0x800) != 0`.
    pub player_state_ae: Option<i32>,
    /// Runtime item field `[item+0xc00]` checked for trade when `item_flags & 0x40 != 0`.
    pub item_flag_c00: Option<u32>,
    /// Split-table evaluation (`0x43a6e0` / `[item+0xbb0]`) when available.
    pub can_split: Option<bool>,
}

impl ItemPermissionContext {
    /// Extracts available runtime permission inputs from an item instance
    /// (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §1 Claim 4).
    #[must_use]
    pub fn from_item(item: &ItemInstance) -> Self {
        let item_flags = item.details.as_ref().map(|d| {
            u32::from_le_bytes([
                d.fields[0x15],
                d.fields[0x16],
                d.fields[0x17],
                d.fields[0x18],
            ])
        });
        Self {
            item_flags,
            player_state_ae: None,
            item_flag_c00: None,
            can_split: None,
        }
    }

    /// Extracts runtime permission inputs from an item instance and optional `EquipRecycleTable`
    /// (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §1 Claim 4).
    #[must_use]
    pub fn from_item_with_recycle_table(
        item: &ItemInstance,
        recycle_table: Option<&EquipRecycleTable>,
    ) -> Self {
        let mut ctx = Self::from_item(item);
        if item.details.is_some() {
            ctx.can_split = recycle_table.map(|tbl| tbl.can_recycle_item(item));
        }
        ctx
    }

    /// Populates `can_split` from `recycle_table` when runtime item details are present.
    #[must_use]
    pub fn with_recycle_table(
        mut self,
        item: &ItemInstance,
        recycle_table: Option<&EquipRecycleTable>,
    ) -> Self {
        if item.details.is_some() {
            self.can_split = recycle_table.map(|tbl| tbl.can_recycle_item(item));
        }
        self
    }
}

/// Evaluated legacy tooltip permission states in legacy display order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemPermissions {
    pub sell: ItemPermissionState,
    pub trade: ItemPermissionState,
    pub drop: ItemPermissionState,
    pub split: ItemPermissionState,
}

fn check_player_ae(flags: u32, player_state_ae: Option<i32>) -> ItemPermissionState {
    if (flags & (0x200 | 0x800)) != 0 {
        match player_state_ae {
            Some(ae) if ae >= 1 => ItemPermissionState::Allowed,
            Some(_) => ItemPermissionState::Denied,
            None => ItemPermissionState::Unknown,
        }
    } else {
        ItemPermissionState::Allowed
    }
}

/// Evaluates `Bán tiệm`, `Giao dịch`, `Vứt bỏ`, and `Tách` using legacy `KItem::CanOp` (`0x004b88d0`).
/// See `docs/evidence/item-tooltip-formatting.md`.
#[must_use]
pub fn evaluate_item_permissions(
    template: Option<&ItemTemplate>,
    ctx: ItemPermissionContext,
) -> ItemPermissions {
    let trade_flag = template.and_then(ItemTemplate::trade_flag_raw);
    let drop_flag = template.and_then(ItemTemplate::drop_flag_raw);

    // Case 1 (`0x004b890a`): Bán tiệm
    let sell = if ctx
        .item_flags
        .is_some_and(|f| (f & (0x10 | 0x20000 | 0x40)) != 0)
        || trade_flag.is_some_and(|v| matches!(v, 1 | 3 | 5))
    {
        ItemPermissionState::Denied
    } else if let (Some(_), Some(flags)) = (trade_flag, ctx.item_flags) {
        check_player_ae(flags, ctx.player_state_ae)
    } else {
        ItemPermissionState::Unknown
    };

    // Case 2 (`0x004b8abb`): Giao dịch
    let trade = if ctx
        .item_flags
        .is_some_and(|f| (f & (0x10 | 0x08 | 0x80 | 0x20000)) != 0)
    {
        ItemPermissionState::Denied
    } else if let (Some(col25), Some(flags)) = (trade_flag, ctx.item_flags) {
        if !matches!(col25, 0 | 3 | 4 | 5) && (flags & (0x20 | 0x04)) == 0 {
            ItemPermissionState::Denied
        } else if (flags & 0x40) != 0 {
            match ctx.item_flag_c00 {
                Some(0) => ItemPermissionState::Denied,
                Some(_) => check_player_ae(flags, ctx.player_state_ae),
                None => ItemPermissionState::Unknown,
            }
        } else {
            check_player_ae(flags, ctx.player_state_ae)
        }
    } else {
        ItemPermissionState::Unknown
    };

    // Case 6 (`0x004b8d0c`): Vứt bỏ
    let drop = if ctx
        .item_flags
        .is_some_and(|f| (f & (0x10 | 0x08 | 0x40 | 0x20000)) != 0)
        || drop_flag.is_some_and(|v| v != 0)
    {
        ItemPermissionState::Denied
    } else if let (Some(0), Some(flags)) = (drop_flag, ctx.item_flags) {
        check_player_ae(flags, ctx.player_state_ae)
    } else {
        ItemPermissionState::Unknown
    };

    // Case 15 (`0x004b93fd`): Tách
    let split = match ctx.can_split {
        Some(true) => ItemPermissionState::Allowed,
        Some(false) => ItemPermissionState::Denied,
        None => ItemPermissionState::Unknown,
    };

    ItemPermissions {
        sell,
        trade,
        drop,
        split,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ItemCatalog, ItemKey};

    fn make_template(col25: &str, col26: &str) -> ItemTemplate {
        let mut cols: Vec<&str> = vec![""; 28];
        cols[0] = "TestItem";
        cols[1] = "0";
        cols[2] = "103";
        cols[3] = "1";
        cols[25] = col25;
        cols[26] = col26;
        let tsv = format!("{}\n{}\n", vec!["Col"; 28].join("\t"), cols.join("\t"));
        let mut catalog = ItemCatalog::default();
        catalog.parse_table_bytes(tsv.as_bytes());
        catalog
            .get(ItemKey {
                genre: 0,
                detail: 103,
                particular: 1,
            })
            .cloned()
            .expect("template")
    }

    #[test]
    fn evaluates_sell_trade_drop_and_split_branches() {
        let normal = make_template("0", "0");
        let p = evaluate_item_permissions(
            Some(&normal),
            ItemPermissionContext {
                item_flags: Some(0x1),
                ..Default::default()
            },
        );
        assert_eq!(p.sell, ItemPermissionState::Allowed);
        assert_eq!(p.trade, ItemPermissionState::Allowed);
        assert_eq!(p.drop, ItemPermissionState::Allowed);
        assert_eq!(p.split, ItemPermissionState::Unknown);

        // col25 = 1 denies sell & trade unless runtime override 0x20/0x04 allows trade.
        let no_sell_trade = make_template("1", "1");
        let p_denied = evaluate_item_permissions(
            Some(&no_sell_trade),
            ItemPermissionContext {
                item_flags: Some(0x1),
                ..Default::default()
            },
        );
        assert_eq!(p_denied.sell, ItemPermissionState::Denied);
        assert_eq!(p_denied.trade, ItemPermissionState::Denied);
        assert_eq!(p_denied.drop, ItemPermissionState::Denied);

        let p_trade_override = evaluate_item_permissions(
            Some(&no_sell_trade),
            ItemPermissionContext {
                item_flags: Some(0x1 | 0x20),
                can_split: Some(false),
                ..Default::default()
            },
        );
        assert_eq!(p_trade_override.sell, ItemPermissionState::Denied);
        assert_eq!(p_trade_override.trade, ItemPermissionState::Allowed);
        assert_eq!(p_trade_override.drop, ItemPermissionState::Denied);
        assert_eq!(p_trade_override.split, ItemPermissionState::Denied);

        // Template-only preview: col25=1 still denies sell, col26=1 denies drop, trade stays Unknown.
        let p_tpl =
            evaluate_item_permissions(Some(&no_sell_trade), ItemPermissionContext::default());
        assert_eq!(p_tpl.sell, ItemPermissionState::Denied);
        assert_eq!(p_tpl.trade, ItemPermissionState::Unknown);
        assert_eq!(p_tpl.drop, ItemPermissionState::Denied);
        assert_eq!(p_tpl.split, ItemPermissionState::Unknown);

        // Flags 0x200 require player_state_ae >= 1.
        let p_ae_unknown = evaluate_item_permissions(
            Some(&normal),
            ItemPermissionContext {
                item_flags: Some(0x200),
                ..Default::default()
            },
        );
        assert_eq!(p_ae_unknown.sell, ItemPermissionState::Unknown);
        assert_eq!(p_ae_unknown.trade, ItemPermissionState::Unknown);
        assert_eq!(p_ae_unknown.drop, ItemPermissionState::Unknown);

        let p_ae_ok = evaluate_item_permissions(
            Some(&normal),
            ItemPermissionContext {
                item_flags: Some(0x200),
                player_state_ae: Some(1),
                can_split: Some(true),
                ..Default::default()
            },
        );
        assert_eq!(p_ae_ok.sell, ItemPermissionState::Allowed);
        assert_eq!(p_ae_ok.trade, ItemPermissionState::Allowed);
        assert_eq!(p_ae_ok.drop, ItemPermissionState::Allowed);
        assert_eq!(p_ae_ok.split, ItemPermissionState::Allowed);

        // Flag 0x40 denies sell/drop and gates trade on item_flag_c00 != 0.
        let p_flag40_unk = evaluate_item_permissions(
            Some(&normal),
            ItemPermissionContext {
                item_flags: Some(0x40),
                ..Default::default()
            },
        );
        assert_eq!(p_flag40_unk.sell, ItemPermissionState::Denied);
        assert_eq!(p_flag40_unk.drop, ItemPermissionState::Denied);
        assert_eq!(p_flag40_unk.trade, ItemPermissionState::Unknown);

        let p_flag40_zero = evaluate_item_permissions(
            Some(&normal),
            ItemPermissionContext {
                item_flags: Some(0x40),
                item_flag_c00: Some(0),
                ..Default::default()
            },
        );
        assert_eq!(p_flag40_zero.trade, ItemPermissionState::Denied);
    }

    #[test]
    fn book_col25_packed_pair_is_zeroed_and_trade_allowed() {
        let make_row = |detail: u8, particular: u16, col25: &str, col26: &str| {
            let mut cols: Vec<String> = vec![String::new(); 28];
            cols[0] = format!("Item_{detail}_{particular}");
            cols[1] = "0".to_string();
            cols[2] = detail.to_string();
            cols[3] = particular.to_string();
            cols[25] = col25.to_string();
            cols[26] = col26.to_string();
            cols.join("\t")
        };
        let header = vec!["Col"; 28].join("\t");
        let main_book_row = make_row(0x6b, 30051, "0;60", "0");
        let sub_book_row = make_row(0x70, 30052, "0;60", "0");
        let equip_row = make_row(103, 1, "0;60", "0");
        let tsv = format!("{header}\n{main_book_row}\n{sub_book_row}\n{equip_row}\n");
        let mut catalog = ItemCatalog::default();
        catalog.parse_table_bytes(tsv.as_bytes());

        let ctx = ItemPermissionContext {
            item_flags: Some(0x1),
            ..Default::default()
        };

        for (detail, particular) in [(0x6b, 30051), (0x70, 30052)] {
            let book = catalog
                .get(ItemKey {
                    genre: 0,
                    detail,
                    particular,
                })
                .expect("book template");
            assert_eq!(book.trade_flag_raw(), Some(0));
            let perms = evaluate_item_permissions(Some(book), ctx);
            assert_eq!(perms.sell, ItemPermissionState::Allowed);
            assert_eq!(perms.trade, ItemPermissionState::Allowed);
            assert_eq!(perms.drop, ItemPermissionState::Allowed);
        }

        // Non-book items retain the packed `(b << 16) + a` value (`0;60` -> `0x003c0000`) and deny trade.
        let equip = catalog
            .get(ItemKey {
                genre: 0,
                detail: 103,
                particular: 1,
            })
            .expect("equip template");
        assert_eq!(equip.trade_flag_raw(), Some(0x003c_0000));
        let equip_perms = evaluate_item_permissions(Some(equip), ctx);
        assert_eq!(equip_perms.trade, ItemPermissionState::Denied);
    }

    #[test]
    fn equip_recycle_table_evaluates_can_split_with_ranges_and_enhance() {
        let recycle_tsv = concat!(
            "ID\tTips\tnG\tnD\tnP\tEnhanceType\n",
            "Group\tTip\tG\tD\tP\tEnh\n",
            "#1\tWeapon\t0\t3\t30207\t1\n",
            "#11\tPattern\t0\t113;117\t11;20\t2\n",
        );
        let enhance_tsv = concat!(
            "EnhanceType\tEnhance\tgG1\n",
            "\tLv\tG\n",
            "1\t0\t2\n",
            "1\t7\t2\n",
            "2\t0\t2\n",
        );
        let table =
            EquipRecycleTable::from_bytes(recycle_tsv.as_bytes(), Some(enhance_tsv.as_bytes()))
                .expect("parse recycle table");

        let mut fields = [0u8; 0x51];
        fields[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());
        fields[0x19] = 7;

        let valid_weapon = ItemInstance::new(
            1,
            ItemKey {
                genre: 0,
                detail: 3,
                particular: 30207,
            },
            None,
            None,
            Some(crate::RawItemDetails {
                fields,
                custom_tail: Vec::new(),
            }),
        )
        .expect("weapon");
        let ctx_ok =
            ItemPermissionContext::from_item_with_recycle_table(&valid_weapon, Some(&table));
        assert_eq!(ctx_ok.can_split, Some(true));
        assert_eq!(
            evaluate_item_permissions(None, ctx_ok).split,
            ItemPermissionState::Allowed
        );

        let mut fields_bad_enh = fields;
        fields_bad_enh[0x19] = 8;
        let bad_enh_weapon = ItemInstance::new(
            2,
            ItemKey {
                genre: 0,
                detail: 3,
                particular: 30207,
            },
            None,
            None,
            Some(crate::RawItemDetails {
                fields: fields_bad_enh,
                custom_tail: Vec::new(),
            }),
        )
        .expect("weapon");
        let ctx_bad_enh =
            ItemPermissionContext::from_item_with_recycle_table(&bad_enh_weapon, Some(&table));
        assert_eq!(ctx_bad_enh.can_split, Some(false));
        assert_eq!(
            evaluate_item_permissions(None, ctx_bad_enh).split,
            ItemPermissionState::Denied
        );

        let mut fields_pattern = [0u8; 0x51];
        fields_pattern[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());
        let range_item = ItemInstance::new(
            3,
            ItemKey {
                genre: 0,
                detail: 115,
                particular: 15,
            },
            None,
            None,
            Some(crate::RawItemDetails {
                fields: fields_pattern,
                custom_tail: Vec::new(),
            }),
        )
        .expect("pattern");
        assert!(table.can_recycle_item(&range_item));

        let ctx_no_table = ItemPermissionContext::from_item_with_recycle_table(&range_item, None);
        assert_eq!(ctx_no_table.can_split, None);
        assert_eq!(
            evaluate_item_permissions(None, ctx_no_table).split,
            ItemPermissionState::Unknown
        );
    }

    #[test]
    fn equip_recycle_table_skips_row2_rejects_non_digits_requires_enhance_and_uses_first_match() {
        // Row 2 has valid-looking digits in both TSVs that must be skipped, and row 3 has non-digit text
        // that must be rejected rather than parsed as 0 by atoi.
        let recycle_tsv = concat!(
            "ID\tTips\tnG\tnD\tnP\tEnhanceType\n",
            "#0\tRow2Desc\t0\t99\t500\t1\n",
            "#bad\tBadText\tabc\tdef\tghi\t1\n",
            "#first\tFirstMatch\t0\t3\t30207\t1\n",
            "#second\tShadowedMatch\t0\t3\t30207\t2\n",
        );
        let enhance_tsv = concat!(
            "EnhanceType\tEnhance\tgG1\n",
            "1\t9\t2\n",
            "1\t0\t2\n",
            "2\t7\t2\n",
        );

        // Missing or empty enhance table must deny recycling rather than accepting all levels.
        let missing_enh =
            EquipRecycleTable::from_bytes(recycle_tsv.as_bytes(), None).expect("no enhance table");
        assert!(!missing_enh.can_recycle(
            ItemKey {
                genre: 0,
                detail: 3,
                particular: 30207,
            },
            0
        ));
        let empty_enh = EquipRecycleTable::from_bytes(
            recycle_tsv.as_bytes(),
            Some(b"EnhanceType\tEnhance\tgG1\n1\t0\t2\n"),
        )
        .expect("empty enhance table after row 2");
        assert!(!empty_enh.can_recycle(
            ItemKey {
                genre: 0,
                detail: 3,
                particular: 30207,
            },
            0
        ));

        let table =
            EquipRecycleTable::from_bytes(recycle_tsv.as_bytes(), Some(enhance_tsv.as_bytes()))
                .expect("valid recycle table");

        // Row-2 entries in both main (0,99,500) and enhance (1,9) must be skipped.
        assert!(!table.can_recycle(
            ItemKey {
                genre: 0,
                detail: 99,
                particular: 500,
            },
            0
        ));
        assert!(!table.can_recycle(
            ItemKey {
                genre: 0,
                detail: 3,
                particular: 30207,
            },
            9
        ));

        // Non-digit row must not be coerced to (0, 0, 0).
        assert!(!table.can_recycle(
            ItemKey {
                genre: 0,
                detail: 0,
                particular: 0,
            },
            0
        ));

        // First-entry precedence: (0,3,30207) binds to EnhanceType=1 (allows 0, rejects 7 from shadowed rule 2).
        let key = ItemKey {
            genre: 0,
            detail: 3,
            particular: 30207,
        };
        assert!(table.can_recycle(key, 0));
        assert!(!table.can_recycle(key, 7));
    }
}
