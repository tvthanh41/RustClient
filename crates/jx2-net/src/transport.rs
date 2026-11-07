//! Low-level asynchronous TCP framing and stream cipher transport.
//!
//! Handles raw socket reading and writing, zero-copy buffer slicing, Kingsoft
//! Stream Cipher encryption/decryption, and IdentifyCode generation/verification.

use bytes::{Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::codec::crypto::{CipherMode, IdentifyMode, KingsoftCipher};
use crate::codec::framer::{encode_frame, FramerError, FramerMode, PacketFramer};
use crate::codec::identify::{ksg_gen_identify_code, ksg_verify_identify_code};
use crate::handshake::{parse_handshake_packet, HandshakeError, HandshakeKeys};

/// Default socket read chunk buffer size (8 KB).
pub const READ_BUFFER_SIZE: usize = 8192;

/// Transport errors occurring during packet framing, crypto, or I/O operations.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("connection reset by peer")]
    ConnectionReset,

    #[error("framing error: {0}")]
    Framer(#[from] FramerError),

    #[error("handshake error: {0}")]
    Handshake(#[from] HandshakeError),

    #[error(
        "identify code verification failed: received 0x{actual:02X}, expected 0x{expected:02X} (key=0x{key:08X})"
    )]
    IdentifyVerificationFailed {
        actual: u8,
        expected: u8,
        key: u32,
    },
}

/// Asynchronous reader half handling framing, decryption, and identify verification.
pub struct FramedReader<R> {
    reader: R,
    framer: PacketFramer,
    cipher: Option<KingsoftCipher>,
    identify_key: Option<u32>,
    read_buf: Box<[u8]>,
}

impl<R: AsyncRead + Unpin> FramedReader<R> {
    /// Creates a new framed reader over an asynchronous byte stream.
    pub fn new(reader: R, mode: FramerMode, max_packet_size: usize) -> Self {
        Self {
            reader,
            framer: PacketFramer::with_capacity_and_max(mode, READ_BUFFER_SIZE, max_packet_size),
            cipher: None,
            identify_key: None,
            read_buf: vec![0u8; READ_BUFFER_SIZE].into_boxed_slice(),
        }
    }

    /// Sets the framing mode after security negotiation (e.g. 4-byte Bishop headers).
    pub fn set_framer_mode(&mut self, mode: FramerMode) {
        self.framer.set_mode(mode);
    }

    /// Reads and parses the initial unencrypted security handshake packet.
    pub async fn read_handshake(&mut self) -> Result<HandshakeKeys, TransportError> {
        loop {
            if let Some(frame) = self.framer.poll_next()? {
                let keys = parse_handshake_packet(&frame.payload)?;
                return Ok(keys);
            }

            let n = self.reader.read(&mut self.read_buf).await?;
            if n == 0 {
                return Err(TransportError::ConnectionReset);
            }
            self.framer
                .feed_bytes(BytesMut::from(&self.read_buf[..n]));
        }
    }

    /// Enables session decryption and identify verification using negotiated keys.
    ///
    /// `cipher_mode` selects the Kingsoft payload cipher (`rainbow.dll` `0x1000a610`) and
    /// `identify_mode` selects whether inbound frames must carry an IdentifyCode
    /// (`rainbow.dll` `0x1000a710`).
    pub fn enable_security(
        &mut self,
        recv_key: u32,
        cipher_mode: CipherMode,
        identify_mode: IdentifyMode,
        initial_identify_key: u32,
    ) {
        self.cipher = Some(KingsoftCipher::with_mode(cipher_mode, recv_key));
        if identify_mode.verifies_identify() {
            self.framer.set_mode(FramerMode::WithIdentify);
            self.identify_key = Some(initial_identify_key);
        } else {
            self.framer.set_mode(FramerMode::Standard);
            self.identify_key = None;
        }
    }

    /// Reads the next decrypted and verified gameplay packet payload.
    pub async fn read_packet(&mut self) -> Result<Bytes, TransportError> {
        loop {
            if let Some(frame) = self.framer.poll_next()? {
                // 1. Verify IdentifyCode if enabled (rainbow.dll @ 0x1000be80)
                // Saves the unadvanced identify key to re-synchronize cipher_key if verification passes.
                if let Some(ref mut key) = self.identify_key {
                    let code = frame.identify_code.unwrap_or(0);
                    let pre_verify_key = *key;
                    let expected = crate::codec::identify::ksg_peek_identify_code(pre_verify_key);
                    if !ksg_verify_identify_code(code, key) {
                        return Err(TransportError::IdentifyVerificationFailed {
                            actual: code,
                            expected,
                            key: pre_verify_key,
                        });
                    }

                    // Synchronize cipher key from identify key before advancement
                    if let Some(ref mut cipher) = self.cipher {
                        cipher.set_key(pre_verify_key);
                    }
                }

                // 2. Decrypt in-place using KingsoftCipher
                let mut payload = BytesMut::from(frame.payload);
                if let Some(ref mut cipher) = self.cipher {
                    cipher.decrypt(&mut payload);
                }

                return Ok(payload.freeze());
            }

            let n = self.reader.read(&mut self.read_buf).await?;
            if n == 0 {
                return Err(TransportError::ConnectionReset);
            }
            self.framer
                .feed_bytes(BytesMut::from(&self.read_buf[..n]));
        }
    }
}

