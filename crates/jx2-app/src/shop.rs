use std::collections::{BTreeSet, HashMap, HashSet};
use std::num::NonZeroU16;

use jx2_item::{
    EquipShopCatalog, EquipShopExchange, EquipShopGood, EquipShopItemSpec, EquipShopVMoneyCost,
    IbShopCatalog, IbShopItem, IbSortCategory, InventoryState, ItemCatalog, ItemInstance, ItemKey,
    ShopCatalog, ShopGoodsEntry, DEFAULT_COIN_ITEM_KEY, ROOM_BAG,
};
use jx2_protocol::{
    C2sNotify, C2sNotifyBig, C2sPlayerBuyCmd, C2sRepairItem, IbShopWireComponent,
    S2cIbShopPageEntry, S2cIbShopPageSync, S2cIbShopSortListSync,
};

/// Default merchant price scaling percentage (`100` = `100%`, `KBuySell::OpenSale` `0x64`).
pub const SHOP_DEFAULT_PRICE_RATE: u16 = 100;

/// Default page capacity for paginated merchant shop views (`KUiShop`).
pub const SHOP_DEFAULT_PAGE_SIZE: usize = 12;

/// Minimum per-purchase stack count (`KBuySell::Buy` `0x006fd163`).
pub const SHOP_MIN_BUY_COUNT: u16 = C2sPlayerBuyCmd::MIN_COUNT;

/// Maximum per-purchase stack count (`KBuySell::Buy` `0x006fd170`).
pub const SHOP_MAX_BUY_COUNT: u16 = C2sPlayerBuyCmd::MAX_COUNT;

/// Computes `floor(base_price_copper * price_rate / 100)` using exact integer arithmetic.
#[must_use]
pub fn scale_shop_silver_price(base_price_copper: u32, price_rate: u16) -> u32 {
    let scaled = (u64::from(base_price_copper).saturating_mul(u64::from(price_rate))) / 100;
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

/// Estimated silver payout and tax breakdown for selling one bag item (`SO2GameSvrD 0x0074f180`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellQuote {
    pub gross_copper: u32,
    pub tax_copper: u32,
    pub net_copper: u32,
    pub is_coin_override: bool,
    pub sellable: bool,
}

/// Estimates sell payout and `TxtCess` permille tax (`SO2GameSvrD 0x0074dda2` + `0x0074f180` + `0x006fda1c`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn estimate_sell_price(
    base_price: u32,
    coin_override: u32,
    unsellable: bool,
    skip_durability_and_half: bool,
    full_refund_flag: bool,
    cur_dur: u16,
    max_dur: u16,
    cess_permille: u16,
) -> SellQuote {
    if unsellable {
        return SellQuote {
            gross_copper: 0,
            tax_copper: 0,
            net_copper: 0,
            is_coin_override: false,
            sellable: false,
        };
    }
    if coin_override > 0 {
        return SellQuote {
            gross_copper: coin_override,
            tax_copper: 0,
            net_copper: coin_override,
            is_coin_override: true,
            sellable: true,
        };
    }
    let base_sell = if skip_durability_and_half {
        base_price
    } else if max_dur == 0 {
        0
    } else {
        let max_d = u32::from(max_dur);
        let cur_d = u32::from(cur_dur);
        let scaled = if base_price / 5 > max_d {
            (base_price / max_d).saturating_mul(cur_d)
        } else {
            u32::try_from((u64::from(base_price) * u64::from(cur_d)) / u64::from(max_d))
                .unwrap_or(u32::MAX)
        };
        if full_refund_flag {
            scaled
        } else {
            scaled / 2
        }
    };
    let tax_copper = ((f64::from(cess_permille) / 1000.0) * f64::from(base_sell)).trunc() as u32;
    let net_copper = base_sell.saturating_sub(tax_copper);
    SellQuote {
        gross_copper: base_sell,
        tax_copper,
        net_copper,
        is_coin_override: false,
        sellable: true,
    }
}

/// Returns `true` when an item has positive max durability and is damaged (`0x004de98e`).
#[must_use]
pub const fn can_repair_item(cur_dur: u16, max_dur: u16) -> bool {
    max_dur > 0 && cur_dur < max_dur
}

/// Estimated copper repair cost (`KItem::GetRepairPrice`, `SO2GameSvrD 0x0074d6dc..0x0074da99`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepairQuote {
    pub cost_copper: u32,
    pub repairable: bool,
}

/// Computes `KItem::GetRepairPrice` (`SO2GameSvrD 0x0074d6dc..0x0074da99`) for scalar item fields.
#[must_use]
pub fn estimate_repair_price(
    genre: u8,
    detail: u8,
    cur_dur: u16,
    max_dur: u16,
    base_price: u32,
    max_lingqi: u16,
    attached_sub_items_cost: u32,
) -> RepairQuote {
    if genre != 0 {
        return RepairQuote {
            cost_copper: 0,
            repairable: false,
        };
    }
    if attached_sub_items_cost > 0 {
        return RepairQuote {
            cost_copper: attached_sub_items_cost,
            repairable: true,
        };
    }
    if matches!(detail, 0x6b | 0x70 | 0x71..=0x75 | 0x77..=0x79)
        || max_dur == 0
        || cur_dur >= max_dur
    {
        return RepairQuote {
            cost_copper: 0,
            repairable: false,
        };
    }
    let missing_dur = u32::from(max_dur - cur_dur);
    let cost_copper = if matches!(detail, 0x6c..=0x6f) {
        missing_dur.saturating_mul(100_000)
    } else {
        let mut cost = u32::try_from(
            (u64::from(missing_dur).saturating_mul(u64::from(base_price))) / u64::from(max_dur),
        )
        .unwrap_or(u32::MAX);
        if max_lingqi > 0 {
            let lingqi_extra =
                u32::try_from((u64::from(max_lingqi).saturating_mul(u64::from(cost))) / 60)
                    .unwrap_or(u32::MAX);
            cost = cost.saturating_add(lingqi_extra);
        }
        cost = cost.max(1);
        if cur_dur == 0 {
            cost = cost.saturating_mul(2);
        }
        cost
    };
    RepairQuote {
        cost_copper,
        repairable: true,
    }
}

