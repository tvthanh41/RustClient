use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};
use crate::social::C2sNotify;

fn read_s2c_fixed_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    expected_total_size: usize,
) -> Result<(), ProtocolError> {
    let actual_len = reader.remaining();
    let op = reader.read_u8()?;
    if op != expected_opcode {
        return Err(ProtocolError::UnknownS2cOpcode(op));
    }
    if actual_len != expected_total_size {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: expected_total_size,
            actual: actual_len,
        });
    }
    Ok(())
}

/// Packed NPC world coordinates, life percentage, facing direction, and flag bit 30.
///
/// Verified from `SO2GameSvrD_unpacked.bin` (`VA 0x006493ac`, `0x0064971a`) and `z_unpacked.exe`
/// (`VA 0x004e3122`, `0x004e4800`):
/// - `dw1 = (mps_x & 0x00FF_FFFF) | ((mps_y & 0xFF) << 24)`
/// - `dw2 = ((mps_y >> 8) & 0xFFFF) | ((life_percent & 0xFF) << 16) | ((dir & 0x3F) << 24) | ((flag_bit30 & 1) << 30)`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PackedNpcPosition {
    /// 24-bit world pixel X coordinate (`mps_x & 0x00FF_FFFF`).
    pub mps_x: u32,
    /// 24-bit world pixel Y coordinate (`mps_y & 0x00FF_FFFF`).
    pub mps_y: u32,
    /// Life percentage (`0..=100` in standard spawns; kept raw in codec).
    pub life_percent: u8,
    /// Facing direction in `0..=63` (`64`-direction system, masked to `0x3F`).
    pub dir: u8,
    /// Bit 30 of `dw2`; preserved cleanly on wire without semantic interpretation in FEAT-11.
    pub flag_bit30: bool,
}

impl PackedNpcPosition {
    /// Packs the logical fields into the `(dw1, dw2)` wire pair.
    #[inline]
    pub const fn pack(&self) -> (u32, u32) {
        let dw1 = (self.mps_x & 0x00FF_FFFF) | ((self.mps_y & 0xFF) << 24);
        let dw2 = ((self.mps_y >> 8) & 0xFFFF)
            | ((self.life_percent as u32) << 16)
            | (((self.dir as u32) & 0x3F) << 24)
            | ((if self.flag_bit30 { 1 } else { 0 }) << 30);
        (dw1, dw2)
    }

    /// Unpacks `(mps_x, mps_y, life_percent, dir, flag_bit30)` from wire words `(dw1, dw2)`.
    #[inline]
    pub const fn unpack(dw1: u32, dw2: u32) -> Self {
        let mps_x = dw1 & 0x00FF_FFFF;
        let mps_y = ((dw2 & 0xFFFF) << 8) | ((dw1 >> 24) & 0xFF);
        let life_percent = ((dw2 >> 16) & 0xFF) as u8;
        let dir = ((dw2 >> 24) & 0x3F) as u8;
        let flag_bit30 = ((dw2 >> 30) & 1) != 0;
        Self {
            mps_x,
            mps_y,
            life_percent,
            dir,
            flag_bit30,
        }
    }

    #[inline]
    pub fn encode_to(&self, writer: &mut PacketWriter) {
        let (dw1, dw2) = self.pack();
        writer.write_u32_le(dw1);
        writer.write_u32_le(dw2);
    }

    #[inline]
    pub fn decode_from(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let dw1 = reader.read_u32_le()?;
        let dw2 = reader.read_u32_le()?;
        Ok(Self::unpack(dw1, dw2))
    }
}

/// `SendCommand` command ids used by both `C2S_NpcCommandSync` and `S2C_NpcCommandSync`.
///
/// The numeric values are the client dispatch ids verified from `z_unpacked.exe`
/// (`FUN_0049ebd0` pre-checks and the `switch` at `VA 0x0049f6b0`); each variant maps to the
/// `NpcDoing` state set by its handler (see `WorldSyncHandler::doing_from_command_id`).
/// Verified state mapping (`TASK-11-06-29`): ids `5/6/7/8/9/10/11` dispatch
/// Walk(`2`)/Run(`3`)/Jump(`4`)/Death(`5`)/Corpse(`6`)/Hurt(`9`)/Knockdown(`10`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcCommandKind {
    /// `1` -> `SetDoing(0)` (`FUN_004a25f0`).
    Idle = 1,
    /// `2` -> move-to command carrying MPS targets (`FUN_004a2650`).
    MoveTo = 2,
    /// `3` -> attack/skill initiation handler, `SetDoing(7)` (`FUN_004a2f00` -> `0x004a3d00`).
    Attack = 3,
    /// `4` -> target selection; no doing transition (`FUN_004a2960`).
    Target = 4,
    /// `5` -> walk animation, `SetDoing(2)` (`FUN_004a5720`).
    Walk = 5,
    /// `6` -> run animation, `SetDoing(3)` (`FUN_004a5790`).
    Run = 6,
    /// `7` -> jump, `SetDoing(4)` (`FUN_004a57e0`).
    Jump = 7,
    /// `8` -> death animation: `SetDoing(5)`, `0x36` frames, life = 1 (`FUN_004a2a60`).
    /// Used by both `0x26` cmd 8 and `0x2a` (local player).
    Death = 8,
    /// `9` -> corpse / post-death wait state, `SetDoing(6)` (`FUN_004a3f30`).
    /// Only command accepted while `m_Doing == 5` (`CanChangeDoing` `0x0049ee3f..0x0049ee4c`).
    Corpse = 9,
    /// `10` -> hurt stagger, `SetDoing(9)` (`FUN_004a3ff0`).
    Hurt = 10,
    /// `11` -> knockdown, `SetDoing(10)` with `0x36` frames (`FUN_004a4040`); transitions
    /// through `SetDoing(11)` (`GetUp`, `0x1b` frames) upon completion.
    Knockdown = 11,
    /// `0x0e` -> special skill, `SetDoing(13)` (`FUN_004a40f0`).
    SpecialSkill = 0x0e,
    /// `0x19` -> second attack form, `SetDoing(7)` (`FUN_004a2f00`).
    Attack2 = 0x19,
    Ignore = 0x1a,
    Unknown(u8),
}

impl From<u8> for NpcCommandKind {
    #[inline]
    fn from(val: u8) -> Self {
        match val {
            1 => Self::Idle,
            2 => Self::MoveTo,
            3 => Self::Attack,
            4 => Self::Target,
            5 => Self::Walk,
            6 => Self::Run,
            7 => Self::Jump,
            8 => Self::Death,
            9 => Self::Corpse,
            10 => Self::Hurt,
            11 => Self::Knockdown,
            0x0e => Self::SpecialSkill,
            0x19 => Self::Attack2,
            0x1a => Self::Ignore,
            other => Self::Unknown(other),
        }
    }
}

impl From<NpcCommandKind> for u8 {
    #[inline]
    fn from(kind: NpcCommandKind) -> Self {
        match kind {
            NpcCommandKind::Idle => 1,
            NpcCommandKind::MoveTo => 2,
            NpcCommandKind::Attack => 3,
            NpcCommandKind::Target => 4,
            NpcCommandKind::Walk => 5,
            NpcCommandKind::Run => 6,
            NpcCommandKind::Jump => 7,
            NpcCommandKind::Death => 8,
            NpcCommandKind::Corpse => 9,
            NpcCommandKind::Hurt => 10,
            NpcCommandKind::Knockdown => 11,
            NpcCommandKind::SpecialSkill => 0x0e,
            NpcCommandKind::Attack2 => 0x19,
            NpcCommandKind::Ignore => 0x1a,
            NpcCommandKind::Unknown(other) => other,
        }
    }
}

