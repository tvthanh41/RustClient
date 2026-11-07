use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;

/// Tọa độ nén và trạng thái hướng/sinh lực của NPC trong JX2 (Packed Bitfield Position)
///
/// Trích xuất từ `VA 0x006495a0` (`S2C_NpcNormalSync`):
/// - `dwPackedMapXAndOffX`: 24-bit `map_x`, 8-bit `off_x >> 10`
/// - `dwPackedMapYLifeDir`: 16-bit `map_y`, 8-bit `life_percent` (0..=100), 8-bit `dir` (0..=63)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PackedNpcPosition {
    pub map_x: u32,
    pub off_x: u32,
    pub map_y: u32,
    pub life_percent: u8,
    pub dir: u8,
}

impl PackedNpcPosition {
    /// Đóng gói `map_x` và `off_x` thành 32-bit `u32`
    #[inline]
    pub fn pack_map_x(&self) -> u32 {
        (self.map_x & 0x00FF_FFFF) | (((self.off_x >> 10) & 0xFF) << 24)
    }

    /// Đóng gói `map_y`, `life_percent` và `dir` thành 32-bit `u32`
    #[inline]
    pub fn pack_map_y_life_dir(&self) -> u32 {
        (self.map_y & 0xFFFF)
            | (((self.life_percent as u32) & 0xFF) << 16)
            | (((self.dir as u32) & 0xFF) << 24)
    }

    /// Giải nén từ 2 trường `u32` của gói tin
    #[inline]
    pub fn unpack(raw_x: u32, raw_y: u32) -> Self {
        let map_x = raw_x & 0x00FF_FFFF;
        let off_x = ((raw_x >> 24) & 0xFF) << 10;
        let map_y = raw_y & 0xFFFF;
        let life_percent = ((raw_y >> 16) & 0xFF) as u8;
        let dir = ((raw_y >> 24) & 0xFF) as u8;
        Self {
            map_x,
            off_x,
            map_y,
            life_percent,
            dir,
        }
    }
}

/// Loại lệnh điều khiển di chuyển / hành động NPC trong JX2
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcCommandKind {
    Stand = 1,
    WalkOrRun = 2,
    DoSkill = 3,
    Jump = 4,
    Sit = 5,
    Hurt = 6,
    Death = 7,
    Attack = 8,
    CastSkill2 = 0x19,
    Ignore = 0x1a,
    Unknown(u8),
}

impl From<u8> for NpcCommandKind {
    #[inline]
    fn from(val: u8) -> Self {
        match val {
            1 => Self::Stand,
            2 => Self::WalkOrRun,
            3 => Self::DoSkill,
            4 => Self::Jump,
            5 => Self::Sit,
            6 => Self::Hurt,
            7 => Self::Death,
            8 => Self::Attack,
            0x19 => Self::CastSkill2,
            0x1a => Self::Ignore,
            other => Self::Unknown(other),
        }
    }
}

impl From<NpcCommandKind> for u8 {
    #[inline]
    fn from(kind: NpcCommandKind) -> Self {
        match kind {
            NpcCommandKind::Stand => 1,
            NpcCommandKind::WalkOrRun => 2,
            NpcCommandKind::DoSkill => 3,
            NpcCommandKind::Jump => 4,
            NpcCommandKind::Sit => 5,
            NpcCommandKind::Hurt => 6,
            NpcCommandKind::Death => 7,
            NpcCommandKind::Attack => 8,
            NpcCommandKind::CastSkill2 => 0x19,
            NpcCommandKind::Ignore => 0x1a,
            NpcCommandKind::Unknown(other) => other,
        }
    }
}

