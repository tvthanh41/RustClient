use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Chat / system message packet sent from Server to Client (`S2C_PlayerShowChat`, Opcode `0x28`).
///
/// Verified in `SO2GameSvrD_unpacked.bin` (`KPlayerChat::SendSystemInfo` at `VA 0x00652256`) and
/// `z_unpacked.exe` (`VA 0x0040eb38` / `0x004e5390` -> `0x004be830` -> `0x004bebe0`):
/// - Variable length: `14 + msg_bytes.len()` bytes (`u32 wLength = total_len - 1`).
/// - `+0x00`: `u8 opcode = 0x28`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, Little-Endian; read by `0x0040eb38`)
/// - `+0x05`: `u8 msg_type` (message category / channel, e.g. `9` = System Info written at `VA 0x00652292`)
/// - `+0x06..+0x0a`: `u32 color` (ARGB display color)
/// - `+0x0a`: `u8 flag1`
/// - `+0x0b`: `u8 flag2`
/// - `+0x0c..+0x0e`: `u16 reserved`
/// - `+0x0e..`: `msg` (NUL-terminated TCVN3 string)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerShowChat {
    pub msg_type: u8,
    pub color: u32,
    pub flag1: u8,
    pub flag2: u8,
    pub reserved: u16,
    pub msg: String,
    /// Exact post-`+0x0e` wire payload before TCVN3 conversion (required for `Say` binary `str_id`;
    /// `Box<[u8]>` keeps `ServerPacket <= 64` B). See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §2.
    pub raw_msg_bytes: Box<[u8]>,
}

impl S2cPlayerShowChat {
    pub const OPCODE: u8 = S2cOpcode::PlayerShowChat as u8;
    pub const HEADER_SIZE: usize = 14;
    pub const MAX_PACKET_SIZE: usize = 2048;

    #[inline]
    pub fn new(msg_type: u8, color: u32, msg: impl Into<String>) -> Self {
        let msg = msg.into();
        let mut raw_msg_bytes = jx2_data::utf8_to_tcvn3(&msg);
        raw_msg_bytes.push(0);
        Self {
            msg_type,
            color,
            flag1: 0,
            flag2: 0,
            reserved: 0,
            msg,
            raw_msg_bytes: raw_msg_bytes.into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn with_raw_bytes(
        msg_type: u8,
        color: u32,
        flag1: u8,
        flag2: u8,
        reserved: u16,
        raw_msg_bytes: Vec<u8>,
    ) -> Self {
        let trimmed = raw_msg_bytes.strip_suffix(&[0]).unwrap_or(&raw_msg_bytes);
        let msg = jx2_data::tcvn3_to_utf8(trimmed);
        Self {
            msg_type,
            color,
            flag1,
            flag2,
            reserved,
            msg,
            raw_msg_bytes: raw_msg_bytes.into_boxed_slice(),
        }
    }
}

impl GamePacket for S2cPlayerShowChat {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerShowChat {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let fallback_bytes;
        let msg_bytes: &[u8] = if !self.raw_msg_bytes.is_empty() {
            &self.raw_msg_bytes
        } else {
            let mut encoded = jx2_data::utf8_to_tcvn3(&self.msg);
            encoded.push(0); // SO2GameSvrD @ 0x00652256: wLength = 14 + strlen; total_len = 15 + strlen
            fallback_bytes = encoded;
            &fallback_bytes
        };
        let total_len = Self::HEADER_SIZE + msg_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u8(self.msg_type);
        writer.write_u32_le(self.color);
        writer.write_u8(self.flag1);
        writer.write_u8(self.flag2);
        writer.write_u16_le(self.reserved);
        writer.write_bytes(msg_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerShowChat {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_type = reader.read_u8()?;
        let color = reader.read_u32_le()?;
        let flag1 = reader.read_u8()?;
        let flag2 = reader.read_u8()?;
        let reserved = reader.read_u16_le()?;
        let msg_len = total_len - Self::HEADER_SIZE;
        let raw_msg_bytes: Box<[u8]> = if msg_len > 0 {
            reader.read_bytes(msg_len)?.into()
        } else {
            Box::default()
        };
        let trimmed = raw_msg_bytes.strip_suffix(&[0]).unwrap_or(&raw_msg_bytes);
        let msg = jx2_data::tcvn3_to_utf8(trimmed);
        Ok(Self {
            msg_type,
            color,
            flag1,
            flag2,
            reserved,
            msg,
            raw_msg_bytes,
        })
    }
}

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
        let mut reader = PacketReader::new(payload);
        match sub_cmd {
            0 => {
                expect_exact_payload_len(
                    Self::OPCODE,
                    payload.len(),
                    Self::MEMBER_EVENT_PAYLOAD_SIZE,
                )?;
                let member_dw_id = reader.read_u32_le()?;
                let online = reader.read_u8()? != 0;
                let camp = reader.read_u8()?;
                let attr = reader.read_u8()?;
                let route = reader.read_u8()?;
                let name = reader.read_fixed_tcvn3_str(32)?;
                Ok(S2cTeamSyncEvent::AddMember {
                    member_dw_id,
                    online,
                    camp,
                    attr,
                    route,
                    name,
                })
            }
            1 => {
                expect_exact_payload_len(
                    Self::OPCODE,
                    payload.len(),
                    Self::MEMBER_EVENT_PAYLOAD_SIZE,
                )?;
                let member_dw_id = reader.read_u32_le()?;
                let _reserved = reader.read_bytes(4)?;
                let name = reader.read_fixed_tcvn3_str(32)?;
                Ok(S2cTeamSyncEvent::RemoveMember { member_dw_id, name })
            }
            2 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 0)?;
                Ok(S2cTeamSyncEvent::CreateTeam)
            }
            3 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 0)?;
                Ok(S2cTeamSyncEvent::DisbandTeam)
            }
            4 => {
                expect_exact_payload_len(
                    Self::OPCODE,
                    payload.len(),
                    Self::MEMBER_EVENT_PAYLOAD_SIZE,
                )?;
                let inviter_dw_id = reader.read_u32_le()?;
                let _reserved = reader.read_bytes(4)?;
                let inviter_name = reader.read_fixed_tcvn3_str(32)?;
                Ok(S2cTeamSyncEvent::InviteReceived {
                    inviter_dw_id,
                    inviter_name,
                })
            }
            5 => {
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
                let expected_len =
                    Self::SNAPSHOT_FIXED_PAYLOAD_SIZE + count * Self::SNAPSHOT_NAME_STRIDE;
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
            6 => {
                if payload.is_empty() {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 1,
                        actual: 0,
                    });
                }
                let leader_name = reader.read_remaining_tcvn3_str()?;
                Ok(S2cTeamSyncEvent::JoinedNotice { leader_name })
            }
            7..=10 => {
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
            11 => {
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
            12 => {
                expect_exact_payload_len(Self::OPCODE, payload.len(), 1)?;
                let loot_mode = reader.read_u8()?;
                Ok(S2cTeamSyncEvent::LootModeSync { loot_mode })
            }
            13 => {
                if payload.len() < 8 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 8,
                        actual: payload.len(),
                    });
                }
                let member_dw_id = reader.read_u32_le()?;
                let online = reader.read_u8()? != 0;
                let camp = reader.read_u8()?;
                let attr = reader.read_u8()?;
                let route = reader.read_u8()?;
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
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: invalid,
            }),
        }
    }
}

#[inline]
fn expect_exact_payload_len(
    opcode: u8,
    actual: usize,
    expected: usize,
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

/// Gói tin Client chọn câu trả lời hộp thoại NPC Lua (`C2S_PlayerSelectResult`, Opcode `0x65`).
///
/// Trích xuất từ nhị phân 2021 tại `VA 0x0066bd94`:
/// - Kích thước biến thiên: `u32 wLength` tại offset 1 (tổng độ dài tối thiểu **18 bytes**).
/// - `+0x00`: `u8 opcode = 0x65`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`)
/// - `+0x05..+0x09`: `u32 param1`
/// - `+0x09..+0x0d`: `u32 param2`
/// - `+0x0d..+0x11`: `u32 param3`
/// - `+0x11`: `u8 select_index` (Chỉ số phương án được chọn: 0, 1, 2...)
/// - `+0x12..`: `payload: Vec<u8>` (Chuỗi callback / dữ liệu bổ sung)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerSelectResult {
    pub select_index: u8,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub payload: Vec<u8>,
}

impl C2sPlayerSelectResult {
    pub const OPCODE: u8 = C2sOpcode::PlayerSelectResult as u8;
    pub const BASE_PACKET_SIZE: usize = 18;

    #[inline]
    pub const fn new(
        select_index: u8,
        param1: u32,
        param2: u32,
        param3: u32,
        payload: Vec<u8>,
    ) -> Self {
        Self {
            select_index,
            param1,
            param2,
            param3,
            payload,
        }
    }
}

impl GamePacket for C2sPlayerSelectResult {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sPlayerSelectResult {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        let total_len = Self::BASE_PACKET_SIZE + self.payload.len();
        let w_len = (total_len - 1) as u32;
        writer.write_u32_le(w_len);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        writer.write_u32_le(self.param3);
        writer.write_u8(self.select_index);
        if !self.payload.is_empty() {
            writer.write_bytes(&self.payload);
        }
        Ok(())
    }
}

impl DecodePacket for C2sPlayerSelectResult {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let w_len = reader.read_u32_le()? as usize;
        let total_len = w_len + 1;
        if total_len < Self::BASE_PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::BASE_PACKET_SIZE,
                actual: total_len,
            });
        }
        let param1 = reader.read_u32_le()?;
        let param2 = reader.read_u32_le()?;
        let param3 = reader.read_u32_le()?;
        let select_index = reader.read_u8()?;
        let payload_len = total_len - Self::BASE_PACKET_SIZE;
        let payload = if payload_len > 0 {
            reader.read_bytes(payload_len)?.to_vec()
        } else {
            Vec::new()
        };
        Ok(Self {
            select_index,
            param1,
            param2,
            param3,
            payload,
        })
    }
}

/// Classification of a `C2S 0x26` (`C2S_Notify`) sub-opcode in `SO2GameSvrD 0x006648f8` (jump table `0x013ab0c0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum C2sNotifySubKind {
    /// Server default no-op (`0x09, 0x0a, 0x0b, 0x13`).
    ServerNoOp,
    /// Decoded by a dedicated struct (`0x00, 0x02, 0x04, 0x08, 0x0c, 0x10..=0x12`).
    DedicatedStruct,
    /// Named `C2sNotify` constant/builder with live production caller or `TASK-05-14-01` IBShop coverage.
    MappedNotify,
    /// Active server case (`76` slots) whose domain/UI caller belongs to downstream `R-07..R-18B`.
    ActiveUnwired,
}

/// Validated `C2S 0x26` (`C2S_Notify`) sub-opcode (`0x00..=0x6e`, `111` slots; `SO2GameSvrD 0x006648f8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct C2sNotifySubOpcode(u8);

