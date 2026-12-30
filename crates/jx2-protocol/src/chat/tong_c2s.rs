use crate::codec::{
    read_c2s_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::C2sOpcode;

use super::tong_types::{
    decode_tong_entries, encode_tong_entries, C2sTongCreatePayload, C2sTongSub0bPayload,
    C2sTongSub1cPayload, TONG_CHAT_MAX_MSG_LEN, TONG_CHAT_MAX_SUB_CHANNEL,
};
use super::{
    check_exact_len, check_min_len, encode_empty_sub, encode_u16_tcvn3_sub, read_u16_tcvn3,
    CHAR_NAME_LEN,
};

/// Client-to-server tong chat send (`C2S_NewTongHandler` `0x48` sub `0x12`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongChatSend {
    pub sub_channel: u32,
    pub message: String,
}

impl C2sTongChatSend {
    pub const OPCODE: u8 = C2sOpcode::NewTongHandler as u8;
    pub const SUB_OPCODE: u8 = 0x12;
    pub const MIN_SIZE: usize = 12;
    pub const MAX_SIZE: usize = 65536;
}

impl GamePacket for C2sTongChatSend {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTongChatSend {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.sub_channel > TONG_CHAT_MAX_SUB_CHANNEL {
            return Err(ProtocolError::InvalidField(
                "C2sTongChatSend sub_channel must be <= 6",
            ));
        }
        let msg_bytes = jx2_data::utf8_to_tcvn3(&self.message);
        if msg_bytes.len() > TONG_CHAT_MAX_MSG_LEN {
            return Err(ProtocolError::PacketTooLarge {
                actual: msg_bytes.len(),
                max: TONG_CHAT_MAX_MSG_LEN,
            });
        }
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            12 + msg_bytes.len(),
            Some(Self::MAX_SIZE),
        )?;
        writer.write_u8(Self::SUB_OPCODE);
        writer.write_u32_le(self.sub_channel);
        writer.write_u16_le(msg_bytes.len() as u16);
        writer.write_bytes(&msg_bytes);
        Ok(())
    }
}

impl DecodePacket for C2sTongChatSend {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len =
            read_c2s_variable_u32_header(reader, Self::OPCODE, Self::MIN_SIZE, Self::MAX_SIZE)?;
        let sub_cmd = reader.read_u8()?;
        if sub_cmd != Self::SUB_OPCODE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: sub_cmd,
            });
        }
        let sub_channel = reader.read_u32_le()?;
        if sub_channel > TONG_CHAT_MAX_SUB_CHANNEL {
            return Err(ProtocolError::InvalidField(
                "C2sTongChatSend sub_channel must be <= 6",
            ));
        }
        let msg_len = reader.read_u16_le()? as usize;
        if msg_len > TONG_CHAT_MAX_MSG_LEN {
            return Err(ProtocolError::PacketTooLarge {
                actual: msg_len,
                max: TONG_CHAT_MAX_MSG_LEN,
            });
        }
        check_exact_len(Self::OPCODE, 12 + msg_len, total_len)?;
        let message = reader.read_variable_tcvn3_str(msg_len)?;
        Ok(Self {
            sub_channel,
            message,
        })
    }
}

/// Client-to-server guild handler actions and read queries (`C2S_NewTongHandler`, `0x48`).
///
/// Covers guild actions and read queries alongside `C2sTongChatSend` (`0x12`).
/// See `docs/evidence/party-guild-screen-contract.md` §3.4 and
/// `docs/evidence/guild-roster-and-board-contract.md` §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sNewTongHandler {
    QueryMemberList {
        rank_kind: u8,
        start_index: u16,
        count: u16,
    },
    QueryRule,
    QueryNotice,
    FetchRelayList {
        list_kind: u8,
        list_id: u32,
    },
    KickMember {
        member_name: String,
    },
    LeaveGuild,
    UpdateRule {
        text: String,
    },
    PostNotice {
        text: String,
    },
    RefreshBaseInfo,
    QueryAllEvents,
    CreateTong(Box<C2sTongCreatePayload>),
    QueryTongInfoList {
        param1: u16,
        param2: u16,
    },
    ApplyAddTong {
        param: u32,
    },
    AgreeAddTong {
        param1: u32,
        param2: u32,
    },
    AppointMember(Box<C2sTongSub0bPayload>),
    MasterDemise {
        target_name: String,
        param: u32,
    },
    SetDutyAgent {
        target_name: String,
        param: u32,
    },
    RemoveDutyAgent,
    DismissTong,
    QueryBaseByHash {
        tong_hash: u32,
    },
    PutResToTong {
        entries: Vec<(u8, u32)>,
    },
    GetResFromTong {
        entries: Vec<(u8, u32)>,
    },
    TransResTongToCity {
        entries: Vec<(u8, u32)>,
    },
    TransResCityToTong {
        entries: Vec<(u8, u32)>,
    },
    QueryCompList {
        flag: u8,
        param: u32,
    },
    QueryCityList {
        param1: u16,
        param2: u16,
    },
    ViewTongInfo {
        param: u32,
    },
    ModifyMemberTitle(Box<C2sTongSub1cPayload>),
    QueryTotemMaterial,
    TotemButtonClick {
        param: u32,
    },
}

