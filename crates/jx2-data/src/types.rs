/// Kiểu biểu diễn hình chữ nhật trong không gian 2D (giao diện, vùng bản đồ)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    #[inline]
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    #[inline]
    pub const fn right(&self) -> i32 {
        self.left + self.width
    }

    #[inline]
    pub const fn bottom(&self) -> i32 {
        self.top + self.height
    }

    #[inline]
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right() && y >= self.top && y < self.bottom()
    }

    /// Phân tích chuỗi "left,top,width,height"
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split(',').map(|p| p.trim()).collect();
        if parts.len() == 4 {
            let left = parts[0].parse::<i32>().ok()?;
            let top = parts[1].parse::<i32>().ok()?;
            let width = parts[2].parse::<i32>().ok()?;
            let height = parts[3].parse::<i32>().ok()?;
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Kiểu biểu diễn màu sắc RGBA 32-bit
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Self = Self::from_rgb(255, 255, 255);
    pub const BLACK: Self = Self::from_rgb(0, 0, 0);
    pub const TRANSPARENT: Self = Self::from_rgba(0, 0, 0, 0);

    #[inline]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[inline]
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Tạo từ số nguyên 32-bit dạng 0xAARRGGBB (chuẩn Kingsoft)
    #[inline]
    pub const fn from_argb_u32(val: u32) -> Self {
        Self {
            a: ((val >> 24) & 0xFF) as u8,
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
        }
    }

    /// Tạo từ số nguyên 32-bit dạng 0xRRGGBBAA
    #[inline]
    pub const fn from_rgba_u32(val: u32) -> Self {
        Self {
            r: ((val >> 24) & 0xFF) as u8,
            g: ((val >> 16) & 0xFF) as u8,
            b: ((val >> 8) & 0xFF) as u8,
            a: (val & 0xFF) as u8,
        }
    }

    /// Chuyển thành số nguyên 32-bit dạng 0xAARRGGBB
    #[inline]
    pub const fn to_argb_u32(&self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }

    /// Chuyển thành số nguyên 32-bit dạng 0xRRGGBBAA
    #[inline]
    pub const fn to_rgba_u32(&self) -> u32 {
        ((self.r as u32) << 24)
            | ((self.g as u32) << 16)
            | ((self.b as u32) << 8)
            | (self.a as u32)
    }

    /// Phân tích màu từ chuỗi:
    /// - "r,g,b" (ví dụ: "0,0,0" -> R=0, G=0, B=0, A=255)
    /// - "a,r,g,b" (chuẩn TIMEAMBIENT Kingsoft: "0,120,150,180" -> A=0, R=120, G=150, B=180)
    /// - Hex: "#RRGGBB", "#AARRGGBB", "0xRRGGBB", "0xAARRGGBB"
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }

        // Định dạng phân tách bởi dấu phẩy
        if trimmed.contains(',') {
            let parts: Vec<&str> = trimmed.split(',').map(|p| p.trim()).collect();
            match parts.len() {
                3 => {
                    let r = parts[0].parse::<u8>().ok()?;
                    let g = parts[1].parse::<u8>().ok()?;
                    let b = parts[2].parse::<u8>().ok()?;
                    Some(Self::from_rgb(r, g, b))
                }
                4 => {
                    let a = parts[0].parse::<u8>().ok()?;
                    let r = parts[1].parse::<u8>().ok()?;
                    let g = parts[2].parse::<u8>().ok()?;
                    let b = parts[3].parse::<u8>().ok()?;
                    Some(Self::from_rgba(r, g, b, a))
                }
                _ => None,
            }
        } else if let Some(hex_str) = trimmed.strip_prefix('#') {
            Self::parse_hex(hex_str)
        } else if let Some(hex_str) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
            Self::parse_hex(hex_str)
        } else if let Ok(val) = trimmed.parse::<u32>() {
            Some(Self::from_argb_u32(val))
        } else {
            None
        }
    }

    fn parse_hex(hex_str: &str) -> Option<Self> {
        match hex_str.len() {
            6 => {
                let val = u32::from_str_radix(hex_str, 16).ok()?;
                Some(Self::from_rgb(
                    ((val >> 16) & 0xFF) as u8,
                    ((val >> 8) & 0xFF) as u8,
                    (val & 0xFF) as u8,
                ))
            }
            8 => {
                let val = u32::from_str_radix(hex_str, 16).ok()?;
                Some(Self::from_argb_u32(val))
            }
            _ => None,
        }
    }
}

/// Kiểu tọa độ điểm 2D
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[inline]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Phân tích từ chuỗi "x,y"
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split(',').map(|p| p.trim()).collect();
        if parts.len() == 2 {
            let x = parts[0].parse::<i32>().ok()?;
            let y = parts[1].parse::<i32>().ok()?;
            Some(Self::new(x, y))
        } else {
            None
        }
    }
}