/// Computes `KItem::GetRepairPrice` recursively for an `ItemInstance` and optional `ItemCatalog`.
#[must_use]
pub fn estimate_item_repair_price(
    item: &ItemInstance,
    catalog: Option<&ItemCatalog>,
) -> RepairQuote {
    if item.key.genre != 0 {
        return RepairQuote {
            cost_copper: 0,
            repairable: false,
        };
    }
    if !item.attached_sub_items().is_empty() {
        let sub_cost = item.attached_sub_items().iter().fold(0u32, |acc, sub| {
            acc.saturating_add(estimate_item_repair_price(sub, catalog).cost_copper)
        });
        return RepairQuote {
            cost_copper: sub_cost,
            repairable: sub_cost > 0,
        };
    }
    let Some(details) = item.details.as_ref() else {
        return RepairQuote {
            cost_copper: 0,
            repairable: false,
        };
    };
    let fields = &details.fields;
    let max_dur = u16::from_le_bytes([fields[0x1a], fields[0x1b]]);
    let cur_dur = u16::from_le_bytes([fields[0x1c], fields[0x1d]]);
    // Wire bit 0x10000 maps to internal 0x200000; only composite items (attached_sub_items non-empty) omit max_lingqi.
    let max_lingqi = if item.attached_sub_items().is_empty() {
        u16::from_le_bytes([fields[0x20], fields[0x21]])
    } else {
        0
    };
    let base_price = catalog
        .and_then(|cat| cat.get(item.key))
        .and_then(|tpl| tpl.price())
        .and_then(|p| u32::try_from(p).ok())
        .unwrap_or(0);
    estimate_repair_price(
        item.key.genre,
        item.key.detail,
        cur_dur,
        max_dur,
        base_price,
        max_lingqi,
        0,
    )
}

/// Repair modes mapped to `C2S 0x26` subcommands `0x0c / 0x10 / 0x11 / 0x12` (`SO2GameSvrD 0x0066556d`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopRepairMode {
    Normal,
    SpecialMode1,
    SpecialMode2,
    SpecialMode3,
    SpecialMode4,
}

impl ShopRepairMode {
    pub fn to_packet(self, room: u8, x: u8, y: u8) -> Result<C2sRepairItem, ShopError> {
        let pkt = match self {
            Self::Normal => C2sRepairItem::normal(room, x, y),
            Self::SpecialMode1 => C2sRepairItem::special_mode1(room, x, y),
            Self::SpecialMode2 => C2sRepairItem::special_mode2(room, x, y),
            Self::SpecialMode3 => C2sRepairItem::special_mode3(room, x, y),
            Self::SpecialMode4 => C2sRepairItem::special_mode4(room, x, y),
        };
        pkt.map_err(|_| ShopError::InvalidLocation)
    }
}

/// Client-side pre-send rejection reasons for merchant shop actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ShopError {
    #[error("local player is not connected")]
    Disconnected,
    #[error("inventory session is not configured")]
    ItemsNotConfigured,
    #[error("shop catalog is not configured")]
    CatalogNotConfigured,
    #[error("merchant shop is not open")]
    NotOpen,
    #[error("invalid merchant purchase count (expected 1..=1000)")]
    InvalidCount,
    #[error("item not found in active shop or bag")]
    ItemNotFound,
    #[error("item must be in Bag (room 2) to sell")]
    ItemNotSellable,
    #[error("item is undamaged or cannot be repaired")]
    ItemNotRepairable,
    #[error("invalid repair room or coordinate")]
    InvalidLocation,
    #[error("coin-currency shop items are guarded until coin item (g,d,p) is resolved (U-3)")]
    CoinCurrencyUnsupported,
    #[error("insufficient bag silver for purchase")]
    InsufficientSilver,
    #[error("insufficient bag coins for purchase")]
    InsufficientCoins,
}

/// One resolved shop entry projected with `price_rate`-scaled unit price and `U-3` coin guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerchantShopItemView {
    pub buy_idx: u8,
    pub goods_id: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub series: u8,
    pub base_price_copper: u32,
    pub unit_price_copper: u32,
    pub coin: u32,
    pub coin_guarded: bool,
    pub faction_repute: u32,
    pub name: String,
}

impl MerchantShopItemView {
    fn from_entry(
        entry: &ShopGoodsEntry,
        price_rate: u16,
        item_catalog: Option<&ItemCatalog>,
    ) -> Self {
        let coin_guarded = entry.coin > 0;
        let base_price_copper = if coin_guarded { 0 } else { entry.price_copper };
        let unit_price_copper = if coin_guarded {
            0
        } else {
            scale_shop_silver_price(base_price_copper, price_rate)
        };
        let name = if !entry.name.is_empty() {
            entry.name.clone()
        } else if let Some(tpl) = item_catalog.and_then(|cat| cat.get(entry.item_key())) {
            tpl.name().to_owned()
        } else {
            String::new()
        };
        Self {
            buy_idx: entry.buy_idx,
            goods_id: entry.goods_id,
            genre: entry.genre,
            detail: entry.detail,
            particular: entry.particular,
            series: entry.series,
            base_price_copper,
            unit_price_copper,
            coin: entry.coin,
            coin_guarded,
            faction_repute: entry.faction_repute,
            name,
        }
    }
}

/// Read-only snapshot consumed by `KUiShop` and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerchantShopView {
    pub is_open: bool,
    pub shop_id: u16,
    pub price_rate: u16,
    pub cess_permille: u16,
    pub active_page: usize,
    pub page_count: usize,
    pub page_size: usize,
    pub bag_silver: i32,
    pub page_items: Vec<MerchantShopItemView>,
    pub all_items: Vec<MerchantShopItemView>,
}

