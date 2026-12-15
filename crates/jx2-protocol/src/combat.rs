use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Decodes the supplemental skill modifier record for the local player. Legacy anchor: 0x004e3d80.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSkillModifierRecord {
    pub skill_id: i16,       // +1
    pub field_0: u16,        // +3
    pub timing_adjust: i16,  // +5 (read as signed at 0x0051a8dd)
    pub field_4: u8,         // +7
    pub field_6: i8,         // +8 (sign-extended at 0x004e3df6)
    pub field_2: u16,        // +9
    pub completion_byte: u8, // +0xb
    pub field_c: u16,        // +0xc
}

impl S2cSkillModifierRecord {
    pub const OPCODE: u8 = S2cOpcode::SkillModifierSync as u8;
    pub const PACKET_SIZE: usize = 14;

    /// Returns `true` when all seven modifier fields are zero, matching the client's delete rule.
    #[inline]
    #[must_use]
    pub const fn is_all_zero(&self) -> bool {
        self.field_0 == 0
            && self.timing_adjust == 0
            && self.field_4 == 0
            && self.field_6 == 0
            && self.field_2 == 0
            && self.completion_byte == 0
            && self.field_c == 0
    }
}

impl GamePacket for S2cSkillModifierRecord {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSkillModifierRecord {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i16_le(self.skill_id);
        writer.write_u16_le(self.field_0);
        writer.write_i16_le(self.timing_adjust);
        writer.write_u8(self.field_4);
        writer.write_i8(self.field_6);
        writer.write_u16_le(self.field_2);
        writer.write_u8(self.completion_byte);
        writer.write_u16_le(self.field_c);
        Ok(())
    }
}

impl DecodePacket for S2cSkillModifierRecord {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let skill_id = reader.read_i16_le()?;
        let field_0 = reader.read_u16_le()?;
        let timing_adjust = reader.read_i16_le()?;
        let field_4 = reader.read_u8()?;
        let field_6 = reader.read_i8()?;
        let field_2 = reader.read_u16_le()?;
        let completion_byte = reader.read_u8()?;
        let field_c = reader.read_u16_le()?;
        Ok(Self {
            skill_id,
            field_0,
            timing_adjust,
            field_4,
            field_6,
            field_2,
            completion_byte,
            field_c,
        })
    }
}

/// Gói tin lệnh điều khiển trạng thái Chiến đấu / Đồ sát / Cừu sát / Tỷ võ (`C2S_PK`, Opcode `0x2b`).
///
/// Trích xuất trực tiếp từ nhị phân Server 2021: `KProtocolProcess::C2S_PK` (`VA 0x00668a2a`):
/// - `+0x00`: `u8 opcode = 0x2b`
/// - `+0x01..+0x03`: `u16 wLength` (`total_len - 1`)
/// - `+0x03..+0x05`: `u16 wReserved`
/// - `+0x05`: `u8 btSubCmd` (`0 = SwitchMode`, `2 = ApplyEnmityPK`, `6 = ExercisePK`)
/// - `btSubCmd == 0`:
///   - `+0x06`: `u8 btModePacked` (`mode & 0x0F` và `sub_flag << 4`)
///   - Tổng chiều dài: 7 bytes (`wLength = 6`).
/// - `btSubCmd == 2`:
///   - `+0x06..+0x0a`: `i32 nTargetNpcIdx`
///   - `+0x0a`: `u8 bSparFlag` (1 hoặc 0)
///   - Tổng chiều dài: 11 bytes (`wLength = 10`).
/// - `btSubCmd == 6` (Tỷ võ / Luyện công):
///   - `+0x06..+0x0a`: `i32 nTargetPlayer` (param1)
///   - `+0x0a..+0x0e`: `i32 nParam2` (param2)
///   - Tổng chiều dài: 14 bytes (`wLength = 13`).
///   - Ghidra 12.1.4 xác nhận tại `FUN_00668a2a`: nhánh `sub_cmd == 6` gọi
///     `FUN_006417b0(..., *(u32 *)(param_3 + 6))` rồi `FUN_00517d62(..., *(u32 *)(param_3 + 10))`,
///     tức Server đọc tới `+0x0E` và bắt buộc gói phải có đủ 14 byte.
///
/// `g_nProtocolSize[0x2B] = -1` (đọc từ tiến trình `SO2GameSvrD` đang chạy), nên Server
/// xác thực độ dài bằng `wLength + 1` tại `+0x01`, không dùng kích thước cố định.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C2sPkCommand {
    /// Đổi trạng thái PK: Luyện công (0), Chiến đấu (1), Đồ sát (2)...
    /// Kèm theo sub_flag (bảo vệ bang hội, đồng đội).
    SwitchMode {
        reserved: u16,
        pk_state: u8,
        sub_flag: u8,
    },
    /// Tuyên chiến cừu sát một mục tiêu
    ApplyEnmityPk {
        reserved: u16,
        target_npc_idx: i32,
        spar_flag: bool,
    },
    /// Luyện công / Tỷ võ với người chơi khác
    ExercisePk {
        reserved: u16,
        target_player: i32,
        param2: i32,
    },
}

