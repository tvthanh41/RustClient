use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::check_fixed_s2c_header;

/// Interactive action request (`C2S 0x3d`, Fixed 6 B).
/// Legacy anchor: `z_unpacked.exe 0x00511169`, `SO2GameSvrD 0x00669e22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sInteractiveApply {
    pub kind: i8,
    pub target_id: u32,
}

impl C2sInteractiveApply {
    pub const OPCODE: u8 = C2sOpcode::InteractiveApply as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sInteractiveApply {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveApply {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.kind as u8);
        writer.write_u32_le(self.target_id);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveApply {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            kind: reader.read_i8()?,
            target_id: reader.read_u32_le()?,
        })
    }
}

/// Interactive action reply (`C2S 0x3e`, Fixed 6 B).
/// Legacy anchor: `z_unpacked.exe 0x00511254`, `SO2GameSvrD 0x00669e90`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sInteractiveReply {
    pub reply: u8,
    pub target_id: u32,
}

impl C2sInteractiveReply {
    pub const OPCODE: u8 = C2sOpcode::InteractiveReply as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sInteractiveReply {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveReply {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.reply);
        writer.write_u32_le(self.target_id);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveReply {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            reply: reader.read_u8()?,
            target_id: reader.read_u32_le()?,
        })
    }
}

/// Clear interactive partner state (`C2S 0x3f`, Fixed 1 B).
/// Legacy anchor: `z_unpacked.exe 0x005116e7`, `SO2GameSvrD 0x00669efe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sInteractiveClean;

impl C2sInteractiveClean {
    pub const OPCODE: u8 = C2sOpcode::InteractiveClean as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sInteractiveClean {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveClean {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveClean {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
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

/// Incoming interactive action request (`S2C 0x52`, Fixed 6 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveRequest {
    pub action_id: u8,
    pub requester_id: u32,
}

impl S2cInteractiveRequest {
    pub const OPCODE: u8 = S2cOpcode::InteractiveRequest as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for S2cInteractiveRequest {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveRequest {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.action_id);
        writer.write_u32_le(self.requester_id);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveRequest {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            action_id: reader.read_u8()?,
            requester_id: reader.read_u32_le()?,
        })
    }
}

/// Interactive action response (`S2C 0x53`, Fixed 11 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveResponse {
    pub action_id: u8,
    pub requester_id: u32,
    pub target_id: u32,
    pub reply: u8,
}

impl S2cInteractiveResponse {
    pub const OPCODE: u8 = S2cOpcode::InteractiveResponse as u8;
    pub const PACKET_SIZE: usize = 11;
}

impl GamePacket for S2cInteractiveResponse {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveResponse {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.action_id);
        writer.write_u32_le(self.requester_id);
        writer.write_u32_le(self.target_id);
        writer.write_u8(self.reply);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveResponse {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            action_id: reader.read_u8()?,
            requester_id: reader.read_u32_le()?,
            target_id: reader.read_u32_le()?,
            reply: reader.read_u8()?,
        })
    }
}

/// Interactive action cancel or end (`S2C 0x54`, Fixed 9 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveCleanSync {
    pub id1: u32,
    pub id2: u32,
}

impl S2cInteractiveCleanSync {
    pub const OPCODE: u8 = S2cOpcode::InteractiveCleanSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cInteractiveCleanSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveCleanSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id1);
        writer.write_u32_le(self.id2);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveCleanSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            id1: reader.read_u32_le()?,
            id2: reader.read_u32_le()?,
        })
    }
}

/// Interactive NPC flag sync (`S2C 0x7d`, Fixed 9 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveFlagSync {
    pub entity_id: u32,
    pub flag_val: u32,
}

impl S2cInteractiveFlagSync {
    pub const OPCODE: u8 = S2cOpcode::InteractiveFlagSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cInteractiveFlagSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveFlagSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.entity_id);
        writer.write_u32_le(self.flag_val);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveFlagSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            entity_id: reader.read_u32_le()?,
            flag_val: reader.read_u32_le()?,
        })
    }
}
