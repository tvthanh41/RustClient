use std::fmt::{self, Write as _};

use md5::{Digest, Md5};

use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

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

// ============================================================================
// NHÓM GÓI TIN GIAO DỊCH NGƯỜI CHƠI (PLAYER TRADE: 0x34..=0x39)
// ============================================================================

/// Lệnh gửi lời mời giao dịch (`C2S_TradeApplyStart`, Opcode `0x34`, 5 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x006696be -> `KPlayerTrade::ApplyStart` @ 0x005426ea:
/// `target_player_id` được đọc trực tiếp tại `+0x01..+0x05`; hàm không đọc byte nào
/// sau `+0x05`, và phản hồi S2C tương ứng cũng chỉ dài đúng 5 byte
/// (`uStack_48 = 0x46; send(..., 5)`). Vì vậy gói C2S không có byte padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeApplyStart {
    pub target_player_id: u32,
}

impl C2sTradeApplyStart {
    pub const OPCODE: u8 = C2sOpcode::TradeApplyStart as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(target_player_id: u32) -> Self {
        Self { target_player_id }
    }
}

impl GamePacket for C2sTradeApplyStart {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradeApplyStart {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.target_player_id);
        Ok(())
    }
}

impl DecodePacket for C2sTradeApplyStart {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let target_player_id = reader.read_u32_le()?;
        Ok(Self { target_player_id })
    }
}

/// Lệnh phản hồi lời mời giao dịch (`C2S_TradeReplyStart`, Opcode `0x35`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x00669716 -> 0x0054245e:
/// `+0x01`: `accept_flag: u8`, `+0x02..+0x06`: `target_player_id: u32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeReplyStart {
    pub accept: bool,
    pub target_player_id: u32,
}

impl C2sTradeReplyStart {
    pub const OPCODE: u8 = C2sOpcode::TradeReplyStart as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(accept: bool, target_player_id: u32) -> Self {
        Self {
            accept,
            target_player_id,
        }
    }
}

impl GamePacket for C2sTradeReplyStart {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradeReplyStart {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(if self.accept { 1 } else { 0 });
        writer.write_u32_le(self.target_player_id);
        Ok(())
    }
}

impl DecodePacket for C2sTradeReplyStart {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let accept = reader.read_u8()? != 0;
        let target_player_id = reader.read_u32_le()?;
        Ok(Self {
            accept,
            target_player_id,
        })
    }
}

/// Lệnh đặt vật phẩm lên bàn giao dịch (`C2S_TradePutItem`, Opcode `0x36`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x0066976e -> 0x00541b7e:
/// `+0x01`: room, `+0x02`: src_x, `+0x03`: src_y, `+0x04`: dst_x, `+0x05`: dst_y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradePutItem {
    pub room: u8,
    pub src_x: u8,
    pub src_y: u8,
    pub dst_x: u8,
    pub dst_y: u8,
}

impl C2sTradePutItem {
    pub const OPCODE: u8 = C2sOpcode::TradePutItem as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(room: u8, src_x: u8, src_y: u8, dst_x: u8, dst_y: u8) -> Self {
        Self {
            room,
            src_x,
            src_y,
            dst_x,
            dst_y,
        }
    }
}

impl GamePacket for C2sTradePutItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradePutItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.room);
        writer.write_u8(self.src_x);
        writer.write_u8(self.src_y);
        writer.write_u8(self.dst_x);
        writer.write_u8(self.dst_y);
        Ok(())
    }
}

impl DecodePacket for C2sTradePutItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let room = reader.read_u8()?;
        let src_x = reader.read_u8()?;
        let src_y = reader.read_u8()?;
        let dst_x = reader.read_u8()?;
        let dst_y = reader.read_u8()?;

        Ok(Self {
            room,
            src_x,
            src_y,
            dst_x,
            dst_y,
        })
    }
}

/// Lệnh lấy lại vật phẩm từ bàn giao dịch về túi (`C2S_TradeGetItem`, Opcode `0x37`, 3 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x006697c6 -> `KPlayerTrade::GetItem` @ 0x00541e4c:
/// `+0x01`: `x` (u8), `+0x02`: `y` (u8). Hàm chỉ đọc tới `+0x02`, không có reserved/padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeGetItem {
    pub x: u8,
    pub y: u8,
}

