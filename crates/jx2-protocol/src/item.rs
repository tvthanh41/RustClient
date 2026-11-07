use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Tọa độ vị trí một ô trong hệ thống hòm đồ / túi đồ / rương trang bị
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ItemGridCoord {
    /// Phân loại kho đồ: 0 = Rương trang bị, 1 = Hành trang chính (F4), 2 = Rương chứa đồ (F5)...
    pub room: u8,
    /// Cột x (tọa độ ngang)
    pub x: u8,
    /// Dòng y (tọa độ dọc)
    pub y: u8,
}

impl ItemGridCoord {
    #[inline]
    pub const fn new(room: u8, x: u8, y: u8) -> Self {
        Self { room, x, y }
    }
}

/// Gói tin đồng bộ chi tiết Vật phẩm (`S2C_ItemSync`, Opcode `0x31`).
///
/// Trích xuất từ nhị phân gốc 2021 tại `VA 0x0064b422`:
/// - Kích thước cơ sở: đúng **97 bytes** (`0x61`) kèm chuỗi tùy biến `custom_str` biến thiên ở cuối.
/// - `+0x00`: `u8 opcode = 0x31`
/// - `+0x01..+0x03`: `u16 wLength` (`total_len - 1`, Little-Endian)
/// - `+0x03..+0x05`: `u16 reserved`
/// - `+0x05..+0x09`: `u32 item_id`
/// - `+0x09`: `u8 genre` (Thể loại chính: 1 = Trang bị, 2 = Dược phẩm/Tiêu hao...)
/// - `+0x0a`: `u8 detail` (Phân loại chi tiết)
/// - `+0x0b..+0x0d`: `u16 particular` (ID mẫu vật phẩm)
/// - `+0x0d..+0x11`: `u32 level` (Đẳng cấp yêu cầu / cấp bậc đồ)
/// - `+0x11`: `u8 series` (Ngũ hành)
/// - `+0x12..+0x16`: `u32 luck` (May mắn)
/// - `+0x16..+0x1c`: `[u16; 3] magic_level` (Cấp độ của 3 dòng thuộc tính ma pháp)
/// - `+0x1c..+0x22`: `[u16; 3] magic_value` (Giá trị của 3 dòng thuộc tính ma pháp)
/// - `+0x22..+0x26`: `u32 bit_flags` (Cờ trạng thái: Khóa, Giám định, v.v.)
/// - `+0x26`: `u8 enhance` (Cấp cường hóa `+0..+15`)
/// - `+0x27..+0x29`: `u16 cur_durability` (Độ bền hiện tại)
/// - `+0x29..+0x2b`: `u16 max_durability` (Độ bền tối đa)
/// - `+0x2b..+0x2d`: `u16 stack_count` (Số lượng xếp chồng hiện tại)
/// - `+0x2d..+0x2f`: `u16 max_stack_count` (Giới hạn xếp chồng)
/// - `+0x2f..+0x33`: `u32 expire_time` (Thời hạn sử dụng tính bằng epoch timestamp)
/// - `+0x33..+0x37`: `u32 price` (Giá bán ra cửa hàng NPC)
/// - `+0x37`: `u8 padding_37`
/// - `+0x38..+0x54`: `[u8; 28] generator_param` (28 bytes thông số sinh đồ)
/// - `+0x54..+0x58`: `u32 random_seed`
/// - `+0x58..+0x5e`: `[u8; 6] extra_param`
/// - `+0x5e..+0x61`: `coord: ItemGridCoord` (Vị trí room, x, y)
/// - `+0x61..`: `custom_str: String` (Chuỗi tên riêng / người chế tạo mã hóa TCVN3)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cItemSync {
    pub reserved: u16,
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
    pub cur_durability: u16,
    pub max_durability: u16,
    pub stack_count: u16,
    pub max_stack_count: u16,
    pub expire_time: u32,
    pub price: u32,
    pub padding_37: u8,
    pub generator_param: [u8; 28],
    pub random_seed: u32,
    pub extra_param: [u8; 6],
    pub coord: ItemGridCoord,
    pub custom_str: String,
}

impl S2cItemSync {
    pub const OPCODE: u8 = S2cOpcode::ItemSync as u8;
    pub const BASE_PACKET_SIZE: usize = 97;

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
            reserved: 0,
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
            cur_durability: 100,
            max_durability: 100,
            stack_count: 1,
            max_stack_count: 1,
            expire_time: 0,
            price: 0,
            padding_37: 0,
            generator_param: [0; 28],
            random_seed: 0,
            extra_param: [0; 6],
            coord,
            custom_str: String::new(),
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
        writer.write_u8(Self::OPCODE);

        let custom_bytes = if self.custom_str.is_empty() {
            Vec::new()
        } else {
            jx2_data::utf8_to_tcvn3(&self.custom_str)
        };

        let total_len = Self::BASE_PACKET_SIZE + custom_bytes.len();
        let w_len = (total_len - 1) as u16;

        writer.write_u16_le(w_len);
        writer.write_u16_le(self.reserved);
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
        writer.write_u16_le(self.cur_durability);
        writer.write_u16_le(self.max_durability);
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

        if !custom_bytes.is_empty() {
            writer.write_bytes(&custom_bytes);
        }

        Ok(())
    }
}