impl C2sPkCommand {
    pub const OPCODE: u8 = C2sOpcode::Pk as u8;

    /// Tạo lệnh đổi trạng thái PK thông thường
    #[inline]
    pub const fn switch_mode(pk_state: u8, sub_flag: u8) -> Self {
        Self::SwitchMode {
            reserved: 0,
            pk_state,
            sub_flag,
        }
    }

    /// Tạo lệnh tuyên bố cừu sát mục tiêu
    #[inline]
    pub const fn apply_enmity(target_npc_idx: i32, spar_flag: bool) -> Self {
        Self::ApplyEnmityPk {
            reserved: 0,
            target_npc_idx,
            spar_flag,
        }
    }

    /// Tạo lệnh tỷ võ / luyện công với người chơi khác.
    ///
    /// `param2` là tham số thứ hai tại `+0x0a..+0x0e` được `SO2GameSvrD` đọc
    /// (xem `FUN_00668a2a` nhánh `sub_cmd == 6`). Truyền `0` nếu không sử dụng.
    #[inline]
    pub const fn exercise(target_player: i32, param2: i32) -> Self {
        Self::ExercisePk {
            reserved: 0,
            target_player,
            param2,
        }
    }

    /// Mã phụ (Sub-Opcode) của lệnh
    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::SwitchMode { .. } => 0,
            Self::ApplyEnmityPk { .. } => 2,
            Self::ExercisePk { .. } => 6,
        }
    }

    /// Kích thước gói tin theo byte
    #[inline]
    pub const fn packet_size(&self) -> usize {
        match self {
            Self::SwitchMode { .. } => 7,
            Self::ApplyEnmityPk { .. } => 11,
            Self::ExercisePk { .. } => 14,
        }
    }

    /// Giá trị `wLength` tại `+0x01` (`total_len - 1`).
    #[inline]
    pub const fn w_length(&self) -> u16 {
        (self.packet_size() - 1) as u16
    }

    /// Hai byte reserved tại `+0x03..+0x05`.
    #[inline]
    pub const fn reserved(&self) -> u16 {
        match self {
            Self::SwitchMode { reserved, .. }
            | Self::ApplyEnmityPk { reserved, .. }
            | Self::ExercisePk { reserved, .. } => *reserved,
        }
    }
}

impl GamePacket for C2sPkCommand {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sPkCommand {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u16_le(self.w_length());
        writer.write_u16_le(self.reserved());
        writer.write_u8(self.sub_cmd());

        match *self {
            Self::SwitchMode {
                pk_state, sub_flag, ..
            } => {
                let packed_mode = (pk_state & 0x0f) | ((sub_flag & 0x0f) << 4);
                writer.write_u8(packed_mode);
            }
            Self::ApplyEnmityPk {
                target_npc_idx,
                spar_flag,
                ..
            } => {
                writer.write_i32_le(target_npc_idx);
                writer.write_u8(if spar_flag { 1 } else { 0 });
            }
            Self::ExercisePk {
                target_player,
                param2,
                ..
            } => {
                writer.write_i32_le(target_player);
                writer.write_i32_le(param2);
            }
        }
        Ok(())
    }
}

