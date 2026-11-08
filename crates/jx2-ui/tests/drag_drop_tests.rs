//! Kiểm thử Task-10-09: lưới ô, kéo–thả, trang, ghép mảnh trên dữ liệu thật.

mod common;

use common::{open_ui_pak, tree_from};
use jx2_ui::load_all_layouts_from_pak;
use jx2_ui::widgets::jigsaw::{jigsaw_spec, parse_segment};
use jx2_ui::widgets::object_matrix::{matrix_cells, matrix_spec, MatrixGeometry};
use jx2_ui::widgets::page_set::PageSetModel;
use jx2_ui::{
    DragIcon, DragManager, DragPhase, DropResult, DropTarget, PointI, RectI, SlotRef, UiAction,
    UiTree, WidgetId,
};

fn matrix_tree(h: i32, v: i32, w: i32, ht: i32, border: i32) -> UiTree {
    let ini = format!(
        "[Main]\nWidth={w}\nHeight={ht}\n\
         [M]\n._WndType=WndObjectMatrix\n._Parent=Main\nLeft=0\nTop=0\nWidth={w}\nHeight={ht}\n\
         HUnits={h}\nVUnits={v}\nUnitBorder={border}\nHaveBgColor=200,200,200\nMoveable=1\n"
    );
    tree_from(&ini)
}

#[test]
fn slot_at_table_on_real_shapes() {
    // 5 tổ hợp như AC-2, dùng đúng tỉ lệ ô phổ biến trong dữ liệu (3 px).
    let cases = [
        (1, 16, 48, 320, 3),
        (5, 12, 250, 300, 3),
        (6, 4, 180, 120, 3),
        (12, 4, 400, 140, 2),
        (4, 3, 160, 120, 0),
    ];
    for (hu, vu, w, h, border) in cases {
        let tree = matrix_tree(hu, vu, w, h, border);
        let id = tree.find("M").unwrap();
        let widget = tree.widget(id).unwrap();
        let spec = matrix_spec(widget).unwrap();
        let geometry = MatrixGeometry::new(widget.absolute, &spec).unwrap();
        assert_eq!(geometry.slot_count(), (hu * vu) as usize);

        // Góc và tâm từng ô phải round-trip.
        for row in 0..vu as u16 {
            for col in 0..hu as u16 {
                let rect = geometry.slot_rect(col, row).unwrap();
                let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
                assert_eq!(
                    geometry.slot_at(center),
                    Some((col, row)),
                    "{hu}×{vu} border={border} ô ({col},{row})"
                );
            }
        }
        // Biên ngoài ⇒ None.
        assert_eq!(geometry.slot_at(PointI::new(-1, 0)), None);
        assert_eq!(geometry.slot_at(PointI::new(w, 0)), None);
        assert_eq!(geometry.slot_at(PointI::new(0, h)), None);
    }
}

#[test]
fn real_matrices_and_boxes_are_consistent() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut matrices = 0usize;
    let mut with_geometry = 0usize;
    let mut boxes = 0usize;
    let mut room = 0usize;

    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        tree.set_local_rect(root, RectI::new(0, 0, 800, 600));
        tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

        for widget in tree.arena().iter() {
            if let Some(spec) = matrix_spec(widget) {
                if matches!(widget.class, jx2_ui::layout::WndClass::WndRoomMatrix) {
                    room += 1;
                } else {
                    matrices += 1;
                }
                if let Some(geometry) = MatrixGeometry::new(widget.absolute, &spec) {
                    with_geometry += 1;
                    assert!(geometry.slot_count() > 0);
                    let cells = matrix_cells(&geometry);
                    assert_eq!(cells.len(), geometry.slot_count());
                }
            }
            if matches!(widget.class, jx2_ui::layout::WndClass::WndObjectBox) {
                boxes += 1;
            }
        }
    }
    println!(
        "ObjectMatrix {matrices} (hình học hợp lệ {with_geometry}), RoomMatrix {room}, ObjectBox {boxes}"
    );
    assert_eq!(matrices, 18, "dữ liệu thật có 18 WndObjectMatrix");
    assert_eq!(room, 1, "1 WndRoomMatrix");
    assert_eq!(boxes, 82, "82 WndObjectBox");
    assert!(
        with_geometry >= 17,
        "hầu hết matrix phải dựng được hình học"
    );
}

