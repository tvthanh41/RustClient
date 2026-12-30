use super::*;

#[derive(Default)]
pub(super) struct ShopCatalogs {
    pub(super) shop_catalog: Option<ShopCatalog>,
    pub(super) shop: MerchantShopState,
    pub(super) equip_shop_catalog: Option<EquipShopCatalog>,
    pub(super) equip_recycle_table: Option<EquipRecycleTable>,
    pub(super) enhance_catalog: Option<EnhanceCatalog>,
    pub(super) equip_shop: EquipShopState,
    pub(super) ib_shop_catalog: Option<IbShopCatalog>,
    pub(super) ib_shop: IbShopState,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OfflineTradeView {
    pub is_open: bool,
    pub items: Vec<u32>,
    // TODO(FEAT-15-40-02): clear on verified S2C offline-trade item-list sync from SO2GameSvrD.
    pub pending_s2c_sync: bool,
}

impl GameSession {
    /// Installs or replaces the merchant shop catalog (`\settings\buysell.txt` + `\settings\goods.txt`).
    pub fn configure_shop_catalog(&mut self, catalog: ShopCatalog) {
        self.shops.shop_catalog = Some(catalog);
    }

    /// Returns the loaded merchant shop catalog when configured.
    #[must_use]
    pub fn shop_catalog(&self) -> Option<&ShopCatalog> {
        self.shops.shop_catalog.as_ref()
    }

    /// Installs or replaces the `KUiEquipShop` catalog (`equip_shop*.txt`).
    pub fn configure_equip_shop_catalog(&mut self, catalog: EquipShopCatalog) {
        self.shops.equip_shop_catalog = Some(catalog);
    }

    /// Returns the loaded `KUiEquipShop` catalog when configured.
    #[must_use]
    pub fn equip_shop_catalog(&self) -> Option<&EquipShopCatalog> {
        self.shops.equip_shop_catalog.as_ref()
    }

    /// Installs or replaces the equipment recycle/split table (`equip_recycle*.txt`).
    pub fn configure_equip_recycle_table(&mut self, table: EquipRecycleTable) {
        self.shops.equip_recycle_table = Some(table);
    }

    /// Returns the loaded equipment recycle/split table when configured (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §1 Claim 4).
    #[must_use]
    pub fn equip_recycle_table(&self) -> Option<&EquipRecycleTable> {
        self.shops.equip_recycle_table.as_ref()
    }

    /// Installs or replaces the enhancement and Bagua suit catalog (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §2.1).
    pub fn configure_enhance_catalog(&mut self, catalog: EnhanceCatalog) {
        self.shops.enhance_catalog = Some(catalog);
    }

    /// Returns the loaded enhancement and Bagua suit catalog when configured.
    #[must_use]
    pub fn enhance_catalog(&self) -> Option<&EnhanceCatalog> {
        self.shops.enhance_catalog.as_ref()
    }

    /// Returns the local player's authoritative account IB Gold Coin balance (`S2C 0x34` `0x59`/`0x5a`).
    #[must_use]
    pub fn local_ib_gold_coin(&self) -> u32 {
        self.sim.world.local_ib_gold_coin()
    }

    /// Returns the local player's authoritative CollectionCoin balance (`S2C 0x34` `0x5b`/`0x5c`).
    #[must_use]
    pub fn local_collection_coin(&self) -> u32 {
        self.sim.world.local_collection_coin()
    }

    /// Installs or replaces the fallback static IBShop catalog (`\settings\item\ib.txt`).
    pub fn configure_ib_shop_catalog(&mut self, catalog: IbShopCatalog) {
        self.shops.ib_shop_catalog = Some(catalog);
    }

    /// Returns the current server-synced IBShop state.
    #[must_use]
    pub const fn ib_shop_state(&self) -> &IbShopState {
        &self.shops.ib_shop
    }

    /// Returns the loaded static IBShop catalog (`\settings\item\ib.txt`) when configured.
    #[must_use]
    pub fn ib_shop_catalog(&self) -> Option<&IbShopCatalog> {
        self.shops.ib_shop_catalog.as_ref()
    }

    /// Projects the server-synced IBShop, with catalog fallback before the sort list arrives.
    #[must_use]
    pub fn ib_shop_view(&self) -> IbShopView {
        self.shops
            .ib_shop
            .project_view(self.ib_shop_catalog(), self.inventory())
    }

