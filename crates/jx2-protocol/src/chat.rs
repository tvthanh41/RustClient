use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

const CHAT_RESERVED_SENTINEL: u32 = 0xffff_ffff;
const CHAR_NAME_LEN: usize = 32;
const DYN_CHANNEL_NAME_LEN: usize = 256;
const TONG_EVENT_MSG_LEN: usize = 256;
const TONG_MEMBER_ENTRY_LEN: usize = 95;
const TONG_EVENT_ENTRY_LEN: usize = 4 + TONG_EVENT_MSG_LEN;
const TONG_ALL_EVENTS_MAX_COUNT: usize = 20;
const TONG_ALL_EVENTS_LEN: usize = 10 + TONG_ALL_EVENTS_MAX_COUNT * TONG_EVENT_ENTRY_LEN;
const TONG_CHAT_MAX_MSG_LEN: usize = 64;
const TONG_CHAT_MAX_SUB_CHANNEL: u32 = 6;

fn check_exact_len(opcode: u8, expected: usize, actual: usize) -> Result<(), ProtocolError> {
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}

fn check_min_len(opcode: u8, min: usize, actual: usize) -> Result<(), ProtocolError> {
    if actual < min {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected: min,
            actual,
        });
    }
    Ok(())
}

fn encode_u8_tcvn3(text: &str) -> Result<Vec<u8>, ProtocolError> {
    let bytes = jx2_data::utf8_to_tcvn3(text);
    if bytes.len() > u8::MAX as usize {
        return Err(ProtocolError::PacketTooLarge {
            actual: bytes.len(),
            max: u8::MAX as usize,
        });
    }
    Ok(bytes)
}

fn read_u8_tcvn3(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    header_len: usize,
    total_len: usize,
) -> Result<String, ProtocolError> {
    let msg_len = reader.read_u8()? as usize;
    check_exact_len(opcode, header_len + msg_len, total_len)?;
    reader.read_variable_tcvn3_str(msg_len)
}

fn read_u16_tcvn3(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    header_len: usize,
    total_len: usize,
) -> Result<String, ProtocolError> {
    let msg_len = reader.read_u16_le()? as usize;
    check_exact_len(opcode, header_len + msg_len, total_len)?;
    reader.read_variable_tcvn3_str(msg_len)
}

fn encode_empty_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    max_size: usize,
) -> Result<(), ProtocolError> {
    writer.write_s2c_variable_u32_header(opcode, 6, Some(max_size))?;
    writer.write_u8(sub_cmd);
    Ok(())
}

fn encode_u32_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    value: u32,
    max_size: usize,
) -> Result<(), ProtocolError> {
    writer.write_s2c_variable_u32_header(opcode, 10, Some(max_size))?;
    writer.write_u8(sub_cmd);
    writer.write_u32_le(value);
    Ok(())
}

fn encode_u16_tcvn3_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    text: &str,
    max_size: usize,
) -> Result<(), ProtocolError> {
    let text_bytes = jx2_data::utf8_to_tcvn3(text);
    let text_len = u16::try_from(text_bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
        actual: 8 + text_bytes.len(),
        max: max_size,
    })?;
    writer.write_s2c_variable_u32_header(opcode, 8 + text_bytes.len(), Some(max_size))?;
    writer.write_u8(sub_cmd);
    writer.write_u16_le(text_len);
    writer.write_bytes(&text_bytes);
    Ok(())
}

/// Primary server-to-client chat opcode (`S2C_ChatChannel`, `0x3d`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cChatChannel {
    NotifyChannelId {
        channel_name: String,
        channel_id: u32,
        cost: u8,
        flag: u8,
    },
    Whisper {
        sender: String,
        message: String,
    },
    ChannelMessage {
        sender: String,
        channel_id: u32,
        message: String,
    },
    WhisperReceipt {
        status: u8,
        target: String,
        message: String,
    },
    ChannelReceipt {
        status: u8,
        channel_id: u32,
        message: String,
    },
    OfflineForwardStatus {
        mode: u8,
        target: String,
    },
    UnknownSub {
        sub_cmd: u8,
        payload: Vec<u8>,
    },
}

