use jx2_item::{
    InventoryLocation, InventoryState, ItemInstance, SilverLedger, MAX_SILVER_COPPER, ROOM_BAG,
    ROOM_HAND, ROOM_STORAGE,
};
use jx2_protocol::{
    C2sBoxOperation, C2sExchangeMoney, C2sSeparateItem, ItemGridCoord, ProtocolError,
};

/// Width of each `ROOM_STORAGE` (`3`) page grid (`5 x 7` cells per page).
pub const STORAGE_GRID_WIDTH: u8 = 5;

/// Height of each `ROOM_STORAGE` (`3`) page grid (`10` pages x `7` rows = `70` rows total).
pub const STORAGE_GRID_HEIGHT: u8 = 7;

/// Minimum unlocked storage pages (`5 x 14` = `70` cells; `docs/evidence/storage-merchant-screen-contract.md` §2.1).
pub const STORAGE_MIN_PAGES: u8 = 2;

/// Maximum unlocked storage pages (`5 x 70` = `350` cells).
pub const STORAGE_MAX_PAGES: u8 = 10;

/// Default unlocked storage pages pending `U-1` (`m_nRepositoryCount` live wire sync).
pub const STORAGE_DEFAULT_PAGES: u8 = 2;

/// `box_state` bit 0: active lock / force-unlock check gate (`SO2GameSvrD 0x0076d53a`).
pub const BOX_STATE_ACTIVE_LOCK_GATE: u32 = 0x0001;
/// `box_state` bit 1: lock feature enabled (`SO2GameSvrD 0x0076c03a`).
pub const BOX_STATE_LOCK_FEATURE_ENABLED: u32 = 0x0002;
/// `box_state` bit 2: box lock system active (`z_unpacked.exe 0x00503190`).
pub const BOX_STATE_LOCK_SYSTEM_ACTIVE: u32 = 0x0004;
/// `box_state` bit 3: storage password is set (`SO2GameSvrD 0x0076da16`).
pub const BOX_STATE_HAS_PASSWORD: u32 = 0x0008;
/// `box_state` bit 4: secondary lock state flag (`U-2`).
pub const BOX_STATE_FLAG_0X10: u32 = 0x0010;
/// `box_state` bit 7: secondary lock state flag (`U-2`).
pub const BOX_STATE_FLAG_0X80: u32 = 0x0080;
/// `box_state` bit 9: lock slot 1 (`z_unpacked.exe 0x005031b0`).
pub const BOX_STATE_LOCK_SLOT_1: u32 = 0x0200;
/// `box_state` bit 10: lock slot 2 (`z_unpacked.exe 0x005031b0`).
pub const BOX_STATE_LOCK_SLOT_2: u32 = 0x0400;
/// `box_state` bit 11: force-unlock preparation pending (`SO2GameSvrD 0x0076c990`).
pub const BOX_STATE_FORCE_UNLOCK_PENDING: u32 = 0x0800;

/// Typed `box_state: u32` lock bitflags (`SO2GameSvrD 0x0076d3dc..0x0076d538`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreBoxFlags {
    raw: u32,
}

impl StoreBoxFlags {
    pub const BOX_LOCKED: u32 = 0x0001;
    pub const EQUIP_LOCKED: u32 = 0x0002;
    pub const PASSWORD_SET: u32 = 0x0004;
    pub const PASSWORD_PENDING: u32 = 0x0008;
    pub const GOLD_LOCKED: u32 = 0x0010;
    pub const LOCK_L2: u32 = 0x0200;
    pub const LOCK_L3: u32 = 0x0400;

    #[must_use]
    pub const fn from_box_state(raw: u32) -> Self {
        Self { raw }
    }

    #[must_use]
    pub const fn bits(self) -> u32 {
        self.raw
    }

    #[must_use]
    pub const fn is_box_locked(self) -> bool {
        (self.raw & Self::BOX_LOCKED) != 0
    }

    #[must_use]
    pub const fn is_equip_locked(self) -> bool {
        (self.raw & Self::EQUIP_LOCKED) != 0
    }

    #[must_use]
    pub const fn is_password_set(self) -> bool {
        (self.raw & Self::PASSWORD_SET) != 0
    }