    /// Evaluates active `vip_card.txt` card status from `KPlayerTask` `0x0ca4` (card ID)
    /// and `0x0ca5` (activation timestamp).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §4.1 & Addendum (2026-12-18).
    #[must_use]
    pub fn active_vip_card(&self, unix_now_secs: i64) -> Option<&VipCardEntry> {
        let card_id =
            u32::try_from(self.quest_subsystems.quest.task_value(VIP_CARD_ID_TASK_ID)).ok()?;
        let activate_time = i64::from(
            self.quest_subsystems
                .quest
                .task_value(VIP_CARD_ACTIVATE_TIME_TASK_ID),
        );
        self.shops
            .ib_shop_catalog
            .as_ref()?
            .active_vip_card(card_id, activate_time, unix_now_secs)
    }

    /// Returns `true` when the local player has an active `vip_card.txt` card (`0x004441a0`).
    #[must_use]
    pub fn has_active_vip_card(&self, unix_now_secs: i64) -> bool {
        self.active_vip_card(unix_now_secs).is_some()
    }

    /// Evaluates `KActivityCondition::Check` VIP card branch (`0x00429611..0x00429656`):
    /// active `vip_card.txt` card (`0x0ca4`/`0x0ca5`) OR monthly VIP task `0x0d28 == YYYYMM`.
    /// Production seam for `KActivityCondition::Check` / `ActCheckCondition` (`0x0057fe20`; Lua registration out of scope, 0 client PAK callers).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §4.1 & Addendum (2026-12-18).
    #[must_use]
    pub fn check_vip_card_condition(&self, unix_now_secs: i64) -> bool {
        self.has_active_vip_card(unix_now_secs)
            || is_monthly_vip_card_active(
                self.quest_subsystems
                    .quest
                    .task_value(VIP_CARD_MONTHLY_YM_TASK_ID),
                unix_now_secs,
            )
    }

    /// Opens the IBShop state on `sort` and queues `C2S 0x26/0x23` once if sorts are not yet synced.
    pub fn open_ib_shop(&mut self, sort: u8) {
        self.shops.ib_shop.open(sort);
        if let Some(pkt) = self.shops.ib_shop.request_sorts_if_needed() {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        }
    }

    /// Queues `C2S 0x26/0x21` for `(sort, page)` once if that page is not cached or in flight.
    pub fn request_ib_shop_page(&mut self, sort: u8, page: u8) {
        if let Some(pkt) = self.shops.ib_shop.request_page_if_needed(sort, page) {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        }
    }

