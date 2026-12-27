//! Kiểm thử cây widget: liên kết cha–con, toạ độ tuyệt đối, clip, cờ hành vi,
//! xoá nhánh và dựng cây từ **toàn bộ dữ liệu thật**.

mod common;

use common::{open_ui_pak, tree_from};
use jx2_ui::render::SpriteDimensions;
use jx2_ui::{load_all_layouts_from_pak, PointI, RectI, SpriteKey, UiTree, WidgetFlags, WidgetId};
use std::collections::HashMap;

#[test]
fn builds_tree_and_links_children_in_file_order() {
    let tree = tree_from(
        "[Main]\n\
         ._WndType=WndWindow\n\
         Left=10\n\
         Top=20\n\
         Width=200\n\
         Height=150\n\
         [Title]\n\
         ._WndType=WndText\n\
         [Bg]\n\
         ._WndType=WndImage\n\
         [Btn]\n\
         ._WndType=WndButton\n",
    );

    let root = tree.root().expect("phải có cửa sổ gốc");
    assert_eq!(tree.roots(), &[root]);
    assert_eq!(tree.len(), 4);

    let names: Vec<&str> = tree.children(root).map(|w| w.name.as_ref()).collect();
    assert_eq!(names, vec!["Title", "Bg", "Btn"], "giữ thứ tự khai báo");

    let btn = tree.find("Btn").expect("phải tìm thấy Btn");
    assert_eq!(
        tree.widget(btn).and_then(|w| w.parent),
        Some(root),
        "con phải trỏ về cha"
    );
    assert_eq!(tree.widget(root).and_then(|w| w.last_child), Some(btn));
    assert_eq!(
        tree.children_rev(root)
            .map(|w| w.name.as_ref())
            .collect::<Vec<_>>(),
        vec!["Btn", "Bg", "Title"],
        "duyệt ngược = z-order giảm dần"
    );
}

#[test]
fn absolute_coordinates_are_parent_plus_local() {
    let tree = tree_from(
        "[Main]\n\
         Left=10\n\
         Top=20\n\
         Width=500\n\
         Height=400\n\
         [Panel]\n\
         ._Parent=Main\n\
         Left=5\n\
         Top=5\n\
         Width=200\n\
         Height=100\n\
         [Label]\n\
         ._Parent=Panel\n\
         Left=-3\n\
         Top=7\n\
         Width=50\n\
         Height=20\n",
    );

    let main = tree.find("Main").unwrap();
    let panel = tree.find("Panel").unwrap();
    let label = tree.find("Label").unwrap();

    assert_eq!(
        tree.widget(main).unwrap().absolute,
        RectI::new(10, 20, 500, 400)
    );
    assert_eq!(
        tree.widget(panel).unwrap().absolute,
        RectI::new(15, 25, 200, 100)
    );
    assert_eq!(
        tree.widget(label).unwrap().absolute,
        RectI::new(12, 32, 50, 20),
        "toạ độ tuyệt đối = vị trí cha + vị trí tương đối (kể cả âm)"
    );
}

