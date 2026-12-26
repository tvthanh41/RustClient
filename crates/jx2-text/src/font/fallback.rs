//! Fallback font hooks for codepoints missing from bitmap `ASF` fonts (e.g. CJK, emoji).
//!
//! Provides the [`FallbackFont`] trait, the CI-safe [`NoFallbackFont`] (advances by `cell`
//! and counts missing glyphs without drawing), and [`SystemFallbackFont`] backed by
//! `ab_glyph` for runtime TTF/OTF/TTC rasterization.
//! See docs/evidence/rich-text-typography-and-cjk-fallback.md §8.

use crate::font::{AsfFont, AsfMeasurer};
use crate::layout::{AdvanceMode, TextMeasurer};

/// Bitmap glyph (alpha 8-bit) — cùng kiểu với font chính.
pub use crate::font::GlyphBitmap;

/// Tra cứu glyph từ nguồn dự phòng (font hệ thống, font nhúng…).
pub trait FallbackFont: Send + Sync {
    /// Bitmap của codepoint, `None` nếu nguồn này không có.
    fn glyph(&self, code: u32) -> Option<GlyphBitmap>;
    /// Rasterized glyph at a requested `font_height` (px); defaults to [`FallbackFont::glyph`].
    /// See docs/evidence/rich-text-typography-and-cjk-fallback.md §8.
    fn glyph_at_height(&self, code: u32, _font_height: u16) -> Option<GlyphBitmap> {
        self.glyph(code)
    }
    /// Độ rộng riêng cho codepoint; `None` = dùng mặc định (`cell`).
    fn advance(&self, code: u32) -> Option<f32>;
    /// Tên nguồn (để log/chẩn đoán).
    fn name(&self) -> &str;
}

/// Fallback rỗng — hành vi mặc định D+.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFallbackFont;

impl FallbackFont for NoFallbackFont {
    fn glyph(&self, _code: u32) -> Option<GlyphBitmap> {
        None
    }

    fn advance(&self, _code: u32) -> Option<f32> {
        None
    }

    fn name(&self) -> &str {
        "none"
    }
}

/// System TTF/TTC fallback font rasterizer for non-TCVN3 Unicode codepoints (e.g. CJK).
/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §8.
pub struct SystemFallbackFont {
    font: ab_glyph::FontVec,
    default_height: u16,
    label: String,
}

impl SystemFallbackFont {
    /// Constructs a fallback font from raw TTF/OTF/TTC bytes (face index 0).
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>, label: impl Into<String>) -> Option<Self> {
        let font = ab_glyph::FontVec::try_from_vec_and_index(bytes, 0).ok()?;
        Some(Self {
            font,
            default_height: 16,
            label: label.into(),
        })
    }

    /// Probes standard OS CJK/Latin system fonts; returns `None` on headless/CI hosts without them.
    #[must_use]
    pub fn try_load_system() -> Option<Self> {
        #[cfg(target_os = "windows")]
        const CANDIDATES: &[&str] = &[
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simsun.ttc",
            r"C:\Windows\Fonts\segoeui.ttf",
        ];
        #[cfg(target_os = "linux")]
        const CANDIDATES: &[&str] = &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ];
        #[cfg(target_os = "macos")]
        const CANDIDATES: &[&str] = &[
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Helvetica.ttc",
        ];
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        const CANDIDATES: &[&str] = &[];

        for path in CANDIDATES {
            if let Ok(bytes) = std::fs::read(path) {
                if let Some(font) = Self::from_bytes(bytes, *path) {
                    return Some(font);
                }
            }
        }
        None
    }

    /// Returns a `SystemFallbackFont` when available, otherwise `NoFallbackFont` (CI-safe).
    #[must_use]
    pub fn default_or_none() -> Box<dyn FallbackFont> {
        match Self::try_load_system() {
            Some(font) => Box::new(font),
            None => Box::new(NoFallbackFont),
        }
    }
}

impl FallbackFont for SystemFallbackFont {
    fn glyph(&self, code: u32) -> Option<GlyphBitmap> {
        self.glyph_at_height(code, self.default_height)
    }

    fn glyph_at_height(&self, code: u32, font_height: u16) -> Option<GlyphBitmap> {
        use ab_glyph::{point, Font, PxScale, ScaleFont};

        let ch = char::from_u32(code)?;
        let scale = PxScale::from(f32::from(font_height.max(1)));
        let scaled = self.font.as_scaled(scale);
        let glyph_id = scaled.glyph_id(ch);
        if glyph_id.0 == 0 {
            return None;
        }
        let glyph = glyph_id.with_scale_and_position(scale, point(0.0, scaled.ascent()));
        let outlined = self.font.outline_glyph(glyph)?;
        let bounds = outlined.px_bounds();
        let width = bounds.width().ceil().max(1.0).min(f32::from(u16::MAX)) as u16;
        let height = bounds.height().ceil().max(1.0).min(f32::from(u16::MAX)) as u16;
        let mut alpha = vec![0u8; usize::from(width) * usize::from(height)];
        outlined.draw(|x, y, cov| {
            if x < u32::from(width) && y < u32::from(height) {
                let idx = (y as usize) * usize::from(width) + (x as usize);
                alpha[idx] = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        });
        Some(GlyphBitmap {
            width,
            height,
            alpha,
            border: Vec::new(),
        })
    }

    fn advance(&self, code: u32) -> Option<f32> {
        use ab_glyph::{Font, PxScale, ScaleFont};

        let ch = char::from_u32(code)?;
        let scale = PxScale::from(f32::from(self.default_height.max(1)));
        let scaled = self.font.as_scaled(scale);
        let glyph_id = scaled.glyph_id(ch);
        if glyph_id.0 == 0 {
            return None;
        }
        Some(scaled.h_advance(glyph_id).ceil().max(1.0))
    }

    fn name(&self) -> &str {
        &self.label
    }
}

/// Thống kê ký tự thiếu glyph trong một chuỗi.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontReport {
    /// Tổng số ký tự khác khoảng trắng được xét.
    pub total: usize,
    /// Số ký tự không vẽ được (không có glyph ở font chính lẫn fallback).
    pub missing_count: usize,
    /// Mẫu ký tự thiếu (duy nhất, tối đa 32) để biết cần bổ sung gì.
    pub missing_sample: Vec<char>,
}