#[test]
fn drag_drop_full_lifecycle() {
    let id = WidgetId::new(1, 0);
    let source = SlotRef::new(id, 0, 0);
    let target_slot = SlotRef::new(id, 2, 1);

    struct Grid {
        slot: Option<SlotRef>,
        drops: usize,
    }
    impl DropTarget for Grid {
        fn hit_slot(&self, _point: PointI) -> Option<SlotRef> {
            self.slot
        }
        fn can_accept(&self, source: &SlotRef, slot: &SlotRef) -> bool {
            source.matrix == slot.matrix && slot.col != source.col
        }
        fn on_drop(&mut self, _source: &SlotRef, _slot: &SlotRef) -> DropResult {
            self.drops += 1;
            DropResult::Swapped
        }
    }

    // 1. armed, dưới ngưỡng ⇒ click (None).
    let mut drag = DragManager::default();
    drag.begin(
        source,
        PointI::new(10, 10),
        DragIcon::new("i.spr", (16, 16)),
    );
    assert!(matches!(drag.phase(), DragPhase::Armed { .. }));
    drag.update(PointI::new(12, 12));
    assert_eq!(drag.release(None), None);

    // 2. vượt ngưỡng ⇒ dragging, thả đúng ⇒ Swapped.
    drag.begin(
        source,
        PointI::new(10, 10),
        DragIcon::new("i.spr", (16, 16)),
    );
    assert!(drag.update(PointI::new(16, 10)));
    drag.set_hover(Some(target_slot));
    let mut grid = Grid {
        slot: Some(target_slot),
        drops: 0,
    };
    assert_eq!(drag.release(Some(&mut grid)), Some(DropResult::Swapped));
    assert_eq!(grid.drops, 1);

    // 3. thả ngoài ⇒ Cancelled, không đổi dữ liệu.
    drag.begin(
        source,
        PointI::new(10, 10),
        DragIcon::new("i.spr", (16, 16)),
    );
    drag.update(PointI::new(40, 40));
    let mut grid2 = Grid {
        slot: None,
        drops: 0,
    };
    assert_eq!(drag.release(Some(&mut grid2)), Some(DropResult::Cancelled));
    assert_eq!(grid2.drops, 0);

    // 4. Esc huỷ giữa chừng.
    drag.begin(
        source,
        PointI::new(10, 10),
        DragIcon::new("i.spr", (16, 16)),
    );
    drag.update(PointI::new(40, 40));
    assert!(drag.cancel());
    assert_eq!(drag.release(None), None);
}

#[test]
fn page_set_switches_three_times() {
    let mut set = PageSetModel::new();
    set.add_page(100);
    set.add_page(200);
    let mut events = 0;
    for (index, expected) in [(1usize, 1usize), (0, 0), (1, 1)] {
        if let Some(UiAction::PageChanged(page)) = set.activate(index) {
            assert_eq!(page, expected);
            events += 1;
        }
    }
    assert_eq!(events, 3);
    assert_eq!(set.active_page(), Some(200));
    assert_eq!(set.activate(1), None, "bấm lại tab đang chọn không phát");
}

#[test]
fn jigsaw_real_segments_are_valid() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut jigsaws = 0usize;
    let mut with_segment = 0usize;
    let mut sample = None;

    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = jigsaw_spec(widget) else {
                continue;
            };
            jigsaws += 1;
            if let Some(segment) = spec.segment {
                with_segment += 1;
                assert!(segment.width > 0 && segment.height > 0);
                if sample.is_none() {
                    sample = Some((doc.hash, widget.name.to_string(), segment));
                }
            }
        }
    }
    println!("Jigsaw*: {jigsaws}, có Segment: {with_segment}, mẫu: {sample:?}");
    assert!(jigsaws >= 21, "21/24 Jigsaw có Image (đo {jigsaws})");
    assert!(with_segment > 0);
    if let Some((_, _, segment)) = sample {
        let uv = jx2_ui::widgets::jigsaw::JigsawSpec {
            key: jx2_ui::SpriteKey::new(1, 0),
            segment: Some(segment),
            anchor: (0, 0),
            stretch: false,
            image: "x".into(),
        }
        .segment_uv(1024, 768)
        .unwrap();
        assert!(uv[0] >= 0.0 && uv[2] <= 1.0);
        assert!(uv[1] >= 0.0 && uv[3] <= 1.0);
    }
    assert_eq!(
        parse_segment("10,10,525,351"),
        Some(RectI::new(10, 10, 525, 351))
    );
}

#[test]
fn matrix_cells_draw_into_list() {
    let tree = matrix_tree(4, 3, 160, 120, 3);
    let id = tree.find("M").unwrap();
    let widget = tree.widget(id).unwrap();
    let spec = matrix_spec(widget).unwrap();
    let geometry = MatrixGeometry::new(widget.absolute, &spec).unwrap();
    let cells = matrix_cells(&geometry);

    let mut list = jx2_ui::build_draw_list(&tree);
    let before = list.len();
    jx2_ui::render::append_matrix_cells(
        &mut list,
        id,
        &cells,
        spec.background,
        [0, 0, 0, 255],
        widget.clip,
    );
    assert!(list.len() > before);
    assert_eq!(list.len() - before, cells.len() * 5, "1 nền + 4 viền mỗi ô");
}
