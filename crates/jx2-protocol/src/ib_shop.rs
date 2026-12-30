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

/// Want/Give component inside `S2C 0x71` (`0x00486eb7..0x004870ba`; Type `6` item or `7..=10` currency).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.1 and Addendum (2026-12-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IbShopWireComponent {
    Item {
        genre: u8,
        detail: u8,
        particular: u16,
        count: u32,
        param: u32,
        time_limit: u32,
        exp_mul: u32,
        jinjuan_mul: u32,
    },
    Currency {
        kind: u8,
        count: u32,
    },
}

/// One item slot decoded from `S2C 0x71` (starts at a Type `3` header record).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cIbShopPageEntry {
    /// 1-based grid column (`X` in `1..=3`) at Type-3 `rec[3]`.
    pub label_type: u8,
    /// 1-based grid row (`Y` in `1..=4`) at Type-3 `rec[4]`.
    pub flag_b: u8,
    pub name: String,
    pub desc: String,
    pub wants: Vec<IbShopWireComponent>,
    pub gives: Vec<IbShopWireComponent>,
}

// See docs/evidence/ibshop-end-to-end-parity.md, Addendum (2026-12-30) §B
// (`SO2GameSvrD 0x0097a8fd..0x0097a91d`, `z_unpacked.exe 0x00755a2f..0x00755a45`).
impl S2cIbShopPageEntry {
    /// 1-based IBShop grid column (`X` in `1..=3`) carried at Type-3 `rec[3]`.
    #[must_use]
    pub const fn grid_x(&self) -> u8 {
        self.label_type
    }

    /// 1-based IBShop grid row (`Y` in `1..=4`) carried at Type-3 `rec[4]`.
    #[must_use]
    pub const fn grid_y(&self) -> u8 {
        self.flag_b
    }
}

/// IBShop page items sync (`S2C 0x71`, `VariableU32AtOffset1`, 9..=4096B; `0x00486ce0`).
/// See docs/evidence/ibshop-end-to-end-parity.md §2.1 and Addendum (2026-12-17).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct S2cIbShopPageSync {
    pub is_append: bool,
    pub page: u8,
    pub sort: u8,
    pub entries: Vec<S2cIbShopPageEntry>,
}

impl S2cIbShopPageSync {
    pub const OPCODE: u8 = S2cOpcode::IbShopPageSync as u8;
    pub const MIN_SIZE: usize = 9;
    pub const MAX_SIZE: usize = 4096;
    pub const RECORD_TYPE_HEADER: u8 = 0x03;
    pub const RECORD_TYPE_ITEM: u8 = 0x06;
    /// Min Type 3 length (`0x13` header + 2 NULs); server `0x1d + len` padding skipped via `rec[0]`.
    pub const HEADER_MIN_LEN: usize = 0x15;
    pub const COMPONENT_RECORD_LEN: usize = 0x1c;
}

impl GamePacket for S2cIbShopPageSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

fn write_component_record(
    writer: &mut PacketWriter,
    is_want: u8,
    comp: IbShopWireComponent,
) -> Result<(), ProtocolError> {
    match comp {
        IbShopWireComponent::Item {
            genre,
            detail,
            particular,
            count,
            param,
            time_limit,
            exp_mul,
            jinjuan_mul,
        } => {
            writer.write_u8(S2cIbShopPageSync::COMPONENT_RECORD_LEN as u8);
            writer.write_u8(is_want);
            writer.write_u8(S2cIbShopPageSync::RECORD_TYPE_ITEM);
            writer.write_u8(genre);
            writer.write_u8(detail);
            writer.write_u16_le(particular);
            writer.write_u32_le(count);
            writer.write_u32_le(param);
            writer.write_u32_le(time_limit);
            writer.write_u8(0);
            writer.write_u32_le(exp_mul);
            writer.write_u32_le(jinjuan_mul);
            Ok(())
        }
        IbShopWireComponent::Currency { kind, count } => {
            if !(7..=10).contains(&kind) {
                return Err(ProtocolError::InvalidField(
                    "S2C 0x71 currency kind must be 7..=10",
                ));
            }
            writer.write_u8(S2cIbShopPageSync::COMPONENT_RECORD_LEN as u8);
            writer.write_u8(is_want);
            writer.write_u8(kind);
            writer.write_fixed_array([0u8; 4]);
            writer.write_u32_le(count);
            writer.write_fixed_array([0u8; 17]);
            Ok(())
        }
    }
}