impl FontReport {
    /// `true` nếu mọi ký tự đều vẽ được.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.missing_count == 0
    }
}

/// Font ghép: `ASF` (Latin/Việt) → fallback (nếu có) → thiếu (advance `cell`).
pub struct CompositeFont {
    primary: AsfFont,
    fallback: Box<dyn FallbackFont>,
    mode: AdvanceMode,
}

impl CompositeFont {
    /// Ghép font chính với fallback rỗng (D+).
    #[must_use]
    pub fn new(primary: AsfFont) -> Self {
        Self {
            primary,
            fallback: Box::new(NoFallbackFont),
            mode: AdvanceMode::InkFit,
        }
    }

    /// Ghép font chính với một fallback cụ thể (cổng cắm nâng cấp).
    #[must_use]
    pub fn with_fallback(primary: AsfFont, fallback: Box<dyn FallbackFont>) -> Self {
        Self {
            primary,
            fallback,
            mode: AdvanceMode::InkFit,
        }
    }

    /// Đổi chế độ đo advance.
    #[must_use]
    pub fn with_advance_mode(mut self, mode: AdvanceMode) -> Self {
        self.mode = mode;
        self
    }

    /// Font chính.
    #[must_use]
    pub fn primary(&self) -> &AsfFont {
        &self.primary
    }

    /// Tên fallback đang dùng.
    #[must_use]
    pub fn fallback_name(&self) -> &str {
        self.fallback.name()
    }

    /// Chế độ đo.
    #[must_use]
    pub fn advance_mode(&self) -> AdvanceMode {
        self.mode
    }

    /// Bitmap cho codepoint: font chính trước, sau đó fallback.
    ///
    /// Khoảng trắng và 63 mã blank của TCVN3 trả `None` (không đi qua fallback để giữ
    /// đúng hành vi bản gốc). Codepoint ngoài bảng TCVN3 (CJK…) mới hỏi fallback.
    #[must_use]
    pub fn glyph(&self, code: u32) -> Option<GlyphBitmap> {
        let ch = char::from_u32(code)?;
        if ch.is_whitespace() {
            return None;
        }
        if let Some(byte) = crate::encoding::tcvn3::char_to_tcvn3(ch) {
            return self
                .primary
                .glyph(u16::from(byte))
                .ok()
                .flatten()
                .filter(|bitmap| !bitmap.is_empty());
        }
        self.fallback
            .glyph_at_height(code, self.primary.header().cell_height)
    }

    /// Advance (px) cho codepoint.
    ///
    /// - Ký tự TCVN3 → [`AsfMeasurer`] (InkFit/blank dùng chữ gốc).
    /// - Codepoint ngoài TCVN3 → `fallback.advance()` nếu có, ngược lại `cell` (full-width).
    #[must_use]
    pub fn advance(&self, code: u32) -> f32 {
        let Some(ch) = char::from_u32(code) else {
            return f32::from(self.primary.header().cell_width);
        };
        if crate::encoding::tcvn3::char_to_tcvn3(ch).is_some() {
            return AsfMeasurer::new(&self.primary, self.mode).advance(code);
        }
        self.fallback
            .advance(code)
            .unwrap_or_else(|| f32::from(self.primary.header().cell_width))
    }

    /// `true` nếu codepoint không vẽ được (thiếu glyph ở cả hai nguồn).
    #[must_use]
    pub fn missing(&self, code: u32) -> bool {
        let Some(ch) = char::from_u32(code) else {
            return true;
        };
        if ch.is_whitespace() {
            return false;
        }
        self.glyph(code).is_none()
    }

    /// Thống kê glyph thiếu của một chuỗi (không log).
    #[must_use]
    pub fn report(&self, text: &str) -> FontReport {
        let mut report = FontReport::default();
        for ch in text.chars() {
            if ch.is_whitespace() {
                continue;
            }
            report.total += 1;
            if self.missing(ch as u32) {
                report.missing_count += 1;
                if report.missing_sample.len() < 32 && !report.missing_sample.contains(&ch) {
                    report.missing_sample.push(ch);
                }
            }
        }
        report
    }

    /// Log **một dòng** cho toàn bộ khối văn bản (tránh spam mỗi glyph).
    pub fn log_report(&self, report: &FontReport) {
        if report.missing_count == 0 {
            return;
        }
        let sample: String = report.missing_sample.iter().collect();
        tracing::warn!(
            missing = report.missing_count,
            total = report.total,
            fallback = self.fallback.name(),
            sample = %sample,
            "Văn bản có ký tự không có glyph (D+: hiển thị trống, advance = cell)"
        );
    }
}

impl TextMeasurer for CompositeFont {
    fn advance(&self, code: u32) -> f32 {
        CompositeFont::advance(self, code)
    }

    fn line_height(&self) -> f32 {
        f32::from(self.primary.line_height())
    }

    fn glyph_present(&self, code: u32) -> bool {
        !self.missing(code)
    }
}
