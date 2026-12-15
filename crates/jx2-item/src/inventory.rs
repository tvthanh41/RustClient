use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use crate::ItemKey;

pub const ROOM_HAND: u8 = 0; // 1x1 cursor/hand
pub const ROOM_EQUIP: u8 = 1; // 1x36 equipment
pub const ROOM_BAG: u8 = 2; // 5x12 main F4 bag (60 cells)
pub const ROOM_STORAGE: u8 = 3; // 5x70 storage repository
pub const ROOM_IMMEDIACY: u8 = 4; // 10x10 immediacy hotbar slots
pub const ROOM_TRADE_SELF: u8 = 5; // 3x5 local trade table
pub const ROOM_TRADE_PARTNER: u8 = 6; // 3x5 partner trade table
pub const ROOM_STALL_SELL: u8 = 7; // 5x7 seller stall grid
pub const ROOM_ENHANCE: u8 = 8; // 5x2 item enhancement box
pub const ROOM_STALL_BUY: u8 = 9; // 5x7 buyer stall grid
pub const ROOM_PARADE_EQUIP: u8 = 11; // 1x36 inspected player equipment
pub const ROOM_COMPOUND: u8 = 12; // 8x1 item compound box
pub const ROOM_ENHANCE_EX: u8 = 13; // 5x2 extended enhancement box
pub const ROOM_GUILD_BOX: u8 = 19; // 5x12 guild storage box
pub const ROOM_PEARL_BAG: u8 = 24; // 10x30 pearl bag
pub const ROOM_SWAP_SCRATCH: u8 = 33; // 1x1 temporary swap cell (0x21)

/// Maximum copper-denominated silver supported by `KItemList::SetMoney` (`0x77359400`, `z_unpacked.exe 0x00500da0`).
pub const MAX_SILVER_COPPER: i32 = 2_000_000_000;

/// Copper-denominated breakdown matching legacy Gold / Silver / Copper display (`z_unpacked.exe 0x00702230`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SilverDenomination {
    pub gold: i32,
    pub silver: i32,
    pub copper: i32,
}

/// Splits a copper amount into Gold (`10_000`), Silver (`100`), and Copper (`1`), clamped to `0..=MAX_SILVER_COPPER`.
#[must_use]
pub fn split_copper(amount: i32) -> SilverDenomination {
    let clamped = amount.clamp(0, MAX_SILVER_COPPER);
    SilverDenomination {
        gold: clamped / 10_000,
        silver: (clamped % 10_000) / 100,
        copper: clamped % 100,
    }
}

/// Composes Gold, Silver, and Copper fields into copper, returning `None` if negative or `> MAX_SILVER_COPPER`.
#[must_use]
pub fn compose_copper(gold: i32, silver: i32, copper: i32) -> Option<i32> {
    if gold < 0 || silver < 0 || copper < 0 {
        return None;
    }
    let total = i64::from(gold)
        .checked_mul(10_000)?
        .checked_add(i64::from(silver).checked_mul(100)?)?
        .checked_add(i64::from(copper))?;
    if total <= i64::from(MAX_SILVER_COPPER) {
        Some(total as i32)
    } else {
        None
    }
}

/// Authoritative copper-denominated silver ledger for Bag (Room `2`) and Storage (Room `3`).
///
/// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`S2C 0x23 +0x3f/+0x43`, `0x32/0x02`, `0x32/0x21`, `0x4a`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SilverLedger {
    bag_silver: i32,
    storage_silver: i32,
}

impl SilverLedger {
    #[must_use]
    pub fn new(bag_silver: i32, storage_silver: i32) -> Self {
        Self {
            bag_silver: bag_silver.clamp(0, MAX_SILVER_COPPER),
            storage_silver: storage_silver.clamp(0, MAX_SILVER_COPPER),
        }
    }

    #[must_use]
    pub fn bag_silver(&self) -> i32 {
        self.bag_silver
    }

    #[must_use]
    pub fn storage_silver(&self) -> i32 {
        self.storage_silver
    }

    #[must_use]
    pub fn bag_denomination(&self) -> SilverDenomination {
        split_copper(self.bag_silver)
    }

    #[must_use]
    pub fn storage_denomination(&self) -> SilverDenomination {
        split_copper(self.storage_silver)
    }

