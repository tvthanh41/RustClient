//! Định danh màn hình cho `DawnUiShell`.
//!
//! ## Vì sao cần `ScreenId` (lỗi gốc FEAT-10 #1)
//! `WidgetId` **chỉ duy nhất trong một cây**: widget gốc của mọi layout đều là
//! `WidgetId(0, 0)`, nên không thể dùng nó để nói "màn hình nào". `ScreenId` do
//! shell cấp tuần tự, duy nhất trong toàn shell, và là **khoá duy nhất** để đóng,
//! đưa lên trên hay kiểm tra quyền nhận input.
//!
//! ## Vì sao không còn `ScreenStack`
//! Trước đây shell giữ **hai** cấu trúc song song (`screens: Vec<OpenScreen>` và
//! `ScreenStack` chứa `ScreenInstance` cùng id/root/hash/modal/closable). Hai bản
//! sao của một sự thật buộc phải đồng bộ tay ở mọi đường mở/đóng, và chính chỗ lệch
//! đó sinh ra lỗi "đóng nhầm màn hình đáy". Nay `DawnUiShell::screens()` là nguồn
//! duy nhất; ngăn xếp, thứ tự LIFO và rào chắn modal được suy ra trực tiếp từ nó
//! (xem `DawnUiShell::accepts_input`, `input_floor`, `move_to_top`, `escape`).

/// Định danh màn hình (duy nhất trong shell).
///
/// Không dùng `WidgetId` làm định danh màn hình: `WidgetId` chỉ duy nhất **trong một
/// cây**, nên widget gốc của hai layout khác nhau đều là `WidgetId(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScreenId(pub u64);

impl ScreenId {
    /// Giá trị số (dùng cho log/test).
    pub const fn value(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_id_is_ordered_and_hashable_for_maps() {
        // Dùng làm khoá `TooltipManager<(ScreenId, WidgetId)>` và để so sánh.
        let mut seen = std::collections::HashSet::new();
        assert!(seen.insert(ScreenId(1)));
        assert!(!seen.insert(ScreenId(1)), "cùng id ⇒ trùng khoá");
        assert!(seen.insert(ScreenId(2)));
        assert!(ScreenId(1) < ScreenId(2));
        assert_eq!(ScreenId(7).value(), 7);
    }
}