impl S2cChatChannel {
    pub const OPCODE: u8 = S2cOpcode::ChatChannel as u8;
    pub const MIN_SIZE: usize = 9;
    pub const MAX_SIZE: usize = 4096;
}

impl GamePacket for S2cChatChannel {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cChatChannel {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::NotifyChannelId {
                channel_name,
                channel_id,
                cost,
                flag,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 44, Some(Self::MAX_SIZE))?;
                writer.write_u8(3);
                writer.write_fixed_tcvn3_str(channel_name, CHAR_NAME_LEN);
                writer.write_u32_le(*channel_id);
                writer.write_u8(*cost);
                writer.write_u8(*flag);
            }
            Self::Whisper { sender, message } => {
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    43 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(7);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_fixed_tcvn3_str(sender, CHAR_NAME_LEN);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_bytes(&msg_bytes);
            }
            Self::ChannelMessage {
                sender,
                channel_id,
                message,
            } => {
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    47 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(8);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_fixed_tcvn3_str(sender, CHAR_NAME_LEN);
                writer.write_u32_le(*channel_id);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_bytes(&msg_bytes);
            }
            Self::WhisperReceipt {
                status,
                target,
                message,
            } => {
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    48 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(11);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_u8(*status);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_fixed_tcvn3_str(target, CHAR_NAME_LEN);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_bytes(&msg_bytes);
            }
            Self::ChannelReceipt {
                status,
                channel_id,
                message,
            } => {
                if *channel_id == CHAT_RESERVED_SENTINEL {
                    return Err(ProtocolError::InvalidField(
                        "ChannelReceipt channel_id cannot be 0xffffffff",
                    ));
                }
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    16 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(11);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_u8(*status);
                writer.write_u32_le(*channel_id);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_bytes(&msg_bytes);
            }
            Self::OfflineForwardStatus { mode, target } => {
                let encoded = jx2_data::utf8_to_tcvn3(target);
                let copy_len = encoded.len().min(30);
                // name_len includes the trailing NUL (`1..=31`, z_unpacked.exe 0x005e5b1f).
                let name_len = copy_len + 1;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    8 + name_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(12);
                writer.write_u8(name_len as u8);
                writer.write_u8(*mode);
                writer.write_bytes(&encoded[..copy_len]);
                writer.write_u8(0);
            }
            Self::UnknownSub { sub_cmd, payload } => {
                let total_len = 6 + payload.len();
                if total_len < Self::MIN_SIZE {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: Self::MIN_SIZE,
                        actual: total_len,
                    });
                }
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cChatChannel {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            3 => {
                check_exact_len(Self::OPCODE, 44, total_len)?;
                let channel_name = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let channel_id = reader.read_u32_le()?;
                let cost = reader.read_u8()?;
                let flag = reader.read_u8()?;
                Ok(Self::NotifyChannelId {
                    channel_name,
                    channel_id,
                    cost,
                    flag,
                })
            }
            7 => {
                check_min_len(Self::OPCODE, 43, total_len)?;
                let _reserved = reader.read_u32_le()?;
                let sender = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let message = read_u8_tcvn3(reader, Self::OPCODE, 43, total_len)?;
                Ok(Self::Whisper { sender, message })
            }
            8 => {
                check_min_len(Self::OPCODE, 47, total_len)?;
                let _reserved = reader.read_u32_le()?;
                let sender = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let channel_id = reader.read_u32_le()?;
                let message = read_u8_tcvn3(reader, Self::OPCODE, 47, total_len)?;
                Ok(Self::ChannelMessage {
                    sender,
                    channel_id,
                    message,
                })
            }
            11 => {
                check_min_len(Self::OPCODE, 16, total_len)?;
                let _reserved = reader.read_u32_le()?;
                let status = reader.read_u8()?;
                let channel_id = reader.read_u32_le()?;
                if channel_id == CHAT_RESERVED_SENTINEL {
                    check_min_len(Self::OPCODE, 48, total_len)?;
                    let target = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                    let message = read_u8_tcvn3(reader, Self::OPCODE, 48, total_len)?;
                    Ok(Self::WhisperReceipt {
                        status,
                        target,
                        message,
                    })
                } else {
                    let message = read_u8_tcvn3(reader, Self::OPCODE, 16, total_len)?;
                    Ok(Self::ChannelReceipt {
                        status,
                        channel_id,
                        message,
                    })
                }
            }
            12 => {
                let name_len = reader.read_u8()? as usize;
                let mode = reader.read_u8()?;
                if !(1..=31).contains(&name_len) {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: if name_len == 0 { 1 } else { 31 },
                        actual: name_len,
                    });
                }
                check_exact_len(Self::OPCODE, 8 + name_len, total_len)?;
                let target = reader.read_fixed_tcvn3_str(name_len)?;
                Ok(Self::OfflineForwardStatus { mode, target })
            }
            _ => {
                let payload = reader.read_bytes(total_len - 6)?.to_vec();
                Ok(Self::UnknownSub { sub_cmd, payload })
            }
        }
    }
}

