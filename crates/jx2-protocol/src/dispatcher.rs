use bytes::Bytes;

use crate::c2s_remaining::{
    C2sAgentRequire, C2sDynChannelMsg, C2sFightTeamNotify, C2sFriendRelation, C2sGetNewbieGift,
    C2sQueryPlayerPos, C2sRollAItem, C2sSyncCompList, C2sSyncRequire, C2sWantedBossHandler,
};
use crate::chat::{
    C2sExtendChat, C2sNewTongHandler, C2sTongChatSend, S2cChatChannel, S2cDynChannelSync,
    S2cNewTongHandler, S2cTongBaseRefresh,
};
use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::combat::{
    C2sPkCommand, C2sSetQuickBar, S2cCombatFeedback, S2cCombatStatus, S2cMissileRemove,
    S2cMissileStateSync, S2cMissileSync, S2cPlayerPkSync, S2cSkillModifierRecord,
};
use crate::dialog::{
    C2sCommonInputNumber, C2sCommonInputString, C2sCountDownChoice, S2cBattleReportSync,
    S2cCommonInputPrompt, S2cCountDownDialog, S2cDoScript, S2cUiNoticeSync,
};
use crate::error::ProtocolError;
use crate::ib_shop::{S2cIbShopPageSync, S2cIbShopSortListSync, S2cOpenIbShopSync};
use crate::item::{
    C2sBaGuaSuit, C2sBoxOperation, C2sCatchLifeSkill, C2sCleanEnhance2Room, C2sCollectionOper,
    C2sComposeSilingMountBegin, C2sComposeSilingMountCancel, C2sDisassembleLeftPearl,
    C2sExchangeMoney, C2sIdentifyItem, C2sIdentifyLeftPearl, C2sItemBeset, C2sItemCompose,
    C2sItemEnhance2, C2sItemLockOp, C2sLingShiCompose, C2sPlayerBuyCmd, C2sPlayerMoveItem,
    C2sQuenchLeftPearl, C2sRepairItem, C2sSellItem, C2sSeparateItem, C2sStallBuy,
    C2sStallMarkPrice, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall,
    C2sStoneEpurate, C2sStuffEpurate, C2sSwordCollectorClean, C2sSwordCollectorUpgrade,
    C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem,
    C2sTradeReplyStart, C2sTradeStateChange, C2sUseItem, S2cBagSilverSync, S2cBookPracticeSync,
    S2cBoxOperationSync, S2cExchangeMoney, S2cIdentifyItemSync, S2cItemCountSync,
    S2cItemDurabilitySync, S2cItemMoveRejected, S2cItemMoved, S2cItemRemove, S2cItemSessionReset,
    S2cItemSync, S2cLifeSkillLearnSync, S2cLifeSkillNotifySync, S2cLifeSkillRecipeAdd,
    S2cLifeSkillRecipeRemove, S2cLifeSkillSync, S2cLifeSkillUpdateSync, S2cOpenSaleSync,
    S2cOpenStoreBoxSync, S2cOpenUiSync, S2cQuickBarSync, S2cStallAdvSync, S2cStallRestoreSync,
    S2cStorageSilverSync, S2cSystemMessageId, S2cTradeApplySync, S2cTradeMoneySync,
    S2cTradeStartSync, S2cTradeStateSync,
};
use crate::npc::{
    C2sNpcCommandSync, C2sNpcImmedCommandSync, C2sNpcRequest, S2cCustomCampPairSync,
    S2cNpcBattleStateSync, S2cNpcCommandSync, S2cNpcCustomCampSync, S2cNpcDeathSync, S2cNpcMedSync,
    S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPlayerSync, S2cNpcPosMinSync, S2cNpcRemoveSync,
    S2cNpcSecondarySync, S2cNpcSyncWithoutPos, S2cNpcTagValueSync, S2cNpcTongSync, S2cSyncWorld,
};
use crate::obj::{
    C2sObjStateRequest, S2cObjAddSync, S2cObjRemove, S2cObjSyncData, S2cObjSyncState,
};
use crate::opcode::{
    s2c_protocol_size, validate_c2s_frame, validate_s2c_frame, C2sOpcode, S2cOpcode,
};
use crate::player::{
    C2sGestConventionOperation, C2sGestConventionRankOp, C2sPlayerAddProperty, C2sSetMoodPhrase,
    C2sViewEquip, S2cAntiAddictionSync, S2cAttributeSetSync, S2cNpcNicknameSync,
    S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerFactionSync,
    S2cPlayerNormalSync, S2cPlayerRebornSync, S2cPlayerSaveBlobSync,
};
use crate::quest::{
    C2sRandomTaskCallBack, S2cGTaskNotify, S2cGTaskStateSync, S2cSubsystemDataSync,
    S2cSyncTaskValue, S2cTaskProgressPacked, S2cTaskProgressText,
};
use crate::s2c_remaining::{
    S2cActiveOpaquePacket, S2cBinaryNoOp, S2cSpecialCaseFrame, S2cTimerStateSync, S2cUnusedNullSlot,
};
use crate::social::{
    C2sActCdkGetAward, C2sActiveCode, C2sInteractiveApply, C2sInteractiveClean,
    C2sInteractiveReply, C2sMailOperation, C2sMasterPrentice, C2sNotifyEnvelope, C2sOnNotifyString,
    C2sPlayerSelectResult, C2sTeamCmd, S2cFriendRelationSync, S2cInteractiveCleanSync,
    S2cInteractiveFlagSync, S2cInteractiveRequest, S2cInteractiveResponse, S2cMailOperation,
    S2cMasterPrenticeSync, S2cNotifyBig, S2cPlayerShowChat, S2cServerGateMessageSync,
    S2cSystemMessageFormat2, S2cSystemMessageParam, S2cSystemMessageText, S2cTeamSync,
};

/// Thống kê lưu lượng điều phối gói tin mạng
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DispatchStats {
    /// Tổng số gói tin S2C đã giải mã thành công
    pub total_s2c_packets: u64,
    /// Tổng số byte S2C đã nhận và xử lý
    pub total_s2c_bytes: u64,
    /// Tổng số gói tin C2S đã đóng gói hoặc giải mã
    pub total_c2s_packets: u64,
    /// Tổng số byte C2S đã truyền tải
    pub total_c2s_bytes: u64,
    /// Số lượng gói S2C có opcode đã đăng ký nhưng chưa có parser cụ thể (chuyển sang RawUnknown)
    pub unknown_s2c_opcodes: u64,
    /// Số lượng gói C2S có opcode chưa được ánh xạ chuyên biệt
    pub unknown_c2s_opcodes: u64,
    /// Tổng số gói tin gặp lỗi giải mã
    pub error_count: u64,
}

/// Enum đại diện cho toàn bộ các gói tin Server gửi về Client (S2C)
///
/// Các struct có kích thước lớn (> 100 bytes) được bọc trong `Box<...>`
/// để đảm bảo kích thước của `ServerPacket` trên stack luôn <= 64 bytes.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerPacket {
    SyncTime {
        client_tick: u32,
        server_tick: u32,
    },
    SyncEnd,
    /// `S2C 0x60` (5 B, `0x004eb830`): server frame counter sent with every 55 ms tick.
    SyncFrame {
        frame: u32,
    },
    SyncWorld(S2cSyncWorld),
    PlayerNormalSync(Box<S2cPlayerNormalSync>),
    PlayerAttrSync(S2cPlayerAttrSync),
    PlayerAttr2Sync(S2cPlayerAttr2Sync),
    NpcCommandSync(S2cNpcCommandSync),
    NpcNormalSync(Box<S2cNpcNormalSync>),
    NpcPlayerSync(Box<S2cNpcPlayerSync>),
    NpcPosMinSync(S2cNpcPosMinSync),
    NpcMinSync(S2cNpcMinSync),
    NpcMedSync(S2cNpcMedSync),
    NpcSecondarySync(S2cNpcSecondarySync),
    NpcSyncWithoutPos(S2cNpcSyncWithoutPos),
    NpcRemoveSync(S2cNpcRemoveSync),
    NpcDeathSync(S2cNpcDeathSync),
    CustomCampPairSync(S2cCustomCampPairSync),
    NpcCustomCampSync(S2cNpcCustomCampSync),
    ItemMoved(S2cItemMoved),
    ItemCountSync(S2cItemCountSync),
    ItemDurabilitySync(S2cItemDurabilitySync),
    SkillModifierSync(S2cSkillModifierRecord),
    ItemSync(Box<S2cItemSync>),
    ItemRemove(S2cItemRemove),
    ItemMoveRejected(S2cItemMoveRejected),
    ItemSessionReset(S2cItemSessionReset),
    QuickBarSync(S2cQuickBarSync),
    IdentifyItemSync(S2cIdentifyItemSync),
    OpenSaleSync(S2cOpenSaleSync),
    OpenStoreBoxSync(S2cOpenStoreBoxSync),
    BoxOperationSync(S2cBoxOperationSync),
    TradeApplySync(S2cTradeApplySync),
    TradeStartSync(S2cTradeStartSync),
    TradeStateSync(S2cTradeStateSync),
    TradeMoneySync(S2cTradeMoneySync),
    SystemMessageId(S2cSystemMessageId),
    BagSilverSync(S2cBagSilverSync),
    StorageSilverSync(S2cStorageSilverSync),
    OpenUiSync(S2cOpenUiSync),
    LifeSkillSync(S2cLifeSkillSync),
    LifeSkillRecipeAdd(S2cLifeSkillRecipeAdd),
    LifeSkillRecipeRemove(S2cLifeSkillRecipeRemove),
    LifeSkillLearnSync(S2cLifeSkillLearnSync),
    LifeSkillUpdateSync(S2cLifeSkillUpdateSync),
    LifeSkillNotifySync(S2cLifeSkillNotifySync),
    BookPracticeSync(S2cBookPracticeSync),
    ExchangeMoney(S2cExchangeMoney),
    StallAdvSync(S2cStallAdvSync),
    StallRestoreSync(S2cStallRestoreSync),
    PlayerShowChat(S2cPlayerShowChat),
    ChatChannel(S2cChatChannel),
    DynChannelSync(S2cDynChannelSync),
    NewTongHandler(S2cNewTongHandler),
    TeamSync(S2cTeamSync),
    FriendRelationSync(Box<S2cFriendRelationSync>),
    MasterPrenticeSync(Box<S2cMasterPrenticeSync>),
    MailOperation(Box<S2cMailOperation>),
    PlayerPkSync(S2cPlayerPkSync),
    NpcTagValueSync(S2cNpcTagValueSync),
    NpcTongSync(S2cNpcTongSync),
    MissileSync(S2cMissileSync),
    MissileRemove(S2cMissileRemove),
    MissileStateSync(S2cMissileStateSync),
    ObjAddSync(Box<S2cObjAddSync>),
    ObjSyncState(S2cObjSyncState),
    ObjSyncData(Box<S2cObjSyncData>),
    ObjRemove(S2cObjRemove),
    CombatStatus(S2cCombatStatus),
    CombatFeedback(S2cCombatFeedback),
    SyncTaskValue(S2cSyncTaskValue),
    GTaskStateSync(S2cGTaskStateSync),
    TaskProgressText(S2cTaskProgressText),
    TaskProgressPacked(S2cTaskProgressPacked),
    CommonInputPrompt(Box<S2cCommonInputPrompt>),
    DoScript(S2cDoScript),
    BattleReportSync(S2cBattleReportSync),
    CountDownDialog(S2cCountDownDialog),
    SystemMessageText(S2cSystemMessageText),
    SystemMessageParam(S2cSystemMessageParam),
    SystemMessageFormat2(S2cSystemMessageFormat2),
    NpcNicknameSync(S2cNpcNicknameSync),
    PlayerRebornSync(Box<S2cPlayerRebornSync>),
    PlayerCharmSync(S2cPlayerCharmSync),
    PlayerFactionSync(S2cPlayerFactionSync),
    NpcBattleStateSync(S2cNpcBattleStateSync),
    NotifyBig(S2cNotifyBig),
    AttributeSetSync(S2cAttributeSetSync),
    TongBaseRefresh(S2cTongBaseRefresh),
    ServerGateMessageSync(Box<S2cServerGateMessageSync>),
    AntiAddictionSync(S2cAntiAddictionSync),
    PlayerSaveBlobSync(Box<S2cPlayerSaveBlobSync>),
    SubsystemDataSync(Box<S2cSubsystemDataSync>),
    UiNoticeSync(S2cUiNoticeSync),
    GTaskNotify(S2cGTaskNotify),
    IbShopSortListSync(S2cIbShopSortListSync),
    OpenIbShopSync(S2cOpenIbShopSync),
    IbShopPageSync(S2cIbShopPageSync),
    UnusedNullSlot(S2cUnusedNullSlot),
    BinaryNoOp(S2cBinaryNoOp),
    SpecialCaseFrame(S2cSpecialCaseFrame),
    TimerStateSync(S2cTimerStateSync),
    ActiveOpaque(S2cActiveOpaquePacket),
    InteractiveRequest(S2cInteractiveRequest),
    InteractiveResponse(S2cInteractiveResponse),
    InteractiveCleanSync(S2cInteractiveCleanSync),
    InteractiveFlagSync(S2cInteractiveFlagSync),
    /// Gói tin dự phòng cho các opcode chưa có parser chuyên biệt
    RawUnknown {
        opcode: u8,
        payload: Bytes,
    },
}