/// Target specification for queued attack commands (`C2S_NpcCommandSync` / `S2C_NpcCommandSync`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireAttackTarget {
    /// Target an NPC or entity by its stable ID (`param_x == -1`, `param_y = id as i32`).
    EntityId(u32),
    /// Target a world MPS coordinate (`param_x = x`, `param_y = y`).
    GroundMps { x: i32, y: i32 },
    /// Target a cursor/missile token (`param_x == -2`, `param_y = token`).
    CursorToken(i32),
}

/// Decoded queued attack command from `C2sNpcCommandSync` (`0x23`) or `S2cNpcCommandSync` (`0x26`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedAttackCommand {
    pub cmd_kind: NpcCommandKind,
    pub skill_id: u16,
    pub skill_level: u8,
    pub target: WireAttackTarget,
    pub param4: i32,
    pub param5: i32,
}

#[inline]
const fn decode_attack_target(param_x: i32, param_y: i32) -> WireAttackTarget {
    match param_x {
        -1 => WireAttackTarget::EntityId(param_y as u32),
        -2 => WireAttackTarget::CursorToken(param_y),
        x => WireAttackTarget::GroundMps { x, y: param_y },
    }
}

/// `C2S_NpcCommandSync` (`0x23`, 18 bytes for non-`Attack` / `wLength = 17`, or 26 bytes for `Attack` / `wLength = 25`).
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

    /// Wire size in bytes for `Attack` / maximum packet size (`wLength = 25`).
    pub const PACKET_SIZE: usize = 26;

    /// Wire size in bytes for non-`Attack` commands (`wLength = 17`, `VA 0x00507956`).
    pub const SHORT_PACKET_SIZE: usize = 18;

    /// Creates a `C2sNpcCommandSync` (`18` bytes on the wire for non-`Attack`, `26` bytes for `Attack`); `reserved` defaults to `0`.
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

    /// Wire `wLength` at `+0x01` (`17` for 18-byte non-`Attack` commands; `25` for 26-byte `Attack`,
    /// verified in `z_unpacked.exe` `VA 0x0050794a`/`0x00507956` and `SO2GameSvrD` `VA 0x00663bd4`).
    #[inline]
    pub const fn w_length(&self) -> u16 {
        if matches!(self.cmd_kind, NpcCommandKind::Attack) {
            (Self::PACKET_SIZE - 1) as u16
        } else {
            (Self::SHORT_PACKET_SIZE - 1) as u16
        }
    }

    /// Total encoded wire length in bytes (`18` for non-`Attack`, `26` for `Attack`).
    #[inline]
    pub const fn wire_size(&self) -> usize {
        if matches!(self.cmd_kind, NpcCommandKind::Attack) {
            Self::PACKET_SIZE
        } else {
            Self::SHORT_PACKET_SIZE
        }
    }

    /// Builds an NPC talk interaction command (`cmd = 4`, `18` bytes). Legacy anchor: `0x00507938`.
    #[must_use]
    pub const fn talk(npc_dw_id: u32) -> Self {
        Self::new(NpcCommandKind::Target, npc_dw_id as i32, 0, 0, 0, 0)
    }

    /// Builds the queued attack form of the existing NPC command packet. Legacy anchor: `0x005078d0`.
    #[must_use]
    pub const fn attack(
        skill_id: u16,
        skill_level: u8,
        target: WireAttackTarget,
        param4: i32,
        param5: i32,
    ) -> Self {
        let (param_x, param_y) = match target {
            WireAttackTarget::EntityId(id) => (-1, id as i32),
            WireAttackTarget::CursorToken(tok) => (-2, tok),
            WireAttackTarget::GroundMps { x, y } => (x, y),
        };
        let param_z = ((skill_level as i32) << 16) | (skill_id as i32);
        Self::new(
            NpcCommandKind::Attack,
            param_x,
            param_y,
            param_z,
            param4,
            param5,
        )
    }

    /// Decodes a queued `Attack` (`0x03`) command into typed skill, level, target, and tail parameters.
    #[must_use]
    pub const fn decode_attack(&self) -> Option<DecodedAttackCommand> {
        if !matches!(self.cmd_kind, NpcCommandKind::Attack) {
            return None;
        }
        let raw_z = self.param_z as u32;
        Some(DecodedAttackCommand {
            cmd_kind: self.cmd_kind,
            skill_id: (raw_z & 0xFFFF) as u16,
            skill_level: ((raw_z >> 16) & 0xFF) as u8,
            target: decode_attack_target(self.param_x, self.param_y),
            param4: self.param4,
            param5: self.param5,
        })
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
        if matches!(self.cmd_kind, NpcCommandKind::Attack) {
            writer.write_i32_le(self.param4);
            writer.write_i32_le(self.param5);
        }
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

impl S2cNpcCommandSync {
    /// Decodes `Attack` (`0x03`), `Attack2` (`0x19`), and local `Walk` (`0x05`, `param_x == -1`,
    /// level in bits `24..31` at `0x0049eced`).
    #[must_use]
    pub const fn decode_attack(&self) -> Option<DecodedAttackCommand> {
        let raw_z = self.param_z as u32;
        let skill_level = match self.cmd_kind {
            NpcCommandKind::Attack | NpcCommandKind::Attack2 => ((raw_z >> 16) & 0xFF) as u8,
            NpcCommandKind::Walk if self.param_x == -1 => ((raw_z >> 24) & 0xFF) as u8,
            _ => return None,
        };
        let (param4, param5) = match self.skill_params {
            Some((p4, p5)) => (p4, p5),
            None => (0, 0),
        };
        Some(DecodedAttackCommand {
            cmd_kind: self.cmd_kind,
            skill_id: (raw_z & 0xFFFF) as u16,
            skill_level,
            target: decode_attack_target(self.param_x, self.param_y),
            param4,
            param5,
        })
    }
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

/// `S2C_SyncWorld` (`0x22`, fixed 14 bytes).
///
/// Verified from `z_unpacked.exe` (`VA 0x004e2830`): switches active subworld/map, triggers
/// `3x3` region recentering, and updates weather state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSyncWorld {
    pub subworld_id: u32,
    pub region_id: u32,
    pub weather: u8,
    pub reserved: [u8; 4],
}

impl S2cSyncWorld {
    pub const OPCODE: u8 = S2cOpcode::SyncWorld as u8;
    pub const PACKET_SIZE: usize = 14;
}

impl GamePacket for S2cSyncWorld {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSyncWorld {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.subworld_id);
        writer.write_u32_le(self.region_id);
        writer.write_u8(self.weather);
        writer.write_fixed_array(self.reserved);
        Ok(())
    }
}

impl DecodePacket for S2cSyncWorld {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            subworld_id: reader.read_u32_le()?,
            region_id: reader.read_u32_le()?,
            weather: reader.read_u8()?,
            reserved: reader.read_fixed_array::<4>()?,
        })
    }
}

