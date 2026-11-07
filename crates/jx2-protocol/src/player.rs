use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;

/// Giới tính nhân vật trong Võ Lâm Truyền Kỳ 2
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleSex {
    Male = 0,
    Female = 1,
}

impl From<RoleSex> for u8 {
    #[inline]
    fn from(s: RoleSex) -> Self {
        s as u8
    }
}

/// Hệ Ngũ Hành (Kim, Mộc, Thủy, Hỏa, Thổ)
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FiveElementsSeries {
    Metal = 0, // Hệ Kim
    Wood = 1,  // Hệ Mộc
    Water = 2, // Hệ Thủy
    Fire = 3,  // Hệ Hỏa
    Earth = 4, // Hệ Thổ
    None = 5,
}

impl From<FiveElementsSeries> for u8 {
    #[inline]
    fn from(s: FiveElementsSeries) -> Self {
        s as u8
    }
}

/// Mã hóa giới tính và hệ ngũ hành thành 1 byte (`(Sex & 0x0F) | (Series << 4)`)
#[inline]
pub fn encode_sex_and_series(sex: RoleSex, series: FiveElementsSeries) -> u8 {
    (sex as u8 & 0x0F) | ((series as u8) << 4)
}

/// Giải mã byte gộp thành giới tính và hệ ngũ hành
#[inline]
pub fn decode_sex_and_series(b: u8) -> (RoleSex, FiveElementsSeries) {
    let sex = if (b & 0x0F) == 1 {
        RoleSex::Female
    } else {
        RoleSex::Male
    };
    let series = match (b >> 4) & 0x0F {
        0 => FiveElementsSeries::Metal,
        1 => FiveElementsSeries::Wood,
        2 => FiveElementsSeries::Water,
        3 => FiveElementsSeries::Fire,
        4 => FiveElementsSeries::Earth,
        _ => FiveElementsSeries::None,
    };
    (sex, series)
}

/// Gói tin `S2C_CurPlayerSync` (`0x22`, 14 bytes)
///
/// Gửi thông tin định danh nhân vật hiện tại của người chơi sau khi đăng nhập / vào game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cCurPlayerSync {
    pub player_id: u32,
    pub status_param: u32,
    pub camp_flag: u8,
    pub reserved: [u8; 4],
}

impl GamePacket for S2cCurPlayerSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x22
    }
}

impl EncodePacket for S2cCurPlayerSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.player_id);
        writer.write_u32_le(self.status_param);
        writer.write_u8(self.camp_flag);
        writer.write_fixed_array(self.reserved);
        Ok(())
    }
}

impl DecodePacket for S2cCurPlayerSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x22 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x22,
                actual: opcode as usize,
            });
        }
        let player_id = reader.read_u32_le()?;
        let status_param = reader.read_u32_le()?;
        let camp_flag = reader.read_u8()?;
        let reserved = reader.read_fixed_array::<4>()?;
        Ok(Self {
            player_id,
            status_param,
            camp_flag,
            reserved,
        })
    }
}

/// Gói tin `S2C_PlayerNormalSync` (`0x23`, 273 bytes chuẩn 2021)
///
/// Đồng bộ toàn diện thông tin nhân vật của người chơi: Kinh nghiệm 64-bit (`nExp`),
/// 5 chỉ số tiềm năng cơ bản và hiện tại, vị trí bản đồ, tiền bạc và các chuỗi danh xưng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerNormalSync {
    pub player_id: u32,
    pub sex: RoleSex,
    pub series: FiveElementsSeries,
    pub level: u8,
    pub raw_09_0c: [u8; 4],
    /// Kinh nghiệm người chơi 64-bit chuẩn 2021 (VA 0x00648bae offset +0x0d)
    pub exp: i64,
    /// Điểm tiềm năng chưa cộng
    pub remain_point: u16,
    // 5 chỉ số cơ bản gốc
    pub base_strength: u16,
    pub base_dexterity: u16,
    pub base_vitality: u16,
    pub base_energy: u16,
    pub base_insight: u16,
    // 5 chỉ số hiện tại (đã cộng trang bị/buff)
    pub cur_strength: u16,
    pub cur_dexterity: u16,
    pub cur_vitality: u16,
    pub cur_energy: u16,
    pub cur_insight: u16,
    // Trạng thái PK & Phe phái
    pub pk_value: i32,
    pub cur_pk: u8,
    pub fight_mode: u8,
    pub camp: u8,
    pub tong_rank: u8,
    pub reserved_33: [u8; 2],
    // Vị trí không gian
    pub map_x: i32,
    pub map_y: i32,
    pub sub_world_id: u16,
    // Tiền tệ
    pub money: i32,
    pub save_money: i32,
    // Chuỗi thông tin TCVN3 (tự động chuyển sang UTF-8)
    pub tong_name: String,
    pub tong_title: String,
    pub tong_camp: u8,
    pub repute: i32,
    pub title: String,
    pub name: String,
    pub nick_name: String,
    // 37 bytes trường mở rộng phiên bản 2021
    pub extended_fields: [u8; 37],
}

