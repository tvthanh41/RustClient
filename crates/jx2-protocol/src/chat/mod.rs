mod channel;
mod tong_c2s;
mod tong_s2c;
mod tong_types;

pub use channel::{C2sExtendChat, S2cChatChannel, S2cDynChannelSync};
pub use tong_c2s::{C2sNewTongHandler, C2sTongChatSend};
pub use tong_s2c::S2cNewTongHandler;
pub use tong_types::{
    C2sTongCreatePayload, C2sTongSub0bPayload, C2sTongSub1cPayload, S2cTongBaseInfo,
    S2cTongBaseRefresh, S2cTongEventEntry, S2cTongFullInitPayload, S2cTongMemberEntry,
    S2cTongSub25Payload, S2cTongSummaryPayload,
};

use crate::codec::{PacketReader, PacketWriter};
use crate::error::ProtocolError;

const CHAT_RESERVED_SENTINEL: u32 = 0xffff_ffff;
const CHAR_NAME_LEN: usize = 32;

pub(super) fn check_exact_len(
    opcode: u8,
    expected: usize,
    actual: usize,
) -> Result<(), ProtocolError> {
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}

pub(super) fn check_min_len(opcode: u8, min: usize, actual: usize) -> Result<(), ProtocolError> {
    if actual < min {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected: min,
            actual,
        });
    }
    Ok(())
}

pub(super) fn encode_u8_tcvn3(text: &str) -> Result<Vec<u8>, ProtocolError> {
    let bytes = jx2_data::utf8_to_tcvn3(text);
    if bytes.len() > u8::MAX as usize {
        return Err(ProtocolError::PacketTooLarge {
            actual: bytes.len(),
            max: u8::MAX as usize,
        });
    }
    Ok(bytes)
}

pub(super) fn read_u8_tcvn3(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    header_len: usize,
    total_len: usize,
) -> Result<String, ProtocolError> {
    let msg_len = reader.read_u8()? as usize;
    check_exact_len(opcode, header_len + msg_len, total_len)?;
    reader.read_variable_tcvn3_str(msg_len)
}

pub(super) fn read_u16_tcvn3(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    header_len: usize,
    total_len: usize,
) -> Result<String, ProtocolError> {
    let msg_len = reader.read_u16_le()? as usize;
    check_exact_len(opcode, header_len + msg_len, total_len)?;
    reader.read_variable_tcvn3_str(msg_len)
}

pub(super) fn encode_empty_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    max_size: usize,
) -> Result<(), ProtocolError> {
    writer.write_s2c_variable_u32_header(opcode, 6, Some(max_size))?;
    writer.write_u8(sub_cmd);
    Ok(())
}

pub(super) fn encode_u32_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    value: u32,
    max_size: usize,
) -> Result<(), ProtocolError> {
    writer.write_s2c_variable_u32_header(opcode, 10, Some(max_size))?;
    writer.write_u8(sub_cmd);
    writer.write_u32_le(value);
    Ok(())
}

pub(super) fn encode_u16_tcvn3_sub(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    text: &str,
    max_size: usize,
) -> Result<(), ProtocolError> {
    let text_bytes = jx2_data::utf8_to_tcvn3(text);
    let text_len = u16::try_from(text_bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
        actual: 8 + text_bytes.len(),
        max: max_size,
    })?;
    writer.write_s2c_variable_u32_header(opcode, 8 + text_bytes.len(), Some(max_size))?;
    writer.write_u8(sub_cmd);
    writer.write_u16_le(text_len);
    writer.write_bytes(&text_bytes);
    Ok(())
}
