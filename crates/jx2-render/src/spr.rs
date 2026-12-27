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

    /// Resolves the external `.dds` virtual path for `frame_idx` of a DDS-atlas `.spr`.
    pub fn external_dds_path(
        &self,
        base_spr_path: &str,
        frame_idx: usize,
    ) -> Result<String, RenderError> {
        if !self.is_dds_spr() {
            return Err(RenderError::UnsupportedSprFormat(
                "Only DDS sprites reference external .dds textures".to_string(),
            ));
        }
        let meta = self
            .dds_frames
            .get(frame_idx)
            .ok_or(RenderError::SprFrameIndexOutOfBounds {
                index: frame_idx,
                count: self.dds_frames.len(),
            })?;
        let stem = if base_spr_path.len() >= 4
            && base_spr_path[base_spr_path.len() - 4..].eq_ignore_ascii_case(".spr")
        {
            &base_spr_path[..base_spr_path.len() - 4]
        } else {
            base_spr_path
        };
        if meta.dds_index == 0 {
            Ok(format!("{stem}.dds"))
        } else {
            Ok(format!("{stem}_{}.dds", meta.dds_index))
        }
    }

    /// Decodes `frame_idx` of a DDS-atlas `.spr` from externally loaded `.dds` file bytes.
    pub fn decode_external_dds_frame(
        &self,
        frame_idx: usize,
        dds_bytes: &[u8],
    ) -> Result<DecodedSprFrame, RenderError> {
        if !self.is_dds_spr() {
            return Err(RenderError::UnsupportedSprFormat(
                "Sprite is not a DDS-atlas .spr".to_string(),
            ));
        }
        let meta = self
            .dds_frames
            .get(frame_idx)
            .ok_or(RenderError::SprFrameIndexOutOfBounds {
                index: frame_idx,
                count: self.dds_frames.len(),
            })?;
        let img = decode_dds(dds_bytes)?;
        let out_w = if meta.width > 0 {
            u32::from(meta.width).min(img.width)
        } else {
            img.width
        };
        let out_h = if meta.height > 0 {
            u32::from(meta.height).min(img.height)
        } else {
            img.height
        };
        let rgba = if out_w == img.width && out_h == img.height {
            img.rgba
        } else {
            let mut cropped = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
            let src_stride = (img.width as usize) * 4;
            let dst_stride = (out_w as usize) * 4;
            for y in 0..out_h as usize {
                cropped[y * dst_stride..(y + 1) * dst_stride]
                    .copy_from_slice(&img.rgba[y * src_stride..y * src_stride + dst_stride]);
            }
            cropped
        };
        Ok(DecodedSprFrame {
            width: out_w as u16,
            height: out_h as u16,
            offset_x: meta.offset_x,
            offset_y: meta.offset_y,
            rgba,
        })
    }

    /// Decodes `frame_idx` from a classic or DDS-atlas `.spr`, fetching external `.dds` bytes via `read_dds`.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §3.
    pub fn decode_frame_with_reader<F>(
        &self,
        frame_idx: usize,
        fallback_path: Option<&str>,
        read_dds: F,
    ) -> Result<DecodedSprFrame, RenderError>
    where
        F: FnOnce(&str) -> Option<Vec<u8>>,
    {
        if self.is_dds_spr() {
            let base_path = fallback_path.ok_or_else(|| {
                RenderError::UnsupportedSprFormat(
                    "DDS .spr requires a base path to resolve external .dds".to_string(),
                )
            })?;
            let dds_path = self.external_dds_path(base_path, frame_idx)?;
            let dds_bytes = read_dds(&dds_path).ok_or_else(|| {
                RenderError::UnsupportedTextureFormat(format!("Missing external DDS: {dds_path}"))
            })?;
            return self.decode_external_dds_frame(frame_idx, &dds_bytes);
        }
        self.decode_frame(frame_idx)
    }

    /// Decodes `frame_idx` from a classic or DDS-atlas `.spr` using `vfs` for external `.dds` lookup.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §3.
    pub fn decode_frame_with_vfs(
        &self,
        vfs: &jx2_vfs::VirtualFileSystem,
        frame_idx: usize,
        fallback_path: Option<&str>,
    ) -> Result<DecodedSprFrame, RenderError> {
        self.decode_frame_with_reader(frame_idx, fallback_path, |dds_path| {
            crate::npcres::read_vfs_gbk(vfs, dds_path).ok()
        })
    }
}

