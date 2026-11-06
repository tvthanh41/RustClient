//! TGA (Truevision Graphics Adapter) image parser for Kingsoft 3D Model textures.
//!
//! Reconstructs the 24-bit RGB and 32-bit RGBA TGA decoder used by `represent3.dll`
//! to load textures for characters, monsters, weapons, and accessories.
//!
//! Supports:
//! - Uncompressed True-Color (TGA Type 2, BGR 24-bit / BGRA 32-bit).
//! - Run-Length Encoded (RLE) True-Color (TGA Type 10, BGR 24-bit / BGRA 32-bit).
//! - Top-down and bottom-up vertical orientations.
//! - Conversion to standard tightly packed 32-bit RGBA8 (`[R, G, B, A]`).

use crate::error::RenderError;

/// TGA header size is always 18 bytes.
pub const TGA_HEADER_SIZE: usize = 18;

/// Image data parsed from a TGA file.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Tightly packed 32-bit RGBA pixel buffer (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Decodes a TGA image from raw binary bytes into standard RGBA8 pixel data.
pub fn decode_tga(bytes: &[u8]) -> Result<DecodedImage, RenderError> {
    if bytes.len() < TGA_HEADER_SIZE {
        return Err(RenderError::CorruptedTexture(format!(
            "TGA buffer too small: {} bytes (minimum {})",
            bytes.len(),
            TGA_HEADER_SIZE
        )));
    }

    let id_length = bytes[0] as usize;
    let colormap_type = bytes[1];
    let image_type = bytes[2];

    // Only True-color uncompressed (2) and RLE (10) are supported
    if image_type != 2 && image_type != 10 {
        return Err(RenderError::UnsupportedTextureFormat(format!(
            "Unsupported TGA image type: {} (only 2 and 10 supported)",
            image_type
        )));
    }

    if colormap_type != 0 {
        return Err(RenderError::UnsupportedTextureFormat(
            "Colormapped TGA is not supported".to_string(),
        ));
    }

    let width = u16::from_le_bytes([bytes[12], bytes[13]]) as u32;
    let height = u16::from_le_bytes([bytes[14], bytes[15]]) as u32;
    let bpp = bytes[16];
    let descriptor = bytes[17];

    if width == 0 || height == 0 {
        return Ok(DecodedImage {
            width,
            height,
            rgba: Vec::new(),
        });
    }

    if bpp != 24 && bpp != 32 {
        return Err(RenderError::UnsupportedTextureFormat(format!(
            "Unsupported TGA bit depth: {} bpp (only 24 and 32 supported)",
            bpp
        )));
    }

    let is_top_down = (descriptor & 0x20) != 0;
    let bytes_per_pixel = (bpp / 8) as usize;

    let data_offset = TGA_HEADER_SIZE + id_length;
    if data_offset > bytes.len() {
        return Err(RenderError::CorruptedTexture(format!(
            "TGA data offset {} exceeds buffer size {}",
            data_offset,
            bytes.len()
        )));
    }

    let pixel_data = &bytes[data_offset..];
    let total_pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| RenderError::CorruptedTexture("TGA pixel count overflow".to_string()))?;

    let mut raw_pixels = Vec::with_capacity(total_pixels * 4);

    if image_type == 2 {
        // Uncompressed
        let expected_bytes = total_pixels * bytes_per_pixel;
        if pixel_data.len() < expected_bytes {
            return Err(RenderError::CorruptedTexture(format!(
                "Uncompressed TGA data truncated: got {} bytes, expected {}",
                pixel_data.len(),
                expected_bytes
            )));
        }

        for i in 0..total_pixels {
            let offset = i * bytes_per_pixel;
            let b = pixel_data[offset];
            let g = pixel_data[offset + 1];
            let r = pixel_data[offset + 2];
            let a = if bytes_per_pixel == 4 {
                pixel_data[offset + 3]
            } else {
                255
            };
            raw_pixels.push(r);
            raw_pixels.push(g);
            raw_pixels.push(b);
            raw_pixels.push(a);
        }
    } else {
        // RLE Compressed (Type 10)
        let mut cursor = 0;
        while raw_pixels.len() < total_pixels * 4 && cursor < pixel_data.len() {
            let header = pixel_data[cursor];
            cursor += 1;
            let count = ((header & 0x7F) as usize) + 1;
            let is_rle = (header & 0x80) != 0;

            if is_rle {
                if cursor + bytes_per_pixel > pixel_data.len() {
                    return Err(RenderError::CorruptedTexture(
                        "Truncated RLE packet in TGA".to_string(),
                    ));
                }
                let b = pixel_data[cursor];
                let g = pixel_data[cursor + 1];
                let r = pixel_data[cursor + 2];
                let a = if bytes_per_pixel == 4 {
                    pixel_data[cursor + 3]
                } else {
                    255
                };
                cursor += bytes_per_pixel;

                for _ in 0..count {
                    if raw_pixels.len() >= total_pixels * 4 {
                        break;
                    }
                    raw_pixels.push(r);
                    raw_pixels.push(g);
                    raw_pixels.push(b);
                    raw_pixels.push(a);
                }
            } else {
                // Raw packet
                let raw_bytes_needed = count * bytes_per_pixel;
                if cursor + raw_bytes_needed > pixel_data.len() {
                    return Err(RenderError::CorruptedTexture(
                        "Truncated raw packet in RLE TGA".to_string(),
                    ));
                }
                for _ in 0..count {
                    if raw_pixels.len() >= total_pixels * 4 {
                        break;
                    }
                    let b = pixel_data[cursor];
                    let g = pixel_data[cursor + 1];
                    let r = pixel_data[cursor + 2];
                    let a = if bytes_per_pixel == 4 {
                        pixel_data[cursor + 3]
                    } else {
                        255
                    };
                    cursor += bytes_per_pixel;

                    raw_pixels.push(r);
                    raw_pixels.push(g);
                    raw_pixels.push(b);
                    raw_pixels.push(a);
                }
            }
        }

        if raw_pixels.len() < total_pixels * 4 {
            return Err(RenderError::CorruptedTexture(format!(
                "Incomplete RLE TGA: read {} pixels, expected {}",
                raw_pixels.len() / 4,
                total_pixels
            )));
        }
    }

    // TGA default is bottom-up (origin bottom-left). If not top-down, flip rows vertically.
    let final_rgba = if !is_top_down {
        let stride = (width as usize) * 4;
        let mut flipped = vec![0u8; raw_pixels.len()];
        for y in 0..height as usize {
            let src_row = (height as usize - 1 - y) * stride;
            let dst_row = y * stride;
            flipped[dst_row..dst_row + stride].copy_from_slice(&raw_pixels[src_row..src_row + stride]);
        }
        flipped
    } else {
        raw_pixels
    };

    Ok(DecodedImage {
        width,
        height,
        rgba: final_rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uncompressed_24bpp_tga() {
        // 2x2 image, 24bpp (BGR)
        let mut tga = vec![
            0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            2, 0, // width = 2
            2, 0, // height = 2
            24,   // 24 bpp
            0x20, // top-down
        ];
        // Row 0: Red (BGR: 0, 0, 255), Green (BGR: 0, 255, 0)
        tga.extend_from_slice(&[0, 0, 255, 0, 255, 0]);
        // Row 1: Blue (BGR: 255, 0, 0), White (BGR: 255, 255, 255)
        tga.extend_from_slice(&[255, 0, 0, 255, 255, 255]);

        let img = decode_tga(&tga).expect("decode uncompressed TGA");
        assert_eq!(img.width, 2);
        assert_eq!(img.height, 2);
        assert_eq!(img.rgba.len(), 16);

        // Pixel 0: Red
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
        // Pixel 1: Green
        assert_eq!(&img.rgba[4..8], &[0, 255, 0, 255]);
        // Pixel 2: Blue
        assert_eq!(&img.rgba[8..12], &[0, 0, 255, 255]);
        // Pixel 3: White
        assert_eq!(&img.rgba[12..16], &[255, 255, 255, 255]);
    }

    #[test]
    fn test_bottom_up_flip() {
        // 1x2 image, bottom-up
        let mut tga = vec![
            0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            1, 0, // width = 1
            2, 0, // height = 2
            24,   // 24 bpp
            0x00, // bottom-up
        ];
        // Bottom pixel: Red (0, 0, 255)
        tga.extend_from_slice(&[0, 0, 255]);
        // Top pixel: Blue (255, 0, 0)
        tga.extend_from_slice(&[255, 0, 0]);

        let img = decode_tga(&tga).expect("decode bottom-up TGA");
        // Row 0 (top) must now be Blue
        assert_eq!(&img.rgba[0..4], &[0, 0, 255, 255]);
        // Row 1 (bottom) must now be Red
        assert_eq!(&img.rgba[4..8], &[255, 0, 0, 255]);
    }

    #[test]
    fn test_rle_32bpp_tga() {
        // 4x1 image, 32bpp, RLE compressed: 3 red pixels followed by 1 green pixel
        let mut tga = vec![
            0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            4, 0, // width = 4
            1, 0, // height = 1
            32,   // 32 bpp
            0x20, // top-down
        ];
        // RLE packet: header 0x82 (RLE, count = 3), BGRA: [0, 0, 255, 200]
        tga.extend_from_slice(&[0x82, 0, 0, 255, 200]);
        // Raw packet: header 0x00 (raw, count = 1), BGRA: [0, 255, 0, 100]
        tga.extend_from_slice(&[0x00, 0, 255, 0, 100]);

        let img = decode_tga(&tga).expect("decode RLE TGA");
        assert_eq!(img.width, 4);
        assert_eq!(img.height, 1);
        assert_eq!(img.rgba.len(), 16);

        // 3 Red pixels with alpha 200
        for i in 0..3 {
            assert_eq!(&img.rgba[i * 4..(i + 1) * 4], &[255, 0, 0, 200]);
        }
        // 1 Green pixel with alpha 100
        assert_eq!(&img.rgba[12..16], &[0, 255, 0, 100]);
    }
}

