//! Binary 2D Sprite (`.spr`) parser and RLE decompressor for JX2 client.
//!
//! Reconstructs the 2D Sprite media handling from `represent3.dll` (`sprite_media_t`
//! at `VA 0x100099b0`, `sprite_frame_media_t` at `VA 0x10008d30`, and
//! RLE decompressor at `VA 0x10008c40` / `0x10009a90`).
//!
//! Supports:
//! - Monolithic and PAK-fragmented RLE Sprites (`reserved[0] == 0`) with 256-color palette.
//! - DDS Atlas Sprites (`reserved[0] != 0` / `new_sprite_frame_t`).
//! - Lazy per-frame decompression into packed RGBA8 (`[R, G, B, A]`).

use crate::error::RenderError;

/// Raw header magic signature: ASCII `"SPR\0"` (`0x00525053`).
pub const SPR_MAGIC: [u8; 4] = [b'S', b'P', b'R', 0];

/// Header structure of a `.spr` file (32 bytes = 0x20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprHeader {
    /// File signature (`"SPR\0"`).
    pub signature: [u8; 4],
    /// Sprite canvas width.
    pub width: u16,
    /// Sprite canvas height.
    pub height: u16,
    /// Center anchor X offset (`RUIMAGE_RENDER_FLAG_REF_SPOT`).
    pub center_x: u16,
    /// Center anchor Y offset (`RUIMAGE_RENDER_FLAG_REF_SPOT`).
    pub center_y: u16,
    /// Total number of animation frames across all directions.
    pub frame_count: u16,
    /// Number of palette colors (always 256 for standard RLE sprites).
    pub color_count: u16,
    /// Number of discrete facing directions (e.g., 1, 8, or 16).
    pub directions: u16,
    /// Playback interval / tick delay between frames.
    pub interval: u16,
    /// Reserved fields (`reserved[0]` is flag `bNewSpr` for DDS atlas sprites).
    pub reserved: [u16; 6],
}

impl SprHeader {
    /// Fixed size in bytes of the SPR header on disk.
    pub const SIZE: usize = 32;

    /// Checks if this sprite uses the modern DDS-Atlas storage variant.
    #[inline]
    pub fn is_dds_spr(&self) -> bool {
        self.reserved[0] != 0
    }
}

/// 24-bit RGB Palette Color entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SprPaletteColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Offset and length entry in the `SPROFFS` index table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SprFrameOffset {
    /// Byte offset relative to the end of the `SPROFFS` table.
    pub offset: u32,
    /// Total byte length of this frame record (including 8-byte frame header + RLE data).
    pub length: u32,
}

/// 8-byte header preceding each individual frame's RLE stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SprFrameHeader {
    /// Bounding width of this frame.
    pub width: u16,
    /// Bounding height of this frame.
    pub height: u16,
    /// Sub-frame X offset relative to sprite canvas center.
    pub offset_x: i16,
    /// Sub-frame Y offset relative to sprite canvas center.
    pub offset_y: i16,
}

impl SprFrameHeader {
    /// Fixed size of individual frame header on disk.
    pub const SIZE: usize = 8;
}

/// 10-byte metadata entry for DDS Atlas Sprites (`new_sprite_frame_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SprDdsFrameMeta {
    pub offset_x: i16,
    pub offset_y: i16,
    pub width: u16,
    pub height: u16,
    pub dds_index: u16,
}

impl SprDdsFrameMeta {
    /// Fixed size of DDS frame metadata on disk.
    pub const SIZE: usize = 10;
}

/// Decompressed 32-bit RGBA sprite animation frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSprFrame {
    /// Frame width in pixels.
    pub width: u16,
    /// Frame height in pixels.
    pub height: u16,
    /// Frame X offset relative to sprite canvas.
    pub offset_x: i16,
    /// Frame Y offset relative to sprite canvas.
    pub offset_y: i16,
    /// Decompressed tightly-packed RGBA8 pixel data (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Parsed `.spr` binary container.
