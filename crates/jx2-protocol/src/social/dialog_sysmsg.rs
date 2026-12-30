use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Chat / system message packet sent from Server to Client (`S2C_PlayerShowChat`, Opcode `0x28`).
///
/// Verified in `SO2GameSvrD_unpacked.bin` (`KPlayerChat::SendSystemInfo` at `VA 0x00652256`) and
/// `z_unpacked.exe` (`VA 0x0040eb38` / `0x004e5390` -> `0x004be830` -> `0x004bebe0`):
/// - Variable length: `14 + msg_bytes.len()` bytes (`u32 wLength = total_len - 1`).
/// - `+0x00`: `u8 opcode = 0x28`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, Little-Endian; read by `0x0040eb38`)
/// - `+0x05`: `u8 msg_type` (message category / channel, e.g. `9` = System Info written at `VA 0x00652292`)
/// - `+0x06..+0x0a`: `u32 color` (ARGB display color)
/// - `+0x0a`: `u8 flag1`
/// - `+0x0b`: `u8 flag2`
/// - `+0x0c..+0x0e`: `u16 reserved`
/// - `+0x0e..`: `msg` (NUL-terminated TCVN3 string)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerShowChat {
    pub msg_type: u8,
    pub color: u32,
    pub flag1: u8,
    pub flag2: u8,
    pub reserved: u16,
    pub msg: String,
    /// Exact post-`+0x0e` wire payload before TCVN3 conversion (required for `Say` binary `str_id`;
    /// `Box<[u8]>` keeps `ServerPacket <= 64` B). See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §2.
    pub raw_msg_bytes: Box<[u8]>,
}

impl S2cPlayerShowChat {
    pub const OPCODE: u8 = S2cOpcode::PlayerShowChat as u8;
    pub const HEADER_SIZE: usize = 14;
    pub const MAX_PACKET_SIZE: usize = 2048;

    #[inline]
    pub fn new(msg_type: u8, color: u32, msg: impl Into<String>) -> Self {
        let msg = msg.into();
        let mut raw_msg_bytes = jx2_data::utf8_to_tcvn3(&msg);
        raw_msg_bytes.push(0);
        Self {
            msg_type,
            color,
            flag1: 0,
            flag2: 0,
            reserved: 0,
            msg,
            raw_msg_bytes: raw_msg_bytes.into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn with_raw_bytes(
        msg_type: u8,
        color: u32,
        flag1: u8,
        flag2: u8,
        reserved: u16,
        raw_msg_bytes: Vec<u8>,
    ) -> Self {
        let trimmed = raw_msg_bytes.strip_suffix(&[0]).unwrap_or(&raw_msg_bytes);
        let msg = jx2_data::tcvn3_to_utf8(trimmed);
        Self {
            msg_type,
            color,
            flag1,
            flag2,
            reserved,
            msg,
            raw_msg_bytes: raw_msg_bytes.into_boxed_slice(),
        }
    }
}

impl GamePacket for S2cPlayerShowChat {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerShowChat {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let fallback_bytes;
        let msg_bytes: &[u8] = if !self.raw_msg_bytes.is_empty() {
            &self.raw_msg_bytes
        } else {
            let mut encoded = jx2_data::utf8_to_tcvn3(&self.msg);
            encoded.push(0); // SO2GameSvrD @ 0x00652256: wLength = 14 + strlen; total_len = 15 + strlen
            fallback_bytes = encoded;
            &fallback_bytes
        };
        let total_len = Self::HEADER_SIZE + msg_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u8(self.msg_type);
        writer.write_u32_le(self.color);
        writer.write_u8(self.flag1);
        writer.write_u8(self.flag2);
        writer.write_u16_le(self.reserved);
        writer.write_bytes(msg_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerShowChat {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_type = reader.read_u8()?;
        let color = reader.read_u32_le()?;
        let flag1 = reader.read_u8()?;
        let flag2 = reader.read_u8()?;
        let reserved = reader.read_u16_le()?;
        let msg_len = total_len - Self::HEADER_SIZE;
        let raw_msg_bytes: Box<[u8]> = if msg_len > 0 {
            reader.read_bytes(msg_len)?.into()
        } else {
            Box::default()
        };
        let trimmed = raw_msg_bytes.strip_suffix(&[0]).unwrap_or(&raw_msg_bytes);
        let msg = jx2_data::tcvn3_to_utf8(trimmed);
        Ok(Self {
            msg_type,
            color,
            flag1,
            flag2,
            reserved,
            msg,
            raw_msg_bytes,
        })
    }
}

/// Gói tin Client chọn câu trả lời hộp thoại NPC Lua (`C2S_PlayerSelectResult`, Opcode `0x65`).
///
/// Trích xuất từ nhị phân 2021 tại `VA 0x0066bd94`:
/// - Kích thước biến thiên: `u32 wLength` tại offset 1 (tổng độ dài tối thiểu **18 bytes**).
/// - `+0x00`: `u8 opcode = 0x65`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`)
/// - `+0x05..+0x09`: `u32 param1`
/// - `+0x09..+0x0d`: `u32 param2`
/// - `+0x0d..+0x11`: `u32 param3`
/// - `+0x11`: `u8 select_index` (Chỉ số phương án được chọn: 0, 1, 2...)
/// - `+0x12..`: `payload: Vec<u8>` (Chuỗi callback / dữ liệu bổ sung)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerSelectResult {
    pub select_index: u8,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub payload: Vec<u8>,
}

impl C2sPlayerSelectResult {
    pub const OPCODE: u8 = C2sOpcode::PlayerSelectResult as u8;
    pub const BASE_PACKET_SIZE: usize = 18;

    #[inline]
    pub const fn new(
        select_index: u8,
        param1: u32,
        param2: u32,
        param3: u32,
        payload: Vec<u8>,
    ) -> Self {
        Self {
            select_index,
            param1,
            param2,
            param3,
            payload,
        }
    }
}

impl GamePacket for C2sPlayerSelectResult {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sPlayerSelectResult {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        let total_len = Self::BASE_PACKET_SIZE + self.payload.len();
        let w_len = (total_len - 1) as u32;
        writer.write_u32_le(w_len);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        writer.write_u32_le(self.param3);
        writer.write_u8(self.select_index);
        if !self.payload.is_empty() {
            writer.write_bytes(&self.payload);
        }
        Ok(())
    }
}

impl DecodePacket for C2sPlayerSelectResult {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let w_len = reader.read_u32_le()? as usize;
        let total_len = w_len + 1;
        if total_len < Self::BASE_PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::BASE_PACKET_SIZE,
                actual: total_len,
            });
        }
        let param1 = reader.read_u32_le()?;
        let param2 = reader.read_u32_le()?;
        let param3 = reader.read_u32_le()?;
        let select_index = reader.read_u8()?;
        let payload_len = total_len - Self::BASE_PACKET_SIZE;
        let payload = if payload_len > 0 {
            reader.read_bytes(payload_len)?.to_vec()
        } else {
            Vec::new()
        };
        Ok(Self {
            select_index,
            param1,
            param2,
            param3,
            payload,
        })
    }
}