impl DecodePacket for C2sPkCommand {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }

        // Header: opcode | u16 wLength | u16 reserved | u8 sub_cmd
        let _w_length = reader.read_u16_le()?;
        let reserved = reader.read_u16_le()?;
        let sub_cmd = reader.read_u8()?;

        match sub_cmd {
            0 => {
                let packed_mode = reader.read_u8()?;
                let pk_state = packed_mode & 0x0f;
                let sub_flag = (packed_mode >> 4) & 0x0f;
                Ok(Self::SwitchMode {
                    reserved,
                    pk_state,
                    sub_flag,
                })
            }
            2 => {
                let target_npc_idx = reader.read_i32_le()?;
                let spar_flag = reader.read_u8()? != 0;
                Ok(Self::ApplyEnmityPk {
                    reserved,
                    target_npc_idx,
                    spar_flag,
                })
            }
            6 => {
                let target_player = reader.read_i32_le()?;
                let param2 = reader.read_i32_le()?;
                Ok(Self::ExercisePk {
                    reserved,
                    target_player,
                    param2,
                })
            }
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: Self::OPCODE,
                sub_opcode: invalid,
            }),
        }
    }
}

// TODO(FEAT-12-OBJECTS-MISSILES): Old `S2cObjAddSync` (0x2b, Fixed 21) removed; 0x2b is
// `S2C_MissileSync` (Fixed 21) and 0x2c..=0x2f are ground-object / trap packets deferred to FEAT-12.

/// Gói tin thiết lập thanh phím tắt nhanh (`C2S_SetQuickBar`, Opcode `0x29`).
///
/// Trích xuất chính xác từ nhị phân gốc 2021 tại `VA 0x006682d0` (`0x006685cc..0x00668615`):
/// - Kích thước cố định: đúng **9 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x29`
/// - `+0x01..+0x05`: `u32 packed_slot` (bits 0..2 col, bits 3..4 page, bits 5..7 entry_type, bits 8..13 sub_param)
/// - `+0x05..+0x09`: `i32 entry_id` (-1: item trỏ chuột, 0: xóa ô, >0: skill/item ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sSetQuickBar {
    pub col: u8,
    pub page: u8,
    pub entry_type: u8,
    pub sub_param: u8,
    pub entry_id: i32,
}

impl C2sSetQuickBar {
    pub const OPCODE: u8 = C2sOpcode::SetQuickBar as u8;
    pub const PACKET_SIZE: usize = 9;

    #[inline]
    pub const fn new(col: u8, page: u8, entry_type: u8, sub_param: u8, entry_id: i32) -> Self {
        Self {
            col,
            page,
            entry_type,
            sub_param,
            entry_id,
        }
    }

    #[inline]
    pub fn packed_slot(&self) -> u32 {
        (self.col as u32 & 0x07)
            | ((self.page as u32 & 0x03) << 3)
            | ((self.entry_type as u32 & 0x07) << 5)
            | ((self.sub_param as u32 & 0x3f) << 8)
    }

    #[inline]
    pub fn unpack_slot(packed: u32) -> (u8, u8, u8, u8) {
        let col = (packed & 0x07) as u8;
        let page = ((packed >> 3) & 0x03) as u8;
        let entry_type = ((packed >> 5) & 0x07) as u8;
        let sub_param = ((packed >> 8) & 0x3f) as u8;
        (col, page, entry_type, sub_param)
    }
}

impl GamePacket for C2sSetQuickBar {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSetQuickBar {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.packed_slot());
        writer.write_i32_le(self.entry_id);
        Ok(())
    }
}

impl DecodePacket for C2sSetQuickBar {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }

        let packed = reader.read_u32_le()?;
        let (col, page, entry_type, sub_param) = Self::unpack_slot(packed);
        let entry_id = reader.read_i32_le()?;

        Ok(Self {
            col,
            page,
            entry_type,
            sub_param,
            entry_id,
        })
    }
}

/// `S2C_PlayerPkSync` (`0x3a`, variable length `>= 6` bytes, `u32 wLength` at `+0x01`).
///
/// Verified from `z_unpacked.exe` (`g_nProtocolSize[0x3a] = -1` at `VA 0x008f7674`,
/// slot `+0xe8`, dispatcher `0x004eb0d0`, jump table `0x004eb1e0`):
/// - `+0x00`: `u8 opcode = 0x3a`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, Little-Endian)
/// - `+0x05`: `u8 sub_cmd` (`1..=5` dispatched to `player_registry[1]+0x5da0` methods)
/// - `+0x06..`: `payload: Vec<u8>` (subtype-specific body)
///
/// Public API for `TASK-11-06-59`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerPkSync {
    pub sub_cmd: u8,
    pub payload: Vec<u8>,
}