/// 4-byte DDS file signature (`"DDS "`).
pub const DDS_MAGIC: [u8; 4] = *b"DDS ";
/// Standard DirectDraw Surface header size (4-byte magic + 124-byte `DDS_HEADER`).
pub const DDS_HEADER_SIZE: usize = 128;

/// Decodes a DirectDraw Surface (`.dds`) buffer (DXT1/DXT3/DXT5 and uncompressed RGB/BGR/RGBA/BGRA) into RGBA8.
pub fn decode_dds(bytes: &[u8]) -> Result<crate::tga::DecodedImage, RenderError> {
    if bytes.len() < DDS_HEADER_SIZE || bytes[0..4] != DDS_MAGIC {
        return Err(RenderError::UnsupportedTextureFormat(
            "Invalid DDS header or magic".to_string(),
        ));
    }
    let header_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if header_size != 124 {
        return Err(RenderError::CorruptedTexture(format!(
            "Unexpected DDS_HEADER dwSize: {header_size}"
        )));
    }
    let height = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let width = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    if width == 0 || height == 0 {
        return Ok(crate::tga::DecodedImage {
            width,
            height,
            rgba: Vec::new(),
        });
    }

    let pf_size = u32::from_le_bytes([bytes[76], bytes[77], bytes[78], bytes[79]]);
    if pf_size != 32 {
        return Err(RenderError::CorruptedTexture(format!(
            "Unexpected DDS_PIXELFORMAT dwSize: {pf_size}"
        )));
    }
    let pf_flags = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]);
    let four_cc = &bytes[84..88];
    let rgb_bit_count = u32::from_le_bytes([bytes[88], bytes[89], bytes[90], bytes[91]]);
    let r_mask = u32::from_le_bytes([bytes[92], bytes[93], bytes[94], bytes[95]]);
    let a_mask = u32::from_le_bytes([bytes[104], bytes[105], bytes[106], bytes[107]]);
    let payload = &bytes[DDS_HEADER_SIZE..];

    let total_pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| RenderError::CorruptedTexture("DDS pixel count overflow".to_string()))?;
    let mut rgba = vec![0u8; total_pixels * 4];

    const DDPF_FOURCC: u32 = 0x4;
    const DDPF_RGB: u32 = 0x40;

    if (pf_flags & DDPF_FOURCC) != 0 {
        let blocks_w = (width as usize).div_ceil(4);
        let blocks_h = (height as usize).div_ceil(4);
        let block_bytes = match four_cc {
            b"DXT1" => 8usize,
            b"DXT3" | b"DXT5" => 16usize,
            _ => {
                return Err(RenderError::UnsupportedTextureFormat(format!(
                    "Unsupported DDS FourCC: {:?}",
                    String::from_utf8_lossy(four_cc)
                )));
            }
        };
        let expected = blocks_w * blocks_h * block_bytes;
        if payload.len() < expected {
            return Err(RenderError::CorruptedTexture(format!(
                "Truncated DDS payload: got {} bytes, expected {expected}",
                payload.len()
            )));
        }

        for by in 0..blocks_h {
            for bx in 0..blocks_w {
                let block = &payload[(by * blocks_w + bx) * block_bytes..];
                let texels = match four_cc {
                    b"DXT1" => decode_dxt1_block(block, true),
                    b"DXT3" => decode_dxt3_block(block),
                    b"DXT5" => decode_dxt5_block(block),
                    _ => unreachable!(),
                };
                for py in 0..4usize {
                    let y = by * 4 + py;
                    if y >= height as usize {
                        continue;
                    }
                    for px in 0..4usize {
                        let x = bx * 4 + px;
                        if x >= width as usize {
                            continue;
                        }
                        let dst = (y * width as usize + x) * 4;
                        rgba[dst..dst + 4].copy_from_slice(&texels[py * 4 + px]);
                    }
                }
            }
        }
    } else if (pf_flags & DDPF_RGB) != 0 && matches!(rgb_bit_count, 24 | 32) {
        let bpp = (rgb_bit_count / 8) as usize;
        let expected = total_pixels * bpp;
        if payload.len() < expected {
            return Err(RenderError::CorruptedTexture(format!(
                "Truncated uncompressed DDS payload: got {} bytes, expected {expected}",
                payload.len()
            )));
        }
        let is_rgba_order = r_mask == 0x0000_00FF;
        for i in 0..total_pixels {
            let src = &payload[i * bpp..];
            let (r, g, b) = if is_rgba_order {
                (src[0], src[1], src[2])
            } else {
                (src[2], src[1], src[0])
            };
            let a = if bpp == 4 && a_mask != 0 { src[3] } else { 255 };
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, a]);
        }
    } else {
        return Err(RenderError::UnsupportedTextureFormat(format!(
            "Unsupported DDS pixel format flags={pf_flags:#x}, bpp={rgb_bit_count}"
        )));
    }

    Ok(crate::tga::DecodedImage {
        width,
        height,
        rgba,
    })
}