impl C2sNewTongHandler {
    pub const OPCODE: u8 = C2sOpcode::NewTongHandler as u8;
    pub const CREATE_TONG_SUB: u8 = 0x01;
    pub const QUERY_TONG_INFO_LIST_SUB: u8 = 0x02;
    pub const QUERY_MEMBER_LIST_SUB: u8 = 0x03;
    pub const QUERY_RULE_SUB: u8 = 0x04;
    pub const QUERY_NOTICE_SUB: u8 = 0x05;
    pub const FETCH_RELAY_LIST_SUB: u8 = 0x06;
    pub const APPLY_ADD_TONG_SUB: u8 = 0x07;
    pub const AGREE_ADD_TONG_SUB: u8 = 0x08;
    pub const KICK_MEMBER_SUB: u8 = 0x09;
    pub const LEAVE_GUILD_SUB: u8 = 0x0a;
    pub const APPOINT_MEMBER_SUB: u8 = 0x0b;
    pub const MASTER_DEMISE_SUB: u8 = 0x0c;
    pub const UPDATE_RULE_SUB: u8 = 0x0d;
    pub const POST_NOTICE_SUB: u8 = 0x0e;
    pub const SET_DUTY_AGENT_SUB: u8 = 0x0f;
    pub const REMOVE_DUTY_AGENT_SUB: u8 = 0x10;
    pub const DISMISS_TONG_SUB: u8 = 0x11;
    pub const QUERY_BASE_BY_HASH_SUB: u8 = 0x13;
    pub const PUT_RES_TO_TONG_SUB: u8 = 0x14;
    pub const GET_RES_FROM_TONG_SUB: u8 = 0x15;
    pub const TRANS_RES_TONG_TO_CITY_SUB: u8 = 0x16;
    pub const TRANS_RES_CITY_TO_TONG_SUB: u8 = 0x17;
    pub const QUERY_COMP_LIST_SUB: u8 = 0x18;
    pub const QUERY_CITY_LIST_SUB: u8 = 0x19;
    pub const VIEW_TONG_INFO_SUB: u8 = 0x1a;
    pub const REFRESH_BASE_INFO_SUB: u8 = 0x1b;
    pub const MODIFY_MEMBER_TITLE_SUB: u8 = 0x1c;
    pub const QUERY_ALL_EVENTS_SUB: u8 = 0x1d;
    pub const QUERY_TOTEM_MATERIAL_SUB: u8 = 0x1e;
    pub const TOTEM_BUTTON_CLICK_SUB: u8 = 0x1f;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 65536;
}