impl C2sTradeGetItem {
    pub const OPCODE: u8 = C2sOpcode::TradeGetItem as u8;
    pub const PACKET_SIZE: usize = 3;

    #[inline]
    pub const fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }
}

impl GamePacket for C2sTradeGetItem {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradeGetItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.x);
        writer.write_u8(self.y);
        Ok(())
    }
}

impl DecodePacket for C2sTradeGetItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let x = reader.read_u8()?;
        let y = reader.read_u8()?;
        Ok(Self { x, y })
    }
}

/// Lệnh đồng bộ lượng tiền giao dịch (`C2S_TradeMonySync`, Opcode `0x38`, 5 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x0066981e -> `KPlayerTrade::SetTradeMoney` @ 0x00541fb8:
/// `+0x01..+0x05`: `i32 money`; hàm không đọc byte padding nào và phản hồi S2C
/// tương ứng cũng chỉ dài 5 byte (`*param_2 = 0x48; send(..., 5)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeMoneySync {
    pub trade_money: i32,
}

impl C2sTradeMoneySync {
    pub const OPCODE: u8 = C2sOpcode::TradeMonySync as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(trade_money: i32) -> Self {
        Self { trade_money }
    }
}

impl GamePacket for C2sTradeMoneySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradeMoneySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i32_le(self.trade_money);
        Ok(())
    }
}

impl DecodePacket for C2sTradeMoneySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let trade_money = reader.read_i32_le()?;
        Ok(Self { trade_money })
    }
}

/// Trade state change (`C2S_TradeStateChange`, Opcode `0x39`, 2 bytes).
///
/// Verified in `docs/evidence/trade-stall-screen-contract.md` §3.2
/// (`z_unpacked.exe 0x00553010`, `SO2GameSvrD 0x0054289c`):
/// `+0x01`: `new_state: u8` (`0` = Cancel Trade, `1` = Lock, `2` = Confirm; there is no unlock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeStateChange {
    pub new_state: u8,
}

impl C2sTradeStateChange {
    pub const OPCODE: u8 = C2sOpcode::TradeStateChange as u8;
    pub const PACKET_SIZE: usize = 2;
    pub const STATE_CANCEL: u8 = 0;
    pub const STATE_LOCK: u8 = 1;
    pub const STATE_CONFIRM: u8 = 2;

    #[inline]
    pub const fn new(new_state: u8) -> Self {
        Self { new_state }
    }
}

impl GamePacket for C2sTradeStateChange {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTradeStateChange {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.new_state);
        Ok(())
    }
}

impl DecodePacket for C2sTradeStateChange {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let new_state = reader.read_u8()?;
        Ok(Self { new_state })
    }
}

/// Enum đại diện cho các gói tin giao dịch Client-To-Server
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C2sTradeCmd {
    ApplyStart(C2sTradeApplyStart),
    ReplyStart(C2sReplyStartTrade),
    PutItem(C2sTradePutItem),
    GetItem(C2sTradeGetItem),
    MoneySync(C2sTradeMoneySync),
    StateChange(C2sTradeStateChange),
}

pub type C2sReplyStartTrade = C2sTradeReplyStart;

impl GamePacket for C2sTradeCmd {
    fn opcode(&self) -> u8 {
        match self {
            Self::ApplyStart(cmd) => cmd.opcode(),
            Self::ReplyStart(cmd) => cmd.opcode(),
            Self::PutItem(cmd) => cmd.opcode(),
            Self::GetItem(cmd) => cmd.opcode(),
            Self::MoneySync(cmd) => cmd.opcode(),
            Self::StateChange(cmd) => cmd.opcode(),
        }
    }
}

