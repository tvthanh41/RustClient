//! jx2-app: Application Windowing, Game Loop, and Input for JX2 Client.

pub mod combat_input;
pub mod config;
pub mod error;
pub mod game_loop;
pub mod game_session;
pub mod input;
pub mod keycodes;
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
pub use trade::{
    TradeError, TradeItemEntry, TradeNotice, TradeNoticeKind, TradePanelView, TradeSessionState,
    TradeStage, TRADE_CONFIRM_COOLDOWN_MS, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH,
};
