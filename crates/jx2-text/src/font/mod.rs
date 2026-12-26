//! Font bitmap của JX2: giải mã `ASF` và chọn font theo cỡ.
//!
//! `data/font.pak` chứa đúng **3 font `ASF`** (16×16, 12×12, 14×14) với hash
//! Kingsoft cố định. UI tham chiếu cỡ bằng `Font=12/13/14/15/16`; cỡ không có font
//! tương ứng sẽ dùng font gần nhất (**không scale**) để giữ pixel sắc nét.

pub mod asf;
pub mod fallback;

use std::path::Path;

use jx2_vfs::{PakArchive, Vfs};

use crate::error::TextError;
use crate::layout::{AdvanceMode, TextMeasurer};
use asf::BASE_LETTER;
pub use asf::{
    AsfAlphaMode, AsfFont, AsfHeader, GlyphBitmap, ASF_GLYPH_COUNT, ASF_HEADER_SIZE, ASF_MAGIC,
};
pub use fallback::{CompositeFont, FallbackFont, FontReport, NoFallbackFont, SystemFallbackFont};

/// Hash Kingsoft của 3 font trong `font.pak` (16×16, 12×12, 14×14).
pub const FONT_HASHES: [u32; 3] = [0x0c4a_456c, 0x310f_02b4, 0x32e8_e588];

/// Chính sách khi mã ký tự không có glyph trong font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingGlyphPolicy {
    /// Không vẽ gì (mặc định — tái hiện đúng hành vi client gốc).
    #[default]
    Blank,
    /// Vẽ chữ gốc không dấu (Á → A, Ẳ → A, Ố → O …).
    BaseLetter,
    /// Vẽ ký tự thay thế cho trước (ví dụ `'?'`).
    Substitute(char),
}

impl MissingGlyphPolicy {
    /// Bitmap dùng để vẽ cho `code`, hoặc `None` nếu không vẽ.
    ///
    /// # Lỗi
    ///
    /// Trả [`TextError`] nếu dữ liệu glyph hỏng.
    pub fn resolve(&self, font: &AsfFont, code: u16) -> Result<Option<GlyphBitmap>, TextError> {
        match self {
            MissingGlyphPolicy::Blank => font.glyph(code),
            MissingGlyphPolicy::BaseLetter => {
                if !font.is_blank(code) {
                    return font.glyph(code);
                }
                let index = code as usize;
                let base = if index >= 0x80 {
                    BASE_LETTER.get(index - 0x80).copied().unwrap_or(0)
                } else {
                    0
                };
                if base == 0 {
                    return Ok(None);
                }
                font.glyph(base as u16).map(|g| g.filter(|b| !b.is_empty()))
            }
            MissingGlyphPolicy::Substitute(replacement) => {
                if !font.is_blank(code) {
                    return font.glyph(code);
                }
                match crate::encoding::tcvn3::char_to_tcvn3(*replacement) {
                    Some(byte) => font.glyph(byte as u16).map(|g| g.filter(|b| !b.is_empty())),
                    None => Ok(None),
                }
            }
        }
    }
}

/// Tập font `ASF` đã nạp (thường đủ 3 cỡ 12/14/16).
#[derive(Debug, Clone, Default)]
pub struct FontSet {
    fonts: Vec<AsfFont>,
}

impl FontSet {
    /// Nạp toàn bộ font từ một `PakArchive` của `font.pak`.
    ///
    /// # Lỗi
    ///
    /// Trả [`TextError::AssetSource`] nếu không đọc được entry,
    /// [`TextError::InvalidAsf`] nếu tệp font hỏng.
    pub fn load_from_pak(archive: &PakArchive, mode: AsfAlphaMode) -> Result<Self, TextError> {
        let mut fonts = Vec::with_capacity(FONT_HASHES.len());
        for hash in FONT_HASHES {
            let bytes = archive
                .read_file_by_hash(hash)
                .map_err(|err| TextError::AssetSource {
                    message: format!("font.pak entry 0x{hash:08X}: {err}"),
                })?;
            fonts.push(AsfFont::parse(&bytes, mode)?);
        }
        fonts.sort_by_key(|font| font.header().cell_height);
        Ok(Self { fonts })
    }

    /// Loads all legacy ASF fonts (`FONT_HASHES`) through VFS PAK priority order.
    /// See docs/evidence/rich-text-typography-and-cjk-fallback.md §6.
    pub fn load_from_vfs(vfs: &Vfs, mode: AsfAlphaMode) -> Result<Self, TextError> {
        let mut fonts = Vec::with_capacity(FONT_HASHES.len());
        for hash in FONT_HASHES {
            let bytes = vfs
                .read_file_by_hash(hash)
                .map_err(|err| TextError::AssetSource {
                    message: format!("VFS font hash 0x{hash:08X}: {err}"),
                })?;
            fonts.push(AsfFont::parse(&bytes, mode)?);
        }
        fonts.sort_by_key(|font| font.header().cell_height);
        Ok(Self { fonts })
    }

    /// Nạp `font.pak` từ thư mục dữ liệu (ví dụ `...\Client-2021-Offline-Original\data`).
    ///
    /// # Lỗi
    ///
    /// Trả [`TextError::AssetSource`] nếu không mở được `font.pak`.
    pub fn load_from_dir(data_dir: &Path, mode: AsfAlphaMode) -> Result<Self, TextError> {
        let path = jx2_vfs::resolve_or_default_child(data_dir, "font.pak");
        let archive = PakArchive::open(&path).map_err(|err| TextError::AssetSource {
            message: format!("{}: {err}", path.display()),
        })?;
        Self::load_from_pak(&archive, mode)
    }