impl EncodePacket for C2sTradeCmd {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::ApplyStart(cmd) => cmd.encode(writer),
            Self::ReplyStart(cmd) => cmd.encode(writer),
            Self::PutItem(cmd) => cmd.encode(writer),
            Self::GetItem(cmd) => cmd.encode(writer),
            Self::MoneySync(cmd) => cmd.encode(writer),
            Self::StateChange(cmd) => cmd.encode(writer),
        }
    }
}

impl DecodePacket for C2sTradeCmd {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let saved_pos = reader.position();
        let op = reader.read_u8()?;
        reader.set_position(saved_pos)?;

        match op {
            0x34 => Ok(Self::ApplyStart(C2sTradeApplyStart::decode(reader)?)),
            0x35 => Ok(Self::ReplyStart(C2sTradeReplyStart::decode(reader)?)),
            0x36 => Ok(Self::PutItem(C2sTradePutItem::decode(reader)?)),
            0x37 => Ok(Self::GetItem(C2sTradeGetItem::decode(reader)?)),
            0x38 => Ok(Self::MoneySync(C2sTradeMoneySync::decode(reader)?)),
            0x39 => Ok(Self::StateChange(C2sTradeStateChange::decode(reader)?)),
            other => Err(ProtocolError::UnknownC2sOpcode(other)),
        }
    }
}

fn read_fixed_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    expected_size: usize,
    is_c2s: bool,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let op = reader.read_u8()?;
    if op != expected_opcode {
        return Err(if is_c2s {
            ProtocolError::UnknownC2sOpcode(op)
        } else {
            ProtocolError::UnknownS2cOpcode(op)
        });
    }
    if actual != expected_size {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: expected_size,
            actual,
        });
    }
    Ok(())
}

fn read_s2c_0x32_sub(
    reader: &mut PacketReader<'_>,
    expected_sub: u8,
) -> Result<i32, ProtocolError> {
    let opcode = S2cOpcode::PlayerAttrSyncShort as u8;
    read_fixed_header(reader, opcode, 6, false)?;
    let sub = reader.read_u8()?;
    if sub != expected_sub {
        return Err(ProtocolError::InvalidSubOpcode {
            opcode,
            sub_opcode: sub,
        });
    }
    reader.read_i32_le()
}

fn encode_exchange_money(
    writer: &mut PacketWriter,
    opcode: u8,
    src_room: u8,
    dst_room: u8,
    amount: i32,
) {
    writer.write_u8(opcode);
    writer.write_u8(src_room);
    writer.write_u8(dst_room);
    writer.write_i32_le(amount);
}

fn decode_exchange_money(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    is_c2s: bool,
) -> Result<(u8, u8, i32), ProtocolError> {
    read_fixed_header(reader, opcode, 7, is_c2s)?;
    let src_room = reader.read_u8()?;
    let dst_room = reader.read_u8()?;
    let amount = reader.read_i32_le()?;
    Ok((src_room, dst_room, amount))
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

// ============================================================================
// TRADE S2C & SYSTEM MESSAGE PACKETS
// ============================================================================

/// Incoming trade request (`S2C_TradeApplySync`, `0x46`, 5 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §3.2 (`0x005426ea` / `0x004e2570`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTradeApplySync {
    pub requester_dw_id: u32,
}

impl S2cTradeApplySync {
    pub const OPCODE: u8 = S2cOpcode::TradeApplySync as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(requester_dw_id: u32) -> Self {
        Self { requester_dw_id }
    }
}

impl GamePacket for S2cTradeApplySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTradeApplySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.requester_dw_id);
        Ok(())
    }
}

impl DecodePacket for S2cTradeApplySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let requester_dw_id = reader.read_u32_le()?;
        Ok(Self { requester_dw_id })
    }
}

/// Trade session start/reset (`S2C_TradeStartSync`, `0x45`, 6 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §3.2 (`0x005419be` / `0x004e2520`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTradeStartSync {
    pub partner_level_or_zero: u8,
    pub partner_dw_id: u32,
}

impl S2cTradeStartSync {
    pub const OPCODE: u8 = S2cOpcode::TradeStartSync as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(partner_level_or_zero: u8, partner_dw_id: u32) -> Self {
        Self {
            partner_level_or_zero,
            partner_dw_id,
        }
    }
}

