use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{s2c_spec_for_opcode, PacketLengthSpec, S2cOpcode};

const UNUSED_NULL_MIN_SIZE: usize = 5;
const UNUSED_NULL_MAX_SIZE: usize = 65536;
const ACTIVE_VARIABLE_HEADER_LEN: usize = 5;

/// Unused NULL S2C slots (`0x3f`, `0x5a`, `0x6f`; `KProtocolProcess` NULL, `G_N_S2C_PROTOCOL_SIZE = -1`).
/// See `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 1 and §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cUnusedNullSlot {
    pub opcode: u8,
    pub payload: Vec<u8>,
}

impl S2cUnusedNullSlot {
    pub const MIN_SIZE: usize = UNUSED_NULL_MIN_SIZE;
    pub const MAX_SIZE: usize = UNUSED_NULL_MAX_SIZE;

    #[inline]
    pub const fn is_supported_opcode(opcode: u8) -> bool {
        matches!(opcode, 0x3f | 0x5a | 0x6f)
    }
}

impl GamePacket for S2cUnusedNullSlot {
    #[inline]
    fn opcode(&self) -> u8 {
        self.opcode
    }
}

impl EncodePacket for S2cUnusedNullSlot {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if !Self::is_supported_opcode(self.opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(self.opcode));
        }
        let total_len = self.payload.len().checked_add(Self::MIN_SIZE).ok_or(
            ProtocolError::PacketTooLarge {
                actual: usize::MAX,
                max: Self::MAX_SIZE,
            },
        )?;
        writer.write_s2c_variable_u32_header(self.opcode, total_len, Some(Self::MAX_SIZE))?;
        writer.write_bytes(&self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cUnusedNullSlot {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let available_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if !Self::is_supported_opcode(opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        let w_len = reader.read_u32_le()? as usize;
        let actual_len = w_len.checked_add(1).ok_or(ProtocolError::PacketTooLarge {
            actual: usize::MAX,
            max: Self::MAX_SIZE,
        })?;
        if actual_len < Self::MIN_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: Self::MIN_SIZE,
                actual: actual_len,
            });
        }
        if actual_len > Self::MAX_SIZE {
            return Err(ProtocolError::PacketTooLarge {
                actual: actual_len,
                max: Self::MAX_SIZE,
            });
        }
        if available_len < actual_len {
            return Err(ProtocolError::UnexpectedEof {
                expected: actual_len,
                actual: available_len,
            });
        }
        if available_len > actual_len {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: actual_len,
                actual: available_len,
            });
        }
        let payload = reader.read_bytes(actual_len - Self::MIN_SIZE)?.to_vec();
        Ok(Self { opcode, payload })
    }
}

/// Binary no-op `S2C 0x6b` (`z_unpacked.exe 0x004ed140`, `ret 8`, Fixed 11 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cBinaryNoOp {
    pub payload: [u8; 10],
}

impl S2cBinaryNoOp {
    pub const OPCODE: u8 = S2cOpcode::BinaryNoOp0x6b as u8;
    pub const PACKET_SIZE: usize = 11;
    pub const PAYLOAD_LEN: usize = 10;
}

impl GamePacket for S2cBinaryNoOp {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cBinaryNoOp {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_array(self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cBinaryNoOp {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if opcode != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        if actual_len < Self::PACKET_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        if actual_len > Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        let payload = reader.read_fixed_array::<{ Self::PAYLOAD_LEN }>()?;
        Ok(Self { payload })
    }
}

/// NULL-slot special-case frames: `0x3c` (23 B, `0x00622c10`) and `0x8a` (10 B, `0x00639ca0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSpecialCaseFrame {
    pub opcode: u8,
    pub payload: Vec<u8>,
}

impl S2cSpecialCaseFrame {
    #[inline]
    pub const fn expected_payload_len(opcode: u8) -> Option<usize> {
        match opcode {
            0x3c => Some(22),
            0x8a => Some(9),
            _ => None,
        }
    }
}

impl GamePacket for S2cSpecialCaseFrame {
    #[inline]
    fn opcode(&self) -> u8 {
        self.opcode
    }
}

impl EncodePacket for S2cSpecialCaseFrame {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let expected_payload = Self::expected_payload_len(self.opcode)
            .ok_or(ProtocolError::UnknownS2cOpcode(self.opcode))?;
        if self.payload.len() != expected_payload {
            return Err(ProtocolError::LengthMismatch {
                opcode: self.opcode,
                expected: expected_payload + 1,
                actual: self.payload.len() + 1,
            });
        }
        writer.write_u8(self.opcode);
        writer.write_bytes(&self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cSpecialCaseFrame {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        let expected_payload =
            Self::expected_payload_len(opcode).ok_or(ProtocolError::UnknownS2cOpcode(opcode))?;
        let expected_total = expected_payload + 1;
        if actual_len < expected_total {
            return Err(ProtocolError::UnexpectedEof {
                expected: expected_total,
                actual: actual_len,
            });
        }
        if actual_len > expected_total {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: expected_total,
                actual: actual_len,
            });
        }
        let payload = reader.read_bytes(expected_payload)?.to_vec();
        Ok(Self { opcode, payload })
    }
}