    /// Tạo từ danh sách font đã parse (tự sắp xếp theo chiều cao).
    #[must_use]
    pub fn from_fonts(mut fonts: Vec<AsfFont>) -> Self {
        fonts.sort_by_key(|font| font.header().cell_height);
        Self { fonts }
    }

    /// Danh sách font (đã sắp theo `cell_height` tăng dần).
    #[must_use]
    pub fn fonts(&self) -> &[AsfFont] {
        &self.fonts
    }

    /// Số font.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fonts.len()
    }

    /// `true` nếu rỗng.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty()
    }

    /// Font có `cell_height` chính xác (nếu có).
    #[must_use]
    pub fn by_height(&self, cell_height: u16) -> Option<&AsfFont> {
        self.fonts
            .iter()
            .find(|font| font.header().cell_height == cell_height)
    }

    /// Tạo [`CompositeFont`] cho cỡ gần nhất (D+: fallback rỗng).
    #[must_use]
    pub fn composite(&self, requested_px: u16) -> Option<CompositeFont> {
        self.select(requested_px).cloned().map(CompositeFont::new)
    }

    /// Builds a [`CompositeFont`] for the nearest ASF size with a caller-supplied fallback.
    /// See docs/evidence/rich-text-typography-and-cjk-fallback.md §8.
    #[must_use]
    pub fn composite_with_fallback(
        &self,
        requested_px: u16,
        fallback: Box<dyn FallbackFont>,
    ) -> Option<CompositeFont> {
        self.select(requested_px)
            .cloned()
            .map(|primary| CompositeFont::with_fallback(primary, fallback))
    }

    /// Chọn font gần nhất với cỡ yêu cầu (tie → cỡ nhỏ hơn).
    #[must_use]
    pub fn select(&self, requested_px: u16) -> Option<&AsfFont> {
        self.fonts.iter().min_by_key(|font| {
            let height = font.header().cell_height;
            (height.abs_diff(requested_px), height)
        })
    }
}

/// Bộ đo ký tự dựa trên font `ASF` + [`AdvanceMode`].
///
/// Ánh xạ **Unicode char → byte TCVN3 → glyph** rồi tính độ rộng:
/// - [`AdvanceMode::InkFit`] (mặc định): `clamp(ink + 1, min, cell)`, khoảng trắng =
///   `round(cell * 0.4)`, glyph blank = độ rộng chữ gốc không dấu.
/// - [`AdvanceMode::HalfCell`]: ASCII = `cell/2`, còn lại = `cell`.
/// - [`AdvanceMode::Cell`]: mọi ký tự = `cell`.
///
/// Codepoint không thuộc TCVN3 (chữ Hán, emoji) → `cell` (full-width) để layout không sụp.
#[derive(Debug, Clone, Copy)]
pub struct AsfMeasurer<'a> {
    font: &'a AsfFont,
    mode: AdvanceMode,
}

impl<'a> AsfMeasurer<'a> {
    /// Tạo bộ đo cho font + chế độ.
    #[must_use]
    pub fn new(font: &'a AsfFont, mode: AdvanceMode) -> Self {
        Self { font, mode }
    }

    /// Font đang đo.
    #[must_use]
    pub fn font(&self) -> &'a AsfFont {
        self.font
    }

    /// Chế độ đo.
    #[must_use]
    pub fn mode(&self) -> AdvanceMode {
        self.mode
    }

    fn cell(&self) -> f32 {
        f32::from(self.font.header().cell_width)
    }

    fn min_advance(&self) -> f32 {
        if self.cell() >= 14.0 {
            5.0
        } else {
            4.0
        }
    }

    fn clamp_advance(&self, ink: u16) -> f32 {
        (f32::from(ink) + 1.0)
            .max(self.min_advance())
            .min(self.cell())
    }

    fn ink_fit_advance(&self, byte: u8) -> f32 {
        if byte == b' ' {
            return (self.cell() * 0.4).round();
        }
        let ink = self.font.ink_width(u16::from(byte));
        if ink > 0 {
            return self.clamp_advance(ink);
        }
        // Blank glyph: dùng độ rộng chữ gốc không dấu (Á → A, Ố → O …).
        let index = usize::from(byte).wrapping_sub(0x80);
        let base = if byte >= 0x80 {
            BASE_LETTER.get(index).copied().unwrap_or(0)
        } else {
            0
        };
        if base != 0 {
            let base_ink = self.font.ink_width(u16::from(base));
            if base_ink > 0 {
                return self.clamp_advance(base_ink);
            }
        }
        (self.cell() * 0.5).round()
    }
}

impl TextMeasurer for AsfMeasurer<'_> {
    fn advance(&self, code: u32) -> f32 {
        let Some(ch) = char::from_u32(code) else {
            return self.cell();
        };
        if ch == '\n' {
            return 0.0;
        }
        let cell = self.cell();
        let Some(byte) = crate::encoding::tcvn3::char_to_tcvn3(ch) else {
            // Không thuộc TCVN3 (CJK, emoji…): chiếm trọn một ô.
            return cell;
        };
        match self.mode {
            AdvanceMode::Cell => cell,
            AdvanceMode::HalfCell => {
                if byte < 0x80 {
                    (cell * 0.5).round()
                } else {
                    cell
                }
            }
            AdvanceMode::InkFit => self.ink_fit_advance(byte),
        }
    }

    fn line_height(&self) -> f32 {
        f32::from(self.font.line_height())
    }

    fn glyph_present(&self, code: u32) -> bool {
        let Some(ch) = char::from_u32(code) else {
            return false;
        };
        if ch.is_whitespace() {
            return true;
        }
        match crate::encoding::tcvn3::char_to_tcvn3(ch) {
            Some(byte) => !self.font.is_blank(u16::from(byte)),
            None => false,
        }
    }
}