impl GamePacket for S2cTradeStartSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTradeStartSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.partner_level_or_zero);
        writer.write_u32_le(self.partner_dw_id);
        Ok(())
    }
}

impl DecodePacket for S2cTradeStartSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let partner_level_or_zero = reader.read_u8()?;
        let partner_dw_id = reader.read_u32_le()?;
        Ok(Self {
            partner_level_or_zero,
            partner_dw_id,
        })
    }
}

/// Trade state transition (`S2C_TradeStateSync`, `0x47`, 2 bytes: `0`=close, `1`=partner locked, `2`=partner confirmed).
/// See `docs/evidence/trade-stall-screen-contract.md` §3.2 (`0x0054289c` / `0x004e25e0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTradeStateSync {
    pub state: u8,
}

impl S2cTradeStateSync {
    pub const OPCODE: u8 = S2cOpcode::TradeStateSync as u8;
    pub const PACKET_SIZE: usize = 2;
    pub const STATE_CLOSE: u8 = 0;
    pub const STATE_PARTNER_LOCKED: u8 = 1;
    pub const STATE_PARTNER_CONFIRMED: u8 = 2;

    #[inline]
    pub const fn new(state: u8) -> Self {
        Self { state }
    }
}

impl GamePacket for S2cTradeStateSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTradeStateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.state);
        Ok(())
    }
}

impl DecodePacket for S2cTradeStateSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let state = reader.read_u8()?;
        Ok(Self { state })
    }
}

/// Partner offered silver sync (`S2C_TradeMoneySync`, `0x48`, 5 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §3.2 (`0x00541fb8` / `0x004e2630`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTradeMoneySync {
    pub partner_silver: i32,
}

impl S2cTradeMoneySync {
    pub const OPCODE: u8 = S2cOpcode::TradeMoneySync as u8;
    pub const PACKET_SIZE: usize = 5;

    #[inline]
    pub const fn new(partner_silver: i32) -> Self {
        Self { partner_silver }
    }
}

impl GamePacket for S2cTradeMoneySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTradeMoneySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i32_le(self.partner_silver);
        Ok(())
    }
}

impl DecodePacket for S2cTradeMoneySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let partner_silver = reader.read_i32_le()?;
        Ok(Self { partner_silver })
    }
}

/// Localized system message ID (`S2C_SystemMessageId`, `0x42`, 3 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §3.2 (`0x0064e1fc` / `0x004eb440`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSystemMessageId {
    pub msg_id: u16,
}

impl S2cSystemMessageId {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageId as u8;
    pub const PACKET_SIZE: usize = 3;

    #[inline]
    pub const fn new(msg_id: u16) -> Self {
        Self { msg_id }
    }
}

impl GamePacket for S2cSystemMessageId {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageId {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u16_le(self.msg_id);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageId {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let msg_id = reader.read_u16_le()?;
        Ok(Self { msg_id })
    }
}

// ============================================================================
// SILVER & OPEN-UI PACKETS
// ============================================================================

/// Live bag silver update (`S2C 0x32` sub `0x02`, 6 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`0x0064cd64` / `0x004e7972`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cBagSilverSync {
    pub new_bag_silver: i32,
}

impl S2cBagSilverSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x02;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(new_bag_silver: i32) -> Self {
        Self { new_bag_silver }
    }
}

impl GamePacket for S2cBagSilverSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cBagSilverSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.new_bag_silver);
        Ok(())
    }
}

impl DecodePacket for S2cBagSilverSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let new_bag_silver = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self { new_bag_silver })
    }
}

/// Live storage silver update (`S2C 0x32` sub `0x21`, 6 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`0x0064cdae` / `0x004e7b40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cStorageSilverSync {
    pub new_storage_silver: i32,
}

impl S2cStorageSilverSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x21;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(new_storage_silver: i32) -> Self {
        Self { new_storage_silver }
    }
}

impl GamePacket for S2cStorageSilverSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cStorageSilverSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_i32_le(self.new_storage_silver);
        Ok(())
    }
}