impl GamePacket for C2sNewTongHandler {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNewTongHandler {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::QueryMemberList {
                rank_kind,
                start_index,
                count,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 12, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::QUERY_MEMBER_LIST_SUB);
                writer.write_u8(*rank_kind);
                writer.write_u8(0);
                writer.write_u16_le(*start_index);
                writer.write_u16_le(*count);
                Ok(())
            }
            Self::QueryRule => {
                encode_empty_sub(writer, Self::OPCODE, Self::QUERY_RULE_SUB, Self::MAX_SIZE)
            }
            Self::QueryNotice => {
                encode_empty_sub(writer, Self::OPCODE, Self::QUERY_NOTICE_SUB, Self::MAX_SIZE)
            }
            Self::FetchRelayList { list_kind, list_id } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 11, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::FETCH_RELAY_LIST_SUB);
                writer.write_u8(*list_kind);
                writer.write_u32_le(*list_id);
                Ok(())
            }
            Self::KickMember { member_name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::KICK_MEMBER_SUB);
                writer.write_fixed_tcvn3_str(member_name, CHAR_NAME_LEN);
                Ok(())
            }
            Self::LeaveGuild => {
                encode_empty_sub(writer, Self::OPCODE, Self::LEAVE_GUILD_SUB, Self::MAX_SIZE)
            }
            Self::UpdateRule { text } => encode_u16_tcvn3_sub(
                writer,
                Self::OPCODE,
                Self::UPDATE_RULE_SUB,
                text,
                Self::MAX_SIZE,
            ),
            Self::PostNotice { text } => encode_u16_tcvn3_sub(
                writer,
                Self::OPCODE,
                Self::POST_NOTICE_SUB,
                text,
                Self::MAX_SIZE,
            ),
            Self::RefreshBaseInfo => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::REFRESH_BASE_INFO_SUB,
                Self::MAX_SIZE,
            ),
            Self::QueryAllEvents => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::QUERY_ALL_EVENTS_SUB,
                Self::MAX_SIZE,
            ),
            Self::CreateTong(payload) => {
                write_tong_c2s_header(writer, Self::CREATE_TONG_SUB, 199)?;
                writer.write_fixed_tcvn3_str(&payload.tong_name, 32);
                writer.write_fixed_tcvn3_str(&payload.faction_or_title, 32);
                writer.write_fixed_tcvn3_str(&payload.declaration, 129);
                Ok(())
            }
            Self::QueryTongInfoList { param1, param2 } => {
                write_tong_c2s_header(writer, Self::QUERY_TONG_INFO_LIST_SUB, 10)?;
                writer.write_u16_le(*param1);
                writer.write_u16_le(*param2);
                Ok(())
            }
            Self::ApplyAddTong { param } => {
                write_tong_c2s_header(writer, Self::APPLY_ADD_TONG_SUB, 10)?;
                writer.write_u32_le(*param);
                Ok(())
            }
            Self::AgreeAddTong { param1, param2 } => {
                write_tong_c2s_header(writer, Self::AGREE_ADD_TONG_SUB, 14)?;
                writer.write_u32_le(*param1);
                writer.write_u32_le(*param2);
                Ok(())
            }
            Self::AppointMember(payload) => {
                write_tong_c2s_header(writer, Self::APPOINT_MEMBER_SUB, 150)?;
                writer.write_fixed_tcvn3_str(&payload.name_a, 32);
                writer.write_fixed_tcvn3_str(&payload.name_b, 32);
                writer.write_fixed_tcvn3_str(&payload.str_a, 32);
                writer.write_fixed_tcvn3_str(&payload.str_b, 32);
                writer.write_u32_le(payload.param1);
                writer.write_u32_le(payload.param2);
                writer.write_u32_le(payload.param3);
                writer.write_u32_le(payload.param4);
                Ok(())
            }
            Self::MasterDemise { target_name, param } => {
                write_tong_c2s_header(writer, Self::MASTER_DEMISE_SUB, 42)?;
                writer.write_fixed_tcvn3_str(target_name, 32);
                writer.write_u32_le(*param);
                Ok(())
            }
            Self::SetDutyAgent { target_name, param } => {
                write_tong_c2s_header(writer, Self::SET_DUTY_AGENT_SUB, 42)?;
                writer.write_fixed_tcvn3_str(target_name, 32);
                writer.write_u32_le(*param);
                Ok(())
            }
            Self::RemoveDutyAgent => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::REMOVE_DUTY_AGENT_SUB,
                Self::MAX_SIZE,
            ),
            Self::DismissTong => {
                encode_empty_sub(writer, Self::OPCODE, Self::DISMISS_TONG_SUB, Self::MAX_SIZE)
            }
            Self::QueryBaseByHash { tong_hash } => {
                write_tong_c2s_header(writer, Self::QUERY_BASE_BY_HASH_SUB, 10)?;
                writer.write_u32_le(*tong_hash);
                Ok(())
            }
            Self::PutResToTong { entries } => {
                encode_tong_entries(writer, Self::PUT_RES_TO_TONG_SUB, entries)
            }
            Self::GetResFromTong { entries } => {
                encode_tong_entries(writer, Self::GET_RES_FROM_TONG_SUB, entries)
            }
            Self::TransResTongToCity { entries } => {
                encode_tong_entries(writer, Self::TRANS_RES_TONG_TO_CITY_SUB, entries)
            }
            Self::TransResCityToTong { entries } => {
                encode_tong_entries(writer, Self::TRANS_RES_CITY_TO_TONG_SUB, entries)
            }
            Self::QueryCompList { flag, param } => {
                write_tong_c2s_header(writer, Self::QUERY_COMP_LIST_SUB, 11)?;
                writer.write_u8(*flag);
                writer.write_u32_le(*param);
                Ok(())
            }
            Self::QueryCityList { param1, param2 } => {
                write_tong_c2s_header(writer, Self::QUERY_CITY_LIST_SUB, 10)?;
                writer.write_u16_le(*param1);
                writer.write_u16_le(*param2);
                Ok(())
            }
            Self::ViewTongInfo { param } => {
                write_tong_c2s_header(writer, Self::VIEW_TONG_INFO_SUB, 10)?;
                writer.write_u32_le(*param);
                Ok(())
            }
            Self::ModifyMemberTitle(payload) => {
                write_tong_c2s_header(writer, Self::MODIFY_MEMBER_TITLE_SUB, 78)?;
                writer.write_fixed_tcvn3_str(&payload.str_a, 32);
                writer.write_fixed_tcvn3_str(&payload.str_b, 32);
                writer.write_u32_le(payload.param1);
                writer.write_u32_le(payload.param2);
                Ok(())
            }
            Self::QueryTotemMaterial => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::QUERY_TOTEM_MATERIAL_SUB,
                Self::MAX_SIZE,
            ),
            Self::TotemButtonClick { param } => {
                write_tong_c2s_header(writer, Self::TOTEM_BUTTON_CLICK_SUB, 10)?;
                writer.write_u32_le(*param);
                Ok(())
            }
        }
    }
}

