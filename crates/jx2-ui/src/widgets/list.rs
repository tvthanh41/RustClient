//! Danh sách: `WndList`, `WndList2`, `WndList3`.
//!
//! Dữ liệu thật (15 `WndList`) khai báo **màu + độ rộng cột**; nội dung dòng do tầng
//! trên cấp (FEAT-15/17). Task này cung cấp:
//! - [`ListSpec`] đọc thuộc tính,
//! - [`ListModel`] quản lý dòng/chọn/cuộn + **dựng danh sách dòng hiển thị** (virtualized),
//! - [`ListRow`] để tầng vẽ phát lệnh chữ + nền chọn.

use crate::widgets::scroll::{ScrollAxis, ScrollModel};

/// Thông số hiển thị của danh sách.
#[derive(Debug, Clone, PartialEq)]
pub struct ListSpec {
    /// Cỡ font.
    pub font: u16,
    /// Màu chữ thường.
    pub color: [u8; 3],
    /// Màu chữ dòng đang chọn (`SelColor`).
    pub sel_color: [u8; 3],
    /// Màu viền chữ thường.
    pub border: Option<[u8; 3]>,
    /// Màu viền chữ dòng chọn.
    pub sel_border: Option<[u8; 3]>,
    /// Màu nền dòng chọn.
    pub sel_item_bg: Option<[u8; 3]>,
    /// Màu dòng "đánh dấu động" (`HighLightColor`).
    pub highlight_color: Option<[u8; 3]>,
    /// Màu dòng offline (`OffLineColor`).
    pub offline_color: Option<[u8; 3]>,
    /// Khoảng cách dòng thêm (`RowSpace`).
    pub row_space: i32,
    /// Cho phép nhiều dòng mỗi item.
    pub multiline: bool,
    /// Độ rộng các cột (`MaxRoleNameSpaceLength`, `MaxLevelSpaceLength`, …).
    pub column_widths: Vec<i32>,
    /// Number of columns (`NumColumn`, default `1`).
    pub num_column: usize,
    /// Fill columns top-to-bottom before advancing right (`ColumnFirst`, default `false`).
    pub column_first: bool,
}

impl Default for ListSpec {
    fn default() -> Self {
        Self {
            font: 12,
            color: [255, 255, 255],
            sel_color: [255, 255, 0],
            border: None,
            sel_border: None,
            sel_item_bg: None,
            highlight_color: None,
            offline_color: None,
            row_space: 0,
            multiline: false,
            column_widths: Vec::new(),
            num_column: 1,
            column_first: false,
        }
    }
}

impl ListSpec {
    /// Chiều cao một dòng (font + `RowSpace`).
    pub fn row_height(&self) -> i32 {
        self.font as i32 + self.row_space.max(0)
    }
}

/// Đọc thuộc tính danh sách; `None` nếu không phải lớp `WndList*`.
pub fn list_spec(widget: &crate::tree::Widget) -> Option<ListSpec> {
    use crate::layout::WndClass;
    if !matches!(
        widget.class,
        WndClass::WndList | WndClass::WndList2 | WndClass::WndList3
    ) {
        return None;
    }
    let color = widget
        .props
        .get_color("Color")
        .or_else(|| widget.props.get_color("MsgColor"))
        .unwrap_or([255, 255, 255]);
    let mut column_widths = Vec::new();
    for key in [
        "MaxRoleNameSpaceLength",
        "MaxLevelSpaceLength",
        "MaxTitleSpaceLength",
        "MaxFactionSpaceLength",
    ] {
        if let Some(value) = widget.props.get_i32(key) {
            column_widths.push(value);
        }
    }

    Some(ListSpec {
        font: widget
            .props
            .get_i32("Font")
            .map(|value| value.clamp(1, 200) as u16)
            .unwrap_or(12),
        color,
        sel_color: widget.props.get_color("SelColor").unwrap_or([255, 255, 0]),
        border: widget.props.get_color("BorderColor"),
        sel_border: widget.props.get_color("SelBorderColor"),
        sel_item_bg: widget.props.get_color("SelItemBgColor"),
        highlight_color: widget.props.get_color("HighLightColor"),
        offline_color: widget.props.get_color("OffLineColor"),
        row_space: widget
            .props
            .get_i32("RowSpace")
            .or_else(|| widget.props.get_i32("RowSpacing"))
            .unwrap_or(0),
        multiline: widget.props.get_bool("MultiLine").unwrap_or(false),
        column_widths,
        num_column: widget
            .props
            .get_i32("NumColumn")
            .map(|v| v.max(1) as usize)
            .unwrap_or(1),
        column_first: widget.props.get_bool("ColumnFirst").unwrap_or(false),
    })
}