impl DecodePacket for S2cStorageSilverSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let new_storage_silver = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self { new_storage_silver })
    }
}

/// Server-driven OpenUI notification (`S2C 0x32` sub `0x07`, 6 bytes: `u16 ui_id`, `u16 param`).
/// See `docs/evidence/trade-stall-screen-contract.md` §4.2 (`0x0064e5bc` / `0x004e7ef1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cOpenUiSync {
    pub ui_id: u16,
    pub param: u16,
}

impl S2cOpenUiSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x07;
    pub const PACKET_SIZE: usize = 6;
    /// Authoritative `OpenUiSync` IDs (`z_unpacked.exe 0x004bf7a0`, jump table `0x004bf980`).
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §3.
    pub const UI_ID_INLAY: u16 = 0x0000;
    pub const UI_ID_SKILL: u16 = 0x0001;
    pub const UI_ID_YAOSHI_COMPOSE: u16 = 0x0002;
    pub const UI_ID_MATERIAL_EPURATE: u16 = 0x0003;
    pub const UI_ID_ITEM_ENHANCE_0: u16 = 0x0004;
    pub const UI_ID_MYSTIC_EXTRACT: u16 = 0x0005;
    pub const UI_ID_BATTLEFIELD: u16 = 0x0006;
    pub const UI_ID_ITEM_ENHANCE_1: u16 = 0x0007;
    pub const UI_ID_ITEM_ENHANCE_2: u16 = 0x0008;
    pub const UI_ID_BAGUA_DISPERSE: u16 = 0x0009;
    pub const UI_ID_ARENA: u16 = 0x000a;
    pub const UI_ID_LUCKY_ENHANCE: u16 = 0x000b;
    pub const UI_ID_SWORD_COLLECTOR: u16 = 0x000c;
    pub const UI_ID_NOOP_0D: u16 = 0x000d;
    pub const UI_ID_STALL: u16 = 0x000e;
    pub const UI_ID_OFFLINE_TRADE: u16 = 0x000f;
    pub const UI_ID_MOUNT_COMPOSE: u16 = 0x0010;
    pub const UI_ID_NOOP_11: u16 = 0x0011;
    pub const UI_ID_ITEM_ENHANCE_3: u16 = 0x0012;
    pub const UI_ID_ITEM_ENHANCE_4: u16 = 0x0013;
    pub const UI_ID_KNIFE_STONE: u16 = 0x0014;
    pub const UI_ID_ITEM_ENHANCE_5: u16 = 0x0015;
    pub const UI_ID_MAX: u16 = 0x0015;

    /// Returns `true` iff `ui_id` is within the legacy jump table (`0x00..=0x15`).
    #[inline]
    #[must_use]
    pub const fn is_authoritative_ui_id(ui_id: u16) -> bool {
        ui_id <= Self::UI_ID_MAX
    }

    #[inline]
    pub const fn new(ui_id: u16, param: u16) -> Self {
        Self { ui_id, param }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        let b = value.to_le_bytes();
        Self {
            ui_id: u16::from_le_bytes([b[0], b[1]]),
            param: u16::from_le_bytes([b[2], b[3]]),
        }
    }

    #[inline]
    pub const fn to_raw_value(self) -> i32 {
        let u = self.ui_id.to_le_bytes();
        let p = self.param.to_le_bytes();
        i32::from_le_bytes([u[0], u[1], p[0], p[1]])
    }
}

impl GamePacket for S2cOpenUiSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cOpenUiSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u16_le(self.ui_id);
        writer.write_u16_le(self.param);
        Ok(())
    }
}

impl DecodePacket for S2cOpenUiSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Bag <-> Storage silver transfer request (`C2S_ExchangeMoney`, `0x3b`, 7 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`0x006698ce`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sExchangeMoney {
    pub src_room: u8,
    pub dst_room: u8,
    pub amount: i32,
}

impl C2sExchangeMoney {
    pub const OPCODE: u8 = C2sOpcode::ExchangeMoney as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(src_room: u8, dst_room: u8, amount: i32) -> Self {
        Self {
            src_room,
            dst_room,
            amount,
        }
    }
}

impl GamePacket for C2sExchangeMoney {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sExchangeMoney {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        encode_exchange_money(
            writer,
            Self::OPCODE,
            self.src_room,
            self.dst_room,
            self.amount,
        );
        Ok(())
    }
}

impl DecodePacket for C2sExchangeMoney {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let (src_room, dst_room, amount) = decode_exchange_money(reader, Self::OPCODE, true)?;
        Ok(Self {
            src_room,
            dst_room,
            amount,
        })
    }
}