#[inline]
fn rgb565_to_rgb8(c: u16) -> [u8; 3] {
    let r5 = ((c >> 11) & 0x1f) as u8;
    let g6 = ((c >> 5) & 0x3f) as u8;
    let b5 = (c & 0x1f) as u8;
    [
        (r5 << 3) | (r5 >> 2),
        (g6 << 2) | (g6 >> 4),
        (b5 << 3) | (b5 >> 2),
    ]
}

fn decode_dxt1_block(block: &[u8], allow_punchthrough: bool) -> [[u8; 4]; 16] {
    let c0_raw = u16::from_le_bytes([block[0], block[1]]);
    let c1_raw = u16::from_le_bytes([block[2], block[3]]);
    let c0 = rgb565_to_rgb8(c0_raw);
    let c1 = rgb565_to_rgb8(c1_raw);
    let mut palette = [[0u8; 4]; 4];
    palette[0] = [c0[0], c0[1], c0[2], 255];
    palette[1] = [c1[0], c1[1], c1[2], 255];
    if !allow_punchthrough || c0_raw > c1_raw {
        for ch in 0..3 {
            palette[2][ch] = ((2 * u16::from(c0[ch]) + u16::from(c1[ch])) / 3) as u8;
            palette[3][ch] = ((u16::from(c0[ch]) + 2 * u16::from(c1[ch])) / 3) as u8;
        }
        palette[2][3] = 255;
        palette[3][3] = 255;
    } else {
        for ch in 0..3 {
            palette[2][ch] = ((u16::from(c0[ch]) + u16::from(c1[ch])) / 2) as u8;
        }
        palette[2][3] = 255;
        palette[3] = [0, 0, 0, 0];
    }
    let indices = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    let mut out = [[0u8; 4]; 16];
    for (i, px) in out.iter_mut().enumerate() {
        let idx = ((indices >> (i * 2)) & 0x3) as usize;
        *px = palette[idx];
    }
    out
}

fn decode_dxt3_block(block: &[u8]) -> [[u8; 4]; 16] {
    let mut out = decode_dxt1_block(&block[8..16], false);
    for (i, px) in out.iter_mut().enumerate() {
        let byte = block[i / 2];
        let a4 = if i % 2 == 0 { byte & 0x0f } else { byte >> 4 };
        px[3] = (a4 << 4) | a4;
    }
    out
}

