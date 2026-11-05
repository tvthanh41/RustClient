use bytes::{BufMut, Bytes, BytesMut};
use thiserror::Error;

/// Default maximum allowable packet size (64 KB).
pub const DEFAULT_MAX_PACKET_SIZE: usize = 65535;

/// Header framing mode used by Kingsoft JX2 network protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FramerMode {
    /// Standard 2-byte header: `[u16 uPackSize (little-endian)] + [payload]`
    #[default]
    Standard,
    /// Secure 3-byte header: `[u16 uPackSize (little-endian)] + [u8 identify_code] + [payload]`
    WithIdentify,
}

impl FramerMode {
    /// Length of the frame header in bytes.
    #[inline]
    pub const fn header_len(self) -> usize {
        match self {
            FramerMode::Standard => 2,
            FramerMode::WithIdentify => 3,
        }
    }
}

/// Errors that can occur during packet framing or encoding.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FramerError {
    #[error("Packet length {size} exceeds maximum allowable size {max}")]
    PacketTooLarge { size: usize, max: usize },

    #[error("Packet length {size} is too small (minimum required: {min})")]
    InvalidPacketLength { size: usize, min: usize },

    #[error("Identify code required for WithIdentify mode")]
    MissingIdentifyCode,

    #[error("Payload length {0} exceeds maximum u16 frame capacity")]
    PayloadTooLarge(usize),
}

/// A parsed raw frame containing optional identify code and payload slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFrame {
    /// Security identification code if present (in WithIdentify mode).
    pub identify_code: Option<u8>,
    /// Unencrypted or raw payload bytes.
    pub payload: Bytes,
}

/// Zero-copy accumulator and frame extractor for TCP byte streams.
#[derive(Debug)]
pub struct PacketFramer {
    mode: FramerMode,
    max_packet_size: usize,
    buffer: BytesMut,
}

impl Default for PacketFramer {
    fn default() -> Self {
        Self::new(FramerMode::Standard)
    }
}

impl PacketFramer {
    /// Creates a new `PacketFramer` with specified mode and default max packet size (64 KB).
    pub fn new(mode: FramerMode) -> Self {
        Self::with_capacity_and_max(mode, 8192, DEFAULT_MAX_PACKET_SIZE)
    }

    /// Creates a new `PacketFramer` with specified mode, initial capacity, and maximum packet size.
    pub fn with_capacity_and_max(mode: FramerMode, initial_capacity: usize, max_packet_size: usize) -> Self {
        Self {
            mode,
            max_packet_size,
            buffer: BytesMut::with_capacity(initial_capacity),
        }
    }

    /// Feeds incoming TCP bytes into the internal ring/accumulator buffer.
    pub fn feed(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    /// Feeds a `Bytes` or `BytesMut` buffer into the accumulator.
    pub fn feed_bytes(&mut self, data: BytesMut) {
        if self.buffer.is_empty() {
            self.buffer = data;
        } else {
            self.buffer.unsplit(data);
        }
    }

    /// Attempts to extract the next complete frame from the buffer.
    ///
    /// Returns:
    /// - `Ok(Some(RawFrame))` if a full packet was successfully framed.
    /// - `Ok(None)` if more bytes are needed from the socket.
    /// - `Err(FramerError)` if an invalid length or buffer overflow attack is detected.
    pub fn poll_next(&mut self) -> Result<Option<RawFrame>, FramerError> {
        let header_len = self.mode.header_len();

        // Need at least 2 bytes to read uPackSize
        if self.buffer.len() < 2 {
            return Ok(None);
        }

        let pack_size = u16::from_le_bytes([self.buffer[0], self.buffer[1]]) as usize;

        // Validation against maximum allowed packet size
        if pack_size > self.max_packet_size {
            return Err(FramerError::PacketTooLarge {
                size: pack_size,
                max: self.max_packet_size,
            });
        }

        // Kingsoft rule: uPackSize > PackHeaderLen (must at least contain header + payload)
        if pack_size <= header_len {
            return Err(FramerError::InvalidPacketLength {
                size: pack_size,
                min: header_len + 1,
            });
        }

        // Check if full packet has arrived
        if self.buffer.len() < pack_size {
            // Need more data
            return Ok(None);
        }

        // Split packet from buffer in O(1) zero-copy
        let frame_bytes = self.buffer.split_to(pack_size).freeze();

        match self.mode {
            FramerMode::Standard => {
                let payload = frame_bytes.slice(2..);
                Ok(Some(RawFrame {
                    identify_code: None,
                    payload,
                }))
            }
            FramerMode::WithIdentify => {
                let identify_code = frame_bytes[2];
                let payload = frame_bytes.slice(3..);
                Ok(Some(RawFrame {
                    identify_code: Some(identify_code),
                    payload,
                }))
            }
        }
    }

    /// Sets the framing mode (e.g. after security handshake negotiation).
    pub fn set_mode(&mut self, mode: FramerMode) {
        self.mode = mode;
    }

    /// Returns the current framing mode.
    #[inline]
    pub fn mode(&self) -> FramerMode {
        self.mode
    }

    /// Returns current number of unparsed bytes in the buffer.
    #[inline]
    pub fn buffer_len(&self) -> usize {
        self.buffer.len()
    }

    /// Returns true if the buffer has no unparsed bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Clears the internal accumulator buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

/// Helper to encode a payload into a framed packet ready to be sent over TCP socket.
pub fn encode_frame(
    mode: FramerMode,
    identify_code: Option<u8>,
    payload: &[u8],
) -> Result<Bytes, FramerError> {
    let header_len = mode.header_len();
    let total_len = payload.len() + header_len;

    if total_len > DEFAULT_MAX_PACKET_SIZE {
        return Err(FramerError::PayloadTooLarge(payload.len()));
    }

    let mut buf = BytesMut::with_capacity(total_len);
    buf.put_u16_le(total_len as u16);

    match mode {
        FramerMode::Standard => {
            buf.put_slice(payload);
        }
        FramerMode::WithIdentify => {
            let code = identify_code.ok_or(FramerError::MissingIdentifyCode)?;
            buf.put_u8(code);
            buf.put_slice(payload);
        }
    }

    Ok(buf.freeze())
}
