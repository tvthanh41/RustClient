//! jx2-app: Application Windowing, Game Loop, and Input for JX2 Client.

pub mod automation;
pub mod combat_input;
pub mod config;
pub mod error;
pub mod game_loop;
pub mod game_session;
pub mod input;
pub mod keycodes;
pub mod news_and_sysmsg;
pub mod npc_dialog;
pub mod progression;
pub mod shop;
pub mod stall;
pub mod storage;
pub mod timer;
pub mod trade;
pub mod user_settings;
pub mod window;

pub use automation::{
    AutomationConfig, AutomationOutcome, MIN_BUFF_COOLDOWN_MS, MIN_PICKUP_COOLDOWN_MS,
    MIN_POTION_COOLDOWN_MS,
};
pub use combat_input::{
    CombatAction, CombatInputRouter, ShortcutProfile, SkillShortcutBindings, SCREEN_ID_PARTY,
    SKILL_SHORTCUT_SLOTS,
};
pub use game_session::{
    CombatInputOutcome, EquippedBookView, GameSession, GameSessionParityExt,
    IncomingInteractiveRequest, InteractiveSessionState, ItemProtectionError, ItemProtectionOp,
    ItemProtectionOutcome, ItemProtectionRequest, ItemSessionSetupError, LifeSkillEntry,
    LifeSkillStore, LocalCharacterDamage, LocalPlayerBaseInfo, LocalPlayerIdentity,
    LocalStatAllocationState, MarriageInfoView, MasterPrenticeAction, MasterPrenticeMemberView,
    MasterPrenticeState, MasterPrenticeView, OfflineTradeView, ParityS2cEvent,
    PendingSkillUiCommand, PetAssistSkillView, PetEntryView, PetRosterView, ShowChatAudioEvent,
    SystemMessageEvent, TcpFrameSummary, MAX_VISUAL_FRAME_DELTA_MS,
};
pub use jx2_protocol::{route_name, ROUTE_NAMES_VI};
pub use jx2_quest::{
    PlayerConditionContext, QuestConfigTables, QuestTriggerTables, TaskClearPeriod, TaskWriteResult,
};
pub use jx2_world::LocalCombatAttributes;
pub use news_and_sysmsg::{
    classify_show_chat_side_effect, format_sysmsg, is_known_lua_open_target,
    parse_do_script_command, strip_color_tags, DoScriptAction, NewsMarqueeState, NewsMarqueeView,
    ShowChatSideEffect, StringResourceTable, LUA_OPEN_TARGETS,
};
pub use npc_dialog::{
    is_within_npc_talk_range, ActiveNpcDialogView, CommonInputView, CountDownDialogView,
    NpcDialogState, SayReplyMode, NPC_TALK_RANGE_MPS,
};
pub use progression::{
    CharmCatalog, CharmView, FairCatalog, FairView, CHARM_LEVEL_TABLE_PATH, CHARM_RANK_TABLE_PATH,
    FAIR_STAR_TABLE_PATH, FAIR_TABLE_PATH,
};
pub use shop::{
    can_repair_item, count_bag_coins, count_default_bag_coins, estimate_item_repair_price,
    estimate_repair_price, estimate_sell_price, parse_equip_shop_open_script,
    scale_shop_silver_price, CoinShopError, EquipShopExchangeView, EquipShopGoodView,
    EquipShopState, EquipShopView, IbShopState, IbShopView, MerchantShopItemView,
    MerchantShopState, MerchantShopView, RepairQuote, SellQuote, ShopError, ShopRepairMode,
    EQUIP_SHOP_DEFAULT_PAGE_SIZE, IB_SHOP_CHECKOUT_SUB_OPCODE, SHOP_DEFAULT_PAGE_SIZE,
    SHOP_DEFAULT_PRICE_RATE, SHOP_MAX_BUY_COUNT, SHOP_MIN_BUY_COUNT,
};
pub use stall::{
    default_stall_banner, BuyerStallStage, BuyerStallState, BuyerStallView, SellerStallStage,
    SellerStallState, SellerStallView, StallError, StallItemEntry, STALL_DEFAULT_BANNER_PREFIX,
    STALL_GRID_HEIGHT, STALL_GRID_WIDTH, STALL_MARK_PRICE_BATCH_LIMIT, STALL_MAX_ITEMS,
    STALL_REMOTE_CLOSED_NOTICE,
};
pub use storage::{
    BoxOperationFeedback, StorageBoxRequest, StorageError, StorageItemEntry, StoragePanelView,
    StorageSessionState, StorageSplitRequest, StoreBoxFlags, BOX_STATE_ACTIVE_LOCK_GATE,
    BOX_STATE_FLAG_0X10, BOX_STATE_FLAG_0X80, BOX_STATE_FORCE_UNLOCK_PENDING,
    BOX_STATE_HAS_PASSWORD, BOX_STATE_LOCK_FEATURE_ENABLED, BOX_STATE_LOCK_SLOT_1,
    BOX_STATE_LOCK_SLOT_2, BOX_STATE_LOCK_SYSTEM_ACTIVE, STORAGE_DEFAULT_PAGES,
    STORAGE_GRID_HEIGHT, STORAGE_GRID_WIDTH, STORAGE_MAX_PAGES, STORAGE_MIN_PAGES,
};
pub use trade::{
    TradeError, TradeItemEntry, TradeNotice, TradeNoticeKind, TradePanelView, TradeSessionState,
    TradeStage, TRADE_CONFIRM_COOLDOWN_MS, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH,
};
pub use user_settings::{RoleUiConfig, UiCommonConfig};