    /// Validates and queues one `C2S 0x55/0x00` packet per unit with `expected_price = item.want_count`.
    pub fn ib_shop_checkout(
        &mut self,
        sort: u8,
        page: u8,
        pos: u16,
        count: u32,
        unix_now_secs: i64,
    ) -> Result<Vec<C2sNotifyBig>, CoinShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(CoinShopError::Disconnected);
        }
        let packets = self.shops.ib_shop.checkout(
            self.shops.ib_shop_catalog.as_ref(),
            self.inventory(),
            self.silver.bag_silver(),
            self.local_ib_gold_coin(),
            unix_now_secs,
            sort,
            page,
            pos,
            count,
        )?;
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Big(*pkt)));
        }
        Ok(packets)
    }

    /// Returns the authoritative copper-denominated silver ledger (Bag Room `2` & Storage Room `3`).
    #[must_use]
    pub fn silver_ledger(&self) -> &SilverLedger {
        &self.silver
    }

    /// Returns whether incoming trade invites are auto-declined (`[player+0x5300]`).
    #[must_use]
    pub fn trade_auto_reject(&self) -> bool {
        self.trade.auto_reject()
    }

    /// Sets whether incoming trade invites are auto-declined (`[player+0x5300]`).
    pub fn set_trade_auto_reject(&mut self, reject: bool) {
        self.trade.set_auto_reject(reject);
    }

    /// Read-only projection of two-player trade state, Room `5`/`6` items, silver, and 6s timer.
    #[must_use]
    pub fn trade_view(&self) -> TradePanelView {
        self.trade.project_view(
            self.inventory(),
            self.silver.bag_silver(),
            self.session_clock_ms,
        )
    }

    /// Sends a trade invitation (`C2S 0x34`) to `target_dw_id`.
    pub fn request_trade(&mut self, target_dw_id: u32) -> Result<C2sTradeApplyStart, TradeError> {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return Err(TradeError::Disconnected);
        };
        let is_busy = self.is_local_player_trade_busy();
        let pkt = self
            .trade
            .begin_invite(local_dw_id, target_dw_id, is_busy)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::ApplyStart(pkt)));
        Ok(pkt)
    }

    /// Accepts or declines a pending trade invitation (`C2S 0x35`).
    pub fn reply_trade(&mut self, accept: bool) -> Result<C2sTradeReplyStart, TradeError> {
        if self.local_player_dw_id().is_none() {
            return Err(TradeError::Disconnected);
        }
        let is_busy = self.is_local_player_trade_busy();
        let pkt = self.trade.reply_invite(accept, is_busy)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(pkt)));
        Ok(pkt)
    }

    /// Offers a Bag (Room `2`) item onto Trade Room `5` at `(dst_x, dst_y)` (`C2S 0x36`).
    pub fn trade_put_item(
        &mut self,
        bag_x: u8,
        bag_y: u8,
        dst_x: u8,
        dst_y: u8,
    ) -> Result<C2sTradePutItem, TradeError> {
        self.trade.ensure_editable()?;
        let session = self.items.as_ref().ok_or(TradeError::ItemsNotConfigured)?;
        let bag_view = session
            .inventory
            .room_view(ROOM_BAG)
            .ok_or(TradeError::ItemsNotConfigured)?;
        let trade_view = session
            .inventory
            .room_view(ROOM_TRADE_SELF)
            .ok_or(TradeError::ItemsNotConfigured)?;
        if bag_x >= bag_view.width
            || bag_y >= bag_view.height
            || dst_x >= trade_view.width
            || dst_y >= trade_view.height
        {
            return Err(TradeError::InvalidLocation);
        }
        let bag_idx = usize::from(bag_y) * usize::from(bag_view.width) + usize::from(bag_x);
        let placed = bag_view
            .cells
            .get(bag_idx)
            .copied()
            .flatten()
            .ok_or(TradeError::ItemNotFound)?;
        let trade_idx = usize::from(dst_y) * usize::from(trade_view.width) + usize::from(dst_x);
        if trade_view.cells.get(trade_idx).copied().flatten().is_some() {
            return Err(TradeError::SlotOccupied);
        }
        self.trade.add_self_offer(placed.item.id, dst_x, dst_y)?;
        let pkt = C2sTradePutItem::new(ROOM_BAG, bag_x, bag_y, dst_x, dst_y);
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::PutItem(pkt)));
        Ok(pkt)
    }

    /// Removes a previously offered item at `(trade_x, trade_y)` in Room `5` (`C2S 0x37`).
    pub fn trade_get_item(
        &mut self,
        trade_x: u8,
        trade_y: u8,
    ) -> Result<C2sTradeGetItem, TradeError> {
        let pkt = self.trade.remove_self_offer(trade_x, trade_y)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::GetItem(pkt)));
        Ok(pkt)
    }

    /// Updates offered copper-denominated silver (`0 <= amount <= bag_silver`, `C2S 0x38`).
    pub fn trade_set_silver(
        &mut self,
        amount_copper: i32,
    ) -> Result<C2sTradeMoneySync, TradeError> {
        let pkt = self
            .trade
            .set_self_silver(amount_copper, self.silver.bag_silver())?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::MoneySync(pkt)));
        Ok(pkt)
    }

    /// Sets optional self Yinpiao and special-currency trade balance caps (`U-1`;
    /// `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4).
    pub fn trade_set_extra_currency_balances(
        &mut self,
        high_yinpiao: Option<i32>,
        low_yinpiao: Option<i32>,
        special_currency: Option<i32>,
    ) {
        self.trade
            .set_extra_currency_balances(high_yinpiao, low_yinpiao, special_currency);
    }

    /// Updates offered high Yinpiao and queues `C2S 0x26` sub `0x18` (`cli 0x00552b40`).
    pub fn trade_set_high_yinpiao(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_high_yinpiao(amount)?;
        let pkt = C2sNotify::new(0x18, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Updates offered low Yinpiao and queues `C2S 0x26` sub `0x19` (`cli 0x00552bc0`).
    pub fn trade_set_low_yinpiao(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_low_yinpiao(amount)?;
        let pkt = C2sNotify::new(0x19, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Updates offered special trade currency and queues `C2S 0x26` sub `0x2e` (`cli 0x00552c40`).
    pub fn trade_set_special_currency(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_special_currency(amount)?;
        let pkt = C2sNotify::new(0x2e, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Latches local trade lock and queues `C2S 0x39(1)` (no server self-echo).
    pub fn trade_lock(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.latch_lock()?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Confirms trade once both players are locked and the 6,000 ms cooldown has elapsed (`C2S 0x39(2)`).
    pub fn trade_confirm(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.latch_confirm(self.session_clock_ms)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Cancels the active trade (`C2S 0x39(0)`), resets trade state, and clears Rooms `5`/`6`.
    pub fn trade_cancel(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.cancel()?;
        self.clear_trade_rooms();
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Read-only projection of seller stall state, Room `7` items, banner, and marked prices.
    #[must_use]
    pub fn seller_stall_view(&self) -> SellerStallView {
        let player_name = self.local_player_name().unwrap_or_default();
        self.seller_stall
            .project_view(self.inventory(), player_name)
    }

    /// Read-only projection of buyer stall inspection state, Room `9` items, banner, and notices.
    #[must_use]
    pub fn buyer_stall_view(&self) -> BuyerStallView {
        let world_banner = self
            .buyer_stall
            .watched_seller_dw_id()
            .and_then(|id| self.sim.world.entity_stall_banner(id));
        self.buyer_stall
            .project_view(self.inventory(), self.silver.bag_silver(), world_banner)
    }

    /// Returns the idle buyer stall notice without projecting Room `9` items.
    #[must_use]
    pub fn buyer_stall_idle_notice(&self) -> Option<&str> {
        self.buyer_stall.idle_notice()
    }

    /// Opens seller stall preparation (`Closed` -> `Preparing`), initializing default `"Cửa hiệu <PlayerName>"` when empty.
    pub fn stall_open_manage(&mut self) {
        let player_name = self.local_player_name().unwrap_or_default().to_owned();
        self.seller_stall.open_preparing(&player_name);
    }

    /// Closes seller stall preparation UI without altering an open stall.
    pub fn stall_close_manage(&mut self) {
        self.seller_stall.close_preparing();
    }

    /// Sets seller stall banner (`C2S 0x41`, UTF-8 -> 32-B TCVN3 on wire).
    pub fn stall_set_banner(
        &mut self,
        banner_utf8: &str,
    ) -> Result<C2sStallSetSellAdv, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let pkt = self.seller_stall.set_banner(banner_utf8)?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellAdv(pkt.clone()));
        Ok(pkt)
    }

    /// Marks copper-denominated prices on Room `7` items (`C2S 0x42`, split into `<= 7`-item frames).
    pub fn stall_mark_prices(
        &mut self,
        entries: &[(u32, u32)],
    ) -> Result<Vec<C2sStallMarkPrice>, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        if self.seller_stall.is_stalling() {
            return Err(StallError::StallOpen);
        }
        if entries.is_empty() {
            return Err(StallError::EmptyPriceBatch);
        }
        {
            let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
            for &(item_id, price) in entries {
                let Some(placed) = session.inventory.item(item_id) else {
                    return Err(StallError::ItemNotInStall);
                };
                if placed.location.room != ROOM_STALL_SELL {
                    return Err(StallError::ItemNotInStall);
                }
                if price == 0 || price > MAX_SILVER_COPPER as u32 {
                    return Err(StallError::InvalidPrice);
                }
            }
        }
        let batches = self.seller_stall.mark_prices_batches(entries)?;
        for &(item_id, price) in entries {
            self.set_room7_item_stall_price(item_id, price);
        }
        for batch in &batches {
            self.outbound_packets
                .push(ClientPacket::StallMarkPrice(batch.clone()));
        }
        Ok(batches)
    }

    /// Validates seller open pre-checks and queues `C2S 0x43(1)` (`StallSetSellState`).
    pub fn stall_open(&mut self) -> Result<C2sStallSetSellState, StallError> {
        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(StallError::Disconnected);
        };
        let is_alive = !matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse);
        let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
        let room7 = session
            .inventory
            .room_view(ROOM_STALL_SELL)
            .ok_or(StallError::ItemsNotConfigured)?;
        let room7_item_ids: Vec<u32> = room7
            .cells
            .into_iter()
            .flatten()
            .map(|placed| placed.item.id)
            .collect();
        let trade_idle = matches!(self.trade.stage(), TradeStage::Idle);
        let pkt = self
            .seller_stall
            .validate_open(&room7_item_ids, trade_idle, is_alive)?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellState(pkt));
        Ok(pkt)
    }

    /// Queues `C2S 0x43(0)` (`StallSetSellState`) to close the local player's open stall.
    pub fn stall_close(&mut self) -> Result<C2sStallSetSellState, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let pkt = self.seller_stall.close()?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellState(pkt));
        Ok(pkt)
    }

    /// Inspects a stalling player (`C2S 0x44`), clearing Room `9` and entering `Fetching`.
    pub fn stall_inspect(&mut self, seller_dw_id: u32) -> Result<C2sStallViewStall, StallError> {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return Err(StallError::Disconnected);
        };
        if self.items.is_none() {
            return Err(StallError::ItemsNotConfigured);
        }
        let known_stall_state = self.sim.world.entity_stall_state(seller_dw_id);
        let pkt = self
            .buyer_stall
            .begin_inspect(local_dw_id, seller_dw_id, known_stall_state)?;
        self.clear_buyer_stall_room();
        self.outbound_packets
            .push(ClientPacket::StallViewStall(pkt));
        Ok(pkt)
    }

    /// Buys a Room `9` item at its displayed `stall_price` (`C2S 0x45`) without mutating Bag or Silver locally.
    pub fn stall_buy(&mut self, item_id: u32) -> Result<C2sStallBuy, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let expected_price = {
            let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
            let placed = session
                .inventory
                .item(item_id)
                .ok_or(StallError::BuyerItemNotFound)?;
            if placed.location.room != ROOM_STALL_BUY {
                return Err(StallError::BuyerItemNotFound);
            }
            placed.item.stall_price
        };
        let pkt = self
            .buyer_stall
            .begin_buy(item_id, expected_price, self.silver.bag_silver())?;
        self.outbound_packets.push(ClientPacket::StallBuy(pkt));
        Ok(pkt)
    }

    /// Closes the buyer stall window locally, clearing Room `9` and returning to `Idle`.
    pub fn stall_close_buyer(&mut self) {
        self.clear_buyer_stall_room();
        self.buyer_stall.close_local();
    }

    /// Read-only projection of `KUiStoreBox` open state, lock flags, pages, silver, and active page items.
    #[must_use]
    pub fn storage_panel_view(&self) -> StoragePanelView {
        self.storage.project_view(self.inventory(), &self.silver)
    }

    /// Closes `KUiStoreBox` locally with no C2S close packet (`z_unpacked.exe 0x006fd820`).
    pub fn close_storage_local(&mut self) {
        self.storage.close_local();
    }

    /// Switches active storage page (`0 <= page < unlocked_pages`).
    pub fn set_storage_active_page(&mut self, page: u8) -> bool {
        self.storage.set_active_page(page)
    }

    /// Updates unlocked storage pages, clamped to `2..=10` pending `U-1`.
    pub fn set_storage_unlocked_pages(&mut self, pages: u8) {
        self.storage.set_unlocked_pages(pages);
    }

    /// Moves an item involving `ROOM_STORAGE` (`3`) when storage is open and within unlocked pages (`y < unlocked_pages * 7`).
    pub fn storage_move_item(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> Result<(), StorageError> {
        self.storage.validate_open()?;
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        if placed.location.room == ROOM_STORAGE {
            self.storage
                .validate_storage_coord(placed.location.x, placed.location.y)?;
        }
        if target.room == ROOM_STORAGE {
            self.storage.validate_storage_coord(target.x, target.y)?;
        }
        if self.request_item_move(item_id, target, requirements) {
            Ok(())
        } else {
            Err(StorageError::InvalidMove)
        }
    }

    /// Splits a stack in `ROOM_STORAGE` (`3`) or `ROOM_BAG` (`2`) when storage is open (`C2S 0x40`).
    pub fn storage_split_item(
        &mut self,
        item_id: u32,
        split_count: u16,
    ) -> Result<(), StorageError> {
        self.storage.validate_open()?;
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        if placed.location.room == ROOM_STORAGE {
            self.storage
                .validate_storage_coord(placed.location.x, placed.location.y)?;
        }
        if self.request_item_split(item_id, split_count) {
            Ok(())
        } else {
            Err(StorageError::InvalidSplit)
        }
    }

    /// Deposits or withdraws copper-denominated silver between Bag (`2`) and Storage (`3`) (`C2S 0x3b`).
    pub fn storage_exchange_silver(
        &mut self,
        src_room: u8,
        dst_room: u8,
        amount: i32,
    ) -> Result<C2sExchangeMoney, StorageError> {
        if self.local_player_dw_id().is_none() {
            return Err(StorageError::Disconnected);
        }
        let pkt =
            self.storage
                .validate_exchange_silver(&self.silver, src_room, dst_room, amount)?;
        self.outbound_packets.push(ClientPacket::ExchangeMoney(pkt));
        Ok(pkt)
    }

    /// Validates and queues a `C2S 0x3c` (`BoxOperation`) request.
    pub fn storage_box_operation(
        &mut self,
        request: StorageBoxRequest<'_>,
    ) -> Result<C2sBoxOperation, StorageError> {
        if self.local_player_dw_id().is_none() {
            return Err(StorageError::Disconnected);
        }
        let pkt = request.to_packet()?;
        self.outbound_packets
            .push(ClientPacket::BoxOperation(Box::new(pkt)));
        Ok(pkt)
    }

    /// Returns `true` when `KUiShop` is currently open without projecting a view snapshot.
    #[must_use]
    pub const fn is_merchant_shop_open(&self) -> bool {
        self.shops.shop.is_open()
    }

    /// Read-only projection of `KUiShop` open state, `price_rate`-scaled entries, and `U-3` coin guard.
    #[must_use]
    pub fn merchant_shop_view(&self) -> MerchantShopView {
        self.shops.shop.project_view(
            self.shops.shop_catalog.as_ref(),
            self.item_catalog(),
            self.silver.bag_silver(),
        )
    }

    /// Closes `KUiShop` locally with no C2S close packet (`z_unpacked.exe 0x006fa940`).
    pub fn close_shop_local(&mut self) {
        self.shops.shop.close_local();
    }

    /// Returns `true` when `KUiEquipShop` is currently open without projecting a view snapshot.
    #[must_use]
    pub const fn is_equip_shop_open(&self) -> bool {
        self.shops.equip_shop.is_open()
    }

    /// Read-only projection of `KUiEquipShop` (`S2C 0x7a DoScript` -> `C2S 0x55/0x03`).
    #[must_use]
    pub fn equip_shop_view(&self) -> EquipShopView {
        self.shops
            .equip_shop
            .project_view(self.shops.equip_shop_catalog.as_ref(), self.item_catalog())
    }

    /// Closes `KUiEquipShop` locally with no C2S close packet.
    pub fn close_equip_shop_local(&mut self) {
        self.shops.equip_shop.close_local();
    }

    pub fn offline_trade_view(&self) -> OfflineTradeView {
        OfflineTradeView {
            is_open: self.offline_trade.is_open,
            items: self.offline_trade.items.clone(),
            pending_s2c_sync: self.offline_trade.pending_s2c_sync,
        }
    }

    /// Legacy `OpenWindow` (`0x006b9a8a`): local-only init, 0 C2S packets.
    pub fn open_offline_trade_local(&mut self) {
        self.offline_trade = OfflineTradeState {
            is_open: true,
            items: Vec::new(),
            pending_s2c_sync: false,
        };
    }

    /// Legacy `CloseWindow` (`0x006b8bae`, `sub=0`): local-only reset, 0 C2S packets.
    pub fn offline_trade_reset_local(&mut self) {
        self.offline_trade = OfflineTradeState::default();
    }

    /// Legacy `sub=1` (`0x006b92ac`): emits 6-byte `C2S 0x26` (`Notify`) sub-cmd `0x39`.
    pub fn offline_trade_add_item(&mut self, item_id: u32) -> bool {
        if !self.offline_trade.is_open
            || item_id == 0
            || self.offline_trade.items.contains(&item_id)
        {
            return false;
        }
        self.offline_trade.items.push(item_id);
        self.offline_trade.pending_s2c_sync = true;
        self.send_notify_envelope(C2sNotifyEnvelope::standard(0x39, item_id));
        true
    }

    /// Legacy `sub=2` (`0x006b91cb`): validates presence and emits `C2S 0x26` sub-cmd `0x3a`.
    pub fn offline_trade_remove_item(&mut self, item_id: u32) -> bool {
        if !self.offline_trade.is_open || item_id == 0 {
            return false;
        }
        let Some(pos) = self
            .offline_trade
            .items
            .iter()
            .position(|&id| id == item_id)
        else {
            return false;
        };
        self.offline_trade.items.remove(pos);
        self.offline_trade.pending_s2c_sync = true;
        self.send_notify_envelope(C2sNotifyEnvelope::standard(0x3a, item_id));
        true
    }

    /// Switches active `KUiEquipShop` page (`0 <= page < page_count`).
    pub fn set_equip_shop_page(&mut self, page: usize) -> bool {
        let total_items = self.shops.equip_shop_catalog.as_ref().map_or(0, |cat| {
            cat.shop_goods(self.shops.equip_shop.shop_id()).len()
        });
        self.shops.equip_shop.set_page(page, total_items)
    }

    /// Updates `KUiEquipShop` page capacity (`page_size > 0`) and resets to page 0.
    pub fn set_equip_shop_page_size(&mut self, page_size: usize) -> bool {
        self.shops.equip_shop.set_page_size(page_size)
    }

    /// Validates and queues a 10-byte `C2S 0x55` sub `0x03` (`EquipShop` exchange) packet.
    pub fn equip_shop_exchange(
        &mut self,
        good_id: u32,
        exchange_id: u16,
        count: u16,
    ) -> Result<C2sNotifyBig, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        let pkt = self.shops.equip_shop.validate_exchange(
            self.shops.equip_shop_catalog.as_ref(),
            good_id,
            exchange_id,
            count,
        )?;
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Big(pkt)));
        Ok(pkt)
    }

    /// Switches active merchant shop page (`0 <= page < page_count`).
    pub fn set_shop_active_page(&mut self, page: usize) -> bool {
        let total_items = self
            .shops
            .shop_catalog
            .as_ref()
            .and_then(|cat| cat.shop_items(self.shops.shop.shop_id()))
            .map_or(0, |items| items.len());
        self.shops.shop.set_active_page(page, total_items)
    }

    /// Updates merchant shop page capacity (`page_size > 0`) and resets to page 0.
    pub fn set_shop_page_size(&mut self, page_size: usize) -> bool {
        self.shops.shop.set_page_size(page_size)
    }

    /// Sets the active shop tax rate (`TxtCess`) in permille (e.g. `50` = `5.0%`).
    pub fn set_shop_cess_permille(&mut self, cess_permille: u16) {
        self.shops.shop.set_cess_permille(cess_permille);
    }

    /// Estimates the silver payout and tax breakdown for selling bag item `item_id`.
    #[must_use]
    pub fn shop_sell_quote(&self, item_id: u32) -> Option<SellQuote> {
        let session = self.items.as_ref()?;
        let placed = session.inventory.item(item_id)?;
        if placed.location.room != ROOM_BAG {
            return Some(SellQuote {
                gross_copper: 0,
                tax_copper: 0,
                net_copper: 0,
                is_coin_override: false,
                sellable: false,
            });
        }
        let base_price = self
            .item_catalog()
            .and_then(|cat| cat.get(placed.item.key))
            .and_then(|tpl| tpl.price())
            .map_or(0, |p| u32::try_from(p.max(0)).unwrap_or(0));
        let (cur_dur, max_dur) = placed.item.details.as_ref().map_or((0, 0), |d| {
            (
                u16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]]),
                u16::from_le_bytes([d.fields[0x1a], d.fields[0x1b]]),
            )
        });
        let skip_durability_and_half = placed.item.key.genre != 0;
        let mut quote = estimate_sell_price(
            base_price,
            0,
            false,
            skip_durability_and_half,
            false,
            cur_dur,
            max_dur,
            self.shops.shop.cess_permille(),
        );
        if skip_durability_and_half {
            let stack_count = u32::from(
                placed
                    .item
                    .quantity()
                    .map_or_else(|| cur_dur.max(1), NonZeroU16::get),
            );
            quote.gross_copper = quote.gross_copper.saturating_mul(stack_count);
            quote.tax_copper = quote.tax_copper.saturating_mul(stack_count);
            quote.net_copper = quote.net_copper.saturating_mul(stack_count);
        }
        Some(quote)
    }

    /// Buys `count` (`1..=1000`) of slot `buy_idx` (`C2S 0x27`) from the open shop after checking
    /// bag coins (`(2,1,198)`) or the scaled silver price, depending on the item's currency.
    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 1.
    pub fn shop_buy(&mut self, buy_idx: u8, count: u16) -> Result<C2sPlayerBuyCmd, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        let coin_balance = count_default_bag_coins(self.items.as_ref().map(|s| &s.inventory));
        let pkt = self.shops
            .shop
            .validate_buy_with_coin(
                self.shops.shop_catalog.as_ref(),
                self.silver.bag_silver(),
                coin_balance,
                buy_idx,
                count,
            )
            .map_err(|err| match err {
                CoinShopError::Disconnected => ShopError::Disconnected,
                CoinShopError::ItemsNotConfigured => ShopError::ItemsNotConfigured,
                CoinShopError::CatalogNotConfigured => ShopError::CatalogNotConfigured,
                CoinShopError::NotOpen => ShopError::NotOpen,
                CoinShopError::InvalidCount => ShopError::InvalidCount,
                CoinShopError::ItemNotFound => ShopError::ItemNotFound,
                CoinShopError::InsufficientSilver => ShopError::InsufficientSilver,
                CoinShopError::InsufficientCoins => ShopError::InsufficientCoins,
                CoinShopError::Expired | CoinShopError::InsufficientYinpiao => unreachable!(
                    "IBShop-only CoinShopError variant cannot be returned by MerchantShopState::validate_buy_with_coin"
                ),
            })?;
        self.outbound_packets.push(ClientPacket::PlayerBuyCmd(pkt));
        Ok(pkt)
    }

    /// Sells a Bag (`ROOM_BAG`) item to the active merchant (`C2S 0x26 sub 0x04`).
    pub fn shop_sell(&mut self, item_id: u32) -> Result<C2sSellItem, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        self.shops.shop.validate_open()?;
        let session = self.items.as_ref().ok_or(ShopError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(ShopError::ItemNotFound)?;
        if placed.location.room != ROOM_BAG {
            return Err(ShopError::ItemNotSellable);
        }
        let pkt = C2sSellItem::new(item_id);
        self.outbound_packets.push(ClientPacket::SellItem(pkt));
        Ok(pkt)
    }

    /// Repairs an item at `(room, x, y)` using normal or special mode (`C2S 0x26 sub 0x0c/0x10/0x11/0x12`).
    pub fn shop_repair(
        &mut self,
        room: u8,
        x: u8,
        y: u8,
        mode: ShopRepairMode,
    ) -> Result<C2sRepairItem, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        self.shops.shop.validate_open()?;
        let session = self.items.as_ref().ok_or(ShopError::ItemsNotConfigured)?;
        let pkt = mode.to_packet(room, x, y)?;
        let view = session
            .inventory
            .room_view(room)
            .ok_or(ShopError::InvalidLocation)?;
        if x >= view.width || y >= view.height {
            return Err(ShopError::InvalidLocation);
        }
        let idx = usize::from(y) * usize::from(view.width) + usize::from(x);
        let placed = view
            .cells
            .get(idx)
            .and_then(|cell| cell.as_ref())
            .ok_or(ShopError::ItemNotFound)?;
        let (cur_dur, max_dur) = placed.item.details.as_ref().map_or((0, 0), |d| {
            (
                u16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]]),
                u16::from_le_bytes([d.fields[0x1a], d.fields[0x1b]]),
            )
        });
        if !can_repair_item(cur_dur, max_dur) {
            return Err(ShopError::ItemNotRepairable);
        }
        self.outbound_packets.push(ClientPacket::RepairItem(pkt));
        Ok(pkt)
    }

    pub(super) fn notify_item_removed_from_trade(&mut self, item_id: u32, removed_room: u8) {
        self.trade.on_self_item_removed(item_id);
        if removed_room == ROOM_TRADE_PARTNER {
            self.trade.on_partner_item_changed(self.session_clock_ms);
        }
        if removed_room == ROOM_STALL_SELL {
            self.seller_stall.prune_room7_item(item_id);
        }
    }

    pub(super) fn clear_trade_rooms(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_TRADE_SELF);
            session.inventory.clear_room(ROOM_TRADE_PARTNER);
        }
    }

    pub(super) fn clear_buyer_stall_room(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_STALL_BUY);
        }
    }

    pub(super) fn clear_stall_rooms(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_STALL_SELL);
            session.inventory.clear_room(ROOM_STALL_BUY);
        }
    }

    pub(super) fn clear_stall_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::StallSetSellAdv(_)
                    | ClientPacket::StallMarkPrice(_)
                    | ClientPacket::StallSetSellState(_)
                    | ClientPacket::StallViewStall(_)
                    | ClientPacket::StallBuy(_)
            )
        });
    }

    pub(super) fn clear_storage_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::ExchangeMoney(_) | ClientPacket::BoxOperation(_)
            )
        });
    }

    pub(super) fn clear_shop_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::PlayerBuyCmd(_)
                    | ClientPacket::SellItem(_)
                    | ClientPacket::RepairItem(_)
                    | ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig {
                        sub_opcode: C2sNotifyBig::SUB_EQUIP_SHOP_EXCHANGE,
                        ..
                    }))
            )
        });
    }

    fn set_room7_item_stall_price(&mut self, item_id: u32, price: u32) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(item_id) else {
            return;
        };
        if placed.location.room != ROOM_STALL_SELL {
            return;
        }
        let updated = placed.item.clone().with_stall_price(price);
        let target = PlacementTarget::Exact(placed.location);
        let _ = session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                item: updated,
                target,
            }]);
    }

    pub(super) fn sync_room7_prices_from_seller_stall(&mut self) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let updates: Vec<ConfirmedInventoryChange> = session
            .inventory
            .room_view(ROOM_STALL_SELL)
            .map(|view| {
                view.cells
                    .into_iter()
                    .flatten()
                    .filter_map(|placed| {
                        let price = self
                            .seller_stall
                            .marked_prices()
                            .get(&placed.item.id)
                            .copied()
                            .unwrap_or(0);
                        (placed.item.stall_price != price).then(|| {
                            ConfirmedInventoryChange::Upsert {
                                item: placed.item.clone().with_stall_price(price),
                                target: PlacementTarget::Exact(placed.location),
                            }
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !updates.is_empty() {
            let _ = session.inventory.apply_confirmed_change(&updates);
        }
    }

    pub(super) fn local_player_stall_state(&self) -> Option<u8> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.stall_state)
    }

    pub(super) fn is_local_player_trade_busy(&self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return true;
        };
        entity.stall_state != 0 || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
    }
}
