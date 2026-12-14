//! Bộ giải mã font bitmap **`ASF`** của Kingsoft (định dạng độc quyền, không phải TTF).
//!
//! # Cấu trúc tệp (đã kiểm chứng trên 3 font thật trong `data/font.pak`)
//!
//! ```text
//! +0x00  magic      [u8;4]   "ASF\0"  (0x00465341)
//! +0x04  data_size  u32      số byte vùng bitmap
//! +0x08  glyph_count u32     = 512 với cả 3 font
//! +0x0C  cell_width u16      = 16 / 12 / 14
//! +0x0E  cell_height u16     = 16 / 12 / 14
//! +0x10  offsets    [u32; glyph_count]  tương đối so với data_start
//! data_start = 0x10 + glyph_count*4  ( = 0x810 = 2064 )
//! ```
//!
//! Điều kiện hợp lệ đúng như loader gốc (`represent3.dll` VA `0x1000C4C0`):
//! `file_size == 16 + glyph_count*4 + data_size`.
//!
//! # Giải mã glyph — RLE 3+5 bit (`represent3.dll` `0x1000c130`)
//!
//! See `docs/evidence/asf-font-rle-border-and-metrics-parity.md`.
//! - `class = byte >> 5` (top 3 bits, `0..=7`), `len = byte & 0x1F` (low 5 bits, `1..=31`; `len == 0` is corrupted).
//! - `class == 0`: `len` transparent pixels (`alpha = 0, border = 0`).
//! - `class in 1..=6`: `len` baked-in border pixels (`alpha = 0, border = 255`).
//! - `class == 7`: `len` foreground stroke pixels (`alpha = 255, border = 0`).
//! - Độ dài glyph = `next_nonzero_offset(i) - offsets[i]` (hoặc `data_size` nếu là glyph
//!   cuối). Mỗi glyph giải mã ra **đúng** `cell_width * cell_height` pixel.
//!
//! 63 mã là **blank** (không có glyph) — chủ yếu là nguyên âm HOA có dấu; xem
//! [`AsfFont::is_blank`].

use crate::error::TextError;

/// Chữ ký tệp font.
pub const ASF_MAGIC: [u8; 4] = [b'A', b'S', b'F', 0];
/// Kích thước header.
pub const ASF_HEADER_SIZE: usize = 16;
/// Số glyph của cả 3 font trong bản 2021.
pub const ASF_GLYPH_COUNT: u32 = 512;

/// Alpha decoding mode for `ASF` fonts (kept for API compatibility; both modes emit
/// crisp `0 | 255` foreground/border channels per `represent3.dll` `0x1000c130`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AsfAlphaMode {
    /// Emits separate `alpha` (foreground) and `border` channels (`0 | 255`).
    #[default]
    Exact,
    /// Equivalent to `Exact` (retained for API compatibility).
    Binarize,
}

/// Header của tệp `ASF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsfHeader {
    /// Số byte vùng bitmap.
    pub data_size: u32,
    /// Số glyph (512).
    pub glyph_count: u32,
    /// Chiều rộng ô ký tự.
    pub cell_width: u16,
    /// Chiều cao ô ký tự.
    pub cell_height: u16,
}

/// Foreground and border bitmap of a single glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphBitmap {
    /// Chiều rộng (= `cell_width`).
    pub width: u16,
    /// Chiều cao (= `cell_height`).
    pub height: u16,
    /// Foreground alpha channel, length `width * height` (`0` or `255`).
    pub alpha: Vec<u8>,
    /// Baked-in border channel, length `width * height` (`0` or `255`),
    /// disjoint from `alpha`.
    pub border: Vec<u8>,
}

impl GlyphBitmap {
    /// `true` nếu không có pixel nào có mực.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.alpha.iter().all(|&a| a == 0)
    }

    /// Bề rộng mực (cột cuối có pixel + 1); 0 nếu rỗng.
    #[must_use]
    pub fn ink_width(&self) -> u16 {
        let width = self.width as usize;
        let mut max_col = 0usize;
        let mut found = false;
        for (i, &alpha) in self.alpha.iter().enumerate() {
            if alpha != 0 {
                found = true;
                max_col = max_col.max(i % width);
            }
        }
        if found {
            (max_col + 1) as u16
        } else {
            0
        }
    }
}

/// Font bitmap `ASF` đã giải mã (giữ bản sao dữ liệu gốc).
#[derive(Debug, Clone)]
pub struct AsfFont {
    data: Vec<u8>,
    header: AsfHeader,
    offsets: Vec<u32>,
    next_offsets: Vec<u32>,
    data_start: usize,
    alpha_mode: AsfAlphaMode,
}

