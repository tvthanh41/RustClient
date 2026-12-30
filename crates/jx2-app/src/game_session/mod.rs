//! Composition root connecting [`GameLoop`] to [`WorldSimulation`].
//!
//! Public API for `FEAT-12`/`FEAT-13` and the future `jx2-app` `main` loop
//! (`docs/ENGINEERING_QUALITY_GATE.md` §6): owns the sole timing accumulator (`GameLoop`),
//! executes fixed 18 TPS simulation steps, and produces one CPU [`RenderFrame`] per frame.
//! GPU upload and sub-tick interpolation remain outside `FEAT-11`.

mod automation_driver;
mod character_and_pets;
mod combat_cast;
mod combat_skills;
mod economy;
mod item_ops;
mod items;
mod master_prentice;
mod navigation;
mod parity;
mod quest_and_dialog;
mod social;

use self::character_and_pets::PetTemplateTable;
pub use self::character_and_pets::{
    LocalCharacterDamage, LocalPlayerBaseInfo, LocalPlayerIdentity, LocalStatAllocationState,
    PetAssistSkillView, PetEntryView, PetRosterView,
};
pub use self::combat_skills::{CombatInputOutcome, PendingSkillUiCommand};
pub use self::economy::OfflineTradeView;
pub use self::items::{
    EquippedBookView, ItemProtectionError, ItemProtectionOp, ItemProtectionOutcome,
    ItemProtectionRequest, ItemSessionSetupError, LifeSkillEntry, LifeSkillStore,
};
pub use self::master_prentice::{
    MarriageInfoView, MasterPrenticeAction, MasterPrenticeMemberView, MasterPrenticeState,
    MasterPrenticeView,
};
pub use self::parity::{
    GameSessionParityExt, IncomingInteractiveRequest, InteractiveSessionState, ParityS2cEvent,
};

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

    /// Advances the monotonic session clock (`dt_ms` ms) for trade cooldowns, the news marquee, and opt-in automation.
    pub fn advance_clock_ms(&mut self, dt_ms: u64) {
        self.session_clock_ms = self.session_clock_ms.saturating_add(dt_ms);
        let _ = self.party.expire_stale_prompts(self.session_clock_ms);
        self.news_marquee.tick(self.session_clock_ms);
        self.step_automation();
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

    fn is_local_player_dead(&self) -> bool {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .is_some_and(|entity| matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse))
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

#[cfg(test)]
mod tests;