/// Flag bitfields unpacked from `S2C_NpcMinSync` (`0x6d`).
///
/// Verified from `z_unpacked.exe` (`VA 0x004e42bc..0x004e4346`). All bits `14..=30` are preserved.
///
/// # Bit-20 overlap invariant
/// In `z_unpacked.exe`, `flag2` reads `(packed >> 19) & 0x3` (bits `19..=20`) while `camp_raw`
/// reads `(packed >> 20) & 0xFF` (bits `20..=27`). Because bit 20 participates in both views,
/// a valid round-trippable struct must satisfy:
/// - `((self.flag2 >> 1) & 1) == (self.camp_raw & 1)`
/// - `self.flag2 <= 3` and `self.value3 <= 7`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NpcMinFlags {
    pub bit14: bool,
    pub bit15: bool,
    pub value3: u8,
    pub flag2: u8,
    pub camp_raw: u8,
    pub bit28: bool,
    pub bit29: bool,
    pub bit30: bool,
}

impl NpcMinFlags {
    /// Returns `true` when `value3`, `flag2`, and bit-20 agreement between `flag2` and `camp_raw`
    /// allow bijective round-tripping through `pack_word` / `unpack_word`.
    #[inline]
    pub const fn is_consistent(self) -> bool {
        self.value3 <= 7 && self.flag2 <= 3 && ((self.flag2 >> 1) & 1) == (self.camp_raw & 1)
    }

    #[inline]
    const fn pack_word_unchecked(self, life_percent: u8, dir: u8) -> u32 {
        (life_percent as u32)
            | (((dir as u32) & 0x3F) << 8)
            | ((if self.bit14 { 1 } else { 0 }) << 14)
            | ((if self.bit15 { 1 } else { 0 }) << 15)
            | (((self.value3 as u32) & 0x7) << 16)
            | (((self.flag2 as u32) & 0x3) << 19)
            | ((self.camp_raw as u32) << 20)
            | ((if self.bit28 { 1 } else { 0 }) << 28)
            | ((if self.bit29 { 1 } else { 0 }) << 29)
            | ((if self.bit30 { 1 } else { 0 }) << 30)
    }

    /// Validates bit-width and bit-20 overlap invariants before packing into the 32-bit `0x6d` word.
    pub fn try_pack_word(self, life_percent: u8, dir: u8) -> Result<u32, ProtocolError> {
        if !self.is_consistent() {
            return Err(ProtocolError::InvalidField(
                "NpcMinFlags bit-20 overlap or bit-width invariant violated",
            ));
        }
        Ok(self.pack_word_unchecked(life_percent, dir))
    }

    /// Packs `life_percent`, `dir`, and `flags` into the 32-bit `0x6d` payload word.
    ///
    /// Asserts [`Self::is_consistent`] in debug builds; prefer [`Self::try_pack_word`] in
    /// fallible paths so conflicting `flag2` / `camp_raw` inputs never silently corrupt bit 20.
    #[inline]
    pub const fn pack_word(self, life_percent: u8, dir: u8) -> u32 {
        debug_assert!(
            self.is_consistent(),
            "NpcMinFlags::pack_word requires ((flag2 >> 1) & 1) == (camp_raw & 1), flag2 <= 3, value3 <= 7"
        );
        self.pack_word_unchecked(life_percent, dir)
    }

    /// Unpacks `(life_percent, dir, flags)` from the 32-bit `0x6d` payload word.
    #[inline]
    pub const fn unpack_word(packed: u32) -> (u8, u8, Self) {
        let life_percent = (packed & 0xFF) as u8;
        let dir = ((packed >> 8) & 0x3F) as u8;
        let flags = Self {
            bit14: ((packed >> 14) & 1) != 0,
            bit15: ((packed >> 15) & 1) != 0,
            value3: ((packed >> 16) & 0x7) as u8,
            flag2: ((packed >> 19) & 0x3) as u8,
            camp_raw: ((packed >> 20) & 0xFF) as u8,
            bit28: ((packed >> 28) & 1) != 0,
            bit29: ((packed >> 29) & 1) != 0,
            bit30: ((packed >> 30) & 1) != 0,
        };
        (life_percent, dir, flags)
    }
}

/// `S2C_NpcMinSync` (`0x6d`, fixed 9 bytes) — state-only update, carries no position.
///
/// Verified from `z_unpacked.exe` (`VA 0x004e4270`). Updates life percentage, direction, and
/// state flags for an existing entity without modifying world coordinates or triggering interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcMinSync {
    pub id: u32,
    pub life_percent: u8,
    pub dir: u8,
    pub flags: NpcMinFlags,
}

impl S2cNpcMinSync {
    pub const OPCODE: u8 = S2cOpcode::NpcMinSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cNpcMinSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcMinSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let packed = self.flags.try_pack_word(self.life_percent, self.dir)?;
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_u32_le(packed);
        Ok(())
    }
}

impl DecodePacket for S2cNpcMinSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let id = reader.read_u32_le()?;
        let packed = reader.read_u32_le()?;
        let (life_percent, dir, flags) = NpcMinFlags::unpack_word(packed);
        Ok(Self {
            id,
            life_percent,
            dir,
            flags,
        })
    }
}

/// `S2C_NpcPosMinSync` (`0x25`, fixed 17 bytes).
///
/// Verified from `SO2GameSvrD_unpacked.bin` (`VA 0x00649704`) and `z_unpacked.exe` (`VA 0x004e47b0`).
/// Drives position interpolation/snapping (`dw1`/`dw2`), life/dir, camp, and hint flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcPosMinSync {
    pub id: u32,
    pub position: PackedNpcPosition,
    pub flags1: u16,
    pub flags2: u16,
}

impl S2cNpcPosMinSync {
    pub const OPCODE: u8 = S2cOpcode::NpcPosMinSync as u8;
    pub const PACKET_SIZE: usize = 17;
}

impl GamePacket for S2cNpcPosMinSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcPosMinSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        self.position.encode_to(writer);
        writer.write_u16_le(self.flags1);
        writer.write_u16_le(self.flags2);
        Ok(())
    }
}

impl DecodePacket for S2cNpcPosMinSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            id: reader.read_u32_le()?,
            position: PackedNpcPosition::decode_from(reader)?,
            flags1: reader.read_u16_le()?,
            flags2: reader.read_u16_le()?,
        })
    }
}

/// `S2C_NpcMedSync` (`0x7e`, fixed 21 bytes).
///
/// Verified from `z_unpacked.exe` (`VA 0x004e5640`): updates position, life percentage, facing
/// direction, or spawns a provisional entity alongside skill/auxiliary parameters:
/// - `+0x05..+0x09`: `(mps_x & 0x00FF_FFFF) | ((life_percent as u32) << 24)` (`0x4e56a3..0x4e56b4 -> 0x514520(2, life)`)
/// - `+0x09..+0x0d`: `(mps_y & 0x00FF_FFFF) | ((dir as u32) << 24)` (`0x4e56b8..0x4e56c1 -> 0x48fa90(dir)`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcMedSync {
    pub id: u32,
    /// 24-bit world pixel X coordinate (`+0x05` bits `0..=23`).
    pub mps_x: u32,
    /// Life percentage (`+0x05` bits `24..=31`).
    pub life_percent: u8,
    /// 24-bit world pixel Y coordinate (`+0x09` bits `0..=23`).
    pub mps_y: u32,
    /// Facing direction (`+0x09` bits `24..=31`).
    pub dir: u8,
    pub related_id: u32,
    pub word_param: u16,
    pub byte_param1: u8,
    pub byte_param2: u8,
}

