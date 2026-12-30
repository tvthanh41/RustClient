use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::read_fixed_header;

/// Item ID + copper price pair used by `C2S 0x42` (`StallMarkPrice`) and `S2C 0x5b` (`StallRestoreSync`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StallItemPrice {
    pub item_id: u32,
    pub price: u32,
}

impl StallItemPrice {
    #[inline]
    pub const fn new(item_id: u32, price: u32) -> Self {
        Self { item_id, price }
    }
}

/// Set stall banner text (`C2S_StallSetSellAdv`, `0x41`, 33 bytes: 32-B NUL-padded TCVN3).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0050b740` / `0x00669fde`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sStallSetSellAdv {
    pub adv: String,
}

impl C2sStallSetSellAdv {
    pub const OPCODE: u8 = C2sOpcode::StallSetSellAdv as u8;
    pub const PACKET_SIZE: usize = 33;
    pub const MAX_ADV_BYTES: usize = 32;

    #[inline]
    pub fn new(adv: impl Into<String>) -> Self {
        Self { adv: adv.into() }
    }
}

impl GamePacket for C2sStallSetSellAdv {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStallSetSellAdv {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_tcvn3_str(&self.adv, Self::MAX_ADV_BYTES);
        Ok(())
    }
}

impl DecodePacket for C2sStallSetSellAdv {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let adv = reader.read_fixed_tcvn3_str(Self::MAX_ADV_BYTES)?;
        Ok(Self { adv })
    }
}

/// Mark stall prices (`C2S_StallMarkPrice`, `0x42`, `VariableU32AtOffset1`, `1..=7` items).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0050b7d0` / `0x0066a014`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sStallMarkPrice {
    pub items: Vec<StallItemPrice>,
}

impl C2sStallMarkPrice {
    pub const OPCODE: u8 = C2sOpcode::StallMarkPrice as u8;
    pub const HEADER_SIZE: usize = 9;
    pub const MIN_ITEMS: usize = 1;
    pub const MAX_ITEMS: usize = 7;
    pub const MIN_SIZE: usize = 17;
    pub const MAX_SIZE: usize = 65;

    #[inline]
    pub fn new(items: Vec<StallItemPrice>) -> Result<Self, ProtocolError> {
        if items.is_empty() || items.len() > Self::MAX_ITEMS {
            return Err(ProtocolError::InvalidField(
                "C2sStallMarkPrice item count must be in 1..=7",
            ));
        }
        Ok(Self { items })
    }
}

impl GamePacket for C2sStallMarkPrice {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStallMarkPrice {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.items.is_empty() || self.items.len() > Self::MAX_ITEMS {
            return Err(ProtocolError::InvalidField(
                "C2sStallMarkPrice item count must be in 1..=7",
            ));
        }
        let total_len = Self::HEADER_SIZE + self.items.len() * 8;
        writer.write_s2c_variable_u32_header(Self::OPCODE, total_len, Some(Self::MAX_SIZE))?;
        write_stall_items(writer, &self.items);
        Ok(())
    }
}

impl DecodePacket for C2sStallMarkPrice {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len =
            read_c2s_variable_u32_header(reader, Self::OPCODE, Self::MIN_SIZE, Self::MAX_SIZE)?;
        let items = read_stall_items(
            reader,
            Self::OPCODE,
            total_len,
            Self::HEADER_SIZE,
            Self::MIN_ITEMS,
            Self::MAX_ITEMS,
            "C2sStallMarkPrice item count must be in 1..=7",
        )?;
        Ok(Self { items })
    }
}

/// Open or close seller's stall (`C2S_StallSetSellState`, `0x43`, 5 bytes: `u32 open_flag`).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0050b8e0` / `0x0066a0b0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sStallSetSellState {
    pub open_flag: u32,
}

impl C2sStallSetSellState {
    pub const OPCODE: u8 = C2sOpcode::StallSetSellState as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(open_flag: u32) -> Self {
        Self { open_flag }
    }
}

impl GamePacket for C2sStallSetSellState {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStallSetSellState {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.open_flag);
        Ok(())
    }
}

impl DecodePacket for C2sStallSetSellState {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let open_flag = reader.read_u32_le()?;
        Ok(Self { open_flag })
    }
}

/// Request buyer view of a seller's stall (`C2S_StallViewStall`, `0x44`, 5 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0050b940` / `0x0066a0f2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sStallViewStall {
    pub seller_dw_id: u32,
}

impl C2sStallViewStall {
    pub const OPCODE: u8 = C2sOpcode::StallViewStall as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(seller_dw_id: u32) -> Self {
        Self { seller_dw_id }
    }
}

impl GamePacket for C2sStallViewStall {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStallViewStall {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.seller_dw_id);
        Ok(())
    }
}

impl DecodePacket for C2sStallViewStall {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let seller_dw_id = reader.read_u32_le()?;
        Ok(Self { seller_dw_id })
    }
}

/// Buy one item from a stall at `expected_price` (`C2S_StallBuy`, `0x45`, 13 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0050b9a0` / `0x0066a12c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sStallBuy {
    pub seller_dw_id: u32,
    pub item_id: u32,
    pub expected_price: u32,
}