const SYSTEM_MESSAGE_FRAME_SIZE: usize = 135;
const SYSTEM_MESSAGE_TEXT_LEN: usize = 128;

fn read_system_message_fixed_header(
    reader: &mut PacketReader<'_>,
    opcode: u8,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let op = reader.read_u8()?;
    if op != opcode {
        return Err(ProtocolError::UnknownS2cOpcode(op));
    }
    if actual != SYSTEM_MESSAGE_FRAME_SIZE {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected: SYSTEM_MESSAGE_FRAME_SIZE,
            actual,
        });
    }
    Ok(())
}

/// `S2C 0x5d` (`Msg2Player`, 135 B): `+1..+7` padding, `+7` `char[128]` NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageText {
    pub text: String,
}

impl S2cSystemMessageText {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageText as u8;
}

impl GamePacket for S2cSystemMessageText {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageText {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_bytes(&[0u8; 6]);
        writer.write_fixed_tcvn3_str(&self.text, SYSTEM_MESSAGE_TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageText {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_system_message_fixed_header(reader, Self::OPCODE)?;
        reader.read_bytes(6)?;
        Ok(Self {
            text: reader.read_fixed_tcvn3_str(SYSTEM_MESSAGE_TEXT_LEN)?,
        })
    }
}

/// `S2C 0x66` (135 B): `+1` u32 always 0, `+5` i16 param, `+7` `char[128]` NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageParam {
    pub param: i16,
    pub text: String,
}

impl S2cSystemMessageParam {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageParam as u8;
}

impl GamePacket for S2cSystemMessageParam {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageParam {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(0);
        writer.write_i16_le(self.param);
        writer.write_fixed_tcvn3_str(&self.text, SYSTEM_MESSAGE_TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageParam {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_system_message_fixed_header(reader, Self::OPCODE)?;
        reader.read_u32_le()?;
        let param = reader.read_i16_le()?;
        let text = reader.read_fixed_tcvn3_str(SYSTEM_MESSAGE_TEXT_LEN)?;
        Ok(Self { param, text })
    }
}

/// `S2C 0x64` (variable): `[opcode, u32 wLength, u16 msg_id, NUL s1, NUL s2]`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageFormat2 {
    pub msg_id: u16,
    pub arg1: String,
    pub arg2: String,
}

impl S2cSystemMessageFormat2 {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageFormat2 as u8;
    pub const HEADER_SIZE: usize = 7;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for S2cSystemMessageFormat2 {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageFormat2 {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let (mut a, mut b) = (
            jx2_data::utf8_to_tcvn3(&self.arg1),
            jx2_data::utf8_to_tcvn3(&self.arg2),
        );
        a.push(0);
        b.push(0);
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            Self::HEADER_SIZE + a.len() + b.len(),
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u16_le(self.msg_id);
        writer.write_bytes(&a);
        writer.write_bytes(&b);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageFormat2 {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE + 2,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_id = reader.read_u16_le()?;
        let body = reader.read_bytes(total - Self::HEADER_SIZE)?;
        let mut parts = body.splitn(3, |b| *b == 0);
        let arg1 = jx2_data::tcvn3_to_utf8(parts.next().unwrap_or_default());
        let arg2 = jx2_data::tcvn3_to_utf8(parts.next().unwrap_or_default());
        Ok(Self { msg_id, arg1, arg2 })
    }
}

/// Server gate / queue status notification (`S2C 0x80`, VariableU32AtOffset1, min 6 B).
/// Legacy anchor: `z_unpacked.exe 0x004e40c0` (dispatches `CDC 0x81`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cServerGateMessageSync {
    /// `sub_cmd = 0` (`>= 27` B): 17-byte prefix, `u8 b1`, `u8 b2`, `u16 w3`, plus optional trailing bytes.
    Sub0 {
        prefix_17: [u8; 17],
        b1: u8,
        b2: u8,
        w3: u16,
        tail: Vec<u8>,
    },
    /// `sub_cmd = 1` (`>= 7` B): `+0x06 u8 value`.
    Sub1 { value: u8, tail: Vec<u8> },
    /// `sub_cmd = 2` (`>= 7` B): `+0x06 u8 value`.
    Sub2 { value: u8, tail: Vec<u8> },
    /// `sub_cmd = 3` (`>= 7` B): `+0x06 u8 value` (observed live: `80 06 00 00 00 03 ff`).
    Sub3 { value: u8, tail: Vec<u8> },
    /// Any other `sub_cmd: i8`.
    Unknown { sub_cmd: i8, payload: Vec<u8> },
}

impl S2cServerGateMessageSync {
    pub const OPCODE: u8 = S2cOpcode::ServerGateMessageSync as u8;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for S2cServerGateMessageSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cServerGateMessageSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let body_len = match self {
            Self::Sub0 { tail, .. } => 22 + tail.len(),
            Self::Sub1 { tail, .. } | Self::Sub2 { tail, .. } | Self::Sub3 { tail, .. } => {
                2 + tail.len()
            }
            Self::Unknown { payload, .. } => 1 + payload.len(),
        };
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            5 + body_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        match self {
            Self::Sub0 {
                prefix_17,
                b1,
                b2,
                w3,
                tail,
            } => {
                writer.write_u8(0);
                writer.write_fixed_array(*prefix_17);
                writer.write_u8(*b1);
                writer.write_u8(*b2);
                writer.write_u16_le(*w3);
                writer.write_bytes(tail);
            }
            Self::Sub1 { value, tail } => {
                writer.write_u8(1);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Sub2 { value, tail } => {
                writer.write_u8(2);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Sub3 { value, tail } => {
                writer.write_u8(3);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Unknown { sub_cmd, payload } => {
                writer.write_u8(*sub_cmd as u8);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cServerGateMessageSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let sub_cmd = reader.read_i8()?;
        match sub_cmd {
            0 => {
                if total_len < 27 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 27,
                        actual: total_len,
                    });
                }
                let prefix_17 = reader.read_fixed_array::<17>()?;
                let b1 = reader.read_u8()?;
                let b2 = reader.read_u8()?;
                let w3 = reader.read_u16_le()?;
                let tail = reader.read_bytes(reader.remaining())?.to_vec();
                Ok(Self::Sub0 {
                    prefix_17,
                    b1,
                    b2,
                    w3,
                    tail,
                })
            }
            1..=3 => {
                if total_len < 7 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 7,
                        actual: total_len,
                    });
                }
                let value = reader.read_u8()?;
                let tail = reader.read_bytes(reader.remaining())?.to_vec();
                Ok(match sub_cmd {
                    1 => Self::Sub1 { value, tail },
                    2 => Self::Sub2 { value, tail },
                    _ => Self::Sub3 { value, tail },
                })
            }
            other => Ok(Self::Unknown {
                sub_cmd: other,
                payload: reader.read_bytes(reader.remaining())?.to_vec(),
            }),
        }
    }
}