///
/// Keeps RLE frames compressed in memory and decompresses on demand (`decode_frame`).
#[derive(Debug, Clone)]
pub struct SprFile {
    /// Global header information.
    pub header: SprHeader,
    /// Color palette (256 entries for RLE sprites, empty for DDS sprites).
    pub palette: Vec<SprPaletteColor>,
    /// Frame offsets table (`SPROFFS` for RLE sprites).
    pub frame_offsets: Vec<SprFrameOffset>,
    /// Frame metadata for DDS Atlas sprites.
    pub dds_frames: Vec<SprDdsFrameMeta>,
    /// Raw unparsed frame data bytes starting from end of index table.
    raw_frames_data: Vec<u8>,
}

impl SprFile {
    /// Parses a `.spr` binary file from an in-memory byte slice.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        if bytes.len() < SprHeader::SIZE {
            return Err(RenderError::InvalidSprHeader(format!(
                "File size ({} bytes) is smaller than SPR header ({} bytes)",
                bytes.len(),
                SprHeader::SIZE
            )));
        }

        let signature = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if signature != SPR_MAGIC {
            return Err(RenderError::InvalidSprHeader(format!(
                "Invalid signature {:?}, expected {:?}",
                signature, SPR_MAGIC
            )));
        }

        let width = u16::from_le_bytes([bytes[4], bytes[5]]);
        let height = u16::from_le_bytes([bytes[6], bytes[7]]);
        let center_x = u16::from_le_bytes([bytes[8], bytes[9]]);
        let center_y = u16::from_le_bytes([bytes[10], bytes[11]]);
        let frame_count = u16::from_le_bytes([bytes[12], bytes[13]]);
        let color_count = u16::from_le_bytes([bytes[14], bytes[15]]);
        let directions = u16::from_le_bytes([bytes[16], bytes[17]]);
        let interval = u16::from_le_bytes([bytes[18], bytes[19]]);

        let mut reserved = [0u16; 6];
        for (i, item) in reserved.iter_mut().enumerate() {
            let off = 20 + i * 2;
            *item = u16::from_le_bytes([bytes[off], bytes[off + 1]]);
        }

        let header = SprHeader {
            signature,
            width,
            height,
            center_x,
            center_y,
            frame_count,
            color_count,
            directions,
            interval,
            reserved,
        };

        if header.is_dds_spr() {
            // DDS-Atlas sprite: no palette, frame_count * 10 bytes metadata directly after header
            let meta_bytes = (frame_count as usize)
                .checked_mul(SprDdsFrameMeta::SIZE)
                .ok_or_else(|| {
                    RenderError::InvalidSprHeader("Frame count overflow for DDS meta".to_string())
                })?;
            let required_size = SprHeader::SIZE
                .checked_add(meta_bytes)
                .ok_or_else(|| RenderError::InvalidSprHeader("Offset overflow".to_string()))?;

            if bytes.len() < required_size {
                return Err(RenderError::InvalidSprHeader(format!(
                    "File size {} too small for {} DDS frames (need {})",
                    bytes.len(),
                    frame_count,
                    required_size
                )));
            }

            let mut dds_frames = Vec::with_capacity(frame_count as usize);
            for i in 0..frame_count as usize {
                let off = SprHeader::SIZE + i * SprDdsFrameMeta::SIZE;
                let offset_x = i16::from_le_bytes([bytes[off], bytes[off + 1]]);
                let offset_y = i16::from_le_bytes([bytes[off + 2], bytes[off + 3]]);
                let fw = u16::from_le_bytes([bytes[off + 4], bytes[off + 5]]);
                let fh = u16::from_le_bytes([bytes[off + 6], bytes[off + 7]]);
                let dds_index = u16::from_le_bytes([bytes[off + 8], bytes[off + 9]]);
                dds_frames.push(SprDdsFrameMeta {
                    offset_x,
                    offset_y,
                    width: fw,
                    height: fh,
                    dds_index,
                });
            }

            Ok(Self {
                header,
                palette: Vec::new(),
                frame_offsets: Vec::new(),
                dds_frames,
                raw_frames_data: Vec::new(),
            })
        } else {
            // Traditional RLE sprite with 256 RGB palette
            let palette_size = (color_count as usize).checked_mul(3).ok_or_else(|| {
                RenderError::InvalidSprHeader("Palette color count overflow".to_string())
            })?;
            let sproffs_offset = SprHeader::SIZE
                .checked_add(palette_size)
                .ok_or_else(|| RenderError::InvalidSprHeader("Offset overflow".to_string()))?;
            let sproffs_len = (frame_count as usize).checked_mul(8).ok_or_else(|| {
                RenderError::InvalidSprHeader("SPROFFS size overflow".to_string())
            })?;
            let frames_base = sproffs_offset
                .checked_add(sproffs_len)
                .ok_or_else(|| RenderError::InvalidSprHeader("Offset overflow".to_string()))?;

            if bytes.len() < frames_base {
                return Err(RenderError::InvalidSprHeader(format!(
                    "File size {} too small for header, palette and SPROFFS (need {})",
                    bytes.len(),
                    frames_base
                )));
            }

            // Extract palette
            let mut palette = Vec::with_capacity(color_count as usize);
            for i in 0..color_count as usize {
                let off = SprHeader::SIZE + i * 3;
                palette.push(SprPaletteColor {
                    r: bytes[off],
                    g: bytes[off + 1],
                    b: bytes[off + 2],
                });
            }

            // Extract SPROFFS
            let mut frame_offsets = Vec::with_capacity(frame_count as usize);
            for i in 0..frame_count as usize {
                let off = sproffs_offset + i * 8;
                let offset = u32::from_le_bytes([
                    bytes[off],
                    bytes[off + 1],
                    bytes[off + 2],
                    bytes[off + 3],
                ]);
                let length = u32::from_le_bytes([
                    bytes[off + 4],
                    bytes[off + 5],
                    bytes[off + 6],
                    bytes[off + 7],
                ]);

                // Bounds check each frame offset against file size
                let frame_start = frames_base.checked_add(offset as usize).ok_or_else(|| {
                    RenderError::InvalidSprHeader(format!("Frame {} offset overflow", i))
                })?;
                let frame_end = frame_start.checked_add(length as usize).ok_or_else(|| {
                    RenderError::InvalidSprHeader(format!("Frame {} length overflow", i))
                })?;
                if frame_end > bytes.len() {
                    return Err(RenderError::InvalidSprHeader(format!(
                        "Frame {} bounds [{}..{}] exceed file size {}",
                        i,
                        frame_start,
                        frame_end,
                        bytes.len()
                    )));
                }

                frame_offsets.push(SprFrameOffset { offset, length });
            }

            let raw_frames_data = bytes[frames_base..].to_vec();

            Ok(Self {
                header,
                palette,
                frame_offsets,
                dds_frames: Vec::new(),
                raw_frames_data,
            })
        }
    }

    /// Number of animation frames.
    #[inline]
    pub fn frame_count(&self) -> usize {
        self.header.frame_count as usize
    }

    /// Number of directions.
    #[inline]
    pub fn directions(&self) -> u16 {
        self.header.directions
    }

    /// Playback tick interval.
    #[inline]
    pub fn interval(&self) -> u16 {
        self.header.interval
    }

    /// Returns true if this is a DDS-backed sprite.
    #[inline]
    pub fn is_dds_spr(&self) -> bool {
        self.header.is_dds_spr()
    }

    /// Reference to frame offsets table (empty for DDS sprites).
    #[inline]
    pub fn frame_offsets(&self) -> &[SprFrameOffset] {
        &self.frame_offsets
    }

    /// Reference to DDS frame metadata (empty for RLE sprites).
    #[inline]
    pub fn dds_frames(&self) -> &[SprDdsFrameMeta] {
        &self.dds_frames
    }

    /// Reference to color palette.
    #[inline]
    pub fn palette(&self) -> &[SprPaletteColor] {
        &self.palette
    }

    /// Returns the frame header (dimensions & offsets) for a specific frame.
    pub fn frame_header(&self, frame_idx: usize) -> Result<SprFrameHeader, RenderError> {
        if self.is_dds_spr() {
            let meta =
                self.dds_frames
                    .get(frame_idx)
                    .ok_or(RenderError::SprFrameIndexOutOfBounds {
                        index: frame_idx,
                        count: self.dds_frames.len(),
                    })?;
            return Ok(SprFrameHeader {
                width: meta.width,
                height: meta.height,
                offset_x: meta.offset_x,
                offset_y: meta.offset_y,
            });
        }

        let entry =
            self.frame_offsets
                .get(frame_idx)
                .ok_or(RenderError::SprFrameIndexOutOfBounds {
                    index: frame_idx,
                    count: self.frame_offsets.len(),
                })?;

        if (entry.length as usize) < SprFrameHeader::SIZE {
            return Err(RenderError::CorruptedSprFrame(format!(
                "Frame {} length {} is smaller than header size {}",
                frame_idx,
                entry.length,
                SprFrameHeader::SIZE
            )));
        }

        let start = entry.offset as usize;
        let bytes = &self.raw_frames_data[start..start + SprFrameHeader::SIZE];
        let width = u16::from_le_bytes([bytes[0], bytes[1]]);
        let height = u16::from_le_bytes([bytes[2], bytes[3]]);
        let offset_x = i16::from_le_bytes([bytes[4], bytes[5]]);
        let offset_y = i16::from_le_bytes([bytes[6], bytes[7]]);

        Ok(SprFrameHeader {
            width,
            height,
            offset_x,
            offset_y,
        })
    }

    /// Returns raw frame bytes (including 8-byte frame header) for a specific frame index.
    pub fn raw_frame_bytes(&self, frame_idx: usize) -> Result<&[u8], RenderError> {
        if self.is_dds_spr() {
            return Err(RenderError::UnsupportedSprFormat(
                "DDS sprite has no raw RLE frame bytes".to_string(),
            ));
        }

        let entry =
            self.frame_offsets
                .get(frame_idx)
                .ok_or(RenderError::SprFrameIndexOutOfBounds {
                    index: frame_idx,
                    count: self.frame_offsets.len(),
                })?;

        let start = entry.offset as usize;
        let end = start
            .checked_add(entry.length as usize)
            .ok_or_else(|| RenderError::CorruptedSprFrame("Frame length overflow".to_string()))?;

        if end > self.raw_frames_data.len() {
            return Err(RenderError::CorruptedSprFrame(format!(
                "Frame {} [{}..{}] exceeds raw frame buffer {}",
                frame_idx,
                start,
                end,
                self.raw_frames_data.len()
            )));
        }

        Ok(&self.raw_frames_data[start..end])
    }

    /// Decompresses an individual RLE frame into tightly-packed 32-bit RGBA pixel data.
    pub fn decode_frame(&self, frame_idx: usize) -> Result<DecodedSprFrame, RenderError> {
        if self.is_dds_spr() {
            return Err(RenderError::UnsupportedSprFormat(
                "DDS sprite frames must be loaded from external .dds textures".to_string(),
            ));
        }

        let frame_header = self.frame_header(frame_idx)?;
        let fw = frame_header.width as usize;
        let fh = frame_header.height as usize;

        // Zero-dimension edge case: return empty RGBA buffer safely
        if fw == 0 || fh == 0 {
            return Ok(DecodedSprFrame {
                width: frame_header.width,
                height: frame_header.height,
                offset_x: frame_header.offset_x,
                offset_y: frame_header.offset_y,
                rgba: Vec::new(),
            });
        }

        let total_pixels = fw
            .checked_mul(fh)
            .ok_or_else(|| RenderError::CorruptedSprFrame("Pixel count overflow".to_string()))?;
        let buffer_len = total_pixels.checked_mul(4).ok_or_else(|| {
            RenderError::CorruptedSprFrame("RGBA buffer length overflow".to_string())
        })?;

        // Preallocate RGBA8 buffer initialized to zero (alpha = 0, transparent)
        let mut rgba = vec![0u8; buffer_len];

        let frame_data = self.raw_frame_bytes(frame_idx)?;
        let rle = &frame_data[SprFrameHeader::SIZE..];

        let mut pos = 0;
        let mut lines_left = fh;
        let mut rem_x = fw as i32;
        let mut pixel_idx = 0;

        while lines_left > 0 && pos < rle.len() {
            if pos + 2 > rle.len() {
                return Err(RenderError::CorruptedSprFrame(format!(
                    "Frame {} truncated RLE header at pos {}",
                    frame_idx, pos
                )));
            }

            let run_len = rle[pos] as usize;
            let alpha = rle[pos + 1];
            pos += 2;

            if run_len == 0 {
                continue;
            }

            if pixel_idx + run_len > total_pixels {
                return Err(RenderError::CorruptedSprFrame(format!(
                    "Frame {} RLE run exceeds pixel bounds: {} + {} > {}",
                    frame_idx, run_len, pixel_idx, total_pixels
                )));
            }

            rem_x -= run_len as i32;

            if alpha == 0 {
                // Transparent run: bytes are already 0 in rgba buffer
                pixel_idx += run_len;
            } else {
                if pos + run_len > rle.len() {
                    return Err(RenderError::CorruptedSprFrame(format!(
                        "Frame {} truncated palette stream: needed {} at pos {}, total {}",
                        frame_idx,
                        run_len,
                        pos,
                        rle.len()
                    )));
                }

                for _ in 0..run_len {
                    let pal_idx = rle[pos] as usize;
                    pos += 1;

                    let color = self.palette.get(pal_idx).ok_or_else(|| {
                        RenderError::CorruptedSprFrame(format!(
                            "Frame {} palette index {} out of bounds (palette size {})",
                            frame_idx,
                            pal_idx,
                            self.palette.len()
                        ))
                    })?;

                    let byte_offset = pixel_idx * 4;
                    rgba[byte_offset] = color.r;
                    rgba[byte_offset + 1] = color.g;
                    rgba[byte_offset + 2] = color.b;
                    rgba[byte_offset + 3] = alpha;
                    pixel_idx += 1;
                }
            }

            while rem_x <= 0 && lines_left > 0 {
                rem_x += fw as i32;
                lines_left -= 1;
            }
        }

        if pixel_idx != total_pixels || lines_left != 0 {
            return Err(RenderError::CorruptedSprFrame(format!(
                "Frame {} incomplete: decoded {}/{} pixels, lines left: {}",
                frame_idx, pixel_idx, total_pixels, lines_left
            )));
        }

        Ok(DecodedSprFrame {
            width: frame_header.width,
            height: frame_header.height,
            offset_x: frame_header.offset_x,
            offset_y: frame_header.offset_y,
            rgba,
        })
    }

    /// Decompresses all frames of the sprite into a vector of `DecodedSprFrame`.
    pub fn decode_all_frames(&self) -> Result<Vec<DecodedSprFrame>, RenderError> {
        let count = self.frame_count();
        let mut frames = Vec::with_capacity(count);
        for i in 0..count {
            frames.push(self.decode_frame(i)?);
        }
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_spr(
        width: u16,
        height: u16,
        frames: &[(u16, u16, i16, i16, Vec<u8>)],
        palette: &[SprPaletteColor],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        // Header
        out.extend_from_slice(&SPR_MAGIC);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // cx
        out.extend_from_slice(&0u16.to_le_bytes()); // cy
        out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
        out.extend_from_slice(&(palette.len() as u16).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // dir
        out.extend_from_slice(&1u16.to_le_bytes()); // interval
        out.extend_from_slice(&[0u8; 12]); // reserved

        // Palette
        for c in palette {
            out.push(c.r);
            out.push(c.g);
            out.push(c.b);
        }

        // SPROFFS placeholder
        let sproffs_pos = out.len();
        out.resize(sproffs_pos + frames.len() * 8, 0);

        let mut offset = 0u32;
        for (i, (fw, fh, ox, oy, rle)) in frames.iter().enumerate() {
            let frame_start = out.len();
            out.extend_from_slice(&fw.to_le_bytes());
            out.extend_from_slice(&fh.to_le_bytes());
            out.extend_from_slice(&ox.to_le_bytes());
            out.extend_from_slice(&oy.to_le_bytes());
            out.extend_from_slice(rle);
            let length = (out.len() - frame_start) as u32;

            // Fill SPROFFS entry
            let entry_pos = sproffs_pos + i * 8;
            out[entry_pos..entry_pos + 4].copy_from_slice(&offset.to_le_bytes());
            out[entry_pos + 4..entry_pos + 8].copy_from_slice(&length.to_le_bytes());

            offset += length;
        }

        out
    }

    #[test]
    fn test_parse_invalid_headers() {
        // Less than 32 bytes
        assert!(matches!(
            SprFile::parse(&[0u8; 10]),
            Err(RenderError::InvalidSprHeader(_))
        ));

        // Wrong signature
        let mut bad_sig = [0u8; 32];
        bad_sig[0..4].copy_from_slice(b"TEST");
        assert!(matches!(
            SprFile::parse(&bad_sig),
            Err(RenderError::InvalidSprHeader(_))
        ));
    }

    #[test]
    fn test_synthetic_rle_roundtrip() {
        let mut palette = vec![SprPaletteColor::default(); 256];
        palette[1] = SprPaletteColor { r: 255, g: 0, b: 0 }; // Red
        palette[2] = SprPaletteColor { r: 0, g: 255, b: 0 }; // Green

        // 4x2 frame:
        // Line 0: 2 transparent, 2 red (alpha 255) -> [2, 0], [2, 255, 1, 1]
        // Line 1: 4 green (alpha 128) -> [4, 128, 2, 2, 2, 2]
        let mut rle = Vec::new();
        rle.extend_from_slice(&[2, 0]); // 2 transparent
        rle.extend_from_slice(&[2, 255, 1, 1]); // 2 red
        rle.extend_from_slice(&[4, 128, 2, 2, 2, 2]); // 4 green

        let spr_data = build_synthetic_spr(4, 2, &[(4, 2, 0, 0, rle)], &palette);
        let spr = SprFile::parse(&spr_data).expect("Parsing synthetic SPR must succeed");

        assert_eq!(spr.frame_count(), 1);
        assert_eq!(spr.directions(), 1);
        assert!(!spr.is_dds_spr());

        let frame = spr.decode_frame(0).expect("Decoding frame 0 must succeed");
        assert_eq!(frame.width, 4);
        assert_eq!(frame.height, 2);
        assert_eq!(frame.rgba.len(), 4 * 2 * 4);

        // Pixel 0, 1 (transparent)
        assert_eq!(&frame.rgba[0..4], &[0, 0, 0, 0]);
        assert_eq!(&frame.rgba[4..8], &[0, 0, 0, 0]);

        // Pixel 2, 3 (red, alpha 255)
        assert_eq!(&frame.rgba[8..12], &[255, 0, 0, 255]);
        assert_eq!(&frame.rgba[12..16], &[255, 0, 0, 255]);

        // Line 1: 4 pixels green, alpha 128
        for i in 4..8 {
            assert_eq!(&frame.rgba[i * 4..i * 4 + 4], &[0, 255, 0, 128]);
        }
    }

    #[test]
    fn test_zero_dimensions_frame() {
        let palette = vec![SprPaletteColor::default(); 256];
        let spr_data = build_synthetic_spr(0, 0, &[(0, 0, 0, 0, Vec::new())], &palette);
        let spr = SprFile::parse(&spr_data).expect("Must parse");
        let frame = spr
            .decode_frame(0)
            .expect("Must decode zero dimension frame");
        assert_eq!(frame.width, 0);
        assert_eq!(frame.height, 0);
        assert!(frame.rgba.is_empty());
    }

    #[test]
    fn test_corrupted_rle_stream_errors() {
        let palette = vec![SprPaletteColor::default(); 256];

        // 1. Truncated header (only 1 byte for run header)
        let rle_truncated_header = vec![4];
        let spr_data1 = build_synthetic_spr(4, 1, &[(4, 1, 0, 0, rle_truncated_header)], &palette);
        let spr1 = SprFile::parse(&spr_data1).unwrap();
        assert!(matches!(
            spr1.decode_frame(0),
            Err(RenderError::CorruptedSprFrame(_))
        ));

        // 2. Truncated palette indices
        let rle_truncated_indices = vec![4, 255, 1, 1]; // expects 4 indices, only 2 provided
        let spr_data2 = build_synthetic_spr(4, 1, &[(4, 1, 0, 0, rle_truncated_indices)], &palette);
        let spr2 = SprFile::parse(&spr_data2).unwrap();
        assert!(matches!(
            spr2.decode_frame(0),
            Err(RenderError::CorruptedSprFrame(_))
        ));

        // 3. Pixel count overflow
        let rle_overflow = vec![10, 0]; // 10 pixels for 4x1 image
        let spr_data3 = build_synthetic_spr(4, 1, &[(4, 1, 0, 0, rle_overflow)], &palette);
        let spr3 = SprFile::parse(&spr_data3).unwrap();
        assert!(matches!(
            spr3.decode_frame(0),
            Err(RenderError::CorruptedSprFrame(_))
        ));

        // 4. Incomplete frame (only 2 pixels for 4x1 image)
        let rle_incomplete = vec![2, 0];
        let spr_data4 = build_synthetic_spr(4, 1, &[(4, 1, 0, 0, rle_incomplete)], &palette);
        let spr4 = SprFile::parse(&spr_data4).unwrap();
        assert!(matches!(
            spr4.decode_frame(0),
            Err(RenderError::CorruptedSprFrame(_))
        ));
    }

    #[test]
    fn test_dds_spr_metadata_parse() {
        let mut dds_spr = vec![0u8; 32 + 20];
        dds_spr[0..4].copy_from_slice(&SPR_MAGIC);
        dds_spr[12..14].copy_from_slice(&2u16.to_le_bytes()); // 2 frames
        dds_spr[20..22].copy_from_slice(&1u16.to_le_bytes()); // reserved[0] = 1 (DDS flag)

        // Frame 0: ox=10, oy=-5, w=64, h=64, dds_index=0
        dds_spr[32..34].copy_from_slice(&10i16.to_le_bytes());
        dds_spr[34..36].copy_from_slice(&(-5i16).to_le_bytes());
        dds_spr[36..38].copy_from_slice(&64u16.to_le_bytes());
        dds_spr[38..40].copy_from_slice(&64u16.to_le_bytes());
        dds_spr[40..42].copy_from_slice(&0u16.to_le_bytes());

        // Frame 1: ox=12, oy=-4, w=64, h=64, dds_index=1
        dds_spr[42..44].copy_from_slice(&12i16.to_le_bytes());
        dds_spr[44..46].copy_from_slice(&(-4i16).to_le_bytes());
        dds_spr[46..48].copy_from_slice(&64u16.to_le_bytes());
        dds_spr[48..50].copy_from_slice(&64u16.to_le_bytes());
        dds_spr[50..52].copy_from_slice(&1u16.to_le_bytes());

        let spr = SprFile::parse(&dds_spr).expect("Must parse DDS sprite metadata");
        assert!(spr.is_dds_spr());
        assert_eq!(spr.dds_frames().len(), 2);
        assert_eq!(spr.dds_frames()[0].offset_x, 10);
        assert_eq!(spr.dds_frames()[0].offset_y, -5);
        assert_eq!(spr.dds_frames()[1].dds_index, 1);

        // decode_frame on DDS sprite must return UnsupportedSprFormat
        assert!(matches!(
            spr.decode_frame(0),
            Err(RenderError::UnsupportedSprFormat(_))
        ));
    }
}
