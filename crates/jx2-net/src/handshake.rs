//! Handshake decoder for Kingsoft network session security.
//!
//! Reconstructed from `_RecvSecurityKey` (VA `0x1000afa0` in `rainbow.dll` and
//! `NetFamily/Common/KG_Socket.cpp` in `SO2GameSvrD`).
//! Upon TCP connection establishment, the server transmits a security handshake packet.
//!
//! Two structures are supported:
//! 1. `ACCOUNT_BEGIN` (42 bytes / `0x2a`):
//!    - `ProtocolType == 0x20` (`CIPHER_PROTOCOL_TYPE`)
//!    - `Mode == 0` (`CIPHER_MODE_STREAM`)
//!    - Raw SendKey at offset 8 (4 bytes little-endian)
//!    - Raw RecvKey at offset 17 (`0x11`, 4 bytes little-endian)
//!    - Key decoding:
//!      `val = !(raw ^ 0x2e6d23cf).wrapping_sub(0x2e6d2399)`
//!      `key = ((val & 0xff000000) >> 24) | ((val & 0xff) << 24) | (val & 0x00ffff00)`
//!
//! 2. `EASYCRYPT_ACCOUNT_BEGIN` (32 bytes / `0x20`):
//!    - `ProtocolType == 0x20`
//!    - `Mode == 0`
//!    - Raw RecvKey at offset 8 (4 bytes little-endian) -> `recv_key = !raw_recv`
//!    - Raw SendKey at offset 12 (`0x0c`, 4 bytes little-endian) -> `send_key = !raw_send`

use thiserror::Error;

/// Protocol constant representing Kingsoft cipher handshake packet type.
pub const CIPHER_PROTOCOL_TYPE: u8 = 0x20;

/// Stream cipher mode identifier (Kingsoft Mode 0 stream cipher).
pub const CIPHER_MODE_STREAM: u8 = 0x00;

/// Total size in bytes of the standard `ACCOUNT_BEGIN` structure.
pub const ACCOUNT_BEGIN_SIZE: usize = 42;

/// Total size in bytes of the lightweight `EASYCRYPT_ACCOUNT_BEGIN` structure.
pub const EASYCRYPT_ACCOUNT_BEGIN_SIZE: usize = 32;

/// Constant used in XOR mask of `ACCOUNT_BEGIN` key calculation (`0x2e6d23cf`).
pub const CIPHER_KEY_XOR: u32 = 0x2e6d23cf;

/// Constant subtracted during `ACCOUNT_BEGIN` key calculation (`0x2e6d2399`).
pub const CIPHER_KEY_SUB: u32 = 0x2e6d2399;

/// Identifies the format of handshake packet received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeKind {
    /// Full 42-byte `ACCOUNT_BEGIN` packet with byte-permutation decoding.
    AccountBegin,
    /// Compact 32-byte `EASYCRYPT_ACCOUNT_BEGIN` packet with bitwise-NOT decoding.
    EasyCrypt,
}

/// Result of a successful security handshake negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakeKeys {
    /// Initial session encryption key for outbound client-to-server traffic.
    pub send_key: u32,
    /// Initial session decryption key for inbound server-to-client traffic.
    pub recv_key: u32,
    /// Handshake protocol packet variant received.
    pub kind: HandshakeKind,
}

/// Errors occurring during handshake packet validation or decoding.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HandshakeError {
    /// Packet size does not match any known handshake structure (must be 42 or 32 bytes).
    #[error("invalid handshake packet size: {0} bytes (expected 42 or 32)")]
    InvalidSize(usize),

    /// `ProtocolType` byte does not match expected `CIPHER_PROTOCOL_TYPE` (0x20).
    #[error("invalid protocol type: 0x{actual:02X} (expected 0x{expected:02X})")]
    InvalidProtocolType { expected: u8, actual: u8 },

    /// `Mode` byte does not match expected `CIPHER_MODE_STREAM` (0).
    #[error("invalid cipher mode: 0x{actual:02X} (expected 0x{expected:02X})")]
    InvalidMode { expected: u8, actual: u8 },
}

/// Decodes an obfuscated 32-bit key word from `ACCOUNT_BEGIN`.
///
/// Implements the exact algorithm found in `rainbow.dll` at `VA 0x1000b1d0..0x1000b273`:
/// 1. `val = !((raw ^ 0x2e6d23cf) - 0x2e6d2399)`
/// 2. Byte swap MSB (byte 3) and LSB (byte 0), keeping middle bytes 1 and 2.
#[inline]
pub fn decode_account_begin_key(raw: u32) -> u32 {
    let val = !(raw ^ CIPHER_KEY_XOR).wrapping_sub(CIPHER_KEY_SUB);
    ((val & 0xff00_0000) >> 24) | ((val & 0x0000_00ff) << 24) | (val & 0x00ff_ff00)
}

/// Encodes a 32-bit key word into the obfuscated raw representation for `ACCOUNT_BEGIN`.
///
/// Inverse of [`decode_account_begin_key`]. For any `key`:
/// `decode_account_begin_key(encode_account_begin_key(key)) == key`.
#[inline]
pub fn encode_account_begin_key(key: u32) -> u32 {
    let val = ((key & 0xff00_0000) >> 24) | ((key & 0x0000_00ff) << 24) | (key & 0x00ff_ff00);
    (!val).wrapping_add(CIPHER_KEY_SUB) ^ CIPHER_KEY_XOR
}

