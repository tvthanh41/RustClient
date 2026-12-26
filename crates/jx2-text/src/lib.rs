//! # jx2-text
//!
//! Bộ xử lý văn bản cho client Võ Lâm Truyền Kỳ 2 (JX2) tái thiết lập bằng Rust.
//!
//! Crate này là tầng **thuần dữ liệu** (không phụ thuộc GPU/hệ điều hành), bao gồm:
//! - Bảng mã **TCVN3 (TCVN 5712:1993 / "ABC") ↔ Unicode**, trích nguyên văn từ bảng
//!   `tcvn_2uni` nhúng trong `Shiina.dll` (module iconv `TCVN`: file offset `0x10AB70`,
//!   VA `0x1010B770`..`0x1010B86F`, 128 mục `u16`).
//! - **Nhận diện bảng mã** UTF-8 / GBK / TCVN3 và giải mã tệp trộn nhiều bảng mã
//!   (`decode_auto`, `decode_mixed`).
//! - **Bộ phân tích rich-text**: thẻ inline (`<color>`, `<enter>`, `<ActionPoint>`, …),
//!   bảng 44 màu gốc Kingsoft và định dạng **encoded text**.
//! - (Các task sau) giải mã font bitmap `ASF` và dàn trang văn bản.
//!
//! ## Bối cảnh
//!
//! Client gốc dùng bảng mã 1 byte TCVN3 cho toàn bộ chữ Việt; chuỗi byte trong `.pak`
//! được giải mã qua `TranscodeTCVNToUtf8` (export của `Shiina.dll`, VA `0x100E3E90`).
//! Bảng sai trước đây (trong `jx2-data`) lệch 69/128 byte và thiếu 26 byte nên chữ Việt
//! bị mất dấu; crate này thay thế bằng bảng chuẩn đã đối chiếu. Nội dung tiếng Trung và
//! đường dẫn tài nguyên dùng GBK (`TranscodeANSIToUtf8`, VA `0x100E3E30`).

pub mod encoding;
pub mod error;
pub mod font;
pub mod layout;
pub mod rich_text;

pub use encoding::detect::{
    decode_auto, decode_gbk_lossy, decode_with, detect_encoding, is_cjk, looks_like_gbk_text,
    Detection, TextEncoding,
};
pub use encoding::gbk::{gbk_to_utf8, is_valid_gbk, utf8_to_gbk};
pub use encoding::mixed::{decode_mixed, MixedPolicy, MixedText, TextSegment};
pub use encoding::tcvn3::{
    char_to_tcvn3, tcvn3_byte_to_char, tcvn3_to_utf8, utf8_to_tcvn3, LossNote, TcvnEncodeMode,
    TCVN3_HIGH_TABLE,
};
pub use error::TextError;
pub use font::{
    AsfAlphaMode, AsfFont, AsfHeader, AsfMeasurer, CompositeFont, FallbackFont, FontReport,
    FontSet, GlyphBitmap, MissingGlyphPolicy, NoFallbackFont, SystemFallbackFont, FONT_HASHES,
};
pub use layout::{
    is_forbidden_at_line_head, layout, layout_with_inline_pics, measure, AdvanceMode, HAlign,
    InlinePicMetrics, LaidOutGlyph, LaidOutInlinePic, LayoutLine, LayoutOptions, TextJustification,
    TextLayout, TextMeasurer, VAlign, WrapMode, ELLIPSIS_TEXT, FORBIDDEN_AT_LINE_HEAD,
};
pub use rich_text::palette::{Rgba8, TextPalette, KINGSOFT_PALETTE};
pub use rich_text::{
    CharSetMode, KeyHintStyle, LinkTarget, ParseWarning, RichText, Sex, SexText, SpanKind,
    TagStats, TextContext, TextSpan, TextStyle, UnknownTagPolicy, KEY_HINT_PADDING,
};