#[test]
fn clip_is_inherited_and_narrowed_only_by_clipping_parents() {
    let tree = tree_from(
        "[Main]\n\
         Left=0\n\
         Top=0\n\
         Width=100\n\
         Height=100\n\
         [Scroller]\n\
         ._WndType=WndScrollPanel\n\
         ._Parent=Main\n\
         Left=10\n\
         Top=10\n\
         Width=50\n\
         Height=50\n\
         [Inside]\n\
         ._WndType=WndImage\n\
         ._Parent=Scroller\n\
         Left=5\n\
         Top=5\n\
         Width=100\n\
         Height=100\n\
         [Decor]\n\
         ._WndType=WndImage\n\
         ._Parent=Main\n\
         Left=-13\n\
         Top=-13\n\
         Width=30\n\
         Height=30\n",
    );

    let main = tree.find("Main").unwrap();
    let inside = tree.find("Inside").unwrap();
    let decor = tree.find("Decor").unwrap();

    assert_eq!(
        tree.widget(main).unwrap().clip,
        RectI::UNBOUNDED,
        "gốc không có CLIPS_CHILDREN ⇒ không cắt con (trang trí Left=-13 phải tràn được)"
    );
    // Scroll panel cắt nội dung con theo khung của nó.
    assert_eq!(
        tree.widget(inside).unwrap().clip,
        RectI::new(10, 10, 50, 50),
        "clip của con bị thu về khung scroll panel"
    );
    // Widget thường không cắt con ⇒ con giữ clip (không giới hạn) của cửa sổ, cho phép
    // trang trí tràn khung được nhìn thấy.
    assert_eq!(
        tree.widget(decor).unwrap().clip,
        RectI::UNBOUNDED,
        "trang trí có Left=-13 không bị cắt theo khung cửa sổ"
    );
}

#[test]
fn find_is_case_insensitive() {
    let tree = tree_from("[Main]\n[BtnClose]\n._Parent=Main\n");
    assert!(tree.find("main").is_some());
    assert!(tree.find("BTNCLOSE").is_some());
    assert!(tree.find("missing").is_none());
}

#[test]
fn remove_subtree_invalidates_all_ids() {
    let mut tree = tree_from(
        "[Main]\n\
         [A]\n._Parent=Main\n\
         [A1]\n._Parent=A\n\
         [A2]\n._Parent=A\n\
         [B]\n._Parent=Main\n",
    );

    let main = tree.find("Main").unwrap();
    let a = tree.find("A").unwrap();
    let a1 = tree.find("A1").unwrap();
    let b = tree.find("B").unwrap();

    let removed = tree.remove_subtree(a);
    assert_eq!(removed, 3, "A + A1 + A2");
    assert!(tree.widget(a).is_none());
    assert!(tree.widget(a1).is_none());
    assert!(tree.widget(b).is_some());
    assert_eq!(
        tree.children(main)
            .map(|w| w.name.as_ref())
            .collect::<Vec<_>>(),
        vec!["B"]
    );
    assert_eq!(tree.len(), 2);
}

#[test]
fn flags_are_derived_from_properties() {
    let tree = tree_from(
        "[Main]\n\
         Moveable=1\n\
         EnableClickEmpty=0\n\
         [Hidden]\n._Parent=Main\nHide=1\n\
         [Dummy]\n._Parent=Main\nDummyWnd=1\n\
         [Virt]\n._Parent=Main\nVirtual=1\n\
         [Pen]\n._Parent=Main\nWndType=ignored\nPenetrable=1\n\
         [Off]\n._Parent=Main\nDisable=1\n\
         [Clickless]\n._Parent=Main\nIgnoreClick=1\n\
         [FollowChild]\n._Parent=Main\nFollowMove=1,0\nFollowSize=0,1\n",
    );

    let flag = |name: &str, wanted: WidgetFlags| {
        let id = tree.find(name).unwrap_or_else(|| panic!("thiếu {name}"));
        tree.widget(id).unwrap().flags.contains(wanted)
    };

    assert!(flag("Main", WidgetFlags::MOVEABLE));
    assert!(flag("Hidden", WidgetFlags::HIDDEN));
    assert!(flag("Dummy", WidgetFlags::DUMMY));
    assert!(flag("Virt", WidgetFlags::VIRTUAL));
    assert!(flag("Pen", WidgetFlags::PENETRABLE));
    assert!(flag("Off", WidgetFlags::DISABLED));
    assert!(flag("Clickless", WidgetFlags::IGNORE_CLICK));
    assert!(flag("FollowChild", WidgetFlags::FOLLOW_MOVE));
    assert!(flag("FollowChild", WidgetFlags::FOLLOW_SIZE));
}