impl ServerPacket {
    /// Lấy mã Opcode của gói tin S2C
    pub fn opcode(&self) -> u8 {
        match self {
            Self::SyncTime { .. } => S2cOpcode::SyncTime as u8,
            Self::SyncEnd => S2cOpcode::SyncEnd as u8,
            Self::SyncFrame { .. } => S2cOpcode::SyncFrame as u8,
            Self::SyncWorld(p) => p.opcode(),
            Self::PlayerNormalSync(p) => p.opcode(),
            Self::PlayerAttrSync(p) => p.opcode(),
            Self::PlayerAttr2Sync(p) => p.opcode(),
            Self::NpcCommandSync(p) => p.opcode(),
            Self::NpcNormalSync(p) => p.opcode(),
            Self::NpcPlayerSync(p) => p.opcode(),
            Self::NpcPosMinSync(p) => p.opcode(),
            Self::NpcMinSync(p) => p.opcode(),
            Self::NpcMedSync(p) => p.opcode(),
            Self::NpcSecondarySync(p) => p.opcode(),
            Self::NpcSyncWithoutPos(p) => p.opcode(),
            Self::NpcRemoveSync(p) => p.opcode(),
            Self::NpcDeathSync(p) => p.opcode(),
            Self::CustomCampPairSync(p) => p.opcode(),
            Self::NpcCustomCampSync(p) => p.opcode(),
            Self::ItemMoved(p) => p.opcode(),
            Self::ItemCountSync(p) => p.opcode(),
            Self::ItemDurabilitySync(p) => p.opcode(),
            Self::SkillModifierSync(p) => p.opcode(),
            Self::ItemSync(p) => p.opcode(),
            Self::ItemRemove(_) | Self::ItemMoveRejected(_) | Self::ItemSessionReset(_) => {
                S2cOpcode::PlayerAttrSyncShort as u8
            }
            Self::QuickBarSync(p) => p.opcode(),
            Self::IdentifyItemSync(p) => p.opcode(),
            Self::OpenSaleSync(p) => p.opcode(),
            Self::OpenStoreBoxSync(p) => p.opcode(),
            Self::BoxOperationSync(p) => p.opcode(),
            Self::TradeApplySync(p) => p.opcode(),
            Self::TradeStartSync(p) => p.opcode(),
            Self::TradeStateSync(p) => p.opcode(),
            Self::TradeMoneySync(p) => p.opcode(),
            Self::SystemMessageId(p) => p.opcode(),
            Self::BagSilverSync(p) => p.opcode(),
            Self::StorageSilverSync(p) => p.opcode(),
            Self::OpenUiSync(p) => p.opcode(),
            Self::LifeSkillSync(p) => p.opcode(),
            Self::LifeSkillRecipeAdd(p) => p.opcode(),
            Self::LifeSkillRecipeRemove(p) => p.opcode(),
            Self::LifeSkillLearnSync(p) => p.opcode(),
            Self::LifeSkillUpdateSync(p) => p.opcode(),
            Self::LifeSkillNotifySync(p) => p.opcode(),
            Self::BookPracticeSync(p) => p.opcode(),
            Self::ExchangeMoney(p) => p.opcode(),
            Self::StallAdvSync(p) => p.opcode(),
            Self::StallRestoreSync(p) => p.opcode(),
            Self::PlayerShowChat(p) => p.opcode(),
            Self::ChatChannel(p) => p.opcode(),
            Self::DynChannelSync(p) => p.opcode(),
            Self::NewTongHandler(p) => p.opcode(),
            Self::TeamSync(p) => p.opcode(),
            Self::FriendRelationSync(p) => p.opcode(),
            Self::MasterPrenticeSync(p) => p.opcode(),
            Self::MailOperation(p) => p.opcode(),
            Self::PlayerPkSync(p) => p.opcode(),
            Self::NpcTagValueSync(p) => p.opcode(),
            Self::NpcTongSync(p) => p.opcode(),
            Self::MissileSync(p) => p.opcode(),
            Self::MissileRemove(p) => p.opcode(),
            Self::MissileStateSync(p) => p.opcode(),
            Self::ObjAddSync(p) => p.opcode(),
            Self::ObjSyncState(p) => p.opcode(),
            Self::ObjSyncData(p) => p.opcode(),
            Self::ObjRemove(p) => p.opcode(),
            Self::CombatStatus(p) => p.opcode(),
            Self::CombatFeedback(p) => p.opcode(),
            Self::SyncTaskValue(p) => p.opcode(),
            Self::GTaskStateSync(p) => p.opcode(),
            Self::TaskProgressText(p) => p.opcode(),
            Self::TaskProgressPacked(p) => p.opcode(),
            Self::CommonInputPrompt(p) => p.opcode(),
            Self::DoScript(p) => p.opcode(),
            Self::BattleReportSync(p) => p.opcode(),
            Self::CountDownDialog(p) => p.opcode(),
            Self::SystemMessageText(p) => p.opcode(),
            Self::SystemMessageParam(p) => p.opcode(),
            Self::SystemMessageFormat2(p) => p.opcode(),
            Self::NpcNicknameSync(p) => p.opcode(),
            Self::PlayerRebornSync(p) => p.opcode(),
            Self::PlayerCharmSync(p) => p.opcode(),
            Self::PlayerFactionSync(p) => p.opcode(),
            Self::NpcBattleStateSync(p) => p.opcode(),
            Self::NotifyBig(p) => p.opcode(),
            Self::AttributeSetSync(p) => p.opcode(),
            Self::TongBaseRefresh(p) => p.opcode(),
            Self::ServerGateMessageSync(p) => p.opcode(),
            Self::AntiAddictionSync(p) => p.opcode(),
            Self::PlayerSaveBlobSync(p) => p.opcode(),
            Self::SubsystemDataSync(p) => p.opcode(),
            Self::UiNoticeSync(p) => p.opcode(),
            Self::GTaskNotify(p) => p.opcode(),
            Self::IbShopSortListSync(p) => p.opcode(),
            Self::OpenIbShopSync(p) => p.opcode(),
            Self::IbShopPageSync(p) => p.opcode(),
            Self::UnusedNullSlot(p) => p.opcode(),
            Self::BinaryNoOp(p) => p.opcode(),
            Self::SpecialCaseFrame(p) => p.opcode(),
            Self::TimerStateSync(p) => p.opcode(),
            Self::ActiveOpaque(p) => p.opcode(),
            Self::InteractiveRequest(p) => p.opcode(),
            Self::InteractiveResponse(p) => p.opcode(),
            Self::InteractiveCleanSync(p) => p.opcode(),
            Self::InteractiveFlagSync(p) => p.opcode(),
            Self::RawUnknown { opcode, .. } => *opcode,
        }
    }
}

