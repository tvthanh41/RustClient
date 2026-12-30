use std::fmt;

use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::read_fixed_header;

/// Raw item room and cell coordinates. Legacy anchor: 0x0064bdb5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ItemGridCoord {
    pub room: u8,
    pub x: u8,
    pub y: u8,
}

impl ItemGridCoord {
    #[inline]
    pub const fn new(room: u8, x: u8, y: u8) -> Self {
        Self { room, x, y }
    }
}

/// Item sync with trailing custom bytes (`S2C 0x31`, `z_unpacked.exe 0x004e6450`).
/// See `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 3.
///
/// Base size: **97 bytes** (`0x61`), plus optional trailing bytes (`custom_tail`).
/// - `+0x29..+0x2b`: `u16 cur_durability` (stack count for `genre != 0`, `KItem+0x72`)
/// - `+0x2b..+0x2d`: `u16 lingqi` (or suit ID hi/lo half when `bit_flags & 0x10000 != 0`)
/// - `+0x2d..+0x2f`: `u16 max_lingqi` (or suit ID hi/lo half when `bit_flags & 0x10000 != 0`)
/// - `+0x37`: `u8 timeout_flag` (nonzero -> `0x0052ee20` -> `0x004b3a00(item, 0x4888a6ff)`, else `0`, at `[item+0xc18]`)
/// - `+0x38..+0x54`: `[u8; 28] generator_param` (raw array; no field-level consumer in `0x004e6450`)
/// - `+0x54..+0x58`: `u32 expiration_timeout` (`0x004b3a00(item, DWORD [pkt+0x54])` at `[item+0xc18]`)
/// - `+0x58..+0x5e`: `[u8; 6] extra_param` (raw array; no field-level consumer in `0x004e6450`)
/// - `+0x5e..+0x61`: `coord: ItemGridCoord` (room, x, y)
/// - `+0x61..`: `custom_tail: Vec<u8>` (formatted into `[item+0xbe8]` via `0x004b39b0`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cItemSync {
    pub item_id: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub level: u32,
    pub series: u8,
    pub luck: u32,
    pub magic_level: [u16; 3],
    pub magic_value: [u16; 3],
    pub bit_flags: u32,
    pub enhance: u8,
    pub max_durability: u16,
    pub cur_durability: u16,
    /// Wire `+0x2b..+0x2d`: lingqi (or suit ID hi/lo half when `bit_flags & 0x10000 != 0`).
    pub lingqi: u16,
    /// Wire `+0x2d..+0x2f`: max lingqi (or suit ID hi/lo half when `bit_flags & 0x10000 != 0`).
    pub max_lingqi: u16,
    pub expire_time: u32,
    pub price: u32,
    /// Wire `+0x37`: nonzero sets `[item+0xc18]` via `0x0052ee20 -> 0x004b3a00(item, 0x4888a6ff)`, else `0`.
    pub timeout_flag: u8,
    /// Wire `+0x38..+0x54`: raw generator parameters (no field-level consumer in `0x004e6450`).
    pub generator_param: [u8; 28],
    /// Wire `+0x54..+0x58`: expiration/timeout written via `0x004b3a00` to `[item+0xc18]`.
    pub expiration_timeout: u32,
    /// Wire `+0x58..+0x5e`: raw extra parameters (no field-level consumer in `0x004e6450`).
    pub extra_param: [u8; 6],
    pub coord: ItemGridCoord,
    /// Wire `+0x61..`: trailing bytes formatted into `[item+0xbe8]` via `0x004b39b0`.
    pub custom_tail: Vec<u8>,
}

