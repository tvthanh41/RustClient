use crate::codec::{
    read_c2s_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::C2sOpcode;

const MAX_PACKET_SIZE: usize = 65_536;
const SUBCOMMAND_HEADER_SIZE: usize = 6;

fn decode_fixed<T>(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    read_fields: impl FnOnce(&mut PacketReader<'_>) -> Result<T, ProtocolError>,
) -> Result<T, ProtocolError> {
    let total_len = reader.remaining();
    let actual_opcode = reader.read_u8()?;
    if actual_opcode != opcode {
        return Err(ProtocolError::UnknownC2sOpcode(actual_opcode));
    }
    let packet = read_fields(reader)?;
    check_length(opcode, total_len - reader.remaining(), total_len)?;
    Ok(packet)
}

fn check_length(opcode: u8, expected: usize, actual: usize) -> Result<(), ProtocolError> {
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}

fn write_subcommand_header(
    writer: &mut PacketWriter,
    opcode: u8,
    total_len: usize,
    sub_cmd: u8,
) -> Result<(), ProtocolError> {
    if total_len > MAX_PACKET_SIZE {
        return Err(ProtocolError::PacketTooLarge {
            actual: total_len,
            max: MAX_PACKET_SIZE,
        });
    }
    writer.write_u8(opcode);
    writer.write_u32_le((total_len - 1) as u32);
    writer.write_u8(sub_cmd);
    Ok(())
}

fn encode_subcommand_payload(
    writer: &mut PacketWriter,
    opcode: u8,
    sub_cmd: u8,
    payload: &[u8],
) -> Result<(), ProtocolError> {
    write_subcommand_header(
        writer,
        opcode,
        SUBCOMMAND_HEADER_SIZE + payload.len(),
        sub_cmd,
    )?;
    writer.write_bytes(payload);
    Ok(())
}

fn decode_subcommand_payload(
    reader: &mut PacketReader<'_>,
    opcode: u8,
) -> Result<(u8, Vec<u8>), ProtocolError> {
    let total_len =
        read_c2s_variable_u32_header(reader, opcode, SUBCOMMAND_HEADER_SIZE, MAX_PACKET_SIZE)?;
    let sub_cmd = reader.read_u8()?;
    let payload = reader
        .read_bytes(total_len - SUBCOMMAND_HEADER_SIZE)?
        .to_vec();
    Ok((sub_cmd, payload))
}

/// `C2S 0x47 SyncCompList` (`SO2GameSvrD 0x0066a1ea`, fixed 6 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sSyncCompList {
    pub sub_cmd: u8,
    pub param: u32,
}

impl GamePacket for C2sSyncCompList {
    fn opcode(&self) -> u8 {
        C2sOpcode::SyncCompList as u8
    }
}

impl EncodePacket for C2sSyncCompList {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.sub_cmd);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sSyncCompList {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        decode_fixed(reader, C2sOpcode::SyncCompList as u8, |reader| {
            Ok(Self {
                sub_cmd: reader.read_u8()?,
                param: reader.read_u32_le()?,
            })
        })
    }
}

/// `C2S 0x52 RollAItem` (`SO2GameSvrD 0x0066a5f4`, fixed 10 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sRollAItem {
    pub action: u8,
    pub roll_id: u32,
    pub item_id: u32,
}

impl GamePacket for C2sRollAItem {
    fn opcode(&self) -> u8 {
        C2sOpcode::RollAItem as u8
    }
}

impl EncodePacket for C2sRollAItem {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.action);
        writer.write_u32_le(self.roll_id);
        writer.write_u32_le(self.item_id);
        Ok(())
    }
}

impl DecodePacket for C2sRollAItem {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        decode_fixed(reader, C2sOpcode::RollAItem as u8, |reader| {
            Ok(Self {
                action: reader.read_u8()?,
                roll_id: reader.read_u32_le()?,
                item_id: reader.read_u32_le()?,
            })
        })
    }
}

/// `C2S 0x5f QueryPlayerPos` (`SO2GameSvrD 0x0066b948`, fixed 33 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sQueryPlayerPos {
    pub payload: [u8; 32],
}

impl GamePacket for C2sQueryPlayerPos {
    fn opcode(&self) -> u8 {
        C2sOpcode::QueryPlayerPos as u8
    }
}

