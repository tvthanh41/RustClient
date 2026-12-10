//! Arena thế hệ (generational arena) chứa widget — thay cho con trỏ C++ thô.
//!
//! Mỗi widget được định danh bằng [`WidgetId`] gồm `(index, generation)`. Khi một
//! widget bị xoá, `generation` tăng lên nên mọi `WidgetId` cũ trở thành **không hợp
//! lệ** thay vì trỏ nhầm sang widget mới (loại bỏ use-after-free của bản C++ gốc).

use std::sync::Arc;

use crate::geometry::RectI;
use crate::layout::{PropertyBag, WndClass};

/// Định danh widget an toàn theo thế hệ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId {
    index: u32,
    generation: u32,
}

impl WidgetId {
    /// Tạo định danh (dùng cho test và cho tầng dựng cây).
    pub const fn new(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    /// Chỉ số slot trong arena (thay đổi sau khi slot được tái sử dụng).
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Thế hệ của slot (tăng mỗi lần xoá).
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

impl std::fmt::Display for WidgetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WidgetId({}:{})", self.index, self.generation)
    }
}

/// Cờ hành vi của widget, suy ra từ dữ liệu INI (`Hide`, `Disable`, `Virtual`…).
///
/// Tự cài bitflags (không thêm dependency) vì số cờ nhỏ và cần `const`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct WidgetFlags(u16);

impl WidgetFlags {
    /// `Hide=1` — ẩn cả cây con (không vẽ, không nhận chuột).
    pub const HIDDEN: Self = Self(1 << 0);
    /// `Disable=1` — widget không nhận chuột (con vẫn nhận).
    pub const DISABLED: Self = Self(1 << 1);
    /// `DummyWnd=1` — widget giữ chỗ, không vẽ/không nhận chuột (kể cả con).
    pub const DUMMY: Self = Self(1 << 2);
    /// `Virtual=1` — widget trong suốt với chuột, con vẫn nhận.
    pub const VIRTUAL: Self = Self(1 << 3);
    /// `Penetrable=1` — click xuyên qua widget (con vẫn nhận).
    pub const PENETRABLE: Self = Self(1 << 4);
    /// `Moveable=1` — cửa sổ kéo được bằng chuột.
    pub const MOVEABLE: Self = Self(1 << 5);
    /// `FollowMove` — con dời theo cha (đã tự nhiên đúng nhờ toạ độ tương đối).
    pub const FOLLOW_MOVE: Self = Self(1 << 6);
    /// `FollowSize` — con co giãn theo cha (dùng ở Task-10-03).
    pub const FOLLOW_SIZE: Self = Self(1 << 7);
    /// `IgnoreClick=1` — vẫn hover nhưng không phát click.
    pub const IGNORE_CLICK: Self = Self(1 << 8);
    /// `EnableClickEmpty=1` — cửa sổ nhận click ở vùng trống.
    pub const CLICK_EMPTY: Self = Self(1 << 9);
    /// Widget cắt nội dung con (scroll panel, list, rich-text).
    pub const CLIPS_CHILDREN: Self = Self(1 << 10);
    /// Lớp điều khiển có tương tác (nút, ô nhập, thanh cuộn…).
    pub const INTERACTIVE: Self = Self(1 << 11);
    /// Nút kiểu `CheckBox` đang ở trạng thái **đã chọn** (Task-10-06).
    ///
    /// Lưu ở cờ chứ không ở `state` vì `state` còn mã hoá Hover/Pressed; "đã chọn"
    /// là thuộc tính bền, tồn tại song song với trạng thái chuột.
    pub const CHECKED: Self = Self(1 << 12);
    /// Section thuần dữ liệu (không có `._WndType`, không có đồ hoạ/kích thước/text),
    /// chỉ dùng cho cấu hình Lua/C++ và không tham gia layout/render (Task-10-13 B8).
    pub const DATA_SECTION: Self = Self(1 << 13);

    /// Cờ rỗng.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Giá trị bit.
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Có chứa **tất cả** cờ trong `other` hay không.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Có giao với `other` hay không.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Bật cờ.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Tắt cờ.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Đặt/bỏ cờ theo `enabled`.
    pub fn set(&mut self, other: Self, enabled: bool) {
        if enabled {
            self.insert(other);
        } else {
            self.remove(other);
        }
    }

    /// Hợp hai tập cờ.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for WidgetFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for WidgetFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Trạng thái hiển thị/tương tác của widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidgetState {
    /// Bình thường.
    #[default]
    Normal,
    /// Chuột đang trên widget.
    Hover,
    /// Chuột đang giữ trên widget.
    Pressed,
    /// Đã chọn (dùng cho `CheckBox` — Task-10-06).
    Checked,
    /// Bị vô hiệu (dùng cho hiển thị — `DisableFrame`).
    Disabled,
}

