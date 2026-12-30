use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;

use super::tong_types::{
    decode_tong_summary, encode_tong_summary, S2cTongBaseInfo, S2cTongEventEntry,
    S2cTongFullInitPayload, S2cTongMemberEntry, S2cTongSub25Payload, S2cTongSummaryPayload,
    TONG_ALL_EVENTS_LEN, TONG_ALL_EVENTS_MAX_COUNT, TONG_EVENT_ENTRY_LEN, TONG_EVENT_MSG_LEN,
    TONG_MEMBER_ENTRY_LEN,
};
use super::{
    check_exact_len, check_min_len, encode_empty_sub, encode_u32_sub, encode_u8_tcvn3,
    read_u16_tcvn3, read_u8_tcvn3, CHAR_NAME_LEN,
};

/// Server-to-client tong handler opcode (`S2C_NewTongHandler`, `0x62`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.2,
/// `docs/evidence/party-guild-screen-contract.md` §3.3–§3.4, and
/// `docs/evidence/guild-roster-and-board-contract.md` §1–§4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cNewTongHandler {
    ErrorNotice {
        op_code: u8,
        err_code: u16,
    },
    MemberList {
        rank_kind: u8,
        header_meta: [u8; 9],
        members: Vec<S2cTongMemberEntry>,
    },
    RuleText {
        metadata: [u8; 5],
        text: String,
    },
    PostNoticeText {
        header: [u8; 7],
        has_post: bool,
        post_meta: [u8; 4],
        text: String,
    },
    RelayListReady {
        list_kind: u8,
        list_id: u32,
    },
    KickAck {
        member_name: String,
    },
    LeaveAck,
    KickedNotice,
    RemovedSilent,
    RuleUpdated,
    NoticePosted,
    TongDeleted,
    ChatArrival {
        reserved: [u8; 4],
        sender: String,
        message: String,
    },
    BaseInfo(Box<S2cTongBaseInfo>),
    LevelUp {
        level: u32,
    },
    Population {
        population: u32,
    },
    Rank {
        rank: u8,
    },
    Cash {
        cash: u32,
    },
    MemberLiveness {
        member_name: String,
        liveness: u32,
    },
    AllEvents {
        entries: Vec<S2cTongEventEntry>,
    },
    NewEvent {
        timestamp_or_id: u32,
        message: String,
    },
    /// `0x0a` (`z_unpacked.exe 0x005a4400`, 39 B): approve/reject registration.
    ApproveRegister {
        result: u8,
        name: String,
    },
    /// `0x0e` (`z_unpacked.exe 0x005a45d0`, 38 B): guild master demise target.
    MasterDemise {
        name: String,
    },
    /// `0x18` (`z_unpacked.exe 0x005a48d0`, 6 B): duty agent removed.
    RemoveDutyAgent,
    /// `0x30` (`z_unpacked.exe 0x005a5530`, 14 B, CDC `0x66`): active totem state.
    Totem {
        totem_id: u32,
        totem_param: u32,
    },
    /// `0x36` (`z_unpacked.exe 0x005a5250`, 26 B): 5 totem material counters.
    TotemMaterial {
        materials: [u32; 5],
    },
    /// `0x0d` (`z_unpacked.exe 0x005a4110`, 42 B, CDC `0x60`/`0x28`).
    Sub0dNotice {
        param: u32,
        name: String,
    },
    /// `0x12` (`z_unpacked.exe 0x005a4690`, 6 B, CDC `0x58`).
    Sub12Notice,
    /// `0x14` (`z_unpacked.exe 0x005a4710`, 38 B).
    Sub14Name {
        name: String,
    },
    /// `0x17` (`z_unpacked.exe 0x005a4880`, 38 B).
    Sub17Title {
        title: String,
    },
    /// `0x1a` (`z_unpacked.exe 0x005a4990`, 42 B).
    Sub1aDutyTitle {
        duty_id: u32,
        title: String,
    },
    /// `0x1d` (`z_unpacked.exe 0x005a4d50`, 6 B).
    Sub1dClear,
    /// `0x20` (`z_unpacked.exe 0x005a4e40`, 38 B, CDC `0x60`/`0x28`).
    Sub20Name {
        name: String,
    },
    /// `0x24` (`z_unpacked.exe 0x005a4090`, 6 B, CDC `0x60`/`0x28`).
    Sub24Notice,
    /// `0x26` (`z_unpacked.exe 0x005a4f10`, 46 B, CDC `0x5a`).
    Sub26Notice {
        param1: u32,
        name: String,
        param2: u32,
    },
    /// `0x27` (`z_unpacked.exe 0x005a5a10`, 42 B, CDC `0x28`).
    Sub27Notice {
        name: String,
        param: u32,
    },
    /// `0x29` (`z_unpacked.exe 0x005a56e0`, 70 B, CDC `0x28`).
    Sub29Notice {
        name_a: String,
        name_b: String,
    },
    /// `0x2b` (`z_unpacked.exe 0x005a4a00`, 6 B, CDC `0x60`/`0x28`).
    Sub2bNotice,
    /// `0x2c` (`z_unpacked.exe 0x005a4aa0`, 6 B, CDC `0x60`/`0x28`).
    Sub2cNotice,
    /// `0x2d` (`z_unpacked.exe 0x005a4b50`, 41 B, CDC `0x65`).
    Sub2dNotice {
        name: String,
        flags: [u8; 3],
    },
    /// `0x33` (`z_unpacked.exe 0x005a53d0`, 10 B, CDC `0x69`).
    Sub33Notice {
        param: u32,
    },
    /// `0x02` (`z_unpacked.exe 0x005a3610`, `101 + count*44` B, CDC `0x28` ×2).
    Sub02TongSync(Box<S2cTongSummaryPayload>),
    /// `0x03` (`z_unpacked.exe 0x005a3740`, `146 + count*44` B).
    Sub03TongInit(Box<S2cTongFullInitPayload>),
    /// `0x09` (`z_unpacked.exe 0x005a3ed0`, `101 + count*44` B, CDC `0x28`).
    Sub09TongSync(Box<S2cTongSummaryPayload>),
    /// `0x10` (`z_unpacked.exe 0x005a41b0`, 51 B, CDC `0x60`/`0x28`).
    Sub10DutyUpdate {
        duty_entry: Box<[u8; 44]>,
        action: u8,
    },
    /// `0x19` (`z_unpacked.exe 0x005a4920`, 50 B).
    Sub19DutyEntry {
        duty_entry: Box<[u8; 44]>,
    },
    /// `0x1e` (`z_unpacked.exe 0x005a4da0`, 334 B).
    Sub1eData {
        param: u32,
        data: Box<[u8; 324]>,
    },
    /// `0x1f` (`z_unpacked.exe 0x005a4e10`, 238 B).
    Sub1fData {
        param: u32,
        data: Box<[u8; 228]>,
    },
    /// `0x25` (`z_unpacked.exe 0x005a5920`, `175 + count*32` B, CDC `0x59`).
    Sub25Info(Box<S2cTongSub25Payload>),
    /// Binary-verified no-ops (`0x04` `0x5a3960`, `0x13` `0x5a46b0`, `0x21` `0x5a4ed0`, `0x22` `0x5a4ef0`, `0x23` `0x5a3980`).
    BinaryNoOp {
        sub_cmd: u8,
        payload: Vec<u8>,
    },
    UnknownSub {
        sub_cmd: u8,
        payload: Vec<u8>,
    },
}

