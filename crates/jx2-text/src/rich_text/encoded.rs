//! Parser cho **encoded text** — định dạng nhị phân do `TEncodeText` sinh ra.
//!
//! # Định dạng (suy ra từ `Shiina.dll`)
//!
//! - 4 byte **header** ở đầu chuỗi (bỏ qua).
//! - `0x02 R G B` — đặt màu chữ.
//! - `0x04 R G B` — đặt màu nền (`bclr`).
//! - `0x06 L H` — ảnh nội tuyến, chỉ số `u16` little-endian.
//! - `0x03` — xuống dòng.
//! - `0x05` — reset màu về mặc định.
//! - `0x0A` — xuống dòng (LF).
//! - Các byte khác: ký tự văn bản (chế độ `single_byte_char_set=1` → 1 byte/ký tự TCVN3).
//!
//! > Các hàm đếm/đo của `Shiina.dll` (`TGetEncodedTextLineCount` RVA `0xE32E0`,
//! > `TFilterEncodedText` RVA `0xE3000`) xử lý đúng bộ byte điều khiển này; phần
//! > `0x03`/`0x05` được suy luận từ bộ mã hoá (`0x100E314A`, `0x100E31CB`).

use super::palette::Rgba8;
use super::{
    ParseWarning, RichText, SpanKind, TagStats, TextContext, TextSpan, TextStyle, MAX_WARNINGS,
};

/// Kích thước header của chuỗi encoded.
pub const ENCODED_HEADER_LEN: usize = 4;

/// Encoded-text character set mode matching `Shiina.dll LOC_SetLocalCharacterSet` (`0x100E2DA0`).
/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CharSetMode {
    /// Single-byte TCVN3 (VN client default, `single_byte_char_set=1`).
    #[default]
    Tcvn3,
    /// Double-byte GBK lead `0x81..=0xFE` + trail `0x40..=0xFE` (`!= 0x7F`).
    Gbk,
}

/// Phân tích chuỗi encoded text.
pub(crate) fn parse_encoded(bytes: &[u8], ctx: &TextContext) -> RichText {
    parse_encoded_with_charset(bytes, ctx, CharSetMode::Tcvn3)
}

pub(crate) fn parse_encoded_with_charset(
    bytes: &[u8],
    ctx: &TextContext,
    mode: CharSetMode,
) -> RichText {
    let mut builder = Builder::new(ctx.default_color, ctx.default_background);

    if bytes.len() < ENCODED_HEADER_LEN {
        builder.warn(ParseWarning::TruncatedControl { at: 0 });
        return builder.finish();
    }

    // Header 4 byte không mang nội dung hiển thị.
    let mut index = ENCODED_HEADER_LEN;

    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            0x02 | 0x04 => {
                if index + 3 >= bytes.len() {
                    builder.warn(ParseWarning::TruncatedControl { at: index });
                    break;
                }
                builder.flush();
                let color = Rgba8::rgb(bytes[index + 1], bytes[index + 2], bytes[index + 3]);
                if byte == 0x02 {
                    builder.stats.color += 1;
                    builder.color = color;
                } else {
                    builder.stats.background += 1;
                    builder.background = Some(color);
                }
                index += 4;
            }
            0x06 => {
                if index + 2 >= bytes.len() {
                    builder.warn(ParseWarning::TruncatedControl { at: index });
                    break;
                }
                let pic = u16::from_le_bytes([bytes[index + 1], bytes[index + 2]]);
                builder.stats.embedpic += 1;
                builder.push_special(SpanKind::EmbeddedPic { index: pic });
                index += 3;
            }
            0x03 | 0x0A => {
                builder.stats.enter += 1;
                builder.push_char('\n');
                index += 1;
            }
            0x05 => {
                builder.flush();
                builder.stats.color_reset += 1;
                builder.color = ctx.default_color;
                index += 1;
            }
            other => {
                if mode == CharSetMode::Gbk
                    && (0x81..=0xFE).contains(&other)
                    && index + 1 < bytes.len()
                {
                    let trail = bytes[index + 1];
                    if (0x40..=0xFE).contains(&trail) && trail != 0x7F {
                        if let Some(decoded) =
                            crate::encoding::gbk::gbk_to_utf8(&bytes[index..index + 2])
                        {
                            for ch in decoded.chars() {
                                builder.push_char(ch);
                            }
                            index += 2;
                            continue;
                        }
                    }
                }
                builder.push_char(crate::encoding::tcvn3::tcvn3_byte_to_char(other));
                index += 1;
            }
        }
    }

    builder.finish()
}

struct Builder {
    spans: Vec<TextSpan>,
    warnings: Vec<ParseWarning>,
    warnings_truncated: bool,
    stats: TagStats,
    buffer: String,
    color: Rgba8,
    background: Option<Rgba8>,
}

impl Builder {
    fn new(default_color: Rgba8, default_background: Option<Rgba8>) -> Self {
        Self {
            spans: Vec::new(),
            warnings: Vec::new(),
            warnings_truncated: false,
            stats: TagStats::default(),
            buffer: String::new(),
            color: default_color,
            background: default_background,
        }
    }

    fn style(&self) -> TextStyle {
        TextStyle {
            color: self.color,
            background: self.background,
            border: None,
            underlined: false,
        }
    }

    fn warn(&mut self, warning: ParseWarning) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(warning);
        } else {
            self.warnings_truncated = true;
        }
    }

    fn push_char(&mut self, ch: char) {
        self.buffer.push(ch);
    }

    fn flush(&mut self) {
        if self.buffer.is_empty() {
            return;
        }
        self.spans.push(TextSpan {
            text: std::mem::take(&mut self.buffer),
            style: self.style(),
            kind: SpanKind::Text,
            clickable: false,
        });
    }

    fn push_special(&mut self, kind: SpanKind) {
        self.flush();
        self.spans.push(TextSpan {
            text: String::new(),
            style: self.style(),
            kind,
            clickable: false,
        });
    }

    fn finish(mut self) -> RichText {
        self.flush();
        RichText {
            spans: self.spans,
            warnings: self.warnings,
            stats: self.stats,
            warnings_truncated: self.warnings_truncated,
        }
    }
}