impl C2sNotifySubOpcode {
    pub const COUNT: usize = 111;
    pub const MAX_RAW: u8 = 0x6e;
    #[must_use]
    #[inline]
    pub const fn raw(self) -> u8 {
        self.0
    }
    /// Iterates all `111` valid sub-opcodes (`0x00..=0x6e`) in ascending order.
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..=Self::MAX_RAW).map(Self)
    }
    /// Classifies this sub-opcode (`4` no-ops, `8` dedicated structs, `23` mapped, `76` active unwired).
    #[must_use]
    #[inline]
    pub const fn kind(self) -> C2sNotifySubKind {
        match self.0 {
            0x09 | 0x0a | 0x0b | 0x13 => C2sNotifySubKind::ServerNoOp,
            0x00 | 0x02 | 0x04 | 0x08 | 0x0c | 0x10..=0x12 => C2sNotifySubKind::DedicatedStruct,
            0x03
            | 0x06
            | 0x07
            | 0x0d
            | 0x0e
            | 0x0f
            | 0x14
            | 0x21
            | 0x23
            | 0x2b..=0x2d
            | 0x33
            | 0x3f..=0x42
            | 0x48
            | 0x49
            | 0x4c
            | 0x4d
            | 0x50
            | 0x67 => C2sNotifySubKind::MappedNotify,
            _ => C2sNotifySubKind::ActiveUnwired,
        }
    }
    #[must_use]
    #[inline]
    pub const fn is_active(self) -> bool {
        !matches!(self.kind(), C2sNotifySubKind::ServerNoOp)
    }
    /// Builds a 6-byte `C2sNotify` frame `[0x26, sub_opcode, param_le..]`.
    #[must_use]
    #[inline]
    pub const fn build(self, param: u32) -> C2sNotify {
        C2sNotify::new(self.0, param)
    }
}

impl TryFrom<u8> for C2sNotifySubOpcode {
    type Error = ProtocolError;
    #[inline]
    fn try_from(val: u8) -> Result<Self, Self::Error> {
        if val <= Self::MAX_RAW {
            Ok(Self(val))
        } else {
            Err(ProtocolError::InvalidSubOpcode {
                opcode: C2sNotify::OPCODE,
                sub_opcode: val,
            })
        }
    }
}

/// Gói tin thông báo nhỏ (`C2S_Notify`, Opcode `0x26`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x006648f8`:
/// - Kích thước cố định: đúng **6 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x26`
/// - `+0x01`: `u8 sub_opcode` (0..=0x6e, 111 nhánh xử lý)
/// - `+0x02..+0x06`: `u32 param`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sNotify {
    pub sub_opcode: u8,
    pub param: u32,
}

impl C2sNotify {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const PACKET_SIZE: usize = 6;
    pub const SUB_PICK_OBJ: u8 = 0x03;
    pub const SUB_LEARN_SKILL: u8 = 0x07;
    pub const SUB_SELECT_TITLE: u8 = 0x0d;
    pub const SUB_BOOK_ADD_POINT: u8 = 0x14;
    pub const SUB_CANCEL_GTASK: u8 = 0x33;
    pub const SUB_MASTER_PRENTICE_TASK: u8 = 0x33;
    pub const MP_CREATE_TASK_PARAM: u32 = 1;
    pub const CANCEL_GTASK_FUNC_ID: u32 = 0x002a;
    pub const SUB_PET_DISMISS: u8 = 0x3f;
    pub const SUB_PET_SUMMON_OR_REST: u8 = 0x40;
    pub const SUB_PET_AUXILIARY: u8 = 0x41;
    pub const SUB_PET_CALL: u8 = 0x42;
    pub const SUB_PET_LOCK: u8 = 0x67;
    pub const SUB_IB_SHOP_REQUEST_PAGE: u8 = 0x21;
    pub const SUB_IB_SHOP_REQUEST_SORTS: u8 = 0x23;
    /// Charm UI action (`C2S 0x26` sub `0x33`, `0x0041ba11`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_CHARM_ACTION: u8 = 0x33;
    /// Meridian node action (`C2S 0x26` sub `0x65`, `0x00413350`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_MERIDIAN_NODE_ACTION: u8 = 0x65;

    #[inline]
    pub const fn new(sub_opcode: u8, param: u32) -> Self {
        Self { sub_opcode, param }
    }

    /// Requests picking up a ground `KObj` (`C2S 0x26` sub `0x03`, `0x005900ef..0x0059015b`).
    #[must_use]
    #[inline]
    pub const fn pick_obj(obj_id: u32) -> Self {
        Self::new(Self::SUB_PICK_OBJ, obj_id)
    }

    /// Selects an active player title (`C2S 0x26` sub `0x0d`, `0x0050b5e0`).
    #[must_use]
    #[inline]
    pub const fn select_title(genre: u8, detail: u16) -> Self {
        Self::new(
            Self::SUB_SELECT_TITLE,
            ((detail as u32) << 16) | (genre as u32),
        )
    }

    /// Requests learning or leveling up `skill_id` from the F5 skill tree (`0x0050aab0`, `SO2GameSvrD 0x006650ca`).
    #[must_use]
    #[inline]
    pub const fn learn_skill(skill_id: u16) -> Self {
        Self::new(Self::SUB_LEARN_SKILL, skill_id as u32)
    }

    /// Allocates practice point(s) into an equipped Book (`0x0b`) or Sub-Book (`0x09`)
    /// (`C2S 0x26` sub `0x14`, `0x00508640`).
    #[must_use]
    #[inline]
    pub const fn book_add_point(equip_slot: u8, target_slot: u8, amount: u16) -> Self {
        Self::new(
            Self::SUB_BOOK_ADD_POINT,
            ((equip_slot as u32) << 24) | ((target_slot as u32) << 16) | (amount as u32),
        )
    }

    /// Abandons an active GTask (`KUiTaskCancel`, `0x0073ca30 -> 0x0050bd80`, `SO2GameSvrD 0x0066716c`).
    #[must_use]
    #[inline]
    pub const fn cancel_gtask(task_id: u16) -> Self {
        Self::new(
            Self::SUB_CANCEL_GTASK,
            ((task_id as u32) << 16) | Self::CANCEL_GTASK_FUNC_ID,
        )
    }

    /// Creates a Master/Prentice task (`C2S 0x26` sub `0x33`, param `1`; `docs/evidence/f3-pet-master-marriage-protocols.md` §2.3).
    #[must_use]
    #[inline]
    pub const fn master_prentice_create_task() -> Self {
        Self::new(Self::SUB_MASTER_PRENTICE_TASK, Self::MP_CREATE_TASK_PARAM)
    }

    /// Dismisses a pet in `slot` (`C2S 0x26` sub `0x3f`, `z_unpacked.exe 0x0051c880`).
    #[must_use]
    #[inline]
    pub const fn pet_dismiss(slot: u32) -> Self {
        Self::new(Self::SUB_PET_DISMISS, slot)
    }

    /// Summons a pet in `slot` or rests (`-1`) (`C2S 0x26` sub `0x40`, `z_unpacked.exe 0x0051cb80`).
    #[must_use]
    #[inline]
    pub const fn pet_summon_or_rest(slot_or_neg1: i32) -> Self {
        Self::new(Self::SUB_PET_SUMMON_OR_REST, slot_or_neg1 as u32)
    }

    /// Sends a pet auxiliary action (`C2S 0x26` sub `0x41`, `z_unpacked.exe 0x0051cca0`).
    #[must_use]
    #[inline]
    pub const fn pet_auxiliary(param: u32) -> Self {
        Self::new(Self::SUB_PET_AUXILIARY, param)
    }

    /// Calls / recalls a pet in `slot` (`C2S 0x26` sub `0x42`, `z_unpacked.exe 0x0051ccc0`).
    #[must_use]
    #[inline]
    pub const fn pet_call(slot: u32) -> Self {
        Self::new(Self::SUB_PET_CALL, slot)
    }

    /// Toggles pet lock state for `slot` (`C2S 0x26` sub `0x67`, `z_unpacked.exe 0x0051d4f0`).
    #[must_use]
    #[inline]
    pub const fn pet_lock(slot: u32) -> Self {
        Self::new(Self::SUB_PET_LOCK, slot)
    }