impl EncodePacket for ServerPacket {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SyncTime {
                client_tick,
                server_tick,
            } => {
                writer.write_u8(S2cOpcode::SyncTime as u8);
                writer.write_u32_le(*client_tick);
                writer.write_u32_le(*server_tick);
                Ok(())
            }
            Self::SyncEnd => {
                writer.write_u8(S2cOpcode::SyncEnd as u8);
                Ok(())
            }
            Self::SyncFrame { frame } => {
                writer.write_u8(S2cOpcode::SyncFrame as u8);
                writer.write_u32_le(*frame);
                Ok(())
            }
            Self::SyncWorld(p) => p.encode(writer),
            Self::PlayerNormalSync(p) => p.encode(writer),
            Self::PlayerAttrSync(p) => p.encode(writer),
            Self::PlayerAttr2Sync(p) => p.encode(writer),
            Self::NpcCommandSync(p) => p.encode(writer),
            Self::NpcNormalSync(p) => p.encode(writer),
            Self::NpcPlayerSync(p) => p.encode(writer),
            Self::NpcPosMinSync(p) => p.encode(writer),
            Self::NpcMinSync(p) => p.encode(writer),
            Self::NpcMedSync(p) => p.encode(writer),
            Self::NpcSecondarySync(p) => p.encode(writer),
            Self::NpcSyncWithoutPos(p) => p.encode(writer),
            Self::NpcRemoveSync(p) => p.encode(writer),
            Self::NpcDeathSync(p) => p.encode(writer),
            Self::CustomCampPairSync(p) => p.encode(writer),
            Self::NpcCustomCampSync(p) => p.encode(writer),
            Self::ItemMoved(p) => p.encode(writer),
            Self::ItemCountSync(p) => p.encode(writer),
            Self::ItemDurabilitySync(p) => p.encode(writer),
            Self::SkillModifierSync(p) => p.encode(writer),
            Self::ItemSync(p) => p.encode(writer),
            Self::ItemRemove(p) => S2cPlayerAttrSync {
                attr_id: 0x01,
                value: p.item_id as i32,
            }
            .encode(writer),
            Self::ItemMoveRejected(p) => S2cPlayerAttrSync {
                attr_id: 0x16,
                value: p.raw_value as i32,
            }
            .encode(writer),
            Self::ItemSessionReset(p) => S2cPlayerAttrSync {
                attr_id: 0x20,
                value: p.raw_value as i32,
            }
            .encode(writer),
            Self::QuickBarSync(p) => p.encode(writer),
            Self::IdentifyItemSync(p) => p.encode(writer),
            Self::OpenSaleSync(p) => p.encode(writer),
            Self::OpenStoreBoxSync(p) => p.encode(writer),
            Self::BoxOperationSync(p) => p.encode(writer),
            Self::TradeApplySync(p) => p.encode(writer),
            Self::TradeStartSync(p) => p.encode(writer),
            Self::TradeStateSync(p) => p.encode(writer),
            Self::TradeMoneySync(p) => p.encode(writer),
            Self::SystemMessageId(p) => p.encode(writer),
            Self::BagSilverSync(p) => p.encode(writer),
            Self::StorageSilverSync(p) => p.encode(writer),
            Self::OpenUiSync(p) => p.encode(writer),
            Self::LifeSkillSync(p) => p.encode(writer),
            Self::LifeSkillRecipeAdd(p) => p.encode(writer),
            Self::LifeSkillRecipeRemove(p) => p.encode(writer),
            Self::LifeSkillLearnSync(p) => p.encode(writer),
            Self::LifeSkillUpdateSync(p) => p.encode(writer),
            Self::LifeSkillNotifySync(p) => p.encode(writer),
            Self::BookPracticeSync(p) => p.encode(writer),
            Self::ExchangeMoney(p) => p.encode(writer),
            Self::StallAdvSync(p) => p.encode(writer),
            Self::StallRestoreSync(p) => p.encode(writer),
            Self::PlayerShowChat(p) => p.encode(writer),
            Self::ChatChannel(p) => p.encode(writer),
            Self::DynChannelSync(p) => p.encode(writer),
            Self::NewTongHandler(p) => p.encode(writer),
            Self::TeamSync(p) => p.encode(writer),
            Self::FriendRelationSync(p) => p.encode(writer),
            Self::MasterPrenticeSync(p) => p.encode(writer),
            Self::MailOperation(p) => p.encode(writer),
            Self::PlayerPkSync(p) => p.encode(writer),
            Self::NpcTagValueSync(p) => p.encode(writer),
            Self::NpcTongSync(p) => p.encode(writer),
            Self::MissileSync(p) => p.encode(writer),
            Self::MissileRemove(p) => p.encode(writer),
            Self::MissileStateSync(p) => p.encode(writer),
            Self::ObjAddSync(p) => p.encode(writer),
            Self::ObjSyncState(p) => p.encode(writer),
            Self::ObjSyncData(p) => p.encode(writer),
            Self::ObjRemove(p) => p.encode(writer),
            Self::CombatStatus(p) => p.encode(writer),
            Self::CombatFeedback(p) => p.encode(writer),
            Self::SyncTaskValue(p) => p.encode(writer),
            Self::GTaskStateSync(p) => p.encode(writer),
            Self::TaskProgressText(p) => p.encode(writer),
            Self::TaskProgressPacked(p) => p.encode(writer),
            Self::CommonInputPrompt(p) => p.encode(writer),
            Self::DoScript(p) => p.encode(writer),
            Self::BattleReportSync(p) => p.encode(writer),
            Self::CountDownDialog(p) => p.encode(writer),
            Self::SystemMessageText(p) => p.encode(writer),
            Self::SystemMessageParam(p) => p.encode(writer),
            Self::SystemMessageFormat2(p) => p.encode(writer),
            Self::NpcNicknameSync(p) => p.encode(writer),
            Self::PlayerRebornSync(p) => p.encode(writer),
            Self::PlayerCharmSync(p) => p.encode(writer),
            Self::PlayerFactionSync(p) => p.encode(writer),
            Self::NpcBattleStateSync(p) => p.encode(writer),
            Self::NotifyBig(p) => p.encode(writer),
            Self::AttributeSetSync(p) => p.encode(writer),
            Self::TongBaseRefresh(p) => p.encode(writer),
            Self::ServerGateMessageSync(p) => p.encode(writer),
            Self::AntiAddictionSync(p) => p.encode(writer),
            Self::PlayerSaveBlobSync(p) => p.encode(writer),
            Self::SubsystemDataSync(p) => p.encode(writer),
            Self::UiNoticeSync(p) => p.encode(writer),
            Self::GTaskNotify(p) => p.encode(writer),
            Self::IbShopSortListSync(p) => p.encode(writer),
            Self::OpenIbShopSync(p) => p.encode(writer),
            Self::IbShopPageSync(p) => p.encode(writer),
            Self::UnusedNullSlot(p) => p.encode(writer),
            Self::BinaryNoOp(p) => p.encode(writer),
            Self::SpecialCaseFrame(p) => p.encode(writer),
            Self::TimerStateSync(p) => p.encode(writer),
            Self::ActiveOpaque(p) => p.encode(writer),
            Self::InteractiveRequest(p) => p.encode(writer),
            Self::InteractiveResponse(p) => p.encode(writer),
            Self::InteractiveCleanSync(p) => p.encode(writer),
            Self::InteractiveFlagSync(p) => p.encode(writer),
            Self::RawUnknown { opcode, payload } => {
                writer.write_u8(*opcode);
                writer.write_bytes(payload);
                Ok(())
            }
        }
    }
}

/// Enum đại diện cho toàn bộ các gói tin Client gửi lên Server (C2S)
#[derive(Debug, Clone, PartialEq)]
pub enum ClientPacket {
    SyncTime {
        client_tick: u32,
    },
    SyncEnd,
    PlayerAddProperty(C2sPlayerAddProperty),
    NpcCommandSync(C2sNpcCommandSync),
    NpcImmedCommandSync(C2sNpcImmedCommandSync),
    NpcRequest(C2sNpcRequest),
    ObjStateRequest(C2sObjStateRequest),
    Pk(C2sPkCommand),
    SetQuickBar(C2sSetQuickBar),
    PlayerMoveItem(C2sPlayerMoveItem),
    SeparateItem(C2sSeparateItem),
    PlayerBuyCmd(C2sPlayerBuyCmd),
    UseItem(C2sUseItem),
    SellItem(C2sSellItem),
    RepairItem(C2sRepairItem),
    Trade(C2sTradeCmd),
    ExchangeMoney(C2sExchangeMoney),
    BoxOperation(Box<C2sBoxOperation>),
    ItemLockOp(Box<C2sItemLockOp>),
    StallSetSellAdv(C2sStallSetSellAdv),
    StallMarkPrice(C2sStallMarkPrice),
    StallSetSellState(C2sStallSetSellState),
    StallViewStall(C2sStallViewStall),
    StallBuy(C2sStallBuy),
    Team(C2sTeamCmd),
    PlayerSelectResult(C2sPlayerSelectResult),
    Notify(C2sNotifyEnvelope),
    ExtendChat(C2sExtendChat),
    TongChatSend(C2sTongChatSend),
    NewTongHandler(C2sNewTongHandler),
    CommonInputString(C2sCommonInputString),
    CommonInputNumber(C2sCommonInputNumber),
    RandomTaskCallBack(C2sRandomTaskCallBack),
    CatchLifeSkill(C2sCatchLifeSkill),
    SetMoodPhrase(C2sSetMoodPhrase),
    MasterPrentice(C2sMasterPrentice),
    OnNotifyString(C2sOnNotifyString),
    ItemBeset(C2sItemBeset),
    IdentifyItem(C2sIdentifyItem),
    ItemCompose(C2sItemCompose),
    ItemEnhance2(C2sItemEnhance2),
    CleanEnhance2Room(C2sCleanEnhance2Room),
    StoneEpurate(C2sStoneEpurate),
    StuffEpurate(C2sStuffEpurate),
    ViewEquip(C2sViewEquip),
    InteractiveApply(C2sInteractiveApply),
    InteractiveReply(C2sInteractiveReply),
    InteractiveClean(C2sInteractiveClean),
    LingShiCompose(Box<C2sLingShiCompose>),
    CountDownChoice(C2sCountDownChoice),
    BaGuaSuit(Box<C2sBaGuaSuit>),
    SwordCollectorUpgrade(C2sSwordCollectorUpgrade),
    SwordCollectorClean(C2sSwordCollectorClean),
    GestConventionOperation(C2sGestConventionOperation),
    GestConventionRankOp(C2sGestConventionRankOp),
    ComposeSilingMountBegin(C2sComposeSilingMountBegin),
    ComposeSilingMountCancel(C2sComposeSilingMountCancel),
    CollectionOper(Box<C2sCollectionOper>),
    MailOperation(Box<C2sMailOperation>),
    IdentifyLeftPearl(C2sIdentifyLeftPearl),
    QuenchLeftPearl(C2sQuenchLeftPearl),
    DisassembleLeftPearl(C2sDisassembleLeftPearl),
    ActCdkGetAward(C2sActCdkGetAward),
    ActiveCode(C2sActiveCode),
    /// `C2S 0x49` AntiPlug answer (`z_unpacked.exe 0x0050bba0..0x0050bbf6`).
    /// See docs/evidence/startup-auth-cipher-and-network-resilience.md §2.3.
    C2sGamePlugAnti {
        param0: u16,
        answer_index: u8,
        param2: u16,
    },
    SyncCompList(C2sSyncCompList),
    DynChannelMsg(C2sDynChannelMsg),
    RollAItem(C2sRollAItem),
    QueryPlayerPos(C2sQueryPlayerPos),
    GetNewbieGift(C2sGetNewbieGift),
    SyncRequire(C2sSyncRequire),
    AgentRequire(C2sAgentRequire),
    FightTeamNotify(C2sFightTeamNotify),
    WantedBossHandler(C2sWantedBossHandler),
    FriendRelation(Box<C2sFriendRelation>),
    /// Gói tin dự phòng cho các opcode chưa có parser chuyên biệt
    RawUnknown {
        opcode: u8,
        payload: Bytes,
    },
}