impl S2cItemSync {
    pub const OPCODE: u8 = S2cOpcode::ItemSync as u8;
    pub const BASE_PACKET_SIZE: usize = 97;
    pub const MAX_PACKET_SIZE: usize = 512;

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        item_id: u32,
        genre: u8,
        detail: u8,
        particular: u16,
        level: u32,
        series: u8,
        coord: ItemGridCoord,
    ) -> Self {
        Self {
            item_id,
            genre,
            detail,
            particular,
            level,
            series,
            luck: 0,
            magic_level: [0; 3],
            magic_value: [0; 3],
            bit_flags: 0,
            enhance: 0,
            max_durability: 100,
            cur_durability: 100,
            lingqi: 1,
            max_lingqi: 1,
            expire_time: 0,
            price: 0,
            timeout_flag: 0,
            generator_param: [0; 28],
            expiration_timeout: 0,
            extra_param: [0; 6],
            coord,
            custom_tail: Vec::new(),
        }
    }
}

impl GamePacket for S2cItemSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cItemSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let total_len = Self::BASE_PACKET_SIZE + self.custom_tail.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u32_le(self.item_id);
        writer.write_u8(self.genre);
        writer.write_u8(self.detail);
        writer.write_u16_le(self.particular);
        writer.write_u32_le(self.level);
        writer.write_u8(self.series);
        writer.write_u32_le(self.luck);

        for &val in &self.magic_level {
            writer.write_u16_le(val);
        }
        for &val in &self.magic_value {
            writer.write_u16_le(val);
        }

        writer.write_u32_le(self.bit_flags);
        writer.write_u8(self.enhance);
        writer.write_u16_le(self.max_durability);
        writer.write_u16_le(self.cur_durability);
        writer.write_u16_le(self.lingqi);
        writer.write_u16_le(self.max_lingqi);
        writer.write_u32_le(self.expire_time);
        writer.write_u32_le(self.price);
        writer.write_u8(self.timeout_flag);
        writer.write_fixed_array(self.generator_param);
        writer.write_u32_le(self.expiration_timeout);
        writer.write_fixed_array(self.extra_param);
        writer.write_u8(self.coord.room);
        writer.write_u8(self.coord.x);
        writer.write_u8(self.coord.y);
        writer.write_bytes(&self.custom_tail);

        Ok(())
    }
}

impl DecodePacket for S2cItemSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::BASE_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;

        let item_id = reader.read_u32_le()?;
        let genre = reader.read_u8()?;
        let detail = reader.read_u8()?;
        let particular = reader.read_u16_le()?;
        let level = reader.read_u32_le()?;
        let series = reader.read_u8()?;
        let luck = reader.read_u32_le()?;

        let mut magic_level = [0u16; 3];
        for ml in &mut magic_level {
            *ml = reader.read_u16_le()?;
        }
        let mut magic_value = [0u16; 3];
        for mv in &mut magic_value {
            *mv = reader.read_u16_le()?;
        }

        let bit_flags = reader.read_u32_le()?;
        let enhance = reader.read_u8()?;
        let max_durability = reader.read_u16_le()?;
        let cur_durability = reader.read_u16_le()?;
        let lingqi = reader.read_u16_le()?;
        let max_lingqi = reader.read_u16_le()?;
        let expire_time = reader.read_u32_le()?;
        let price = reader.read_u32_le()?;
        let timeout_flag = reader.read_u8()?;
        let generator_param: [u8; 28] = reader.read_fixed_array()?;
        let expiration_timeout = reader.read_u32_le()?;
        let extra_param: [u8; 6] = reader.read_fixed_array()?;
        let room = reader.read_u8()?;
        let x = reader.read_u8()?;
        let y = reader.read_u8()?;
        let custom_tail = reader
            .read_bytes(total_len - Self::BASE_PACKET_SIZE)?
            .to_vec();

        Ok(Self {
            item_id,
            genre,
            detail,
            particular,
            level,
            series,
            luck,
            magic_level,
            magic_value,
            bit_flags,
            enhance,
            max_durability,
            cur_durability,
            lingqi,
            max_lingqi,
            expire_time,
            price,
            timeout_flag,
            generator_param,
            expiration_timeout,
            extra_param,
            coord: ItemGridCoord::new(room, x, y),
            custom_tail,
        })
    }
}

