use std::collections::BTreeMap;

use jx2_item::{InventoryState, ItemInstance, MAX_SILVER_COPPER, ROOM_STALL_BUY, ROOM_STALL_SELL};
use jx2_protocol::{
    C2sStallBuy, C2sStallMarkPrice, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall,
    StallItemPrice,
};

/// Width of player stall grids (`ROOM_STALL_SELL` = 7, `ROOM_STALL_BUY` = 9).
pub const STALL_GRID_WIDTH: u8 = 5;

/// Height of player stall grids (`ROOM_STALL_SELL` = 7, `ROOM_STALL_BUY` = 9).
pub const STALL_GRID_HEIGHT: u8 = 7;

/// Maximum number of items in a stall room (`5 x 7`, `S2cStallRestoreSync::MAX_ITEMS`).
pub const STALL_MAX_ITEMS: usize = 35;

/// Maximum `(item_id, price)` pairs accepted per `C2S 0x42` packet (`SO2GameSvrD 0x0066a014`).
pub const STALL_MARK_PRICE_BATCH_LIMIT: usize = C2sStallMarkPrice::MAX_ITEMS;

/// Default stall banner prefix matching `KUiStallManage` (`z_unpacked.exe 0x0095f2a8`).
pub const STALL_DEFAULT_BANNER_PREFIX: &str = "Cửa hiệu ";

/// Notice shown when a watched seller closes their stall (`z_unpacked.exe 0x0094cda8`).
pub const STALL_REMOTE_CLOSED_NOTICE: &str = "Người bán đã xếp cất hàng!";

/// Seller stall lifecycle (`KUiStallManage`, Room `7`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SellerStallStage {
    #[default]
    Closed,
    Preparing,
    Stalling,
}

/// Buyer stall inspection/purchase lifecycle (`KUiStall`, Room `9`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BuyerStallStage {
    #[default]
    Idle,
    Fetching {
        seller_dw_id: u32,
    },
    Browsing {
        seller_dw_id: u32,
        seller_banner: String,
    },
    Buying {
        seller_dw_id: u32,
        seller_banner: String,
        pending_item_id: u32,
    },
}

/// Client-side validation errors for seller and buyer stall actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StallError {
    #[error("local player is not connected")]
    Disconnected,
    #[error("inventory session is not configured")]
    ItemsNotConfigured,
    #[error("cannot modify stall while stall is open")]
    StallOpen,
    #[error("stall is not currently open")]
    StallNotOpen,
    #[error("stall banner cannot be empty")]
    EmptyBanner,
    #[error("no items in seller stall room")]
    EmptyStallRoom,
    #[error("every item in seller stall must have a price > 0")]
    UnpricedItems,
    #[error("cannot open stall while in an active trade")]
    TradeBusy,
    #[error("cannot open stall while dead")]
    PlayerDead,
    #[error("price batch cannot be empty")]
    EmptyPriceBatch,
    #[error("item is not in seller stall room")]
    ItemNotInStall,
    #[error("stall item price must be in 1..=2_000_000_000 copper")]
    InvalidPrice,
    #[error("invalid stall seller target")]
    InvalidSeller,
    #[error("target player does not have an open stall")]
    SellerNotStalling,
    #[error("buyer stall view is not browsing")]
    BuyerNotBrowsing,
    #[error("item not found in buyer stall room")]
    BuyerItemNotFound,
    #[error("insufficient bag silver for purchase")]
    InsufficientSilver,
}

/// One item projected onto a stall grid (`ROOM_STALL_SELL` or `ROOM_STALL_BUY`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StallItemEntry {
    pub x: u8,
    pub y: u8,
    pub price_copper: u32,
    pub item: ItemInstance,
}

/// Read-only seller stall projection consumed by `KUiStallManage` and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SellerStallView {
    pub stage: SellerStallStage,
    pub banner: String,
    pub default_banner: String,
    pub items: Vec<StallItemEntry>,
    pub marked_prices: BTreeMap<u32, u32>,
    pub all_items_priced: bool,
}