impl S2cNpcMedSync {
    pub const OPCODE: u8 = S2cOpcode::NpcMedSync as u8;
    pub const PACKET_SIZE: usize = 21;
}

impl GamePacket for S2cNpcMedSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcMedSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_u32_le((self.mps_x & 0x00FF_FFFF) | ((self.life_percent as u32) << 24));
        writer.write_u32_le((self.mps_y & 0x00FF_FFFF) | ((self.dir as u32) << 24));
        writer.write_u32_le(self.related_id);
        writer.write_u16_le(self.word_param);
        writer.write_u8(self.byte_param1);
        writer.write_u8(self.byte_param2);
        Ok(())
    }
}

impl DecodePacket for S2cNpcMedSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let id = reader.read_u32_le()?;
        let dw_x = reader.read_u32_le()?;
        let dw_y = reader.read_u32_le()?;
        Ok(Self {
            id,
            mps_x: dw_x & 0x00FF_FFFF,
            life_percent: ((dw_x >> 24) & 0xFF) as u8,
            mps_y: dw_y & 0x00FF_FFFF,
            dir: ((dw_y >> 24) & 0xFF) as u8,
            related_id: reader.read_u32_le()?,
            word_param: reader.read_u16_le()?,
            byte_param1: reader.read_u8()?,
            byte_param2: reader.read_u8()?,
        })
    }
}

/// `S2C_NpcSecondarySync` (`0x27`, fixed 23 bytes).
///
/// Verified from `z_unpacked.exe` (`VA 0x004e5270`): the handler reads `id` at `+0x05` (never at
/// `+0x01`), then `cmd_state`, three signed parameters and `flag`.
///
/// `+0x01..+0x04` is **padding, not a header**: the server packer
/// (`SO2GameSvrD_unpacked.bin` `VA 0x00649541..0x00649570`, length `0x17` at `VA 0x00649585`) never
/// writes those bytes and the client handler never reads them, so they are skipped on decode and
/// written as zeros on encode (same policy as `S2cNpcRemoveSync`).
///
/// `cmd_state` is only dispatched for `1..=0x14`; `9` = face-source, `0x0e` = forced move, and
/// `0x17` is **not** a valid state (see `docs/tasks/FEAT-11/RE-FINDINGS.md` §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcSecondarySync {
    pub id: u32,
    pub cmd_state: u8,
    pub param1: i32,
    pub param2: i32,
    pub param3: i32,
    pub flag: u8,
}

impl S2cNpcSecondarySync {
    pub const OPCODE: u8 = S2cOpcode::NpcSecondarySync as u8;
    pub const PACKET_SIZE: usize = 23;
}

impl GamePacket for S2cNpcSecondarySync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcSecondarySync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        // +0x01..+0x04: the server never writes these bytes; emit zeros to keep the 23-byte frame.
        writer.write_fixed_array([0u8; 4]);
        writer.write_u32_le(self.id);
        writer.write_u8(self.cmd_state);
        writer.write_i32_le(self.param1);
        writer.write_i32_le(self.param2);
        writer.write_i32_le(self.param3);
        writer.write_u8(self.flag);
        Ok(())
    }
}

impl DecodePacket for S2cNpcSecondarySync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let _padding = reader.read_fixed_array::<4>()?;
        Ok(Self {
            id: reader.read_u32_le()?,
            cmd_state: reader.read_u8()?,
            param1: reader.read_i32_le()?,
            param2: reader.read_i32_le()?,
            param3: reader.read_i32_le()?,
            flag: reader.read_u8()?,
        })
    }
}

/// `S2C_NpcRemoveSync` (`0x29`, fixed 9 bytes on wire).
///
/// Verified from `z_unpacked.exe` (`g_nProtocolSize[0x29] = 9` at VA `0x008F7630`, handler at
/// `VA 0x004e5300`) and `SO2GameSvrD_unpacked.bin` (`mov ecx, 0x9` at `VA 0x006403fe`/`0x00640c0b`).
/// Handler reads `id` at `+0x01..+0x05`; bytes `+0x05..+0x09` are 4-byte framing padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcRemoveSync {
    pub id: u32,
}

impl S2cNpcRemoveSync {
    pub const OPCODE: u8 = S2cOpcode::NpcRemoveSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cNpcRemoveSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcRemoveSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_fixed_array([0u8; 4]);
        Ok(())
    }
}

impl DecodePacket for S2cNpcRemoveSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let id = reader.read_u32_le()?;
        let _pad = reader.read_fixed_array::<4>()?;
        Ok(Self { id })
    }
}

/// `S2C_NpcDeathSync` (`0x2a`, fixed 9 bytes).
///
/// Verified from `z_unpacked.exe` (`VA 0x004e5480`): transitions target NPC to `DO_DEATH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcDeathSync {
    pub id: u32,
    pub param: u32,
}

impl S2cNpcDeathSync {
    pub const OPCODE: u8 = S2cOpcode::NpcDeathSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cNpcDeathSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcDeathSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for S2cNpcDeathSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            id: reader.read_u32_le()?,
            param: reader.read_u32_le()?,
        })
    }
}

/// `S2C_CustomCampPairSync` (`0x88`, fixed 13 bytes).
///
/// Verified from `z_unpacked.exe` (S2C dispatch slot `+0x220`, handler `VA 0x004ed4a0`,
/// size table `VA 0x008F77AC` = 13): handler reads `+0x01` u32, `+0x05` u32,
/// `+0x09` u32 (signed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cCustomCampPairSync {
    pub key1: u32,
    pub key2: u32,
    pub value: i32,
}

impl S2cCustomCampPairSync {
    pub const OPCODE: u8 = S2cOpcode::CustomCampPairSync as u8;
    pub const PACKET_SIZE: usize = 13;
}

impl GamePacket for S2cCustomCampPairSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cCustomCampPairSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.key1);
        writer.write_u32_le(self.key2);
        writer.write_u32_le(self.value as u32);
        Ok(())
    }
}

impl DecodePacket for S2cCustomCampPairSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            key1: reader.read_u32_le()?,
            key2: reader.read_u32_le()?,
            value: reader.read_u32_le()? as i32,
        })
    }
}

/// `S2C_NpcCustomCampSync` (`0x89`, fixed 9 bytes).
///
/// Verified from `z_unpacked.exe` (S2C dispatch slot `+0x224`, handler `VA 0x004ed4e0`,
/// size table `VA 0x008F77B0` = 9): handler reads `+0x01` u32 entity id,
/// `+0x05` u32 value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcCustomCampSync {
    pub id: u32,
    pub custom_camp: u32,
}

impl S2cNpcCustomCampSync {
    pub const OPCODE: u8 = S2cOpcode::NpcCustomCampSync as u8;
    pub const PACKET_SIZE: usize = 9;
}

impl GamePacket for S2cNpcCustomCampSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcCustomCampSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_u32_le(self.custom_camp);
        Ok(())
    }
}

impl DecodePacket for S2cNpcCustomCampSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            id: reader.read_u32_le()?,
            custom_camp: reader.read_u32_le()?,
        })
    }
}