impl EncodePacket for S2cIbShopPageSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let (mut record_count, mut total_len, mut headers) = (
            0usize,
            Self::MIN_SIZE,
            Vec::with_capacity(self.entries.len()),
        );
        for e in &self.entries {
            let (name_b, desc_b) = (
                jx2_data::utf8_to_tcvn3(&e.name),
                jx2_data::utf8_to_tcvn3(&e.desc),
            );
            let hdr_len = u8::try_from(Self::HEADER_MIN_LEN + name_b.len() + desc_b.len())
                .map_err(|_| ProtocolError::InvalidField("S2C 0x71 header rec_len exceeds 255"))?;
            let comps = e.wants.len() + e.gives.len();
            record_count += 1 + comps;
            total_len += hdr_len as usize + comps * Self::COMPONENT_RECORD_LEN;
            headers.push((hdr_len, name_b, desc_b));
        }
        let rec_count_u8 = u8::try_from(record_count)
            .map_err(|_| ProtocolError::InvalidField("S2C 0x71 record_count exceeds 255"))?;
        writer.write_s2c_variable_u32_header(Self::OPCODE, total_len, Some(Self::MAX_SIZE))?;
        writer.write_u8(u8::from(self.is_append));
        writer.write_u8(rec_count_u8);
        writer.write_u8(self.page);
        writer.write_u8(self.sort);
        for (e, (hdr_len, name_b, desc_b)) in self.entries.iter().zip(headers) {
            writer.write_u8(hdr_len);
            writer.write_u8(0);
            writer.write_u8(Self::RECORD_TYPE_HEADER);
            writer.write_u8(e.label_type);
            writer.write_u8(e.flag_b);
            writer.write_fixed_array([0u8; 14]);
            writer.write_bytes(&name_b);
            writer.write_u8(0);
            writer.write_bytes(&desc_b);
            writer.write_u8(0);
            for &w in &e.wants {
                write_component_record(writer, 1, w)?;
            }
            for &g in &e.gives {
                write_component_record(writer, 0, g)?;
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cIbShopPageSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let _total = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let (is_append, record_count, page, sort) = (
            reader.read_u8()? != 0,
            reader.read_u8()? as usize,
            reader.read_u8()?,
            reader.read_u8()?,
        );
        let mut entries: Vec<S2cIbShopPageEntry> = Vec::new();
        for _ in 0..record_count {
            let rec_len = reader.read_u8()? as usize;
            if rec_len < 3 {
                return Err(ProtocolError::InvalidField("S2C 0x71 record_len < 3"));
            }
            // body[i] == wire rec[i + 1]
            let body = reader.read_bytes(rec_len - 1)?;
            let (is_want, rec_type) = (body[0] != 0, body[1]);
            match rec_type {
                Self::RECORD_TYPE_HEADER => {
                    if rec_len < Self::HEADER_MIN_LEN {
                        return Err(ProtocolError::InvalidField(
                            "S2C 0x71 Type 3 record_len < 0x15",
                        ));
                    }
                    let (name, desc) = read_two_nul_strings(&body[0x12..])?;
                    entries.push(S2cIbShopPageEntry {
                        label_type: body[2],
                        flag_b: body[3],
                        name,
                        desc,
                        wants: Vec::new(),
                        gives: Vec::new(),
                    });
                }
                Self::RECORD_TYPE_ITEM => {
                    if rec_len < Self::COMPONENT_RECORD_LEN {
                        return Err(ProtocolError::InvalidField(
                            "S2C 0x71 Type 6 record_len < 0x1c",
                        ));
                    }
                    if let Some(cur) = entries.last_mut() {
                        let u32_at = |o: usize| {
                            u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]])
                        };
                        let comp = IbShopWireComponent::Item {
                            genre: body[2],
                            detail: body[3],
                            particular: u16::from_le_bytes([body[4], body[5]]),
                            count: u32_at(6),
                            param: u32_at(10),
                            time_limit: u32_at(14),
                            exp_mul: u32_at(19),
                            jinjuan_mul: u32_at(23),
                        };
                        if is_want {
                            cur.wants.push(comp);
                        } else {
                            cur.gives.push(comp);
                        }
                    }
                }
                7..=10 => {
                    if rec_len < Self::COMPONENT_RECORD_LEN {
                        return Err(ProtocolError::InvalidField(
                            "S2C 0x71 currency record_len < 0x1c",
                        ));
                    }
                    if let Some(cur) = entries.last_mut() {
                        let comp = IbShopWireComponent::Currency {
                            kind: rec_type,
                            count: u32::from_le_bytes([body[6], body[7], body[8], body[9]]),
                        };
                        if is_want {
                            cur.wants.push(comp);
                        } else {
                            cur.gives.push(comp);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(Self {
            is_append,
            page,
            sort,
            entries,
        })
    }
}
