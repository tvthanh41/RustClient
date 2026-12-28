use jx2_item::{
    InventoryState, ItemInstance, MAX_SILVER_COPPER, ROOM_TRADE_PARTNER, ROOM_TRADE_SELF,
};
use jx2_protocol::{
    C2sTradeApplyStart, C2sTradeGetItem, C2sTradeMoneySync, C2sTradeReplyStart,
    C2sTradeStateChange, S2cTradeStateSync,
};

/// Anti-scam confirmation delay in milliseconds (`0x1770`, `z_unpacked.exe 0x00702180`).
pub const TRADE_CONFIRM_COOLDOWN_MS: u64 = 6_000;

/// Width of trade grids (`ROOM_TRADE_SELF` = 5, `ROOM_TRADE_PARTNER` = 6).
pub const TRADE_GRID_WIDTH: u8 = 3;

/// Height of trade grids (`ROOM_TRADE_SELF` = 5, `ROOM_TRADE_PARTNER` = 6).
pub const TRADE_GRID_HEIGHT: u8 = 5;

/// Authoritative two-player trade lifecycle (`KPlayerTrade`, `KUiTrade`).
///
/// See `docs/evidence/trade-stall-screen-contract.md` §3.3.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TradeStage {
    #[default]
    Idle,
    InviteSent {
        target_dw_id: u32,
    },
    InvitePrompt {
        requester_dw_id: u32,
        requester_name: String,
    },
    Active {
        partner_dw_id: u32,
        partner_level: u8,
        partner_name: String,
        self_silver: i32,
        partner_silver: i32,
        self_locked: bool,
        partner_locked: bool,
        self_confirmed: bool,
        partner_confirmed: bool,
        cooldown_until_ms: u64,
    },
}

/// Structured status kinds mapped from `S2C 0x42` (`SystemMessageId`) trade codes (`U-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeNoticeKind {
    Success,
    SelfCancelled,
    PartnerCancelled,
    Overweight,
    BagFull,
    BusyOrInvalid,
    InviteDeclined,
}

/// Last trade-related system notice (`S2C 0x42`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeNotice {
    pub msg_id: u16,
    pub kind: TradeNoticeKind,
    pub text: String,
}

/// Client-side pre-send rejection reasons for trade actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TradeError {
    #[error("local player is not connected")]
    Disconnected,
    #[error("inventory session is not configured")]
    ItemsNotConfigured,
    #[error("cannot start a trade while busy or already in a trade")]
    Busy,
    #[error("invalid trade target")]
    InvalidTarget,
    #[error("no pending incoming trade invitation")]
    NoPendingInvite,
    #[error("no active trade session")]
    NotActive,
    #[error("trade offer is already locked")]
    SelfAlreadyLocked,
    #[error("must lock your trade offer before confirming")]
    SelfNotLocked,
    #[error("partner must lock their trade offer before confirming")]
    PartnerNotLocked,
    #[error("trade is already confirmed")]
    AlreadyConfirmed,
    #[error("confirm cooldown active ({remaining_ms} ms remaining)")]
    ConfirmCooldownActive { remaining_ms: u64 },
    #[error("item not found at specified slot")]
    ItemNotFound,
    #[error("item is already offered in this trade")]
    ItemAlreadyOffered,
    #[error("invalid trade or bag coordinates")]
    InvalidLocation,
    #[error("trade slot is already occupied")]
    SlotOccupied,
    #[error("invalid silver offer amount")]
    InvalidSilverAmount,
}

/// One item projected onto a trade grid (`ROOM_TRADE_SELF` or `ROOM_TRADE_PARTNER`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeItemEntry {
    pub x: u8,
    pub y: u8,
    pub item: ItemInstance,
}

/// Read-only snapshot consumed by `KUiTrade` and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradePanelView {
    pub stage: TradeStage,
    pub self_items: Vec<TradeItemEntry>,
    pub partner_items: Vec<TradeItemEntry>,
    pub bag_silver: i32,
    pub self_silver: i32,
    pub partner_silver: i32,
    pub self_locked: bool,
    pub partner_locked: bool,
    pub self_confirmed: bool,
    pub partner_confirmed: bool,
    pub confirm_cooldown_remaining_ms: u64,
    pub last_notice: Option<TradeNotice>,
    pub self_high_yinpiao: i32,
    pub self_low_yinpiao: i32,
    pub self_special_currency: i32,
    pub partner_high_yinpiao: i32,
    pub partner_low_yinpiao: i32,
    pub partner_special_currency: i32,
    pub self_high_yinpiao_balance: Option<i32>,
    pub self_low_yinpiao_balance: Option<i32>,
    pub self_special_currency_balance: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TradeSelfOffer {
    item_id: u32,
    trade_x: u8,
    trade_y: u8,
}

