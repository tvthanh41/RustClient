use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};
use crate::player::S2cPlayerAttr2Sync;

/// `S2C_SyncTaskValue` (`0x50`, 9 B): one `KPlayerTask.nSave[task_id]` write (client `0x004ebe00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSyncTaskValue {
    pub task_id: u32,
    pub value: i32,
}

impl GamePacket for S2cSyncTaskValue {
    fn opcode(&self) -> u8 {
        S2cOpcode::SyncTaskValue as u8
    }
}

impl EncodePacket for S2cSyncTaskValue {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.task_id);
        writer.write_i32_le(self.value);
        Ok(())
    }
}

impl DecodePacket for S2cSyncTaskValue {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != S2cOpcode::SyncTaskValue as u8 {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let task_id = reader.read_u32_le()?;
        let value = reader.read_i32_le()?;
        Ok(Self { task_id, value })
    }
}

/// `S2C 0x33` sub `0x18` (10 B): GTask state bit for `(category, slot_id)` (client `0x004e9be1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cGTaskStateSync {
    pub category: u16,
    pub state_flag: u16,
    pub slot_id: u32,
}

impl S2cGTaskStateSync {
    pub const SUB_TYPE: u8 = 0x18;

    #[inline]
    pub const fn from_attr2(p: &S2cPlayerAttr2Sync) -> Self {
        let raw_val1 = p.val1 as u32;
        Self {
            category: (raw_val1 & 0xffff) as u16,
            state_flag: (raw_val1 >> 16) as u16,
            slot_id: p.val2 as u32,
        }
    }
    #[inline]
    pub const fn opcode(&self) -> u8 {
        S2cOpcode::PlayerAttrSyncLong as u8
    }
}

impl EncodePacket for S2cGTaskStateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u16_le(self.category);
        writer.write_u16_le(self.state_flag);
        writer.write_u32_le(self.slot_id);
        Ok(())
    }
}

/// `S2C 0x51` (`0x004eb470`): variable-length text progress notice (`msg_id == 0x21` -> `"%s %d/%d"`).
///
/// Layout: `[0x51, wLength:u32 LE, msg_id:u16 LE, text_tcvn3_nul...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTaskProgressText {
    pub msg_id: u16,
    pub text: String,
}

impl S2cTaskProgressText {
    pub const OPCODE: u8 = S2cOpcode::TaskProgressText as u8;
    pub const HEADER_SIZE: usize = 7;
    pub const MAX_PACKET_SIZE: usize = 4096;
    pub const QUEST_PROGRESS_MSG_ID: u16 = 0x0021;

    #[inline]
    pub fn new(msg_id: u16, text: impl Into<String>) -> Self {
        Self {
            msg_id,
            text: text.into(),
        }
    }
}

impl GamePacket for S2cTaskProgressText {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTaskProgressText {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut text_bytes = jx2_data::utf8_to_tcvn3(&self.text);
        text_bytes.push(0);
        let total_len = Self::HEADER_SIZE + text_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u16_le(self.msg_id);
        writer.write_bytes(&text_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cTaskProgressText {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_id = reader.read_u16_le()?;
        let text_len = total_len - Self::HEADER_SIZE;
        let text = if text_len > 0 {
            let raw = reader.read_bytes(text_len)?;
            let trimmed = raw.split(|&b| b == 0).next().unwrap_or(raw);
            jx2_data::tcvn3_to_utf8(trimmed)
        } else {
            String::new()
        };
        Ok(Self { msg_id, text })
    }
}

/// `S2C 0x98` (`0x004eb560`): variable-length packed quest progress (`msg_id == 0x21`).
///
/// Layout: `[0x98, wLength:u32 LE, msg_id:u16 LE, cur_val:u16 LE, max_val:u16 LE, target_name_tcvn3_nul...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTaskProgressPacked {
    pub msg_id: u16,
    pub cur_val: u16,
    pub max_val: u16,
    pub target_name: String,
}

impl S2cTaskProgressPacked {
    pub const OPCODE: u8 = S2cOpcode::TaskProgressPacked as u8;
    pub const HEADER_SIZE: usize = 11;
    pub const MAX_PACKET_SIZE: usize = 4096;
    pub const QUEST_PROGRESS_MSG_ID: u16 = 0x0021;

    #[inline]
    pub fn new(msg_id: u16, cur_val: u16, max_val: u16, target_name: impl Into<String>) -> Self {
        Self {
            msg_id,
            cur_val,
            max_val,
            target_name: target_name.into(),
        }
    }
}

impl GamePacket for S2cTaskProgressPacked {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTaskProgressPacked {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut name_bytes = jx2_data::utf8_to_tcvn3(&self.target_name);
        name_bytes.push(0);
        let total_len = Self::HEADER_SIZE + name_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u16_le(self.msg_id);
        writer.write_u16_le(self.cur_val);
        writer.write_u16_le(self.max_val);
        writer.write_bytes(&name_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cTaskProgressPacked {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_id = reader.read_u16_le()?;
        let cur_val = reader.read_u16_le()?;
        let max_val = reader.read_u16_le()?;
        let name_len = total_len - Self::HEADER_SIZE;
        let target_name = if name_len > 0 {
            let raw = reader.read_bytes(name_len)?;
            let trimmed = raw.split(|&b| b == 0).next().unwrap_or(raw);
            jx2_data::tcvn3_to_utf8(trimmed)
        } else {
            String::new()
        };
        Ok(Self {
            msg_id,
            cur_val,
            max_val,
            target_name,
        })
    }
}

/// `C2S_RandomTaskCallBack` (`0x4a`, Fixed 9 B, client `0x0041a295`, server `0x0066a3c6`).
///
/// Layout: `[0x4a, task_id:u32 LE, param1:u32 LE]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sRandomTaskCallBack {
    pub task_id: u32,
    pub param1: u32,
}

impl C2sRandomTaskCallBack {
    pub const OPCODE: u8 = C2sOpcode::RandomTaskCallBack as u8;
    pub const PACKET_SIZE: usize = 9;