/// Một widget trong cây giao diện.
///
/// Liên kết cha–con dùng **danh sách liên kết** (`first_child`/`next_sibling`) để
/// duyệt không cấp phát bộ nhớ và cho phép chèn/xoá O(1) — quan trọng cho hit-test
/// và cho thao tác kéo thả về sau.
#[derive(Debug, Clone)]
pub struct Widget {
    /// Định danh (do arena gán).
    pub id: WidgetId,
    /// Tên section trong file layout (`BtnClose`, `Main`…).
    pub name: Arc<str>,
    /// Lớp điều khiển.
    pub class: WndClass,
    /// Chỉ số section gốc trong `LayoutDoc` (đối chiếu ngược).
    pub section_index: usize,

    /// Widget cha (`None` nếu là cửa sổ gốc).
    pub parent: Option<WidgetId>,
    /// Con đầu tiên theo thứ tự khai báo (thấp nhất z-order).
    pub first_child: Option<WidgetId>,
    /// Con cuối cùng (cao nhất z-order).
    pub last_child: Option<WidgetId>,
    /// Anh em kế tiếp.
    pub next_sibling: Option<WidgetId>,
    /// Anh em trước đó.
    pub prev_sibling: Option<WidgetId>,

    /// Toạ độ tương đối so với cha (từ `Left`/`Top`/`Width`/`Height`).
    pub local: RectI,
    /// Toạ độ tuyệt đối trên màn hình (cache, tính bởi `UiTree::reflow`).
    pub absolute: RectI,
    /// Vùng cắt hiệu lực dành cho widget này (cache).
    pub clip: RectI,

    /// Cờ hành vi.
    pub flags: WidgetFlags,
    /// Trạng thái hiển thị/tương tác.
    pub state: WidgetState,
    /// Thuộc tính layout (đã áp `._prototype`).
    pub props: PropertyBag,
    pub(crate) resolution_variants: [Option<PropertyBag>; 3],
    pub(crate) active_resolution_variant: Option<usize>,
    /// Kích thước mong muốn đo được từ Measure Pass (W, H).
    pub desired_size: (i32, i32),
}

impl Widget {
    /// Tạo widget mới (arena sẽ gán `id` khi chèn).
    pub fn new(
        name: impl Into<Arc<str>>,
        class: WndClass,
        section_index: usize,
        local: RectI,
        props: PropertyBag,
    ) -> Self {
        Self {
            id: WidgetId {
                index: u32::MAX,
                generation: 0,
            },
            name: name.into(),
            class,
            section_index,
            parent: None,
            first_child: None,
            last_child: None,
            next_sibling: None,
            prev_sibling: None,
            local,
            absolute: local,
            clip: RectI::default(),
            flags: WidgetFlags::empty(),
            state: WidgetState::Normal,
            desired_size: (local.width, local.height),
            props,
            resolution_variants: [None, None, None],
            active_resolution_variant: None,
        }
    }

    /// Resolution variant property bag for `slot` (`0` = `_01`, `1` = `_02`, `2` = `_03`).
    pub fn resolution_variant_props(&self, slot: usize) -> Option<&PropertyBag> {
        self.resolution_variants.get(slot)?.as_ref()
    }

    pub(crate) fn resolution_variant(&self) -> Option<&PropertyBag> {
        self.resolution_variants[self.active_resolution_variant?].as_ref()
    }

    pub(crate) fn image_path(&self) -> Option<&[u8]> {
        self.resolution_variant()
            .and_then(|variant| variant.get_bytes("Image"))
            .or_else(|| self.props.get_bytes("Image"))
    }

    /// Widget có bị ẩn cùng cây con hay không (`Hide`/`DummyWnd`).
    pub fn is_hidden(&self) -> bool {
        self.flags
            .intersects(WidgetFlags::HIDDEN | WidgetFlags::DUMMY)
    }

    /// Widget có phải lớp tương tác (nút/ô nhập/thanh cuộn…) hay không.
    pub fn is_interactive(&self) -> bool {
        self.flags.contains(WidgetFlags::INTERACTIVE)
    }

    /// Đọc số nguyên trong thuộc tính (tiện dụng).
    pub fn prop_i32(&self, key: &str) -> Option<i32> {
        self.props.get_i32(key)
    }

    /// Đọc boolean trong thuộc tính.
    pub fn prop_bool(&self, key: &str) -> Option<bool> {
        self.props.get_bool(key)
    }
}

