//! Kiểm chứng `hit_test` **không cấp phát bộ nhớ** (AC-8 của Task-10-02).
//!
//! Test này nằm ở tệp riêng để bộ đếm allocation toàn cục không bị các test khác
//! chạy song song làm nhiễu (mỗi tệp test là một tiến trình riêng).

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use jx2_ui::widgets::image::moving_image_spec;
use jx2_ui::{parse_layout, PointI, UiTree};

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// AN TOÀN: chỉ đếm rồi uỷ quyền cho allocator hệ thống, không thay đổi ngữ nghĩa.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn big_tree() -> UiTree {
    // Cửa sổ 1000x1000 với lưới 12x12 ô 60x60 (144 widget) để hit-test phải duyệt.
    let mut ini = String::from("[Main]\nLeft=0\nTop=0\nWidth=1000\nHeight=1000\n");
    for row in 0..12 {
        for col in 0..12 {
            ini.push_str(&format!(
                "[Cell_{row}_{col}]\n._WndType=WndImage\n._Parent=Main\nLeft={}\nTop={}\nWidth=60\nHeight=60\n",
                col * 80,
                row * 80
            ));
        }
    }
    UiTree::from_layout(&parse_layout(ini.as_bytes(), 0x1234_5678))
}

#[test]
fn hit_test_never_allocates() {
    let tree = big_tree();
    assert!(tree.len() > 100);

    // Khởi động (warmup) trước khi đo.
    let _ = tree.hit_test(PointI::new(1, 1));

    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let mut hits = 0usize;
    for index in 0..20_000i64 {
        let point = PointI::new((index % 1000) as i32, ((index * 7) % 1000) as i32);
        if tree.hit_test(point).is_some() {
            hits += 1;
        }
    }
    let allocated = ALLOCATIONS.load(Ordering::Relaxed) - before;
    std::hint::black_box(hits);

    assert_eq!(
        allocated, 0,
        "hit_test phải zero-allocation (đo được {allocated} lần cấp phát)"
    );

    // Hot-path UI lookups (PropertyBag::get, moving_image_spec on static widgets, UiTree::find)
    // must also perform zero heap allocations.
    let sample_id = tree.find("Cell_5_5").expect("Cell_5_5 must exist");
    let sample_widget = tree.widget(sample_id).expect("sample widget");
    let before_lookups = ALLOCATIONS.load(Ordering::Relaxed);
    let mut found = 0usize;
    for _ in 0..5_000 {
        if sample_widget.props.get("WIDTH").is_some() {
            found += 1;
        }
        if sample_widget.props.get("Height").is_some() {
            found += 1;
        }
        if sample_widget.props.get("MissingProp").is_none() {
            found += 1;
        }
        if moving_image_spec(sample_widget).is_none() {
            found += 1;
        }
        if tree.find("CELL_11_11").is_some() {
            found += 1;
        }
        if tree.find("missing_widget").is_none() {
            found += 1;
        }
    }
    let lookup_allocated = ALLOCATIONS.load(Ordering::Relaxed) - before_lookups;
    std::hint::black_box(found);
    assert_eq!(
        lookup_allocated, 0,
        "PropertyBag::get / moving_image_spec / UiTree::find must be zero-allocation (measured {lookup_allocated})"
    );
}