impl EncodePacket for C2sQueryPlayerPos {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_fixed_array(self.payload);
        Ok(())
    }
}

impl DecodePacket for C2sQueryPlayerPos {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        decode_fixed(reader, C2sOpcode::QueryPlayerPos as u8, |reader| {
            Ok(Self {
                payload: reader.read_fixed_array()?,
            })
        })
    }
}

/// `C2S 0x60 GetNewbieGift` (`SO2GameSvrD 0x0066b8aa`, fixed 5 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sGetNewbieGift {
    pub gift_id: u32,
}

impl GamePacket for C2sGetNewbieGift {
    fn opcode(&self) -> u8 {
        C2sOpcode::GetNewbieGift as u8
    }
}

impl EncodePacket for C2sGetNewbieGift {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.gift_id);
        Ok(())
    }
}

impl DecodePacket for C2sGetNewbieGift {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        decode_fixed(reader, C2sOpcode::GetNewbieGift as u8, |reader| {
            Ok(Self {
                gift_id: reader.read_u32_le()?,
            })
        })
    }
}

/// `C2S 0x4b DynChannelMsg` (`SO2GameSvrD 0x0066a434`, VarU32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sDynChannelMsg {
    pub sub_cmd: u8,
    pub payload: Vec<u8>,
}

impl GamePacket for C2sDynChannelMsg {
    fn opcode(&self) -> u8 {
        C2sOpcode::DynChannelMsg as u8
    }
}

impl EncodePacket for C2sDynChannelMsg {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        encode_subcommand_payload(writer, self.opcode(), self.sub_cmd, &self.payload)
    }
}

impl DecodePacket for C2sDynChannelMsg {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let (sub_cmd, payload) = decode_subcommand_payload(reader, C2sOpcode::DynChannelMsg as u8)?;
        Ok(Self { sub_cmd, payload })
    }
}

/// `C2S 0x66 SyncRequire` (`SO2GameSvrD 0x0066be72`, VarU32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sSyncRequire {
    pub sub_cmd: u8,
    pub payload: Vec<u8>,
}

impl GamePacket for C2sSyncRequire {
    fn opcode(&self) -> u8 {
        C2sOpcode::SyncRequire as u8
    }
}

impl EncodePacket for C2sSyncRequire {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        encode_subcommand_payload(writer, self.opcode(), self.sub_cmd, &self.payload)
    }
}

impl DecodePacket for C2sSyncRequire {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let (sub_cmd, payload) = decode_subcommand_payload(reader, C2sOpcode::SyncRequire as u8)?;
        Ok(Self { sub_cmd, payload })
    }
}

/// `C2S 0x67 AgentRequire` (`SO2GameSvrD 0x0066bf76`, VarU32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sAgentRequire {
    pub sub_cmd: u8,
    pub payload: Vec<u8>,
}

impl GamePacket for C2sAgentRequire {
    fn opcode(&self) -> u8 {
        C2sOpcode::AgentRequire as u8
    }
}

impl EncodePacket for C2sAgentRequire {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        encode_subcommand_payload(writer, self.opcode(), self.sub_cmd, &self.payload)
    }
}

impl DecodePacket for C2sAgentRequire {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let (sub_cmd, payload) = decode_subcommand_payload(reader, C2sOpcode::AgentRequire as u8)?;
        Ok(Self { sub_cmd, payload })
    }
}

/// `C2S 0x68 FightTeamNotify` (`SO2GameSvrD 0x0066c09c -> 0x00c9ec4e`, VarU32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sFightTeamNotify {
    pub sub_cmd: u8,
    pub team_id: u64,
    pub body: Vec<u8>,
}

impl C2sFightTeamNotify {
    const HEADER_SIZE: usize = SUBCOMMAND_HEADER_SIZE + size_of::<u64>();
}

impl GamePacket for C2sFightTeamNotify {
    fn opcode(&self) -> u8 {
        C2sOpcode::FightTeamNotify as u8
    }
}

impl EncodePacket for C2sFightTeamNotify {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        write_subcommand_header(
            writer,
            self.opcode(),
            Self::HEADER_SIZE + self.body.len(),
            self.sub_cmd,
        )?;
        writer.write_u64_le(self.team_id);
        writer.write_bytes(&self.body);
        Ok(())
    }
}