/// Bag <-> Storage silver transfer confirm (`S2C_ExchangeMoneySync`, `0x4a`, 7 bytes).
/// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`0x004e2680`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cExchangeMoney {
    pub src_room: u8,
    pub dst_room: u8,
    pub amount: i32,
}

impl S2cExchangeMoney {
    pub const OPCODE: u8 = S2cOpcode::ExchangeMoneySync as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(src_room: u8, dst_room: u8, amount: i32) -> Self {
        Self {
            src_room,
            dst_room,
            amount,
        }
    }
}

impl GamePacket for S2cExchangeMoney {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cExchangeMoney {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        encode_exchange_money(
            writer,
            Self::OPCODE,
            self.src_room,
            self.dst_room,
            self.amount,
        );
        Ok(())
    }
}

impl DecodePacket for S2cExchangeMoney {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let (src_room, dst_room, amount) = decode_exchange_money(reader, Self::OPCODE, false)?;
        Ok(Self {
            src_room,
            dst_room,
            amount,
        })
    }
}

// ============================================================================
// PLAYER STALL PACKETS (C2S 0x41..0x45, S2C 0x59 / 0x5b)
// ============================================================================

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

// ============================================================================
// STORAGE & MERCHANT SHOP PACKETS (S2C 0x32/0x00, 0x32/0x0e, 0x4b; C2S 0x3c, 0x26)
// ============================================================================

/// Computes uppercase 32-char MD5 hex matching `Shiina.dll!KG_EDStringToMD5String` (`0x100c2bb0`).
pub fn box_password_md5_hex(password: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(password.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in digest {
        let _ = write!(hex, "{byte:02X}");
    }
    hex
}

fn encode_md5_password_slot(
    password: &str,
    min_len: usize,
    max_len: usize,
    len_error: &'static str,
) -> Result<[u8; 64], ProtocolError> {
    if !(min_len..=max_len).contains(&password.len()) {
        return Err(ProtocolError::InvalidField(len_error));
    }
    let hex = box_password_md5_hex(password);
    let mut slot = [0u8; 64];
    slot[..32].copy_from_slice(hex.as_bytes());
    Ok(slot)
}

/// Validates a `3..=8` byte storage password and encodes its uppercase 32-char MD5 hex NUL-padded to 64 B.
pub fn encode_box_password_slot(password: &str) -> Result<[u8; 64], ProtocolError> {
    encode_md5_password_slot(
        password,
        C2sBoxOperation::MIN_PASSWORD_LEN,
        C2sBoxOperation::MAX_PASSWORD_LEN,
        "C2sBoxOperation password length must be in 3..=8 bytes",
    )
}

/// Validates a `3..=8` byte item-lock password and encodes its uppercase 32-char MD5 hex NUL-padded to 64 B.
/// See `docs/evidence/bag-and-skill-screen-actions.md` (Addendum 2026-12-01 — U-3 resolution).
pub fn encode_item_lock_password_slot(password: &str) -> Result<[u8; 64], ProtocolError> {
    encode_md5_password_slot(
        password,
        C2sItemLockOp::MIN_PASSWORD_LEN,
        C2sItemLockOp::MAX_PASSWORD_LEN,
        "C2sItemLockOp password length must be in 3..=8 bytes",
    )
}

/// Merchant shop open notification (`S2C 0x32` sub `0x00`, 6 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §3.2 (`0x006fdcab` / `0x004e78dd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cOpenSaleSync {
    pub shop_id: u16,
    pub price_rate: u16,
}

