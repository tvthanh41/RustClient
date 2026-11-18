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
    /// 4-byte length header: `[u32 uPackSize (little-endian)] + [payload]`
    ///
    /// `KG_SocketStream` supports this via `SetHeadSize(4)`; Bishop player sockets use it.
    Standard4,
    /// Secure 5-byte header: `[u32 uPackSize (little-endian)] + [u8 identify_code] + [payload]`
    WithIdentify4,
}

impl FramerMode {
    /// Length of the frame header in bytes.
    #[inline]
    pub const fn header_len(self) -> usize {
        match self {
            FramerMode::Standard => 2,
            FramerMode::WithIdentify => 3,
            FramerMode::Standard4 => 4,
            FramerMode::WithIdentify4 => 5,
        }
    }

    /// Size of the length field (2 or 4 bytes).
    #[inline]
    pub const fn length_size(self) -> usize {
        match self {
            FramerMode::Standard | FramerMode::WithIdentify => 2,
            FramerMode::Standard4 | FramerMode::WithIdentify4 => 4,
        }
    }

    /// Whether a 1-byte identify code follows the length field.
    #[inline]
    pub const fn has_identify(self) -> bool {
        matches!(self, FramerMode::WithIdentify | FramerMode::WithIdentify4)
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
    pub fn with_capacity_and_max(
        mode: FramerMode,
        initial_capacity: usize,
        max_packet_size: usize,
    ) -> Self {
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
        let length_size = self.mode.length_size();

        // Need at least the length field.
        if self.buffer.len() < length_size {
            return Ok(None);
        }

        let pack_size = match length_size {
            2 => u16::from_le_bytes([self.buffer[0], self.buffer[1]]) as usize,
            4 => u32::from_le_bytes([
                self.buffer[0],
                self.buffer[1],
                self.buffer[2],
                self.buffer[3],
            ]) as usize,
            _ => unreachable!("FramerMode length size is always 2 or 4"),
        };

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

        let identify_code = if self.mode.has_identify() {
            Some(frame_bytes[length_size])
        } else {
            None
        };
        let payload = frame_bytes.slice(header_len..);
        Ok(Some(RawFrame {
            identify_code,
            payload,
        }))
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
    if mode.length_size() == 2 && total_len > u16::MAX as usize {
        return Err(FramerError::PayloadTooLarge(payload.len()));
    }

    let mut buf = BytesMut::with_capacity(total_len);
    match mode.length_size() {
        2 => buf.put_u16_le(total_len as u16),
        4 => buf.put_u32_le(total_len as u32),
        _ => unreachable!("FramerMode length size is always 2 or 4"),
    }

    if mode.has_identify() {
        let code = identify_code.ok_or(FramerError::MissingIdentifyCode)?;
        buf.put_u8(code);
    }
    buf.put_slice(payload);

    Ok(buf.freeze())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_byte_header_roundtrip() {
        let payload = [0x20u8; 219];
        let frame = encode_frame(FramerMode::Standard4, None, &payload).unwrap();
        assert_eq!(&frame[..4], &223u32.to_le_bytes());
        assert_eq!(&frame[4..], &payload);

        let mut framer = PacketFramer::new(FramerMode::Standard4);
        framer.feed(&frame);
        let parsed = framer.poll_next().unwrap().unwrap();
        assert_eq!(parsed.identify_code, None);
        assert_eq!(&parsed.payload[..], &payload);
    }

    #[test]
    fn four_byte_header_with_identify_roundtrip() {
        let payload = [0x20u8; 219];
        let frame = encode_frame(FramerMode::WithIdentify4, Some(0x95), &payload).unwrap();
        assert_eq!(&frame[..4], &224u32.to_le_bytes());
        assert_eq!(frame[4], 0x95);
        assert_eq!(&frame[5..], &payload);

        let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
        framer.feed(&frame);
        let parsed = framer.poll_next().unwrap().unwrap();
        assert_eq!(parsed.identify_code, Some(0x95));
        assert_eq!(&parsed.payload[..], &payload);
    }
}