impl GamePacket for S2cPlayerNormalSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x23
    }
}

impl EncodePacket for S2cPlayerNormalSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        // wLength tại +0x01: 272 (0x0110)
        writer.write_u16_le(272);
        writer.write_u32_le(self.player_id);
        writer.write_u8(encode_sex_and_series(self.sex, self.series));
        writer.write_u8(self.level);
        writer.write_fixed_array(self.raw_09_0c);
        writer.write_i64_le(self.exp);
        writer.write_u16_le(self.remain_point);

        // 5 chỉ số cơ bản
        writer.write_u16_le(self.base_strength);
        writer.write_u16_le(self.base_dexterity);
        writer.write_u16_le(self.base_vitality);
        writer.write_u16_le(self.base_energy);
        writer.write_u16_le(self.base_insight);

        // 5 chỉ số hiện tại
        writer.write_u16_le(self.cur_strength);
        writer.write_u16_le(self.cur_dexterity);
        writer.write_u16_le(self.cur_vitality);
        writer.write_u16_le(self.cur_energy);
        writer.write_u16_le(self.cur_insight);

        // PK & Phe
        writer.write_i32_le(self.pk_value);
        writer.write_u8(self.cur_pk);
        writer.write_u8(self.fight_mode);
        writer.write_u8(self.camp);
        writer.write_u8(self.tong_rank);
        writer.write_fixed_array(self.reserved_33);

        // Bản đồ
        writer.write_i32_le(self.map_x);
        writer.write_i32_le(self.map_y);
        writer.write_u16_le(self.sub_world_id);

        // Tiền tệ
        writer.write_i32_le(self.money);
        writer.write_i32_le(self.save_money);

        // Chuỗi cố định char[32]
        writer.write_fixed_tcvn3_str(&self.tong_name, 32);
        writer.write_fixed_tcvn3_str(&self.tong_title, 32);
        writer.write_u8(self.tong_camp);
        writer.write_i32_le(self.repute);
        writer.write_fixed_tcvn3_str(&self.title, 32);
        writer.write_fixed_tcvn3_str(&self.name, 32);
        writer.write_fixed_tcvn3_str(&self.nick_name, 32);

        // Mở rộng 2021
        writer.write_fixed_array(self.extended_fields);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerNormalSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x23 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x23,
                actual: opcode as usize,
            });
        }
        let w_len = reader.read_u16_le()?;
        if w_len != 272 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 272,
                actual: w_len as usize,
            });
        }
        let player_id = reader.read_u32_le()?;
        let sex_series_byte = reader.read_u8()?;
        let (sex, series) = decode_sex_and_series(sex_series_byte);
        let level = reader.read_u8()?;
        let raw_09_0c = reader.read_fixed_array::<4>()?;
        let exp = reader.read_i64_le()?;
        let remain_point = reader.read_u16_le()?;

        let base_strength = reader.read_u16_le()?;
        let base_dexterity = reader.read_u16_le()?;
        let base_vitality = reader.read_u16_le()?;
        let base_energy = reader.read_u16_le()?;
        let base_insight = reader.read_u16_le()?;

        let cur_strength = reader.read_u16_le()?;
        let cur_dexterity = reader.read_u16_le()?;
        let cur_vitality = reader.read_u16_le()?;
        let cur_energy = reader.read_u16_le()?;
        let cur_insight = reader.read_u16_le()?;

        let pk_value = reader.read_i32_le()?;
        let cur_pk = reader.read_u8()?;
        let fight_mode = reader.read_u8()?;
        let camp = reader.read_u8()?;
        let tong_rank = reader.read_u8()?;
        let reserved_33 = reader.read_fixed_array::<2>()?;

        let map_x = reader.read_i32_le()?;
        let map_y = reader.read_i32_le()?;
        let sub_world_id = reader.read_u16_le()?;

        let money = reader.read_i32_le()?;
        let save_money = reader.read_i32_le()?;

        let tong_name = reader.read_fixed_tcvn3_str(32)?;
        let tong_title = reader.read_fixed_tcvn3_str(32)?;
        let tong_camp = reader.read_u8()?;
        let repute = reader.read_i32_le()?;
        let title = reader.read_fixed_tcvn3_str(32)?;
        let name = reader.read_fixed_tcvn3_str(32)?;
        let nick_name = reader.read_fixed_tcvn3_str(32)?;

        let extended_fields = reader.read_fixed_array::<37>()?;

        Ok(Self {
            player_id,
            sex,
            series,
            level,
            raw_09_0c,
            exp,
            remain_point,
            base_strength,
            base_dexterity,
            base_vitality,
            base_energy,
            base_insight,
            cur_strength,
            cur_dexterity,
            cur_vitality,
            cur_energy,
            cur_insight,
            pk_value,
            cur_pk,
            fight_mode,
            camp,
            tong_rank,
            reserved_33,
            map_x,
            map_y,
            sub_world_id,
            money,
            save_money,
            tong_name,
            tong_title,
            tong_camp,
            repute,
            title,
            name,
            nick_name,
            extended_fields,
        })
    }
}