impl S2cPlayerPkSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerPkSync as u8;
    pub const HEADER_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 1024;

    #[inline]
    pub const fn new(sub_cmd: u8, payload: Vec<u8>) -> Self {
        Self { sub_cmd, payload }
    }

    /// Parses `self.sub_cmd` + `self.payload` into a typed PK sub-command.
    pub fn parse_sub_cmd(&self) -> Result<S2cPlayerPkSubCmd, ProtocolError> {
        S2cPlayerPkSubCmd::parse(self.sub_cmd, &self.payload)
    }

    /// Encodes a typed PK sub-command into an [`S2cPlayerPkSync`] envelope.
    pub fn from_sub_cmd(sub: &S2cPlayerPkSubCmd) -> Self {
        let (sub_cmd, payload) = sub.to_payload();
        Self { sub_cmd, payload }
    }

    /// Constructs `sub_cmd = 1` (PK normal-mode state).
    pub fn normal_mode(primary_mode: u8, secondary_mode: u8) -> Self {
        Self::from_sub_cmd(&S2cPlayerPkSubCmd::NormalMode {
            primary_mode,
            secondary_mode,
        })
    }

    /// Constructs `sub_cmd = 2` (spar invite prompt).
    pub fn invite_spar(reserved_06: u8, challenger_npc_id: u32) -> Self {
        Self::from_sub_cmd(&S2cPlayerPkSubCmd::InviteSpar {
            reserved_06,
            challenger_npc_id,
        })
    }

    /// Constructs `sub_cmd = 3` (enmity / kill-list sync).
    pub fn enmity(mode: u8, target_id: u32, target_name: Option<String>) -> Self {
        Self::from_sub_cmd(&S2cPlayerPkSubCmd::Enmity {
            mode,
            target_id,
            target_name,
        })
    }

    /// Constructs `sub_cmd = 4` (exercise / spar session sync).
    pub fn exercise(active: bool, spar_target_id: u32, target_name: Option<String>) -> Self {
        Self::from_sub_cmd(&S2cPlayerPkSubCmd::Exercise {
            active,
            spar_target_id,
            target_name,
        })
    }

    /// Constructs `sub_cmd = 5` (PK value sync).
    pub fn pk_value(raw_pk_value: u8) -> Self {
        Self::from_sub_cmd(&S2cPlayerPkSubCmd::PkValue { raw_pk_value })
    }
}

/// Typed `S2C 0x3a` (`PlayerPkSync`) sub-commands (`sub_cmd 1..=5`).
/// See `docs/evidence/kobj-mana-pk-runtime-sync.md` §4 and `z_unpacked.exe` `0x004eb0d0..0x0053cdc0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cPlayerPkSubCmd {
    /// `sub_cmd = 1` (`0x0053c070`): `+0x06` packed nibble modes (`low = primary`, `high = secondary`).
    NormalMode {
        primary_mode: u8,
        secondary_mode: u8,
    },
    /// `sub_cmd = 2` (`0x0053c520`): `+0x06` reserved byte, `+0x07` challenger NPC ID (spar invite).
    InviteSpar {
        reserved_06: u8,
        challenger_npc_id: u32,
    },
    /// `sub_cmd = 3` (`0x0053c960`): `+0x06` mode (`0|1|2`), `+0x07` target NPC ID, optional `+0x0b` NUL-terminated TCVN3 name.
    Enmity {
        mode: u8,
        target_id: u32,
        target_name: Option<String>,
    },
    /// `sub_cmd = 4` (`0x0053cd40`): `+0x06` active flag, `+0x07` spar target NPC ID, optional `+0x0b` NUL-terminated TCVN3 name.
    Exercise {
        active: bool,
        spar_target_id: u32,
        target_name: Option<String>,
    },
    /// `sub_cmd = 5` (`0x0053cdc0`): `+0x06` raw PK value byte.
    PkValue { raw_pk_value: u8 },
    /// Preserves any unverified `sub_cmd` outside `1..=5`.
    Unknown { sub_cmd: u8, payload: Vec<u8> },
}

