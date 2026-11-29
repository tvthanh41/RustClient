//! jx2-app: Application Windowing, Game Loop, and Input for JX2 Client.

pub mod combat_input;
pub mod config;
pub mod error;
pub mod game_loop;
pub mod game_session;
pub mod input;
pub mod keycodes;
pub mod stall;
pub mod timer;
pub mod trade;
pub mod window;

pub use combat_input::{
    CombatAction, CombatInputRouter, ShortcutProfile, SkillShortcutBindings, SCREEN_ID_PARTY,
    SKILL_SHORTCUT_SLOTS,
};
pub use game_session::{
    CombatInputOutcome, GameSession, ItemSessionSetupError, LocalCharacterDamage,
    MAX_VISUAL_FRAME_DELTA_MS,
};
pub use stall::{
    default_stall_banner, BuyerStallStage, BuyerStallState, BuyerStallView, SellerStallStage,
    SellerStallState, SellerStallView, StallError, StallItemEntry, STALL_DEFAULT_BANNER_PREFIX,
    STALL_GRID_HEIGHT, STALL_GRID_WIDTH, STALL_MARK_PRICE_BATCH_LIMIT, STALL_MAX_ITEMS,
    STALL_REMOTE_CLOSED_NOTICE,
};
pub use trade::{
    TradeError, TradeItemEntry, TradeNotice, TradeNoticeKind, TradePanelView, TradeSessionState,
    TradeStage, TRADE_CONFIRM_COOLDOWN_MS, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH,
};