    /// Requests one IBShop catalog page (`C2S 0x26` sub `0x21`, 6 bytes).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.1 (`0x00508440`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_request_page(sort: u8, page: u8) -> Self {
        Self::new(
            Self::SUB_IB_SHOP_REQUEST_PAGE,
            ((page as u32) << 8) | (sort as u32),
        )
    }

    /// Requests the IBShop category/sort list (`C2S 0x26` sub `0x23`, 6 bytes).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.1 (`0x00486ad0`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_request_sorts() -> Self {
        Self::new(Self::SUB_IB_SHOP_REQUEST_SORTS, 0)
    }

    pub const SUB_LEVEL_UP: u8 = 0x06; // z_unpacked.exe 0x0050aa60
    pub const SUB_REQUEST_OBJ_SYNC: u8 = 0x08; // z_unpacked.exe 0x00507d70
    pub const SUB_STAT_RESYNC: u8 = 0x0e; // SO2GameSvrD 0x00664f67
    pub const SUB_ENHANCE_NORMAL: u8 = 0x0f; // z_unpacked.exe 0x005082d0 (mode 0)
    pub const SUB_LIFE_SKILL_OP: u8 = 0x26; // OperationRequest(0x2a, 0, 1)
    pub const SUB_ENHANCE_MODE_1: u8 = 0x2b; // z_unpacked.exe 0x005082d0 (mode 1)
    pub const SUB_ENHANCE_MODE_2: u8 = 0x2c; // z_unpacked.exe 0x005082d0 (mode 2)
    pub const SUB_ENHANCE_NEG_1: u8 = 0x2d; // z_unpacked.exe 0x005082d0 (mode -1)
    pub const SUB_ENHANCE_NEG_3: u8 = 0x48; // z_unpacked.exe 0x005082d0 (mode -3)
    pub const SUB_ENHANCE_NEG_4: u8 = 0x49; // z_unpacked.exe 0x005082d0 (mode -4)
    pub const SUB_ENHANCE_MODE_3: u8 = 0x4c; // z_unpacked.exe 0x005082d0 (mode 3)
    pub const SUB_EQUIP_RECYCLE: u8 = 0x4d; // KUiEquipRecycle confirm
    pub const SUB_BATTLEFIELD_SCORE_REFRESH: u8 = 0x50; // Song-Jin score refresh
    pub const SUB_CHARM_QUERY: u8 = 0x65; // z_unpacked.exe 0x00413350 -> 0x0050bd80
    pub const SUB_FIGHT_TEAM_NOTIFY: u8 = 0x68; // z_unpacked.exe 0x005086c0, SO2GameSvrD 0x0066582b
    pub const SUB_WANTED_BOSS_NOTIFY: u8 = 0x6a; // z_unpacked.exe 0x0050d120, SO2GameSvrD 0x00667e7b

    #[must_use]
    #[inline]
    pub const fn from_sub(sub: C2sNotifySubOpcode, param: u32) -> Self {
        sub.build(param)
    }
    #[inline]
    pub fn sub_opcode_enum(&self) -> Result<C2sNotifySubOpcode, ProtocolError> {
        C2sNotifySubOpcode::try_from(self.sub_opcode)
    }
    #[must_use]
    #[inline]
    pub const fn level_up() -> Self {
        Self::new(Self::SUB_LEVEL_UP, 0)
    }
    #[must_use]
    #[inline]
    pub const fn request_obj_sync(obj_id: u32) -> Self {
        Self::new(Self::SUB_REQUEST_OBJ_SYNC, obj_id)
    }
    #[must_use]
    #[inline]
    pub const fn stat_resync() -> Self {
        Self::new(Self::SUB_STAT_RESYNC, 0)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_normal(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NORMAL, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn life_skill_op(param: u32) -> Self {
        Self::new(Self::SUB_LIFE_SKILL_OP, param)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_1(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_1, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_2(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_2, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_1(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_1, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_3(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_3, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_4(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_4, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_3(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_3, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn equip_recycle(item_id: u32) -> Self {
        Self::new(Self::SUB_EQUIP_RECYCLE, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn battlefield_score_refresh() -> Self {
        Self::new(Self::SUB_BATTLEFIELD_SCORE_REFRESH, 0)
    }
    #[must_use]
    #[inline]
    pub const fn charm_query(arg1: u16, arg2: u16) -> Self {
        Self::new(Self::SUB_CHARM_QUERY, ((arg1 as u32) << 16) | (arg2 as u32))
    }
    #[must_use]
    #[inline]
    pub const fn fight_team_notify(param: u32) -> Self {
        Self::new(Self::SUB_FIGHT_TEAM_NOTIFY, param)
    }
    #[must_use]
    #[inline]
    pub const fn wanted_boss_notify(param: u32) -> Self {
        Self::new(Self::SUB_WANTED_BOSS_NOTIFY, param)
    }
}

impl GamePacket for C2sNotify {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNotify {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sNotify {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let sub_opcode = reader.read_u8()?;
        let param = reader.read_u32_le()?;
        Ok(Self { sub_opcode, param })
    }
}

/// Gói tin thông báo lớn (`C2S_NotifyBig`, Opcode `0x55`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00663e8e`:
/// - Kích thước cố định: đúng **10 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x55`
/// - `+0x01`: `u8 sub_opcode` (0..=9, 10 nhánh xử lý)
/// - `+0x02..+0x06`: `u32 param1`
/// - `+0x06..+0x0a`: `u32 param2`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sNotifyBig {
    pub sub_opcode: u8,
    pub param1: u32,
    pub param2: u32,
}

impl C2sNotifyBig {
    pub const OPCODE: u8 = C2sOpcode::NotifyBig as u8;
    pub const PACKET_SIZE: usize = 10;
    /// Fair action (`C2S 0x55` sub `0x06`, `0x0041c836`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_FAIR_ACTION: u8 = 0x06;

    #[inline]
    pub const fn new(sub_opcode: u8, param1: u32, param2: u32) -> Self {
        Self {
            sub_opcode,
            param1,
            param2,
        }
    }

    /// Builds a standard NPC `Say` option selection reply (`sub = 0x01`, `10` bytes).
    /// Legacy anchor: `0x004bf259`.
    #[must_use]
    pub const fn say_select(select_index: u32, dialog_param: u32) -> Self {
        Self::new(0x01, select_index, dialog_param)
    }

    /// Maximum 12-bit `shop_id` accepted by `C2S 0x55` sub `0x03` (`SO2GameSvrD 0x00664225`).
    pub const EQUIP_SHOP_MAX_SHOP_ID: u32 = 0x0fff;
    /// Maximum 20-bit `good_id` accepted by `C2S 0x55` sub `0x03` (`SO2GameSvrD 0x00664225`).
    pub const EQUIP_SHOP_MAX_GOOD_ID: u32 = 0x000f_ffff;
    /// Sub-opcode for `KUiEquipShop` token exchange purchase (`C2S 0x55` sub `0x03`).
    pub const SUB_EQUIP_SHOP_EXCHANGE: u8 = 0x03;
    /// Sub-opcode for IBShop single-unit checkout (`C2S 0x55` sub `0x00`).
    pub const SUB_IB_SHOP_BUY: u8 = 0x00;

    /// Builds a validated `KUiEquipShop` exchange request (`C2S 0x55` sub `0x03`, `10` bytes).
    ///
    /// See `docs/evidence/storage-merchant-screen-contract.md` Addenda (2026-12-04):
    /// `0x0050ccf0` / `SO2GameSvrD 0x00664225..0x00664269`.
    pub const fn equip_shop_exchange(
        shop_id: u32,
        good_id: u32,
        exchange_id: u16,
        count: u16,
    ) -> Result<Self, ProtocolError> {
        if shop_id > Self::EQUIP_SHOP_MAX_SHOP_ID {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange shop_id exceeds 12-bit max (0x0fff)",
            ));
        }
        if good_id == 0 || good_id > Self::EQUIP_SHOP_MAX_GOOD_ID {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange good_id must be in 1..=0x000fffff",
            ));
        }
        if exchange_id == 0 {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange exchange_id must be non-zero",
            ));
        }
        let param1 = ((shop_id & 0x0fff) << 20) | (good_id & 0x000f_ffff);
        let param2 = ((count as u32) << 16) | (exchange_id as u32);
        Ok(Self::new(Self::SUB_EQUIP_SHOP_EXCHANGE, param1, param2))
    }

    /// Builds one IBShop single-unit buy request (`C2S 0x55` sub `0x00`, 10 bytes).
    /// `expected_price` must match server `WantItem1Count` (not quantity).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.2 (`0x005083d0`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_buy(sort: u8, page: u8, pos: u16, expected_price: u32) -> Self {
        let param1 = ((pos as u32) << 16) | ((page as u32) << 8) | (sort as u32);
        Self::new(Self::SUB_IB_SHOP_BUY, param1, expected_price)
    }

    /// Active server case `C2S 0x55` sub `0x02` (`SO2GameSvrD 0x00664175`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_02: u8 = 0x02;
    /// Active server case `C2S 0x55` sub `0x04` (`SO2GameSvrD 0x006643f1`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_04: u8 = 0x04;
    /// Active server case `C2S 0x55` sub `0x05` (`SO2GameSvrD 0x00664424`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_05: u8 = 0x05;
    /// Daily registration award (`C2S 0x55` sub `0x06`, `SO2GameSvrD 0x0066458e`, `daliy_reg_award.lua`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_DAILY_REG_AWARD: u8 = 0x06;
    /// Common Enhance (`C2S 0x55` sub `0x07`, `SO2GameSvrD 0x006646ea -> 0x00bb2684`).
    /// See `docs/evidence/enhance-bagua-gem-equipfeed-parity.md`.
    pub const SUB_COMMON_ENHANCE: u8 = 0x07;
    /// Invite code award (`C2S 0x55` sub `0x08`, `SO2GameSvrD 0x00664765`, `ic_head.lua::GetInviteAward`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_GET_INVITE_AWARD: u8 = 0x08;
    /// Monthly goals task award (`C2S 0x55` sub `0x09`, `SO2GameSvrD 0x006647cb`, `mg_head.lua::mg_GetTaskAward`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_MONTHLY_GOALS_TASK_AWARD: u8 = 0x09;

    #[must_use]
    #[inline]
    pub const fn notify_sub02(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_02, param1, param2)
    }

    #[must_use]
    #[inline]
    pub const fn notify_sub04(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_04, param1, param2)
    }

    #[must_use]
    #[inline]
    pub const fn notify_sub05(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_05, param1, param2)
    }

    /// Builds a daily registration award request (`C2S 0x55` sub `0x06`, `SO2GameSvrD 0x0066458e`).
    #[must_use]
    #[inline]
    pub const fn daily_reg_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_DAILY_REG_AWARD, param1, param2)
    }

    /// Builds a Common Enhance request (`C2S 0x55` sub `0x07`, `SO2GameSvrD 0x006646ea -> 0x00bb2684`).
    #[must_use]
    #[inline]
    pub const fn common_enhance(enhance_type: u32, param: u32) -> Self {
        Self::new(Self::SUB_COMMON_ENHANCE, enhance_type, param)
    }

    /// Builds an invite-code award request (`C2S 0x55` sub `0x08`, `SO2GameSvrD 0x00664765`).
    #[must_use]
    #[inline]
    pub const fn get_invite_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_GET_INVITE_AWARD, param1, param2)
    }

    /// Builds a monthly-goals task award request (`C2S 0x55` sub `0x09`, `SO2GameSvrD 0x006647cb`).
    #[must_use]
    #[inline]
    pub const fn monthly_goals_task_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_MONTHLY_GOALS_TASK_AWARD, param1, param2)
    }
}

impl GamePacket for C2sNotifyBig {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNotifyBig {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        Ok(())
    }
}

impl DecodePacket for C2sNotifyBig {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let sub_opcode = reader.read_u8()?;
        let param1 = reader.read_u32_le()?;
        let param2 = reader.read_u32_le()?;
        Ok(Self {
            sub_opcode,
            param1,
            param2,
        })
    }
}

/// Enum đại diện cho gói thông báo Client gửi lên Server (`C2S_Notify` hoặc `C2S_NotifyBig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C2sNotifyEnvelope {
    Standard(C2sNotify),
    Big(C2sNotifyBig),
}

impl C2sNotifyEnvelope {
    #[inline]
    pub const fn standard(sub_opcode: u8, param: u32) -> Self {
        Self::Standard(C2sNotify::new(sub_opcode, param))
    }

    #[inline]
    pub const fn big(sub_opcode: u8, param1: u32, param2: u32) -> Self {
        Self::Big(C2sNotifyBig::new(sub_opcode, param1, param2))
    }

    /// Builds a ground object pickup notification (`C2S 0x26` sub `0x03`).
    #[must_use]
    #[inline]
    pub const fn pick_obj(obj_id: u32) -> Self {
        Self::standard(C2sNotify::SUB_PICK_OBJ, obj_id)
    }

    /// Builds a title-selection notification (`C2S 0x26` sub `0x0d`).
    #[must_use]
    #[inline]
    pub const fn select_title(genre: u8, detail: u16) -> Self {
        Self::Standard(C2sNotify::select_title(genre, detail))
    }

    #[inline]
    pub fn sub_opcode(&self) -> u8 {
        match self {
            Self::Standard(n) => n.sub_opcode,
            Self::Big(n) => n.sub_opcode,
        }
    }
}

impl GamePacket for C2sNotifyEnvelope {
    #[inline]
    fn opcode(&self) -> u8 {
        match self {
            Self::Standard(n) => n.opcode(),
            Self::Big(n) => n.opcode(),
        }
    }
}

impl EncodePacket for C2sNotifyEnvelope {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::Standard(n) => n.encode(writer),
            Self::Big(n) => n.encode(writer),
        }
    }
}

impl DecodePacket for C2sNotifyEnvelope {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let saved_pos = reader.position();
        let op = reader.read_u8()?;
        reader.set_position(saved_pos)?;

        if op == C2sOpcode::Notify as u8 {
            C2sNotify::decode(reader).map(Self::Standard)
        } else if op == C2sOpcode::NotifyBig as u8 {
            C2sNotifyBig::decode(reader).map(Self::Big)
        } else {
            Err(ProtocolError::UnknownC2sOpcode(op))
        }
    }
}

const SYSTEM_MESSAGE_FRAME_SIZE: usize = 135;
const SYSTEM_MESSAGE_TEXT_LEN: usize = 128;

fn read_system_message_fixed_header(
    reader: &mut PacketReader<'_>,
    opcode: u8,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let op = reader.read_u8()?;
    if op != opcode {
        return Err(ProtocolError::UnknownS2cOpcode(op));
    }
    if actual != SYSTEM_MESSAGE_FRAME_SIZE {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected: SYSTEM_MESSAGE_FRAME_SIZE,
            actual,
        });
    }
    Ok(())
}

/// `S2C 0x5d` (`Msg2Player`, 135 B): `+1..+7` padding, `+7` `char[128]` NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageText {
    pub text: String,
}

impl S2cSystemMessageText {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageText as u8;
}

