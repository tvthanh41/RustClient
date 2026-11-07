//! Màu RGBA 8-bit và bảng **44 màu** của engine Kingsoft.
//!
//! # Nguồn gốc
//!
//! `Shiina.dll` chứa mảng 44 bản ghi, mỗi bản ghi **11 byte**: `char name[8]` + `u8 r` +
//! `u8 g` + `u8 b` tại VA `0x10102F00`..`0x101030E4` (file offset `0x102300`). Hàm tra
//! màu (`0x100E3186`) so khớp bằng `_stricmp` (**không phân biệt hoa/thường**) và dừng ở
//! bản ghi khớp **đầu tiên** — quan trọng vì `Earth` xuất hiện hai lần.

/// Màu RGBA 8-bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgba8 {
    /// Kênh đỏ.
    pub r: u8,
    /// Kênh lục.
    pub g: u8,
    /// Kênh lam.
    pub b: u8,
    /// Kênh alpha.
    pub a: u8,
}

impl Rgba8 {
    /// Đen đục.
    pub const BLACK: Rgba8 = Rgba8::rgb(0, 0, 0);
    /// Trắng đục.
    pub const WHITE: Rgba8 = Rgba8::rgb(255, 255, 255);

    /// Tạo màu đục từ RGB.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Tạo màu từ RGBA.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Mảng `[r, g, b, a]` tiện cho renderer.
    #[must_use]
    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Bảng màu mặc định — **nguyên văn 44 mục** trích từ `Shiina.dll`.
///
/// Thứ tự giữ đúng thứ tự trong binary để tái hiện quy tắc "dừng ở match đầu tiên"
/// (`Earth` ở index 25 và 43).
#[rustfmt::skip]
pub const KINGSOFT_PALETTE: [(&str, Rgba8); 44] = [
    ("Black",  Rgba8::rgb(  0,   0,   0)),
    ("White",  Rgba8::rgb(255, 255, 255)),
    ("Gray",   Rgba8::rgb(192, 192, 192)),
    ("Red",    Rgba8::rgb(255,   0,   0)),
    ("Red0",   Rgba8::rgb(255, 223, 223)),
    ("Red1",   Rgba8::rgb(255, 170, 144)),
    ("Red2",   Rgba8::rgb(255,  71,  71)),
    ("Red3",   Rgba8::rgb(156,  17,  17)),
    ("Green",  Rgba8::rgb(  0, 255,   0)),
    ("Green0", Rgba8::rgb(244, 248, 225)),
    ("Green1", Rgba8::rgb(180, 251, 218)),
    ("Green2", Rgba8::rgb( 95, 240, 102)),
    ("Green3", Rgba8::rgb( 39, 168,  45)),
    ("Blue",   Rgba8::rgb(  0,   0, 255)),
    ("Blue0",  Rgba8::rgb(128, 244, 255)),
    ("Blue1",  Rgba8::rgb(140, 198, 255)),
    ("Blue2",  Rgba8::rgb( 76, 151, 255)),
    ("Blue3",  Rgba8::rgb( 56,  77, 237)),
    ("Yellow", Rgba8::rgb(255, 255,   0)),
    ("Pink",   Rgba8::rgb(255,   0, 255)),
    ("Cyan",   Rgba8::rgb(  0, 255, 255)),
    ("Metal",  Rgba8::rgb(246, 255, 117)),
    ("Wood",   Rgba8::rgb(  0, 255, 120)),
    ("Water",  Rgba8::rgb( 78, 124, 255)),
    ("Fire",   Rgba8::rgb(255,  90,   0)),
    ("Earth",  Rgba8::rgb(254, 207, 179)),
    ("DBlue",  Rgba8::rgb(120, 120, 120)),
    ("HBlue",  Rgba8::rgb(100, 100, 255)),
    ("BAttr",  Rgba8::rgb( 72, 141, 255)),
    ("SAttr",  Rgba8::rgb(102, 104, 215)),
    ("Nor",    Rgba8::rgb(245, 245, 245)),
    ("Sock",   Rgba8::rgb(225, 207, 226)),
    ("Beset",  Rgba8::rgb( 72, 141, 255)),
    ("Series", Rgba8::rgb(179, 254, 155)),
    ("Gold",   Rgba8::rgb(249, 193,  21)),
    ("Purple", Rgba8::rgb(239,  79, 184)),
    ("CYellow",Rgba8::rgb(255, 204,   0)),
    ("Orange", Rgba8::rgb(212,  88,   0)),
    ("JGreen", Rgba8::rgb(175, 223,  72)),
    ("AGreen", Rgba8::rgb(147, 183,  34)),
    ("Silver", Rgba8::rgb(153, 153, 153)),
    ("Brick",  Rgba8::rgb(169,  71,  88)),
    ("Navy",   Rgba8::rgb(150, 161, 206)),
    ("Earth",  Rgba8::rgb( 88,  46,  32)),
];

/// Bảng tra tên màu → RGB, tái hiện `_stricmp` + "dừng ở match đầu tiên".
#[derive(Debug, Clone, Copy)]
pub struct TextPalette {
    entries: &'static [(&'static str, Rgba8)],
}

impl Default for TextPalette {
    fn default() -> Self {
        Self {
            entries: &KINGSOFT_PALETTE,
        }
    }
}

impl TextPalette {
    /// Bảng chuẩn 44 màu.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bảng tùy biến (dùng cho test hoặc khi cần thêm alias).
    #[must_use]
    pub fn with_entries(entries: &'static [(&'static str, Rgba8)]) -> Self {
        Self { entries }
    }

    /// Danh sách bản ghi (theo đúng thứ tự tra).
    #[must_use]
    pub fn entries(&self) -> &'static [(&'static str, Rgba8)] {
        self.entries
    }

    /// Tra màu theo tên.
    ///
    /// Không phân biệt hoa/thường, tự cắt khoảng trắng hai đầu; trả bản ghi khớp
    /// **đầu tiên** (giống vòng lặp `_stricmp` của engine).
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<Rgba8> {
        let needle = name.trim();
        if needle.is_empty() {
            return None;
        }
        self.entries
            .iter()
            .find(|(entry_name, _)| entry_name.eq_ignore_ascii_case(needle))
            .map(|(_, color)| *color)
    }
}