impl DecodePacket for C2sNewTongHandler {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len =
            read_c2s_variable_u32_header(reader, Self::OPCODE, Self::MIN_SIZE, Self::MAX_SIZE)?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            Self::QUERY_MEMBER_LIST_SUB => {
                check_exact_len(Self::OPCODE, 12, total_len)?;
                let rank_kind = reader.read_u8()?;
                let _reserved = reader.read_u8()?;
                let start_index = reader.read_u16_le()?;
                let count = reader.read_u16_le()?;
                Ok(Self::QueryMemberList {
                    rank_kind,
                    start_index,
                    count,
                })
            }
            Self::QUERY_RULE_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::QueryRule)
            }
            Self::QUERY_NOTICE_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::QueryNotice)
            }
            Self::FETCH_RELAY_LIST_SUB => {
                check_exact_len(Self::OPCODE, 11, total_len)?;
                Ok(Self::FetchRelayList {
                    list_kind: reader.read_u8()?,
                    list_id: reader.read_u32_le()?,
                })
            }
            Self::KICK_MEMBER_SUB => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::KickMember {
                    member_name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::LEAVE_GUILD_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::LeaveGuild)
            }
            Self::UPDATE_RULE_SUB => {
                check_min_len(Self::OPCODE, 8, total_len)?;
                Ok(Self::UpdateRule {
                    text: read_u16_tcvn3(reader, Self::OPCODE, 8, total_len)?,
                })
            }
            Self::POST_NOTICE_SUB => {
                check_min_len(Self::OPCODE, 8, total_len)?;
                Ok(Self::PostNotice {
                    text: read_u16_tcvn3(reader, Self::OPCODE, 8, total_len)?,
                })
            }
            Self::REFRESH_BASE_INFO_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RefreshBaseInfo)
            }
            Self::QUERY_ALL_EVENTS_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::QueryAllEvents)
            }
            Self::CREATE_TONG_SUB => {
                check_exact_len(Self::OPCODE, 199, total_len)?;
                Ok(Self::CreateTong(Box::new(C2sTongCreatePayload {
                    tong_name: reader.read_fixed_tcvn3_str(32)?,
                    faction_or_title: reader.read_fixed_tcvn3_str(32)?,
                    declaration: reader.read_fixed_tcvn3_str(129)?,
                })))
            }
            Self::QUERY_TONG_INFO_LIST_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::QueryTongInfoList {
                    param1: reader.read_u16_le()?,
                    param2: reader.read_u16_le()?,
                })
            }
            Self::APPLY_ADD_TONG_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::ApplyAddTong {
                    param: reader.read_u32_le()?,
                })
            }
            Self::AGREE_ADD_TONG_SUB => {
                check_exact_len(Self::OPCODE, 14, total_len)?;
                Ok(Self::AgreeAddTong {
                    param1: reader.read_u32_le()?,
                    param2: reader.read_u32_le()?,
                })
            }
            Self::APPOINT_MEMBER_SUB => {
                check_exact_len(Self::OPCODE, 150, total_len)?;
                Ok(Self::AppointMember(Box::new(C2sTongSub0bPayload {
                    name_a: reader.read_fixed_tcvn3_str(32)?,
                    name_b: reader.read_fixed_tcvn3_str(32)?,
                    str_a: reader.read_fixed_tcvn3_str(32)?,
                    str_b: reader.read_fixed_tcvn3_str(32)?,
                    param1: reader.read_u32_le()?,
                    param2: reader.read_u32_le()?,
                    param3: reader.read_u32_le()?,
                    param4: reader.read_u32_le()?,
                })))
            }
            Self::MASTER_DEMISE_SUB => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::MasterDemise {
                    target_name: reader.read_fixed_tcvn3_str(32)?,
                    param: reader.read_u32_le()?,
                })
            }
            Self::SET_DUTY_AGENT_SUB => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::SetDutyAgent {
                    target_name: reader.read_fixed_tcvn3_str(32)?,
                    param: reader.read_u32_le()?,
                })
            }
            Self::REMOVE_DUTY_AGENT_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RemoveDutyAgent)
            }
            Self::DISMISS_TONG_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::DismissTong)
            }
            Self::QUERY_BASE_BY_HASH_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::QueryBaseByHash {
                    tong_hash: reader.read_u32_le()?,
                })
            }
            Self::PUT_RES_TO_TONG_SUB => Ok(Self::PutResToTong {
                entries: decode_tong_entries(reader, total_len)?,
            }),
            Self::GET_RES_FROM_TONG_SUB => Ok(Self::GetResFromTong {
                entries: decode_tong_entries(reader, total_len)?,
            }),
            Self::TRANS_RES_TONG_TO_CITY_SUB => Ok(Self::TransResTongToCity {
                entries: decode_tong_entries(reader, total_len)?,
            }),
            Self::TRANS_RES_CITY_TO_TONG_SUB => Ok(Self::TransResCityToTong {
                entries: decode_tong_entries(reader, total_len)?,
            }),
            Self::QUERY_COMP_LIST_SUB => {
                check_exact_len(Self::OPCODE, 11, total_len)?;
                Ok(Self::QueryCompList {
                    flag: reader.read_u8()?,
                    param: reader.read_u32_le()?,
                })
            }
            Self::QUERY_CITY_LIST_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::QueryCityList {
                    param1: reader.read_u16_le()?,
                    param2: reader.read_u16_le()?,
                })
            }
            Self::VIEW_TONG_INFO_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::ViewTongInfo {
                    param: reader.read_u32_le()?,
                })
            }
            Self::MODIFY_MEMBER_TITLE_SUB => {
                check_exact_len(Self::OPCODE, 78, total_len)?;
                Ok(Self::ModifyMemberTitle(Box::new(C2sTongSub1cPayload {
                    str_a: reader.read_fixed_tcvn3_str(32)?,
                    str_b: reader.read_fixed_tcvn3_str(32)?,
                    param1: reader.read_u32_le()?,
                    param2: reader.read_u32_le()?,
                })))
            }
            Self::QUERY_TOTEM_MATERIAL_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::QueryTotemMaterial)
            }
            Self::TOTEM_BUTTON_CLICK_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::TotemButtonClick {
                    param: reader.read_u32_le()?,
                })
            }
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: invalid,
            }),
        }
    }
}

pub(super) fn write_tong_c2s_header(
    writer: &mut PacketWriter,
    sub_opcode: u8,
    total_len: usize,
) -> Result<(), ProtocolError> {
    writer.write_s2c_variable_u32_header(
        C2sNewTongHandler::OPCODE,
        total_len,
        Some(C2sNewTongHandler::MAX_SIZE),
    )?;
    writer.write_u8(sub_opcode);
    Ok(())
}