#[test]
fn interactive_classes_are_recognised() {
    let tree = tree_from(
        "[Main]\n\
         [Btn]\n._Parent=Main\n._WndType=WndButton\n\
         [Edit]\n._Parent=Main\n._WndType=WndEdit\n\
         [Img]\n._Parent=Main\n._WndType=WndImage\n\
         [Label]\n._Parent=Main\n._WndType=WndText\n\
         [Bar]\n._Parent=Main\n._WndType=WndScrollBar\n",
    );
    let interactive = |name: &str| {
        let id = tree.find(name).unwrap();
        tree.widget(id)
            .unwrap()
            .flags
            .contains(WidgetFlags::INTERACTIVE)
    };
    assert!(interactive("Btn"));
    assert!(interactive("Edit"));
    assert!(interactive("Bar"));
    assert!(!interactive("Img"), "ảnh không tương tác");
    assert!(!interactive("Label"), "nhãn chữ không tương tác");
    assert!(
        !interactive("Main"),
        "cửa sổ gốc không tính là control tương tác (để còn kéo được)"
    );
}

#[test]
fn zero_size_and_missing_height() {
    let tree = tree_from(
        "[Main]\nWidth=10\nHeight=10\n\
         [Zero]\n._Parent=Main\nWidth=0\nHeight=0\n\
         [Typo]\n._Parent=Main\nWidth=10\nHeigh=23\n",
    );
    let zero = tree.find("Zero").unwrap();
    let typo = tree.find("Typo").unwrap();
    assert_eq!(tree.widget(zero).unwrap().local, RectI::new(0, 0, 0, 0));
    assert_eq!(
        tree.widget(typo).unwrap().local.height,
        23,
        "chấp nhận khoá gõ sai 'Heigh' của dữ liệu thật"
    );
}

#[test]
fn set_local_rect_moves_whole_subtree() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=100\n\
         [Child]\n._Parent=Main\nLeft=10\nTop=10\nWidth=20\nHeight=20\n\
         [Grand]\n._Parent=Child\nLeft=1\nTop=2\nWidth=5\nHeight=5\n",
    );
    let main = tree.find("Main").unwrap();
    let child = tree.find("Child").unwrap();
    let grand = tree.find("Grand").unwrap();
    tree.set_local_rect(main, RectI::new(100, 200, 100, 100));
    assert_eq!(
        tree.widget(child).unwrap().absolute,
        RectI::new(110, 210, 20, 20)
    );
    assert_eq!(
        tree.widget(grand).unwrap().absolute,
        RectI::new(111, 212, 5, 5)
    );
}

#[test]
fn real_layouts_build_without_panic_and_geometry_is_consistent() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    assert!(layouts.len() >= 221);

    let mut typed_count = 0usize;
    let mut typed_widgets = 0usize;
    let mut typed_max_depth = 0usize;
    let mut checked_docs = 0usize;
    let mut roots_ok = 0usize;

    for doc in &layouts {
        let is_typed = doc.stats().typed > 0;
        if is_typed {
            typed_count += 1;
        }
        let tree = UiTree::from_layout(doc);
        if is_typed {
            typed_widgets += tree.len();
        }
        assert_eq!(tree.len(), doc.sections.len());
        assert!(!tree.roots().is_empty(), "layout phải có ít nhất 1 gốc");

        let depth = tree_depth(&tree);
        if is_typed {
            typed_max_depth = typed_max_depth.max(depth);
        }

        for root in tree.roots() {
            let widget = tree.widget(*root).unwrap();
            assert_eq!(widget.absolute, widget.local, "gốc: absolute = local");
            // Gốc **không** tự cắt theo khung cửa sổ (Task-10-11 #7.4): clip chỉ do
            // lớp có `CLIPS_CHILDREN` (scroll/list/rich-text) thu hẹp.
            if widget.flags.contains(WidgetFlags::CLIPS_CHILDREN) {
                assert_eq!(widget.clip, widget.absolute, "gốc tự cắt ⇒ clip = khung");
            } else {
                assert_eq!(widget.clip, RectI::UNBOUNDED, "gốc: clip = UNBOUNDED");
            }
            roots_ok += 1;
        }

        // Kiểm tra bất biến toạ độ trên ít nhất 50 layout.
        if checked_docs < 50 {
            verify_geometry(&tree, tree.root().unwrap());
            checked_docs += 1;
        }
    }

    println!(
        "dựng {typed_widgets} widget typed từ {typed_count} layout typed, typed_max_depth={typed_max_depth}, roots_ok={roots_ok}"
    );
    assert_eq!(typed_count, 221);
    assert_eq!(
        typed_widgets, 5657,
        "tổng số widget = tổng số section của 221 layout"
    );
    assert_eq!(typed_max_depth, 7, "độ sâu cây lớn nhất đo được");
    assert_eq!(checked_docs, 50);
}