impl AsfFont {
    /// Phân tích một tệp `ASF`.
    ///
    /// # Lỗi
    ///
    /// Trả [`TextError::InvalidAsf`] nếu magic/kích thước/bảng offset không hợp lệ.
    pub fn parse(bytes: &[u8], alpha_mode: AsfAlphaMode) -> Result<Self, TextError> {
        if bytes.len() < ASF_HEADER_SIZE {
            return Err(TextError::InvalidAsf {
                reason: "header-too-short",
            });
        }
        if bytes[0..4] != ASF_MAGIC {
            return Err(TextError::InvalidAsf {
                reason: "bad-magic",
            });
        }

        let data_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let glyph_count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let cell_width = u16::from_le_bytes([bytes[12], bytes[13]]);
        let cell_height = u16::from_le_bytes([bytes[14], bytes[15]]);

        if cell_width == 0 || cell_height == 0 {
            return Err(TextError::InvalidAsf {
                reason: "zero-cell-size",
            });
        }
        if glyph_count == 0 {
            return Err(TextError::InvalidAsf {
                reason: "zero-glyphs",
            });
        }

        let data_start = ASF_HEADER_SIZE + glyph_count as usize * 4;
        let expected = data_start + data_size as usize;
        if expected != bytes.len() {
            return Err(TextError::InvalidAsf {
                reason: "size-mismatch",
            });
        }

        let mut offsets = Vec::with_capacity(glyph_count as usize);
        for i in 0..glyph_count as usize {
            let base = ASF_HEADER_SIZE + i * 4;
            let value = u32::from_le_bytes([
                bytes[base],
                bytes[base + 1],
                bytes[base + 2],
                bytes[base + 3],
            ]);
            if value > data_size {
                return Err(TextError::InvalidAsf {
                    reason: "offset-out-of-range",
                });
            }
            offsets.push(value);
        }

        // Kiểm tra thứ tự tăng dần của các offset khác 0.
        let mut last = 0u32;
        for &value in &offsets {
            if value == 0 {
                continue;
            }
            if value < last {
                return Err(TextError::InvalidAsf {
                    reason: "offsets-not-ascending",
                });
            }
            last = value;
        }

        // Tiền tính offset kế tiếp khác 0 (độ dài glyph).
        let mut next_offsets = vec![data_size; offsets.len()];
        let mut next = data_size;
        for i in (0..offsets.len()).rev() {
            next_offsets[i] = next;
            if offsets[i] != 0 {
                next = offsets[i];
            }
        }

        Ok(Self {
            data: bytes.to_vec(),
            header: AsfHeader {
                data_size,
                glyph_count,
                cell_width,
                cell_height,
            },
            offsets,
            next_offsets,
            data_start,
            alpha_mode,
        })
    }

    /// Header đã đọc.
    #[must_use]
    pub fn header(&self) -> &AsfHeader {
        &self.header
    }

    /// Độ dài tệp gốc (byte).
    #[must_use]
    pub fn raw_len(&self) -> usize {
        self.data.len()
    }

    /// Chế độ alpha.
    #[must_use]
    pub fn alpha_mode(&self) -> AsfAlphaMode {
        self.alpha_mode
    }

    /// Chiều cao dòng = `cell_height`.
    #[must_use]
    pub fn line_height(&self) -> u16 {
        self.header.cell_height
    }

    /// `true` nếu mã không có glyph (blank).
    #[must_use]
    pub fn is_blank(&self, code: u16) -> bool {
        let index = code as usize;
        index >= self.offsets.len() || self.offsets[index] == 0
    }

