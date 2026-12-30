use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::S2cOpcode;

use super::{read_nul_tcvn3_list, read_nul_tcvn3_str, write_nul_tcvn3_list};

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