fn tree_depth(tree: &UiTree) -> usize {
    fn depth(tree: &UiTree, id: WidgetId, level: usize) -> usize {
        tree.children(id)
            .map(|child| depth(tree, child.id, level + 1))
            .max()
            .unwrap_or(level)
    }
    tree.roots()
        .iter()
        .map(|root| depth(tree, *root, 1))
        .max()
        .unwrap_or(0)
}

fn verify_geometry(tree: &UiTree, id: WidgetId) {
    let widget = tree.widget(id).expect("widget phải tồn tại");
    for child in tree.children(id) {
        let expected = RectI::new(
            widget.absolute.x + child.local.x,
            widget.absolute.y + child.local.y,
            child.local.width,
            child.local.height,
        );
        assert_eq!(
            child.absolute, expected,
            "{}: toạ độ tuyệt đối sai so với cha {}",
            child.name, widget.name
        );
        verify_geometry(tree, child.id);
    }
}

#[test]
fn hit_test_point_inside_root_returns_some() {
    let tree = tree_from("[Main]\nLeft=0\nTop=0\nWidth=10\nHeight=10\n");
    assert_eq!(tree.hit_test(PointI::new(5, 5)), tree.root());
    assert_eq!(tree.hit_test(PointI::new(50, 50)), None);
}

/// Nguồn kích thước giả cho test (giống `PakSpriteSource` nhưng không cần PAK).
struct MapDimensions(HashMap<u32, (u16, u16)>);

impl SpriteDimensions for MapDimensions {
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)> {
        self.0.get(&hash).copied()
    }
}

#[test]
fn natural_sizes_fill_only_zero_axes_from_sprite_canvas() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=0\nHeight=0\nImage=b.spr\n\
         [Half]\n._WndType=WndImage\n._Parent=Main\nLeft=10\nTop=40\nWidth=90\nHeight=0\nImage=h.spr\n\
         [Seg]\n._WndType=Jigsaw2\n._Parent=Main\nLeft=10\nTop=60\nWidth=470\nHeight=400\nImage=j.spr\nSegment=30,30,480,300\n\
         [Fixed]\n._WndType=WndImage\n._Parent=Main\nLeft=10\nTop=80\nWidth=40\nHeight=20\nImage=f.spr\n\
         [NoImage]\n._WndType=WndText\n._Parent=Main\nWidth=0\nHeight=0\n$Text=x\n",
    );
    let key = |path: &str| SpriteKey::from_path(path, 0).hash;
    let mut dimensions = MapDimensions(HashMap::from([
        (key("b.spr"), (22, 22)),
        (key("h.spr"), (90, 19)),
        (key("j.spr"), (600, 435)),
        (key("f.spr"), (999, 999)),
    ]));

    assert_eq!(
        tree.resolve_natural_sizes(&mut dimensions),
        2,
        "chỉ [Btn] (0×0) và [Half] (90×0) cần điền"
    );

    let btn = tree.find("Btn").unwrap();
    assert_eq!(
        tree.widget(btn).unwrap().local,
        RectI::new(10, 10, 22, 22),
        "nút 0×0 nhận đúng canvas .spr (khớp KWndImage::Init)"
    );
    assert!(
        tree.hit_test(PointI::new(20, 20)).is_some(),
        "nút phải có vùng bấm sau khi điền kích thước"
    );

    let half = tree.find("Half").unwrap();
    let half_widget = tree.widget(half).unwrap();
    assert_eq!(half_widget.local.width, 90, "trục đã khai báo giữ nguyên");
    assert_eq!(half_widget.local.height, 19, "chỉ trục 0 được điền");

    let seg = tree.find("Seg").unwrap();
    assert_eq!(
        tree.widget(seg).unwrap().local.width,
        470,
        "Jigsaw2 có Segment: khung khai báo là chủ ý, không lấy theo .spr"
    );

    let fixed = tree.find("Fixed").unwrap();
    assert_eq!(
        tree.widget(fixed).unwrap().local,
        RectI::new(10, 80, 40, 20),
        "widget đã có kích thước không bị đổi"
    );

    let no_image = tree.find("NoImage").unwrap();
    assert_eq!(
        tree.widget(no_image).unwrap().local.width,
        0,
        "widget không có Image không thể lấy kích thước tự nhiên"
    );

    // Idempotent: gọi lại không đổi gì.
    assert_eq!(tree.resolve_natural_sizes(&mut dimensions), 0);
}

