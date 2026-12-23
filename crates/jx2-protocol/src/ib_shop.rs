use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;

/// Reads two consecutive NUL-terminated GBK/TCVN3 strings (`name\0desc\0`).
pub(crate) fn read_two_nul_strings(slice: &[u8]) -> Result<(String, String), ProtocolError> {
    let n1 = slice
        .iter()
        .position(|&b| b == 0)
        .ok_or(ProtocolError::InvalidField(
            "missing NUL terminator for IBShop name",
        ))?;
    let rest = &slice[n1 + 1..];
    let n2 = rest
        .iter()
        .position(|&b| b == 0)
        .ok_or(ProtocolError::InvalidField(
            "missing NUL terminator for IBShop desc",
        ))?;
    Ok((
        jx2_data::decode_text(&slice[..n1]),
        jx2_data::decode_text(&rest[..n2]),
    ))
}

/// One category entry in `S2C 0x74` (`SO2GameSvrD 0x0097a55c`).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cIbShopSortEntry {
    pub page_count: u32,
    pub name: String,
    pub desc: String,
}

/// IBShop sort list sync (`S2C 0x74`, `VariableU32AtOffset1`, 6..=4096B; `0x00486af0`).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.1.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct S2cIbShopSortListSync {
    pub sorts: Vec<S2cIbShopSortEntry>,
}

impl S2cIbShopSortListSync {
    pub const OPCODE: u8 = S2cOpcode::IbShopSortListSync as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 4096;
    pub const ENTRY_MIN_LEN: usize = 7;
}

impl GamePacket for S2cIbShopSortListSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cIbShopSortListSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let sort_count = u8::try_from(self.sorts.len())
            .map_err(|_| ProtocolError::InvalidField("S2C 0x74 sort_count exceeds 255"))?;
        let (mut entries, mut total_len) = (Vec::with_capacity(self.sorts.len()), Self::MIN_SIZE);
        for e in &self.sorts {
            let (name_b, desc_b) = (
                jx2_data::utf8_to_tcvn3(&e.name),
                jx2_data::utf8_to_tcvn3(&e.desc),
            );
            let len = u8::try_from(Self::ENTRY_MIN_LEN + name_b.len() + desc_b.len())
                .map_err(|_| ProtocolError::InvalidField("S2C 0x74 entry_len exceeds 255"))?;
            total_len += len as usize;
            entries.push((len, e.page_count, name_b, desc_b));
        }
        writer.write_s2c_variable_u32_header(Self::OPCODE, total_len, Some(Self::MAX_SIZE))?;
        writer.write_u8(sort_count);
        for (len, page_count, name_b, desc_b) in entries {
            writer.write_u8(len);
            writer.write_u32_le(page_count);
            writer.write_bytes(&name_b);
            writer.write_u8(0);
            writer.write_bytes(&desc_b);
            writer.write_u8(0);
        }
        Ok(())
    }
}

impl DecodePacket for S2cIbShopSortListSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let _total = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sort_count = reader.read_u8()? as usize;
        let mut sorts = Vec::with_capacity(sort_count);
        for _ in 0..sort_count {
            let entry_len = reader.read_u8()? as usize;
            if entry_len < Self::ENTRY_MIN_LEN {
                return Err(ProtocolError::InvalidField("S2C 0x74 entry_len < 7"));
            }
            let body = reader.read_bytes(entry_len - 1)?;
            let page_count = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
            let (name, desc) = read_two_nul_strings(&body[4..])?;
            sorts.push(S2cIbShopSortEntry {
                page_count,
                name,
                desc,
            });
        }
        Ok(Self { sorts })
    }
}

/// Server-triggered IBShop open notice (`S2C 0x32` sub `0x24`, 6B; `0x004e8545`).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct S2cOpenIbShopSync {
    pub raw_value: u32,
}

impl S2cOpenIbShopSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x24;
    pub const PACKET_SIZE: usize = 6;

    #[must_use]
    #[inline]
    pub const fn new(raw_value: u32) -> Self {
        Self { raw_value }
    }

    #[must_use]
    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        Self {
            raw_value: value as u32,
        }
    }
}

impl GamePacket for S2cOpenIbShopSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cOpenIbShopSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u32_le(self.raw_value);
        Ok(())
    }
}

impl DecodePacket for S2cOpenIbShopSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual = reader.remaining();
        if actual != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual,
            });
        }
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let sub = reader.read_u8()?;
        if sub != Self::SUB_TYPE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: sub,
            });
        }
        Ok(Self::new(reader.read_u32_le()?))
    }
}