/// `S2C_NpcTagValueSync` (`0x34`, variable `9 + 4 * pairs.len()` bytes, `u32 wLength` at `+0x01`).
///
/// Verified from `z_unpacked.exe` (`g_nProtocolSize[0x34] = -1` at `VA 0x008f765c`,
/// slot `+0xd0`, handler `0x004eab50 -> 0x005087b0`):
/// - `+0x00`: `u8 opcode = 0x34`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, min `total_len = 9`)
/// - `+0x05..+0x09`: `u32 npc_id` (`dw_id`)
/// - `+0x09..`: `(u16 tag, u16 value)` pairs (`pair_count = (wLength - 8) >> 2` at `0x00508844`)
///
/// Public API for `TASK-11-06-58`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcTagValueSync {
    pub npc_id: u32,
    pub pairs: Vec<(u16, u16)>,
}

impl S2cNpcTagValueSync {
    pub const OPCODE: u8 = S2cOpcode::NpcTagValueSync as u8;
    pub const HEADER_SIZE: usize = 9;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for S2cNpcTagValueSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcTagValueSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let total_len = self
            .pairs
            .len()
            .checked_mul(4)
            .and_then(|n| Self::HEADER_SIZE.checked_add(n))
            .ok_or(ProtocolError::PacketTooLarge {
                actual: usize::MAX,
                max: Self::MAX_PACKET_SIZE,
            })?;
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u32_le(self.npc_id);
        for &(tag, value) in &self.pairs {
            writer.write_u16_le(tag);
            writer.write_u16_le(value);
        }
        Ok(())
    }
}

impl DecodePacket for S2cNpcTagValueSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::HEADER_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let tail_len = total_len - Self::HEADER_SIZE;
        if tail_len % 4 != 0 {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::HEADER_SIZE + (tail_len / 4) * 4,
                actual: total_len,
            });
        }
        let npc_id = reader.read_u32_le()?;
        let pair_count = tail_len / 4;
        let mut pairs = Vec::with_capacity(pair_count);
        for _ in 0..pair_count {
            let tag = reader.read_u16_le()?;
            let value = reader.read_u16_le()?;
            pairs.push((tag, value));
        }
        Ok(Self { npc_id, pairs })
    }
}

/// `S2C_NpcTongSync` (`0x65`, fixed 78 bytes / `0x4e`).
///
/// Verified from `z_unpacked.exe` (`g_nProtocolSize[0x65] = 78` at `VA 0x008f7720`,
/// slot `+0x194`, handler `0x004eb930`):
/// - `+0x00`: `u8 opcode = 0x65`
/// - `+0x01..+0x05`: `u32 npc_id` (`dw_id`, `0x004eb946`)
/// - `+0x05..+0x09`: `u32 tong_figure` (`KNpc+0x25c`, `0x004eb9e1`)
/// - `+0x09..+0x0d`: `u32 tong_name_id` (`KNpc+0x264`, `0x004eb971`)
/// - `+0x0d`: `u8 tong_flag` (`KNpc+0x260`, `0x004eb9f0`)
/// - `+0x0e..+0x2e`: `tong_name` (32B NUL-terminated TCVN3, `KNpc+0x214`, `0x004eb97a`)
/// - `+0x2e..+0x4e`: `tong_title` (32B NUL-terminated TCVN3, `KNpc+0x238`, `0x004eb9ab`)
///
/// Public API for `TASK-11-06-58`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct S2cNpcTongSync {
    pub npc_id: u32,
    pub tong_figure: u32,
    pub tong_name_id: u32,
    pub tong_flag: u8,
    pub tong_name: String,
    pub tong_title: String,
}

impl S2cNpcTongSync {
    pub const OPCODE: u8 = S2cOpcode::NpcTongSync as u8;
    pub const PACKET_SIZE: usize = 78;
}

impl GamePacket for S2cNpcTongSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcTongSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.npc_id);
        writer.write_u32_le(self.tong_figure);
        writer.write_u32_le(self.tong_name_id);
        writer.write_u8(self.tong_flag);
        writer.write_fixed_tcvn3_str(&self.tong_name, 32);
        writer.write_fixed_tcvn3_str(&self.tong_title, 32);
        Ok(())
    }
}

impl DecodePacket for S2cNpcTongSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            npc_id: reader.read_u32_le()?,
            tong_figure: reader.read_u32_le()?,
            tong_name_id: reader.read_u32_le()?,
            tong_flag: reader.read_u8()?,
            tong_name: reader.read_fixed_tcvn3_str(32)?,
            tong_title: reader.read_fixed_tcvn3_str(32)?,
        })
    }
}

/// `S2C_NpcSyncWithoutPos` (`0x40`, fixed 25 bytes).
///
/// Cross-verified from `SO2GameSvrD_unpacked.bin` (`VA 0x0064ac06`) and `z_unpacked.exe`
/// (`VA 0x004e54ff..0x004e5540`): uses per-axis 24-bit coordinates rather than `PackedNpcPosition`:
/// - `+0x01`: `u32 id`
/// - `+0x05`: `u32 npc_setting_idx` (for provisional spawn if unknown)
/// - `+0x09`: `u32 (mps_x & 0x00FF_FFFF) | ((life_percent as u32) << 24)`
/// - `+0x0d`: `u32 (mps_y & 0x00FF_FFFF) | ((duration_s as u32) << 24)` (`client_ticks = duration_s * 18`)
/// - `+0x11..+0x19`: `[u8; 8] state_raw` (deferred state bytes)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcSyncWithoutPos {
    pub id: u32,
    pub npc_setting_idx: u32,
    pub mps_x: u32,
    pub mps_y: u32,
    pub life_percent: u8,
    pub duration_s: u8,
    pub state_raw: [u8; 8],
}

impl S2cNpcSyncWithoutPos {
    pub const OPCODE: u8 = S2cOpcode::NpcSyncWithoutPos as u8;
    pub const PACKET_SIZE: usize = 25;
}

impl GamePacket for S2cNpcSyncWithoutPos {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcSyncWithoutPos {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.id);
        writer.write_u32_le(self.npc_setting_idx);
        let word_x = (self.mps_x & 0x00FF_FFFF) | ((self.life_percent as u32) << 24);
        let word_y = (self.mps_y & 0x00FF_FFFF) | ((self.duration_s as u32) << 24);
        writer.write_u32_le(word_x);
        writer.write_u32_le(word_y);
        writer.write_fixed_array(self.state_raw);
        Ok(())
    }
}

impl DecodePacket for S2cNpcSyncWithoutPos {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let id = reader.read_u32_le()?;
        let npc_setting_idx = reader.read_u32_le()?;
        let word_x = reader.read_u32_le()?;
        let word_y = reader.read_u32_le()?;
        let state_raw = reader.read_fixed_array::<8>()?;
        Ok(Self {
            id,
            npc_setting_idx,
            mps_x: word_x & 0x00FF_FFFF,
            mps_y: word_y & 0x00FF_FFFF,
            life_percent: ((word_x >> 24) & 0xFF) as u8,
            duration_s: ((word_y >> 24) & 0xFF) as u8,
            state_raw,
        })
    }
}

