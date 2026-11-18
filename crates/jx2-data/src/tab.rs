use crate::error::DataError;
use std::collections::HashMap;
use std::str::FromStr;

/// Bộ phân tích bảng dữ liệu ngăn cách bằng Tab (TSV) hiệu năng cao,
/// tái tạo cơ chế lưu trữ phẳng mảng 2D (Flat Zero-Copy) của KTabFile trong Kingsoft engine.dll
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TabDocument {
    /// Chuỗi văn bản thô được lưu trữ tập trung
    raw_data: String,
    /// Danh sách tên cột theo thứ tự xuất hiện ở Header
    col_names: Vec<String>,
    /// Bản đồ tra cứu từ tên cột -> chỉ số cột (O(1))
    col_map: HashMap<String, usize>,
    /// Số lượng hàng dữ liệu (không tính dòng Header)
    row_count: usize,
    /// Số lượng cột
    col_count: usize,
    /// Mảng phẳng lưu trữ tọa độ (start_byte_offset, length) của từng ô.
    /// Kích thước đúng bằng row_count * col_count.
    cells: Vec<(u32, u32)>,
}

impl TabDocument {
    /// Khởi tạo một tài liệu rỗng
    pub fn new() -> Self {
        Self {
            raw_data: String::new(),
            col_names: Vec::new(),
            col_map: HashMap::new(),
            row_count: 0,
            col_count: 0,
            cells: Vec::new(),
        }
    }

    /// Phân tích bảng dữ liệu từ chuỗi văn bản
    pub fn parse(text: &str) -> Result<Self, DataError> {
        let clean_text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if clean_text.trim().is_empty() {
            return Ok(Self::new());
        }

        let raw_data = clean_text.to_string();
        let base_ptr = raw_data.as_ptr() as usize;

        let mut lines = raw_data.split('\n');

        // 1. Phân tích Header row
        let header_line = match lines.next() {
            Some(line) => line.trim_end_matches('\r'),
            None => return Ok(Self::new()),
        };

        let col_names: Vec<String> = header_line
            .split('\t')
            .map(|col| col.trim().to_string())
            .collect();

        let col_count = col_names.len();
        if col_count == 0 {
            return Ok(Self::new());
        }

        let mut col_map = HashMap::with_capacity(col_count);
        for (idx, name) in col_names.iter().enumerate() {
            if !name.is_empty() {
                col_map.insert(name.clone(), idx);
            }
        }

        // Ước lượng trước dung lượng ô (ví dụ trung bình 500 dòng x col_count)
        let mut cells = Vec::with_capacity(500 * col_count);
        let mut row_count = 0;

        // 2. Phân tích các hàng dữ liệu (Data rows)
        for raw_line in lines {
            let line = raw_line.trim_end_matches('\r');

            // Bỏ qua dòng rỗng hoàn toàn ở cuối file
            if line.is_empty() {
                continue;
            }

            let mut row_col_count = 0;
            for cell_str in line.split('\t') {
                if row_col_count < col_count {
                    let cell_ptr = cell_str.as_ptr() as usize;
                    let offset = (cell_ptr - base_ptr) as u32;
                    let len = cell_str.len() as u32;
                    cells.push((offset, len));
                    row_col_count += 1;
                }
            }

            // Nếu hàng bị thiếu cột so với Header, đệm ô rỗng (0, 0)
            while row_col_count < col_count {
                cells.push((0, 0));
                row_col_count += 1;
            }

            row_count += 1;
        }

        // Tối ưu dung lượng bộ nhớ
        cells.shrink_to_fit();

        Ok(Self {
            raw_data,
            col_names,
            col_map,
            row_count,
            col_count,
            cells,
        })
    }

    /// Số lượng hàng dữ liệu (không tính dòng Header)
    #[inline]
    pub fn row_count(&self) -> usize {
        self.row_count
    }

    /// Số lượng cột
    #[inline]
    pub fn col_count(&self) -> usize {
        self.col_count
    }

    /// Tra cứu chỉ số cột theo tên cột (độ phức tạp O(1))
    #[inline]
    pub fn find_column(&self, col_name: &str) -> Option<usize> {
        self.col_map.get(col_name).copied()
    }

    /// Lấy tên cột theo chỉ số cột
    #[inline]
    pub fn column_name(&self, col_idx: usize) -> Option<&str> {
        self.col_names.get(col_idx).map(|s| s.as_str())
    }

    /// Danh sách tên tất cả các cột
    #[inline]
    pub fn column_names(&self) -> &[String] {
        &self.col_names
    }