/// Server-to-client dynamic chat channel sync (`S2C_DynChannelSync`, `0x67`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cDynChannelSync {
    Open {
        channel_id: u16,
        flag: u16,
        channel_name: String,
    },
    Close {
        channel_id: u16,
    },
    Say {
        channel_id: u16,
        sender: String,
        message: String,
    },
    UnknownSub {
        sub_cmd: u8,
        payload: Vec<u8>,
    },
}

impl S2cDynChannelSync {
    pub const OPCODE: u8 = S2cOpcode::DynChannelSync as u8;
    pub const MIN_SIZE: usize = 9;
    pub const MAX_SIZE: usize = 4096;
}

impl GamePacket for S2cDynChannelSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cDynChannelSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::Open {
                channel_id,
                flag,
                channel_name,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 267, Some(Self::MAX_SIZE))?;
                writer.write_u8(0);
                writer.write_u8(0);
                writer.write_u16_le(*channel_id);
                writer.write_u16_le(*flag);
                writer.write_fixed_tcvn3_str(channel_name, DYN_CHANNEL_NAME_LEN);
            }
            Self::Close { channel_id } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 9, Some(Self::MAX_SIZE))?;
                writer.write_u8(0);
                writer.write_u8(1);
                writer.write_u16_le(*channel_id);
            }
            Self::Say {
                channel_id,
                sender,
                message,
            } => {
                let msg_bytes = jx2_data::utf8_to_tcvn3(message);
                let msg_len =
                    u16::try_from(msg_bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
                        actual: 43 + msg_bytes.len(),
                        max: Self::MAX_SIZE,
                    })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    43 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(0);
                writer.write_u8(3);
                writer.write_u16_le(*channel_id);
                writer.write_fixed_tcvn3_str(sender, CHAR_NAME_LEN);
                writer.write_u16_le(msg_len);
                writer.write_bytes(&msg_bytes);
            }
            Self::UnknownSub { sub_cmd, payload } => {
                let total_len = 7 + payload.len();
                if total_len < Self::MIN_SIZE {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: Self::MIN_SIZE,
                        actual: total_len,
                    });
                }
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(0);
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cDynChannelSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let _header_byte = reader.read_u8()?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0 => {
                check_exact_len(Self::OPCODE, 267, total_len)?;
                let channel_id = reader.read_u16_le()?;
                let flag = reader.read_u16_le()?;
                let channel_name = reader.read_fixed_tcvn3_str(DYN_CHANNEL_NAME_LEN)?;
                Ok(Self::Open {
                    channel_id,
                    flag,
                    channel_name,
                })
            }
            1 => {
                check_exact_len(Self::OPCODE, 9, total_len)?;
                let channel_id = reader.read_u16_le()?;
                Ok(Self::Close { channel_id })
            }
            3 => {
                check_min_len(Self::OPCODE, 43, total_len)?;
                let channel_id = reader.read_u16_le()?;
                let sender = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let message = read_u16_tcvn3(reader, Self::OPCODE, 43, total_len)?;
                Ok(Self::Say {
                    channel_id,
                    sender,
                    message,
                })
            }
            _ => {
                let payload = reader.read_bytes(total_len - 7)?.to_vec();
                Ok(Self::UnknownSub { sub_cmd, payload })
            }
        }
    }
}

