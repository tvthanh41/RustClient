//! Bộ phân tích **rich-text** của JX2: thẻ inline, màu, liên kết và encoded text.
//!
//! # Ngữ pháp thẻ (đo trên dữ liệu thật)
//!
//! | Thẻ | Ý nghĩa |
//! | :--- | :--- |
//! | `<color=Tên>` … `<color>` | đổi màu chữ rồi reset (thẻ đóng **không** có `/`) |
//! | `<bclr=Tên>` … `<bclr>` | màu nền chữ |
//! | `<enter>`, `<enter/>` | xuống dòng |
//! | `<sex>` | đại từ xưng hô theo giới tính nhân vật |
//! | `<ActionPoint=Tên,loại>` … `</ActionPoint>` | liên kết hành động NPC |
//! | `<URL=địa chỉ>` … `</URL>` | siêu liên kết |
//! | `<border=r,g,b>` … `</border>` | viền chữ |
//! | `<item=...>` … `</item>` | liên kết vật phẩm |
//! | `<embedpic=n/>`, `<pic=n>` | ảnh nội tuyến |
//! | `<V>`, `<F3>`, `<F5>`, `<I>` | biểu tượng phím/nút (key hint) |
//!
//! Mọi thẻ không nhận diện được sẽ bị bỏ (giữ nguyên chữ xung quanh) và sinh
//! [`ParseWarning`] — parser **không bao giờ panic** với dữ liệu hỏng.
//!
//! # Encoded text
//!
//! `TEncodeText` của `Shiina.dll` (export ordinal 367) biến chuỗi thẻ thành dạng nhị
//! phân: 4 byte header + các byte điều khiển `0x02`/`0x04` (kèm RGB), `0x06` (kèm u16),
//! `0x03`/`0x05`/`0x0A`. Xem [`RichText::parse_encoded`].

pub mod encoded;
pub mod palette;
pub mod parser;

pub use encoded::CharSetMode;
pub use palette::{Rgba8, TextPalette, KINGSOFT_PALETTE};

/// Giới tính nhân vật, dùng cho thẻ `<sex>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sex {
    /// Nhân vật nam.
    #[default]
    Male,
    /// Nhân vật nữ.
    Female,
}

/// Văn bản thay thế cho `<sex>` theo giới tính (mặc định rỗng — UI tự cấu hình).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SexText {
    /// Chuỗi dùng cho nhân vật nam.
    pub male: String,
    /// Chuỗi dùng cho nhân vật nữ.
    pub female: String,
}

/// Khoảng đệm quanh nhãn phím khi vẽ "key cap" (`<F3>`, `<PageUp>`…), tính bằng pixel.
pub const KEY_HINT_PADDING: f32 = 2.0;

/// Tạo hình "key cap" cho thẻ phím (`<F3>`, `<F5>`, `<PageUp>`…).
///
/// Nhãn phím được parser đưa vào `TextSpan::text` (ví dụ `"F3"`) để layout cấp đúng
/// advance; renderer vẽ thêm nền + viền quanh cả cụm nhãn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHintStyle {
    /// Màu nền sau nhãn phím (`None` = không vẽ nền).
    pub background: Option<Rgba8>,
    /// Màu viền 1 px quanh nhãn (`None` = không viền).
    pub border: Option<Rgba8>,
}

impl Default for KeyHintStyle {
    fn default() -> Self {
        Self {
            background: Some(Rgba8::rgb(45, 48, 60)),
            border: Some(Rgba8::rgb(130, 140, 160)),
        }
    }
}

/// Cách xử lý thẻ không nằm trong bộ từ vựng đã biết.
///
/// Bản gốc (`Shiina.dll`, `FUN_100e4080`) chỉ hiểu đúng **4 thẻ**
/// `enter`/`color`/`bclr`/`pic`; mọi `<...>` khác được in **nguyên văn**.
/// Mặc định của crate theo đúng hành vi đó ([`UnknownTagPolicy::Literal`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnknownTagPolicy {
    /// Giữ nguyên chuỗi thẻ trong văn bản (giống `Shiina.dll`).
    #[default]
    Literal,
    /// Bỏ thẻ, chỉ giữ chữ xung quanh (hành vi cũ của crate).
    Drop,
}

/// Ngữ cảnh khi phân tích văn bản.
#[derive(Debug, Clone)]
pub struct TextContext {
    /// Giới tính nhân vật (cho `<sex>`).
    pub sex: Sex,
    /// Màu mặc định của widget (dùng khi gặp `<color>`).
    pub default_color: Rgba8,
    /// Màu nền mặc định (nếu có).
    pub default_background: Option<Rgba8>,
    /// Chuỗi thay thế `<sex>`.
    pub sex_text: SexText,
    /// Bảng màu tên → RGB.
    pub palette: TextPalette,
    /// Tạo hình "key cap" cho thẻ phím.
    pub key_hint: KeyHintStyle,
    /// Xử lý thẻ lạ (mặc định in nguyên văn như bản gốc).
    pub unknown_tag_policy: UnknownTagPolicy,
}

