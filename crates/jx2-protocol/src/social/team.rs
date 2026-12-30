use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::expect_exact_payload_len;

/// Sub-opcodes for `C2S_Team` (`0x2a`).
///
/// Verified against `z_unpacked.exe` (`0x0050aff0`, jump table `0x0050b5a8`) and
/// `SO2GameSvrD` (`C2S_Team` `0x00668b88`, jump table `0x013ab300`, `sub_cmd <= 0x0c`).
/// See `docs/evidence/party-guild-screen-contract.md` §2.2.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TeamSubCmd {
    /// 0: Create a new party (`param1 = 0, param2 = 0`).
    CreateTeam = 0,
    /// 1: Close party recruitment / legacy dismiss (`param1 = 0, param2 = 0`).
    CloseTeam = 1,
    /// 2: Leader disbands the party (`param1 = 0, param2 = 0`).
    DismissTeam = 2,
    /// 3: Leader invites target player (`param1 = target_dw_id, param2 = 0`).
    InviteJoin = 3,
    /// 4: Solo player applies to join leader's party (`param1 = leader_dw_id, param2 = 0`).
    ApplyJoin = 4,
    /// 5: Member leaves the party (`param1 = 0, param2 = 0`).
    LeaveTeam = 5,
    /// 6: Target player replies to party invite (`param1 = inviter_dw_id, param2 = accept 0|1`).
    ReplyInvite = 6,
    /// 7: Leader replies to join application (`param1 = applicant_dw_id, param2 = accept 0|1`).
    ReplyApply = 7,
    /// 8: Leader kicks a party member (`param1 = member_dw_id, param2 = 0`).
    KickMember = 8,
    /// 9: Leader transfers leadership to a member (`param1 = member_dw_id, param2 = 0`).
    TransferLeader = 9,
    /// 10: Leader sets loot distribution mode (`param1 = 0, param2 = mode 0..=3`).
    SetLootMode = 10,
    /// 11: Toggle auto-reject incoming party invites (`param1 = 0, param2 = reject 0|1`).
    SetRejectInvite = 11,
    /// 12: Toggle party UI/apply flag `0x40` (`param1 = 0, param2 = enabled 0|1`).
    SetTeamFlag0x40 = 12,
}

impl TryFrom<u8> for TeamSubCmd {
    type Error = ProtocolError;

    #[inline]
    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0 => Ok(Self::CreateTeam),
            1 => Ok(Self::CloseTeam),
            2 => Ok(Self::DismissTeam),
            3 => Ok(Self::InviteJoin),
            4 => Ok(Self::ApplyJoin),
            5 => Ok(Self::LeaveTeam),
            6 => Ok(Self::ReplyInvite),
            7 => Ok(Self::ReplyApply),
            8 => Ok(Self::KickMember),
            9 => Ok(Self::TransferLeader),
            10 => Ok(Self::SetLootMode),
            11 => Ok(Self::SetRejectInvite),
            12 => Ok(Self::SetTeamFlag0x40),
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: C2sOpcode::Team as u8,
                sub_opcode: invalid,
            }),
        }
    }
}

/// Fixed 10-byte party action packet (`C2S_Team`, Opcode `0x2a`).
///
/// Layout (`#pragma pack(1)`): `+0x00 = 0x2a`, `+0x01 = sub_cmd (0..=12)`,
/// `+0x02..+0x06 = param1 (i32 LE)`, `+0x06..+0x0a = param2 (i32 LE)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sTeamCmd {
    pub sub_cmd: TeamSubCmd,
    pub param1: i32,
    pub param2: i32,
}

impl C2sTeamCmd {
    pub const OPCODE: u8 = C2sOpcode::Team as u8;
    pub const PACKET_SIZE: usize = 10;

    #[inline]
    pub const fn new(sub_cmd: TeamSubCmd, param1: i32, param2: i32) -> Self {
        Self {
            sub_cmd,
            param1,
            param2,
        }
    }

    /// Create a new party (`sub 0`).
    #[inline]
    pub const fn create_team() -> Self {
        Self::new(TeamSubCmd::CreateTeam, 0, 0)
    }