fn decode_dxt5_block(block: &[u8]) -> [[u8; 4]; 16] {
    let mut out = decode_dxt1_block(&block[8..16], false);
    let a0 = block[0];
    let a1 = block[1];
    let mut alphas = [0u8; 8];
    alphas[0] = a0;
    alphas[1] = a1;
    if a0 > a1 {
        for i in 1..=6usize {
            alphas[i + 1] = (((7 - i) * usize::from(a0) + i * usize::from(a1)) / 7) as u8;
        }
    } else {
        for i in 1..=4usize {
            alphas[i + 1] = (((5 - i) * usize::from(a0) + i * usize::from(a1)) / 5) as u8;
        }
        alphas[6] = 0;
        alphas[7] = 255;
    }
    let mut bits: u64 = 0;
    for (i, &b) in block[2..8].iter().enumerate() {
        bits |= u64::from(b) << (i * 8);
    }
    for (i, px) in out.iter_mut().enumerate() {
        let idx = ((bits >> (i * 3)) & 0x7) as usize;
        px[3] = alphas[idx];
    }
    out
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

        assert_eq!(
            spr.external_dds_path(r"\spr\fx\test.spr", 0).unwrap(),
            r"\spr\fx\test.dds"
        );
        assert_eq!(
            spr.external_dds_path(r"\spr\fx\test.spr", 1).unwrap(),
            r"\spr\fx\test_1.dds"
        );
    }

    fn build_dds_header(
        w: u32,
        h: u32,
        flags: u32,
        four_cc: [u8; 4],
        bpp: u32,
        r_mask: u32,
        a_mask: u32,
    ) -> Vec<u8> {
        let mut out = vec![0u8; DDS_HEADER_SIZE];
        out[0..4].copy_from_slice(&DDS_MAGIC);
        out[4..8].copy_from_slice(&124u32.to_le_bytes());
        out[12..16].copy_from_slice(&h.to_le_bytes());
        out[16..20].copy_from_slice(&w.to_le_bytes());
        out[76..80].copy_from_slice(&32u32.to_le_bytes());
        out[80..84].copy_from_slice(&flags.to_le_bytes());
        out[84..88].copy_from_slice(&four_cc);
        out[88..92].copy_from_slice(&bpp.to_le_bytes());
        out[92..96].copy_from_slice(&r_mask.to_le_bytes());
        out[104..108].copy_from_slice(&a_mask.to_le_bytes());
        out
    }

    #[test]
    fn test_decode_dds_dxt1_dxt3_dxt5_and_uncompressed() {
        // DXT1 4x4 solid red (c0 = 0xF800, c1 = 0x0000, all indices = 0)
        let mut dxt1 = build_dds_header(4, 4, 0x4, *b"DXT1", 0, 0, 0);
        dxt1.extend_from_slice(&0xF800u16.to_le_bytes());
        dxt1.extend_from_slice(&0u16.to_le_bytes());
        dxt1.extend_from_slice(&0u32.to_le_bytes());
        let img1 = decode_dds(&dxt1).expect("decode DXT1");
        assert_eq!(img1.width, 4);
        assert_eq!(img1.height, 4);
        assert_eq!(&img1.rgba[0..4], &[255, 0, 0, 255]);

        // DXT3 4x4 green with explicit 4-bit alpha 0x8 -> 0x88
        let mut dxt3 = build_dds_header(4, 4, 0x4, *b"DXT3", 0, 0, 0);
        dxt3.extend_from_slice(&[0x88; 8]);
        dxt3.extend_from_slice(&0x07E0u16.to_le_bytes());
        dxt3.extend_from_slice(&0u16.to_le_bytes());
        dxt3.extend_from_slice(&0u32.to_le_bytes());
        let img3 = decode_dds(&dxt3).expect("decode DXT3");
        assert_eq!(&img3.rgba[0..4], &[0, 255, 0, 0x88]);

        // DXT5 4x4 blue with alpha0 = 200, index = 0
        let mut dxt5 = build_dds_header(4, 4, 0x4, *b"DXT5", 0, 0, 0);
        dxt5.extend_from_slice(&[200, 100, 0, 0, 0, 0, 0, 0]);
        dxt5.extend_from_slice(&0x001Fu16.to_le_bytes());
        dxt5.extend_from_slice(&0u16.to_le_bytes());
        dxt5.extend_from_slice(&0u32.to_le_bytes());
        let img5 = decode_dds(&dxt5).expect("decode DXT5");
        assert_eq!(&img5.rgba[0..4], &[0, 0, 255, 200]);

        // Uncompressed 32-bit BGRA 2x1
        let mut bgra = build_dds_header(2, 1, 0x41, [0; 4], 32, 0x00FF_0000, 0xFF00_0000);
        bgra.extend_from_slice(&[10, 20, 30, 250, 40, 50, 60, 128]);
        let img_bgra = decode_dds(&bgra).expect("decode BGRA DDS");
        assert_eq!(&img_bgra.rgba, &[30, 20, 10, 250, 60, 50, 40, 128]);
    }
}
