//! Cổng cắm **fallback font** cho ký tự không có trong font `ASF` (mặc định: CJK).
//!
//! # Quyết định D+ (0 dependency)
//!
//! Chữ Hán trong dữ liệu 2021 chủ yếu là **đường dẫn tài nguyên**; chỉ **79 ký tự / 6 dòng**
//! nằm trong khóa hiển thị của `ui.pak` (0 trong `settings.pak`). Thay vì kéo thêm
//! `ab_glyph`/`fontdb`, ta chọn phương án **ít rủi ro nhất**:
//!
//! - Codepoint không có trong TCVN3 (CJK, emoji…) → **không vẽ**, nhưng **advance = `cell`**
//!   để layout không sụp và không đè chữ kế tiếp.
//! - Đếm vào [`FontReport::missing_count`], log **một dòng** cho cả khối.
//! - Định nghĩa sẵn trait [`FallbackFont`] + [`NoFallbackFont`]; khi muốn hiển thị chữ Hán
//!   thật, chỉ cần thay implementation bằng `ab_glyph` — **không đụng layout/renderer/atlas**.
//!
//! Hành vi này **giống hệt** trên Windows/Linux/macOS (không đọc font hệ thống), nên
//! không có nhánh `#[cfg(target_os)]` nào và test chạy được trên CI không có font CJK.

use crate::font::{AsfFont, AsfMeasurer};
use crate::layout::{AdvanceMode, TextMeasurer};

/// Bitmap glyph (alpha 8-bit) — cùng kiểu với font chính.
pub use crate::font::GlyphBitmap;

/// Tra cứu glyph từ nguồn dự phòng (font hệ thống, font nhúng…).
pub trait FallbackFont: Send + Sync {
    /// Bitmap của codepoint, `None` nếu nguồn này không có.
    fn glyph(&self, code: u32) -> Option<GlyphBitmap>;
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
        self.fallback.glyph(code)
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
