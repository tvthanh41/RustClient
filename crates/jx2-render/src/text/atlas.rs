//! Atlas glyph CPU cho văn bản: đóng gói bitmap `R8Unorm` của cả 3 font `ASF`.
//!
//! Mỗi glyph 1 byte/pixel (alpha), xếp theo **shelf packing** với 1 px đệm để tránh
//! bleeding khi lấy mẫu `Nearest`. Một pixel trắng được chừa ở góc `(0,0)` để vẽ nền
//! (`<bclr>`) và gạch chân.
//!
//! Ngoài bitmap gốc, atlas còn chứa **viền (ring)** cho từng glyph: các pixel *ngoài*
//! nét chữ nhưng nằm trong bán kính 1 px quanh nét. Nhờ vậy `<border>` chỉ tô đúng
//! đường viền, không bị "đổ đặc" như khi vẽ lặp glyph lệch 1 px.

use std::collections::HashMap;

use jx2_text::{tcvn3_byte_to_char, AdvanceMode, AsfMeasurer, FallbackFont, FontSet, TextMeasurer};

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
    rings: HashMap<GlyphKey, GlyphSlot>,
    white_uv: [f32; 4],
    allocator: ShelfAllocator,
    fallback_slots: HashMap<(u16, u32), GlyphSlot>,
    fallback_dirty: bool,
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

    /// Số glyph đã đóng gói (không tính viền).
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Số ô viền đã đóng gói.
    #[must_use]
    pub fn ring_len(&self) -> usize {
        self.rings.len()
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

    /// Lấy slot viền của glyph (nếu có).
    #[must_use]
    pub fn ring_slot(&self, font_height: u16, code: u16) -> Option<GlyphSlot> {
        self.rings.get(&GlyphKey { font_height, code }).copied()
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

    /// Returns a previously cached Unicode fallback glyph slot without mutating the atlas.
    #[must_use]
    pub fn fallback_slot(&self, font_height: u16, code: u32) -> Option<GlyphSlot> {
        self.fallback_slots.get(&(font_height, code)).copied()
    }

    /// Returns `true` once if new fallback glyphs were packed since the last upload.
    pub fn take_fallback_dirty(&mut self) -> bool {
        std::mem::take(&mut self.fallback_dirty)
    }

    /// Dynamically caches a Unicode fallback glyph into the `R8Unorm` atlas on first use.
    /// See docs/evidence/rich-text-typography-and-cjk-fallback.md §8.
    pub fn ensure_fallback_glyph(
        &mut self,
        font_height: u16,
        code: u32,
        fallback: &dyn FallbackFont,
    ) -> Option<GlyphSlot> {
        if let Some(slot) = self.fallback_slots.get(&(font_height, code)).copied() {
            return Some(slot);
        }
        let bitmap = fallback.glyph_at_height(code, font_height)?;
        if bitmap.width == 0 || bitmap.height == 0 || bitmap.is_empty() {
            return None;
        }
        let w = u32::from(bitmap.width);
        let h = u32::from(bitmap.height);
        let (x, y) = self.allocator.allocate(w, h)?;
        for row in 0..h {
            for col in 0..w {
                let alpha = bitmap.alpha[(row * w + col) as usize];
                if alpha != 0 {
                    self.pixels[((y + row) * self.width + x + col) as usize] = alpha;
                }
            }
        }
        let advance = fallback
            .advance(code)
            .unwrap_or(f32::from(font_height.max(1)));
        let slot = GlyphSlot {
            x,
            y,
            width: w,
            height: h,
            uv: make_uv(x, y, w, h, self.width),
            advance,
        };
        self.fallback_slots.insert((font_height, code), slot);
        self.fallback_dirty = true;
        Some(slot)
    }
}

/// Bộ cấp phát shelf nội bộ.
#[derive(Debug, Clone)]
struct ShelfAllocator {
    size: u32,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    pad: u32,
}

impl ShelfAllocator {
    fn new(size: u32) -> Self {
        Self {
            size,
            cursor_x: 2,
            cursor_y: 0,
            row_height: 0,
            pad: 1,
        }
    }

    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.cursor_x + width + self.pad > self.size {
            self.cursor_x = 2;
            self.cursor_y += self.row_height + self.pad;
            self.row_height = 0;
        }
        if self.cursor_y + height + self.pad > self.size {
            return None;
        }
        let position = (self.cursor_x, self.cursor_y);
        self.cursor_x += width + self.pad;
        self.row_height = self.row_height.max(height);
        Some(position)
    }
}