impl ClientPacket {
    /// Lấy mã Opcode của gói tin C2S
    pub fn opcode(&self) -> u8 {
        match self {
            Self::SyncTime { .. } => C2sOpcode::SyncTime as u8,
            Self::SyncEnd => C2sOpcode::SyncEnd as u8,
            Self::PlayerAddProperty(p) => p.opcode(),
            Self::NpcCommandSync(p) => p.opcode(),
            Self::NpcImmedCommandSync(p) => p.opcode(),
            Self::NpcRequest(p) => p.opcode(),
            Self::ObjStateRequest(p) => p.opcode(),
            Self::Pk(p) => p.opcode(),
            Self::SetQuickBar(p) => p.opcode(),
            Self::PlayerMoveItem(p) => p.opcode(),
            Self::SeparateItem(p) => p.opcode(),
            Self::PlayerBuyCmd(p) => p.opcode(),
            Self::UseItem(p) => p.opcode(),
            Self::SellItem(p) => p.opcode(),
            Self::RepairItem(p) => p.opcode(),
            Self::Trade(p) => p.opcode(),
            Self::ExchangeMoney(p) => p.opcode(),
            Self::BoxOperation(p) => p.opcode(),
            Self::ItemLockOp(p) => p.opcode(),
            Self::StallSetSellAdv(p) => p.opcode(),
            Self::StallMarkPrice(p) => p.opcode(),
            Self::StallSetSellState(p) => p.opcode(),
            Self::StallViewStall(p) => p.opcode(),
            Self::StallBuy(p) => p.opcode(),
            Self::Team(p) => p.opcode(),
            Self::PlayerSelectResult(p) => p.opcode(),
            Self::Notify(p) => p.opcode(),
            Self::ExtendChat(p) => p.opcode(),
            Self::TongChatSend(p) => p.opcode(),
            Self::NewTongHandler(p) => p.opcode(),
            Self::CommonInputString(p) => p.opcode(),
            Self::CommonInputNumber(p) => p.opcode(),
            Self::RandomTaskCallBack(p) => p.opcode(),
            Self::CatchLifeSkill(p) => p.opcode(),
            Self::SetMoodPhrase(p) => p.opcode(),
            Self::MasterPrentice(p) => p.opcode(),
            Self::OnNotifyString(p) => p.opcode(),
            Self::ItemBeset(p) => p.opcode(),
            Self::IdentifyItem(p) => p.opcode(),
            Self::ItemCompose(p) => p.opcode(),
            Self::ItemEnhance2(p) => p.opcode(),
            Self::CleanEnhance2Room(p) => p.opcode(),
            Self::StoneEpurate(p) => p.opcode(),
            Self::StuffEpurate(p) => p.opcode(),
            Self::ViewEquip(p) => p.opcode(),
            Self::InteractiveApply(p) => p.opcode(),
            Self::InteractiveReply(p) => p.opcode(),
            Self::InteractiveClean(p) => p.opcode(),
            Self::LingShiCompose(p) => p.opcode(),
            Self::CountDownChoice(p) => p.opcode(),
            Self::BaGuaSuit(p) => p.opcode(),
            Self::SwordCollectorUpgrade(p) => p.opcode(),
            Self::SwordCollectorClean(p) => p.opcode(),
            Self::GestConventionOperation(p) => p.opcode(),
            Self::GestConventionRankOp(p) => p.opcode(),
            Self::ComposeSilingMountBegin(p) => p.opcode(),
            Self::ComposeSilingMountCancel(p) => p.opcode(),
            Self::CollectionOper(p) => p.opcode(),
            Self::MailOperation(p) => p.opcode(),
            Self::IdentifyLeftPearl(p) => p.opcode(),
            Self::QuenchLeftPearl(p) => p.opcode(),
            Self::DisassembleLeftPearl(p) => p.opcode(),
            Self::ActCdkGetAward(p) => p.opcode(),
            Self::ActiveCode(p) => p.opcode(),
            Self::SyncCompList(pkt) => pkt.opcode(),
            Self::DynChannelMsg(pkt) => pkt.opcode(),
            Self::RollAItem(pkt) => pkt.opcode(),
            Self::QueryPlayerPos(pkt) => pkt.opcode(),
            Self::GetNewbieGift(pkt) => pkt.opcode(),
            Self::SyncRequire(pkt) => pkt.opcode(),
            Self::AgentRequire(pkt) => pkt.opcode(),
            Self::FightTeamNotify(pkt) => pkt.opcode(),
            Self::WantedBossHandler(pkt) => pkt.opcode(),
            Self::FriendRelation(pkt) => pkt.opcode(),
            Self::C2sGamePlugAnti { .. } => C2sOpcode::GamePlugAnti as u8,
            Self::RawUnknown { opcode, .. } => *opcode,
        }
    }
}

impl EncodePacket for ClientPacket {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SyncTime { client_tick } => {
                writer.write_u8(C2sOpcode::SyncTime as u8);
                writer.write_u32_le(*client_tick);
                Ok(())
            }
            Self::SyncEnd => {
                writer.write_u8(C2sOpcode::SyncEnd as u8);
                Ok(())
            }
            Self::PlayerAddProperty(p) => p.encode(writer),
            Self::NpcCommandSync(p) => p.encode(writer),
            Self::NpcImmedCommandSync(p) => p.encode(writer),
            Self::NpcRequest(p) => p.encode(writer),
            Self::ObjStateRequest(p) => p.encode(writer),
            Self::Pk(p) => p.encode(writer),
            Self::SetQuickBar(p) => p.encode(writer),
            Self::PlayerMoveItem(p) => p.encode(writer),
            Self::SeparateItem(p) => p.encode(writer),
            Self::PlayerBuyCmd(p) => p.encode(writer),
            Self::UseItem(p) => p.encode(writer),
            Self::SellItem(p) => p.encode(writer),
            Self::RepairItem(p) => p.encode(writer),
            Self::Trade(p) => p.encode(writer),
            Self::ExchangeMoney(p) => p.encode(writer),
            Self::BoxOperation(p) => p.encode(writer),
            Self::ItemLockOp(p) => p.encode(writer),
            Self::StallSetSellAdv(p) => p.encode(writer),
            Self::StallMarkPrice(p) => p.encode(writer),
            Self::StallSetSellState(p) => p.encode(writer),
            Self::StallViewStall(p) => p.encode(writer),
            Self::StallBuy(p) => p.encode(writer),
            Self::Team(p) => p.encode(writer),
            Self::PlayerSelectResult(p) => p.encode(writer),
            Self::Notify(p) => p.encode(writer),
            Self::ExtendChat(p) => p.encode(writer),
            Self::TongChatSend(p) => p.encode(writer),
            Self::NewTongHandler(p) => p.encode(writer),
            Self::CommonInputString(p) => p.encode(writer),
            Self::CommonInputNumber(p) => p.encode(writer),
            Self::RandomTaskCallBack(p) => p.encode(writer),
            Self::CatchLifeSkill(p) => p.encode(writer),
            Self::SetMoodPhrase(p) => p.encode(writer),
            Self::MasterPrentice(p) => p.encode(writer),
            Self::OnNotifyString(p) => p.encode(writer),
            Self::ItemBeset(p) => p.encode(writer),
            Self::IdentifyItem(p) => p.encode(writer),
            Self::ItemCompose(p) => p.encode(writer),
            Self::ItemEnhance2(p) => p.encode(writer),
            Self::CleanEnhance2Room(p) => p.encode(writer),
            Self::StoneEpurate(p) => p.encode(writer),
            Self::StuffEpurate(p) => p.encode(writer),
            Self::ViewEquip(p) => p.encode(writer),
            Self::InteractiveApply(p) => p.encode(writer),
            Self::InteractiveReply(p) => p.encode(writer),
            Self::InteractiveClean(p) => p.encode(writer),
            Self::LingShiCompose(p) => p.encode(writer),
            Self::CountDownChoice(p) => p.encode(writer),
            Self::BaGuaSuit(p) => p.encode(writer),
            Self::SwordCollectorUpgrade(p) => p.encode(writer),
            Self::SwordCollectorClean(p) => p.encode(writer),
            Self::GestConventionOperation(p) => p.encode(writer),
            Self::GestConventionRankOp(p) => p.encode(writer),
            Self::ComposeSilingMountBegin(p) => p.encode(writer),
            Self::ComposeSilingMountCancel(p) => p.encode(writer),
            Self::CollectionOper(p) => p.encode(writer),
            Self::MailOperation(p) => p.encode(writer),
            Self::IdentifyLeftPearl(p) => p.encode(writer),
            Self::QuenchLeftPearl(p) => p.encode(writer),
            Self::DisassembleLeftPearl(p) => p.encode(writer),
            Self::ActCdkGetAward(p) => p.encode(writer),
            Self::ActiveCode(p) => p.encode(writer),
            Self::SyncCompList(pkt) => pkt.encode(writer),
            Self::DynChannelMsg(pkt) => pkt.encode(writer),
            Self::RollAItem(pkt) => pkt.encode(writer),
            Self::QueryPlayerPos(pkt) => pkt.encode(writer),
            Self::GetNewbieGift(pkt) => pkt.encode(writer),
            Self::SyncRequire(pkt) => pkt.encode(writer),
            Self::AgentRequire(pkt) => pkt.encode(writer),
            Self::FightTeamNotify(pkt) => pkt.encode(writer),
            Self::WantedBossHandler(pkt) => pkt.encode(writer),
            Self::FriendRelation(pkt) => pkt.encode(writer),
            Self::C2sGamePlugAnti {
                param0,
                answer_index,
                param2,
            } => {
                if !(1..=8).contains(answer_index) {
                    return Err(ProtocolError::InvalidField("game plug anti answer_index"));
                }
                if *param0 > 0x0fff {
                    return Err(ProtocolError::InvalidField("game plug anti param0"));
                }
                let word = (u32::from(*param0) << 20)
                    | (u32::from(*answer_index) << 16)
                    | u32::from(*param2);
                writer.write_u8(C2sOpcode::GamePlugAnti as u8);
                writer.write_u16_le(7);
                writer.write_u8(0);
                writer.write_u32_le(word);
                Ok(())
            }
            Self::RawUnknown { opcode, payload } => {
                writer.write_u8(*opcode);
                writer.write_bytes(payload);
                Ok(())
            }
        }
    }
}