/// Tracks active trade state, local Room `5` offer placements, lock/confirm latches, and 6s cooldown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeSessionState {
    stage: TradeStage,
    self_offers: Vec<TradeSelfOffer>,
    auto_reject: bool,
    last_notice: Option<TradeNotice>,
    self_high_yinpiao: i32,
    self_low_yinpiao: i32,
    self_special_currency: i32,
    partner_high_yinpiao: i32,
    partner_low_yinpiao: i32,
    partner_special_currency: i32,
    self_high_yinpiao_balance: Option<i32>,
    self_low_yinpiao_balance: Option<i32>,
    self_special_currency_balance: Option<i32>,
}

impl TradeSessionState {
    #[must_use]
    pub fn stage(&self) -> &TradeStage {
        &self.stage
    }

    #[must_use]
    pub fn auto_reject(&self) -> bool {
        self.auto_reject
    }

    pub fn set_auto_reject(&mut self, reject: bool) {
        self.auto_reject = reject;
    }

    #[must_use]
    pub fn last_notice(&self) -> Option<&TradeNotice> {
        self.last_notice.as_ref()
    }

    #[must_use]
    pub fn confirm_cooldown_remaining_ms(&self, now_ms: u64) -> u64 {
        match self.stage {
            TradeStage::Active {
                cooldown_until_ms, ..
            } => cooldown_until_ms.saturating_sub(now_ms),
            _ => 0,
        }
    }

    pub fn ensure_editable(&self) -> Result<(), TradeError> {
        match self.stage {
            TradeStage::Active { self_locked, .. } => {
                if self_locked {
                    Err(TradeError::SelfAlreadyLocked)
                } else {
                    Ok(())
                }
            }
            _ => Err(TradeError::NotActive),
        }
    }

    pub fn begin_invite(
        &mut self,
        local_dw_id: u32,
        target_dw_id: u32,
        is_busy: bool,
    ) -> Result<C2sTradeApplyStart, TradeError> {
        if is_busy || !matches!(self.stage, TradeStage::Idle | TradeStage::InviteSent { .. }) {
            return Err(TradeError::Busy);
        }
        if target_dw_id == 0 || target_dw_id == local_dw_id {
            return Err(TradeError::InvalidTarget);
        }
        self.stage = TradeStage::InviteSent { target_dw_id };
        Ok(C2sTradeApplyStart::new(target_dw_id))
    }

    pub fn reply_invite(
        &mut self,
        accept: bool,
        is_busy: bool,
    ) -> Result<C2sTradeReplyStart, TradeError> {
        let requester_dw_id = match self.stage {
            TradeStage::InvitePrompt {
                requester_dw_id, ..
            } => requester_dw_id,
            _ => return Err(TradeError::NoPendingInvite),
        };
        if accept && is_busy {
            return Err(TradeError::Busy);
        }
        self.stage = TradeStage::Idle;
        Ok(C2sTradeReplyStart::new(accept, requester_dw_id))
    }

    pub fn add_self_offer(&mut self, item_id: u32, dst_x: u8, dst_y: u8) -> Result<(), TradeError> {
        self.ensure_editable()?;
        if dst_x >= TRADE_GRID_WIDTH || dst_y >= TRADE_GRID_HEIGHT {
            return Err(TradeError::InvalidLocation);
        }
        if self
            .self_offers
            .iter()
            .any(|offer| offer.item_id == item_id)
        {
            return Err(TradeError::ItemAlreadyOffered);
        }
        if self
            .self_offers
            .iter()
            .any(|offer| offer.trade_x == dst_x && offer.trade_y == dst_y)
        {
            return Err(TradeError::SlotOccupied);
        }
        self.self_offers.push(TradeSelfOffer {
            item_id,
            trade_x: dst_x,
            trade_y: dst_y,
        });
        Ok(())
    }

    pub fn remove_self_offer(
        &mut self,
        trade_x: u8,
        trade_y: u8,
    ) -> Result<C2sTradeGetItem, TradeError> {
        self.ensure_editable()?;
        if trade_x >= TRADE_GRID_WIDTH || trade_y >= TRADE_GRID_HEIGHT {
            return Err(TradeError::InvalidLocation);
        }
        let Some(pos) = self
            .self_offers
            .iter()
            .position(|offer| offer.trade_x == trade_x && offer.trade_y == trade_y)
        else {
            return Err(TradeError::ItemNotFound);
        };
        self.self_offers.remove(pos);
        Ok(C2sTradeGetItem::new(trade_x, trade_y))
    }