// TODO(FEAT-11-05I): entry 27 = 30 is a `SendCommand` command id outside `NpcDoing` (0..=28);
// resolve the command-id -> doing translation before mapping this table onto `WorldEntity.doing`.
/// Lookup table mapping `0x24` `state_byte` (`+0x3c`) to the initial `KNpc` **command id**.
///
/// Verified from `z_unpacked.exe` at `VA 0x00875200` (file offset `0x00475200`, 29 `u32` entries,
/// indexed by `0x004e3665`: `MOVZX EDX, byte [ECX+0x3c]` -> `KNpc::SendCommand` at `0x49ebd0`).
/// Entries equal to `0` leave the NPC in its default stand command (`0`).
///
/// **The values are `SendCommand` command ids, not `NpcDoing` states.** Entry `27` is `30`
/// (`VA 0x0087526C` = `1E 00 00 00`), which is outside `NpcDoing` (`0..=28`); routing it through
/// `NpcDoing::from_u8` would silently collapse it to `Stand`.
pub const INITIAL_DOING_TABLE: [u32; 29] = [
    1, 2, 5, 6, 7, 8, 9, 3, 0, 10, 11, 0, 12, 14, 0, 0, 0, 15, 16, 17, 19, 20, 21, 22, 23, 0, 0,
    30, 0,
];

/// Resolves the non-zero initial **command id** from `S2cNpcNormalSync::state_byte` (`+0x3c`)
/// via `z_unpacked.exe` table `0x00875200`. Returns `None` if out of range or table entry is `0`.
///
/// The returned value is a `SendCommand` command id (see [`INITIAL_DOING_TABLE`]); it is **not** an
/// `NpcDoing` discriminant and must not be passed through `NpcDoing::from_u8` directly
/// (`state_byte = 27` yields `30`). `TODO(FEAT-11-05I)`.
#[inline]
pub const fn initial_doing_from_state_byte(state_byte: u8) -> Option<u32> {
    let idx = state_byte as usize;
    if idx >= INITIAL_DOING_TABLE.len() {
        return None;
    }
    let cmd = INITIAL_DOING_TABLE[idx];
    if cmd == 0 {
        None
    } else {
        Some(cmd)
    }
}

/// Visual paperdoll and auxiliary appearance region (`+0x19..+0x3a`, 33 bytes) inside `0x24`.
///
/// Verified from `z_unpacked.exe` (`VA 0x004e32dd..0x004e352d`) and `SO2GameSvrD_unpacked.bin`
/// (`VA 0x00649ab8..0x00649c93`). Exact equipment-type-to-slot semantics are deferred
/// (`TODO(FEAT-11-05A)`); observed client reads and handlers are:
/// - `+0x19..+0x23`: `slots_19_21: [i16; 5]` (raw appearance/slot words dispatched via `0x4a9820(0..=1)` at `0x4e32dd`/`0x4e3332`, `0x4a9930(0..=1)` at `0x4e3307`/`0x4e335c`, and `0x4a99f0` at `0x4e33de`; item-type mapping unverified)
/// - `+0x23..+0x25`: `packed_23: u16` bitfield (`& 0x7FF` base, `(& 0xF800) >> 11` sub via `0x49a3c0`)
/// - `+0x25..+0x27`: `param_25: i16` appearance param (`0x4eeb60`, not ordinary equip slot 6)
/// - `+0x27`: `equip_byte_27: u8` (`0x4e33eb -> 0x4a99f0`, server `0x649c82`)
/// - `+0x28..+0x2a`: `equip_word_28: i16` (`0x4e3389 movsx word ptr [eax+0x28] -> 0x4a9820(2)`, server `0x649b12`)
/// - `+0x2a..+0x2c`: `equip_word_2a: i16` (`0x4e33b3 -> 0x4a9930(2)`, server `0x649b00`)
/// - `+0x2c..+0x2e`: `equip_word_2c: i16` (`0x4e343a -> 0x4a9820(3)`, server `0x649c93`)
/// - `+0x2e..+0x3a`: `extra_slots: [u16; 6]` (2-iteration loop at `0x4e34c7..0x004e352d` reading `+0x2e` at `0x4e34e5`, `+0x32` at `0x4e34ff`, and `+0x36` at `0x4e3519` -> `0x4a9a60`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NpcNormalEquipRaw {
    pub slots_19_21: [i16; 5],
    pub packed_23: u16,
    pub param_25: i16,
    pub equip_byte_27: u8,
    pub equip_word_28: i16,
    pub equip_word_2a: i16,
    pub equip_word_2c: i16,
    pub extra_slots: [u16; 6],
}

impl NpcNormalEquipRaw {
    /// Lower 11 bits (`0..=10`) of `+0x23` (`z_unpacked.exe` `0x4e33fb -> & 0x7FF`).
    #[inline]
    pub const fn mantle_primary(&self) -> u16 {
        self.packed_23 & 0x07FF
    }

    /// Upper 5 bits (`11..=15`) of `+0x23` (`z_unpacked.exe` `0x4e3410 -> (& 0xF800) >> 11`).
    #[inline]
    pub const fn mantle_sub(&self) -> u16 {
        (self.packed_23 & 0xF800) >> 11
    }

    /// Encodes all 33 bytes (`+0x19..+0x3a`) in wire order.
    pub fn encode_to(&self, writer: &mut PacketWriter) {
        for slot in self.slots_19_21 {
            writer.write_i16_le(slot);
        }
        writer.write_u16_le(self.packed_23);
        writer.write_i16_le(self.param_25);
        writer.write_u8(self.equip_byte_27);
        writer.write_i16_le(self.equip_word_28);
        writer.write_i16_le(self.equip_word_2a);
        writer.write_i16_le(self.equip_word_2c);
        for extra in self.extra_slots {
            writer.write_u16_le(extra);
        }
    }

    /// Decodes all 33 bytes (`+0x19..+0x3a`) from wire order.
    pub fn decode_from(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let mut slots_19_21 = [0i16; 5];
        for slot in &mut slots_19_21 {
            *slot = reader.read_i16_le()?;
        }
        let packed_23 = reader.read_u16_le()?;
        let param_25 = reader.read_i16_le()?;
        let equip_byte_27 = reader.read_u8()?;
        let equip_word_28 = reader.read_i16_le()?;
        let equip_word_2a = reader.read_i16_le()?;
        let equip_word_2c = reader.read_i16_le()?;
        let mut extra_slots = [0u16; 6];
        for extra in &mut extra_slots {
            *extra = reader.read_u16_le()?;
        }
        Ok(Self {
            slots_19_21,
            packed_23,
            param_25,
            equip_byte_27,
            equip_word_28,
            equip_word_2a,
            equip_word_2c,
            extra_slots,
        })
    }
}