    /// Sets initial bag and storage balances from `S2C 0x23` (`+0x3f` / `+0x43`).
    pub fn set_initial(&mut self, bag_silver: i32, storage_silver: i32) {
        self.bag_silver = bag_silver.clamp(0, MAX_SILVER_COPPER);
        self.storage_silver = storage_silver.clamp(0, MAX_SILVER_COPPER);
    }

    /// Applies a live bag silver replacement (`S2C 0x32` sub `0x02`) and returns `new - old`.
    pub fn set_bag_silver(&mut self, new_bag_silver: i32) -> i32 {
        let clamped = new_bag_silver.clamp(0, MAX_SILVER_COPPER);
        let delta = clamped - self.bag_silver;
        self.bag_silver = clamped;
        delta
    }

    /// Applies a live storage silver replacement (`S2C 0x32` sub `0x21`) and returns `new - old`.
    pub fn set_storage_silver(&mut self, new_storage_silver: i32) -> i32 {
        let clamped = new_storage_silver.clamp(0, MAX_SILVER_COPPER);
        let delta = clamped - self.storage_silver;
        self.storage_silver = clamped;
        delta
    }

    /// Applies a server-confirmed room silver exchange (`S2C 0x4a`) between Room `2` and Room `3`.
    pub fn apply_exchange(&mut self, src_room: u8, dst_room: u8, amount: i32) -> bool {
        if amount <= 0 {
            return false;
        }
        match (src_room, dst_room) {
            (ROOM_BAG, ROOM_STORAGE) => {
                let Some(next_storage) = self.storage_silver.checked_add(amount) else {
                    return false;
                };
                if self.bag_silver < amount || next_storage > MAX_SILVER_COPPER {
                    return false;
                }
                self.bag_silver -= amount;
                self.storage_silver = next_storage;
                true
            }
            (ROOM_STORAGE, ROOM_BAG) => {
                let Some(next_bag) = self.bag_silver.checked_add(amount) else {
                    return false;
                };
                if self.storage_silver < amount || next_bag > MAX_SILVER_COPPER {
                    return false;
                }
                self.storage_silver -= amount;
                self.bag_silver = next_bag;
                true
            }
            _ => false,
        }
    }

    pub fn reset(&mut self) {
        self.bag_silver = 0;
        self.storage_silver = 0;
    }
}

