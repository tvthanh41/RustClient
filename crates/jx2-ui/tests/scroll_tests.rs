//! Kiểm thử cuộn & danh sách (Task-10-08) trên công thức + dữ liệu thật.

mod common;

use common::{open_ui_pak, tree_from};
use jx2_ui::render::build_draw_list;
use jx2_ui::widgets::list::{list_spec, ListModel, ListSpec};
use jx2_ui::widgets::scroll::{
    scroll_bar_spec, scroll_panel_spec, scroll_target_for, ScrollAxis, ScrollModel,
    DEFAULT_WHEEL_DELTA,
};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    load_all_layouts_from_pak, parse_layout, DawnUiShell, LayoutLoader, PointI, RectI, UiEvent,
    UiTree,
};

fn model(min: i32, max: i32, page: i32, slide: (i32, i32)) -> ScrollModel {
    ScrollModel::new(min, max, page, slide, ScrollAxis::Vertical)
}

#[test]
fn thumb_table_matches_hand_math() {
    // (min, max, page, slide, thumb_len, thumb_pos, pos cuối → thumb_pos cuối)
    let cases = [
        ((0, 10, 1, (0, 100)), (10, 0, 100)),
        ((0, 10, 5, (0, 100)), (50, 0, 100)),
        ((0, 20, 10, (0, 200)), (100, 0, 200)),
        ((0, 9, 1, (4, 248)), (27, 4, 249)),
        ((0, 4, 2, (0, 200)), (100, 0, 200)),
        ((0, 100, 10, (0, 200)), (20, 0, 200)),
    ];
    for ((min, max, page, slide), (len, pos, end_pos)) in cases {
        let mut scroll = model(min, max, page, slide);
        assert_eq!(scroll.thumb_len(), len, "len ({min},{max},{page})");
        assert_eq!(scroll.thumb_pos(), pos, "pos đầu");
        let max_pos = scroll.max_pos();
        scroll.set_pos(max_pos);
        let end = scroll.thumb_pos();
        assert!(
            (end - (end_pos - len)).abs() <= 1,
            "thumb phải chạm cuối rãnh: end={end}, mong đợi ≈{}",
            end_pos - len
        );
    }
}

#[test]
fn dragging_keeps_position_in_range() {
    let mut scroll = model(0, 50, 10, (0, 200));
    for delta in [-1000, -50, 0, 50, 9999] {
        let start = scroll.thumb_pos();
        scroll.drag_to(start + delta);
        assert!(
            scroll.pos >= scroll.min && scroll.pos <= scroll.max_pos(),
            "pos {} ngoài [{}, {}]",
            scroll.pos,
            scroll.min,
            scroll.max_pos()
        );
    }
}

#[test]
fn wheel_steps_and_fallback() {
    let mut scroll = model(0, 100, 10, (0, 200));
    for _ in 0..3 {
        scroll.scroll_wheel(1);
    }
    assert_eq!(scroll.pos, 3, "3 nấc × 1 đơn vị");
    scroll.scroll_wheel(-10);
    assert_eq!(scroll.pos, 0, "không âm");

    let fallback = model(0, 100, 10, (0, 200)).with_wheel_delta(0);
    assert_eq!(fallback.wheel_delta, DEFAULT_WHEEL_DELTA);
}

#[test]
fn scroll_panel_wheel_delta_from_real_data() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut panels = 0usize;
    let mut values = Vec::new();
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            if let Some(spec) = scroll_panel_spec(widget) {
                panels += 1;
                values.push(spec.wheel_delta);
                assert!(spec.wheel_delta > 0);
            }
        }
    }
    println!("WndScrollPanel: {panels}, WheelDelta {values:?}");
    assert_eq!(panels, 4, "dữ liệu thật có 4 panel");
}