/// `S2C_NpcNormalSync` (`0x24`, `300 + name_len` bytes, `u32 wLength` at `+0x01`).
///
/// Verified from `z_unpacked.exe` (`VA 0x0040eb38` / `0x004e3050`) and `SO2GameSvrD_unpacked.bin`
/// (`VA 0x006495a0..0x00649ec0`):
/// - `+0x00`: `u8 opcode = 0x24`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, Little-Endian)
/// - `+0x05..+0x09`: `id` (`u32`)
/// - `+0x09..+0x11`: `PackedNpcPosition` (`dw1`, `dw2`)
/// - `+0x11..+0x13`: 2-byte alignment padding
/// - `+0x13..+0x17`: `npc_setting_idx` (`u32`)
/// - `+0x17`: `kind` (`u8`), `+0x18`: `series` (`i8`, unresolved U-4 — see field doc)
/// - `+0x19..+0x3a`: `equipment: NpcNormalEquipRaw` (33 bytes)
/// - `+0x3a..+0x3c`: `state_flags` (`u16`), `+0x3c`: `state_byte` (`u8` -> `0x875200` initial command)
/// - `+0x3d..+0x42`: `stats_3d_41` (`[u8; 5]`), `+0x42`: `camp` (`u8` -> `KNpc::m_Camp`)
/// - `+0x43..+0x57`: `command_params` (`[i32; 5]` -> `KNpc::SendCommand`)
/// - `+0x57..+0x5e`: `aux_flags_57_5d` (`[u8; 7]`: `+0x57` `u8`, `+0x58` nibble-packed `u8`, `+0x59` `i8`, `+0x5a..+0x5e` 32-bit dword read at `0x4e35b6` -> `0x4fb870`)
/// - `+0x5e..+0x72`: `linked_npc_ids` (`[u32; 5]`), `+0x72..+0x76`: `master_id` (`u32`)
/// - `+0x76..+0x7a`: `tong_banner_raw` (`u32`), `+0x7a..+0x7e`: `tong_name_id` (`u32` -> `[KNpc+0x264]`)
/// - `+0x7e..+0x9e`: `tong_name` (32B TCVN3 -> `m_szTongName`), `+0x9e..+0xbe`: `tong_title` (32B TCVN3 -> `m_szTongTitle`)
/// - `+0xbe..+0xc2`: `tong_figure` (`u32` -> `[KNpc+0x25c]`), `+0xc2`: `tong_flag` (`u8` -> `[KNpc+0x260]`)
/// - `+0xc3..+0xc7`: `mount_aura_byte_c3` (`u8`), `mount_aura_flag_c4` (`u8`), `mount_aura_word_c5` (`u16`)
/// - `+0xc7..+0xcb`: `aux_c7` (`u32` -> `[KNpc+0xb0]`)
/// - `+0xcb..+0xeb`: `secondary_name` (32B TCVN3 -> `KNpc::0x4abc00` `[KNpc+0x2ac]`)
/// - `+0xeb..+0x10b`: `stall_name` (32B TCVN3 -> `m_szStallName`)
/// - `+0x10b..+0x12b`: `title` (32B TCVN3), `+0x12b..`: NUL-terminated TCVN3 `name`
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct S2cNpcNormalSync {
    pub id: u32,
    pub position: PackedNpcPosition,
    pub npc_setting_idx: u32,
    pub kind: u8,
    /// `+0x18` -> `KNpc+0xa8`; the same slot `0x23` `+0x08` fills with the body
    /// figure id. Figure-vs-five-element-series is unresolved (U-4); do not rename
    /// until verified (`Task-11-05-07` LOW-5).
    pub series: i8,
    pub equipment: NpcNormalEquipRaw,
    pub state_flags: u16,
    pub state_byte: u8,
    pub stats_3d_41: [u8; 5],
    pub camp: u8,
    pub command_params: [i32; 5],
    pub aux_flags_57_5d: [u8; 7],
    pub linked_npc_ids: [u32; 5],
    pub master_id: u32,
    pub tong_banner_raw: u32,
    pub tong_name_id: u32,
    pub tong_name: String,
    pub tong_title: String,
    pub tong_figure: u32,
    pub tong_flag: u8,
    pub mount_aura_byte_c3: u8,
    pub mount_aura_flag_c4: u8,
    pub mount_aura_word_c5: u16,
    pub aux_c7: u32,
    /// `+0xcb..+0xeb` **secondary name**: the client copies it into `KNpc+0x2ac`
    /// through `FUN_004abc00` (NULL-source early return, `strncpy(32)` +
    /// forced `+0x2cb` NUL ⇒ ≤31 encoded bytes; `VA 0x004abc07..0x004abc2b`,
    /// call site `VA 0x004e3a1e`) — the same slot as `0x23` `+0xcc`.
    /// The title uses the same forced-NUL idiom at `VA 0x004e323b` (`npc+0x3413`).
    /// Rust decodes all 32 wire bytes up to the first NUL; its encoder reserves
    /// the last byte for NUL. A received non-terminated field is preserved in
    /// the decoded String, whereas the client truncates it to 31 bytes.
    /// **U-7 resolved** (`docs/evidence/overhead-nameplate-and-stall-draw.md` claim 11):
    /// overhead stall banner text read by `0x004abba0` and drawn by `KNpcRes::PaintStall`
    /// (`0x004f98d0`) via `jx2-world::nameplate::build_overhead` when `stall_state > 0`.
    pub secondary_name: String,
    pub stall_name: String,
    pub title: String,
    pub name: String,
}

impl S2cNpcNormalSync {
    pub const OPCODE: u8 = S2cOpcode::NpcNormalSync as u8;
    pub const BASE_HEADER_SIZE: usize = 0x12b; // 299 bytes before variable name field
    pub const MIN_PACKET_SIZE: usize = 300;
    pub const MAX_PACKET_SIZE: usize = 2048;
}

impl GamePacket for S2cNpcNormalSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcNormalSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut name_bytes = jx2_data::utf8_to_tcvn3(&self.name);
        name_bytes.push(0); // NUL terminator ensures total_len >= 300 even when name is empty
        let total_len = Self::BASE_HEADER_SIZE + name_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;

        writer.write_u32_le(self.id); // +0x05..+0x09
        self.position.encode_to(writer); // +0x09..+0x11
        writer.write_fixed_array([0u8; 2]); // +0x11..+0x13 padding
        writer.write_u32_le(self.npc_setting_idx); // +0x13..+0x17
        writer.write_u8(self.kind); // +0x17
        writer.write_i8(self.series); // +0x18
        self.equipment.encode_to(writer); // +0x19..+0x3a
        writer.write_u16_le(self.state_flags); // +0x3a..+0x3c
        writer.write_u8(self.state_byte); // +0x3c
        writer.write_fixed_array(self.stats_3d_41); // +0x3d..+0x42
        writer.write_u8(self.camp); // +0x42
        for param in self.command_params {
            writer.write_i32_le(param); // +0x43..+0x57
        }
        writer.write_fixed_array(self.aux_flags_57_5d); // +0x57..+0x5e
        for linked_id in self.linked_npc_ids {
            writer.write_u32_le(linked_id); // +0x5e..+0x72
        }
        writer.write_u32_le(self.master_id); // +0x72..+0x76
        writer.write_u32_le(self.tong_banner_raw); // +0x76..+0x7a
        writer.write_u32_le(self.tong_name_id); // +0x7a..+0x7e
        writer.write_fixed_tcvn3_str(&self.tong_name, 32); // +0x7e..+0x9e
        writer.write_fixed_tcvn3_str(&self.tong_title, 32); // +0x9e..+0xbe
        writer.write_u32_le(self.tong_figure); // +0xbe..+0xc2
        writer.write_u8(self.tong_flag); // +0xc2
        writer.write_u8(self.mount_aura_byte_c3); // +0xc3
        writer.write_u8(self.mount_aura_flag_c4); // +0xc4
        writer.write_u16_le(self.mount_aura_word_c5); // +0xc5..+0xc7
        writer.write_u32_le(self.aux_c7); // +0xc7..+0xcb
        writer.write_fixed_tcvn3_str(&self.secondary_name, 32); // +0xcb..+0xeb
        writer.write_fixed_tcvn3_str(&self.stall_name, 32); // +0xeb..+0x10b
        writer.write_fixed_tcvn3_str(&self.title, 32); // +0x10b..+0x12b
        writer.write_bytes(&name_bytes); // +0x12b..total_len
        Ok(())
    }
}