/// Payload for `S2cNewTongHandler::BaseInfo` (`0x62` sub `0x28`, 107 B).
///
/// Boxed inside `S2cNewTongHandler` so `ServerPacket` stays `<= 64` bytes on the stack.
/// See `docs/evidence/guild-roster-and-board-contract.md` §1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongBaseInfo {
    pub tong_name: String,
    pub duty_title: String,
    pub tong_flag: u8,
    pub tong_figure: u32,
    pub raw_metrics: [u32; 8],
}

impl S2cTongBaseInfo {
    #[inline]
    pub const fn role_slot_index(&self) -> u32 {
        self.raw_metrics[0]
    }

    #[inline]
    pub const fn member_right_flags(&self) -> u32 {
        self.raw_metrics[1]
    }

    #[inline]
    pub const fn population(&self) -> u32 {
        self.raw_metrics[2]
    }

    #[inline]
    pub const fn duty_rank(&self) -> u32 {
        self.raw_metrics[3]
    }

    #[inline]
    pub const fn manage_status_flags(&self) -> u32 {
        self.raw_metrics[4]
    }

    #[inline]
    pub const fn level(&self) -> u32 {
        self.raw_metrics[5]
    }

    #[inline]
    pub const fn cash(&self) -> u32 {
        self.raw_metrics[6]
    }

    #[inline]
    pub const fn personal_liveness(&self) -> u32 {
        self.raw_metrics[7]
    }
}

/// One member entry in `S2cNewTongHandler::MemberList` (`0x62` sub `0x05`, 95 B stride).
///
/// See `docs/evidence/guild-roster-and-board-contract.md` §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongMemberEntry {
    pub name: String,
    pub title: String,
    pub sex_or_route: u8,
    pub online: bool,
    pub level: u8,
    pub join_time: u32,
    pub weekly_liveness: u32,
    pub contribution: u32,
    pub salary_or_score: u32,
    pub reserved: [u8; 8],
    pub last_logout_or_id: u32,
}

/// One event entry in `S2cNewTongHandler::AllEvents` (`0x62` sub `0x34`, 260 B stride).
///
/// See `docs/evidence/guild-roster-and-board-contract.md` §4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongEventEntry {
    pub timestamp_or_id: u32,
    pub message: String,
}

/// Payload for `S2C 0x62` sub `0x02` (`0x005a3610`) & `0x09` (`0x005a3ed0`): `101 + duties.len()*44` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongSummaryPayload {
    pub tong_info: [u8; 93],
    pub duties: Vec<[u8; 44]>,
}

/// Payload for `S2C 0x62` sub `0x03` (`0x005a3740`): `146 + duties.len()*44` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongFullInitPayload {
    pub reason: u8,
    pub header_triad: [u32; 3],
    pub tong_info: [u8; 93],
    pub extra_name: String,
    pub duties: Vec<[u8; 44]>,
}

