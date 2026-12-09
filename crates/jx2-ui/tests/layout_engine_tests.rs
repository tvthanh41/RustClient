//! Kiểm thử layout engine (`Dock`/`Stack`/`Canvas`, padding/margin, canh lề,
//! đa độ phân giải, `AutoAglin`, `FollowSize`) trên dữ liệu tổng hợp.

mod common;

use common::tree_from;
use jx2_ui::{Edges, LayoutViewport, RectI};

const VP: LayoutViewport = LayoutViewport::new(1280, 720);

fn rect_of(tree: &jx2_ui::UiTree, name: &str) -> RectI {
    let id = tree
        .find(name)
        .unwrap_or_else(|| panic!("không tìm thấy [{name}]"));
    tree.widget(id).unwrap().local
}

#[test]
fn dock_places_children_on_four_sides() {
    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\nLayOut_Type=Dock\n\
         [Top]\n._Parent=Main\nHeight=30\nLayOut_Dock=Top\n\
         [Bottom]\n._Parent=Main\nHeight=20\nLayOut_Dock=Bottom\n\
         [Left]\n._Parent=Main\nWidth=50\nLayOut_Dock=Left\n\
         [Right]\n._Parent=Main\nWidth=40\nLayOut_Dock=Right\n",
    );
    tree.apply_layout(VP);

    assert_eq!(rect_of(&tree, "Top"), RectI::new(0, 0, 200, 30));
    assert_eq!(rect_of(&tree, "Bottom"), RectI::new(0, 180, 200, 20));
    assert_eq!(rect_of(&tree, "Left"), RectI::new(0, 30, 50, 150));
    assert_eq!(rect_of(&tree, "Right"), RectI::new(160, 30, 40, 150));
}

#[test]
fn dock_last_child_fills_remaining_space() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\nLayOut_LastChildFill=1\n\
         [Header]\n._Parent=Main\nHeight=10\nLayOut_Dock=Top\n\
         [Body]\n._Parent=Main\nHeight=5\n",
    );
    tree.apply_layout(VP);
    assert_eq!(rect_of(&tree, "Header"), RectI::new(0, 0, 100, 10));
    assert_eq!(
        rect_of(&tree, "Body"),
        RectI::new(0, 10, 100, 90),
        "con cuối lấp toàn bộ phần còn lại (bỏ qua Height=5)"
    );
}

#[test]
fn dock_applies_margins_around_child() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\n\
         [A]\n._Parent=Main\nHeight=10\nLayOut_Dock=Top\nLayOut_Margin=4,2,6,8\n\
         [B]\n._Parent=Main\nHeight=10\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(4, 2, 90, 10),
        "margin L=4,T=2,R=6,B=8; Stretch co lại theo margin"
    );
    // Ô của A cao 10 + 2 + 8 = 20 ⇒ B bắt đầu ở y=20.
    assert_eq!(rect_of(&tree, "B").y, 20);
}

#[test]
fn stack_vertical_stacks_with_margins() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Stack\nLayOut_Orientation=Vertical\n\
         [A]\n._Parent=Main\nHeight=10\nLayOut_Margin=0,0,0,5\n\
         [B]\n._Parent=Main\nHeight=20\nLayOut_Margin=0,3,0,0\n\
         [C]\n._Parent=Main\nHeight=10\n",
    );
    tree.apply_layout(VP);
    assert_eq!(rect_of(&tree, "A"), RectI::new(0, 0, 100, 10));
    assert_eq!(rect_of(&tree, "B"), RectI::new(0, 18, 100, 20));
    assert_eq!(rect_of(&tree, "C"), RectI::new(0, 38, 100, 10));
    // Khoảng trống giữa A và B = margin dưới của A + margin trên của B = 5 + 3.
    assert_eq!(rect_of(&tree, "B").y - rect_of(&tree, "A").bottom(), 8);
}

#[test]
fn stack_horizontal_uses_vertical_alignment_on_cross_axis() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=60\nLayOut_Type=Stack\nLayOut_Orientation=Horizontal\nLayOut_VAlignment=Center\n\
         [A]\n._Parent=Main\nWidth=20\nHeight=10\n\
         [B]\n._Parent=Main\nWidth=30\nHeight=40\n",
    );
    tree.apply_layout(VP);
    assert_eq!(rect_of(&tree, "A"), RectI::new(0, 25, 20, 10));
    assert_eq!(rect_of(&tree, "B"), RectI::new(20, 10, 30, 40));
}

#[test]
fn stack_vertical_default_stretch_widens_children() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Stack\n\
         [A]\n._Parent=Main\nWidth=30\nHeight=10\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(0, 0, 100, 10),
        "canh lề trục phụ mặc định = Stretch"
    );
}