/// Gói tin `C2S_NpcCommandSync` (`0x23`, 26 bytes).
///
/// Lệnh di chuyển hoặc thi triển kỹ năng do Client gửi lên Server.
///
/// `g_nProtocolSize[0x23] = -1` (đọc từ tiến trình `SO2GameSvrD` đang chạy), nên Server
/// xác thực độ dài bằng `u16 wLength` tại `+0x01` (`total_len - 1`), không dùng fixed size.
/// Ghidra 12.1.4 (`FUN_00663bd4`) đọc `cmd_kind` tại `+0x05`, các tham số tại
/// `+0x06`, `+0x0a`, `+0x0e`, `+0x12`, `+0x16`; **không đọc** 4 byte `+0x01..+0x05`.
///
/// - `+0x00`: `u8 opcode = 0x23`
/// - `+0x01..+0x03`: `u16 wLength` (`total_len - 1`)
/// - `+0x03..+0x05`: `u16 reserved`
/// - `+0x05`: `u8 cmd_kind`
/// - `+0x06..+0x0a`: `i32 param_x`
/// - `+0x0a..+0x0e`: `i32 param_y`
/// - `+0x0e..+0x12`: `i32 param_z`
/// - `+0x12..+0x16`: `i32 param4` (dùng khi `cmd_kind == 3`)
/// - `+0x16..+0x1a`: `i32 param5` (dùng khi `cmd_kind == 3`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sNpcCommandSync {
    pub reserved: u16,
    pub cmd_kind: NpcCommandKind,
    pub param_x: i32,
    pub param_y: i32,
    pub param_z: i32,
    pub param4: i32,
    pub param5: i32,
}

impl C2sNpcCommandSync {
    pub const OPCODE: u8 = 0x23;

    /// Kích thước gói đầy đủ mà crate này gửi (wLength = 25).
    pub const PACKET_SIZE: usize = 26;

    /// Tạo gói đầy đủ 26 byte; `reserved` mặc định 0.
    #[inline]
    pub const fn new(
        cmd_kind: NpcCommandKind,
        param_x: i32,
        param_y: i32,
        param_z: i32,
        param4: i32,
        param5: i32,
    ) -> Self {
        Self {
            reserved: 0,
            cmd_kind,
            param_x,
            param_y,
            param_z,
            param4,
            param5,
        }
    }

    /// Giá trị `wLength` tại `+0x01` (`total_len - 1`).
    #[inline]
    pub const fn w_length(&self) -> u16 {
        (Self::PACKET_SIZE - 1) as u16
    }
}

impl GamePacket for C2sNpcCommandSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNpcCommandSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u16_le(self.w_length());
        writer.write_u16_le(self.reserved);
        writer.write_u8(self.cmd_kind.into());
        writer.write_i32_le(self.param_x);
        writer.write_i32_le(self.param_y);
        writer.write_i32_le(self.param_z);
        writer.write_i32_le(self.param4);
        writer.write_i32_le(self.param5);
        Ok(())
    }
}

impl DecodePacket for C2sNpcCommandSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != Self::OPCODE {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: Self::OPCODE as usize,
                actual: opcode as usize,
            });
        }
        let w_length = reader.read_u16_le()?;
        let reserved = reader.read_u16_le()?;
        let cmd_kind = NpcCommandKind::from(reader.read_u8()?);
        let param_x = reader.read_i32_le()?;
        let param_y = reader.read_i32_le()?;
        let param_z = reader.read_i32_le()?;

        // 18 byte = header 6 + 3 i32; 26 byte mới có thêm param4/param5.
        let total_len = w_length as usize + 1;
        let remaining = total_len.saturating_sub(18);
        let (param4, param5) = if remaining >= 8 {
            (reader.read_i32_le()?, reader.read_i32_le()?)
        } else {
            if remaining > 0 {
                let _ = reader.read_bytes(remaining)?;
            }
            (0, 0)
        };

        Ok(Self {
            reserved,
            cmd_kind,
            param_x,
            param_y,
            param_z,
            param4,
            param5,
        })
    }
}

/// Gói tin `C2S_NpcImmedCommandSync` (`0x24`, 18 bytes)
///
/// Lệnh hành động tức thời từ Client lên Server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sNpcImmedCommandSync {
    pub npc_id: u32,
    pub cmd_kind: NpcCommandKind,
    pub param_x: i32,
    pub param_y: i32,
    pub param_z: i32,
}

impl GamePacket for C2sNpcImmedCommandSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x24
    }
}

impl EncodePacket for C2sNpcImmedCommandSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.npc_id);
        writer.write_u8(self.cmd_kind.into());
        writer.write_i32_le(self.param_x);
        writer.write_i32_le(self.param_y);
        writer.write_i32_le(self.param_z);
        Ok(())
    }
}

