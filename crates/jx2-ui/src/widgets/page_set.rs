//! `WndPageSet` / `WndPage` — bộ trang (tab).
//!
//! ## U15 — không có mẫu dữ liệu
//! **0/3.705** section trong `ui.pak` khai báo `WndPageSet`/`WndPage`; hai lớp này chỉ
//! có trong RTTI (`KWndPageSet`, `KWndPage`). Nghĩa là tab của client gốc do code
//! `KUi*` tạo bằng tay. Vì vậy API ở đây được thiết kế đầy đủ nhưng **nghiệm thu bằng
//! unit test**, không bằng dữ liệu thật.

use crate::event::UiAction;
use crate::layout::WndClass;
use crate::tree::Widget;

/// Thông số trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageSpec {
    /// Tab đang hiện (tầng trên đặt).
    pub active: bool,
}

/// Đọc thông số `WndPage`.
pub fn page_spec(widget: &Widget) -> Option<PageSpec> {
    if !matches!(widget.class, WndClass::WndPage) {
        return None;
    }
    Some(PageSpec {
        active: widget.props.get_bool("Active").unwrap_or(false),
    })
}

/// Bộ trang: danh sách page + page đang chọn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageSetModel {
    pages: Vec<u32>,
    active: usize,
}

impl PageSetModel {
    /// Tạo rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Thêm page (theo chỉ số ổn định của shell); trả vị trí trong bộ.
    pub fn add_page(&mut self, page: u32) -> usize {
        self.pages.push(page);
        self.pages.len() - 1
    }

    /// Số page.
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Không có page nào.
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// Vị trí page đang hiện.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// Page đang hiện (nếu có).
    pub fn active_page(&self) -> Option<u32> {
        self.pages.get(self.active).copied()
    }

    /// Các page.
    pub fn pages(&self) -> &[u32] {
        &self.pages
    }

    /// Kích hoạt page theo vị trí.
    ///
    /// Chỉ phát [`UiAction::PageChanged`] khi **thực sự đổi** page (bấm lại tab đang
    /// active không nhân đôi sự kiện).
    pub fn activate(&mut self, index: usize) -> Option<UiAction> {
        if index >= self.pages.len() || index == self.active {
            return None;
        }
        self.active = index;
        Some(UiAction::PageChanged(index))
    }

    /// Kích hoạt theo chỉ số page ổn định.
    pub fn activate_page(&mut self, page: u32) -> Option<UiAction> {
        let index = self.pages.iter().position(|value| *value == page)?;
        self.activate(index)
    }

    /// Page có đang hiện không (dùng để quyết định vẽ/hit-test).
    pub fn is_visible(&self, index: usize) -> bool {
        index == self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_pages_emits_one_event_each_time() {
        let mut set = PageSetModel::new();
        set.add_page(10);
        set.add_page(20);
        assert_eq!(set.len(), 2);
        assert_eq!(set.active_page(), Some(10));

        assert_eq!(set.activate(1), Some(UiAction::PageChanged(1)));
        assert_eq!(set.active_page(), Some(20));
        assert_eq!(set.activate(1), None, "bấm lại tab đang chọn: không phát");
        assert_eq!(set.activate(0), Some(UiAction::PageChanged(0)));
        assert_eq!(set.activate_page(20), Some(UiAction::PageChanged(1)));
        assert_eq!(set.activate_page(99), None);
        assert_eq!(set.activate(9), None);
    }

    #[test]
    fn visibility_follows_active_page() {
        let mut set = PageSetModel::new();
        set.add_page(1);
        set.add_page(2);
        assert!(set.is_visible(0));
        assert!(!set.is_visible(1));
        set.activate(1);
        assert!(!set.is_visible(0));
        assert!(set.is_visible(1));
    }

    #[test]
    fn empty_page_set_is_safe() {
        let mut set = PageSetModel::new();
        assert!(set.is_empty());
        assert_eq!(set.active_page(), None);
        assert_eq!(set.activate(0), None);
    }
}
