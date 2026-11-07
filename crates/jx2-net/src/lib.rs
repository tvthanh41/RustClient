//! # jx2-net
//!
//! High-performance TCP transport, framing codec, cryptography pipeline,
//! and network session lifecycle management for Võ Lâm Truyền Kỳ 2 (JX2).

pub mod codec;
pub mod handshake;
pub mod heartbeat;
pub mod session;
pub mod transport;

pub use codec::{
    encode_frame, ksg_gen_identify_code, ksg_peek_identify_code, ksg_verify_identify_code,
    mode1_pad, CipherMode, FramerError, FramerMode, IdentifyContext, IdentifyMode,
    KingsoftCipher, PacketFramer, RawFrame, CIPHER_ADD_CONST, DEFAULT_MAX_PACKET_SIZE,
    IDENTIFY_ADD_1, IDENTIFY_ADD_2, IDENTIFY_KEY_ADD, IDENTIFY_KEY_MUL, IDENTIFY_MUL_1,
    IDENTIFY_MUL_2, LCG_ADD_CONST, LCG_MULTIPLIER, MODE1_KEY_SALT, MODE1_PAD_SWAPS, SBOX,
    SBOX_SHA256, SBOX_SIZE,
};
pub use handshake::{
    build_account_begin, build_easycrypt_account_begin, decode_account_begin_key,
    encode_account_begin_key, parse_handshake_packet, HandshakeError, HandshakeKeys,
    HandshakeKind, ACCOUNT_BEGIN_SIZE, CIPHER_KEY_SUB, CIPHER_KEY_XOR, CIPHER_MODE_STREAM,
    CIPHER_PROTOCOL_TYPE, EASYCRYPT_ACCOUNT_BEGIN_SIZE,
};
pub use heartbeat::{
    HeartbeatConfig, HeartbeatStatus, HeartbeatTracker, PingPayload,
    DEFAULT_HIGH_LATENCY_THRESHOLD, DEFAULT_PING_INTERVAL, DEFAULT_TIMEOUT_THRESHOLD,
    PING_PAYLOAD_SIZE,
};
pub use session::{
    NetworkSession, SessionConfig, SessionError, SessionEvent, SessionState, SessionStats,
    DEFAULT_CHANNEL_CAPACITY, DEFAULT_CONNECT_TIMEOUT, DEFAULT_HANDSHAKE_TIMEOUT,
};
pub use transport::{FramedReader, FramedWriter, TransportError, READ_BUFFER_SIZE};