    #[must_use]
    pub const fn is_password_pending(self) -> bool {
        (self.raw & Self::PASSWORD_PENDING) != 0
    }

    #[must_use]
    pub const fn is_gold_locked(self) -> bool {
        (self.raw & Self::GOLD_LOCKED) != 0
    }

    #[must_use]
    pub const fn is_lock_l2(self) -> bool {
        (self.raw & Self::LOCK_L2) != 0
    }

    #[must_use]
    pub const fn is_lock_l3(self) -> bool {
        (self.raw & Self::LOCK_L3) != 0
    }

    #[must_use]
    pub const fn has_password(self) -> bool {
        self.is_password_set() || self.is_password_pending()
    }

    #[must_use]
    pub const fn is_locked(self) -> bool {
        self.is_box_locked() || self.is_gold_locked() || self.is_lock_l2() || self.is_lock_l3()
    }
}

impl From<u32> for StoreBoxFlags {
    fn from(raw: u32) -> Self {
        Self::from_box_state(raw)
    }
}

/// Client-side pre-send rejection reasons for storage actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    #[error("local player is not connected")]
    Disconnected,
    #[error("inventory session is not configured")]
    ItemsNotConfigured,
    #[error("storage box is not open")]
    NotOpen,
    #[error("target storage page is locked")]
    PageLocked,
    #[error("invalid storage or inventory coordinates")]
    InvalidLocation,
    #[error("item move request rejected")]
    InvalidMove,
    #[error("item split request rejected")]
    InvalidSplit,
    #[error("silver exchange requires distinct Bag (2) and Storage (3) rooms")]
    InvalidSilverRooms,
    #[error("silver exchange amount out of bounds")]
    InvalidSilverAmount,
    #[error("storage box or gold lock prevents silver withdrawal")]
    SilverWithdrawLocked,
    #[error("storage password must be 3..=8 bytes")]
    InvalidPassword,
    #[error("invalid storage box operation code")]
    InvalidOpCode,
}

/// Typed `C2S 0x40` (`SeparateItem`) split request (`SO2GameSvrD 0x0076ba4a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageSplitRequest {
    pub item_id: u32,
    pub split_count: u16,
}

/// Typed `C2S 0x3c` (`BoxOperation`) client requests (`docs/evidence/storage-merchant-screen-contract.md` §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageBoxRequest<'a> {
    Query,
    SetPassword {
        password: &'a str,
    },
    ChangePassword {
        old_password: &'a str,
        new_password: &'a str,
    },
    CancelPassword {
        password: &'a str,
    },
    Lock {
        password: &'a str,
        lock_mask: u32,
    },
    Unlock {
        password: &'a str,
        unlock_mask: u32,
    },
    CompleteForceUnlock,
    PrepareForceUnlock {
        enable: bool,
    },
}

impl StorageBoxRequest<'_> {
    pub fn to_packet(self) -> Result<C2sBoxOperation, StorageError> {
        let res = match self {
            Self::Query => Ok(C2sBoxOperation::query()),
            Self::SetPassword { password } => C2sBoxOperation::set_password(password),
            Self::ChangePassword {
                old_password,
                new_password,
            } => C2sBoxOperation::change_password(old_password, new_password),
            Self::CancelPassword { password } => C2sBoxOperation::cancel_password(password),
            Self::Lock {
                password,
                lock_mask,
            } => C2sBoxOperation::lock(password, lock_mask),
            Self::Unlock {
                password,
                unlock_mask,
            } => C2sBoxOperation::unlock(password, unlock_mask),
            Self::CompleteForceUnlock => Ok(C2sBoxOperation::complete_force_unlock()),
            Self::PrepareForceUnlock { enable } => {
                Ok(C2sBoxOperation::prepare_force_unlock(enable))
            }
        };
        res.map_err(|err| match err {
            ProtocolError::InvalidSubOpcode { .. } => StorageError::InvalidOpCode,
            _ => StorageError::InvalidPassword,
        })
    }
}

/// Last server `S2C 0x4b` (`BoxOperationSync`) result code and feedback text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxOperationFeedback {
    pub op_code: u8,
    pub result_code: u32,
    pub succeeded: bool,
    pub text: String,
}