impl Default for MerchantShopView {
    fn default() -> Self {
        Self {
            is_open: false,
            shop_id: 0,
            price_rate: SHOP_DEFAULT_PRICE_RATE,
            cess_permille: 0,
            active_page: 0,
            page_count: 0,
            page_size: SHOP_DEFAULT_PAGE_SIZE,
            bag_silver: 0,
            page_items: Vec::new(),
            all_items: Vec::new(),
        }
    }
}

impl MerchantShopView {
    #[must_use]
    pub fn item_by_buy_idx(&self, buy_idx: u8) -> Option<&MerchantShopItemView> {
        self.all_items.iter().find(|item| item.buy_idx == buy_idx)
    }
}

/// Domain state for `KUiShop` (`S2C 0x32/0x00`, `C2S 0x27`, `C2S 0x26/0x04,0x0c,0x10..=0x12`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerchantShopState {
    is_open: bool,
    shop_id: u16,
    price_rate: u16,
    cess_permille: u16,
    active_page: usize,
    page_size: usize,
}

impl Default for MerchantShopState {
    fn default() -> Self {
        Self {
            is_open: false,
            shop_id: 0,
            price_rate: SHOP_DEFAULT_PRICE_RATE,
            cess_permille: 0,
            active_page: 0,
            page_size: SHOP_DEFAULT_PAGE_SIZE,
        }
    }
}

impl MerchantShopState {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    #[must_use]
    pub const fn shop_id(&self) -> u16 {
        self.shop_id
    }

    #[must_use]
    pub const fn price_rate(&self) -> u16 {
        self.price_rate
    }

    #[must_use]
    pub const fn cess_permille(&self) -> u16 {
        self.cess_permille
    }

    pub fn set_cess_permille(&mut self, cess_permille: u16) {
        self.cess_permille = cess_permille;
    }

    #[must_use]
    pub const fn active_page(&self) -> usize {
        self.active_page
    }

    #[must_use]
    pub const fn page_size(&self) -> usize {
        self.page_size
    }

    pub fn set_page_size(&mut self, page_size: usize) -> bool {
        if page_size == 0 {
            return false;
        }
        self.page_size = page_size;
        self.active_page = 0;
        true
    }

    pub fn set_active_page(&mut self, page: usize, total_items: usize) -> bool {
        let page_count = page_count_for(total_items, self.page_size);
        if page_count == 0 {
            if page == 0 {
                self.active_page = 0;
                return true;
            }
            return false;
        }
        if page < page_count {
            self.active_page = page;
            true
        } else {
            false
        }
    }

    /// Handles `S2C 0x32 sub 0x00` (`OpenSaleSync`).
    pub fn on_open_sale(&mut self, shop_id: u16, price_rate: u16) {
        self.is_open = true;
        self.shop_id = shop_id;
        self.price_rate = price_rate;
        self.active_page = 0;
    }