/// Gói tin di chuyển vật phẩm giữa các ô trong hành trang / rương (`C2S_PlayerMoveItem`, Opcode `0x25`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00663dce`:
/// - Kích thước cố định: đúng **7 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x25`
/// - `+0x01`: `u8 from_room`
/// - `+0x02`: `u8 from_x`
/// - `+0x03`: `u8 from_y`
/// - `+0x04`: `u8 to_room`
/// - `+0x05`: `u8 to_x`
/// - `+0x06`: `u8 to_y`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sPlayerMoveItem {
    pub from: ItemGridCoord,
    pub to: ItemGridCoord,
}

impl C2sPlayerMoveItem {
    pub const OPCODE: u8 = C2sOpcode::PlayerMoveItem as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(from: ItemGridCoord, to: ItemGridCoord) -> Self {
        Self { from, to }
    }
}

impl GamePacket for C2sPlayerMoveItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sPlayerMoveItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.from.room);
        writer.write_u8(self.from.x);
        writer.write_u8(self.from.y);
        writer.write_u8(self.to.room);
        writer.write_u8(self.to.x);
        writer.write_u8(self.to.y);
        Ok(())
    }
}

impl DecodePacket for C2sPlayerMoveItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }

        let from_room = reader.read_u8()?;
        let from_x = reader.read_u8()?;
        let from_y = reader.read_u8()?;
        let to_room = reader.read_u8()?;
        let to_x = reader.read_u8()?;
        let to_y = reader.read_u8()?;

        Ok(Self {
            from: ItemGridCoord::new(from_room, from_x, from_y),
            to: ItemGridCoord::new(to_room, to_x, to_y),
        })
    }
}

/// Item removal from S2C 0x32 subtype 0x01. Legacy anchor: 0x004e7910.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemRemove {
    pub item_id: u32,
}

/// Move rejection from S2C 0x32 subtype 0x16. Legacy anchor: 0x004e824a.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemMoveRejected {
    pub raw_value: u32,
}

/// Item-session reset from S2C 0x32 subtype 0x20. Legacy anchor: 0x004e84f6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemSessionReset {
    pub raw_value: u32,
}

/// Item moved from S2C 0x33 subtype 0x0b (legacy 0x004e9fed / 0x00770c46).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemMoved {
    pub item_id: u32,
    pub coord: ItemGridCoord,
}

impl S2cItemMoved {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncLong as u8;
    pub const SUB_TYPE: u8 = 0x0b;
    pub const PACKET_SIZE: usize = 10;

    #[inline]
    pub const fn new(item_id: u32, coord: ItemGridCoord) -> Self {
        Self { item_id, coord }
    }

    #[inline]
    pub const fn from_packed(item_id: u32, packed_coord: u32) -> Self {
        Self {
            item_id,
            coord: ItemGridCoord::new(
                (packed_coord & 0xff) as u8,
                ((packed_coord >> 8) & 0xff) as u8,
                ((packed_coord >> 16) & 0xff) as u8,
            ),
        }
    }

    #[inline]
    pub const fn packed_coord(&self) -> u32 {
        (self.coord.room as u32) | ((self.coord.x as u32) << 8) | ((self.coord.y as u32) << 16)
    }
}

impl GamePacket for S2cItemMoved {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cItemMoved {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.item_id as i32);
        writer.write_i32_le(self.packed_coord() as i32);
        Ok(())
    }
}

impl DecodePacket for S2cItemMoved {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let sub_type = reader.read_u8()?;
        if sub_type != Self::SUB_TYPE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: sub_type,
            });
        }
        let item_id = reader.read_u32_le()?;
        let packed_coord = reader.read_u32_le()?;
        Ok(Self::from_packed(item_id, packed_coord))
    }
}

/// Stack split request C2S 0x40 (6 bytes; legacy 0x00669f4e / 0x0076ba4a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sSeparateItem {
    pub source: ItemGridCoord,
    pub split_count: u16,
}

impl C2sSeparateItem {
    pub const OPCODE: u8 = C2sOpcode::SeparateItem as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(source: ItemGridCoord, split_count: u16) -> Self {
        Self {
            source,
            split_count,
        }
    }
}

