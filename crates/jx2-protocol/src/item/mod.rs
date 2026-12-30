mod economy;
mod enhance_craft;
mod inventory;
mod lifeskill;
mod stall;
mod trade;

use std::fmt::Write as _;

use md5::{Digest, Md5};

use crate::codec::{PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;

pub use economy::{
    C2sBoxOperation, C2sExchangeMoney, S2cBagSilverSync, S2cBoxOperationSync, S2cExchangeMoney,
    S2cOpenSaleSync, S2cOpenStoreBoxSync, S2cOpenUiSync, S2cStorageSilverSync, S2cSystemMessageId,
};
pub use enhance_craft::{
    C2sBaGuaSuit, C2sCleanEnhance2Room, C2sCollectionOper, C2sComposeSilingMountBegin,
    C2sComposeSilingMountCancel, C2sDisassembleLeftPearl, C2sIdentifyItem, C2sIdentifyLeftPearl,
    C2sItemBeset, C2sItemCompose, C2sItemEnhance2, C2sLingShiCompose, C2sQuenchLeftPearl,
    C2sStoneEpurate, C2sStuffEpurate, C2sSwordCollectorClean, C2sSwordCollectorUpgrade,
};
pub use inventory::{
    C2sItemLockOp, C2sPlayerBuyCmd, C2sPlayerMoveItem, C2sRepairItem, C2sSellItem, C2sSeparateItem,
    C2sUseItem, ItemGridCoord, S2cIdentifyItemSync, S2cItemCountSync, S2cItemDurabilitySync,
    S2cItemMoveRejected, S2cItemMoved, S2cItemRemove, S2cItemSessionReset, S2cItemSync,
    S2cQuickBarSync,
};
pub use lifeskill::{
    C2sCatchLifeSkill, S2cBookPracticeSync, S2cLifeSkillLearnSync, S2cLifeSkillNotifySync,
    S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove, S2cLifeSkillSync, S2cLifeSkillUpdateSync,
};
pub use stall::{
    C2sStallBuy, C2sStallMarkPrice, C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall,
    S2cStallAdvSync, S2cStallRestoreSync, StallItemPrice,
};
pub use trade::{
    C2sReplyStartTrade, C2sTradeApplyStart, C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync,
    C2sTradePutItem, C2sTradeReplyStart, C2sTradeStateChange, S2cTradeApplySync, S2cTradeMoneySync,
    S2cTradeStartSync, S2cTradeStateSync,
};

pub(super) fn read_fixed_header(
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

pub(super) fn read_s2c_0x32_sub(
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

pub(super) fn encode_exchange_money(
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

pub(super) fn decode_exchange_money(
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

pub(super) fn encode_md5_password_slot(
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