    pub fn close_local(&mut self) {
        self.is_open = false;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn validate_open(&self) -> Result<(), ShopError> {
        if self.is_open {
            Ok(())
        } else {
            Err(ShopError::NotOpen)
        }
    }

    pub fn validate_buy(
        &self,
        catalog: Option<&ShopCatalog>,
        bag_silver: i32,
        buy_idx: u8,
        count: u16,
    ) -> Result<C2sPlayerBuyCmd, ShopError> {
        self.validate_open()?;
        if !(SHOP_MIN_BUY_COUNT..=SHOP_MAX_BUY_COUNT).contains(&count) {
            return Err(ShopError::InvalidCount);
        }
        let catalog = catalog.ok_or(ShopError::CatalogNotConfigured)?;
        let entry = catalog
            .shop_item(self.shop_id, buy_idx)
            .ok_or(ShopError::ItemNotFound)?;
        if entry.coin > 0 {
            return Err(ShopError::CoinCurrencyUnsupported);
        }
        let unit_price = scale_shop_silver_price(entry.price_copper, self.price_rate);
        let total_cost = u64::from(unit_price).saturating_mul(u64::from(count));
        let available_silver = u64::try_from(bag_silver.max(0)).unwrap_or(0);
        if total_cost > available_silver {
            return Err(ShopError::InsufficientSilver);
        }
        C2sPlayerBuyCmd::for_bag(buy_idx, count).map_err(|_| ShopError::InvalidCount)
    }

    /// Coin-aware merchant purchase validator (`entry.coin > 0` checks `coin_balance` instead of
    /// returning `CoinCurrencyUnsupported`). Keeps `validate_buy` unchanged for silver-only callers.
    pub fn validate_buy_with_coin(
        &self,
        catalog: Option<&ShopCatalog>,
        bag_silver: i32,
        coin_balance: u32,
        buy_idx: u8,
        count: u16,
    ) -> Result<C2sPlayerBuyCmd, CoinShopError> {
        if !self.is_open {
            return Err(CoinShopError::NotOpen);
        }
        if !(SHOP_MIN_BUY_COUNT..=SHOP_MAX_BUY_COUNT).contains(&count) {
            return Err(CoinShopError::InvalidCount);
        }
        let catalog = catalog.ok_or(CoinShopError::CatalogNotConfigured)?;
        let entry = catalog
            .shop_item(self.shop_id, buy_idx)
            .ok_or(CoinShopError::ItemNotFound)?;
        if entry.coin > 0 {
            let total_coin = u64::from(entry.coin).saturating_mul(u64::from(count));
            if total_coin > u64::from(coin_balance) {
                return Err(CoinShopError::InsufficientCoins);
            }
        } else {
            let unit_price = scale_shop_silver_price(entry.price_copper, self.price_rate);
            let total_cost = u64::from(unit_price).saturating_mul(u64::from(count));
            let available_silver = u64::try_from(bag_silver.max(0)).unwrap_or(0);
            if total_cost > available_silver {
                return Err(CoinShopError::InsufficientSilver);
            }
        }
        C2sPlayerBuyCmd::for_bag(buy_idx, count).map_err(|_| CoinShopError::InvalidCount)
    }

    #[must_use]
    pub fn project_view(
        &self,
        shop_catalog: Option<&ShopCatalog>,
        item_catalog: Option<&ItemCatalog>,
        bag_silver: i32,
    ) -> MerchantShopView {
        if !self.is_open {
            return MerchantShopView {
                is_open: false,
                shop_id: self.shop_id,
                price_rate: self.price_rate,
                cess_permille: self.cess_permille,
                active_page: 0,
                page_count: 0,
                page_size: self.page_size,
                bag_silver,
                page_items: Vec::new(),
                all_items: Vec::new(),
            };
        }

        let all_items: Vec<MerchantShopItemView> = shop_catalog
            .and_then(|cat| cat.shop_items(self.shop_id))
            .map(|entries| {
                entries
                    .iter()
                    .map(|entry| {
                        MerchantShopItemView::from_entry(entry, self.price_rate, item_catalog)
                    })
                    .collect()
            })
            .unwrap_or_default();

        let page_count = page_count_for(all_items.len(), self.page_size);
        let active_page = if page_count == 0 {
            0
        } else {
            self.active_page.min(page_count - 1)
        };
        let page_items = if page_count == 0 {
            Vec::new()
        } else {
            let start = active_page * self.page_size;
            let end = (start + self.page_size).min(all_items.len());
            all_items[start..end].to_vec()
        };

        MerchantShopView {
            is_open: true,
            shop_id: self.shop_id,
            price_rate: self.price_rate,
            cess_permille: self.cess_permille,
            active_page,
            page_count,
            page_size: self.page_size,
            bag_silver,
            page_items,
            all_items,
        }
    }
}

fn page_count_for(total_items: usize, page_size: usize) -> usize {
    if total_items == 0 || page_size == 0 {
        0
    } else {
        total_items.div_ceil(page_size)
    }
}

/// Default page capacity for paginated `KUiEquipShop` views.
pub const EQUIP_SHOP_DEFAULT_PAGE_SIZE: usize = 8;

/// Parses ONLY `Open([[EquipShop]], <shop_id>, [[<title>]])` (plus `"..."` and `'...'` variants)
/// from `S2C 0x7a` (`DoScript`). Unrecognized or malformed scripts return `None` and stay inert.
///
/// See `docs/evidence/storage-merchant-screen-contract.md` Addendum (2026-12-04).
#[must_use]
pub fn parse_equip_shop_open_script(script: &str) -> Option<(u32, String)> {
    let trimmed = script.trim();
    let trimmed = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if trimmed.len() < 6 {
        return None;
    }
    let open_prefix = trimmed.get(..4)?;
    if !open_prefix.eq_ignore_ascii_case("open") {
        return None;
    }
    let rest = trimmed[4..].trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    let args = parse_lua_call_args(inner)?;
    if args.len() < 2 || args.len() > 3 {
        return None;
    }
    let (screen_name, is_quoted_name) = &args[0];
    if !is_quoted_name || !screen_name.eq_ignore_ascii_case("EquipShop") {
        return None;
    }
    let (shop_id_str, is_quoted_id) = &args[1];
    if *is_quoted_id {
        return None;
    }
    let shop_id = shop_id_str.parse::<u32>().ok()?;
    if shop_id > C2sNotifyBig::EQUIP_SHOP_MAX_SHOP_ID {
        return None;
    }
    let title = if let Some((t, is_quoted_title)) = args.get(2) {
        if !is_quoted_title {
            return None;
        }
        t.clone()
    } else {
        String::new()
    };
    Some((shop_id, title))
}

fn parse_lua_call_args(input: &str) -> Option<Vec<(String, bool)>> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    let mut out = Vec::new();
    loop {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            return if out.is_empty() { Some(out) } else { None };
        }
        let (val, quoted) = if input[pos..].starts_with("[[") {
            pos += 2;
            let end_rel = input[pos..].find("]]")?;
            let text = input[pos..pos + end_rel].to_owned();
            pos += end_rel + 2;
            (text, true)
        } else if bytes[pos] == b'"' || bytes[pos] == b'\'' {
            let quote = bytes[pos];
            pos += 1;
            let start = pos;
            while pos < bytes.len() && bytes[pos] != quote {
                pos += 1;
            }
            if pos >= bytes.len() {
                return None;
            }
            let text = input[start..pos].to_owned();
            pos += 1;
            (text, true)
        } else {
            let start = pos;
            while pos < bytes.len() && bytes[pos] != b',' && !bytes[pos].is_ascii_whitespace() {
                if matches!(bytes[pos], b'(' | b')' | b';') {
                    return None;
                }
                pos += 1;
            }
            let text = input[start..pos].to_owned();
            if text.is_empty() {
                return None;
            }
            (text, false)
        };
        out.push((val, quoted));
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Some(out);
        }
        if bytes[pos] != b',' {
            return None;
        }
        pos += 1;
    }
}

/// Read-only exchange option projected for `KUiEquipShop`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipShopExchangeView {
    pub exchange_id: u16,
    pub title: String,
    pub limit_desc: String,
    pub batch_num: u16,
    pub cost_items: Vec<EquipShopItemSpec>,
    pub cost_vmoneys: Vec<EquipShopVMoneyCost>,
    pub cost_task_value: Option<String>,
    pub requirement_summary: String,
}

impl EquipShopExchangeView {
    fn from_exchange(ex: &EquipShopExchange, item_catalog: Option<&ItemCatalog>) -> Self {
        let mut parts = Vec::new();
        for item in &ex.cost_items {
            let name = item_catalog
                .and_then(|cat| cat.get(item.item_key()))
                .map(|tpl| tpl.name().to_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("({},{},{})", item.genre, item.detail, item.particular));
            parts.push(format!("{name} x{}", item.count));
        }
        for vm in &ex.cost_vmoneys {
            parts.push(format!("VMoney#{} x{}", vm.money_type, vm.amount));
        }
        if let Some(task_cost) = ex.cost_task_value.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("Task({task_cost})"));
        }
        if !ex.limit_desc.is_empty() {
            parts.push(ex.limit_desc.clone());
        }
        let requirement_summary = if parts.is_empty() {
            ex.title.clone()
        } else {
            parts.join(" + ")
        };
        Self {
            exchange_id: ex.id,
            title: ex.title.clone(),
            limit_desc: ex.limit_desc.clone(),
            batch_num: ex.batch_num,
            cost_items: ex.cost_items.clone(),
            cost_vmoneys: ex.cost_vmoneys.clone(),
            cost_task_value: ex.cost_task_value.clone(),
            requirement_summary,
        }
    }
}