impl S2cPlayerPkSubCmd {
    /// Parses `S2cPlayerPkSync` sub-command payload (`raw[6..]`).
    pub fn parse(sub_cmd: u8, payload: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = PacketReader::new(payload);
        match sub_cmd {
            1 => {
                if payload.len() != 1 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: S2cPlayerPkSync::OPCODE,
                        expected: 1,
                        actual: payload.len(),
                    });
                }
                let byte = r.read_u8()?;
                Ok(Self::NormalMode {
                    primary_mode: byte & 0x0f,
                    secondary_mode: byte >> 4,
                })
            }
            2 => {
                if payload.len() != 5 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: S2cPlayerPkSync::OPCODE,
                        expected: 5,
                        actual: payload.len(),
                    });
                }
                let reserved_06 = r.read_u8()?;
                let challenger_npc_id = r.read_u32_le()?;
                Ok(Self::InviteSpar {
                    reserved_06,
                    challenger_npc_id,
                })
            }
            3 => {
                let mode = r.read_u8()?;
                let target_id = r.read_u32_le()?;
                let target_name = if r.remaining() > 0 {
                    Some(r.read_fixed_tcvn3_str(r.remaining())?)
                } else {
                    None
                };
                Ok(Self::Enmity {
                    mode,
                    target_id,
                    target_name,
                })
            }
            4 => {
                let active = r.read_u8()? != 0;
                let spar_target_id = r.read_u32_le()?;
                let target_name = if r.remaining() > 0 {
                    Some(r.read_fixed_tcvn3_str(r.remaining())?)
                } else {
                    None
                };
                Ok(Self::Exercise {
                    active,
                    spar_target_id,
                    target_name,
                })
            }
            5 => {
                if payload.len() != 1 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: S2cPlayerPkSync::OPCODE,
                        expected: 1,
                        actual: payload.len(),
                    });
                }
                let raw_pk_value = r.read_u8()?;
                Ok(Self::PkValue { raw_pk_value })
            }
            _ => Ok(Self::Unknown {
                sub_cmd,
                payload: payload.to_vec(),
            }),
        }
    }

    /// Serializes this typed variant into `(sub_cmd, payload)`.
    pub fn to_payload(&self) -> (u8, Vec<u8>) {
        match self {
            Self::NormalMode {
                primary_mode,
                secondary_mode,
            } => (
                1,
                vec![(primary_mode & 0x0f) | ((secondary_mode & 0x0f) << 4)],
            ),
            Self::InviteSpar {
                reserved_06,
                challenger_npc_id,
            } => {
                let mut out = Vec::with_capacity(5);
                out.push(*reserved_06);
                out.extend_from_slice(&challenger_npc_id.to_le_bytes());
                (2, out)
            }
            Self::Enmity {
                mode,
                target_id,
                target_name,
            } => {
                let mut out =
                    Vec::with_capacity(5 + target_name.as_ref().map_or(0, |s| s.len() + 1));
                out.push(*mode);
                out.extend_from_slice(&target_id.to_le_bytes());
                if let Some(name) = target_name {
                    out.extend_from_slice(&jx2_data::utf8_to_tcvn3(name));
                    out.push(0);
                }
                (3, out)
            }
            Self::Exercise {
                active,
                spar_target_id,
                target_name,
            } => {
                let mut out =
                    Vec::with_capacity(5 + target_name.as_ref().map_or(0, |s| s.len() + 1));
                out.push(u8::from(*active));
                out.extend_from_slice(&spar_target_id.to_le_bytes());
                if let Some(name) = target_name {
                    out.extend_from_slice(&jx2_data::utf8_to_tcvn3(name));
                    out.push(0);
                }
                (4, out)
            }
            Self::PkValue { raw_pk_value } => (5, vec![*raw_pk_value]),
            Self::Unknown { sub_cmd, payload } => (*sub_cmd, payload.clone()),
        }
    }

    /// Converts this typed variant into [`S2cPlayerPkSync`].
    pub fn into_sync(self) -> S2cPlayerPkSync {
        S2cPlayerPkSync::from_sub_cmd(&self)
    }
}

impl GamePacket for S2cPlayerPkSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerPkSync {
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

impl DecodePacket for S2cPlayerPkSync {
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

/// Phase byte for `S2C_MissileSync` (`0x2b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MissileSyncPhase {
    Fly = 1,
    Collision = 2,
    Vanish = 3,
}

impl TryFrom<u8> for MissileSyncPhase {
    type Error = ProtocolError;

