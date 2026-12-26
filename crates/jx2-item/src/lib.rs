mod attributes;
mod book;
mod catalog;
pub mod craft;
pub mod enhance;
pub mod equip_feed;
mod equip_shop;
mod equipment;
mod inventory;
pub mod item_rule_tables;
pub mod left_pearl_catalog;
mod permissions;
pub mod pet_gu_catalog;
pub mod progression_catalog;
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
pub use craft::{
    BaGuaComposeArgs, ComposeSkillDef, CraftCatalog, CraftCatalogError, CraftParamError,
    CraftRecipeDef, GatherMapEntry, GatherSkillDef, GatherToolDef, RecipeIngredient,
    SilingMountBaseItem, SilingMountMaterial, COMPOSE_PRICE_TAB_PATH, COMPOSE_RATE_TAB_PATH,
    COMPOSE_RECIPE_TAB_PATH, GATHER_MAP_INI_PATH, GATHER_TOOL_TAB_PATH,
    SILING_MOUNT_BASEITEM_TAB_PATH, SILING_MOUNT_CHANCE_DESC_TAB_PATH,
    SILING_MOUNT_CHANCE_TAB_PATH, SILING_MOUNT_MATERIAL_TAB_PATH, SKILLS_COMPOSE_TAB_PATH,
    SKILLS_COMPOSE_TYPE_TAB_PATH, SKILLS_GATHER_TAB_PATH,
};
pub use enhance::{
    ArmoryStepRow, AttrTransformRow, BaguaRawStoneRow, BaguaSuitDef, BaguaSuitPart,
    BaguaTakeOutRateRow, CommonEnhanceGemRow, CommonEnhanceSimpleRow, EnhanceActionMode,
    EnhanceCatalog, EnhanceCatalogError, EnhanceMaterialReq, EnhanceStepRow, EpurateOddsRow,
    EpurateTypeRow, EquipEnhanceKind, GdpPattern, GemDef, LingShiAttrRow, LingShiLevelSpec,
    LingqiBandRates, LuckyEnhanceRow, MagicDescCatalog, StoneLimitRow, SuitAttributeEntry,
    TwinDiagramRow, WeaponEffectActiveInfo, WeaponEffectAttributeRow, WeaponEffectDisplayRow,
    WeaponEffectInfo, WeaponEffectLegacyRow, WeaponEffectMatchRow, ARMORY_ADVANCE_TAB_PATH,
    ARMORY_LEVEL_TAB_PATH, ARMORY_QUALITY_TAB_PATH, ARMORY_REBUILD_TAB_PATH,
    ATTR_TRANSFORM_TAB_PATH, BADGE_ENHANCE_TAB_PATH, BA_GUA_ATTR_ACTIVE_TAB_PATH,
    BA_GUA_SUIT_RAW_STONE_TAB_PATH, BA_GUA_SUIT_SCATTER_TAB_PATH, BA_GUA_SUIT_TAB_PATH,
    BA_GUA_SUIT_TAKE_OUT_RATE_TAB_PATH, CAPE_ENHANCE_TAB_PATH, CAP_ENHANCE_TAB_PATH,
    CLOTH_ENHANCE_TAB_PATH, COMMON_ENHANCE_EMBROIDERY_TAB_PATH, COMMON_ENHANCE_GEM_TAB_PATH,
    COMMON_ENHANCE_UNBIND_TAB_PATH, CUT_BLOCK_LEVEL_TAB_PATH, EPURATE_ODDS_TAB_PATH,
    EPURATE_TYPE_TAB_PATH, FOOT_ENHANCE_TAB_PATH, ITEM_GEM_TAB_PATH, ITEM_WEAPON_EFFECT_TAB_PATH,
    LINGSHI_ATTR_TAB_PATH, LUCKY_ENHANCE_TAB_PATH, MAGICDESC_INI_PATH, PET_SWORD_LEVEL_TAB_PATH,
    SHOE_ENHANCE_TAB_PATH, STONELIM_TAB_PATH, SUIT_ATTRIBUTE_TAB_PATH, SUIT_NAME_TAB_PATH,
    TWIN_DIAGRAM_TAB_PATH, WEAPON_EFFECT_ACTIVE_INFO_TAB_PATH,
    WEAPON_EFFECT_ATTRIBUTE_MATCH_TAB_PATH, WEAPON_EFFECT_ATTRIBUTE_TAB_PATH,
    WEAPON_EFFECT_DISPLAY_INFO_TAB_PATH, WEAPON_EFFECT_TAB_PATH, WEAPON_ENHANCE_TAB_PATH,
};
pub use equip_feed::{
    CommonEnhanceEfFeedRow, CommonEnhanceEfResetGrowRow, CommonEnhanceEfResetRow,
    CommonEnhanceEfResetUnlockRow, EquipEvolutionRow, EquipFeedAttrGroupRow, EquipFeedCatalog,
    EquipFeedCatalogError, EquipFeedExpRow, EquipFeedGrowRow, EquipFeedGrowSlot,
    EquipFeedItemCount, EquipFeedUnlockRow, EquipFeedUnlockSlot, COMMON_ENHANCE_EF_FEED_TAB_PATH,
    COMMON_ENHANCE_EF_RESET_GROW_TAB_PATH, COMMON_ENHANCE_EF_RESET_UNLOCK_TAB_PATH,
    EQUIP_EVOLUTION_TAB_PATH, EQUIP_FEED_ATTR_GROUP_TAB_PATH, EQUIP_FEED_EXP_TAB_PATH,
    EQUIP_FEED_GROW_TAB_PATH, EQUIP_FEED_UNLOCK_TAB_PATH,
};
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
pub use item_rule_tables::{
    AbradeRateConfig, AddendaSfxRow, BookAppendixAttrSlot, BookAppendixRow, FuInfoRow,
    ItemAttrExtRow, ItemAttrMatchRow, ItemEffectRow, ItemExtendDisplayRow, ItemInhesionAttrRow,
    ItemInhesionAttrSlot, ItemKnifeStoneRow, ItemRuleItemSpec, ItemRuleTables, ItemRuleTablesError,
    ItemSettingConfig, ItemValueRow, ABRADE_RATE_INI_PATH, ADDENDA_SFX_TAB_PATH,
    BOOK_APPENDIX_TAB_PATH, FU_INFO_TAB_PATH, ITEMATTR_EXT_TAB_PATH, ITEMVALUE_TAB_PATH,
    ITEM_ATTR_MATCH_TAB_PATH, ITEM_EFFECT_TAB_PATH, ITEM_EXTEND_DISPLAY_TAB_PATH,
    ITEM_INHESION_ATTR_TAB_PATH, ITEM_KNIFE_STONE_TAB_PATH, ITEM_SETTING_INI_PATH,
};
pub use left_pearl_catalog::{
    LeftPearlAttrLevel, LeftPearlAttrRow, LeftPearlDisassemblyRow, LeftPearlQuenchRow,
    LeftPearlQuenchTier, LeftPearlRuleCatalog, LeftPearlSuitRow, LeftPearlWhitelistRule,
    LEFT_PEARL_ATTR_PATH, LEFT_PEARL_DISASSEMBLY_PATH, LEFT_PEARL_DISASSEMBLY_WHITELIST_PATH,
    LEFT_PEARL_QUENCH_MAX_PATH, LEFT_PEARL_QUENCH_PATH, LEFT_PEARL_SUIT_PATH,
};
pub use permissions::{
    evaluate_item_permissions, EquipRecycleTable, EquipRecycleTableError, ItemPermissionContext,
    ItemPermissionState, ItemPermissions, EQUIP_RECYCLE_ENHANCE_TAB_PATH, EQUIP_RECYCLE_TAB_PATH,
};
pub use pet_gu_catalog::{
    GuCatalog, GuMatrixTitleRow, GuSetting, PetCatalog, PetFeedInteractiveRow, PetFeedRow,
    PetLevelUpRow, PetSettings, GU_MATRIX_TITLE_PATH, GU_SETTING_PATH, PET_BOOK_CONSUME_SPEED_PATH,
    PET_COMPOSE_RATE_LEVEL_PATH, PET_COMPOSE_RATE_PATH, PET_FEED_INTERACTIVE_PATH, PET_FEED_PATH,
    PET_LEVEL_UP_PATH, PET_SETTINGS_PATH,
};
pub use progression_catalog::{
    FactionBounceRow, LifeLevelIncRow, MutiExpInfoRow, PlayerRankCatalog, ProgressionCatalog,
    ReputationLevelLimitRow, ReputationRow, RouteUniformRow, XvxRankRow, FACTION_BOUNCE_PATH,
    LIFE_LEVEL_INC_PATH, MUTI_EXP_INFO_PATH, REPUTATION_LEVEL_LIMIT_PATH, REPUTATION_PATH,
    ROUTE_UNIFORM_PATH, XVX_RANK_PATH,
};
pub use shop_catalog::{
    is_monthly_vip_card_active, parse_buysell_cell, parse_ib_day_limit_epoch, unix_secs_to_yyyymm,
    GoodsEntry, IbShopCatalog, IbShopItem, IbSortCategory, ShopCatalog, ShopCatalogError,
    ShopGoodsEntry, VipCardEntry, BUYSELL_TAB_PATH, COIN_TAB_PATH, DEFAULT_COIN_ITEM_KEY,
    GOODS_TAB_PATH, IB_SHOP_DAY_LIMIT_BUFFER_SECS, IB_SORT_INI_PATH, IB_TAB_PATH,
    VIP_CARD_ACTIVATE_TIME_TASK_ID, VIP_CARD_ID_TASK_ID, VIP_CARD_MONTHLY_YM_TASK_ID,
    VIP_CARD_TAB_PATH,
};