/// Read-only goods row projected for `KUiEquipShop`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipShopGoodView {
    pub good_id: u32,
    pub title: String,
    pub award_item: Option<EquipShopItemSpec>,
    pub time_limit_hours: u32,
    pub exchanges: Vec<EquipShopExchangeView>,
}

impl EquipShopGoodView {
    fn from_good(
        good: &EquipShopGood,
        catalog: &EquipShopCatalog,
        item_catalog: Option<&ItemCatalog>,
    ) -> Self {
        let exchanges = catalog
            .good_exchanges(good.id)
            .into_iter()
            .map(|ex| EquipShopExchangeView::from_exchange(ex, item_catalog))
            .collect();
        let title = if !good.title.is_empty() {
            good.title.clone()
        } else if let Some(tpl) = good
            .award_item
            .and_then(|spec| item_catalog.and_then(|cat| cat.get(spec.item_key())))
        {
            tpl.name().to_owned()
        } else {
            format!("Good #{}", good.id)
        };
        Self {
            good_id: good.id,
            title,
            award_item: good.award_item,
            time_limit_hours: good.time_limit_hours,
            exchanges,
        }
    }
}

/// Read-only snapshot consumed by `KUiEquipShop` (`0x6d508f6f`) and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipShopView {
    pub is_open: bool,
    pub shop_id: u32,
    pub title: String,
    pub page: usize,
    pub page_count: usize,
    pub page_size: usize,
    pub page_goods: Vec<EquipShopGoodView>,
    pub all_goods: Vec<EquipShopGoodView>,
}

impl Default for EquipShopView {
    fn default() -> Self {
        Self {
            is_open: false,
            shop_id: 0,
            title: String::new(),
            page: 0,
            page_count: 0,
            page_size: EQUIP_SHOP_DEFAULT_PAGE_SIZE,
            page_goods: Vec::new(),
            all_goods: Vec::new(),
        }
    }
}

/// Domain state for `KUiEquipShop` (`S2C 0x7a DoScript` -> `C2S 0x55/0x03`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipShopState {
    is_open: bool,
    pub shop_id: u32,
    pub title: String,
    pub page: usize,
    page_size: usize,
}

impl Default for EquipShopState {
    fn default() -> Self {
        Self {
            is_open: false,
            shop_id: 0,
            title: String::new(),
            page: 0,
            page_size: EQUIP_SHOP_DEFAULT_PAGE_SIZE,
        }
    }
}

impl EquipShopState {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    #[must_use]
    pub const fn shop_id(&self) -> u32 {
        self.shop_id
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    #[must_use]
    pub const fn page_size(&self) -> usize {
        self.page_size
    }

    pub fn open(&mut self, shop_id: u32, title: String) {
        self.is_open = true;
        self.shop_id = shop_id;
        self.title = title;
        self.page = 0;
    }

    pub fn close_local(&mut self) {
        self.is_open = false;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn set_page_size(&mut self, page_size: usize) -> bool {
        if page_size == 0 {
            return false;
        }
        self.page_size = page_size;
        self.page = 0;
        true
    }

    pub fn set_page(&mut self, page: usize, total_items: usize) -> bool {
        let page_count = page_count_for(total_items, self.page_size);
        if page_count == 0 {
            if page == 0 {
                self.page = 0;
                return true;
            }
            return false;
        }
        if page < page_count {
            self.page = page;
            true
        } else {
            false
        }
    }

    pub fn validate_exchange(
        &self,
        catalog: Option<&EquipShopCatalog>,
        good_id: u32,
        exchange_id: u16,
        count: u16,
    ) -> Result<C2sNotifyBig, ShopError> {
        if !self.is_open {
            return Err(ShopError::NotOpen);
        }
        if count == 0 {
            return Err(ShopError::InvalidCount);
        }
        if let Some(cat) = catalog {
            let shop_def = cat.shop(self.shop_id).ok_or(ShopError::ItemNotFound)?;
            if !shop_def.good_ids.contains(&good_id) {
                return Err(ShopError::ItemNotFound);
            }
            let good = cat.good(good_id).ok_or(ShopError::ItemNotFound)?;
            if !good.exchange_mode_ids.contains(&exchange_id) {
                return Err(ShopError::ItemNotFound);
            }
        }
        C2sNotifyBig::equip_shop_exchange(self.shop_id, good_id, exchange_id, count)
            .map_err(|_| ShopError::ItemNotFound)
    }

    #[must_use]
    pub fn project_view(
        &self,
        catalog: Option<&EquipShopCatalog>,
        item_catalog: Option<&ItemCatalog>,
    ) -> EquipShopView {
        if !self.is_open {
            return EquipShopView {
                is_open: false,
                shop_id: self.shop_id,
                title: self.title.clone(),
                page: 0,
                page_count: 0,
                page_size: self.page_size,
                page_goods: Vec::new(),
                all_goods: Vec::new(),
            };
        }
        let all_goods: Vec<EquipShopGoodView> = catalog
            .map(|cat| {
                cat.shop_goods(self.shop_id)
                    .into_iter()
                    .map(|good| EquipShopGoodView::from_good(good, cat, item_catalog))
                    .collect()
            })
            .unwrap_or_default();
        let page_count = page_count_for(all_goods.len(), self.page_size);
        let page = if page_count == 0 {
            0
        } else {
            self.page.min(page_count - 1)
        };
        let page_goods = if page_count == 0 {
            Vec::new()
        } else {
            let start = page * self.page_size;
            let end = (start + self.page_size).min(all_goods.len());
            all_goods[start..end].to_vec()
        };
        let title = if !self.title.is_empty() {
            self.title.clone()
        } else {
            catalog
                .and_then(|cat| cat.shop(self.shop_id))
                .map(|s| s.remark.clone())
                .unwrap_or_default()
        };
        EquipShopView {
            is_open: true,
            shop_id: self.shop_id,
            title,
            page,
            page_count,
            page_size: self.page_size,
            page_goods,
            all_goods,
        }
    }
}

/// Errors for coin-aware merchant and IBShop purchases (`InsufficientCoins` rather than `CoinCurrencyUnsupported`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CoinShopError {
    #[error("local player is not connected")]
    Disconnected,
    #[error("inventory session is not configured")]
    ItemsNotConfigured,
    #[error("shop catalog is not configured")]
    CatalogNotConfigured,
    #[error("shop is not open")]
    NotOpen,
    #[error("invalid purchase count")]
    InvalidCount,
    #[error("item not found in shop")]
    ItemNotFound,
    #[error("insufficient bag silver for purchase")]
    InsufficientSilver,
    #[error("insufficient bag coins for purchase")]
    InsufficientCoins,
    #[error("item is past its IBShop purchase cutoff")]
    Expired,
    #[error("insufficient yinpiao for purchase")]
    InsufficientYinpiao,
}

/// Counts total stack quantity of `coin_key` items in Bag (`ROOM_BAG`), defaulting to `(2, 1, 198)`.
#[must_use]
pub fn count_bag_coins(inventory: Option<&InventoryState>, coin_key: ItemKey) -> u32 {
    let Some(inv) = inventory else {
        return 0;
    };
    let Some(bag) = inv.room_view(ROOM_BAG) else {
        return 0;
    };
    let mut seen_ids = BTreeSet::new();
    let mut total = 0u32;
    for placed in bag.cells.into_iter().flatten() {
        if placed.item.key == coin_key && seen_ids.insert(placed.item.id) {
            let qty = u32::from(placed.item.quantity().map_or(1, NonZeroU16::get));
            total = total.saturating_add(qty);
        }
    }
    total
}

/// Counts default Xu/Coin `(2, 1, 198)` items in Bag (`ROOM_BAG`).
#[must_use]
pub fn count_default_bag_coins(inventory: Option<&InventoryState>) -> u32 {
    count_bag_coins(inventory, DEFAULT_COIN_ITEM_KEY)
}

/// Sub-opcode for `KUiIbFrame` IBShop checkout (`C2S 0x55` sub `0x00`, `z_unpacked.exe 0x005083d0`).
pub const IB_SHOP_CHECKOUT_SUB_OPCODE: u8 = 0x00;

/// Read-only snapshot of the current IBShop page (`KUiIbFrame`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IbShopView {
    pub is_open: bool,
    pub active_sort: u8,
    pub active_page: u8,
    pub coin_balance: u32,
    pub sorts: Vec<IbSortCategory>,
    pub available_pages: Vec<u8>,
    pub page_items: Vec<IbShopItem>,
}