impl S2cNewTongHandler {
    pub const OPCODE: u8 = S2cOpcode::NewTongHandler as u8;
    pub const ERROR_NOTICE_SUB: u8 = 0x01;
    pub const MEMBER_LIST_SUB: u8 = 0x05;
    pub const RULE_TEXT_SUB: u8 = 0x06;
    pub const POST_NOTICE_TEXT_SUB: u8 = 0x07;
    pub const RELAY_LIST_READY_SUB: u8 = 0x08;
    pub const KICK_ACK_SUB: u8 = 0x0b;
    pub const LEAVE_ACK_SUB: u8 = 0x0c;
    pub const KICKED_NOTICE_SUB: u8 = 0x0f;
    pub const REMOVED_SILENT_SUB: u8 = 0x11;
    pub const RULE_UPDATED_SUB: u8 = 0x15;
    pub const NOTICE_POSTED_SUB: u8 = 0x16;
    pub const TONG_DELETED_SUB: u8 = 0x1b;
    pub const CHAT_ARRIVAL_SUB: u8 = 0x1c;
    pub const BASE_INFO_SUB: u8 = 0x28;
    pub const LEVEL_UP_SUB: u8 = 0x2a;
    pub const POPULATION_SUB: u8 = 0x2e;
    pub const RANK_SUB: u8 = 0x2f;
    pub const CASH_SUB: u8 = 0x31;
    pub const MEMBER_LIVENESS_SUB: u8 = 0x32;
    pub const ALL_EVENTS_SUB: u8 = 0x34;
    pub const NEW_EVENT_SUB: u8 = 0x35;
    pub const APPROVE_REGISTER_SUB: u8 = 0x0a;
    pub const MASTER_DEMISE_SUB: u8 = 0x0e;
    pub const REMOVE_DUTY_AGENT_SUB: u8 = 0x18;
    pub const TOTEM_SUB: u8 = 0x30;
    pub const TOTEM_MATERIAL_SUB: u8 = 0x36;
    pub const SUB_0D: u8 = 0x0d;
    pub const SUB_12: u8 = 0x12;
    pub const SUB_14: u8 = 0x14;
    pub const SUB_17: u8 = 0x17;
    pub const SUB_1A: u8 = 0x1a;
    pub const SUB_1D: u8 = 0x1d;
    pub const SUB_20: u8 = 0x20;
    pub const SUB_24: u8 = 0x24;
    pub const SUB_26: u8 = 0x26;
    pub const SUB_27: u8 = 0x27;
    pub const SUB_29: u8 = 0x29;
    pub const SUB_2B: u8 = 0x2b;
    pub const SUB_2C: u8 = 0x2c;
    pub const SUB_2D: u8 = 0x2d;
    pub const SUB_33: u8 = 0x33;
    pub const SUB_02: u8 = 0x02;
    pub const SUB_03: u8 = 0x03;
    pub const SUB_09: u8 = 0x09;
    pub const SUB_10: u8 = 0x10;
    pub const SUB_19: u8 = 0x19;
    pub const SUB_1E: u8 = 0x1e;
    pub const SUB_1F: u8 = 0x1f;
    pub const SUB_25: u8 = 0x25;
    pub const BINARY_NOOP_SUBS: [u8; 5] = [0x04, 0x13, 0x21, 0x22, 0x23];
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 8192;
}

