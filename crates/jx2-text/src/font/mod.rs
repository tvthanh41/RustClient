//! Font bitmap của JX2: giải mã `ASF` và chọn font theo cỡ.
//!
//! `data/font.pak` chứa đúng **3 font `ASF`** (16×16, 12×12, 14×14) với hash
//! Kingsoft cố định. UI tham chiếu cỡ bằng `Font=12/13/14/15/16`; cỡ không có font
//! tương ứng sẽ dùng font gần nhất (**không scale**) để giữ pixel sắc nét.

pub mod asf;

use std::path::Path;

use jx2_vfs::PakArchive;

pub use asf::{
    AsfAlphaMode, AsfFont, AsfHeader, GlyphBitmap, ASF_GLYPH_COUNT, ASF_HEADER_SIZE, ASF_MAGIC,
};
use asf::BASE_LETTER;
use crate::error::TextError;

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
    pub fn resolve(
        &self,
        font: &AsfFont,
        code: u16,
    ) -> Result<Option<GlyphBitmap>, TextError> {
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

    /// Nạp `font.pak` từ thư mục dữ liệu (ví dụ `...\Client-2021-Offline-Original\data`).
    ///
    /// # Lỗi
    ///
    /// Trả [`TextError::AssetSource`] nếu không mở được `font.pak`.
    pub fn load_from_dir(data_dir: &Path, mode: AsfAlphaMode) -> Result<Self, TextError> {
        let path = data_dir.join("font.pak");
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

    /// Chọn font gần nhất với cỡ yêu cầu (tie → cỡ nhỏ hơn).
    #[must_use]
    pub fn select(&self, requested_px: u16) -> Option<&AsfFont> {
        self.fonts.iter().min_by_key(|font| {
            let height = font.header().cell_height;
            (height.abs_diff(requested_px), height)
        })
    }
}
