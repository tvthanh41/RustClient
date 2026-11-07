use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Gói tin hiển thị thông điệp kênh Chat / Thông báo hệ thống từ Server (`S2C_PlayerShowChat`, Opcode `0x28`).
///
/// Trích xuất từ nhị phân Server 2021 tại `KPlayerChat::SendSystemInfo` (`VA 0x00652256`):
/// - Độ dài biến thiên: `14 + msg_bytes.len()` bytes (`wLength = 13 + msg_bytes.len()`).
/// - `+0x00`: `u8 opcode = 0x28`
/// - `+0x01..+0x03`: `u16 wLength` (`total_len - 1`, Little-Endian)
/// - `+0x03`: `u8 channel` (Kênh chat: 0 = Lân cận, 1 = Thế giới, 2 = Đội, 3 = Bang...)
/// - `+0x04`: `u8 sub_channel`
/// - `+0x05`: `u8 msg_type` (Loại tin: 9 = System Info, 0 = Player Chat...)
/// - `+0x06..+0x0a`: `u32 color` (Mã màu ARGB hiển thị)
/// - `+0x0a`: `u8 flag1`
/// - `+0x0b`: `u8 flag2`
/// - `+0x0c..+0x0e`: `u16 reserved`
/// - `+0x0e..`: `msg` (chuỗi văn bản mã hóa TCVN3)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerShowChat {
    pub channel: u8,
    pub sub_channel: u8,
    pub msg_type: u8,
    pub color: u32,
    pub flag1: u8,
    pub flag2: u8,
    pub reserved: u16,
    pub msg: String,
}

impl S2cPlayerShowChat {
    pub const OPCODE: u8 = S2cOpcode::PlayerShowChat as u8;
    pub const HEADER_SIZE: usize = 14;

    #[inline]
    pub fn new(channel: u8, color: u32, msg: impl Into<String>) -> Self {
        Self {
            channel,
            sub_channel: 0,
            msg_type: 0,
            color,
            flag1: 0,
            flag2: 0,
            reserved: 0,
            msg: msg.into(),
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
        writer.write_u8(Self::OPCODE);
        let mut msg_bytes = jx2_data::utf8_to_tcvn3(&self.msg);
        msg_bytes.push(0); // SO2GameSvrD @ 0x00652256: wLength = 14 + strlen; total_len = 15 + strlen
        let total_len = Self::HEADER_SIZE + msg_bytes.len();
        let w_len = (total_len - 1) as u16;

        writer.write_u16_le(w_len);
        writer.write_u8(self.channel);
        writer.write_u8(self.sub_channel);
        writer.write_u8(self.msg_type);
        writer.write_u32_le(self.color);
        writer.write_u8(self.flag1);
        writer.write_u8(self.flag2);
        writer.write_u16_le(self.reserved);
        writer.write_bytes(&msg_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerShowChat {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }

        let w_len = reader.read_u16_le()? as usize;
        let total_len = w_len + 1;
        if total_len < Self::HEADER_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::HEADER_SIZE,
                actual: total_len,
            });
        }

        let channel = reader.read_u8()?;
        let sub_channel = reader.read_u8()?;
        let msg_type = reader.read_u8()?;
        let color = reader.read_u32_le()?;
        let flag1 = reader.read_u8()?;
        let flag2 = reader.read_u8()?;
        let reserved = reader.read_u16_le()?;

        let msg_len = total_len - Self::HEADER_SIZE;
        let msg = if msg_len > 0 {
            let raw_bytes = reader.read_bytes(msg_len)?;
            let trimmed = if let Some((&0, rest)) = raw_bytes.split_last() {
                rest
            } else {
                raw_bytes
            };
            jx2_data::tcvn3_to_utf8(trimmed)
        } else {
            String::new()
        };

        Ok(Self {
            channel,
            sub_channel,
            msg_type,
            color,
            flag1,
            flag2,
            reserved,
            msg,
        })
    }
}

