use super::tong_c2s::{write_tong_c2s_header, C2sNewTongHandler};
use super::tong_s2c::S2cNewTongHandler;
use super::{check_exact_len, check_min_len};
use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;
pub(super) const TONG_EVENT_MSG_LEN: usize = 256;
pub(super) const TONG_MEMBER_ENTRY_LEN: usize = 95;
pub(super) const TONG_EVENT_ENTRY_LEN: usize = 4 + TONG_EVENT_MSG_LEN;
pub(super) const TONG_ALL_EVENTS_MAX_COUNT: usize = 20;
pub(super) const TONG_ALL_EVENTS_LEN: usize = 10 + TONG_ALL_EVENTS_MAX_COUNT * TONG_EVENT_ENTRY_LEN;
pub(super) const TONG_CHAT_MAX_MSG_LEN: usize = 64;
pub(super) const TONG_CHAT_MAX_SUB_CHANNEL: u32 = 6;
/// Payload for `S2cNewTongHandler::BaseInfo` (`0x62` sub `0x28`, 107 B).
///
/// Boxed inside `S2cNewTongHandler` so `ServerPacket` stays `<= 64` bytes on the stack.
/// See `docs/evidence/guild-roster-and-board-contract.md` §1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongBaseInfo {
    pub tong_name: String,
    pub duty_title: String,
    pub tong_flag: u8,
    pub tong_figure: u32,
    pub raw_metrics: [u32; 8],
}

impl S2cTongBaseInfo {
    #[inline]
    pub const fn role_slot_index(&self) -> u32 {
        self.raw_metrics[0]
    }

    #[inline]
    pub const fn member_right_flags(&self) -> u32 {
        self.raw_metrics[1]
    }

    #[inline]
    pub const fn population(&self) -> u32 {
        self.raw_metrics[2]
    }

    #[inline]
    pub const fn duty_rank(&self) -> u32 {
        self.raw_metrics[3]
    }

    #[inline]
    pub const fn manage_status_flags(&self) -> u32 {
        self.raw_metrics[4]
    }

    #[inline]
    pub const fn level(&self) -> u32 {
        self.raw_metrics[5]
    }

    #[inline]
    pub const fn cash(&self) -> u32 {
        self.raw_metrics[6]
    }

    #[inline]
    pub const fn personal_liveness(&self) -> u32 {
        self.raw_metrics[7]
    }
}

/// One member entry in `S2cNewTongHandler::MemberList` (`0x62` sub `0x05`, 95 B stride).
///
/// See `docs/evidence/guild-roster-and-board-contract.md` §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongMemberEntry {
    pub name: String,
    pub title: String,
    pub sex_or_route: u8,
    pub online: bool,
    pub level: u8,
    pub join_time: u32,
    pub weekly_liveness: u32,
    pub contribution: u32,
    pub salary_or_score: u32,
    pub reserved: [u8; 8],
    pub last_logout_or_id: u32,
}

/// One event entry in `S2cNewTongHandler::AllEvents` (`0x62` sub `0x34`, 260 B stride).
///
/// See `docs/evidence/guild-roster-and-board-contract.md` §4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongEventEntry {
    pub timestamp_or_id: u32,
    pub message: String,
}

/// Payload for `S2C 0x62` sub `0x02` (`0x005a3610`) & `0x09` (`0x005a3ed0`): `101 + duties.len()*44` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongSummaryPayload {
    pub tong_info: [u8; 93],
    pub duties: Vec<[u8; 44]>,
}

/// Payload for `S2C 0x62` sub `0x03` (`0x005a3740`): `146 + duties.len()*44` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongFullInitPayload {
    pub reason: u8,
    pub header_triad: [u32; 3],
    pub tong_info: [u8; 93],
    pub extra_name: String,
    pub duties: Vec<[u8; 44]>,
}

