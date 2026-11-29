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

/// Item sync with opaque trailing bytes. Legacy anchors: 0x0040eb38 and 0x004e6626.
///
/// Base size: **97 bytes** (`0x61`), plus optional opaque trailing bytes (`custom_tail`).
/// - `+0x00`: `u8 opcode = 0x31`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, Little-Endian)
/// - `+0x05..+0x09`: `u32 item_id`
/// - `+0x09`: `u8 genre`
/// - `+0x0a`: `u8 detail`
/// - `+0x0b..+0x0d`: `u16 particular`
/// - `+0x0d..+0x11`: `u32 level`
/// - `+0x11`: `u8 series`
/// - `+0x12..+0x16`: `u32 luck`
/// - `+0x16..+0x1c`: `[u16; 3] magic_level`
/// - `+0x1c..+0x22`: `[u16; 3] magic_value`
/// - `+0x22..+0x26`: `u32 bit_flags`
/// - `+0x26`: `u8 enhance`
/// - `+0x27..+0x29`: `u16 max_durability` (`KItem+0x66`)
/// - `+0x29..+0x2b`: `u16 cur_durability` (`KItem+0x72`)
/// - `+0x2b..+0x2d`: `u16 stack_count`
/// - `+0x2d..+0x2f`: `u16 max_stack_count`
/// - `+0x2f..+0x33`: `u32 expire_time`
/// - `+0x33..+0x37`: `u32 price`
/// - `+0x37`: `u8 padding_37`
/// - `+0x38..+0x54`: `[u8; 28] generator_param`
/// - `+0x54..+0x58`: `u32 random_seed`
/// - `+0x58..+0x5e`: `[u8; 6] extra_param`
/// - `+0x5e..+0x61`: `coord: ItemGridCoord` (room, x, y)
/// - `+0x61..`: `custom_tail: Vec<u8>` (opaque trailing bytes)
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
    pub stack_count: u16,
    pub max_stack_count: u16,
    pub expire_time: u32,
    pub price: u32,
    pub padding_37: u8,
    pub generator_param: [u8; 28],
    pub random_seed: u32,
    pub extra_param: [u8; 6],
    pub coord: ItemGridCoord,
    /// Raw bytes beginning at frame offset 0x61. Legacy anchor: 0x0064bd5f.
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
            stack_count: 1,
            max_stack_count: 1,
            expire_time: 0,
            price: 0,
            padding_37: 0,
            generator_param: [0; 28],
            random_seed: 0,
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
        writer.write_u16_le(self.stack_count);
        writer.write_u16_le(self.max_stack_count);
        writer.write_u32_le(self.expire_time);
        writer.write_u32_le(self.price);
        writer.write_u8(self.padding_37);
        writer.write_fixed_array(self.generator_param);
        writer.write_u32_le(self.random_seed);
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
        let stack_count = reader.read_u16_le()?;
        let max_stack_count = reader.read_u16_le()?;
        let expire_time = reader.read_u32_le()?;
        let price = reader.read_u32_le()?;
        let padding_37 = reader.read_u8()?;
        let generator_param: [u8; 28] = reader.read_fixed_array()?;
        let random_seed = reader.read_u32_le()?;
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
            stack_count,
            max_stack_count,
            expire_time,
            price,
            padding_37,
            generator_param,
            random_seed,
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

/// Gói tin Client gửi yêu cầu mua vật phẩm từ cửa hàng NPC (`C2S_PlayerBuyCmd`, Opcode `0x27`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00668140`:
/// - Kích thước cố định: đúng **7 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x27`
/// - `+0x01..+0x04`: `[u8; 3] shop_header`
/// - `+0x04`: `u8 buy_idx` (Vị trí món đồ trong shop)
/// - `+0x05..+0x07`: `u16 count` (Số lượng mua / packed destination coords)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sPlayerBuyCmd {
    pub shop_header: [u8; 3],
    pub buy_idx: u8,
    pub count: u16,
}

impl C2sPlayerBuyCmd {
    pub const OPCODE: u8 = C2sOpcode::PlayerBuyCmd as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(shop_header: [u8; 3], buy_idx: u8, count: u16) -> Self {
        Self {
            shop_header,
            buy_idx,
            count,
        }
    }

    #[inline]
    pub const fn with_room_pos(
        shop_header: [u8; 3],
        buy_idx: u8,
        dest_room: u8,
        dest_pos: u8,
    ) -> Self {
        Self {
            shop_header,
            buy_idx,
            count: (dest_room as u16) | ((dest_pos as u16) << 8),
        }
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
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_array(self.shop_header);
        writer.write_u8(self.buy_idx);
        writer.write_u16_le(self.count);
        Ok(())
    }
}

impl DecodePacket for C2sPlayerBuyCmd {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let shop_header = reader.read_fixed_array::<3>()?;
        let buy_idx = reader.read_u8()?;
        let count = reader.read_u16_le()?;

        Ok(Self {
            shop_header,
            buy_idx,
            count,
        })
    }
}

/// Gói tin Server mở giao diện cửa hàng NPC bán đồ (`S2C_OpenSaleBoxSync`, Opcode `0x43`).
///
/// Trích xuất từ nhị phân 2021 tại `VA 0x0064e862`:
/// - Kích thước cố định: đúng **21 bytes** (`0x15`, `#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x43`
/// - `+0x01..+0x05`: `u32 shop_id`
/// - `+0x05..+0x09`: `u32 discount_rate`
/// - `+0x09..+0x0d`: `u32 shop_kind`
/// - `+0x0d..+0x11`: `u32 extra_param`
/// - `+0x11..+0x15`: `u32 reserved`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cOpenSaleBoxSync {
    pub shop_id: u32,
    pub discount_rate: u32,
    pub shop_kind: u32,
    pub extra_param: u32,
    pub reserved: u32,
}

impl S2cOpenSaleBoxSync {
    pub const OPCODE: u8 = S2cOpcode::OpenSaleBoxSync as u8;
    pub const PACKET_SIZE: usize = 21;

    #[inline]
    pub const fn new(shop_id: u32, discount_rate: u32, shop_kind: u32, extra_param: u32) -> Self {
        Self {
            shop_id,
            discount_rate,
            shop_kind,
            extra_param,
            reserved: 0,
        }
    }
}

impl GamePacket for S2cOpenSaleBoxSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cOpenSaleBoxSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.shop_id);
        writer.write_u32_le(self.discount_rate);
        writer.write_u32_le(self.shop_kind);
        writer.write_u32_le(self.extra_param);
        writer.write_u32_le(self.reserved);
        Ok(())
    }
}

impl DecodePacket for S2cOpenSaleBoxSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let shop_id = reader.read_u32_le()?;
        let discount_rate = reader.read_u32_le()?;
        let shop_kind = reader.read_u32_le()?;
        let extra_param = reader.read_u32_le()?;
        let reserved = reader.read_u32_le()?;

        Ok(Self {
            shop_id,
            discount_rate,
            shop_kind,
            extra_param,
            reserved,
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
    pub const UI_ID_STALL: u16 = 0x000e;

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
