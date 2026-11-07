pub mod crypto;
pub mod framer;
pub mod identify;
pub mod sbox;

pub use crypto::{
    mode1_pad, CipherMode, IdentifyMode, KingsoftCipher, LCG_ADD_CONST, LCG_MULTIPLIER,
    MODE1_KEY_SALT, MODE1_PAD_SWAPS,
};
pub use framer::{
    encode_frame, FramerError, FramerMode, PacketFramer, RawFrame, DEFAULT_MAX_PACKET_SIZE,
};
pub use identify::{
    ksg_gen_identify_code, ksg_peek_identify_code, ksg_verify_identify_code, IdentifyContext,
    IDENTIFY_ADD_1, IDENTIFY_ADD_2, IDENTIFY_KEY_ADD, IDENTIFY_KEY_MUL, IDENTIFY_MUL_1,
    IDENTIFY_MUL_2,
};
pub use sbox::{CIPHER_ADD_CONST, SBOX, SBOX_SHA256, SBOX_SIZE};