impl GamePacket for S2cSystemMessageText {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageText {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_bytes(&[0u8; 6]);
        writer.write_fixed_tcvn3_str(&self.text, SYSTEM_MESSAGE_TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageText {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_system_message_fixed_header(reader, Self::OPCODE)?;
        reader.read_bytes(6)?;
        Ok(Self {
            text: reader.read_fixed_tcvn3_str(SYSTEM_MESSAGE_TEXT_LEN)?,
        })
    }
}

/// `S2C 0x66` (135 B): `+1` u32 always 0, `+5` i16 param, `+7` `char[128]` NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageParam {
    pub param: i16,
    pub text: String,
}

impl S2cSystemMessageParam {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageParam as u8;
}

impl GamePacket for S2cSystemMessageParam {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageParam {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(0);
        writer.write_i16_le(self.param);
        writer.write_fixed_tcvn3_str(&self.text, SYSTEM_MESSAGE_TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageParam {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_system_message_fixed_header(reader, Self::OPCODE)?;
        reader.read_u32_le()?;
        let param = reader.read_i16_le()?;
        let text = reader.read_fixed_tcvn3_str(SYSTEM_MESSAGE_TEXT_LEN)?;
        Ok(Self { param, text })
    }
}

/// `S2C 0x64` (variable): `[opcode, u32 wLength, u16 msg_id, NUL s1, NUL s2]`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageFormat2 {
    pub msg_id: u16,
    pub arg1: String,
    pub arg2: String,
}

impl S2cSystemMessageFormat2 {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageFormat2 as u8;
    pub const HEADER_SIZE: usize = 7;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for S2cSystemMessageFormat2 {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageFormat2 {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let (mut a, mut b) = (
            jx2_data::utf8_to_tcvn3(&self.arg1),
            jx2_data::utf8_to_tcvn3(&self.arg2),
        );
        a.push(0);
        b.push(0);
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            Self::HEADER_SIZE + a.len() + b.len(),
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u16_le(self.msg_id);
        writer.write_bytes(&a);
        writer.write_bytes(&b);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageFormat2 {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE + 2,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let msg_id = reader.read_u16_le()?;
        let body = reader.read_bytes(total - Self::HEADER_SIZE)?;
        let mut parts = body.splitn(3, |b| *b == 0);
        let arg1 = jx2_data::tcvn3_to_utf8(parts.next().unwrap_or_default());
        let arg2 = jx2_data::tcvn3_to_utf8(parts.next().unwrap_or_default());
        Ok(Self { msg_id, arg1, arg2 })
    }
}

fn read_nul_tcvn3_str(reader: &mut PacketReader<'_>) -> Result<String, ProtocolError> {
    let rem = reader.remaining_slice();
    let Some(nul_idx) = rem.iter().position(|&b| b == 0) else {
        return Err(ProtocolError::UnexpectedEof {
            expected: rem.len() + 1,
            actual: rem.len(),
        });
    };
    let bytes = reader.read_bytes(nul_idx + 1)?;
    Ok(jx2_data::tcvn3_to_utf8(&bytes[..nul_idx]))
}

fn read_nul_tcvn3_list(reader: &mut PacketReader<'_>) -> Result<Vec<String>, ProtocolError> {
    let mut names = Vec::new();
    loop {
        let s = read_nul_tcvn3_str(reader)?;
        if s.is_empty() {
            break;
        }
        names.push(s);
    }
    Ok(names)
}

fn write_nul_tcvn3_list(
    writer: &mut PacketWriter,
    names: &[String],
    context: &'static str,
) -> Result<(), ProtocolError> {
    for name in names {
        if name.is_empty() {
            return Err(ProtocolError::InvalidField(context));
        }
        writer.write_null_terminated_tcvn3_str(name);
    }
    writer.write_u8(0);
    Ok(())
}

/// Fixed 38-byte notify-with-string packet (`C2S_OnNotifyString`, Opcode `0x63`).
///
/// Layout (`z_unpacked.exe VA 0x0051bff0..0x0051c09e`, `#pragma pack(1)`):
/// - `+0x00`: `u8 opcode = 0x63`
/// - `+0x01`: `u8 sub_opcode` (`0x00` = pet rename)
/// - `+0x02..+0x06`: `u32 param` (pet slot)
/// - `+0x06..+0x26`: `char[32]` NUL-terminated TCVN3 string
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sOnNotifyString {
    pub sub_opcode: u8,
    pub param: u32,
    pub text: String,
}

impl C2sOnNotifyString {
    pub const OPCODE: u8 = C2sOpcode::OnNotifyString as u8;
    pub const PACKET_SIZE: usize = 38;
    pub const TEXT_LEN: usize = 32;
    pub const SUB_PET_RENAME: u8 = 0x00;

    #[inline]
    pub fn new(sub_opcode: u8, param: u32, text: impl Into<String>) -> Self {
        Self {
            sub_opcode,
            param,
            text: text.into(),
        }
    }

    /// Renames a pet in `slot` (`C2S 0x63` sub `0x00`, `z_unpacked.exe 0x0051bff0`).
    #[must_use]
    #[inline]
    pub fn pet_rename(slot: u32, name: impl Into<String>) -> Self {
        Self::new(Self::SUB_PET_RENAME, slot, name)
    }
}

impl GamePacket for C2sOnNotifyString {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sOnNotifyString {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param);
        writer.write_fixed_tcvn3_str(&self.text, Self::TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for C2sOnNotifyString {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual,
            });
        }
        let sub_opcode = reader.read_u8()?;
        let param = reader.read_u32_le()?;
        let text = reader.read_fixed_tcvn3_str(Self::TEXT_LEN)?;
        Ok(Self {
            sub_opcode,
            param,
            text,
        })
    }
}

/// Master/Prentice client request (`C2S_MasterPrentice`, Opcode `0x57`).
///
/// Verified in `z_unpacked.exe` (`0x0050c0a0..0x0050c254`, jump table `0x0050c2c0`):
/// `VariableU32AtOffset1` (`6..=134` B): `[0x57, wLength:u32, sub_cmd:u8, ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sMasterPrentice {
    /// `sub 0x03`, `0x05`, `0x0e` — 6 B (`[0x57, 5:u32, sub_cmd]`).
    Command { sub_cmd: u8 },
    /// `sub 0x00`, `0x04`, `0x0b` — 10 B (`+0x06: u32`).
    WithU32 { sub_cmd: u8, param: u32 },
    /// `sub 0x01` — 11 B (`+0x06: u32, +0x0a: u8`).
    WithU32AndU8 { param: u32, flag: u8 },
    /// `sub 0x02`, `0x07`, `0x08`, `0x09` — 38 B (`+0x06: [u8; 32]`).
    WithName { sub_cmd: u8, name: String },
    /// `sub 0x0a`, `0x0c`, `0x0d` — 42 B (`+0x06: [u8; 32], +0x26: u32`).
    WithNameAndU32 {
        sub_cmd: u8,
        name: String,
        param: u32,
    },
    /// `sub 0x06` — 134 B (`+0x06: [u8; 128]` master words).
    ChangeWords { words: String },
}

impl C2sMasterPrentice {
    pub const OPCODE: u8 = C2sOpcode::MasterPrentice as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 134;
    pub const NAME_LEN: usize = 32;
    pub const WORDS_LEN: usize = 128;
    pub const SUB_CHANGE_WORDS: u8 = 0x06;
    pub const SUB_QUERY_TREE: u8 = 0x0e;

    /// Requests Master/Prentice lineage sync (`C2S 0x57` sub `0x0e`, 6 B; `0x004174bf`).
    #[must_use]
    #[inline]
    pub const fn query_tree() -> Self {
        Self::Command {
            sub_cmd: Self::SUB_QUERY_TREE,
        }
    }

    /// Updates master words (`C2S 0x57` sub `0x06`, 134 B).
    #[must_use]
    #[inline]
    pub fn change_words(words: impl Into<String>) -> Self {
        Self::ChangeWords {
            words: words.into(),
        }
    }

    /// Relay op `0x00` (10 B, `WithU32`; `SO2GameSvrD 0x0066b164` -> `0xa840a0`/`0xa85dde`/`0xa84322`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_RELAY_00: u8 = 0x00;
    /// Relay op `0x01` (11 B, `WithU32AndU8`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_01: u8 = 0x01;
    /// Relay op `0x02` (38 B, `WithName`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_02: u8 = 0x02;
    /// Relay op `0x03` (6 B, `Command`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_03: u8 = 0x03;
    /// Relay op `0x04` (10 B, `WithU32`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_04: u8 = 0x04;
    /// Relay op `0x05` (6 B, `Command`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_05: u8 = 0x05;
    /// Master transfer (`\script\master_prentice\some_op.lua::_master_transfer`, 38 B, `SO2GameSvrD 0x0066b164`).
    pub const SUB_MASTER_TRANSFER: u8 = 0x07;
    /// Master lalala (`\script\master_prentice\some_op.lua::_master_lalala`, 38 B, `SO2GameSvrD 0x0066b164`).
    pub const SUB_MASTER_LALALA: u8 = 0x08;
    /// Prentice transfer (`\script\master_prentice\some_op.lua::_prentice_transfer`, 38 B, `SO2GameSvrD 0x0066b164`).
    pub const SUB_PRENTICE_TRANSFER: u8 = 0x09;
    /// Relay op `0x0a` (42 B, `WithNameAndU32`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_0A: u8 = 0x0a;
    /// Empty server no-op (`SO2GameSvrD 0x0066b56f`, 10 B, `WithU32`).
    pub const SUB_SERVER_NO_OP: u8 = 0x0b;
    /// Relay op `0x0c` (42 B, `WithNameAndU32`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_0C: u8 = 0x0c;
    /// Relay op `0x0d` (42 B, `WithNameAndU32`; `SO2GameSvrD 0x0066b164`).
    pub const SUB_RELAY_0D: u8 = 0x0d;

    #[must_use]
    #[inline]
    pub const fn relay_00(param: u32) -> Self {
        Self::WithU32 {
            sub_cmd: Self::SUB_RELAY_00,
            param,
        }
    }

    #[must_use]
    #[inline]
    pub const fn relay_01(param: u32, flag: u8) -> Self {
        Self::WithU32AndU8 { param, flag }
    }

    #[must_use]
    #[inline]
    pub fn relay_02(name: impl Into<String>) -> Self {
        Self::WithName {
            sub_cmd: Self::SUB_RELAY_02,
            name: name.into(),
        }
    }

    #[must_use]
    #[inline]
    pub const fn relay_03() -> Self {
        Self::Command {
            sub_cmd: Self::SUB_RELAY_03,
        }
    }

    #[must_use]
    #[inline]
    pub const fn relay_04(param: u32) -> Self {
        Self::WithU32 {
            sub_cmd: Self::SUB_RELAY_04,
            param,
        }
    }

    #[must_use]
    #[inline]
    pub const fn relay_05() -> Self {
        Self::Command {
            sub_cmd: Self::SUB_RELAY_05,
        }
    }

    #[must_use]
    #[inline]
    pub fn master_transfer(name: impl Into<String>) -> Self {
        Self::WithName {
            sub_cmd: Self::SUB_MASTER_TRANSFER,
            name: name.into(),
        }
    }

    #[must_use]
    #[inline]
    pub fn master_lalala(name: impl Into<String>) -> Self {
        Self::WithName {
            sub_cmd: Self::SUB_MASTER_LALALA,
            name: name.into(),
        }
    }

    #[must_use]
    #[inline]
    pub fn prentice_transfer(name: impl Into<String>) -> Self {
        Self::WithName {
            sub_cmd: Self::SUB_PRENTICE_TRANSFER,
            name: name.into(),
        }
    }

    #[must_use]
    #[inline]
    pub fn relay_0a(name: impl Into<String>, param: u32) -> Self {
        Self::WithNameAndU32 {
            sub_cmd: Self::SUB_RELAY_0A,
            name: name.into(),
            param,
        }
    }

    #[must_use]
    #[inline]
    pub const fn server_no_op(param: u32) -> Self {
        Self::WithU32 {
            sub_cmd: Self::SUB_SERVER_NO_OP,
            param,
        }
    }