impl DecodePacket for C2sNpcImmedCommandSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x24 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x24,
                actual: opcode as usize,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let cmd_kind = NpcCommandKind::from(reader.read_u8()?);
        let param_x = reader.read_i32_le()?;
        let param_y = reader.read_i32_le()?;
        let param_z = reader.read_i32_le()?;
        Ok(Self {
            npc_id,
            cmd_kind,
            param_x,
            param_y,
            param_z,
        })
    }
}

/// Gói tin `S2C_NpcCommandSync` (`0x26`, 23 bytes hoặc 31 bytes)
///
/// Server đồng bộ hành động di chuyển hoặc xuất chiêu của NPC / Player đến Client.
/// - Gói 23B (`wLength = 0x16`): Lệnh thường (đi bộ, chạy, đứng).
/// - Gói 31B (`wLength = 0x1e`): Lệnh thi triển kỹ năng (`CmdKind == 3` hoặc `0x19`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcCommandSync {
    pub npc_id: u32,
    pub cmd_kind: NpcCommandKind,
    pub param_x: i32,
    pub param_y: i32,
    pub param_z: i32,
    pub extra: u8,
    pub skill_params: Option<(i32, i32)>,
}

impl GamePacket for S2cNpcCommandSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x26
    }
}

impl EncodePacket for S2cNpcCommandSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        let w_len: u32 = if self.skill_params.is_some() {
            0x1e
        } else {
            0x16
        };
        writer.write_u32_le(w_len);
        writer.write_u32_le(self.npc_id);
        writer.write_u8(self.cmd_kind.into());
        writer.write_i32_le(self.param_x);
        writer.write_i32_le(self.param_y);
        writer.write_i32_le(self.param_z);
        writer.write_u8(self.extra);
        if let Some((p4, p5)) = self.skill_params {
            writer.write_i32_le(p4);
            writer.write_i32_le(p5);
        }
        Ok(())
    }
}

impl DecodePacket for S2cNpcCommandSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x26 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x26,
                actual: opcode as usize,
            });
        }
        let w_len = reader.read_u32_le()?;
        let npc_id = reader.read_u32_le()?;
        let cmd_kind = NpcCommandKind::from(reader.read_u8()?);
        let param_x = reader.read_i32_le()?;
        let param_y = reader.read_i32_le()?;
        let param_z = reader.read_i32_le()?;
        let extra = reader.read_u8()?;

        let skill_params = if w_len >= 0x1e {
            let p4 = reader.read_i32_le()?;
            let p5 = reader.read_i32_le()?;
            Some((p4, p5))
        } else {
            None
        };

        Ok(Self {
            npc_id,
            cmd_kind,
            param_x,
            param_y,
            param_z,
            extra,
            skill_params,
        })
    }
}

/// Gói tin `S2C_NpcMinSync` (`0x6d`, 9 bytes)
///
/// Gói đồng bộ tối giản trạng thái NPC (ID và trường nén máu/hướng/trạng thái).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcMinSync {
    pub npc_id: u32,
    pub packed_life_dir_state: u32,
}

impl GamePacket for S2cNpcMinSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x6d
    }
}

impl EncodePacket for S2cNpcMinSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.npc_id);
        writer.write_u32_le(self.packed_life_dir_state);
        Ok(())
    }
}

impl DecodePacket for S2cNpcMinSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x6d {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x6d,
                actual: opcode as usize,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let packed_life_dir_state = reader.read_u32_le()?;
        Ok(Self {
            npc_id,
            packed_life_dir_state,
        })
    }
}

/// Gói tin `S2C_NpcMedSync` (`0x7e`, 21 bytes)
///
/// Gói đồng bộ vị trí và trạng thái trung bình của NPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcMedSync {
    pub npc_id: u32,
    pub packed_map_x: u32,
    pub packed_map_y_life: u32,
    pub state_flags: [u8; 8],
}

impl GamePacket for S2cNpcMedSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x7e
    }
}

impl EncodePacket for S2cNpcMedSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.npc_id);
        writer.write_u32_le(self.packed_map_x);
        writer.write_u32_le(self.packed_map_y_life);
        writer.write_fixed_array(self.state_flags);
        Ok(())
    }
}