/// Payload for `S2C 0x62` sub `0x25` (`0x005a5920`, CDC `0x59`): `175 + entries.len()*32` B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTongSub25Payload {
    pub param: u32,
    pub text_a: String,       // fixed 129 B TCVN3
    pub text_b: String,       // fixed 32 B TCVN3
    pub entries: Vec<String>, // each fixed 32 B TCVN3
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongCreatePayload {
    pub tong_name: String,
    pub faction_or_title: String,
    pub declaration: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongSub0bPayload {
    pub name_a: String,
    pub name_b: String,
    pub str_a: String,
    pub str_b: String,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub param4: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sTongSub1cPayload {
    pub str_a: String,
    pub str_b: String,
    pub param1: u32,
    pub param2: u32,
}
pub(super) fn encode_tong_summary(
    writer: &mut PacketWriter,
    sub_cmd: u8,
    payload: &S2cTongSummaryPayload,
) -> Result<(), ProtocolError> {
    let total_len = payload
        .duties
        .len()
        .checked_mul(44)
        .and_then(|n| n.checked_add(101))
        .ok_or(ProtocolError::PacketTooLarge {
            actual: usize::MAX,
            max: S2cNewTongHandler::MAX_SIZE,
        })?;
    let count = u16::try_from(payload.duties.len()).map_err(|_| ProtocolError::PacketTooLarge {
        actual: total_len,
        max: S2cNewTongHandler::MAX_SIZE,
    })?;
    writer.write_s2c_variable_u32_header(
        S2cNewTongHandler::OPCODE,
        total_len,
        Some(S2cNewTongHandler::MAX_SIZE),
    )?;
    writer.write_u8(sub_cmd);
    writer.write_fixed_array(payload.tong_info);
    writer.write_u16_le(count);
    for duty in &payload.duties {
        writer.write_fixed_array(*duty);
    }
    Ok(())
}

pub(super) fn decode_tong_summary(
    reader: &mut PacketReader<'_>,
    total_len: usize,
) -> Result<S2cTongSummaryPayload, ProtocolError> {
    check_min_len(S2cNewTongHandler::OPCODE, 101, total_len)?;
    let tong_info = reader.read_fixed_array::<93>()?;
    let count = reader.read_u16_le()? as usize;
    let expected = count
        .checked_mul(44)
        .and_then(|n| n.checked_add(101))
        .ok_or(ProtocolError::PacketTooLarge {
            actual: usize::MAX,
            max: S2cNewTongHandler::MAX_SIZE,
        })?;
    check_exact_len(S2cNewTongHandler::OPCODE, expected, total_len)?;
    let mut duties = Vec::with_capacity(count);
    for _ in 0..count {
        duties.push(reader.read_fixed_array::<44>()?);
    }
    Ok(S2cTongSummaryPayload { tong_info, duties })
}

pub(super) fn encode_tong_entries(
    writer: &mut PacketWriter,
    sub_opcode: u8,
    entries: &[(u8, u32)],
) -> Result<(), ProtocolError> {
    if entries.is_empty() || entries.len() > 2 {
        return Err(ProtocolError::LengthMismatch {
            opcode: C2sNewTongHandler::OPCODE,
            expected: 12,
            actual: 7 + entries.len() * 5,
        });
    }
    write_tong_c2s_header(writer, sub_opcode, 7 + entries.len() * 5)?;
    writer.write_u8(entries.len() as u8);
    for &(kind, value) in entries {
        writer.write_u8(kind);
        writer.write_u32_le(value);
    }
    Ok(())
}

pub(super) fn decode_tong_entries(
    reader: &mut PacketReader<'_>,
    total_len: usize,
) -> Result<Vec<(u8, u32)>, ProtocolError> {
    check_min_len(C2sNewTongHandler::OPCODE, 7, total_len)?;
    let count = reader.read_u8()? as usize;
    if count == 0 || count > 2 {
        return Err(ProtocolError::LengthMismatch {
            opcode: C2sNewTongHandler::OPCODE,
            expected: 12,
            actual: total_len,
        });
    }
    check_exact_len(C2sNewTongHandler::OPCODE, 7 + count * 5, total_len)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push((reader.read_u8()?, reader.read_u32_le()?));
    }
    Ok(out)
}
/// Signals client UI to refresh guild/tong base state (`S2C 0x78`, Fixed 1 B).
/// Legacy anchor: `z_unpacked.exe 0x004e2940`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct S2cTongBaseRefresh;

impl S2cTongBaseRefresh {
    pub const OPCODE: u8 = S2cOpcode::TongBaseRefresh as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for S2cTongBaseRefresh {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTongBaseRefresh {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for S2cTongBaseRefresh {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self)
    }
}