#[test]
fn canvas_applies_padding_and_margin() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Canvas\nLayOut_Padding=30,30,30,5\n\
         [A]\n._Parent=Main\nLeft=5\nTop=7\nWidth=10\nHeight=10\nLayOut_Margin=2,3,0,0\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(37, 40, 10, 10),
        "gốc padding (30,30) + Left/Top (5,7) + margin (2,3)"
    );
}

#[test]
fn canvas_explicit_alignment_moves_child() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Canvas\n\
         [A]\n._Parent=Main\nLeft=0\nTop=0\nWidth=10\nHeight=10\nLayOut_HAlignment=Right\nLayOut_VAlignment=Bottom\n",
    );
    tree.apply_layout(VP);
    assert_eq!(rect_of(&tree, "A"), RectI::new(90, 90, 10, 10));
}

#[test]
fn padding_order_is_left_top_right_bottom() {
    // Giả thuyết U9 (Thickness kiểu WPF). Nếu sau này đối soát ảnh chứng minh
    // thứ tự khác, chỉ cần sửa `Edges::from_csv` + test này.
    let edges = Edges::from_csv(&[30, 30, 30, 5]);
    assert_eq!(
        edges,
        Edges {
            left: 30,
            top: 30,
            right: 30,
            bottom: 5
        }
    );

    let mut tree = tree_from(
        "[Main]\nWidth=200\nHeight=200\nLayOut_Type=Dock\nLayOut_LastChildFill=1\nLayOut_Padding=30,30,30,5\n\
         [Body]\n._Parent=Main\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "Body"),
        RectI::new(30, 30, 140, 165),
        "padding L=30,T=30,R=30,B=5 ⇒ vùng nội dung 140x165"
    );
}

#[test]
fn container_alignment_is_inherited_by_children() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\nLayOut_HAlignment=Center\n\
         [A]\n._Parent=Main\nWidth=20\nHeight=10\nLayOut_Dock=Top\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(40, 0, 20, 10),
        "con không khai báo HAlignment ⇒ dùng Center của cha"
    );
}

#[test]
fn dock_ignores_child_left_top() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\n\
         [A]\n._Parent=Main\nLeft=70\nTop=8\nHeight=10\nLayOut_Dock=Top\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(0, 0, 100, 10),
        "Dock bỏ qua Left/Top của con"
    );
}

#[test]
fn absolute_mode_keeps_ini_coordinates_even_with_use_layout() {
    // Đo trên dữ liệu thật: 45 section có UseLayout=1 nhưng KHÔNG có LayOut_Type.
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nUseLayout=1\nLayOut_Padding=10,10,10,10\n\
         [A]\n._Parent=Main\nLeft=7\nTop=9\nWidth=10\nHeight=10\n",
    );
    let report = tree.apply_layout(VP);
    assert_eq!(rect_of(&tree, "A"), RectI::new(7, 9, 10, 10));
    assert_eq!(report.containers, 0, "UseLayout một mình không bật engine");
}

#[test]
fn resolution_overrides_pick_nearest_set() {
    let ini = "[Main]\nWidth=100\nHeight=100\n\
         [A]\n._Parent=Main\n\
         Left=1\nTop=2\n\
         Left_1024=11\nTop_1024=12\n\
         Left_1280=21\nTop_1280=22\n\
         Left_1920=31\nTop_1920=32\n";

    for (width, expected) in [
        (1000, RectI::new(11, 12, 0, 0)),
        (1024, RectI::new(11, 12, 0, 0)),
        (1200, RectI::new(11, 12, 0, 0)),
        (1280, RectI::new(21, 22, 0, 0)),
        (1600, RectI::new(21, 22, 0, 0)),
        (1920, RectI::new(31, 32, 0, 0)),
        (2560, RectI::new(31, 32, 0, 0)),
    ] {
        let mut tree = tree_from(ini);
        let report = tree.apply_layout(LayoutViewport::new(width, 720));
        let got = rect_of(&tree, "A");
        assert_eq!(
            (got.x, got.y),
            (expected.x, expected.y),
            "viewport {width}px"
        );
        assert_eq!(report.resolution_overrides, 1, "chỉ widget A bị ghi đè");
    }
}

#[test]
fn resolution_override_falls_back_to_smallest_above() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [A]\n._Parent=Main\nLeft=1\nTop=2\nLeft_1280=21\nTop_1280=22\n",
    );
    tree.apply_layout(LayoutViewport::new(1024, 720));
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(21, 22, 0, 0),
        "không có mốc ≤ 1024 ⇒ dùng mốc nhỏ nhất lớn hơn"
    );
}