    #[must_use]
    #[inline]
    pub fn relay_0c(name: impl Into<String>, param: u32) -> Self {
        Self::WithNameAndU32 {
            sub_cmd: Self::SUB_RELAY_0C,
            name: name.into(),
            param,
        }
    }

    #[must_use]
    #[inline]
    pub fn relay_0d(name: impl Into<String>, param: u32) -> Self {
        Self::WithNameAndU32 {
            sub_cmd: Self::SUB_RELAY_0D,
            name: name.into(),
            param,
        }
    }

    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::Command { sub_cmd }
            | Self::WithU32 { sub_cmd, .. }
            | Self::WithName { sub_cmd, .. }
            | Self::WithNameAndU32 { sub_cmd, .. } => *sub_cmd,
            Self::WithU32AndU8 { .. } => 0x01,
            Self::ChangeWords { .. } => Self::SUB_CHANGE_WORDS,
        }
    }
}

impl GamePacket for C2sMasterPrentice {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sMasterPrentice {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let sub_cmd = self.sub_cmd();
        let total_len = match self {
            Self::Command {
                sub_cmd: 0x03 | 0x05 | 0x0e,
            } => 6,
            Self::WithU32 {
                sub_cmd: 0x00 | 0x04 | 0x0b,
                ..
            } => 10,
            Self::WithU32AndU8 { .. } => 11,
            Self::WithName {
                sub_cmd: 0x02 | 0x07 | 0x08 | 0x09,
                ..
            } => 38,
            Self::WithNameAndU32 {
                sub_cmd: 0x0a | 0x0c | 0x0d,
                ..
            } => 42,
            Self::ChangeWords { .. } => 134,
            _ => {
                return Err(ProtocolError::InvalidSubOpcode {
                    opcode: Self::OPCODE,
                    sub_opcode: sub_cmd,
                });
            }
        };

        writer.write_u8(Self::OPCODE);
        writer.write_u32_le((total_len - 1) as u32);
        writer.write_u8(sub_cmd);

        match self {
            Self::Command { .. } => {}
            Self::WithU32 { param, .. } => writer.write_u32_le(*param),
            Self::WithU32AndU8 { param, flag } => {
                writer.write_u32_le(*param);
                writer.write_u8(*flag);
            }
            Self::WithName { name, .. } => writer.write_fixed_tcvn3_str(name, Self::NAME_LEN),
            Self::WithNameAndU32 { name, param, .. } => {
                writer.write_fixed_tcvn3_str(name, Self::NAME_LEN);
                writer.write_u32_le(*param);
            }
            Self::ChangeWords { words } => writer.write_fixed_tcvn3_str(words, Self::WORDS_LEN),
        }
        Ok(())
    }
}

impl DecodePacket for C2sMasterPrentice {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len =
            read_c2s_variable_u32_header(reader, Self::OPCODE, Self::MIN_SIZE, Self::MAX_SIZE)?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0x03 | 0x05 | 0x0e => {
                expect_exact_payload_len(Self::OPCODE, total_len, 6)?;
                Ok(Self::Command { sub_cmd })
            }
            0x00 | 0x04 | 0x0b => {
                expect_exact_payload_len(Self::OPCODE, total_len, 10)?;
                let param = reader.read_u32_le()?;
                Ok(Self::WithU32 { sub_cmd, param })
            }
            0x01 => {
                expect_exact_payload_len(Self::OPCODE, total_len, 11)?;
                let param = reader.read_u32_le()?;
                let flag = reader.read_u8()?;
                Ok(Self::WithU32AndU8 { param, flag })
            }
            0x02 | 0x07 | 0x08 | 0x09 => {
                expect_exact_payload_len(Self::OPCODE, total_len, 38)?;
                let name = reader.read_fixed_tcvn3_str(Self::NAME_LEN)?;
                Ok(Self::WithName { sub_cmd, name })
            }
            0x0a | 0x0c | 0x0d => {
                expect_exact_payload_len(Self::OPCODE, total_len, 42)?;
                let name = reader.read_fixed_tcvn3_str(Self::NAME_LEN)?;
                let param = reader.read_u32_le()?;
                Ok(Self::WithNameAndU32 {
                    sub_cmd,
                    name,
                    param,
                })
            }
            0x06 => {
                expect_exact_payload_len(Self::OPCODE, total_len, 134)?;
                let words = reader.read_fixed_tcvn3_str(Self::WORDS_LEN)?;
                Ok(Self::ChangeWords { words })
            }
            other => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: other,
            }),
        }
    }
}

/// Single member entry in a `S2C 0x3e sub 0x04` relation group (`0x005e5c10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cFriendRelationMember {
    pub online: bool,
    pub name: String,
    pub friendliness: u32,
}

/// Group block in a `S2C 0x3e sub 0x04` relation snapshot stream (`0x005e5c10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cFriendRelationGroup {
    pub group: String,
    pub members: Vec<S2cFriendRelationMember>,
}

impl S2cFriendRelationGroup {
    fn split_unit_group(&self) -> (&str, &str) {
        // Matches z_unpacked.exe 0x005e5f00: split on '\n', defaulting unit to "" when absent.
        match self.group.split_once('\n') {
            Some((unit, subgroup)) => (unit, subgroup),
            None => ("", self.group.as_str()),
        }
    }

    /// Returns the unit name prefix before `'\n'`, or `""` if no `'\n'` delimiter is present.
    #[inline]
    pub fn unit(&self) -> &str {
        self.split_unit_group().0
    }

    /// Returns the subgroup name after `'\n'`, or the raw `group` string if `'\n'` is absent.
    #[inline]
    pub fn subgroup(&self) -> &str {
        self.split_unit_group().1
    }

    fn matches_name(&self, name: &str) -> bool {
        self.group == name || (!name.is_empty() && (self.unit() == name || self.subgroup() == name))
    }
}

/// Relay friend / relation sync packet (`S2C 0x3e`, `VariableU32AtOffset1`).
///
/// Verified in `z_unpacked.exe` (`0x005e5fd0`, `0x005e5c10`):
/// see `docs/evidence/f3-pet-master-marriage-protocols.md` §3.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cFriendRelationSync {
    /// `sub 0x00`: friend went offline (`+0x06 u8`, `+0x07 u32`, `+0x0b NUL name`).
    Offline {
        header_byte: u8,
        reserved: u32,
        name: String,
    },
    /// `sub 0x01`: friend online/state update (`+0x06 u8 state`, `+0x07 u32`, `+0x0b NUL name`).
    Online {
        state: u8,
        reserved: u32,
        name: String,
    },
    /// `sub 0x04`: tagged group/member snapshot (`0x01 group`, `0x02 member`, `0x00` end).
    Snapshot {
        header_byte: u8,
        groups: Vec<S2cFriendRelationGroup>,
    },
    /// `sub 0x09`: single relation update (`+0x06 rel_type`, `+0x07 i32 state`, `+0x0b u8`, `+0x0c NUL name`).
    SingleRelation {
        rel_type: u8,
        state: i32,
        reserved_0b: u8,
        name: String,
    },
    /// `sub 0x0a`: batch online notification (`+0x06 u8 state`, `+0x07..` NUL names terminated by `0x00`).
    BatchOnline { state: u8, names: Vec<String> },
    /// `sub 0x0c`: remove members from group (`+0x06 NUL group_name`, then NUL names terminated by `0x00`).
    Delete {
        group_name: String,
        names: Vec<String>,
    },
    /// Fallback for unhandled `0x3e` sub-commands.
    UnknownSub { sub_cmd: u8, payload: Vec<u8> },
}

impl S2cFriendRelationSync {
    pub const OPCODE: u8 = S2cOpcode::FriendRelationSync as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 65536;
    pub const SUB_OFFLINE: u8 = 0x00;
    pub const SUB_ONLINE: u8 = 0x01;
    pub const SUB_SNAPSHOT: u8 = 0x04;
    pub const SUB_SINGLE_RELATION: u8 = 0x09;
    pub const SUB_BATCH_ONLINE: u8 = 0x0a;
    pub const SUB_DELETE: u8 = 0x0c;

    pub const REL_FRIEND: u8 = 1;
    pub const REL_FAMILY: u8 = 2;
    pub const REL_SPOUSE: u8 = 3;
    pub const REL_ENEMY: u8 = 4;

    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::Offline { .. } => Self::SUB_OFFLINE,
            Self::Online { .. } => Self::SUB_ONLINE,
            Self::Snapshot { .. } => Self::SUB_SNAPSHOT,
            Self::SingleRelation { .. } => Self::SUB_SINGLE_RELATION,
            Self::BatchOnline { .. } => Self::SUB_BATCH_ONLINE,
            Self::Delete { .. } => Self::SUB_DELETE,
            Self::UnknownSub { sub_cmd, .. } => *sub_cmd,
        }
    }

    /// Returns all members matching `group_name` (raw `"unit\ngroup"`, unit, or subgroup) if this packet is a `Snapshot`.
    pub fn group_members(&self, group_name: &str) -> Option<Vec<&S2cFriendRelationMember>> {
        match self {
            Self::Snapshot { groups, .. } => {
                let mut matched = false;
                let mut members = Vec::new();
                for group in groups {
                    if group.matches_name(group_name) {
                        matched = true;
                        members.extend(group.members.iter());
                    }
                }
                matched.then_some(members)
            }
            _ => None,
        }
    }
}