/// Parses and validates a raw handshake packet received from the game server.
///
/// # Arguments
/// * `packet` - The raw payload of the handshake packet (excluding outer framer length prefix).
///
/// # Returns
/// * `Ok(HandshakeKeys)` containing negotiated `send_key` and `recv_key`.
/// * `Err(HandshakeError)` if size or header magic checks fail.
pub fn parse_handshake_packet(packet: &[u8]) -> Result<HandshakeKeys, HandshakeError> {
    match packet.len() {
        ACCOUNT_BEGIN_SIZE => parse_account_begin(packet),
        EASYCRYPT_ACCOUNT_BEGIN_SIZE => parse_easycrypt_account_begin(packet),
        len => Err(HandshakeError::InvalidSize(len)),
    }
}

/// Internal parser for 42-byte `ACCOUNT_BEGIN`.
fn parse_account_begin(packet: &[u8]) -> Result<HandshakeKeys, HandshakeError> {
    let proto = packet[0];
    if proto != CIPHER_PROTOCOL_TYPE {
        return Err(HandshakeError::InvalidProtocolType {
            expected: CIPHER_PROTOCOL_TYPE,
            actual: proto,
        });
    }

    let mode = packet[1];
    // Legacy rainbow.dll rejects Mode != 0 on all 3 handshake paths; see docs/evidence/startup-auth-cipher-and-network-resilience.md §3.
    if mode != CIPHER_MODE_STREAM {
        return Err(HandshakeError::InvalidMode {
            expected: CIPHER_MODE_STREAM,
            actual: mode,
        });
    }

    // Offset 8..12: raw send key
    let raw_send = u32::from_le_bytes(
        packet[8..12]
            .try_into()
            .expect("slice length guaranteed by bounds"),
    );
    // Offset 17..21: raw recv key
    let raw_recv = u32::from_le_bytes(
        packet[17..21]
            .try_into()
            .expect("slice length guaranteed by bounds"),
    );

    let send_key = decode_account_begin_key(raw_send);
    let recv_key = decode_account_begin_key(raw_recv);

    Ok(HandshakeKeys {
        send_key,
        recv_key,
        kind: HandshakeKind::AccountBegin,
    })
}

/// Internal parser for 32-byte `EASYCRYPT_ACCOUNT_BEGIN`.
fn parse_easycrypt_account_begin(packet: &[u8]) -> Result<HandshakeKeys, HandshakeError> {
    let proto = packet[0];
    if proto != CIPHER_PROTOCOL_TYPE {
        return Err(HandshakeError::InvalidProtocolType {
            expected: CIPHER_PROTOCOL_TYPE,
            actual: proto,
        });
    }

    let mode = packet[1];
    // Legacy rainbow.dll rejects Mode != 0 on all 3 handshake paths; see docs/evidence/startup-auth-cipher-and-network-resilience.md §3.
    if mode != CIPHER_MODE_STREAM {
        return Err(HandshakeError::InvalidMode {
            expected: CIPHER_MODE_STREAM,
            actual: mode,
        });
    }

    // Offset 8..12: raw recv key (!raw_recv)
    let raw_recv = u32::from_le_bytes(
        packet[8..12]
            .try_into()
            .expect("slice length guaranteed by bounds"),
    );
    // Offset 12..16: raw send key (!raw_send)
    let raw_send = u32::from_le_bytes(
        packet[12..16]
            .try_into()
            .expect("slice length guaranteed by bounds"),
    );

    let send_key = !raw_send;
    let recv_key = !raw_recv;

    Ok(HandshakeKeys {
        send_key,
        recv_key,
        kind: HandshakeKind::EasyCrypt,
    })
}

/// Builds a synthetic 42-byte `ACCOUNT_BEGIN` packet from target keys.
///
/// Useful for unit testing, test vectors, and mock server verification.
pub fn build_account_begin(send_key: u32, recv_key: u32) -> [u8; ACCOUNT_BEGIN_SIZE] {
    let mut buf = [0u8; ACCOUNT_BEGIN_SIZE];
    buf[0] = CIPHER_PROTOCOL_TYPE;
    buf[1] = CIPHER_MODE_STREAM;

    let raw_send = encode_account_begin_key(send_key);
    let raw_recv = encode_account_begin_key(recv_key);

    buf[8..12].copy_from_slice(&raw_send.to_le_bytes());
    buf[17..21].copy_from_slice(&raw_recv.to_le_bytes());

    buf
}

/// Builds a synthetic 32-byte `EASYCRYPT_ACCOUNT_BEGIN` packet from target keys.
///
/// Useful for unit testing, test vectors, and mock server verification.
pub fn build_easycrypt_account_begin(
    send_key: u32,
    recv_key: u32,
) -> [u8; EASYCRYPT_ACCOUNT_BEGIN_SIZE] {
    let mut buf = [0u8; EASYCRYPT_ACCOUNT_BEGIN_SIZE];
    buf[0] = CIPHER_PROTOCOL_TYPE;
    buf[1] = CIPHER_MODE_STREAM;

    let raw_recv = !recv_key;
    let raw_send = !send_key;

    buf[8..12].copy_from_slice(&raw_recv.to_le_bytes());
    buf[12..16].copy_from_slice(&raw_send.to_le_bytes());

    buf
}