#[test]
fn real_scrollbars_produce_sane_models() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut bars = 0usize;
    let mut explicit = 0usize;
    let mut composite = 0usize;
    let mut active = 0usize;
    let mut slide_fits_widget = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = scroll_bar_spec(&tree, widget.id) else {
                continue;
            };
            bars += 1;
            if matches!(widget.class, jx2_ui::WndClass::WndScrollBar) {
                explicit += 1;
            } else {
                composite += 1;
            }
            let height = widget.absolute.height.max(widget.local.height);
            if spec.slide_end <= height.max(1) {
                slide_fits_widget += 1;
            }
            let scroll = spec.model();
            if scroll.is_active() {
                active += 1;
                assert!(scroll.thumb_len() > 0);
                assert!(scroll.thumb_pos() >= spec.slide_begin.min(spec.slide_end));
                assert!(
                    scroll.thumb_range().1 <= spec.slide_begin.max(spec.slide_end) + 1,
                    "thumb không vượt rãnh: {:?} vs slide {:?}",
                    scroll.thumb_range(),
                    (spec.slide_begin, spec.slide_end)
                );
            } else {
                // Thanh không dùng được cũng không được panic.
                let _ = scroll.thumb_range();
                let _ = scroll.ratio();
            }
        }
    }
    println!(
        "thanh cuộn: {bars} (tường minh {explicit} + tổ hợp {composite}), hoạt động: {active}, \
         slide_end <= chiều cao widget: {slide_fits_widget}"
    );
    // Dữ liệu thật: 11 `WndScrollBar` tường minh + 53 thanh **tổ hợp** (control danh sách
    // tự tạo `%s_Scroll`, không khai báo `._WndType`). `bars == 11` là test khoá bug vì bỏ
    // sót 53 thanh (Task-10-14 S1).
    assert_eq!(explicit, 11, "dữ liệu thật có 11 WndScrollBar tường minh");
    assert!(
        composite >= 40,
        "phải nhận diện được >=40 thanh cuộn tổ hợp, nhận {composite}"
    );
}

#[test]
fn real_lists_have_specs() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let mut lists = 0usize;
    let mut with_columns = 0usize;
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(spec) = list_spec(widget) else {
                continue;
            };
            lists += 1;
            if !spec.column_widths.is_empty() {
                with_columns += 1;
            }
            assert!(spec.font > 0);
            assert!(spec.row_height() > 0);
        }
    }
    println!("WndList*: {lists}, có cột: {with_columns}");
    assert_eq!(lists, 15, "dữ liệu thật có 15 WndList");
}

#[test]
fn list_virtualization_is_bounded_and_fast() {
    let items: Vec<String> = (0..10_000).map(|index| format!("dòng {index}")).collect();
    let mut list = ListModel::new(ListSpec::default(), items, 120);
    list.select(9_000);

    let started = std::time::Instant::now();
    let mut total_rows = 0usize;
    for _ in 0..100 {
        let rows = list.visible_rows(RectI::new(0, 0, 200, 120));
        total_rows += rows.len();
    }
    let elapsed = started.elapsed();
    let per_frame = elapsed / 100;
    println!(
        "10.000 dòng: {} dòng/frame, {:?}/frame (100 lần: {:?})",
        total_rows / 100,
        per_frame,
        elapsed
    );
    assert!(total_rows / 100 <= list.scroll.page as usize + 1);
    assert!(
        per_frame < std::time::Duration::from_millis(1),
        "phải < 1 ms/frame: {per_frame:?}"
    );
}

#[test]
fn list_selection_and_highlight_in_draw_list() {
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\n\
         [List]\n._WndType=WndList\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=120\n\
         Font=12\nColor=200,200,200\nSelColor=255,0,0\nSelItemBgColor=0,0,255\nHighLightColor=0,255,0\n",
    );
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 300, 200));
    tree.apply_layout(jx2_ui::LayoutViewport::new(300, 200));

    let id = tree.find("List").unwrap();
    let spec = list_spec(tree.widget(id).unwrap()).unwrap();
    let mut list = ListModel::new(
        spec,
        vec!["một".to_string(), "hai".to_string(), "ba".to_string()],
        120,
    );
    list.select(1);
    list.highlight = Some(2);

    let rect = tree.widget(id).unwrap().absolute;
    let rows = list.visible_rows(rect);
    let mut draw_list = build_draw_list(&tree);
    jx2_ui::render::append_list_rows(&mut draw_list, id, &rows, 12, 0, 1, rect);

    let selected = rows.iter().find(|row| row.index == 1).unwrap();
    assert_eq!(selected.color, [255, 0, 0]);
    assert_eq!(selected.background, Some([0, 0, 255]));
    assert!(draw_list.len() > 3, "phải có thêm lệnh vẽ cho các dòng");
}

#[test]
fn scroll_thumb_is_drawn_with_solid_key() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=300\n\
         [Bar]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=80\nTop=10\nWidth=16\nHeight=200\n\
         Min=0\nMax=50\nPageSize=10\nSlideBegin=0\nSlideEnd=200\n",
    );
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 100, 300));
    tree.apply_layout(jx2_ui::LayoutViewport::new(100, 300));

    let id = tree.find("Bar").unwrap();
    let spec = scroll_bar_spec(&tree, id).unwrap();
    let mut scroll = spec.model();
    scroll.set_pos(40);

    let rect = tree.widget(id).unwrap().absolute;
    let mut draw_list = build_draw_list(&tree);
    jx2_ui::render::append_scroll_thumb(
        &mut draw_list,
        id,
        rect,
        scroll.axis,
        scroll.thumb_range(),
        [200, 200, 200, 255],
        tree.widget(id).unwrap().clip,
    );
    let quad = draw_list.quads().last().expect("phải có quad thumb");
    assert_eq!(quad.key, jx2_ui::SpriteKey::SOLID);
    assert!(quad.dst.height > 0 && quad.dst.height <= rect.height);
}