    pub fn set_self_silver(
        &mut self,
        amount_copper: i32,
        bag_silver: i32,
    ) -> Result<C2sTradeMoneySync, TradeError> {
        self.ensure_editable()?;
        if amount_copper < 0 || amount_copper > bag_silver || amount_copper > MAX_SILVER_COPPER {
            return Err(TradeError::InvalidSilverAmount);
        }
        if let TradeStage::Active { self_silver, .. } = &mut self.stage {
            *self_silver = amount_copper;
        }
        Ok(C2sTradeMoneySync::new(amount_copper))
    }

    /// Latches `self_locked = true` locally because `C2S 0x39(1)` has no server self-echo.
    pub fn latch_lock(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        self.ensure_editable()?;
        if let TradeStage::Active { self_locked, .. } = &mut self.stage {
            *self_locked = true;
        }
        Ok(C2sTradeStateChange::new(C2sTradeStateChange::STATE_LOCK))
    }

    /// Enforces both-locked + 6,000 ms cooldown, then latches `self_confirmed = true` locally.
    pub fn latch_confirm(&mut self, now_ms: u64) -> Result<C2sTradeStateChange, TradeError> {
        let TradeStage::Active {
            self_locked,
            partner_locked,
            self_confirmed,
            cooldown_until_ms,
            ..
        } = &mut self.stage
        else {
            return Err(TradeError::NotActive);
        };
        if !*self_locked {
            return Err(TradeError::SelfNotLocked);
        }
        if !*partner_locked {
            return Err(TradeError::PartnerNotLocked);
        }
        if *self_confirmed {
            return Err(TradeError::AlreadyConfirmed);
        }
        if now_ms < *cooldown_until_ms {
            return Err(TradeError::ConfirmCooldownActive {
                remaining_ms: *cooldown_until_ms - now_ms,
            });
        }
        *self_confirmed = true;
        Ok(C2sTradeStateChange::new(C2sTradeStateChange::STATE_CONFIRM))
    }