impl GamePacket for S2cNewTongHandler {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNewTongHandler {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::BaseInfo(..)
            | Self::LevelUp { .. }
            | Self::Population { .. }
            | Self::Rank { .. }
            | Self::Cash { .. }
            | Self::Sub02TongSync(..)
            | Self::Sub09TongSync(..)
            | Self::Sub03TongInit(..)
            | Self::Sub25Info(..) => self.encode_base_and_info(writer),
            Self::MemberList { .. }
            | Self::KickAck { .. }
            | Self::LeaveAck
            | Self::KickedNotice
            | Self::RemovedSilent
            | Self::MemberLiveness { .. }
            | Self::ApproveRegister { .. }
            | Self::MasterDemise { .. }
            | Self::RemoveDutyAgent
            | Self::Sub14Name { .. }
            | Self::Sub17Title { .. }
            | Self::Sub20Name { .. }
            | Self::Sub1aDutyTitle { .. }
            | Self::Sub10DutyUpdate { .. }
            | Self::Sub19DutyEntry { .. } => self.encode_member_and_title(writer),
            Self::RuleText { .. }
            | Self::PostNoticeText { .. }
            | Self::RuleUpdated
            | Self::NoticePosted
            | Self::ChatArrival { .. }
            | Self::AllEvents { .. }
            | Self::NewEvent { .. } => self.encode_events_and_board(writer),
            Self::ErrorNotice { .. }
            | Self::RelayListReady { .. }
            | Self::TongDeleted
            | Self::Totem { .. }
            | Self::TotemMaterial { .. }
            | Self::Sub12Notice
            | Self::Sub1dClear
            | Self::Sub24Notice
            | Self::Sub2bNotice
            | Self::Sub2cNotice
            | Self::Sub33Notice { .. }
            | Self::Sub0dNotice { .. }
            | Self::Sub27Notice { .. }
            | Self::Sub26Notice { .. }
            | Self::Sub29Notice { .. }
            | Self::Sub2dNotice { .. }
            | Self::Sub1eData { .. }
            | Self::Sub1fData { .. } => self.encode_notices_and_data(writer),
            Self::BinaryNoOp { sub_cmd, payload } | Self::UnknownSub { sub_cmd, payload } => {
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    6 + payload.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
                Ok(())
            }
        }
    }
}

impl DecodePacket for S2cNewTongHandler {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            Self::BASE_INFO_SUB
            | Self::LEVEL_UP_SUB
            | Self::POPULATION_SUB
            | Self::RANK_SUB
            | Self::CASH_SUB
            | Self::SUB_02
            | Self::SUB_09
            | Self::SUB_03
            | Self::SUB_25 => Self::decode_base_and_info(reader, total_len, sub_cmd),
            Self::MEMBER_LIST_SUB
            | Self::KICK_ACK_SUB
            | Self::LEAVE_ACK_SUB
            | Self::KICKED_NOTICE_SUB
            | Self::REMOVED_SILENT_SUB
            | Self::MEMBER_LIVENESS_SUB
            | Self::APPROVE_REGISTER_SUB
            | Self::MASTER_DEMISE_SUB
            | Self::REMOVE_DUTY_AGENT_SUB
            | Self::SUB_14
            | Self::SUB_17
            | Self::SUB_20
            | Self::SUB_1A
            | Self::SUB_10
            | Self::SUB_19 => Self::decode_member_and_title(reader, total_len, sub_cmd),
            Self::RULE_TEXT_SUB
            | Self::POST_NOTICE_TEXT_SUB
            | Self::RULE_UPDATED_SUB
            | Self::NOTICE_POSTED_SUB
            | Self::CHAT_ARRIVAL_SUB
            | Self::ALL_EVENTS_SUB
            | Self::NEW_EVENT_SUB => Self::decode_events_and_board(reader, total_len, sub_cmd),
            Self::ERROR_NOTICE_SUB
            | Self::RELAY_LIST_READY_SUB
            | Self::TONG_DELETED_SUB
            | Self::TOTEM_SUB
            | Self::TOTEM_MATERIAL_SUB
            | Self::SUB_12
            | Self::SUB_1D
            | Self::SUB_24
            | Self::SUB_2B
            | Self::SUB_2C
            | Self::SUB_33
            | Self::SUB_0D
            | Self::SUB_27
            | Self::SUB_26
            | Self::SUB_29
            | Self::SUB_2D
            | Self::SUB_1E
            | Self::SUB_1F => Self::decode_notices_and_data(reader, total_len, sub_cmd),
            0x04 | 0x13 | 0x21 | 0x22 | 0x23 => Ok(Self::BinaryNoOp {
                sub_cmd,
                payload: reader.read_bytes(total_len - 6)?.to_vec(),
            }),
            _ => {
                let payload = reader.read_bytes(total_len - 6)?.to_vec();
                Ok(Self::UnknownSub { sub_cmd, payload })
            }
        }
    }
}