/// Các lệnh con (Sub-Opcode) của gói tin Tổ đội `C2S_Team` (`0x2a`)
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00668b88..0x00668da2`:
/// Server giới hạn `btSubCmd <= 12` (`0x0c`), kiểm tra `cmp $0xc, %eax; ja reject`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TeamSubCmd {
    /// 0: Tạo tổ đội mới
    CreateTeam = 0,
    /// 1: Xin gia nhập tổ đội của người khác
    ApplyJoin = 1,
    /// 2: Mời người khác vào tổ đội
    InviteJoin = 2,
    /// 3: Phản hồi đơn xin gia nhập (đồng ý/từ chối)
    ReplyApply = 3,
    /// 4: Phản hồi lời mời gia nhập (đồng ý/từ chối)
    ReplyInvite = 4,
    /// 5: Tự rời khỏi tổ đội
    LeaveTeam = 5,
    /// 6: Đội trưởng trục xuất thành viên
    KickMember = 6,
    /// 7: Nhường chức vị đội trưởng
    TransferLeader = 7,
    /// 8: Đội trưởng giải tán tổ đội
    DismissTeam = 8,
    /// 9: Thiết lập chế độ chia sẻ vật phẩm rơi (Tự do, Luân phiên...)
    SetPickupMode = 9,
    /// 10: Bật/tắt trạng thái PK đi theo đội trưởng
    SetPkFollow = 10,
    /// 11: Yêu cầu cập nhật thông tin đội
    QueryTeamInfo = 11,
    /// 12: Thiết lập trạng thái chiêu mộ thành viên
    SetRecruitState = 12,
}

impl TryFrom<u8> for TeamSubCmd {
    type Error = ProtocolError;

    #[inline]
    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0 => Ok(Self::CreateTeam),
            1 => Ok(Self::ApplyJoin),
            2 => Ok(Self::InviteJoin),
            3 => Ok(Self::ReplyApply),
            4 => Ok(Self::ReplyInvite),
            5 => Ok(Self::LeaveTeam),
            6 => Ok(Self::KickMember),
            7 => Ok(Self::TransferLeader),
            8 => Ok(Self::DismissTeam),
            9 => Ok(Self::SetPickupMode),
            10 => Ok(Self::SetPkFollow),
            11 => Ok(Self::QueryTeamInfo),
            12 => Ok(Self::SetRecruitState),
            invalid => Err(ProtocolError::InvalidSubOpcode {
                opcode: C2sOpcode::Team as u8,
                sub_opcode: invalid,
            }),
        }
    }
}

/// Gói tin lệnh thao tác Tổ đội (`C2S_Team`, Opcode `0x2a`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00668b88`:
/// - Kích thước cố định: đúng **10 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x2a`
/// - `+0x01`: `u8 sub_cmd` (0..=12)
/// - `+0x02..+0x06`: `i32 param1` (Target ID / Player ID)
/// - `+0x06..+0x0a`: `i32 param2` (Flag chấp nhận / Chế độ / Extra)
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

    /// Lệnh tạo đội mới
    #[inline]
    pub const fn create_team() -> Self {
        Self::new(TeamSubCmd::CreateTeam, 0, 0)
    }

    /// Lệnh mời người chơi gia nhập đội
    #[inline]
    pub const fn invite_player(target_player_id: i32) -> Self {
        Self::new(TeamSubCmd::InviteJoin, target_player_id, 0)
    }

    /// Lệnh xin gia nhập đội của người chơi khác
    #[inline]
    pub const fn apply_to_team(leader_player_id: i32) -> Self {
        Self::new(TeamSubCmd::ApplyJoin, leader_player_id, 0)
    }

    /// Lệnh phản hồi lời mời vào đội (accept: true = đồng ý, false = từ chối)
    #[inline]
    pub const fn reply_invite(leader_player_id: i32, accept: bool) -> Self {
        Self::new(
            TeamSubCmd::ReplyInvite,
            leader_player_id,
            if accept { 1 } else { 0 },
        )
    }

    /// Lệnh rời đội
    #[inline]
    pub const fn leave_team() -> Self {
        Self::new(TeamSubCmd::LeaveTeam, 0, 0)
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

/// Gói tin Server đồng bộ danh sách và trạng thái Tổ đội (`S2C_TeamSync`, Opcode `0x39`).
///
/// Trích xuất từ nhị phân 2021 tại `VA 0x0064d4f0`:
/// - Kích thước biến thiên: `wLength` tại offset 1.
/// - `+0x00`: `u8 opcode = 0x39`
/// - `+0x01..+0x03`: `u16 wLength` (`total_len - 1`)
/// - `+0x03`: `u8 team_state`
/// - `+0x04`: `u8 member_count`
/// - `+0x05`: `u8 leader_idx`
/// - `+0x06`: `u8 pickup_mode`
/// - `+0x07..`: `payload: Vec<u8>` (thông tin các thành viên trong đội)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cTeamSync {
    pub team_state: u8,
    pub member_count: u8,
    pub leader_idx: u8,
    pub pickup_mode: u8,
    pub payload: Vec<u8>,
}

impl S2cTeamSync {
    pub const OPCODE: u8 = S2cOpcode::TeamSync as u8;
    pub const HEADER_SIZE: usize = 7;

    #[inline]
    pub const fn new(
        team_state: u8,
        member_count: u8,
        leader_idx: u8,
        pickup_mode: u8,
        payload: Vec<u8>,
    ) -> Self {
        Self {
            team_state,
            member_count,
            leader_idx,
            pickup_mode,
            payload,
        }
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
        writer.write_u8(Self::OPCODE);
        let total_len = Self::HEADER_SIZE + self.payload.len();
        let w_len = (total_len - 1) as u16;
        writer.write_u16_le(w_len);
        writer.write_u8(self.team_state);
        writer.write_u8(self.member_count);
        writer.write_u8(self.leader_idx);
        writer.write_u8(self.pickup_mode);
        if !self.payload.is_empty() {
            writer.write_bytes(&self.payload);
        }
        Ok(())
    }
}

impl DecodePacket for S2cTeamSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        let w_len = reader.read_u16_le()? as usize;
        let total_len = w_len + 1;
        if total_len < Self::HEADER_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::HEADER_SIZE,
                actual: total_len,
            });
        }
        let team_state = reader.read_u8()?;
        let member_count = reader.read_u8()?;
        let leader_idx = reader.read_u8()?;
        let pickup_mode = reader.read_u8()?;
        let payload_len = total_len - Self::HEADER_SIZE;
        let payload = if payload_len > 0 {
            reader.read_bytes(payload_len)?.to_vec()
        } else {
            Vec::new()
        };

        Ok(Self {
            team_state,
            member_count,
            leader_idx,
            pickup_mode,
            payload,
        })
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

    #[inline]
    pub const fn new(sub_opcode: u8, param: u32) -> Self {
        Self { sub_opcode, param }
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

    #[inline]
    pub const fn new(sub_opcode: u8, param1: u32, param2: u32) -> Self {
        Self {
            sub_opcode,
            param1,
            param2,
        }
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