/// Read-only buyer stall projection consumed by `KUiStall` and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuyerStallView {
    pub stage: BuyerStallStage,
    pub seller_dw_id: Option<u32>,
    pub seller_banner: String,
    pub items: Vec<StallItemEntry>,
    pub bag_silver: i32,
    pub last_notice: Option<String>,
}

/// Formats the default seller banner `"Cửa hiệu <PlayerName>"`.
#[must_use]
pub fn default_stall_banner(player_name: &str) -> String {
    let trimmed = player_name.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{STALL_DEFAULT_BANNER_PREFIX}{trimmed}")
    }
}

/// Tracks seller Room `7` prices, banner, and open/close transitions (`C2S 0x41..0x43`, `S2C 0x59`/`0x5b`/`0x6d`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SellerStallState {
    stage: SellerStallStage,
    banner: String,
    marked_prices: BTreeMap<u32, u32>,
}

impl SellerStallState {
    #[must_use]
    pub fn stage(&self) -> SellerStallStage {
        self.stage
    }

    #[must_use]
    pub fn is_stalling(&self) -> bool {
        self.stage == SellerStallStage::Stalling
    }

    #[must_use]
    pub fn banner(&self) -> &str {
        &self.banner
    }

    #[must_use]
    pub fn marked_prices(&self) -> &BTreeMap<u32, u32> {
        &self.marked_prices
    }

    /// Transitions `Closed` -> `Preparing` and seeds `"Cửa hiệu <PlayerName>"` when banner is empty.
    pub fn open_preparing(&mut self, player_name: &str) {
        if self.stage == SellerStallStage::Closed {
            self.stage = SellerStallStage::Preparing;
        }
        if self.banner.trim().is_empty() {
            let fallback = default_stall_banner(player_name);
            if !fallback.is_empty() {
                self.banner = fallback;
            }
        }
    }

    /// Exits `Preparing` back to `Closed` without affecting an open stall.
    pub fn close_preparing(&mut self) {
        if self.stage == SellerStallStage::Preparing {
            self.stage = SellerStallStage::Closed;
        }
    }

    /// Stores seller banner locally and builds `C2S 0x41` (`StallSetSellAdv`).
    pub fn set_banner(&mut self, banner_utf8: &str) -> Result<C2sStallSetSellAdv, StallError> {
        if self.stage == SellerStallStage::Stalling {
            return Err(StallError::StallOpen);
        }
        self.banner = banner_utf8.to_owned();
        Ok(C2sStallSetSellAdv::new(banner_utf8))
    }

    /// Applies authoritative local banner update from `S2C 0x59`.
    pub fn on_banner_synced(&mut self, banner_utf8: String) {
        self.banner = banner_utf8;
    }

    /// Restores saved banner and up to 35 Room `7` prices from `S2C 0x5b`.
    pub fn apply_restore(&mut self, banner_utf8: String, entries: &[StallItemPrice]) {
        self.banner = banner_utf8;
        self.marked_prices.clear();
        for entry in entries.iter().take(STALL_MAX_ITEMS) {
            if entry.item_id != 0 && entry.price > 0 && entry.price <= MAX_SILVER_COPPER as u32 {
                self.marked_prices.insert(entry.item_id, entry.price);
            }
        }
    }

