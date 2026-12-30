use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::read_fixed_header;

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