impl DecodePacket for C2sFightTeamNotify {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            C2sOpcode::FightTeamNotify as u8,
            Self::HEADER_SIZE,
            MAX_PACKET_SIZE,
        )?;
        Ok(Self {
            sub_cmd: reader.read_u8()?,
            team_id: reader.read_u64_le()?,
            body: reader.read_bytes(total_len - Self::HEADER_SIZE)?.to_vec(),
        })
    }
}

/// `C2S 0x6a WantedBossHandler` (`SO2GameSvrD 0x0066a264 -> 0x00de8a5c`, VarU32, 20 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sWantedBossHandler {
    pub sub_cmd: u8,
    pub reserved: u16,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
}

impl C2sWantedBossHandler {
    const PACKET_SIZE: usize = 20;
}

impl GamePacket for C2sWantedBossHandler {
    fn opcode(&self) -> u8 {
        C2sOpcode::WantedBossHandler as u8
    }
}

impl EncodePacket for C2sWantedBossHandler {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        write_subcommand_header(writer, self.opcode(), Self::PACKET_SIZE, self.sub_cmd)?;
        writer.write_u16_le(self.reserved);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        writer.write_u32_le(self.param3);
        Ok(())
    }
}

impl DecodePacket for C2sWantedBossHandler {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_c2s_variable_u32_header(
            reader,
            C2sOpcode::WantedBossHandler as u8,
            Self::PACKET_SIZE,
            Self::PACKET_SIZE,
        )?;
        Ok(Self {
            sub_cmd: reader.read_u8()?,
            reserved: reader.read_u16_le()?,
            param1: reader.read_u32_le()?,
            param2: reader.read_u32_le()?,
            param3: reader.read_u32_le()?,
        })
    }
}

/// `C2S 0x72 FriendRelation` (VarU32). See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sFriendRelation {
    /// `0x00` uses a `u32` parameter and a length-prefixed TCVN3 name with a trailing byte.
    InviteRequest { param: u32, name: String },
    /// `0x01` uses a `u32` reply flag and a length-prefixed TCVN3 name with a trailing byte.
    InviteReply { reply_flag: u32, name: String },
    /// `0x02` carries a group and its members as tagged, NUL-terminated TCVN3 strings.
    GroupBatch {
        unit_group: String,
        members: Vec<String>,
    },
    /// `0x03` carries two flag bytes.
    SyncRequest { flags: [u8; 2] },
    /// `0x08` uses a `u32` relation code and a length-prefixed TCVN3 name with a trailing byte.
    AddRelation { rel_code: u32, name: String },
    /// `0x0d` carries one flag byte.
    SetFlag { flag: u8 },
    /// Preserves the payload of unverified subcommands.
    Other { sub_cmd: u8, payload: Vec<u8> },
}

impl C2sFriendRelation {
    const OPCODE: u8 = C2sOpcode::FriendRelation as u8;
    const NAMED_MIN_SIZE: usize = SUBCOMMAND_HEADER_SIZE + 6;
    const GROUP_BATCH_MIN_SIZE: usize = SUBCOMMAND_HEADER_SIZE + 3;

    fn encode_named(
        writer: &mut PacketWriter,
        sub_cmd: u8,
        param: u32,
        name: &str,
    ) -> Result<(), ProtocolError> {
        let encoded = jx2_data::utf8_to_tcvn3(name);
        let len = u8::try_from(encoded.len()).map_err(|_| ProtocolError::PacketTooLarge {
            actual: encoded.len(),
            max: u8::MAX as usize,
        })?;
        write_subcommand_header(
            writer,
            Self::OPCODE,
            Self::NAMED_MIN_SIZE + encoded.len(),
            sub_cmd,
        )?;
        writer.write_u32_le(param);
        writer.write_u8(len);
        writer.write_bytes(&encoded);
        writer.write_u8(0);
        Ok(())
    }

    fn decode_group_batch(
        reader: &mut PacketReader<'_>,
        total_len: usize,
    ) -> Result<Self, ProtocolError> {
        if total_len < Self::GROUP_BATCH_MIN_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::GROUP_BATCH_MIN_SIZE,
                actual: total_len,
            });
        }
        if reader.read_u8()? != 0x01 {
            return Err(ProtocolError::InvalidField(
                "friend relation group batch start tag",
            ));
        }
        let unit_group = read_nul_tcvn3(reader)?;
        let mut members = Vec::new();
        loop {
            match reader.read_u8()? {
                0x00 => break,
                0x02 => members.push(read_nul_tcvn3(reader)?),
                _ => {
                    return Err(ProtocolError::InvalidField(
                        "friend relation group batch member tag",
                    ));
                }
            }
        }
        check_length(Self::OPCODE, total_len - reader.remaining(), total_len)?;
        Ok(Self::GroupBatch {
            unit_group,
            members,
        })
    }
}