    /// Validates and records Room `7` prices locally (no S2C echo on `C2S 0x42`),
    /// chunking into `<= 7`-item `C2sStallMarkPrice` frames.
    pub fn mark_prices_batches(
        &mut self,
        entries: &[(u32, u32)],
    ) -> Result<Vec<C2sStallMarkPrice>, StallError> {
        if self.stage == SellerStallStage::Stalling {
            return Err(StallError::StallOpen);
        }
        if entries.is_empty() {
            return Err(StallError::EmptyPriceBatch);
        }
        for &(item_id, price) in entries {
            if item_id == 0 {
                return Err(StallError::ItemNotInStall);
            }
            if price == 0 || price > MAX_SILVER_COPPER as u32 {
                return Err(StallError::InvalidPrice);
            }
        }

        for &(item_id, price) in entries {
            self.marked_prices.insert(item_id, price);
        }

        let mut batches = Vec::with_capacity(entries.len().div_ceil(STALL_MARK_PRICE_BATCH_LIMIT));
        for chunk in entries.chunks(STALL_MARK_PRICE_BATCH_LIMIT) {
            let items = chunk
                .iter()
                .map(|&(item_id, price)| StallItemPrice::new(item_id, price))
                .collect();
            let pkt = C2sStallMarkPrice::new(items).map_err(|_| StallError::InvalidPrice)?;
            batches.push(pkt);
        }
        Ok(batches)
    }

    /// Validates pre-conditions before emitting `C2S 0x43(1)` (`StallSetSellState`).
    pub fn validate_open(
        &self,
        room7_item_ids: &[u32],
        trade_idle: bool,
        is_alive: bool,
    ) -> Result<C2sStallSetSellState, StallError> {
        if self.stage == SellerStallStage::Stalling {
            return Err(StallError::StallOpen);
        }
        if !is_alive {
            return Err(StallError::PlayerDead);
        }
        if !trade_idle {
            return Err(StallError::TradeBusy);
        }
        if self.banner.trim().is_empty() {
            return Err(StallError::EmptyBanner);
        }
        if room7_item_ids.is_empty() {
            return Err(StallError::EmptyStallRoom);
        }
        let all_priced = room7_item_ids.iter().all(|id| {
            self.marked_prices
                .get(id)
                .copied()
                .is_some_and(|price| price > 0)
        });
        if !all_priced {
            return Err(StallError::UnpricedItems);
        }
        Ok(C2sStallSetSellState::new(1))
    }

    /// Builds `C2S 0x43(0)` when stall is open.
    pub fn close(&self) -> Result<C2sStallSetSellState, StallError> {
        if self.stage != SellerStallStage::Stalling {
            return Err(StallError::StallNotOpen);
        }
        Ok(C2sStallSetSellState::new(0))
    }

    /// Applies authoritative local `stall_state` transitions from `S2C 0x6d` / `0x25`.
    pub fn on_local_stall_state_changed(&mut self, stall_state: u8) {
        self.stage = if stall_state != 0 {
            SellerStallStage::Stalling
        } else {
            SellerStallStage::Closed
        };
    }

    /// Removes a Room `7` item's cached price when sold, removed, or moved out of Room `7`.
    pub fn prune_room7_item(&mut self, item_id: u32) {
        self.marked_prices.remove(&item_id);
    }

    pub fn reset(&mut self) {
        self.stage = SellerStallStage::Closed;
        self.banner.clear();
        self.marked_prices.clear();
    }

    #[must_use]
    pub fn project_view(
        &self,
        inventory: Option<&InventoryState>,
        player_name: &str,
    ) -> SellerStallView {
        let items = project_stall_room_items(inventory, ROOM_STALL_SELL, Some(&self.marked_prices));
        let all_items_priced =
            !items.is_empty() && items.iter().all(|entry| entry.price_copper > 0);
        SellerStallView {
            stage: self.stage,
            banner: self.banner.clone(),
            default_banner: default_stall_banner(player_name),
            items,
            marked_prices: self.marked_prices.clone(),
            all_items_priced,
        }
    }
}

/// Tracks buyer stall inspection (`C2S 0x44`), Room `9` items, purchase requests (`C2S 0x45`),
/// stale-price re-sync, and remote seller close notices (`S2C 0x6d`/`0x25`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuyerStallState {
    stage: BuyerStallStage,
    awaiting_room9_clear: bool,
    last_notice: Option<String>,
}

