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
mod network_dispatch;
mod network_reconcile;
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
pub use self::network_dispatch::{ShowChatAudioEvent, SystemMessageEvent, TcpFrameSummary};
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

#[cfg(test)]
mod tests;