impl GamePacket for C2sSeparateItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSeparateItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.source.room);
        writer.write_u8(self.source.x);
        writer.write_u8(self.source.y);
        writer.write_u16_le(self.split_count);
        Ok(())
    }
}

impl DecodePacket for C2sSeparateItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let room = reader.read_u8()?;
        let x = reader.read_u8()?;
        let y = reader.read_u8()?;
        let split_count = reader.read_u16_le()?;
        Ok(Self {
            source: ItemGridCoord::new(room, x, y),
            split_count,
        })
    }
}

/// Stack/count update S2C 0x3b (7 bytes; legacy 0x004eb200 / 0x0064e132).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemCountSync {
    pub item_id: u32,
    pub count: u16,
}

impl S2cItemCountSync {
    pub const OPCODE: u8 = S2cOpcode::ItemCountSync as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(item_id: u32, count: u16) -> Self {
        Self { item_id, count }
    }
}

impl GamePacket for S2cItemCountSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cItemCountSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_id);
        writer.write_u16_le(self.count);
        Ok(())
    }
}

impl DecodePacket for S2cItemCountSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let item_id = reader.read_u32_le()?;
        let count = reader.read_u16_le()?;
        Ok(Self { item_id, count })
    }
}

/// Durability/count sync S2C 0x44 (9 bytes; legacy 0x004e2380).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cItemDurabilitySync {
    pub item_id: u32,
    pub current: i16,
    pub maximum: i16,
}

impl S2cItemDurabilitySync {
    pub const OPCODE: u8 = S2cOpcode::ItemDurabilitySync as u8;
    pub const PACKET_SIZE: usize = 9;

    #[inline]
    pub const fn new(item_id: u32, current: i16, maximum: i16) -> Self {
        Self {
            item_id,
            current,
            maximum,
        }
    }
}

impl GamePacket for S2cItemDurabilitySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cItemDurabilitySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_id);
        writer.write_i16_le(self.current);
        writer.write_i16_le(self.maximum);
        Ok(())
    }
}

impl DecodePacket for S2cItemDurabilitySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let item_id = reader.read_u32_le()?;
        let current = reader.read_i16_le()?;
        let maximum = reader.read_i16_le()?;
        Ok(Self {
            item_id,
            current,
            maximum,
        })
    }
}

/// QuickBar update from S2C 0x38. Legacy anchor: 0x004ead20.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cQuickBarSync {
    pub packed_slot: u32,
    pub raw_value: u32,
}

impl S2cQuickBarSync {
    pub const OPCODE: u8 = S2cOpcode::QuickBarSync as u8;
    pub const PACKET_SIZE: usize = 9;

    #[inline]
    pub const fn new(packed_slot: u32, raw_value: u32) -> Self {
        Self {
            packed_slot,
            raw_value,
        }
    }

    #[inline]
    pub const fn column(&self) -> u8 {
        (self.packed_slot & 0x07) as u8
    }

    #[inline]
    pub const fn page(&self) -> u8 {
        ((self.packed_slot >> 3) & 0x03) as u8
    }

    #[inline]
    pub const fn entry_type(&self) -> u8 {
        ((self.packed_slot >> 5) & 0x07) as u8
    }

    #[inline]
    pub const fn parameter(&self) -> u8 {
        ((self.packed_slot >> 8) & 0x3f) as u8
    }
}

impl GamePacket for S2cQuickBarSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cQuickBarSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.packed_slot);
        writer.write_u32_le(self.raw_value);
        Ok(())
    }
}

impl DecodePacket for S2cQuickBarSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let packed_slot = reader.read_u32_le()?;
        let raw_value = reader.read_u32_le()?;
        Ok(Self {
            packed_slot,
            raw_value,
        })
    }
}

/// Buy item request (`C2S_PlayerBuyCmd`, `0x27`, 7 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §1 & §3.4 (`0x005084b0` / `0x00668140`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sPlayerBuyCmd {
    pub dest_y: u8,
    pub dest_x: u8,
    pub dest_room: u8,
    pub buy_idx: u8,
    pub count: u16,
}