/// Bộ điều phối trung tâm phân tích và đóng gói giao thức mạng (Protocol Dispatcher)
#[derive(Debug, Default)]
pub struct ProtocolDispatcher {
    stats: DispatchStats,
}

impl ProtocolDispatcher {
    /// Khởi tạo một `ProtocolDispatcher` mới
    #[inline]
    pub fn new() -> Self {
        Self {
            stats: DispatchStats::default(),
        }
    }

    /// Lấy tham chiếu đến bộ đếm thống kê lưu lượng
    #[inline]
    pub const fn stats(&self) -> &DispatchStats {
        &self.stats
    }

    /// Đặt lại bộ đếm thống kê về 0
    #[inline]
    pub fn reset_stats(&mut self) {
        self.stats = DispatchStats::default();
    }

    /// Giải mã một gói tin S2C từ luồng byte thô
    pub fn decode_s2c(&mut self, raw: &[u8]) -> Result<ServerPacket, ProtocolError> {
        if raw.is_empty() {
            self.stats.error_count += 1;
            return Err(ProtocolError::EmptyPacket);
        }

        let total_frame_len = match validate_s2c_frame(raw) {
            Ok(len) => len,
            Err(e) => {
                self.stats.error_count += 1;
                return Err(e);
            }
        };

        let mut reader = PacketReader::new(&raw[..total_frame_len]);
        let opcode_byte = raw[0];

        let result = match S2cOpcode::try_from(opcode_byte) {
            Ok(S2cOpcode::SyncTime) => {
                let _opcode = reader.read_u8()?;
                let client_tick = reader.read_u32_le()?;
                let server_tick = reader.read_u32_le()?;
                Ok(ServerPacket::SyncTime {
                    client_tick,
                    server_tick,
                })
            }
            Ok(S2cOpcode::SyncEnd) => {
                let _opcode = reader.read_u8()?;
                Ok(ServerPacket::SyncEnd)
            }
            Ok(S2cOpcode::SyncFrame) => {
                let _opcode = reader.read_u8()?;
                Ok(ServerPacket::SyncFrame {
                    frame: reader.read_u32_le()?,
                })
            }
            Ok(S2cOpcode::SyncWorld) => {
                S2cSyncWorld::decode(&mut reader).map(ServerPacket::SyncWorld)
            }
            Ok(S2cOpcode::PlayerNormalSync) => S2cPlayerNormalSync::decode(&mut reader)
                .map(|p| ServerPacket::PlayerNormalSync(Box::new(p))),
            Ok(S2cOpcode::PlayerAttrSyncShort) => {
                S2cPlayerAttrSync::decode(&mut reader).map(|p| match p.attr_id {
                    0x00 => ServerPacket::OpenSaleSync(S2cOpenSaleSync::from_raw_value(p.value)),
                    0x01 => ServerPacket::ItemRemove(S2cItemRemove {
                        item_id: p.value as u32,
                    }),
                    0x02 => ServerPacket::BagSilverSync(S2cBagSilverSync::new(p.value)),
                    0x07 => ServerPacket::OpenUiSync(S2cOpenUiSync::from_raw_value(p.value)),
                    0x0a => ServerPacket::LifeSkillLearnSync(
                        S2cLifeSkillLearnSync::from_raw_value(p.value),
                    ),
                    0x0b => ServerPacket::LifeSkillUpdateSync(
                        S2cLifeSkillUpdateSync::from_raw_value(p.value),
                    ),
                    0x0c => ServerPacket::LifeSkillNotifySync(
                        S2cLifeSkillNotifySync::from_raw_value(p.value),
                    ),
                    0x0e => {
                        ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync::from_raw_value(p.value))
                    }
                    0x11 => {
                        ServerPacket::BookPracticeSync(S2cBookPracticeSync::from_raw_value(p.value))
                    }
                    0x16 => ServerPacket::ItemMoveRejected(S2cItemMoveRejected {
                        raw_value: p.value as u32,
                    }),
                    0x20 => ServerPacket::ItemSessionReset(S2cItemSessionReset {
                        raw_value: p.value as u32,
                    }),
                    0x21 => ServerPacket::StorageSilverSync(S2cStorageSilverSync::new(p.value)),
                    0x24 => {
                        ServerPacket::OpenIbShopSync(S2cOpenIbShopSync::from_raw_value(p.value))
                    }
                    _ => ServerPacket::PlayerAttrSync(p),
                })
            }
            Ok(S2cOpcode::PlayerAttrSyncLong) => S2cPlayerAttr2Sync::decode(&mut reader).map(|p| {
                if p.sub_type == S2cItemMoved::SUB_TYPE {
                    ServerPacket::ItemMoved(S2cItemMoved::from_packed(p.val1 as u32, p.val2 as u32))
                } else if p.sub_type == S2cGTaskStateSync::SUB_TYPE {
                    ServerPacket::GTaskStateSync(S2cGTaskStateSync::from_attr2(&p))
                } else if p.sub_type == S2cGTaskNotify::SUB_TYPE {
                    ServerPacket::GTaskNotify(S2cGTaskNotify::from_attr2(&p))
                } else {
                    ServerPacket::PlayerAttr2Sync(p)
                }
            }),
            Ok(S2cOpcode::NpcCommandSync) => {
                S2cNpcCommandSync::decode(&mut reader).map(ServerPacket::NpcCommandSync)
            }
            Ok(S2cOpcode::NpcNormalSync) => S2cNpcNormalSync::decode(&mut reader)
                .map(|p| ServerPacket::NpcNormalSync(Box::new(p))),
            Ok(S2cOpcode::NpcPlayerSync) => S2cNpcPlayerSync::decode(&mut reader)
                .map(|p| ServerPacket::NpcPlayerSync(Box::new(p))),
            Ok(S2cOpcode::NpcPosMinSync) => {
                S2cNpcPosMinSync::decode(&mut reader).map(ServerPacket::NpcPosMinSync)
            }
            Ok(S2cOpcode::NpcMinSync) => {
                S2cNpcMinSync::decode(&mut reader).map(ServerPacket::NpcMinSync)
            }
            Ok(S2cOpcode::NpcMedSync) => {
                S2cNpcMedSync::decode(&mut reader).map(ServerPacket::NpcMedSync)
            }
            Ok(S2cOpcode::NpcSecondarySync) => {
                S2cNpcSecondarySync::decode(&mut reader).map(ServerPacket::NpcSecondarySync)
            }
            Ok(S2cOpcode::NpcSyncWithoutPos) => {
                S2cNpcSyncWithoutPos::decode(&mut reader).map(ServerPacket::NpcSyncWithoutPos)
            }
            Ok(S2cOpcode::NpcRemoveSync) => {
                S2cNpcRemoveSync::decode(&mut reader).map(ServerPacket::NpcRemoveSync)
            }
            Ok(S2cOpcode::NpcDeathSync) => {
                S2cNpcDeathSync::decode(&mut reader).map(ServerPacket::NpcDeathSync)
            }
            Ok(S2cOpcode::CustomCampPairSync) => {
                S2cCustomCampPairSync::decode(&mut reader).map(ServerPacket::CustomCampPairSync)
            }
            Ok(S2cOpcode::NpcCustomCampSync) => {
                S2cNpcCustomCampSync::decode(&mut reader).map(ServerPacket::NpcCustomCampSync)
            }
            Ok(S2cOpcode::ItemCountSync) => {
                S2cItemCountSync::decode(&mut reader).map(ServerPacket::ItemCountSync)
            }
            Ok(S2cOpcode::ItemDurabilitySync) => {
                S2cItemDurabilitySync::decode(&mut reader).map(ServerPacket::ItemDurabilitySync)
            }
            Ok(S2cOpcode::SkillModifierSync) => {
                S2cSkillModifierRecord::decode(&mut reader).map(ServerPacket::SkillModifierSync)
            }
            // Routes missile messages through the normal server packet dispatcher. Legacy anchor: 0x004e18a3.
            Ok(S2cOpcode::MissileSync) => {
                S2cMissileSync::decode(&mut reader).map(ServerPacket::MissileSync)
            }
            Ok(S2cOpcode::MissileRemove) => {
                S2cMissileRemove::decode(&mut reader).map(ServerPacket::MissileRemove)
            }
            Ok(S2cOpcode::MissileStateSync) => {
                S2cMissileStateSync::decode(&mut reader).map(ServerPacket::MissileStateSync)
            }
            Ok(
                S2cOpcode::CombatStatusShort
                | S2cOpcode::CombatStatusWithParam
                | S2cOpcode::CombatStatusWithTail,
            ) => S2cCombatStatus::decode(&mut reader).map(ServerPacket::CombatStatus),
            Ok(
                S2cOpcode::CombatFeedbackHit
                | S2cOpcode::CombatFeedbackPopup
                | S2cOpcode::CombatFeedbackExp,
            ) => S2cCombatFeedback::decode(&mut reader).map(ServerPacket::CombatFeedback),
            Ok(S2cOpcode::ObjAddSync) => {
                S2cObjAddSync::decode(&mut reader).map(|p| ServerPacket::ObjAddSync(Box::new(p)))
            }
            Ok(S2cOpcode::ObjSyncState) => {
                S2cObjSyncState::decode(&mut reader).map(ServerPacket::ObjSyncState)
            }
            Ok(S2cOpcode::ObjSyncData) => {
                S2cObjSyncData::decode(&mut reader).map(|p| ServerPacket::ObjSyncData(Box::new(p)))
            }
            Ok(S2cOpcode::ObjRemove) => {
                S2cObjRemove::decode(&mut reader).map(ServerPacket::ObjRemove)
            }
            Ok(S2cOpcode::ItemSync) => {
                S2cItemSync::decode(&mut reader).map(|p| ServerPacket::ItemSync(Box::new(p)))
            }
            Ok(S2cOpcode::QuickBarSync) => {
                S2cQuickBarSync::decode(&mut reader).map(ServerPacket::QuickBarSync)
            }
            Ok(S2cOpcode::IdentifyItemSync) => {
                S2cIdentifyItemSync::decode(&mut reader).map(ServerPacket::IdentifyItemSync)
            }
            Ok(S2cOpcode::BoxOperationSync) => {
                S2cBoxOperationSync::decode(&mut reader).map(ServerPacket::BoxOperationSync)
            }
            Ok(S2cOpcode::SystemMessageId) => {
                S2cSystemMessageId::decode(&mut reader).map(ServerPacket::SystemMessageId)
            }
            Ok(S2cOpcode::LifeSkillSync) => {
                S2cLifeSkillSync::decode(&mut reader).map(ServerPacket::LifeSkillSync)
            }
            Ok(S2cOpcode::LifeSkillRecipeAdd) => {
                S2cLifeSkillRecipeAdd::decode(&mut reader).map(ServerPacket::LifeSkillRecipeAdd)
            }
            Ok(S2cOpcode::LifeSkillRecipeRemove) => S2cLifeSkillRecipeRemove::decode(&mut reader)
                .map(ServerPacket::LifeSkillRecipeRemove),
            Ok(S2cOpcode::TradeStartSync) => {
                S2cTradeStartSync::decode(&mut reader).map(ServerPacket::TradeStartSync)
            }
            Ok(S2cOpcode::TradeApplySync) => {
                S2cTradeApplySync::decode(&mut reader).map(ServerPacket::TradeApplySync)
            }
            Ok(S2cOpcode::TradeStateSync) => {
                S2cTradeStateSync::decode(&mut reader).map(ServerPacket::TradeStateSync)
            }
            Ok(S2cOpcode::TradeMoneySync) => {
                S2cTradeMoneySync::decode(&mut reader).map(ServerPacket::TradeMoneySync)
            }
            Ok(S2cOpcode::ExchangeMoneySync) => {
                S2cExchangeMoney::decode(&mut reader).map(ServerPacket::ExchangeMoney)
            }
            Ok(S2cOpcode::StallAdvSync) => {
                S2cStallAdvSync::decode(&mut reader).map(ServerPacket::StallAdvSync)
            }
            Ok(S2cOpcode::StallRestoreSync) => {
                S2cStallRestoreSync::decode(&mut reader).map(ServerPacket::StallRestoreSync)
            }
            Ok(S2cOpcode::PlayerShowChat) => {
                S2cPlayerShowChat::decode(&mut reader).map(ServerPacket::PlayerShowChat)
            }
            Ok(S2cOpcode::ChatChannel) => {
                S2cChatChannel::decode(&mut reader).map(ServerPacket::ChatChannel)
            }
            Ok(S2cOpcode::DynChannelSync) => {
                S2cDynChannelSync::decode(&mut reader).map(ServerPacket::DynChannelSync)
            }
            Ok(S2cOpcode::NewTongHandler) => {
                S2cNewTongHandler::decode(&mut reader).map(ServerPacket::NewTongHandler)
            }
            Ok(S2cOpcode::TeamSync) => S2cTeamSync::decode(&mut reader).map(ServerPacket::TeamSync),
            Ok(S2cOpcode::FriendRelationSync) => S2cFriendRelationSync::decode(&mut reader)
                .map(|p| ServerPacket::FriendRelationSync(Box::new(p))),
            Ok(S2cOpcode::MasterPrenticeSync) => S2cMasterPrenticeSync::decode(&mut reader)
                .map(|p| ServerPacket::MasterPrenticeSync(Box::new(p))),
            Ok(S2cOpcode::MailOperation) => S2cMailOperation::decode(&mut reader)
                .map(|p| ServerPacket::MailOperation(Box::new(p))),
            Ok(S2cOpcode::PlayerPkSync) => {
                S2cPlayerPkSync::decode(&mut reader).map(ServerPacket::PlayerPkSync)
            }
            Ok(S2cOpcode::NpcTagValueSync) => {
                S2cNpcTagValueSync::decode(&mut reader).map(ServerPacket::NpcTagValueSync)
            }
            Ok(S2cOpcode::NpcTongSync) => {
                S2cNpcTongSync::decode(&mut reader).map(ServerPacket::NpcTongSync)
            }
            Ok(S2cOpcode::SyncTaskValue) => {
                S2cSyncTaskValue::decode(&mut reader).map(ServerPacket::SyncTaskValue)
            }
            Ok(S2cOpcode::TaskProgressText) => {
                S2cTaskProgressText::decode(&mut reader).map(ServerPacket::TaskProgressText)
            }
            Ok(S2cOpcode::TaskProgressPacked) => {
                S2cTaskProgressPacked::decode(&mut reader).map(ServerPacket::TaskProgressPacked)
            }
            Ok(S2cOpcode::CommonInputPrompt) => S2cCommonInputPrompt::decode(&mut reader)
                .map(|p| ServerPacket::CommonInputPrompt(Box::new(p))),
            // S2C 0x7a is BattleReportSync (`CDC 0x7c` -> `KUiBattle`), not DoScript;
            // see docs/evidence/server-driven-ui-and-s2c-multiplexers.md §1.
            Ok(S2cOpcode::DoScript) => {
                S2cBattleReportSync::decode(&mut reader).map(ServerPacket::BattleReportSync)
            }
            Ok(S2cOpcode::CountDownDialog) => {
                S2cCountDownDialog::decode(&mut reader).map(ServerPacket::CountDownDialog)
            }
            Ok(S2cOpcode::SystemMessageText) => {
                S2cSystemMessageText::decode(&mut reader).map(ServerPacket::SystemMessageText)
            }
            Ok(S2cOpcode::SystemMessageParam) => {
                S2cSystemMessageParam::decode(&mut reader).map(ServerPacket::SystemMessageParam)
            }
            Ok(S2cOpcode::SystemMessageFormat2) => {
                S2cSystemMessageFormat2::decode(&mut reader).map(ServerPacket::SystemMessageFormat2)
            }
            Ok(S2cOpcode::NpcNicknameSync) => {
                S2cNpcNicknameSync::decode(&mut reader).map(ServerPacket::NpcNicknameSync)
            }
            Ok(S2cOpcode::PlayerRebornSync) => S2cPlayerRebornSync::decode(&mut reader)
                .map(|p| ServerPacket::PlayerRebornSync(Box::new(p))),
            Ok(S2cOpcode::PlayerCharmSync) => {
                S2cPlayerCharmSync::decode(&mut reader).map(ServerPacket::PlayerCharmSync)
            }
            Ok(S2cOpcode::PlayerFactionSync) => {
                S2cPlayerFactionSync::decode(&mut reader).map(ServerPacket::PlayerFactionSync)
            }
            Ok(S2cOpcode::NpcBattleStateSync) => {
                S2cNpcBattleStateSync::decode(&mut reader).map(ServerPacket::NpcBattleStateSync)
            }
            Ok(S2cOpcode::NotifyBig) => {
                S2cNotifyBig::decode(&mut reader).map(ServerPacket::NotifyBig)
            }
            Ok(S2cOpcode::AttributeSetSync) => {
                S2cAttributeSetSync::decode(&mut reader).map(ServerPacket::AttributeSetSync)
            }
            Ok(S2cOpcode::TongBaseRefresh) => {
                S2cTongBaseRefresh::decode(&mut reader).map(ServerPacket::TongBaseRefresh)
            }
            Ok(S2cOpcode::ServerGateMessageSync) => S2cServerGateMessageSync::decode(&mut reader)
                .map(|p| ServerPacket::ServerGateMessageSync(Box::new(p))),
            Ok(S2cOpcode::AntiAddictionSync) => {
                S2cAntiAddictionSync::decode(&mut reader).map(ServerPacket::AntiAddictionSync)
            }
            Ok(S2cOpcode::PlayerSaveBlobSync) => S2cPlayerSaveBlobSync::decode(&mut reader)
                .map(|p| ServerPacket::PlayerSaveBlobSync(Box::new(p))),
            Ok(S2cOpcode::SubsystemDataSync) => S2cSubsystemDataSync::decode(&mut reader)
                .map(|p| ServerPacket::SubsystemDataSync(Box::new(p))),
            Ok(S2cOpcode::UiNoticeSync) => {
                S2cUiNoticeSync::decode(&mut reader).map(ServerPacket::UiNoticeSync)
            }
            Ok(S2cOpcode::IbShopSortListSync) => {
                S2cIbShopSortListSync::decode(&mut reader).map(ServerPacket::IbShopSortListSync)
            }
            Ok(S2cOpcode::IbShopPageSync) => {
                S2cIbShopPageSync::decode(&mut reader).map(ServerPacket::IbShopPageSync)
            }
            Ok(
                S2cOpcode::UnusedNullSlot0x3f
                | S2cOpcode::UnusedNullSlot0x5a
                | S2cOpcode::UnusedNullSlot0x6f,
            ) => S2cUnusedNullSlot::decode(&mut reader).map(ServerPacket::UnusedNullSlot),
            Ok(S2cOpcode::BinaryNoOp0x6b) => {
                S2cBinaryNoOp::decode(&mut reader).map(ServerPacket::BinaryNoOp)
            }
            Ok(S2cOpcode::SpecialCase0x3c | S2cOpcode::SpecialCase0x8a) => {
                S2cSpecialCaseFrame::decode(&mut reader).map(ServerPacket::SpecialCaseFrame)
            }
            Ok(S2cOpcode::TimerStateSync0x7b | S2cOpcode::TimerStateSync0x97) => {
                S2cTimerStateSync::decode(&mut reader).map(ServerPacket::TimerStateSync)
            }
            Ok(S2cOpcode::InteractiveRequest) => {
                S2cInteractiveRequest::decode(&mut reader).map(ServerPacket::InteractiveRequest)
            }
            Ok(S2cOpcode::InteractiveResponse) => {
                S2cInteractiveResponse::decode(&mut reader).map(ServerPacket::InteractiveResponse)
            }
            Ok(S2cOpcode::InteractiveCleanSync) => {
                S2cInteractiveCleanSync::decode(&mut reader).map(ServerPacket::InteractiveCleanSync)
            }
            Ok(S2cOpcode::InteractiveFlagSync) => {
                S2cInteractiveFlagSync::decode(&mut reader).map(ServerPacket::InteractiveFlagSync)
            }
            Ok(
                S2cOpcode::ActiveS2c0x30
                | S2cOpcode::ActiveS2c0x49
                | S2cOpcode::ActiveS2c0x4e
                | S2cOpcode::ActiveS2c0x56
                | S2cOpcode::ActiveS2c0x57
                | S2cOpcode::ActiveS2c0x5c
                | S2cOpcode::ActiveS2c0x5f
                | S2cOpcode::Unverified0x61
                | S2cOpcode::Unverified0x63
                | S2cOpcode::Unverified0x68
                | S2cOpcode::Unverified0x72
                | S2cOpcode::Unverified0x73
                | S2cOpcode::ActiveS2c0x77
                | S2cOpcode::ActiveS2c0x79
                | S2cOpcode::ActiveS2c0x83
                | S2cOpcode::ActiveS2c0x84
                | S2cOpcode::ActiveS2c0x85
                | S2cOpcode::ActiveS2c0x86
                | S2cOpcode::ActiveS2c0x8b
                | S2cOpcode::ActiveS2c0x8c
                | S2cOpcode::ActiveS2c0x8e
                | S2cOpcode::ActiveS2c0x8f
                | S2cOpcode::ActiveS2c0x90
                | S2cOpcode::ActiveS2c0x91
                | S2cOpcode::ActiveS2c0x93
                | S2cOpcode::ActiveS2c0x94
                | S2cOpcode::ActiveS2c0x95
                | S2cOpcode::ActiveS2c0x96
                | S2cOpcode::ActiveS2c0x99
                | S2cOpcode::ActiveS2c0x9a
                | S2cOpcode::ActiveS2c0x9c
                | S2cOpcode::ActiveS2c0x9e
                | S2cOpcode::ActiveS2c0x9f
                | S2cOpcode::ActiveS2c0xa0
                | S2cOpcode::ActiveS2c0xa1
                | S2cOpcode::ActiveS2c0xa2
                | S2cOpcode::ActiveS2c0xa3
                | S2cOpcode::ActiveS2c0xa5
                | S2cOpcode::ActiveS2c0xa7
                | S2cOpcode::ActiveS2c0xa8
                | S2cOpcode::ActiveS2c0xa9
                | S2cOpcode::ActiveS2c0xaa
                | S2cOpcode::ActiveS2c0xab
                | S2cOpcode::ActiveS2c0xac,
            ) => S2cActiveOpaquePacket::decode(&mut reader).map(ServerPacket::ActiveOpaque),
            Err(_) => {
                // Opcode hoàn toàn chưa có trong bảng
                self.stats.unknown_s2c_opcodes += 1;
                Ok(ServerPacket::RawUnknown {
                    opcode: opcode_byte,
                    payload: Bytes::copy_from_slice(&raw[1..total_frame_len]),
                })
            }
        };