/// Payload for `S2C 0x62` sub `0x25` (`0x005a5920`, CDC `0x59`): `175 + entries.len()*32` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongSub25Payload {
    pub param: u32,
    pub text_a: String,       // fixed 129 B TCVN3
    pub text_b: String,       // fixed 32 B TCVN3
    pub entries: Vec<String>, // each fixed 32 B TCVN3
}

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
            Self::ErrorNotice { op_code, err_code } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 9, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::ERROR_NOTICE_SUB);
                writer.write_u8(*op_code);
                writer.write_u16_le(*err_code);
            }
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
            Self::RelayListReady { list_kind, list_id } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 11, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::RELAY_LIST_READY_SUB);
                writer.write_u8(*list_kind);
                writer.write_u32_le(*list_id);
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
            Self::RuleUpdated => {
                encode_empty_sub(writer, Self::OPCODE, Self::RULE_UPDATED_SUB, Self::MAX_SIZE)?
            }
            Self::NoticePosted => encode_empty_sub(
                writer,
                Self::OPCODE,
                Self::NOTICE_POSTED_SUB,
                Self::MAX_SIZE,
            )?,
            Self::TongDeleted => {
                encode_empty_sub(writer, Self::OPCODE, Self::TONG_DELETED_SUB, Self::MAX_SIZE)?
            }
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
            Self::MemberLiveness {
                member_name,
                liveness,
            } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::MEMBER_LIVENESS_SUB);
                writer.write_fixed_tcvn3_str(member_name, CHAR_NAME_LEN);
                writer.write_u32_le(*liveness);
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
            Self::Sub0dNotice { param, name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_0D);
                writer.write_u32_le(*param);
                writer.write_fixed_tcvn3_str(name, CHAR_NAME_LEN);
            }
            Self::Sub1aDutyTitle { duty_id, title } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 42, Some(Self::MAX_SIZE))?;
                writer.write_u8(Self::SUB_1A);
                writer.write_u32_le(*duty_id);
                writer.write_fixed_tcvn3_str(title, CHAR_NAME_LEN);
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
            Self::BinaryNoOp { sub_cmd, payload } => {
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    6 + payload.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
            Self::UnknownSub { sub_cmd, payload } => {
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    6 + payload.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
        }
        Ok(())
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
            Self::ERROR_NOTICE_SUB => {
                check_exact_len(Self::OPCODE, 9, total_len)?;
                Ok(Self::ErrorNotice {
                    op_code: reader.read_u8()?,
                    err_code: reader.read_u16_le()?,
                })
            }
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
            Self::RELAY_LIST_READY_SUB => {
                check_exact_len(Self::OPCODE, 11, total_len)?;
                Ok(Self::RelayListReady {
                    list_kind: reader.read_u8()?,
                    list_id: reader.read_u32_le()?,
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
            Self::RULE_UPDATED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::RuleUpdated)
            }
            Self::NOTICE_POSTED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::NoticePosted)
            }
            Self::TONG_DELETED_SUB => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::TongDeleted)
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
            Self::MEMBER_LIVENESS_SUB => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::MemberLiveness {
                    member_name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    liveness: reader.read_u32_le()?,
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
            Self::SUB_0D => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub0dNotice {
                    param: reader.read_u32_le()?,
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_12 => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub12Notice)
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
            Self::SUB_1A => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub1aDutyTitle {
                    duty_id: reader.read_u32_le()?,
                    title: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_1D => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub1dClear)
            }
            Self::SUB_20 => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                Ok(Self::Sub20Name {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_24 => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub24Notice)
            }
            Self::SUB_26 => {
                check_exact_len(Self::OPCODE, 46, total_len)?;
                Ok(Self::Sub26Notice {
                    param1: reader.read_u32_le()?,
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    param2: reader.read_u32_le()?,
                })
            }
            Self::SUB_27 => {
                check_exact_len(Self::OPCODE, 42, total_len)?;
                Ok(Self::Sub27Notice {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    param: reader.read_u32_le()?,
                })
            }
            Self::SUB_29 => {
                check_exact_len(Self::OPCODE, 70, total_len)?;
                Ok(Self::Sub29Notice {
                    name_a: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    name_b: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                })
            }
            Self::SUB_2B => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub2bNotice)
            }
            Self::SUB_2C => {
                check_exact_len(Self::OPCODE, 6, total_len)?;
                Ok(Self::Sub2cNotice)
            }
            Self::SUB_2D => {
                check_exact_len(Self::OPCODE, 41, total_len)?;
                Ok(Self::Sub2dNotice {
                    name: reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?,
                    flags: reader.read_fixed_array::<3>()?,
                })
            }
            Self::SUB_33 => {
                check_exact_len(Self::OPCODE, 10, total_len)?;
                Ok(Self::Sub33Notice {
                    param: reader.read_u32_le()?,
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

/// Client-to-server extended chat opcode (`C2S_ExtendChat`, `0x71`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sExtendChat {
    SubscribeChannel {
        channel_name: String,
    },
    ChannelCostToggle {
        channel_id: u32,
        param: u32,
    },
    Whisper {
        target: String,
        message: String,
    },
    ChannelSay {
        channel_id: u32,
        cost: u8,
        flag: u8,
        message: String,
    },
    DynChannelSay {
        channel_id: u16,
        message: String,
    },
}

impl C2sExtendChat {
    pub const OPCODE: u8 = C2sOpcode::ExtendChat as u8;
    pub const MIN_SIZE: usize = 7;
    pub const MAX_SIZE: usize = 4096;
}

impl GamePacket for C2sExtendChat {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sExtendChat {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SubscribeChannel { channel_name } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 38, Some(Self::MAX_SIZE))?;
                writer.write_u8(0x02);
                writer.write_fixed_tcvn3_str(channel_name, CHAR_NAME_LEN);
            }
            Self::ChannelCostToggle { channel_id, param } => {
                writer.write_s2c_variable_u32_header(Self::OPCODE, 14, Some(Self::MAX_SIZE))?;
                writer.write_u8(0x06);
                writer.write_u32_le(*channel_id);
                writer.write_u32_le(*param);
            }
            Self::Whisper { target, message } => {
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    43 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(0x07);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_fixed_tcvn3_str(target, CHAR_NAME_LEN);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_bytes(&msg_bytes);
            }
            Self::ChannelSay {
                channel_id,
                cost,
                flag,
                message,
            } => {
                let msg_bytes = encode_u8_tcvn3(message)?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    18 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(0x08);
                writer.write_u32_le(CHAT_RESERVED_SENTINEL);
                writer.write_u8(1);
                writer.write_u32_le(*channel_id);
                writer.write_u8(*cost);
                writer.write_u8(msg_bytes.len() as u8);
                writer.write_u8(*flag);
                writer.write_bytes(&msg_bytes);
            }
            Self::DynChannelSay {
                channel_id,
                message,
            } => {
                // Direct C2S 0x4b sub_cmd gated on U-2.
                let msg_bytes = jx2_data::utf8_to_tcvn3(message);
                let msg_len =
                    u16::try_from(msg_bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
                        actual: 11 + msg_bytes.len(),
                        max: Self::MAX_SIZE,
                    })?;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    11 + msg_bytes.len(),
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(0x0a);
                writer.write_u8(0x02);
                writer.write_u16_le(*channel_id);
                writer.write_u16_le(msg_len);
                writer.write_bytes(&msg_bytes);
            }
        }
        Ok(())
    }
}

