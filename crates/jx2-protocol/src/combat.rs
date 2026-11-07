use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Gói tin đồng bộ cấp độ kỹ năng từ Server về Client (`S2C_SkillLevelSync`, Opcode `0x3b`).
///
/// Trích xuất từ nhị phân gốc 2021 tại `VA 0x0064e132`:
/// - Kích thước cố định: đúng **7 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x3b`
/// - `+0x01..+0x05`: `i32 nSkillID` (Little-Endian)
/// - `+0x05..+0x07`: `u16 wSkillLevel` (Little-Endian)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSkillLevelSync {
    pub skill_id: i32,
    pub skill_level: u16,
}

impl S2cSkillLevelSync {
    pub const OPCODE: u8 = S2cOpcode::SkillLevelSync as u8;
    pub const PACKET_SIZE: usize = 7;

    #[inline]
    pub const fn new(skill_id: i32, skill_level: u16) -> Self {
        Self {
            skill_id,
            skill_level,
        }
    }
}

impl GamePacket for S2cSkillLevelSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSkillLevelSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i32_le(self.skill_id);
        writer.write_u16_le(self.skill_level);
        Ok(())
    }
}

impl DecodePacket for S2cSkillLevelSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let skill_id = reader.read_i32_le()?;
        let skill_level = reader.read_u16_le()?;
        Ok(Self {
            skill_id,
            skill_level,
        })
    }
}

/// Gói tin đồng bộ điểm kinh nghiệm / độ thuần thục & cấp cộng thêm của kỹ năng (`S2C_SkillExpSync`, Opcode `0x44`).
///
/// Trích xuất từ nhị phân gốc 2021 tại `VA 0x0064e0be`:
/// - Kích thước cố định: đúng **9 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x44`
/// - `+0x01..+0x05`: `i32 nSkillID` (Little-Endian)
/// - `+0x05..+0x07`: `u16 wSkillLevel` (Little-Endian)
/// - `+0x07..+0x09`: `u16 wAddLevel` (Little-Endian, cấp cộng thêm từ trang bị/bí kíp `GetSkillAddLevel`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cSkillExpSync {
    pub skill_id: i32,
    pub skill_level: u16,
    pub add_level: u16,
}

impl S2cSkillExpSync {
    pub const OPCODE: u8 = S2cOpcode::SkillExpSync as u8;
    pub const PACKET_SIZE: usize = 9;

    #[inline]
    pub const fn new(skill_id: i32, skill_level: u16, add_level: u16) -> Self {
        Self {
            skill_id,
            skill_level,
            add_level,
        }
    }
}

impl GamePacket for S2cSkillExpSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSkillExpSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_i32_le(self.skill_id);
        writer.write_u16_le(self.skill_level);
        writer.write_u16_le(self.add_level);
        Ok(())
    }
}

impl DecodePacket for S2cSkillExpSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let skill_id = reader.read_i32_le()?;
        let skill_level = reader.read_u16_le()?;
        let add_level = reader.read_u16_le()?;
        Ok(Self {
            skill_id,
            skill_level,
            add_level,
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

/// Gói tin xuất hiện vật thể mặt đất / vật phẩm rơi (`S2C_ObjAddSync`, Opcode `0x2b`).
///
/// Trích xuất từ nhị phân gốc 2021 tại `VA 0x0064ae3e`:
/// - Kích thước cố định: đúng **21 bytes** (`0x15`, `#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x2b`
/// - `+0x01`: `u8 obj_kind` (loại vật thể: vật phẩm rơi, tiền, bẫy, rương...)
/// - `+0x02`: `u8 state` (trạng thái hiển thị/nhặt)
/// - `+0x03..+0x05`: `u16 template_id` (ID mẫu vật phẩm hoặc ID đồ họa)
/// - `+0x05..+0x09`: `i32 map_x` (Tọa độ x trên bản đồ)
/// - `+0x09..+0x0d`: `i32 map_y` (Tọa độ y trên bản đồ)
/// - `+0x0d..+0x11`: `u32 obj_id` (Định danh duy nhất của thực thể vật thể)
/// - `+0x11..+0x15`: `u32 extra_param` (Tham số mở rộng: số lượng tiền, stack count...)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cObjAddSync {
    pub obj_kind: u8,
    pub state: u8,
    pub template_id: u16,
    pub map_x: i32,
    pub map_y: i32,
    pub obj_id: u32,
    pub extra_param: u32,
}

impl S2cObjAddSync {
    pub const OPCODE: u8 = S2cOpcode::ObjAddSync as u8;
    pub const PACKET_SIZE: usize = 21;

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        obj_kind: u8,
        state: u8,
        template_id: u16,
        map_x: i32,
        map_y: i32,
        obj_id: u32,
        extra_param: u32,
    ) -> Self {
        Self {
            obj_kind,
            state,
            template_id,
            map_x,
            map_y,
            obj_id,
            extra_param,
        }
    }
}

impl GamePacket for S2cObjAddSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cObjAddSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.obj_kind);
        writer.write_u8(self.state);
        writer.write_u16_le(self.template_id);
        writer.write_i32_le(self.map_x);
        writer.write_i32_le(self.map_y);
        writer.write_u32_le(self.obj_id);
        writer.write_u32_le(self.extra_param);
        Ok(())
    }
}

impl DecodePacket for S2cObjAddSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }

        let obj_kind = reader.read_u8()?;
        let state = reader.read_u8()?;
        let template_id = reader.read_u16_le()?;
        let map_x = reader.read_i32_le()?;
        let map_y = reader.read_i32_le()?;
        let obj_id = reader.read_u32_le()?;
        let extra_param = reader.read_u32_le()?;

        Ok(Self {
            obj_kind,
            state,
            template_id,
            map_x,
            map_y,
            obj_id,
            extra_param,
        })
    }
}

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