pub fn default_profile_rooms() -> Vec<RoomSpec> {
    vec![
        RoomSpec {
            room: ROOM_HAND,
            width: 1,
            height: 1,
        },
        RoomSpec {
            room: ROOM_EQUIP,
            width: 1,
            height: 36,
        },
        RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 12,
        },
        RoomSpec {
            room: ROOM_STORAGE,
            width: 5,
            height: 70,
        },
        RoomSpec {
            room: ROOM_IMMEDIACY,
            width: 10,
            height: 10,
        },
        RoomSpec {
            room: ROOM_TRADE_SELF,
            width: 3,
            height: 5,
        },
        RoomSpec {
            room: ROOM_TRADE_PARTNER,
            width: 3,
            height: 5,
        },
        RoomSpec {
            room: ROOM_STALL_SELL,
            width: 5,
            height: 7,
        },
        RoomSpec {
            room: ROOM_ENHANCE,
            width: 5,
            height: 2,
        },
        RoomSpec {
            room: ROOM_STALL_BUY,
            width: 5,
            height: 7,
        },
        RoomSpec {
            room: ROOM_PARADE_EQUIP,
            width: 1,
            height: 36,
        },
        RoomSpec {
            room: ROOM_COMPOUND,
            width: 8,
            height: 1,
        },
        RoomSpec {
            room: ROOM_ENHANCE_EX,
            width: 5,
            height: 2,
        },
        RoomSpec {
            room: ROOM_GUILD_BOX,
            width: 5,
            height: 12,
        },
        RoomSpec {
            room: ROOM_PEARL_BAG,
            width: 10,
            height: 30,
        },
        RoomSpec {
            room: ROOM_SWAP_SCRATCH,
            width: 1,
            height: 1,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct InventoryLocation {
    pub room: u8,
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomSpec {
    pub room: u8,
    pub width: u8,
    pub height: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementTarget {
    Exact(InventoryLocation),
    FirstFree { room: u8 },
}

/// Retains category-specific synchronization bytes for downstream resolution (W1–W2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawItemDetails {
    pub fields: [u8; 0x51],
    pub custom_tail: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInstance {
    pub id: u32,
    pub key: ItemKey,
    quantity: Option<NonZeroU16>,
    pub stall_price: u32,
    pub details: Option<RawItemDetails>,
    pub attached_sub_items: Vec<ItemInstance>,
}

impl ItemInstance {
    pub fn new(
        id: u32,
        key: ItemKey,
        quantity: Option<NonZeroU16>,
        stack_cap: Option<NonZeroU16>,
        details: Option<RawItemDetails>,
    ) -> Result<Self, InventoryError> {
        if let (Some(qty), Some(cap)) = (quantity, stack_cap) {
            if qty > cap {
                return Err(InventoryError::QuantityExceedsCap {
                    quantity: qty.get(),
                    cap: cap.get(),
                });
            }
        }
        Ok(Self {
            id,
            key,
            quantity,
            stall_price: 0,
            details,
            attached_sub_items: Vec::new(),
        })
    }

    #[must_use]
    pub fn with_attached_sub_items(mut self, sub_items: Vec<ItemInstance>) -> Self {
        self.attached_sub_items = sub_items;
        self
    }

    #[must_use]
    pub fn attached_sub_items(&self) -> &[ItemInstance] {
        &self.attached_sub_items
    }

    #[must_use]
    pub fn with_stall_price(mut self, price: u32) -> Self {
        self.stall_price = price;
        self
    }

    #[must_use]
    pub fn stall_price(&self) -> u32 {
        self.stall_price
    }

    pub fn set_stall_price(&mut self, price: u32) {
        self.stall_price = price;
    }

    pub fn quantity(&self) -> Option<NonZeroU16> {
        self.quantity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedItem {
    pub item: ItemInstance,
    pub location: InventoryLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmedInventoryChange {
    Upsert {
        item: ItemInstance,
        target: PlacementTarget,
    },
    Remove {
        item_id: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomView<'a> {
    pub width: u8,
    pub height: u8,
    pub cells: Vec<Option<&'a PlacedItem>>,
}

impl RoomView<'_> {
    pub fn free_cells(&self) -> usize {
        self.cells.iter().filter(|cell| cell.is_none()).count()
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum InventoryError {
    #[error("quantity {quantity} exceeds stack cap {cap}")]
    QuantityExceedsCap { quantity: u16, cap: u16 },
    #[error("duplicate room {0}")]
    DuplicateRoom(u8),
    #[error("empty room {0}")]
    EmptyRoom(u8),
    #[error("duplicate item {0} in batch")]
    DuplicateItem(u32),
    #[error("unknown room {0}")]
    UnknownRoom(u8),
    #[error("location {0:?} out of bounds")]
    OutOfBounds(InventoryLocation),
    #[error("location {0:?} is occupied")]
    Occupied(InventoryLocation),
    #[error("existing item {0} requires exact placement")]
    ExistingItemNeedsExactPlacement(u32),
    #[error("room {0} is full")]
    RoomFull(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryState {
    rooms: BTreeMap<u8, RoomSpec>,
    items: BTreeMap<u32, PlacedItem>,
}

impl InventoryState {
    pub fn new(rooms: &[RoomSpec]) -> Result<Self, InventoryError> {
        let mut room_map = BTreeMap::new();
        for &spec in rooms {
            if spec.width == 0 || spec.height == 0 {
                return Err(InventoryError::EmptyRoom(spec.room));
            }
            if room_map.insert(spec.room, spec).is_some() {
                return Err(InventoryError::DuplicateRoom(spec.room));
            }
        }
        Ok(Self {
            rooms: room_map,
            items: BTreeMap::new(),
        })
    }

    pub fn item(&self, id: u32) -> Option<&PlacedItem> {
        self.items.get(&id)
    }

    /// Removes all items currently located in `room` and returns how many were removed.
    pub fn clear_room(&mut self, room: u8) -> usize {
        let before = self.items.len();
        self.items.retain(|_, placed| placed.location.room != room);
        before - self.items.len()
    }

    pub fn room_view(&self, room: u8) -> Option<RoomView<'_>> {
        let spec = self.rooms.get(&room)?;
        let width = usize::from(spec.width);
        let height = usize::from(spec.height);
        let mut cells = vec![None; width * height];
        for placed in self.items.values() {
            if placed.location.room == room {
                let idx = usize::from(placed.location.y) * width + usize::from(placed.location.x);
                cells[idx] = Some(placed);
            }
        }
        Some(RoomView {
            width: spec.width,
            height: spec.height,
            cells,
        })
    }

    /// Plans row-major moves in `room` (bounded by `max_height`) sorted by `(genre, detail, particular, item_id)` (`z_unpacked.exe 0x005047e0`, `0x005058e0`).
    #[must_use]
    pub fn plan_room_sort(&self, room: u8, max_height: u8) -> Vec<(u32, InventoryLocation)> {
        let Some(spec) = self.rooms.get(&room) else {
            return Vec::new();
        };
        let height = spec.height.min(max_height);
        if spec.width == 0 || height == 0 {
            return Vec::new();
        }
        let mut entries: Vec<&PlacedItem> = self
            .items
            .values()
            .filter(|placed| placed.location.room == room && placed.location.y < height)
            .collect();
        entries.sort_by_key(|placed| {
            (
                placed.item.key.genre,
                placed.item.key.detail,
                placed.item.key.particular,
                placed.item.id,
            )
        });
        let width = spec.width;
        let mut x = 0u8;
        let mut y = 0u8;
        let mut plan = Vec::new();
        for placed in entries {
            if y >= height {
                break;
            }
            let target = InventoryLocation { room, x, y };
            if placed.location != target {
                plan.push((placed.item.id, target));
            }
            x += 1;
            if x >= width {
                y += 1;
                x -= width;
            }
        }
        plan
    }

    /// Plans row-major `ROOM_BAG` moves sorted by `(genre, detail, particular, item_id)` (`z_unpacked.exe 0x005047e0`, `0x005058e0`).
    #[must_use]
    pub fn plan_bag_sort(&self) -> Vec<(u32, InventoryLocation)> {
        self.plan_room_sort(ROOM_BAG, u8::MAX)
    }

    /// Applies a verified placement batch atomically, using legacy row-major free-cell order (0x00517580).
    pub fn apply_confirmed_change(
        &mut self,
        changes: &[ConfirmedInventoryChange],
    ) -> Result<(), InventoryError> {
        if changes.is_empty() {
            return Ok(());
        }

        let mut batch_ids = BTreeSet::new();
        for change in changes {
            let id = match change {
                ConfirmedInventoryChange::Upsert { item, .. } => item.id,
                ConfirmedInventoryChange::Remove { item_id } => *item_id,
            };
            if !batch_ids.insert(id) {
                return Err(InventoryError::DuplicateItem(id));
            }
        }

        let mut occupied: BTreeSet<InventoryLocation> = self
            .items
            .values()
            .filter(|placed| !batch_ids.contains(&placed.item.id))
            .map(|placed| placed.location)
            .collect();

        let mut staged_upserts = Vec::new();

        for change in changes {
            if let ConfirmedInventoryChange::Upsert {
                item,
                target: PlacementTarget::Exact(loc),
            } = change
            {
                let spec = self
                    .rooms
                    .get(&loc.room)
                    .ok_or(InventoryError::UnknownRoom(loc.room))?;
                if loc.x >= spec.width || loc.y >= spec.height {
                    return Err(InventoryError::OutOfBounds(*loc));
                }
                if !occupied.insert(*loc) {
                    return Err(InventoryError::Occupied(*loc));
                }
                staged_upserts.push(PlacedItem {
                    item: item.clone(),
                    location: *loc,
                });
            }
        }

        for change in changes {
            if let ConfirmedInventoryChange::Upsert {
                item,
                target: PlacementTarget::FirstFree { room },
            } = change
            {
                if self.items.contains_key(&item.id) {
                    return Err(InventoryError::ExistingItemNeedsExactPlacement(item.id));
                }
                let spec = self
                    .rooms
                    .get(room)
                    .ok_or(InventoryError::UnknownRoom(*room))?;
                let loc = find_first_free_cell(spec, &mut occupied)
                    .ok_or(InventoryError::RoomFull(*room))?;
                staged_upserts.push(PlacedItem {
                    item: item.clone(),
                    location: loc,
                });
            }
        }

        for change in changes {
            if let ConfirmedInventoryChange::Remove { item_id } = change {
                self.items.remove(item_id);
            }
        }
        for placed in staged_upserts {
            self.items.insert(placed.item.id, placed);
        }

        Ok(())
    }
}

fn find_first_free_cell(
    spec: &RoomSpec,
    occupied: &mut BTreeSet<InventoryLocation>,
) -> Option<InventoryLocation> {
    for y in 0..spec.height {
        for x in 0..spec.width {
            let loc = InventoryLocation {
                room: spec.room,
                x,
                y,
            };
            if occupied.insert(loc) {
                return Some(loc);
            }
        }
    }
    None
}
