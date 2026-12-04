use jx2_item::{ItemCatalog, ShopCatalog, ShopGoodsEntry};
use jx2_protocol::{C2sPlayerBuyCmd, C2sRepairItem};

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
