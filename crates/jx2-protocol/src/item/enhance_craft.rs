use crate::codec::{
    read_c2s_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::C2sOpcode;

use super::read_fixed_header;

/// Socket / beset item (`C2S 0x2c`, Fixed 17 B). Legacy anchor: `z_unpacked.exe 0x00507de0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sItemBeset {
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub param4: u32,
}

impl C2sItemBeset {
    pub const OPCODE: u8 = C2sOpcode::ItemBeset as u8;
    pub const PACKET_SIZE: usize = 17;
}

impl GamePacket for C2sItemBeset {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sItemBeset {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        writer.write_u32_le(self.param3);
        writer.write_u32_le(self.param4);
        Ok(())
    }
}

impl DecodePacket for C2sItemBeset {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param1: reader.read_u32_le()?,
            param2: reader.read_u32_le()?,
            param3: reader.read_u32_le()?,
            param4: reader.read_u32_le()?,
        })
    }
}

/// Identify item request (`C2S 0x2d`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x00508590`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sIdentifyItem {
    pub item_id: u32,
}

impl C2sIdentifyItem {
    pub const OPCODE: u8 = C2sOpcode::IdentifyItem as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sIdentifyItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sIdentifyItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for C2sIdentifyItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            item_id: reader.read_u32_le()?,
        })
    }
}

/// Item compose request (`C2S 0x2e`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x00507e40`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sItemCompose {
    pub param_lo: u16,
    pub param_hi: u16,
}

impl C2sItemCompose {
    pub const OPCODE: u8 = C2sOpcode::ItemCompose as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sItemCompose {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sItemCompose {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u16_le(self.param_lo);
        writer.write_u16_le(self.param_hi);
        Ok(())
    }
}

impl DecodePacket for C2sItemCompose {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param_lo: reader.read_u16_le()?,
            param_hi: reader.read_u16_le()?,
        })
    }
}

/// Item enhance v2 (`C2S 0x30`, Fixed 2 B). Legacy anchor: `z_unpacked.exe 0x00507eb0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sItemEnhance2 {
    pub param: u8,
}

impl C2sItemEnhance2 {
    pub const OPCODE: u8 = C2sOpcode::ItemEnhance2 as u8;
    pub const PACKET_SIZE: usize = 2;
}

impl GamePacket for C2sItemEnhance2 {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sItemEnhance2 {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sItemEnhance2 {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param: reader.read_u8()?,
        })
    }
}

/// Clean enhance v2 room (`C2S 0x31`, Fixed 4 B). Legacy anchor: `z_unpacked.exe 0x00507f10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sCleanEnhance2Room {
    pub param1: u8,
    pub param2: u16,
}

impl C2sCleanEnhance2Room {
    pub const OPCODE: u8 = C2sOpcode::CleanEnhance2Room as u8;
    pub const PACKET_SIZE: usize = 4;
}

impl GamePacket for C2sCleanEnhance2Room {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCleanEnhance2Room {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.param1);
        writer.write_u16_le(self.param2);
        Ok(())
    }
}

impl DecodePacket for C2sCleanEnhance2Room {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param1: reader.read_u8()?,
            param2: reader.read_u16_le()?,
        })
    }
}

/// Stone epurate request (`C2S 0x32`, Fixed 13 B). Legacy anchor: `z_unpacked.exe 0x00508210`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sStoneEpurate {
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
}

impl C2sStoneEpurate {
    pub const OPCODE: u8 = C2sOpcode::StoneEpurate as u8;
    pub const PACKET_SIZE: usize = 13;
}

impl GamePacket for C2sStoneEpurate {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStoneEpurate {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        writer.write_u32_le(self.param3);
        Ok(())
    }
}

impl DecodePacket for C2sStoneEpurate {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param1: reader.read_u32_le()?,
            param2: reader.read_u32_le()?,
            param3: reader.read_u32_le()?,
        })
    }
}

/// Material epurate request (`C2S 0x33`, Fixed 4 B). Legacy anchor: `z_unpacked.exe 0x00508270`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sStuffEpurate {
    pub param1: u8,
    pub param2: u8,
    pub param3: u8,
}

