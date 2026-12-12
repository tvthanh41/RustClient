use crate::{ItemInstance, ItemTemplate};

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
    /// Extracts available runtime permission inputs from an item instance.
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
}