impl GamePacket for S2cFriendRelationSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cFriendRelationSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut body = PacketWriter::new();
        body.write_u8(self.sub_cmd());
        match self {
            Self::Offline {
                header_byte,
                reserved,
                name,
            } => {
                body.write_u8(*header_byte);
                body.write_u32_le(*reserved);
                body.write_null_terminated_tcvn3_str(name);
            }
            Self::Online {
                state,
                reserved,
                name,
            } => {
                body.write_u8(*state);
                body.write_u32_le(*reserved);
                body.write_null_terminated_tcvn3_str(name);
            }
            Self::Snapshot {
                header_byte,
                groups,
            } => {
                body.write_u8(*header_byte);
                for group in groups {
                    body.write_u8(0x01);
                    body.write_null_terminated_tcvn3_str(&group.group);
                    for member in &group.members {
                        body.write_u8(0x02);
                        body.write_u8(u8::from(member.online));
                        body.write_null_terminated_tcvn3_str(&member.name);
                        body.write_u32_le(member.friendliness);
                    }
                }
                body.write_u8(0x00);
            }
            Self::SingleRelation {
                rel_type,
                state,
                reserved_0b,
                name,
            } => {
                body.write_u8(*rel_type);
                body.write_i32_le(*state);
                body.write_u8(*reserved_0b);
                body.write_null_terminated_tcvn3_str(name);
            }
            Self::BatchOnline { state, names } => {
                body.write_u8(*state);
                write_nul_tcvn3_list(
                    &mut body,
                    names,
                    "S2cFriendRelationSync sub 0x0a empty name",
                )?;
            }
            Self::Delete { group_name, names } => {
                body.write_null_terminated_tcvn3_str(group_name);
                write_nul_tcvn3_list(
                    &mut body,
                    names,
                    "S2cFriendRelationSync sub 0x0c empty name",
                )?;
            }
            Self::UnknownSub { payload, .. } => {
                body.write_bytes(payload);
            }
        }
        let body_bytes = body.freeze();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            5 + body_bytes.len(),
            Some(Self::MAX_SIZE),
        )?;
        writer.write_bytes(&body_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cFriendRelationSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        let pkt = match sub_cmd {
            Self::SUB_OFFLINE => {
                let header_byte = reader.read_u8()?;
                let reserved = reader.read_u32_le()?;
                let name = read_nul_tcvn3_str(reader)?;
                Self::Offline {
                    header_byte,
                    reserved,
                    name,
                }
            }
            Self::SUB_ONLINE => {
                let state = reader.read_u8()?;
                let reserved = reader.read_u32_le()?;
                let name = read_nul_tcvn3_str(reader)?;
                Self::Online {
                    state,
                    reserved,
                    name,
                }
            }
            Self::SUB_SNAPSHOT => {
                let header_byte = reader.read_u8()?;
                let mut groups: Vec<S2cFriendRelationGroup> = Vec::new();
                loop {
                    let tag = reader.read_u8()?;
                    match tag {
                        0x00 => break,
                        0x01 => {
                            let group = read_nul_tcvn3_str(reader)?;
                            groups.push(S2cFriendRelationGroup {
                                group,
                                members: Vec::new(),
                            });
                        }
                        0x02 => {
                            let online = reader.read_u8()? != 0;
                            let name = read_nul_tcvn3_str(reader)?;
                            let friendliness = reader.read_u32_le()?;
                            if groups.is_empty() {
                                groups.push(S2cFriendRelationGroup {
                                    group: String::new(),
                                    members: Vec::new(),
                                });
                            }
                            groups
                                .last_mut()
                                .expect("group created above")
                                .members
                                .push(S2cFriendRelationMember {
                                    online,
                                    name,
                                    friendliness,
                                });
                        }
                        _ => {
                            return Err(ProtocolError::InvalidField(
                                "S2cFriendRelationSync sub 0x04 unknown stream tag",
                            ));
                        }
                    }
                }
                Self::Snapshot {
                    header_byte,
                    groups,
                }
            }
            Self::SUB_SINGLE_RELATION => {
                let rel_type = reader.read_u8()?;
                let state = reader.read_i32_le()?;
                let reserved_0b = reader.read_u8()?;
                let name = read_nul_tcvn3_str(reader)?;
                Self::SingleRelation {
                    rel_type,
                    state,
                    reserved_0b,
                    name,
                }
            }
            Self::SUB_BATCH_ONLINE => {
                let state = reader.read_u8()?;
                let names = read_nul_tcvn3_list(reader)?;
                Self::BatchOnline { state, names }
            }
            Self::SUB_DELETE => {
                let group_name = read_nul_tcvn3_str(reader)?;
                let names = read_nul_tcvn3_list(reader)?;
                Self::Delete { group_name, names }
            }
            _ => {
                let payload = reader.read_bytes(total_len - 6)?.to_vec();
                return Ok(Self::UnknownSub { sub_cmd, payload });
            }
        };

        if !reader.is_empty() {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: total_len - reader.remaining(),
                actual: total_len,
            });
        }
        Ok(pkt)
    }
}

/// Key + 17-byte map record inside a `KMasterPrenticeNode` (`z_unpacked.exe 0x005403f0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeMapEntry {
    pub key: String,
    pub data: [u8; 17],
}

/// Child edge inside a `S2C 0x7f sub 0x15` recursive lineage tree (`0x0053ec50`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeChild {
    pub name: String,
    pub node: MasterPrenticeNode,
}

/// Recursive `KMasterPrenticeNode` payload in `S2C 0x7f sub 0x15` (`z_unpacked.exe 0x00540150`).
///
/// The 105-byte wire header stores `map_count` at `+0x5c..+0x5e` and `str_count` at `+0x5e..+0x60`;
/// those counts are derived directly from `entries.len()` and `strings.len()` (single source of truth).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeNode {
    pub raw_head: [u8; 0x5c],
    pub raw_tail: [u8; 9],
    pub strings: Vec<String>,
    pub entries: Vec<MasterPrenticeMapEntry>,
    pub children: Vec<MasterPrenticeChild>,
}

impl MasterPrenticeNode {
    pub const HEADER_SIZE: usize = 105;
    pub const HEAD_LEN: usize = 0x5c;
    pub const TAIL_LEN: usize = 9;
    pub const MAP_ENTRY_DATA_SIZE: usize = 17;
    pub const MAX_TREE_DEPTH: usize = 32;
    pub const FLAG_ENABLED: u32 = 0x04;

    /// Creates a node with the given `flags` (`+0x00`) and `online` (`+0x68`) state.
    pub fn new(flags: u32, online: bool) -> Self {
        let mut node = Self {
            raw_head: [0u8; Self::HEAD_LEN],
            raw_tail: [0u8; Self::TAIL_LEN],
            strings: Vec::new(),
            entries: Vec::new(),
            children: Vec::new(),
        };
        node.set_flags(flags);
        node.set_online(online);
        node
    }

    /// Reconstructs the 105-byte wire header with `map_count` and `str_count` from `entries` / `strings`.
    pub fn to_wire_header(&self) -> Result<[u8; Self::HEADER_SIZE], ProtocolError> {
        let map_count = u16::try_from(self.entries.len()).map_err(|_| {
            ProtocolError::InvalidField("MasterPrenticeNode map_count exceeds u16::MAX")
        })?;
        let str_count = u16::try_from(self.strings.len()).map_err(|_| {
            ProtocolError::InvalidField("MasterPrenticeNode str_count exceeds u16::MAX")
        })?;
        let mut out = [0u8; Self::HEADER_SIZE];
        out[..Self::HEAD_LEN].copy_from_slice(&self.raw_head);
        out[0x5c..0x5e].copy_from_slice(&map_count.to_le_bytes());
        out[0x5e..0x60].copy_from_slice(&str_count.to_le_bytes());
        out[0x60..].copy_from_slice(&self.raw_tail);
        Ok(out)
    }

    #[inline]
    pub fn flags(&self) -> u32 {
        u32::from_le_bytes([
            self.raw_head[0],
            self.raw_head[1],
            self.raw_head[2],
            self.raw_head[3],
        ])
    }

    #[inline]
    pub fn set_flags(&mut self, flags: u32) {
        self.raw_head[0..4].copy_from_slice(&flags.to_le_bytes());
    }

    /// Returns `true` when bit 2 (`0x04`) of `flags` is set (Tab 3 enable gate, `0x004174bf`).
    #[inline]
    pub fn is_enabled(&self) -> bool {
        (self.flags() & Self::FLAG_ENABLED) != 0
    }

    #[inline]
    pub fn rel_time(&self) -> i32 {
        i32::from_le_bytes([
            self.raw_head[4],
            self.raw_head[5],
            self.raw_head[6],
            self.raw_head[7],
        ])
    }

    #[inline]
    pub fn set_rel_time(&mut self, rel_time: i32) {
        self.raw_head[4..8].copy_from_slice(&rel_time.to_le_bytes());
    }

    #[inline]
    pub fn role_name(&self) -> String {
        let raw = &self.raw_head[0x3c..0x5c];
        let trimmed = match raw.iter().position(|&b| b == 0) {
            Some(idx) => &raw[..idx],
            None => raw,
        };
        jx2_data::tcvn3_to_utf8(trimmed)
    }

    pub fn set_role_name(&mut self, name: &str) {
        self.raw_head[0x3c..0x5c].fill(0);
        let encoded = jx2_data::utf8_to_tcvn3(name);
        let copy_len = encoded.len().min(31);
        self.raw_head[0x3c..0x3c + copy_len].copy_from_slice(&encoded[..copy_len]);
    }

    #[inline]
    pub fn map_count(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub fn str_count(&self) -> usize {
        self.strings.len()
    }

    #[inline]
    pub fn expire_offset(&self) -> i32 {
        i32::from_le_bytes([
            self.raw_tail[4],
            self.raw_tail[5],
            self.raw_tail[6],
            self.raw_tail[7],
        ])
    }

    #[inline]
    pub fn set_expire_offset(&mut self, expire_offset: i32) {
        self.raw_tail[4..8].copy_from_slice(&expire_offset.to_le_bytes());
    }

    #[inline]
    pub fn online(&self) -> bool {
        self.raw_tail[8] != 0
    }

    #[inline]
    pub fn set_online(&mut self, online: bool) {
        self.raw_tail[8] = u8::from(online);
    }

    fn encode_tree(&self, writer: &mut PacketWriter, depth: usize) -> Result<(), ProtocolError> {
        if depth > Self::MAX_TREE_DEPTH {
            return Err(ProtocolError::InvalidField(
                "MasterPrenticeNode tree exceeds max depth",
            ));
        }
        let child_count = i16::try_from(self.children.len()).map_err(|_| {
            ProtocolError::InvalidField("MasterPrenticeNode child_count exceeds i16::MAX")
        })?;
        let header = self.to_wire_header()?;
        writer.write_fixed_array(header);

        for s in &self.strings {
            writer.write_null_terminated_tcvn3_str(s);
        }
        for entry in &self.entries {
            writer.write_null_terminated_tcvn3_str(&entry.key);
            writer.write_fixed_array(entry.data);
        }
        writer.write_i16_le(child_count);
        for child in &self.children {
            writer.write_null_terminated_tcvn3_str(&child.name);
            child.node.encode_tree(writer, depth + 1)?;
        }
        Ok(())
    }

    fn decode_tree(reader: &mut PacketReader<'_>, depth: usize) -> Result<Self, ProtocolError> {
        if depth > Self::MAX_TREE_DEPTH {
            return Err(ProtocolError::InvalidField(
                "MasterPrenticeNode tree exceeds max depth",
            ));
        }
        let header = reader.read_fixed_array::<{ Self::HEADER_SIZE }>()?;
        let map_count = u16::from_le_bytes([header[0x5c], header[0x5d]]) as usize;
        let str_count = u16::from_le_bytes([header[0x5e], header[0x5f]]) as usize;
        let mut raw_head = [0u8; Self::HEAD_LEN];
        raw_head.copy_from_slice(&header[..Self::HEAD_LEN]);
        let mut raw_tail = [0u8; Self::TAIL_LEN];
        raw_tail.copy_from_slice(&header[0x60..]);

        let mut strings = Vec::with_capacity(str_count.min(reader.remaining()));
        for _ in 0..str_count {
            strings.push(read_nul_tcvn3_str(reader)?);
        }

        let mut entries =
            Vec::with_capacity(map_count.min(reader.remaining() / (1 + Self::MAP_ENTRY_DATA_SIZE)));
        for _ in 0..map_count {
            let key = read_nul_tcvn3_str(reader)?;
            let data = reader.read_fixed_array::<{ Self::MAP_ENTRY_DATA_SIZE }>()?;
            entries.push(MasterPrenticeMapEntry { key, data });
        }

        let child_count = reader.read_i16_le()?;
        if child_count < 0 {
            return Err(ProtocolError::InvalidField(
                "MasterPrenticeNode child_count must be non-negative",
            ));
        }
        let mut children = Vec::with_capacity(
            (child_count as usize).min(reader.remaining() / (1 + Self::HEADER_SIZE + 2)),
        );
        for _ in 0..child_count {
            let name = read_nul_tcvn3_str(reader)?;
            let node = Self::decode_tree(reader, depth + 1)?;
            children.push(MasterPrenticeChild { name, node });
        }

        Ok(Self {
            raw_head,
            raw_tail,
            strings,
            entries,
            children,
        })
    }
}

/// Entry in a `S2C 0x7f sub 0x16` pending list (`z_unpacked.exe 0x0053e9e0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticePendingEntry {
    pub name: String,
    pub rel_time: u32,
    pub value: u16,
}

