use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;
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