impl S2cNewTongHandler {
    fn encode_base_and_info(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::BaseInfo(info) => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 107, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::BASE_INFO_SUB);
                writer.write_fixed_tcvn3_str(&info.tong_name, CHAR_NAME_LEN);
                writer.write_fixed_tcvn3_str(&info.duty_title, CHAR_NAME_LEN);
                writer.write_u32_le(info.raw_metrics[0]);
                writer.write_u32_le(info.raw_metrics[1]);
                writer.write_u32_le(info.raw_metrics[2]);
                writer.write_u8(info.tong_flag);
                writer.write_u32_le(info.raw_metrics[3]);
                writer.write_u32_le(info.tong_figure);
                writer.write_u32_le(info.raw_metrics[4]);
                writer.write_u32_le(info.raw_metrics[5]);
                writer.write_u32_le(info.raw_metrics[6]);
                writer.write_u32_le(info.raw_metrics[7]);
            }
            Self::LevelUp { level } => encode_u32_sub(
                writer,
                Self::OPCODE,
                Self::LEVEL_UP_SUB,
                *level,
                Self::MAX_SIZE,
            )?,
            Self::Population { population } => encode_u32_sub(
                writer,
                Self::OPCODE,
                Self::POPULATION_SUB,
                *population,
                Self::MAX_SIZE,
            )?,
            Self::Rank { rank } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 7, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::RANK_SUB);
                writer.write_u8(*rank);
            }
            Self::Cash { cash } => {
                encode_u32_sub(writer, Self::OPCODE, Self::CASH_SUB, *cash, Self::MAX_SIZE)?
            }
            Self::Sub02TongSync(payload) => encode_tong_summary(writer, Self::SUB_02, payload)?,
            Self::Sub09TongSync(payload) => encode_tong_summary(writer, Self::SUB_09, payload)?,
            Self::Sub03TongInit(payload) => {
                let total_len = payload
                    .duties
                    .len()
                    .checked_mul(44)
                    .and_then(|n| n.checked_add(146))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                let count = u16::try_from(payload.duties.len()).map_err(|_| {
                    ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_SIZE,
                    }
                })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::SUB_03);
                writer.write_u8(payload.reason);
                for &val in &payload.header_triad {
                    writer.write_u32_le(val);
                }
                writer.write_fixed_array(payload.tong_info);
                writer.write_fixed_tcvn3_str(&payload.extra_name, CHAR_NAME_LEN);
                writer.write_u16_le(count);
                for duty in &payload.duties {
                    writer.write_fixed_array(*duty);
                }
            }
            Self::Sub25Info(payload) => {
                let total_len = payload
                    .entries
                    .len()
                    .checked_mul(CHAR_NAME_LEN)
                    .and_then(|n| n.checked_add(175))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                let count = u32::try_from(payload.entries.len()).map_err(|_| {
                    ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_SIZE,
                    }
                })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::SUB_25);
                writer.write_u32_le(payload.param);
                writer.write_fixed_tcvn3_str(&payload.text_a, 129);
                writer.write_fixed_tcvn3_str(&payload.text_b, CHAR_NAME_LEN);
                writer.write_u32_le(count);
                for entry in &payload.entries {
                    writer.write_fixed_tcvn3_str(entry, CHAR_NAME_LEN);
                }
            }
            _ => unreachable!("sub-opcode is routed by encode"),
        }
        Ok(())
    }

    fn decode_base_and_info(
        reader: &mut PacketReader<'_>,
        total_len: usize,
        sub_cmd: u8,
    ) -> Result<Self, ProtocolError> {
        match sub_cmd {
            Self::BASE_INFO_SUB => {
                check_exact_len(Self::OPCODE, 107, total_len)?;
                let tong_name = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let duty_title = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let f46 = reader.read_u32_le()?;
                let f4a = reader.read_u32_le()?;
                let f4e = reader.read_u32_le()?;
                let tong_flag = reader.read_u8()?;
                let f53 = reader.read_u32_le()?;
                let tong_figure = reader.read_u32_le()?;
                let f5b = reader.read_u32_le()?;
                let f5f = reader.read_u32_le()?;
                let f63 = reader.read_u32_le()?;
                let f67 = reader.read_u32_le()?;
                Ok(Self::BaseInfo(Box::new(S2cTongBaseInfo {
                    tong_name,
                    duty_title,
                    tong_flag,
                    tong_figure,
                    raw_metrics: [f46, f4a, f4e, f53, f5b, f5f, f63, f67],
                })))
            }
            Self::LEVEL_UP_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::LevelUp {
                    level: reader.read_u32_le()?,
                })
            }
            Self::POPULATION_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::Population {
                    population: reader.read_u32_le()?,
                })
            }
            Self::RANK_SUB => {
                check_exact_len(Self::OPCODE, 7, total_len)?;
                Ok(Self::Rank {
                    rank: reader.read_u8()?,
                })
            }
            Self::CASH_SUB => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::Cash {
                    cash: reader.read_u32_le()?,
                })
            }
            Self::SUB_02 => Ok(Self::Sub02TongSync(Box::new(decode_tong_summary(
                reader, total_len,
            )?))),
            Self::SUB_09 => Ok(Self::Sub09TongSync(Box::new(decode_tong_summary(
                reader, total_len,
            )?))),
            Self::SUB_03 => {
                check_min_len(Self::OPCODE, 146, total_len)?;
                let reason = reader.read_u8()?;
                let header_triad = [
                    reader.read_u32_le()?,
                    reader.read_u32_le()?,
                    reader.read_u32_le()?,
                ];
                let tong_info = reader.read_fixed_array::<93>()?;
                let extra_name = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let count = reader.read_u16_le()? as usize;
                let expected = count
                    .checked_mul(44)
                    .and_then(|n| n.checked_add(146))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                check_exact_len(Self::OPCODE, expected, total_len)?;
                let mut duties = Vec::with_capacity(count);
                for _ in 0..count {
                    duties.push(reader.read_fixed_array::<44>()?);
                }
                Ok(Self::Sub03TongInit(Box::new(S2cTongFullInitPayload {
                    reason,
                    header_triad,
                    tong_info,
                    extra_name,
                    duties,
                })))
            }
            Self::SUB_25 => {
                check_min_len(Self::OPCODE, 175, total_len)?;
                let param = reader.read_u32_le()?;
                let text_a = reader.read_fixed_tcvn3_str(129)?;
                let text_b = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let count = reader.read_u32_le()? as usize;
                let expected = count
                    .checked_mul(CHAR_NAME_LEN)
                    .and_then(|n| n.checked_add(175))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                check_exact_len(Self::OPCODE, expected, total_len)?;
                let mut entries = Vec::with_capacity(count);
                for _ in 0..count {
                    entries.push(reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?);
                }
                Ok(Self::Sub25Info(Box::new(S2cTongSub25Payload {
                    param,
                    text_a,
                    text_b,
                    entries,
                })))
            }
            _ => unreachable!("sub-opcode is routed by decode"),
        }
    }

    fn encode_member_and_title(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::MemberList {
                rank_kind,
                header_meta,
                members,
            } => {
                let total_len = members
                    .len()
                    .checked_mul(TONG_MEMBER_ENTRY_LEN)
                    .and_then(|n| n.checked_add(18))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                let count =
                    u16::try_from(members.len()).map_err(|_| ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_SIZE,
                    })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::MEMBER_LIST_SUB);
                writer.write_u8(*rank_kind);
                writer.write_fixed_array(*header_meta);
                writer.write_u16_le(count);
                for member in members {
                    writer.write_fixed_tcvn3_str(&member.name, CHAR_NAME_LEN);
                    writer.write_fixed_tcvn3_str(&member.title, CHAR_NAME_LEN);
                    writer.write_u8(member.sex_or_route);
                    writer.write_u8(u8::from(member.online));
                    writer.write_u8(member.level);
                    writer.write_u32_le(member.join_time);
                    writer.write_u32_le(member.weekly_liveness);
                    writer.write_u32_le(member.contribution);
                    writer.write_u32_le(member.salary_or_score);
                    writer.write_fixed_array(member.reserved);
                    writer.write_u32_le(member.last_logout_or_id);
                }
            }
            Self::KickAck { member_name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::KICK_ACK_SUB);
                writer.write_fixed_tcvn3_str(member_name, CHAR_NAME_LEN);
            }
            Self::LeaveAck => {
                encode_empty_sub(writer, Self::OPCODE, Self::LEAVE_ACK_SUB, Self::MAX_SIZE)?
            }
            Self::KickedNotice => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::KICKED_NOTICE_SUB,
                Self::MAX_SIZE,
            )?,
            Self::RemovedSilent => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::REMOVED_SILENT_SUB,
                Self::MAX_SIZE,
            )?,
            Self::MemberLiveness {
                member_name,
                liveness,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::MEMBER_LIVENESS_SUB);
                writer.write_fixed_tcvn3_str(member_name, CHAR_NAME_LEN);
                writer.write_u32_le(*liveness);
            }
            Self::ApproveRegister { result, name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 39, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::APPROVE_REGISTER_SUB);
                writer.write_u8(*result);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::MasterDemise { name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::MASTER_DEMISE_SUB);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::RemoveDutyAgent => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::REMOVE_DUTY_AGENT_SUB,
                Self::MAX_SIZE,
            )?,
            Self::Sub14Name { name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_14);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::Sub17Title { title } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_17);
                writer.write_fixed_tcvn3_str(title, CHAR_NAME_LEN);
            }
            Self::Sub20Name { name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_20);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::Sub1aDutyTitle { duty_id, title } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_1A);
                writer.write_u32_le(*duty_id);
                writer.write_fixed_tcvn3_str(title, CHAR_NAME_LEN);
            }
            Self::Sub10DutyUpdate { duty_entry, action } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 51, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_10);
                writer.write_fixed_array(**duty_entry);
                writer.write_u8(*action);
            }
            Self::Sub19DutyEntry { duty_entry } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 50, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_19);
                writer.write_fixed_array(**duty_entry);
            }
            _ => unreachable!("sub-opcode is routed by encode"),
        }
        Ok(())
    }

    fn decode_member_and_title(
        reader: &mut PacketReader<'_>,
        total_len: usize,
        sub_cmd: u8,
    ) -> Result<Self, ProtocolError> {
        match sub_cmd {
            Self::MEMBER_LIST_SUB => {
                check_min_len(Self::OPCODE, 18, total_len)?;
                let rank_kind = reader.read_u8()?;
                let header_meta = reader.read_fixed_array::<9>()?;
                let count = reader.read_u16_le()? as usize;
                let expected_len = count
                    .checked_mul(TONG_MEMBER_ENTRY_LEN)
                    .and_then(|n| n.checked_add(18))
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: Self::MAX_SIZE,
                    })?;
                check_exact_len(Self::OPCODE, expected_len, total_len)?;
                let mut members = Vec::with_capacity(count);
                for _ in 0..count {
                    members.push(S2cTongMemberEntry {
                        name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                        title: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                        sex_or_route: reader.read_u8()?,
                        online: reader.read_u8()? != 0,
                        level: reader.read_u8()?,
                        join_time: reader.read_u32_le()?,
                        weekly_liveness: reader.read_u32_le()?,
                        contribution: reader.read_u32_le()?,
                        salary_or_score: reader.read_u32_le()?,
                        reserved: reader.read_fixed_array::<8>()?,
                        last_logout_or_id: reader.read_u32_le()?,
                    });
                }
                Ok(Self::MemberList {
                    rank_kind,
                    header_meta,
                    members,
                })
            }
            Self::KICK_ACK_SUB => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::KickAck {
                    member_name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::LEAVE_ACK_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::LeaveAck)
            }
            Self::KICKED_NOTICE_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::KickedNotice)
            }
            Self::REMOVED_SILENT_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RemovedSilent)
            }
            Self::MEMBER_LIVENESS_SUB => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::MemberLiveness {
                    member_name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    liveness: reader.read_u32_le()?,
                })
            }
            Self::APPROVE_REGISTER_SUB => {
                check_exact_len(Self::OPCODE, 39, total_len)?;
                Ok(Self::ApproveRegister {
                    result: reader.read_u8()?,
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::MASTER_DEMISE_SUB => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::MasterDemise {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::REMOVE_DUTY_AGENT_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RemoveDutyAgent)
            }
            Self::SUB_14 => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::Sub14Name {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_17 => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::Sub17Title {
                    title: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_20 => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::Sub20Name {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_1A => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub1aDutyTitle {
                    duty_id: reader.read_u32_le()?,
                    title: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_10 => {
                check_exact_len(Self::OPCODE, 51, total_len)?;
                let duty_entry = Box::new(reader.read_fixed_array::<44>()?);
                let action = reader.read_u8()?;
                Ok(Self::Sub10DutyUpdate { duty_entry, action })
            }
            Self::SUB_19 => {
                check_exact_len(Self::OPCODE, 50, total_len)?;
                let duty_entry = Box::new(reader.read_fixed_array::<44>()?);
                Ok(Self::Sub19DutyEntry { duty_entry })
            }
            _ => unreachable!("sub-opcode is routed by decode"),
        }
    }

    fn encode_events_and_board(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::RuleText { metadata, text } => {
                let text_bytes = jx2_data::utf8_to_tcvn3(text);
                let len_plus_5 = text_bytes
                    .len()
                    .checked_add(5)
                    .and_then(|n| u16::try_from(n).ok())
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: 13 + text_bytes.len(),
                        max: Self::MAX_SIZE,
                    })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    13 + text_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::RULE_TEXT_SUB);
                writer.write_u16_le(len_plus_5);
                writer.write_fixed_array(*metadata);
                writer.write_bytes(&text_bytes);
            }
            Self::PostNoticeText {
                header,
                has_post,
                post_meta,
                text,
            } => {
                if !*has_post {
                    writer.write_s2c_variable_u32_header(Self::OPCODE, 14, Some(Self::MAX_SIZE))?;
                    writer.write_u8(Self::POST_NOTICE_TEXT_SUB);
                    writer.write_fixed_array(*header);
                    writer.write_u8(0);
                } else {
                    let text_bytes = encode_u8_tcvn3(text)?;
                    writer.write_s2c_variable_u32_header(
                        Self::OPCODE,
                        19 + text_bytes.len(),
                        Some(Self::MAX_SIZE),
                    )?;
                    writer.write_u8(Self::POST_NOTICE_TEXT_SUB);
                    writer.write_fixed_array(*header);
                    writer.write_u8(1);
                    writer.write_fixed_array(*post_meta);
                    writer.write_u8(text_bytes.len() as u8);
                    writer.write_bytes(&text_bytes);
                }
            }
            Self::RuleUpdated => {
                encode_empty_sub(writer, Self::OPCODE, Self::RULE_UPDATED_SUB, Self::MAX_SIZE)?
            }
            Self::NoticePosted => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::NOTICE_POSTED_SUB,
                Self::MAX_SIZE,
            )?,
            Self::ChatArrival {
                reserved,
                sender,
                message,
            } => {
                let msg_bytes = jx2_data::utf8_to_tcvn3(message);
                let msg_len =
                    u16::try_from(msg_bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
                        actual: 44 + msg_bytes.len(),
                        max: Self::MAX_SIZE,
                    })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    44 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::CHAT_ARRIVAL_SUB);
                writer.write_fixed_array(*reserved);
                writer.write_fixed_tcvn3_str(sender, CHAR_NAME_LEN);
                writer.write_u16_le(msg_len);
                writer.write_bytes(&msg_bytes);
            }
            Self::AllEvents { entries } => {
                if entries.len() > TONG_ALL_EVENTS_MAX_COUNT {
                    return Err(ProtocolError::InvalidField(
                        "S2cNewTongHandler::AllEvents entries count exceeds 20",
                    ));
                }
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    TONG_ALL_EVENTS_LEN,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(Self::ALL_EVENTS_SUB);
                writer.write_u32_le(entries.len() as u32);
                for entry in entries {
                    writer.write_u32_le(entry.timestamp_or_id);
                    writer.write_fixed_tcvn3_str(&entry.message, TONG_EVENT_MSG_LEN);
                }
                const ZERO_EVENT_SLOT: [u8; TONG_EVENT_ENTRY_LEN] = [0u8; TONG_EVENT_ENTRY_LEN];
                for _ in entries.len()..TONG_ALL_EVENTS_MAX_COUNT {
                    writer.write_bytes(&ZERO_EVENT_SLOT);
                }
            }
            Self::NewEvent {
                timestamp_or_id,
                message,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 266, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::NEW_EVENT_SUB);
                writer.write_u32_le(*timestamp_or_id);
                writer.write_fixed_tcvn3_str(message, TONG_EVENT_MSG_LEN);
            }
            _ => unreachable!("sub-opcode is routed by encode"),
        }
        Ok(())
    }

    fn decode_events_and_board(
        reader: &mut PacketReader<'_>,
        total_len: usize,
        sub_cmd: u8,
    ) -> Result<Self, ProtocolError> {
        match sub_cmd {
            Self::RULE_TEXT_SUB => {
                check_min_len(Self::OPCODE, 13, total_len)?;
                let len_plus_5 = reader.read_u16_le()?;
                if len_plus_5 < 5 {
                    return Err(ProtocolError::InvalidField(
                        "S2cNewTongHandler::RuleText len_plus_5 must be >= 5",
                    ));
                }
                let text_len = (len_plus_5 - 5) as usize;
                let metadata = reader.read_fixed_array::<5>()?;
                check_exact_len(Self::OPCODE, 13 + text_len, total_len)?;
                let text = reader.read_variable_tcvn3_str(text_len)?;
                Ok(Self::RuleText { metadata, text })
            }
            Self::POST_NOTICE_TEXT_SUB => {
                check_min_len(Self::OPCODE, 14, total_len)?;
                let header = reader.read_fixed_array::<7>()?;
                let has_post = reader.read_u8()? != 0;
                if !has_post {
                    check_exact_len(Self::OPCODE, 14, total_len)?;
                    Ok(Self::PostNoticeText {
                        header,
                        has_post: false,
                        post_meta: [0; 4],
                        text: String::new(),
                    })
                } else {
                    check_min_len(Self::OPCODE, 19, total_len)?;
                    let post_meta = reader.read_fixed_array::<4>()?;
                    let text = read_u8_tcvn3(reader, Self::OPCODE, 19, total_len)?;
                    Ok(Self::PostNoticeText {
                        header,
                        has_post: true,
                        post_meta,
                        text,
                    })
                }
            }
            Self::RULE_UPDATED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RuleUpdated)
            }
            Self::NOTICE_POSTED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::NoticePosted)
            }
            Self::CHAT_ARRIVAL_SUB => {
                check_min_len(Self::OPCODE, 44, total_len)?;
                let reserved = reader.read_fixed_array::<4>()?;
                let sender = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let message = read_u16_tcvn3(reader, Self::OPCODE, 44, total_len)?;
                Ok(Self::ChatArrival {
                    reserved,
                    sender,
                    message,
                })
            }
            Self::ALL_EVENTS_SUB => {
                check_exact_len(Self::OPCODE, TONG_ALL_EVENTS_LEN, total_len)?;
                let count = (reader.read_u32_le()? as usize).min(TONG_ALL_EVENTS_MAX_COUNT);
                let mut entries = Vec::with_capacity(count);
                for _ in 0..count {
                    entries.push(S2cTongEventEntry {
                        timestamp_or_id: reader.read_u32_le()?,
                        message: reader.read_fixed_tcvn3_str(TONG_EVENT_MSG_LEN)?,
                    });
                }
                let unused_bytes = (TONG_ALL_EVENTS_MAX_COUNT - count) * TONG_EVENT_ENTRY_LEN;
                reader.read_bytes(unused_bytes)?;
                Ok(Self::AllEvents { entries })
            }
            Self::NEW_EVENT_SUB => {
                check_exact_len(Self::OPCODE, 266, total_len)?;
                Ok(Self::NewEvent {
                    timestamp_or_id: reader.read_u32_le()?,
                    message: reader.read_fixed_tcvn3_str(TONG_EVENT_MSG_LEN)?,
                })
            }
            _ => unreachable!("sub-opcode is routed by decode"),
        }
    }

    fn encode_notices_and_data(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::ErrorNotice { op_code, err_code } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 9, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::ERROR_NOTICE_SUB);
                writer.write_u8(*op_code);
                writer.write_u16_le(*err_code);
            }
            Self::RelayListReady { list_kind, list_id } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 11, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::RELAY_LIST_READY_SUB);
                writer.write_u8(*list_kind);
                writer.write_u32_le(*list_id);
            }
            Self::TongDeleted => {
                encode_empty_sub(writer, Self::OPCODE, Self::TONG_DELETED_SUB, Self::MAX_SIZE)?
            }
            Self::Totem {
                totem_id,
                totem_param,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 14, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::TOTEM_SUB);
                writer.write_u32_le(*totem_id);
                writer.write_u32_le(*totem_param);
            }
            Self::TotemMaterial { materials } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 26, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::TOTEM_MATERIAL_SUB);
                for &val in materials {
                    writer.write_u32_le(val);
                }
            }
            Self::Sub12Notice => {
                encode_empty_sub(writer, Self::OPCODE, Self::SUB_12, Self::MAX_SIZE)?
            }
            Self::Sub1dClear => {
                encode_empty_sub(writer, Self::OPCODE, Self::SUB_1D, Self::MAX_SIZE)?
            }
            Self::Sub24Notice => {
                encode_empty_sub(writer, Self::OPCODE, Self::SUB_24, Self::MAX_SIZE)?
            }
            Self::Sub2bNotice => {
                encode_empty_sub(writer, Self::OPCODE, Self::SUB_2B, Self::MAX_SIZE)?
            }
            Self::Sub2cNotice => {
                encode_empty_sub(writer, Self::OPCODE, Self::SUB_2C, Self::MAX_SIZE)?
            }
            Self::Sub33Notice { param } => {
                encode_u32_sub(writer, Self::OPCODE, Self::SUB_33, *param, Self::MAX_SIZE)?
            }
            Self::Sub0dNotice { param, name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_0D);
                writer.write_u32_le(*param);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::Sub27Notice { name, param } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_27);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
                writer.write_u32_le(*param);
            }
            Self::Sub26Notice {
                param1,
                name,
                param2,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 46, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_26);
                writer.write_u32_le(*param1);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
                writer.write_u32_le(*param2);
            }
            Self::Sub29Notice { name_a, name_b } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 70, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_29);
                writer.write_fixed_tcvn3_str(name_a, CHAR_NAME_LEN);
                writer.write_fixed_tcvn3_str(name_b, CHAR_NAME_LEN);
            }
            Self::Sub2dNotice { name, flags } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 41, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_2D);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
                writer.write_fixed_array(*flags);
            }
            Self::Sub1eData { param, data } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 334, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_1E);
                writer.write_u32_le(*param);
                writer.write_fixed_array(**data);
            }
            Self::Sub1fData { param, data } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 238, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_1F);
                writer.write_u32_le(*param);
                writer.write_fixed_array(**data);
            }
            _ => unreachable!("sub-opcode is routed by encode"),
        }
        Ok(())
    }

    fn decode_notices_and_data(
        reader: &mut PacketReader<'_>,
        total_len: usize,
        sub_cmd: u8,
    ) -> Result<Self, ProtocolError> {
        match sub_cmd {
            Self::ERROR_NOTICE_SUB => {
                check_exact_len(Self::OPCODE, 9, total_len)?;
                Ok(Self::ErrorNotice {
                    op_code: reader.read_u8()?,
                    err_code: reader.read_u16_le()?,
                })
            }
            Self::RELAY_LIST_READY_SUB => {
                check_exact_len(Self::OPCODE, 11, total_len)?;
                Ok(Self::RelayListReady {
                    list_kind: reader.read_u8()?,
                    list_id: reader.read_u32_le()?,
                })
            }
            Self::TONG_DELETED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::TongDeleted)
            }
            Self::TOTEM_SUB => {
                check_exact_len(Self::OPCODE, 14, total_len)?;
                Ok(Self::Totem {
                    totem_id: reader.read_u32_le()?,
                    totem_param: reader.read_u32_le()?,
                })
            }
            Self::TOTEM_MATERIAL_SUB => {
                check_exact_len(Self::OPCODE, 26, total_len)?;
                Ok(Self::TotemMaterial {
                    materials: [
                        reader.read_u32_le()?,
                        reader.read_u32_le()?,
                        reader.read_u32_le()?,
                        reader.read_u32_le()?,
                        reader.read_u32_le()?,
                    ],
                })
            }
            Self::SUB_12 => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub12Notice)
            }
            Self::SUB_1D => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub1dClear)
            }
            Self::SUB_24 => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub24Notice)
            }
            Self::SUB_2B => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub2bNotice)
            }
            Self::SUB_2C => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub2cNotice)
            }
            Self::SUB_33 => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::Sub33Notice {
                    param: reader.read_u32_le()?,
                })
            }
            Self::SUB_0D => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub0dNotice {
                    param: reader.read_u32_le()?,
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_27 => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub27Notice {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    param: reader.read_u32_le()?,
                })
            }
            Self::SUB_26 => {
                check_exact_len(Self::OPCODE, 46, total_len)?;
                Ok(Self::Sub26Notice {
                    param1: reader.read_u32_le()?,
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    param2: reader.read_u32_le()?,
                })
            }
            Self::SUB_29 => {
                check_exact_len(Self::OPCODE, 70, total_len)?;
                Ok(Self::Sub29Notice {
                    name_a: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    name_b: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_2D => {
                check_exact_len(Self::OPCODE, 41, total_len)?;
                Ok(Self::Sub2dNotice {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    flags: reader.read_fixed_array::<3>()?,
                })
            }
            Self::SUB_1E => {
                check_exact_len(Self::OPCODE, 334, total_len)?;
                let param = reader.read_u32_le()?;
                let data = Box::new(reader.read_fixed_array::<324>()?);
                Ok(Self::Sub1eData { param, data })
            }
            Self::SUB_1F => {
                check_exact_len(Self::OPCODE, 238, total_len)?;
                let param = reader.read_u32_le()?;
                let data = Box::new(reader.read_fixed_array::<228>()?);
                Ok(Self::Sub1fData { param, data })
            }
            _ => unreachable!("sub-opcode is routed by decode"),
        }
    }
}