/// Master/Prentice server synchronization packet (`S2C 0x7f`, `VariableU32AtOffset1`).
///
/// Verified in `z_unpacked.exe` (`0x005e65d0 -> 0x0053e410..0x0053ee30`):
/// see `docs/evidence/f3-pet-master-marriage-protocols.md` §2.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cMasterPrenticeSync {
    /// `sub 0x15`: full lineage tree (`words`, `root_name`, recursive `MasterPrenticeNode`).
    FullTree {
        words: String,
        root_name: String,
        root: Box<MasterPrenticeNode>,
    },
    /// `sub 0x16`: pending applicant/invite list (`i16 count`, entries `(NUL name, u32 rel_time, u16 value)`).
    PendingList {
        entries: Vec<MasterPrenticePendingEntry>,
    },
    /// `sub 0x17`: incremental lineage update (`+0x06 u8 update_kind`, `+0x07..` payload).
    IncrementalUpdate { update_kind: u8, payload: Vec<u8> },
    /// `sub 0x18`: control/event notification (`+0x06 u8 control_kind`, `+0x07..` payload).
    Control { control_kind: u8, payload: Vec<u8> },
    /// Fallback for unhandled `0x7f` sub-commands.
    UnknownSub { sub_cmd: u8, payload: Vec<u8> },
}

impl S2cMasterPrenticeSync {
    pub const OPCODE: u8 = S2cOpcode::MasterPrenticeSync as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 65536;
    pub const SUB_FULL_TREE: u8 = 0x15;
    pub const SUB_PENDING_LIST: u8 = 0x16;
    pub const SUB_INCREMENTAL_UPDATE: u8 = 0x17;
    pub const SUB_CONTROL: u8 = 0x18;

    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::FullTree { .. } => Self::SUB_FULL_TREE,
            Self::PendingList { .. } => Self::SUB_PENDING_LIST,
            Self::IncrementalUpdate { .. } => Self::SUB_INCREMENTAL_UPDATE,
            Self::Control { .. } => Self::SUB_CONTROL,
            Self::UnknownSub { sub_cmd, .. } => *sub_cmd,
        }
    }
}

impl GamePacket for S2cMasterPrenticeSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMasterPrenticeSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut body = PacketWriter::new();
        body.write_u8(self.sub_cmd());
        match self {
            Self::FullTree {
                words,
                root_name,
                root,
            } => {
                body.write_null_terminated_tcvn3_str(words);
                body.write_null_terminated_tcvn3_str(root_name);
                root.encode_tree(&mut body, 0)?;
            }
            Self::PendingList { entries } => {
                let count = i16::try_from(entries.len()).map_err(|_| {
                    ProtocolError::InvalidField("S2cMasterPrenticeSync sub 0x16 count exceeds i16")
                })?;
                body.write_i16_le(count);
                for entry in entries {
                    body.write_null_terminated_tcvn3_str(&entry.name);
                    body.write_u32_le(entry.rel_time);
                    body.write_u16_le(entry.value);
                }
            }
            Self::IncrementalUpdate {
                update_kind,
                payload,
            } => {
                body.write_u8(*update_kind);
                body.write_bytes(payload);
            }
            Self::Control {
                control_kind,
                payload,
            } => {
                body.write_u8(*control_kind);
                body.write_bytes(payload);
            }
            Self::UnknownSub { payload, .. } => {
                body.write_bytes(payload);
            }
        }
        let body_bytes = body.freeze();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            5 + body_bytes.len(),
            Some(Self::MAX_SIZE),
        )?;
        writer.write_bytes(&body_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cMasterPrenticeSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        let pkt = match sub_cmd {
            Self::SUB_FULL_TREE => {
                let words = read_nul_tcvn3_str(reader)?;
                let root_name = read_nul_tcvn3_str(reader)?;
                let root = Box::new(MasterPrenticeNode::decode_tree(reader, 0)?);
                Self::FullTree {
                    words,
                    root_name,
                    root,
                }
            }
            Self::SUB_PENDING_LIST => {
                let count = reader.read_i16_le()?;
                if count < 0 {
                    return Err(ProtocolError::InvalidField(
                        "S2cMasterPrenticeSync sub 0x16 count must be non-negative",
                    ));
                }
                let mut entries = Vec::with_capacity((count as usize).min(reader.remaining() / 7));
                for _ in 0..count {
                    let name = read_nul_tcvn3_str(reader)?;
                    let rel_time = reader.read_u32_le()?;
                    let value = reader.read_u16_le()?;
                    entries.push(MasterPrenticePendingEntry {
                        name,
                        rel_time,
                        value,
                    });
                }
                Self::PendingList { entries }
            }
            Self::SUB_INCREMENTAL_UPDATE => {
                let update_kind = reader.read_u8()?;
                let payload = reader.read_bytes(total_len - 7)?.to_vec();
                Self::IncrementalUpdate {
                    update_kind,
                    payload,
                }
            }
            Self::SUB_CONTROL => {
                let control_kind = reader.read_u8()?;
                let payload = reader.read_bytes(total_len - 7)?.to_vec();
                Self::Control {
                    control_kind,
                    payload,
                }
            }
            _ => {
                let payload = reader.read_bytes(total_len - 6)?.to_vec();
                return Ok(Self::UnknownSub { sub_cmd, payload });
            }
        };

        if !reader.is_empty() {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: total_len - reader.remaining(),
                actual: total_len,
            });
        }
        Ok(pkt)
    }
}

/// Server-to-client extended notification (`S2C 0x55`, Fixed 25 B).
/// Legacy anchor: `z_unpacked.exe 0x004ec6b0 -> 0x00558950 -> 0x00602b50`.
/// Forwards to `PIP_CHILD` anti-cheat IPC (`TODO(FEAT-11-04A)`); see `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNotifyBig {
    pub data_16: [u8; 16],
    pub param1: u32,
    pub param2: u16,
    pub reserved_17: [u8; 2],
}

impl S2cNotifyBig {
    pub const OPCODE: u8 = S2cOpcode::NotifyBig as u8;
    pub const PACKET_SIZE: usize = 25;
}

impl GamePacket for S2cNotifyBig {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNotifyBig {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_array(self.data_16);
        writer.write_u32_le(self.param1);
        writer.write_u16_le(self.param2);
        writer.write_fixed_array(self.reserved_17);
        Ok(())
    }
}

impl DecodePacket for S2cNotifyBig {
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
        Ok(Self {
            data_16: reader.read_fixed_array::<16>()?,
            param1: reader.read_u32_le()?,
            param2: reader.read_u16_le()?,
            reserved_17: reader.read_fixed_array::<2>()?,
        })
    }
}

/// Server gate / queue status notification (`S2C 0x80`, VariableU32AtOffset1, min 6 B).
/// Legacy anchor: `z_unpacked.exe 0x004e40c0` (dispatches `CDC 0x81`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cServerGateMessageSync {
    /// `sub_cmd = 0` (`>= 27` B): 17-byte prefix, `u8 b1`, `u8 b2`, `u16 w3`, plus optional trailing bytes.
    Sub0 {
        prefix_17: [u8; 17],
        b1: u8,
        b2: u8,
        w3: u16,
        tail: Vec<u8>,
    },
    /// `sub_cmd = 1` (`>= 7` B): `+0x06 u8 value`.
    Sub1 { value: u8, tail: Vec<u8> },
    /// `sub_cmd = 2` (`>= 7` B): `+0x06 u8 value`.
    Sub2 { value: u8, tail: Vec<u8> },
    /// `sub_cmd = 3` (`>= 7` B): `+0x06 u8 value` (observed live: `80 06 00 00 00 03 ff`).
    Sub3 { value: u8, tail: Vec<u8> },
    /// Any other `sub_cmd: i8`.
    Unknown { sub_cmd: i8, payload: Vec<u8> },
}

impl S2cServerGateMessageSync {
    pub const OPCODE: u8 = S2cOpcode::ServerGateMessageSync as u8;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for S2cServerGateMessageSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cServerGateMessageSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let body_len = match self {
            Self::Sub0 { tail, .. } => 22 + tail.len(),
            Self::Sub1 { tail, .. } | Self::Sub2 { tail, .. } | Self::Sub3 { tail, .. } => {
                2 + tail.len()
            }
            Self::Unknown { payload, .. } => 1 + payload.len(),
        };
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            5 + body_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        match self {
            Self::Sub0 {
                prefix_17,
                b1,
                b2,
                w3,
                tail,
            } => {
                writer.write_u8(0);
                writer.write_fixed_array(*prefix_17);
                writer.write_u8(*b1);
                writer.write_u8(*b2);
                writer.write_u16_le(*w3);
                writer.write_bytes(tail);
            }
            Self::Sub1 { value, tail } => {
                writer.write_u8(1);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Sub2 { value, tail } => {
                writer.write_u8(2);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Sub3 { value, tail } => {
                writer.write_u8(3);
                writer.write_u8(*value);
                writer.write_bytes(tail);
            }
            Self::Unknown { sub_cmd, payload } => {
                writer.write_u8(*sub_cmd as u8);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cServerGateMessageSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let sub_cmd = reader.read_i8()?;
        match sub_cmd {
            0 => {
                if total_len < 27 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 27,
                        actual: total_len,
                    });
                }
                let prefix_17 = reader.read_fixed_array::<17>()?;
                let b1 = reader.read_u8()?;
                let b2 = reader.read_u8()?;
                let w3 = reader.read_u16_le()?;
                let tail = reader.read_bytes(reader.remaining())?.to_vec();
                Ok(Self::Sub0 {
                    prefix_17,
                    b1,
                    b2,
                    w3,
                    tail,
                })
            }
            1..=3 => {
                if total_len < 7 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 7,
                        actual: total_len,
                    });
                }
                let value = reader.read_u8()?;
                let tail = reader.read_bytes(reader.remaining())?.to_vec();
                Ok(match sub_cmd {
                    1 => Self::Sub1 { value, tail },
                    2 => Self::Sub2 { value, tail },
                    _ => Self::Sub3 { value, tail },
                })
            }
            other => Ok(Self::Unknown {
                sub_cmd: other,
                payload: reader.read_bytes(reader.remaining())?.to_vec(),
            }),
        }
    }
}

/// Interactive action request (`C2S 0x3d`, Fixed 6 B).
/// Legacy anchor: `z_unpacked.exe 0x00511169`, `SO2GameSvrD 0x00669e22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sInteractiveApply {
    pub kind: i8,
    pub target_id: u32,
}

impl C2sInteractiveApply {
    pub const OPCODE: u8 = C2sOpcode::InteractiveApply as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sInteractiveApply {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveApply {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.kind as u8);
        writer.write_u32_le(self.target_id);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveApply {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            kind: reader.read_i8()?,
            target_id: reader.read_u32_le()?,
        })
    }
}

/// Interactive action reply (`C2S 0x3e`, Fixed 6 B).
/// Legacy anchor: `z_unpacked.exe 0x00511254`, `SO2GameSvrD 0x00669e90`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sInteractiveReply {
    pub reply: u8,
    pub target_id: u32,
}

impl C2sInteractiveReply {
    pub const OPCODE: u8 = C2sOpcode::InteractiveReply as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sInteractiveReply {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveReply {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.reply);
        writer.write_u32_le(self.target_id);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveReply {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            reply: reader.read_u8()?,
            target_id: reader.read_u32_le()?,
        })
    }
}

/// Clear interactive partner state (`C2S 0x3f`, Fixed 1 B).
/// Legacy anchor: `z_unpacked.exe 0x005116e7`, `SO2GameSvrD 0x00669efe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct C2sInteractiveClean;

impl C2sInteractiveClean {
    pub const OPCODE: u8 = C2sOpcode::InteractiveClean as u8;
    pub const PACKET_SIZE: usize = 1;
}

impl GamePacket for C2sInteractiveClean {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sInteractiveClean {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        Ok(())
    }
}