impl BuyerStallState {
    #[must_use]
    pub fn stage(&self) -> &BuyerStallStage {
        &self.stage
    }

    #[must_use]
    pub fn last_notice(&self) -> Option<&str> {
        self.last_notice.as_deref()
    }

    #[must_use]
    pub fn watched_seller_dw_id(&self) -> Option<u32> {
        match self.stage {
            BuyerStallStage::Idle => None,
            BuyerStallStage::Fetching { seller_dw_id }
            | BuyerStallStage::Browsing { seller_dw_id, .. }
            | BuyerStallStage::Buying { seller_dw_id, .. } => Some(seller_dw_id),
        }
    }

    /// Returns the remote-closed notice when idle without cloning Room `9` items.
    #[must_use]
    pub fn idle_notice(&self) -> Option<&str> {
        if self.stage == BuyerStallStage::Idle {
            self.last_notice.as_deref()
        } else {
            None
        }
    }

    /// Returns `true` when the next `S2C 0x31(room=9)` begins a fresh snapshot or re-sync.
    #[must_use]
    pub fn should_clear_room9_on_sync(&self) -> bool {
        self.awaiting_room9_clear
    }

    pub fn on_room9_sync_item(&mut self) {
        self.awaiting_room9_clear = false;
    }

    /// Validates seller target and transitions to `Fetching` before emitting `C2S 0x44`.
    pub fn begin_inspect(
        &mut self,
        local_dw_id: u32,
        seller_dw_id: u32,
        known_stall_state: Option<u8>,
    ) -> Result<C2sStallViewStall, StallError> {
        if seller_dw_id == 0 || seller_dw_id == local_dw_id {
            return Err(StallError::InvalidSeller);
        }
        if known_stall_state == Some(0) {
            return Err(StallError::SellerNotStalling);
        }
        self.stage = BuyerStallStage::Fetching { seller_dw_id };
        self.awaiting_room9_clear = false;
        self.last_notice = None;
        Ok(C2sStallViewStall::new(seller_dw_id))
    }

    /// Handles `S2C 0x32 sub 0x07 (0x000e, 0x0001)`: transitions `Fetching` or `Buying` -> `Browsing`.
    pub fn on_open_ui_stall(&mut self, seller_banner: String) -> bool {
        match &self.stage {
            BuyerStallStage::Fetching { seller_dw_id }
            | BuyerStallStage::Browsing { seller_dw_id, .. }
            | BuyerStallStage::Buying { seller_dw_id, .. } => {
                self.stage = BuyerStallStage::Browsing {
                    seller_dw_id: *seller_dw_id,
                    seller_banner,
                };
                self.awaiting_room9_clear = true;
                true
            }
            BuyerStallStage::Idle => false,
        }
    }

    /// Keeps `seller_banner` synchronized with `S2C 0x59` for the watched seller.
    pub fn on_banner_updated(&mut self, npc_dw_id: u32, banner_utf8: &str) {
        match &mut self.stage {
            BuyerStallStage::Browsing {
                seller_dw_id,
                seller_banner,
            }
            | BuyerStallStage::Buying {
                seller_dw_id,
                seller_banner,
                ..
            } if *seller_dw_id == npc_dw_id => {
                *seller_banner = banner_utf8.to_owned();
            }
            _ => {}
        }
    }

    /// Validates purchase pre-checks and enters `Buying` without mutating Bag or Silver locally.
    /// Non-price-mismatch rejections only send a chat notice, so `Buying` also allows starting a new purchase.
    pub fn begin_buy(
        &mut self,
        item_id: u32,
        expected_price: u32,
        bag_silver: i32,
    ) -> Result<C2sStallBuy, StallError> {
        let (seller_dw_id, seller_banner) = match &self.stage {
            BuyerStallStage::Browsing {
                seller_dw_id,
                seller_banner,
            }
            | BuyerStallStage::Buying {
                seller_dw_id,
                seller_banner,
                ..
            } => (*seller_dw_id, seller_banner.clone()),
            BuyerStallStage::Idle | BuyerStallStage::Fetching { .. } => {
                return Err(StallError::BuyerNotBrowsing);
            }
        };
        if expected_price == 0 || expected_price > MAX_SILVER_COPPER as u32 {
            return Err(StallError::InvalidPrice);
        }
        if i64::from(bag_silver) < i64::from(expected_price) {
            return Err(StallError::InsufficientSilver);
        }
        self.stage = BuyerStallStage::Buying {
            seller_dw_id,
            seller_banner,
            pending_item_id: item_id,
        };
        Ok(C2sStallBuy::new(seller_dw_id, item_id, expected_price))
    }