impl Default for TextContext {
    fn default() -> Self {
        Self {
            sex: Sex::Male,
            default_color: Rgba8::WHITE,
            default_background: None,
            sex_text: SexText::default(),
            palette: TextPalette::new(),
            key_hint: KeyHintStyle::default(),
            unknown_tag_policy: UnknownTagPolicy::Literal,
        }
    }
}

/// Đích của một liên kết inline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// `<URL=...>`
    Url {
        /// Địa chỉ web (giữ nguyên chuỗi gốc).
        url: String,
    },
    /// `<item=...>`
    Item {
        /// Mã/định danh vật phẩm (giữ nguyên chuỗi gốc).
        id: String,
    },
    /// `<ActionPoint=Tên,loại>`
    ActionPoint {
        /// Tên NPC/hành động.
        name: String,
        /// Loại hành động (`talk`, …); rỗng nếu thiếu dấu phẩy.
        kind: String,
    },
}

/// Loại nội dung của một span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanKind {
    /// Chữ thường.
    Text,
    /// Chữ nằm trong một liên kết.
    Link {
        /// Đích liên kết.
        target: LinkTarget,
    },
    /// Ảnh/icon nội tuyến (`<embedpic=n/>`, `<pic=n>`).
    EmbeddedPic {
        /// Chỉ số ảnh.
        index: u16,
    },
    /// Biểu tượng phím/nút (`<F3>`, `<F5>`, `<V>`, `<I>`).
    KeyHint {
        /// Nhãn hiển thị (ví dụ `"F3"`).
        label: String,
    },
    /// Vị trí đại từ xưng hô `<sex>`.
    SexAddress,
}

/// Thuộc tính trình bày của một span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextStyle {
    /// Màu chữ.
    pub color: Rgba8,
    /// Màu nền (nếu có).
    pub background: Option<Rgba8>,
    /// Màu viền (nếu có).
    pub border: Option<Rgba8>,
    /// Gạch chân (dùng cho URL).
    pub underlined: bool,
}

impl TextStyle {
    /// Style mặc định theo màu widget.
    #[must_use]
    pub fn new(color: Rgba8) -> Self {
        Self {
            color,
            background: None,
            border: None,
            underlined: false,
        }
    }
}

/// Một đoạn văn bản đã tách thuộc tính.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    /// Nội dung chữ (đã resolve `<enter>` thành `'\n'`, `<sex>` thành chuỗi cấu hình).
    pub text: String,
    /// Thuộc tính trình bày.
    pub style: TextStyle,
    /// Loại span.
    pub kind: SpanKind,
    /// `true` nếu người dùng có thể click (liên kết).
    pub clickable: bool,
}

/// Cảnh báo khi gặp cú pháp lạ; parser vẫn tiếp tục.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseWarning {
    /// Thẻ không nằm trong bộ từ vựng đã biết.
    UnknownTag {
        /// Tên thẻ.
        tag: String,
    },
    /// Tên màu không có trong bảng 44 màu.
    UnknownColor {
        /// Tên màu gốc.
        name: String,
    },
    /// Thẻ bị cắt cụt hoặc thiếu `>`.
    MalformedTag {
        /// Vị trí byte trong chuỗi nguồn.
        at: usize,
    },
    /// Thẻ thiếu tham số bắt buộc.
    MissingParameter {
        /// Tên thẻ.
        tag: String,
        /// Tên tham số.
        parameter: &'static str,
    },
    /// Giá trị màu/viền không phân tích được.
    InvalidValue {
        /// Tên thẻ.
        tag: String,
        /// Giá trị gốc.
        value: String,
    },
    /// Chuỗi encoded bị cụt giữa chừng.
    TruncatedControl {
        /// Vị trí byte trong chuỗi encoded.
        at: usize,
    },
}

/// Thống kê số lần gặp từng thẻ — dùng cho test và chẩn đoán.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TagStats {
    /// `<color=X>`
    pub color: u32,
    /// `<color>` / `<color=restore>` / `</color>`
    pub color_reset: u32,
    /// `<bclr=X>`
    pub background: u32,
    /// `<bclr>` / `</bclr>`
    pub background_reset: u32,
    /// `<enter>` / `<enter/>`
    pub enter: u32,
    /// `<sex>`
    pub sex: u32,
    /// `<ActionPoint=...>`
    pub action_point: u32,
    /// `</ActionPoint>`
    pub action_point_end: u32,
    /// `<URL=...>`
    pub url: u32,
    /// `</URL>`
    pub url_end: u32,
    /// `<border=...>`
    pub border: u32,
    /// `</border>`
    pub border_end: u32,
    /// `<item=...>`
    pub item: u32,
    /// `</item>`
    pub item_end: u32,
    /// `<embedpic=n/>` / `<pic=n>`
    pub embedpic: u32,
    /// `<V>`, `<F3>`, `<F5>`, `<I>`
    pub key_hint: u32,
    /// Thẻ lạ.
    pub unknown: u32,
}