/// Gói tin `S2C_PlayerAttrSync` (`0x32`, 6 bytes)
///
/// Đồng bộ giá trị 1 thuộc tính đơn lẻ của người chơi (Sinh lực, Nội lực, Thể lực, v.v.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerAttrSync {
    pub attr_id: u8,
    pub value: i32,
}

impl GamePacket for S2cPlayerAttrSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x32
    }
}

impl EncodePacket for S2cPlayerAttrSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.attr_id);
        writer.write_i32_le(self.value);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerAttrSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x32 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x32,
                actual: opcode as usize,
            });
        }
        let attr_id = reader.read_u8()?;
        let value = reader.read_i32_le()?;
        Ok(Self { attr_id, value })
    }
}

/// Gói tin `S2C_PlayerAttr2Sync` (`0x33`, 10 bytes)
///
/// Đồng bộ cặp 2 giá trị thuộc tính (ví dụ: `(CurrentLife, MaxLife)` hoặc `(CurrentMana, MaxMana)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerAttr2Sync {
    pub sub_type: u8,
    pub val1: i32,
    pub val2: i32,
}

impl GamePacket for S2cPlayerAttr2Sync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x33
    }
}

impl EncodePacket for S2cPlayerAttr2Sync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.sub_type);
        writer.write_i32_le(self.val1);
        writer.write_i32_le(self.val2);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerAttr2Sync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x33 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x33,
                actual: opcode as usize,
            });
        }
        let sub_type = reader.read_u8()?;
        let val1 = reader.read_i32_le()?;
        let val2 = reader.read_i32_le()?;
        Ok(Self {
            sub_type,
            val1,
            val2,
        })
    }
}

/// Gói tin `C2S_PlayerAddProperty` (`0x28`, 11 bytes)
///
/// Client gửi lệnh phân bổ điểm tiềm năng vào 5 thuộc tính:
/// Sức mạnh, Thân pháp, Gân cốt, Nội công, Linh hoạt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerAddProperty {
    pub add_strength: i16,
    pub add_vitality: i16,
    pub add_dexterity: i16,
    pub add_energy: i16,
    pub add_insight: i16,
}

impl C2sPlayerAddProperty {
    /// Khởi tạo gói tin cộng điểm tiềm năng kèm kiểm tra điều kiện an toàn
    /// theo GameServer (mỗi giá trị cộng thêm phải >= 0 và < 1000 như tại VA 0x006681fa).
    /// Thứ tự thuộc tính trong SO2GameSvrD @ 0x006681d8:
    /// 0: Sức mạnh (Strength, +0x01), 1: Gân cốt (Vitality, +0x03),
    /// 2: Thân pháp (Dexterity, +0x05), 3: Nội công (Energy, +0x07), 4: Linh hoạt (Insight, +0x09).
    pub fn new(
        add_strength: i16,
        add_vitality: i16,
        add_dexterity: i16,
        add_energy: i16,
        add_insight: i16,
    ) -> Result<Self, ProtocolError> {
        let vals = [
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        ];
        for &v in &vals {
            if !(0..1000).contains(&v) {
                return Err(ProtocolError::InvalidField(
                    "add property value must be in range 0..1000",
                ));
            }
        }
        Ok(Self {
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        })
    }
}

impl GamePacket for C2sPlayerAddProperty {
    #[inline]
    fn opcode(&self) -> u8 {
        0x28
    }
}

impl EncodePacket for C2sPlayerAddProperty {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_i16_le(self.add_strength);
        writer.write_i16_le(self.add_vitality);
        writer.write_i16_le(self.add_dexterity);
        writer.write_i16_le(self.add_energy);
        writer.write_i16_le(self.add_insight);
        Ok(())
    }
}

impl DecodePacket for C2sPlayerAddProperty {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x28 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x28,
                actual: opcode as usize,
            });
        }
        let add_strength = reader.read_i16_le()?;
        let add_vitality = reader.read_i16_le()?;
        let add_dexterity = reader.read_i16_le()?;
        let add_energy = reader.read_i16_le()?;
        let add_insight = reader.read_i16_le()?;
        Ok(Self {
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        })
    }
}
