use thiserror::Error;

/// Các loại lỗi trong tầng giao thức mạng (Protocol Layer)
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("packet buffer is empty")]
    EmptyPacket,

    #[error("unknown C2S opcode: 0x{0:02x}")]
    UnknownC2sOpcode(u8),

    #[error("unknown S2C opcode: 0x{0:02x}")]
    UnknownS2cOpcode(u8),

    #[error("invalid sub-opcode 0x{sub_opcode:02x} for opcode 0x{opcode:02x}")]
    InvalidSubOpcode { opcode: u8, sub_opcode: u8 },

    #[error("unexpected end of frame: expected at least {expected} bytes, but got {actual}")]
    UnexpectedEof { expected: usize, actual: usize },

    #[error(
        "packet length mismatch for opcode 0x{opcode:02x}: expected {expected} bytes, got {actual}"
    )]
    LengthMismatch {
        opcode: u8,
        expected: usize,
        actual: usize,
    },

    #[error("packet length exceeds maximum allowed: {actual} > {max}")]
    PacketTooLarge { actual: usize, max: usize },

    #[error("invalid string encoding in packet: {0}")]
    InvalidString(String),

    #[error("invalid packet field: {0}")]
    InvalidField(&'static str),

    #[error("packet serialization error: {0}")]
    SerializeError(String),
}
