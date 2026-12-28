//! # Crate `jx2-protocol`
//!
//! Tầng giao thức nhị phân của Võ Lâm Truyền Kỳ 2 Client (phiên bản 2021).
//! Module cung cấp bảng Opcode hoàn chỉnh (`C2sOpcode`, `S2cOpcode`),
//! quy tắc xác thực kích thước gói tin (`PacketLengthSpec`, `g_nProtocolSize` framing validator)
//! và các cấu trúc dữ liệu gói tin `#pragma pack(1)`.

pub mod bishop;
pub mod c2s_remaining;
pub mod chat;
pub mod codec;
pub mod combat;
pub mod dialog;
pub mod dispatcher;
pub mod error;
pub mod game_login;
pub mod ib_shop;
pub mod item;
pub mod npc;
pub mod obj;
pub mod opcode;
pub mod player;
pub mod quest;
pub mod s2c_remaining;
pub mod social;

pub use bishop::{
    encode_dynamic_password_resend, encode_dynamic_password_submit, route_name, route_to_faction,
    BishopCreateRoleRequest, BishopCreateRoleResult, BishopDeleteRoleRequest,
    BishopDeleteRoleResult, BishopDynamicPasswordChallenge, BishopEnterGameInfo,
    BishopEnterGameRequest, BishopHeader, BishopLoginRequest, BishopRoleEntry, BishopRoleList,
    BishopVerifyResult, BISHOP_C2S_DYNAMIC_PASSWORD_RESEND, BISHOP_C2S_DYNAMIC_PASSWORD_SUBMIT,
    BISHOP_CREATE_ROLE_HEADER_SIZE, BISHOP_CREATE_ROLE_RESULT_SIZE,
    BISHOP_DEFAULT_GAME_SERVER_VERSION, BISHOP_DELETE_ROLE_BODY_SIZE,
    BISHOP_DELETE_ROLE_RESULT_SIZE, BISHOP_DYNAMIC_PASSWORD_CHALLENGE_SIZE,
    BISHOP_DYNAMIC_PASSWORD_SUBMIT_SIZE, BISHOP_GAME_SERVER_PORT, BISHOP_LOGIN_BODY_LENGTH,
    BISHOP_LOGIN_ERR_ACCOUNT, BISHOP_LOGIN_ERR_ACCOUNT_NOT_FOUND, BISHOP_LOGIN_ERR_ACCOUNT_STATE,
    BISHOP_LOGIN_ERR_BISHOP_VERSION, BISHOP_LOGIN_ERR_BLACKLIST,
    BISHOP_LOGIN_ERR_GAME_VERSION_UNKNOWN, BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_REQUEST_FLAG,
    BISHOP_LOGIN_SUCCESS, BISHOP_LOGIN_SUCCESS_LEGACY, BISHOP_MAX_ROLES, BISHOP_OPCODE_CREATE_ROLE,
    BISHOP_OPCODE_CREATE_ROLE_RESULT, BISHOP_OPCODE_DELETE_ROLE, BISHOP_OPCODE_ENTER_GAME,
    BISHOP_OPCODE_LOGIN, BISHOP_OPCODE_ROLE_LIST, BISHOP_PLAYER_PORT, BISHOP_PROTOCOL_VERSION,
    BISHOP_ROLE_ENTRY_SIZE, BISHOP_ROLE_FLAG_FROZEN, BISHOP_ROLE_FLAG_PENDING_DELETE,
    BISHOP_ROLE_LIST_HEADER_SIZE, BISHOP_ROLE_NAME_SIZE, BISHOP_S2C_DYNAMIC_PASSWORD,
    ROUTE_NAMES_VI,
};
pub use c2s_remaining::{
    C2sAgentRequire, C2sDynChannelMsg, C2sFightTeamNotify, C2sFriendRelation, C2sGetNewbieGift,
    C2sQueryPlayerPos, C2sRollAItem, C2sSyncCompList, C2sSyncRequire, C2sWantedBossHandler,
};
pub use chat::{
    C2sExtendChat, C2sNewTongHandler, C2sTongChatSend, C2sTongCreatePayload, C2sTongSub0bPayload,
    C2sTongSub1cPayload, S2cChatChannel, S2cDynChannelSync, S2cNewTongHandler, S2cTongBaseInfo,
    S2cTongBaseRefresh, S2cTongEventEntry, S2cTongFullInitPayload, S2cTongMemberEntry,
    S2cTongSub25Payload, S2cTongSummaryPayload,
};
pub use codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
pub use combat::{
    C2sPkCommand, C2sSetQuickBar, CombatStatusPayload, MissileSyncPhase, S2cCombatFeedback,
    S2cCombatStatus, S2cMissileRemove, S2cMissileStateSync, S2cMissileSync, S2cPlayerPkSubCmd,
    S2cPlayerPkSync, S2cSkillModifierRecord,
};
pub use dialog::{
    C2sCommonInputNumber, C2sCommonInputString, C2sCountDownChoice, PlayerShowChatDialogView,
    S2cBattleReportSync, S2cCommonInputPrompt, S2cCountDownDialog, S2cDoScript, S2cUiNoticeSync,
};
pub use dispatcher::{
    split_s2c_tcp_frame, ClientPacket, DispatchStats, ProtocolDispatcher, S2cBurstSplit,
    ServerPacket,
};
pub use error::ProtocolError;
pub use game_login::{
    GameServerLoginRequest, GAME_LOGIN_BODY_SIZE, GAME_LOGIN_MAC_SIZE, GAME_LOGIN_OFFSET_MAC,
    GAME_LOGIN_OFFSET_PLAYER_INDEX, GAME_LOGIN_OFFSET_TOKEN, GAME_LOGIN_OPCODE,
};
pub use ib_shop::{
    IbShopWireComponent, S2cIbShopPageEntry, S2cIbShopPageSync, S2cIbShopSortEntry,
    S2cIbShopSortListSync, S2cOpenIbShopSync,
};
pub use item::{
    box_password_md5_hex, encode_box_password_slot, encode_item_lock_password_slot, C2sBaGuaSuit,
    C2sBoxOperation, C2sCatchLifeSkill, C2sCleanEnhance2Room, C2sCollectionOper,
    C2sComposeSilingMountBegin, C2sComposeSilingMountCancel, C2sDisassembleLeftPearl,
    C2sExchangeMoney, C2sIdentifyItem, C2sIdentifyLeftPearl, C2sItemBeset, C2sItemCompose,
    C2sItemEnhance2, C2sItemLockOp, C2sLingShiCompose, C2sPlayerBuyCmd, C2sPlayerMoveItem,
    C2sQuenchLeftPearl, C2sRepairItem, C2sSellItem, C2sSeparateItem, C2sStallBuy,
    C2sStallMarkPrice, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall,
    C2sStoneEpurate, C2sStuffEpurate, C2sSwordCollectorClean, C2sSwordCollectorUpgrade,
    C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem,
    C2sTradeReplyStart, C2sTradeStateChange, C2sUseItem, ItemGridCoord, S2cBagSilverSync,
    S2cBookPracticeSync, S2cBoxOperationSync, S2cExchangeMoney, S2cIdentifyItemSync,
    S2cItemCountSync, S2cItemDurabilitySync, S2cItemMoveRejected, S2cItemMoved, S2cItemRemove,
    S2cItemSessionReset, S2cItemSync, S2cLifeSkillLearnSync, S2cLifeSkillNotifySync,
    S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove, S2cLifeSkillSync, S2cLifeSkillUpdateSync,
    S2cOpenSaleSync, S2cOpenStoreBoxSync, S2cOpenUiSync, S2cQuickBarSync, S2cStallAdvSync,
    S2cStallRestoreSync, S2cStorageSilverSync, S2cSystemMessageId, S2cTradeApplySync,
    S2cTradeMoneySync, S2cTradeStartSync, S2cTradeStateSync, StallItemPrice,
};
pub use npc::{
    initial_doing_from_state_byte, C2sNpcCommandSync, C2sNpcImmedCommandSync, C2sNpcRequest,
    DecodedAttackCommand, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition,
    S2cCustomCampPairSync, S2cNpcBattleStateSync, S2cNpcCommandSync, S2cNpcCustomCampSync,
    S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPlayerSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos,
    S2cNpcTagValueSync, S2cNpcTongSync, S2cSyncWorld, WireAttackTarget,
};
pub use obj::{
    C2sObjStateRequest, S2cObjAddSync, S2cObjRemove, S2cObjSyncData, S2cObjSyncPayload,
    S2cObjSyncState,
};
pub use opcode::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, s2c_protocol_size, s2c_spec_for_opcode,
    validate_c2s_frame, validate_s2c_frame, C2sOpcode, PacketLengthSpec, S2cOpcode,
    G_N_S2C_PROTOCOL_SIZE,
};
pub use player::{
    AntiAddictionState, C2sGestConventionOperation, C2sGestConventionRankOp, C2sPlayerAddProperty,
    C2sSetMoodPhrase, C2sViewEquip, RoleSex, S2cAntiAddictionSync, S2cAttributeSetSync,
    S2cNpcNicknameSync, S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerCharmSync,
    S2cPlayerFactionSync, S2cPlayerNormalSync, S2cPlayerRebornSync, S2cPlayerSaveBlobSync,
};
pub use quest::{
    C2sRandomTaskCallBack, S2cGTaskNotify, S2cGTaskStateSync, S2cSubsystemDataSync,
    S2cSubsystemRecord, S2cSyncTaskValue, S2cTaskProgressPacked, S2cTaskProgressText,
};
pub use s2c_remaining::{
    S2cActiveOpaquePacket, S2cBinaryNoOp, S2cSpecialCaseFrame, S2cTimerStateSync, S2cUnusedNullSlot,
};
pub use social::{
    C2sActCdkGetAward, C2sActiveCode, C2sInteractiveApply, C2sInteractiveClean,
    C2sInteractiveReply, C2sMailOperation, C2sMasterPrentice, C2sNotify, C2sNotifyBig,
    C2sNotifyEnvelope, C2sNotifySubKind, C2sNotifySubOpcode, C2sOnNotifyString,
    C2sPlayerSelectResult, C2sTeamCmd, MasterPrenticeChild, MasterPrenticeMapEntry,
    MasterPrenticeNode, MasterPrenticePendingEntry, S2cFriendRelationGroup,
    S2cFriendRelationMember, S2cFriendRelationSync, S2cInteractiveCleanSync,
    S2cInteractiveFlagSync, S2cInteractiveRequest, S2cInteractiveResponse, S2cMailOperation,
    S2cMasterPrenticeSync, S2cNotifyBig, S2cPlayerShowChat, S2cServerGateMessageSync,
    S2cSystemMessageFormat2, S2cSystemMessageParam, S2cSystemMessageText, S2cTeamMemberPos,
    S2cTeamSnapshotMember, S2cTeamSync, S2cTeamSyncEvent, TeamSubCmd,
};