impl S2cOpenSaleSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x00;
    pub const PACKET_SIZE: usize = 6;
    pub const DEFAULT_PRICE_RATE: u16 = 100;

    #[inline]
    pub const fn new(shop_id: u16, price_rate: u16) -> Self {
        Self {
            shop_id,
            price_rate,
        }
    }

    #[inline]
    pub const fn with_default_rate(shop_id: u16) -> Self {
        Self {
            shop_id,
            price_rate: Self::DEFAULT_PRICE_RATE,
        }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        let b = value.to_le_bytes();
        Self {
            shop_id: u16::from_le_bytes([b[0], b[1]]),
            price_rate: u16::from_le_bytes([b[2], b[3]]),
        }
    }
}

impl Default for S2cOpenSaleSync {
    #[inline]
    fn default() -> Self {
        Self::with_default_rate(0)
    }
}

impl GamePacket for S2cOpenSaleSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cOpenSaleSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u16_le(self.shop_id);
        writer.write_u16_le(self.price_rate);
        Ok(())
    }
}

impl DecodePacket for S2cOpenSaleSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Storage box open notification (`S2C 0x32` sub `0x0e`, 6 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §2.2 (`0x0064f2da` / `0x004e7fb0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cOpenStoreBoxSync {
    pub box_state: u32,
}

impl S2cOpenStoreBoxSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerAttrSyncShort as u8;
    pub const SUB_TYPE: u8 = 0x0e;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(box_state: u32) -> Self {
        Self { box_state }
    }

    #[inline]
    pub const fn from_raw_value(value: i32) -> Self {
        Self {
            box_state: value as u32,
        }
    }
}

impl GamePacket for S2cOpenStoreBoxSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cOpenStoreBoxSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(Self::SUB_TYPE);
        writer.write_u32_le(self.box_state);
        Ok(())
    }
}

impl DecodePacket for S2cOpenStoreBoxSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let raw = read_s2c_0x32_sub(reader, Self::SUB_TYPE)?;
        Ok(Self::from_raw_value(raw))
    }
}

/// Storage password/lock operation response (`S2C_BoxOperationSync`, `0x4b`, 10 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §2.3 (`0x0064e984` / `0x004e26e0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cBoxOperationSync {
    pub op_code: u8,
    pub box_state: u32,
    pub result_code: u32,
}

impl S2cBoxOperationSync {
    pub const OPCODE: u8 = S2cOpcode::BoxOperationSync as u8;
    pub const PACKET_SIZE: usize = 10;

    #[inline]
    pub const fn new(op_code: u8, box_state: u32, result_code: u32) -> Self {
        Self {
            op_code,
            box_state,
            result_code,
        }
    }
}

impl GamePacket for S2cBoxOperationSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cBoxOperationSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.op_code);
        writer.write_u32_le(self.box_state);
        writer.write_u32_le(self.result_code);
        Ok(())
    }
}

impl DecodePacket for S2cBoxOperationSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, false)?;
        let op_code = reader.read_u8()?;
        let box_state = reader.read_u32_le()?;
        let result_code = reader.read_u32_le()?;
        Ok(Self {
            op_code,
            box_state,
            result_code,
        })
    }
}

/// Storage password/lock request (`C2S_BoxOperation`, `0x3c`, 130 bytes).
/// See `docs/evidence/storage-merchant-screen-contract.md` §2.4 (`0x00507bd0` / `0x0066999e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sBoxOperation {
    pub op_code: u8,
    pub old_password_md5: [u8; 64],
    pub new_password_or_mask: [u8; 64],
}

impl C2sBoxOperation {
    pub const OPCODE: u8 = C2sOpcode::BoxOperation as u8;
    pub const PACKET_SIZE: usize = 130;
    pub const MAX_OP_CODE: u8 = 8;
    pub const MIN_PASSWORD_LEN: usize = 3;
    pub const MAX_PASSWORD_LEN: usize = 8;
    pub const OP_QUERY: u8 = 0;
    pub const OP_SET_PASSWORD: u8 = 1;
    pub const OP_CHANGE_PASSWORD: u8 = 2;
    pub const OP_CANCEL_PASSWORD: u8 = 3;
    pub const OP_LOCK: u8 = 4;
    pub const OP_UNLOCK: u8 = 5;
    pub const OP_COMPLETE_FORCE_UNLOCK: u8 = 6;
    pub const OP_INTERNAL_GM: u8 = 7;
    pub const OP_PREPARE_FORCE_UNLOCK: u8 = 8;