/// One `ROOM_STORAGE` (`3`) item projected with both room coordinates and page-local coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageItemEntry {
    pub x: u8,
    pub y: u8,
    pub page: u8,
    pub page_y: u8,
    pub item: ItemInstance,
}

/// Read-only snapshot consumed by `KUiStoreBox` and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePanelView {
    pub is_open: bool,
    pub box_state: u32,
    pub flags: StoreBoxFlags,
    pub unlocked_pages: u8,
    pub active_page: u8,
    pub bag_silver: i32,
    pub storage_silver: i32,
    pub page_items: Vec<StorageItemEntry>,
    pub last_feedback: Option<BoxOperationFeedback>,
}

impl Default for StoragePanelView {
    fn default() -> Self {
        Self {
            is_open: false,
            box_state: 0,
            flags: StoreBoxFlags::default(),
            unlocked_pages: STORAGE_DEFAULT_PAGES,
            active_page: 0,
            bag_silver: 0,
            storage_silver: 0,
            page_items: Vec::new(),
            last_feedback: None,
        }
    }
}

impl StoragePanelView {
    #[must_use]
    pub const fn unlocked_y_limit(&self) -> u8 {
        self.unlocked_pages * STORAGE_GRID_HEIGHT
    }

    #[must_use]
    pub const fn is_page_unlocked(&self, page: u8) -> bool {
        page < self.unlocked_pages
    }

    #[must_use]
    pub const fn has_password(&self) -> bool {
        StoreBoxFlags::from_box_state(self.box_state).has_password()
    }

    #[must_use]
    pub const fn is_lock_feature_enabled(&self) -> bool {
        (self.box_state & BOX_STATE_LOCK_FEATURE_ENABLED) != 0
    }

    #[must_use]
    pub const fn is_lock_system_active(&self) -> bool {
        (self.box_state & BOX_STATE_LOCK_SYSTEM_ACTIVE) != 0
    }

    #[must_use]
    pub const fn is_force_unlock_pending(&self) -> bool {
        (self.box_state & BOX_STATE_FORCE_UNLOCK_PENDING) != 0
    }

    #[must_use]
    pub const fn is_locked(&self) -> bool {
        StoreBoxFlags::from_box_state(self.box_state).is_locked()
    }
}

/// Domain state for `KUiStoreBox` (`ROOM_STORAGE = 3`, `S2C 0x32/0x0e`, `S2C 0x4b`, `C2S 0x3b`/`0x3c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageSessionState {
    is_open: bool,
    box_state: u32,
    unlocked_pages: u8,
    active_page: u8,
    last_feedback: Option<BoxOperationFeedback>,
}

impl Default for StorageSessionState {
    fn default() -> Self {
        Self {
            is_open: false,
            box_state: 0,
            unlocked_pages: STORAGE_DEFAULT_PAGES,
            active_page: 0,
            last_feedback: None,
        }
    }
}

impl StorageSessionState {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    #[must_use]
    pub const fn box_state(&self) -> u32 {
        self.box_state
    }

    #[must_use]
    pub const fn unlocked_pages(&self) -> u8 {
        self.unlocked_pages
    }

    #[must_use]
    pub const fn active_page(&self) -> u8 {
        self.active_page
    }

    #[must_use]
    pub const fn unlocked_y_limit(&self) -> u8 {
        self.unlocked_pages * STORAGE_GRID_HEIGHT
    }

    #[must_use]
    pub fn last_feedback(&self) -> Option<&BoxOperationFeedback> {
        self.last_feedback.as_ref()
    }

    /// Updates unlocked page count, clamped to `2..=10` pending `U-1`.
    pub fn set_unlocked_pages(&mut self, pages: u8) {
        self.unlocked_pages = pages.clamp(STORAGE_MIN_PAGES, STORAGE_MAX_PAGES);
        if self.active_page >= self.unlocked_pages {
            self.active_page = self.unlocked_pages - 1;
        }
    }