fn read_nul_tcvn3(reader: &mut PacketReader<'_>) -> Result<String, ProtocolError> {
    let bytes = reader.remaining_slice();
    let nul_index =
        bytes
            .iter()
            .position(|&byte| byte == 0)
            .ok_or(ProtocolError::UnexpectedEof {
                expected: bytes.len() + 1,
                actual: bytes.len(),
            })?;
    let bytes = reader.read_bytes(nul_index + 1)?;
    Ok(jx2_data::tcvn3_to_utf8(&bytes[..nul_index]))
}

impl GamePacket for C2sFriendRelation {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sFriendRelation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::InviteRequest { param, name } => Self::encode_named(writer, 0x00, *param, name),
            Self::InviteReply { reply_flag, name } => {
                Self::encode_named(writer, 0x01, *reply_flag, name)
            }
            Self::AddRelation { rel_code, name } => {
                Self::encode_named(writer, 0x08, *rel_code, name)
            }
            Self::GroupBatch {
                unit_group,
                members,
            } => {
                let unit_group = jx2_data::utf8_to_tcvn3(unit_group);
                let members: Vec<_> = members
                    .iter()
                    .map(|member| jx2_data::utf8_to_tcvn3(member))
                    .collect();
                let total_len = Self::GROUP_BATCH_MIN_SIZE
                    + unit_group.len()
                    + members.iter().map(|member| 2 + member.len()).sum::<usize>();
                write_subcommand_header(writer, Self::OPCODE, total_len, 0x02)?;
                writer.write_u8(0x01);
                writer.write_bytes(&unit_group);
                writer.write_u8(0);
                for member in members {
                    writer.write_u8(0x02);
                    writer.write_bytes(&member);
                    writer.write_u8(0);
                }
                writer.write_u8(0);
                Ok(())
            }
            Self::SyncRequest { flags } => {
                write_subcommand_header(writer, Self::OPCODE, 8, 0x03)?;
                writer.write_fixed_array(*flags);
                Ok(())
            }
            Self::SetFlag { flag } => {
                write_subcommand_header(writer, Self::OPCODE, 7, 0x0d)?;
                writer.write_u8(*flag);
                Ok(())
            }
            Self::Other { sub_cmd, payload } => {
                encode_subcommand_payload(writer, Self::OPCODE, *sub_cmd, payload)
            }
        }
    }
}

impl DecodePacket for C2sFriendRelation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            SUBCOMMAND_HEADER_SIZE,
            MAX_PACKET_SIZE,
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0x00 | 0x01 | 0x08 => {
                if total_len < Self::NAMED_MIN_SIZE {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: Self::NAMED_MIN_SIZE,
                        actual: total_len,
                    });
                }
                let param = reader.read_u32_le()?;
                let len = reader.read_u8()? as usize;
                check_length(Self::OPCODE, Self::NAMED_MIN_SIZE + len, total_len)?;
                let name = jx2_data::tcvn3_to_utf8(reader.read_bytes(len)?);
                let _ = reader.read_u8()?;
                Ok(match sub_cmd {
                    0x00 => Self::InviteRequest { param, name },
                    0x01 => Self::InviteReply {
                        reply_flag: param,
                        name,
                    },
                    _ => Self::AddRelation {
                        rel_code: param,
                        name,
                    },
                })
            }
            0x02 => Self::decode_group_batch(reader, total_len),
            0x03 => {
                check_length(Self::OPCODE, 8, total_len)?;
                Ok(Self::SyncRequest {
                    flags: reader.read_fixed_array()?,
                })
            }
            0x0d => {
                check_length(Self::OPCODE, 7, total_len)?;
                Ok(Self::SetFlag {
                    flag: reader.read_u8()?,
                })
            }
            _ => Ok(Self::Other {
                sub_cmd,
                payload: reader
                    .read_bytes(total_len - SUBCOMMAND_HEADER_SIZE)?
                    .to_vec(),
            }),
        }
    }
}
