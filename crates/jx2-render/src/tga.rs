//! TGA (Truevision Graphics Adapter) image parser for Kingsoft 3D Model textures.
//!
//! Reconstructs the 24-bit RGB and 32-bit RGBA TGA decoder used by `represent3.dll`
//! to load textures for characters, monsters, weapons, and accessories.
//!
//! Supports:
//! - Uncompressed & RLE Color-Mapped (TGA Types 1 and 9, 8/16-bit palette indices).
//! - Uncompressed & RLE True-Color (TGA Types 2 and 10, BGR 24-bit / BGRA 32-bit).
//! - Uncompressed & RLE Grayscale (TGA Types 3 and 11, 8-bit / 16-bit gray+alpha).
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

    if !matches!(image_type, 1 | 2 | 3 | 9 | 10 | 11) {
        return Err(RenderError::UnsupportedTextureFormat(format!(
            "Unsupported TGA image type: {image_type}"
        )));
    }

    let is_paletted = matches!(image_type, 1 | 9);
    let is_grayscale = matches!(image_type, 3 | 11);
    let is_rle = matches!(image_type, 9..=11);

    let cm_first_entry = u16::from_le_bytes([bytes[3], bytes[4]]) as usize;
    let cm_length = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    let cm_entry_bpp = bytes[7];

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

    if is_paletted {
        if colormap_type != 1 || cm_length == 0 {
            return Err(RenderError::CorruptedTexture(
                "Paletted TGA missing color map".to_string(),
            ));
        }
        if !matches!(bpp, 8 | 16) {
            return Err(RenderError::UnsupportedTextureFormat(format!(
                "Unsupported paletted TGA index depth: {bpp} bpp"
            )));
        }
        if !matches!(cm_entry_bpp, 15 | 16 | 24 | 32) {
            return Err(RenderError::UnsupportedTextureFormat(format!(
                "Unsupported TGA palette entry depth: {cm_entry_bpp} bpp"
            )));
        }
    } else if is_grayscale {
        if !matches!(bpp, 8 | 16) {
            return Err(RenderError::UnsupportedTextureFormat(format!(
                "Unsupported grayscale TGA bit depth: {bpp} bpp"
            )));
        }
    } else if !matches!(bpp, 24 | 32) {
        return Err(RenderError::UnsupportedTextureFormat(format!(
            "Unsupported TGA bit depth: {bpp} bpp (only 24 and 32 supported)"
        )));
    }

    let is_top_down = (descriptor & 0x20) != 0;
    let bytes_per_pixel = (bpp / 8) as usize;
    let cm_bytes_per_entry = if colormap_type != 0 && cm_length > 0 {
        usize::from(cm_entry_bpp).div_ceil(8)
    } else {
        0
    };
    let cm_total_bytes = cm_length
        .checked_mul(cm_bytes_per_entry)
        .ok_or_else(|| RenderError::CorruptedTexture("TGA colormap size overflow".to_string()))?;

    let cm_offset = TGA_HEADER_SIZE
        .checked_add(id_length)
        .ok_or_else(|| RenderError::CorruptedTexture("TGA ID offset overflow".to_string()))?;
    let data_offset = cm_offset
        .checked_add(cm_total_bytes)
        .ok_or_else(|| RenderError::CorruptedTexture("TGA data offset overflow".to_string()))?;
    if data_offset > bytes.len() {
        return Err(RenderError::CorruptedTexture(format!(
            "TGA data offset {} exceeds buffer size {}",
            data_offset,
            bytes.len()
        )));
    }

    let palette: Vec<[u8; 4]> = if is_paletted {
        let cm_bytes = &bytes[cm_offset..data_offset];
        (0..cm_length)
            .map(|i| decode_tga_color(&cm_bytes[i * cm_bytes_per_entry..], cm_entry_bpp))
            .collect()
    } else {
        Vec::new()
    };

    let pixel_data = &bytes[data_offset..];
    let total_pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| RenderError::CorruptedTexture("TGA pixel count overflow".to_string()))?;

    let mut raw_pixels = Vec::with_capacity(total_pixels * 4);
    let decode_one = |src: &[u8]| -> Result<[u8; 4], RenderError> {
        if is_paletted {
            let idx = if bytes_per_pixel == 1 {
                usize::from(src[0])
            } else {
                usize::from(u16::from_le_bytes([src[0], src[1]]))
            };
            let rel = idx.checked_sub(cm_first_entry).ok_or_else(|| {
                RenderError::CorruptedTexture(format!("TGA palette index {idx} below first entry"))
            })?;
            palette.get(rel).copied().ok_or_else(|| {
                RenderError::CorruptedTexture(format!("TGA palette index {idx} out of range"))
            })
        } else if is_grayscale {
            let g = src[0];
            let a = if bytes_per_pixel == 2 { src[1] } else { 255 };
            Ok([g, g, g, a])
        } else {
            Ok(decode_tga_color(src, bpp))
        }
    };

    if !is_rle {
        let expected_bytes = total_pixels * bytes_per_pixel;
        if pixel_data.len() < expected_bytes {
            return Err(RenderError::CorruptedTexture(format!(
                "Uncompressed TGA data truncated: got {} bytes, expected {}",
                pixel_data.len(),
                expected_bytes
            )));
        }
        for i in 0..total_pixels {
            let px = decode_one(&pixel_data[i * bytes_per_pixel..])?;
            raw_pixels.extend_from_slice(&px);
        }
    } else {
        let mut cursor = 0usize;
        while raw_pixels.len() < total_pixels * 4 && cursor < pixel_data.len() {
            let header = pixel_data[cursor];
            cursor += 1;
            let count = usize::from(header & 0x7F) + 1;
            let packet_is_rle = (header & 0x80) != 0;

            if packet_is_rle {
                if cursor + bytes_per_pixel > pixel_data.len() {
                    return Err(RenderError::CorruptedTexture(
                        "Truncated RLE packet in TGA".to_string(),
                    ));
                }
                let px = decode_one(&pixel_data[cursor..])?;
                cursor += bytes_per_pixel;
                for _ in 0..count {
                    if raw_pixels.len() >= total_pixels * 4 {
                        break;
                    }
                    raw_pixels.extend_from_slice(&px);
                }
            } else {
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
                    let px = decode_one(&pixel_data[cursor..])?;
                    cursor += bytes_per_pixel;
                    raw_pixels.extend_from_slice(&px);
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
            flipped[dst_row..dst_row + stride]
                .copy_from_slice(&raw_pixels[src_row..src_row + stride]);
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

/// Decodes PNG bytes into tightly-packed RGBA8 pixels (`DecodedImage`).
/// Used for `\image\player\Texture\Shadow.png` (`0x5952fa62`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.4.
pub fn decode_png(bytes: &[u8]) -> Result<DecodedImage, RenderError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| RenderError::UnsupportedTextureFormat(format!("PNG header error: {e}")))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| RenderError::UnsupportedTextureFormat(format!("PNG decode error: {e}")))?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        other => {
            return Err(RenderError::UnsupportedTextureFormat(format!(
                "Unsupported PNG color type: {other:?}"
            )));
        }
    };
    Ok(DecodedImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

#[inline]
fn decode_tga_color(src: &[u8], bpp: u8) -> [u8; 4] {
    match bpp {
        15 | 16 => {
            let v = u16::from_le_bytes([src[0], src[1]]);
            let r5 = ((v >> 10) & 0x1f) as u8;
            let g5 = ((v >> 5) & 0x1f) as u8;
            let b5 = (v & 0x1f) as u8;
            let a = if bpp == 16 && (v & 0x8000) == 0 {
                0
            } else {
                255
            };
            [
                (r5 << 3) | (r5 >> 2),
                (g5 << 3) | (g5 >> 2),
                (b5 << 3) | (b5 >> 2),
                a,
            ]
        }
        24 => [src[2], src[1], src[0], 255],
        32 => [src[2], src[1], src[0], src[3]],
        _ => [0, 0, 0, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uncompressed_24bpp_tga() {
        // 2x2 image, 24bpp (BGR)
        let mut tga = vec![
            0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, // width = 2
            2, 0,    // height = 2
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
            0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, // width = 1
            2, 0,    // height = 2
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
            0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, // width = 4
            1, 0,    // height = 1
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

    #[test]
    fn test_paletted_and_grayscale_tga_types() {
        // Type 1: uncompressed paletted (2x1, 24bpp palette)
        let mut tga1 = vec![
            0, 1, 1, // id=0, colormap=1, type=1
            0, 0, 2, 0, 24, // first=0, len=2, entry_bpp=24
            0, 0, 0, 0, 2, 0, 1, 0, 8, 0x20, // w=2, h=1, bpp=8, top-down
        ];
        tga1.extend_from_slice(&[0, 0, 255, 0, 255, 0]); // palette: Red, Green (BGR)
        tga1.extend_from_slice(&[0, 1]);
        let img1 = decode_tga(&tga1).expect("type 1 paletted");
        assert_eq!(&img1.rgba, &[255, 0, 0, 255, 0, 255, 0, 255]);

        // Type 9: RLE paletted (3x1, 32bpp palette)
        let mut tga9 = vec![0, 1, 9, 0, 0, 2, 0, 32, 0, 0, 0, 0, 3, 0, 1, 0, 8, 0x20];
        tga9.extend_from_slice(&[255, 0, 0, 128, 0, 0, 255, 255]); // Blue(128), Red(255)
        tga9.extend_from_slice(&[0x81, 0, 0x00, 1]); // 2x idx 0, 1x idx 1
        let img9 = decode_tga(&tga9).expect("type 9 RLE paletted");
        assert_eq!(
            &img9.rgba,
            &[0, 0, 255, 128, 0, 0, 255, 128, 255, 0, 0, 255]
        );

        // Type 3: uncompressed 8-bit grayscale
        let tga3 = [
            0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 8, 0x20, 40, 200,
        ];
        let img3 = decode_tga(&tga3).expect("type 3 grayscale");
        assert_eq!(&img3.rgba, &[40, 40, 40, 255, 200, 200, 200, 255]);

        // Type 11: RLE 16-bit grayscale+alpha
        let tga11 = [
            0, 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 1, 0, 16, 0x20, 0x81, 100, 180, 0x00, 50,
            255,
        ];
        let img11 = decode_tga(&tga11).expect("type 11 RLE grayscale");
        assert_eq!(
            &img11.rgba,
            &[100, 100, 100, 180, 100, 100, 100, 180, 50, 50, 50, 255]
        );
    }

    #[test]
    fn decode_png_decodes_rgba_rgb_and_rejects_corrupt() {
        fn encode(width: u32, height: u32, color: png::ColorType, pixels: &[u8]) -> Vec<u8> {
            let mut out = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut out, width, height);
                encoder.set_color(color);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header().expect("png header");
                writer.write_image_data(pixels).expect("png data");
            }
            out
        }

        let rgba_bytes = encode(
            2,
            1,
            png::ColorType::Rgba,
            &[10, 20, 30, 200, 255, 0, 128, 64],
        );
        let rgba_img = decode_png(&rgba_bytes).expect("decode RGBA PNG");
        assert_eq!(rgba_img.width, 2);
        assert_eq!(rgba_img.height, 1);
        assert_eq!(rgba_img.rgba, vec![10, 20, 30, 200, 255, 0, 128, 64]);

        let rgb_bytes = encode(2, 1, png::ColorType::Rgb, &[1, 2, 3, 250, 240, 230]);
        let rgb_img = decode_png(&rgb_bytes).expect("decode RGB PNG");
        assert_eq!(rgb_img.width, 2);
        assert_eq!(rgb_img.height, 1);
        assert_eq!(rgb_img.rgba, vec![1, 2, 3, 255, 250, 240, 230, 255]);

        assert!(decode_png(b"not a png").is_err());
        assert!(decode_png(&rgba_bytes[..16]).is_err());
    }
}