    /// Switches `active_page` when `page < unlocked_pages`.
    pub fn set_active_page(&mut self, page: u8) -> bool {
        if page < self.unlocked_pages {
            self.active_page = page;
            true
        } else {
            false
        }
    }

    /// Handles `S2C 0x32 sub 0x0e` (`OpenStoreBoxSync`).
    pub fn on_open_store_box(&mut self, box_state: u32) {
        self.is_open = true;
        self.box_state = box_state;
    }

    /// Handles `S2C 0x4b` (`BoxOperationSync`).
    pub fn on_box_operation_sync(&mut self, op_code: u8, box_state: u32, result_code: u32) {
        self.box_state = box_state;
        self.last_feedback = Some(BoxOperationFeedback {
            op_code,
            result_code,
            succeeded: result_code == 0,
            text: format_box_operation_feedback(op_code, result_code),
        });
    }

    pub fn close_local(&mut self) {
        self.is_open = false;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn validate_open(&self) -> Result<(), StorageError> {
        if self.is_open {
            Ok(())
        } else {
            Err(StorageError::NotOpen)
        }
    }

    pub fn validate_storage_coord(&self, x: u8, y: u8) -> Result<(), StorageError> {
        self.validate_open()?;
        if x >= STORAGE_GRID_WIDTH || y >= STORAGE_MAX_PAGES * STORAGE_GRID_HEIGHT {
            return Err(StorageError::InvalidLocation);
        }
        if y >= self.unlocked_y_limit() {
            return Err(StorageError::PageLocked);
        }
        Ok(())
    }

    /// Plans row-major `ROOM_STORAGE` sort moves bounded by `unlocked_pages * 7` (`0x005047e0`).
    pub fn plan_storage_sort(
        &self,
        inventory: &InventoryState,
    ) -> Result<Vec<(u32, InventoryLocation)>, StorageError> {
        self.validate_open()?;
        if StoreBoxFlags::from_box_state(self.box_state).is_locked() {
            return Err(StorageError::InvalidMove);
        }
        Ok(inventory.plan_room_sort(ROOM_STORAGE, self.unlocked_y_limit()))
    }

    /// Validates a `C2S 0x40` stack split in `ROOM_BAG` or unlocked `ROOM_STORAGE` (`0x0076ba4a`).
    pub fn validate_split(
        &self,
        inventory: &InventoryState,
        req: StorageSplitRequest,
    ) -> Result<C2sSeparateItem, StorageError> {
        self.validate_open()?;
        if StoreBoxFlags::from_box_state(self.box_state).is_locked() {
            return Err(StorageError::InvalidSplit);
        }
        let hand_occupied = inventory
            .room_view(ROOM_HAND)
            .is_some_and(|v| v.cells.iter().any(Option::is_some));
        if hand_occupied {
            return Err(StorageError::InvalidSplit);
        }
        let placed = inventory
            .item(req.item_id)
            .ok_or(StorageError::InvalidLocation)?;
        match placed.location.room {
            ROOM_STORAGE => {
                self.validate_storage_coord(placed.location.x, placed.location.y)?;
            }
            ROOM_BAG => {}
            _ => return Err(StorageError::InvalidSplit),
        }
        if placed.item.key.genre == 0 {
            return Err(StorageError::InvalidSplit);
        }
        let Some(qty) = placed.item.quantity() else {
            return Err(StorageError::InvalidSplit);
        };
        if req.split_count == 0 || req.split_count >= qty.get() {
            return Err(StorageError::InvalidSplit);
        }
        Ok(C2sSeparateItem::new(
            ItemGridCoord {
                room: placed.location.room,
                x: placed.location.x,
                y: placed.location.y,
            },
            req.split_count,
        ))
    }

    pub fn validate_exchange_silver(
        &self,
        ledger: &SilverLedger,
        src_room: u8,
        dst_room: u8,
        amount: i32,
    ) -> Result<C2sExchangeMoney, StorageError> {
        self.validate_open()?;
        let flags = StoreBoxFlags::from_box_state(self.box_state);
        if (src_room, dst_room) == (ROOM_STORAGE, ROOM_BAG)
            && (flags.is_box_locked() || flags.is_gold_locked())
        {
            return Err(StorageError::SilverWithdrawLocked);
        }
        if amount <= 0 {
            return Err(StorageError::InvalidSilverAmount);
        }
        let valid = match (src_room, dst_room) {
            (ROOM_BAG, ROOM_STORAGE) => ledger
                .storage_silver()
                .checked_add(amount)
                .is_some_and(|next| ledger.bag_silver() >= amount && next <= MAX_SILVER_COPPER),
            (ROOM_STORAGE, ROOM_BAG) => ledger
                .bag_silver()
                .checked_add(amount)
                .is_some_and(|next| ledger.storage_silver() >= amount && next <= MAX_SILVER_COPPER),
            _ => return Err(StorageError::InvalidSilverRooms),
        };
        if !valid {
            return Err(StorageError::InvalidSilverAmount);
        }
        Ok(C2sExchangeMoney::new(src_room, dst_room, amount))
    }

    #[must_use]
    pub fn project_view(
        &self,
        inventory: Option<&InventoryState>,
        silver: &SilverLedger,
    ) -> StoragePanelView {
        let mut page_items = Vec::new();
        if let Some(inv) = inventory {
            if let Some(view) = inv.room_view(ROOM_STORAGE) {
                let page_y_start = self.active_page * STORAGE_GRID_HEIGHT;
                let page_y_end = page_y_start + STORAGE_GRID_HEIGHT;
                for placed in view.cells.into_iter().flatten() {
                    let y = placed.location.y;
                    if y >= page_y_start && y < page_y_end {
                        page_items.push(StorageItemEntry {
                            x: placed.location.x,
                            y,
                            page: self.active_page,
                            page_y: y - page_y_start,
                            item: placed.item.clone(),
                        });
                    }
                }
            }
        }
        page_items.sort_by_key(|entry| (entry.y, entry.x));
        StoragePanelView {
            is_open: self.is_open,
            box_state: self.box_state,
            flags: StoreBoxFlags::from_box_state(self.box_state),
            unlocked_pages: self.unlocked_pages,
            active_page: self.active_page,
            bag_silver: silver.bag_silver(),
            storage_silver: silver.storage_silver(),
            page_items,
            last_feedback: self.last_feedback.clone(),
        }
    }
}

fn format_box_operation_feedback(op_code: u8, result_code: u32) -> String {
    match (op_code, result_code) {
        (0, 0) => "Storage lock state synced.".to_owned(),
        (1, 0) => "Storage password set.".to_owned(),
        (1, 3) => "A storage password is already set.".to_owned(),
        (1, 6) => "Insufficient silver to set storage password.".to_owned(),
        (2, 0) => "Storage password changed.".to_owned(),
        (2, 2) => "Incorrect current storage password.".to_owned(),
        (2, 4) => "No storage password is set.".to_owned(),
        (2, 6) => "Insufficient silver to change storage password.".to_owned(),
        (3, 0) => "Storage password cleared.".to_owned(),
        (3, 2) => "Incorrect storage password.".to_owned(),
        (3, 4) => "No storage password is set.".to_owned(),
        (3, 6) => "Insufficient silver to clear storage password.".to_owned(),
        (4, 0) => "Storage locked.".to_owned(),
        (4, 2) => "Incorrect storage password.".to_owned(),
        (4, 3) => "No storage password is set.".to_owned(),
        (4, 5) => "No lock option selected.".to_owned(),
        (4, 6) => "Insufficient silver to lock storage.".to_owned(),
        (5, 0) => "Storage unlocked.".to_owned(),
        (5, 2) => "Incorrect storage password.".to_owned(),
        (5, 4) => "No storage password is set.".to_owned(),
        (6, 0) => "Storage force-unlock completed.".to_owned(),
        (6, 4) => "No storage password is set.".to_owned(),
        (6, 6) => "Insufficient silver to complete force-unlock.".to_owned(),
        (8, 0) => "Storage force-unlock state updated.".to_owned(),
        (1..=6, 1) => "Storage lock feature is currently disabled.".to_owned(),
        (_, 0) => "Storage operation succeeded.".to_owned(),
        _ => format!("Storage operation {op_code} failed (code {result_code})."),
    }
}