/// Domain state and checkout validator for `KUiIbFrame` (`C2S 0x55 sub 0x00`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IbShopState {
    is_open: bool,
    active_sort: u8,
    active_page: u8,
    server_sorts: Vec<IbSortCategory>,
    server_sort_page_counts: HashMap<u8, u32>,
    server_pages: HashMap<(u8, u8), Vec<IbShopItem>>,
    requested_sorts: bool,
    requested_pages: HashSet<(u8, u8)>,
    // TODO(U-IB-1): remains 0 until Little Yinpiao S2C balance sync is captured in R-06A.
    little_yinpiao: u32,
    // TODO(U-IB-1): remains 0 until Big Yinpiao S2C balance sync is captured in R-06A.
    big_yinpiao: u32,
}

impl Default for IbShopState {
    fn default() -> Self {
        Self {
            is_open: false,
            active_sort: 1,
            active_page: 1,
            server_sorts: Vec::new(),
            server_sort_page_counts: HashMap::new(),
            server_pages: HashMap::new(),
            requested_sorts: false,
            requested_pages: HashSet::new(),
            little_yinpiao: 0,
            big_yinpiao: 0,
        }
    }
}

fn wire_entry_to_ib_item(sort: u8, page: u8, pos: u16, entry: &S2cIbShopPageEntry) -> IbShopItem {
    let (give_type, give_item, give_count, time_limit_days, exp_multiple, jinjuan_multiple) =
        match entry.gives.first().copied() {
            Some(IbShopWireComponent::Item {
                genre,
                detail,
                particular,
                count,
                time_limit,
                exp_mul,
                jinjuan_mul,
                ..
            }) => (
                S2cIbShopPageSync::RECORD_TYPE_ITEM,
                ItemKey {
                    genre,
                    detail,
                    particular,
                },
                count,
                time_limit,
                exp_mul,
                jinjuan_mul,
            ),
            Some(IbShopWireComponent::Currency { kind, count }) => (
                kind,
                ItemKey {
                    genre: 0,
                    detail: 0,
                    particular: 0,
                },
                count,
                0,
                0,
                0,
            ),
            None => (
                0,
                ItemKey {
                    genre: 0,
                    detail: 0,
                    particular: 0,
                },
                0,
                0,
                0,
                0,
            ),
        };
    let (want_type, want_item, want_count) = match entry.wants.first().copied() {
        Some(IbShopWireComponent::Item {
            genre,
            detail,
            particular,
            count,
            ..
        }) => (
            S2cIbShopPageSync::RECORD_TYPE_ITEM,
            Some(ItemKey {
                genre,
                detail,
                particular,
            }),
            count,
        ),
        Some(IbShopWireComponent::Currency { kind, count }) => (kind, None, count),
        None => (0, None, 0),
    };
    IbShopItem {
        sort,
        page,
        pos,
        x: entry.grid_x(),
        y: entry.grid_y(),
        name: entry.name.clone(),
        info: entry.desc.clone(),
        give_type,
        give_item,
        give_count,
        want_type,
        want_item,
        want_count,
        time_limit_days,
        day_limit_epoch: None,
        exp_multiple,
        jinjuan_multiple,
    }
}

