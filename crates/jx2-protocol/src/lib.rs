//! # Crate `jx2-protocol`
//!
//! Tầng giao thức nhị phân của Võ Lâm Truyền Kỳ 2 Client (phiên bản 2021).
//! Module cung cấp bảng Opcode hoàn chỉnh (`C2sOpcode`, `S2cOpcode`),
//! quy tắc xác thực kích thước gói tin (`PacketLengthSpec`, `g_nProtocolSize` framing validator)
//! và các cấu trúc dữ liệu gói tin `#pragma pack(1)`.

pub mod codec;
pub mod combat;
pub mod dispatcher;
pub mod error;
pub mod item;
pub mod npc;
pub mod opcode;
pub mod player;
pub mod social;

pub use codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
pub use combat::{C2sPkCommand, C2sSetQuickBar, S2cObjAddSync, S2cSkillExpSync, S2cSkillLevelSync};
pub use dispatcher::{ClientPacket, DispatchStats, ProtocolDispatcher, ServerPacket};
pub use error::ProtocolError;
pub use item::{
    C2sPlayerBuyCmd, C2sPlayerMoveItem, C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem,
    C2sTradeMoneySync, C2sTradePutItem, C2sTradeReplyStart, C2sTradeStateChange, ItemGridCoord,
    S2cItemSync, S2cOpenSaleBoxSync, S2cPlayerMoveItemSync,
};
pub use npc::{
    C2sNpcCommandSync, C2sNpcImmedCommandSync, NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync,
    S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos,
};
pub use opcode::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, validate_c2s_frame, validate_s2c_frame,
    C2sOpcode, PacketLengthSpec, S2cOpcode,
};
pub use player::{
    decode_sex_and_series, encode_sex_and_series, C2sPlayerAddProperty, FiveElementsSeries,
    RoleSex, S2cCurPlayerSync, S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerNormalSync,
};
pub use social::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sPlayerSelectResult, C2sTeamCmd, S2cPlayerShowChat,
    S2cTeamSync, TeamSubCmd,
};

