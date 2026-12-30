use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Mail subsystem operation (`C2S 0x69`, VariableU16/u32 at `+0x01`, `total_len = wLength + 1`).
/// Legacy anchor: `z_unpacked.exe 0x0050c6a0..0x0050cc15`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C2sMailOperation {
    /// `sub_cmd = 0` (`0x0050c6a0`): `wLength = 7 + data.len()`, `[+0x06..+0x06+n]`, 2 trailing pad bytes.
    SendRaw { data: Vec<u8> },
    /// `sub_cmd = 4 | 6 | 7 | 9` (`0x0050c7e0..0x0050cb10`): `wLength = 50` (51 B total),
    /// `char[32] target_name`, `u32 param1`, `u32 param2`.
    Action {
        sub_cmd: u8,
        target_name: String,
        param1: u32,
        param2: u32,
    },
    /// Any other `sub_cmd`.
    Unknown { sub_cmd: u8, payload: Vec<u8> },
}

impl C2sMailOperation {
    pub const OPCODE: u8 = C2sOpcode::MailOperation as u8;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;
}

impl GamePacket for C2sMailOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sMailOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SendRaw { data } => {
                let total_len = 8 + data.len();
                if total_len > Self::MAX_PACKET_SIZE {
                    return Err(ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_PACKET_SIZE,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le((total_len - 1) as u32);
                writer.write_u8(0);
                writer.write_bytes(data);
                writer.write_fixed_array([0u8; 2]);
            }
            Self::Action {
                sub_cmd,
                target_name,
                param1,
                param2,
            } => {
                if !matches!(*sub_cmd, 4 | 6 | 7 | 9) {
                    return Err(ProtocolError::InvalidSubOpcode {
                        opcode: Self::OPCODE,
                        sub_opcode: *sub_cmd,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le(0x32);
                writer.write_u8(*sub_cmd);
                writer.write_fixed_tcvn3_str(target_name, 32);
                writer.write_u32_le(*param1);
                writer.write_u32_le(*param2);
                writer.write_fixed_array([0u8; 5]);
            }
            Self::Unknown { sub_cmd, payload } => {
                let total_len = 6 + payload.len();
                if total_len > Self::MAX_PACKET_SIZE {
                    return Err(ProtocolError::PacketTooLarge {
                        actual: total_len,
                        max: Self::MAX_PACKET_SIZE,
                    });
                }
                writer.write_u8(Self::OPCODE);
                writer.write_u32_le((total_len - 1) as u32);
                writer.write_u8(*sub_cmd);
                writer.write_bytes(payload);
            }
        }
        Ok(())
    }
}

impl DecodePacket for C2sMailOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Self::MAX_PACKET_SIZE,
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            0 => {
                if total_len < 8 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 8,
                        actual: total_len,
                    });
                }
                let data = reader.read_bytes(total_len - 8)?.to_vec();
                let _pad = reader.read_fixed_array::<2>()?;
                Ok(Self::SendRaw { data })
            }
            4 | 6 | 7 | 9 => {
                if total_len != 51 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 51,
                        actual: total_len,
                    });
                }
                let target_name = reader.read_fixed_tcvn3_str(32)?;
                let param1 = reader.read_u32_le()?;
                let param2 = reader.read_u32_le()?;
                let _pad = reader.read_fixed_array::<5>()?;
                Ok(Self::Action {
                    sub_cmd,
                    target_name,
                    param1,
                    param2,
                })
            }
            other => Ok(Self::Unknown {
                sub_cmd: other,
                payload: reader.read_bytes(reader.remaining())?.to_vec(),
            }),
        }
    }
}