#[derive(Debug)]
struct Slot {
    generation: u32,
    widget: Option<Widget>,
}

/// Bể chứa widget theo slot + thế hệ.
#[derive(Debug, Default)]
pub struct WidgetArena {
    slots: Vec<Slot>,
    free: Vec<u32>,
    len: usize,
}

impl WidgetArena {
    /// Tạo arena rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Số widget đang sống.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Không có widget nào.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Tổng số slot đã từng cấp phát (kể cả slot rảnh).
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Chèn widget, gán `id` và trả về định danh.
    pub fn insert(&mut self, mut widget: Widget) -> WidgetId {
        let id = if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            let id = WidgetId {
                index,
                generation: slot.generation,
            };
            widget.id = id;
            slot.widget = Some(widget);
            id
        } else {
            let index = self.slots.len() as u32;
            let id = WidgetId {
                index,
                generation: 0,
            };
            widget.id = id;
            self.slots.push(Slot {
                generation: 0,
                widget: Some(widget),
            });
            id
        };
        self.len += 1;
        id
    }

    /// Lấy widget theo định danh (kiểm tra thế hệ).
    pub fn get(&self, id: WidgetId) -> Option<&Widget> {
        let slot = self.slots.get(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.widget.as_ref()
    }

    /// Lấy widget có thể sửa.
    pub fn get_mut(&mut self, id: WidgetId) -> Option<&mut Widget> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.widget.as_mut()
    }

    /// Xoá widget (không xoá cây con — `UiTree::remove_subtree` lo việc đó).
    pub fn remove(&mut self, id: WidgetId) -> Option<Widget> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        let widget = slot.widget.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(id.index);
        self.len -= 1;
        Some(widget)
    }

    /// Widget có tồn tại và đúng thế hệ hay không.
    pub fn contains(&self, id: WidgetId) -> bool {
        self.get(id).is_some()
    }

    /// Duyệt toàn bộ widget đang sống.
    pub fn iter(&self) -> impl Iterator<Item = &Widget> {
        self.slots.iter().filter_map(|slot| slot.widget.as_ref())
    }

    /// Duyệt toàn bộ widget có thể sửa.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Widget> {
        self.slots
            .iter_mut()
            .filter_map(|slot| slot.widget.as_mut())
    }

    /// Xoá toàn bộ widget.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.free.clear();
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(name: &str) -> Widget {
        Widget::new(
            name,
            WndClass::WndWindow,
            0,
            RectI::new(0, 0, 10, 10),
            PropertyBag::new(),
        )
    }

    #[test]
    fn generation_prevents_use_after_free() {
        let mut arena = WidgetArena::new();
        let id = arena.insert(widget("A"));
        assert!(arena.contains(id));
        let removed = arena.remove(id).expect("phải xoá được");
        assert_eq!(removed.name.as_ref(), "A");
        assert!(!arena.contains(id), "id cũ phải không còn hợp lệ");

        let new_id = arena.insert(widget("B"));
        assert_eq!(new_id.index(), id.index(), "slot được tái sử dụng");
        assert_ne!(new_id.generation(), id.generation());
        assert!(
            arena.get(id).is_none(),
            "id cũ không được trỏ sang widget mới"
        );
        assert_eq!(arena.get(new_id).unwrap().name.as_ref(), "B");
    }

    #[test]
    fn insert_remove_cycles_keep_len_consistent() {
        let mut arena = WidgetArena::new();
        let mut ids = Vec::new();
        for index in 0..3 {
            ids.push(arena.insert(widget(&format!("W{index}"))));
        }
        assert_eq!(arena.len(), 3);
        assert_eq!(arena.iter().count(), 3);
        arena.remove(ids[1]);
        assert_eq!(arena.len(), 2);
        assert_eq!(arena.iter().count(), 2);
        arena.clear();
        assert_eq!(arena.len(), 0);
        assert!(!arena.contains(ids[0]));
    }

    #[test]
    fn flags_are_const_and_composable() {
        let mut flags = WidgetFlags::HIDDEN | WidgetFlags::MOVEABLE;
        assert!(flags.contains(WidgetFlags::HIDDEN));
        assert!(flags.contains(WidgetFlags::HIDDEN | WidgetFlags::MOVEABLE));
        assert!(!flags.contains(WidgetFlags::DISABLED));
        flags.set(WidgetFlags::DISABLED, true);
        assert!(flags.contains(WidgetFlags::DISABLED));
        flags.remove(WidgetFlags::HIDDEN);
        assert!(!flags.intersects(WidgetFlags::HIDDEN));
    }
}
