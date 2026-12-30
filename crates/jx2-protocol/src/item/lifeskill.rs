use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::{read_fixed_header, read_s2c_0x32_sub};

/// Life-skill state sync (`S2C_LifeSkillSync`, `0x4f`, 15 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004ebd20`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillSync {
    pub skill_type: u8,
    pub skill_id: u8,
    pub level: u8,
    pub max_level: u8,
    pub exp: u32,
    pub flag: u8,
}

impl S2cLifeSkillSync {
    pub const OPCODE: u8 = S2cOpcode::LifeSkillSync as u8;
    pub const PACKET_SIZE: usize = 15;

    #[inline]
    pub const fn new(
        skill_type: u8,
        skill_id: u8,
        level: u8,
        max_level: u8,
        exp: u32,
        flag: u8,
    ) -> Self {
        Self {
            skill_type,
            skill_id,
            level,
            max_level,
            exp,
            flag,
        }
    }
}

impl GamePacket for S2cLifeSkillSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.skill_type);
        writer.write_u8(self.skill_id);
        writer.write_u8(self.level);
        writer.write_u8(self.max_level);
        writer.write_u32_le(self.exp);
        writer.write_u8(self.flag);
        writer.write_fixed_array([0u8; 5]);
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let skill_type = reader.read_u8()?;
        let skill_id = reader.read_u8()?;
        let level = reader.read_u8()?;
        let max_level = reader.read_u8()?;
        let exp = reader.read_u32_le()?;
        let flag = reader.read_u8()?;
        let _pad = reader.read_fixed_array::<5>()?;
        Ok(Self {
            skill_type,
            skill_id,
            level,
            max_level,
            exp,
            flag,
        })
    }
}

/// Add learned crafting recipe (`S2C_LifeSkillRecipeAdd`, `0x69`, 5 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004ebc70`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillRecipeAdd {
    pub recipe_id: u32,
}

impl S2cLifeSkillRecipeAdd {
    pub const OPCODE: u8 = S2cOpcode::LifeSkillRecipeAdd as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(recipe_id: u32) -> Self {
        Self { recipe_id }
    }
}

impl GamePacket for S2cLifeSkillRecipeAdd {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillRecipeAdd {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.recipe_id);
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillRecipeAdd {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        Ok(Self {
            recipe_id: reader.read_u32_le()?,
        })
    }
}

/// Remove learned crafting recipe (`S2C_LifeSkillRecipeRemove`, `0x6a`, 5 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004ebcd0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillRecipeRemove {
    pub recipe_id: u32,
}

impl S2cLifeSkillRecipeRemove {
    pub const OPCODE: u8 = S2cOpcode::LifeSkillRecipeRemove as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(recipe_id: u32) -> Self {
        Self { recipe_id }
    }
}

impl GamePacket for S2cLifeSkillRecipeRemove {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillRecipeRemove {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.recipe_id);
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillRecipeRemove {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        Ok(Self {
            recipe_id: reader.read_u32_le()?,
        })
    }
}

/// Learn life skill at level 1 (`S2C 0x32` sub `0x0a`, 6 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004e7d40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillLearnSync {
    pub skill_type: u8,
    pub skill_id: u8,
}

impl S2cLifeSkillLearnSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x0a;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(skill_type: u8, skill_id: u8) -> Self {
        Self {
            skill_type,
            skill_id,
        }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        let b = value.to_le_bytes();
        Self {
            skill_type: b[0],
            skill_id: b[1],
        }
    }

    #[inline]
    pub const fn to_raw_value(self) -> i32 {
        i32::from_le_bytes([self.skill_type, self.skill_id, 0, 0])
    }
}

impl GamePacket for S2cLifeSkillLearnSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillLearnSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.to_raw_value());
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillLearnSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Update life skill experience/value (`S2C 0x32` sub `0x0b`, 6 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004e7d8e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillUpdateSync {
    pub skill_id: u8,
    pub skill_type: u8,
    pub exp_or_val: u16,
}

impl S2cLifeSkillUpdateSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x0b;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(skill_id: u8, skill_type: u8, exp_or_val: u16) -> Self {
        Self {
            skill_id,
            skill_type,
            exp_or_val,
        }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        let b = value.to_le_bytes();
        Self {
            skill_id: b[0],
            skill_type: b[1],
            exp_or_val: u16::from_le_bytes([b[2], b[3]]),
        }
    }

    #[inline]
    pub const fn to_raw_value(self) -> i32 {
        let val = self.exp_or_val.to_le_bytes();
        i32::from_le_bytes([self.skill_id, self.skill_type, val[0], val[1]])
    }
}

impl GamePacket for S2cLifeSkillUpdateSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillUpdateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.to_raw_value());
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillUpdateSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Life skill UI notification (`S2C 0x32` sub `0x0c`, 6 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004e7df0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cLifeSkillNotifySync {
    pub p1: u8,
    pub p2: u16,
}

impl S2cLifeSkillNotifySync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x0c;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(p1: u8, p2: u16) -> Self {
        Self { p1, p2 }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        let b = value.to_le_bytes();
        Self {
            p1: b[1],
            p2: u16::from_le_bytes([b[2], b[3]]),
        }
    }

    #[inline]
    pub const fn to_raw_value(self) -> i32 {
        let p2 = self.p2.to_le_bytes();
        i32::from_le_bytes([0, self.p1, p2[0], p2[1]])
    }
}

impl GamePacket for S2cLifeSkillNotifySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cLifeSkillNotifySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.to_raw_value());
        Ok(())
    }
}

impl DecodePacket for S2cLifeSkillNotifySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Book/SubBook practice `+1` increment (`S2C 0x32` sub `0x11`, 6 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x004e8002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cBookPracticeSync {
    pub item_id: u32,
}

impl S2cBookPracticeSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x11;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(item_id: u32) -> Self {
        Self { item_id }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        Self {
            item_id: value as u32,
        }
    }
}

impl GamePacket for S2cBookPracticeSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cBookPracticeSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for S2cBookPracticeSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Life-skill gather/catch request (`C2S_CatchLifeSkill`, `0x51`, 9 bytes).
/// See `docs/evidence/f5-skill-tree-tooltip-and-level-picker.md` Addendum §1 (`0x005085e0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sCatchLifeSkill {
    pub op: u32,
    pub skill_id: u32,
}

impl C2sCatchLifeSkill {
    pub const OPCODE: u8 = C2sOpcode::CatchLifeSkill as u8;
    pub const PACKET_SIZE: usize = 9;
    pub const OP_CATCH: u32 = 1;

    #[inline]
    pub const fn new(op: u32, skill_id: u32) -> Self {
        Self { op, skill_id }
    }

    #[inline]
    pub const fn catch(skill_id: u32) -> Self {
        Self {
            op: Self::OP_CATCH,
            skill_id,
        }
    }
}

impl GamePacket for C2sCatchLifeSkill {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCatchLifeSkill {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.op);
        writer.write_u32_le(self.skill_id);
        Ok(())
    }
}

impl DecodePacket for C2sCatchLifeSkill {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let op = reader.read_u32_le()?;
        let skill_id = reader.read_u32_le()?;
        Ok(Self { op, skill_id })
    }
}
