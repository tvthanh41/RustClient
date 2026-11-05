//! # jx2-net
//!
//! High-performance TCP transport, framing codec, cryptography pipeline,
//! and network session lifecycle management for Võ Lâm Truyền Kỳ 2 (JX2).

pub mod codec;

pub use codec::{
    encode_frame, FramerError, FramerMode, KingsoftCipher, PacketFramer, RawFrame,
    CIPHER_ADD_CONST, DEFAULT_MAX_PACKET_SIZE, LCG_ADD_CONST, LCG_MULTIPLIER, SBOX, SBOX_SHA256,
    SBOX_SIZE,
};