    #[must_use]
    #[inline]
    pub const fn new(task_id: u32, param1: u32) -> Self {
        Self { task_id, param1 }
    }
}

impl GamePacket for C2sRandomTaskCallBack {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sRandomTaskCallBack {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.task_id);
        writer.write_u32_le(self.param1);
        Ok(())
    }
}

impl DecodePacket for C2sRandomTaskCallBack {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let task_id = reader.read_u32_le()?;
        let param1 = reader.read_u32_le()?;
        Ok(Self { task_id, param1 })
    }
}

/// Quest-log notification (`S2C 0x33` sub `0x17`, Fixed 10 B).
/// See `docs/evidence/quest-log-screen-contract.md` (§2, U-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cGTaskNotify {
    pub param_a: u8,
    pub param_b: u8,
    pub param_c: u16,
    pub param_d: u32,
}

impl S2cGTaskNotify {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncLong as u8;
    pub const SUB_TYPE: u8 = 0x17;
    pub const PACKET_SIZE: usize = 10;

    #[inline]
    pub fn from_attr2(p: &crate::player::S2cPlayerAttr2Sync) -> Self {
        let v1 = p.val1 as u32;
        Self {
            param_a: (v1 & 0xff) as u8,
            param_b: ((v1 >> 8) & 0xff) as u8,
            param_c: ((v1 >> 16) & 0xffff) as u16,
            param_d: p.val2 as u32,
        }
    }
}

impl GamePacket for S2cGTaskNotify {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cGTaskNotify {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u8(self.param_a);
        writer.write_u8(self.param_b);
        writer.write_u16_le(self.param_c);
        writer.write_u32_le(self.param_d);
        Ok(())
    }
}

impl DecodePacket for S2cGTaskNotify {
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
        let sub_type = reader.read_u8()?;
        if sub_type != Self::SUB_TYPE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: sub_type,
            });
        }
        Ok(Self {
            param_a: reader.read_u8()?,
            param_b: reader.read_u8()?,
            param_c: reader.read_u16_le()?,
            param_d: reader.read_u32_le()?,
        })
    }
}

/// Typed 68-byte record inside `S2C 0x9b` (`z_unpacked.exe 0x0051d8d0..0x0051d9a4`).
/// See `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSubsystemRecord {
    pub name: [u8; 66],
    pub kind_or_tag: u16,
}

impl S2cSubsystemRecord {
    #[must_use]
    pub fn from_raw(raw: &[u8; 68]) -> Self {
        let mut name = [0u8; 66];
        name.copy_from_slice(&raw[..66]);
        Self {
            name,
            kind_or_tag: u16::from_le_bytes([raw[66], raw[67]]),
        }
    }

    #[must_use]
    pub fn to_raw(&self) -> [u8; 68] {
        let mut raw = [0u8; 68];
        raw[..66].copy_from_slice(&self.name);
        raw[66..68].copy_from_slice(&self.kind_or_tag.to_le_bytes());
        raw
    }
}

/// Client subsystem bulk entry sync (`S2C 0x9b`, VariableU32AtOffset1, min 7 B).
/// Legacy anchor: `z_unpacked.exe 0x004ee030 -> 0x0051d6a0` (`entry_count` x 68 B records).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSubsystemDataSync {
    pub subsystem_id: u8,
    pub entry_count: u8,
    pub entries: Vec<[u8; 68]>,
    /// Trailing bytes present on live frames (e.g. `enter_world_frame3.bin` 9B frames with `entry_count = 0`).
    pub tail: Vec<u8>,
}

impl S2cSubsystemDataSync {
    pub const OPCODE: u8 = S2cOpcode::SubsystemDataSync as u8;
    pub const HEADER_SIZE: usize = 7;
    pub const ENTRY_SIZE: usize = 68;
    pub const MAX_PACKET_SIZE: usize = 8192;

    #[must_use]
    pub fn decoded_records(&self) -> Vec<S2cSubsystemRecord> {
        self.entries
            .iter()
            .map(S2cSubsystemRecord::from_raw)
            .collect()
    }
}

impl GamePacket for S2cSubsystemDataSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSubsystemDataSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.entry_count as usize != self.entries.len() {
            return Err(ProtocolError::InvalidField(
                "S2cSubsystemDataSync::entry_count must match entries.len()",
            ));
        }
        let total_len = Self::HEADER_SIZE + self.entries.len() * Self::ENTRY_SIZE + self.tail.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u8(self.subsystem_id);
        writer.write_u8(self.entry_count);
        for entry in &self.entries {
            writer.write_fixed_array(*entry);
        }
        writer.write_bytes(&self.tail);
        Ok(())
    }
}

impl DecodePacket for S2cSubsystemDataSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let subsystem_id = reader.read_u8()?;
        let entry_count = reader.read_u8()?;
        let payload_len = total_len - Self::HEADER_SIZE;
        let max_decode = (entry_count as usize)
            .min(100)
            .min(payload_len / Self::ENTRY_SIZE);
        let mut entries = Vec::with_capacity(max_decode);
        for _ in 0..max_decode {
            entries.push(reader.read_fixed_array::<68>()?);
        }
        let tail = reader.read_bytes(reader.remaining())?.to_vec();
        Ok(Self {
            subsystem_id,
            entry_count,
            entries,
            tail,
        })
    }
}
