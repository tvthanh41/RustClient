//! # jx2-net
//!
//! High-performance TCP transport, framing codec, cryptography pipeline,
//! and network session lifecycle management for Võ Lâm Truyền Kỳ 2 (JX2).

pub mod codec;

pub use codec::{
    encode_frame, ksg_gen_identify_code, ksg_peek_identify_code, ksg_verify_identify_code,
    FramerError, FramerMode, IdentifyContext, KingsoftCipher, PacketFramer, RawFrame,
    CIPHER_ADD_CONST, DEFAULT_MAX_PACKET_SIZE, IDENTIFY_ADD_1, IDENTIFY_ADD_2, IDENTIFY_KEY_ADD,
    IDENTIFY_KEY_MUL, IDENTIFY_MUL_1, IDENTIFY_MUL_2, LCG_ADD_CONST, LCG_MULTIPLIER, SBOX,
    SBOX_SHA256, SBOX_SIZE,
};