fn make_uv(x: u32, y: u32, width: u32, height: u32, size: u32) -> [f32; 4] {
    let s = size as f32;
    [
        x as f32 / s,
        y as f32 / s,
        (x + width) as f32 / s,
        (y + height) as f32 / s,
    ]
}

/// Tính alpha của **viền**: pixel trong suốt nhưng có lân cận (8 hướng) có mực.
fn ring_alpha(alpha: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut ring = vec![0u8; alpha.len()];
    let w = width as i32;
    let h = height as i32;
    for y in 0..h {
        for x in 0..w {
            let index = (y * w + x) as usize;
            if alpha[index] != 0 {
                continue;
            }
            let mut near = false;
            'scan: for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    if alpha[(ny * w + nx) as usize] != 0 {
                        near = true;
                        break 'scan;
                    }
                }
            }
            if near {
                ring[index] = 255;
            }
        }
    }
    ring
}

/// Đóng gói toàn bộ glyph + viền của `fonts` vào một atlas `R8Unorm`.
///
/// # Lỗi
///
/// Trả [`RenderError::AtlasFull`] nếu không đủ chỗ (1024×1024).
pub fn build_glyph_atlas(fonts: &FontSet) -> Result<GlyphAtlas, RenderError> {
    const SIZE: u32 = 1024;

    let mut pixels = vec![0u8; (SIZE * SIZE) as usize];
    let mut slots = HashMap::new();
    let mut rings = HashMap::new();
    let mut allocator = ShelfAllocator::new(SIZE);

    // Pixel trắng ở góc (0,0) cho quad đặc.
    pixels[0] = 255;
    let white_uv = [
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
        0.5 / SIZE as f32,
    ];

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

            let char_code = tcvn3_byte_to_char(code as u8);
            let advance = measurer.advance(char_code as u32);
            let key = GlyphKey { font_height, code };

            // 1. Glyph gốc
            let Some((x, y)) = allocator.allocate(cell_w, cell_h) else {
                return Err(RenderError::AtlasFull {
                    requested_w: cell_w,
                    requested_h: cell_h,
                });
            };
            for row in 0..cell_h {
                for col in 0..cell_w {
                    let alpha = bitmap.alpha[(row * cell_w + col) as usize];
                    if alpha != 0 {
                        pixels[((y + row) * SIZE + x + col) as usize] = alpha;
                    }
                }
            }
            slots.insert(
                key,
                GlyphSlot {
                    x,
                    y,
                    width: cell_w,
                    height: cell_h,
                    uv: make_uv(x, y, cell_w, cell_h, SIZE),
                    advance,
                },
            );

            // 2. Ring (border) — pack baked-in ASF border when present; fall back to dilation for borderless glyphs.
            // See docs/evidence/asf-font-rle-border-and-metrics-parity.md.
            let ring: std::borrow::Cow<'_, [u8]> = if bitmap.border.iter().any(|&b| b != 0) {
                std::borrow::Cow::Borrowed(&bitmap.border)
            } else {
                std::borrow::Cow::Owned(ring_alpha(&bitmap.alpha, cell_w, cell_h))
            };
            if ring.iter().any(|&a| a != 0) {
                let Some((rx, ry)) = allocator.allocate(cell_w, cell_h) else {
                    return Err(RenderError::AtlasFull {
                        requested_w: cell_w,
                        requested_h: cell_h,
                    });
                };
                for row in 0..cell_h {
                    for col in 0..cell_w {
                        let alpha = ring[(row * cell_w + col) as usize];
                        if alpha != 0 {
                            pixels[((ry + row) * SIZE + rx + col) as usize] = alpha;
                        }
                    }
                }
                rings.insert(
                    key,
                    GlyphSlot {
                        x: rx,
                        y: ry,
                        width: cell_w,
                        height: cell_h,
                        uv: make_uv(rx, ry, cell_w, cell_h, SIZE),
                        advance,
                    },
                );
            }

            code += 1;
        }
    }

    Ok(GlyphAtlas {
        width: SIZE,
        height: SIZE,
        pixels,
        slots,
        rings,
        white_uv,
        allocator,
        fallback_slots: HashMap::new(),
        fallback_dirty: false,
    })
}