/// Asynchronous writer half handling encryption, identify generation, and batched I/O.
pub struct FramedWriter<W> {
    writer: W,
    cipher: Option<KingsoftCipher>,
    identify_key: Option<u32>,
    mode: FramerMode,
    write_scratch: BytesMut,
}

impl<W: AsyncWrite + Unpin> FramedWriter<W> {
    /// Creates a new framed writer over an asynchronous byte sink.
    pub fn new(writer: W, mode: FramerMode) -> Self {
        Self {
            writer,
            cipher: None,
            identify_key: None,
            mode,
            write_scratch: BytesMut::with_capacity(READ_BUFFER_SIZE),
        }
    }

    /// Enables session encryption and identify generation using negotiated keys.
    ///
    /// `cipher_mode` selects the Kingsoft payload cipher (`rainbow.dll` `0x1000a610`) and
    /// `identify_mode` selects whether outbound frames carry an IdentifyCode
    /// (`rainbow.dll` `0x1000a710`).
    pub fn enable_security(
        &mut self,
        send_key: u32,
        cipher_mode: CipherMode,
        identify_mode: IdentifyMode,
        initial_identify_key: u32,
    ) {
        self.cipher = Some(KingsoftCipher::with_mode(cipher_mode, send_key));
        if identify_mode.generates_identify() {
            self.mode = FramerMode::WithIdentify;
            self.identify_key = Some(initial_identify_key);
        } else {
            self.mode = FramerMode::Standard;
            self.identify_key = None;
        }
    }

    /// Enables identify generation without payload encryption.
    ///
    /// Bishop player connections use a 4-byte length + identify byte and send the
    /// login payload in plaintext; only the identify code is security-relevant.
    pub fn enable_identify_only(&mut self, initial_identify_key: u32) {
        self.cipher = None;
        self.identify_key = Some(initial_identify_key);
        self.mode = FramerMode::WithIdentify4;
    }

    /// Sets the framing mode after security negotiation (e.g. 4-byte Bishop headers).
    pub fn set_framer_mode(&mut self, mode: FramerMode) {
        self.mode = mode;
    }

    /// Encrypts, frames, and sends an unencrypted payload.
    pub async fn write_packet(&mut self, mut payload: BytesMut) -> Result<(), TransportError> {
        // In rainbow.dll @ 0x1000bd10:
        // When IdentifyCode generation is active, uSendCipherKey is synchronized
        // to uSendIdentifyKey BEFORE encrypting and advancing the identify key.
        if let Some(ident_key) = self.identify_key {
            if let Some(ref mut cipher) = self.cipher {
                cipher.set_key(ident_key);
            }
        }

        // 1. Encrypt in place
        if let Some(ref mut cipher) = self.cipher {
            cipher.encrypt(&mut payload);
        }

        // 2. Generate IdentifyCode if enabled (advances identify_key by 1 step)
        let identify_code = self.identify_key.as_mut().map(ksg_gen_identify_code);

        // 3. Frame packet
        let frame = encode_frame(self.mode, identify_code, &payload)?;

        // 4. Send via socket
        self.writer.write_all(&frame).await?;
        self.writer.flush().await?;

        Ok(())
    }

    /// Batched write: encodes multiple packets into a contiguous buffer and flushes in a single syscall.
    pub async fn write_batch(&mut self, packets: &mut [BytesMut]) -> Result<usize, TransportError> {
        if packets.is_empty() {
            return Ok(0);
        }

        self.write_scratch.clear();

        for payload in packets.iter_mut() {
            if let Some(ident_key) = self.identify_key {
                if let Some(ref mut cipher) = self.cipher {
                    cipher.set_key(ident_key);
                }
            }

            if let Some(ref mut cipher) = self.cipher {
                cipher.encrypt(payload);
            }

            let identify_code = self.identify_key.as_mut().map(ksg_gen_identify_code);

            let frame = encode_frame(self.mode, identify_code, payload)?;
            self.write_scratch.extend_from_slice(&frame);
        }

        self.writer.write_all(&self.write_scratch).await?;
        self.writer.flush().await?;

        Ok(packets.len())
    }
}