impl DecodePacket for S2cNpcNormalSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;

        let id = reader.read_u32_le()?;
        let position = PackedNpcPosition::decode_from(reader)?;
        let _pad_11_13 = reader.read_fixed_array::<2>()?;
        let npc_setting_idx = reader.read_u32_le()?;
        let kind = reader.read_u8()?;
        let series = reader.read_i8()?;
        let equipment = NpcNormalEquipRaw::decode_from(reader)?;
        let state_flags = reader.read_u16_le()?;
        let state_byte = reader.read_u8()?;
        let stats_3d_41 = reader.read_fixed_array::<5>()?;
        let camp = reader.read_u8()?;
        let mut command_params = [0i32; 5];
        for param in &mut command_params {
            *param = reader.read_i32_le()?;
        }
        let aux_flags_57_5d = reader.read_fixed_array::<7>()?;
        let mut linked_npc_ids = [0u32; 5];
        for linked_id in &mut linked_npc_ids {
            *linked_id = reader.read_u32_le()?;
        }
        let master_id = reader.read_u32_le()?;
        let tong_banner_raw = reader.read_u32_le()?;
        let tong_name_id = reader.read_u32_le()?;
        let tong_name = reader.read_fixed_tcvn3_str(32)?;
        let tong_title = reader.read_fixed_tcvn3_str(32)?;
        let tong_figure = reader.read_u32_le()?;
        let tong_flag = reader.read_u8()?;
        let mount_aura_byte_c3 = reader.read_u8()?;
        let mount_aura_flag_c4 = reader.read_u8()?;
        let mount_aura_word_c5 = reader.read_u16_le()?;
        let aux_c7 = reader.read_u32_le()?;
        let secondary_name = reader.read_fixed_tcvn3_str(32)?;
        let stall_name = reader.read_fixed_tcvn3_str(32)?;
        let title = reader.read_fixed_tcvn3_str(32)?;

        let name_field_len = total_len - Self::BASE_HEADER_SIZE;
        let raw_name = reader.read_bytes(name_field_len)?;
        let trimmed_name = raw_name
            .iter()
            .position(|&b| b == 0)
            .map_or(raw_name, |nul_idx| &raw_name[..nul_idx]);
        let name = jx2_data::tcvn3_to_utf8(trimmed_name);

        Ok(Self {
            id,
            position,
            npc_setting_idx,
            kind,
            series,
            equipment,
            state_flags,
            state_byte,
            stats_3d_41,
            camp,
            command_params,
            aux_flags_57_5d,
            linked_npc_ids,
            master_id,
            tong_banner_raw,
            tong_name_id,
            tong_name,
            tong_title,
            tong_figure,
            tong_flag,
            mount_aura_byte_c3,
            mount_aura_flag_c4,
            mount_aura_word_c5,
            aux_c7,
            secondary_name,
            stall_name,
            title,
            name,
        })
    }
}

/// `C2S` unknown NPC request (`C2S_Notify` = `0x26`, sub-opcode `0x00`, fixed 6 bytes).
///
/// Verified from `z_unpacked.exe` (`SendNpcRequest` at `VA 0x00507c90`): requests a full `0x24`
/// `S2C_NpcNormalSync` for an unknown network entity `id`. Does not use opcode `0x31`
/// (`CleanEnhance2Room`). Rejects `id == 0` when encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sNpcRequest {
    pub id: u32,
}

impl C2sNpcRequest {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const PACKET_SIZE: usize = 6;
    pub const SUB_OPCODE: u8 = 0x00;

    /// Constructs a validated `C2sNpcRequest`, rejecting `id == 0`.
    pub fn new(id: u32) -> Result<Self, ProtocolError> {
        if id == 0 {
            return Err(ProtocolError::InvalidField(
                "C2sNpcRequest::id must be non-zero",
            ));
        }
        Ok(Self { id })
    }

    /// Converts this typed request into the underlying `C2sNotify` wire header.
    #[inline]
    pub const fn to_notify(self) -> C2sNotify {
        C2sNotify::new(Self::SUB_OPCODE, self.id)
    }
}

impl GamePacket for C2sNpcRequest {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNpcRequest {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.id == 0 {
            return Err(ProtocolError::InvalidField(
                "C2sNpcRequest::id must be non-zero",
            ));
        }
        self.to_notify().encode(writer)
    }
}

impl DecodePacket for C2sNpcRequest {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if opcode != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(opcode));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        let sub_opcode = reader.read_u8()?;
        if sub_opcode != Self::SUB_OPCODE {
            return Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode,
            });
        }
        let id = reader.read_u32_le()?;
        Self::new(id)
    }
}

/// NPC battle-state sync (`S2C 0x4c`, Fixed 6 B).
/// Legacy anchor: `z_unpacked.exe 0x004e2760` (`state` 0|1 updates `npc+0xe64` or MRU `0x9be694`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNpcBattleStateSync {
    pub npc_id: u32,
    pub state: u8,
}

impl S2cNpcBattleStateSync {
    pub const OPCODE: u8 = S2cOpcode::NpcBattleStateSync as u8;
    pub const PACKET_SIZE: usize = 6;

    #[inline]
    pub const fn new(npc_id: u32, state: u8) -> Self {
        Self { npc_id, state }
    }
}

impl GamePacket for S2cNpcBattleStateSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcBattleStateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.npc_id);
        writer.write_u8(self.state);
        Ok(())
    }
}

impl DecodePacket for S2cNpcBattleStateSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            npc_id: reader.read_u32_le()?,
            state: reader.read_u8()?,
        })
    }
}

/// Remote player observer sync (`S2C 0x58`, Fixed 77 B).
/// See `docs/evidence/world-entity-sync-fsm-and-tables-parity.md` (Addendum 2026-12-17).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct S2cNpcPlayerSync {
    pub dw_id: u32,
    pub field_05: i32,
    pub field_09: i32,
    pub mps_x: i32,
    pub mps_y: i32,
    pub reserved_15: [u8; 16],
    pub has_extra: u32,
    pub extra_id: u32,
    pub name: String,
}

impl S2cNpcPlayerSync {
    pub const OPCODE: u8 = S2cOpcode::NpcPlayerSync as u8;
    pub const PACKET_SIZE: usize = 77;
}

impl GamePacket for S2cNpcPlayerSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcPlayerSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.dw_id);
        writer.write_i32_le(self.field_05);
        writer.write_i32_le(self.field_09);
        writer.write_i32_le(self.mps_x);
        writer.write_i32_le(self.mps_y);
        writer.write_fixed_array(self.reserved_15);
        writer.write_u32_le(self.has_extra);
        writer.write_u32_le(self.extra_id);
        writer.write_fixed_tcvn3_str(&self.name, 32);
        Ok(())
    }
}

impl DecodePacket for S2cNpcPlayerSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        Ok(Self {
            dw_id: reader.read_u32_le()?,
            field_05: reader.read_i32_le()?,
            field_09: reader.read_i32_le()?,
            mps_x: reader.read_i32_le()?,
            mps_y: reader.read_i32_le()?,
            reserved_15: reader.read_fixed_array::<16>()?,
            has_extra: reader.read_u32_le()?,
            extra_id: reader.read_u32_le()?,
            name: reader.read_fixed_tcvn3_str(32)?,
        })
    }
}