impl C2sPlayerBuyCmd {
    pub const OPCODE: u8 = C2sOpcode::PlayerBuyCmd as u8;
    pub const PACKET_SIZE: usize = 7;
    pub const MIN_COUNT: u16 = 1;
    pub const MAX_COUNT: u16 = 1000;

    #[inline]
    pub fn new(
        dest_y: u8,
        dest_x: u8,
        dest_room: u8,
        buy_idx: u8,
        count: u16,
    ) -> Result<Self, ProtocolError> {
        if !(Self::MIN_COUNT..=Self::MAX_COUNT).contains(&count) {
            return Err(ProtocolError::InvalidField(
                "C2sPlayerBuyCmd::count must be in 1..=1000",
            ));
        }
        Ok(Self {
            dest_y,
            dest_x,
            dest_room,
            buy_idx,
            count,
        })
    }

    /// Convenience constructor targeting `ROOM_BAG` (`2`) with zeroed `(dest_y, dest_x)` placeholders.
    #[inline]
    pub fn for_bag(buy_idx: u8, count: u16) -> Result<Self, ProtocolError> {
        Self::new(0, 0, 2, buy_idx, count)
    }
}

impl GamePacket for C2sPlayerBuyCmd {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sPlayerBuyCmd {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if !(Self::MIN_COUNT..=Self::MAX_COUNT).contains(&self.count) {
            return Err(ProtocolError::InvalidField(
                "C2sPlayerBuyCmd::count must be in 1..=1000",
            ));
        }
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.dest_y);
        writer.write_u8(self.dest_x);
        writer.write_u8(self.dest_room);
        writer.write_u8(self.buy_idx);
        writer.write_u16_le(self.count);
        Ok(())
    }
}

impl DecodePacket for C2sPlayerBuyCmd {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let dest_y = reader.read_u8()?;
        let dest_x = reader.read_u8()?;
        let dest_room = reader.read_u8()?;
        let buy_idx = reader.read_u8()?;
        let count = reader.read_u16_le()?;
        Self::new(dest_y, dest_x, dest_room, buy_idx, count)
    }
}

/// Item identification sync (`S2C_IdentifyItemSync`, `0x43`, 21 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §1 & §3.4 (`0x0064e862` / `0x004e22b0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cIdentifyItemSync {
    pub item_dw_id: u32,
    pub param: u32,
    pub magic_id: [u8; 6],
    pub magic_level: [u8; 6],
}

impl S2cIdentifyItemSync {
    pub const OPCODE: u8 = S2cOpcode::IdentifyItemSync as u8;
    pub const PACKET_SIZE: usize = 21;

    #[inline]
    pub const fn new(item_dw_id: u32, param: u32, magic_id: [u8; 6], magic_level: [u8; 6]) -> Self {
        Self {
            item_dw_id,
            param,
            magic_id,
            magic_level,
        }
    }
}

impl GamePacket for S2cIdentifyItemSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cIdentifyItemSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.item_dw_id);
        writer.write_u32_le(self.param);
        writer.write_fixed_array(self.magic_id);
        writer.write_fixed_array(self.magic_level);
        Ok(())
    }
}

impl DecodePacket for S2cIdentifyItemSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let item_dw_id = reader.read_u32_le()?;
        let param = reader.read_u32_le()?;
        let magic_id = reader.read_fixed_array::<6>()?;
        let magic_level = reader.read_fixed_array::<6>()?;

        Ok(Self {
            item_dw_id,
            param,
            magic_id,
            magic_level,
        })
    }
}

/// Use item at `(room, x, y)` (`C2S_Notify` `0x26` sub `0x02`, 6 bytes).
/// See `docs/evidence/bag-and-skill-screen-actions.md` (`0x004ff550` / `0x0050a870`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sUseItem {
    pub coord: ItemGridCoord,
    pub trailing: u8,
}

impl C2sUseItem {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const SUB_OPCODE: u8 = 0x02;
    pub const PACKET_SIZE: usize = 6;
    pub const TRAILING_BYTE: u8 = 0x7f;
    pub const MAX_ROOM: u8 = 24;

