//! Hình học cơ bản cho DawnUI (toạ độ pixel nguyên).
//!
//! Toàn bộ giao diện gốc dùng toạ độ `i32` (dữ liệu INI là số nguyên, có giá trị
//! âm như `Left=-3`), nên tầng cây/hit-test giữ `i32` để tránh sai số làm lệch
//! điểm nhấn chuột. Chỉ tầng render mới đổi sang `f32`.

/// Một điểm trên màn hình (pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct PointI {
    /// Toạ độ X.
    pub x: i32,
    /// Toạ độ Y.
    pub y: i32,
}

impl PointI {
    /// Tạo điểm mới.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

impl From<(i32, i32)> for PointI {
    fn from((x, y): (i32, i32)) -> Self {
        Self::new(x, y)
    }
}

impl From<(f32, f32)> for PointI {
    /// Làm tròn về pixel gần nhất (toạ độ logic từ `jx2-app` là `f32`).
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x.round() as i32, y.round() as i32)
    }
}

/// Hình chữ nhật (góc trên-trái + kích thước), theo nửa khoảng `[x, x+w)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct RectI {
    /// Toạ độ X của góc trên-trái.
    pub x: i32,
    /// Toạ độ Y của góc trên-trái.
    pub y: i32,
    /// Chiều rộng (luôn ≥ 0).
    pub width: i32,
    /// Chiều cao (luôn ≥ 0).
    pub height: i32,
}

impl RectI {
    /// Hình "không cắt gì" — dùng làm `clip` gốc của màn hình.
    ///
    /// Phần tử trung hoà của [`RectI::intersect`]: `UNBOUNDED ∩ r == r`, nên chỉ
    /// container có cờ `CLIPS_CHILDREN` mới thực sự thu hẹp vùng cắt. Nhờ vậy
    /// trang trí `Left=-13` và sprite **không co giãn** lớn hơn khung cửa sổ vẫn
    /// được vẽ (tầng GPU tự kẹp theo viewport).
    pub const UNBOUNDED: RectI = RectI::new(i32::MIN / 2, i32::MIN / 2, i32::MAX, i32::MAX);

    /// Tạo hình chữ nhật; kích thước âm bị kẹp về 0.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: if width < 0 { 0 } else { width },
            height: if height < 0 { 0 } else { height },
        }
    }

    /// Cạnh phải (không bao gồm).
    pub const fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// Cạnh dưới (không bao gồm).
    pub const fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// Tâm hình chữ nhật.
    pub const fn center(&self) -> PointI {
        PointI::new(
            self.x.saturating_add(self.width / 2),
            self.y.saturating_add(self.height / 2),
        )
    }

    /// Hình chữ nhật rỗng (không chứa điểm nào).
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Điểm nằm trong hình chữ nhật hay không (nửa khoảng).
    ///
    /// Hình rỗng không bao giờ chứa điểm — tránh trường hợp widget `Width=0` nuốt
    /// chuột trên một đường thẳng.
    pub const fn contains(&self, point: PointI) -> bool {
        !self.is_empty()
            && point.x >= self.x
            && point.x < self.right()
            && point.y >= self.y
            && point.y < self.bottom()
    }

    /// Hình chữ nhật `other` nằm trọn trong `self` hay không.
    pub const fn contains_rect(&self, other: &RectI) -> bool {
        other.is_empty()
            || (self.x <= other.x
                && self.y <= other.y
                && self.right() >= other.right()
                && self.bottom() >= other.bottom())
    }

    /// Giao của hai hình chữ nhật; không giao ⇒ hình rỗng tại `(0,0,0,0)`.
    pub const fn intersect(&self, other: &RectI) -> RectI {
        if self.is_empty() || other.is_empty() {
            return RectI::new(0, 0, 0, 0);
        }
        let x = if self.x > other.x { self.x } else { other.x };
        let y = if self.y > other.y { self.y } else { other.y };
        let right = if self.right() < other.right() {
            self.right()
        } else {
            other.right()
        };
        let bottom = if self.bottom() < other.bottom() {
            self.bottom()
        } else {
            other.bottom()
        };
        if right <= x || bottom <= y {
            RectI::new(0, 0, 0, 0)
        } else {
            RectI::new(x, y, right - x, bottom - y)
        }
    }

    /// Thu nhỏ hình chữ nhật theo 4 cạnh (dùng cho `LayOut_Padding`).
    pub const fn deflate(&self, left: i32, top: i32, right: i32, bottom: i32) -> RectI {
        RectI::new(
            self.x.saturating_add(left),
            self.y.saturating_add(top),
            self.width.saturating_sub(left).saturating_sub(right),
            self.height.saturating_sub(top).saturating_sub(bottom),
        )
    }

    /// Dịch chuyển hình chữ nhật.
    pub const fn translate(&self, dx: i32, dy: i32) -> RectI {
        RectI::new(
            self.x.saturating_add(dx),
            self.y.saturating_add(dy),
            self.width,
            self.height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_uses_half_open_range() {
        let rect = RectI::new(10, 20, 5, 5);
        assert!(rect.contains(PointI::new(10, 20)));
        assert!(rect.contains(PointI::new(14, 24)));
        assert!(
            !rect.contains(PointI::new(15, 24)),
            "cạnh phải là nửa khoảng"
        );
        assert!(
            !rect.contains(PointI::new(14, 25)),
            "cạnh dưới là nửa khoảng"
        );
    }

    #[test]
    fn empty_rect_never_contains() {
        let rect = RectI::new(0, 0, 0, 50);
        assert!(rect.is_empty());
        assert!(!rect.contains(PointI::new(0, 10)));
    }

    #[test]
    fn intersect_and_deflate() {
        let a = RectI::new(0, 0, 100, 100);
        let b = RectI::new(50, 50, 100, 100);
        assert_eq!(a.intersect(&b), RectI::new(50, 50, 50, 50));
        assert!(a.intersect(&RectI::new(200, 200, 10, 10)).is_empty());
        assert_eq!(
            a.deflate(10, 20, 30, 40),
            RectI::new(10, 20, 60, 40),
            "deflate trừ đúng 4 cạnh"
        );
        // Deflate quá lớn không được tạo kích thước âm.
        let tiny = a.deflate(500, 0, 0, 0);
        assert_eq!(tiny.width, 0);
        assert!(tiny.is_empty());
    }

    #[test]
    fn translate_keeps_size() {
        let rect = RectI::new(-3, 5, 10, 20);
        assert_eq!(rect.translate(3, -5), RectI::new(0, 0, 10, 20));
    }

    #[test]
    fn unbounded_is_identity_for_intersect_and_contains_everything() {
        let rect = RectI::new(-500, -500, 100, 100);
        assert_eq!(
            RectI::UNBOUNDED.intersect(&rect),
            rect,
            "UNBOUNDED ∩ r == r"
        );
        assert_eq!(rect.intersect(&RectI::UNBOUNDED), rect);
        assert!(RectI::UNBOUNDED.contains(PointI::new(0, 0)));
        assert!(RectI::UNBOUNDED.contains(PointI::new(-9999, 9999)));
        assert!(!RectI::UNBOUNDED.is_empty(), "không được bị coi là rỗng");
    }
}
