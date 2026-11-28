mod attributes;
mod catalog;
mod equipment;
mod inventory;

pub use attributes::{
    calc_weapon_enhanced_damage, resolve_item_attributes, DurabilityCondition, EquippedDamage,
    ItemAffixState, ItemAttributeContext, ItemAttributeTableError, ItemAttributeTables,
    ItemDurability, ResolvedItemAffix, ResolvedItemAttributes, WeaponEnhancementRow,
};
pub use catalog::{ItemCatalog, ItemCatalogError, ItemKey, ItemTemplate};
pub use equipment::{
    default_slot, slot_accepts_item, EquipRequestDecision, EquipRequirements, EquipmentSlot,
    EquipmentView, EQUIP_DETAIL_TABLE, EQUIP_SLOT_COUNT,
};
pub use inventory::{
    default_profile_rooms, ConfirmedInventoryChange, InventoryError, InventoryLocation,
    InventoryState, ItemInstance, PlacedItem, PlacementTarget, RawItemDetails, RoomSpec, RoomView,
    ROOM_BAG, ROOM_EQUIP, ROOM_HAND, ROOM_PEARL_BAG, ROOM_STORAGE, ROOM_SWAP_SCRATCH,
};
