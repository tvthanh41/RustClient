//! Atlas glyph CPU cho văn bản: đóng gói bitmap `R8Unorm` của cả 3 font `ASF`.
//!
//! Mỗi glyph 1 byte/pixel (alpha), xếp theo **shelf packing** với 1 px đệm để tránh
//! bleeding khi lấy mẫu `Nearest`. Một pixel trắng được chừa ở góc `(0,0)` để vẽ nền
//! (`<bclr>`) và gạch chân.

use std::collections::HashMap;

use jx2_text::{AdvanceMode, AsfMeasurer, FontSet, TextMeasurer, tcvn3_byte_to_char};

use crate::error::RenderError;

/// Khóa glyph: `(cỡ font, mã ký tự)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    /// `cell_height` của font (12/14/16).
    pub font_height: u16,
    /// Mã ký tự TCVN3 (0..=511).
    pub code: u16,
}

/// Vị trí + UV của một glyph trong atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphSlot {
    /// X pixel trong atlas.
    pub x: u32,
    /// Y pixel trong atlas.
    pub y: u32,
    /// Rộng (px).
    pub width: u32,
    /// Cao (px).
    pub height: u32,
    /// UV `[u0, v0, u1, v1]` chuẩn hoá.
    pub uv: [f32; 4],
    /// Bề rộng advance (px) dùng cho nền/gạch chân.
    pub advance: f32,
}

/// Atlas glyph đã đóng gói (CPU), sẵn sàng upload `R8Unorm`.
#[derive(Debug, Clone)]
pub struct GlyphAtlas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    slots: HashMap<GlyphKey, GlyphSlot>,
    white_uv: [f32; 4],
}

impl GlyphAtlas {
    /// Rộng atlas (px).
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Cao atlas (px).
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Dữ liệu alpha `R8` (dài `width*height`).
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Số glyph đã đóng gói.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// `true` nếu atlas rỗng.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Lấy slot của glyph.
    #[must_use]
    pub fn slot(&self, font_height: u16, code: u16) -> Option<GlyphSlot> {
        self.slots.get(&GlyphKey { font_height, code }).copied()
    }

    /// UV của pixel trắng (dùng cho quad đặc).
    #[must_use]
    pub fn white_uv(&self) -> [f32; 4] {
        self.white_uv
    }

    /// Giá trị alpha tại `(x, y)` — dùng cho test.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[(y * self.width + x) as usize])
    }
}

/// Đóng gói toàn bộ glyph của `fonts` vào một atlas `R8Unorm`.
///
/// # Lỗi
///
/// Trả [`RenderError::AtlasFull`] nếu không đủ chỗ (1024×1024).
pub fn build_glyph_atlas(fonts: &FontSet) -> Result<GlyphAtlas, RenderError> {
    const SIZE: u32 = 1024;
    const PAD: u32 = 1;

    let mut pixels = vec![0u8; (SIZE * SIZE) as usize];
    let mut slots = HashMap::new();

    // Pixel trắng ở góc (0,0) cho quad đặc.
    pixels[0] = 255;
    let white_uv = [
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
    ];

    let mut cursor_x = 2u32;
    let mut cursor_y = 0u32;
    let mut row_height = 0u32;

    for font in fonts.fonts() {
        let font_height = font.header().cell_height;
        let cell_w = font.header().cell_width as u32;
        let cell_h = font.header().cell_height as u32;
        let measurer = AsfMeasurer::new(font, AdvanceMode::InkFit);

        let mut code = 0u16;
        while code < 512 {
            let Some(bitmap) = font
                .glyph(code)
                .map_err(|err| RenderError::TextFont(err.to_string()))?
            else {
                code += 1;
                continue;
            };
            if bitmap.alpha.iter().all(|&a| a == 0) {
                code += 1;
                continue;
            }

            if cursor_x + cell_w + PAD > SIZE {
                cursor_x = 2;
                cursor_y += row_height + PAD;
                row_height = 0;
            }
            if cursor_y + cell_h + PAD > SIZE {
                return Err(RenderError::AtlasFull {
                    requested_w: cell_w,
                    requested_h: cell_h,
                });
            }

            let x = cursor_x;
            let y = cursor_y;

            for row in 0..cell_h {
                for col in 0..cell_w {
                    let alpha = bitmap.alpha[(row * cell_w + col) as usize];
                    if alpha != 0 {
                        pixels[((y + row) * SIZE + x + col) as usize] = alpha;
                    }
                }
            }

            let char_code = tcvn3_byte_to_char(code as u8);
            let advance = measurer.advance(char_code as u32);

            slots.insert(
                GlyphKey {
                    font_height,
                    code,
                },
                GlyphSlot {
                    x,
                    y,
                    width: cell_w,
                    height: cell_h,
                    uv: [
                        x as f32 / SIZE as f32,
                        y as f32 / SIZE as f32,
                        (x + cell_w) as f32 / SIZE as f32,
                        (y + cell_h) as f32 / SIZE as f32,
                    ],
                    advance,
                },
            );

            cursor_x += cell_w + PAD;
            row_height = row_height.max(cell_h);
            code += 1;
        }
    }

    Ok(GlyphAtlas {
        width: SIZE,
        height: SIZE,
        pixels,
        slots,
        white_uv,
    })
}
