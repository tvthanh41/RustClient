use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use crate::ItemKey;

pub const ROOM_HAND: u8 = 0; // 1x1 cursor/hand
pub const ROOM_EQUIP: u8 = 1; // 1x36 equipment
pub const ROOM_BAG: u8 = 2; // 5x12 main F4 bag (60 cells)
pub const ROOM_STORAGE: u8 = 3; // 5x70 storage repository
pub const ROOM_PEARL_BAG: u8 = 24; // 10x30 pearl bag
pub const ROOM_SWAP_SCRATCH: u8 = 33; // 1x1 temporary swap cell (0x21)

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
    pub details: Option<RawItemDetails>,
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
            details,
        })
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