    /// Close party / legacy dismiss (`sub 1`).
    #[inline]
    pub const fn close_team() -> Self {
        Self::new(TeamSubCmd::CloseTeam, 0, 0)
    }

    /// Leader disbands the party (`sub 2`).
    #[inline]
    pub const fn dismiss_team() -> Self {
        Self::new(TeamSubCmd::DismissTeam, 0, 0)
    }

    /// Invite a player to join the party (`sub 3`).
    #[inline]
    pub const fn invite_player(target_dw_id: i32) -> Self {
        Self::new(TeamSubCmd::InviteJoin, target_dw_id, 0)
    }

    /// Apply to join a leader's party (`sub 4`).
    #[inline]
    pub const fn apply_to_team(leader_dw_id: i32) -> Self {
        Self::new(TeamSubCmd::ApplyJoin, leader_dw_id, 0)
    }

    /// Leave the current party (`sub 5`).
    #[inline]
    pub const fn leave_team() -> Self {
        Self::new(TeamSubCmd::LeaveTeam, 0, 0)
    }

    /// Reply to an incoming party invite (`sub 6`).
    #[inline]
    pub const fn reply_invite(inviter_dw_id: i32, accept: bool) -> Self {
        Self::new(
            TeamSubCmd::ReplyInvite,
            inviter_dw_id,
            if accept { 1 } else { 0 },
        )
    }

    /// Reply to an incoming join application (`sub 7`).
    #[inline]
    pub const fn reply_apply(applicant_dw_id: i32, accept: bool) -> Self {
        Self::new(
            TeamSubCmd::ReplyApply,
            applicant_dw_id,
            if accept { 1 } else { 0 },
        )
    }

    /// Kick a member from the party (`sub 8`).
    #[inline]
    pub const fn kick_member(member_dw_id: i32) -> Self {
        Self::new(TeamSubCmd::KickMember, member_dw_id, 0)
    }

    /// Transfer party leadership to another member (`sub 9`).
    #[inline]
    pub const fn transfer_leader(member_dw_id: i32) -> Self {
        Self::new(TeamSubCmd::TransferLeader, member_dw_id, 0)
    }

    /// Set party loot mode (`sub 10`, clamped to `0..=3`, encoded in `param2` at `+0x06`).
    #[inline]
    pub const fn set_loot_mode(mode: u8) -> Self {
        let clamped = if mode > 3 { 3 } else { mode };
        Self::new(TeamSubCmd::SetLootMode, 0, clamped as i32)
    }

    /// Toggle auto-reject incoming party invites (`sub 11`, encoded in `param2` at `+0x06`).
    #[inline]
    pub const fn set_reject_invite(reject: bool) -> Self {
        Self::new(TeamSubCmd::SetRejectInvite, 0, if reject { 1 } else { 0 })
    }

    /// Toggle party flag `0x40` (`sub 12`, encoded in `param2` at `+0x06`).
    #[inline]
    pub const fn set_team_flag_0x40(enabled: bool) -> Self {
        Self::new(TeamSubCmd::SetTeamFlag0x40, 0, if enabled { 1 } else { 0 })
    }
}

impl GamePacket for C2sTeamCmd {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sTeamCmd {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_cmd as u8);
        writer.write_i32_le(self.param1);
        writer.write_i32_le(self.param2);
        Ok(())
    }
}

impl DecodePacket for C2sTeamCmd {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let raw_sub = reader.read_u8()?;
        let sub_cmd = TeamSubCmd::try_from(raw_sub)?;
        let param1 = reader.read_i32_le()?;
        let param2 = reader.read_i32_le()?;
        Ok(Self {
            sub_cmd,
            param1,
            param2,
        })
    }
}

/// Server team synchronization packet (`S2C_TeamSync`, Opcode `0x39`).
///
/// Verified in `SO2GameSvrD` (`0x0064d4f0`, `0x0064dda0`) and `z_unpacked.exe` (`0x004eae30`).
/// Envelope: `+0x00 = 0x39`, `+0x01..+0x05 = u32 wLength (total_len - 1)`,
/// `+0x05 = sub_cmd (0..=13)`, `+0x06.. = payload`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTeamSync {
    pub sub_cmd: u8,
    pub payload: Vec<u8>,
}