    #[inline]
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Fly),
            2 => Ok(Self::Collision),
            3 => Ok(Self::Vanish),
            _ => Err(ProtocolError::InvalidField("invalid missile sync phase")),
        }
    }
}

/// Decodes the existing missile phase and removal messages. Legacy anchor: 0x004e5b60.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cMissileSync {
    pub phase: MissileSyncPhase, // +1 u8
    pub skill_level: u8,         // +2 u8
    pub skill_id: u16,           // +3 u16 LE
    pub mps_x: i32,              // +5 i32 LE
    pub mps_y: i32,              // +9 i32 LE
    pub missile_id: u32,         // +13 u32 LE
    pub launcher_dw_id: u32,     // +17 u32 LE
}

impl S2cMissileSync {
    pub const OPCODE: u8 = S2cOpcode::MissileSync as u8;
    pub const PACKET_SIZE: usize = 21;
}

impl GamePacket for S2cMissileSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMissileSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.phase as u8);
        writer.write_u8(self.skill_level);
        writer.write_u16_le(self.skill_id);
        writer.write_i32_le(self.mps_x);
        writer.write_i32_le(self.mps_y);
        writer.write_u32_le(self.missile_id);
        writer.write_u32_le(self.launcher_dw_id);
        Ok(())
    }
}

impl DecodePacket for S2cMissileSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let phase = MissileSyncPhase::try_from(reader.read_u8()?)?;
        let skill_level = reader.read_u8()?;
        let skill_id = reader.read_u16_le()?;
        let mps_x = reader.read_i32_le()?;
        let mps_y = reader.read_i32_le()?;
        let missile_id = reader.read_u32_le()?;
        let launcher_dw_id = reader.read_u32_le()?;
        Ok(Self {
            phase,
            skill_level,
            skill_id,
            mps_x,
            mps_y,
            missile_id,
            launcher_dw_id,
        })
    }
}

/// Decodes missile removal message (`S2C_MissileRemove`, opcode `0x75`). Legacy anchor: 0x004e5d70.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cMissileRemove {
    pub missile_id: u32, // +1 u32 LE
}

impl S2cMissileRemove {
    pub const OPCODE: u8 = S2cOpcode::MissileRemove as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for S2cMissileRemove {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMissileRemove {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.missile_id);
        Ok(())
    }
}

impl DecodePacket for S2cMissileRemove {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let missile_id = reader.read_u32_le()?;
        Ok(Self { missile_id })
    }
}

/// Decodes missile active-count sync (`S2C_MissileStateSync`, opcode `0x76`).
/// Legacy anchors: `0x004e5dd0..0x004e5e0c` -> `0x004ef310` (`KMissleSet+0x4c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cMissileStateSync {
    pub param1: u16, // +1 u16 LE (missile_id)
    pub param2: u8,  // +3 u8 (active count)
}

impl S2cMissileStateSync {
    pub const OPCODE: u8 = S2cOpcode::MissileStateSync as u8;
    pub const PACKET_SIZE: usize = 4;
}

impl GamePacket for S2cMissileStateSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMissileStateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u16_le(self.param1);
        writer.write_u8(self.param2);
        Ok(())
    }
}

impl DecodePacket for S2cMissileStateSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let param1 = reader.read_u16_le()?;
        let param2 = reader.read_u8()?;
        Ok(Self { param1, param2 })
    }
}

/// Optional trailing presentation arguments carried by `0x81` and `0x82` local status updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatStatusPayload {
    None,
    Param { word_7: u16, word_9: u16 },
    Tail { word_7: u16, bytes: [u8; 32] },
}

/// Decodes local status updates and preserves their presentation arguments. Legacy anchor: 0x004ec070.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cCombatStatus {
    pub status_id: u16,      // packed +1 bits 0..14
    pub active: bool,        // packed +1 bit 15
    pub duration_ticks: i32, // +3 i32 LE
    pub payload: CombatStatusPayload,
}

impl S2cCombatStatus {
    pub const SHORT_OPCODE: u8 = S2cOpcode::CombatStatusShort as u8;
    pub const PARAM_OPCODE: u8 = S2cOpcode::CombatStatusWithParam as u8;
    pub const TAIL_OPCODE: u8 = S2cOpcode::CombatStatusWithTail as u8;
    pub const SHORT_PACKET_SIZE: usize = 7;
    pub const PARAM_PACKET_SIZE: usize = 11;
    pub const TAIL_PACKET_SIZE: usize = 41;
}

