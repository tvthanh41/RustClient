//! Đo chữ bằng font ASF thật để tính vị trí caret/selection của ô nhập.
//!
//! Cài [`TextMetrics`](crate::widgets::edit::TextMetrics) trên [`FontSet`] để tầng
//! control (không phụ thuộc font) vẫn đo được pixel khi chạy thật.

use jx2_text::{layout, AdvanceMode, AsfMeasurer, FontSet, LayoutOptions, RichText, TextContext};

use crate::widgets::edit::TextMetrics;

/// Thước đo dùng font ASF từ `font.pak`.
pub struct FontMetrics<'a> {
    fonts: &'a FontSet,
}

impl<'a> FontMetrics<'a> {
    /// Tạo thước đo từ bộ font.
    pub fn new(fonts: &'a FontSet) -> Self {
        Self { fonts }
    }
}

impl TextMetrics for FontMetrics<'_> {
    fn advance(&self, text: &str, font: u16) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let Some(asf) = self.fonts.by_height(font).or_else(|| {
            [12u16, 14, 16]
                .into_iter()
                .filter(|height| *height <= font)
                .max()
                .and_then(|height| self.fonts.by_height(height))
        }) else {
            // Không có font: ước lượng để không panic (≈ nửa cỡ font mỗi ký tự).
            return (text.chars().count() as i32 * font.max(1) as i32 + 1) / 2;
        };
        let rich = RichText::parse(text, &TextContext::default());
        let measurer = AsfMeasurer::new(asf, AdvanceMode::InkFit);
        let laid_out = layout(&rich, &measurer, &LayoutOptions::default());
        laid_out.width.round() as i32
    }
}