/// Decoded member entry from an `S2C 0x39 sub 5` (`FullSnapshot`) packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTeamSnapshotMember {
    pub dw_id: u32,
    pub online: bool,
    pub camp: u8,
    pub attr: u8,
    pub route: u8,
    pub name: String,
}

/// Decoded member position and vitals entry from an `S2C 0x39 sub 11` (`MemberPosSync`) packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTeamMemberPos {
    pub dw_id: u32,
    pub blood_step: u8,
    pub mana_step: u8,
    pub map_id: u16,
    pub pos_x: u16,
    pub pos_y: u16,
}

/// Typed `S2C 0x39` (`S2cTeamSync`) subtype event (`0..=13`).
///
/// See `docs/evidence/party-guild-screen-contract.md` §2.3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cTeamSyncEvent {
    AddMember {
        member_dw_id: u32,
        online: bool,
        camp: u8,
        attr: u8,
        route: u8,
        name: String,
    },
    RemoveMember {
        member_dw_id: u32,
        name: String,
    },
    CreateTeam,
    DisbandTeam,
    InviteReceived {
        inviter_dw_id: u32,
        inviter_name: String,
    },
    FullSnapshot {
        leader_id: u32,
        loot_mode: u8,
        members: Vec<S2cTeamSnapshotMember>,
    },
    JoinedNotice {
        leader_name: String,
    },
    ApplyReceived {
        applicant_dw_id: u32,
        applicant_name: String,
    },
    RejectedNoticeA {
        target_dw_id: u32,
        target_name: String,
    },
    RejectedNoticeB {
        target_dw_id: u32,
        target_name: String,
    },
    LeaderChanged {
        new_leader_dw_id: u32,
        new_leader_name: String,
    },
    MemberPosSync {
        entries: Vec<S2cTeamMemberPos>,
    },
    LootModeSync {
        loot_mode: u8,
    },
    MemberAttrSync {
        member_dw_id: u32,
        online: bool,
        camp: u8,
        attr: u8,
        route: u8,
        name: String,
    },
}

impl S2cTeamSync {
    pub const OPCODE: u8 = S2cOpcode::TeamSync as u8;
    pub const HEADER_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 1024;
    pub const MAX_SNAPSHOT_MEMBERS: usize = 8;
    pub const MEMBER_EVENT_PAYLOAD_SIZE: usize = 40;
    pub const SNAPSHOT_FIXED_PAYLOAD_SIZE: usize = 73;
    pub const SNAPSHOT_NAME_STRIDE: usize = 21;
    pub const POS_ENTRY_SIZE: usize = 11;

    #[inline]
    pub const fn new(sub_cmd: u8, payload: Vec<u8>) -> Self {
        Self { sub_cmd, payload }
    }

    /// Decodes the typed `S2C 0x39` payload for `self.sub_cmd` (`0..=13`).
    pub fn decode_event(&self) -> Result<S2cTeamSyncEvent, ProtocolError> {
        Self::decode_event_parts(self.sub_cmd, &self.payload)
    }