impl GamePacket for S2cCombatStatus {
    #[inline]
    fn opcode(&self) -> u8 {
        match self.payload {
            CombatStatusPayload::None => Self::SHORT_OPCODE,
            CombatStatusPayload::Param { .. } => Self::PARAM_OPCODE,
            CombatStatusPayload::Tail { .. } => Self::TAIL_OPCODE,
        }
    }
}

impl EncodePacket for S2cCombatStatus {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if self.status_id > 0x7fff {
            return Err(ProtocolError::InvalidField(
                "status_id exceeds 15-bit range",
            ));
        }
        let packed = self.status_id | if self.active { 0x8000 } else { 0 };
        writer.write_u8(self.opcode());
        writer.write_u16_le(packed);
        writer.write_i32_le(self.duration_ticks);
        match self.payload {
            CombatStatusPayload::None => {}
            CombatStatusPayload::Param { word_7, word_9 } => {
                writer.write_u16_le(word_7);
                writer.write_u16_le(word_9);
            }
            CombatStatusPayload::Tail { word_7, bytes } => {
                writer.write_u16_le(word_7);
                writer.write_bytes(&bytes);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cCombatStatus {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if !matches!(
            op,
            Self::SHORT_OPCODE | Self::PARAM_OPCODE | Self::TAIL_OPCODE
        ) {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let packed = reader.read_u16_le()?;
        let duration_ticks = reader.read_i32_le()?;
        let payload = match op {
            Self::SHORT_OPCODE => CombatStatusPayload::None,
            Self::PARAM_OPCODE => CombatStatusPayload::Param {
                word_7: reader.read_u16_le()?,
                word_9: reader.read_u16_le()?,
            },
            Self::TAIL_OPCODE => CombatStatusPayload::Tail {
                word_7: reader.read_u16_le()?,
                bytes: reader.read_fixed_array::<32>()?,
            },
            _ => unreachable!(),
        };
        Ok(Self {
            status_id: packed & 0x7fff,
            active: (packed & 0x8000) != 0,
            duration_ticks,
            payload,
        })
    }
}

/// Decodes the numeric combat feedback payload without modifying entity health. Legacy anchor: 0x004eabe0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cCombatFeedback {
    pub opcode: u8,        // 0x35, 0x36, or 0x37
    pub target_dw_id: u32, // +1 u32 LE
    pub amount: i32,       // +5 i32 LE
    pub raw_kind: u8,      // +9 u8 (preserved losslessly for 0x37 round-trips)
}

impl S2cCombatFeedback {
    pub const HIT_OPCODE: u8 = S2cOpcode::CombatFeedbackHit as u8;
    pub const POPUP_OPCODE: u8 = S2cOpcode::CombatFeedbackPopup as u8;
    pub const EXP_OPCODE: u8 = S2cOpcode::CombatFeedbackExp as u8;
    pub const PACKET_SIZE: usize = 10;

    /// Returns `5` (experience) when `opcode == 0x37` (`0x004ead00`), else `self.raw_kind`.
    #[must_use]
    pub const fn effective_kind(&self) -> u8 {
        if self.opcode == Self::EXP_OPCODE {
            5
        } else {
            self.raw_kind
        }
    }

    const fn is_valid_opcode(opcode: u8) -> bool {
        matches!(
            opcode,
            Self::HIT_OPCODE | Self::POPUP_OPCODE | Self::EXP_OPCODE
        )
    }
}

impl GamePacket for S2cCombatFeedback {
    #[inline]
    fn opcode(&self) -> u8 {
        self.opcode
    }
}

impl EncodePacket for S2cCombatFeedback {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if !Self::is_valid_opcode(self.opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(self.opcode));
        }
        writer.write_u8(self.opcode);
        writer.write_u32_le(self.target_dw_id);
        writer.write_i32_le(self.amount);
        writer.write_u8(self.raw_kind);
        Ok(())
    }
}

impl DecodePacket for S2cCombatFeedback {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if !Self::is_valid_opcode(opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        let target_dw_id = reader.read_u32_le()?;
        let amount = reader.read_i32_le()?;
        let raw_kind = reader.read_u8()?;
        Ok(Self {
            opcode,
            target_dw_id,
            amount,
            raw_kind,
        })
    }
}