    #[inline]
    pub fn new(
        op_code: u8,
        old_password_md5: [u8; 64],
        new_password_or_mask: [u8; 64],
    ) -> Result<Self, ProtocolError> {
        Self::validate_op_code(op_code)?;
        Ok(Self {
            op_code,
            old_password_md5,
            new_password_or_mask,
        })
    }

    #[inline]
    pub const fn query() -> Self {
        Self {
            op_code: Self::OP_QUERY,
            old_password_md5: [0u8; 64],
            new_password_or_mask: [0u8; 64],
        }
    }

    pub fn set_password(password: &str) -> Result<Self, ProtocolError> {
        let slot = encode_box_password_slot(password)?;
        Ok(Self {
            op_code: Self::OP_SET_PASSWORD,
            old_password_md5: slot,
            new_password_or_mask: slot,
        })
    }

    pub fn change_password(old_password: &str, new_password: &str) -> Result<Self, ProtocolError> {
        Ok(Self {
            op_code: Self::OP_CHANGE_PASSWORD,
            old_password_md5: encode_box_password_slot(old_password)?,
            new_password_or_mask: encode_box_password_slot(new_password)?,
        })
    }

    pub fn cancel_password(password: &str) -> Result<Self, ProtocolError> {
        let slot = encode_box_password_slot(password)?;
        Ok(Self {
            op_code: Self::OP_CANCEL_PASSWORD,
            old_password_md5: slot,
            new_password_or_mask: slot,
        })
    }

    pub fn lock(password: &str, lock_mask: u32) -> Result<Self, ProtocolError> {
        Ok(Self {
            op_code: Self::OP_LOCK,
            old_password_md5: encode_box_password_slot(password)?,
            new_password_or_mask: Self::u32_slot(lock_mask),
        })
    }

    pub fn unlock(password: &str, unlock_mask: u32) -> Result<Self, ProtocolError> {
        Ok(Self {
            op_code: Self::OP_UNLOCK,
            old_password_md5: encode_box_password_slot(password)?,
            new_password_or_mask: Self::u32_slot(unlock_mask),
        })
    }

    #[inline]
    pub const fn complete_force_unlock() -> Self {
        Self {
            op_code: Self::OP_COMPLETE_FORCE_UNLOCK,
            old_password_md5: [0u8; 64],
            new_password_or_mask: [0u8; 64],
        }
    }

    #[inline]
    pub fn prepare_force_unlock(enable: bool) -> Self {
        Self {
            op_code: Self::OP_PREPARE_FORCE_UNLOCK,
            old_password_md5: Self::u32_slot(u32::from(enable)),
            new_password_or_mask: [0u8; 64],
        }
    }

    #[inline]
    fn u32_slot(value: u32) -> [u8; 64] {
        let mut slot = [0u8; 64];
        slot[..4].copy_from_slice(&value.to_le_bytes());
        slot
    }

    #[inline]
    fn validate_op_code(op_code: u8) -> Result<(), ProtocolError> {
        if op_code > Self::MAX_OP_CODE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: op_code,
            });
        }
        Ok(())
    }
}

impl GamePacket for C2sBoxOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sBoxOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        Self::validate_op_code(self.op_code)?;
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.op_code);
        writer.write_fixed_array(self.old_password_md5);
        writer.write_fixed_array(self.new_password_or_mask);
        Ok(())
    }
}

impl DecodePacket for C2sBoxOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE, true)?;
        let op_code = reader.read_u8()?;
        Self::validate_op_code(op_code)?;
        let old_password_md5 = reader.read_fixed_array::<64>()?;
        let new_password_or_mask = reader.read_fixed_array::<64>()?;
        Ok(Self {
            op_code,
            old_password_md5,
            new_password_or_mask,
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