    /// Decodes a typed `S2C 0x39` event directly from `(sub_cmd, payload)` without copying.
    pub fn decode_event_parts(
        sub_cmd: u8,
        payload: &[u8],
    ) -> Result<S2cTeamSyncEvent, ProtocolError> {
        match sub_cmd {
            0 | 13 => Self::decode_member_attributes(sub_cmd, payload),
            1 | 4 => Self::decode_fixed_member_notice(sub_cmd, payload),
            2 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 0)?;
                Ok(S2cTeamSyncEvent::CreateTeam)
            }
            3 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 0)?;
                Ok(S2cTeamSyncEvent::DisbandTeam)
            }
            5 => Self::decode_full_snapshot(payload),
            6 => {
                if payload.is_empty() {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 1,
                        actual: 0,
                    });
                }
                let leader_name = PacketReader::new(payload).read_remaining_tcvn3_str()?;
                Ok(S2cTeamSyncEvent::JoinedNotice { leader_name })
            }
            7..=10 => Self::decode_variable_member_notice(sub_cmd, payload),
            11 => Self::decode_member_positions(payload),
            12 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 1)?;
                let loot_mode = PacketReader::new(payload).read_u8()?;
                Ok(S2cTeamSyncEvent::LootModeSync { loot_mode })
            }
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: invalid,
            }),
        }
    }

    fn decode_member_attributes(
        sub_cmd: u8,
        payload: &[u8],
    ) -> Result<S2cTeamSyncEvent, ProtocolError> {
        let is_add_member = sub_cmd == 0;
        if is_add_member {
            expect_exact_payload_len(Self::OPCODE, payload.len(), Self::MEMBER_EVENT_PAYLOAD_SIZE)?;
        } else if payload.len() < 8 {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: 8,
                actual: payload.len(),
            });
        }
        let mut reader = PacketReader::new(payload);
        let member_dw_id = reader.read_u32_le()?;
        let online = reader.read_u8()? != 0;
        let camp = reader.read_u8()?;
        let attr = reader.read_u8()?;
        let route = reader.read_u8()?;
        if is_add_member {
            let name = reader.read_fixed_tcvn3_str(32)?;
            Ok(S2cTeamSyncEvent::AddMember {
                member_dw_id,
                online,
                camp,
                attr,
                route,
                name,
            })
        } else {
            let name = reader.read_remaining_tcvn3_str()?;
            Ok(S2cTeamSyncEvent::MemberAttrSync {
                member_dw_id,
                online,
                camp,
                attr,
                route,
                name,
            })
        }
    }

    fn decode_fixed_member_notice(
        sub_cmd: u8,
        payload: &[u8],
    ) -> Result<S2cTeamSyncEvent, ProtocolError> {
        expect_exact_payload_len(Self::OPCODE, payload.len(), Self::MEMBER_EVENT_PAYLOAD_SIZE)?;
        let mut reader = PacketReader::new(payload);
        let dw_id = reader.read_u32_le()?;
        let _reserved = reader.read_bytes(4)?;
        let name = reader.read_fixed_tcvn3_str(32)?;
        if sub_cmd == 1 {
            Ok(S2cTeamSyncEvent::RemoveMember {
                member_dw_id: dw_id,
                name,
            })
        } else {
            Ok(S2cTeamSyncEvent::InviteReceived {
                inviter_dw_id: dw_id,
                inviter_name: name,
            })
        }
    }

    fn decode_full_snapshot(payload: &[u8]) -> Result<S2cTeamSyncEvent, ProtocolError> {
        let mut reader = PacketReader::new(payload);
        if payload.len() < Self::SNAPSHOT_FIXED_PAYLOAD_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::SNAPSHOT_FIXED_PAYLOAD_SIZE,
                actual: payload.len(),
            });
        }
        let leader_id = reader.read_u32_le()?;
        let count = reader.read_u32_le()? as usize;
        if !(1..=Self::MAX_SNAPSHOT_MEMBERS).contains(&count) {
            return Err(ProtocolError::InvalidField(
                "S2cTeamSync sub 5 member count must be 1..=8",
            ));
        }
        let expected_len = Self::SNAPSHOT_FIXED_PAYLOAD_SIZE + count * Self::SNAPSHOT_NAME_STRIDE;
        expect_exact_payload_len(Self::OPCODE, payload.len(), expected_len)?;
        let loot_mode = reader.read_u8()?;
        let mut dw_ids = [0u32; Self::MAX_SNAPSHOT_MEMBERS];
        for dw_id in &mut dw_ids {
            *dw_id = reader.read_u32_le()?;
        }
        let online = reader.read_fixed_array::<8>()?;
        let camp = reader.read_fixed_array::<8>()?;
        let attr = reader.read_fixed_array::<8>()?;
        let route = reader.read_fixed_array::<8>()?;
        let mut members = Vec::with_capacity(count);
        for i in 0..count {
            let name = reader.read_fixed_tcvn3_str(Self::SNAPSHOT_NAME_STRIDE)?;
            members.push(S2cTeamSnapshotMember {
                dw_id: dw_ids[i],
                online: online[i] != 0,
                camp: camp[i],
                attr: attr[i],
                route: route[i],
                name,
            });
        }
        Ok(S2cTeamSyncEvent::FullSnapshot {
            leader_id,
            loot_mode,
            members,
        })
    }

    fn decode_variable_member_notice(
        sub_cmd: u8,
        payload: &[u8],
    ) -> Result<S2cTeamSyncEvent, ProtocolError> {
        let mut reader = PacketReader::new(payload);
        if payload.len() < 8 {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: 8,
                actual: payload.len(),
            });
        }
        let dw_id = reader.read_u32_le()?;
        let _reserved = reader.read_bytes(4)?;
        let name = reader.read_remaining_tcvn3_str()?;
        match sub_cmd {
            7 => Ok(S2cTeamSyncEvent::ApplyReceived {
                applicant_dw_id: dw_id,
                applicant_name: name,
            }),
            8 => Ok(S2cTeamSyncEvent::RejectedNoticeA {
                target_dw_id: dw_id,
                target_name: name,
            }),
            9 => Ok(S2cTeamSyncEvent::RejectedNoticeB {
                target_dw_id: dw_id,
                target_name: name,
            }),
            10 => Ok(S2cTeamSyncEvent::LeaderChanged {
                new_leader_dw_id: dw_id,
                new_leader_name: name,
            }),
            _ => unreachable!(),
        }
    }

    fn decode_member_positions(payload: &[u8]) -> Result<S2cTeamSyncEvent, ProtocolError> {
        let mut reader = PacketReader::new(payload);
        if payload.len() < 4 {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: 4,
                actual: payload.len(),
            });
        }
        let count = reader.read_u32_le()? as usize;
        let expected_len = count
            .checked_mul(Self::POS_ENTRY_SIZE)
            .and_then(|bytes| bytes.checked_add(4))
            .ok_or(ProtocolError::InvalidField(
                "S2cTeamSync sub 11 position count overflow",
            ))?;
        expect_exact_payload_len(Self::OPCODE, payload.len(), expected_len)?;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let dw_id = reader.read_u32_le()?;
            let packed = reader.read_u8()?;
            let blood_step = packed >> 4;
            let mana_step = packed & 0x0f;
            let map_id = reader.read_u16_le()?;
            let pos_x = reader.read_u16_le()?;
            let pos_y = reader.read_u16_le()?;
            entries.push(S2cTeamMemberPos {
                dw_id,
                blood_step,
                mana_step,
                map_id,
                pos_x,
                pos_y,
            });
        }
        Ok(S2cTeamSyncEvent::MemberPosSync { entries })
    }
}

