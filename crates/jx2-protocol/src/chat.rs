use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

const CHAT_RESERVED_SENTINEL: u32 = 0xffff_ffff;
const CHAR_NAME_LEN: usize = 32;
const DYN_CHANNEL_NAME_LEN: usize = 256;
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

fn read_c2s_variable_u32_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    min_size: usize,
    max_size: usize,
) -> Result<usize, ProtocolError> {
    let total_available = reader.remaining();
    let op = reader.read_u8()?;
    if op != expected_opcode {
        return Err(ProtocolError::UnknownC2sOpcode(op));
    }
    let w_len = reader.read_u32_le()? as usize;
    let total_len = w_len.checked_add(1).ok_or(ProtocolError::PacketTooLarge {
        actual: usize::MAX,
        max: max_size,
    })?;
    if total_len < min_size {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: min_size,
            actual: total_len,
        });
    }
    if total_len > max_size {
        return Err(ProtocolError::PacketTooLarge {
            actual: total_len,
            max: max_size,
        });
    }
    if total_available < total_len {
        return Err(ProtocolError::UnexpectedEof {
            expected: total_len - 5,
            actual: reader.remaining(),
        });
    }
    if total_available > total_len {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: total_len,
            actual: total_available,
        });
    }
    Ok(total_len)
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

/// Server-to-client tong handler opcode (`S2C_NewTongHandler`, `0x62`).
///
/// See `docs/evidence/chat-screen-contract.md` §4.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cNewTongHandler {
    ChatArrival {
        reserved: [u8; 4],
        sender: String,
        message: String,
    },
    UnknownSub {
        sub_cmd: u8,
        payload: Vec<u8>,
    },
}

impl S2cNewTongHandler {
    pub const OPCODE: u8 = S2cOpcode::NewTongHandler as u8;
    pub const CHAT_ARRIVAL_SUB: u8 = 0x1c;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 4096;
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
