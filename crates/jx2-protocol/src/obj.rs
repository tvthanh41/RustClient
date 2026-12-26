use crate::codec::{
    read_s2c_variable_u32_header, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};
use crate::social::C2sNotify;

/// Ground object sync body shared by `S2C 0x2c` (`0x004e5e10`) and `0x2e` (`0x004e6140`).
/// See `docs/evidence/kobj-mana-pk-runtime-sync.md` §1.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cObjSyncPayload {
    pub dir: u8,
    pub obj_id: u32,
    pub data_id: i32,
    pub map_x: i32,
    pub map_y: i32,
    pub param1: i32,
    pub param0: i32,
    pub state: u8,
    pub color_or_flag: u8,
    pub sound_flag: bool,
    pub have_name: bool,
    pub raw_name: Vec<u8>,
}

impl S2cObjSyncPayload {
    pub const MIN_PACKET_SIZE: usize = 33;
    pub const MAX_PACKET_SIZE: usize = 2048;
    pub const MAX_RAW_NAME_LEN: usize = 80;

    fn decode_with_opcode(
        reader: &mut PacketReader<'_>,
        opcode: u8,
    ) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            opcode,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let dir = reader.read_u8()?;
        let obj_id = reader.read_u32_le()?;
        let data_id = reader.read_i32_le()?;
        let map_x = reader.read_i32_le()?;
        let map_y = reader.read_i32_le()?;
        let param1 = reader.read_i32_le()?;
        let param0 = reader.read_i32_le()?;
        let state = reader.read_u8()?;
        let color_or_flag = reader.read_u8()?;
        let flags = reader.read_u8()?;
        let sound_flag = (flags & 0x01) != 0;
        let have_name = (flags & 0x02) != 0;

        let tail_len = total_len - Self::MIN_PACKET_SIZE;
        let tail = reader.read_bytes(tail_len)?;
        let nul_pos = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        let raw_name = tail[..nul_pos.min(Self::MAX_RAW_NAME_LEN)].to_vec();

        Ok(Self {
            dir,
            obj_id,
            data_id,
            map_x,
            map_y,
            param1,
            param0,
            state,
            color_or_flag,
            sound_flag,
            have_name,
            raw_name,
        })
    }

    fn encode_with_opcode(
        &self,
        writer: &mut PacketWriter,
        opcode: u8,
    ) -> Result<(), ProtocolError> {
        let nul_pos = self
            .raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.raw_name.len());
        let name_bytes = &self.raw_name[..nul_pos.min(Self::MAX_RAW_NAME_LEN)];
        let total_len = Self::MIN_PACKET_SIZE + name_bytes.len();
        writer.write_s2c_variable_u32_header(opcode, total_len, Some(Self::MAX_PACKET_SIZE))?;
        writer.write_u8(self.dir);
        writer.write_u32_le(self.obj_id);
        writer.write_i32_le(self.data_id);
        writer.write_i32_le(self.map_x);
        writer.write_i32_le(self.map_y);
        writer.write_i32_le(self.param1);
        writer.write_i32_le(self.param0);
        writer.write_u8(self.state);
        writer.write_u8(self.color_or_flag);
        let flags = u8::from(self.sound_flag) | (u8::from(self.have_name) << 1);
        writer.write_u8(flags);
        if !name_bytes.is_empty() {
            writer.write_bytes(name_bytes);
        }
        Ok(())
    }
}

/// `S2C 0x2c` variable-length ground object add sync (`0x004e5e10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cObjAddSync(pub S2cObjSyncPayload);

impl S2cObjAddSync {
    pub const OPCODE: u8 = S2cOpcode::ObjAddSync as u8;
}

impl GamePacket for S2cObjAddSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cObjAddSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        self.0.encode_with_opcode(writer, Self::OPCODE)
    }
}

impl DecodePacket for S2cObjAddSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        S2cObjSyncPayload::decode_with_opcode(reader, Self::OPCODE).map(Self)
    }
}

/// `S2C 0x2e` variable-length ground object refresh sync (`0x004e6140`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cObjSyncData(pub S2cObjSyncPayload);

impl S2cObjSyncData {
    pub const OPCODE: u8 = S2cOpcode::ObjSyncData as u8;
}

impl GamePacket for S2cObjSyncData {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cObjSyncData {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        self.0.encode_with_opcode(writer, Self::OPCODE)
    }
}

impl DecodePacket for S2cObjSyncData {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        S2cObjSyncPayload::decode_with_opcode(reader, Self::OPCODE).map(Self)
    }
}

fn read_s2c_fixed_header(
    reader: &mut PacketReader<'_>,
    expected_opcode: u8,
    expected_size: usize,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let op = reader.read_u8()?;
    if op != expected_opcode {
        return Err(ProtocolError::UnknownS2cOpcode(op));
    }
    if actual != expected_size {
        return Err(ProtocolError::LengthMismatch {
            opcode: expected_opcode,
            expected: expected_size,
            actual,
        });
    }
    Ok(())
}

/// `S2C 0x2d` fixed 6-byte state sync (`0x004e6040`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cObjSyncState {
    pub state: u8,
    pub obj_id: u32,
}

impl S2cObjSyncState {
    pub const OPCODE: u8 = S2cOpcode::ObjSyncState as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for S2cObjSyncState {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cObjSyncState {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.state);
        writer.write_u32_le(self.obj_id);
        Ok(())
    }
}

impl DecodePacket for S2cObjSyncState {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let state = reader.read_u8()?;
        let obj_id = reader.read_u32_le()?;
        Ok(Self { state, obj_id })
    }
}

/// `S2C 0x2f` fixed 6-byte object removal (`0x004e6350`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cObjRemove {
    pub obj_id: u32,
    pub pad: u8,
}

impl S2cObjRemove {
    pub const OPCODE: u8 = S2cOpcode::ObjRemove as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for S2cObjRemove {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cObjRemove {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.obj_id);
        writer.write_u8(self.pad);
        Ok(())
    }
}

impl DecodePacket for S2cObjRemove {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_s2c_fixed_header(reader, Self::OPCODE, Self::PACKET_SIZE)?;
        let obj_id = reader.read_u32_le()?;
        let pad = reader.read_u8()?;
        Ok(Self { obj_id, pad })
    }
}

/// `C2S 0x26/0x08`: 6-byte unknown ground-object request `[0x26, 0x08, obj_id_le32]`
/// (`z_unpacked.exe 0x004e6118 -> 0x00507d70`; does not reject `obj_id == 0`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sObjStateRequest {
    pub obj_id: u32,
}

impl C2sObjStateRequest {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const PACKET_SIZE: usize = 6;
    pub const SUB_OPCODE: u8 = 0x08;

    #[inline]
    pub const fn to_notify(self) -> C2sNotify {
        C2sNotify::new(Self::SUB_OPCODE, self.obj_id)
    }
}

impl GamePacket for C2sObjStateRequest {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sObjStateRequest {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        self.to_notify().encode(writer)
    }
}

impl DecodePacket for C2sObjStateRequest {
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
        Ok(Self {
            obj_id: reader.read_u32_le()?,
        })
    }
}