#[test]
fn auto_align_applies_legacy_axis_math_against_the_viewport() {
    let mut ini = String::from("[Main]\nWidth=200\nHeight=100\n");
    for (name, left, top, kind) in [
        ("Fixed", 10, 20, 0),
        ("Right", 10, 20, 1),
        ("Scaled", 100, 50, 2),
        ("Centered", 10, 20, 3),
    ] {
        ini += &format!(
            "[{name}]\n._Parent=Main\nLeft={left}\nTop={top}\nWidth=50\nHeight=20\nAutoAglin=1\nXAglinType={kind}\nYAglinType={kind}\n"
        );
    }
    let mut tree = tree_from(&ini);
    tree.apply_layout(VP);
    for (name, x, y) in [
        ("Fixed", 10, 20),
        ("Right", 490, 140),
        ("Scaled", 175, 62),
        ("Centered", 250, 80),
    ] {
        assert_eq!(rect_of(&tree, name), RectI::new(x, y, 50, 20), "{name}");
    }
}

#[test]
fn auto_align_reanchors_roots_from_authored_position_on_every_resize() {
    let mut bar = tree_from(
        "[Main]\nLeft=649\nTop=554\nWidth=150\nHeight=44\nAutoAglin=1\nXAglinType=1\nYAglinType=1\n",
    );
    let mut scaled = tree_from("[Main]\nLeft=100\nTop=50\nWidth=50\nHeight=20\nAutoAglin=1\n");
    for (w, h, scaled_at) in [
        (800, 600, (100, 50)),
        (1024, 768, (135, 66)),
        (1280, 960, (175, 86)),
        (1920, 1080, (275, 98)),
        (2560, 1440, (375, 134)),
        (800, 600, (100, 50)),
    ] {
        bar.apply_layout(LayoutViewport::new(w, h));
        scaled.apply_layout(LayoutViewport::new(w, h));
        let (b, s) = (rect_of(&bar, "Main"), rect_of(&scaled, "Main"));
        assert_eq!(
            ((b.x, b.y), (s.x, s.y)),
            ((649 + w - 800, 554 + h - 600), scaled_at),
            "{w}x{h}"
        );
    }
}

#[test]
fn auto_align_is_ignored_inside_layout_container() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\n\
         [A]\n._Parent=Main\nWidth=50\nHeight=10\nLayOut_Dock=Top\nAutoAglin=1\nXAglinType=1\n",
    );
    tree.apply_layout(VP);
    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(0, 0, 100, 10),
        "trong container, engine quyết định vị trí; AutoAglin không ghi đè"
    );
}

#[test]
fn follow_size_scales_child_when_parent_resizes() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=100\n\
         [A]\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=50\nFollowSize=1,1\n",
    );
    tree.apply_layout(VP);
    // Đổi kích thước cửa sổ (giả lập resize) rồi layout lại.
    let main = tree.find("Main").unwrap();
    tree.set_local_rect(main, RectI::new(0, 0, 200, 150));
    tree.apply_layout(VP);

    assert_eq!(
        rect_of(&tree, "A"),
        RectI::new(10, 10, 100, 75),
        "tỉ lệ 2x/1.5x theo cha"
    );
}

#[test]
fn geometry_is_recomputed_after_layout() {
    let mut tree = tree_from(
        "[Main]\nLeft=100\nTop=50\nWidth=200\nHeight=100\nLayOut_Type=Dock\n\
         [A]\n._Parent=Main\nHeight=20\nLayOut_Dock=Top\n",
    );
    tree.apply_layout(VP);
    let main = tree.find("Main").unwrap();
    let a = tree.find("A").unwrap();
    assert_eq!(
        tree.widget(a).unwrap().absolute,
        RectI::new(100, 50, 200, 20),
        "toạ độ tuyệt đối = cửa sổ + vị trí tương đối sau layout"
    );
    assert_eq!(
        tree.widget(main).unwrap().absolute,
        RectI::new(100, 50, 200, 100)
    );
}

#[test]
fn report_counts_nodes_and_containers() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\nLayOut_Type=Dock\n\
         [A]\n._Parent=Main\nLayOut_Type=Stack\n\
         [A1]\n._Parent=A\n\
         [B]\n._Parent=Main\n",
    );
    let report = tree.apply_layout(LayoutViewport::new(1024, 768));
    assert_eq!(report.nodes, 4);
    assert_eq!(report.containers, 2, "Main + A có LayOut_Type");
    assert_eq!(report.viewport, LayoutViewport::new(1024, 768));
    assert_eq!(tree.last_viewport(), Some(LayoutViewport::new(1024, 768)));
}

#[test]
fn edges_from_csv_handles_one_to_four_values() {
    assert_eq!(
        Edges::from_csv(&[5]),
        Edges {
            left: 5,
            top: 5,
            right: 5,
            bottom: 5
        }
    );
    assert_eq!(
        Edges::from_csv(&[10, 2]),
        Edges {
            left: 10,
            top: 2,
            right: 10,
            bottom: 2
        }
    );
    assert_eq!(
        Edges::from_csv(&[10, 2, 4]),
        Edges {
            left: 10,
            top: 2,
            right: 10,
            bottom: 4
        }
    );
    assert_eq!(Edges::from_csv(&[]), Edges::ZERO);
}