impl DecodePacket for S2cItemSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }

        let w_len = reader.read_u16_le()? as usize;
        let total_len = w_len + 1;
        if total_len < Self::BASE_PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::BASE_PACKET_SIZE,
                actual: total_len,
            });
        }

        let reserved = reader.read_u16_le()?;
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
        let cur_durability = reader.read_u16_le()?;
        let max_durability = reader.read_u16_le()?;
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

        let custom_str_len = total_len - Self::BASE_PACKET_SIZE;
        let custom_str = if custom_str_len > 0 {
            reader.read_variable_tcvn3_str(custom_str_len)?
        } else {
            String::new()
        };

        Ok(Self {
            reserved,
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
            cur_durability,
            max_durability,
            stack_count,
            max_stack_count,
            expire_time,
            price,
            padding_37,
            generator_param,
            random_seed,
            extra_param,
            coord: ItemGridCoord::new(room, x, y),
            custom_str,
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

/// Gói tin Server xác nhận đồng bộ vị trí vật phẩm (`S2C_PlayerMoveItemSync`, Opcode `0x38`).
///
/// Trích xuất từ nhị phân 2021 tại `VA 0x0064d222`:
/// - Kích thước cố định: đúng **9 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x38`
/// - `+0x01..+0x05`: `i32 packed_pos`
/// - `+0x05..+0x09`: `u32 item_id`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cPlayerMoveItemSync {
    pub packed_pos: i32,
    pub item_id: u32,
}

impl S2cPlayerMoveItemSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerMoveItemSync as u8;
    pub const PACKET_SIZE: usize = 9;

    #[inline]
    pub const fn new(packed_pos: i32, item_id: u32) -> Self {
        Self {
            packed_pos,
            item_id,
        }
    }
}

impl GamePacket for S2cPlayerMoveItemSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerMoveItemSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i32_le(self.packed_pos);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerMoveItemSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let packed_pos = reader.read_i32_le()?;
        let item_id = reader.read_u32_le()?;
        Ok(Self {
            packed_pos,
            item_id,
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
    pub const fn with_room_pos(shop_header: [u8; 3], buy_idx: u8, dest_room: u8, dest_pos: u8) -> Self {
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
    pub const fn new(
        shop_id: u32,
        discount_rate: u32,
        shop_kind: u32,
        extra_param: u32,
    ) -> Self {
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

/// Lệnh gửi lời mời giao dịch (`C2S_TradeApplyStart`, Opcode `0x34`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x006696be -> 0x005426ea:
/// `target_player_id` được đọc trực tiếp tại `+0x01..+0x05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeApplyStart {
    pub target_player_id: u32,
    pub reserved: u8,
}

impl C2sTradeApplyStart {
    pub const OPCODE: u8 = C2sOpcode::TradeApplyStart as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(target_player_id: u32) -> Self {
        Self {
            target_player_id,
            reserved: 0,
        }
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
        writer.write_u8(self.reserved);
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
        let reserved = reader.read_u8()?;
        Ok(Self {
            target_player_id,
            reserved,
        })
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

/// Lệnh lấy lại vật phẩm từ bàn giao dịch về túi (`C2S_TradeGetItem`, Opcode `0x37`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x006697c6 -> 0x00541e4c:
/// `+0x01`: x, `+0x02`: y, `+0x03..+0x06`: padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeGetItem {
    pub x: u8,
    pub y: u8,
    pub reserved: [u8; 3],
}

impl C2sTradeGetItem {
    pub const OPCODE: u8 = C2sOpcode::TradeGetItem as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(x: u8, y: u8) -> Self {
        Self {
            x,
            y,
            reserved: [0; 3],
        }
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
        writer.write_fixed_array(self.reserved);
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
        let reserved = reader.read_fixed_array::<3>()?;

        Ok(Self { x, y, reserved })
    }
}

/// Lệnh đồng bộ lượng tiền giao dịch (`C2S_TradeMonySync`, Opcode `0x38`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x0066981e -> 0x00541fb8:
/// `+0x01..+0x05`: `i32 money`, `+0x05`: padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeMoneySync {
    pub trade_money: i32,
    pub reserved: u8,
}

impl C2sTradeMoneySync {
    pub const OPCODE: u8 = C2sOpcode::TradeMonySync as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(trade_money: i32) -> Self {
        Self {
            trade_money,
            reserved: 0,
        }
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
        writer.write_u8(self.reserved);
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
        let reserved = reader.read_u8()?;
        Ok(Self {
            trade_money,
            reserved,
        })
    }
}

/// Lệnh chuyển đổi trạng thái giao dịch: Khóa / Đồng ý / Hủy (`C2S_TradeStateChange`, Opcode `0x39`, 6 bytes).
///
/// Trích xuất từ SO2GameSvrD @ 0x00669876 -> 0x0054289c:
/// `+0x01`: `new_state: u8` (0=UnLock, 1=Lock, 2=Confirm), `+0x02..+0x06`: padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTradeStateChange {
    pub new_state: u8,
    pub reserved: u32,
}

impl C2sTradeStateChange {
    pub const OPCODE: u8 = C2sOpcode::TradeStateChange as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(new_state: u8) -> Self {
        Self {
            new_state,
            reserved: 0,
        }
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
        writer.write_u32_le(self.reserved);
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
        let reserved = reader.read_u32_le()?;
        Ok(Self {
            new_state,
            reserved,
        })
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