    pub fn new(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::validate_room(room)?;
        Ok(Self {
            coord: ItemGridCoord::new(room, x, y),
            trailing: Self::TRAILING_BYTE,
        })
    }

    fn validate_room(room: u8) -> Result<(), ProtocolError> {
        if room > Self::MAX_ROOM {
            return Err(ProtocolError::InvalidField(
                "C2sUseItem::coord.room must be in 0..=24",
            ));
        }
        Ok(())
    }
}

impl GamePacket for C2sUseItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sUseItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        Self::validate_room(self.coord.room)?;
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_OPCODE);
        writer.write_u8(self.coord.room);
        writer.write_u8(self.coord.x);
        writer.write_u8(self.coord.y);
        writer.write_u8(self.trailing);
        Ok(())
    }
}

impl DecodePacket for C2sUseItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let sub_opcode = reader.read_u8()?;
        if sub_opcode != Self::SUB_OPCODE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode,
            });
        }
        let room = reader.read_u8()?;
        let x = reader.read_u8()?;
        let y = reader.read_u8()?;
        let trailing = reader.read_u8()?;
        Self::validate_room(room)?;
        Ok(Self {
            coord: ItemGridCoord::new(room, x, y),
            trailing,
        })
    }
}

/// Sell item to merchant (`C2S_Notify` `0x26` sub `0x04`, 6 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §3.4 (`0x00664e91`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sSellItem {
    pub item_id: u32,
}

impl C2sSellItem {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const SUB_OPCODE: u8 = 0x04;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(item_id: u32) -> Self {
        Self { item_id }
    }
}

impl GamePacket for C2sSellItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSellItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_OPCODE);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for C2sSellItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let sub_opcode = reader.read_u8()?;
        if sub_opcode != Self::SUB_OPCODE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode,
            });
        }
        let item_id = reader.read_u32_le()?;
        Ok(Self { item_id })
    }
}

/// Repair item at `(room, x, y)` (`C2S_Notify` `0x26` sub `0x0c, 0x10..=0x12`, 6 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §3.4 (`0x0066556d`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sRepairItem {
    pub sub_opcode: u8,
    pub x: u8,
    pub y: u8,
    pub room: u8,
    pub mode_flag: u8,
}

impl C2sRepairItem {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const PACKET_SIZE: usize = 6;
    pub const SUB_NORMAL: u8 = 0x0c;
    pub const SUB_SPECIAL_MODE_1: u8 = 0x10;
    pub const SUB_SPECIAL_MODE_2_OR_4: u8 = 0x11;
    pub const SUB_SPECIAL_MODE_3: u8 = 0x12;
    pub const MAX_ROOM: u8 = 24;

    pub fn new(
        sub_opcode: u8,
        x: u8,
        y: u8,
        room: u8,
        mode_flag: u8,
    ) -> Result<Self, ProtocolError> {
        Self::validate(sub_opcode, room, mode_flag)?;
        Ok(Self {
            sub_opcode,
            x,
            y,
            room,
            mode_flag,
        })
    }

    #[inline]
    pub fn normal(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::new(Self::SUB_NORMAL, x, y, room, 0)
    }

    #[inline]
    pub fn special_mode1(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::new(Self::SUB_SPECIAL_MODE_1, x, y, room, 0)
    }

    #[inline]
    pub fn special_mode2(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::new(Self::SUB_SPECIAL_MODE_2_OR_4, x, y, room, 0)
    }

    #[inline]
    pub fn special_mode3(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::new(Self::SUB_SPECIAL_MODE_3, x, y, room, 0)
    }

    #[inline]
    pub fn special_mode4(room: u8, x: u8, y: u8) -> Result<Self, ProtocolError> {
        Self::new(Self::SUB_SPECIAL_MODE_2_OR_4, x, y, room, 1)
    }

    #[inline]
    pub const fn coord(&self) -> ItemGridCoord {
        ItemGridCoord::new(self.room, self.x, self.y)
    }