    /// Completes an in-flight `Buying` step back to `Browsing` when Bag item/silver syncs arrive.
    pub fn on_buy_commit_or_resync(&mut self) {
        if let BuyerStallStage::Buying {
            seller_dw_id,
            seller_banner,
            ..
        } = &self.stage
        {
            self.stage = BuyerStallStage::Browsing {
                seller_dw_id: *seller_dw_id,
                seller_banner: seller_banner.clone(),
            };
        }
    }

    /// Closes buyer stall view when watched seller transitions to `stall_state == 0`.
    pub fn on_seller_stall_state_changed(&mut self, npc_dw_id: u32, stall_state: u8) -> bool {
        if self.watched_seller_dw_id() == Some(npc_dw_id) && stall_state == 0 {
            self.stage = BuyerStallStage::Idle;
            self.awaiting_room9_clear = false;
            self.last_notice = Some(STALL_REMOTE_CLOSED_NOTICE.to_owned());
            true
        } else {
            false
        }
    }

    pub fn close_local(&mut self) {
        self.stage = BuyerStallStage::Idle;
        self.awaiting_room9_clear = false;
        self.last_notice = None;
    }

    pub fn reset(&mut self) {
        self.stage = BuyerStallStage::Idle;
        self.awaiting_room9_clear = false;
        self.last_notice = None;
    }

    #[must_use]
    pub fn project_view(
        &self,
        inventory: Option<&InventoryState>,
        bag_silver: i32,
        world_seller_banner: Option<&str>,
    ) -> BuyerStallView {
        let (seller_dw_id, seller_banner) = match &self.stage {
            BuyerStallStage::Idle => (None, String::new()),
            BuyerStallStage::Fetching { seller_dw_id } => (
                Some(*seller_dw_id),
                world_seller_banner.unwrap_or_default().to_owned(),
            ),
            BuyerStallStage::Browsing {
                seller_dw_id,
                seller_banner,
            }
            | BuyerStallStage::Buying {
                seller_dw_id,
                seller_banner,
                ..
            } => (Some(*seller_dw_id), seller_banner.clone()),
        };
        let items = project_stall_room_items(inventory, ROOM_STALL_BUY, None);
        BuyerStallView {
            stage: self.stage.clone(),
            seller_dw_id,
            seller_banner,
            items,
            bag_silver,
            last_notice: self.last_notice.clone(),
        }
    }
}

fn project_stall_room_items(
    inventory: Option<&InventoryState>,
    room: u8,
    override_prices: Option<&BTreeMap<u32, u32>>,
) -> Vec<StallItemEntry> {
    let Some(inv) = inventory else {
        return Vec::new();
    };
    let Some(view) = inv.room_view(room) else {
        return Vec::new();
    };
    let mut entries: Vec<StallItemEntry> = view
        .cells
        .into_iter()
        .flatten()
        .map(|placed| {
            let price_copper = override_prices
                .and_then(|map| map.get(&placed.item.id).copied())
                .unwrap_or(placed.item.stall_price);
            StallItemEntry {
                x: placed.location.x,
                y: placed.location.y,
                price_copper,
                item: placed.item.clone(),
            }
        })
        .collect();
    entries.sort_by_key(|entry| (entry.y, entry.x));
    entries
}