impl GamePacket for S2cTeamSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cTeamSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let total_len = Self::HEADER_SIZE + self.payload.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u8(self.sub_cmd);
        if !self.payload.is_empty() {
            writer.write_bytes(&self.payload);
        }
        Ok(())
    }
}

impl DecodePacket for S2cTeamSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        let payload_len = total_len - Self::HEADER_SIZE;
        let payload = if payload_len > 0 {
            reader.read_bytes(payload_len)?.to_vec()
        } else {
            Vec::new()
        };

        Ok(Self { sub_cmd, payload })
    }
}

#[cfg(test)]
mod tests {
    use super::super::C2sNotify;
    use super::*;

    #[test]
    fn c2s_notify_learn_skill_encodes_exact_wire_bytes() {
        let pkt = C2sNotify::learn_skill(0x012b);
        let mut writer = PacketWriter::new();
        pkt.encode(&mut writer).expect("encode learn_skill");
        let bytes = writer.freeze();
        assert_eq!(bytes.as_ref(), &[0x26, 0x07, 0x2b, 0x01, 0x00, 0x00]);

        let mut reader = PacketReader::new(&bytes);
        let decoded = C2sNotify::decode(&mut reader).expect("decode learn_skill");
        assert_eq!(decoded, pkt);
        assert!(reader.is_empty());
    }
}