impl DecodePacket for C2sInteractiveClean {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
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

fn check_fixed_s2c_header(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    expected: usize,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let got = reader.read_u8()?;
    if got != opcode {
        return Err(ProtocolError::UnknownS2cOpcode(got));
    }
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}

/// Incoming interactive action request (`S2C 0x52`, Fixed 6 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveRequest {
    pub action_id: u8,
    pub requester_id: u32,
}

impl S2cInteractiveRequest {
    pub const OPCODE: u8 = S2cOpcode::InteractiveRequest as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for S2cInteractiveRequest {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveRequest {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.action_id);
        writer.write_u32_le(self.requester_id);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveRequest {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            action_id: reader.read_u8()?,
            requester_id: reader.read_u32_le()?,
        })
    }
}

/// Interactive action response (`S2C 0x53`, Fixed 11 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveResponse {
    pub action_id: u8,
    pub requester_id: u32,
    pub target_id: u32,
    pub reply: u8,
}

impl S2cInteractiveResponse {
    pub const OPCODE: u8 = S2cOpcode::InteractiveResponse as u8;
    pub const PACKET_SIZE: usize = 11;
}

impl GamePacket for S2cInteractiveResponse {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveResponse {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.action_id);
        writer.write_u32_le(self.requester_id);
        writer.write_u32_le(self.target_id);
        writer.write_u8(self.reply);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveResponse {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            action_id: reader.read_u8()?,
            requester_id: reader.read_u32_le()?,
            target_id: reader.read_u32_le()?,
            reply: reader.read_u8()?,
        })
    }
}

/// Interactive action cancel or end (`S2C 0x54`, Fixed 9 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveCleanSync {
    pub id1: u32,
    pub id2: u32,
}

impl S2cInteractiveCleanSync {
    pub const OPCODE: u8 = S2cOpcode::InteractiveCleanSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cInteractiveCleanSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveCleanSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id1);
        writer.write_u32_le(self.id2);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveCleanSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            id1: reader.read_u32_le()?,
            id2: reader.read_u32_le()?,
        })
    }
}

/// Interactive NPC flag sync (`S2C 0x7d`, Fixed 9 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cInteractiveFlagSync {
    pub entity_id: u32,
    pub flag_val: u32,
}

impl S2cInteractiveFlagSync {
    pub const OPCODE: u8 = S2cOpcode::InteractiveFlagSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cInteractiveFlagSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cInteractiveFlagSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.entity_id);
        writer.write_u32_le(self.flag_val);
        Ok(())
    }
}

impl DecodePacket for S2cInteractiveFlagSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        check_fixed_s2c_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            entity_id: reader.read_u32_le()?,
            flag_val: reader.read_u32_le()?,
        })
    }
}

/// Mail subsystem operation (`C2S 0x69`, VariableU16/u32 at `+0x01`, `total_len = wLength + 1`).
/// Legacy anchor: `z_unpacked.exe 0x0050c6a0..0x0050cc15`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sMailOperation {
    /// `sub_cmd = 0` (`0x0050c6a0`): `wLength = 7 + data.len()`, `[+0x06..+0x06+n]`, 2 trailing pad bytes.
    SendRaw { data: Vec<u8> },
    /// `sub_cmd = 4 | 6 | 7 | 9` (`0x0050c7e0..0x0050cb10`): `wLength = 50` (51 B total),
    /// `char[32] target_name`, `u32 param1`, `u32 param2`.
    Action {
        sub_cmd: u8,
        target_name: String,
        param1: u32,
        param2: u32,
    },
    /// Any other `sub_cmd`.
    Unknown { sub_cmd: u8, payload: Vec<u8> },
}

impl C2sMailOperation {
    pub const OPCODE: u8 = C2sOpcode::MailOperation as u8;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for C2sMailOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sMailOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SendRaw { data } => {
                let total_len = 8 + data.len();
                if total_len > Self::MAX_PACKET_SIZE {
                    return Err(ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_PACKET_SIZE,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le((total_len - 1) as u32);
                writer.write_u8(0);
                writer.write_bytes(data);
                writer.write_fixed_array([0u8; 2]);
            }
            Self::Action {
                sub_cmd,
                target_name,
                param1,
                param2,
            } => {
                if !matches!(*sub_cmd, 4 | 6 | 7 | 9) {
                    return Err(ProtocolError::InvalidSubOpcode {
                        opcode: Self::OPCODE,
                        sub_opcode: *sub_cmd,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le(0x32);
                writer.write_u8(*sub_cmd);
                writer.write_fixed_tcvn3_str(target_name, 32);
                writer.write_u32_le(*param1);
                writer.write_u32_le(*param2);
                writer.write_fixed_array([0u8; 5]);
            }
            Self::Unknown { sub_cmd, payload } => {
                let total_len = 6 + payload.len();
                if total_len > Self::MAX_PACKET_SIZE {
                    return Err(ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_PACKET_SIZE,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le((total_len - 1) as u32);
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for C2sMailOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Self::MAX_PACKET_SIZE,
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0 => {
                if total_len < 8 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 8,
                        actual: total_len,
                    });
                }
                let data = reader.read_bytes(total_len - 8)?.to_vec();
                let _pad = reader.read_fixed_array::<2>()?;
                Ok(Self::SendRaw { data })
            }
            4 | 6 | 7 | 9 => {
                if total_len != 51 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 51,
                        actual: total_len,
                    });
                }
                let target_name = reader.read_fixed_tcvn3_str(32)?;
                let param1 = reader.read_u32_le()?;
                let param2 = reader.read_u32_le()?;
                let _pad = reader.read_fixed_array::<5>()?;
                Ok(Self::Action {
                    sub_cmd,
                    target_name,
                    param1,
                    param2,
                })
            }
            other => Ok(Self::Unknown {
                sub_cmd: other,
                payload: reader.read_bytes(reader.remaining())?.to_vec(),
            }),
        }
    }
}

/// Mail subsystem S2C (`0xa6`, `VariableU32AtOffset1`; `z_unpacked.exe 0x004ed9d0..0x004edb58`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cMailOperation {
    /// `sub 1` (`0x4edaee -> 0x455930`, exact 50 B): `char[32]` recipient, `u32` result, `u32` guid_lo, `u32` guid_hi.
    SendResult {
        recipient: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// `sub 2` (`0x4eda5a -> 0x455900`, `>= 6` B): lossless raw body payload (`+0x06..`).
    MailBodyRaw { payload: Vec<u8> },
    /// `sub 3` (`0x4eda11 -> 0x455b40`, `>= 10` B): lossless raw list payload (`+0x06..`; starts with `u32` + string).
    MailListRaw { payload: Vec<u8> },
    /// `sub 5` (`0x4eda2d -> 0x455ba0`, `>= 7` B): NUL-terminated TCVN3 sender name at `+0x06..`.
    NewMailAnnounce { sender: String },
    /// `sub 8` (`0x4eda76 -> 0x455f20`, exact 50 B): `char[32]` item_or_sender, `u32` result, `u32` guid_lo, `u32` guid_hi.
    TakeOutAttachmentResult {
        item_or_sender: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// `sub 10` (`0x4edab2 -> 0x4560a0`, exact 50 B): `char[32]` info, `u32` result, `u32` guid_lo, `u32` guid_hi.
    DeleteMailResult {
        info: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// C2S-only subs `4, 6, 7, 9` or out-of-range subs jumping to `0x4edb2a` no-op.
    NoOp { sub_cmd: u8, payload: Vec<u8> },
}

impl S2cMailOperation {
    pub const OPCODE: u8 = S2cOpcode::MailOperation as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 4096;
    pub const RESULT_PACKET_SIZE: usize = 50;

    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::SendResult { .. } => 1,
            Self::MailBodyRaw { .. } => 2,
            Self::MailListRaw { .. } => 3,
            Self::NewMailAnnounce { .. } => 5,
            Self::TakeOutAttachmentResult { .. } => 8,
            Self::DeleteMailResult { .. } => 10,
            Self::NoOp { sub_cmd, .. } => *sub_cmd,
        }
    }

    fn write_result_50(
        writer: &mut PacketWriter,
        sub_cmd: u8,
        text: &str,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    ) {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le((Self::RESULT_PACKET_SIZE - 1) as u32);
        writer.write_u8(sub_cmd);
        writer.write_fixed_tcvn3_str(text, 32);
        writer.write_u32_le(result);
        writer.write_u32_le(mail_guid_lo);
        writer.write_u32_le(mail_guid_hi);
    }
}

impl GamePacket for S2cMailOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMailOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SendResult {
                recipient,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                recipient,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::TakeOutAttachmentResult {
                item_or_sender,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                item_or_sender,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::DeleteMailResult {
                info,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                info,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::MailBodyRaw { payload } | Self::NoOp { payload, .. } => {
                let total_len = Self::MIN_SIZE + payload.len();
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_bytes(payload);
            }
            Self::MailListRaw { payload } => {
                let total_len = Self::MIN_SIZE + payload.len();
                if total_len < 10 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 10,
                        actual: total_len,
                    });
                }
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_bytes(payload);
            }
            Self::NewMailAnnounce { sender } => {
                let tcvn3_len = jx2_data::utf8_to_tcvn3(sender).len();
                let total_len = Self::MIN_SIZE + tcvn3_len + 1;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_null_terminated_tcvn3_str(sender);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cMailOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            1 | 8 | 10 => {
                if total_len != Self::RESULT_PACKET_SIZE {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: Self::RESULT_PACKET_SIZE,
                        actual: total_len,
                    });
                }
                let name = reader.read_fixed_tcvn3_str(32)?;
                let result = reader.read_u32_le()?;
                let mail_guid_lo = reader.read_u32_le()?;
                let mail_guid_hi = reader.read_u32_le()?;
                Ok(match sub_cmd {
                    1 => Self::SendResult {
                        recipient: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                    8 => Self::TakeOutAttachmentResult {
                        item_or_sender: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                    _ => Self::DeleteMailResult {
                        info: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                })
            }
            2 => Ok(Self::MailBodyRaw {
                payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
            }),
            3 => {
                if total_len < 10 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 10,
                        actual: total_len,
                    });
                }
                Ok(Self::MailListRaw {
                    payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
                })
            }
            5 => {
                if total_len < 7 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 7,
                        actual: total_len,
                    });
                }
                let bytes = reader.read_bytes(total_len - Self::MIN_SIZE)?;
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                Ok(Self::NewMailAnnounce {
                    sender: jx2_data::tcvn3_to_utf8(&bytes[..end]),
                })
            }
            _ => Ok(Self::NoOp {
                sub_cmd,
                payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
            }),
        }
    }
}

/// Activity CDK award claim (`C2S 0x6e`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x0050d3c0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sActCdkGetAward {
    pub param: u32,
}

impl C2sActCdkGetAward {
    pub const OPCODE: u8 = C2sOpcode::ActCdkGetAward as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sActCdkGetAward {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sActCdkGetAward {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sActCdkGetAward {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            param: reader.read_u32_le()?,
        })
    }
}

/// Activation code submission (`C2S 0x6f`, Fixed 33 B). Legacy anchor: `z_unpacked.exe 0x0050d440`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sActiveCode {
    pub code: String,
}

impl C2sActiveCode {
    pub const OPCODE: u8 = C2sOpcode::ActiveCode as u8;
    pub const PACKET_SIZE: usize = 33;
}

impl GamePacket for C2sActiveCode {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sActiveCode {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_tcvn3_str(&self.code, 32);
        Ok(())
    }
}

impl DecodePacket for C2sActiveCode {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            code: reader.read_fixed_tcvn3_str(32)?,
        })
    }
}

#[cfg(test)]
mod tests {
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
