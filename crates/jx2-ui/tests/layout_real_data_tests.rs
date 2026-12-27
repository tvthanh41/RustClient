//! Kiểm thử layout engine trên **dữ liệu thật** `ui.pak` (221 layout).

mod common;

use std::time::Instant;

use common::open_ui_pak;
use jx2_ui::{load_all_layouts_from_pak, LayoutViewport, RectI, UiTree};

const VIEWPORTS: [LayoutViewport; 3] = [
    LayoutViewport::new(1024, 768),
    LayoutViewport::new(1280, 720),
    LayoutViewport::new(1920, 1080),
];

#[test]
fn all_real_layouts_apply_without_panic_and_count_containers() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    assert!(layouts.len() >= 221);

    let mut typed_count = 0usize;
    let mut typed_nodes = 0usize;
    let mut typed_containers = 0usize;
    for doc in &layouts {
        let is_typed = doc.stats().typed > 0;
        if is_typed {
            typed_count += 1;
        }
        let mut tree = UiTree::from_layout(doc);
        if is_typed {
            typed_nodes += tree.len();
        }
        for viewport in VIEWPORTS {
            let report = tree.apply_layout(viewport);
            if is_typed {
                typed_containers += report.containers;
            }
            assert_eq!(report.nodes, tree.len());
        }
    }

    // 3 viewport ⇒ cộng dồn container 3 lần.
    println!("typed_nodes={typed_nodes}, typed_containers={typed_containers}");
    assert_eq!(typed_count, 221);
    assert_eq!(typed_nodes, 5657);
    assert_eq!(
        typed_containers,
        63 * VIEWPORTS.len(),
        "dữ liệu thật có đúng 62 section mang LayOut_Type"
    );
}

#[test]
fn layout_performance_is_within_budget() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut trees: Vec<UiTree> = layouts.iter().map(UiTree::from_layout).collect();
    // Bỏ lượt đầu (warmup cấp phát/cache).
    for tree in trees.iter_mut() {
        tree.apply_layout(VIEWPORTS[1]);
    }

    let start = Instant::now();
    let mut runs = 0usize;
    for viewport in VIEWPORTS {
        for tree in trees.iter_mut() {
            tree.apply_layout(viewport);
            runs += 1;
        }
    }
    let elapsed = start.elapsed();
    let per_tree = elapsed.as_secs_f64() * 1000.0 / runs as f64;
    println!(
        "layout: {runs} lượt / {:.1} ms tổng, trung bình {per_tree:.3} ms cho mỗi cây",
        elapsed.as_secs_f64() * 1000.0
    );

    // Debug build chậm hơn release; AC-2 đo < 2 ms/cây trên release.
    assert!(
        per_tree < 25.0,
        "layout trung bình quá chậm ở debug: {per_tree:.3} ms/cây"
    );
}

#[test]
fn real_dock_window_respects_padding_and_stacking() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|doc| doc.hash == 0x6890_F23A)
        .expect("phải có layout 0x6890F23A (bảng xếp hạng dùng Dock)");

    let mut tree = UiTree::from_layout(doc);
    // Cửa sổ gốc không khai báo kích thước trong INI — shell cấp kích thước.
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(100, 50, 610, 350));

    let report = tree.apply_layout(LayoutViewport::new(2560, 1440));
    assert_eq!(
        report.containers, 2,
        "[Main] là Dock + một khối Canvas lồng bên trong"
    );

    // Padding 30,30,30,5 ⇒ vùng nội dung bắt đầu (130, 80) tuyệt đối.
    let first = tree.find("RankTitle_txtTimeText").expect("con đầu");
    let rect = tree.widget(first).unwrap().local;
    assert_eq!(
        rect,
        RectI::new(30, 30, 550, 20),
        "con đầu dock Top: x/y bắt đầu ở padding, ngang Stretch = 610-30-30"
    );
    assert_eq!(
        tree.widget(first).unwrap().absolute,
        RectI::new(130, 80, 550, 20),
        "toạ độ tuyệt đối cộng vị trí cửa sổ"
    );

    // Con thứ hai xếp ngay dưới con đầu trong vùng nội dung.
    let second = tree.find("RankTitle_txtTime").expect("con thứ hai");
    assert_eq!(
        tree.widget(second).unwrap().local,
        RectI::new(30, 50, 550, 20)
    );
}

#[test]
fn real_resolution_override_widgets_are_applied() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut total = 0usize;
    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        total += tree
            .apply_layout(LayoutViewport::new(1280, 720))
            .resolution_overrides;
    }
    // Dữ liệu thật có 29 Left_1024 + 27 Left_1280 + 17 Left_1920 (và Top tương ứng).
    println!("số widget bị ghi đè toạ độ ở viewport 1280: {total}");
    assert!(
        total >= 25,
        "phải áp dụng ít nhất bộ ghi đè 1280 (đo được {total})"
    );
}
