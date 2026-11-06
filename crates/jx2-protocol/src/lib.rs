//! # Crate `jx2-protocol`
//!
//! Tầng giao thức nhị phân của Võ Lâm Truyền Kỳ 2 Client (phiên bản 2021).
//! Module cung cấp bảng Opcode hoàn chỉnh (`C2sOpcode`, `S2cOpcode`),
//! quy tắc xác thực kích thước gói tin (`PacketLengthSpec`, `g_nProtocolSize` framing validator)
//! và các cấu trúc dữ liệu gói tin `#pragma pack(1)`.

pub mod codec;
pub mod error;
pub mod opcode;

pub use codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
pub use error::ProtocolError;
pub use opcode::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, validate_c2s_frame, validate_s2c_frame,
    C2sOpcode, PacketLengthSpec, S2cOpcode,
};