/// Shared cell rectangle calculation matching `grid_cell_rect` (`crates/jx2-screens/src/login.rs:617`).
pub fn grid_cell_rect(
    bounds: crate::geometry::RectI,
    index: usize,
    total: usize,
    num_cols: usize,
    column_first: bool,
    row_height: i32,
) -> crate::geometry::RectI {
    let cols = num_cols.max(1);
    let row_h = row_height.max(1);
    let col_w = (bounds.width / cols as i32).max(1);
    let (col, row) = if column_first {
        let rows_per_col = total.div_ceil(cols).max(1);
        (index / rows_per_col, index % rows_per_col)
    } else {
        (index % cols, index / cols)
    };
    crate::geometry::RectI::new(
        bounds.x + (col as i32) * col_w,
        bounds.y + (row as i32) * row_h,
        col_w,
        row_h,
    )
}

/// Một dòng đã sẵn sàng để vẽ.
#[derive(Debug, Clone, PartialEq)]
pub struct ListRow {
    /// Chỉ số dòng trong dữ liệu.
    pub index: usize,
    /// Chữ hiển thị (đã cắt theo cột nếu cần).
    pub text: String,
    /// Khung dòng (toạ độ tuyệt đối).
    pub rect: crate::geometry::RectI,
    /// Màu chữ.
    pub color: [u8; 3],
    /// Màu viền chữ.
    pub border: Option<[u8; 3]>,
    /// Nền dòng (nếu được chọn).
    pub background: Option<[u8; 3]>,
}

/// Nguồn dữ liệu dòng (tầng trên cài đặt).
pub trait ListSource {
    /// Số dòng.
    fn len(&self) -> usize;
    /// Nội dung dòng.
    fn row_text(&self, index: usize) -> Option<String>;
    /// Dòng đang offline (màu `OffLineColor`).
    fn is_offline(&self, _index: usize) -> bool {
        false
    }

    /// Nguồn rỗng (mặc định suy từ `len`).
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl ListSource for Vec<String> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn row_text(&self, index: usize) -> Option<String> {
        self.get(index).cloned()
    }
}

/// Máy trạng thái danh sách: dữ liệu + chọn + highlight + cuộn.
#[derive(Debug, Clone)]
pub struct ListModel {
    /// Thông số hiển thị.
    pub spec: ListSpec,
    /// Các dòng dữ liệu.
    pub items: Vec<String>,
    /// Chỉ số dòng đang chọn.
    pub selected: Option<usize>,
    /// Chỉ số dòng được đánh dấu động.
    pub highlight: Option<usize>,
    /// Trạng thái cuộn (đơn vị = dòng).
    pub scroll: ScrollModel,
}

impl ListModel {
    /// Tạo danh sách từ dữ liệu và spec, khung hiển thị `height` px.
    pub fn new(spec: ListSpec, items: Vec<String>, height: i32) -> Self {
        let row_height = spec.row_height().max(1);
        let page = (height / row_height).max(1);
        let cols = spec.num_column.max(1);
        let max = items.len().div_ceil(cols) as i32;
        let mut scroll = ScrollModel::new(0, max, page, (0, height.max(1)), ScrollAxis::Vertical);
        scroll.clamp_pos();
        Self {
            spec,
            items,
            selected: None,
            highlight: None,
            scroll,
        }
    }

    /// Số dòng dữ liệu.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Danh sách rỗng.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Cập nhật lại phạm vi cuộn khi số dòng thay đổi.
    pub fn refresh_range(&mut self, height: i32) {
        let row_height = self.spec.row_height().max(1);
        let cols = self.spec.num_column.max(1);
        self.scroll.max = self.items.len().div_ceil(cols) as i32;
        self.scroll.page = (height / row_height).max(1);
        self.scroll.slide = (0, height.max(1));
        self.scroll.clamp_pos();
        self.clamp_selection();
    }