#[test]
fn scroll_target_for_auto_binds_parent_suffix_and_overlapping_sibling() {
    let mut tree = tree_from(
        "[Main]\nWidth=400\nHeight=400\n\
         [Panel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
         [PanelBar]\n._WndType=WndScrollBar\n._Parent=Panel\nLeft=180\nTop=0\nWidth=20\nHeight=200\n\
         [Items]\n._WndType=WndList\n._Parent=Main\nLeft=210\nTop=0\nWidth=150\nHeight=100\n\
         [Items_Scroll]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=370\nTop=0\nWidth=16\nHeight=100\n\
         [Tree]\n._WndType=WndScrollTreeList\n._Parent=Main\nLeft=0\nTop=220\nWidth=200\nHeight=150\n\
         [OverlayBar]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=180\nTop=220\nWidth=20\nHeight=150\n\
         [Plain]\n._WndType=WndWindow\n._Parent=Main\nLeft=250\nTop=220\nWidth=100\nHeight=100\n\
         [OrphanBar]\n._WndType=WndScrollBar\n._Parent=Plain\nLeft=80\nTop=0\nWidth=16\nHeight=100\n",
    );
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 400, 400));
    tree.apply_layout(jx2_ui::LayoutViewport::new(400, 400));

    let panel = tree.find("Panel").unwrap();
    let panel_bar = tree.find("PanelBar").unwrap();
    assert_eq!(scroll_target_for(&tree, panel_bar), Some(panel));

    let items = tree.find("Items").unwrap();
    let items_bar = tree.find("Items_Scroll").unwrap();
    assert_eq!(scroll_target_for(&tree, items_bar), Some(items));

    let tree_list = tree.find("Tree").unwrap();
    let overlay_bar = tree.find("OverlayBar").unwrap();
    assert_eq!(scroll_target_for(&tree, overlay_bar), Some(tree_list));

    let orphan_bar = tree.find("OrphanBar").unwrap();
    assert_eq!(scroll_target_for(&tree, orphan_bar), None);
}

#[test]
fn scroll_panel_wheel_uses_wheel_delta_and_auto_binds() {
    let doc = parse_layout(
        b"[Main]\nWidth=400\nHeight=300\n\
          [Panel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=10\nTop=10\nWidth=180\nHeight=200\nWheelDelta=240\n\
          [PanelBar]\n._WndType=WndScrollBar\n._Parent=Panel\nLeft=160\nTop=0\nWidth=16\nHeight=200\n\
          Min=0\nMax=20\nPageSize=5\nSlideBegin=0\nSlideEnd=100\n\
          [UnboundPanel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=210\nTop=10\nWidth=180\nHeight=200\nWheelDelta=240\n",
        0xCAFE_0001,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0xCAFE_0001));

    let (panel, bar, unbound_panel, panel_center, unbound_center) = {
        let screen = &shell.screens()[0];
        let panel = screen.tree.find("Panel").unwrap();
        let bar = screen.tree.find("PanelBar").unwrap();
        let unbound_panel = screen.tree.find("UnboundPanel").unwrap();
        assert_eq!(screen.scrolls().target_of(bar), Some(panel));
        let pr = screen.tree.widget(panel).unwrap().absolute;
        let ur = screen.tree.widget(unbound_panel).unwrap().absolute;
        (
            panel,
            bar,
            unbound_panel,
            PointI::new(pr.x + pr.width / 2, pr.y + pr.height / 2),
            PointI::new(ur.x + ur.width / 2, ur.y + ur.height / 2),
        )
    };
    let _ = bar;

    shell.handle(
        &UiEvent::Wheel {
            pos: panel_center,
            delta: -120,
        },
        0,
    );
    assert_eq!(shell.screens()[0].tree.scroll_offset(panel), (0, 2));

    shell.handle(
        &UiEvent::Wheel {
            pos: unbound_center,
            delta: -120,
        },
        1,
    );
    assert_eq!(shell.screens()[0].tree.scroll_offset(unbound_panel), (0, 2));

    shell.handle(
        &UiEvent::Wheel {
            pos: unbound_center,
            delta: 120,
        },
        2,
    );
    assert_eq!(shell.screens()[0].tree.scroll_offset(unbound_panel), (0, 0));

    shell.handle(
        &UiEvent::Wheel {
            pos: unbound_center,
            delta: 120,
        },
        3,
    );
    assert_eq!(shell.screens()[0].tree.scroll_offset(unbound_panel), (0, 0));
}