impl C2sStuffEpurate {
    pub const OPCODE: u8 = C2sOpcode::StuffEpurate as u8;
    pub const PACKET_SIZE: usize = 4;
}

impl GamePacket for C2sStuffEpurate {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStuffEpurate {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.param1);
        writer.write_u8(self.param2);
        writer.write_u8(self.param3);
        Ok(())
    }
}

impl DecodePacket for C2sStuffEpurate {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            param1: reader.read_u8()?,
            param2: reader.read_u8()?,
            param3: reader.read_u8()?,
        })
    }
}

/// LingShi compose (`C2S 0x50`, Fixed 41 B). Legacy anchor: `z_unpacked.exe 0x0050d840`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sLingShiCompose {
    pub item_ids: [u32; 10],
}

impl C2sLingShiCompose {
    pub const OPCODE: u8 = C2sOpcode::LingShiCompose as u8;
    pub const PACKET_SIZE: usize = 41;
}

impl GamePacket for C2sLingShiCompose {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sLingShiCompose {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        for id in self.item_ids {
            writer.write_u32_le(id);
        }
        Ok(())
    }
}

impl DecodePacket for C2sLingShiCompose {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let mut item_ids = [0u32; 10];
        for slot in &mut item_ids {
            *slot = reader.read_u32_le()?;
        }
        Ok(Self { item_ids })
    }
}

/// Bagua suit operation (`C2S 0x58`, Fixed 66 B). Legacy anchor: `z_unpacked.exe 0x0050c2f0..0x0050c4e8`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sBaGuaSuit {
    /// `sub = 0` (`0x0050c32d`): `+0x02 u32 param`, `+0x06..+0x42` padding.
    Sub0 { param: u32, padding: [u8; 60] },
    /// `sub = 1` (`0x0050c3df`): `+0x02..+0x42` padding.
    Sub1 { padding: [u8; 64] },
    /// `sub = 2` (`0x0050c459`): `+0x06..+0x16` 4x `u32` params, `+0x1a..+0x42` 10x `u32` item IDs.
    Sub2 {
        reserved_02: u32,
        params: [u32; 4],
        reserved_16: u32,
        item_ids: [u32; 10],
    },
    /// Any unverified `sub != 0..=2`.
    Unknown { sub_cmd: u8, payload: [u8; 64] },
}

impl C2sBaGuaSuit {
    pub const OPCODE: u8 = C2sOpcode::BaGuaSuit as u8;
    pub const PACKET_SIZE: usize = 66;
}