#[test]
fn real_inventory_zero_size_buttons_get_natural_sizes() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts.iter().find(|doc| doc.hash == 0x2B54_2C79).unwrap();
    let mut dimensions = match jx2_ui::render::PakSpriteSource::from_data_dir(std::path::Path::new(
        common::CLIENT_DATA_DIR,
    )) {
        Ok(source) => source,
        Err(_) => return,
    };
    let mut tree = UiTree::from_layout(doc);
    let resolved = tree.resolve_natural_sizes(&mut dimensions);
    assert!(
        resolved >= 15,
        "0x2B542C79 có ≥15 widget ảnh 0 trục, nhận {resolved}"
    );

    for name in ["btnClose", "WndButton", "btnFilterWnd"] {
        let id = tree.find(name).expect(name);
        let widget = tree.widget(id).unwrap();
        assert!(
            widget.local.width > 0 && widget.local.height > 0,
            "[{name}] vẫn 0 kích thước: {:?}",
            widget.local
        );
    }
    let filter = tree.find("btnFilterWnd").unwrap();
    assert_eq!(
        tree.widget(filter).unwrap().local.height,
        21,
        "chiều cao lấy từ canvas .spr của ảnh nút"
    );
}

#[test]
fn find_name_index_stays_consistent_across_remove_duplicates_and_long_names() {
    let long_name = format!("Widget_{}", "Ab".repeat(32));
    assert!(long_name.len() > 64);
    let ini = format!(
        "[Main]\n\
         [Dup]\n._Parent=Main\nLeft=1\n\
         [DupChild]\n._Parent=Dup\n\
         [dup]\n._Parent=Main\nLeft=2\n\
         [{long_name}]\n._Parent=Main\n"
    );
    let mut tree = tree_from(&ini);

    let first_dup = tree.find("DUP").expect("first duplicate must be indexed");
    assert_eq!(tree.widget(first_dup).unwrap().local.x, 1);
    assert!(tree.find("dupchild").is_some());
    assert!(tree.find(&long_name.to_ascii_uppercase()).is_some());

    assert_eq!(tree.remove_subtree(first_dup), 2);
    assert!(tree.find("DupChild").is_none());

    let second_dup = tree
        .find("dup")
        .expect("remaining duplicate must become reachable after first is removed");
    assert_ne!(second_dup, first_dup);
    assert_eq!(tree.widget(second_dup).unwrap().local.x, 2);

    assert_eq!(tree.remove_subtree(second_dup), 1);
    assert!(tree.find("Dup").is_none());
}