/// Kết quả phân tích rich-text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichText {
    /// Các span theo thứ tự xuất hiện.
    pub spans: Vec<TextSpan>,
    /// Cảnh báo (có thể bị cắt bớt — xem [`RichText::warnings_truncated`]).
    pub warnings: Vec<ParseWarning>,
    /// Số lần gặp từng thẻ.
    pub stats: TagStats,
    /// `true` nếu danh sách cảnh báo đã bị cắt.
    pub warnings_truncated: bool,
}

/// Số cảnh báo tối đa được giữ lại (tránh phình bộ nhớ với dữ liệu hỏng hàng loạt).
pub(crate) const MAX_WARNINGS: usize = 64;

impl RichText {
    /// Phân tích chuỗi rich-text dạng nguồn (`<color=...>`, `<enter>`, …).
    #[must_use]
    pub fn parse(src: &str, ctx: &TextContext) -> Self {
        parser::parse_source(src, ctx)
    }

    /// Phân tích chuỗi **encoded text** (byte điều khiển do `TEncodeText` sinh ra).
    #[must_use]
    pub fn parse_encoded(bytes: &[u8], ctx: &TextContext) -> Self {
        encoded::parse_encoded(bytes, ctx)
    }

    /// Parses binary encoded text using the specified `CharSetMode`.
    /// See docs/evidence/rich-text-typography-and-cjk-fallback.md §7.
    #[must_use]
    pub fn parse_encoded_with_charset(bytes: &[u8], ctx: &TextContext, mode: CharSetMode) -> Self {
        encoded::parse_encoded_with_charset(bytes, ctx, mode)
    }

    /// Tự chọn dạng encoded hay dạng nguồn.
    #[must_use]
    pub fn parse_auto(bytes: &[u8], ctx: &TextContext) -> Self {
        if Self::is_encoded(bytes) {
            Self::parse_encoded(bytes, ctx)
        } else {
            let (text, _) = crate::encoding::decode_auto(bytes);
            Self::parse(&text, ctx)
        }
    }

    /// Auto-detects encoded vs tagged source text using `mode` for encoded streams.
    #[must_use]
    pub fn parse_auto_with_charset(bytes: &[u8], ctx: &TextContext, mode: CharSetMode) -> Self {
        if Self::is_encoded(bytes) {
            Self::parse_encoded_with_charset(bytes, ctx, mode)
        } else {
            let (text, _) = crate::encoding::decode_auto(bytes);
            Self::parse(&text, ctx)
        }
    }

    /// `true` nếu chuỗi có vẻ là encoded text (không có `<` và chứa byte điều khiển).
    #[must_use]
    pub fn is_encoded(bytes: &[u8]) -> bool {
        let head = &bytes[..bytes.len().min(64)];
        !head.contains(&b'<')
            && head
                .iter()
                .any(|&b| matches!(b, 0x02 | 0x03 | 0x04 | 0x05 | 0x06 | 0x0A))
    }

    /// `true` nếu chuỗi nguồn có thẻ rich-text.
    #[must_use]
    pub fn has_tags(src: &str) -> bool {
        src.as_bytes()
            .windows(2)
            .any(|w| w[0] == b'<' && w[1].is_ascii_alphabetic())
    }

    /// Gộp toàn bộ chữ (bỏ thuộc tính) để đo/đếm/lưu.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }

    /// `true` nếu mọi span đều không có chữ (chuỗi chỉ gồm thẻ).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(|span| span.text.is_empty())
    }
}

/// Các thẻ được nhận diện trong dạng nguồn (đã lower-case).
///
/// Các thẻ phím (`<F1>`, `<F3>`, `<PageUp>`, `<Ctrl>`, …) được nhận diện riêng bởi
/// [`is_key_hint_tag`].
pub(crate) fn is_known_tag(name: &str) -> bool {
    matches!(
        name,
        "color"
            | "bclr"
            | "enter"
            | "sex"
            | "actionpoint"
            | "url"
            | "border"
            | "item"
            | "embedpic"
            | "pic"
    )
}

/// `true` nếu tên thẻ là gợi ý phím/nút (`<F1>`, `<F11>`, `<PageUp>`, `<Ctrl>`, …).
///
/// Dữ liệu thật dùng `<F1>`, `<F2>`, `<F3>`, `<F5>`, `<F6>`, `<F11>`, `<PageUp>`,
/// `<PageDown>`, `<Ctrl>`, `<V>`, `<I>` trong các câu hướng dẫn thao tác.
pub(crate) fn is_key_hint_tag(name: &str) -> bool {
    if matches!(
        name,
        "v" | "i"
            | "pageup"
            | "pagedown"
            | "home"
            | "end"
            | "insert"
            | "delete"
            | "ctrl"
            | "alt"
            | "shift"
            | "esc"
            | "tab"
            | "space"
    ) {
        return true;
    }
    // F1..F12 (tối đa 2 chữ số sau 'F')
    match name.as_bytes() {
        [b'f', digits @ ..] if !digits.is_empty() && digits.len() <= 2 => {
            digits.iter().all(u8::is_ascii_digit)
        }
        _ => false,
    }
}