    fn validate(sub_opcode: u8, room: u8, mode_flag: u8) -> Result<(), ProtocolError> {
        if !matches!(
            sub_opcode,
            Self::SUB_NORMAL
                | Self::SUB_SPECIAL_MODE_1
                | Self::SUB_SPECIAL_MODE_2_OR_4
                | Self::SUB_SPECIAL_MODE_3
        ) {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode,
            });
        }
        if room > Self::MAX_ROOM {
            return Err(ProtocolError::InvalidField(
                "C2sRepairItem::room must be in 0..=24",
            ));
        }
        if sub_opcode == Self::SUB_SPECIAL_MODE_2_OR_4 && mode_flag > 1 {
            return Err(ProtocolError::InvalidField(
                "C2sRepairItem::mode_flag must be 0 or 1 for sub 0x11",
            ));
        }
        Ok(())
    }
}

impl GamePacket for C2sRepairItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sRepairItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        Self::validate(self.sub_opcode, self.room, self.mode_flag)?;
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u8(self.x);
        writer.write_u8(self.y);
        writer.write_u8(self.room);
        writer.write_u8(self.mode_flag);
        Ok(())
    }
}

impl DecodePacket for C2sRepairItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let sub_opcode = reader.read_u8()?;
        let x = reader.read_u8()?;
        let y = reader.read_u8()?;
        let room = reader.read_u8()?;
        let mode_flag = reader.read_u8()?;
        Self::new(sub_opcode, x, y, room, mode_flag)
    }
}

/// Account-level item protection request (`C2S_ItemLockOp`, `0x54`, 130 bytes).
/// See `docs/evidence/bag-and-skill-screen-actions.md` (`0x0050bf40` / `0x0066aaa6`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct C2sItemLockOp {
    pub operation: u8,
    pub field_a: [u8; 64],
    pub field_b: [u8; 64],
}

impl fmt::Debug for C2sItemLockOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("C2sItemLockOp")
            .field("operation", &self.operation)
            .field("field_a", &"<redacted>")
            .field("field_b", &"<redacted>")
            .finish()
    }
}

impl C2sItemLockOp {
    pub const OPCODE: u8 = C2sOpcode::ItemLockOp as u8;
    pub const PACKET_SIZE: usize = 130;
    pub const MAX_OPERATION: u8 = 0x0e;
    pub const MIN_PASSWORD_LEN: usize = 3;
    pub const MAX_PASSWORD_LEN: usize = 8;
    pub const OP_SET_PASSWORD: u8 = 0x01;
    pub const OP_CHANGE_PASSWORD: u8 = 0x02;
    pub const OP_FORCE_UNLOCK_START: u8 = 0x03;
    pub const OP_FORCE_UNLOCK_CANCEL: u8 = 0x04;
    pub const OP_UNLOCK_SESSION: u8 = 0x06;
    pub const OP_CONFIRM_ITEM_UNLOCK: u8 = 0x0b;
    pub const OP_ALT_UNLOCK_SESSION: u8 = 0x0d;
    pub const OP_ALT_SET_PASSWORD: u8 = 0x0e;

    /// Constructs a validated `C2S 0x54` frame from already-prepared 64-byte wire slots.
    #[inline]
    pub fn new(operation: u8, field_a: [u8; 64], field_b: [u8; 64]) -> Result<Self, ProtocolError> {
        Self::validate_operation(operation)?;
        Ok(Self {
            operation,
            field_a,
            field_b,
        })
    }

    #[inline]
    fn validate_operation(operation: u8) -> Result<(), ProtocolError> {
        if operation > Self::MAX_OPERATION {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: operation,
            });
        }
        Ok(())
    }
}

impl GamePacket for C2sItemLockOp {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sItemLockOp {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        Self::validate_operation(self.operation)?;
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.operation);
        writer.write_fixed_array(self.field_a);
        writer.write_fixed_array(self.field_b);
        Ok(())
    }
}

impl DecodePacket for C2sItemLockOp {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let operation = reader.read_u8()?;
        let field_a = reader.read_fixed_array::<64>()?;
        let field_b = reader.read_fixed_array::<64>()?;
        Self::new(operation, field_a, field_b)
    }
}