    /// Sets optional self balance caps (`U-1`). See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn set_extra_currency_balances(
        &mut self,
        high_yinpiao: Option<i32>,
        low_yinpiao: Option<i32>,
        special_currency: Option<i32>,
    ) {
        self.self_high_yinpiao_balance = high_yinpiao.map(|v| v.max(0));
        self.self_low_yinpiao_balance = low_yinpiao.map(|v| v.max(0));
        self.self_special_currency_balance = special_currency.map(|v| v.max(0));
    }

    fn set_extra_offer(
        ensure_editable: Result<(), TradeError>,
        offer_slot: &mut i32,
        cap_opt: Option<i32>,
        amount: i32,
    ) -> Result<i32, TradeError> {
        ensure_editable?;
        let Some(cap) = cap_opt else {
            return Err(TradeError::InvalidSilverAmount);
        };
        if amount < 0 || amount > cap {
            return Err(TradeError::InvalidSilverAmount);
        }
        *offer_slot = amount;
        Ok(amount)
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn set_self_high_yinpiao(&mut self, amount: i32) -> Result<i32, TradeError> {
        let editable = self.ensure_editable();
        Self::set_extra_offer(
            editable,
            &mut self.self_high_yinpiao,
            self.self_high_yinpiao_balance,
            amount,
        )
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn set_self_low_yinpiao(&mut self, amount: i32) -> Result<i32, TradeError> {
        let editable = self.ensure_editable();
        Self::set_extra_offer(
            editable,
            &mut self.self_low_yinpiao,
            self.self_low_yinpiao_balance,
            amount,
        )
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn set_self_special_currency(&mut self, amount: i32) -> Result<i32, TradeError> {
        let editable = self.ensure_editable();
        Self::set_extra_offer(
            editable,
            &mut self.self_special_currency,
            self.self_special_currency_balance,
            amount,
        )
    }

    /// Cancels an active trade (`C2S 0x39(0)`); there is no unlock state.
    pub fn cancel(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        if !matches!(self.stage, TradeStage::Active { .. }) {
            return Err(TradeError::NotActive);
        }
        self.self_offers.clear();
        self.clear_extra_offers();
        self.stage = TradeStage::Idle;
        Ok(C2sTradeStateChange::new(C2sTradeStateChange::STATE_CANCEL))
    }

    /// Handles `S2C 0x46` (`TradeApplySync`), returning an auto-decline `C2S 0x35(0)` when busy.
    pub fn on_trade_apply(
        &mut self,
        requester_dw_id: u32,
        requester_name: String,
        is_busy: bool,
    ) -> Option<C2sTradeReplyStart> {
        if is_busy
            || self.auto_reject
            || !matches!(self.stage, TradeStage::Idle | TradeStage::InviteSent { .. })
        {
            return Some(C2sTradeReplyStart::new(false, requester_dw_id));
        }
        self.stage = TradeStage::InvitePrompt {
            requester_dw_id,
            requester_name,
        };
        None
    }

    /// Handles `S2C 0x45` (`TradeStartSync`), opening (`level != 0`) or closing (`0`) the trade.
    pub fn on_trade_start(
        &mut self,
        partner_level_or_zero: u8,
        partner_dw_id: u32,
        partner_name: String,
        now_ms: u64,
    ) {
        self.self_offers.clear();
        self.clear_extra_offers();
        if partner_level_or_zero == 0 {
            self.stage = TradeStage::Idle;
        } else {
            self.stage = TradeStage::Active {
                partner_dw_id,
                partner_level: partner_level_or_zero,
                partner_name,
                self_silver: 0,
                partner_silver: 0,
                self_locked: false,
                partner_locked: false,
                self_confirmed: false,
                partner_confirmed: false,
                cooldown_until_ms: now_ms,
            };
        }
    }

    /// Handles `S2C 0x47` (`TradeStateSync`); returns `true` when rooms `5`/`6` must be cleared.
    pub fn on_trade_state(&mut self, state: u8, now_ms: u64) -> bool {
        match state {
            S2cTradeStateSync::STATE_CLOSE => {
                self.self_offers.clear();
                self.clear_extra_offers();
                self.stage = TradeStage::Idle;
                true
            }
            S2cTradeStateSync::STATE_PARTNER_LOCKED => {
                if let TradeStage::Active { partner_locked, .. } = &mut self.stage {
                    *partner_locked = true;
                    self.reset_cooldown(now_ms);
                }
                false
            }
            S2cTradeStateSync::STATE_PARTNER_CONFIRMED => {
                if let TradeStage::Active {
                    partner_confirmed, ..
                } = &mut self.stage
                {
                    *partner_confirmed = true;
                }
                false
            }
            _ => false,
        }
    }

    pub fn on_partner_item_changed(&mut self, now_ms: u64) {
        self.reset_cooldown(now_ms);
    }

    pub fn on_partner_money_changed(&mut self, partner_silver: i32, now_ms: u64) {
        if let TradeStage::Active {
            partner_silver: slot,
            ..
        } = &mut self.stage
        {
            *slot = partner_silver.clamp(0, MAX_SILVER_COPPER);
            self.reset_cooldown(now_ms);
        }
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn on_partner_high_yinpiao_changed(&mut self, amount: i32, now_ms: u64) {
        if matches!(self.stage, TradeStage::Active { .. }) {
            self.partner_high_yinpiao = amount.max(0);
            self.reset_cooldown(now_ms);
        }
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn on_partner_low_yinpiao_changed(&mut self, amount: i32, now_ms: u64) {
        if matches!(self.stage, TradeStage::Active { .. }) {
            self.partner_low_yinpiao = amount.max(0);
            self.reset_cooldown(now_ms);
        }
    }

    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4 (`YinPiaoTrade`, `z_unpacked.exe 0x008634d8..0x00896280`).
    pub fn on_partner_special_currency_changed(&mut self, amount: i32, now_ms: u64) {
        if matches!(self.stage, TradeStage::Active { .. }) {
            self.partner_special_currency = amount.max(0);
            self.reset_cooldown(now_ms);
        }
    }

    pub fn on_self_item_removed(&mut self, item_id: u32) {
        self.self_offers.retain(|offer| offer.item_id != item_id);
    }

    /// Maps `S2C 0x42` trade status IDs to English fallback notices (`U-2`).
    pub fn on_system_message(&mut self, msg_id: u16) -> Option<&TradeNotice> {
        let (kind, text) = match msg_id {
            0x07 => (TradeNoticeKind::Success, "Trade completed."),
            0x0a => (TradeNoticeKind::SelfCancelled, "You cancelled the trade."),
            0x0b => (
                TradeNoticeKind::PartnerCancelled,
                "Your trade partner cancelled the trade.",
            ),
            0x0c | 0x0d => (
                TradeNoticeKind::Overweight,
                "Trade failed: inventory weight limit exceeded.",
            ),
            0x0e | 0x0f => (
                TradeNoticeKind::BagFull,
                "Trade failed: insufficient bag space.",
            ),
            0x1b => (
                TradeNoticeKind::BusyOrInvalid,
                "Cannot trade: target player is busy or unavailable.",
            ),
            0x44e => (
                TradeNoticeKind::InviteDeclined,
                "Trade invitation was declined.",
            ),
            _ => return None,
        };
        if matches!(msg_id, 0x44e | 0x1b) && matches!(self.stage, TradeStage::InviteSent { .. }) {
            self.stage = TradeStage::Idle;
        }
        self.last_notice = Some(TradeNotice {
            msg_id,
            kind,
            text: text.to_owned(),
        });
        self.last_notice.as_ref()
    }

    pub fn reset(&mut self) {
        self.stage = TradeStage::Idle;
        self.self_offers.clear();
        self.last_notice = None;
        self.clear_extra_offers();
        self.self_high_yinpiao_balance = None;
        self.self_low_yinpiao_balance = None;
        self.self_special_currency_balance = None;
    }

    #[must_use]
    pub fn project_view(
        &self,
        inventory: Option<&InventoryState>,
        bag_silver: i32,
        now_ms: u64,
    ) -> TradePanelView {
        let mut self_items = Vec::new();
        let mut partner_items = Vec::new();
        if let Some(inv) = inventory {
            for offer in &self.self_offers {
                if let Some(placed) = inv.item(offer.item_id) {
                    self_items.push(TradeItemEntry {
                        x: offer.trade_x,
                        y: offer.trade_y,
                        item: placed.item.clone(),
                    });
                }
            }
            if let Some(room5) = inv.room_view(ROOM_TRADE_SELF) {
                for placed in room5.cells.into_iter().flatten() {
                    if !self
                        .self_offers
                        .iter()
                        .any(|offer| offer.item_id == placed.item.id)
                    {
                        self_items.push(TradeItemEntry {
                            x: placed.location.x,
                            y: placed.location.y,
                            item: placed.item.clone(),
                        });
                    }
                }
            }
            if let Some(room6) = inv.room_view(ROOM_TRADE_PARTNER) {
                for placed in room6.cells.into_iter().flatten() {
                    partner_items.push(TradeItemEntry {
                        x: placed.location.x,
                        y: placed.location.y,
                        item: placed.item.clone(),
                    });
                }
            }
        }
        self_items.sort_by_key(|entry| (entry.y, entry.x));
        partner_items.sort_by_key(|entry| (entry.y, entry.x));

        let (
            self_silver,
            partner_silver,
            self_locked,
            partner_locked,
            self_confirmed,
            partner_confirmed,
        ) = match self.stage {
            TradeStage::Active {
                self_silver,
                partner_silver,
                self_locked,
                partner_locked,
                self_confirmed,
                partner_confirmed,
                ..
            } => (
                self_silver,
                partner_silver,
                self_locked,
                partner_locked,
                self_confirmed,
                partner_confirmed,
            ),
            _ => (0, 0, false, false, false, false),
        };

        TradePanelView {
            stage: self.stage.clone(),
            self_items,
            partner_items,
            bag_silver,
            self_silver,
            partner_silver,
            self_locked,
            partner_locked,
            self_confirmed,
            partner_confirmed,
            confirm_cooldown_remaining_ms: self.confirm_cooldown_remaining_ms(now_ms),
            last_notice: self.last_notice.clone(),
            self_high_yinpiao: self.self_high_yinpiao,
            self_low_yinpiao: self.self_low_yinpiao,
            self_special_currency: self.self_special_currency,
            partner_high_yinpiao: self.partner_high_yinpiao,
            partner_low_yinpiao: self.partner_low_yinpiao,
            partner_special_currency: self.partner_special_currency,
            self_high_yinpiao_balance: self.self_high_yinpiao_balance,
            self_low_yinpiao_balance: self.self_low_yinpiao_balance,
            self_special_currency_balance: self.self_special_currency_balance,
        }
    }

    fn clear_extra_offers(&mut self) {
        self.self_high_yinpiao = 0;
        self.self_low_yinpiao = 0;
        self.self_special_currency = 0;
        self.partner_high_yinpiao = 0;
        self.partner_low_yinpiao = 0;
        self.partner_special_currency = 0;
    }

    fn reset_cooldown(&mut self, now_ms: u64) {
        if let TradeStage::Active {
            cooldown_until_ms, ..
        } = &mut self.stage
        {
            *cooldown_until_ms = now_ms.saturating_add(TRADE_CONFIRM_COOLDOWN_MS);
        }
    }
}
