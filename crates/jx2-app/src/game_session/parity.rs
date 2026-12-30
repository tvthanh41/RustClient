use super::*;

#[derive(Default)]
pub(super) struct ParityEventQueues {
    pub(super) system_message_events: VecDeque<SystemMessageEvent>,
    pub(super) pending_open_ui: VecDeque<S2cOpenUiSync>,
    pub(super) parity_s2c_events: VecDeque<ParityS2cEvent>,
    pub(super) pending_audio_effects: VecDeque<ShowChatAudioEvent>,
    pub(super) pending_do_script_actions: VecDeque<DoScriptAction>,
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
        self.parity_events.system_message_events.drain(..).collect()
    }

    fn drain_open_ui_events(&mut self) -> Vec<S2cOpenUiSync> {
        self.parity_events.pending_open_ui.drain(..).collect()
    }

    fn drain_parity_s2c_events(&mut self) -> Vec<ParityS2cEvent> {
        self.parity_events.parity_s2c_events.drain(..).collect()
    }

    fn reset_parity_state(&mut self) {
        self.server_tick = None;
        self.server_frame = None;
        self.parity_events.system_message_events.clear();
        self.parity_events.pending_open_ui.clear();
        self.parity_events.parity_s2c_events.clear();
        self.parity_events.pending_audio_effects.clear();
        self.parity_events.pending_do_script_actions.clear();
    }
}