    /// Kẹp lựa chọn/highlight khi dữ liệu co lại.
    pub fn clamp_selection(&mut self) {
        if let Some(index) = self.selected {
            if index >= self.items.len() {
                self.selected = self.items.len().checked_sub(1);
            }
        }
        if let Some(index) = self.highlight {
            if index >= self.items.len() {
                self.highlight = None;
            }
        }
    }

    /// Chọn dòng và cuộn tới dòng đó.
    pub fn select(&mut self, index: usize) {
        if self.items.is_empty() {
            return;
        }
        let index = index.min(self.items.len() - 1);
        self.selected = Some(index);
        self.scroll_to(index);
    }

    /// Cuộn để dòng `index` nằm trong vùng nhìn.
    pub fn scroll_to(&mut self, index: usize) {
        let cols = self.spec.num_column.max(1);
        let row = if self.spec.column_first {
            let rows_per_col = self.items.len().div_ceil(cols).max(1);
            index % rows_per_col
        } else {
            index / cols
        } as i32;
        let page = self.scroll.page.max(1);
        if row < self.scroll.pos {
            self.scroll.set_pos(row);
        } else if row >= self.scroll.pos + page {
            self.scroll.set_pos(row - page + 1);
        }
    }

    /// Di chuyển lựa chọn theo phím mũi tên.
    pub fn move_selection(&mut self, delta: i32) {
        let len = self.items.len();
        if len == 0 {
            return;
        }
        let current = self.selected.map(|value| value as i32).unwrap_or(-1);
        let next = (current + delta).clamp(0, len as i32 - 1);
        self.select(next as usize);
    }

