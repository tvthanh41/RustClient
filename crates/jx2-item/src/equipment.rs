use crate::{InventoryLocation, InventoryState, ItemKey, PlacedItem, RoomView, ROOM_EQUIP};

pub const EQUIP_SLOT_COUNT: usize = 36;

/// Verified 36-entry `g_EquipDetailType` table (legacy 0x008f8a48..0x008f8a90).
pub const EQUIP_DETAIL_TABLE: [i16; EQUIP_SLOT_COUNT] = [
    103, 100, -1, 101, 102, 102, 108, 109, 110, 112, 105, 107, -1, -1, -1, -1, -1, 152, 153, 154,
    155, 119, 120, 121, 116, 113, 114, 115, 117, 122, 122, 122, 122, 122, 122, 122,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipmentSlot(u8);

impl EquipmentSlot {
    pub const fn new(index: u8) -> Self {
        Self(index)
    }

    pub const fn index(self) -> u8 {
        self.0
    }

    /// Converts a slot to its confirmed worn-item coordinate (0x00503af0).
    pub const fn location(self) -> InventoryLocation {
        InventoryLocation {
            room: ROOM_EQUIP,
            x: 0,
            y: self.0,
        }
    }
}

/// Returns the default slot for a verified category pair (0x004fe2c0).
pub fn default_slot(key: ItemKey) -> Option<EquipmentSlot> {
    match key.genre {
        0 => {
            if key.detail < 15 {
                return Some(EquipmentSlot::new(2));
            }
            let detail = i16::from(key.detail);
            EQUIP_DETAIL_TABLE
                .iter()
                .position(|&entry| entry == detail)
                .map(|idx| EquipmentSlot::new(idx as u8))
        }
        2 if matches!(key.detail, 11 | 15 | 16 | 20) => Some(EquipmentSlot::new(12)),
        _ => None,
    }
}

/// Returns true when `slot` accepts `key` (supports dual ring slots 4/5 and pearl slots 29..=35).
pub fn slot_accepts_item(slot: EquipmentSlot, key: ItemKey) -> bool {
    let idx = usize::from(slot.0);
    if idx >= EQUIP_SLOT_COUNT {
        return false;
    }
    match key.genre {
        0 => (idx == 2 && key.detail < 15) || EQUIP_DETAIL_TABLE[idx] == i16::from(key.detail),
        2 => idx == 12 && matches!(key.detail, 11 | 15 | 16 | 20),
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRequirements {
    Met,
    Unmet,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRequestDecision {
    Allowed,
    MissingItem,
    UnavailableSlot,
    UnknownSlotMapping,
    WrongSlot,
    RequirementsUnmet,
    RequirementsUnknown,
    Occupied,
}

#[derive(Debug, Clone)]
pub struct EquipmentView<'state, 'profile> {
    inventory: &'state InventoryState,
    room: Option<RoomView<'state>>,
    verified_slots: &'profile [EquipmentSlot],
}

impl<'state, 'profile> EquipmentView<'state, 'profile> {
    pub fn new(
        inventory: &'state InventoryState,
        verified_slots: &'profile [EquipmentSlot],
    ) -> Self {
        Self {
            inventory,
            room: inventory.room_view(ROOM_EQUIP),
            verified_slots,
        }
    }

    fn is_slot_available(&self, slot: EquipmentSlot) -> bool {
        let Some(room) = &self.room else {
            return false;
        };
        room.width == 1
            && usize::from(slot.0) < usize::from(room.height)
            && self.verified_slots.contains(&slot)
    }

    pub fn equipped(&self, slot: EquipmentSlot) -> Option<&'state PlacedItem> {
        if !self.is_slot_available(slot) {
            return None;
        }
        self.room
            .as_ref()?
            .cells
            .get(usize::from(slot.0))
            .copied()
            .flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = (EquipmentSlot, &'state PlacedItem)> + '_ {
        let cells = self
            .room
            .as_ref()
            .filter(|room| room.width == 1)
            .map(|room| room.cells.as_slice())
            .unwrap_or(&[]);

        cells.iter().enumerate().filter_map(|(idx, cell)| {
            let placed = (*cell)?;
            let slot_idx = u8::try_from(idx).ok()?;
            let slot = EquipmentSlot::new(slot_idx);
            self.verified_slots
                .contains(&slot)
                .then_some((slot, placed))
        })
    }

    /// Checks an equip intent against verified slot rules and requirements (0x004fe960).
    pub fn check_equip_request(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
        requirements: EquipRequirements,
    ) -> EquipRequestDecision {
        let Some(placed) = self.inventory.item(item_id) else {
            return EquipRequestDecision::MissingItem;
        };

        if !self.is_slot_available(slot) {
            return EquipRequestDecision::UnavailableSlot;
        }

        if default_slot(placed.item.key).is_none() {
            return EquipRequestDecision::UnknownSlotMapping;
        }
        if !slot_accepts_item(slot, placed.item.key) {
            return EquipRequestDecision::WrongSlot;
        }

        match requirements {
            EquipRequirements::Met => {}
            EquipRequirements::Unmet => return EquipRequestDecision::RequirementsUnmet,
            EquipRequirements::Unknown => return EquipRequestDecision::RequirementsUnknown,
        }

        if self.equipped(slot).is_some() {
            EquipRequestDecision::Occupied
        } else {
            EquipRequestDecision::Allowed
        }
    }
}