impl GamePacket for C2sBaGuaSuit {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sBaGuaSuit {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        match self {
            Self::Sub0 { param, padding } => {
                writer.write_u8(0);
                writer.write_u32_le(*param);
                writer.write_fixed_array(*padding);
            }
            Self::Sub1 { padding } => {
                writer.write_u8(1);
                writer.write_fixed_array(*padding);
            }
            Self::Sub2 {
                reserved_02,
                params,
                reserved_16,
                item_ids,
            } => {
                writer.write_u8(2);
                writer.write_u32_le(*reserved_02);
                for p in params {
                    writer.write_u32_le(*p);
                }
                writer.write_u32_le(*reserved_16);
                for id in item_ids {
                    writer.write_u32_le(*id);
                }
            }
            Self::Unknown { sub_cmd, payload } => {
                writer.write_u8(*sub_cmd);
                writer.write_fixed_array(*payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for C2sBaGuaSuit {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0 => Ok(Self::Sub0 {
                param: reader.read_u32_le()?,
                padding: reader.read_fixed_array::<60>()?,
            }),
            1 => Ok(Self::Sub1 {
                padding: reader.read_fixed_array::<64>()?,
            }),
            2 => {
                let reserved_02 = reader.read_u32_le()?;
                let mut params = [0u32; 4];
                for p in &mut params {
                    *p = reader.read_u32_le()?;
                }
                let reserved_16 = reader.read_u32_le()?;
                let mut item_ids = [0u32; 10];
                for id in &mut item_ids {
                    *id = reader.read_u32_le()?;
                }
                Ok(Self::Sub2 {
                    reserved_02,
                    params,
                    reserved_16,
                    item_ids,
                })
            }
            other => Ok(Self::Unknown {
                sub_cmd: other,
                payload: reader.read_fixed_array::<64>()?,
            }),
        }
    }
}

/// Sword collector upgrade (`C2S 0x59`, Fixed 1 B). Legacy anchor: `z_unpacked.exe 0x005d8060`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sSwordCollectorUpgrade;

impl C2sSwordCollectorUpgrade {
    pub const OPCODE: u8 = C2sOpcode::SwordCollectorUpgrade as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sSwordCollectorUpgrade {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSwordCollectorUpgrade {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sSwordCollectorUpgrade {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self)
    }
}

/// Sword collector clean (`C2S 0x5a`, Fixed 1 B). Legacy anchor: `z_unpacked.exe 0x005d80c0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sSwordCollectorClean;

impl C2sSwordCollectorClean {
    pub const OPCODE: u8 = C2sOpcode::SwordCollectorClean as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sSwordCollectorClean {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSwordCollectorClean {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sSwordCollectorClean {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self)
    }
}

/// Compose Siling mount begin (`C2S 0x61`, Fixed 1 B). Legacy anchor: `z_unpacked.exe 0x005d37c0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sComposeSilingMountBegin;

impl C2sComposeSilingMountBegin {
    pub const OPCODE: u8 = C2sOpcode::ComposeSilingMountBegin as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sComposeSilingMountBegin {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sComposeSilingMountBegin {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sComposeSilingMountBegin {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self)
    }
}

/// Compose Siling mount cancel (`C2S 0x62`, Fixed 1 B). Legacy anchor: `z_unpacked.exe 0x005d3820`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sComposeSilingMountCancel;

impl C2sComposeSilingMountCancel {
    pub const OPCODE: u8 = C2sOpcode::ComposeSilingMountCancel as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sComposeSilingMountCancel {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sComposeSilingMountCancel {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sComposeSilingMountCancel {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self)
    }
}

/// Collection operation (`C2S 0x64`, Fixed 40 B). Legacy anchor: `z_unpacked.exe 0x00507f80..0x0050815e`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sCollectionOper {
    pub sub_cmd: u8,
    pub mode: u8,
    pub target_id: u32,
    pub extra_flag: u8,
    pub tail_32: [u8; 32],
}

impl C2sCollectionOper {
    pub const OPCODE: u8 = C2sOpcode::CollectionOper as u8;
    pub const PACKET_SIZE: usize = 40;
    /// See docs/evidence/character-progression-systems-parity.md (§1.1).
    pub const SUB_COLLECT: u8 = 0x00;
    pub const SUB_WITHDRAW: u8 = 0x01;
    pub const SUB_EXHIBIT: u8 = 0x02;
    pub const SUB_RENAME: u8 = 0x03;

    #[must_use]
    pub fn collect(mode: u8, target_id: u32, extra_flag: u8, tail_12: Option<[u8; 12]>) -> Self {
        let mut tail_32 = [0u8; 32];
        if mode == 1 {
            if let Some(tail) = tail_12 {
                tail_32[..12].copy_from_slice(&tail);
            }
        }
        Self {
            sub_cmd: Self::SUB_COLLECT,
            mode,
            target_id,
            extra_flag,
            tail_32,
        }
    }

    #[must_use]
    pub fn withdraw(mode: u8, target_id: u32, tail_12: Option<[u8; 12]>) -> Self {
        let mut tail_32 = [0u8; 32];
        if mode == 1 {
            if let Some(tail) = tail_12 {
                tail_32[..12].copy_from_slice(&tail);
            }
        }
        Self {
            sub_cmd: Self::SUB_WITHDRAW,
            mode,
            target_id,
            extra_flag: 0,
            tail_32,
        }
    }