/// 1-byte timer-state sync (`0x7b` `0x004e3fd0`, `0x97` `0x004e4030`: `[player+0x662c]=0x1518`, `[+0x6650]=2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cTimerStateSync {
    pub opcode: u8,
}

impl S2cTimerStateSync {
    #[inline]
    pub const fn is_supported_opcode(opcode: u8) -> bool {
        matches!(opcode, 0x7b | 0x97)
    }
}

impl GamePacket for S2cTimerStateSync {
    #[inline]
    fn opcode(&self) -> u8 {
        self.opcode
    }
}

impl EncodePacket for S2cTimerStateSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        if !Self::is_supported_opcode(self.opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(self.opcode));
        }
        writer.write_u8(self.opcode);
        Ok(())
    }
}

impl DecodePacket for S2cTimerStateSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if !Self::is_supported_opcode(opcode) {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        if actual_len > 1 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 1,
                actual: actual_len,
            });
        }
        Ok(Self { opcode })
    }
}

/// Lossless wire container for the active untasked S2C handlers (§2; domain typing deferred to `R-07..R-18B`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cActiveOpaquePacket {
    pub opcode: u8,
    pub is_variable: bool,
    pub payload: Vec<u8>,
}

impl GamePacket for S2cActiveOpaquePacket {
    #[inline]
    fn opcode(&self) -> u8 {
        self.opcode
    }
}

impl EncodePacket for S2cActiveOpaquePacket {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let spec =
            s2c_spec_for_opcode(self.opcode).ok_or(ProtocolError::UnknownS2cOpcode(self.opcode))?;
        match spec {
            PacketLengthSpec::Fixed(expected_total) => {
                if self.is_variable {
                    return Err(ProtocolError::InvalidField(
                        "S2C active fixed opcode marked variable",
                    ));
                }
                let expected_payload = expected_total
                    .checked_sub(1)
                    .ok_or(ProtocolError::InvalidField("fixed S2C packet size below 1"))?;
                if self.payload.len() != expected_payload {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: self.opcode,
                        expected: expected_total,
                        actual: self.payload.len() + 1,
                    });
                }
                writer.write_u8(self.opcode);
                writer.write_bytes(&self.payload);
                Ok(())
            }
            PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
                if !self.is_variable {
                    return Err(ProtocolError::InvalidField(
                        "S2C active variable opcode marked fixed",
                    ));
                }
                let total_len = self
                    .payload
                    .len()
                    .checked_add(ACTIVE_VARIABLE_HEADER_LEN)
                    .ok_or(ProtocolError::PacketTooLarge {
                        actual: usize::MAX,
                        max: max_size,
                    })?;
                if total_len < min_size {
                    return Err(ProtocolError::LengthMismatch {
                        opcode: self.opcode,
                        expected: min_size,
                        actual: total_len,
                    });
                }
                writer.write_s2c_variable_u32_header(self.opcode, total_len, Some(max_size))?;
                writer.write_bytes(&self.payload);
                Ok(())
            }
            _ => Err(ProtocolError::InvalidField(
                "unsupported S2C length spec for active opaque packet",
            )),
        }
    }
}

impl DecodePacket for S2cActiveOpaquePacket {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_available = reader.remaining();
        let opcode = reader.read_u8()?;
        let spec = s2c_spec_for_opcode(opcode).ok_or(ProtocolError::UnknownS2cOpcode(opcode))?;
        match spec {
            PacketLengthSpec::Fixed(expected_total) => {
                if total_available < expected_total {
                    return Err(ProtocolError::UnexpectedEof {
                        expected: expected_total,
                        actual: total_available,
                    });
                }
                if total_available > expected_total {
                    return Err(ProtocolError::LengthMismatch {
                        opcode,
                        expected: expected_total,
                        actual: total_available,
                    });
                }
                let body_len = expected_total
                    .checked_sub(1)
                    .ok_or(ProtocolError::InvalidField("fixed S2C packet size below 1"))?;
                let payload = reader.read_bytes(body_len)?.to_vec();
                Ok(Self {
                    opcode,
                    is_variable: false,
                    payload,
                })
            }
            PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
                let w_len = reader.read_u32_le()? as usize;
                let expected_total = w_len.checked_add(1).ok_or(ProtocolError::PacketTooLarge {
                    actual: usize::MAX,
                    max: max_size,
                })?;
                if expected_total < min_size {
                    return Err(ProtocolError::LengthMismatch {
                        opcode,
                        expected: min_size,
                        actual: expected_total,
                    });
                }
                if expected_total > max_size {
                    return Err(ProtocolError::PacketTooLarge {
                        actual: expected_total,
                        max: max_size,
                    });
                }
                if total_available < expected_total {
                    return Err(ProtocolError::UnexpectedEof {
                        expected: expected_total,
                        actual: total_available,
                    });
                }
                if total_available > expected_total {
                    return Err(ProtocolError::LengthMismatch {
                        opcode,
                        expected: expected_total,
                        actual: total_available,
                    });
                }
                let payload = reader
                    .read_bytes(expected_total - ACTIVE_VARIABLE_HEADER_LEN)?
                    .to_vec();
                Ok(Self {
                    opcode,
                    is_variable: true,
                    payload,
                })
            }
            _ => Err(ProtocolError::InvalidField(
                "unsupported S2C length spec for active opaque packet",
            )),
        }
    }
}