        match result {
            Ok(pkt) => {
                self.stats.total_s2c_packets += 1;
                self.stats.total_s2c_bytes += total_frame_len as u64;
                Ok(pkt)
            }
            Err(e) => {
                self.stats.error_count += 1;
                Err(e)
            }
        }
    }

    /// Giải mã một gói tin C2S từ luồng byte thô
    pub fn decode_c2s(&mut self, raw: &[u8]) -> Result<ClientPacket, ProtocolError> {
        if raw.is_empty() {
            self.stats.error_count += 1;
            return Err(ProtocolError::EmptyPacket);
        }

        let total_frame_len = match validate_c2s_frame(raw) {
            Ok(len) => len,
            Err(e) => {
                self.stats.error_count += 1;
                return Err(e);
            }
        };

        let mut reader = PacketReader::new(&raw[..total_frame_len]);
        let opcode_byte = raw[0];

        let result = match C2sOpcode::try_from(opcode_byte) {
            Ok(C2sOpcode::SyncTime) => {
                let _opcode = reader.read_u8()?;
                let client_tick = reader.read_u32_le()?;
                Ok(ClientPacket::SyncTime { client_tick })
            }
            Ok(C2sOpcode::SyncEnd) => {
                let _opcode = reader.read_u8()?;
                Ok(ClientPacket::SyncEnd)
            }
            Ok(C2sOpcode::PlayerAddProperty) => {
                C2sPlayerAddProperty::decode(&mut reader).map(ClientPacket::PlayerAddProperty)
            }
            Ok(C2sOpcode::NpcCommandSync) => {
                C2sNpcCommandSync::decode(&mut reader).map(ClientPacket::NpcCommandSync)
            }
            Ok(C2sOpcode::NpcImmedCommandSync) => {
                C2sNpcImmedCommandSync::decode(&mut reader).map(ClientPacket::NpcImmedCommandSync)
            }
            Ok(C2sOpcode::Pk) => C2sPkCommand::decode(&mut reader).map(ClientPacket::Pk),
            Ok(C2sOpcode::SetQuickBar) => {
                C2sSetQuickBar::decode(&mut reader).map(ClientPacket::SetQuickBar)
            }
            Ok(C2sOpcode::PlayerMoveItem) => {
                C2sPlayerMoveItem::decode(&mut reader).map(ClientPacket::PlayerMoveItem)
            }
            Ok(C2sOpcode::SeparateItem) => {
                C2sSeparateItem::decode(&mut reader).map(ClientPacket::SeparateItem)
            }
            Ok(C2sOpcode::PlayerBuyCmd) => {
                C2sPlayerBuyCmd::decode(&mut reader).map(ClientPacket::PlayerBuyCmd)
            }
            Ok(C2sOpcode::TradeApplyStart) => C2sTradeApplyStart::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::ApplyStart(cmd))),
            Ok(C2sOpcode::TradeReplyStart) => C2sTradeReplyStart::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::ReplyStart(cmd))),
            Ok(C2sOpcode::TradePutItem) => C2sTradePutItem::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::PutItem(cmd))),
            Ok(C2sOpcode::TradeGetItem) => C2sTradeGetItem::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::GetItem(cmd))),
            Ok(C2sOpcode::TradeMonySync) => C2sTradeMoneySync::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::MoneySync(cmd))),
            Ok(C2sOpcode::TradeStateChange) => C2sTradeStateChange::decode(&mut reader)
                .map(|cmd| ClientPacket::Trade(C2sTradeCmd::StateChange(cmd))),
            Ok(C2sOpcode::ExchangeMoney) => {
                C2sExchangeMoney::decode(&mut reader).map(ClientPacket::ExchangeMoney)
            }
            Ok(C2sOpcode::BoxOperation) => C2sBoxOperation::decode(&mut reader)
                .map(|p| ClientPacket::BoxOperation(Box::new(p))),
            Ok(C2sOpcode::ItemLockOp) => {
                C2sItemLockOp::decode(&mut reader).map(|p| ClientPacket::ItemLockOp(Box::new(p)))
            }
            Ok(C2sOpcode::StallSetSellAdv) => {
                C2sStallSetSellAdv::decode(&mut reader).map(ClientPacket::StallSetSellAdv)
            }
            Ok(C2sOpcode::StallMarkPrice) => {
                C2sStallMarkPrice::decode(&mut reader).map(ClientPacket::StallMarkPrice)
            }
            Ok(C2sOpcode::StallSetSellState) => {
                C2sStallSetSellState::decode(&mut reader).map(ClientPacket::StallSetSellState)
            }
            Ok(C2sOpcode::StallViewStall) => {
                C2sStallViewStall::decode(&mut reader).map(ClientPacket::StallViewStall)
            }
            Ok(C2sOpcode::StallBuy) => C2sStallBuy::decode(&mut reader).map(ClientPacket::StallBuy),
            Ok(C2sOpcode::Team) => C2sTeamCmd::decode(&mut reader).map(ClientPacket::Team),
            Ok(C2sOpcode::PlayerSelectResult) => {
                C2sPlayerSelectResult::decode(&mut reader).map(ClientPacket::PlayerSelectResult)
            }
            Ok(C2sOpcode::Notify) if raw.get(1) == Some(&C2sNpcRequest::SUB_OPCODE) => {
                C2sNpcRequest::decode(&mut reader).map(ClientPacket::NpcRequest)
            }
            Ok(C2sOpcode::Notify) if raw.get(1) == Some(&C2sObjStateRequest::SUB_OPCODE) => {
                C2sObjStateRequest::decode(&mut reader).map(ClientPacket::ObjStateRequest)
            }
            Ok(C2sOpcode::Notify) if raw.get(1) == Some(&C2sUseItem::SUB_OPCODE) => {
                C2sUseItem::decode(&mut reader).map(ClientPacket::UseItem)
            }
            Ok(C2sOpcode::Notify) if raw.get(1) == Some(&C2sSellItem::SUB_OPCODE) => {
                C2sSellItem::decode(&mut reader).map(ClientPacket::SellItem)
            }
            Ok(C2sOpcode::Notify)
                if matches!(
                    raw.get(1).copied(),
                    Some(
                        C2sRepairItem::SUB_NORMAL
                            | C2sRepairItem::SUB_SPECIAL_MODE_1
                            | C2sRepairItem::SUB_SPECIAL_MODE_2_OR_4
                            | C2sRepairItem::SUB_SPECIAL_MODE_3
                    )
                ) =>
            {
                C2sRepairItem::decode(&mut reader).map(ClientPacket::RepairItem)
            }
            Ok(C2sOpcode::Notify | C2sOpcode::NotifyBig) => {
                C2sNotifyEnvelope::decode(&mut reader).map(ClientPacket::Notify)
            }
            Ok(C2sOpcode::ExtendChat) => {
                C2sExtendChat::decode(&mut reader).map(ClientPacket::ExtendChat)
            }
            Ok(C2sOpcode::NewTongHandler) if raw.get(5) == Some(&C2sTongChatSend::SUB_OPCODE) => {
                C2sTongChatSend::decode(&mut reader).map(ClientPacket::TongChatSend)
            }
            Ok(C2sOpcode::NewTongHandler)
                if matches!(raw.get(5).copied(), Some(0x01..=0x11 | 0x13..=0x1f)) =>
            {
                C2sNewTongHandler::decode(&mut reader).map(ClientPacket::NewTongHandler)
            }
            Ok(C2sOpcode::CommonInputString) => {
                C2sCommonInputString::decode(&mut reader).map(ClientPacket::CommonInputString)
            }
            Ok(C2sOpcode::CommonInputNumber) => {
                C2sCommonInputNumber::decode(&mut reader).map(ClientPacket::CommonInputNumber)
            }
            Ok(C2sOpcode::CatchLifeSkill) => {
                C2sCatchLifeSkill::decode(&mut reader).map(ClientPacket::CatchLifeSkill)
            }
            Ok(C2sOpcode::RandomTaskCallBack) => {
                C2sRandomTaskCallBack::decode(&mut reader).map(ClientPacket::RandomTaskCallBack)
            }
            Ok(C2sOpcode::SyncCompList) => {
                C2sSyncCompList::decode(&mut reader).map(ClientPacket::SyncCompList)
            }
            Ok(C2sOpcode::DynChannelMsg) => {
                C2sDynChannelMsg::decode(&mut reader).map(ClientPacket::DynChannelMsg)
            }
            Ok(C2sOpcode::RollAItem) => {
                C2sRollAItem::decode(&mut reader).map(ClientPacket::RollAItem)
            }
            Ok(C2sOpcode::QueryPlayerPos) => {
                C2sQueryPlayerPos::decode(&mut reader).map(ClientPacket::QueryPlayerPos)
            }
            Ok(C2sOpcode::GetNewbieGift) => {
                C2sGetNewbieGift::decode(&mut reader).map(ClientPacket::GetNewbieGift)
            }
            Ok(C2sOpcode::SyncRequire) => {
                C2sSyncRequire::decode(&mut reader).map(ClientPacket::SyncRequire)
            }
            Ok(C2sOpcode::AgentRequire) => {
                C2sAgentRequire::decode(&mut reader).map(ClientPacket::AgentRequire)
            }
            Ok(C2sOpcode::FightTeamNotify) => {
                C2sFightTeamNotify::decode(&mut reader).map(ClientPacket::FightTeamNotify)
            }
            Ok(C2sOpcode::WantedBossHandler) => {
                C2sWantedBossHandler::decode(&mut reader).map(ClientPacket::WantedBossHandler)
            }
            Ok(C2sOpcode::FriendRelation) => C2sFriendRelation::decode(&mut reader)
                .map(Box::new)
                .map(ClientPacket::FriendRelation),
            Ok(C2sOpcode::GamePlugAnti) => {
                let _opcode = reader.read_u8()?;
                let w_len = reader.read_u16_le()?;
                let pad = reader.read_u8()?;
                if w_len != 7 || pad != 0 {
                    Err(ProtocolError::InvalidField("game plug anti framing"))
                } else {
                    let word = reader.read_u32_le()?;
                    // Bit layout: [31..20]=param0 (12b), [19..16]=answer_index (4b, 1..=8), [15..0]=param2 (16b).
                    let answer_index = ((word >> 16) & 0x0f) as u8;
                    if !(1..=8).contains(&answer_index) {
                        Err(ProtocolError::InvalidField("game plug anti answer_index"))
                    } else {
                        let param0 = ((word >> 20) & 0x0fff) as u16;
                        let param2 = (word & 0xffff) as u16;
                        Ok(ClientPacket::C2sGamePlugAnti {
                            param0,
                            answer_index,
                            param2,
                        })
                    }
                }
            }
            Ok(C2sOpcode::SetMoodPhrase) => {
                C2sSetMoodPhrase::decode(&mut reader).map(ClientPacket::SetMoodPhrase)
            }
            Ok(C2sOpcode::MasterPrentice) => {
                C2sMasterPrentice::decode(&mut reader).map(ClientPacket::MasterPrentice)
            }
            Ok(C2sOpcode::OnNotifyString) => {
                C2sOnNotifyString::decode(&mut reader).map(ClientPacket::OnNotifyString)
            }
            Ok(C2sOpcode::ItemBeset) => {
                C2sItemBeset::decode(&mut reader).map(ClientPacket::ItemBeset)
            }
            Ok(C2sOpcode::IdentifyItem) => {
                C2sIdentifyItem::decode(&mut reader).map(ClientPacket::IdentifyItem)
            }
            Ok(C2sOpcode::ItemCompose) => {
                C2sItemCompose::decode(&mut reader).map(ClientPacket::ItemCompose)
            }
            Ok(C2sOpcode::ItemEnhance2) => {
                C2sItemEnhance2::decode(&mut reader).map(ClientPacket::ItemEnhance2)
            }
            Ok(C2sOpcode::CleanEnhance2Room) => {
                C2sCleanEnhance2Room::decode(&mut reader).map(ClientPacket::CleanEnhance2Room)
            }
            Ok(C2sOpcode::StoneEpurate) => {
                C2sStoneEpurate::decode(&mut reader).map(ClientPacket::StoneEpurate)
            }
            Ok(C2sOpcode::StuffEpurate) => {
                C2sStuffEpurate::decode(&mut reader).map(ClientPacket::StuffEpurate)
            }
            Ok(C2sOpcode::ViewEquip) => {
                C2sViewEquip::decode(&mut reader).map(ClientPacket::ViewEquip)
            }
            Ok(C2sOpcode::InteractiveApply) => {
                C2sInteractiveApply::decode(&mut reader).map(ClientPacket::InteractiveApply)
            }
            Ok(C2sOpcode::InteractiveReply) => {
                C2sInteractiveReply::decode(&mut reader).map(ClientPacket::InteractiveReply)
            }
            Ok(C2sOpcode::InteractiveClean) => {
                C2sInteractiveClean::decode(&mut reader).map(ClientPacket::InteractiveClean)
            }
            Ok(C2sOpcode::LingShiCompose) => C2sLingShiCompose::decode(&mut reader)
                .map(|p| ClientPacket::LingShiCompose(Box::new(p))),
            Ok(C2sOpcode::CountDownChoice) => {
                C2sCountDownChoice::decode(&mut reader).map(ClientPacket::CountDownChoice)
            }
            Ok(C2sOpcode::BaGuaSuit) => {
                C2sBaGuaSuit::decode(&mut reader).map(|p| ClientPacket::BaGuaSuit(Box::new(p)))
            }
            Ok(C2sOpcode::SwordCollectorUpgrade) => C2sSwordCollectorUpgrade::decode(&mut reader)
                .map(ClientPacket::SwordCollectorUpgrade),
            Ok(C2sOpcode::SwordCollectorClean) => {
                C2sSwordCollectorClean::decode(&mut reader).map(ClientPacket::SwordCollectorClean)
            }
            Ok(C2sOpcode::GestConventionOperation) => {
                C2sGestConventionOperation::decode(&mut reader)
                    .map(ClientPacket::GestConventionOperation)
            }
            Ok(C2sOpcode::GestConventionRankOp) => {
                C2sGestConventionRankOp::decode(&mut reader).map(ClientPacket::GestConventionRankOp)
            }
            Ok(C2sOpcode::ComposeSilingMountBegin) => {
                C2sComposeSilingMountBegin::decode(&mut reader)
                    .map(ClientPacket::ComposeSilingMountBegin)
            }
            Ok(C2sOpcode::ComposeSilingMountCancel) => {
                C2sComposeSilingMountCancel::decode(&mut reader)
                    .map(ClientPacket::ComposeSilingMountCancel)
            }
            Ok(C2sOpcode::CollectionOper) => C2sCollectionOper::decode(&mut reader)
                .map(|p| ClientPacket::CollectionOper(Box::new(p))),
            Ok(C2sOpcode::MailOperation) => C2sMailOperation::decode(&mut reader)
                .map(|p| ClientPacket::MailOperation(Box::new(p))),
            Ok(C2sOpcode::IdentifyLeftPearl) => {
                C2sIdentifyLeftPearl::decode(&mut reader).map(ClientPacket::IdentifyLeftPearl)
            }
            Ok(C2sOpcode::QuenchLeftPearl) => {
                C2sQuenchLeftPearl::decode(&mut reader).map(ClientPacket::QuenchLeftPearl)
            }
            Ok(C2sOpcode::DisassembleLeftPearl) => {
                C2sDisassembleLeftPearl::decode(&mut reader).map(ClientPacket::DisassembleLeftPearl)
            }
            Ok(C2sOpcode::ActCdkGetAward) => {
                C2sActCdkGetAward::decode(&mut reader).map(ClientPacket::ActCdkGetAward)
            }
            Ok(C2sOpcode::ActiveCode) => {
                C2sActiveCode::decode(&mut reader).map(ClientPacket::ActiveCode)
            }
            Ok(_) => {
                self.stats.unknown_c2s_opcodes += 1;
                Ok(ClientPacket::RawUnknown {
                    opcode: opcode_byte,
                    payload: Bytes::copy_from_slice(&raw[1..total_frame_len]),
                })
            }
            Err(_) => {
                self.stats.unknown_c2s_opcodes += 1;
                Ok(ClientPacket::RawUnknown {
                    opcode: opcode_byte,
                    payload: Bytes::copy_from_slice(&raw[1..total_frame_len]),
                })
            }
        };

        match result {
            Ok(pkt) => {
                self.stats.total_c2s_packets += 1;
                self.stats.total_c2s_bytes += total_frame_len as u64;
                Ok(pkt)
            }
            Err(e) => {
                self.stats.error_count += 1;
                Err(e)
            }
        }
    }

    /// Đóng gói một `ServerPacket` thành mảng byte `Bytes`
    pub fn encode_s2c(&mut self, packet: &ServerPacket) -> Result<Bytes, ProtocolError> {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer)?;
        let bytes = writer.freeze();
        self.stats.total_s2c_packets += 1;
        self.stats.total_s2c_bytes += bytes.len() as u64;
        Ok(bytes)
    }

    /// Đóng gói một `ClientPacket` thành mảng byte `Bytes`
    pub fn encode_c2s(&mut self, packet: &ClientPacket) -> Result<Bytes, ProtocolError> {
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer)?;
        let bytes = writer.freeze();
        self.stats.total_c2s_packets += 1;
        self.stats.total_c2s_bytes += bytes.len() as u64;
        Ok(bytes)
    }
}