    /// Giải mã bitmap của một mã ký tự.
    ///
    /// Trả `None` nếu mã ngoài bảng hoặc là blank.
    ///
    /// # Errors
    ///
    /// Returns [`TextError::CorruptedGlyph`] if an RLE run has `len == 0` or overflows the cell bounds.
    pub fn glyph(&self, code: u16) -> Result<Option<GlyphBitmap>, TextError> {
        let index = code as usize;
        if self.is_blank(code) {
            return Ok(None);
        }

        let start = self.data_start + self.offsets[index] as usize;
        let end = self.data_start + self.next_offsets[index] as usize;
        let run_data = &self.data[start..end];

        let width = self.header.cell_width as usize;
        let height = self.header.cell_height as usize;
        let total = width * height;

        // 3+5-bit RLE: class = byte >> 5, len = byte & 0x1F.
        // See docs/evidence/asf-font-rle-border-and-metrics-parity.md.
        let mut alpha = Vec::with_capacity(total);
        let mut border = Vec::with_capacity(total);
        for &byte in run_data {
            let class = byte >> 5;
            let len = (byte & 0x1F) as usize;
            if len == 0 || alpha.len() + len > total {
                return Err(TextError::CorruptedGlyph { code });
            }
            let (fg, brd) = match class {
                0 => (0u8, 0u8),
                7 => (255u8, 0u8),
                _ => (0u8, 255u8),
            };
            alpha.extend(std::iter::repeat_n(fg, len));
            border.extend(std::iter::repeat_n(brd, len));
        }

        // Dữ liệu thật luôn đủ pixel; đệm 0 nếu ngắn (phòng dữ liệu hỏng nhẹ).
        alpha.resize(total, 0);
        border.resize(total, 0);

        Ok(Some(GlyphBitmap {
            width: self.header.cell_width,
            height: self.header.cell_height,
            alpha,
            border,
        }))
    }

    /// Bề rộng mực của glyph (0 nếu blank).
    #[must_use]
    pub fn ink_width(&self, code: u16) -> u16 {
        match self.glyph(code) {
            Ok(Some(bitmap)) => bitmap.ink_width(),
            _ => 0,
        }
    }
}

/// Bảng chữ cái gốc (bỏ dấu) cho các byte TCVN3 `0x80..=0xFF`; `0` = không có gốc.
///
/// Dùng cho [`super::MissingGlyphPolicy::BaseLetter`] thay thế ký tự HOA có dấu bị
/// thiếu glyph.
#[rustfmt::skip]
pub(crate) const BASE_LETTER: [u8; 128] = [
    // 0x80 À Ả Ã Á Ạ Ặ Ậ È
    b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'E',
    // 0x88 Ẻ Ẽ É Ẹ Ệ Ì Ỉ Ĩ
    b'E', b'E', b'E', b'E', b'E', b'I', b'I', b'I',
    // 0x90 Í Ị Ò Ỏ Õ Ó Ọ Ộ
    b'I', b'I', b'O', b'O', b'O', b'O', b'O', b'O',
    // 0x98 Ờ Ở Ỡ Ớ Ợ Ù Ủ Ũ
    b'O', b'O', b'O', b'O', b'O', b'U', b'U', b'U',
    // 0xA0 NBSP Ă Â Ê Ô Ơ Ư Đ
    b' ', b'A', b'A', b'E', b'O', b'O', b'U', b'D',
    // 0xA8 ă â ê ô ơ ư đ Ằ
    b'a', b'a', b'e', b'o', b'o', b'u', b'd', b'A',
    // 0xB0 dấu tổ hợp (grave, hook, tilde, acute, dot) + à ả ã
    0, 0, 0, 0, 0, b'a', b'a', b'a',
    // 0xB8 á ạ Ẳ ằ ẳ ẵ ắ Ẵ
    b'a', b'a', b'A', b'a', b'a', b'a', b'a', b'A',
    // 0xC0 Ắ Ầ Ẩ Ẫ Ấ Ề ặ ầ
    b'A', b'A', b'A', b'A', b'A', b'E', b'a', b'a',
    // 0xC8 ẩ ẫ ấ ậ è Ể ẻ ẽ
    b'a', b'a', b'a', b'a', b'e', b'E', b'e', b'e',
    // 0xD0 é ẹ ề ể ễ ế ệ ì
    b'e', b'e', b'e', b'e', b'e', b'e', b'e', b'i',
    // 0xD8 ỉ Ễ Ế Ồ ĩ í ị ò
    b'i', b'E', b'E', b'O', b'i', b'i', b'i', b'o',
    // 0xE0 Ổ ỏ õ ó ọ ồ ổ ỗ
    b'O', b'o', b'o', b'o', b'o', b'o', b'o', b'o',
    // 0xE8 ố ộ ờ ở ỡ ớ ợ ù
    b'o', b'o', b'o', b'o', b'o', b'o', b'o', b'u',
    // 0xF0 Ỗ ủ ũ ú ụ ừ ử ữ
    b'O', b'u', b'u', b'u', b'u', b'u', b'u', b'u',
    // 0xF8 ứ ự ỳ ỷ ỹ ý ỵ Ố
    b'u', b'u', b'y', b'y', b'y', b'y', b'y', b'O',
];
