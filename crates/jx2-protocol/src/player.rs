use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;

/// Sex of a `0x23` `S2C_PlayerNormalSync` identity byte (`KNpc+0xa9`).
///
/// Wire values are `1 = male`, `2 = female`: `FUN_004e2a90` copies `packet+0x07` to
/// `npc+0xa9` (`0x004e2bde..0x004e2be1`), the name builder treats `npc+0xa9 == 1` as male
/// (`0x0049aab3..0x0049aabd`), and the `FUN_00495660` four-way body-template factory stamps
/// `npc+0xa9 = 1` for the `STR_G_MAN_*` templates and `2` for the `STR_G_WOMAN_*` ones.
/// The packet field itself stays a raw `u8` so an anomalous legacy value never rejects
/// the whole spawn packet; interpret it through [`RoleSex::from_wire`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleSex {
    Male = 1,
    Female = 2,
}

impl RoleSex {
    /// Interprets the raw `0x23` `+0x07` sex byte.
    ///
    /// Returns `None` for `0` and every other non-wire value; the consumer decides the
    /// fallback. This is a pure interpretation helper — the packet field keeps the raw
    /// byte and no value is ever fabricated from it.
    #[inline]
    #[must_use]
    pub const fn from_wire(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Male),
            2 => Some(Self::Female),
            _ => None,
        }
    }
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

/// Gói tin `S2C_PlayerNormalSync` (`0x23`, 273 bytes chuẩn 2021)
///
/// Identity header (`+0x07..+0x0c`) carries **three distinct bytes** per `FUN_004e2a90`
/// (`z_unpacked.exe`): `+0x07` sex (`KNpc+0xa9`), `+0x08` body-figure selector
/// (`KNpc+0xa8`), `+0x09` level (`KNpc+0xae`). **No five-element series is transmitted
/// by `0x23`** — the handler never reads one, so the old packed
/// `(sex & 0x0F) | (series << 4)` layout was wrong (review HIGH-1, `Task-11-05-01`).
///
/// The rest of the layout was re-derived from `FUN_004e2a90`: the client reads a
/// 5 x `u16` stat block at `+0x15..+0x1f`, then four 32-bit fields (`+0x1f`, `+0x23` =
/// current life via attribute 2, `+0x27`, `+0x2b` = current mana via attribute `0xf`),
/// three `u16` fields, and the map/money/string blocks. The previous
/// `remain_point + 10 x u16 stats + PK` split misaligned everything from `+0x15` onward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerNormalSync {
    pub player_id: u32,
    /// `+0x07` raw sex byte (`KNpc+0xa9`): wire `1 = male`, `2 = female`; other values
    /// are preserved verbatim (see [`RoleSex::from_wire`]).
    pub sex: u8,
    /// `+0x08` body-figure selector (`KNpc+0xa8`, `0..3`). The client's `FUN_00495660`
    /// template factory defaults out-of-range values to figure `0`; the decoder keeps
    /// the raw byte and the consumer clamps (`Task-11-06`).
    pub figure: u8,
    /// `+0x09` level byte (`KNpc+0xae`; the client sign-extends the byte into a word).
    pub level: u8,
    /// `m_Camp` (`+0x0a`).
    pub camp: u8,
    pub raw_0b: u8,
    pub raw_0c: u8,
    /// 64-bit experience (`+0x0d`, read as two dwords by the client).
    pub exp: i64,
    /// Five `u16` stats at `+0x15..+0x1f` (semantics not individually confirmed).
    pub stat_15: u16,
    pub stat_17: u16,
    pub stat_19: u16,
    pub stat_1b: u16,
    pub stat_1d: u16,
    pub field_1f: u32,
    /// Current life (`+0x23`, applied as attribute 2 by the client).
    pub life: u32,
    pub field_27: u32,
    /// Current mana (`+0x2b`, applied as attribute `0xf` by the client).
    pub mana: u32,
    pub field_2f: u16,
    pub field_31: u16,
    pub field_33: u16,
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
    /// `+0x87` dword (guild figure/emblem word).
    pub tong_field: u32,
    /// `+0x8b` byte (guild flag).
    pub tong_flag: u8,
    pub title: String,
    pub name: String,
    pub nick_name: String,
    /// 37 bytes trường mở rộng phiên bản 2021 (`+0xec..+0x111`).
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
        // Identity header: sex +0x07, figure +0x08, level +0x09 (distinct bytes).
        writer.write_u8(self.sex);
        writer.write_u8(self.figure);
        writer.write_u8(self.level);
        writer.write_u8(self.camp);
        writer.write_u8(self.raw_0b);
        writer.write_u8(self.raw_0c);
        writer.write_i64_le(self.exp);

        writer.write_u16_le(self.stat_15);
        writer.write_u16_le(self.stat_17);
        writer.write_u16_le(self.stat_19);
        writer.write_u16_le(self.stat_1b);
        writer.write_u16_le(self.stat_1d);

        writer.write_u32_le(self.field_1f);
        writer.write_u32_le(self.life);
        writer.write_u32_le(self.field_27);
        writer.write_u32_le(self.mana);
        writer.write_u16_le(self.field_2f);
        writer.write_u16_le(self.field_31);
        writer.write_u16_le(self.field_33);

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
        writer.write_u32_le(self.tong_field);
        writer.write_u8(self.tong_flag);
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
        // Identity header: three distinct bytes; no series byte exists on the wire.
        let sex = reader.read_u8()?;
        let figure = reader.read_u8()?;
        let level = reader.read_u8()?;
        let camp = reader.read_u8()?;
        let raw_0b = reader.read_u8()?;
        let raw_0c = reader.read_u8()?;
        let exp = reader.read_i64_le()?;

        let stat_15 = reader.read_u16_le()?;
        let stat_17 = reader.read_u16_le()?;
        let stat_19 = reader.read_u16_le()?;
        let stat_1b = reader.read_u16_le()?;
        let stat_1d = reader.read_u16_le()?;

        let field_1f = reader.read_u32_le()?;
        let life = reader.read_u32_le()?;
        let field_27 = reader.read_u32_le()?;
        let mana = reader.read_u32_le()?;
        let field_2f = reader.read_u16_le()?;
        let field_31 = reader.read_u16_le()?;
        let field_33 = reader.read_u16_le()?;

        let map_x = reader.read_i32_le()?;
        let map_y = reader.read_i32_le()?;
        let sub_world_id = reader.read_u16_le()?;

        let money = reader.read_i32_le()?;
        let save_money = reader.read_i32_le()?;

        let tong_name = reader.read_fixed_tcvn3_str(32)?;
        let tong_title = reader.read_fixed_tcvn3_str(32)?;
        let tong_field = reader.read_u32_le()?;
        let tong_flag = reader.read_u8()?;
        let title = reader.read_fixed_tcvn3_str(32)?;
        let name = reader.read_fixed_tcvn3_str(32)?;
        let nick_name = reader.read_fixed_tcvn3_str(32)?;

        let extended_fields = reader.read_fixed_array::<37>()?;

        Ok(Self {
            player_id,
            sex,
            figure,
            level,
            camp,
            raw_0b,
            raw_0c,
            exp,
            stat_15,
            stat_17,
            stat_19,
            stat_1b,
            stat_1d,
            field_1f,
            life,
            field_27,
            mana,
            field_2f,
            field_31,
            field_33,
            map_x,
            map_y,
            sub_world_id,
            money,
            save_money,
            tong_name,
            tong_title,
            tong_field,
            tong_flag,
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