    /// Lấy giá trị chuỗi zero-copy của ô tại tọa độ (row, col)
    /// Hàng và cột được đánh chỉ số bắt đầu từ 0 (0-based)
    pub fn get_str(&self, row: usize, col: usize) -> Option<&str> {
        if row >= self.row_count || col >= self.col_count {
            return None;
        }

        let idx = row * self.col_count + col;
        let (offset, len) = self.cells[idx];
        if len == 0 {
            return Some("");
        }

        let start = offset as usize;
        let end = start + (len as usize);
        self.raw_data.get(start..end)
    }

    /// Lấy giá trị chuỗi của ô theo tên cột
    #[inline]
    pub fn get_str_by_name(&self, row: usize, col_name: &str) -> Option<&str> {
        let col = self.find_column(col_name)?;
        self.get_str(row, col)
    }

    /// Lấy giá trị chuỗi hoặc giá trị mặc định
    #[inline]
    pub fn get_str_default<'a>(&'a self, row: usize, col_name: &str, default: &'a str) -> &'a str {
        self.get_str_by_name(row, col_name).unwrap_or(default)
    }

    /// Lấy giá trị số nguyên 32-bit có dấu
    pub fn get_int(&self, row: usize, col: usize) -> Option<i32> {
        let val = self.get_str(row, col)?.trim();
        if val.is_empty() {
            return None;
        }
        val.parse::<i32>().ok()
    }

    /// Lấy giá trị số nguyên 32-bit theo tên cột
    #[inline]
    pub fn get_int_by_name(&self, row: usize, col_name: &str) -> Option<i32> {
        let col = self.find_column(col_name)?;
        self.get_int(row, col)
    }

    /// Lấy giá trị số nguyên 32-bit hoặc giá trị mặc định
    #[inline]
    pub fn get_int_default(&self, row: usize, col_name: &str, default: i32) -> i32 {
        self.get_int_by_name(row, col_name).unwrap_or(default)
    }

    /// Lấy giá trị số nguyên 64-bit có dấu
    pub fn get_i64(&self, row: usize, col: usize) -> Option<i64> {
        let val = self.get_str(row, col)?.trim();
        if val.is_empty() {
            return None;
        }
        val.parse::<i64>().ok()
    }

    /// Lấy giá trị số nguyên 64-bit theo tên cột
    #[inline]
    pub fn get_i64_by_name(&self, row: usize, col_name: &str) -> Option<i64> {
        let col = self.find_column(col_name)?;
        self.get_i64(row, col)
    }

    /// Lấy giá trị số thực 32-bit
    pub fn get_float(&self, row: usize, col: usize) -> Option<f32> {
        let val = self.get_str(row, col)?.trim();
        if val.is_empty() {
            return None;
        }
        val.parse::<f32>().ok()
    }

    /// Lấy giá trị số thực 32-bit theo tên cột
    #[inline]
    pub fn get_float_by_name(&self, row: usize, col_name: &str) -> Option<f32> {
        let col = self.find_column(col_name)?;
        self.get_float(row, col)
    }

    /// Lấy giá trị số thực 32-bit hoặc giá trị mặc định
    #[inline]
    pub fn get_float_default(&self, row: usize, col_name: &str, default: f32) -> f32 {
        self.get_float_by_name(row, col_name).unwrap_or(default)
    }

    /// Lấy giá trị boolean (hỗ trợ "1", "0", "true", "false", "yes", "no")
    pub fn get_bool(&self, row: usize, col: usize) -> Option<bool> {
        let val = self.get_str(row, col)?.trim();
        let lower = val.to_ascii_lowercase();
        match lower.as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }

    /// Lấy giá trị boolean theo tên cột
    #[inline]
    pub fn get_bool_by_name(&self, row: usize, col_name: &str) -> Option<bool> {
        let col = self.find_column(col_name)?;
        self.get_bool(row, col)
    }

    /// Tìm hàng đầu tiên có giá trị tại cột `col` khớp với `value`
    pub fn find_row_by_col_value(&self, col: usize, value: &str) -> Option<usize> {
        if col >= self.col_count {
            return None;
        }

        (0..self.row_count).find(|&row| self.get_str(row, col) == Some(value))
    }

    /// Tìm hàng đầu tiên có giá trị tại cột `col_name` khớp với `value`
    #[inline]
    pub fn find_row_by_name(&self, col_name: &str, value: &str) -> Option<usize> {
        let col = self.find_column(col_name)?;
        self.find_row_by_col_value(col, value)
    }
}

impl FromStr for TabDocument {
    type Err = DataError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}
