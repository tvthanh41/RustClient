use crate::error::DataError;
use crate::types::{Color, Point, Rect};
use indexmap::IndexMap;
use std::str::FromStr;

/// Section mặc định của Kingsoft khi key xuất hiện trước section header đầu tiên
pub const DEFAULT_SECTION: &str = "MAIN";

/// Tài liệu cấu hình dạng INI (tương thích 100% với KIniFile của Kingsoft)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IniDocument {
    sections: IndexMap<String, IndexMap<String, String>>,
}

impl IniDocument {
    /// Khởi tạo tài liệu INI trống
    pub fn new() -> Self {
        Self {
            sections: IndexMap::new(),
        }
    }

    /// Phân tích cú pháp chuỗi văn bản INI
    pub fn parse(text: &str) -> Result<Self, DataError> {
        let mut doc = Self::new();
        let mut current_section = DEFAULT_SECTION.to_string();

        // Xóa UTF-8 BOM nếu có
        let clean_text = text.strip_prefix('\u{feff}').unwrap_or(text);

        for (line_idx, raw_line) in clean_text.lines().enumerate() {
            let line_num = line_idx + 1;
            let line = raw_line.trim();

            // Bỏ qua dòng trống
            if line.is_empty() {
                continue;
            }

            // Bỏ qua dòng chú thích
            if line.starts_with(';') || line.starts_with("//") {
                continue;
            }

            // Kiểm tra Section Header [SectionName]
            if line.starts_with('[') {
                if let Some(close_bracket) = line.find(']') {
                    let sec_name = line[1..close_bracket].trim();
                    if !sec_name.is_empty() {
                        current_section = sec_name.to_string();
                        doc.sections.entry(current_section.clone()).or_default();
                        continue;
                    }
                }
                return Err(DataError::IniParseError {
                    line: line_num,
                    message: format!("Cú pháp Section header không hợp lệ: '{line}'"),
                });
            }

            // Xử lý cặp Key=Value
            if let Some((raw_key, raw_val)) = line.split_once('=') {
                let key = raw_key.trim();
                if key.is_empty() {
                    continue;
                }

                // Cắt bỏ chú thích inline nếu có
                let val = Self::strip_inline_comment(raw_val.trim());

                doc.sections
                    .entry(current_section.clone())
                    .or_default()
                    .insert(key.to_string(), val.to_string());
            }
        }

        Ok(doc)
    }

    /// Cắt bỏ chú thích inline bắt đầu bằng `//` hoặc ` ;`
    fn strip_inline_comment(val: &str) -> &str {
        // Nếu giá trị nằm trong dấu nháy kép thì giữ nguyên
        if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
            return &val[1..val.len() - 1];
        }

        // Tìm vị trí comment inline
        let mut end_idx = val.len();
        if let Some(pos) = val.find("//") {
            end_idx = end_idx.min(pos);
        }
        if let Some(pos) = val.find(" ;") {
            end_idx = end_idx.min(pos);
        } else if let Some(pos) = val.find("\t;") {
            end_idx = end_idx.min(pos);
        }