    /// Dựng các dòng **đang nhìn thấy** (tối đa `page + 1`), bắt đầu từ `rect.y`.
    pub fn visible_rows(&self, rect: crate::geometry::RectI) -> Vec<ListRow> {
        let row_height = self.spec.row_height().max(1);
        let cols = self.spec.num_column.max(1);
        let count = self.items.len();
        if count == 0 {
            return Vec::new();
        }
        let mut rows = Vec::new();
        let first_row = self.scroll.pos.max(0) as usize;
        let max_rows = (rect.height / row_height).max(1) as usize + 1;
        let rows_per_col = count.div_ceil(cols).max(1);

        for offset in 0..max_rows {
            let grid_row = first_row + offset;
            if grid_row >= rows_per_col {
                break;
            }
            let y = rect.y + (offset as i32) * row_height;
            if y >= rect.y + rect.height {
                break;
            }
            for col in 0..cols {
                let index = if self.spec.column_first {
                    col * rows_per_col + grid_row
                } else {
                    grid_row * cols + col
                };
                if index >= count {
                    continue;
                }
                let cell =
                    grid_cell_rect(rect, index, count, cols, self.spec.column_first, row_height);
                let cell_rect = crate::geometry::RectI::new(cell.x, y, cell.width, row_height);
                let selected = self.selected == Some(index);
                let highlighted = self.highlight == Some(index);
                let color = if highlighted {
                    self.spec.highlight_color.unwrap_or(self.spec.sel_color)
                } else if selected {
                    self.spec.sel_color
                } else {
                    self.spec.color
                };
                rows.push(ListRow {
                    index,
                    text: self.items[index].clone(),
                    rect: cell_rect,
                    color,
                    border: if selected {
                        self.spec.sel_border.or(self.spec.border)
                    } else {
                        self.spec.border
                    },
                    background: if selected {
                        self.spec.sel_item_bg
                    } else {
                        None
                    },
                });
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RectI;
    use crate::layout::{PropertyBag, RawValue, WndClass};
    use crate::tree::Widget;

    fn list_widget(pairs: &[(&str, &str)]) -> Widget {
        let mut props = PropertyBag::new();
        for (key, value) in pairs {
            props.insert(*key, RawValue::text(value.to_string()));
        }
        Widget::new("L", WndClass::WndList, 0, RectI::new(0, 0, 200, 100), props)
    }

    fn items(count: usize) -> Vec<String> {
        (0..count).map(|index| format!("dòng {index}")).collect()
    }

    #[test]
    fn spec_reads_colors_and_columns() {
        let widget = list_widget(&[
            ("Font", "14"),
            ("Color", "166,255,202"),
            ("SelColor", "255,0,0"),
            ("BorderColor", "0,0,0"),
            ("SelBorderColor", "9,9,9"),
            ("SelItemBgColor", "1,2,3"),
            ("HighLightColor", "4,5,6"),
            ("OffLineColor", "7,8,9"),
            ("RowSpace", "2"),
            ("MultiLine", "1"),
            ("MaxRoleNameSpaceLength", "80"),
            ("MaxLevelSpaceLength", "30"),
        ]);
        let spec = list_spec(&widget).unwrap();
        assert_eq!(spec.font, 14);
        assert_eq!(spec.color, [166, 255, 202]);
        assert_eq!(spec.sel_color, [255, 0, 0]);
        assert_eq!(spec.sel_item_bg, Some([1, 2, 3]));
        assert_eq!(spec.highlight_color, Some([4, 5, 6]));
        assert_eq!(spec.offline_color, Some([7, 8, 9]));
        assert!(spec.multiline);
        assert_eq!(spec.column_widths, vec![80, 30]);
        assert_eq!(spec.row_height(), 16);
    }

    #[test]
    fn selection_clamps_and_scrolls_into_view() {
        let mut model = ListModel::new(ListSpec::default(), items(50), 120);
        assert_eq!(model.scroll.page, 10);
        model.select(25);
        assert_eq!(model.selected, Some(25));
        assert!(model.scroll.pos <= 25 && 25 < model.scroll.pos + model.scroll.page);

        model.move_selection(-100);
        assert_eq!(model.selected, Some(0));
        model.move_selection(100);
        assert_eq!(model.selected, Some(49));
    }

    #[test]
    fn visible_rows_are_virtualized() {
        let model = ListModel::new(ListSpec::default(), items(10_000), 120);
        let rect = RectI::new(0, 0, 200, 120);
        let rows = model.visible_rows(rect);
        assert!(
            rows.len() <= model.scroll.page as usize + 1,
            "chỉ dựng dòng hiển thị"
        );
        assert_eq!(rows.first().unwrap().index, 0);
        assert_eq!(rows[1].rect.y - rows[0].rect.y, 12);
    }

    #[test]
    fn selection_and_highlight_colors_are_independent() {
        let spec = ListSpec {
            sel_color: [255, 0, 0],
            sel_item_bg: Some([0, 0, 255]),
            highlight_color: Some([0, 255, 0]),
            ..ListSpec::default()
        };
        let mut model = ListModel::new(spec, items(5), 100);
        model.select(1);
        model.highlight = Some(2);
        let rows = model.visible_rows(RectI::new(0, 0, 200, 100));

        let selected = rows.iter().find(|row| row.index == 1).unwrap();
        assert_eq!(selected.color, [255, 0, 0]);
        assert_eq!(selected.background, Some([0, 0, 255]));

        let highlighted = rows.iter().find(|row| row.index == 2).unwrap();
        assert_eq!(highlighted.color, [0, 255, 0], "highlight đè màu chữ");
        assert_eq!(highlighted.background, None, "highlight không có nền chọn");
    }

    #[test]
    fn shrinking_data_clamps_selection() {
        let mut model = ListModel::new(ListSpec::default(), items(10), 100);
        model.select(9);
        model.items.truncate(3);
        model.refresh_range(100);
        assert_eq!(model.selected, Some(2), "kẹp về dòng cuối");
    }

    #[test]
    fn empty_list_is_safe() {
        let mut model = ListModel::new(ListSpec::default(), Vec::new(), 100);
        model.select(5);
        model.move_selection(1);
        model.refresh_range(100);
        assert!(model.selected.is_none());
        assert!(model.visible_rows(RectI::new(0, 0, 200, 100)).is_empty());
    }

    #[test]
    fn list_source_trait_works_for_vec() {
        let source: Vec<String> = items(3);
        assert_eq!(source.len(), 3);
        assert_eq!(source.row_text(1).as_deref(), Some("dòng 1"));
        assert!(!source.is_offline(0));
    }

    #[test]
    fn spec_honors_msg_color_and_row_spacing() {
        let widget = list_widget(&[("MsgColor", "255,200,0"), ("RowSpacing", "3")]);
        let spec = list_spec(&widget).unwrap();
        assert_eq!(spec.color, [255, 200, 0]);
        assert_eq!(spec.row_height(), 15);
    }
}
