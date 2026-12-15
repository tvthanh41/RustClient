mod attributes;
mod book;
mod catalog;
mod equip_shop;
mod equipment;
mod inventory;
mod permissions;
mod shop_catalog;

pub use attributes::{
    calc_weapon_enhanced_damage, format_attribute_template, resolve_item_attributes,
    DurabilityCondition, EquippedDamage, FormattedItemAffix, GuItemAttributes, ItemAffixState,
    ItemAttributeContext, ItemAttributeTableError, ItemAttributeTables, ItemDurability,
    PetItemAttributes, ResolvedItemAffix, ResolvedItemAttributes, WeaponEnhancementRow,
};
pub use book::{
    format_addenda_description, resolve_book_appendices, AddendaEntry, BookAppendixCatalog,
    BookAppendixCatalogError, BookItemDetails, ResolvedBookAppendix, ADDENDA_ATTRIBUTE_TAB_PATH,
    BOOK_LEVEL_UP_TAB_PATH,
};
pub use catalog::{ItemCatalog, ItemCatalogError, ItemKey, ItemTemplate};
pub use equip_shop::{
    EquipShopCatalog, EquipShopCatalogError, EquipShopDef, EquipShopExchange, EquipShopGood,
    EquipShopItemSpec, EquipShopVMoneyCost, EQUIP_SHOP_EXCHANGE_TAB_PATH,
    EQUIP_SHOP_GOODS_TAB_PATH, EQUIP_SHOP_TAB_PATH,
};
pub use equipment::{
    default_slot, equip_slot_mask, evaluate_equip_requirements,
    evaluate_equip_requirements_detailed, route_to_camp, route_to_faction, slot_accepts_item,
    EquipEligibilityContext, EquipRejectionReason, EquipRequestDecision, EquipRequirements,
    EquipSkillLookup, EquipmentSlot, EquipmentView, MijiSkillInfo, EQUIP_DETAIL_TABLE,
    EQUIP_SLOT_COUNT, ROUTE_TO_CAMP, ROUTE_TO_FACTION,
};
pub use inventory::{
    compose_copper, default_profile_rooms, split_copper, ConfirmedInventoryChange, InventoryError,
    InventoryLocation, InventoryState, ItemInstance, PlacedItem, PlacementTarget, RawItemDetails,
    RoomSpec, RoomView, SilverDenomination, SilverLedger, MAX_SILVER_COPPER, ROOM_BAG,
    ROOM_COMPOUND, ROOM_ENHANCE, ROOM_ENHANCE_EX, ROOM_EQUIP, ROOM_GUILD_BOX, ROOM_HAND,
    ROOM_IMMEDIACY, ROOM_PARADE_EQUIP, ROOM_PEARL_BAG, ROOM_STALL_BUY, ROOM_STALL_SELL,
    ROOM_STORAGE, ROOM_SWAP_SCRATCH, ROOM_TRADE_PARTNER, ROOM_TRADE_SELF,
};
pub use permissions::{
    evaluate_item_permissions, EquipRecycleTable, EquipRecycleTableError, ItemPermissionContext,
    ItemPermissionState, ItemPermissions, EQUIP_RECYCLE_ENHANCE_TAB_PATH, EQUIP_RECYCLE_TAB_PATH,
};
pub use shop_catalog::{
    parse_buysell_cell, GoodsEntry, ShopCatalog, ShopCatalogError, ShopGoodsEntry,
    BUYSELL_TAB_PATH, GOODS_TAB_PATH,
};
