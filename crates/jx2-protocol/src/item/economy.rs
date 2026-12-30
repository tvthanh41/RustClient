use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::{
    decode_exchange_money, encode_box_password_slot, encode_exchange_money, read_fixed_header,
    read_s2c_0x32_sub,
};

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