impl DecodePacket for C2sExtendChat {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len =
            read_c2s_variable_u32_header(reader, Self::OPCODE, Self::MIN_SIZE, Self::MAX_SIZE)?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0x02 => {
                check_exact_len(Self::OPCODE, 38, total_len)?;
                let channel_name = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                Ok(Self::SubscribeChannel { channel_name })
            }
            0x06 => {
                check_exact_len(Self::OPCODE, 14, total_len)?;
                let channel_id = reader.read_u32_le()?;
                let param = reader.read_u32_le()?;
                Ok(Self::ChannelCostToggle { channel_id, param })
            }
            0x07 => {
                check_min_len(Self::OPCODE, 43, total_len)?;
                let _reserved = reader.read_u32_le()?;
                let target = reader.read_fixed_tcvn3_str(CHAR_NAME_LEN)?;
                let message = read_u8_tcvn3(reader, Self::OPCODE, 43, total_len)?;
                Ok(Self::Whisper { target, message })
            }
            0x08 => {
                check_min_len(Self::OPCODE, 18, total_len)?;
                let _reserved = reader.read_u32_le()?;
                let _kind = reader.read_u8()?;
                let channel_id = reader.read_u32_le()?;
                let cost = reader.read_u8()?;
                let msg_len = reader.read_u8()? as usize;
                let flag = reader.read_u8()?;
                check_exact_len(Self::OPCODE, 18 + msg_len, total_len)?;
                let message = reader.read_variable_tcvn3_str(msg_len)?;
                Ok(Self::ChannelSay {
                    channel_id,
                    cost,
                    flag,
                    message,
                })
            }
            0x0a => {
                check_min_len(Self::OPCODE, 11, total_len)?;
                let _sub_tag = reader.read_u8()?;
                let channel_id = reader.read_u16_le()?;
                let message = read_u16_tcvn3(reader, Self::OPCODE, 11, total_len)?;
                Ok(Self::DynChannelSay {
                    channel_id,
                    message,
                })
            }
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: invalid,
            }),
        }
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongCreatePayload {
    pub tong_name: String,
    pub faction_or_title: String,
    pub declaration: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongSub0bPayload {
    pub name_a: String,
    pub name_b: String,
    pub str_a: String,
    pub str_b: String,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub param4: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongSub1cPayload {
    pub str_a: String,
    pub str_b: String,
    pub param1: u32,
    pub param2: u32,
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

fn encode_tong_summary(
    writer: &mut PacketWriter,
    sub_cmd: u8,
    payload: &S2cTongSummaryPayload,
) -> Result<(), ProtocolError> {
    let total_len = payload
        .duties
        .len()
        .checked_mul(44)
        .and_then(|n| n.checked_add(101))
        .ok_or(ProtocolError::PacketTooLarge {
            actual: usize::MAX,
            max: S2cNewTongHandler::MAX_SIZE,
        })?;
    let count = u16::try_from(payload.duties.len()).map_err(|_| ProtocolError::PacketTooLarge {
        actual: total_len,
        max: S2cNewTongHandler::MAX_SIZE,
    })?;
    writer.write_s2c_variable_u32_header(
        S2cNewTongHandler::OPCODE,
        total_len,
        Some(S2cNewTongHandler::MAX_SIZE),
    )?;
    writer.write_u8(sub_cmd);
    writer.write_fixed_array(payload.tong_info);
    writer.write_u16_le(count);
    for duty in &payload.duties {
        writer.write_fixed_array(*duty);
    }
    Ok(())
}

fn decode_tong_summary(
    reader: &mut PacketReader<'_>,
    total_len: usize,
) -> Result<S2cTongSummaryPayload, ProtocolError> {
    check_min_len(S2cNewTongHandler::OPCODE, 101, total_len)?;
    let tong_info = reader.read_fixed_array::<93>()?;
    let count = reader.read_u16_le()? as usize;
    let expected = count
        .checked_mul(44)
        .and_then(|n| n.checked_add(101))
        .ok_or(ProtocolError::PacketTooLarge {
            actual: usize::MAX,
            max: S2cNewTongHandler::MAX_SIZE,
        })?;
    check_exact_len(S2cNewTongHandler::OPCODE, expected, total_len)?;
    let mut duties = Vec::with_capacity(count);
    for _ in 0..count {
        duties.push(reader.read_fixed_array::<44>()?);
    }
    Ok(S2cTongSummaryPayload { tong_info, duties })
}

fn write_tong_c2s_header(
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

fn encode_tong_entries(
    writer: &mut PacketWriter,
    sub_opcode: u8,
    entries: &[(u8, u32)],
) -> Result<(), ProtocolError> {
    if entries.is_empty() || entries.len() > 2 {
        return Err(ProtocolError::LengthMismatch {
            opcode: C2sNewTongHandler::OPCODE,
            expected: 12,
            actual: 7 + entries.len() * 5,
        });
    }
    write_tong_c2s_header(writer, sub_opcode, 7 + entries.len() * 5)?;
    writer.write_u8(entries.len() as u8);
    for &(kind, value) in entries {
        writer.write_u8(kind);
        writer.write_u32_le(value);
    }
    Ok(())
}

fn decode_tong_entries(
    reader: &mut PacketReader<'_>,
    total_len: usize,
) -> Result<Vec<(u8, u32)>, ProtocolError> {
    check_min_len(C2sNewTongHandler::OPCODE, 7, total_len)?;
    let count = reader.read_u8()? as usize;
    if count == 0 || count > 2 {
        return Err(ProtocolError::LengthMismatch {
            opcode: C2sNewTongHandler::OPCODE,
            expected: 12,
            actual: total_len,
        });
    }
    check_exact_len(C2sNewTongHandler::OPCODE, 7 + count * 5, total_len)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push((reader.read_u8()?, reader.read_u32_le()?));
    }
    Ok(out)
}

/// Signals client UI to refresh guild/tong base state (`S2C 0x78`, Fixed 1 B).
/// Legacy anchor: `z_unpacked.exe 0x004e2940`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct S2cTongBaseRefresh;

impl S2cTongBaseRefresh {
    pub const OPCODE: u8 = S2cOpcode::TongBaseRefresh as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for S2cTongBaseRefresh {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTongBaseRefresh {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for S2cTongBaseRefresh {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self)
    }
}