/// Mail subsystem S2C (`0xa6`, `VariableU32AtOffset1`; `z_unpacked.exe 0x004ed9d0..0x004edb58`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S2cMailOperation {
    /// `sub 1` (`0x4edaee -> 0x455930`, exact 50 B): `char[32]` recipient, `u32` result, `u32` guid_lo, `u32` guid_hi.
    SendResult {
        recipient: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// `sub 2` (`0x4eda5a -> 0x455900`, `>= 6` B): lossless raw body payload (`+0x06..`).
    MailBodyRaw { payload: Vec<u8> },
    /// `sub 3` (`0x4eda11 -> 0x455b40`, `>= 10` B): lossless raw list payload (`+0x06..`; starts with `u32` + string).
    MailListRaw { payload: Vec<u8> },
    /// `sub 5` (`0x4eda2d -> 0x455ba0`, `>= 7` B): NUL-terminated TCVN3 sender name at `+0x06..`.
    NewMailAnnounce { sender: String },
    /// `sub 8` (`0x4eda76 -> 0x455f20`, exact 50 B): `char[32]` item_or_sender, `u32` result, `u32` guid_lo, `u32` guid_hi.
    TakeOutAttachmentResult {
        item_or_sender: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// `sub 10` (`0x4edab2 -> 0x4560a0`, exact 50 B): `char[32]` info, `u32` result, `u32` guid_lo, `u32` guid_hi.
    DeleteMailResult {
        info: String,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    },
    /// C2S-only subs `4, 6, 7, 9` or out-of-range subs jumping to `0x4edb2a` no-op.
    NoOp { sub_cmd: u8, payload: Vec<u8> },
}

impl S2cMailOperation {
    pub const OPCODE: u8 = S2cOpcode::MailOperation as u8;
    pub const MIN_SIZE: usize = 6;
    pub const MAX_SIZE: usize = 4096;
    pub const RESULT_PACKET_SIZE: usize = 50;

    #[inline]
    pub const fn sub_cmd(&self) -> u8 {
        match self {
            Self::SendResult { .. } => 1,
            Self::MailBodyRaw { .. } => 2,
            Self::MailListRaw { .. } => 3,
            Self::NewMailAnnounce { .. } => 5,
            Self::TakeOutAttachmentResult { .. } => 8,
            Self::DeleteMailResult { .. } => 10,
            Self::NoOp { sub_cmd, .. } => *sub_cmd,
        }
    }

    fn write_result_50(
        writer: &mut PacketWriter,
        sub_cmd: u8,
        text: &str,
        result: u32,
        mail_guid_lo: u32,
        mail_guid_hi: u32,
    ) {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le((Self::RESULT_PACKET_SIZE - 1) as u32);
        writer.write_u8(sub_cmd);
        writer.write_fixed_tcvn3_str(text, 32);
        writer.write_u32_le(result);
        writer.write_u32_le(mail_guid_lo);
        writer.write_u32_le(mail_guid_hi);
    }
}

impl GamePacket for S2cMailOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cMailOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::SendResult {
                recipient,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                recipient,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::TakeOutAttachmentResult {
                item_or_sender,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                item_or_sender,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::DeleteMailResult {
                info,
                result,
                mail_guid_lo,
                mail_guid_hi,
            } => Self::write_result_50(
                writer,
                self.sub_cmd(),
                info,
                *result,
                *mail_guid_lo,
                *mail_guid_hi,
            ),
            Self::MailBodyRaw { payload } | Self::NoOp { payload, .. } => {
                let total_len = Self::MIN_SIZE + payload.len();
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_bytes(payload);
            }
            Self::MailListRaw { payload } => {
                let total_len = Self::MIN_SIZE + payload.len();
                if total_len < 10 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 10,
                        actual: total_len,
                    });
                }
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_bytes(payload);
            }
            Self::NewMailAnnounce { sender } => {
                let tcvn3_len = jx2_data::utf8_to_tcvn3(sender).len();
                let total_len = Self::MIN_SIZE + tcvn3_len + 1;
                writer.write_s2c_variable_u32_header(
                    Self::OPCODE,
                    total_len,
                    Some(Self::MAX_SIZE),
                )?;
                writer.write_u8(self.sub_cmd());
                writer.write_null_terminated_tcvn3_str(sender);
            }
        }
        Ok(())
    }
}

impl DecodePacket for S2cMailOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_SIZE,
            Some(Self::MAX_SIZE),
        )?;
        let sub_cmd = reader.read_u8()?;
        match sub_cmd {
            1 | 8 | 10 => {
                if total_len != Self::RESULT_PACKET_SIZE {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: Self::RESULT_PACKET_SIZE,
                        actual: total_len,
                    });
                }
                let name = reader.read_fixed_tcvn3_str(32)?;
                let result = reader.read_u32_le()?;
                let mail_guid_lo = reader.read_u32_le()?;
                let mail_guid_hi = reader.read_u32_le()?;
                Ok(match sub_cmd {
                    1 => Self::SendResult {
                        recipient: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                    8 => Self::TakeOutAttachmentResult {
                        item_or_sender: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                    _ => Self::DeleteMailResult {
                        info: name,
                        result,
                        mail_guid_lo,
                        mail_guid_hi,
                    },
                })
            }
            2 => Ok(Self::MailBodyRaw {
                payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
            }),
            3 => {
                if total_len < 10 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 10,
                        actual: total_len,
                    });
                }
                Ok(Self::MailListRaw {
                    payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
                })
            }
            5 => {
                if total_len < 7 {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: Self::OPCODE,
                        expected: 7,
                        actual: total_len,
                    });
                }
                let bytes = reader.read_bytes(total_len - Self::MIN_SIZE)?;
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                Ok(Self::NewMailAnnounce {
                    sender: jx2_data::tcvn3_to_utf8(&bytes[..end]),
                })
            }
            _ => Ok(Self::NoOp {
                sub_cmd,
                payload: reader.read_bytes(total_len - Self::MIN_SIZE)?.to_vec(),
            }),
        }
    }
}

/// Activity CDK award claim (`C2S 0x6e`, Fixed 5 B). Legacy anchor: `z_unpacked.exe 0x0050d3c0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sActCdkGetAward {
    pub param: u32,
}

impl C2sActCdkGetAward {
    pub const OPCODE: u8 = C2sOpcode::ActCdkGetAward as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sActCdkGetAward {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sActCdkGetAward {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sActCdkGetAward {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            param: reader.read_u32_le()?,
        })
    }
}

/// Activation code submission (`C2S 0x6f`, Fixed 33 B). Legacy anchor: `z_unpacked.exe 0x0050d440`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sActiveCode {
    pub code: String,
}

impl C2sActiveCode {
    pub const OPCODE: u8 = C2sOpcode::ActiveCode as u8;
    pub const PACKET_SIZE: usize = 33;
}

impl GamePacket for C2sActiveCode {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sActiveCode {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_tcvn3_str(&self.code, 32);
        Ok(())
    }
}

impl DecodePacket for C2sActiveCode {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            code: reader.read_fixed_tcvn3_str(32)?,
        })
    }
}