    #[must_use]
    pub fn exhibit(mode: u8, target_id: u32) -> Self {
        Self {
            sub_cmd: Self::SUB_EXHIBIT,
            mode,
            target_id,
            extra_flag: 0,
            tail_32: [0u8; 32],
        }
    }

    #[must_use]
    pub fn rename(mode: u8, target_id: u32, name: &str) -> Self {
        let mut tail_32 = [0u8; 32];
        let bytes = name.as_bytes();
        let copy_len = bytes.len().min(31);
        tail_32[..copy_len].copy_from_slice(&bytes[..copy_len]);
        tail_32[31] = 0;
        Self {
            sub_cmd: Self::SUB_RENAME,
            mode,
            target_id,
            extra_flag: 0,
            tail_32,
        }
    }
}

impl GamePacket for C2sCollectionOper {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCollectionOper {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_cmd);
        writer.write_u8(self.mode);
        writer.write_u32_le(self.target_id);
        writer.write_u8(self.extra_flag);
        writer.write_fixed_array(self.tail_32);
        Ok(())
    }
}

impl DecodePacket for C2sCollectionOper {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            sub_cmd: reader.read_u8()?,
            mode: reader.read_u8()?,
            target_id: reader.read_u32_le()?,
            extra_flag: reader.read_u8()?,
            tail_32: reader.read_fixed_array::<32>()?,
        })
    }
}

/// Identify left pearl (`C2S 0x6b`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x0050d190`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sIdentifyLeftPearl {
    pub item_id: u32,
}

impl C2sIdentifyLeftPearl {
    pub const OPCODE: u8 = C2sOpcode::IdentifyLeftPearl as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sIdentifyLeftPearl {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sIdentifyLeftPearl {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for C2sIdentifyLeftPearl {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            item_id: reader.read_u32_le()?,
        })
    }
}

/// Quench left pearl (`C2S 0x6c`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x0050d210`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sQuenchLeftPearl {
    pub item_id: u32,
}

impl C2sQuenchLeftPearl {
    pub const OPCODE: u8 = C2sOpcode::QuenchLeftPearl as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sQuenchLeftPearl {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sQuenchLeftPearl {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for C2sQuenchLeftPearl {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        Ok(Self {
            item_id: reader.read_u32_le()?,
        })
    }
}

/// Disassemble left pearls (`C2S 0x6d`, `wLength = 9 + 4*count`, total `10 + 4*count`).
/// Legacy anchor: `z_unpacked.exe 0x0050d290`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sDisassembleLeftPearl {
    pub item_ids: Vec<u32>,
}

impl C2sDisassembleLeftPearl {
    pub const OPCODE: u8 = C2sOpcode::DisassembleLeftPearl as u8;
    pub const HEADER_SIZE: usize = 9;
    pub const MIN_PACKET_SIZE: usize = Self::HEADER_SIZE + 1;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for C2sDisassembleLeftPearl {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sDisassembleLeftPearl {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let total_len = Self::MIN_PACKET_SIZE + self.item_ids.len() * 4;
        if total_len > Self::MAX_PACKET_SIZE {
            return Err(ProtocolError::PacketTooLarge {
                actual: total_len,
                max: Self::MAX_PACKET_SIZE,
            });
        }
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le((total_len - 1) as u32);
        writer.write_u32_le(self.item_ids.len() as u32);
        for &id in &self.item_ids {
            writer.write_u32_le(id);
        }
        writer.write_u8(0);
        Ok(())
    }
}

impl DecodePacket for C2sDisassembleLeftPearl {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Self::MAX_PACKET_SIZE,
        )?;
        let count = reader.read_u32_le()? as usize;
        let expected_len = Self::MIN_PACKET_SIZE.saturating_add(count.saturating_mul(4));
        if total_len != expected_len {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: expected_len,
                actual: total_len,
            });
        }
        let mut item_ids = Vec::with_capacity(count);
        for _ in 0..count {
            item_ids.push(reader.read_u32_le()?);
        }
        let _pad = reader.read_u8()?;
        Ok(Self { item_ids })
    }
}