impl DecodePacket for S2cNpcMedSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x7e {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x7e,
                actual: opcode as usize,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let packed_map_x = reader.read_u32_le()?;
        let packed_map_y_life = reader.read_u32_le()?;
        let state_flags = reader.read_fixed_array::<8>()?;
        Ok(Self {
            npc_id,
            packed_map_x,
            packed_map_y_life,
            state_flags,
        })
    }
}

/// Gói tin `S2C_NpcSecondarySync` (`0x27`, 23 bytes)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcSecondarySync {
    pub npc_id: u32,
    pub payload: [u8; 18],
}

impl GamePacket for S2cNpcSecondarySync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x27
    }
}

impl EncodePacket for S2cNpcSecondarySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.npc_id);
        writer.write_fixed_array(self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cNpcSecondarySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x27 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x27,
                actual: opcode as usize,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let payload = reader.read_fixed_array::<18>()?;
        Ok(Self { npc_id, payload })
    }
}

/// Gói tin `S2C_NpcSyncWithoutPos` (`0x40`, 25 bytes)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcSyncWithoutPos {
    pub npc_id: u32,
    pub payload: [u8; 20],
}

impl GamePacket for S2cNpcSyncWithoutPos {
    #[inline]
    fn opcode(&self) -> u8 {
        0x40
    }
}

impl EncodePacket for S2cNpcSyncWithoutPos {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.npc_id);
        writer.write_fixed_array(self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cNpcSyncWithoutPos {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x40 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x40,
                actual: opcode as usize,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let payload = reader.read_fixed_array::<20>()?;
        Ok(Self { npc_id, payload })
    }
}

/// Gói tin `S2C_NpcNormalSync` (`0x24`, 300 + name_len bytes)
///
/// Đồng bộ đầy đủ thông tin xuất hiện của NPC hoặc người chơi khác trong tầm nhìn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcNormalSync {
    pub npc_id: u32,
    pub position: PackedNpcPosition,
    pub state_flags: u64,
    pub camp_and_flag: u8,
    pub appearance_data: [u8; 241],
    pub title: String,
    pub name: String,
}

impl GamePacket for S2cNpcNormalSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x24
    }
}

impl EncodePacket for S2cNpcNormalSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        let mut name_bytes = jx2_data::utf8_to_tcvn3(&self.name);
        name_bytes.push(0); // SO2GameSvrD @ 0x006496e3: wLength = 299 + strlen; total_len = 300 + strlen
        let total_len = 299 + name_bytes.len();
        let w_len = (total_len - 1) as u16;
        writer.write_u16_le(w_len);
        writer.write_fixed_array([0u8; 2]); // padding
        writer.write_u32_le(self.npc_id);
        writer.write_u32_le(self.position.pack_map_x());
        writer.write_u32_le(self.position.pack_map_y_life_dir());
        writer.write_u64_le(self.state_flags);
        writer.write_u8(self.camp_and_flag);
        writer.write_fixed_array(self.appearance_data);
        writer.write_fixed_tcvn3_str(&self.title, 32);
        writer.write_bytes(&name_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cNpcNormalSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x24 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x24,
                actual: opcode as usize,
            });
        }
        let w_len = reader.read_u16_le()? as usize;
        let total_len = w_len + 1;
        if total_len < 300 {
            return Err(ProtocolError::LengthMismatch {
                opcode: 0x24,
                expected: 300,
                actual: total_len,
            });
        }
        let _padding = reader.read_fixed_array::<2>()?;
        let npc_id = reader.read_u32_le()?;
        let raw_x = reader.read_u32_le()?;
        let raw_y = reader.read_u32_le()?;
        let position = PackedNpcPosition::unpack(raw_x, raw_y);
        let state_flags = reader.read_u64_le()?;
        let camp_and_flag = reader.read_u8()?;
        let appearance_data = reader.read_fixed_array::<241>()?;
        let title = reader.read_fixed_tcvn3_str(32)?;
        let name_bytes_len = total_len - 299;
        let raw_name = reader.read_bytes(name_bytes_len)?;
        let trimmed_name = if let Some((&0, rest)) = raw_name.split_last() {
            rest
        } else {
            raw_name
        };
        let name = jx2_data::tcvn3_to_utf8(trimmed_name);

        Ok(Self {
            npc_id,
            position,
            state_flags,
            camp_and_flag,
            appearance_data,
            title,
            name,
        })
    }
}
