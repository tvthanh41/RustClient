use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

use super::{expect_exact_payload_len, read_nul_tcvn3_str};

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