/// Result of splitting a stripped `Standard4` GameServer S2C TCP frame into subpackets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cBurstSplit<'a> {
    pub packets: Vec<&'a [u8]>,
    pub unconsumed_offset: usize,
    pub error: Option<ProtocolError>,
}

/// Splits a stripped `Standard4` GameServer S2C TCP frame into individual subpackets
/// using `G_N_S2C_PROTOCOL_SIZE` (`z_unpacked.exe VA 0x00622d40..0x00622e80`).
/// See `docs/evidence/gameserver-s2c-demux-and-handshake.md`.
pub fn split_s2c_tcp_frame(frame: &[u8]) -> S2cBurstSplit<'_> {
    let mut packets = Vec::new();
    let mut offset = 0usize;
    let mut error = None;

    while offset < frame.len() {
        let opcode = frame[offset];
        let remaining = frame.len() - offset;
        let Some(size) = s2c_protocol_size(opcode) else {
            error = Some(ProtocolError::UnknownS2cOpcode(opcode));
            break;
        };

        let len = if size > 0 {
            size as usize
        } else if size == -1 {
            if remaining < 5 {
                error = Some(ProtocolError::UnexpectedEof {
                    expected: 5,
                    actual: remaining,
                });
                break;
            }
            let w_len = u32::from_le_bytes([
                frame[offset + 1],
                frame[offset + 2],
                frame[offset + 3],
                frame[offset + 4],
            ]) as usize;
            let Some(total_len) = w_len.checked_add(1) else {
                error = Some(ProtocolError::PacketTooLarge {
                    actual: usize::MAX,
                    max: remaining,
                });
                break;
            };
            if total_len < 5 {
                error = Some(ProtocolError::LengthMismatch {
                    opcode,
                    expected: 5,
                    actual: total_len,
                });
                break;
            }
            total_len
        } else {
            error = Some(ProtocolError::UnknownS2cOpcode(opcode));
            break;
        };

        if len > remaining {
            error = Some(ProtocolError::UnexpectedEof {
                expected: len,
                actual: remaining,
            });
            break;
        }

        packets.push(&frame[offset..offset + len]);
        offset += len;

        // `z_unpacked.exe VA 0x00622e22` / `0x00622e26`: `0x3c` and `0x8a` terminate the burst loop cleanly.
        if opcode == 0x3c || opcode == 0x8a {
            break;
        }
    }

    S2cBurstSplit {
        packets,
        unconsumed_offset: offset,
        error,
    }
}