        val[..end_idx].trim()
    }

    /// Lấy giá trị chuỗi thô của một key
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(|s| s.as_str())
    }

    /// Lấy giá trị chuỗi hoặc giá trị mặc định nếu không tồn tại
    pub fn get_str<'a>(&'a self, section: &str, key: &str, default: &'a str) -> &'a str {
        self.get(section, key).unwrap_or(default)
    }

    /// Lấy giá trị số nguyên 32-bit có dấu (tương đương GetInteger)
    pub fn get_int(&self, section: &str, key: &str) -> Option<i32> {
        let val = self.get(section, key)?;
        val.parse::<i32>().ok()
    }

    /// Lấy giá trị số nguyên 32-bit hoặc mặc định
    pub fn get_int_default(&self, section: &str, key: &str, default: i32) -> i32 {
        self.get_int(section, key).unwrap_or(default)
    }

    /// Lấy giá trị số nguyên không dấu 32-bit
    pub fn get_u32(&self, section: &str, key: &str) -> Option<u32> {
        let val = self.get(section, key)?;
        if let Some(hex) = val.strip_prefix("0x").or_else(|| val.strip_prefix("0X")) {
            u32::from_str_radix(hex, 16).ok()
        } else {
            val.parse::<u32>().ok()
        }
    }

    /// Lấy giá trị số nguyên 64-bit có dấu
    pub fn get_i64(&self, section: &str, key: &str) -> Option<i64> {
        let val = self.get(section, key)?;
        val.parse::<i64>().ok()
    }

    /// Lấy giá trị số thực 32-bit (tương đương GetFloat)
    pub fn get_float(&self, section: &str, key: &str) -> Option<f32> {
        let val = self.get(section, key)?;
        val.parse::<f32>().ok()
    }

    /// Lấy giá trị số thực 32-bit hoặc mặc định
    pub fn get_float_default(&self, section: &str, key: &str, default: f32) -> f32 {
        self.get_float(section, key).unwrap_or(default)
    }

    /// Lấy giá trị boolean (tương đương GetBool trong engine.dll VA 0x100c6340)
    /// Hỗ trợ "1", "0", "true", "false", "yes", "no", "on", "off" (case-insensitive)
    pub fn get_bool(&self, section: &str, key: &str) -> Option<bool> {
        let val = self.get(section, key)?;
        let lower = val.to_ascii_lowercase();
        match lower.as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }

    /// Lấy giá trị boolean hoặc mặc định
    pub fn get_bool_default(&self, section: &str, key: &str, default: bool) -> bool {
        self.get_bool(section, key).unwrap_or(default)
    }

    /// Lấy tọa độ điểm (Point) dạng "x,y" (tương đương GetPoint)
    pub fn get_point(&self, section: &str, key: &str) -> Option<Point> {
        let val = self.get(section, key)?;
        Point::parse(val)
    }

    /// Lấy hình chữ nhật từ chuỗi "left,top,width,height"
    pub fn get_rect(&self, section: &str, key: &str) -> Option<Rect> {
        let val = self.get(section, key)?;
        Rect::parse(val)
    }

    /// Lấy hình chữ nhật từ 4 keys Left, Top, Width, Height trong cùng một section
    /// (Đặc tả theo chuẩn hệ thống giao diện DawnUI của Kingsoft)
    pub fn get_rect_from_keys(&self, section: &str) -> Option<Rect> {
        let sec = self.sections.get(section)?;

        // Tìm kiếm linh hoạt không phân biệt hoa thường chữ đầu
        let get_val = |names: &[&str]| -> Option<i32> {
            for &n in names {
                if let Some(v) = sec.get(n) {
                    if let Ok(parsed) = v.parse::<i32>() {
                        return Some(parsed);
                    }
                }
            }
            None
        };

        let left = get_val(&["Left", "left"])?;
        let top = get_val(&["Top", "top"])?;
        let width = get_val(&["Width", "width"])?;
        let height = get_val(&["Height", "height"])?;

        Some(Rect::new(left, top, width, height))
    }

    /// Lấy giá trị màu sắc (hỗ trợ "a,r,g,b", "r,g,b", hex)
    pub fn get_color(&self, section: &str, key: &str) -> Option<Color> {
        let val = self.get(section, key)?;
        Color::parse(val)
    }

    /// Kiểm tra xem một section có tồn tại hay không
    pub fn has_section(&self, section: &str) -> bool {
        self.sections.contains_key(section)
    }

    /// Kiểm tra xem một key có tồn tại trong section hay không
    pub fn has_key(&self, section: &str, key: &str) -> bool {
        self.sections
            .get(section)
            .is_some_and(|s| s.contains_key(key))
    }

    /// Lấy toàn bộ cặp key-value của một section
    pub fn section(&self, section: &str) -> Option<&IndexMap<String, String>> {
        self.sections.get(section)
    }

    /// Lấy tham chiếu có thể thay đổi của một section
    pub fn section_mut(&mut self, section: &str) -> Option<&mut IndexMap<String, String>> {
        self.sections.get_mut(section)
    }

    /// Lấy danh sách tất cả các section
    pub fn sections(&self) -> &IndexMap<String, IndexMap<String, String>> {
        &self.sections
    }

    /// Lặp qua danh sách tên các section
    pub fn section_names(&self) -> impl Iterator<Item = &str> {
        self.sections.keys().map(|s| s.as_str())
    }

    /// Lặp qua danh sách tên các key trong một section
    pub fn key_names<'a>(&'a self, section: &str) -> Option<impl Iterator<Item = &'a str>> {
        Some(self.sections.get(section)?.keys().map(|k| k.as_str()))
    }

    /// Thiết lập giá trị chuỗi cho một key
    pub fn set(&mut self, section: &str, key: &str, value: impl Into<String>) {
        self.sections
            .entry(section.to_string())
            .or_default()
            .insert(key.to_string(), value.into());
    }

    /// Thiết lập giá trị số nguyên
    pub fn set_int(&mut self, section: &str, key: &str, value: i32) {
        self.set(section, key, value.to_string());
    }

    /// Thiết lập giá trị boolean
    pub fn set_bool(&mut self, section: &str, key: &str, value: bool) {
        self.set(section, key, if value { "1" } else { "0" });
    }

    /// Thiết lập giá trị số thực
    pub fn set_float(&mut self, section: &str, key: &str, value: f32) {
        self.set(section, key, value.to_string());
    }

    /// Xóa một key trong section
    pub fn remove_key(&mut self, section: &str, key: &str) -> Option<String> {
        self.sections.get_mut(section)?.shift_remove(key)
    }

    /// Xóa toàn bộ một section
    pub fn remove_section(&mut self, section: &str) -> Option<IndexMap<String, String>> {
        self.sections.shift_remove(section)
    }

    /// Xuất nội dung tài liệu ra chuỗi định dạng INI chuẩn
    pub fn save_to_string(&self) -> String {
        let mut out = String::new();
        for (sec_name, sec_map) in &self.sections {
            out.push('[');
            out.push_str(sec_name);
            out.push_str("]\r\n");
            for (k, v) in sec_map {
                out.push_str(k);
                out.push('=');
                out.push_str(v);
                out.push_str("\r\n");
            }
            out.push_str("\r\n");
        }
        out
    }
}

impl FromStr for IniDocument {
    type Err = DataError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}
