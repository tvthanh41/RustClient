//! Composition root connecting [`GameLoop`] to [`WorldSimulation`].
//!
//! Public API for `FEAT-12`/`FEAT-13` and the future `jx2-app` `main` loop
//! (`docs/ENGINEERING_QUALITY_GATE.md` §6): owns the sole timing accumulator (`GameLoop`),
//! executes fixed 18 TPS simulation steps, and produces one CPU [`RenderFrame`] per frame.
//! GPU upload and sub-tick interpolation remain outside `FEAT-11`.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fmt;
use std::num::NonZeroU16;
use std::time::{Duration, Instant};

use jx2_combat::{
    validate_cast_extended, CastDecision, CastRejection, CastSnapshot, CastTarget,
    ExtendedCastCosts, ExtendedCastSnapshot,
};
use jx2_item::{
    evaluate_equip_requirements_detailed, is_monthly_vip_card_active, resolve_book_appendices,
    slot_accepts_item, BookAppendixCatalog, BookAppendixCatalogError, BookItemDetails,
    ConfirmedInventoryChange, EnhanceCatalog, EnhanceCatalogError, EquipEligibilityContext,
    EquipRecycleTable, EquipRecycleTableError, EquipRejectionReason, EquipRequestDecision,
    EquipRequirements, EquipShopCatalog, EquipShopCatalogError, EquipSkillLookup, EquipmentSlot,
    EquipmentView, IbShopCatalog, InventoryError, InventoryLocation, InventoryState, ItemCatalog,
    ItemCatalogError, ItemInstance, ItemKey, MijiSkillInfo, PlacementTarget, RawItemDetails,
    ResolvedBookAppendix, RoomSpec, ShopCatalog, ShopCatalogError, SilverLedger, VipCardEntry,
    EQUIP_SLOT_COUNT, MAX_SILVER_COPPER, ROOM_BAG, ROOM_EQUIP, ROOM_GUILD_BOX, ROOM_HAND,
    ROOM_STALL_BUY, ROOM_STALL_SELL, ROOM_STORAGE, ROOM_SWAP_SCRATCH, ROOM_TRADE_PARTNER,
    ROOM_TRADE_SELF, VIP_CARD_ACTIVATE_TIME_TASK_ID, VIP_CARD_ID_TASK_ID,
    VIP_CARD_MONTHLY_YM_TASK_ID,
};
use jx2_nav::{
    has_direct_los, AStarPathfinder, AutoMoveAction, AutoMoveController, CrossMapAdvance,
    MoveBlockReason, MoveEmitRequest, MovementCommandEmitter, NavError, PlayerTravelContext,
    ReconcileKind, VisualPositionReconciler, WorldPathEdgeKind, WorldPathGraph,
};
use jx2_protocol::{
    encode_item_lock_password_slot, route_to_faction, C2sActCdkGetAward, C2sActiveCode,
    C2sBaGuaSuit, C2sBoxOperation, C2sCatchLifeSkill, C2sCleanEnhance2Room, C2sCollectionOper,
    C2sCommonInputNumber, C2sCommonInputString, C2sComposeSilingMountBegin,
    C2sComposeSilingMountCancel, C2sCountDownChoice, C2sDisassembleLeftPearl, C2sExchangeMoney,
    C2sExtendChat, C2sGestConventionOperation, C2sGestConventionRankOp, C2sIdentifyItem,
    C2sIdentifyLeftPearl, C2sInteractiveApply, C2sInteractiveClean, C2sInteractiveReply,
    C2sItemBeset, C2sItemCompose, C2sItemEnhance2, C2sItemLockOp, C2sLingShiCompose,
    C2sMailOperation, C2sMasterPrentice, C2sNewTongHandler, C2sNotify, C2sNotifyBig,
    C2sNotifyEnvelope, C2sNpcCommandSync, C2sNpcImmedCommandSync, C2sOnNotifyString, C2sPkCommand,
    C2sPlayerAddProperty, C2sPlayerBuyCmd, C2sPlayerMoveItem, C2sPlayerSelectResult,
    C2sQuenchLeftPearl, C2sRandomTaskCallBack, C2sRepairItem, C2sSellItem, C2sSeparateItem,
    C2sStallBuy, C2sStallMarkPrice, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall,
    C2sStoneEpurate, C2sStuffEpurate, C2sSwordCollectorClean, C2sSwordCollectorUpgrade, C2sTeamCmd,
    C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem,
    C2sTradeReplyStart, C2sTradeStateChange, C2sUseItem, C2sViewEquip, ClientPacket, ItemGridCoord,
    MasterPrenticeNode, MasterPrenticePendingEntry, NpcCommandKind, PlayerShowChatDialogView,
    S2cAntiAddictionSync, S2cAttributeSetSync, S2cBattleReportSync, S2cChatChannel,
    S2cFriendRelationSync, S2cGTaskNotify, S2cIbShopPageSync, S2cIbShopSortListSync,
    S2cIdentifyItemSync, S2cInteractiveCleanSync, S2cInteractiveFlagSync, S2cInteractiveRequest,
    S2cInteractiveResponse, S2cItemCountSync, S2cItemDurabilitySync, S2cItemMoved, S2cItemRemove,
    S2cItemSync, S2cLifeSkillSync, S2cMasterPrenticeSync, S2cNewTongHandler, S2cNotifyBig,
    S2cNpcBattleStateSync, S2cOpenIbShopSync, S2cOpenUiSync, S2cPlayerFactionSync,
    S2cPlayerSaveBlobSync, S2cPlayerShowChat, S2cQuickBarSync, S2cServerGateMessageSync,
    S2cSubsystemDataSync, S2cTaskProgressPacked, S2cTaskProgressText, S2cTeamSyncEvent,
    S2cTongBaseRefresh, S2cUiNoticeSync, ServerPacket, WireAttackTarget,
};
use jx2_render::coords::{IsometricCamera, ScreenCoord, WorldMpsCoord};
pub use jx2_world::LocalStatAllocationState;
use jx2_world::{
    ActiveCastState, CounterpartLookup, LocalPkRelationView, LocalTeamState, NpcCommand, NpcDoing,
    NpcKind, RelationContext, RelationOutcome, RelationRaw, RenderFrame, TeamRosterAuthority,
    WorldEntity, WorldSimulation, MAX_TEAM_MEMBERS, NPC_FLAG_TEAM_CREATE_BLOCKED,
};

use crate::automation::{
    evaluate_auto_buff, evaluate_auto_pickup, AutomationConfig, AutomationOutcome,
    MIN_POTION_COOLDOWN_MS,
};
use crate::game_loop::{GameLoop, StepInfo};
use crate::news_and_sysmsg::{
    classify_show_chat_side_effect, format_sysmsg, parse_do_script_command, strip_color_tags,
    DoScriptAction, NewsMarqueeState, NewsMarqueeView, ShowChatSideEffect, StringResourceTable,
};
use crate::npc_dialog::{
    is_within_npc_talk_range, ActiveNpcDialogView, CommonInputView, CountDownDialogView,
    NpcDialogState,
};
use crate::progression::{CharmCatalog, CharmView, FairCatalog, FairView};
use crate::shop::{
    can_repair_item, count_default_bag_coins, estimate_sell_price, CoinShopError, EquipShopState,
    EquipShopView, IbShopState, IbShopView, MerchantShopState, MerchantShopView, SellQuote,
    ShopError, ShopRepairMode,
};
use crate::stall::{
    BuyerStallState, BuyerStallView, SellerStallState, SellerStallView, StallError,
};
use crate::storage::{
    StorageBoxRequest, StorageError, StoragePanelView, StorageSessionState,
    BOX_STATE_ACTIVE_LOCK_GATE,
};
use crate::trade::{TradeError, TradePanelView, TradeSessionState, TradeStage};

const NPC_FLAG_REJECT_PARTY_INVITES: u32 = 0x20;
const NPC_FLAG_TEAM_FLAG_0X40: u32 = 0x40;
/// Client-side player follow distance threshold in MPS (legacy `0x46` at `0x0058fe24`).
const FOLLOW_PLAYER_DISTANCE_MPS: i64 = 70;
/// Subscribe order sent after `C2S 0x22` (docs/evidence/live-protocol-and-movement-audit.md P-1).
const DEFAULT_CHANNEL_SUBSCRIPTIONS: [&str; 38] = [
    "Cận",
    "Thế giới",
    "GM",
    "Thành",
    "Bang hội",
    "Custom",
    "Thôn trang",
    "tài nguyên",
    "Pháo đài",
    "Chiến trường",
    "Thôn trang",
    "Thôn trang",
    "tài nguyên",
    "tài nguyên",
    "Pháo đài",
    "Pháo đài",
    "Chiến trường",
    "Chiến trường",
    "Tống",
    "Liêu",
    "Kết hôn",
    "Tuyền Châu",
    "Thành Đô",
    "Tương Dương",
    "Phe công",
    "Phe thủ_",
    "Phe công",
    "Phe thủ_",
    "Phe công",
    "Phe thủ_",
    "Chiến trường",
    "Chiến trường",
    "Chiến trường",
    "Tống",
    "Liêu",
    "Đại Lý",
    "Thổ Phồn",
    "Tây Hạ",
];
/// `param` of every `C2S 0x71 sub=6` in the pcap (frames #49..#51 zero-based).
const CHANNEL_COST_TOGGLE_PARAM: u32 = 1;
/// `C2S 0x24` sub-commands (server `0x005ab1b0` dispatch); these are not `NpcCommandKind` movement ids.
const IMMED_CMD_STAND: u8 = 1;
const IMMED_CMD_SIT: u8 = 2;
const IMMED_CMD_RUN: u8 = 3;
const IMMED_CMD_WALK: u8 = 4;
const IMMED_CMD_MOUNT: u8 = 5;
const IMMED_CMD_DISMOUNT: u8 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
struct TeamSyncSnapshot {
    bound_dw_id: Option<u32>,
    authoritative: bool,
    active: bool,
    leader_id: u32,
    loot_mode: u8,
    slot_dw_ids: [u32; MAX_TEAM_MEMBERS],
    member_count: usize,
}

/// Upper bound on visual frame delta passed to `WorldSimulation::render_snapshot` (ms).
///
/// Leaves normal frame deltas (`<= 250 ms`) untouched while preventing multi-second stalls
/// from advancing visual playback across seconds in a single frame.
pub const MAX_VISUAL_FRAME_DELTA_MS: f32 = 250.0;

/// Carries the current local character's verified damage bounds for F3.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalCharacterDamage {
    pub outer: Option<(i32, i32)>,
    pub inner: Option<(i32, i32)>,
}

/// Basic identity snapshot for the bound local player (`S2C 0x23`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPlayerIdentity {
    pub name: String,
    pub sex: u8, // 1 = male ("Nam"), 2 = female ("Nữ")
    pub level: u16,
    pub move_speed: u8,
}

/// F3 Tab 1 (`KUiPlayerBaseInfoPad`) player info snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPlayerBaseInfo {
    pub name: String,
    pub school_points: i32,
    pub cultural: String,
    pub reborn: u8,
    pub level: u16,
    pub realm_stars: i32,
    pub military_rank: String,
    pub merit: i32,
    pub true_qi: i32,
    pub school_prestige: i32,
    pub charm: i32,
    pub faction: String,
    pub tong_name: String,
    pub tong_title: String,
    pub pk_value: i32,
    pub reputation: i32,
    pub nickname: String,
    pub titles: Vec<(u32, String)>,
    pub active_title_id: u32,
}

fn cultural_name(id: u8) -> &'static str {
    match id {
        1 => "Long Tử",
        2 => "Hổ Tử",
        3 => "Ưng Tử",
        4 => "Phụng Tử",
        _ => "Không",
    }
}

fn military_rank_name(rank: i32) -> &'static str {
    match rank {
        1 => "Binh sĩ",
        2 => "Hiệu úy",
        3 => "Đô thống",
        4 => "Tiên phong",
        5 => "Tướng quân",
        6 => "Nguyên Soái",
        7 => "Nguyên soái vĩnh viễn",
        _ => "Chưa",
    }
}

fn faction_name(faction_id: u8) -> &'static str {
    match faction_id {
        1 => "Thiếu Lâm",
        2 => "Võ Đang",
        3 => "Nga My",
        4 => "Cái Bang",
        5 => "Đường Môn",
        6 => "Dương Môn",
        7 => "Ngũ Độc",
        8 => "Côn Lôn",
        9 => "Minh giáo",
        10 => "Thúy Yên",
        _ => "Vô môn phái",
    }
}

/// Outcome produced by [`GameSession::handle_combat_action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatInputOutcome {
    None,
    SelectedSkill(u16, u8),
    BoundShortcut { slot: u8, skill_id: u16 },
    Cast(CastDecision),
    Moved(bool),
    QuickBarTriggered(u8),
    ScreenRequested(u8),
}

/// Snapshot of an equipped Main Book (`0x0b`) or Sub-Book (`0x09`) for F5 rendering (`0x0041f3de..0x0041f5e0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquippedBookView {
    pub name: String,
    pub icon: Option<Vec<u8>>,
    pub level: u8,
    pub practice: u32,
    pub next_level_practice: i32,
    pub book_skill_id: u16,
    pub book_skill_level: u8,
    pub sub_book_article: Option<String>,
    pub appendices: Vec<ResolvedBookAppendix>,
}

/// Error returned when [`GameSession::configure_items`] fails to load item data or build rooms.
#[derive(Debug, thiserror::Error)]
pub enum ItemSessionSetupError {
    #[error(transparent)]
    Catalog(#[from] ItemCatalogError),
    #[error(transparent)]
    BookAppendixCatalog(#[from] BookAppendixCatalogError),
    #[error(transparent)]
    ShopCatalog(#[from] ShopCatalogError),
    #[error(transparent)]
    EquipShopCatalog(#[from] EquipShopCatalogError),
    #[error(transparent)]
    EquipRecycleTable(#[from] EquipRecycleTableError),
    #[error(transparent)]
    EnhanceCatalog(#[from] EnhanceCatalogError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

/// Account-level item protection action currently in flight (`C2S 0x54`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemProtectionOp {
    Enable,
    Unlock,
}

impl ItemProtectionOp {
    /// Returns the `C2S 0x54` wire operation byte (`0x01` or `0x06`).
    #[must_use]
    pub const fn wire_op(self) -> u8 {
        match self {
            Self::Enable => C2sItemLockOp::OP_SET_PASSWORD,
            Self::Unlock => C2sItemLockOp::OP_UNLOCK_SESSION,
        }
    }
}

/// Request parameters for [`GameSession::request_item_protection`].
#[derive(Clone, Copy)]
pub enum ItemProtectionRequest<'a> {
    Enable {
        password: &'a str,
        confirm_password: &'a str,
    },
    Unlock {
        password: &'a str,
    },
}

impl fmt::Debug for ItemProtectionRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Enable { .. } => f
                .debug_struct("Enable")
                .field("password", &"<redacted>")
                .field("confirm_password", &"<redacted>")
                .finish(),
            Self::Unlock { .. } => f
                .debug_struct("Unlock")
                .field("password", &"<redacted>")
                .finish(),
        }
    }
}

/// Resolved server outcome for an account-level item protection request (`S2C 0x32/0x2b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemProtectionOutcome {
    Enabled,
    AlreadyConfigured,
    EnableRejected { result: u16 },
    Unlocked,
    WrongPassword { remaining_retries: Option<u8> },
    RetryLimitExceeded,
    UnlockRejected { result: u16 },
}

impl ItemProtectionOutcome {
    const fn from_server(op: ItemProtectionOp, result: u16, remaining_retries: Option<u8>) -> Self {
        match (op, result) {
            (ItemProtectionOp::Enable, 1) => Self::Enabled,
            (ItemProtectionOp::Enable, 0) => Self::AlreadyConfigured,
            (ItemProtectionOp::Enable, _) => Self::EnableRejected { result },
            (ItemProtectionOp::Unlock, 1) => Self::Unlocked,
            (ItemProtectionOp::Unlock, 0) => Self::WrongPassword { remaining_retries },
            (ItemProtectionOp::Unlock, 2) => Self::RetryLimitExceeded,
            (ItemProtectionOp::Unlock, _) => Self::UnlockRejected { result },
        }
    }
}

/// Error returned when [`GameSession::request_item_protection`] rejects a request locally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ItemProtectionError {
    #[error("items are not configured")]
    ItemsNotConfigured,
    #[error("a protection request is already pending")]
    RequestPending,
    #[error("password must be 3 to 8 bytes")]
    InvalidPasswordLength,
    #[error("passwords do not match")]
    PasswordMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingItemMove {
    item_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingSortStep {
    item_id: u32,
    target: InventoryLocation,
    displaced: Option<(u32, InventoryLocation)>,
}

#[derive(Debug, Default)]
struct ActiveBagSort {
    remaining: VecDeque<(u32, InventoryLocation)>,
    in_flight: Option<PendingSortStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingWayOutSelChain {
    expected_dialog_param: Option<u32>,
    sel_chain: Vec<u32>,
    sub_idx: usize,
    last_say_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingWayOutNpc {
    npc_name: String,
    npc_mps: (i32, i32),
    expected_dialog_param: Option<u32>,
    sel_chain: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingCrossMapResume {
    NextHop { map_id: u16 },
    FinalWalk { map_id: u16, dest_mps: (i32, i32) },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingChaseAttack {
    target_dw_id: u32,
    skill_id: u16,
    range_mps: i32,
    continue_attack: bool,
    chasing: bool,
}

/// Pending F5 skill UI action requested by `S2C 0x32` sub `0x07` (`ui_id == 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSkillUiCommand {
    Close,
    Open { learn_mode: bool },
}

/// Synchronized life-skill entry (`S2C 0x4f` / `0x32` subs `0x0a..=0x0b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeSkillEntry {
    pub skill_type: u8,
    pub skill_id: u8,
    pub level: u8,
    pub max_level: u8,
    pub exp: u32,
    pub flag: u8,
}

/// Client-side store for learned life skills and crafting recipes (`KPlayer+0x5e28`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LifeSkillStore {
    entries: Vec<LifeSkillEntry>,
    recipes: Vec<u32>,
    last_notify: Option<(u8, u16)>,
}

impl LifeSkillStore {
    #[must_use]
    pub fn entries(&self) -> &[LifeSkillEntry] {
        &self.entries
    }

    #[must_use]
    pub fn recipes(&self) -> &[u32] {
        &self.recipes
    }

    #[must_use]
    pub fn last_notify(&self) -> Option<(u8, u16)> {
        self.last_notify
    }

    #[must_use]
    pub fn get(&self, skill_type: u8, skill_id: u8) -> Option<&LifeSkillEntry> {
        self.entries
            .iter()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
    }

    pub fn apply_sync(&mut self, pkt: S2cLifeSkillSync) {
        if pkt.max_level > 0 {
            let entry = LifeSkillEntry {
                skill_type: pkt.skill_type,
                skill_id: pkt.skill_id,
                level: pkt.level,
                max_level: pkt.max_level,
                exp: pkt.exp,
                flag: pkt.flag,
            };
            if let Some(existing) = self
                .entries
                .iter_mut()
                .find(|e| e.skill_type == pkt.skill_type && e.skill_id == pkt.skill_id)
            {
                *existing = entry;
            } else {
                self.entries.push(entry);
            }
        } else {
            self.entries
                .retain(|e| !(e.skill_type == pkt.skill_type && e.skill_id == pkt.skill_id));
        }
    }

    pub fn apply_learn(&mut self, skill_type: u8, skill_id: u8) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
        {
            existing.level = existing.level.saturating_add(1);
            existing.exp = 0;
        } else {
            self.entries.push(LifeSkillEntry {
                skill_type,
                skill_id,
                level: 1,
                max_level: 0,
                exp: 0,
                flag: 0,
            });
        }
    }

    pub fn apply_exp_update(&mut self, skill_type: u8, skill_id: u8, exp_delta: u16) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
        {
            existing.exp = existing.exp.saturating_add(u32::from(exp_delta));
        }
    }

    pub fn apply_notify(&mut self, p1: u8, p2: u16) {
        self.last_notify = Some((p1, p2));
    }

    pub fn add_recipe(&mut self, recipe_id: u32) {
        if !self.recipes.contains(&recipe_id) {
            self.recipes.push(recipe_id);
        }
    }

    pub fn remove_recipe(&mut self, recipe_id: u32) {
        self.recipes.retain(|&id| id != recipe_id);
    }
}

struct ItemSession {
    catalog: ItemCatalog,
    book_appendices: BookAppendixCatalog,
    inventory: InventoryState,
    rooms: Vec<RoomSpec>,
    equipment_slots: Vec<EquipmentSlot>,
    pending_move: Option<PendingItemMove>,
    active_sort: Option<ActiveBagSort>,
    owner_dw_id: Option<u32>,
    item_protection_enabled: Option<bool>,
    item_protection_unlocked: bool,
    item_protection_retries: Option<u8>,
    pending_item_protection: Option<ItemProtectionOp>,
    last_item_protection_outcome: Option<ItemProtectionOutcome>,
}

/// Summary returned by [`GameSession::feed_tcp_frame`] after splitting and dispatching
/// a stripped `Standard4` GameServer S2C TCP frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TcpFrameSummary {
    pub packets_split: usize,
    pub packets_handled: usize,
    pub packets_failed: usize,
    pub saw_sync_end: bool,
    pub unconsumed_bytes: usize,
}

/// Formatted `S2C 0x66` (`SystemMessageParam`) notification queued for UI listeners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemMessageEvent {
    pub param: i16,
    pub text: String,
}

/// Audio event queued from `S2C 0x28` `msg_type 6/7` or `DoScript` `PlaySound`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowChatAudioEvent {
    PlayMusic { path: String, looped: bool },
    PlaySound { path: String },
}

/// Decoded Stage 1 S2C packets routed from [`GameSession`] to UI/parity modules.
#[derive(Debug, Clone, PartialEq)]
pub enum ParityS2cEvent {
    BattleReportSync(S2cBattleReportSync),
    PlayerFactionSync(S2cPlayerFactionSync),
    NpcBattleStateSync(S2cNpcBattleStateSync),
    NotifyBig(S2cNotifyBig),
    AttributeSetSync(S2cAttributeSetSync),
    TongBaseRefresh(S2cTongBaseRefresh),
    ServerGateMessageSync(S2cServerGateMessageSync),
    AntiAddictionSync(S2cAntiAddictionSync),
    PlayerSaveBlobSync(Box<S2cPlayerSaveBlobSync>),
    SubsystemDataSync(S2cSubsystemDataSync),
    UiNoticeSync(S2cUiNoticeSync),
    GTaskNotify(S2cGTaskNotify),
    IbShopSortListSync(S2cIbShopSortListSync),
    IbShopPageSync(S2cIbShopPageSync),
    OpenIbShop(S2cOpenIbShopSync),
    MomentumChanged(u32),
    FriendRelationSync(Box<S2cFriendRelationSync>),
    MailOperation(Box<jx2_protocol::S2cMailOperation>),
    InteractiveRequest(S2cInteractiveRequest),
    InteractiveResponse(S2cInteractiveResponse),
    InteractiveCleanSync(S2cInteractiveCleanSync),
    InteractiveFlagSync(S2cInteractiveFlagSync),
}

/// Pending incoming interactive player action request (`S2C 0x52`, `z_unpacked.exe 0x004ec240`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomingInteractiveRequest {
    pub action_id: u8,
    pub requester_id: u32,
}

/// Interactive player action handshake state (`S2C 0x52..0x54`/`0x7d` + `C2S 0x3d..0x3f`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InteractiveSessionState {
    pub pending_request: Option<IncomingInteractiveRequest>,
    pub active_pair: Option<(u32, u32, u8)>,
    pub last_response: Option<S2cInteractiveResponse>,
    pub last_flag_sync: Option<S2cInteractiveFlagSync>,
}

impl InteractiveSessionState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Extension hooks exposing server clock state, parity S2C queues, and Stage 1 C2S senders.
pub trait GameSessionParityExt {
    fn server_frame(&self) -> Option<u32>;
    fn server_tick(&self) -> Option<u32>;
    fn queue_client_packet(&mut self, packet: ClientPacket);
    fn drain_system_message_events(&mut self) -> Vec<SystemMessageEvent>;
    fn drain_open_ui_events(&mut self) -> Vec<S2cOpenUiSync>;
    fn drain_parity_s2c_events(&mut self) -> Vec<ParityS2cEvent>;
    fn reset_parity_state(&mut self);

    fn send_item_beset(&mut self, pkt: C2sItemBeset) {
        self.queue_client_packet(ClientPacket::ItemBeset(pkt));
    }
    fn send_identify_item(&mut self, pkt: C2sIdentifyItem) {
        self.queue_client_packet(ClientPacket::IdentifyItem(pkt));
    }
    fn send_item_compose(&mut self, pkt: C2sItemCompose) {
        self.queue_client_packet(ClientPacket::ItemCompose(pkt));
    }
    fn send_item_enhance2(&mut self, pkt: C2sItemEnhance2) {
        self.queue_client_packet(ClientPacket::ItemEnhance2(pkt));
    }
    fn send_clean_enhance2_room(&mut self, pkt: C2sCleanEnhance2Room) {
        self.queue_client_packet(ClientPacket::CleanEnhance2Room(pkt));
    }
    fn send_stone_epurate(&mut self, pkt: C2sStoneEpurate) {
        self.queue_client_packet(ClientPacket::StoneEpurate(pkt));
    }
    fn send_stuff_epurate(&mut self, pkt: C2sStuffEpurate) {
        self.queue_client_packet(ClientPacket::StuffEpurate(pkt));
    }
    fn send_view_equip(&mut self, pkt: C2sViewEquip) {
        self.queue_client_packet(ClientPacket::ViewEquip(pkt));
    }
    fn send_interactive_apply(&mut self, pkt: C2sInteractiveApply) {
        self.queue_client_packet(ClientPacket::InteractiveApply(pkt));
    }
    fn send_interactive_reply(&mut self, pkt: C2sInteractiveReply) {
        self.queue_client_packet(ClientPacket::InteractiveReply(pkt));
    }
    fn send_interactive_clean(&mut self, pkt: C2sInteractiveClean) {
        self.queue_client_packet(ClientPacket::InteractiveClean(pkt));
    }
    fn send_ling_shi_compose(&mut self, pkt: C2sLingShiCompose) {
        self.queue_client_packet(ClientPacket::LingShiCompose(Box::new(pkt)));
    }
    fn send_count_down_choice(&mut self, pkt: C2sCountDownChoice) {
        self.queue_client_packet(ClientPacket::CountDownChoice(pkt));
    }
    fn send_ba_gua_suit(&mut self, pkt: C2sBaGuaSuit) {
        self.queue_client_packet(ClientPacket::BaGuaSuit(Box::new(pkt)));
    }
    fn send_sword_collector_upgrade(&mut self, pkt: C2sSwordCollectorUpgrade) {
        self.queue_client_packet(ClientPacket::SwordCollectorUpgrade(pkt));
    }
    fn send_sword_collector_clean(&mut self, pkt: C2sSwordCollectorClean) {
        self.queue_client_packet(ClientPacket::SwordCollectorClean(pkt));
    }
    fn send_gest_convention_operation(&mut self, pkt: C2sGestConventionOperation) {
        self.queue_client_packet(ClientPacket::GestConventionOperation(pkt));
    }
    fn send_gest_convention_rank_op(&mut self, pkt: C2sGestConventionRankOp) {
        self.queue_client_packet(ClientPacket::GestConventionRankOp(pkt));
    }
    fn send_compose_siling_mount_begin(&mut self, pkt: C2sComposeSilingMountBegin) {
        self.queue_client_packet(ClientPacket::ComposeSilingMountBegin(pkt));
    }
    fn send_compose_siling_mount_cancel(&mut self, pkt: C2sComposeSilingMountCancel) {
        self.queue_client_packet(ClientPacket::ComposeSilingMountCancel(pkt));
    }
    fn send_collection_oper(&mut self, pkt: C2sCollectionOper) {
        self.queue_client_packet(ClientPacket::CollectionOper(Box::new(pkt)));
    }
    fn send_mail_operation(&mut self, pkt: C2sMailOperation) {
        self.queue_client_packet(ClientPacket::MailOperation(Box::new(pkt)));
    }
    fn send_identify_left_pearl(&mut self, pkt: C2sIdentifyLeftPearl) {
        self.queue_client_packet(ClientPacket::IdentifyLeftPearl(pkt));
    }
    fn send_quench_left_pearl(&mut self, pkt: C2sQuenchLeftPearl) {
        self.queue_client_packet(ClientPacket::QuenchLeftPearl(pkt));
    }
    fn send_disassemble_left_pearl(&mut self, pkt: C2sDisassembleLeftPearl) {
        self.queue_client_packet(ClientPacket::DisassembleLeftPearl(pkt));
    }
    fn send_act_cdk_get_award(&mut self, pkt: C2sActCdkGetAward) {
        self.queue_client_packet(ClientPacket::ActCdkGetAward(pkt));
    }
    fn send_active_code(&mut self, pkt: C2sActiveCode) {
        self.queue_client_packet(ClientPacket::ActiveCode(pkt));
    }
    fn send_pk_command(&mut self, pkt: C2sPkCommand) {
        self.queue_client_packet(ClientPacket::Pk(pkt));
    }
    fn send_random_task_callback(&mut self, pkt: C2sRandomTaskCallBack) {
        self.queue_client_packet(ClientPacket::RandomTaskCallBack(pkt));
    }
    fn send_catch_life_skill(&mut self, pkt: C2sCatchLifeSkill) {
        self.queue_client_packet(ClientPacket::CatchLifeSkill(pkt));
    }
    fn send_on_notify_string(&mut self, pkt: C2sOnNotifyString) {
        self.queue_client_packet(ClientPacket::OnNotifyString(pkt));
    }
    fn send_player_select_result(&mut self, pkt: C2sPlayerSelectResult) {
        self.queue_client_packet(ClientPacket::PlayerSelectResult(pkt));
    }
    fn send_notify_envelope(&mut self, pkt: C2sNotifyEnvelope) {
        self.queue_client_packet(ClientPacket::Notify(pkt));
    }
    fn send_master_prentice(&mut self, pkt: C2sMasterPrentice) {
        self.queue_client_packet(ClientPacket::MasterPrentice(pkt));
    }
    fn send_meridian_node_action(&mut self, arg1: u16, arg2: u16) {
        let param = (u32::from(arg1) << 16) | u32::from(arg2);
        self.queue_client_packet(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::new(C2sNotify::SUB_MERIDIAN_NODE_ACTION, param),
        )));
    }
    fn send_fair_action(&mut self, p1: u32, p2: u32) {
        self.queue_client_packet(ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::new(C2sNotifyBig::SUB_FAIR_ACTION, p1, p2),
        )));
    }
    fn send_charm_action(&mut self, param: u32) {
        self.queue_client_packet(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::new(C2sNotify::SUB_CHARM_ACTION, param),
        )));
    }
}

impl GameSessionParityExt for GameSession {
    fn server_frame(&self) -> Option<u32> {
        self.server_frame
    }

    fn server_tick(&self) -> Option<u32> {
        self.server_tick
    }

    fn queue_client_packet(&mut self, packet: ClientPacket) {
        self.outbound_packets.push(packet);
    }

    fn drain_system_message_events(&mut self) -> Vec<SystemMessageEvent> {
        self.system_message_events.drain(..).collect()
    }

    fn drain_open_ui_events(&mut self) -> Vec<S2cOpenUiSync> {
        self.pending_open_ui.drain(..).collect()
    }

    fn drain_parity_s2c_events(&mut self) -> Vec<ParityS2cEvent> {
        self.parity_s2c_events.drain(..).collect()
    }

    fn reset_parity_state(&mut self) {
        self.server_tick = None;
        self.server_frame = None;
        self.system_message_events.clear();
        self.pending_open_ui.clear();
        self.parity_s2c_events.clear();
        self.pending_audio_effects.clear();
        self.pending_do_script_actions.clear();
    }
}

fn format_system_message_param(param: i16, raw_text: &str) -> String {
    let cleaned = strip_color_tags(raw_text);
    if cleaned.contains("%d") {
        cleaned.replacen("%d", &param.to_string(), 1)
    } else if cleaned.contains("%u") {
        cleaned.replacen("%u", &(param as u16).to_string(), 1)
    } else if cleaned.contains("%s") {
        cleaned.replacen("%s", &param.to_string(), 1)
    } else {
        cleaned
    }
}

/// Public client composition root pairing [`GameLoop`] with [`WorldSimulation`].
pub struct GameSession {
    pub game_loop: GameLoop,
    pub sim: WorldSimulation,
    pub auto_move: AutoMoveController,
    pub astar: AStarPathfinder,
    pub cmd_emitter: MovementCommandEmitter,
    pub reconciler: VisualPositionReconciler,
    pub quickbar: jx2_combat::QuickBarState,
    pub skill_shortcuts: crate::SkillShortcutBindings,
    pub left_skill: Option<(u16, u8)>,
    pub right_skill: Option<(u16, u8)>,
    items: Option<ItemSession>,
    item_session_epoch: u64,
    quest: jx2_quest::QuestStore,
    quest_catalog: jx2_quest::QuestCatalog,
    client_triggers: jx2_quest::ClientTriggerTable,
    quest_triggers: jx2_quest::QuestTriggerTables,
    quest_config_tables: jx2_quest::QuestConfigTables,
    world_path: WorldPathGraph,
    pending_wayout_sel_chain: Option<PendingWayOutSelChain>,
    pending_wayout_npc: Option<PendingWayOutNpc>,
    pending_cross_map_resume: Option<PendingCrossMapResume>,
    cross_map_owner_dw_id: Option<u32>,
    chat: jx2_social::ChatStore,
    string_resources: StringResourceTable,
    news_marquee: NewsMarqueeState,
    friends: jx2_social::FriendListStore,
    mail: jx2_social::MailStore,
    emote_catalog: jx2_social::EmoteCatalog,
    master_prentice: Option<MasterPrenticeState>,
    master_prentice_sync_requested: bool,
    master_prentice_epoch: u64,
    master_prentice_control_epoch: u64,
    interactive: InteractiveSessionState,
    pet_templates: PetTemplateTable,
    party: jx2_social::PartySocialState,
    guild: jx2_social::GuildStore,
    guild_base_refresh_epoch: u64,
    guild_box_open: bool,
    silver: SilverLedger,
    trade: TradeSessionState,
    seller_stall: SellerStallState,
    buyer_stall: BuyerStallState,
    storage: StorageSessionState,
    storage_owner_dw_id: Option<u32>,
    shop_catalog: Option<ShopCatalog>,
    shop: MerchantShopState,
    equip_shop_catalog: Option<EquipShopCatalog>,
    equip_recycle_table: Option<EquipRecycleTable>,
    enhance_catalog: Option<EnhanceCatalog>,
    equip_shop: EquipShopState,
    offline_trade: OfflineTradeState,
    ib_shop_catalog: Option<IbShopCatalog>,
    ib_shop: IbShopState,
    fair_catalog: FairCatalog,
    charm_catalog: CharmCatalog,
    pending_talk_npc_id: Option<u32>,
    pending_pickup_obj_id: Option<u32>,
    pending_chase_attack: Option<PendingChaseAttack>,
    follow_target_dw_id: Option<u32>,
    pending_skill_ui_sync: Option<PendingSkillUiCommand>,
    life_skills: LifeSkillStore,
    npc_dialog: NpcDialogState,
    countdown_tick_ms_rem: u8,
    common_input: Option<CommonInputView>,
    session_clock_ms: u64,
    session_clock_sub_ms_ns: u32,
    outbound_packets: Vec<ClientPacket>,
    pending_waypoint_sync: Option<(i32, i32)>,
    last_automove_pos: Option<(i32, i32)>,
    automove_stuck_ticks: u32,
    automation_cfg: AutomationConfig,
    last_auto_potion_ms: Option<u64>,
    last_auto_buff_ms: Option<u64>,
    last_auto_pickup_ms: Option<u64>,
    last_automation_outcome: AutomationOutcome,
    sync_end_received: bool,
    last_sync_time_tick: Option<u32>,
    server_tick: Option<u32>,
    server_frame: Option<u32>,
    system_message_events: VecDeque<SystemMessageEvent>,
    pending_open_ui: VecDeque<S2cOpenUiSync>,
    parity_s2c_events: VecDeque<ParityS2cEvent>,
    pending_audio_effects: VecDeque<ShowChatAudioEvent>,
    pending_do_script_actions: VecDeque<DoScriptAction>,
    sit_requested: bool,
    mount_channel: Option<MountChannel>,
    energy_recover_ticks: u32,
    warned_unknown_s2c: HashSet<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MountChannel {
    cur_ticks: u32,
    max_ticks: u32,
    target_riding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OfflineTradeView {
    pub is_open: bool,
    pub items: Vec<u32>,
    // TODO(FEAT-15-40-02): clear on verified S2C offline-trade item-list sync from SO2GameSvrD.
    pub pending_s2c_sync: bool,
}

#[derive(Debug, Clone, Default)]
struct OfflineTradeState {
    is_open: bool,
    items: Vec<u32>,
    pending_s2c_sync: bool,
}

impl GameSession {
    /// Creates a session using the default 60 FPS / 18 TPS [`GameLoop`].
    pub fn new(sim: WorldSimulation) -> Self {
        Self::with_game_loop(GameLoop::default(), sim)
    }

    /// Creates a session with an explicitly configured [`GameLoop`].
    pub fn with_game_loop(game_loop: GameLoop, sim: WorldSimulation) -> Self {
        Self {
            game_loop,
            sim,
            auto_move: AutoMoveController::new(),
            astar: AStarPathfinder::new(),
            cmd_emitter: MovementCommandEmitter::new(),
            reconciler: VisualPositionReconciler::new(),
            quickbar: jx2_combat::QuickBarState::default(),
            skill_shortcuts: crate::SkillShortcutBindings::default(),
            left_skill: None,
            right_skill: None,
            items: None,
            item_session_epoch: 0,
            quest: jx2_quest::QuestStore::default(),
            quest_catalog: jx2_quest::QuestCatalog::default(),
            client_triggers: jx2_quest::ClientTriggerTable::default(),
            quest_triggers: jx2_quest::QuestTriggerTables::default(),
            quest_config_tables: jx2_quest::QuestConfigTables::default(),
            world_path: WorldPathGraph::default(),
            pending_wayout_sel_chain: None,
            pending_wayout_npc: None,
            pending_cross_map_resume: None,
            cross_map_owner_dw_id: None,
            chat: jx2_social::ChatStore::default(),
            string_resources: StringResourceTable::default(),
            news_marquee: NewsMarqueeState::default(),
            friends: jx2_social::FriendListStore::new(),
            mail: jx2_social::MailStore::new(),
            emote_catalog: jx2_social::EmoteCatalog::default(),
            master_prentice: None,
            master_prentice_sync_requested: false,
            master_prentice_epoch: 0,
            master_prentice_control_epoch: 0,
            interactive: InteractiveSessionState::default(),
            pet_templates: PetTemplateTable::default(),
            party: jx2_social::PartySocialState::default(),
            guild: jx2_social::GuildStore::default(),
            guild_base_refresh_epoch: 0,
            guild_box_open: false,
            silver: SilverLedger::default(),
            trade: TradeSessionState::default(),
            seller_stall: SellerStallState::default(),
            buyer_stall: BuyerStallState::default(),
            storage: StorageSessionState::default(),
            storage_owner_dw_id: None,
            shop_catalog: None,
            shop: MerchantShopState::default(),
            equip_shop_catalog: None,
            equip_recycle_table: None,
            enhance_catalog: None,
            equip_shop: EquipShopState::default(),
            offline_trade: OfflineTradeState::default(),
            ib_shop_catalog: None,
            ib_shop: IbShopState::default(),
            fair_catalog: FairCatalog::default(),
            charm_catalog: CharmCatalog::default(),
            pending_talk_npc_id: None,
            pending_pickup_obj_id: None,
            pending_chase_attack: None,
            follow_target_dw_id: None,
            pending_skill_ui_sync: None,
            life_skills: LifeSkillStore::default(),
            npc_dialog: NpcDialogState::default(),
            countdown_tick_ms_rem: 0,
            common_input: None,
            session_clock_ms: 0,
            session_clock_sub_ms_ns: 0,
            outbound_packets: Vec::new(),
            pending_waypoint_sync: None,
            last_automove_pos: None,
            automove_stuck_ticks: 0,
            automation_cfg: AutomationConfig::default(),
            last_auto_potion_ms: None,
            last_auto_buff_ms: None,
            last_auto_pickup_ms: None,
            last_automation_outcome: AutomationOutcome::default(),
            sync_end_received: false,
            last_sync_time_tick: None,
            server_tick: None,
            server_frame: None,
            system_message_events: VecDeque::new(),
            pending_open_ui: VecDeque::new(),
            parity_s2c_events: VecDeque::new(),
            pending_audio_effects: VecDeque::new(),
            pending_do_script_actions: VecDeque::new(),
            sit_requested: false,
            mount_channel: None,
            energy_recover_ticks: 0,
            warned_unknown_s2c: HashSet::new(),
        }
    }

    /// Configures item catalog, inventory rooms, and verified equipment slots for this session.
    ///
    /// Preserves any existing item session if loading the catalog or constructing rooms fails.
    pub fn configure_items(
        &mut self,
        vfs: &jx2_vfs::Vfs,
        rooms: &[jx2_item::RoomSpec],
        equipment_slots: &[jx2_item::EquipmentSlot],
    ) -> Result<(), ItemSessionSetupError> {
        let catalog = ItemCatalog::from_vfs(vfs)?;
        let book_appendices = BookAppendixCatalog::from_vfs(vfs)?;
        let shop_catalog = ShopCatalog::from_vfs_optional(vfs)?;
        let equip_shop_catalog = EquipShopCatalog::from_vfs_optional(vfs)?;
        let equip_recycle_table = EquipRecycleTable::from_vfs_optional(vfs)?;
        let enhance_catalog = EnhanceCatalog::from_vfs(vfs)?;
        let ib_shop_catalog = IbShopCatalog::from_vfs_optional(vfs)?;
        let inventory = InventoryState::new(rooms)?;
        let owner_dw_id = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.dw_id);
        self.items = Some(ItemSession {
            catalog,
            book_appendices,
            inventory,
            rooms: rooms.to_vec(),
            equipment_slots: equipment_slots.to_vec(),
            pending_move: None,
            active_sort: None,
            owner_dw_id,
            item_protection_enabled: None,
            item_protection_unlocked: false,
            item_protection_retries: None,
            pending_item_protection: None,
            last_item_protection_outcome: None,
        });
        self.item_session_epoch = self.item_session_epoch.wrapping_add(1);
        self.shop_catalog = shop_catalog;
        self.equip_shop_catalog = equip_shop_catalog;
        self.equip_recycle_table = equip_recycle_table;
        self.enhance_catalog = Some(enhance_catalog);
        self.ib_shop_catalog = ib_shop_catalog;
        self.string_resources = StringResourceTable::from_vfs_optional(vfs);
        self.configure_pet_templates_from_vfs(vfs);
        self.configure_social_tables_from_vfs(vfs);
        self.configure_guild_totem_catalog_from_vfs(vfs);
        self.configure_progression(vfs);
        self.clear_queued_item_packets();
        Ok(())
    }

    pub fn configure_progression(&mut self, vfs: &jx2_vfs::Vfs) {
        self.fair_catalog = FairCatalog::from_vfs_optional(vfs);
        self.charm_catalog = CharmCatalog::from_vfs_optional(vfs);
    }

    pub fn configure_progression_catalogs(
        &mut self,
        fair_catalog: FairCatalog,
        charm_catalog: CharmCatalog,
    ) {
        self.fair_catalog = fair_catalog;
        self.charm_catalog = charm_catalog;
    }

    #[must_use]
    pub fn momentum(&self) -> u32 {
        self.sim.world.local_momentum()
    }

    #[must_use]
    pub fn meridian_view(&self) -> jx2_world::MeridianState {
        self.sim.world.local_meridian()
    }

    #[must_use]
    pub fn collection_slot(&self, slot: u8) -> Option<&[u8]> {
        self.sim.world.collection_slot(slot)
    }

    #[must_use]
    pub fn fair_view(&self) -> FairView {
        let state = self.sim.world.local_fair();
        let (fair_table_rows, fair_star_table_rows) = self.fair_catalog.row_counts();
        FairView {
            level_row: self.fair_catalog.level_row(state.level),
            star_row: self.fair_catalog.star_row(state.star),
            state,
            fair_table_rows,
            fair_star_table_rows,
        }
    }

    #[must_use]
    pub fn charm_view(&self) -> CharmView {
        let state = self.sim.world.local_charm_state();
        let (level_table_rows, rank_table_rows) = self.charm_catalog.row_counts();
        CharmView {
            // `S2C 0xa4` `+0x19` (`state.rank`) is the single synced charm rank/level key
            // (`charm_level.txt` col 0 `Level`, `charm_rank.txt` col 0 `Type`).
            level_row: self.charm_catalog.level_row(state.rank),
            rank_row: self.charm_catalog.rank_row(state.rank),
            state,
            level_table_rows,
            rank_table_rows,
        }
    }

    /// Installs or replaces the merchant shop catalog (`\settings\buysell.txt` + `\settings\goods.txt`).
    pub fn configure_shop_catalog(&mut self, catalog: ShopCatalog) {
        self.shop_catalog = Some(catalog);
    }

    /// Returns the loaded merchant shop catalog when configured.
    #[must_use]
    pub fn shop_catalog(&self) -> Option<&ShopCatalog> {
        self.shop_catalog.as_ref()
    }

    /// Installs or replaces the `KUiEquipShop` catalog (`equip_shop*.txt`).
    pub fn configure_equip_shop_catalog(&mut self, catalog: EquipShopCatalog) {
        self.equip_shop_catalog = Some(catalog);
    }

    /// Returns the loaded `KUiEquipShop` catalog when configured.
    #[must_use]
    pub fn equip_shop_catalog(&self) -> Option<&EquipShopCatalog> {
        self.equip_shop_catalog.as_ref()
    }

    /// Installs or replaces the equipment recycle/split table (`equip_recycle*.txt`).
    pub fn configure_equip_recycle_table(&mut self, table: EquipRecycleTable) {
        self.equip_recycle_table = Some(table);
    }

    /// Returns the loaded equipment recycle/split table when configured (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §1 Claim 4).
    #[must_use]
    pub fn equip_recycle_table(&self) -> Option<&EquipRecycleTable> {
        self.equip_recycle_table.as_ref()
    }

    /// Installs or replaces the enhancement and Bagua suit catalog (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §2.1).
    pub fn configure_enhance_catalog(&mut self, catalog: EnhanceCatalog) {
        self.enhance_catalog = Some(catalog);
    }

    /// Returns the loaded enhancement and Bagua suit catalog when configured.
    #[must_use]
    pub fn enhance_catalog(&self) -> Option<&EnhanceCatalog> {
        self.enhance_catalog.as_ref()
    }

    /// Returns the local player's authoritative account IB Gold Coin balance (`S2C 0x34` `0x59`/`0x5a`).
    #[must_use]
    pub fn local_ib_gold_coin(&self) -> u32 {
        self.sim.world.local_ib_gold_coin()
    }

    /// Returns the local player's authoritative CollectionCoin balance (`S2C 0x34` `0x5b`/`0x5c`).
    #[must_use]
    pub fn local_collection_coin(&self) -> u32 {
        self.sim.world.local_collection_coin()
    }

    /// Installs or replaces the fallback static IBShop catalog (`\settings\item\ib.txt`).
    pub fn configure_ib_shop_catalog(&mut self, catalog: IbShopCatalog) {
        self.ib_shop_catalog = Some(catalog);
    }

    /// Returns the current server-synced IBShop state.
    #[must_use]
    pub const fn ib_shop_state(&self) -> &IbShopState {
        &self.ib_shop
    }

    /// Read-only projection of `KUiIbFrame` combining server-synced pages with optional fallback catalog.
    #[must_use]
    pub fn ib_shop_view(&self) -> IbShopView {
        self.ib_shop
            .project_view(self.ib_shop_catalog.as_ref(), self.inventory())
    }

    /// Evaluates active `vip_card.txt` card status from `KPlayerTask` `0x0ca4` (card ID)
    /// and `0x0ca5` (activation timestamp).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §4.1 & Addendum (2026-12-18).
    #[must_use]
    pub fn active_vip_card(&self, unix_now_secs: i64) -> Option<&VipCardEntry> {
        let card_id = u32::try_from(self.quest.task_value(VIP_CARD_ID_TASK_ID)).ok()?;
        let activate_time = i64::from(self.quest.task_value(VIP_CARD_ACTIVATE_TIME_TASK_ID));
        self.ib_shop_catalog
            .as_ref()?
            .active_vip_card(card_id, activate_time, unix_now_secs)
    }

    /// Returns `true` when the local player has an active `vip_card.txt` card (`0x004441a0`).
    #[must_use]
    pub fn has_active_vip_card(&self, unix_now_secs: i64) -> bool {
        self.active_vip_card(unix_now_secs).is_some()
    }

    /// Evaluates `KActivityCondition::Check` VIP card branch (`0x00429611..0x00429656`):
    /// active `vip_card.txt` card (`0x0ca4`/`0x0ca5`) OR monthly VIP task `0x0d28 == YYYYMM`.
    /// Production seam for `KActivityCondition::Check` / `ActCheckCondition` (`0x0057fe20`; Lua registration out of scope, 0 client PAK callers).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §4.1 & Addendum (2026-12-18).
    #[must_use]
    pub fn check_vip_card_condition(&self, unix_now_secs: i64) -> bool {
        self.has_active_vip_card(unix_now_secs)
            || is_monthly_vip_card_active(
                self.quest.task_value(VIP_CARD_MONTHLY_YM_TASK_ID),
                unix_now_secs,
            )
    }

    /// Opens the IBShop state on `sort` and queues `C2S 0x26/0x23` once if sorts are not yet synced.
    pub fn open_ib_shop(&mut self, sort: u8) {
        self.ib_shop.open(sort);
        if let Some(pkt) = self.ib_shop.request_sorts_if_needed() {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        }
    }

    /// Queues `C2S 0x26/0x21` for `(sort, page)` once if that page is not cached or in flight.
    pub fn request_ib_shop_page(&mut self, sort: u8, page: u8) {
        if let Some(pkt) = self.ib_shop.request_page_if_needed(sort, page) {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        }
    }

    /// Validates and queues one `C2S 0x55/0x00` packet per unit with `expected_price = item.want_count`.
    pub fn ib_shop_checkout(
        &mut self,
        sort: u8,
        page: u8,
        pos: u16,
        count: u32,
        unix_now_secs: i64,
    ) -> Result<Vec<C2sNotifyBig>, CoinShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(CoinShopError::Disconnected);
        }
        let packets = self.ib_shop.checkout(
            self.ib_shop_catalog.as_ref(),
            self.inventory(),
            self.silver.bag_silver(),
            self.local_ib_gold_coin(),
            unix_now_secs,
            sort,
            page,
            pos,
            count,
        )?;
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::Big(*pkt)));
        }
        Ok(packets)
    }

    /// Returns the confirmed inventory state when items have been configured.
    #[must_use]
    pub fn inventory(&self) -> Option<&jx2_item::InventoryState> {
        self.items.as_ref().map(|items| &items.inventory)
    }

    /// Returns confirmed account-level item protection (`0x00800000` flag from `S2C 0x32/0x2b`,
    /// `0x004e868c..0x004e89bd`; see `docs/evidence/bag-and-skill-screen-actions.md`).
    #[must_use]
    pub fn item_protection_enabled(&self) -> Option<bool> {
        self.items
            .as_ref()
            .and_then(|items| items.item_protection_enabled)
    }

    /// Returns whether session-verified item protection unlock (`0x02000000` flag) is active.
    #[must_use]
    pub fn item_protection_unlocked(&self) -> bool {
        self.items
            .as_ref()
            .is_some_and(|items| items.item_protection_unlocked)
    }

    /// Returns remaining item protection password retries (`player+0x87b8`) when synced.
    #[must_use]
    pub fn item_protection_retries(&self) -> Option<u8> {
        self.items
            .as_ref()
            .and_then(|items| items.item_protection_retries)
    }

    /// Returns the unresolved account-level item protection action, if one is in flight.
    #[must_use]
    pub fn pending_item_protection(&self) -> Option<ItemProtectionOp> {
        self.items
            .as_ref()
            .and_then(|items| items.pending_item_protection)
    }

    /// Returns the most recent resolved `S2C 0x32/0x2b` item protection outcome, if any.
    #[must_use]
    pub fn last_item_protection_outcome(&self) -> Option<ItemProtectionOutcome> {
        self.items
            .as_ref()
            .and_then(|items| items.last_item_protection_outcome)
    }

    /// Monotonic counter incremented when item session state resets or reconfigures.
    #[must_use]
    pub fn item_session_epoch(&self) -> u64 {
        self.item_session_epoch
    }

    /// Validates credentials at the session boundary and queues a `C2S 0x54` (`ItemLockOp`) request.
    pub fn request_item_protection(
        &mut self,
        request: ItemProtectionRequest<'_>,
    ) -> Result<(), ItemProtectionError> {
        let Some(items) = self.items.as_ref() else {
            return Err(ItemProtectionError::ItemsNotConfigured);
        };
        if items.pending_item_protection.is_some() {
            return Err(ItemProtectionError::RequestPending);
        }
        let (op, slot_a) = match request {
            ItemProtectionRequest::Enable {
                password,
                confirm_password,
            } => {
                let slot = encode_item_lock_password_slot(password)
                    .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
                if password != confirm_password {
                    return Err(ItemProtectionError::PasswordMismatch);
                }
                (ItemProtectionOp::Enable, slot)
            }
            ItemProtectionRequest::Unlock { password } => {
                let slot = encode_item_lock_password_slot(password)
                    .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
                (ItemProtectionOp::Unlock, slot)
            }
        };
        let pkt = C2sItemLockOp::new(op.wire_op(), slot_a, [0u8; 64])
            .expect("ItemProtectionOp::wire_op() is always <= MAX_OPERATION");
        let items = self.items.as_mut().expect("checked above");
        items.pending_item_protection = Some(op);
        items.last_item_protection_outcome = None;
        self.outbound_packets
            .push(ClientPacket::ItemLockOp(Box::new(pkt)));
        Ok(())
    }

    /// Returns the loaded item template catalog when items have been configured.
    #[must_use]
    pub fn item_catalog(&self) -> Option<&jx2_item::ItemCatalog> {
        self.items.as_ref().map(|items| &items.catalog)
    }

    /// Returns the loaded book appendix and level-up practice catalog when configured.
    #[must_use]
    pub fn book_appendix_catalog(&self) -> Option<&jx2_item::BookAppendixCatalog> {
        self.items.as_ref().map(|items| &items.book_appendices)
    }

    /// Returns the localized display name for `skill_id` when loaded and nonempty.
    #[must_use]
    pub fn skill_display_name(&self, skill_id: u16) -> Option<&str> {
        self.sim
            .world
            .skills
            .display_name(skill_id)
            .filter(|name| !name.is_empty())
    }

    /// Returns the local player's equip eligibility context when synced.
    #[must_use]
    pub fn local_equip_context(&self) -> Option<EquipEligibilityContext> {
        self.sim
            .world
            .local_equip_context()
            .map(|c| EquipEligibilityContext {
                level: c.level,
                reborn_count: c.reborn_count,
                equip_level_reduction: c.equip_level_reduction,
                sex: c.sex,
                figure: c.figure,
                route: c.route,
                allowed_weapon_mask: c.allowed_weapon_mask,
                pk_mode: c.pk_mode,
                slot_lock_mask: c.slot_lock_mask,
                faction_reputation: c.faction_reputation,
                task_6b3_state: c.task_6b3_state,
                costume_appearance_valid: c.costume_appearance_valid,
            })
    }

    /// Projects an equipped Main Book (`0x0b`) or Sub-Book (`0x09`) view for F5 (`0x0041f3de..0x0041f5e0`).
    #[must_use]
    pub fn equipped_book_view(&self, equip_slot: u8) -> Option<EquippedBookView> {
        let expected_detail = match equip_slot {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            _ => return None,
        };
        let items = self.items.as_ref()?;
        let eq = EquipmentView::new(&items.inventory, &items.equipment_slots);
        let placed = eq
            .equipped(EquipmentSlot::new(equip_slot))
            .filter(|p| p.item.key.genre == 0 && p.item.key.detail == expected_detail)?;
        let tpl = items.catalog.get(placed.item.key);
        let name = tpl
            .map(jx2_item::ItemTemplate::name)
            .filter(|n| !n.is_empty())
            .unwrap_or("Mật tịch")
            .to_owned();
        let icon = tpl
            .and_then(jx2_item::ItemTemplate::resource_path)
            .filter(|p| !p.is_empty())
            .map(<[u8]>::to_vec);
        let details = placed.item.details.as_ref().map(BookItemDetails::from_raw);
        let level = details.map_or(0, |d| d.level);
        let practice = details.map_or(0, |d| d.practice);
        let next_level_practice = items
            .book_appendices
            .next_level_practice(placed.item.key.particular, level);
        let book_skill_id = tpl
            .and_then(jx2_item::ItemTemplate::miji_skill_id)
            .and_then(|id| u16::try_from(id).ok())
            .unwrap_or(0);
        let book_skill_level = if book_skill_id > 0 {
            self.effective_skill_level(book_skill_id)
                .unwrap_or(0)
                .min(u16::from(u8::MAX)) as u8
        } else {
            0
        };
        let sub_book_article = tpl
            .and_then(jx2_item::ItemTemplate::sub_book_article)
            .map(str::to_owned);
        // S2C 0x34 tag 0x70 (0x0050a1be) writes attr 0x18a (state_add_book_attribute_value).
        // See docs/evidence/server-driven-ui-and-s2c-multiplexers.md §5.
        let bonus_0x18a = self
            .sim
            .world
            .local_player
            .and_then(|local_npc| self.sim.world.entity_attr(local_npc, 0x18a))
            .unwrap_or(0);
        let appendices = resolve_book_appendices(
            &placed.item,
            &items.catalog,
            &items.book_appendices,
            bonus_0x18a,
        );
        Some(EquippedBookView {
            name,
            icon,
            level,
            practice,
            next_level_practice,
            book_skill_id,
            book_skill_level,
            sub_book_article,
            appendices,
        })
    }

    /// Returns a read-only equipment view over the configured inventory and slots.
    #[must_use]
    pub fn equipment_view(&self) -> Option<jx2_item::EquipmentView<'_, '_>> {
        self.items
            .as_ref()
            .map(|items| EquipmentView::new(&items.inventory, &items.equipment_slots))
    }

    /// Evaluates live client equip eligibility (`KItemList::CanEquip`, `0x004fe960`).
    #[must_use]
    pub fn evaluate_equip_requirements(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
    ) -> EquipRequirements {
        self.evaluate_equip_requirements_detailed(item_id, slot).0
    }

    /// Evaluates live client equip eligibility with an optional rejection reason.
    #[must_use]
    pub fn evaluate_equip_requirements_detailed(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
    ) -> (EquipRequirements, Option<EquipRejectionReason>) {
        let Some(items) = self.items.as_ref() else {
            return (EquipRequirements::Unknown, None);
        };
        let Some(placed) = items.inventory.item(item_id) else {
            return (EquipRequirements::Unknown, None);
        };
        let equip_view = EquipmentView::new(&items.inventory, &items.equipment_slots);
        let ctx = self.local_equip_context();
        let prereq_skills = if slot == EquipmentSlot::new(0x09) {
            self.derive_effective_skill_roster(false)
        } else {
            self.effective_skill_roster()
        };
        let skills = WorldEquipSkillLookup {
            skills: &self.sim.world.skills,
            local_skills: &prereq_skills,
        };
        evaluate_equip_requirements_detailed(
            &placed.item,
            &items.catalog,
            slot,
            &equip_view,
            ctx.as_ref(),
            Some(&skills),
        )
    }

    /// Derives the local player's effective skill roster from authoritative learned skills plus
    /// eligible equipped Main Book (`0x0b`) and Sub-Book (`0x09`) grants.
    /// See `docs/evidence/book-skill-activation-and-max-level.md`.
    #[must_use]
    pub fn effective_skill_roster(&self) -> jx2_combat::LocalSkillRoster {
        self.derive_effective_skill_roster(true)
    }

    /// Returns the effective level for `skill_id` across learned skills and eligible equipped books.
    #[must_use]
    pub fn effective_skill_level(&self, skill_id: u16) -> Option<u16> {
        self.effective_skill_roster().base_level(skill_id)
    }

    fn derive_effective_skill_roster(
        &self,
        include_sub_book: bool,
    ) -> jx2_combat::LocalSkillRoster {
        let mut roster = self.sim.world.local_skills.clone();
        let Some(items) = self.items.as_ref() else {
            return roster;
        };
        let Some(ctx) = self.local_equip_context() else {
            return roster;
        };
        let equip_view = EquipmentView::new(&items.inventory, &items.equipment_slots);
        self.apply_equipped_book_slot_grant(
            &mut roster,
            items,
            &equip_view,
            &ctx,
            EquipmentSlot::new(0x0b),
        );
        if include_sub_book {
            self.apply_equipped_book_slot_grant(
                &mut roster,
                items,
                &equip_view,
                &ctx,
                EquipmentSlot::new(0x09),
            );
        }
        roster
    }

    fn apply_equipped_book_slot_grant(
        &self,
        roster: &mut jx2_combat::LocalSkillRoster,
        items: &ItemSession,
        equip_view: &EquipmentView<'_, '_>,
        ctx: &EquipEligibilityContext,
        slot: EquipmentSlot,
    ) {
        let expected_detail = match slot.index() {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            _ => return,
        };
        let Some(placed) = equip_view
            .equipped(slot)
            .filter(|p| p.item.key.genre == 0 && p.item.key.detail == expected_detail)
        else {
            return;
        };
        let Some(template) = items.catalog.get(placed.item.key) else {
            return;
        };
        let Some(details) = placed.item.details.as_ref().map(BookItemDetails::from_raw) else {
            return;
        };
        let mastery = details.book_skill_level;
        if mastery == 0 {
            return;
        }
        let skills_lookup = WorldEquipSkillLookup {
            skills: &self.sim.world.skills,
            local_skills: roster,
        };
        let (req, _) = evaluate_equip_requirements_detailed(
            &placed.item,
            &items.catalog,
            slot,
            equip_view,
            Some(ctx),
            Some(&skills_lookup),
        );
        if req != EquipRequirements::Met {
            return;
        }
        let player_route = i32::from(ctx.route as i8);
        if let Some(primary_id) = template
            .miji_skill_id()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|&id| id > 0)
        {
            self.apply_book_skill_grant(roster, primary_id, mastery, player_route, true);
        }
        if let Some(secondary_id) = template
            .miji_secondary_skill_id()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|&id| id > 0)
        {
            self.apply_book_skill_grant(roster, secondary_id, mastery, player_route, false);
        }
    }

    // Applies B4-B5 add, replace, route, and delta rules (`0x00571d00..0x00571f45`, `0x00519e70..0x0051a26e`).
    // See `docs/evidence/book-skill-activation-and-max-level.md`.
    fn apply_book_skill_grant(
        &self,
        roster: &mut jx2_combat::LocalSkillRoster,
        skill_id: u16,
        mastery: u8,
        player_route: i32,
        allow_style_delta: bool,
    ) {
        if mastery == 0 {
            return;
        }
        let Some(def) = self.sim.world.skills.get(skill_id) else {
            return;
        };
        if allow_style_delta && matches!(def.style1, 3 | 7) {
            if let Some(existing) = roster.base_level(skill_id) {
                let updated = i32::from(existing) + i32::from(mastery);
                if updated <= 0 {
                    roster.apply_learned_level(skill_id, 0);
                } else if updated <= def.max_expand_level {
                    if let Ok(lvl) = u16::try_from(updated) {
                        roster.apply_learned_level(skill_id, lvl);
                    }
                }
                return;
            }
        }
        if def.route > 0 && def.route != player_route {
            return;
        }
        if !self
            .sim
            .world
            .skills
            .is_valid_skill_level(skill_id, mastery)
        {
            return;
        }
        roster.apply_learned_level(skill_id, u16::from(mastery));
    }

    /// Projects the local player's server-confirmed stat allocation state, or `None` before `S2C 0x23`.
    #[must_use]
    pub fn local_stat_allocation_state(&self) -> Option<LocalStatAllocationState> {
        self.sim.world.local_stat_allocation_state()
    }

    /// Requests an authoritative stat resync (`C2S 0x26` subtype `0x0e`) unless dead/corpse.
    pub fn request_stat_resync(&mut self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                C2sNotify::stat_resync(),
            )));
        true
    }

    /// Dispatches `C2S 0x28` (`[Str, Dex, Eng, Vit, Ins]`) followed by `C2S 0x26/0x0e` resync.
    ///
    /// Never mutates confirmed stats locally; awaits `S2C 0x34` confirmation.
    pub fn request_add_property(&mut self, deltas: [i16; 5]) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        if deltas.iter().any(|&d| d < 0) || deltas.iter().all(|&d| d == 0) {
            return false;
        }
        let Ok(pkt) =
            C2sPlayerAddProperty::new(deltas[0], deltas[1], deltas[2], deltas[3], deltas[4])
        else {
            return false;
        };
        self.outbound_packets
            .push(ClientPacket::PlayerAddProperty(pkt));
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                C2sNotify::stat_resync(),
            )));
        true
    }

    /// Advances the monotonic session clock (`dt_ms` ms) for trade cooldowns, the news marquee, and opt-in automation.
    pub fn advance_clock_ms(&mut self, dt_ms: u64) {
        self.session_clock_ms = self.session_clock_ms.saturating_add(dt_ms);
        let _ = self.party.expire_stale_prompts(self.session_clock_ms);
        self.news_marquee.tick(self.session_clock_ms);
        self.step_automation();
    }

    /// Returns the current opt-in QoL automation configuration.
    #[must_use]
    pub fn automation_config(&self) -> &AutomationConfig {
        &self.automation_cfg
    }

    /// Returns mutable access to the opt-in QoL automation configuration.
    pub fn automation_config_mut(&mut self) -> &mut AutomationConfig {
        &mut self.automation_cfg
    }

    /// Takes and clears the latest automation outcome recorded by `step_automation`.
    #[must_use]
    pub fn take_automation_outcome(&mut self) -> AutomationOutcome {
        std::mem::take(&mut self.last_automation_outcome)
    }

    /// Returns the local player's authoritative absolute vitals (`S2C 0x23` + `S2C 0x34` tags `0x10..=0x19`).
    #[must_use]
    pub fn local_vitals(&self) -> Option<jx2_world::LocalVitalSync> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.vital_sync)
    }

    /// Returns the local player's authoritative `(mana, max_mana)` when both have been synced.
    #[must_use]
    pub fn local_mana_values(&self) -> Option<(i32, i32)> {
        let vitals = self.local_vitals()?;
        Some((vitals.mana?, vitals.max_mana?))
    }

    /// Returns the ground object ID currently queued for approach-then-pickup, if any.
    #[must_use]
    pub fn pending_pickup_obj_id(&self) -> Option<u32> {
        self.pending_pickup_obj_id
    }

    /// Requests picking up ground object `obj_id` (`0x00590000..0x0059015e`, `C2S 0x26/0x03`).
    pub fn request_pick_obj(&mut self, obj_id: u32) -> bool {
        if self.sim.world.local_player.is_none()
            || self.is_local_player_dead()
            || !self
                .sim
                .world
                .ground_objects
                .get(obj_id)
                .is_some_and(jx2_world::GroundObject::is_selectable)
        {
            return false;
        }
        self.pending_talk_npc_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.pending_pickup_obj_id = Some(obj_id);
        let _ = self.check_pending_obj_pickup();
        true
    }

    /// Requests picking up the nearest pickable ground object (`0x00641170 -> 0x0040bb63 -> 0x005900ef`, `C2S 0x26/0x03`).
    ///
    /// Queries `GroundObjectTable::find_nearest_pickable` (`0x00510d8f`) and delegates to [`Self::request_pick_obj`].
    pub fn request_pick_nearest_obj(&mut self) -> bool {
        let Some(local_mps) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .filter(|ent| !matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse))
            .map(|ent| {
                let pos = ent.mps_pos();
                (pos.x, pos.y)
            })
        else {
            return false;
        };
        let Some(obj_id) = self
            .sim
            .world
            .ground_objects
            .find_nearest_pickable(local_mps, i32::from(u16::MAX))
            .map(|obj| obj.obj_id)
        else {
            return false;
        };
        self.request_pick_obj(obj_id)
    }

    fn step_automation(&mut self) {
        if !self.automation_cfg.enabled
            || self.is_local_player_dead()
            || self.local_player_stall_state().is_some_and(|s| s != 0)
            || self.seller_stall.is_stalling()
            || matches!(self.trade.stage(), TradeStage::Active { .. })
            || self.is_bag_sort_active()
        {
            return;
        }

        let cooldown_ms = self
            .automation_cfg
            .potion_cooldown_ms
            .max(MIN_POTION_COOLDOWN_MS);
        let mut cooldown_ready = self
            .last_auto_potion_ms
            .is_none_or(|prev| self.session_clock_ms.saturating_sub(prev) >= cooldown_ms);
        let local_life_pct = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.life_percent);
        if self.automation_cfg.hp_threshold_pct > 0
            && cooldown_ready
            && local_life_pct.is_some_and(|hp| hp < self.automation_cfg.hp_threshold_pct)
        {
            if let Some(item_id) = self.find_auto_hp_potion_item_id() {
                if self.request_use_bag_item(item_id) {
                    self.last_auto_potion_ms = Some(self.session_clock_ms);
                    self.last_automation_outcome.used_potion_item_id = Some(item_id);
                    cooldown_ready = false;
                }
            }
        }

        if self.automation_cfg.mp_threshold_pct > 0 && cooldown_ready {
            let below_mp_threshold = self
                .local_mana_values()
                .filter(|&(_, max_mana)| max_mana > 0)
                .is_some_and(|(mana, max_mana)| {
                    let mp_pct = (i64::from(mana.max(0)) * 100) / i64::from(max_mana);
                    mp_pct < i64::from(self.automation_cfg.mp_threshold_pct)
                });
            if below_mp_threshold {
                if let Some(item_id) = self.find_auto_mp_potion_item_id() {
                    if self.request_use_bag_item(item_id) {
                        self.last_auto_potion_ms = Some(self.session_clock_ms);
                        self.last_automation_outcome.used_potion_item_id = Some(item_id);
                    }
                }
            }
        }

        if self.automation_cfg.auto_target_hostile && self.automation_cfg.auto_target_radius_mps > 0
        {
            if let Some((local_key, local_pos)) = self
                .sim
                .world
                .local_player
                .and_then(|key| self.sim.world.get(key).map(|ent| (key, ent.mps_pos())))
            {
                let radius = i64::from(self.automation_cfg.auto_target_radius_mps);
                let max_dist_sq = radius.saturating_mul(radius);
                let needs_target = match self
                    .sim
                    .world
                    .selected_entity()
                    .and_then(|key| self.sim.world.get(key))
                {
                    None => true,
                    Some(ent) => {
                        if matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse) {
                            true
                        } else {
                            let pos = ent.mps_pos();
                            let dx = i64::from(pos.x) - i64::from(local_pos.x);
                            let dy = i64::from(pos.y) - i64::from(local_pos.y);
                            dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
                                > max_dist_sq
                        }
                    }
                };
                if needs_target {
                    let relation_ctx = RelationContext {
                        viewer_peace: Some(false),
                        target_peace: Some(false),
                        team_shortcut: None,
                    };
                    let best_dw_id = self
                        .sim
                        .world
                        .active_entities()
                        .into_iter()
                        .filter(|&(key, ent)| {
                            key != local_key
                                && matches!(ent.kind, NpcKind::Monster | NpcKind::MonsterLow)
                                && !matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse)
                        })
                        .filter_map(|(key, ent)| {
                            let pos = ent.mps_pos();
                            let dx = i64::from(pos.x) - i64::from(local_pos.x);
                            let dy = i64::from(pos.y) - i64::from(local_pos.y);
                            let dist_sq =
                                dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
                            if dist_sq > max_dist_sq {
                                return None;
                            }
                            let relation = self.sim.world.evaluate_relation(
                                Some(local_key),
                                Some(key),
                                &relation_ctx,
                            );
                            (relation == RelationOutcome::Raw(RelationRaw(0x8)))
                                .then_some((dist_sq, ent.dw_id))
                        })
                        .min()
                        .map(|(_, dw_id)| dw_id);

                    if let Some(best_dw_id) = best_dw_id {
                        if self.sim.world.select_entity_by_dw_id(best_dw_id) {
                            self.last_automation_outcome.selected_target_dw_id = Some(best_dw_id);
                        }
                    }
                }
            }
        }

        // See docs/evidence/quest-triggers-and-bounty-automation-contract.md §6.
        let Some((local_dw_id, local_mps)) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|ent| {
                let pos = ent.mps_pos();
                (ent.dw_id, (pos.x, pos.y))
            })
        else {
            return;
        };

        let buff_active = self
            .sim
            .world
            .local_statuses
            .is_active(self.automation_cfg.auto_buff_skill_id);
        if let Some(skill_id) = evaluate_auto_buff(
            &self.automation_cfg,
            self.session_clock_ms,
            self.last_auto_buff_ms,
            buff_active,
            false,
        ) {
            // Gate on self-targetable non-leap skills so `TargetType == 1` hostile skills
            // (rewritten to `GroundMps` in `validate_cast`) cannot emit attack spam.
            let is_self_buff = self
                .sim
                .world
                .skills
                .combat_row(skill_id)
                .is_some_and(|r| (r.valid_object & 0x2) != 0)
                && self
                    .sim
                    .world
                    .skills
                    .get(skill_id)
                    .is_some_and(|d| !matches!(d.skill_type, 7 | 14));
            if is_self_buff
                && matches!(
                    self.request_cast(skill_id, CastTarget::Entity(local_dw_id)),
                    CastDecision::Admitted(_)
                )
            {
                self.last_auto_buff_ms = Some(self.session_clock_ms);
                self.last_automation_outcome.cast_buff_skill_id = Some(skill_id);
            }
        }

        if self.automation_cfg.auto_pickup_enabled && self.automation_cfg.auto_pickup_radius_mps > 0
        {
            let candidates: Vec<(u32, (i32, i32))> = self
                .sim
                .world
                .ground_objects
                .iter()
                .filter(|obj| obj.is_pickable())
                .map(|obj| (obj.obj_id, (obj.mps_x, obj.mps_y)))
                .collect();
            if let Some(obj_id) = evaluate_auto_pickup(
                &self.automation_cfg,
                self.session_clock_ms,
                self.last_auto_pickup_ms,
                local_mps,
                &candidates,
                self.pending_pickup_obj_id.is_some(),
            ) {
                if self.request_pick_obj(obj_id) {
                    self.last_auto_pickup_ms = Some(self.session_clock_ms);
                    self.last_automation_outcome.picked_obj_id = Some(obj_id);
                }
            }
        }
    }

    fn is_auto_hp_potion(placed: &jx2_item::PlacedItem, catalog: &jx2_item::ItemCatalog) -> bool {
        placed.location.room == ROOM_BAG
            && placed.item.key.genre == 1
            && placed.item.key.detail == 0
            && placed
                .item
                .details
                .as_ref()
                .is_none_or(|d| (d.fields[0x04] & 0x80) == 0)
            && catalog
                .get(placed.item.key)
                .is_some_and(jx2_item::ItemTemplate::restores_life)
    }

    fn find_auto_hp_potion_item_id(&self) -> Option<u32> {
        let session = self.items.as_ref()?;
        if let Some(entry) = self.quickbar.get(
            self.automation_cfg.hp_quickbar_page,
            self.automation_cfg.hp_quickbar_slot,
        ) {
            if entry.entry_type == 5 {
                if let Ok(item_id) = u32::try_from(entry.entry_id) {
                    if session
                        .inventory
                        .item(item_id)
                        .is_some_and(|placed| Self::is_auto_hp_potion(placed, &session.catalog))
                    {
                        return Some(item_id);
                    }
                }
            }
        }
        let bag = session.inventory.room_view(ROOM_BAG)?;
        bag.cells
            .into_iter()
            .flatten()
            .filter(|placed| Self::is_auto_hp_potion(placed, &session.catalog))
            .min_by_key(|placed| (placed.location.y, placed.location.x, placed.item.id))
            .map(|placed| placed.item.id)
    }

    fn is_auto_mp_potion(placed: &jx2_item::PlacedItem, catalog: &jx2_item::ItemCatalog) -> bool {
        placed.location.room == ROOM_BAG
            && placed.item.key.genre == 1
            && placed.item.key.detail == 0
            && placed
                .item
                .details
                .as_ref()
                .is_none_or(|d| (d.fields[0x04] & 0x80) == 0)
            && catalog
                .get(placed.item.key)
                .is_some_and(jx2_item::ItemTemplate::restores_mana)
    }

    fn find_auto_mp_potion_item_id(&self) -> Option<u32> {
        let session = self.items.as_ref()?;
        if let Some(entry) = self.quickbar.get(
            self.automation_cfg.mp_quickbar_page,
            self.automation_cfg.mp_quickbar_slot,
        ) {
            if entry.entry_type == 5 {
                if let Ok(item_id) = u32::try_from(entry.entry_id) {
                    if session
                        .inventory
                        .item(item_id)
                        .is_some_and(|placed| Self::is_auto_mp_potion(placed, &session.catalog))
                    {
                        return Some(item_id);
                    }
                }
            }
        }
        let bag = session.inventory.room_view(ROOM_BAG)?;
        bag.cells
            .into_iter()
            .flatten()
            .filter(|placed| Self::is_auto_mp_potion(placed, &session.catalog))
            .min_by_key(|placed| (placed.location.y, placed.location.x, placed.item.id))
            .map(|placed| placed.item.id)
    }

    /// Returns the authoritative copper-denominated silver ledger (Bag Room `2` & Storage Room `3`).
    #[must_use]
    pub fn silver_ledger(&self) -> &SilverLedger {
        &self.silver
    }

    /// Returns whether incoming trade invites are auto-declined (`[player+0x5300]`).
    #[must_use]
    pub fn trade_auto_reject(&self) -> bool {
        self.trade.auto_reject()
    }

    /// Sets whether incoming trade invites are auto-declined (`[player+0x5300]`).
    pub fn set_trade_auto_reject(&mut self, reject: bool) {
        self.trade.set_auto_reject(reject);
    }

    /// Read-only projection of two-player trade state, Room `5`/`6` items, silver, and 6s timer.
    #[must_use]
    pub fn trade_view(&self) -> TradePanelView {
        self.trade.project_view(
            self.inventory(),
            self.silver.bag_silver(),
            self.session_clock_ms,
        )
    }

    /// Sends a trade invitation (`C2S 0x34`) to `target_dw_id`.
    pub fn request_trade(&mut self, target_dw_id: u32) -> Result<C2sTradeApplyStart, TradeError> {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return Err(TradeError::Disconnected);
        };
        let is_busy = self.is_local_player_trade_busy();
        let pkt = self
            .trade
            .begin_invite(local_dw_id, target_dw_id, is_busy)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::ApplyStart(pkt)));
        Ok(pkt)
    }

    /// Accepts or declines a pending trade invitation (`C2S 0x35`).
    pub fn reply_trade(&mut self, accept: bool) -> Result<C2sTradeReplyStart, TradeError> {
        if self.local_player_dw_id().is_none() {
            return Err(TradeError::Disconnected);
        }
        let is_busy = self.is_local_player_trade_busy();
        let pkt = self.trade.reply_invite(accept, is_busy)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(pkt)));
        Ok(pkt)
    }

    /// Offers a Bag (Room `2`) item onto Trade Room `5` at `(dst_x, dst_y)` (`C2S 0x36`).
    pub fn trade_put_item(
        &mut self,
        bag_x: u8,
        bag_y: u8,
        dst_x: u8,
        dst_y: u8,
    ) -> Result<C2sTradePutItem, TradeError> {
        self.trade.ensure_editable()?;
        let session = self.items.as_ref().ok_or(TradeError::ItemsNotConfigured)?;
        let bag_view = session
            .inventory
            .room_view(ROOM_BAG)
            .ok_or(TradeError::ItemsNotConfigured)?;
        let trade_view = session
            .inventory
            .room_view(ROOM_TRADE_SELF)
            .ok_or(TradeError::ItemsNotConfigured)?;
        if bag_x >= bag_view.width
            || bag_y >= bag_view.height
            || dst_x >= trade_view.width
            || dst_y >= trade_view.height
        {
            return Err(TradeError::InvalidLocation);
        }
        let bag_idx = usize::from(bag_y) * usize::from(bag_view.width) + usize::from(bag_x);
        let placed = bag_view
            .cells
            .get(bag_idx)
            .copied()
            .flatten()
            .ok_or(TradeError::ItemNotFound)?;
        let trade_idx = usize::from(dst_y) * usize::from(trade_view.width) + usize::from(dst_x);
        if trade_view.cells.get(trade_idx).copied().flatten().is_some() {
            return Err(TradeError::SlotOccupied);
        }
        self.trade.add_self_offer(placed.item.id, dst_x, dst_y)?;
        let pkt = C2sTradePutItem::new(ROOM_BAG, bag_x, bag_y, dst_x, dst_y);
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::PutItem(pkt)));
        Ok(pkt)
    }

    /// Removes a previously offered item at `(trade_x, trade_y)` in Room `5` (`C2S 0x37`).
    pub fn trade_get_item(
        &mut self,
        trade_x: u8,
        trade_y: u8,
    ) -> Result<C2sTradeGetItem, TradeError> {
        let pkt = self.trade.remove_self_offer(trade_x, trade_y)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::GetItem(pkt)));
        Ok(pkt)
    }

    /// Updates offered copper-denominated silver (`0 <= amount <= bag_silver`, `C2S 0x38`).
    pub fn trade_set_silver(
        &mut self,
        amount_copper: i32,
    ) -> Result<C2sTradeMoneySync, TradeError> {
        let pkt = self
            .trade
            .set_self_silver(amount_copper, self.silver.bag_silver())?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::MoneySync(pkt)));
        Ok(pkt)
    }

    /// Sets optional self Yinpiao and special-currency trade balance caps (`U-1`;
    /// `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 4).
    pub fn trade_set_extra_currency_balances(
        &mut self,
        high_yinpiao: Option<i32>,
        low_yinpiao: Option<i32>,
        special_currency: Option<i32>,
    ) {
        self.trade
            .set_extra_currency_balances(high_yinpiao, low_yinpiao, special_currency);
    }

    /// Updates offered high Yinpiao and queues `C2S 0x26` sub `0x18` (`cli 0x00552b40`).
    pub fn trade_set_high_yinpiao(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_high_yinpiao(amount)?;
        let pkt = C2sNotify::new(0x18, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Updates offered low Yinpiao and queues `C2S 0x26` sub `0x19` (`cli 0x00552bc0`).
    pub fn trade_set_low_yinpiao(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_low_yinpiao(amount)?;
        let pkt = C2sNotify::new(0x19, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Updates offered special trade currency and queues `C2S 0x26` sub `0x2e` (`cli 0x00552c40`).
    pub fn trade_set_special_currency(&mut self, amount: i32) -> Result<C2sNotify, TradeError> {
        let validated = self.trade.set_self_special_currency(amount)?;
        let pkt = C2sNotify::new(0x2e, validated as u32);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Latches local trade lock and queues `C2S 0x39(1)` (no server self-echo).
    pub fn trade_lock(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.latch_lock()?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Confirms trade once both players are locked and the 6,000 ms cooldown has elapsed (`C2S 0x39(2)`).
    pub fn trade_confirm(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.latch_confirm(self.session_clock_ms)?;
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Cancels the active trade (`C2S 0x39(0)`), resets trade state, and clears Rooms `5`/`6`.
    pub fn trade_cancel(&mut self) -> Result<C2sTradeStateChange, TradeError> {
        let pkt = self.trade.cancel()?;
        self.clear_trade_rooms();
        self.outbound_packets
            .push(ClientPacket::Trade(C2sTradeCmd::StateChange(pkt)));
        Ok(pkt)
    }

    /// Read-only projection of seller stall state, Room `7` items, banner, and marked prices.
    #[must_use]
    pub fn seller_stall_view(&self) -> SellerStallView {
        let player_name = self.local_player_name().unwrap_or_default();
        self.seller_stall
            .project_view(self.inventory(), player_name)
    }

    /// Read-only projection of buyer stall inspection state, Room `9` items, banner, and notices.
    #[must_use]
    pub fn buyer_stall_view(&self) -> BuyerStallView {
        let world_banner = self
            .buyer_stall
            .watched_seller_dw_id()
            .and_then(|id| self.sim.world.entity_stall_banner(id));
        self.buyer_stall
            .project_view(self.inventory(), self.silver.bag_silver(), world_banner)
    }

    /// Returns the idle buyer stall notice without projecting Room `9` items.
    #[must_use]
    pub fn buyer_stall_idle_notice(&self) -> Option<&str> {
        self.buyer_stall.idle_notice()
    }

    /// Opens seller stall preparation (`Closed` -> `Preparing`), initializing default `"Cửa hiệu <PlayerName>"` when empty.
    pub fn stall_open_manage(&mut self) {
        let player_name = self.local_player_name().unwrap_or_default().to_owned();
        self.seller_stall.open_preparing(&player_name);
    }

    /// Closes seller stall preparation UI without altering an open stall.
    pub fn stall_close_manage(&mut self) {
        self.seller_stall.close_preparing();
    }

    /// Sets seller stall banner (`C2S 0x41`, UTF-8 -> 32-B TCVN3 on wire).
    pub fn stall_set_banner(
        &mut self,
        banner_utf8: &str,
    ) -> Result<C2sStallSetSellAdv, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let pkt = self.seller_stall.set_banner(banner_utf8)?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellAdv(pkt.clone()));
        Ok(pkt)
    }

    /// Marks copper-denominated prices on Room `7` items (`C2S 0x42`, split into `<= 7`-item frames).
    pub fn stall_mark_prices(
        &mut self,
        entries: &[(u32, u32)],
    ) -> Result<Vec<C2sStallMarkPrice>, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        if self.seller_stall.is_stalling() {
            return Err(StallError::StallOpen);
        }
        if entries.is_empty() {
            return Err(StallError::EmptyPriceBatch);
        }
        {
            let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
            for &(item_id, price) in entries {
                let Some(placed) = session.inventory.item(item_id) else {
                    return Err(StallError::ItemNotInStall);
                };
                if placed.location.room != ROOM_STALL_SELL {
                    return Err(StallError::ItemNotInStall);
                }
                if price == 0 || price > MAX_SILVER_COPPER as u32 {
                    return Err(StallError::InvalidPrice);
                }
            }
        }
        let batches = self.seller_stall.mark_prices_batches(entries)?;
        for &(item_id, price) in entries {
            self.set_room7_item_stall_price(item_id, price);
        }
        for batch in &batches {
            self.outbound_packets
                .push(ClientPacket::StallMarkPrice(batch.clone()));
        }
        Ok(batches)
    }

    /// Validates seller open pre-checks and queues `C2S 0x43(1)` (`StallSetSellState`).
    pub fn stall_open(&mut self) -> Result<C2sStallSetSellState, StallError> {
        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(StallError::Disconnected);
        };
        let is_alive = !matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse);
        let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
        let room7 = session
            .inventory
            .room_view(ROOM_STALL_SELL)
            .ok_or(StallError::ItemsNotConfigured)?;
        let room7_item_ids: Vec<u32> = room7
            .cells
            .into_iter()
            .flatten()
            .map(|placed| placed.item.id)
            .collect();
        let trade_idle = matches!(self.trade.stage(), TradeStage::Idle);
        let pkt = self
            .seller_stall
            .validate_open(&room7_item_ids, trade_idle, is_alive)?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellState(pkt));
        Ok(pkt)
    }

    /// Queues `C2S 0x43(0)` (`StallSetSellState`) to close the local player's open stall.
    pub fn stall_close(&mut self) -> Result<C2sStallSetSellState, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let pkt = self.seller_stall.close()?;
        self.outbound_packets
            .push(ClientPacket::StallSetSellState(pkt));
        Ok(pkt)
    }

    /// Inspects a stalling player (`C2S 0x44`), clearing Room `9` and entering `Fetching`.
    pub fn stall_inspect(&mut self, seller_dw_id: u32) -> Result<C2sStallViewStall, StallError> {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return Err(StallError::Disconnected);
        };
        if self.items.is_none() {
            return Err(StallError::ItemsNotConfigured);
        }
        let known_stall_state = self.sim.world.entity_stall_state(seller_dw_id);
        let pkt = self
            .buyer_stall
            .begin_inspect(local_dw_id, seller_dw_id, known_stall_state)?;
        self.clear_buyer_stall_room();
        self.outbound_packets
            .push(ClientPacket::StallViewStall(pkt));
        Ok(pkt)
    }

    /// Buys a Room `9` item at its displayed `stall_price` (`C2S 0x45`) without mutating Bag or Silver locally.
    pub fn stall_buy(&mut self, item_id: u32) -> Result<C2sStallBuy, StallError> {
        if self.local_player_dw_id().is_none() {
            return Err(StallError::Disconnected);
        }
        let expected_price = {
            let session = self.items.as_ref().ok_or(StallError::ItemsNotConfigured)?;
            let placed = session
                .inventory
                .item(item_id)
                .ok_or(StallError::BuyerItemNotFound)?;
            if placed.location.room != ROOM_STALL_BUY {
                return Err(StallError::BuyerItemNotFound);
            }
            placed.item.stall_price
        };
        let pkt = self
            .buyer_stall
            .begin_buy(item_id, expected_price, self.silver.bag_silver())?;
        self.outbound_packets.push(ClientPacket::StallBuy(pkt));
        Ok(pkt)
    }

    /// Closes the buyer stall window locally, clearing Room `9` and returning to `Idle`.
    pub fn stall_close_buyer(&mut self) {
        self.clear_buyer_stall_room();
        self.buyer_stall.close_local();
    }

    /// Read-only projection of `KUiStoreBox` open state, lock flags, pages, silver, and active page items.
    #[must_use]
    pub fn storage_panel_view(&self) -> StoragePanelView {
        self.storage.project_view(self.inventory(), &self.silver)
    }

    /// Closes `KUiStoreBox` locally with no C2S close packet (`z_unpacked.exe 0x006fd820`).
    pub fn close_storage_local(&mut self) {
        self.storage.close_local();
    }

    /// Switches active storage page (`0 <= page < unlocked_pages`).
    pub fn set_storage_active_page(&mut self, page: u8) -> bool {
        self.storage.set_active_page(page)
    }

    /// Updates unlocked storage pages, clamped to `2..=10` pending `U-1`.
    pub fn set_storage_unlocked_pages(&mut self, pages: u8) {
        self.storage.set_unlocked_pages(pages);
    }

    /// Moves an item involving `ROOM_STORAGE` (`3`) when storage is open and within unlocked pages (`y < unlocked_pages * 7`).
    pub fn storage_move_item(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> Result<(), StorageError> {
        self.storage.validate_open()?;
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        if placed.location.room == ROOM_STORAGE {
            self.storage
                .validate_storage_coord(placed.location.x, placed.location.y)?;
        }
        if target.room == ROOM_STORAGE {
            self.storage.validate_storage_coord(target.x, target.y)?;
        }
        if self.request_item_move(item_id, target, requirements) {
            Ok(())
        } else {
            Err(StorageError::InvalidMove)
        }
    }

    /// Opens the guild storage box locally (`ROOM_GUILD_BOX = 19`, 5×12) with no C2S packet.
    pub fn open_guild_box_local(&mut self) {
        self.guild_box_open = true;
    }

    /// Closes the guild storage box locally (`ROOM_GUILD_BOX = 19`) with no C2S packet.
    pub fn close_guild_box_local(&mut self) {
        self.guild_box_open = false;
    }

    /// Returns whether the guild storage box (`ROOM_GUILD_BOX = 19`) is currently open locally.
    #[must_use]
    pub const fn is_guild_box_open(&self) -> bool {
        self.guild_box_open
    }

    /// Moves an item involving `ROOM_GUILD_BOX` (`19`, 5×12) while the guild box is open over `C2S 0x25` (`C2sPlayerMoveItem`).
    pub fn guild_box_move_item(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> Result<(), StorageError> {
        if !self.guild_box_open {
            return Err(StorageError::NotOpen);
        }
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        let src = placed.location;
        if src.room != ROOM_GUILD_BOX && target.room != ROOM_GUILD_BOX {
            return Err(StorageError::InvalidLocation);
        }
        let guild_room = session
            .inventory
            .room_view(ROOM_GUILD_BOX)
            .ok_or(StorageError::InvalidLocation)?;
        if (src.room == ROOM_GUILD_BOX && (src.x >= guild_room.width || src.y >= guild_room.height))
            || (target.room == ROOM_GUILD_BOX
                && (target.x >= guild_room.width || target.y >= guild_room.height))
        {
            return Err(StorageError::InvalidLocation);
        }
        if self.request_item_move(item_id, target, requirements) {
            Ok(())
        } else {
            Err(StorageError::InvalidMove)
        }
    }

    /// Splits a stack in `ROOM_STORAGE` (`3`) or `ROOM_BAG` (`2`) when storage is open (`C2S 0x40`).
    pub fn storage_split_item(
        &mut self,
        item_id: u32,
        split_count: u16,
    ) -> Result<(), StorageError> {
        self.storage.validate_open()?;
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        if placed.location.room == ROOM_STORAGE {
            self.storage
                .validate_storage_coord(placed.location.x, placed.location.y)?;
        }
        if self.request_item_split(item_id, split_count) {
            Ok(())
        } else {
            Err(StorageError::InvalidSplit)
        }
    }

    /// Deposits or withdraws copper-denominated silver between Bag (`2`) and Storage (`3`) (`C2S 0x3b`).
    pub fn storage_exchange_silver(
        &mut self,
        src_room: u8,
        dst_room: u8,
        amount: i32,
    ) -> Result<C2sExchangeMoney, StorageError> {
        if self.local_player_dw_id().is_none() {
            return Err(StorageError::Disconnected);
        }
        let pkt =
            self.storage
                .validate_exchange_silver(&self.silver, src_room, dst_room, amount)?;
        self.outbound_packets.push(ClientPacket::ExchangeMoney(pkt));
        Ok(pkt)
    }

    /// Validates and queues a `C2S 0x3c` (`BoxOperation`) request.
    pub fn storage_box_operation(
        &mut self,
        request: StorageBoxRequest<'_>,
    ) -> Result<C2sBoxOperation, StorageError> {
        if self.local_player_dw_id().is_none() {
            return Err(StorageError::Disconnected);
        }
        let pkt = request.to_packet()?;
        self.outbound_packets
            .push(ClientPacket::BoxOperation(Box::new(pkt)));
        Ok(pkt)
    }

    /// Returns `true` when `KUiShop` is currently open without projecting a view snapshot.
    #[must_use]
    pub const fn is_merchant_shop_open(&self) -> bool {
        self.shop.is_open()
    }

    /// Read-only projection of `KUiShop` open state, `price_rate`-scaled entries, and `U-3` coin guard.
    #[must_use]
    pub fn merchant_shop_view(&self) -> MerchantShopView {
        self.shop.project_view(
            self.shop_catalog.as_ref(),
            self.item_catalog(),
            self.silver.bag_silver(),
        )
    }

    /// Closes `KUiShop` locally with no C2S close packet (`z_unpacked.exe 0x006fa940`).
    pub fn close_shop_local(&mut self) {
        self.shop.close_local();
    }

    /// Returns `true` when `KUiEquipShop` is currently open without projecting a view snapshot.
    #[must_use]
    pub const fn is_equip_shop_open(&self) -> bool {
        self.equip_shop.is_open()
    }

    /// Read-only projection of `KUiEquipShop` (`S2C 0x7a DoScript` -> `C2S 0x55/0x03`).
    #[must_use]
    pub fn equip_shop_view(&self) -> EquipShopView {
        self.equip_shop
            .project_view(self.equip_shop_catalog.as_ref(), self.item_catalog())
    }

    /// Closes `KUiEquipShop` locally with no C2S close packet.
    pub fn close_equip_shop_local(&mut self) {
        self.equip_shop.close_local();
    }

    pub fn offline_trade_view(&self) -> OfflineTradeView {
        OfflineTradeView {
            is_open: self.offline_trade.is_open,
            items: self.offline_trade.items.clone(),
            pending_s2c_sync: self.offline_trade.pending_s2c_sync,
        }
    }

    /// Legacy `OpenWindow` (`0x006b9a8a`): local-only init, 0 C2S packets.
    pub fn open_offline_trade_local(&mut self) {
        self.offline_trade = OfflineTradeState {
            is_open: true,
            items: Vec::new(),
            pending_s2c_sync: false,
        };
    }

    /// Legacy `CloseWindow` (`0x006b8bae`, `sub=0`): local-only reset, 0 C2S packets.
    pub fn offline_trade_reset_local(&mut self) {
        self.offline_trade = OfflineTradeState::default();
    }

    /// Legacy `sub=1` (`0x006b92ac`): emits 6-byte `C2S 0x26` (`Notify`) sub-cmd `0x39`.
    pub fn offline_trade_add_item(&mut self, item_id: u32) -> bool {
        if !self.offline_trade.is_open
            || item_id == 0
            || self.offline_trade.items.contains(&item_id)
        {
            return false;
        }
        self.offline_trade.items.push(item_id);
        self.offline_trade.pending_s2c_sync = true;
        self.send_notify_envelope(C2sNotifyEnvelope::standard(0x39, item_id));
        true
    }

    /// Legacy `sub=2` (`0x006b91cb`): validates presence and emits `C2S 0x26` sub-cmd `0x3a`.
    pub fn offline_trade_remove_item(&mut self, item_id: u32) -> bool {
        if !self.offline_trade.is_open || item_id == 0 {
            return false;
        }
        let Some(pos) = self
            .offline_trade
            .items
            .iter()
            .position(|&id| id == item_id)
        else {
            return false;
        };
        self.offline_trade.items.remove(pos);
        self.offline_trade.pending_s2c_sync = true;
        self.send_notify_envelope(C2sNotifyEnvelope::standard(0x3a, item_id));
        true
    }

    /// Drains queued `S2C 0x28` `msg_type 6/7` and `DoScript` audio events (public API for `FEAT-15` / `jx2-screens` audio wiring).
    pub fn drain_audio_effects(&mut self) -> Vec<ShowChatAudioEvent> {
        self.pending_audio_effects.drain(..).collect()
    }

    /// Drains queued non-`EquipShop` `S2C 0x28/08` `DoScriptAction`s (consumed by `TASK-15-31-01` in `host.rs`).
    pub fn drain_do_script_actions(&mut self) -> Vec<DoScriptAction> {
        self.pending_do_script_actions.drain(..).collect()
    }

    fn apply_do_script(&mut self, script: &str) {
        let Some(action) = parse_do_script_command(script) else {
            return;
        };
        match action {
            DoScriptAction::OpenEquipShop { shop_id, title } => {
                self.npc_dialog.clear_all();
                self.shop.close_local();
                self.storage.close_local();
                self.equip_shop.open(shop_id, title);
            }
            DoScriptAction::PlaySound { sound_id } => {
                self.pending_audio_effects
                    .push_back(ShowChatAudioEvent::PlaySound { path: sound_id });
            }
            DoScriptAction::SystemMessage { text } => {
                let clean = strip_color_tags(&text);
                if !clean.trim().is_empty() {
                    self.chat.push_system_message(clean);
                }
            }
            other => {
                self.pending_do_script_actions.push_back(other);
            }
        }
    }

    /// Switches active `KUiEquipShop` page (`0 <= page < page_count`).
    pub fn set_equip_shop_page(&mut self, page: usize) -> bool {
        let total_items = self
            .equip_shop_catalog
            .as_ref()
            .map_or(0, |cat| cat.shop_goods(self.equip_shop.shop_id()).len());
        self.equip_shop.set_page(page, total_items)
    }

    /// Updates `KUiEquipShop` page capacity (`page_size > 0`) and resets to page 0.
    pub fn set_equip_shop_page_size(&mut self, page_size: usize) -> bool {
        self.equip_shop.set_page_size(page_size)
    }

    /// Validates and queues a 10-byte `C2S 0x55` sub `0x03` (`EquipShop` exchange) packet.
    pub fn equip_shop_exchange(
        &mut self,
        good_id: u32,
        exchange_id: u16,
        count: u16,
    ) -> Result<C2sNotifyBig, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        let pkt = self.equip_shop.validate_exchange(
            self.equip_shop_catalog.as_ref(),
            good_id,
            exchange_id,
            count,
        )?;
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Big(pkt)));
        Ok(pkt)
    }

    /// Switches active merchant shop page (`0 <= page < page_count`).
    pub fn set_shop_active_page(&mut self, page: usize) -> bool {
        let total_items = self
            .shop_catalog
            .as_ref()
            .and_then(|cat| cat.shop_items(self.shop.shop_id()))
            .map_or(0, |items| items.len());
        self.shop.set_active_page(page, total_items)
    }

    /// Updates merchant shop page capacity (`page_size > 0`) and resets to page 0.
    pub fn set_shop_page_size(&mut self, page_size: usize) -> bool {
        self.shop.set_page_size(page_size)
    }

    /// Sets the active shop tax rate (`TxtCess`) in permille (e.g. `50` = `5.0%`).
    pub fn set_shop_cess_permille(&mut self, cess_permille: u16) {
        self.shop.set_cess_permille(cess_permille);
    }

    /// Estimates the silver payout and tax breakdown for selling bag item `item_id`.
    #[must_use]
    pub fn shop_sell_quote(&self, item_id: u32) -> Option<SellQuote> {
        let session = self.items.as_ref()?;
        let placed = session.inventory.item(item_id)?;
        if placed.location.room != ROOM_BAG {
            return Some(SellQuote {
                gross_copper: 0,
                tax_copper: 0,
                net_copper: 0,
                is_coin_override: false,
                sellable: false,
            });
        }
        let base_price = self
            .item_catalog()
            .and_then(|cat| cat.get(placed.item.key))
            .and_then(|tpl| tpl.price())
            .map_or(0, |p| u32::try_from(p.max(0)).unwrap_or(0));
        let (cur_dur, max_dur) = placed.item.details.as_ref().map_or((0, 0), |d| {
            (
                u16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]]),
                u16::from_le_bytes([d.fields[0x1a], d.fields[0x1b]]),
            )
        });
        let skip_durability_and_half = placed.item.key.genre != 0;
        let mut quote = estimate_sell_price(
            base_price,
            0,
            false,
            skip_durability_and_half,
            false,
            cur_dur,
            max_dur,
            self.shop.cess_permille(),
        );
        if skip_durability_and_half {
            let stack_count = u32::from(
                placed
                    .item
                    .quantity()
                    .map_or_else(|| cur_dur.max(1), NonZeroU16::get),
            );
            quote.gross_copper = quote.gross_copper.saturating_mul(stack_count);
            quote.tax_copper = quote.tax_copper.saturating_mul(stack_count);
            quote.net_copper = quote.net_copper.saturating_mul(stack_count);
        }
        Some(quote)
    }

    /// Buys `count` (`1..=1000`) of slot `buy_idx` (`C2S 0x27`) from the open shop after checking
    /// bag coins (`(2,1,198)`) or the scaled silver price, depending on the item's currency.
    /// See `docs/evidence/economy-shop-trade-stall-storage-offline-parity.md` §1 Claim 1.
    pub fn shop_buy(&mut self, buy_idx: u8, count: u16) -> Result<C2sPlayerBuyCmd, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        let coin_balance = count_default_bag_coins(self.items.as_ref().map(|s| &s.inventory));
        let pkt = self
            .shop
            .validate_buy_with_coin(
                self.shop_catalog.as_ref(),
                self.silver.bag_silver(),
                coin_balance,
                buy_idx,
                count,
            )
            .map_err(|err| match err {
                CoinShopError::Disconnected => ShopError::Disconnected,
                CoinShopError::ItemsNotConfigured => ShopError::ItemsNotConfigured,
                CoinShopError::CatalogNotConfigured => ShopError::CatalogNotConfigured,
                CoinShopError::NotOpen => ShopError::NotOpen,
                CoinShopError::InvalidCount => ShopError::InvalidCount,
                CoinShopError::ItemNotFound => ShopError::ItemNotFound,
                CoinShopError::InsufficientSilver => ShopError::InsufficientSilver,
                CoinShopError::InsufficientCoins => ShopError::InsufficientCoins,
                CoinShopError::Expired | CoinShopError::InsufficientYinpiao => unreachable!(
                    "IBShop-only CoinShopError variant cannot be returned by MerchantShopState::validate_buy_with_coin"
                ),
            })?;
        self.outbound_packets.push(ClientPacket::PlayerBuyCmd(pkt));
        Ok(pkt)
    }

    /// Sells a Bag (`ROOM_BAG`) item to the active merchant (`C2S 0x26 sub 0x04`).
    pub fn shop_sell(&mut self, item_id: u32) -> Result<C2sSellItem, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        self.shop.validate_open()?;
        let session = self.items.as_ref().ok_or(ShopError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(ShopError::ItemNotFound)?;
        if placed.location.room != ROOM_BAG {
            return Err(ShopError::ItemNotSellable);
        }
        let pkt = C2sSellItem::new(item_id);
        self.outbound_packets.push(ClientPacket::SellItem(pkt));
        Ok(pkt)
    }

    /// Repairs an item at `(room, x, y)` using normal or special mode (`C2S 0x26 sub 0x0c/0x10/0x11/0x12`).
    pub fn shop_repair(
        &mut self,
        room: u8,
        x: u8,
        y: u8,
        mode: ShopRepairMode,
    ) -> Result<C2sRepairItem, ShopError> {
        if self.local_player_dw_id().is_none() {
            return Err(ShopError::Disconnected);
        }
        self.shop.validate_open()?;
        let session = self.items.as_ref().ok_or(ShopError::ItemsNotConfigured)?;
        let pkt = mode.to_packet(room, x, y)?;
        let view = session
            .inventory
            .room_view(room)
            .ok_or(ShopError::InvalidLocation)?;
        if x >= view.width || y >= view.height {
            return Err(ShopError::InvalidLocation);
        }
        let idx = usize::from(y) * usize::from(view.width) + usize::from(x);
        let placed = view
            .cells
            .get(idx)
            .and_then(|cell| cell.as_ref())
            .ok_or(ShopError::ItemNotFound)?;
        let (cur_dur, max_dur) = placed.item.details.as_ref().map_or((0, 0), |d| {
            (
                u16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]]),
                u16::from_le_bytes([d.fields[0x1a], d.fields[0x1b]]),
            )
        });
        if !can_repair_item(cur_dur, max_dur) {
            return Err(ShopError::ItemNotRepairable);
        }
        self.outbound_packets.push(ClientPacket::RepairItem(pkt));
        Ok(pkt)
    }

    /// Initiates dialogue with a non-hostile/dialog NPC (`C2S 0x23 cmd = 4`, `< 1024` MPS).
    ///
    /// Returns `Ok(true)` if `C2S 0x23` was queued immediately, or `Ok(false)` if auto-approach
    /// toward the NPC was started (`pending_talk_npc_id` armed until Euclidean distance `< 1024` MPS).
    pub fn request_talk_to_npc(&mut self, npc_dw_id: u32) -> Result<bool, String> {
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_entity = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?;
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return Err("local player cannot talk while dead".to_owned());
        }
        let local_pos = local_entity.mps_pos();
        let local_move_blocked = local_entity.doing.blocks_client_move()
            || local_entity.immobilize_root
            || (local_entity.attr_c2 & 1) != 0;

        let target_key = self
            .sim
            .world
            .get_by_dw_id(npc_dw_id)
            .ok_or_else(|| format!("target NPC {npc_dw_id} not found"))?;
        if target_key == local_key {
            return Err("cannot talk to local player".to_owned());
        }
        let target_entity = self
            .sim
            .world
            .get(target_key)
            .ok_or_else(|| format!("target NPC {npc_dw_id} not found"))?;
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return Err(format!("target NPC {npc_dw_id} is dead"));
        }
        if matches!(
            target_entity.kind,
            NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
        ) {
            return Err(format!(
                "target entity {npc_dw_id} is not a dialog NPC ({:?})",
                target_entity.kind
            ));
        }
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        let relation =
            self.sim
                .world
                .evaluate_relation(Some(local_key), Some(target_key), &relation_ctx);
        if matches!(relation, RelationOutcome::Raw(RelationRaw(0x8))) {
            return Err(format!("target NPC {npc_dw_id} is hostile"));
        }
        let target_pos = target_entity.mps_pos();

        if is_within_npc_talk_range((local_pos.x, local_pos.y), (target_pos.x, target_pos.y)) {
            self.pending_talk_npc_id = None;
            self.pending_pickup_obj_id = None;
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                self.cancel_automove();
            }
            self.outbound_packets
                .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                    npc_dw_id,
                )));
            self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
            return Ok(true);
        }

        if local_move_blocked {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            return Err("local player movement is currently blocked".to_owned());
        }

        if self.has_active_cross_map_plan() {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
        }
        let started = if self.sim.world.obstacle_grid.is_some() {
            self.request_automove_internal((target_pos.x, target_pos.y), false)
                .map_err(|err| err.to_string())?
        } else {
            self.issue_move_command((target_pos.x, target_pos.y), false)
        };
        if !started {
            return Err("failed to start auto-approach toward target NPC".to_owned());
        }
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.pending_talk_npc_id = Some(npc_dw_id);
        Ok(false)
    }

    /// Returns the NPC `dw_id` currently being auto-approached for dialogue, if any.
    #[must_use]
    pub fn pending_talk_npc_id(&self) -> Option<u32> {
        self.pending_talk_npc_id
    }

    /// Read-only view of the active NPC `Say` or `Talk` dialogue.
    #[must_use]
    pub fn npc_dialog_view(&self) -> Option<ActiveNpcDialogView> {
        self.npc_dialog.view()
    }

    /// Read-only portrait SPR path of the active NPC `Talk` dialogue, if any.
    #[must_use]
    pub fn npc_dialog_talk_portrait_spr(&self) -> Option<&str> {
        self.npc_dialog.talk_portrait_spr()
    }

    /// Read-only speaker NPC ID of the active NPC `Talk` dialogue, if any.
    #[must_use]
    pub fn npc_dialog_talk_speaker_npc_id(&self) -> Option<u32> {
        self.npc_dialog.talk_speaker_npc_id()
    }

    /// Read-only view of an active `S2C 0x7c` countdown choice prompt (`KUiCountDown`).
    #[must_use]
    pub fn countdown_dialog_view(&self) -> Option<&CountDownDialogView> {
        self.npc_dialog.countdown_view()
    }

    /// Returns remaining milliseconds for an active `S2C 0x7c` countdown dialog.
    #[must_use]
    pub fn countdown_dialog_remaining_ms(&self) -> Option<u64> {
        self.npc_dialog.remaining_ms()
    }

    /// Advances the active `S2C 0x7c` `KUiCountDown` timer by `dt_ms`; closes locally on expiry with 0 C2S bytes.
    pub fn tick_countdown_dialog(&mut self, dt_ms: u64) -> bool {
        self.npc_dialog.tick_countdown(dt_ms)
    }

    /// Confirms an active `S2C 0x7c` countdown choice (`1 = FirstBtn`, `0 = BtnClose`), queuing `C2S 0x53` once.
    pub fn confirm_countdown_choice(&mut self, choice: u8) -> bool {
        let Some(pkt) = self.npc_dialog.confirm_countdown_choice(choice) else {
            return false;
        };
        self.countdown_tick_ms_rem = 0;
        self.queue_client_packet(pkt);
        true
    }

    /// Cancels an active `S2C 0x7c` countdown dialog locally with 0 C2S bytes (public API for `TASK-15-34-01`).
    pub fn cancel_countdown_dialog(&mut self) {
        self.countdown_tick_ms_rem = 0;
        self.npc_dialog.cancel_countdown_local();
    }

    /// Opens a client-side extended `Say` dialogue (`is_ext = 1`, emits `C2S 0x65` on confirm).
    #[allow(clippy::too_many_arguments)]
    pub fn open_extended_say_dialog(
        &mut self,
        speaker_npc_id: Option<u32>,
        portrait_spr: Option<String>,
        param1: u32,
        param2: u32,
        param3: u32,
        question: impl Into<String>,
        options: Vec<String>,
    ) {
        self.npc_dialog.open_say_extended(
            speaker_npc_id,
            portrait_spr,
            param1,
            param2,
            param3,
            question.into(),
            options,
        );
    }

    /// Moves the highlighted option index in an active `Say` dialogue (`VK_UP` / `VK_DOWN`).
    pub fn npc_dialog_move_selection(&mut self, delta: isize) -> Option<usize> {
        self.npc_dialog.move_selection(delta)
    }

    /// Sets the first visible option row of the active `Say` dialogue (`KUiMsgSel` scroll).
    pub fn npc_dialog_set_scroll_row(&mut self, row: usize) -> Option<usize> {
        self.npc_dialog.set_scroll_row(row)
    }

    /// Confirms option `index` in an active `Say` dialogue, queuing and returning `C2S 0x55/0x01` or `C2S 0x65`.
    pub fn npc_dialog_confirm_option(&mut self, index: usize) -> Option<ClientPacket> {
        let pkt = self.npc_dialog.confirm_option(index)?;
        tracing::info!(index, opcode = pkt.opcode(), "NPC dialog option confirmed");
        match &pkt {
            ClientPacket::PlayerSelectResult(select) => {
                self.send_player_select_result(select.clone())
            }
            _ => self.outbound_packets.push(pkt.clone()),
        }
        Some(pkt)
    }

    /// Advances an active `Talk` dialogue by one page, or closes on the final page
    /// (queuing one-shot `C2S 0x55/0x01` when `b_callback == 1`).
    pub fn npc_dialog_advance_talk(&mut self) -> bool {
        let (still_open, callback_pkt) = self.npc_dialog.advance_talk_packet();
        if let Some(pkt) = callback_pkt {
            self.outbound_packets.push(pkt);
        }
        still_open
    }

    /// Closes active NPC dialogue locally without emitting any C2S packet (`0x0070c290`).
    pub fn close_npc_dialog_local(&mut self) {
        self.npc_dialog.close_local();
    }

    /// Read-only view of an active `S2C 0x6c` string/number input prompt (`KUiGetString`).
    #[must_use]
    pub fn common_input_view(&self) -> Option<&CommonInputView> {
        self.common_input.as_ref()
    }

    /// Validates and submits a string answer (`C2S 0x4c`) for an active `StringPrompt`.
    pub fn submit_common_input_string(
        &mut self,
        text: &str,
    ) -> Result<C2sCommonInputString, String> {
        let Some(CommonInputView::StringPrompt {
            min_len,
            max_len,
            callback_id,
            ..
        }) = self.common_input.as_ref()
        else {
            return Err("no active string input prompt".to_owned());
        };
        let encoded_len = jx2_data::utf8_to_tcvn3(text).len();
        if encoded_len < *min_len
            || encoded_len > *max_len
            || encoded_len > C2sCommonInputString::MAX_TEXT_BYTES
        {
            return Err(format!(
                "input length {encoded_len} out of bounds [{min_len}, {max_len}]"
            ));
        }
        let pkt = C2sCommonInputString::new(*callback_id, text);
        self.common_input = None;
        self.outbound_packets
            .push(ClientPacket::CommonInputString(pkt.clone()));
        Ok(pkt)
    }

    /// Clamps `value` to `[min_val, max_val]` and submits a numeric answer (`C2S 0x4d`).
    pub fn submit_common_input_number(
        &mut self,
        value: i32,
    ) -> Result<C2sCommonInputNumber, String> {
        let Some(CommonInputView::NumberPrompt {
            min_val,
            max_val,
            callback_id,
            ..
        }) = self.common_input.as_ref()
        else {
            return Err("no active number input prompt".to_owned());
        };
        let clamped = value.clamp(*min_val, *max_val);
        let pkt = C2sCommonInputNumber::new(*callback_id, clamped);
        self.common_input = None;
        self.outbound_packets
            .push(ClientPacket::CommonInputNumber(pkt));
        Ok(pkt)
    }

    /// Cancels an active `KUiGetString` input prompt locally with 0 C2S packets (`0x0072db50`).
    pub fn cancel_common_input_local(&mut self) {
        self.common_input = None;
    }

    /// Loads the quest catalog, client and quest triggers, and quest/activity tables from VFS.
    pub fn attach_quest_catalog_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        let quest_catalog = jx2_quest::QuestCatalog::from_vfs(vfs)?;
        let client_triggers = jx2_quest::ClientTriggerTable::from_vfs(vfs)?;
        let quest_triggers = jx2_quest::QuestTriggerTables::from_vfs(vfs)?;
        let quest_config_tables = jx2_quest::QuestConfigTables::from_vfs(vfs)?;
        self.quest_catalog = quest_catalog;
        self.client_triggers = client_triggers;
        self.quest_triggers = quest_triggers;
        self.quest_config_tables = quest_config_tables;
        self.sync_npc_quest_markers();
        Ok(())
    }

    /// Loads the five `\settings\trigger\*.txt` tables used by the legacy loader at `0x004bb180`.
    pub fn configure_quest_triggers_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        self.quest_triggers = jx2_quest::QuestTriggerTables::from_vfs(vfs)?;
        Ok(())
    }

    /// Loads the quest and activity configuration tables for `TASK-15-44-01..04`.
    pub fn configure_quest_config_tables_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_quest::QuestCatalogError> {
        self.quest_config_tables = jx2_quest::QuestConfigTables::from_vfs(vfs)?;
        Ok(())
    }

    #[must_use]
    pub fn quest_triggers(&self) -> &jx2_quest::QuestTriggerTables {
        &self.quest_triggers
    }

    #[must_use]
    pub fn monthly_goals(&self) -> &jx2_quest::MonthlyGoalTable {
        &self.quest_config_tables.monthly_goals
    }

    #[must_use]
    pub fn activity_interface_conditions(&self) -> &jx2_quest::ActivityConditionTable {
        &self.quest_config_tables.activity_conditions
    }

    #[must_use]
    pub fn pop_tables(&self) -> &jx2_quest::PopTable {
        &self.quest_config_tables.pop
    }

    #[must_use]
    pub fn large_msg_info(&self) -> &jx2_quest::LargeMsgTable {
        &self.quest_config_tables.large_msg
    }

    /// Installs a pre-parsed `ClientTriggerTable` and recomputes world NPC quest markers.
    pub fn attach_client_triggers(&mut self, table: jx2_quest::ClientTriggerTable) {
        self.client_triggers = table;
        self.sync_npc_quest_markers();
    }

    #[must_use]
    pub fn client_triggers(&self) -> &jx2_quest::ClientTriggerTable {
        &self.client_triggers
    }

    /// Projects local player thresholds consumed by `client_trigger.txt` evaluation.
    #[must_use]
    pub fn player_trigger_context(&self) -> jx2_quest::PlayerTriggerContext {
        let Some(local) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return jx2_quest::PlayerTriggerContext::default();
        };
        let reputation = self
            .sim
            .world
            .local_equip_context()
            .and_then(|ctx| ctx.faction_reputation)
            .unwrap_or(0);
        jx2_quest::PlayerTriggerContext {
            level: i32::from(local.level),
            reputation,
            exp: i64::try_from(local.player_normal_sync_mirror.experience).unwrap_or(i64::MAX),
            money: i64::from(self.silver.bag_silver().max(0)),
        }
    }

    /// Recomputes overhead quest markers on world NPCs from `ClientTriggerTable` + `QuestStore`.
    pub fn sync_npc_quest_markers(&mut self) {
        if self.client_triggers.is_empty() || self.sim.world.local_player.is_none() {
            self.sim.world.sync_npc_quest_markers(|_| None);
            return;
        }
        let player_ctx = self.player_trigger_context();
        let triggers = &self.client_triggers;
        let quest = &self.quest;
        self.sim.world.sync_npc_quest_markers(|npc_name| {
            triggers
                .evaluate_npc(npc_name, quest, &player_ctx)
                .map(|marker| match marker {
                    jx2_quest::NpcQuestMarker::Accept => jx2_world::NpcQuestMarker::Accept,
                    jx2_quest::NpcQuestMarker::TurnIn => jx2_world::NpcQuestMarker::TurnIn,
                })
        });
    }

    /// Read-only F11 quest-log snapshot.
    #[must_use]
    pub fn quest_log_view(&self) -> jx2_quest::QuestLogView {
        self.quest.project(&self.quest_catalog)
    }

    /// Projects the available local player state for `gtask_condition.txt` evaluation.
    #[must_use]
    pub fn player_condition_context(&self) -> jx2_quest::PlayerConditionContext {
        let mut ctx = jx2_quest::PlayerConditionContext::default();
        if let Some(local) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        {
            ctx.level = i32::from(local.level);
            ctx.exp = i64::try_from(local.player_normal_sync_mirror.experience).unwrap_or(i64::MAX);
        }
        if let Some(equip_ctx) = self.sim.world.local_equip_context() {
            ctx.reborn_count = i32::from(equip_ctx.reborn_count.unwrap_or(0));
            ctx.sex = i32::from(equip_ctx.sex);
            ctx.route_id = i32::from(equip_ctx.route);
        }
        ctx.money = i64::from(self.silver.bag_silver().max(0));
        if let Some(view) = self
            .items
            .as_ref()
            .and_then(|items| items.inventory.room_view(ROOM_BAG))
        {
            let mut seen_ids = HashSet::new();
            for placed in view.cells.iter().flatten() {
                if !seen_ids.insert(placed.item.id) {
                    continue;
                }
                let key = placed.item.key;
                let quantity = i32::from(placed.item.quantity().map_or(1, NonZeroU16::get));
                let count = ctx
                    .item_counts
                    .entry((
                        i32::from(key.genre),
                        i32::from(key.detail),
                        i32::from(key.particular),
                    ))
                    .or_default();
                *count = count.saturating_add(quantity);
            }
        }
        ctx
    }

    #[must_use]
    pub fn acceptable_quests_view(&self) -> jx2_quest::QuestTaskCanView {
        self.quest.project_acceptable_quests_with_context(
            &self.quest_catalog,
            &self.player_condition_context(),
        )
    }

    /// Enforces the task ID, access code, and client-modify rules from `taskid_status.txt`.
    pub fn set_task_value_checked(
        &mut self,
        task_id: u32,
        value: i32,
        access_code: i32,
        is_client_request: bool,
    ) -> jx2_quest::TaskWriteResult {
        let result = self.quest.set_task_value_checked(
            &self.quest_catalog,
            task_id,
            value,
            access_code,
            is_client_request,
        );
        if matches!(result, jx2_quest::TaskWriteResult::Applied { .. }) {
            if task_id == 0x602 {
                self.sim.world.set_local_task_0x602(value);
            }
            self.sync_npc_quest_markers();
        }
        result
    }

    pub fn clear_task_values_by_period(&mut self, period: jx2_quest::TaskClearPeriod) -> usize {
        let cleared = self.quest.clear_by_period(&self.quest_catalog, period);
        if cleared > 0 {
            self.sync_npc_quest_markers();
        }
        cleared
    }

    pub fn apply_task_recycle_version(&mut self, current_version: i32) -> usize {
        let cleared = self
            .quest
            .apply_recycle_version(&self.quest_catalog, current_version);
        if cleared > 0 {
            self.sync_npc_quest_markers();
        }
        cleared
    }

    #[must_use]
    pub fn gtask_finish_talk(&self, task_id: u16) -> &[String] {
        self.quest_catalog.gtask_finish_talk(task_id)
    }

    #[must_use]
    pub fn gtask_get_talk_pages(&self, task_id: u16) -> &[String] {
        self.quest_catalog.gtask_get_talk_pages(task_id)
    }

    #[must_use]
    pub fn quest_store(&self) -> &jx2_quest::QuestStore {
        &self.quest
    }

    pub fn quest_catalog_mut(&mut self) -> &mut jx2_quest::QuestCatalog {
        &mut self.quest_catalog
    }

    /// Validates `skill_id > 0` and active F5 route membership, then queues `C2S 0x26/0x07`
    /// without mutating local skill levels, EXP, or silver (`0x0050aab0`).
    pub fn request_learn_skill(&mut self, skill_id: u16) -> Result<C2sNotify, String> {
        if skill_id == 0 {
            return Err("invalid skill_id 0".to_owned());
        }
        let local = self
            .sim
            .world
            .local_equip_context()
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let branch_ids = self
            .sim
            .world
            .skills
            .branch_skill_ids(local.route)
            .ok_or_else(|| format!("no F5 skill tree loaded for route {}", local.route))?;
        if !branch_ids.contains(&skill_id) {
            return Err(format!(
                "skill {skill_id} does not belong to active F5 route {}",
                local.route
            ));
        }
        let pkt = C2sNotify::learn_skill(skill_id);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Returns all currently synced life-skill entries for F5 Tab 1 (`KUiLiveSkill`).
    #[must_use]
    pub fn life_skills(&self) -> &[LifeSkillEntry] {
        self.life_skills.entries()
    }

    /// Returns learned life-skill crafting recipe IDs (`S2C 0x69` / `0x6a`).
    #[must_use]
    pub fn life_skill_recipes(&self) -> &[u32] {
        self.life_skills.recipes()
    }

    /// Returns the full life-skill store.
    #[must_use]
    pub fn life_skill_store(&self) -> &LifeSkillStore {
        &self.life_skills
    }

    /// Queues `C2S 0x26` sub `0x14` (`0x00508640`) to add practice points to an equipped Book (`0x0b`) or SubBook (`0x09`).
    pub fn request_book_add_point(
        &mut self,
        equip_slot: u8,
        target_slot: u8,
        amount: u16,
    ) -> Result<C2sNotify, String> {
        let expected_detail = match equip_slot {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            other => return Err(format!("invalid book equip slot {other:#x}")),
        };
        if amount == 0 {
            return Err("book add point amount must be > 0".to_owned());
        }
        let equipped = self
            .equipment_view()
            .and_then(|eq| eq.equipped(EquipmentSlot::new(equip_slot)))
            .filter(|placed| {
                placed.item.key.genre == 0 && placed.item.key.detail == expected_detail
            })
            .ok_or_else(|| format!("no book equipped in slot {equip_slot:#x}"))?;
        let book_level = equipped
            .item
            .details
            .as_ref()
            .map_or(0, |d| d.fields[4] & 0x7f);
        if book_level >= 100 {
            return Err("equipped book is already at max level".to_owned());
        }
        let pkt = C2sNotify::book_add_point(equip_slot, target_slot, amount);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Validates `can_cancel` and queues 6-byte `C2S 0x26` sub `0x33` (`KUiTaskCancel`, `0x0050bd80`).
    pub fn request_cancel_quest(&mut self, task_id: u16) -> Result<C2sNotify, String> {
        if task_id == 0 {
            return Err("invalid quest task_id 0".to_owned());
        }
        if !self.quest.is_gtask_active(task_id) {
            return Err(format!("quest {task_id} is not active"));
        }
        let Some(main) = self.quest_catalog.gtask_main(task_id) else {
            return Err(format!("quest {task_id} not found in gtask catalog"));
        };
        if !main.can_cancel {
            return Err(format!("quest {task_id} cannot be canceled"));
        }
        let pkt = C2sNotify::cancel_gtask(task_id);
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)));
        Ok(pkt)
    }

    /// Loads `\settings\PathFinder\WorldPathInfo.txt` and `WorldPathLimits.txt` from VFS.
    pub fn attach_world_path_from_vfs(
        &mut self,
        vfs: &jx2_vfs::Vfs,
    ) -> Result<(), jx2_data::DataError> {
        self.world_path = WorldPathGraph::from_vfs(vfs)?;
        Ok(())
    }

    /// Installs a pre-parsed [`WorldPathGraph`] for cross-map route planning.
    pub fn attach_world_path(&mut self, graph: WorldPathGraph) {
        self.world_path = graph;
    }

    /// Returns the loaded [`WorldPathGraph`].
    #[must_use]
    pub fn world_path(&self) -> &WorldPathGraph {
        &self.world_path
    }

    /// Returns `true` while a cross-map route plan, `WayOutNPC` approach/Say chain, or
    /// post-`SyncWorld` continuation is active.
    #[must_use]
    pub fn has_active_cross_map_plan(&self) -> bool {
        self.auto_move.cross_map_plan().is_some()
            || self.pending_wayout_sel_chain.is_some()
            || self.pending_wayout_npc.is_some()
            || self.pending_cross_map_resume.is_some()
    }

    /// Plans and executes same-map or cross-map auto-movement to `(dest_map_id, dest_mps)`.
    ///
    /// Delegates to same-map movement when `dest_map_id == current_map_id`; otherwise computes a
    /// `WorldPathGraph::plan_route` hop chain (`Trap`, `Npc`/`FactionNpc`, `Scroll`, `Rapid`) and
    /// launches hop 0 (`docs/evidence/quest-markers-and-crossmap-seam.md` §4).
    pub fn start_cross_map_auto_move(
        &mut self,
        dest_map_id: u16,
        dest_mps: (i32, i32),
    ) -> Result<(), String> {
        self.start_cross_map_auto_move_opt(dest_map_id, Some(dest_mps))
    }

    /// Plans and executes cross-map travel to `dest_map_id` without a final same-map walk on arrival.
    pub fn start_cross_map_auto_move_to_map(&mut self, dest_map_id: u16) -> Result<(), String> {
        self.start_cross_map_auto_move_opt(dest_map_id, None)
    }

    fn start_cross_map_auto_move_opt(
        &mut self,
        dest_map_id: u16,
        dest_mps: Option<(i32, i32)>,
    ) -> Result<(), String> {
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_entity = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?;
        let move_blocked = local_entity.doing.blocks_client_move()
            || local_entity.immobilize_root
            || (local_entity.attr_c2 & 1) != 0;
        let local_dw_id = local_entity.dw_id;
        if move_blocked {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            return Err("local player movement is currently blocked".to_owned());
        }
        let current_map_id = u16::try_from(self.sim.world.subworld.subworld_id)
            .map_err(|_| "current map ID out of u16 range".to_owned())?;

        if dest_map_id == current_map_id {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
            let Some(dest_mps) = dest_mps else {
                self.pending_chase_attack = None;
                self.follow_target_dw_id = None;
                return Ok(());
            };
            let started = if self.sim.world.obstacle_grid.is_some() {
                self.request_automove(dest_mps)
                    .map_err(|err| err.to_string())?
            } else {
                self.pending_chase_attack = None;
                self.follow_target_dw_id = None;
                self.issue_move_command(dest_mps, false)
            };
            return if started {
                Ok(())
            } else {
                Err("failed to start same-map auto-move".to_owned())
            };
        }

        let ctx = self.build_player_travel_context();
        let hops = self
            .world_path
            .plan_route(current_map_id, dest_map_id, &ctx)
            .ok_or_else(|| {
                format!("no eligible cross-map route from map {current_map_id} to {dest_map_id}")
            })?;
        if hops.is_empty() {
            return Err(format!(
                "empty cross-map route from map {current_map_id} to {dest_map_id}"
            ));
        }

        self.cancel_automove();
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.cross_map_owner_dw_id = Some(local_dw_id);
        self.auto_move.start_cross_map_plan(hops, dest_mps);
        if let Err(err) = self.begin_active_cross_map_hop() {
            self.cancel_automove();
            return Err(err);
        }
        Ok(())
    }

    /// Resolves a same-map or cross-map `<ActionPoint=NpcName,action>` target and starts auto-move.
    pub fn navigate_to_quest_action_point(
        &mut self,
        point: &jx2_quest::QuestActionPoint,
    ) -> Result<bool, String> {
        let target_name = jx2_quest::normalize_npc_name(&point.npc_name).to_lowercase();
        if target_name.is_empty() {
            return Err("quest action point has empty NPC name".to_owned());
        }
        let local_key = self
            .sim
            .world
            .local_player
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_pos = self
            .sim
            .world
            .get(local_key)
            .ok_or_else(|| "local player entity not found".to_owned())?
            .mps_pos();

        let (action_kind, explicit_target) = parse_action_point_target(&point.action);
        if let Some(target) = explicit_target {
            if u32::from(target.map_id) != self.sim.world.subworld.subworld_id {
                let dest_mps = target.mps.or_else(|| {
                    self.world_path
                        .find_npc_location_by(|name| {
                            jx2_quest::normalize_npc_name(name).to_lowercase() == target_name
                        })
                        .filter(|&(map_id, _)| map_id == target.map_id)
                        .map(|(_, cell)| world_path_cell_to_mps(cell))
                });
                self.start_cross_map_auto_move_opt(target.map_id, dest_mps)?;
                return Ok(false);
            }
        }

        let matched = self
            .sim
            .world
            .active_entities()
            .into_iter()
            .filter(|(key, entity)| {
                *key != local_key
                    && !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && jx2_quest::normalize_npc_name(&entity.name).to_lowercase() == target_name
            })
            .min_by_key(|(_, entity)| {
                let p = entity.mps_pos();
                let dx = i64::from(p.x - local_pos.x);
                let dy = i64::from(p.y - local_pos.y);
                dx * dx + dy * dy
            })
            .map(|(_, entity)| (entity.dw_id, entity.kind, entity.mps_pos()));

        let Some((npc_dw_id, npc_kind, target_pos)) = matched else {
            if let Some((dest_map_id, cell)) = self.world_path.find_npc_location_by(|name| {
                jx2_quest::normalize_npc_name(name).to_lowercase() == target_name
            }) {
                if u32::from(dest_map_id) != self.sim.world.subworld.subworld_id {
                    self.start_cross_map_auto_move(dest_map_id, world_path_cell_to_mps(cell))?;
                    return Ok(false);
                }
            }
            return Err(format!(
                "quest action point '{}' is not on current map {}",
                point.npc_name, self.sim.world.subworld.subworld_id
            ));
        };

        if action_kind.eq_ignore_ascii_case("talk")
            && !matches!(
                npc_kind,
                NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
            )
        {
            return self.request_talk_to_npc(npc_dw_id);
        }

        if self.sim.world.obstacle_grid.is_some() {
            self.request_automove((target_pos.x, target_pos.y))
                .map_err(|err| err.to_string())
        } else {
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                self.cancel_automove();
            }
            Ok(self.issue_move_command((target_pos.x, target_pos.y), false))
        }
    }

    /// Monotonic revision bumped whenever chat channels, messages, or recent whispers change.
    #[must_use]
    pub fn chat_revision(&self) -> u64 {
        self.chat.revision()
    }

    /// Read-only chat panel snapshot (subscribed channels and delivered history).
    #[must_use]
    pub fn chat_view(&self) -> jx2_social::ChatPanelView {
        self.chat.view()
    }

    /// Appends a client-originated system notice to the chat log (visible via [`Self::chat_view`]).
    pub fn push_system_message(&mut self, text: impl Into<String>) {
        self.chat.push_system_message(text);
    }

    #[must_use]
    pub fn private_msg_mode(&self) -> bool {
        self.chat.private_msg_mode()
    }

    pub fn toggle_private_msg_mode(&mut self) -> bool {
        self.chat.toggle_private_msg_mode()
    }

    /// Appends a local-news marquee entry at the current session clock (`AddLocalNews`).
    /// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §3.
    pub fn push_local_news(&mut self, text: impl Into<String>) {
        self.news_marquee.push(text.into(), self.session_clock_ms);
    }

    /// Replaces `ChatStore` banned channel names from `ShortcutRegistry::banned_channels()`.
    pub fn set_banned_channels(&mut self, channels: &[String]) {
        self.chat.set_banned_channels(channels);
    }

    pub fn ban_chat_channel(&mut self, channel: &str) {
        self.chat.ban_channel(channel);
    }

    pub fn set_banned_chat_channels(&mut self, channels: &[String]) {
        self.chat.set_banned_channels(channels);
    }

    pub fn load_chat_sent_filter(&mut self, bytes: &[u8]) {
        self.chat.load_sent_filter(bytes);
    }

    pub fn load_chat_cost_table(&mut self, bytes: &[u8]) {
        self.chat.load_cost_table(bytes);
    }

    pub fn load_chat_channel_intervals(&mut self, bytes: &[u8]) {
        self.chat.load_channel_intervals(bytes);
    }

    #[must_use]
    pub fn social_summary(&self) -> jx2_social::SocialSummaryView {
        self.chat.social_summary(&self.friends, &self.mail)
    }

    #[must_use]
    pub fn mail_view(&self) -> jx2_social::MailPanelView {
        self.mail.view()
    }

    pub fn select_mail(&mut self, guid: Option<u64>) {
        self.mail.select_mail(guid);
    }

    pub fn prepare_mail_action(
        &mut self,
        req: &jx2_social::MailActionRequest,
    ) -> Result<(), jx2_social::MailActionError> {
        let actor_name = self.local_player_name().unwrap_or("").to_owned();
        let pkt = self.mail.prepare_client_packet(req, &actor_name)?;
        self.outbound_packets.push(pkt);
        Ok(())
    }

    /// Returns currently banned channel names stored on `ChatStore`.
    #[must_use]
    pub fn banned_channels(&self) -> &[String] {
        self.chat.banned_channels()
    }

    /// Returns whether `S2C 0x21` (`SyncEnd`) has been received in this session.
    #[must_use]
    pub fn sync_end_received(&self) -> bool {
        self.sync_end_received
    }

    /// Returns the most recently echoed `client_tick` from `S2C 0x20` (`SyncTime`), if any.
    #[must_use]
    pub fn last_sync_time_tick(&self) -> Option<u32> {
        self.last_sync_time_tick
    }

    /// Replaces the loaded `\settings\string_resource.txt` lookup table.
    pub fn set_string_resources(&mut self, table: StringResourceTable) {
        self.string_resources = table;
    }

    /// Read-only top-banner news marquee view at the current session clock.
    #[must_use]
    pub fn news_marquee_view(&self) -> Option<NewsMarqueeView> {
        self.news_marquee.view(self.session_clock_ms)
    }

    /// Validates a chat send request and queues the outbound packet without mutating history.
    pub fn request_chat_send(
        &mut self,
        req: &jx2_social::ChatSendRequest,
        now_ms: u32,
    ) -> Result<(), jx2_social::ChatSendError> {
        let vitals = self.local_chat_vitals();
        let pkt = self.chat.prepare_send_with_cost(req, now_ms, vitals)?;
        self.outbound_packets.push(pkt);
        Ok(())
    }

    fn local_chat_vitals(&self) -> Option<jx2_social::ChatPlayerVitals> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let pct = |cur: Option<i32>, max: Option<i32>| -> u8 {
            match (cur, max) {
                (Some(c), Some(m)) if m > 0 => {
                    ((c.max(0) as u64).saturating_mul(100) / (m as u64)).min(100) as u8
                }
                _ => 100,
            }
        };
        let vs = &entity.vital_sync;
        Some(jx2_social::ChatPlayerVitals {
            level: u32::from(entity.level),
            money: u32::try_from(self.silver.bag_silver().max(0)).unwrap_or(u32::MAX),
            mana_percent: pct(vs.mana, vs.max_mana),
            stamina_percent: pct(vs.stamina.map(i32::from), vs.max_stamina.map(i32::from)),
        })
    }

    /// Read-only party panel projection combining `WorldState.local_team`, AOI players, and prompts.
    #[must_use]
    pub fn party_view(&self) -> jx2_social::PartyPanelView {
        let local_dw_id = self.local_player_dw_id();
        let (role, leader_id, loot_mode, members) = self.project_party_roster(local_dw_id);
        let mut nearby_players: Vec<jx2_social::NearbyPlayerView> = self
            .sim
            .world
            .active_entities()
            .into_iter()
            .filter_map(|(_, entity)| {
                if entity.kind != NpcKind::Player
                    || entity.dw_id == 0
                    || Some(entity.dw_id) == local_dw_id
                {
                    return None;
                }
                let name = if entity.name.is_empty() {
                    format!("#{}", entity.dw_id)
                } else {
                    entity.name.clone()
                };
                Some(jx2_social::NearbyPlayerView {
                    dw_id: entity.dw_id,
                    name,
                })
            })
            .collect();
        nearby_players.sort_by_key(|player| player.dw_id);

        jx2_social::PartyPanelView {
            role,
            leader_id,
            loot_mode,
            members,
            nearby_players,
            pending_invites: self.party.pending_invites().to_vec(),
            pending_applies: self.party.pending_applies().to_vec(),
            reject_invites: self.party.reject_invites(),
            team_flag_0x40: self.party.team_flag_0x40(),
            last_notice: self.party.last_notice().cloned(),
        }
    }

    /// Returns `true` if the active authoritative party roster has any visible HUD member without allocating.
    #[must_use]
    pub fn has_party_hud_members(&self, exclude_dw_id: Option<u32>) -> bool {
        let Some(local_id) = self.local_player_dw_id() else {
            return false;
        };
        matches!(
            self.sim.world.local_team_state(),
            LocalTeamState::Owned {
                owner_dw_id,
                authority: TeamRosterAuthority::Authoritative,
                active: true,
                slots,
                ..
            } if *owner_dw_id == local_id
                && slots
                    .iter()
                    .any(|slot| slot.dw_id != 0 && exclude_dw_id != Some(slot.dw_id))
        )
    }

    /// Projects the roster for frame drawing without scanning nearby players.
    #[must_use]
    pub fn party_hud_members(&self) -> Vec<jx2_social::PartyMemberView> {
        let (_, _, _, members) = self.project_party_roster(self.local_player_dw_id());
        members
    }

    fn project_party_roster(
        &self,
        local_dw_id: Option<u32>,
    ) -> (
        jx2_social::PartyRoleState,
        u32,
        u8,
        Vec<jx2_social::PartyMemberView>,
    ) {
        match (local_dw_id, self.sim.world.local_team_state()) {
            (
                Some(local_id),
                LocalTeamState::Owned {
                    owner_dw_id,
                    authority: TeamRosterAuthority::Authoritative,
                    active,
                    leader_id,
                    loot_mode,
                    slots,
                },
            ) if *owner_dw_id == local_id => {
                let mut members: Vec<_> = slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.dw_id != 0)
                    .map(|(slot_idx, slot)| {
                        let aoi_entity = self
                            .sim
                            .world
                            .get_by_dw_id(slot.dw_id)
                            .and_then(|key| self.sim.world.get(key));
                        let name = if !slot.name.is_empty() {
                            slot.name.clone()
                        } else if let Some(aoi_name) = aoi_entity
                            .map(|entity| entity.name.as_str())
                            .filter(|name| !name.is_empty())
                        {
                            aoi_name.to_owned()
                        } else {
                            format!("#{}", slot.dw_id)
                        };
                        let level = aoi_entity
                            .map(|e| e.level)
                            .filter(|&lv| lv > 0)
                            .map(|lv| lv.min(u16::from(u8::MAX)) as u8);
                        jx2_social::PartyMemberView {
                            slot: slot_idx,
                            dw_id: slot.dw_id,
                            name,
                            is_leader: slot.dw_id == *leader_id,
                            online: slot.online,
                            camp: slot.camp,
                            attr: slot.attr,
                            route: slot.route,
                            blood_step: slot.blood_step,
                            mana_step: slot.mana_step,
                            level,
                            map_id: slot.map_id,
                            pos_x: slot.pos_x,
                            pos_y: slot.pos_y,
                        }
                    })
                    .collect();
                if !*active || members.is_empty() {
                    (jx2_social::PartyRoleState::Closed, 0, 0, Vec::new())
                } else {
                    let role = if *leader_id == local_id {
                        jx2_social::PartyRoleState::Leader
                    } else {
                        jx2_social::PartyRoleState::Member
                    };
                    self.party.apply_member_attr_overrides(&mut members);
                    (role, *leader_id, *loot_mode, members)
                }
            }
            _ => (jx2_social::PartyRoleState::Unavailable, 0, 0, Vec::new()),
        }
    }

    /// Validates a party action against authoritative roster/PK guards and queues `C2S 0x2a`.
    pub fn request_party_action(
        &mut self,
        action: jx2_social::PartyActionRequest,
    ) -> Result<C2sTeamCmd, jx2_social::PartyActionError> {
        use jx2_social::{PartyActionError, PartyActionRequest};

        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(PartyActionError::RosterUnavailable);
        };
        let local_dw_id = local_entity.dw_id;
        let local_flags = local_entity.entity_flags;

        let (active, leader_id, slot_dw_ids) = match self.sim.world.local_team_state() {
            LocalTeamState::Owned {
                owner_dw_id,
                authority: TeamRosterAuthority::Authoritative,
                active,
                leader_id,
                slots,
                ..
            } if *owner_dw_id == local_dw_id => {
                let ids: [u32; MAX_TEAM_MEMBERS] = std::array::from_fn(|i| slots[i].dw_id);
                let has_members = ids.iter().any(|&dw_id| dw_id != 0);
                (*active && has_members, *leader_id, ids)
            }
            _ => return Err(PartyActionError::RosterUnavailable),
        };
        let is_leader = active && leader_id == local_dw_id;

        let cmd = match action {
            PartyActionRequest::CreateTeam => {
                if active || (local_flags & NPC_FLAG_TEAM_CREATE_BLOCKED) != 0 {
                    return Err(PartyActionError::CreateBlocked);
                }
                match self.sim.world.local_pk_relation_view() {
                    LocalPkRelationView::Unavailable => {
                        return Err(PartyActionError::RosterUnavailable);
                    }
                    LocalPkRelationView::Authoritative { enmity_state, .. }
                        if enmity_state != 0 =>
                    {
                        return Err(PartyActionError::CreateBlocked);
                    }
                    LocalPkRelationView::Authoritative { .. } => C2sTeamCmd::create_team(),
                }
            }
            PartyActionRequest::DismissTeam => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                C2sTeamCmd::dismiss_team()
            }
            PartyActionRequest::LeaveTeam => {
                if !active {
                    return Err(PartyActionError::NotInParty);
                }
                C2sTeamCmd::leave_team()
            }
            PartyActionRequest::InvitePlayer { target_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if target_dw_id == 0 || target_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::invite_player(target_dw_id as i32)
            }
            PartyActionRequest::ApplyJoin { leader_dw_id } => {
                if active {
                    return Err(PartyActionError::AlreadyInParty);
                }
                if leader_dw_id == 0 || leader_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::apply_to_team(leader_dw_id as i32)
            }
            PartyActionRequest::ReplyInvite {
                inviter_dw_id,
                accept,
            } => {
                if active {
                    return Err(PartyActionError::AlreadyInParty);
                }
                if inviter_dw_id == 0 || inviter_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                self.party.consume_invite(inviter_dw_id);
                C2sTeamCmd::reply_invite(inviter_dw_id as i32, accept)
            }
            PartyActionRequest::ReplyApply {
                applicant_dw_id,
                accept,
            } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if applicant_dw_id == 0 || applicant_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                self.party.consume_apply(applicant_dw_id);
                C2sTeamCmd::reply_apply(applicant_dw_id as i32, accept)
            }
            PartyActionRequest::KickMember { member_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if member_dw_id == 0
                    || member_dw_id == local_dw_id
                    || !slot_dw_ids.contains(&member_dw_id)
                {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::kick_member(member_dw_id as i32)
            }
            PartyActionRequest::TransferLeader { member_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if member_dw_id == 0
                    || member_dw_id == local_dw_id
                    || !slot_dw_ids.contains(&member_dw_id)
                {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::transfer_leader(member_dw_id as i32)
            }
            PartyActionRequest::SetLootMode { mode } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if mode > 3 {
                    return Err(PartyActionError::InvalidLootMode);
                }
                C2sTeamCmd::set_loot_mode(mode)
            }
            PartyActionRequest::SetRejectInvite { reject } => {
                self.party.set_reject_invites(reject);
                C2sTeamCmd::set_reject_invite(reject)
            }
            PartyActionRequest::SetTeamFlag0x40 { enabled } => {
                self.party.set_team_flag_0x40(enabled);
                C2sTeamCmd::set_team_flag_0x40(enabled)
            }
        };

        self.outbound_packets.push(ClientPacket::Team(cmd));
        Ok(cmd)
    }

    /// Returns `true` when the local player belongs to a guild without projecting a full view.
    #[must_use]
    pub fn is_in_guild(&self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0
    }

    /// Projects read-only guild overview combining local `WorldEntity` identity and `GuildStore`.
    #[must_use]
    pub fn guild_view(&self) -> jx2_social::GuildPanelView {
        let last_notice = self.guild.last_notice().cloned();
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return jx2_social::GuildPanelView::NotInGuild { last_notice };
        };
        let tong_name_id = entity.tong_name_id.unwrap_or(0);
        let in_guild = !entity.tong_name.is_empty() || tong_name_id != 0;
        if !in_guild {
            return jx2_social::GuildPanelView::NotInGuild { last_notice };
        }
        jx2_social::GuildPanelView::MemberSummary {
            tong_name: entity.tong_name.clone(),
            tong_title: entity.tong_title.clone(),
            tong_name_id,
            tong_figure: entity.tong_figure,
            tong_flag: entity.tong_flag,
            level: self.guild.level(),
            population: self.guild.population(),
            rank: self.guild.rank(),
            cash: self.guild.cash(),
            personal_liveness: self.guild.personal_liveness(),
            rule_text: self.guild.rule_text().to_string(),
            notice_text: self.guild.notice_text().to_string(),
            members: self.guild.members(),
            online_member_count: self.guild.online_member_count(),
            recent_events: self.guild.recent_events().iter().cloned().collect(),
            last_notice,
        }
    }

    /// Validates a guild action at `now_ms` (enforcing the 60s refresh cooldown) and queues `C2S 0x48`.
    pub fn request_guild_action_at(
        &mut self,
        req: jx2_social::GuildActionRequest,
        now_ms: u64,
    ) -> Result<Vec<C2sNewTongHandler>, jx2_social::GuildActionError> {
        if let jx2_social::GuildActionRequest::Unsupported { label } = req {
            return Err(jx2_social::GuildActionError::Unsupported(label));
        }
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(jx2_social::GuildActionError::Disconnected);
        };
        let in_guild = !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0;
        let is_roster_refresh = matches!(req, jx2_social::GuildActionRequest::QueryRosterAllRanks);
        let packets = jx2_social::validate_guild_action_packets(in_guild, req)?;
        if is_roster_refresh {
            self.guild.check_and_mark_refresh(now_ms)?;
        }
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::NewTongHandler(pkt.clone()));
        }
        Ok(packets)
    }

    /// Validates a guild action against local membership/input guards and queues `C2S 0x48`.
    pub fn request_guild_action(
        &mut self,
        req: jx2_social::GuildActionRequest,
    ) -> Result<C2sNewTongHandler, jx2_social::GuildActionError> {
        let packets = self.request_guild_action_at(req, self.session_clock_ms)?;
        packets
            .into_iter()
            .next()
            .ok_or(jx2_social::GuildActionError::Unsupported("EmptyAction"))
    }

    /// Loads `\settings\tongsetting\tongtotem.txt` (`0xef4d02bb`) into the guild catalog.
    pub fn configure_guild_totem_catalog_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        let entries = jx2_data::load_tab_bytes_from_vfs(vfs, jx2_social::TONG_TOTEM_PATH)
            .map(|bytes| jx2_social::parse_tong_totem_tsv(&bytes))
            .unwrap_or_default();
        self.guild.set_totem_catalog(entries);
    }

    /// Read-only `UiTongTotem` (`0x8ab9408f`) projection of the static catalog and live `S2C 0x62` totem fields.
    #[must_use]
    pub fn guild_totem_view(&self) -> jx2_social::GuildTotemView {
        self.guild.totem_view()
    }

    /// Counts `S2C 0x78` refreshes that queued guild sync for the current role.
    #[must_use]
    pub const fn guild_base_refresh_epoch(&self) -> u64 {
        self.guild_base_refresh_epoch
    }

    fn refresh_guild_base_on_tong_refresh(&mut self) {
        if !self.request_initial_guild_sync().is_empty() {
            self.guild_base_refresh_epoch = self.guild_base_refresh_epoch.wrapping_add(1);
        }
    }

    /// Emits initial guild sync queries without consuming the manual `BtnRefresh` cooldown.
    pub fn request_initial_guild_sync(&mut self) -> Vec<C2sNewTongHandler> {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Vec::new();
        };
        let in_guild = !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0;
        if !in_guild {
            return Vec::new();
        }
        let mut packets = Vec::with_capacity(10);
        packets.push(C2sNewTongHandler::RefreshBaseInfo);
        for rank_kind in 1..=6 {
            packets.push(C2sNewTongHandler::QueryMemberList {
                rank_kind,
                start_index: 0,
                count: 30,
            });
        }
        packets.push(C2sNewTongHandler::QueryRule);
        packets.push(C2sNewTongHandler::QueryNotice);
        packets.push(C2sNewTongHandler::QueryAllEvents);
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::NewTongHandler(pkt.clone()));
        }
        packets
    }

    /// Returns `(level, experience)` for the bound local player from `S2C 0x23`.
    #[must_use]
    pub fn local_experience(&self) -> Option<(u16, u64)> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        Some((entity.level, entity.player_normal_sync_mirror.experience))
    }

    /// Local F3 combat values (`WorldState::local_combat_attributes`).
    #[must_use]
    pub fn local_combat_attributes(&self) -> Option<jx2_world::LocalCombatAttributes> {
        self.sim.world.local_combat_attributes()
    }

    /// EXP needed for the next level (`WorldState::local_next_level_exp`).
    #[must_use]
    pub fn local_next_level_exp(&self) -> Option<i64> {
        self.sim.world.local_next_level_exp()
    }

    /// Returns identity fields for the bound local player from `WorldEntity`.
    #[must_use]
    pub fn local_player_identity(&self) -> Option<LocalPlayerIdentity> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let speed = if entity.run_mode {
            entity.run_speed
        } else {
            entity.walk_speed
        };
        Some(LocalPlayerIdentity {
            name: entity.name.clone(),
            sex: entity.sex,
            level: entity.level,
            move_speed: u8::try_from(speed).unwrap_or(u8::MAX),
        })
    }

    /// Base info snapshot for F3 Tab 1 (`KUiPlayerBaseInfoPad`, `0xc75537f6`).
    ///
    /// Reads all synced F3 Tab 1 (`KUiPlayerBaseInfoPad`) fields for the local player.
    #[must_use]
    pub fn local_player_base_info(&self) -> Option<LocalPlayerBaseInfo> {
        const SHOW_NICKNAME_TITLE_ID: u32 = 0x00ff_ffff;

        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let tong_name = if entity.tong_name.trim().is_empty() {
            "Chưa".to_string()
        } else {
            entity.tong_name.clone()
        };
        let tong_title = if entity.tong_title.trim().is_empty() {
            "Chưa".to_string()
        } else {
            entity.tong_title.clone()
        };
        let pk_value = i32::from(self.sim.world.local_pk_state().pk_value().unwrap_or(0));
        let school_points = self.quest.task_value(0x150);
        let cultural = cultural_name(self.local_cultural()).to_string();
        let realm_stars = self.quest.task_value(0xdb6);
        let military_rank_idx = i32::from(self.quest.task_value(0x2c0) as i8).abs();
        let military_rank = military_rank_name(military_rank_idx).to_string();
        let merit = self.quest.task_value(0x2bd).saturating_abs();
        let true_qi = self
            .quest
            .task_value(0xb76)
            .saturating_add(self.quest.task_value(0xb83))
            .saturating_add(self.quest.task_value(0xb84))
            .saturating_add(self.quest.task_value(0xb85))
            .saturating_add(self.quest.task_value(0xb86));
        let school_prestige = self.quest.task_value(0xe13);
        let mut titles: Vec<(u32, String)> = entity
            .owned_titles
            .iter()
            .take(200)
            .map(|&(genre, detail)| {
                let packed = (u32::from(genre) << 16) | u32::from(detail);
                let label = self
                    .resolve_title(genre, detail)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{genre}:{detail}"));
                (packed, label)
            })
            .collect();
        titles.push((
            SHOW_NICKNAME_TITLE_ID,
            jx2_world::SHOW_NICKNAME_TITLE_LABEL.to_string(),
        ));
        let active_title_id = entity.active_title.map_or(0, |(genre, detail)| {
            (u32::from(genre) << 16) | u32::from(detail)
        });

        Some(LocalPlayerBaseInfo {
            name: entity.name.clone(),
            school_points,
            cultural,
            reborn: self.local_reborn(),
            level: entity.level,
            realm_stars,
            military_rank,
            merit,
            true_qi,
            school_prestige,
            charm: entity.charm,
            faction: faction_name(route_to_faction(entity.route)).to_string(),
            tong_name,
            tong_title,
            pk_value,
            reputation: entity.reputation,
            nickname: entity.stall_name.clone(),
            titles,
            active_title_id,
        })
    }

    /// Loads optional pet template names from `\settings\player\pet\pets.txt`.
    pub fn configure_pet_templates_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        self.pet_templates = PetTemplateTable::from_vfs_optional(vfs);
    }

    /// Loads optional chat filter, chat cost, channel interval, and emote tables from VFS.
    pub fn configure_social_tables_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        if let Ok(bytes) = vfs.read_file(jx2_social::CHAT_SENT_FILTER_PATH) {
            self.chat.load_sent_filter(&bytes);
        }
        if let Ok(bytes) = vfs.read_file(jx2_social::CHAT_COST_INI_PATH) {
            self.chat.load_cost_table(&bytes);
        }
        if let Ok(bytes) = vfs.read_file_by_hash(jx2_social::CHAT_PANEL_LEFT_INI_HASH) {
            self.chat.load_channel_intervals(&bytes);
        }
        let emotion = vfs
            .read_file_by_hash(jx2_social::EMOTION_ACTION_TABLE_HASH)
            .ok();
        let faces = vfs
            .read_file_by_hash(jx2_social::FACE_CATALOG_INI_HASH)
            .ok();
        let gestures = vfs
            .read_file_by_hash(jx2_social::GESTURE_CATALOG_INI_HASH)
            .ok();
        let chat_actions = vfs.read_file_by_hash(jx2_social::CHAT_ACTION_INI_HASH).ok();
        self.emote_catalog = jx2_social::EmoteCatalog::from_table_bytes(
            emotion.as_deref(),
            faces.as_deref(),
            gestures.as_deref(),
            chat_actions.as_deref(),
        );
    }

    /// Returns the loaded emote, face, gesture, and chat-action catalog.
    #[must_use]
    pub fn emote_catalog(&self) -> &jx2_social::EmoteCatalog {
        &self.emote_catalog
    }

    /// Installs or replaces the session's emote catalog (consumed by `TASK-15-42-02`).
    pub fn set_emote_catalog(&mut self, catalog: jx2_social::EmoteCatalog) {
        self.emote_catalog = catalog;
    }

    /// Returns `true` once any `S2C 0x3e` relation packet has been processed in this session.
    #[must_use]
    pub fn has_friend_relation_sync(&self) -> bool {
        self.friends.has_sync()
    }

    /// Revision of the friend list and its local settings.
    #[must_use]
    pub fn friend_relation_epoch(&self) -> u64 {
        self.friends.epoch()
    }

    /// Clears the session's friend list and local blacklist on disconnect.
    pub fn clear_friend_relations(&mut self) {
        self.friends.clear();
    }

    #[must_use]
    pub fn friend_view(&self) -> jx2_social::FriendPanelView {
        self.friends.view()
    }

    pub fn prepare_friend_action(
        &mut self,
        req: &jx2_social::FriendActionRequest,
    ) -> Result<bool, jx2_social::FriendActionError> {
        let local_name = self.local_player_name().map(str::to_owned);
        self.friends.set_local_player_name(local_name);
        if let Some(packet) = self.friends.prepare_action(req)? {
            self.outbound_packets.push(packet);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn load_blacklist_ini(&mut self, bytes: &[u8]) {
        self.friends.load_blacklist_ini(bytes);
    }

    #[must_use]
    pub fn serialize_blacklist_ini(&self) -> Vec<u8> {
        self.friends.serialize_blacklist_ini()
    }

    /// Returns whether `S2C 0x7f` Master/Prentice lineage is active (`flags & 4 != 0`, `0x004174bf`).
    #[must_use]
    pub fn is_master_prentice_enabled(&self) -> bool {
        self.master_prentice
            .as_ref()
            .is_some_and(MasterPrenticeState::is_enabled)
    }

    /// Returns whether any `S2C 0x7f` Master/Prentice packet has been applied.
    #[must_use]
    pub fn has_master_prentice_sync(&self) -> bool {
        self.master_prentice.is_some()
    }

    /// Monotonic counter incremented whenever `S2C 0x7f` Master/Prentice state changes or clears.
    #[must_use]
    pub fn master_prentice_epoch(&self) -> u64 {
        self.master_prentice_epoch
    }

    /// Clears cached `S2C 0x7f` Master/Prentice state (e.g. on disconnect or character switch).
    pub fn clear_master_prentice(&mut self) {
        self.master_prentice = None;
        self.master_prentice_sync_requested = false;
        self.master_prentice_epoch = self.master_prentice_epoch.wrapping_add(1);
        self.master_prentice_control_epoch = self.master_prentice_control_epoch.wrapping_add(1);
    }

    /// Monotonic counter incremented on `S2C 0x7f sub 0x18` (`Control`, `CDC 0x80`) or clear.
    #[must_use]
    pub fn master_prentice_control_epoch(&self) -> u64 {
        self.master_prentice_control_epoch
    }

    #[must_use]
    pub fn master_prentice_last_control_event(&self) -> Option<(u8, &[u8])> {
        self.master_prentice
            .as_ref()?
            .last_control_event
            .as_ref()
            .map(|(k, p)| (*k, p.as_slice()))
    }

    #[must_use]
    pub fn master_prentice_last_incremental_event(&self) -> Option<(u8, &[u8])> {
        self.master_prentice
            .as_ref()?
            .last_incremental_event
            .as_ref()
            .map(|(k, p)| (*k, p.as_slice()))
    }

    #[must_use]
    pub fn master_prentice_state(&self) -> Option<&MasterPrenticeState> {
        self.master_prentice.as_ref()
    }

    /// Queues `C2S 0x57` for a Master/Prentice action; returns `false` with 0 packets for `ServerNoOp`.
    pub fn request_master_prentice_action(&mut self, action: MasterPrenticeAction) -> bool {
        let pkt = match action {
            MasterPrenticeAction::Relay00 { param } => C2sMasterPrentice::relay_00(param),
            MasterPrenticeAction::Relay01 { param, flag } => {
                C2sMasterPrentice::relay_01(param, flag)
            }
            MasterPrenticeAction::Relay02 { name } => C2sMasterPrentice::relay_02(name),
            MasterPrenticeAction::Relay03 => C2sMasterPrentice::relay_03(),
            MasterPrenticeAction::Relay04 { param } => C2sMasterPrentice::relay_04(param),
            MasterPrenticeAction::Relay05 => C2sMasterPrentice::relay_05(),
            MasterPrenticeAction::ChangeWords { words } => C2sMasterPrentice::change_words(words),
            MasterPrenticeAction::MasterTransfer { name } => {
                C2sMasterPrentice::master_transfer(name)
            }
            MasterPrenticeAction::MasterLalala { name } => C2sMasterPrentice::master_lalala(name),
            MasterPrenticeAction::PrenticeTransfer { name } => {
                C2sMasterPrentice::prentice_transfer(name)
            }
            MasterPrenticeAction::Relay0a { name, param } => {
                C2sMasterPrentice::relay_0a(name, param)
            }
            MasterPrenticeAction::ServerNoOp => return false,
            MasterPrenticeAction::Relay0c { name, param } => {
                C2sMasterPrentice::relay_0c(name, param)
            }
            MasterPrenticeAction::Relay0d { name, param } => {
                C2sMasterPrentice::relay_0d(name, param)
            }
            MasterPrenticeAction::QueryTree => C2sMasterPrentice::query_tree(),
        };
        self.send_master_prentice(pkt);
        true
    }

    /// Returns the pending incoming `S2C 0x52` interactive action request, if any.
    #[must_use]
    pub fn interactive_request_view(&self) -> Option<IncomingInteractiveRequest> {
        self.interactive.pending_request
    }

    /// Returns the full interactive player-action handshake state.
    #[must_use]
    pub fn interactive_state(&self) -> &InteractiveSessionState {
        &self.interactive
    }

    /// Sends an outgoing interactive player action request via `C2S 0x3d` (`C2sInteractiveApply`).
    pub fn apply_interactive_action(&mut self, kind: i8, target_id: u32) -> bool {
        if target_id == 0 {
            return false;
        }
        self.send_interactive_apply(C2sInteractiveApply { kind, target_id });
        true
    }

    /// Accepts (`reply = 1`) or declines (`reply = 0`) the pending `S2C 0x52` request via `C2S 0x3e`.
    pub fn reply_interactive_request(&mut self, accept: bool) -> bool {
        let Some(req) = self.interactive.pending_request.take() else {
            return false;
        };
        self.send_interactive_reply(C2sInteractiveReply {
            reply: u8::from(accept),
            target_id: req.requester_id,
        });
        true
    }

    /// Cancels the pending or active interactive action via `C2S 0x3f` (`C2sInteractiveClean`).
    pub fn cancel_interactive_request(&mut self) -> bool {
        self.interactive.pending_request = None;
        self.interactive.active_pair = None;
        self.send_interactive_clean(C2sInteractiveClean);
        true
    }

    /// Emits `C2S 0x57 sub=0x0e` (6 B) once while the Master/Prentice tree is unsynced (`0x004174bf`).
    pub fn request_master_prentice_sync(&mut self) {
        let has_tree = self
            .master_prentice
            .as_ref()
            .is_some_and(|mp| mp.root.is_some());
        if has_tree || self.master_prentice_sync_requested {
            return;
        }
        self.master_prentice_sync_requested = true;
        self.outbound_packets
            .push(ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree()));
    }

    /// Read-only F3 Tab 3 (`KUiMasterPrentice`) snapshot when `flags & 4 != 0`.
    #[must_use]
    pub fn master_prentice_view(&self) -> Option<MasterPrenticeView> {
        let mp = self.master_prentice.as_ref()?;
        if !mp.is_enabled() {
            return None;
        }
        let root = mp.root.as_ref()?;
        Some(mp.to_view(root, self.local_player_name()))
    }

    /// Read-only F3 Tab 4 (`KUiMarriageInfo`) snapshot when a `"Phối ngẫu"` spouse exists.
    #[must_use]
    pub fn marriage_info(&self) -> Option<MarriageInfoView> {
        let spouse = self.friends.spouse()?;
        let identity = self.local_player_identity();
        let player_name = identity
            .as_ref()
            .map(|id| id.name.clone())
            .unwrap_or_default();
        let is_female = identity.as_ref().is_some_and(|id| id.sex == 2);
        let (male_name, female_name) = if is_female {
            (spouse.name.clone(), player_name)
        } else {
            (player_name, spouse.name.clone())
        };

        let dong_tam = self.quest.task_value(2015);
        let max_dong_tam = self.quest.task_value(2023);
        let dong_tam_text = format!("{dong_tam}/{max_dong_tam}");

        let packed_date = self.quest.task_value(2016);
        let date_text = if packed_date > 0 {
            let year = packed_date / 600;
            let rem = packed_date % 600;
            let month = rem / 40;
            let day = rem % 40;
            format!("{day:02}/{month:02}/{year}")
        } else {
            String::new()
        };

        let portrait_raw = self.quest.task_value(2017);
        let portrait_index = (1..=4)
            .contains(&portrait_raw)
            .then_some(portrait_raw as u8);

        let mut skill_levels = [0u16; 5];
        for (i, skill_id) in (865u16..=869).enumerate() {
            skill_levels[i] = self
                .sim
                .world
                .local_skills
                .base_level(skill_id)
                .unwrap_or(0);
        }

        Some(MarriageInfoView {
            spouse_name: spouse.name.clone(),
            spouse_online: spouse.online,
            spouse_friendliness: spouse.friendliness,
            male_name,
            female_name,
            dong_tam_text,
            date_text,
            portrait_index,
            skill_levels,
        })
    }

    /// Read-only F3 Tab 2 (`KUiPlayerPetPad`) snapshot decoded from `KPlayerTask` + `0x75c5`.
    #[must_use]
    pub fn pet_summary(&self) -> PetRosterView {
        let lingli = self.quest.task_value(2560) / 100;
        let secondary_stat = self.quest.task_value(1535) / 100;
        let active_raw = self.quest.task_value(2912);
        let active_slot = (0..5).contains(&active_raw).then_some(active_raw as usize);
        let innate_skill_level = self.sim.world.local_skills.base_level(0x75c5).unwrap_or(0);

        let mut pets = Vec::new();
        for slot in 0..5usize {
            let meta = self.quest.task_value(2907 + slot as u16) as u32;
            let template_id = (meta & 0xffff) as u16;
            if template_id == 0 {
                continue;
            }
            let locked = ((meta >> 16) & 2) != 0;

            let mut name_bytes = [0u8; 16];
            let (words, _) = name_bytes.as_chunks_mut::<4>();
            for (word_idx, dst) in words.iter_mut().enumerate() {
                let word = self.quest.task_value(2861 + (4 * slot + word_idx) as u16) as u32;
                *dst = word.to_le_bytes();
            }
            let name = decode_pet_name(&name_bytes);

            let mut assist_skills = Vec::new();
            for idx in 0..4usize {
                let packed = self.quest.task_value(2882 + (4 * slot + idx) as u16) as u32;
                let skill_id = (packed >> 8) as u16;
                let level = (packed & 0xff) as u8;
                if skill_id > 0 && level > 0 {
                    assist_skills.push(PetAssistSkillView { skill_id, level });
                }
            }

            let stats_packed = self.quest.task_value(2902 + slot as u16) as u32;
            let stat0 = (stats_packed & 0xffff) as u16;
            let stat1 = ((stats_packed >> 16) & 0xffff) as u16;
            let template_name = self.pet_templates.get(template_id).map(str::to_owned);

            pets.push(PetEntryView {
                slot,
                template_id,
                template_name,
                name,
                locked,
                active: active_slot == Some(slot),
                stat0,
                stat1,
                assist_skills,
            });
        }

        PetRosterView {
            lingli,
            secondary_stat,
            innate_skill_level,
            pets,
        }
    }

    /// Effective `reborn` (`0..=10`) from `S2C 0x87` (`reborn_hi + 5`) or `task(0x602) & 0xff`.
    #[must_use]
    pub fn local_reborn(&self) -> u8 {
        self.sim.world.local_effective_reborn().unwrap_or(0)
    }

    /// Effective `cultural` (`Môn Hội`) from `S2C 0x87` or `(task(0x602) >> 8) & 0xff`.
    #[must_use]
    pub fn local_cultural(&self) -> u8 {
        self.sim.world.local_effective_cultural().unwrap_or(0)
    }

    #[must_use]
    pub fn local_reputation(&self) -> i32 {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(0, |e| e.reputation)
    }

    #[must_use]
    pub fn local_charm(&self) -> i32 {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(0, |e| e.charm)
    }

    #[must_use]
    pub fn local_nickname(&self) -> Option<&str> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|e| e.stall_name.as_str())
    }

    #[must_use]
    pub fn local_owned_titles(&self) -> &[(u8, u16)] {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(&[], |e| e.owned_titles.as_slice())
    }

    #[must_use]
    pub fn local_active_title(&self) -> Option<(u8, u16)> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .and_then(|e| e.active_title)
    }

    #[must_use]
    pub fn resolve_title(&self, genre: u8, detail: u16) -> Option<&str> {
        self.sim.world.resolve_title(genre, detail)
    }

    /// Queues `C2S 0x26 sub=0x0d` to select a title by packed ID (`0x00ff_ffff` for nickname).
    pub fn select_player_title(&mut self, packed_id: u32) {
        let (genre, detail) = if packed_id == 0x00ff_ffff {
            (0xff, 0xffff)
        } else {
            (
                ((packed_id >> 16) & 0xff) as u8,
                (packed_id & 0xffff) as u16,
            )
        };
        self.queue_select_title(genre, detail);
    }

    /// Queues `C2S 0x46` (`SetMoodPhrase`) to update the player's nickname.
    pub fn set_player_nickname(&mut self, text: &str) -> bool {
        self.queue_set_nickname(text)
    }

    /// Queues `C2S 0x26 sub=0x0d` to select a title (or `(0xff, 0xffff)` for nickname).
    pub fn queue_select_title(&mut self, genre: u8, detail: u16) {
        self.outbound_packets.push(ClientPacket::Notify(
            jx2_protocol::C2sNotifyEnvelope::select_title(genre, detail),
        ));
    }

    /// Queues `C2S 0x46` (`SetMoodPhrase`) to update the player's nickname.
    pub fn queue_set_nickname(&mut self, nickname: impl Into<String>) -> bool {
        let pkt = jx2_protocol::C2sSetMoodPhrase::new(nickname);
        if jx2_data::utf8_to_tcvn3(&pkt.nickname).len()
            > jx2_protocol::C2sSetMoodPhrase::MAX_NICK_BYTES
        {
            return false;
        }
        self.outbound_packets.push(ClientPacket::SetMoodPhrase(pkt));
        true
    }

    /// Reads server-effective damage from the bound local player (0x00415559, 0x005096b1).
    #[must_use]
    pub fn local_character_damage(&self) -> LocalCharacterDamage {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return LocalCharacterDamage::default();
        };
        let dmg = entity.effective_damage;
        LocalCharacterDamage {
            outer: dmg.outer_min.zip(dmg.outer_max),
            inner: dmg.inner_min.zip(dmg.inner_max),
        }
    }

    /// Collects live player combat values required by `KSkillResManager::GetSkillDesc` (`0x004a0950`).
    #[must_use]
    pub fn local_skill_tooltip_context(&self) -> jx2_combat::SkillTooltipPlayerContext {
        let effective_stats = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or([0; 5], |e| e.stat_sync.effective);
        let dmg = self.local_character_damage();
        let weapon_tpl = self.equipment_view().and_then(|view| {
            let placed = view.equipped(EquipmentSlot::new(2))?;
            self.items.as_ref()?.catalog.get(placed.item.key)
        });
        jx2_combat::SkillTooltipPlayerContext {
            effective_stats,
            outer_attack: dmg.outer.unwrap_or((0, 0)),
            inner_attack: dmg.inner.unwrap_or((0, 0)),
            weapon_outer_attack: weapon_tpl.and_then(|t| t.outer_damage()).unwrap_or((0, 0)),
            weapon_inner_attack: weapon_tpl.and_then(|t| t.inner_damage()).unwrap_or((0, 0)),
            fatal_strike: self.local_combat_attributes().map_or(0, |a| a.fatal_strike),
        }
    }

    /// Toggles walk/run, updates active `Walk`/`Run` doing, and queues `C2S 0x24` Run/Walk.
    pub fn toggle_run_mode(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let running = !self.sim.world.get(key)?.run_mode;
        self.sim.world.get_mut(key)?.set_run_mode(running);
        self.queue_run_mode_command(running);
        Some(running)
    }

    /// Sets walk/run locally without a wire command; returns `false` when no local player is bound.
    pub fn set_run_mode(&mut self, running: bool) -> bool {
        let Some(player) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get_mut(key))
        else {
            return false;
        };
        player.set_run_mode(running);
        true
    }

    /// `Switch([[sit]])`: queues `C2S 0x24` Sit/Stand (server `0x005ab1b0`); returns `true` when now sitting.
    pub fn toggle_sit(&mut self) -> bool {
        if self.local_player_dw_id().is_none() {
            return false;
        }
        self.sit_requested = !self.sit_requested;
        self.mount_channel = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.queue_immed_command(if self.sit_requested {
            IMMED_CMD_SIT
        } else {
            IMMED_CMD_STAND
        });
        self.sit_requested
    }

    /// `Switch([[horse]])`: verifies non-blocking state and equipped horse in slot `0xa` (`0x00516d22`),
    /// then queues `C2S 0x24` Mount (`5`) / Dismount (`6`) and starts the `NpcDoing::RIDE` channel timer.
    pub fn toggle_mount(&mut self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        if self.sit_requested
            || matches!(
                actor.doing,
                NpcDoing::Death | NpcDoing::Corpse | NpcDoing::RIDE | NpcDoing::SpecialSkill
            )
        {
            return None;
        }
        self.equipment_view()?.equipped(EquipmentSlot::new(0xa))?;
        let riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        let target_riding = !riding;
        if self
            .mount_channel
            .is_some_and(|ch| ch.target_riding == target_riding)
        {
            return None;
        }
        let in_city_or_peace = (actor.entity_flags & 0x8) != 0;
        let max_ticks = if riding || in_city_or_peace { 1 } else { 90 };
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.queue_immed_command(if riding {
            IMMED_CMD_DISMOUNT
        } else {
            IMMED_CMD_MOUNT
        });
        self.mount_channel = Some(MountChannel {
            cur_ticks: 0,
            max_ticks,
            target_riding,
        });
        Some(target_riding)
    }

    /// Sets run/walk mode with wire sync (`Switch("run", 0|1)`).
    /// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §5.
    pub fn set_run_mode_synced(&mut self, running: bool) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let cur = self.sim.world.get(key)?.run_mode;
        if cur == running {
            return Some(cur);
        }
        self.toggle_run_mode()
    }

    /// Sets sit/stand mode with wire sync (`Switch("sit", 0|1)`).
    pub fn set_sit_mode(&mut self, sitting: bool) -> bool {
        if self.sit_requested == sitting {
            return self.sit_requested;
        }
        self.toggle_sit()
    }

    /// Sets mounted/dismounted state with wire sync (`Switch("horse", 0|1)`).
    pub fn set_mount_mode(&mut self, mounted: bool) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        let riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        if riding == mounted {
            return Some(riding);
        }
        self.toggle_mount()
    }

    /// Returns `(progress_0_to_1, label)` for `KUiGatherProgress` (`0x004ab9fd..0x004aba5b`).
    pub fn gather_progress(&self) -> Option<(f32, String)> {
        let ch = self.mount_channel?;
        if ch.max_ticks == 0 {
            return None;
        }
        let pct = ch.cur_ticks.saturating_mul(100) / ch.max_ticks;
        Some((
            ch.cur_ticks as f32 / ch.max_ticks as f32,
            format!("Thú cưỡi({pct}%)"),
        ))
    }

    /// Returns `(cur_energy, max_energy, recover_ticks)` from `KPlayerTask 0x0c44` (`0x005a6bf0`)
    /// and `S2C 0x32/0x44` (`0x005a6c40`), or `None` when `max_energy <= 0`.
    #[must_use]
    pub fn life_energy(&self) -> Option<(i32, i32, u32)> {
        let raw = self.quest.task_value(0x0c44) as u32;
        let max_energy = (raw & 0xffff) as i32;
        if max_energy <= 0 {
            return None;
        }
        let cur_energy = ((raw >> 16) & 0xffff) as i32;
        Some((cur_energy, max_energy, self.energy_recover_ticks))
    }

    /// Returns local player's max carry weight from `attr[0x17]` (`S2C 0x34` tag `0x40`, `0x004fdd20`).
    #[must_use]
    pub fn max_carry_weight(&self) -> Option<i64> {
        let local_key = self.sim.world.local_player?;
        self.sim.world.entity_attr(local_key, 0x17).map(i64::from)
    }

    /// Returns bag carry weight ratio `0..=100+` (`GetGameData 0x36` `0x004115e2` -> `0x004fdd20`).
    #[must_use]
    pub fn carry_weight_pct(&self) -> Option<u32> {
        let max_weight = self.max_carry_weight()?;
        let mut cur_weight: u64 = 0;
        if let Some(items) = self.items.as_ref() {
            if let Some(view) = items.inventory.room_view(ROOM_BAG) {
                let mut seen_ids = HashSet::new();
                for placed in view.cells.iter().flatten() {
                    if !seen_ids.insert(placed.item.id) {
                        continue;
                    }
                    let unit_weight = items
                        .catalog
                        .get(placed.item.key)
                        .and_then(|t| t.weight())
                        .unwrap_or(0)
                        .max(0) as u64;
                    let qty = u64::from(placed.item.quantity().map_or(1, |q| q.get()));
                    cur_weight = cur_weight.saturating_add(unit_weight.saturating_mul(qty));
                }
            }
        }
        if max_weight <= 0 {
            return (cur_weight > 0).then_some(100);
        }
        let max_u64 = max_weight as u64;
        Some(((cur_weight.saturating_mul(100_000) / max_u64) / 1000) as u32)
    }

    /// Returns `(min_durability_pct, item_name)` across damaged equipped slots (`GetGameData 0x35` `0x00411340`).
    #[must_use]
    pub fn min_equipped_durability_pct(&self) -> Option<(i32, String)> {
        let items = self.items.as_ref()?;
        let equip_view = self.equipment_view()?;
        let mut best: Option<(i32, String)> = None;
        // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§3.3 + Addendum, 0x0041138c..0x004114f4).
        for slot_idx in 0..EQUIP_SLOT_COUNT {
            let Some(placed) = equip_view.equipped(EquipmentSlot::new(slot_idx as u8)) else {
                continue;
            };
            let key = placed.item.key;
            if key.genre != 0 || matches!(key.detail, 0x6b | 0x70 | 0x71..=0x75 | 0x77..=0x79) {
                continue;
            }
            let Some(details) = placed.item.details.as_ref() else {
                continue;
            };
            let max_dur = u16::from_le_bytes([details.fields[0x1a], details.fields[0x1b]]);
            let cur_dur = u16::from_le_bytes([details.fields[0x1c], details.fields[0x1d]]);
            if max_dur == 0 || cur_dur == max_dur {
                continue;
            }
            let pct = i32::from(cur_dur) * 100 / i32::from(max_dur);
            if best.as_ref().is_none_or(|(min_pct, _)| pct < *min_pct) {
                let name = items
                    .catalog
                    .get(key)
                    .map(|t| t.name().to_owned())
                    .unwrap_or_default();
                best = Some((pct, name));
            }
        }
        best
    }

    /// Advances simulation and session timers by one 18 TPS tick.
    pub fn step_tick(&mut self) {
        self.sim.step_ticks(1);
        self.advance_mount_channel_tick();
        self.advance_countdown_tick();
        // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§4.2, 0x005a6b90).
        self.energy_recover_ticks = self.energy_recover_ticks.saturating_sub(1);
    }

    /// Advances simulation and session timers by `count` 18 TPS ticks.
    pub fn step_ticks(&mut self, count: u32) {
        for _ in 0..count {
            self.step_tick();
        }
    }

    fn advance_mount_channel_tick(&mut self) {
        if let Some(ch) = self.mount_channel.as_mut() {
            ch.cur_ticks = ch.cur_ticks.saturating_add(1);
            if ch.cur_ticks >= ch.max_ticks {
                self.mount_channel = None;
            }
        }
    }

    fn advance_countdown_tick(&mut self) {
        if self.npc_dialog.countdown_view().is_none() {
            self.countdown_tick_ms_rem = 0;
            return;
        }
        // Accumulate 1000/18 ms per 18 TPS tick so 18 ticks == 1000 ms exactly.
        let total = u32::from(self.countdown_tick_ms_rem) + 1_000;
        let dt_ms = u64::from(total / 18);
        self.countdown_tick_ms_rem = (total % 18) as u8;
        let _ = self.tick_countdown_dialog(dt_ms);
    }

    fn local_player_riding(&self) -> Option<bool> {
        let key = self.sim.world.local_player?;
        let actor = self.sim.world.get(key)?;
        Some(actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0))
    }

    fn queue_run_mode_command(&mut self, running: bool) {
        self.queue_immed_command(if running {
            IMMED_CMD_RUN
        } else {
            IMMED_CMD_WALK
        });
    }

    fn queue_immed_command(&mut self, cmd: u8) {
        let Some(npc_id) = self.local_player_dw_id() else {
            return;
        };
        self.outbound_packets
            .push(ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
                npc_id,
                cmd_kind: NpcCommandKind::from(cmd),
                param_x: 0,
                param_y: 0,
                param_z: 0,
            }));
    }

    /// Cancels active auto-movement (same-map and cross-map) and clears pending tracking state.
    pub fn cancel_automove(&mut self) {
        self.auto_move.cancel();
        self.pending_talk_npc_id = None;
        self.clear_cross_map_state();
        self.pending_waypoint_sync = None;
        self.last_automove_pos = None;
        self.automove_stuck_ticks = 0;
    }

    fn clear_cross_map_state(&mut self) {
        self.pending_wayout_sel_chain = None;
        self.pending_wayout_npc = None;
        self.pending_cross_map_resume = None;
        self.cross_map_owner_dw_id = None;
    }

    fn stop_same_map_leg_preserving_cross_map(&mut self) {
        self.auto_move.stop_same_map_leg();
        self.pending_waypoint_sync = None;
        self.last_automove_pos = None;
        self.automove_stuck_ticks = 0;
    }

    /// Resets both auto-movement state, [`MovementCommandEmitter`] debounce/target history,
    /// and tracked [`VisualPositionReconciler`] offsets.
    pub fn reset_movement_state(&mut self) {
        self.mount_channel = None;
        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.cancel_automove();
        self.cmd_emitter.reset();
        self.reconciler.clear_all();
    }

    /// Resets session-level combat UI/QuickBar state on local-player switch/teardown.
    pub fn reset_session_combat_state(&mut self) {
        self.quickbar.clear_all();
        self.skill_shortcuts.clear_all();
        self.left_skill = None;
        self.right_skill = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.sit_requested = false;
        self.mount_channel = None;
        self.energy_recover_ticks = 0;
    }

    /// Starts client-side player follow (`OperationRequest 0x10` `0x0040b28f`, requires remote `NpcKind::Player`).
    pub fn start_follow_player(&mut self, target_dw_id: u32) -> bool {
        let Some(local_dw_id) = self.local_player_dw_id() else {
            return false;
        };
        if target_dw_id == 0 || target_dw_id == local_dw_id {
            return false;
        }
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        let Some(target) = self.sim.world.get(target_key) else {
            return false;
        };
        if target.kind != NpcKind::Player
            || matches!(target.doing, NpcDoing::Death | NpcDoing::Corpse)
        {
            return false;
        }
        self.pending_chase_attack = None;
        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.follow_target_dw_id = Some(target_dw_id);
        true
    }

    /// Cancels active client-side player follow (`0x0058fed6`).
    pub fn clear_follow_player(&mut self) {
        self.follow_target_dw_id = None;
    }

    /// Returns the currently followed remote player's `dw_id`, if any.
    #[must_use]
    pub fn follow_target_dw_id(&self) -> Option<u32> {
        self.follow_target_dw_id
    }

    pub fn selected_left_skill(&self) -> Option<(u16, u8)> {
        self.left_skill
    }

    /// Returns the currently selected Right skill, if any.
    pub fn selected_right_skill(&self) -> Option<(u16, u8)> {
        self.right_skill
    }

    /// Returns the weapon-matched default `Type == -1` normal-attack skill ID (`0x00503e22` / `0x005041df`).
    pub fn default_normal_attack_skill(&self) -> u16 {
        let weapon_detail_type = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)))
            .map(|placed| u16::from(placed.item.key.detail));
        self.sim
            .world
            .skills
            .default_normal_skill_for_weapon(weapon_detail_type)
    }

    /// Returns `(skill_id, level)` candidates for the Left skill popup (`0x0051a510`).
    /// Slot 0 is always `(default_normal_attack_skill(), 1)`.
    pub fn left_skill_candidates(&self) -> Vec<(u16, u8)> {
        let default_id = self.default_normal_attack_skill();
        let mut out = vec![(default_id, 1)];
        let roster = self.effective_skill_roster();
        for (skill_id, base_level) in roster.learned_levels() {
            if skill_id == default_id || !self.sim.world.skills.is_left_selectable(skill_id) {
                continue;
            }
            let Ok(level) = u8::try_from(base_level) else {
                continue;
            };
            if self.sim.world.skills.is_valid_skill_level(skill_id, level) {
                out.push((skill_id, level));
            }
        }
        out
    }

    /// Returns `(skill_id, level)` candidates for the Right skill popup (`0x0051a270`).
    pub fn right_skill_candidates(&self) -> Vec<(u16, u8)> {
        let mut out = Vec::new();
        let roster = self.effective_skill_roster();
        for (skill_id, base_level) in roster.learned_levels() {
            if !self.sim.world.skills.is_right_selectable(skill_id) {
                continue;
            }
            let Ok(level) = u8::try_from(base_level) else {
                continue;
            };
            if self.sim.world.skills.is_valid_skill_level(skill_id, level) {
                out.push((skill_id, level));
            }
        }
        out
    }

    fn resolve_learned_skill_level(&self, skill_id: u16, level: Option<u8>) -> Option<u8> {
        let base_lvl = self.effective_skill_level(skill_id)?;
        let resolved = match level {
            Some(explicit) => {
                if u16::from(explicit) > base_lvl {
                    return None;
                }
                explicit
            }
            None => u8::try_from(base_lvl).ok()?,
        };
        self.sim
            .world
            .skills
            .is_valid_skill_level(skill_id, resolved)
            .then_some(resolved)
    }

    /// Selects a skill for the Left slot (`0x0048aca0`), accepting `default_normal_attack_skill()`
    /// even if not in `local_skills`, or any learned `is_left_selectable` skill.
    pub fn select_left_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool {
        if skill_id == self.default_normal_attack_skill() {
            let resolved = level.unwrap_or(1);
            if resolved == 0 {
                return false;
            }
            if self.sim.world.skills.get(skill_id).is_some()
                && !self
                    .sim
                    .world
                    .skills
                    .is_valid_skill_level(skill_id, resolved)
            {
                return false;
            }
            self.left_skill = Some((skill_id, resolved));
            return true;
        }
        if !self.sim.world.skills.is_left_selectable(skill_id) {
            return false;
        }
        let Some(resolved) = self.resolve_learned_skill_level(skill_id, level) else {
            return false;
        };
        self.left_skill = Some((skill_id, resolved));
        true
    }

    /// Selects a skill for the Right slot (`0x0048abf0`), accepting learned `is_right_selectable`
    /// or active combat skills.
    pub fn select_right_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool {
        if !self.sim.world.skills.is_right_selectable(skill_id)
            && !self.is_active_combat_skill(skill_id)
        {
            return false;
        }
        let Some(resolved) = self.resolve_learned_skill_level(skill_id, level) else {
            return false;
        };
        self.right_skill = Some((skill_id, resolved));
        true
    }

    /// Selects a learned skill for the Right slot by ID (`0x0048abf0`, `0x006792b0`).
    ///
    /// Leaves `right_skill` unchanged and returns `false` if unlearned or invalid.
    pub fn select_skill(&mut self, skill_id: u16) -> bool {
        self.select_right_skill(skill_id, None)
    }

    /// Active combat styles only: `skill_type % 100` in `-1..=2` (`0x0046c30b..0x0046c3a1`).
    fn is_active_combat_skill(&self, skill_id: u16) -> bool {
        self.sim
            .world
            .skills
            .get(skill_id)
            .is_some_and(|def| matches!(def.skill_type % 100, -1..=2))
    }

    /// Auto-selects weapon-matched default normal attack for `left_skill` and the first
    /// learned `is_right_selectable` skill for `right_skill` when unset.
    fn try_auto_select_default_skill(&mut self) {
        if self.left_skill.is_none() {
            self.left_skill = Some((self.default_normal_attack_skill(), 1));
        }
        if self.right_skill.is_none() {
            if let Some((skill_id, level)) = self.right_skill_candidates().into_iter().next() {
                let _ = self.select_right_skill(skill_id, Some(level));
            }
        }
    }

    fn sync_left_skill_after_weapon_change(&mut self, prev_default_normal: u16) {
        let new_default_normal = self.default_normal_attack_skill();
        if prev_default_normal == new_default_normal {
            return;
        }
        let should_update = self.left_skill.is_none()
            || self
                .left_skill
                .is_some_and(|(id, _)| id == prev_default_normal);
        if should_update {
            self.left_skill = Some((new_default_normal, 1));
        }
    }

    fn reconcile_skill_selections(&mut self) {
        let roster = self.effective_skill_roster();
        let default_normal = self.default_normal_attack_skill();
        if let Some((skill_id, level)) = self.left_skill {
            if skill_id != default_normal {
                let eff = roster
                    .base_level(skill_id)
                    .and_then(|lvl| u8::try_from(lvl).ok())
                    .filter(|&lvl| self.sim.world.skills.is_valid_skill_level(skill_id, lvl));
                if let Some(eff) =
                    eff.filter(|_| self.sim.world.skills.is_left_selectable(skill_id))
                {
                    let clamped = level.clamp(1, eff);
                    self.left_skill = if self
                        .sim
                        .world
                        .skills
                        .is_valid_skill_level(skill_id, clamped)
                    {
                        Some((skill_id, clamped))
                    } else {
                        Some((skill_id, eff))
                    };
                } else {
                    self.left_skill = Some((default_normal, 1));
                }
            }
        }
        if let Some((skill_id, level)) = self.right_skill {
            let eff = roster
                .base_level(skill_id)
                .and_then(|lvl| u8::try_from(lvl).ok())
                .filter(|&lvl| self.sim.world.skills.is_valid_skill_level(skill_id, lvl));
            let selectable = self.sim.world.skills.is_right_selectable(skill_id)
                || self.is_active_combat_skill(skill_id);
            if let Some(eff) = eff.filter(|_| selectable) {
                let clamped = level.clamp(1, eff);
                self.right_skill = if self
                    .sim
                    .world
                    .skills
                    .is_valid_skill_level(skill_id, clamped)
                {
                    Some((skill_id, clamped))
                } else {
                    Some((skill_id, eff))
                };
            } else {
                self.right_skill = None;
            }
        }
        let skills = &self.sim.world.skills;
        self.skill_shortcuts.retain(|skill_id| {
            let active_combat = skills
                .get(skill_id)
                .is_some_and(|def| matches!(def.skill_type % 100, -1..=2));
            (skills.is_right_selectable(skill_id) || active_combat)
                && roster
                    .base_level(skill_id)
                    .and_then(|lvl| u8::try_from(lvl).ok())
                    .is_some_and(|eff| skills.is_valid_skill_level(skill_id, eff))
        });
        if let Some(chase) = self.pending_chase_attack {
            if chase.skill_id != default_normal && roster.base_level(chase.skill_id).is_none() {
                self.pending_chase_attack = None;
            }
        }
    }

    /// Uses `left_skill` for `MouseAction` and `right_skill` for `MouseForce1` / `MouseForce1Continue`. Legacy anchor: 0x0040c925.
    pub fn handle_combat_action(
        &mut self,
        action: crate::CombatAction,
        camera: &IsometricCamera,
        cursor_target_dw_id: Option<u32>,
        hovered_skill_id: Option<u16>,
    ) -> CombatInputOutcome {
        match action {
            crate::CombatAction::ShortcutSkill(slot) => {
                let Some(skill_id) = self.skill_shortcuts.get(slot) else {
                    return CombatInputOutcome::None;
                };
                if self.select_right_skill(skill_id, None) {
                    if let Some((id, lvl)) = self.right_skill {
                        CombatInputOutcome::SelectedSkill(id, lvl)
                    } else {
                        CombatInputOutcome::None
                    }
                } else {
                    CombatInputOutcome::None
                }
            }
            crate::CombatAction::DirectShortcutSkill(slot) => {
                let Some(skill_id) = hovered_skill_id else {
                    return CombatInputOutcome::None;
                };
                if self.skill_shortcuts.bind_direct(slot, skill_id) {
                    CombatInputOutcome::BoundShortcut { slot, skill_id }
                } else {
                    CombatInputOutcome::None
                }
            }
            crate::CombatAction::MouseForce1 { logical }
            | crate::CombatAction::MouseForce1Continue { logical } => {
                let continue_attack =
                    matches!(action, crate::CombatAction::MouseForce1Continue { .. });
                let Some((skill_id, _)) = self.right_skill else {
                    return CombatInputOutcome::None;
                };
                if let Some(target_dw_id) = cursor_target_dw_id {
                    self.cast_targeted_or_chase(skill_id, target_dw_id, continue_attack)
                } else {
                    self.pending_chase_attack = None;
                    self.follow_target_dw_id = None;
                    let actor_z = self
                        .sim
                        .world
                        .local_player
                        .and_then(|key| self.sim.world.get(key))
                        .map_or(0, |actor| actor.map_z);
                    let world =
                        camera.screen_to_world(ScreenCoord::new(logical.0, logical.1), actor_z);
                    let decision = self.request_cast(
                        skill_id,
                        CastTarget::GroundMps {
                            x: world.x,
                            y: world.y,
                        },
                    );
                    CombatInputOutcome::Cast(decision)
                }
            }
            crate::CombatAction::MouseAction { logical } => {
                if let Some(target_dw_id) = cursor_target_dw_id {
                    let Some((skill_id, _)) = self.left_skill else {
                        return CombatInputOutcome::None;
                    };
                    self.cast_targeted_or_chase(skill_id, target_dw_id, true)
                } else {
                    self.pending_chase_attack = None;
                    CombatInputOutcome::Moved(
                        self.request_click_move(camera, ScreenCoord::new(logical.0, logical.1)),
                    )
                }
            }
            crate::CombatAction::ShortcutUseItem(slot) => self.trigger_quickbar_slot(0, slot),
            crate::CombatAction::ShortcutUseItemByPage { slot, page } => {
                self.trigger_quickbar_slot(page.wrapping_sub(1), slot)
            }
            crate::CombatAction::OpenScreen(screen) => CombatInputOutcome::ScreenRequested(screen),
        }
    }

    /// Assigns or clears an observed QuickBar slot through the existing packet path. Legacy anchor: 0x0050ab00.
    pub fn assign_quickbar(
        &mut self,
        page: u8,
        col: u8,
        entry_type: u8,
        sub_param: u8,
        entry_id: i32,
    ) -> Option<jx2_protocol::C2sSetQuickBar> {
        if entry_type == 0 {
            return self.clear_quickbar(page, col);
        }
        let entry = jx2_combat::QuickBarSlotEntry {
            entry_type,
            sub_param,
            entry_id,
        };
        if !self.quickbar.assign(page, col, entry) {
            return None;
        }
        let pkt = jx2_protocol::C2sSetQuickBar::new(col, page, entry_type, sub_param, entry_id);
        self.outbound_packets.push(ClientPacket::SetQuickBar(pkt));
        Some(pkt)
    }

    /// Uses the item (`entry_type 5`, `entry_id` = item id) or selects the skill (`entry_type 4`, low 16 bits) bound at `(page, col)`.
    fn trigger_quickbar_slot(&mut self, page: u8, col: u8) -> CombatInputOutcome {
        if let Some(entry) = self.quickbar.get(page, col) {
            match entry.entry_type {
                5 => {
                    if let Ok(item_id) = u32::try_from(entry.entry_id) {
                        let _ = self.request_use_bag_item(item_id);
                    }
                }
                4 => {
                    let skill_id = entry.entry_id as u16;
                    let chosen = (entry.sub_param > 0).then_some(entry.sub_param);
                    let is_type_25 = self
                        .sim
                        .world
                        .skills
                        .get(skill_id)
                        .is_some_and(|def| def.skill_type % 100 == 25);
                    if is_type_25 {
                        if let Some(level) = self.resolve_learned_skill_level(skill_id, chosen) {
                            let now_tick = self.sim.world.current_tick;
                            if self.sim.world.cooldowns.remaining_ticks(
                                skill_id,
                                now_tick,
                                &self.sim.world.skill_mutex,
                            ) == 0
                            {
                                if let Some(npc_id) = self.local_player_dw_id() {
                                    self.outbound_packets
                                        .push(ClientPacket::NpcImmedCommandSync(
                                            C2sNpcImmedCommandSync {
                                                npc_id,
                                                cmd_kind: NpcCommandKind::from(0x11),
                                                param_x: i32::from(skill_id),
                                                param_y: i32::from(level),
                                                param_z: 0,
                                            },
                                        ));
                                    let delay_ticks =
                                        self.resolve_skill_cast_interval(skill_id, level);
                                    self.sim.world.record_local_skill_cooldown(
                                        skill_id,
                                        now_tick,
                                        0,
                                        delay_ticks,
                                    );
                                }
                            }
                        }
                    } else {
                        let _ = self.select_right_skill(skill_id, chosen);
                    }
                }
                _ => {}
            }
        }
        CombatInputOutcome::QuickBarTriggered(col)
    }

    /// Clears an observed QuickBar slot through the existing packet path. Legacy anchor: 0x00417e37.
    pub fn clear_quickbar(&mut self, page: u8, col: u8) -> Option<jx2_protocol::C2sSetQuickBar> {
        if !self.quickbar.clear(page, col) {
            return None;
        }
        let pkt = jx2_protocol::C2sSetQuickBar::new(col, page, 0, 0, 0);
        self.outbound_packets.push(ClientPacket::SetQuickBar(pkt));
        Some(pkt)
    }

    /// Returns the 8 slot views for `page` with live cooldown fractions.
    pub fn quickbar_page_views(&self, page: u8) -> Vec<jx2_combat::QuickBarSlotView> {
        self.quickbar.page_views(
            page,
            &self.sim.world.cooldowns,
            &self.sim.world.skill_mutex,
            self.sim.loop_rate,
        )
    }

    /// Returns elapsed cooldown progress in `0.0..1.0` for `skill_id`, or `1.0` when ready or unlearned.
    ///
    /// Legacy anchor: `KSkillResManager::DrawSkillIcon` (`0x00466a11`) + `GetSkillCooldownProgress` (`0x0051a360`).
    pub fn skill_cooldown_progress(&self, skill_id: u16) -> f32 {
        if self.effective_skill_level(skill_id).is_none() {
            return 1.0;
        }
        self.sim.world.cooldowns.cooldown_progress(
            skill_id,
            self.sim.world.current_tick,
            &self.sim.world.skill_mutex,
        )
    }

    fn resolve_skill_cast_interval(&self, skill_id: u16, skill_level: u8) -> i32 {
        self.sim.resolve_skill_cast_interval(skill_id, skill_level)
    }

    /// Splits a stripped `Standard4` GameServer S2C TCP burst frame into subpackets and feeds
    /// each subpacket through [`Self::feed_network_frame`].
    /// See `docs/evidence/gameserver-s2c-demux-and-handshake.md`.
    pub fn feed_tcp_frame(&mut self, frame: &[u8]) -> TcpFrameSummary {
        let split = jx2_protocol::split_s2c_tcp_frame(frame);
        let unconsumed_bytes = frame.len().saturating_sub(split.unconsumed_offset);
        if let Some(err) = split.error {
            tracing::warn!(
                unconsumed = unconsumed_bytes,
                error = ?err,
                "S2C TCP burst split error"
            );
        }

        let mut summary = TcpFrameSummary {
            packets_split: split.packets.len(),
            unconsumed_bytes,
            ..TcpFrameSummary::default()
        };

        for pkt in split.packets {
            if pkt.first() == Some(&0x21) {
                summary.saw_sync_end = true;
            }
            match self.feed_network_frame_inner(pkt) {
                Ok(_) => summary.packets_handled += 1,
                Err(err) => {
                    summary.packets_failed += 1;
                    tracing::warn!(
                        opcode = pkt.first().copied(),
                        len = pkt.len(),
                        error = ?err,
                        "S2C subpacket decode error"
                    );
                }
            }
        }

        summary
    }

    /// Decodes one S2C frame, routes QuickBar, quest (`SyncTaskValue`, `GTaskStateSync`), chat
    /// (`ChatChannel`, `DynChannelSync`, `NewTongHandler`), and configured item updates, forwards
    /// world packets to `WorldSimulation::apply_decoded_server_packet`, resets combat, item,
    /// quest, and chat session state on role transitions, and applies visual position reconciliation
    /// events.
    pub fn feed_network_frame(&mut self, frame: &[u8]) -> bool {
        self.feed_network_frame_inner(frame).unwrap_or(false)
    }

    // Traffic stays at debug; transitions are info; an unparsed opcode warns once per session.
    fn trace_s2c_packet(&mut self, packet: &ServerPacket, frame_len: usize) {
        match packet {
            ServerPacket::RawUnknown { opcode, payload } => {
                if self.warned_unknown_s2c.insert(*opcode) {
                    tracing::warn!(
                        opcode = format_args!("{opcode:#04x}"),
                        len = payload.len() + 1,
                        "S2C opcode has no parser"
                    );
                }
            }
            ServerPacket::SyncWorld(p) => tracing::info!(
                subworld_id = p.subworld_id,
                region_id = p.region_id,
                "S2C SyncWorld"
            ),
            ServerPacket::SyncEnd => tracing::info!(
                learned_skills = self.sim.world.local_skills.learned_levels().count(),
                "S2C SyncEnd"
            ),
            ServerPacket::OpenUiSync(p) => {
                tracing::info!(ui_id = p.ui_id, param = p.param, "S2C OpenUiSync")
            }
            ServerPacket::ItemMoveRejected(_) => tracing::warn!("S2C ItemMoveRejected"),
            other => tracing::debug!(opcode = other.opcode(), len = frame_len, "S2C packet"),
        }
    }

    fn feed_network_frame_inner(
        &mut self,
        frame: &[u8],
    ) -> Result<bool, jx2_protocol::ProtocolError> {
        let prev_local_dw_id = self.local_player_dw_id();
        let prev_riding = self.local_player_riding();
        let prev_local_dead = self.is_local_player_dead();
        let prev_local_stall_state = self.local_player_stall_state();
        let watched_seller_id = self.buyer_stall.watched_seller_dw_id();
        let prev_watched_seller_stall_state =
            watched_seller_id.and_then(|id| self.sim.world.entity_stall_state(id));
        let packet = match self.sim.dispatcher.decode_s2c(frame) {
            Ok(packet) => packet,
            Err(err) => {
                self.sync_reconciler_events();
                return Err(err);
            }
        };
        self.trace_s2c_packet(&packet, frame.len());
        let prev_default_normal = self.default_normal_attack_skill();
        let prev_effective_roster = match &packet {
            ServerPacket::ItemSync(_)
            | ServerPacket::ItemMoved(_)
            | ServerPacket::ItemRemove(_)
            | ServerPacket::IdentifyItemSync(_)
            | ServerPacket::PlayerAttrSync(_)
            | ServerPacket::PlayerNormalSync(_)
            | ServerPacket::NpcTagValueSync(_)
            | ServerPacket::PlayerRebornSync(_) => true,
            ServerPacket::SyncTaskValue(p) => p.task_id == 0x602,
            ServerPacket::NpcNormalSync(p) => self.local_player_dw_id() == Some(p.id),
            _ => false,
        }
        .then(|| self.effective_skill_roster());

        let applied = match &packet {
            ServerPacket::SyncEnd => {
                // Single owner of C2S 0x22 handshake reply (docs/evidence/gameserver-s2c-demux-and-handshake.md §4).
                self.sync_end_received = true;
                self.outbound_packets.push(ClientPacket::SyncEnd);
                self.outbound_packets
                    .extend(DEFAULT_CHANNEL_SUBSCRIPTIONS.iter().map(|name| {
                        ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel {
                            channel_name: (*name).to_string(),
                        })
                    }));
                true
            }
            ServerPacket::SyncTime {
                client_tick,
                server_tick,
            } => {
                self.last_sync_time_tick = Some(*client_tick);
                self.server_tick = Some(*server_tick);
                true
            }
            ServerPacket::SyncFrame { frame } => {
                self.server_frame = Some(*frame);
                true
            }
            ServerPacket::QuickBarSync(p) => {
                self.handle_quickbar_sync(*p);
                true
            }
            ServerPacket::ItemSync(p) if self.items.is_some() => {
                self.handle_item_sync(frame, p);
                true
            }
            ServerPacket::ItemMoved(p) if self.items.is_some() => {
                self.handle_item_moved(*p);
                true
            }
            ServerPacket::ItemCountSync(p) if self.items.is_some() => {
                self.handle_item_count_sync(*p);
                true
            }
            ServerPacket::ItemDurabilitySync(p) if self.items.is_some() => {
                self.handle_item_durability_sync(*p);
                true
            }
            ServerPacket::ItemRemove(p) if self.items.is_some() => {
                self.handle_item_remove(*p);
                true
            }
            ServerPacket::ItemMoveRejected(_) if self.items.is_some() => {
                let continue_sort = if let Some(session) = self.items.as_mut() {
                    session.pending_move = None;
                    if let Some(sort) = session.active_sort.as_mut() {
                        // Legacy `0x004e827e` clears only the wait flag; skip rejected step and continue.
                        sort.in_flight = None;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if continue_sort {
                    self.dispatch_next_bag_sort_step();
                }
                true
            }
            ServerPacket::ItemSessionReset(_) if self.items.is_some() => {
                self.seller_stall.reset();
                self.buyer_stall.reset();
                self.storage.close_local();
                self.shop.close_local();
                self.equip_shop.close_local();
                self.ib_shop.reset();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
                self.reset_item_session();
                self.sim.apply_decoded_server_packet(&packet)
            }
            ServerPacket::ObjRemove(p) => {
                if self.pending_pickup_obj_id == Some(p.obj_id) {
                    self.pending_pickup_obj_id = None;
                }
                self.sim.apply_decoded_server_packet(&packet)
            }
            ServerPacket::NpcRemoveSync(p) => {
                if self
                    .pending_chase_attack
                    .is_some_and(|chase| chase.target_dw_id == p.id)
                {
                    self.pending_chase_attack = None;
                }
                if self.follow_target_dw_id == Some(p.id) {
                    self.follow_target_dw_id = None;
                }
                self.sim.apply_decoded_server_packet(&packet)
            }
            ServerPacket::NpcDeathSync(p) => {
                if self.local_player_dw_id() == Some(p.id) {
                    self.mount_channel = None;
                }
                if self
                    .pending_chase_attack
                    .is_some_and(|chase| chase.target_dw_id == p.id)
                {
                    self.pending_chase_attack = None;
                }
                if self.follow_target_dw_id == Some(p.id) {
                    self.follow_target_dw_id = None;
                }
                self.sim.apply_decoded_server_packet(&packet)
            }
            ServerPacket::SyncWorld(p) => {
                let new_map_id = u16::try_from(p.subworld_id).ok();
                self.mount_channel = None;
                self.energy_recover_ticks = 0;
                self.sit_requested = false;
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                self.pending_chase_attack = None;
                self.follow_target_dw_id = None;
                self.pending_wayout_sel_chain = None;
                self.pending_wayout_npc = None;
                self.pending_waypoint_sync = None;
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
                self.cmd_emitter.reset();
                self.npc_dialog.clear_all();
                self.common_input = None;
                self.clear_buyer_stall_room();
                self.buyer_stall.reset();
                self.seller_stall.on_local_stall_state_changed(0);
                self.storage.close_local();
                self.shop.close_local();
                self.equip_shop.close_local();
                self.ib_shop.close_local();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
                self.trade.reset();
                self.clear_trade_rooms();
                self.outbound_packets
                    .retain(|pkt| !matches!(pkt, ClientPacket::Trade(_)));
                let ok = self.sim.apply_decoded_server_packet(&packet);
                match new_map_id.and_then(|id| self.auto_move.advance_cross_map_on_map_change(id)) {
                    Some(CrossMapAdvance::NextHop) => {
                        self.pending_cross_map_resume =
                            new_map_id.map(|map_id| PendingCrossMapResume::NextHop { map_id });
                    }
                    Some(CrossMapAdvance::ArrivedFinalMap { dest_mps }) => {
                        if let Some(dest_mps) = dest_mps {
                            self.pending_cross_map_resume = new_map_id.map(|map_id| {
                                PendingCrossMapResume::FinalWalk { map_id, dest_mps }
                            });
                        } else {
                            self.pending_cross_map_resume = None;
                            self.cross_map_owner_dw_id = None;
                        }
                    }
                    Some(CrossMapAdvance::UnexpectedMap) | None => {
                        self.pending_cross_map_resume = None;
                        self.cross_map_owner_dw_id = None;
                        if self.auto_move.is_active() || self.auto_move.cross_map_plan().is_some() {
                            self.auto_move.cancel();
                        }
                    }
                }
                ok
            }
            ServerPacket::PlayerShowChat(p) => match p.as_dialog_view() {
                Some(PlayerShowChatDialogView::Talk {
                    pages,
                    str_ids,
                    dw_param,
                    b_str_id,
                    b_callback,
                }) => {
                    let resolved_pages = if b_str_id != 0 {
                        pages
                            .into_iter()
                            .enumerate()
                            .map(|(idx, raw)| {
                                str_ids
                                    .get(idx)
                                    .copied()
                                    .and_then(|id| u16::try_from(id).ok())
                                    .and_then(|k| self.string_resources.get(k))
                                    .map(str::to_owned)
                                    .unwrap_or(raw)
                            })
                            .collect()
                    } else {
                        pages
                    };
                    let speaker_npc_id = self.npc_dialog.last_talk_npc_id();
                    tracing::info!(dw_param, b_str_id, b_callback, "NPC Talk dialog opened");
                    self.npc_dialog.open_talk_extended(
                        speaker_npc_id,
                        None,
                        resolved_pages,
                        dw_param,
                        b_callback,
                    );
                    true
                }
                Some(PlayerShowChatDialogView::Say {
                    dialog_param,
                    str_id,
                    question,
                    options,
                }) => {
                    let resolved_question = if str_id != 0 && question.is_empty() {
                        u16::try_from(str_id)
                            .ok()
                            .and_then(|k| self.string_resources.get(k))
                            .map(str::to_owned)
                            .unwrap_or(question)
                    } else {
                        question
                    };
                    if !self.try_intercept_wayout_say(dialog_param, &resolved_question, &options) {
                        let speaker_npc_id = self.npc_dialog.last_talk_npc_id();
                        tracing::info!(dialog_param, str_id, "NPC Say dialog opened");
                        self.npc_dialog.open_say_standard(
                            speaker_npc_id,
                            None,
                            dialog_param,
                            resolved_question,
                            options,
                        );
                    }
                    true
                }
                None => match p.msg_type {
                    9 => {
                        if let Some(clean) = resolve_show_chat_text(&self.string_resources, p) {
                            self.chat.push_system_message(clean);
                        }
                        true
                    }
                    2..=4 => {
                        if let Some(clean) = resolve_show_chat_text(&self.string_resources, p) {
                            self.news_marquee.push(clean, self.session_clock_ms);
                        }
                        true
                    }
                    5..=8 => {
                        if let Some(effect) =
                            classify_show_chat_side_effect(p.msg_type, p.flag1, &p.msg)
                        {
                            match effect {
                                ShowChatSideEffect::Noop => {}
                                ShowChatSideEffect::PlayMusic { path, looped } => {
                                    self.pending_audio_effects
                                        .push_back(ShowChatAudioEvent::PlayMusic { path, looped });
                                }
                                ShowChatSideEffect::PlaySound { path } => {
                                    self.pending_audio_effects
                                        .push_back(ShowChatAudioEvent::PlaySound { path });
                                }
                                ShowChatSideEffect::DoScript(script) => {
                                    self.apply_do_script(&script);
                                }
                            }
                        }
                        true
                    }
                    _ => self.sim.apply_decoded_server_packet(&packet),
                },
            },
            // S2C 0x7a is BattleReportSync (`CDC 0x7c` -> `KUiBattle`), never EquipShop;
            // see docs/evidence/server-driven-ui-and-s2c-multiplexers.md §1.
            ServerPacket::BattleReportSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::BattleReportSync(p.clone()));
                true
            }
            ServerPacket::DoScript(p) => {
                let mut payload = jx2_data::utf8_to_tcvn3(&p.script);
                payload.push(0);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::BattleReportSync(S2cBattleReportSync::new(
                        payload,
                    )));
                true
            }
            ServerPacket::CountDownDialog(p) => {
                self.npc_dialog.on_countdown_dialog(p);
                self.countdown_tick_ms_rem = 0;
                true
            }
            ServerPacket::CommonInputPrompt(p) => {
                self.common_input = Some(CommonInputView::from_packet(p));
                true
            }
            ServerPacket::SyncTaskValue(p) => {
                self.quest.set_task_value(p.task_id, p.value);
                self.sim.world.apply_meridian_task(p.task_id, p.value);
                self.sim.world.apply_fair_task(p.task_id, p.value);
                if p.task_id == 0x602 {
                    self.sim.world.set_local_task_0x602(p.value);
                }
                true
            }
            ServerPacket::FriendRelationSync(p) => {
                self.friends.apply_friend_relation_sync(p);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::FriendRelationSync(p.clone()));
                true
            }
            ServerPacket::MailOperation(p) => {
                if let Some(ev) = jx2_social::S2cMailEvent::from_wire(p) {
                    self.mail.apply_mail_event(&ev);
                }
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::MailOperation(p.clone()));
                true
            }
            ServerPacket::MasterPrenticeSync(p) => {
                let local_name = self.local_player_name().map(str::to_owned);
                let state = self
                    .master_prentice
                    .get_or_insert_with(MasterPrenticeState::default);
                let prev_ctrl = state.control_refresh_count;
                state.apply_packet(p, local_name.as_deref());
                if state.control_refresh_count != prev_ctrl {
                    self.master_prentice_control_epoch =
                        self.master_prentice_control_epoch.wrapping_add(1);
                }
                self.master_prentice_epoch = self.master_prentice_epoch.wrapping_add(1);
                true
            }
            ServerPacket::GTaskStateSync(p) => {
                self.quest
                    .set_gtask_state(p.category, p.slot_id, p.state_flag);
                if p.state_flag == 0 {
                    self.quest.prune_unmatched_progress(&self.quest_catalog);
                }
                true
            }
            ServerPacket::TaskProgressText(p) => {
                if p.msg_id == S2cTaskProgressText::QUEST_PROGRESS_MSG_ID {
                    self.quest.update_progress_text(&p.text);
                }
                self.push_resolved_system_message(p.msg_id, &[&p.text]);
                true
            }
            ServerPacket::TaskProgressPacked(p) => {
                if p.msg_id == S2cTaskProgressPacked::QUEST_PROGRESS_MSG_ID {
                    self.quest
                        .update_target_progress(&p.target_name, p.cur_val, p.max_val);
                }
                self.push_resolved_system_message(
                    p.msg_id,
                    &[&format!("{} {}/{}", p.target_name, p.cur_val, p.max_val)],
                );
                true
            }
            ServerPacket::ChatChannel(p) => {
                let local_name = self.local_player_name().map(str::to_owned);
                let delivered = self
                    .chat
                    .apply_chat_channel_with_blacklist(p, &self.friends);
                if let S2cChatChannel::NotifyChannelId { channel_id, .. } = p {
                    if self.sync_end_received && *channel_id != jx2_social::WHISPER_CHANNEL_SENTINEL
                    {
                        self.outbound_packets.push(ClientPacket::ExtendChat(
                            C2sExtendChat::ChannelCostToggle {
                                channel_id: *channel_id,
                                param: CHANNEL_COST_TOGGLE_PARAM,
                            },
                        ));
                    }
                }
                let bubble_target = match p {
                    S2cChatChannel::ChannelMessage {
                        sender,
                        channel_id,
                        message,
                    } if self.chat.channel_kind(*channel_id)
                        == Some(jx2_social::ChatChannelKind::Nearby) =>
                    {
                        Some((sender.as_str(), message))
                    }
                    S2cChatChannel::ChannelReceipt {
                        status,
                        channel_id,
                        message,
                    } if *status != 1
                        && self.chat.channel_kind(*channel_id)
                            == Some(jx2_social::ChatChannelKind::Nearby) =>
                    {
                        local_name.as_deref().map(|name| (name, message))
                    }
                    _ => None,
                };
                if let Some((sender_name, message)) = bubble_target.filter(|_| delivered) {
                    let current_tick = self.sim.world.current_tick;
                    let _ = self.sim.world.set_player_chat_bubble_by_name(
                        sender_name,
                        message.clone(),
                        current_tick,
                    );
                }
                true
            }
            ServerPacket::DynChannelSync(p) => {
                self.chat.apply_dyn_channel(p);
                true
            }
            ServerPacket::NewTongHandler(ref p) => {
                self.chat.apply_tong_handler(p);
                let local_name = self.local_player_name().map(str::to_owned);
                let in_guild = self
                    .sim
                    .world
                    .local_player
                    .and_then(|k| self.sim.world.get(k))
                    .map(|entity| {
                        !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0
                    });
                if let Some(in_guild) = in_guild {
                    match self
                        .guild
                        .apply_telemetry_or_notice(p, local_name.as_deref())
                    {
                        jx2_social::GuildMembershipEffect::ApplyBaseInfo => {
                            if let S2cNewTongHandler::BaseInfo(info) = p {
                                self.sim.world.apply_local_tong_base_info(
                                    info.tong_name.clone(),
                                    info.duty_title.clone(),
                                    info.tong_figure,
                                    info.tong_flag,
                                );
                            }
                        }
                        jx2_social::GuildMembershipEffect::ClearMembership => {
                            self.sim.world.clear_local_tong_identity();
                        }
                        jx2_social::GuildMembershipEffect::None => {}
                    }
                    // Drain queued RelayListReady entries (`0x62` sub `0x08`, `0x005a46c0`) unconditionally
                    // so non-guild entries cannot linger; emit `C2S 0x48` sub `0x06` only when `in_guild`.
                    let pending = self.guild.take_pending_relay_lists();
                    if in_guild {
                        for (list_kind, list_id) in pending {
                            if matches!(list_kind, 1..=6 | 8..=11) {
                                self.outbound_packets.push(ClientPacket::NewTongHandler(
                                    C2sNewTongHandler::FetchRelayList { list_kind, list_id },
                                ));
                            }
                        }
                    }
                }
                true
            }
            ServerPacket::TeamSync(p) => {
                let pre = self.team_sync_snapshot();
                let applied = self.sim.apply_decoded_server_packet(&packet);
                let post = self.team_sync_snapshot();
                if let Ok(ev) = p.decode_event() {
                    self.apply_party_team_sync_event(&ev, &pre, &post);
                }
                applied
            }
            ServerPacket::BagSilverSync(p) => {
                let _ = self.silver.set_bag_silver(p.new_bag_silver);
                self.buyer_stall.on_buy_commit_or_resync();
                true
            }
            ServerPacket::StorageSilverSync(p) => {
                let _ = self.silver.set_storage_silver(p.new_storage_silver);
                true
            }
            ServerPacket::ExchangeMoney(p) => {
                let _ = self.silver.apply_exchange(p.src_room, p.dst_room, p.amount);
                true
            }
            ServerPacket::StallAdvSync(p) => {
                self.sim
                    .world
                    .set_entity_stall_banner(p.npc_dw_id, p.adv.clone());
                if self.local_player_dw_id() == Some(p.npc_dw_id) {
                    self.seller_stall.on_banner_synced(p.adv.clone());
                }
                self.buyer_stall.on_banner_updated(p.npc_dw_id, &p.adv);
                true
            }
            ServerPacket::StallRestoreSync(p) => {
                self.seller_stall.apply_restore(p.adv.clone(), &p.items);
                if let Some(local_dw_id) = self.local_player_dw_id() {
                    self.sim
                        .world
                        .set_entity_stall_banner(local_dw_id, p.adv.clone());
                }
                self.sync_room7_prices_from_seller_stall();
                true
            }
            ServerPacket::OpenUiSync(p) => {
                if p.ui_id == S2cOpenUiSync::UI_ID_STALL && p.param == 0x0001 {
                    let banner = self
                        .buyer_stall
                        .watched_seller_dw_id()
                        .and_then(|id| self.sim.world.entity_stall_banner(id))
                        .unwrap_or_default()
                        .to_owned();
                    self.buyer_stall.on_open_ui_stall(banner);
                } else if p.ui_id == S2cOpenUiSync::UI_ID_SKILL {
                    match p.param {
                        0 => {
                            self.pending_skill_ui_sync = Some(PendingSkillUiCommand::Close);
                        }
                        1 => {
                            self.pending_skill_ui_sync =
                                Some(PendingSkillUiCommand::Open { learn_mode: false });
                        }
                        2 => {
                            self.pending_skill_ui_sync =
                                Some(PendingSkillUiCommand::Open { learn_mode: true });
                        }
                        _ => {}
                    }
                }
                self.pending_open_ui.push_back(*p);
                true
            }
            ServerPacket::LifeSkillSync(p) => {
                self.life_skills.apply_sync(*p);
                true
            }
            ServerPacket::LifeSkillRecipeAdd(p) => {
                self.life_skills.add_recipe(p.recipe_id);
                true
            }
            ServerPacket::LifeSkillRecipeRemove(p) => {
                self.life_skills.remove_recipe(p.recipe_id);
                true
            }
            ServerPacket::LifeSkillLearnSync(p) => {
                self.life_skills.apply_learn(p.skill_type, p.skill_id);
                true
            }
            ServerPacket::LifeSkillUpdateSync(p) => {
                self.life_skills
                    .apply_exp_update(p.skill_type, p.skill_id, p.exp_or_val);
                true
            }
            ServerPacket::LifeSkillNotifySync(p) => {
                self.life_skills.apply_notify(p.p1, p.p2);
                true
            }
            ServerPacket::BookPracticeSync(p) => {
                self.handle_book_practice_sync(p.item_id);
                true
            }
            ServerPacket::OpenSaleSync(p) => {
                let valid_shop = self
                    .shop_catalog
                    .as_ref()
                    .is_none_or(|catalog| usize::from(p.shop_id) < catalog.shop_count());
                if valid_shop {
                    self.close_npc_dialog_local();
                    self.storage.close_local();
                    self.equip_shop.close_local();
                    self.shop.on_open_sale(p.shop_id, p.price_rate);
                }
                true
            }
            ServerPacket::IdentifyItemSync(p) => {
                self.handle_identify_item_sync(*p);
                true
            }
            ServerPacket::OpenStoreBoxSync(p) => {
                self.close_npc_dialog_local();
                self.shop.close_local();
                self.equip_shop.close_local();
                self.storage.on_open_store_box(p.box_state);
                true
            }
            ServerPacket::BoxOperationSync(p) => {
                self.storage
                    .on_box_operation_sync(p.op_code, p.box_state, p.result_code);
                true
            }
            ServerPacket::TradeApplySync(p) => {
                let requester_name = self.entity_display_name(p.requester_dw_id);
                let is_busy = self.is_local_player_trade_busy();
                if let Some(auto_decline) =
                    self.trade
                        .on_trade_apply(p.requester_dw_id, requester_name, is_busy)
                {
                    self.outbound_packets
                        .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(auto_decline)));
                }
                true
            }
            ServerPacket::TradeStartSync(p) => {
                self.clear_trade_rooms();
                let partner_name = if p.partner_level_or_zero != 0 {
                    self.entity_display_name(p.partner_dw_id)
                } else {
                    String::new()
                };
                self.trade.on_trade_start(
                    p.partner_level_or_zero,
                    p.partner_dw_id,
                    partner_name,
                    self.session_clock_ms,
                );
                // TODO(FEAT-17-11-01): populate caps once S2C balance sync (U-1) is verified.
                self.trade.set_extra_currency_balances(None, None, None);
                true
            }
            ServerPacket::TradeMoneySync(p) => {
                self.trade
                    .on_partner_money_changed(p.partner_silver, self.session_clock_ms);
                true
            }
            ServerPacket::TradeStateSync(p) => {
                if self.trade.on_trade_state(p.state, self.session_clock_ms) {
                    self.clear_trade_rooms();
                }
                true
            }
            ServerPacket::SystemMessageId(p) => {
                self.trade.on_system_message(p.msg_id);
                if let Some(raw) = self.string_resources.get(p.msg_id) {
                    if !raw.contains("%s") && !raw.contains("%d") {
                        self.chat.push_system_message(strip_color_tags(raw));
                    }
                }
                true
            }
            ServerPacket::SystemMessageText(p) => {
                self.chat.push_system_message(strip_color_tags(&p.text));
                true
            }
            ServerPacket::SystemMessageParam(p) => {
                tracing::debug!(param = p.param, "S2C 0x66 system message");
                let text = format_system_message_param(p.param, &p.text);
                self.chat.push_system_message(text.clone());
                self.system_message_events.push_back(SystemMessageEvent {
                    param: p.param,
                    text,
                });
                true
            }
            ServerPacket::PlayerFactionSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::PlayerFactionSync(*p));
                true
            }
            ServerPacket::NpcBattleStateSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::NpcBattleStateSync(*p));
                true
            }
            ServerPacket::NotifyBig(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::NotifyBig(*p));
                true
            }
            ServerPacket::AttributeSetSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::AttributeSetSync(*p));
                // Forward S2C 0x70 into WorldSync::on_attribute_set_sync so packed 32-bit
                // cooldown/speed slots reach WorldState::entity_attrs.
                let _ = self.sim.apply_decoded_server_packet(&packet);
                true
            }
            ServerPacket::TongBaseRefresh(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::TongBaseRefresh(*p));
                self.refresh_guild_base_on_tong_refresh();
                true
            }
            ServerPacket::ServerGateMessageSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::ServerGateMessageSync(p.as_ref().clone()));
                true
            }
            ServerPacket::AntiAddictionSync(p) => {
                self.sim.apply_decoded_server_packet(&packet);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::AntiAddictionSync(*p));
                true
            }
            ServerPacket::PlayerSaveBlobSync(p) => {
                self.sim.apply_decoded_server_packet(&packet);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::PlayerSaveBlobSync(p.clone()));
                true
            }
            ServerPacket::SubsystemDataSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::SubsystemDataSync(p.as_ref().clone()));
                true
            }
            ServerPacket::UiNoticeSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::UiNoticeSync(p.clone()));
                true
            }
            ServerPacket::GTaskNotify(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::GTaskNotify(*p));
                true
            }
            ServerPacket::InteractiveRequest(p) => {
                self.interactive.pending_request = Some(IncomingInteractiveRequest {
                    action_id: p.action_id,
                    requester_id: p.requester_id,
                });
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveRequest(*p));
                true
            }
            ServerPacket::InteractiveResponse(p) => {
                self.interactive.last_response = Some(*p);
                // Legacy `0x004ec2a0` -> `0x511420` (special `action_id == 4` Propose); track active pair when accepted.
                if p.reply != 0 {
                    self.interactive.active_pair = Some((p.requester_id, p.target_id, p.action_id));
                }
                if self
                    .interactive
                    .pending_request
                    .is_some_and(|r| r.requester_id == p.requester_id)
                {
                    self.interactive.pending_request = None;
                }
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveResponse(*p));
                true
            }
            ServerPacket::InteractiveCleanSync(p) => {
                let clear_all = p.id1 == 0 && p.id2 == 0;
                if self.interactive.pending_request.is_some_and(|r| {
                    clear_all || r.requester_id == p.id1 || r.requester_id == p.id2
                }) {
                    self.interactive.pending_request = None;
                }
                if self.interactive.active_pair.is_some_and(|(a, b, _)| {
                    clear_all || a == p.id1 || a == p.id2 || b == p.id1 || b == p.id2
                }) {
                    self.interactive.active_pair = None;
                }
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveCleanSync(*p));
                true
            }
            ServerPacket::InteractiveFlagSync(p) => {
                self.interactive.last_flag_sync = Some(*p);
                // Legacy `0x004ec470` -> `0x49bc70` sets/clears `KNpc` flag `0x2000_0000` on `entity_id`.
                if let Some(entity) = self
                    .sim
                    .world
                    .get_by_dw_id(p.entity_id)
                    .and_then(|k| self.sim.world.get_mut(k))
                {
                    if p.flag_val != 0 {
                        entity.entity_flags |= 0x2000_0000;
                    } else {
                        entity.entity_flags &= !0x2000_0000;
                    }
                }
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveFlagSync(*p));
                true
            }
            ServerPacket::IbShopSortListSync(p) => {
                self.ib_shop.apply_sort_list(p);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::IbShopSortListSync(p.clone()));
                true
            }
            ServerPacket::IbShopPageSync(p) => {
                self.ib_shop.apply_page_sync(p);
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::IbShopPageSync(p.clone()));
                true
            }
            ServerPacket::OpenIbShopSync(p) => {
                self.parity_s2c_events
                    .push_back(ParityS2cEvent::OpenIbShop(*p));
                true
            }
            ServerPacket::SystemMessageFormat2(p) => {
                self.push_resolved_system_message(p.msg_id, &[&p.arg1, &p.arg2]);
                true
            }
            // L3 + U-3 (`0x004e868c..0x004e89bd`): S2C 0x32/0x2b updates protection flags and retries.
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x2b && self.items.is_some() => {
                let [kind_lo, kind_hi, result_lo, result_hi] = p.value.to_le_bytes();
                let kind = u16::from_le_bytes([kind_lo, kind_hi]);
                let result = u16::from_le_bytes([result_lo, result_hi]);
                if let Some(items) = self.items.as_mut() {
                    match kind {
                        0 => {
                            let enabled = result != 0;
                            items.item_protection_enabled = Some(enabled);
                            if !enabled {
                                items.item_protection_unlocked = false;
                            }
                        }
                        1 | 0x0e => {
                            if result == 1 {
                                items.item_protection_enabled = Some(true);
                            }
                        }
                        2 => {
                            items.item_protection_unlocked = false;
                            if result != 1 {
                                if let Some(retries) = items.item_protection_retries.as_mut() {
                                    *retries = retries.saturating_sub(1);
                                }
                            }
                        }
                        5 => {
                            let enabled = result == 0;
                            items.item_protection_enabled = Some(enabled);
                            if !enabled {
                                items.item_protection_unlocked = false;
                            }
                        }
                        6 | 0x0d => {
                            if result == 1 {
                                items.item_protection_unlocked = true;
                            } else {
                                items.item_protection_unlocked = false;
                                if let Some(retries) = items.item_protection_retries.as_mut() {
                                    *retries = retries.saturating_sub(1);
                                }
                            }
                        }
                        8 => {
                            items.item_protection_retries = Some(result as u8);
                        }
                        0x0b if result == 0 => {
                            if let Some(retries) = items.item_protection_retries.as_mut() {
                                *retries = retries.saturating_sub(1);
                            }
                        }
                        _ => {}
                    }
                    if let Some(pending) = items.pending_item_protection {
                        if kind == u16::from(pending.wire_op()) {
                            items.pending_item_protection = None;
                            items.last_item_protection_outcome =
                                Some(ItemProtectionOutcome::from_server(
                                    pending,
                                    result,
                                    items.item_protection_retries,
                                ));
                        }
                    }
                }
                true
            }
            // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§4.2, 0x004e928e -> 0x005a6c40).
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x44 => {
                self.energy_recover_ticks = p.value.max(0) as u32;
                true
            }
            // See docs/evidence/trade-stall-screen-contract.md §2.3 for partner offer subcodes.
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x1e => {
                self.trade
                    .on_partner_high_yinpiao_changed(p.value, self.session_clock_ms);
                true
            }
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x1f => {
                self.trade
                    .on_partner_low_yinpiao_changed(p.value, self.session_clock_ms);
                true
            }
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x2f => {
                self.trade
                    .on_partner_special_currency_changed(p.value, self.session_clock_ms);
                true
            }
            _ => self.sim.apply_decoded_server_packet(&packet),
        };

        if matches!(packet, ServerPacket::PlayerAttrSync(_)) {
            self.try_auto_select_default_skill();
        }
        for momentum in self.sim.world.drain_momentum_notifications() {
            self.parity_s2c_events
                .push_back(ParityS2cEvent::MomentumChanged(momentum));
        }
        self.sync_left_skill_after_weapon_change(prev_default_normal);
        if let Some(prev_roster) = prev_effective_roster {
            if prev_roster != self.effective_skill_roster() {
                self.reconcile_skill_selections();
            }
        }
        if let Some(after_riding) = self.local_player_riding() {
            if prev_riding != Some(after_riding) {
                self.mount_channel = None;
            }
        }

        let after_local_dw_id = self.local_player_dw_id();
        if matches!(packet, ServerPacket::PlayerNormalSync(_)) {
            if let Some(owner_dw_id) = self.items.as_ref().map(|session| session.owner_dw_id) {
                if owner_dw_id != after_local_dw_id {
                    self.reset_item_session();
                    self.seller_stall.reset();
                    self.buyer_stall.reset();
                    self.clear_stall_packets();
                }
                if let Some(session) = self.items.as_mut() {
                    session.owner_dw_id = after_local_dw_id;
                }
            }
        }
        if let Some(prev_dw_id) = prev_local_dw_id {
            if after_local_dw_id != Some(prev_dw_id) {
                self.reset_session_combat_state();
                self.pending_talk_npc_id = None;
                self.npc_dialog.clear_all();
                self.common_input = None;
                self.quest.clear();
                self.chat.clear();
                self.news_marquee.reset();
                self.friends.clear();
                self.mail.clear();
                self.clear_master_prentice();
                self.interactive.reset();
                self.party.reset();
                self.guild.reset();
                self.guild_base_refresh_epoch = 0;
                self.guild_box_open = false;
                self.silver.reset();
                self.trade.reset();
                self.clear_trade_rooms();
                if after_local_dw_id.is_some() {
                    self.cancel_automove();
                    self.seller_stall.reset();
                    self.clear_stall_rooms();
                    self.storage.reset();
                    self.storage_owner_dw_id = None;
                    self.shop.reset();
                    self.equip_shop.reset();
                    self.ib_shop.reset();
                } else {
                    self.seller_stall.on_local_stall_state_changed(0);
                    self.clear_buyer_stall_room();
                    self.storage.close_local();
                    self.shop.close_local();
                    self.equip_shop.close_local();
                    self.ib_shop.close_local();
                }
                self.buyer_stall.reset();
                self.reset_parity_state();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
                self.outbound_packets
                    .retain(|pkt| !matches!(pkt, ClientPacket::Trade(_)));
            }
        }
        if let ServerPacket::PlayerNormalSync(p) = &packet {
            if after_local_dw_id == Some(p.player_id) {
                self.silver.set_initial(p.bag_silver, p.storage_silver);
                self.shop.close_local();
                self.equip_shop.close_local();
                self.guild_box_open = false;
                if self.storage_owner_dw_id != Some(p.player_id) {
                    self.storage.reset();
                    self.storage_owner_dw_id = Some(p.player_id);
                    self.outbound_packets
                        .push(ClientPacket::BoxOperation(Box::new(
                            C2sBoxOperation::query(),
                        )));
                } else {
                    self.storage.close_local();
                }
                if let Some(entity) = self
                    .sim
                    .world
                    .local_player
                    .and_then(|k| self.sim.world.get(k))
                {
                    if !entity.name.is_empty() {
                        self.chat.set_local_player_name(Some(entity.name.clone()));
                    } else if !p.name.is_empty() {
                        self.chat.set_local_player_name(Some(p.name.clone()));
                    }
                    self.party.set_reject_invites(
                        (entity.entity_flags & NPC_FLAG_REJECT_PARTY_INVITES) != 0,
                    );
                    self.party
                        .set_team_flag_0x40((entity.entity_flags & NPC_FLAG_TEAM_FLAG_0X40) != 0);
                } else if !p.name.is_empty() {
                    self.chat.set_local_player_name(Some(p.name.clone()));
                }
                if self.pending_cross_map_resume.is_some() {
                    if self
                        .cross_map_owner_dw_id
                        .is_some_and(|owner| after_local_dw_id != Some(owner))
                    {
                        self.cancel_automove();
                    } else {
                        self.try_resume_cross_map_after_sync();
                    }
                }
            }
        }
        let after_local_stall_state = self.local_player_stall_state();
        if after_local_stall_state != prev_local_stall_state {
            if let Some(state) = after_local_stall_state {
                self.seller_stall.on_local_stall_state_changed(state);
                if state != 0 && matches!(self.trade.stage(), TradeStage::InvitePrompt { .. }) {
                    if let Ok(decline) = self.trade.reply_invite(false, true) {
                        self.outbound_packets
                            .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(decline)));
                    }
                }
            }
        }
        if let Some(seller_dw_id) = watched_seller_id {
            if !matches!(packet, ServerPacket::SyncWorld(_)) {
                let after_seller_stall_state = self.sim.world.entity_stall_state(seller_dw_id);
                let closed_by_sync = after_seller_stall_state == Some(0)
                    && (prev_watched_seller_stall_state != Some(0)
                        || matches!(&packet, ServerPacket::NpcMinSync(p) if p.id == seller_dw_id)
                        || matches!(&packet, ServerPacket::NpcPosMinSync(p) if p.id == seller_dw_id));
                let despawned =
                    after_seller_stall_state.is_none() && prev_watched_seller_stall_state.is_some();
                if (closed_by_sync || despawned)
                    && self
                        .buyer_stall
                        .on_seller_stall_state_changed(seller_dw_id, 0)
                {
                    self.clear_buyer_stall_room();
                }
            }
        }
        if !prev_local_dead && self.is_local_player_dead() {
            self.mount_channel = None;
            self.pending_pickup_obj_id = None;
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            self.cancel_automove();
            self.npc_dialog.clear_all();
            self.common_input = None;
        }
        if matches!(
            &packet,
            ServerPacket::SyncWorld(_)
                | ServerPacket::SyncTaskValue(_)
                | ServerPacket::GTaskStateSync(_)
                | ServerPacket::PlayerNormalSync(_)
                | ServerPacket::NpcNormalSync(_)
                | ServerPacket::NpcSyncWithoutPos(_)
                | ServerPacket::NpcDeathSync(_)
                | ServerPacket::NpcCommandSync(_)
                | ServerPacket::NpcTagValueSync(_)
                | ServerPacket::BagSilverSync(_)
                | ServerPacket::ExchangeMoney(_)
                | ServerPacket::PlayerAttrSync(_)
        ) {
            self.sync_npc_quest_markers();
        }
        self.sync_reconciler_events();
        Ok(applied)
    }

    /// Queues a validated item move intent without changing confirmed placement (0x00663dce).
    pub fn request_item_move(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> bool {
        if self.is_bag_sort_active() {
            return false;
        }
        self.request_item_move_inner(item_id, target, requirements)
    }

    fn request_item_move_inner(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> bool {
        let seller_locked = self.seller_stall.is_stalling()
            || self.local_player_stall_state().is_some_and(|s| s != 0);
        let Some(session) = self.items.as_mut() else {
            return reject_local("move", item_id, "no item session");
        };
        if session.pending_move.is_some() {
            return reject_local("move", item_id, "move pending");
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return reject_local("move", item_id, "unknown item");
        };
        let src = placed.location;
        if src == target || src.room == ROOM_SWAP_SCRATCH || target.room == ROOM_SWAP_SCRATCH {
            return reject_local("move", item_id, "same cell or swap scratch");
        }
        if src.room == ROOM_STALL_BUY || target.room == ROOM_STALL_BUY {
            return reject_local("move", item_id, "stall-buy room");
        }
        if seller_locked && (src.room == ROOM_STALL_SELL || target.room == ROOM_STALL_SELL) {
            return reject_local("move", item_id, "seller stall locked");
        }
        if (src.room == ROOM_STORAGE && self.storage.validate_storage_coord(src.x, src.y).is_err())
            || (target.room == ROOM_STORAGE
                && self
                    .storage
                    .validate_storage_coord(target.x, target.y)
                    .is_err())
        {
            return reject_local("move", item_id, "storage coord invalid");
        }
        if !self.guild_box_open && (src.room == ROOM_GUILD_BOX || target.room == ROOM_GUILD_BOX) {
            return reject_local("move", item_id, "guild box closed");
        }
        let Some(target_room) = session.inventory.room_view(target.room) else {
            return reject_local("move", item_id, "no target room");
        };
        if target.x >= target_room.width || target.y >= target_room.height {
            return reject_local("move", item_id, "target outside room");
        }

        if target.room == ROOM_EQUIP {
            if target.x != 0 {
                return reject_local("move", item_id, "equip column not 0");
            }
            let slot = EquipmentSlot::new(target.y);
            let equip_view = EquipmentView::new(&session.inventory, &session.equipment_slots);
            let allowed = match equip_view.check_equip_request(item_id, slot, requirements) {
                EquipRequestDecision::Allowed => true,
                EquipRequestDecision::Occupied => {
                    slot_accepts_item(slot, placed.item.key)
                        && requirements == EquipRequirements::Met
                }
                _ => false,
            };
            if !allowed {
                return reject_local("move", item_id, "equip not allowed");
            }
        }

        let pkt = C2sPlayerMoveItem::new(
            ItemGridCoord::new(src.room, src.x, src.y),
            ItemGridCoord::new(target.room, target.x, target.y),
        );
        self.outbound_packets
            .push(ClientPacket::PlayerMoveItem(pkt));
        session.pending_move = Some(PendingItemMove { item_id });
        true
    }

    /// Queues a `C2S 0x26/0x02` bag item use request when legacy `KItemList::UseItem` would send it (`0x004ff550`).
    pub fn request_use_bag_item(&mut self, item_id: u32) -> bool {
        if self.is_bag_sort_active() {
            return reject_local("use", item_id, "bag sort active");
        }
        let Some(session) = self.items.as_ref() else {
            return reject_local("use", item_id, "no item session");
        };
        if session.pending_move.is_some() {
            return reject_local("use", item_id, "move pending");
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return reject_local("use", item_id, "unknown item");
        };
        if placed.location.room != ROOM_BAG {
            return reject_local("use", item_id, "not in bag");
        }
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return reject_local("use", item_id, "no bag room");
        };
        if placed.location.x >= bag.width || placed.location.y >= bag.height {
            return reject_local("use", item_id, "cell outside bag");
        }
        // S2C 0x31 byte +0x11 (`series`) bit 0x80 maps to client disabled item flag 0x10.
        if placed
            .item
            .details
            .as_ref()
            .is_some_and(|d| (d.fields[0x04] & 0x80) != 0)
        {
            return reject_local("use", item_id, "item disabled");
        }
        let key = placed.item.key;
        // Legacy admission 0x004ff550; genre-1 detail-5 stays local-only (U-22-38-1), see docs/evidence/item-right-click-and-msgsel-dialog.md §1.
        let usable = match key.genre {
            2 => true,
            1 if key.detail <= 7 => key.detail != 5,
            _ => {
                session.catalog.get(key).is_some_and(|tpl| tpl.has_script())
                    || jx2_item::default_slot(key).is_some_and(|slot| {
                        self.evaluate_equip_requirements(item_id, slot) != EquipRequirements::Unmet
                    })
            }
        };
        if !usable {
            return reject_local("use", item_id, "genre not usable");
        }
        let Ok(pkt) = C2sUseItem::new(ROOM_BAG, placed.location.x, placed.location.y) else {
            return reject_local("use", item_id, "C2sUseItem rejected");
        };
        self.outbound_packets.push(ClientPacket::UseItem(pkt));
        true
    }

    /// Returns `true` when an F4 `ROOM_BAG` sort run is currently active.
    #[must_use]
    pub fn is_bag_sort_active(&self) -> bool {
        self.items
            .as_ref()
            .is_some_and(|session| session.active_sort.is_some())
    }

    /// Starts an authoritative `ROOM_BAG` sort via confirmed `C2S 0x25` moves (`docs/evidence/bag-and-skill-screen-actions.md`).
    pub fn request_bag_sort(&mut self) -> bool {
        if (self.storage.box_state() & BOX_STATE_ACTIVE_LOCK_GATE) != 0 {
            return false;
        }
        let Some(session) = self.items.as_mut() else {
            return false;
        };
        if session.pending_move.is_some() || session.active_sort.is_some() {
            return false;
        }
        let plan = session.inventory.plan_bag_sort();
        if plan.is_empty() {
            return false;
        }
        session.active_sort = Some(ActiveBagSort {
            remaining: plan.into(),
            in_flight: None,
        });
        self.dispatch_next_bag_sort_step()
    }

    fn dispatch_next_bag_sort_step(&mut self) -> bool {
        loop {
            let next = {
                let Some(session) = self.items.as_mut() else {
                    return false;
                };
                let Some(sort) = session.active_sort.as_mut() else {
                    return false;
                };
                let mut found = None;
                while let Some((item_id, target)) = sort.remaining.pop_front() {
                    let Some(placed) = session.inventory.item(item_id) else {
                        continue;
                    };
                    if placed.location.room != ROOM_BAG || placed.location == target {
                        continue;
                    }
                    let live_src = placed.location;
                    let displaced = session
                        .inventory
                        .room_view(ROOM_BAG)
                        .and_then(|room| {
                            let idx = usize::from(target.y) * usize::from(room.width)
                                + usize::from(target.x);
                            room.cells.get(idx).and_then(|cell| *cell)
                        })
                        .filter(|other| other.item.id != item_id)
                        .map(|other| (other.item.id, live_src));
                    found = Some(PendingSortStep {
                        item_id,
                        target,
                        displaced,
                    });
                    break;
                }
                if found.is_none() {
                    session.active_sort = None;
                }
                found
            };

            let Some(step) = next else {
                return false;
            };
            if self.request_item_move_inner(step.item_id, step.target, EquipRequirements::Unknown) {
                if let Some(sort) = self.items.as_mut().and_then(|s| s.active_sort.as_mut()) {
                    sort.in_flight = Some(step);
                }
                return true;
            }
        }
    }

    /// Queues a validated stack split intent (`C2S 0x40`, legacy 0x00502e70).
    pub fn request_item_split(&mut self, item_id: u32, split_count: u16) -> bool {
        let Some(session) = self.items.as_mut() else {
            return false;
        };
        if session.pending_move.is_some() || session.active_sort.is_some() || split_count == 0 {
            return false;
        }
        let Some(hand_view) = session.inventory.room_view(ROOM_HAND) else {
            return false;
        };
        if hand_view.cells.iter().any(Option::is_some) {
            return false;
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return false;
        };
        if placed.item.key.genre == 0 || !matches!(placed.location.room, ROOM_BAG | ROOM_STORAGE) {
            return false;
        }
        if placed.location.room == ROOM_STORAGE
            && self
                .storage
                .validate_storage_coord(placed.location.x, placed.location.y)
                .is_err()
        {
            return false;
        }
        let Some(qty) = placed.item.quantity() else {
            return false;
        };
        if qty.get() <= split_count {
            return false;
        }

        let pkt = C2sSeparateItem::new(
            ItemGridCoord::new(placed.location.room, placed.location.x, placed.location.y),
            split_count,
        );
        self.outbound_packets.push(ClientPacket::SeparateItem(pkt));
        session.pending_move = Some(PendingItemMove { item_id });
        true
    }

    fn clear_queued_item_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::PlayerMoveItem(_)
                    | ClientPacket::SeparateItem(_)
                    | ClientPacket::ItemLockOp(_)
                    | ClientPacket::UseItem(_)
            )
        });
    }

    fn reset_item_session(&mut self) {
        if self.items.is_none() {
            return;
        }
        let prev_roster = self.effective_skill_roster();
        let Some(session) = self.items.as_mut() else {
            return;
        };
        if let Ok(fresh_inventory) = InventoryState::new(&session.rooms) {
            session.inventory = fresh_inventory;
        }
        session.pending_move = None;
        session.active_sort = None;
        session.owner_dw_id = None;
        session.item_protection_enabled = None;
        session.item_protection_unlocked = false;
        session.item_protection_retries = None;
        session.pending_item_protection = None;
        session.last_item_protection_outcome = None;
        self.item_session_epoch = self.item_session_epoch.wrapping_add(1);
        self.clear_queued_item_packets();
        if prev_roster != self.effective_skill_roster() {
            self.reconcile_skill_selections();
        }
    }

    fn handle_quickbar_sync(&mut self, pkt: S2cQuickBarSync) {
        let page = pkt.page();
        let col = pkt.column();
        match pkt.entry_type() {
            0 if pkt.raw_value == 0 => {
                let _ = self.quickbar.clear(page, col);
            }
            4 => {
                let _ = self.quickbar.assign(
                    page,
                    col,
                    jx2_combat::QuickBarSlotEntry {
                        entry_type: 4,
                        sub_param: pkt.parameter(),
                        entry_id: pkt.raw_value as i32,
                    },
                );
            }
            5 => {
                let valid_item = pkt.raw_value > 0
                    && self
                        .items
                        .as_ref()
                        .and_then(|session| session.inventory.item(pkt.raw_value))
                        .is_some_and(|placed| {
                            matches!(placed.location.room, ROOM_EQUIP | ROOM_BAG)
                        });
                if valid_item {
                    let _ = self.quickbar.assign(
                        page,
                        col,
                        jx2_combat::QuickBarSlotEntry {
                            entry_type: 5,
                            sub_param: 0,
                            entry_id: pkt.raw_value as i32,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    fn handle_item_sync(&mut self, frame: &[u8], pkt: &S2cItemSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let details = (frame.len() >= S2cItemSync::BASE_PACKET_SIZE).then(|| {
            let mut fields = [0u8; 0x51];
            fields.copy_from_slice(&frame[0x0d..0x5e]);
            RawItemDetails {
                fields,
                custom_tail: pkt.custom_tail.clone(),
            }
        });
        let key = ItemKey {
            genre: pkt.genre,
            detail: pkt.detail,
            particular: pkt.particular,
        };
        let (quantity, stack_cap) = if pkt.genre != 0 {
            (
                NonZeroU16::new(pkt.cur_durability),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        let Ok(item) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) else {
            return;
        };
        let effective_price = if pkt.coord.room == ROOM_STALL_SELL && pkt.price == 0 {
            self.seller_stall
                .marked_prices()
                .get(&pkt.item_id)
                .copied()
                .unwrap_or(0)
        } else {
            pkt.price
        };
        let item = item.with_stall_price(effective_price);
        let target = if pkt.coord.room == ROOM_EQUIP {
            PlacementTarget::Exact(InventoryLocation {
                room: ROOM_EQUIP,
                x: 0,
                y: pkt.coord.y,
            })
        } else if pkt.coord.x == 0xff || pkt.coord.y == 0xff {
            PlacementTarget::FirstFree {
                room: pkt.coord.room,
            }
        } else {
            PlacementTarget::Exact(InventoryLocation {
                room: pkt.coord.room,
                x: pkt.coord.x,
                y: pkt.coord.y,
            })
        };
        if pkt.coord.room == ROOM_STALL_BUY && self.buyer_stall.should_clear_room9_on_sync() {
            session.inventory.clear_room(ROOM_STALL_BUY);
            self.buyer_stall.on_room9_sync_item();
        }
        if session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert { item, target }])
            .is_ok()
        {
            if pkt.coord.room == ROOM_TRADE_PARTNER {
                self.trade.on_partner_item_changed(self.session_clock_ms);
            } else if pkt.coord.room == ROOM_BAG {
                self.buyer_stall.on_buy_commit_or_resync();
            }
        }
    }

    fn handle_item_moved(&mut self, pkt: S2cItemMoved) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        session.pending_move = None;
        let Some(moved) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let prev_room = moved.location.room;
        let target_loc = InventoryLocation {
            room: pkt.coord.room,
            x: pkt.coord.x,
            y: pkt.coord.y,
        };
        let Some(room_view) = session.inventory.room_view(target_loc.room) else {
            return;
        };
        if target_loc.x >= room_view.width || target_loc.y >= room_view.height {
            return;
        }
        let cell_idx =
            usize::from(target_loc.y) * usize::from(room_view.width) + usize::from(target_loc.x);
        let displaced = room_view
            .cells
            .get(cell_idx)
            .copied()
            .flatten()
            .filter(|other| other.item.id != pkt.item_id);

        let moved_item = if prev_room == ROOM_STALL_SELL && target_loc.room != ROOM_STALL_SELL {
            moved.item.clone().with_stall_price(0)
        } else {
            moved.item.clone()
        };

        let applied = if let Some(other) = displaced {
            let displaced_id = other.item.id;
            let displaced_room = other.location.room;
            let mut displaced_item = other.item.clone();
            if displaced_room == ROOM_STALL_SELL {
                displaced_item.set_stall_price(0);
            }
            let scratch = InventoryLocation {
                room: ROOM_SWAP_SCRATCH,
                x: 0,
                y: 0,
            };
            let changes = [
                ConfirmedInventoryChange::Upsert {
                    item: displaced_item,
                    target: PlacementTarget::Exact(scratch),
                },
                ConfirmedInventoryChange::Upsert {
                    item: moved_item,
                    target: PlacementTarget::Exact(target_loc),
                },
            ];
            let ok = session.inventory.apply_confirmed_change(&changes).is_ok();
            if ok && displaced_room == ROOM_STALL_SELL {
                self.seller_stall.prune_room7_item(displaced_id);
            }
            ok
        } else {
            session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: moved_item,
                    target: PlacementTarget::Exact(target_loc),
                }])
                .is_ok()
        };
        if applied && prev_room == ROOM_STALL_SELL && target_loc.room != ROOM_STALL_SELL {
            self.seller_stall.prune_room7_item(pkt.item_id);
        }
        let advance_sort = applied
            && self
                .items
                .as_ref()
                .and_then(|session| {
                    session
                        .active_sort
                        .as_ref()
                        .and_then(|sort| sort.in_flight)
                        .map(|step| {
                            let main_confirmed = session
                                .inventory
                                .item(step.item_id)
                                .is_some_and(|placed| placed.location == step.target);
                            let displaced_confirmed = match step.displaced {
                                Some((displaced_id, expected_src)) => session
                                    .inventory
                                    .item(displaced_id)
                                    .is_some_and(|placed| placed.location == expected_src),
                                None => true,
                            };
                            let scratch_empty = session
                                .inventory
                                .room_view(ROOM_SWAP_SCRATCH)
                                .is_some_and(|room| room.cells.iter().all(Option::is_none));
                            main_confirmed && displaced_confirmed && scratch_empty
                        })
                })
                .unwrap_or(false);
        if advance_sort {
            if let Some(sort) = self.items.as_mut().and_then(|s| s.active_sort.as_mut()) {
                sort.in_flight = None;
            }
            self.dispatch_next_bag_sort_step();
        }
    }

    fn handle_identify_item_sync(&mut self, pkt: S2cIdentifyItemSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_dw_id) else {
            return;
        };
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        let quantity = placed.item.quantity();
        let mut details = placed
            .item
            .details
            .clone()
            .unwrap_or_else(|| RawItemDetails {
                fields: [0u8; 0x51],
                custom_tail: Vec::new(),
            });
        details.fields[0x09..0x0f].copy_from_slice(&pkt.magic_id);
        details.fields[0x0f..0x15].copy_from_slice(&pkt.magic_level);
        details.fields[0x15] |= 0x01;
        let stack_cap = session
            .catalog
            .get(key)
            .and_then(|tpl| tpl.stack_cap())
            .and_then(NonZeroU16::new);
        if let Ok(updated) =
            ItemInstance::new(pkt.item_dw_id, key, quantity, stack_cap, Some(details))
        {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    fn handle_book_practice_sync(&mut self, item_id: u32) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(item_id) else {
            return;
        };
        if placed.item.key.genre != 0 || !matches!(placed.item.key.detail, 0x6b | 0x70) {
            return;
        }
        let Some(mut details) = placed.item.details.clone() else {
            return;
        };
        let cur_practice = u32::from_le_bytes([
            details.fields[0],
            details.fields[1],
            details.fields[2],
            details.fields[3],
        ]);
        details.fields[0..4].copy_from_slice(&cur_practice.saturating_add(1).to_le_bytes());
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        let quantity = placed.item.quantity();
        let stack_cap = session
            .catalog
            .get(key)
            .and_then(|tpl| tpl.stack_cap())
            .and_then(NonZeroU16::new);
        if let Ok(updated) = ItemInstance::new(item_id, key, quantity, stack_cap, Some(details)) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    fn handle_item_count_sync(&mut self, pkt: S2cItemCountSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        session.pending_move = None;
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        if pkt.count == 0 && key.genre != 0 {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                    item_id: pkt.item_id,
                }]);
            self.notify_item_removed_from_trade(pkt.item_id, location.room);
            return;
        }
        let mut details = placed.item.details.clone();
        if let Some(d) = details.as_mut() {
            d.fields[0x1c..0x1e].copy_from_slice(&pkt.count.to_le_bytes());
        }
        let (quantity, stack_cap) = if key.genre != 0 {
            (
                NonZeroU16::new(pkt.count),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        if let Ok(updated) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    fn handle_item_durability_sync(&mut self, pkt: S2cItemDurabilitySync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        if pkt.current >= 1 {
            session.pending_move = None;
        }
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        if pkt.current < 1 && key.genre != 0 {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                    item_id: pkt.item_id,
                }]);
            self.notify_item_removed_from_trade(pkt.item_id, location.room);
            return;
        }
        let cur_u16 = u16::try_from(pkt.current).unwrap_or(0);
        let max_u16 = u16::try_from(pkt.maximum).unwrap_or(0);
        let mut details = placed.item.details.clone();
        if let Some(d) = details.as_mut() {
            if pkt.current >= 1 || key.genre != 0 {
                d.fields[0x1a..0x1c].copy_from_slice(&max_u16.to_le_bytes());
            }
            d.fields[0x1c..0x1e].copy_from_slice(&cur_u16.to_le_bytes());
        }
        let (quantity, stack_cap) = if key.genre != 0 {
            (
                NonZeroU16::new(cur_u16),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        if let Ok(updated) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    fn handle_item_remove(&mut self, pkt: S2cItemRemove) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let removed_room = placed.location.room;
        let _ = session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                item_id: pkt.item_id,
            }]);
        if session
            .pending_move
            .is_some_and(|pending| pending.item_id == pkt.item_id)
        {
            session.pending_move = None;
        }
        self.notify_item_removed_from_trade(pkt.item_id, removed_room);
    }

    fn notify_item_removed_from_trade(&mut self, item_id: u32, removed_room: u8) {
        self.trade.on_self_item_removed(item_id);
        if removed_room == ROOM_TRADE_PARTNER {
            self.trade.on_partner_item_changed(self.session_clock_ms);
        }
        if removed_room == ROOM_STALL_SELL {
            self.seller_stall.prune_room7_item(item_id);
        }
    }

    fn push_resolved_system_message(&mut self, msg_id: u16, args: &[&str]) {
        let text = match self.string_resources.get(msg_id) {
            Some(template) => format_sysmsg(template, args),
            None => {
                tracing::warn!(msg_id, "sysmsg id missing from string_resource.txt");
                args.join(" ")
            }
        };
        self.chat.push_system_message(strip_color_tags(&text));
    }

    fn clear_trade_rooms(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_TRADE_SELF);
            session.inventory.clear_room(ROOM_TRADE_PARTNER);
        }
    }

    fn clear_buyer_stall_room(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_STALL_BUY);
        }
    }

    fn clear_stall_rooms(&mut self) {
        if let Some(session) = self.items.as_mut() {
            session.inventory.clear_room(ROOM_STALL_SELL);
            session.inventory.clear_room(ROOM_STALL_BUY);
        }
    }

    fn clear_stall_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::StallSetSellAdv(_)
                    | ClientPacket::StallMarkPrice(_)
                    | ClientPacket::StallSetSellState(_)
                    | ClientPacket::StallViewStall(_)
                    | ClientPacket::StallBuy(_)
            )
        });
    }

    fn clear_storage_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::ExchangeMoney(_) | ClientPacket::BoxOperation(_)
            )
        });
    }

    fn clear_shop_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::PlayerBuyCmd(_)
                    | ClientPacket::SellItem(_)
                    | ClientPacket::RepairItem(_)
                    | ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig {
                        sub_opcode: C2sNotifyBig::SUB_EQUIP_SHOP_EXCHANGE,
                        ..
                    }))
            )
        });
    }

    fn set_room7_item_stall_price(&mut self, item_id: u32, price: u32) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(item_id) else {
            return;
        };
        if placed.location.room != ROOM_STALL_SELL {
            return;
        }
        let updated = placed.item.clone().with_stall_price(price);
        let target = PlacementTarget::Exact(placed.location);
        let _ = session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                item: updated,
                target,
            }]);
    }

    fn sync_room7_prices_from_seller_stall(&mut self) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let updates: Vec<ConfirmedInventoryChange> = session
            .inventory
            .room_view(ROOM_STALL_SELL)
            .map(|view| {
                view.cells
                    .into_iter()
                    .flatten()
                    .filter_map(|placed| {
                        let price = self
                            .seller_stall
                            .marked_prices()
                            .get(&placed.item.id)
                            .copied()
                            .unwrap_or(0);
                        (placed.item.stall_price != price).then(|| {
                            ConfirmedInventoryChange::Upsert {
                                item: placed.item.clone().with_stall_price(price),
                                target: PlacementTarget::Exact(placed.location),
                            }
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !updates.is_empty() {
            let _ = session.inventory.apply_confirmed_change(&updates);
        }
    }

    fn local_player_dw_id(&self) -> Option<u32> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.dw_id)
    }

    fn local_player_name(&self) -> Option<&str> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.name.as_str())
    }

    fn local_player_stall_state(&self) -> Option<u8> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.stall_state)
    }

    fn is_local_player_dead(&self) -> bool {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|entity| matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse))
    }

    fn is_local_player_trade_busy(&self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return true;
        };
        entity.stall_state != 0 || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
    }

    fn entity_display_name(&self, dw_id: u32) -> String {
        self.sim
            .world
            .get_by_dw_id(dw_id)
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.name.as_str())
            .filter(|name| !name.is_empty())
            .map_or_else(|| format!("#{dw_id}"), str::to_owned)
    }

    /// Drains queued `ReconcileEvent`s from `WorldSyncHandler` into `self.reconciler`.
    /// QuickBar and active skills survive `S2C 0x22` (`0x004e2830`); see
    /// `docs/evidence/map-transition-local-player-lifecycle.md` Addendum (2026-12-11).
    pub fn sync_reconciler_events(&mut self) {
        let events = self.sim.sync.take_reconcile_events();
        let local_dw_id = self.local_player_dw_id();
        for e in events.iter().filter(|e| e.kind == ReconcileKind::HardSnap) {
            if Some(e.dw_id) == local_dw_id {
                tracing::info!(old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped the local player");
            } else {
                tracing::debug!(dw_id = e.dw_id, old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped entity");
            }
        }
        self.reconciler.apply_events(events);
    }

    /// Returns the entity's visually smoothed `(x, y)` MPS coordinates without mutating
    /// authoritative `WorldEntity.spatial`, or `None` if `dw_id` is not present.
    #[must_use]
    pub fn visual_entity_mps(&self, dw_id: u32) -> Option<(f32, f32)> {
        let key = self.sim.world.get_by_dw_id(dw_id)?;
        let pos = self.sim.world.get(key)?.mps_pos();
        Some(self.reconciler.visual_mps(dw_id, (pos.x, pos.y)))
    }

    /// Drains outbound [`WorldSimulation`] NPC requests and queued movement, combat
    /// ([`ClientPacket::NpcCommandSync`]), QuickBar (`0x29`, [`ClientPacket::SetQuickBar`]),
    /// chat (`0x71` [`ClientPacket::ExtendChat`], `0x48` [`ClientPacket::TongChatSend`]),
    /// and item (`0x25` [`ClientPacket::PlayerMoveItem`], `0x40` [`ClientPacket::SeparateItem`])
    /// [`ClientPacket`]s.
    pub fn drain_outbound_packets(&mut self) -> Vec<ClientPacket> {
        let mut out: Vec<ClientPacket> = self
            .sim
            .drain_outbound()
            .into_iter()
            .map(ClientPacket::NpcRequest)
            .collect();
        out.extend(
            self.sim
                .drain_obj_state_requests()
                .into_iter()
                .map(ClientPacket::ObjStateRequest),
        );
        out.append(&mut self.outbound_packets);
        out
    }

    /// Drains the latest pending F5 skill UI command queued by `S2C 0x32` sub `0x07`.
    pub fn take_pending_skill_ui_sync(&mut self) -> Option<PendingSkillUiCommand> {
        self.pending_skill_ui_sync.take()
    }

    /// Drains what the server accepts now: nothing before `S2C 0x21`, then `C2S 0x22` first.
    ///
    /// Server `NetStatus=2` ignores every non-`0x22` packet (`0x00486a82`); held packets stay queued.
    pub fn drain_sendable_outbound_packets(&mut self) -> Vec<ClientPacket> {
        if !self.sync_end_received {
            return Vec::new();
        }
        let mut out = self.drain_outbound_packets();
        out.sort_by_key(|packet| !matches!(packet, ClientPacket::SyncEnd));
        out
    }

    /// Handles a screen-space click-to-move request against the local player.
    ///
    /// Checks blocking gates before cancelling active [`AutoMoveController`], switches between
    /// direct movement and A* auto-movement via [`has_direct_los`], applies local prediction, and
    /// queues `C2S 0x23` (`NpcCommandSync`) when permitted.
    pub fn request_click_move(&mut self, camera: &IsometricCamera, screen: ScreenCoord) -> bool {
        let Some((spatial, cur_mps, map_z, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            tracing::debug!("click-move ignored: no local player");
            return false;
        };

        let world = camera.screen_to_world(screen, map_z);
        let dest_mps = (world.x, world.y);

        // Ground-click cancels target lock even while Attack/Cast blocks immediate movement (`0x0040c649`).
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;

        // Blocking gates (VA 0x0049d35b..0x0049d4a6) must precede auto-move cancellation (0x0049d678).
        if doing.blocks_client_move() || immobilize_root || (attr_c2 & 1) != 0 {
            tracing::info!(
                ?doing,
                immobilize_root,
                attr_c2,
                "click-move blocked by local state"
            );
            return false;
        }

        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.npc_dialog.close_local();
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.pending_waypoint_sync = None;

        if let Some(ref grid) = self.sim.world.obstacle_grid {
            if !has_direct_los(grid, &spatial, dest_mps, Some(&self.sim.world.subworld))
                && grid.bounds().is_some()
                && self
                    .auto_move
                    .start_to_mps(grid, &mut self.astar, (cur_mps.x, cur_mps.y), dest_mps)
                    .is_ok()
            {
                self.last_automove_pos = Some((cur_mps.x, cur_mps.y));
                self.automove_stuck_ticks = 0;
                return self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0);
            }
        }

        self.issue_move_command(dest_mps, false)
    }

    /// Plans and starts same-map A* auto-movement to `dest_mps` for the local player.
    pub fn request_automove(&mut self, dest_mps: (i32, i32)) -> Result<bool, NavError> {
        let started = self.request_automove_internal(dest_mps, true)?;
        if started && self.has_active_cross_map_plan() {
            self.clear_cross_map_state();
            self.auto_move.clear_cross_map_plan();
        }
        Ok(started)
    }

    fn request_automove_internal(
        &mut self,
        dest_mps: (i32, i32),
        cancel_pending_talk: bool,
    ) -> Result<bool, NavError> {
        let Some((_, cur_mps, _, doing, immobilize_root, attr_c2)) =
            self.local_player_move_snapshot()
        else {
            return Ok(false);
        };
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        if doing.blocks_client_move() || immobilize_root || (attr_c2 & 1) != 0 {
            return Ok(false);
        }

        let grid = self
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .ok_or(NavError::UnboundedGrid)?;
        self.auto_move
            .start_to_mps(grid, &mut self.astar, (cur_mps.x, cur_mps.y), dest_mps)?;

        if cancel_pending_talk {
            self.pending_talk_npc_id = None;
        }
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.npc_dialog.close_local();
        self.pending_waypoint_sync = None;
        self.last_automove_pos = Some((cur_mps.x, cur_mps.y));
        self.automove_stuck_ticks = 0;
        Ok(self.dispatch_automove_step((cur_mps.x, cur_mps.y), 0))
    }

    /// Returns validated half-open MPS bounds `((min_x, min_y), (max_x, max_y))` derived from the
    /// active `ObstacleGrid::bounds()` (`512 x 1024` MPS per region), or `None` if unbounded/invalid.
    pub fn active_map_mps_bounds(&self) -> Option<((i32, i32), (i32, i32))> {
        let rect = self.sim.world.obstacle_grid.as_ref()?.bounds()?;
        if rect.right < rect.left || rect.bottom < rect.top {
            return None;
        }
        let min_x = rect
            .left
            .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
        let min_y = rect
            .top
            .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
        let max_x = rect
            .right
            .checked_add(1)?
            .checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
        let max_y = rect
            .bottom
            .checked_add(1)?
            .checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
        if max_x <= min_x || max_y <= min_y {
            return None;
        }
        Some(((min_x, min_y), (max_x, max_y)))
    }

    /// Advances the wall-clock [`GameLoop`], runs pending 18 TPS simulation ticks, and returns
    /// one single-advance [`RenderFrame`].
    pub fn update(&mut self, camera: &IsometricCamera) -> RenderFrame {
        let step = self.game_loop.update();
        let frame_dt_ms = self.step_simulation(step);
        self.collect_render_frame(camera, frame_dt_ms)
    }

    /// Deterministic headless/test variant using [`GameLoop::update_simulated`].
    pub fn update_simulated(
        &mut self,
        delta: Duration,
        now: Instant,
        camera: &IsometricCamera,
    ) -> RenderFrame {
        let frame_dt_ms = self.step_simulated(delta, now);
        self.collect_render_frame(camera, frame_dt_ms)
    }

    /// Advances simulation and visual reconciliation without collecting a [`RenderFrame`],
    /// returning the clamped visual `frame_dt_ms` so callers can sync the camera to the
    /// post-tick focus before calling [`Self::collect_render_frame`].
    pub fn step_simulated(&mut self, delta: Duration, now: Instant) -> f32 {
        let step = self.game_loop.update_simulated(delta, now);
        self.step_simulation(step)
    }

    /// Collects one single-advance [`RenderFrame`] against `camera` using the `frame_dt_ms`
    /// returned by [`Self::step_simulated`].
    pub fn collect_render_frame(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
    ) -> RenderFrame {
        let mut frame = RenderFrame::default();
        self.collect_render_frame_into(camera, frame_dt_ms, &mut frame);
        frame
    }

    /// Collects one single-advance [`RenderFrame`] into `out` (reusing its scene and vector buffers)
    /// against `camera` using the `frame_dt_ms` returned by [`Self::step_simulated`].
    pub fn collect_render_frame_into(
        &mut self,
        camera: &IsometricCamera,
        frame_dt_ms: f32,
        out: &mut RenderFrame,
    ) {
        self.sim
            .render_snapshot_with_offsets_into(camera, frame_dt_ms, &self.reconciler, out);
    }

    fn step_simulation(&mut self, step: StepInfo) -> f32 {
        let total_ns = u128::from(self.session_clock_sub_ms_ns) + step.frame_delta.as_nanos();
        let dt_ms = u64::try_from(total_ns / 1_000_000).unwrap_or(u64::MAX);
        self.session_clock_sub_ms_ns = (total_ns % 1_000_000) as u32;
        self.advance_clock_ms(dt_ms);

        self.sync_reconciler_events();
        for _ in 0..step.ticks {
            self.step_tick();
            if !self.check_pending_wayout_npc_arrival()
                && !self.check_pending_talk_arrival()
                && !self.check_pending_obj_pickup()
                && !self.check_pending_chase_attack()
                && !self.check_follow_player()
            {
                self.drive_automove_tick();
            }
        }
        let frame_dt_ms = (step.frame_delta.as_secs_f32() * 1000.0).min(MAX_VISUAL_FRAME_DELTA_MS);
        self.reconciler.advance(frame_dt_ms);
        frame_dt_ms
    }

    fn local_player_move_snapshot(
        &self,
    ) -> Option<(
        jx2_render::coords::MapCellCoord,
        jx2_render::coords::WorldMpsCoord,
        i32,
        NpcDoing,
        bool,
        u16,
    )> {
        let key = self.sim.world.local_player?;
        let entity = self.sim.world.get(key)?;
        Some((
            entity.spatial,
            entity.mps_pos(),
            entity.map_z,
            entity.doing,
            entity.immobilize_root,
            entity.attr_c2,
        ))
    }

    fn apply_local_move(
        &mut self,
        key: jx2_world::EntityKey,
        run_mode: bool,
        target_mps: (i32, i32),
    ) {
        self.mount_channel = None;
        let cmd = if run_mode {
            NpcCommand::Run {
                target_mps_x: target_mps.0,
                target_mps_y: target_mps.1,
            }
        } else {
            NpcCommand::Walk {
                target_mps_x: target_mps.0,
                target_mps_y: target_mps.1,
            }
        };
        let _ = self.sim.world.send_command(key, cmd);
    }

    fn issue_move_command(&mut self, target_mps: (i32, i32), defer_on_debounce: bool) -> bool {
        let Some(key) = self.sim.world.local_player else {
            return false;
        };
        let Some(entity) = self.sim.world.get(key) else {
            return false;
        };
        let run_mode = entity.run_mode;
        let req = MoveEmitRequest {
            target_mps,
            subworld_id: (self.sim.world.subworld.subworld_id & 0xFFFF) as i32,
            loop_rate: self.sim.loop_rate,
            doing_blocked: entity.doing.blocks_client_move(),
            immobilized: entity.immobilize_root || (entity.attr_c2 & 1) != 0,
            is_moving: matches!(entity.doing, NpcDoing::Walk | NpcDoing::Run),
        };

        match self.cmd_emitter.try_emit_move_to(req) {
            Ok(pkt) => {
                self.outbound_packets
                    .push(ClientPacket::NpcCommandSync(pkt));
                self.sit_requested = false;
                self.pending_waypoint_sync = None;
                self.storage.close_local();
                self.shop.close_local();
                self.equip_shop.close_local();
                self.npc_dialog.close_local();
                self.apply_local_move(key, run_mode, target_mps);
                true
            }
            Err(MoveBlockReason::Debounced) if defer_on_debounce => {
                self.storage.close_local();
                self.shop.close_local();
                self.equip_shop.close_local();
                self.npc_dialog.close_local();
                self.apply_local_move(key, run_mode, target_mps);
                self.pending_waypoint_sync = Some(target_mps);
                true
            }
            Err(_) => false,
        }
    }

    fn dispatch_automove_step(&mut self, cur_mps: (i32, i32), stuck_ticks: u32) -> bool {
        match self.auto_move.advance_if_arrived(cur_mps, stuck_ticks) {
            AutoMoveAction::MoveTo(wx, wy) => self.issue_move_command((wx, wy), true),
            AutoMoveAction::Arrived => {
                self.pending_talk_npc_id = None;
                self.pending_waypoint_sync = None;
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
                let _ = self.check_pending_wayout_npc_arrival();
                false
            }
            AutoMoveAction::Cancelled => {
                self.pending_talk_npc_id = None;
                self.clear_cross_map_state();
                self.pending_waypoint_sync = None;
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
                false
            }
            AutoMoveAction::Idle | AutoMoveAction::Continue => false,
        }
    }

    fn build_player_travel_context(&self) -> PlayerTravelContext {
        let local = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key));
        let (level, faction) = local.map_or((1, 0), |e| (e.level, e.current_camp));
        PlayerTravelContext {
            level,
            faction,
            silver: u64::try_from(self.silver.bag_silver().max(0)).unwrap_or(0),
            available_scrolls: self.available_bag_scrolls(),
            allow_paid: true,
            allow_rapid: false,
        }
    }

    fn available_bag_scrolls(&self) -> Vec<(u16, u16, u16)> {
        let Some(session) = self.items.as_ref() else {
            return Vec::new();
        };
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return Vec::new();
        };
        let mut scrolls = Vec::new();
        for placed in bag.cells.into_iter().flatten() {
            let disabled = placed
                .item
                .details
                .as_ref()
                .is_some_and(|d| (d.fields[0x04] & 0x80) != 0);
            if disabled {
                continue;
            }
            let key = placed.item.key;
            let gdp = (u16::from(key.genre), u16::from(key.detail), key.particular);
            if !scrolls.contains(&gdp) {
                scrolls.push(gdp);
            }
        }
        scrolls
    }

    fn use_bag_scroll_by_gdp(&mut self, scroll_gdp: (u16, u16, u16)) -> Result<(), String> {
        if self.is_bag_sort_active() {
            return Err("cannot use travel scroll while bag sort is active".to_owned());
        }
        let Some(session) = self.items.as_ref() else {
            return Err("items are not configured".to_owned());
        };
        if session.pending_move.is_some() {
            return Err("cannot use travel scroll while an item move is pending".to_owned());
        }
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return Err("bag room is unavailable".to_owned());
        };
        let coord = bag.cells.into_iter().flatten().find_map(|placed| {
            let disabled = placed
                .item
                .details
                .as_ref()
                .is_some_and(|d| (d.fields[0x04] & 0x80) != 0);
            if disabled || placed.location.x >= bag.width || placed.location.y >= bag.height {
                return None;
            }
            let key = placed.item.key;
            ((u16::from(key.genre), u16::from(key.detail), key.particular) == scroll_gdp)
                .then_some((placed.location.x, placed.location.y))
        });
        let Some((x, y)) = coord else {
            return Err(format!(
                "travel scroll ({};{};{}) not found in bag",
                scroll_gdp.0, scroll_gdp.1, scroll_gdp.2
            ));
        };
        let pkt = C2sUseItem::new(ROOM_BAG, x, y).map_err(|e| e.to_string())?;
        self.outbound_packets.push(ClientPacket::UseItem(pkt));
        Ok(())
    }

    fn start_cross_map_leg_walk(&mut self, target_mps: (i32, i32)) -> Result<(), String> {
        if self.sim.world.obstacle_grid.is_some() {
            self.request_automove_internal(target_mps, true)
                .map_err(|err| err.to_string())?;
            Ok(())
        } else if self.issue_move_command(target_mps, false) {
            Ok(())
        } else {
            Err("failed to issue move command for cross-map leg".to_owned())
        }
    }

    fn find_dialog_npc_near(
        &self,
        normalized_lower_name: &str,
        anchor_mps: (i32, i32),
    ) -> Option<(u32, (i32, i32))> {
        let local_key = self.sim.world.local_player?;
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        self.sim
            .world
            .active_entities()
            .into_iter()
            .filter(|(key, entity)| {
                *key != local_key
                    && !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && !matches!(
                        entity.kind,
                        NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                    )
                    && jx2_quest::normalize_npc_name(&entity.name).to_lowercase()
                        == normalized_lower_name
                    && !matches!(
                        self.sim.world.evaluate_relation(
                            Some(local_key),
                            Some(*key),
                            &relation_ctx
                        ),
                        RelationOutcome::Raw(RelationRaw(0x8))
                    )
            })
            .min_by_key(|(_, entity)| {
                let p = entity.mps_pos();
                let dx = i64::from(p.x - anchor_mps.0);
                let dy = i64::from(p.y - anchor_mps.1);
                dx * dx + dy * dy
            })
            .map(|(_, entity)| {
                let p = entity.mps_pos();
                (entity.dw_id, (p.x, p.y))
            })
    }

    fn begin_active_cross_map_hop(&mut self) -> Result<(), String> {
        let current_map_id = u16::try_from(self.sim.world.subworld.subworld_id)
            .map_err(|_| "current map ID out of u16 range".to_owned())?;
        let hop = self
            .auto_move
            .active_cross_map_hop(current_map_id)
            .cloned()
            .ok_or_else(|| format!("no active cross-map hop for map {current_map_id}"))?;
        let local_entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .ok_or_else(|| "local player is not connected".to_owned())?;
        let local_pos = local_entity.mps_pos();
        let faction = local_entity.current_camp;

        self.pending_wayout_sel_chain = None;
        self.pending_wayout_npc = None;

        match hop.kind {
            WorldPathEdgeKind::Trap { src_cell, .. } => {
                let target_mps = world_path_cell_to_mps(src_cell);
                self.start_cross_map_leg_walk(target_mps)
            }
            WorldPathEdgeKind::Npc {
                ref npc_positions,
                ref source_script_file,
                ..
            }
            | WorldPathEdgeKind::FactionNpc {
                ref npc_positions,
                ref source_script_file,
                ..
            } => {
                let sel_chain = hop
                    .kind
                    .sel_chain_for_faction(faction)
                    .ok_or_else(|| format!("no WayOutNPC selection chain for faction {faction}"))?
                    .to_vec();
                let (npc_name, npc_cell) = npc_positions
                    .iter()
                    .min_by_key(|(_, cell)| {
                        let mps = world_path_cell_to_mps(*cell);
                        i64::from(mps.0 - local_pos.x).abs() + i64::from(mps.1 - local_pos.y).abs()
                    })
                    .cloned()
                    .ok_or_else(|| "WayOutNPC hop has no NPC positions".to_owned())?;
                let expected_dialog_param = (!source_script_file.trim().is_empty())
                    .then(|| jx2_vfs::hash_file_name(source_script_file.trim()));
                let npc_mps = world_path_cell_to_mps(npc_cell);
                let normalized_name = jx2_quest::normalize_npc_name(&npc_name).to_lowercase();

                if let Some((npc_dw_id, live_pos)) =
                    self.find_dialog_npc_near(&normalized_name, npc_mps)
                {
                    if is_within_npc_talk_range((local_pos.x, local_pos.y), live_pos) {
                        self.stop_same_map_leg_preserving_cross_map();
                        self.outbound_packets.push(ClientPacket::NpcCommandSync(
                            C2sNpcCommandSync::talk(npc_dw_id),
                        ));
                        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
                        self.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
                            expected_dialog_param,
                            sel_chain,
                            sub_idx: 0,
                            last_say_text: None,
                        });
                        return Ok(());
                    }
                    self.pending_wayout_npc = Some(PendingWayOutNpc {
                        npc_name,
                        npc_mps: live_pos,
                        expected_dialog_param,
                        sel_chain,
                    });
                    return self.start_cross_map_leg_walk(live_pos);
                }

                self.pending_wayout_npc = Some(PendingWayOutNpc {
                    npc_name,
                    npc_mps,
                    expected_dialog_param,
                    sel_chain,
                });
                self.start_cross_map_leg_walk(npc_mps)
            }
            WorldPathEdgeKind::Scroll { scroll_gdp } => {
                self.stop_same_map_leg_preserving_cross_map();
                self.use_bag_scroll_by_gdp(scroll_gdp)
            }
            WorldPathEdgeKind::Rapid {
                src_cell,
                sel_chain,
            } => {
                let target_mps = world_path_cell_to_mps(src_cell);
                self.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
                    expected_dialog_param: None,
                    sel_chain,
                    sub_idx: 0,
                    last_say_text: None,
                });
                self.start_cross_map_leg_walk(target_mps)
            }
        }
    }

    fn try_resume_cross_map_after_sync(&mut self) {
        let Some(resume) = self.pending_cross_map_resume.take() else {
            return;
        };
        let current_map_id = self.sim.world.subworld.subworld_id;
        match resume {
            PendingCrossMapResume::NextHop { map_id } => {
                if current_map_id != u32::from(map_id) || self.begin_active_cross_map_hop().is_err()
                {
                    self.cancel_automove();
                }
            }
            PendingCrossMapResume::FinalWalk { map_id, dest_mps } => {
                self.cross_map_owner_dw_id = None;
                if current_map_id != u32::from(map_id) {
                    self.cancel_automove();
                    return;
                }
                if self.start_cross_map_leg_walk(dest_mps).is_err() {
                    self.cancel_automove();
                }
            }
        }
    }

    /// Intercepts `S2C 0x28` (`msg_type == 1`, `Say`) for active `WayOutNPC` hops (`0x00506d70`).
    ///
    /// Returns `true` only when `dialog_param`, repeat-text guard (`0x00506dac`), and 1-based
    /// `SelIndexs[sub_idx]` (`sel - 1` at `0x00506dea`) all validate; otherwise cancels the
    /// active `CrossMapPlan` and returns `false` so `NpcDialogState`/`KUiMsgSel` opens normally.
    fn try_intercept_wayout_say(
        &mut self,
        dialog_param: u32,
        question: &str,
        options: &[String],
    ) -> bool {
        if self.pending_wayout_sel_chain.is_none() {
            return false;
        }
        if self.auto_move.cross_map_plan().is_none() {
            self.pending_wayout_sel_chain = None;
            return false;
        }

        let say_text = format!("{question}|{}", options.join("|"));
        let validated_index = {
            let chain = self
                .pending_wayout_sel_chain
                .as_ref()
                .expect("checked above");
            let param_matches = chain
                .expected_dialog_param
                .is_none_or(|expected| expected == dialog_param);
            let is_repeat = chain.last_say_text.as_deref() == Some(say_text.as_str());
            let sel_0based = chain
                .sel_chain
                .get(chain.sub_idx)
                .copied()
                .filter(|&sel| sel > 0)
                .map(|sel| (sel - 1) as usize)
                .filter(|&idx| idx < options.len());
            if param_matches && !is_repeat {
                sel_0based
            } else {
                None
            }
        };

        let Some(select_index) = validated_index else {
            self.cancel_automove();
            return false;
        };

        if let Some(chain) = self.pending_wayout_sel_chain.as_mut() {
            chain.last_say_text = Some(say_text);
            chain.sub_idx += 1;
        }
        let pkt = ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(
            select_index as u32,
            dialog_param,
        )));
        self.outbound_packets.push(pkt);
        true
    }

    fn check_pending_wayout_npc_arrival(&mut self) -> bool {
        let Some((npc_name, npc_mps)) = self
            .pending_wayout_npc
            .as_ref()
            .map(|p| (p.npc_name.clone(), p.npc_mps))
        else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.cancel_automove();
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.cancel_automove();
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let normalized_name = jx2_quest::normalize_npc_name(&npc_name).to_lowercase();
        let Some((npc_dw_id, live_pos)) = self.find_dialog_npc_near(&normalized_name, npc_mps)
        else {
            return false;
        };
        if !is_within_npc_talk_range((local_pos.x, local_pos.y), live_pos) {
            return false;
        }

        let pending = self
            .pending_wayout_npc
            .take()
            .expect("pending_wayout_npc checked above");
        self.stop_same_map_leg_preserving_cross_map();
        let _ = self.sim.world.send_command(local_key, NpcCommand::Stand);
        self.outbound_packets
            .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                npc_dw_id,
            )));
        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
        self.pending_wayout_sel_chain = Some(PendingWayOutSelChain {
            expected_dialog_param: pending.expected_dialog_param,
            sel_chain: pending.sel_chain,
            sub_idx: 0,
            last_say_text: None,
        });
        true
    }

    /// Checks whether an active auto-approach for `pending_talk_npc_id` has entered `< 1024` MPS.
    /// Returns `true` when `C2S 0x23 cmd = 4` was emitted and auto-move was stopped.
    fn check_pending_talk_arrival(&mut self) -> bool {
        let Some(npc_dw_id) = self.pending_talk_npc_id else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.pending_talk_npc_id = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_talk_npc_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();

        let Some(target_key) = self.sim.world.get_by_dw_id(npc_dw_id) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.pending_talk_npc_id = None;
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_talk_npc_id = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();

        if !is_within_npc_talk_range((local_pos.x, local_pos.y), (target_pos.x, target_pos.y)) {
            return false;
        }

        self.pending_talk_npc_id = None;
        if self.auto_move.is_active() {
            self.cancel_automove();
        }
        let _ = self.sim.world.send_command(local_key, NpcCommand::Stand);
        self.outbound_packets
            .push(ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(
                npc_dw_id,
            )));
        self.npc_dialog.set_last_talk_npc_id(Some(npc_dw_id));
        true
    }

    /// Checks whether a pending ground-object pickup is within `<= 200` MPS (`0x00590083..0x0059015e`).
    /// Emits `C2S 0x26/0x03` and clears `pending_pickup_obj_id` when in range, otherwise approaches.
    fn check_pending_obj_pickup(&mut self) -> bool {
        const PICK_OBJ_RANGE_MPS: i32 = 200;

        let Some(obj_id) = self.pending_pickup_obj_id else {
            return false;
        };
        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            self.pending_pickup_obj_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_pickup_obj_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();

        let Some(obj) = self.sim.world.ground_objects.get(obj_id) else {
            self.pending_pickup_obj_id = None;
            return false;
        };
        let obj_pos = (obj.mps_x, obj.mps_y);

        let dx = f64::from(obj_pos.0) - f64::from(local_pos.x);
        let dy = f64::from(obj_pos.1) - f64::from(local_pos.y);
        let dist = (dx * dx + dy * dy).sqrt() as i32;
        if dist <= PICK_OBJ_RANGE_MPS {
            self.pending_pickup_obj_id = None;
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(obj_id)));
            true
        } else {
            let _ = self.issue_move_command(obj_pos, false);
            true
        }
    }

    fn is_target_hostile(
        &self,
        local_key: jx2_world::EntityKey,
        target_key: jx2_world::EntityKey,
    ) -> bool {
        let relation_ctx = RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        matches!(
            self.sim
                .world
                .evaluate_relation(Some(local_key), Some(target_key), &relation_ctx),
            RelationOutcome::Raw(RelationRaw(0x8))
        )
    }

    fn is_target_dw_id_hostile(&self, target_dw_id: u32) -> bool {
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        self.is_target_hostile(local_key, target_key)
    }

    fn is_transient_attack_block(doing: NpcDoing) -> bool {
        matches!(
            doing,
            NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::Hurt
                | NpcDoing::Hurt2
                | NpcDoing::Knockdown
                | NpcDoing::GetUp
                | NpcDoing::KnockBack
                | NpcDoing::Drag
                | NpcDoing::Jump
        )
    }

    fn is_local_transiently_blocked_for_attack(&self) -> bool {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|entity| Self::is_transient_attack_block(entity.doing))
    }

    fn is_target_type1_live_hostile(&self, skill_id: u16, target_dw_id: u32) -> bool {
        let Some(combat_row) = self.sim.world.skills.combat_row(skill_id) else {
            return false;
        };
        if combat_row.target_type != 1 {
            return false;
        }
        let Some(skill_def) = self.sim.world.skills.get(skill_id) else {
            return false;
        };
        if skill_def.skill_type == 8 {
            return false;
        }
        let Some(local_key) = self.sim.world.local_player else {
            return false;
        };
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        self.is_target_hostile(local_key, target_key)
    }

    fn resolve_skill_raw_max_range_mps(&self, skill_id: u16) -> i32 {
        let actor_alive = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|actor| !matches!(actor.doing, NpcDoing::Death | NpcDoing::Corpse));
        let equipped_weapon_detail_type = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)))
            .map(|placed| u16::from(placed.item.key.detail));
        let effective_roster = self.effective_skill_roster();
        self.resolve_skill_level_and_range(
            skill_id,
            actor_alive,
            equipped_weapon_detail_type,
            &effective_roster,
        )
        .3
    }

    fn entity_distance_mps(&self, target_dw_id: u32) -> Option<i32> {
        let local_key = self.sim.world.local_player?;
        let actor = self.sim.world.get(local_key)?;
        let target_key = self.sim.world.get_by_dw_id(target_dw_id)?;
        let target_entity = self.sim.world.get(target_key)?;
        let actor_pos = actor.mps_pos();
        let target_pos = target_entity.mps_pos();
        Some(jx2_combat::mps_distance(
            (actor_pos.x, actor_pos.y),
            (target_pos.x, target_pos.y),
        ))
    }

    fn target_type1_hostile_out_of_range(
        &self,
        skill_id: u16,
        target_dw_id: u32,
    ) -> Option<(i32, i32)> {
        if !self.is_target_type1_live_hostile(skill_id, target_dw_id) {
            return None;
        }
        let max_range_mps = self.resolve_skill_raw_max_range_mps(skill_id);
        if max_range_mps <= 0 {
            return None;
        }
        let distance_mps = self.entity_distance_mps(target_dw_id)?;
        (distance_mps > max_range_mps).then_some((distance_mps, max_range_mps))
    }

    // See docs/evidence/left-click-auto-attack-and-burst-time-gate.md (§2, `KNpc::SetActiveSkill` / `KNpc::DoAttack`).
    fn cast_targeted_or_chase(
        &mut self,
        skill_id: u16,
        target_dw_id: u32,
        continue_attack: bool,
    ) -> CombatInputOutcome {
        self.follow_target_dw_id = None;
        let (decision, range_mps) = if let Some((distance_mps, raw_range_mps)) =
            self.target_type1_hostile_out_of_range(skill_id, target_dw_id)
        {
            let (precheck, range_mps) =
                self.check_cast_with_range(skill_id, CastTarget::Entity(target_dw_id));
            match precheck {
                CastDecision::Admitted(_) => (
                    CastDecision::Rejected(CastRejection::OutOfRange {
                        distance_mps,
                        max_range_mps: raw_range_mps,
                    }),
                    range_mps,
                ),
                other => (other, range_mps),
            }
        } else {
            self.request_cast_inner(skill_id, CastTarget::Entity(target_dw_id), false)
        };
        let is_leap = self
            .sim
            .world
            .skills
            .get(skill_id)
            .is_some_and(|def| matches!(def.skill_type, 7 | 14));
        let retain_continue =
            continue_attack && !is_leap && self.is_target_dw_id_hostile(target_dw_id);
        match decision {
            CastDecision::Rejected(CastRejection::OutOfRange { max_range_mps, .. }) => {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    range_mps: max_range_mps.max(1),
                    continue_attack: retain_continue,
                    chasing: true,
                });
                let _ = self.check_pending_chase_attack();
                CombatInputOutcome::Moved(true)
            }
            CastDecision::Admitted(_) => {
                if retain_continue {
                    self.pending_chase_attack = Some(PendingChaseAttack {
                        target_dw_id,
                        skill_id,
                        range_mps: range_mps.max(1),
                        continue_attack: true,
                        chasing: false,
                    });
                } else {
                    self.pending_chase_attack = None;
                }
                CombatInputOutcome::Cast(decision)
            }
            CastDecision::Rejected(CastRejection::OnCooldown { .. }) if retain_continue => {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    range_mps: range_mps.max(1),
                    continue_attack: true,
                    chasing: false,
                });
                CombatInputOutcome::Cast(decision)
            }
            CastDecision::Rejected(CastRejection::ActorUnavailable)
                if retain_continue && self.is_local_transiently_blocked_for_attack() =>
            {
                self.pending_talk_npc_id = None;
                self.pending_pickup_obj_id = None;
                if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                    self.cancel_automove();
                }
                self.pending_chase_attack = Some(PendingChaseAttack {
                    target_dw_id,
                    skill_id,
                    range_mps: range_mps.max(1),
                    continue_attack: true,
                    chasing: false,
                });
                CombatInputOutcome::Cast(decision)
            }
            _ => {
                self.pending_chase_attack = None;
                CombatInputOutcome::Cast(decision)
            }
        }
    }

    // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§4.1 + Addendum, 0x0058fcde..0x0058fe8f).
    fn check_follow_player(&mut self) -> bool {
        let Some(target_dw_id) = self.follow_target_dw_id else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.follow_target_dw_id = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.follow_target_dw_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.follow_target_dw_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let Some(target_key) = self.sim.world.get_by_dw_id(target_dw_id) else {
            self.follow_target_dw_id = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.follow_target_dw_id = None;
            return false;
        };
        if target_entity.kind != NpcKind::Player
            || matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse)
        {
            self.follow_target_dw_id = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();
        let dx = i64::from(local_pos.x) - i64::from(target_pos.x);
        let dy = i64::from(local_pos.y) - i64::from(target_pos.y);
        let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
        let threshold_sq = FOLLOW_PLAYER_DISTANCE_MPS * FOLLOW_PLAYER_DISTANCE_MPS;
        if dist_sq > threshold_sq {
            let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
            return true;
        }
        false
    }

    // See docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md (§4, 0x0058fd00..0x0058ffdb, 0x00510820)
    // and docs/evidence/left-click-auto-attack-and-burst-time-gate.md (§2).
    fn check_pending_chase_attack(&mut self) -> bool {
        let Some(chase) = self.pending_chase_attack else {
            return false;
        };
        let Some(local_key) = self.sim.world.local_player else {
            self.pending_chase_attack = None;
            return false;
        };
        let Some(local_entity) = self.sim.world.get(local_key) else {
            self.pending_chase_attack = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_chase_attack = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();
        let local_doing = local_entity.doing;

        let Some(target_key) = self.sim.world.get_by_dw_id(chase.target_dw_id) else {
            self.pending_chase_attack = None;
            return false;
        };
        let Some(target_entity) = self.sim.world.get(target_key) else {
            self.pending_chase_attack = None;
            return false;
        };
        if matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_chase_attack = None;
            return false;
        }
        if chase.continue_attack && !self.is_target_hostile(local_key, target_key) {
            self.pending_chase_attack = None;
            return false;
        }
        let target_pos = target_entity.mps_pos();

        let dx = i64::from(local_pos.x) - i64::from(target_pos.x);
        let dy = i64::from(local_pos.y) - i64::from(target_pos.y);
        let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
        let range_sq = i64::from(chase.range_mps).saturating_mul(i64::from(chase.range_mps));
        let approach_range = if chase.range_mps <= 40 {
            chase.range_mps
        } else {
            ((chase.range_mps * 2) / 3).max(40).min(chase.range_mps)
        };
        let approach_sq = i64::from(approach_range).saturating_mul(i64::from(approach_range));
        let need_move = if chase.chasing {
            dist_sq > approach_sq
        } else {
            dist_sq > range_sq
        };

        if need_move {
            if !chase.chasing {
                if let Some(pending) = self.pending_chase_attack.as_mut() {
                    pending.chasing = true;
                }
            }
            let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
            true
        } else {
            if chase.chasing {
                if let Some(pending) = self.pending_chase_attack.as_mut() {
                    pending.chasing = false;
                }
            }
            if let Some((_, max_range_mps)) =
                self.target_type1_hostile_out_of_range(chase.skill_id, chase.target_dw_id)
            {
                self.pending_chase_attack = Some(PendingChaseAttack {
                    range_mps: max_range_mps.max(1),
                    chasing: true,
                    ..chase
                });
                let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
                return true;
            }
            self.sim.world.halt_walk_run(local_key);
            let (decision, updated_range) = self.request_cast_inner(
                chase.skill_id,
                CastTarget::Entity(chase.target_dw_id),
                true,
            );
            match decision {
                CastDecision::Admitted(_) => {
                    if chase.continue_attack {
                        self.pending_chase_attack = Some(PendingChaseAttack {
                            range_mps: updated_range.max(1),
                            chasing: false,
                            ..chase
                        });
                    } else {
                        self.pending_chase_attack = None;
                    }
                    true
                }
                CastDecision::Rejected(CastRejection::OutOfRange { max_range_mps, .. }) => {
                    self.pending_chase_attack = Some(PendingChaseAttack {
                        range_mps: max_range_mps.max(1),
                        chasing: true,
                        ..chase
                    });
                    let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
                    true
                }
                CastDecision::Rejected(CastRejection::OnCooldown { .. }) => true,
                CastDecision::Rejected(CastRejection::ActorUnavailable)
                    if Self::is_transient_attack_block(local_doing) =>
                {
                    true
                }
                _ => {
                    self.pending_chase_attack = None;
                    true
                }
            }
        }
    }

    fn drive_automove_tick(&mut self) {
        let Some(cur_mps) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| {
                let pos = entity.mps_pos();
                (pos.x, pos.y)
            })
        else {
            if self.auto_move.is_active() {
                self.cancel_automove();
            } else {
                self.pending_waypoint_sync = None;
                self.last_automove_pos = None;
                self.automove_stuck_ticks = 0;
            }
            return;
        };

        if !self.auto_move.is_active() {
            self.pending_waypoint_sync = None;
            self.last_automove_pos = None;
            self.automove_stuck_ticks = 0;
            return;
        }

        if let Some(pending) = self.pending_waypoint_sync {
            if !self.cmd_emitter.is_debounced(self.sim.loop_rate) {
                self.pending_waypoint_sync = None;
                let _ = self.issue_move_command(pending, false);
            }
        }

        if self.last_automove_pos == Some(cur_mps) {
            self.automove_stuck_ticks = self.automove_stuck_ticks.saturating_add(1);
        } else {
            self.automove_stuck_ticks = 0;
            self.last_automove_pos = Some(cur_mps);
        }

        let _ = self.dispatch_automove_step(cur_mps, self.automove_stuck_ticks);
    }

    /// Checks a request using the current world entity, target and skill state. Legacy anchor: 0x004a2f00.
    #[must_use]
    pub fn check_cast(&self, skill_id: u16, target: CastTarget) -> CastDecision {
        self.check_cast_with_range(skill_id, target).0
    }

    fn resolve_skill_level_and_range(
        &self,
        skill_id: u16,
        actor_alive: bool,
        equipped_weapon_detail_type: Option<u16>,
        effective_roster: &jx2_combat::LocalSkillRoster,
    ) -> (u8, bool, Option<jx2_combat::SkillLevelData>, i32) {
        let is_default_normal_attack = skill_id
            == self
                .sim
                .world
                .skills
                .default_normal_skill_for_weapon(equipped_weapon_detail_type);

        // Pass level 1 when unlearned so validate_cast reports SkillNotLearned (except the active
        // weapon's default normal attack, which is castable at level 1 without being in local_skills).
        // Map base_level > u8::MAX to 0 so is_valid_skill_level rejects instead of clamping to 255.
        let learned_level = effective_roster.base_level(skill_id);
        let chosen_level = [self.right_skill, self.left_skill]
            .into_iter()
            .flatten()
            .find(|&(id, _)| id == skill_id)
            .map(|(_, lvl)| lvl)
            .filter(|&lvl| lvl > 0);
        let skill_level = learned_level.map_or(1, |lvl| {
            let learned_u8 = u8::try_from(lvl).unwrap_or(0);
            if learned_u8 == 0 {
                0
            } else if let Some(chosen) = chosen_level {
                chosen.min(learned_u8)
            } else {
                learned_u8
            }
        });

        let skill_def = self.sim.world.skills.get(skill_id);
        // Active right-selectable skill types; excludes passive (3), sit (6), item (50), etc.
        let skill_supported =
            skill_def.is_some_and(|def| !matches!(def.skill_type % 100, 0 | 3 | 6 | 25 | 50));

        let combat_row = self.sim.world.skills.combat_row(skill_id);
        let fallback_range = combat_row.map_or(0, |row| row.use_range);
        let level_valid = self
            .sim
            .world
            .skills
            .is_valid_skill_level(skill_id, skill_level);
        // Skip VFS script I/O when validate_cast will reject before range/cost evaluation.
        let level_data = if actor_alive
            && skill_def.is_some()
            && level_valid
            && (learned_level.is_some() || (is_default_normal_attack && skill_level == 1))
            && skill_supported
        {
            self.sim
                .resolve_skill_level(skill_id, skill_level)
                .and_then(Result::ok)
        } else {
            None
        };
        let max_range_mps = level_data
            .as_ref()
            .and_then(|data| data.attr_value("skill_use_range"))
            .unwrap_or(fallback_range);
        (skill_level, skill_supported, level_data, max_range_mps)
    }

    fn check_cast_with_range(&self, skill_id: u16, target: CastTarget) -> (CastDecision, i32) {
        self.check_cast_with_range_and_combo_root(skill_id, None, target)
    }

    fn check_cast_with_range_and_combo_root(
        &self,
        skill_id: u16,
        combo_root: Option<u16>,
        target: CastTarget,
    ) -> (CastDecision, i32) {
        let Some(local_key) = self.sim.world.local_player else {
            return (CastDecision::Rejected(CastRejection::ActorUnavailable), 0);
        };
        let Some(actor) = self.sim.world.get(local_key) else {
            return (CastDecision::Rejected(CastRejection::ActorUnavailable), 0);
        };
        let actor_alive = !matches!(actor.doing, NpcDoing::Death | NpcDoing::Corpse);
        let actor_pos = actor.mps_pos();

        let equipped_weapon = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(2)));
        let equipped_weapon_detail_type =
            equipped_weapon.map(|placed| u16::from(placed.item.key.detail));
        let mut effective_roster = self.effective_skill_roster();
        if let Some(root_id) = combo_root {
            if root_id != skill_id && effective_roster.base_level(skill_id).is_none() {
                if let Some(root_level) = effective_roster.base_level(root_id) {
                    effective_roster.apply_learned_level(skill_id, root_level);
                }
            }
        }
        let (skill_level, skill_supported, level_data, max_range_mps) = self
            .resolve_skill_level_and_range(
                skill_id,
                actor_alive,
                equipped_weapon_detail_type,
                &effective_roster,
            );

        let combat_row = self.sim.world.skills.combat_row(skill_id);
        let fallback_cast_in_city = combat_row.is_none_or(|row| row.cast_in_city);
        let target_type = combat_row.map_or(2, |row| row.target_type);
        let fallback_valid_object = combat_row.map_or(0, |row| row.valid_object);
        let horse_limit = combat_row.map_or(0, |row| row.horse_limit);
        let weapon_limit = combat_row.map_or(-1, |row| row.weapon_limit);
        let vitals = actor.vital_sync;
        let (cast_in_city, valid_object, mana_cost, life_cost, stamina_cost) =
            if let Some(data) = level_data.as_ref() {
                let mana = data.cost_mana().max(0);
                let life = resolve_percent_cost(
                    data.attr_value("cost_life_point").unwrap_or(0),
                    data.attr_value("cost_life_percent").unwrap_or(0),
                    vitals.max_life,
                );
                let stamina = data.attr_value("cost_stamina_point").unwrap_or(0).max(0);
                let valid_object = data
                    .attr_value("skill_valid_object")
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(fallback_valid_object);
                (
                    data.attr_value("skill_cast_in_city")
                        .map_or(fallback_cast_in_city, |v| v != 0),
                    valid_object,
                    mana,
                    life,
                    stamina,
                )
            } else {
                (fallback_cast_in_city, fallback_valid_object, 0, 0, 0)
            };

        let actor_is_riding = actor.equipment.is_riding || (actor.entity_flags & 0x2 != 0);
        // `0x004abdb0` (`KNpc::IsRidingWarHorse`): slot 0xa horse kind == 6 (Yang Family) or 20.
        let actor_has_warhorse = actor_is_riding
            && self.items.as_ref().is_some_and(|items| {
                let view = EquipmentView::new(&items.inventory, &items.equipment_slots);
                view.equipped(EquipmentSlot::new(0xa)).is_some_and(|horse| {
                    items.catalog.get(horse.item.key).is_some_and(|tpl| {
                        let horse_kind = tpl.require_non_novice_or_horse_kind();
                        (horse_kind == 6 && actor.current_camp == 6) || horse_kind == 20
                    })
                })
            });
        let equipped_weapon_durability = equipped_weapon.and_then(|placed| {
            placed
                .item
                .details
                .as_ref()
                .map(|d| i32::from(i16::from_le_bytes([d.fields[0x1c], d.fields[0x1d]])))
        });

        let (target_mps, target_alive, relation_allows_attack) = match target {
            CastTarget::Entity(dw_id) => {
                if let Some(target_key) = self.sim.world.get_by_dw_id(dw_id) {
                    if let Some(target_entity) = self.sim.world.get(target_key) {
                        let target_pos = target_entity.mps_pos();
                        let alive =
                            !matches!(target_entity.doing, NpcDoing::Death | NpcDoing::Corpse);
                        // Client peace byte `KNpc+0x39a5` has no nonzero writer and stays 0
                        // (`docs/evidence/task-36-peace-byte-writer-trace.md`).
                        let relation_ctx = RelationContext {
                            viewer_peace: Some(false),
                            target_peace: Some(false),
                            team_shortcut: None,
                        };
                        let outcome = self.sim.world.evaluate_relation(
                            Some(local_key),
                            Some(target_key),
                            &relation_ctx,
                        );
                        (
                            Some((target_pos.x, target_pos.y)),
                            alive,
                            matches!(outcome, RelationOutcome::Raw(RelationRaw(0x8))),
                        )
                    } else {
                        (None, false, false)
                    }
                } else {
                    (None, false, false)
                }
            }
            CastTarget::Trap(trap_id) => {
                let pos = u32::try_from(trap_id)
                    .ok()
                    .and_then(|obj_id| self.sim.world.ground_objects.get(obj_id))
                    .map(|obj| (obj.mps_x, obj.mps_y));
                (pos, pos.is_some(), true)
            }
            CastTarget::GroundMps { .. } => (None, false, false),
        };

        let snap = CastSnapshot {
            skill_id,
            skill_level,
            skill_supported,
            target_type,
            valid_object,
            target,
            actor_dw_id: Some(actor.dw_id),
            actor_mps: (actor_pos.x, actor_pos.y),
            actor_alive,
            actor_is_riding,
            actor_has_warhorse,
            actor_in_city: (actor.entity_flags & 0x8) != 0,
            cast_in_city,
            horse_limit,
            weapon_limit,
            equipped_weapon_detail_type,
            equipped_weapon_durability,
            actor_mana: self.local_mana_values().map(|(m, _)| m),
            actor_life: vitals.life,
            life_cost,
            actor_stamina: vitals.stamina.map(i32::from),
            stamina_cost,
            target_mps,
            target_alive,
            relation_allows_attack,
            max_range_mps,
            mana_cost,
            current_tick: self.sim.loop_rate,
        };

        let is_pk = matches!(target, CastTarget::Entity(dw_id) if self
            .sim
            .world
            .get_by_dw_id(dw_id)
            .and_then(|k| self.sim.world.get(k))
            .is_some_and(|e| e.kind == jx2_world::NpcKind::Player));
        let costs = level_data
            .as_ref()
            .map(|d| ExtendedCastCosts::from_level_data(d, is_pk))
            .unwrap_or_default();
        let mut available_reagents: Vec<(u32, i32)> = Vec::new();
        if let Some(items) = self.items.as_ref() {
            if let Some(bag) = items.inventory.room_view(ROOM_BAG) {
                for placed in bag.cells.into_iter().flatten() {
                    let count = placed.item.quantity().map_or(1, |q| i32::from(q.get()));
                    let packed_gd = (u32::from(placed.item.key.genre) << 16)
                        | u32::from(placed.item.key.detail);
                    available_reagents.push((packed_gd, count));
                    if packed_gd != u32::from(placed.item.key.particular) {
                        available_reagents.push((u32::from(placed.item.key.particular), count));
                    }
                }
            }
        }
        // Slot 12 holds genre=2 thrown weapon (detail 11) or ammo (detail 15); see equipment.rs::default_slot.
        let equip_slot_12_detail = self
            .equipment_view()
            .and_then(|view| view.equipped(EquipmentSlot::new(12)))
            .map(|placed| placed.item.key.detail);
        let has_thrown_weapon = self
            .items
            .as_ref()
            .map(|_| equip_slot_12_detail == Some(11));
        let has_ammo = self
            .items
            .as_ref()
            .map(|_| equip_slot_12_detail == Some(15));

        // Unsynced pools (gas, spirit, lingli, tianzi, love_degree) stay `None` (skipped by `check_pool_cost`).
        let extended_snap = ExtendedCastSnapshot {
            base: snap,
            costs,
            actor_max_mana: self.local_mana_values().map(|(_, max)| max),
            actor_gas: None,
            actor_max_gas: None,
            actor_spirit: None,
            actor_momentum: self.sim.world.momentum_cast_context(),
            actor_lingli: None,
            actor_tianzi: None,
            actor_love_degree: None,
            available_reagents,
            has_thrown_weapon,
            has_ammo,
        };
        let decision = validate_cast_extended(
            &self.sim.world.skills,
            &effective_roster,
            &self.sim.world.cooldowns,
            &self.sim.world.skill_mutex,
            &extended_snap,
        );
        (decision, max_range_mps)
    }

    /// Queues one attack after validating the local request. Legacy anchor: 0x004a086a.
    pub fn request_cast(&mut self, skill_id: u16, target: CastTarget) -> CastDecision {
        self.request_cast_inner(skill_id, target, false).0
    }

    fn request_cast_inner(
        &mut self,
        skill_id: u16,
        target: CastTarget,
        preserve_pending_chase: bool,
    ) -> (CastDecision, i32) {
        // Legacy `0x004a029c..0x004a035b`: burst_mode == 1 re-cast snaps to release and sends
        // C2S 0x23/0x26 before CanCast/cooldown rejection without overwriting `active_cast`.
        if let Some(local_key) = self.sim.world.local_player {
            let active_level = self
                .sim
                .world
                .get(local_key)
                .and_then(|e| e.active_cast)
                .map(|c| c.skill_level);
            if self
                .sim
                .world
                .try_interrupt_following_burst_mode(local_key, skill_id)
            {
                let skill_level = active_level.unwrap_or(1);
                let wire_target = match target {
                    CastTarget::Entity(id) => WireAttackTarget::EntityId(id),
                    CastTarget::Trap(id) => WireAttackTarget::CursorToken(id),
                    CastTarget::GroundMps { x, y } => WireAttackTarget::GroundMps { x, y },
                };
                let pkt = jx2_protocol::npc::C2sNpcCommandSync::attack(
                    skill_id,
                    skill_level,
                    wire_target,
                    0,
                    0,
                );
                self.outbound_packets
                    .push(ClientPacket::NpcCommandSync(pkt));
                return (
                    CastDecision::Admitted(jx2_combat::AdmittedCast {
                        skill_id,
                        skill_level,
                        target,
                        distance_mps: 0,
                    }),
                    0,
                );
            }
        }
        let effective_skill_id = self.sim.world.local_player.map_or(skill_id, |k| {
            self.sim.world.resolve_combo_cast_skill(k, skill_id)
        });
        let combo_root = (effective_skill_id != skill_id).then_some(skill_id);
        let (decision, max_range_mps) =
            self.check_cast_with_range_and_combo_root(effective_skill_id, combo_root, target);
        if let CastDecision::Admitted(admitted) = decision {
            let in_raw_range = |id: u32| {
                max_range_mps <= 0
                    || self
                        .entity_distance_mps(id)
                        .is_some_and(|dist| dist <= max_range_mps)
            };
            let wire_target = match target {
                CastTarget::Entity(id)
                    if self.is_target_type1_live_hostile(admitted.skill_id, id)
                        && in_raw_range(id) =>
                {
                    WireAttackTarget::EntityId(id)
                }
                _ => match admitted.target {
                    CastTarget::Entity(id) => WireAttackTarget::EntityId(id),
                    CastTarget::Trap(id) => WireAttackTarget::CursorToken(id),
                    CastTarget::GroundMps { x, y } => WireAttackTarget::GroundMps { x, y },
                },
            };
            let combat_row = self.sim.world.skills.combat_row(admitted.skill_id);
            let skill_def = self.sim.world.skills.get(admitted.skill_id);
            let skill_type = skill_def.map(|def| def.skill_type);
            let style1 = skill_def.map_or(0, |def| def.style1);
            let level_data = self
                .sim
                .resolve_skill_level(admitted.skill_id, admitted.skill_level)
                .and_then(Result::ok);
            let base_burst_time = level_data
                .as_ref()
                .and_then(|d| d.attr_value("skill_burst_time"))
                .filter(|&v| v > 0)
                .or_else(|| combat_row.map(|r| r.burst_time).filter(|&v| v > 0))
                .unwrap_or(17);
            let base_ankylose_time = level_data
                .as_ref()
                .and_then(|d| d.attr_value("skill_ankylose_time"))
                .or_else(|| combat_row.map(|r| r.ankylose_time))
                .unwrap_or(0)
                .max(0);
            let burst_speed_pct = level_data
                .as_ref()
                .and_then(|d| d.attr_value("skill_burst_speed_percent"))
                .or_else(|| combat_row.map(|r| r.burst_speed).filter(|&v| v != 0))
                .unwrap_or(100);
            let ankylose_speed_pct = level_data
                .as_ref()
                .and_then(|d| d.attr_value("skill_ankylose_speed_percent"))
                .or_else(|| combat_row.map(|r| r.ankylose_speed).filter(|&v| v != 0))
                .unwrap_or(100);

            let (attack_speed_raw, cast_speed) = self
                .sim
                .world
                .local_player
                .and_then(|k| self.sim.world.get(k))
                .map_or((100, 0), |e| {
                    (
                        e.stat_sync.combat_attrs.attack_speed,
                        e.stat_sync.combat_attrs.cast_speed,
                    )
                });
            // `CombatAttrSync::default()` starts at `0`, while live `S2C 0x34` `0x1f` sends `100`.
            let attack_speed = if attack_speed_raw > 0 {
                attack_speed_raw
            } else {
                100
            };

            // See docs/evidence/missile-wait-time-attack-speed-scaling.md (§2.2, §2.3).
            let speed_mods = self.sim.world.local_player.map_or_else(
                || {
                    jx2_combat::SecondarySpeedModifiers::from_roster(
                        &self.sim.world.local_skills,
                        admitted.skill_id,
                    )
                },
                |k| {
                    self.sim
                        .world
                        .secondary_speed_modifiers(k, admitted.skill_id)
                },
            );
            let scaled_burst = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
                base_burst_time,
                skill_type.unwrap_or(1),
                style1,
                false,
                burst_speed_pct,
                attack_speed,
                cast_speed,
                &speed_mods,
            )
            .max(1);
            let scaled_ankylose = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
                base_ankylose_time,
                skill_type.unwrap_or(1),
                style1,
                true,
                ankylose_speed_pct,
                attack_speed,
                cast_speed,
                &speed_mods,
            )
            .max(0);
            let burst_speed_rate =
                jx2_combat::compute_burst_speed_rate(base_burst_time, scaled_burst);
            let release_frame = scaled_burst as u32;
            let total_frames = release_frame.saturating_add(scaled_ankylose as u32);
            let cooldown_delay_ticks =
                self.resolve_skill_cast_interval(admitted.skill_id, admitted.skill_level);

            let Some(local_key) = self.sim.world.local_player else {
                return (
                    CastDecision::Rejected(CastRejection::ActorUnavailable),
                    max_range_mps,
                );
            };
            let caster_mps = self
                .sim
                .world
                .get(local_key)
                .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
            let (target_x, target_y) = match wire_target {
                WireAttackTarget::EntityId(id) => self
                    .sim
                    .world
                    .get_by_dw_id(id)
                    .and_then(|target_key| self.sim.world.get(target_key))
                    .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                        let mps = target_entity.mps_pos();
                        (mps.x, mps.y)
                    }),
                WireAttackTarget::GroundMps { x, y } => (x, y),
                WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
            };
            let frames = Some(u16::try_from(total_frames).unwrap_or(u16::MAX));
            // See docs/evidence/khinh-cong-leap-trajectory.md (§2): `skill_type == 7 | 14` routes to 3-phase leap.
            let leap_speed = combat_row.map_or(30, |r| r.burst_speed);
            let cmd = match skill_type {
                Some(skill_type @ (7 | 14)) => NpcCommand::Leap {
                    skill_id: admitted.skill_id,
                    skill_level: admitted.skill_level,
                    skill_type,
                    target_x,
                    target_y,
                    up_frames: combat_row.map_or(8, |r| r.burst_time),
                    down_frames: combat_row.map_or(8, |r| r.ankylose_time),
                    speed: leap_speed,
                },
                _ => NpcCommand::Attack {
                    target_x,
                    target_y,
                    frames,
                },
            };
            // Gate packet emission on FSM acceptance (`0x004a086a`).
            if !matches!(self.sim.world.send_command(local_key, cmd), Ok(true)) {
                return (
                    CastDecision::Rejected(CastRejection::ActorUnavailable),
                    max_range_mps,
                );
            }

            self.mount_channel = None;
            self.follow_target_dw_id = None;
            if !preserve_pending_chase {
                self.pending_chase_attack = None;
            }
            if self.auto_move.is_active() || self.has_active_cross_map_plan() {
                self.cancel_automove();
            }

            if let Some(entity) = self.sim.world.get_mut(local_key) {
                let cast_seq = entity.allocate_cast_seq();
                entity.last_skill_id = admitted.skill_id;
                entity.last_skill_level = admitted.skill_level;
                entity.last_attack_target = Some(wire_target);
                entity.burst_speed_rate = burst_speed_rate;
                entity.active_cast = Some(ActiveCastState {
                    skill_id: admitted.skill_id,
                    skill_level: admitted.skill_level,
                    target: wire_target,
                    release_frame,
                    total_frames,
                    released: false,
                    cooldown_delay_ticks,
                    cast_seq,
                    chain_depth: 0,
                });
                if skill_type == Some(20) {
                    let param1 = level_data
                        .as_ref()
                        .and_then(|d| d.attr_value("skill_param1"))
                        .unwrap_or(0);
                    if param1 != 0 {
                        entity.rush = Some(jx2_world::RushState {
                            speed_mps_per_tick: param1.saturating_abs(),
                            allow_pass_target: param1 < 0,
                            target_mps: (target_x, target_y),
                        });
                    }
                }
            }

            // See docs/evidence/khinh-cong-leap-trajectory.md (§3): `skill_type == 7` starts cooldown
            // on `Special3` completion (`0x004a63fd`), not on entry (`0x004a3b73`).
            let defer_leap_cooldown = matches!(skill_type, Some(7)) && leap_speed > 0;
            if !defer_leap_cooldown {
                let action_offset = if matches!(skill_type, Some(17 | 20)) {
                    0
                } else {
                    total_frames
                };
                self.sim.world.record_local_skill_cooldown(
                    admitted.skill_id,
                    self.sim.loop_rate,
                    action_offset,
                    cooldown_delay_ticks,
                );
            }

            let pkt = jx2_protocol::npc::C2sNpcCommandSync::attack(
                admitted.skill_id,
                admitted.skill_level,
                wire_target,
                0,
                0,
            );
            self.outbound_packets
                .push(ClientPacket::NpcCommandSync(pkt));
            self.sim.world.record_combo_chain_window(
                local_key,
                skill_id,
                admitted.skill_id,
                admitted.skill_level,
            );
        }
        (decision, max_range_mps)
    }

    fn team_sync_snapshot(&self) -> TeamSyncSnapshot {
        let bound_dw_id =
            self.sim
                .world
                .local_player
                .and_then(|key| match self.sim.world.counterpart_for(key) {
                    CounterpartLookup::Bound(cp) => Some(cp.dw_id),
                    _ => None,
                });
        match (bound_dw_id, self.sim.world.local_team_state()) {
            (
                Some(local_id),
                LocalTeamState::Owned {
                    owner_dw_id,
                    authority,
                    active,
                    leader_id,
                    loot_mode,
                    slots,
                },
            ) if *owner_dw_id == local_id => {
                let slot_dw_ids: [u32; MAX_TEAM_MEMBERS] = std::array::from_fn(|i| slots[i].dw_id);
                let member_count = slot_dw_ids.iter().filter(|&&id| id != 0).count();
                TeamSyncSnapshot {
                    bound_dw_id: Some(local_id),
                    authoritative: *authority == TeamRosterAuthority::Authoritative,
                    active: *active,
                    leader_id: *leader_id,
                    loot_mode: *loot_mode,
                    slot_dw_ids,
                    member_count,
                }
            }
            _ => TeamSyncSnapshot {
                bound_dw_id,
                authoritative: false,
                active: false,
                leader_id: 0,
                loot_mode: 0,
                slot_dw_ids: [0; MAX_TEAM_MEMBERS],
                member_count: 0,
            },
        }
    }

    fn apply_party_team_sync_event(
        &mut self,
        ev: &S2cTeamSyncEvent,
        pre: &TeamSyncSnapshot,
        post: &TeamSyncSnapshot,
    ) {
        let Some(local_dw_id) = post.bound_dw_id else {
            return;
        };
        let same_bound_owner = pre.bound_dw_id == Some(local_dw_id);
        let should_apply = match ev {
            S2cTeamSyncEvent::CreateTeam => {
                same_bound_owner && !pre.active && post.active && post.authoritative
            }
            S2cTeamSyncEvent::DisbandTeam => {
                same_bound_owner
                    && (pre.active || pre.member_count > 0 || !pre.authoritative)
                    && !post.active
                    && post.authoritative
            }
            S2cTeamSyncEvent::AddMember { member_dw_id, .. } => {
                same_bound_owner
                    && pre.authoritative
                    && pre.active
                    && post.authoritative
                    && post.active
                    && *member_dw_id != 0
                    && !pre.slot_dw_ids.contains(member_dw_id)
                    && post.slot_dw_ids.contains(member_dw_id)
            }
            S2cTeamSyncEvent::RemoveMember { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && pre.active
                    && (post.active != pre.active
                        || post.leader_id != pre.leader_id
                        || post.slot_dw_ids != pre.slot_dw_ids)
            }
            S2cTeamSyncEvent::FullSnapshot { .. } => {
                same_bound_owner
                    && post.active
                    && (!pre.active
                        || !pre.authoritative
                        || post.leader_id != pre.leader_id
                        || post.loot_mode != pre.loot_mode
                        || post.slot_dw_ids != pre.slot_dw_ids)
            }
            S2cTeamSyncEvent::LeaderChanged { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && post.authoritative
                    && post.active
                    && post.leader_id != pre.leader_id
            }
            S2cTeamSyncEvent::LootModeSync { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && post.authoritative
                    && post.active
                    && post.loot_mode != pre.loot_mode
            }
            S2cTeamSyncEvent::ApplyReceived { .. } => {
                post.authoritative
                    && post.active
                    && post.member_count > 0
                    && post.leader_id == local_dw_id
            }
            S2cTeamSyncEvent::InviteReceived { .. }
            | S2cTeamSyncEvent::JoinedNotice { .. }
            | S2cTeamSyncEvent::RejectedNoticeA { .. }
            | S2cTeamSyncEvent::RejectedNoticeB { .. } => true,
            S2cTeamSyncEvent::MemberAttrSync { .. } => {
                same_bound_owner && post.authoritative && post.active
            }
            S2cTeamSyncEvent::MemberPosSync { .. } => false,
        };
        if should_apply {
            self.party
                .on_team_sync_event_at(ev, local_dw_id, self.session_clock_ms);
            if matches!(ev, S2cTeamSyncEvent::RemoveMember { .. })
                && (!post.active || post.member_count == 0)
            {
                self.party.clear_applies();
            }
        }
    }
}

#[inline]
fn world_path_cell_to_mps(cell: (i32, i32)) -> (i32, i32) {
    // Legacy `WorldPathFinder` (`z_unpacked.exe 0x005fc813 / 0x005fc839`): `cell << 5`.
    (cell.0.saturating_mul(32), cell.1.saturating_mul(32))
}

struct ActionPointExplicitTarget {
    map_id: u16,
    mps: Option<(i32, i32)>,
}

fn parse_action_point_target(action: &str) -> (&str, Option<ActionPointExplicitTarget>) {
    let mut parts = action.split(',').map(str::trim);
    let kind = parts.next().unwrap_or("");
    let Some(map_id) = parts
        .next()
        .and_then(|tok| tok.parse::<u16>().ok())
        .filter(|&id| id > 0)
    else {
        return (kind, None);
    };
    let mps = match (
        parts.next().and_then(|tok| tok.parse::<i32>().ok()),
        parts.next().and_then(|tok| tok.parse::<i32>().ok()),
    ) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    (kind, Some(ActionPointExplicitTarget { map_id, mps }))
}

struct WorldEquipSkillLookup<'a> {
    skills: &'a jx2_combat::SkillTable,
    local_skills: &'a jx2_combat::LocalSkillRoster,
}

impl EquipSkillLookup for WorldEquipSkillLookup<'_> {
    fn lookup_skill(&self, skill_id: u16) -> Option<MijiSkillInfo> {
        let def = self.skills.get(skill_id)?;
        Some(MijiSkillInfo {
            style: def.style1,
            level: self.local_skills.base_level(skill_id).unwrap_or(0),
        })
    }
}

fn resolve_show_chat_text(table: &StringResourceTable, p: &S2cPlayerShowChat) -> Option<String> {
    let raw_text = if p.flag1 != 0 {
        let raw = jx2_data::utf8_to_tcvn3(&p.msg);
        if raw.is_empty() {
            return None;
        }
        let mut buf = [0u8; 4];
        let n = raw.len().min(4);
        buf[..n].copy_from_slice(&raw[..n]);
        let id = u32::from_le_bytes(buf);
        u16::try_from(id)
            .ok()
            .and_then(|k| table.get(k))?
            .to_owned()
    } else if p.reserved > 0 {
        let bytes = jx2_data::utf8_to_tcvn3(&p.msg);
        let len = (p.reserved as usize).min(510).min(bytes.len());
        let decoded = jx2_data::tcvn3_to_utf8(&bytes[..len]);
        decoded.split('\0').next().unwrap_or_default().to_owned()
    } else {
        p.msg.split('\0').next().unwrap_or_default().to_owned()
    };
    Some(strip_color_tags(&raw_text))
}

fn reject_local(action: &'static str, item_id: u32, reason: &'static str) -> bool {
    tracing::info!(action, item_id, reason, "item request rejected locally");
    false
}

/// Resolves flat + percentage vital cost (`0x00595a92..0x00595b3b`), clamping `>= 1` when `percent > 0`.
fn resolve_percent_cost(point: i32, percent: i32, max_vital: Option<i32>) -> i32 {
    let pct_part = max_vital.map_or(0, |max| {
        i32::try_from(i64::from(max).saturating_mul(i64::from(percent)) / 100).unwrap_or(i32::MAX)
    });
    let mut total = point.saturating_add(pct_part);
    if percent > 0 && total == 0 {
        total = 1;
    }
    total.max(0)
}

/// Read-only F3 Tab 4 (`KUiMarriageInfo`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarriageInfoView {
    pub spouse_name: String,
    pub spouse_online: bool,
    pub spouse_friendliness: u32,
    pub male_name: String,
    pub female_name: String,
    pub dong_tam_text: String,
    pub date_text: String,
    pub portrait_index: Option<u8>,
    pub skill_levels: [u16; 5],
}

/// Domain actions mapped to all 15 `C2S 0x57` (`C2sMasterPrentice`) sub-commands (`0x00..=0x0e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterPrenticeAction {
    Relay00 {
        param: u32,
    },
    Relay01 {
        param: u32,
        flag: u8,
    },
    Relay02 {
        name: String,
    },
    Relay03,
    Relay04 {
        param: u32,
    },
    Relay05,
    ChangeWords {
        words: String,
    },
    MasterTransfer {
        name: String,
    },
    MasterLalala {
        name: String,
    },
    PrenticeTransfer {
        name: String,
    },
    Relay0a {
        name: String,
        param: u32,
    },
    /// `sub 0x0b` is an empty server no-op (`SO2GameSvrD 0x0066b56f`); rejected without emitting packets.
    ServerNoOp,
    Relay0c {
        name: String,
        param: u32,
    },
    Relay0d {
        name: String,
        param: u32,
    },
    QueryTree,
}

/// Lineage state synchronized from `S2C 0x7f` (`S2cMasterPrenticeSync`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MasterPrenticeState {
    pub words: String,
    pub root_name: String,
    pub root: Option<MasterPrenticeNode>,
    pub pending: Vec<MasterPrenticePendingEntry>,
    pub last_control_event: Option<(u8, Vec<u8>)>,
    pub control_refresh_count: u32,
    pub last_incremental_event: Option<(u8, Vec<u8>)>,
    pub incremental_update_count: u32,
    pub unknown_sub_count: u32,
    pub last_unknown_sub: Option<u8>,
}

/// Flattened lineage member entry for F3 Tab 3 (`KUiMasterPrentice`) rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeMemberView {
    pub name: String,
    pub is_master: bool,
    pub level: u16,
    pub online: bool,
}

/// Read-only F3 Tab 3 (`KUiMasterPrentice`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeView {
    pub words: String,
    pub root_name: String,
    pub master_points: i32,
    pub moral_points: i32,
    pub task_id: i16,
    pub task_progress: i16,
    pub members: Vec<MasterPrenticeMemberView>,
    pub pending: Vec<MasterPrenticePendingEntry>,
}

impl MasterPrenticeState {
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.root
            .as_ref()
            .is_some_and(MasterPrenticeNode::is_enabled)
    }

    fn apply_packet(&mut self, pkt: &S2cMasterPrenticeSync, local_name: Option<&str>) {
        match pkt {
            S2cMasterPrenticeSync::FullTree {
                words,
                root_name,
                root,
            } => {
                self.words = words.clone();
                self.root_name = root_name.clone();
                self.root = Some((**root).clone());
            }
            S2cMasterPrenticeSync::PendingList { entries } => {
                self.pending = entries.clone();
            }
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind,
                payload,
            } => {
                self.apply_incremental(*update_kind, payload, local_name);
            }
            S2cMasterPrenticeSync::Control {
                control_kind,
                payload,
            } => {
                // `0x0053e490` dispatches `0x00..=0x14` and emits `CDC 0x80`.
                if *control_kind <= 0x14 {
                    self.last_control_event = Some((*control_kind, payload.clone()));
                    self.control_refresh_count = self.control_refresh_count.saturating_add(1);
                } else {
                    self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                    self.last_unknown_sub = Some(*control_kind);
                }
            }
            S2cMasterPrenticeSync::UnknownSub { sub_cmd, .. } => {
                self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                self.last_unknown_sub = Some(*sub_cmd);
            }
        }
    }

    fn apply_incremental(&mut self, update_kind: u8, payload: &[u8], local_name: Option<&str>) {
        self.last_incremental_event = Some((update_kind, payload.to_vec()));
        self.incremental_update_count = self.incremental_update_count.saturating_add(1);
        match update_kind {
            0x00 | 0x01 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        if update_kind == 0x00 {
                            node.set_online(true);
                            node.set_flags(node.flags() | 0x01);
                            node.set_expire_offset(i32::MAX);
                        }
                        if payload.len() >= 0x40 {
                            copy_nul_tcvn3_into(
                                &mut node.raw_head[0x3c..0x5c],
                                &payload[0x20..0x40],
                            );
                        }
                        if payload.len() >= 0x48 {
                            node.raw_head[0x26] = payload[0x43];
                            node.raw_head[0x27] = payload[0x42];
                            node.raw_head[0x28..0x2a].copy_from_slice(&payload[0x40..0x42]);
                            node.raw_head[0x2a..0x2c].copy_from_slice(&payload[0x44..0x46]);
                        }
                    }
                }
            }
            0x02 | 0x03 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        node.set_online(false);
                        node.set_flags(node.flags() & !0x01);
                    }
                }
            }
            0x06 | 0x07 | 0x0b => {
                if payload.len() > 0x20 {
                    let target_name =
                        decode_nul_tcvn3(&payload[0x20..], C2sMasterPrentice::NAME_LEN);
                    if !target_name.is_empty() {
                        if let Some(root) = self.root.as_mut() {
                            remove_mp_child(root, &target_name);
                        }
                        if local_name.is_some_and(|ln| ln == target_name) {
                            self.root = None;
                        }
                    }
                }
            }
            0x08 => {
                self.words = decode_nul_tcvn3(payload, C2sMasterPrentice::WORDS_LEN);
            }
            0x09 => {}
            0x0a => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        node.set_flags(node.flags() & !MasterPrenticeNode::FLAG_ENABLED);
                    }
                    if local_name.is_some_and(|ln| ln == name) {
                        root.set_flags(root.flags() & !MasterPrenticeNode::FLAG_ENABLED);
                    }
                }
            }
            0x15 | 0x16 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if payload.len() >= 0x22 {
                    let delta = u16::from_le_bytes([payload[0x20], payload[0x21]]) as i16;
                    if let Some(root) = self.root.as_mut() {
                        if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                            let cur_mp = mp_node_i16(node, 0x0c);
                            node.raw_head[0x0c..0x0e]
                                .copy_from_slice(&(cur_mp.saturating_sub(delta)).to_le_bytes());
                            if update_kind == 0x15 {
                                let cur_prog = mp_node_i16(node, 0x0e);
                                node.raw_head[0x0e..0x10].copy_from_slice(
                                    &(cur_prog.saturating_add(delta)).to_le_bytes(),
                                );
                            } else if payload.len() >= 0x24
                                && u16::from_le_bytes([payload[0x22], payload[0x23]]) == 0
                            {
                                let cur_moral = mp_node_i32(node, 0x16);
                                node.raw_head[0x16..0x1a].copy_from_slice(
                                    &(cur_moral.saturating_add(i32::from(delta))).to_le_bytes(),
                                );
                            }
                        }
                    }
                }
            }
            0x19 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                self.pending.retain(|e| e.name != name);
            }
            0x04 | 0x05 | 0x0c..=0x14 | 0x17 | 0x18 => {
                // TODO(FEAT-17-14-02): payload layouts unverified in 0x0053ee30
            }
            _ => {
                self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                self.last_unknown_sub = Some(update_kind);
            }
        }
    }

    fn to_view(&self, root: &MasterPrenticeNode, local_name: Option<&str>) -> MasterPrenticeView {
        let mut members = Vec::new();
        collect_mp_members(root, &self.root_name, true, &mut members);
        let focus = local_name
            .and_then(|name| find_mp_node(root, &self.root_name, name))
            .unwrap_or(root);
        MasterPrenticeView {
            words: self.words.clone(),
            root_name: self.root_name.clone(),
            master_points: i32::from(mp_node_i16(focus, 0x0c)),
            moral_points: mp_node_i32(focus, 0x16),
            task_id: mp_node_i16(focus, 0x08),
            task_progress: mp_node_i16(focus, 0x0e),
            members,
            pending: self.pending.clone(),
        }
    }
}

fn decode_nul_tcvn3(bytes: &[u8], max_len: usize) -> String {
    let end = bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(bytes.len())
        .min(max_len);
    jx2_data::tcvn3_to_utf8(&bytes[..end])
}

fn copy_nul_tcvn3_into(dst: &mut [u8], src: &[u8]) {
    dst.fill(0);
    if dst.is_empty() {
        return;
    }
    let max_copy = dst.len() - 1;
    let copy_len = src
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(src.len())
        .min(max_copy);
    dst[..copy_len].copy_from_slice(&src[..copy_len]);
}

fn mp_node_i16(node: &MasterPrenticeNode, offset: usize) -> i16 {
    i16::from_le_bytes([node.raw_head[offset], node.raw_head[offset + 1]])
}

fn mp_node_u16(node: &MasterPrenticeNode, offset: usize) -> u16 {
    u16::from_le_bytes([node.raw_head[offset], node.raw_head[offset + 1]])
}

fn mp_node_i32(node: &MasterPrenticeNode, offset: usize) -> i32 {
    i32::from_le_bytes([
        node.raw_head[offset],
        node.raw_head[offset + 1],
        node.raw_head[offset + 2],
        node.raw_head[offset + 3],
    ])
}

fn mp_node_display_name(node: &MasterPrenticeNode, fallback: &str) -> String {
    let role = node.role_name();
    if role.is_empty() {
        fallback.to_string()
    } else {
        role
    }
}

fn find_mp_node<'a>(
    node: &'a MasterPrenticeNode,
    edge_name: &str,
    target: &str,
) -> Option<&'a MasterPrenticeNode> {
    if edge_name == target || node.role_name() == target {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_mp_node(&child.node, &child.name, target) {
            return Some(found);
        }
    }
    None
}

fn find_mp_node_mut<'a>(
    node: &'a mut MasterPrenticeNode,
    edge_name: &str,
    target: &str,
) -> Option<&'a mut MasterPrenticeNode> {
    if edge_name == target || node.role_name() == target {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_mp_node_mut(&mut child.node, &child.name, target) {
            return Some(found);
        }
    }
    None
}

fn remove_mp_child(node: &mut MasterPrenticeNode, target: &str) -> bool {
    let before = node.children.len();
    node.children
        .retain(|child| child.name != target && child.node.role_name() != target);
    if node.children.len() != before {
        return true;
    }
    for child in &mut node.children {
        if remove_mp_child(&mut child.node, target) {
            return true;
        }
    }
    false
}

fn collect_mp_members(
    node: &MasterPrenticeNode,
    edge_name: &str,
    is_master: bool,
    out: &mut Vec<MasterPrenticeMemberView>,
) {
    out.push(MasterPrenticeMemberView {
        name: mp_node_display_name(node, edge_name),
        is_master,
        level: mp_node_u16(node, 0x28),
        online: node.online(),
    });
    for child in &node.children {
        collect_mp_members(&child.node, &child.name, false, out);
    }
}

#[derive(Debug, Clone, Default)]
struct PetTemplateTable {
    names: BTreeMap<u16, String>,
}

impl PetTemplateTable {
    fn from_vfs_optional(vfs: &jx2_vfs::Vfs) -> Self {
        match jx2_data::load_tab_bytes_from_vfs(vfs, r"\settings\player\pet\pets.txt") {
            Ok(data) => Self::from_tsv_bytes(&data),
            Err(_) => Self::default(),
        }
    }

    fn from_tsv_bytes(raw: &[u8]) -> Self {
        let utf8 = jx2_data::decode_text(raw);
        let mut names = BTreeMap::new();
        let mut lines = utf8.lines();
        let mut id_col = 0usize;
        let mut primary_name_col: Option<usize> = None;
        let mut fallback_name_col: Option<usize> = None;

        if let Some(header) = lines.next() {
            let cols: Vec<&str> = header.split('\t').collect();
            if let Some(idx) = cols.iter().position(|c| {
                let c = c.trim();
                c.eq_ignore_ascii_case("id") || c.eq_ignore_ascii_case("petid")
            }) {
                id_col = idx;
            }
            primary_name_col = cols.iter().position(|c| {
                let c = c.trim();
                c.eq_ignore_ascii_case("defaultpetname")
                    || c.eq_ignore_ascii_case("name")
                    || c.eq_ignore_ascii_case("petname")
            });
            fallback_name_col = cols
                .iter()
                .position(|c| c.trim().eq_ignore_ascii_case("npctemplatename"));
            Self::insert_row(
                &cols,
                id_col,
                primary_name_col,
                fallback_name_col,
                &mut names,
            );
        }

        for line in lines {
            let cols: Vec<&str> = line.split('\t').collect();
            Self::insert_row(
                &cols,
                id_col,
                primary_name_col,
                fallback_name_col,
                &mut names,
            );
        }

        Self { names }
    }

    fn insert_row(
        cols: &[&str],
        id_col: usize,
        primary_name_col: Option<usize>,
        fallback_name_col: Option<usize>,
        names: &mut BTreeMap<u16, String>,
    ) {
        let Some(id_str) = cols.get(id_col) else {
            return;
        };
        let Ok(id) = id_str.trim().parse::<u16>() else {
            return;
        };
        let pick_col = |idx: usize| -> Option<String> {
            let clean = cols.get(idx)?.trim().replace('\0', "");
            (!clean.is_empty()).then_some(clean)
        };
        let name = primary_name_col
            .and_then(pick_col)
            .or_else(|| fallback_name_col.and_then(pick_col))
            .or_else(|| {
                (primary_name_col.is_none() && fallback_name_col.is_none())
                    .then(|| pick_col(1))
                    .flatten()
            });
        if let Some(clean) = name {
            names.insert(id, clean);
        }
    }

    fn get(&self, template_id: u16) -> Option<&str> {
        self.names.get(&template_id).map(String::as_str)
    }
}

/// Single assist skill entry on a pet slot (`2882+4*s..=2885+4*s`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetAssistSkillView {
    pub skill_id: u16,
    pub level: u8,
}

/// Single occupied pet slot (`0..5`) in [`PetRosterView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetEntryView {
    pub slot: usize,
    pub template_id: u16,
    pub template_name: Option<String>,
    pub name: String,
    pub locked: bool,
    pub active: bool,
    pub stat0: u16,
    pub stat1: u16,
    pub assist_skills: Vec<PetAssistSkillView>,
}

impl PetEntryView {
    /// Display name: custom pet name, else `pets.txt` template name, else `#{template_id}`.
    #[must_use]
    pub fn display_name(&self) -> String {
        if !self.name.is_empty() {
            self.name.clone()
        } else if let Some(tpl) = &self.template_name {
            tpl.clone()
        } else {
            format!("#{}", self.template_id)
        }
    }
}

/// Read-only F3 Tab 2 (`KUiPlayerPetPad`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetRosterView {
    pub lingli: i32,
    pub secondary_stat: i32,
    pub innate_skill_level: u16,
    pub pets: Vec<PetEntryView>,
}

impl PetRosterView {
    /// Returns the currently summoned/active pet entry if any.
    #[must_use]
    pub fn active_pet(&self) -> Option<&PetEntryView> {
        self.pets.iter().find(|p| p.active)
    }
}

fn decode_pet_name(raw: &[u8; 16]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let sanitized: Vec<u8> = raw[..end]
        .iter()
        .map(|&b| match b {
            b'<' | b'>' | b'=' => b' ',
            _ => b,
        })
        .collect();
    jx2_data::tcvn3_to_utf8(&sanitized).trim().to_string()
}

#[cfg(test)]
mod life_skill_and_book_tests {
    use super::*;
    use jx2_item::{default_profile_rooms, EQUIP_SLOT_COUNT};
    use jx2_protocol::{
        EncodePacket, PacketWriter, S2cBookPracticeSync, S2cLifeSkillLearnSync,
        S2cLifeSkillNotifySync, S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove,
        S2cLifeSkillUpdateSync,
    };
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;
    use std::path::Path;
    use std::sync::Arc;

    fn feed_pkt(session: &mut GameSession, pkt: &impl EncodePacket) {
        let mut w = PacketWriter::new();
        pkt.encode(&mut w).expect("encode");
        assert!(session.feed_network_frame(&w.into_bytes_mut()));
    }

    fn setup_session() -> GameSession {
        let client_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
        let mut session = GameSession::new(sim);
        let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure_items");
        session
    }

    #[test]
    fn life_skill_sync_learn_exp_remove_and_recipes() {
        let mut session = setup_session();

        feed_pkt(&mut session, &S2cLifeSkillLearnSync::new(0, 3));
        assert_eq!(
            session.life_skills(),
            &[LifeSkillEntry {
                skill_type: 0,
                skill_id: 3,
                level: 1,
                max_level: 0,
                exp: 0,
                flag: 0,
            }]
        );

        feed_pkt(&mut session, &S2cLifeSkillUpdateSync::new(3, 0, 45));
        assert_eq!(session.life_skills()[0].exp, 45);

        feed_pkt(&mut session, &S2cLifeSkillSync::new(0, 3, 4, 80, 120, 1));
        assert_eq!(
            session.life_skills(),
            &[LifeSkillEntry {
                skill_type: 0,
                skill_id: 3,
                level: 4,
                max_level: 80,
                exp: 120,
                flag: 1,
            }]
        );

        feed_pkt(&mut session, &S2cLifeSkillLearnSync::new(0, 3));
        assert_eq!(
            session.life_skills(),
            &[LifeSkillEntry {
                skill_type: 0,
                skill_id: 3,
                level: 5,
                max_level: 80,
                exp: 0,
                flag: 1,
            }]
        );

        feed_pkt(&mut session, &S2cLifeSkillNotifySync::new(2, 99));
        assert_eq!(session.life_skill_store().last_notify(), Some((2, 99)));

        feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(101));
        feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(101));
        feed_pkt(&mut session, &S2cLifeSkillRecipeAdd::new(202));
        assert_eq!(session.life_skill_recipes(), &[101, 202]);

        feed_pkt(&mut session, &S2cLifeSkillRecipeRemove::new(101));
        assert_eq!(session.life_skill_recipes(), &[202]);

        // max_level == 0 removes the life skill entry
        feed_pkt(&mut session, &S2cLifeSkillSync::new(0, 3, 0, 0, 0, 0));
        assert!(session.life_skills().is_empty());

        session.send_catch_life_skill(C2sCatchLifeSkill::catch(7));
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(7))]
        );
    }

    #[test]
    fn book_practice_increment_and_add_point_request() {
        let mut session = setup_session();

        let book = S2cItemSync::new(
            7701,
            0,
            0x6b,
            1,
            50,
            4,
            ItemGridCoord::new(ROOM_EQUIP, 0, 11),
        );
        feed_pkt(&mut session, &book);
        feed_pkt(&mut session, &S2cBookPracticeSync::new(7701));

        let eq = session.equipment_view().expect("eq view");
        let placed = eq.equipped(EquipmentSlot::new(11)).expect("book equipped");
        let details = placed.item.details.as_ref().expect("book details");
        assert_eq!(
            u32::from_le_bytes([
                details.fields[0],
                details.fields[1],
                details.fields[2],
                details.fields[3]
            ]),
            51
        );
        assert_eq!(details.fields[4] & 0x7f, 4);

        let pkt = session
            .request_book_add_point(0x0b, 0, 1)
            .expect("book add point");
        assert_eq!(pkt, C2sNotify::book_add_point(0x0b, 0, 1));
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt))]
        );
        assert!(session.request_book_add_point(0x09, 0, 1).is_err());
    }

    #[test]
    fn local_player_base_info_reads_world_and_pk_with_chua_fallback() {
        use jx2_protocol::{AntiAddictionState, S2cPlayerNormalSync};

        let mut session = setup_session();
        assert_eq!(session.local_player_base_info(), None);

        let mut sync = S2cPlayerNormalSync {
            player_id: 2001,
            sex: 1,
            figure: 1,
            level: 96,
            camp: 11, // Cái Bang Quyền -> route_to_faction(11) == 4 ("Cái Bang")
            raw_0b: 0,
            aux_0c: 5, // PK value 5
            exp_low: 0,
            exp_high: 0,
            stat_15: 20,
            stat_17: 20,
            stat_19: 20,
            stat_1b: 20,
            stat_1d: 20,
            field_1f: 0,
            life: 1000,
            field_27: 1000,
            mana: 500,
            field_2f: 500,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "cbtest".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        };
        feed_pkt(&mut session, &sync);
        assert_eq!(
            session.local_player_base_info(),
            Some(LocalPlayerBaseInfo {
                name: "cbtest".to_string(),
                school_points: 0,
                cultural: "Không".to_string(),
                reborn: 0,
                level: 96,
                realm_stars: 0,
                military_rank: "Chưa".to_string(),
                merit: 0,
                true_qi: 0,
                school_prestige: 0,
                charm: 0,
                faction: "Cái Bang".to_string(),
                tong_name: "Chưa".to_string(),
                tong_title: "Chưa".to_string(),
                pk_value: 5,
                reputation: 0,
                nickname: String::new(),
                titles: vec![(0x00ff_ffff, "<Hiển thị biệt hiệu>".to_string())],
                active_title_id: 0,
            })
        );

        sync.camp = 14; // Võ Đang Kiếm -> faction "Võ Đang"
        sync.aux_0c = 2;
        sync.tong_name = "Thiên Hạ".to_string();
        sync.tong_title = "Bang Chủ".to_string();
        feed_pkt(&mut session, &sync);
        assert_eq!(
            session.local_player_base_info(),
            Some(LocalPlayerBaseInfo {
                name: "cbtest".to_string(),
                school_points: 0,
                cultural: "Không".to_string(),
                reborn: 0,
                level: 96,
                realm_stars: 0,
                military_rank: "Chưa".to_string(),
                merit: 0,
                true_qi: 0,
                school_prestige: 0,
                charm: 0,
                faction: "Võ Đang".to_string(),
                tong_name: "Thiên Hạ".to_string(),
                tong_title: "Bang Chủ".to_string(),
                pk_value: 2,
                reputation: 0,
                nickname: String::new(),
                titles: vec![(0x00ff_ffff, "<Hiển thị biệt hiệu>".to_string())],
                active_title_id: 0,
            })
        );
    }

    #[test]
    fn master_prentice_sync_gating_and_incremental_updates() {
        use jx2_protocol::MasterPrenticeChild;

        let mut session = setup_session();
        assert!(!session.is_master_prentice_enabled());
        assert!(session.master_prentice_view().is_none());

        // Requesting while unsynced emits C2S 0x57 sub=0x0e once.
        session.request_master_prentice_sync();
        session.request_master_prentice_sync();
        let out = session.drain_outbound_packets();
        assert_eq!(
            out,
            vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())]
        );

        let mut root = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, true);
        root.set_role_name("SuPhu");
        root.raw_head[0x28..0x2a].copy_from_slice(&95u16.to_le_bytes());
        root.raw_head[0x0c..0x0e].copy_from_slice(&120i16.to_le_bytes());
        root.raw_head[0x16..0x1a].copy_from_slice(&350i32.to_le_bytes());
        root.raw_head[0x08..0x0a].copy_from_slice(&42i16.to_le_bytes());
        root.raw_head[0x0e..0x10].copy_from_slice(&3i16.to_le_bytes());

        let mut child_node = MasterPrenticeNode::new(MasterPrenticeNode::FLAG_ENABLED, false);
        child_node.set_role_name("DoDe");
        child_node.raw_head[0x28..0x2a].copy_from_slice(&68u16.to_le_bytes());
        root.children.push(MasterPrenticeChild {
            name: "DoDe".to_string(),
            node: child_node,
        });

        let full_tree = S2cMasterPrenticeSync::FullTree {
            words: "Ton su trong dao".to_string(),
            root_name: "SuPhu".to_string(),
            root: Box::new(root),
        };
        feed_pkt(&mut session, &full_tree);

        assert!(session.is_master_prentice_enabled());
        let view = session.master_prentice_view().expect("view enabled");
        assert_eq!(view.words, "Ton su trong dao");
        assert_eq!(view.root_name, "SuPhu");
        assert_eq!(view.master_points, 120);
        assert_eq!(view.moral_points, 350);
        assert_eq!(view.task_id, 42);
        assert_eq!(view.task_progress, 3);
        assert_eq!(view.members.len(), 2);
        assert_eq!(view.members[0].name, "SuPhu");
        assert!(view.members[0].is_master);
        assert_eq!(view.members[1].name, "DoDe");
        assert!(!view.members[1].is_master);

        // Incremental sub 0x17 0x08 updates words; 0x09 is a no-op.
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x08,
                payload: b"Kho luyen thanh tai\0".to_vec(),
            },
        );
        assert_eq!(
            session.master_prentice_view().unwrap().words,
            "Kho luyen thanh tai"
        );
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x09,
                payload: b"DoDe\0".to_vec(),
            },
        );
        assert!(!session.master_prentice_view().unwrap().members[1].online);

        // Incremental sub 0x17 0x00 marks member online and updates stats + role_name;
        // sub 0x17 0x01 updates stats + role_name without touching online;
        // sub 0x17 0x03 marks offline.
        let mut stats_00 = vec![0u8; 0x48];
        stats_00[..4].copy_from_slice(b"DoDe");
        stats_00[0x20..0x29].copy_from_slice(b"DoDeMoi00");
        stats_00[0x40..0x42].copy_from_slice(&72u16.to_le_bytes());
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x00,
                payload: stats_00,
            },
        );
        let view = session.master_prentice_view().unwrap();
        assert!(view.members[1].online);
        assert_eq!(view.members[1].level, 72);
        assert_eq!(view.members[1].name, "DoDeMoi00");

        let mut stats_03 = vec![0u8; 0x20];
        stats_03[..4].copy_from_slice(b"DoDe");
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x03,
                payload: stats_03,
            },
        );
        assert!(!session.master_prentice_view().unwrap().members[1].online);

        let mut stats_01 = vec![0u8; 0x48];
        stats_01[..4].copy_from_slice(b"DoDe");
        stats_01[0x20..0x29].copy_from_slice(b"DoDeMoi01");
        stats_01[0x40..0x42].copy_from_slice(&75u16.to_le_bytes());
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x01,
                payload: stats_01,
            },
        );
        let view = session.master_prentice_view().unwrap();
        assert!(!view.members[1].online);
        assert_eq!(view.members[1].level, 75);
        assert_eq!(view.members[1].name, "DoDeMoi01");

        // Incremental sub 0x17 0x0b removes prentice child when target != local_player.
        let mut grad_child = vec![0u8; 0x40];
        grad_child[..5].copy_from_slice(b"SuPhu");
        grad_child[0x20..0x24].copy_from_slice(b"DoDe");
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x0b,
                payload: grad_child,
            },
        );
        assert_eq!(session.master_prentice_view().unwrap().members.len(), 1);

        // clear_master_prentice resets state and allows re-requesting C2S 0x57 sub=0x0e.
        let epoch_before_clear = session.master_prentice_epoch();
        session.clear_master_prentice();
        assert!(!session.has_master_prentice_sync());
        assert!(!session.is_master_prentice_enabled());
        assert!(session.master_prentice_view().is_none());
        assert!(session.master_prentice_epoch() > epoch_before_clear);
        session.request_master_prentice_sync();
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree())]
        );

        // Re-sync tree and test sub 0x17 0x0a clears FLAG_ENABLED.
        feed_pkt(&mut session, &full_tree);
        assert!(session.is_master_prentice_enabled());
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x0a,
                payload: b"SuPhu\0".to_vec(),
            },
        );
        assert!(!session.is_master_prentice_enabled());
        assert!(session.master_prentice_view().is_none());

        // Incremental sub 0x17 0x0b clears the entire tree if target == local player.
        feed_pkt(&mut session, &full_tree);
        assert!(session.is_master_prentice_enabled());
        let local_sync = jx2_protocol::S2cPlayerNormalSync {
            player_id: 5001,
            sex: 1,
            figure: 1,
            level: 68,
            camp: 11,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 20,
            stat_17: 20,
            stat_19: 20,
            stat_1b: 20,
            stat_1d: 20,
            field_1f: 0,
            life: 1000,
            field_27: 1000,
            mana: 500,
            field_2f: 500,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "DoDe".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: jx2_protocol::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        };
        feed_pkt(&mut session, &local_sync);
        let mut grad_self = vec![0u8; 0x40];
        grad_self[..5].copy_from_slice(b"SuPhu");
        grad_self[0x20..0x24].copy_from_slice(b"DoDe");
        feed_pkt(
            &mut session,
            &S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind: 0x0b,
                payload: grad_self,
            },
        );
        assert!(!session.is_master_prentice_enabled());
        assert!(session.master_prentice_view().is_none());
    }

    #[test]
    fn equipped_book_missing_raw_details_grants_nothing() {
        let mut session = setup_session();
        let local_sync = jx2_protocol::S2cPlayerNormalSync {
            player_id: 5002,
            sex: 1,
            figure: 1,
            level: 90,
            camp: 11,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 20,
            stat_17: 20,
            stat_19: 20,
            stat_1b: 20,
            stat_1d: 20,
            field_1f: 0,
            life: 1000,
            field_27: 1000,
            mana: 500,
            field_2f: 500,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "BookTester".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: jx2_protocol::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        };
        feed_pkt(&mut session, &local_sync);

        let book_no_details = ItemInstance::new(
            9901,
            ItemKey {
                genre: 0,
                detail: 0x6b,
                particular: 30051,
            },
            None,
            None,
            None,
        )
        .expect("book instance without details");
        session
            .items
            .as_mut()
            .expect("items")
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                item: book_no_details,
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_EQUIP,
                    x: 0,
                    y: 0x0b,
                }),
            }])
            .expect("equip book without RawItemDetails");

        assert_eq!(session.effective_skill_level(30235), None);
        assert_eq!(session.effective_skill_level(30236), None);
    }

    #[test]
    fn step_simulated_then_collect_render_frame_uses_post_tick_camera_focus() {
        let mut session = setup_session();
        let local_sync = jx2_protocol::S2cPlayerNormalSync {
            player_id: 5003,
            sex: 1,
            figure: 1,
            level: 40,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: 512,
            map_y: 512,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "CamSyncHero".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: jx2_protocol::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        };
        feed_pkt(&mut session, &local_sync);
        session
            .reconciler
            .apply_event(jx2_nav::ReconcileEvent::smooth_drift(
                5003,
                (512, 512),
                (552, 488),
            ));

        let now = Instant::now();
        let frame_dt_ms = session.step_simulated(Duration::from_millis(16), now);
        assert!((frame_dt_ms - 16.0).abs() < 1e-3);

        let visual_mps = session
            .visual_entity_mps(5003)
            .expect("visual_entity_mps after step_simulated");
        let post_cam = IsometricCamera::with_focus(
            visual_mps.0.round() as i32,
            visual_mps.1.round() as i32,
            800,
            600,
        );
        let stale_cam = IsometricCamera::with_focus(512, 512, 800, 600);
        assert_ne!(
            (post_cam.focus_x, post_cam.focus_y),
            (stale_cam.focus_x, stale_cam.focus_y)
        );

        let frame = session.collect_render_frame(&post_cam, frame_dt_ms);
        let local_key = session.sim.world.local_player.expect("local player");
        let expected = jx2_world::build_overhead_with_offset(
            &session.sim.world,
            local_key,
            &post_cam,
            &session.sim.palette,
            &session.sim.overhead_options,
            session.reconciler.offset(5003),
        )
        .expect("expected post-tick overhead");
        let actual = frame
            .overlays
            .iter()
            .find(|ov| ov.entity_id == 5003)
            .expect("collected overlay");
        assert_eq!(actual, &expected);
    }

    #[test]
    fn panel_state_predicates_match_open_and_closed_views() {
        let mut session = setup_session();
        assert!(!session.is_in_guild());
        assert!(!session.is_merchant_shop_open());
        assert!(!session.is_equip_shop_open());

        let local_sync = jx2_protocol::S2cPlayerNormalSync {
            player_id: 5004,
            sex: 1,
            figure: 1,
            level: 40,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: 512,
            map_y: 512,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: "HoaSon".to_string(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "GuildTester".to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: jx2_protocol::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        };
        feed_pkt(&mut session, &local_sync);
        assert!(session.is_in_guild());
        assert!(matches!(
            session.guild_view(),
            jx2_social::GuildPanelView::MemberSummary { .. }
        ));

        session.shop.on_open_sale(12, 100);
        assert!(session.is_merchant_shop_open());
        assert!(session.merchant_shop_view().is_open);
        session.close_shop_local();
        assert!(!session.is_merchant_shop_open());
        assert!(!session.merchant_shop_view().is_open);

        session.equip_shop.open(7, "EquipShop".to_string());
        assert!(session.is_equip_shop_open());
        assert!(session.equip_shop_view().is_open);
        session.close_equip_shop_local();
        assert!(!session.is_equip_shop_open());
        assert!(!session.equip_shop_view().is_open);
    }
}