impl C2sStallBuy {
    pub const OPCODE: u8 = C2sOpcode::StallBuy as u8;
    pub const PACKET_SIZE: usize = 13;

    #[inline]
    pub const fn new(seller_dw_id: u32, item_id: u32, expected_price: u32) -> Self {
        Self {
            seller_dw_id,
            item_id,
            expected_price,
        }
    }
}

impl GamePacket for C2sStallBuy {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sStallBuy {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.seller_dw_id);
        writer.write_u32_le(self.item_id);
        writer.write_u32_le(self.expected_price);
        Ok(())
    }
}

impl DecodePacket for C2sStallBuy {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let seller_dw_id = reader.read_u32_le()?;
        let item_id = reader.read_u32_le()?;
        let expected_price = reader.read_u32_le()?;
        Ok(Self {
            seller_dw_id,
            item_id,
            expected_price,
        })
    }
}

/// Broadcast stall banner update (`S2C_StallAdvSync`, `0x59`, 37 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0064fab6` / `0x004ecdb0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cStallAdvSync {
    pub npc_dw_id: u32,
    pub adv: String,
}

impl S2cStallAdvSync {
    pub const OPCODE: u8 = S2cOpcode::StallAdvSync as u8;
    pub const PACKET_SIZE: usize = 37;
    pub const MAX_ADV_BYTES: usize = 32;

    #[inline]
    pub fn new(npc_dw_id: u32, adv: impl Into<String>) -> Self {
        Self {
            npc_dw_id,
            adv: adv.into(),
        }
    }
}

impl GamePacket for S2cStallAdvSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cStallAdvSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.npc_dw_id);
        writer.write_fixed_tcvn3_str(&self.adv, Self::MAX_ADV_BYTES);
        Ok(())
    }
}

impl DecodePacket for S2cStallAdvSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let npc_dw_id = reader.read_u32_le()?;
        let adv = reader.read_fixed_tcvn3_str(Self::MAX_ADV_BYTES)?;
        Ok(Self { npc_dw_id, adv })
    }
}

/// Login/reconnect stall banner and Room `7` prices restore (`S2C_StallRestoreSync`, `0x5b`, `VariableU32AtOffset1`).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0064fc42` / `0x004ece20`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cStallRestoreSync {
    pub adv: String,
    pub items: Vec<StallItemPrice>,
}

impl S2cStallRestoreSync {
    pub const OPCODE: u8 = S2cOpcode::StallRestoreSync as u8;
    pub const MAX_ADV_BYTES: usize = 32;
    pub const HEADER_SIZE: usize = 41;
    pub const MAX_ITEMS: usize = 35;
    pub const MIN_SIZE: usize = 41;
    pub const MAX_SIZE: usize = 321;

    #[inline]
    pub fn new(adv: impl Into<String>, items: Vec<StallItemPrice>) -> Result<Self, ProtocolError> {
        if items.len() > Self::MAX_ITEMS {
            return Err(ProtocolError::InvalidField(
                "S2cStallRestoreSync item count must be <= 35",
            ));
        }
        Ok(Self {
            adv: adv.into(),
            items,
        })
    }
}

impl GamePacket for S2cStallRestoreSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cStallRestoreSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.items.len() > Self::MAX_ITEMS {
            return Err(ProtocolError::InvalidField(
                "S2cStallRestoreSync item count must be <= 35",
            ));
        }
        let total_len = Self::HEADER_SIZE + self.items.len() * 8;
        writer.write_s2c_variable_u32_header(Self::OPCODE, total_len, Some(Self::MAX_SIZE))?;
        writer.write_fixed_tcvn3_str(&self.adv, Self::MAX_ADV_BYTES);
        write_stall_items(writer, &self.items);
        Ok(())
    }
}

impl DecodePacket for S2cStallRestoreSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let adv = reader.read_fixed_tcvn3_str(Self::MAX_ADV_BYTES)?;
        let items = read_stall_items(
            reader,
            Self::OPCODE,
            total_len,
            Self::HEADER_SIZE,
            0,
            Self::MAX_ITEMS,
            "S2cStallRestoreSync item count must be <= 35",
        )?;
        Ok(Self { adv, items })
    }
}

fn write_stall_items(writer: &mut PacketWriter, items: &[StallItemPrice]) {
    writer.write_u32_le(items.len() as u32);
    for item in items {
        writer.write_u32_le(item.item_id);
        writer.write_u32_le(item.price);
    }
}

fn read_stall_items(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    total_len: usize,
    header_size: usize,
    min_count: usize,
    max_count: usize,
    err_msg: &'static str,
) -> Result<Vec<StallItemPrice>, ProtocolError> {
    let count = reader.read_u32_le()? as usize;
    if count < min_count || count > max_count {
        return Err(ProtocolError::InvalidField(err_msg));
    }
    let expected_len = header_size + count * 8;
    if total_len != expected_len {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected: expected_len,
            actual: total_len,
        });
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let item_id = reader.read_u32_le()?;
        let price = reader.read_u32_le()?;
        items.push(StallItemPrice { item_id, price });
    }
    Ok(items)
}