// The wire count includes page zero, which only the Silver sort uses.
// See docs/evidence/ibshop-end-to-end-parity.md, Addendum (2026-12-30) §A.
fn usable_pages_for_sort(sort_id: u8, page_count: u32) -> Vec<u8> {
    if sort_id == 0 {
        return if page_count > 0 { vec![0] } else { Vec::new() };
    }
    let max_page = page_count.saturating_sub(1).min(u32::from(u8::MAX)) as u8;
    (1..=max_page).collect()
}

impl IbShopState {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    #[must_use]
    pub const fn active_sort(&self) -> u8 {
        self.active_sort
    }

    #[must_use]
    pub const fn active_page(&self) -> u8 {
        self.active_page
    }

    pub fn open(&mut self, sort: u8) {
        self.is_open = true;
        self.active_sort = sort;
        self.active_page = 1;
        self.requested_pages.clear();
    }

    pub fn close_local(&mut self) {
        self.is_open = false;
        self.requested_pages.clear();
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn set_sort(&mut self, sort: u8) {
        self.active_sort = sort;
        self.active_page = 1;
    }

    pub fn set_page(&mut self, page: u8) {
        if page >= 1 || self.active_sort == 0 {
            self.active_page = page;
        }
    }

    pub fn request_sorts_if_needed(&mut self) -> Option<C2sNotify> {
        if !self.requested_sorts && self.server_sorts.is_empty() {
            self.requested_sorts = true;
            Some(C2sNotify::ib_shop_request_sorts())
        } else {
            None
        }
    }

    pub fn request_page_if_needed(&mut self, sort: u8, page: u8) -> Option<C2sNotify> {
        if !self.server_pages.contains_key(&(sort, page))
            && self.requested_pages.insert((sort, page))
        {
            Some(C2sNotify::ib_shop_request_page(sort, page))
        } else {
            None
        }
    }

    pub fn apply_sort_list(&mut self, pkt: &S2cIbShopSortListSync) {
        self.server_sorts = pkt
            .sorts
            .iter()
            .enumerate()
            .map(|(idx, entry)| IbSortCategory {
                sort_id: idx as u8,
                name: entry.name.clone(),
                description: entry.desc.clone(),
            })
            .collect();
        self.server_sort_page_counts = pkt
            .sorts
            .iter()
            .enumerate()
            .map(|(idx, entry)| (idx as u8, entry.page_count))
            .collect();
        self.requested_sorts = false;
    }

    pub fn apply_page_sync(&mut self, pkt: &S2cIbShopPageSync) {
        let key = (pkt.sort, pkt.page);
        let items = self.server_pages.entry(key).or_default();
        if !pkt.is_append {
            items.clear();
        }
        let start_pos = items.len();
        for (idx, entry) in pkt.entries.iter().enumerate() {
            let pos = u16::try_from(start_pos + idx).unwrap_or(u16::MAX);
            items.push(wire_entry_to_ib_item(pkt.sort, pkt.page, pos, entry));
        }
        self.requested_pages.remove(&key);
    }

    #[must_use]
    pub fn resolve_item<'a>(
        &'a self,
        catalog: Option<&'a IbShopCatalog>,
        sort: u8,
        page: u8,
        pos: u16,
    ) -> Option<&'a IbShopItem> {
        self.server_pages
            .get(&(sort, page))
            .and_then(|items| items.iter().find(|item| item.pos == pos))
            .or_else(|| catalog.and_then(|c| c.find_item(sort, page, pos)))
    }

    #[must_use]
    pub fn project_view(
        &self,
        catalog: Option<&IbShopCatalog>,
        inventory: Option<&InventoryState>,
    ) -> IbShopView {
        let coin_key = catalog.map_or(DEFAULT_COIN_ITEM_KEY, |c| c.coin_key);
        let coin_balance = count_bag_coins(inventory, coin_key);
        let server_authoritative = !self.server_sorts.is_empty();
        let sorts = if server_authoritative {
            self.server_sorts
                .iter()
                .filter(|sort| {
                    self.server_sort_page_counts
                        .get(&sort.sort_id)
                        .copied()
                        .is_some_and(|count| !usable_pages_for_sort(sort.sort_id, count).is_empty())
                })
                .cloned()
                .collect()
        } else {
            catalog.map(|c| c.sorts.clone()).unwrap_or_default()
        };
        let available_pages = if server_authoritative {
            self.server_sort_page_counts
                .get(&self.active_sort)
                .copied()
                .map(|count| usable_pages_for_sort(self.active_sort, count))
                .unwrap_or_default()
        } else {
            let mut pages: Vec<u8> = self
                .server_pages
                .keys()
                .filter_map(|&(sort, page)| (sort == self.active_sort).then_some(page))
                .collect();
            if pages.is_empty() {
                catalog
                    .map(|c| c.pages_for_sort(self.active_sort))
                    .unwrap_or_default()
            } else {
                pages.sort_unstable();
                pages.dedup();
                pages
            }
        };
        let active_page = if available_pages.contains(&self.active_page) {
            self.active_page
        } else {
            available_pages.first().copied().unwrap_or(self.active_page)
        };
        let page_items = self
            .server_pages
            .get(&(self.active_sort, active_page))
            .cloned()
            .unwrap_or_else(|| {
                if server_authoritative {
                    return Vec::new();
                }
                catalog
                    .map(|c| {
                        c.items_for(self.active_sort, active_page)
                            .into_iter()
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default()
            });
        IbShopView {
            is_open: self.is_open,
            active_sort: self.active_sort,
            active_page,
            coin_balance,
            sorts,
            available_pages,
            page_items,
        }
    }

    /// Validates `DayLimit` (`+1800`s gate) and `WantItemType 6..=10` balance, then emits
    /// `count` individual `C2S 0x55 sub 0x00` packets with `expected_price = item.want_count`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.2–§2.4 (`0x006703f1`, `0x005083d0`).
    #[allow(clippy::too_many_arguments)]
    pub fn checkout(
        &self,
        catalog: Option<&IbShopCatalog>,
        inventory: Option<&InventoryState>,
        bag_silver: i32,
        ib_gold_coin: u32,
        unix_now_secs: i64,
        sort: u8,
        page: u8,
        pos: u16,
        count: u32,
    ) -> Result<Vec<C2sNotifyBig>, CoinShopError> {
        if count == 0 {
            return Err(CoinShopError::InvalidCount);
        }
        if catalog.is_none() && self.server_pages.is_empty() {
            return Err(CoinShopError::CatalogNotConfigured);
        }
        let item = self
            .resolve_item(catalog, sort, page, pos)
            .ok_or(CoinShopError::ItemNotFound)?;
        if !item.is_purchasable_at(unix_now_secs) {
            return Err(CoinShopError::Expired);
        }
        let total_cost = u64::from(item.want_count).saturating_mul(u64::from(count));
        if total_cost > 0 {
            match item.want_type {
                6 => {
                    let key = item
                        .want_item
                        .unwrap_or_else(|| catalog.map_or(DEFAULT_COIN_ITEM_KEY, |c| c.coin_key));
                    if total_cost > u64::from(count_bag_coins(inventory, key)) {
                        return Err(CoinShopError::InsufficientCoins);
                    }
                }
                7 => {
                    if total_cost > u64::try_from(bag_silver.max(0)).unwrap_or(0) {
                        return Err(CoinShopError::InsufficientSilver);
                    }
                }
                8 => {
                    // TODO(U-IB-1): wire Little Yinpiao S2C balance sync once captured in R-06A.
                    if total_cost > u64::from(self.little_yinpiao) {
                        return Err(CoinShopError::InsufficientYinpiao);
                    }
                }
                9 => {
                    // TODO(U-IB-1): wire Big Yinpiao S2C balance sync once captured in R-06A.
                    if total_cost > u64::from(self.big_yinpiao) {
                        return Err(CoinShopError::InsufficientYinpiao);
                    }
                }
                10 => {
                    if total_cost > u64::from(ib_gold_coin) {
                        return Err(CoinShopError::InsufficientCoins);
                    }
                }
                _ => return Err(CoinShopError::InsufficientCoins),
            }
        }
        let pkt = C2sNotifyBig::ib_shop_buy(item.sort, item.page, item.pos, item.want_count);
        Ok(vec![pkt; count as usize])
    }
}

#[cfg(test)]
mod coin_and_ib_tests {
    use super::*;
    use jx2_item::{
        default_profile_rooms, ConfirmedInventoryChange, ItemInstance, PlacementTarget,
    };

    #[test]
    fn coin_shop_and_ib_checkout_validate_bag_coins_and_build_packets() {
        let mut inv = InventoryState::new(&default_profile_rooms()).expect("rooms");
        let coin = ItemInstance::new(1, DEFAULT_COIN_ITEM_KEY, NonZeroU16::new(250), None, None)
            .expect("coin stack");
        inv.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: coin,
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        }])
        .expect("insert coin");
        assert_eq!(count_default_bag_coins(Some(&inv)), 250);

        let mut goods_tsv = Vec::new();
        goods_tsv.extend_from_slice(
            b"Genre\tDetail\tParticular\tSeries\tLevel\tPrice\tOption\tRepute\tCoin\tLog\tName\r\n",
        );
        goods_tsv.extend_from_slice(b"2\t1\t270\t0\t1\t0\t0\t0\t100\t0\tCoinItem\r\n");
        let buysell_tsv = b"Item1\r\n1\r\n";
        let shop_cat = ShopCatalog::from_bytes(buysell_tsv, &goods_tsv).expect("shop cat");

        let mut shop_state = MerchantShopState::default();
        shop_state.on_open_sale(0, 100);
        // Existing silver-only validate_buy keeps CoinCurrencyUnsupported intact.
        assert_eq!(
            shop_state.validate_buy(Some(&shop_cat), 10_000, 0, 1),
            Err(ShopError::CoinCurrencyUnsupported)
        );
        // Coin-aware validate_buy_with_coin succeeds when balance covers cost, else InsufficientCoins.
        let pkt = shop_state
            .validate_buy_with_coin(
                Some(&shop_cat),
                0,
                count_default_bag_coins(Some(&inv)),
                0,
                2,
            )
            .expect("2 * 100 <= 250");
        assert_eq!(pkt.buy_idx, 0);
        assert_eq!(pkt.count, 2);
        assert_eq!(
            shop_state.validate_buy_with_coin(
                Some(&shop_cat),
                0,
                count_default_bag_coins(Some(&inv)),
                0,
                3
            ),
            Err(CoinShopError::InsufficientCoins)
        );

        let ib_tsv = b"Sort\tPage\tX\tY\tDescription\tInformation\tGiveItem1Type\tGiveItem1Genre\tGiveItem1Detail\tGiveItem1Particular\tGiveItem1Count\tWantItem1Type\tWantItem1Genre\tWantItem1Detail\tWantItem1Particular\tWantItem1Count\tTimeLimit\tDayLimit\r\n\
                       2\t3\t1\t1\tScroll\t120 Xu\t6\t2\t1\t50001\t1\t10\t\t\t\t120\t0\t0\r\n";
        let ib_cat = IbShopCatalog::from_bytes(ib_tsv, None, None, None).expect("ib cat");
        let ib_state = IbShopState::default();
        let ib_pkts = ib_state
            .checkout(Some(&ib_cat), Some(&inv), 0, 250, 0, 2, 3, 0, 2)
            .expect("2 * 120 <= 250");
        assert_eq!(ib_pkts.len(), 2);
        for ib_pkt in &ib_pkts {
            assert_eq!(ib_pkt.sub_opcode, 0x00);
            assert_eq!(ib_pkt.param1, u32::from_le_bytes([2, 3, 0, 0]));
            assert_eq!(ib_pkt.param2, 120);
        }
        assert_eq!(
            ib_state.checkout(Some(&ib_cat), Some(&inv), 0, 250, 0, 2, 3, 0, 3),
            Err(CoinShopError::InsufficientCoins)
        );
    }
}
