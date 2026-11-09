//! Integration tests kiểm chứng Measure Pass & Chuẩn hoá phân cấp Dock (Task-10-13, B8).
//!
//! Kiểm chứng 3 layout Dock thật từ `ui.pak`:
//! - `0x6890F23A` (Bảng xếp hạng)
//! - `0x8EFD473E` (Danh sách thành viên)
//! - `0x342936AC` (Tìm chiến đội)

mod common;

use common::open_ui_pak;
use jx2_ui::{load_all_layouts_from_pak, LayoutViewport, UiTree, WidgetFlags};

#[test]
fn dock_layout_0x6890f23a_golden_test() {
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == 0x6890_F23A)
        .expect("phải tìm thấy layout 0x6890F23A trong ui.pak");

    let mut tree = UiTree::from_layout(doc);

    // 1. Kiểm tra Data Section: RankNameData, RankTitleData, Description
    for data_name in ["RankNameData", "RankTitleData", "Description"] {
        if let Some(id) = tree.find(data_name) {
            let widget = tree.widget(id).unwrap();
            assert!(
                widget.flags.contains(WidgetFlags::DATA_SECTION),
                "section {data_name} phải mang cờ DATA_SECTION"
            );
        }
    }

    // 2. Chạy layout pass
    tree.apply_layout(LayoutViewport::new(1024, 768));

    // 3. Khung hiển thị chính RankList_jigsawBkg phải lấp đầy phần còn lại
    let rank_list_id = tree
        .find("RankList_jigsawBkg")
        .expect("phải có [RankList_jigsawBkg]");
    let rank_list = tree.widget(rank_list_id).unwrap();

    assert!(
        rank_list.local.width >= 250,
        "chiều rộng RankList_jigsawBkg phải >= 250 (đo được {})",
        rank_list.local.width
    );
    assert!(
        rank_list.local.height >= 180,
        "chiều cao RankList_jigsawBkg phải >= 180 (đo được {}) không được xẹp về 0",
        rank_list.local.height
    );

    // 4. Các widget con bên trong khung không bị xẹp về y=371
    if let Some(scroll_id) = tree.find("RankList_scrollList") {
        let scroll = tree.widget(scroll_id).unwrap();
        assert!(
            scroll.local.height > 0,
            "thanh cuộn trong khung phải có chiều cao > 0"
        );
        assert!(
            scroll.absolute.y < 370,
            "thanh cuộn không được bị đẩy ra ngoài đáy cửa sổ (y={})",
            scroll.absolute.y
        );
    }
}

#[test]
fn dock_layout_0x8efd473e_hierarchy_and_coordinates_test() {
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == 0x8EFD_473E)
        .expect("phải tìm thấy layout 0x8EFD473E trong ui.pak");

    let mut tree = UiTree::from_layout(doc);

    // 1. Kiểm tra chuẩn hoá quan hệ cha - con
    let wnd_main = tree.find("Layout_wndMain").expect("phải có Layout_wndMain");
    let title_bar = tree
        .find("Layout_wndTitle")
        .expect("phải có Layout_wndTitle");
    let ribbon = tree
        .find("Layout_wndRibbon")
        .expect("phải có Layout_wndRibbon");

    assert_eq!(
        tree.widget(title_bar).unwrap().parent,
        Some(wnd_main),
        "Layout_wndTitle phải là con của Layout_wndMain"
    );
    assert_eq!(
        tree.widget(ribbon).unwrap().parent,
        Some(wnd_main),
        "Layout_wndRibbon phải là con của Layout_wndMain"
    );

    // btnHelp, btnClose thuộc Layout_wndTitle
    let btn_help = tree.find("btnHelp").expect("phải có btnHelp");
    let btn_close = tree.find("btnClose").expect("phải có btnClose");
    assert_eq!(
        tree.widget(btn_help).unwrap().parent,
        Some(title_bar),
        "btnHelp phải là con của Layout_wndTitle"
    );
    assert_eq!(
        tree.widget(btn_close).unwrap().parent,
        Some(title_bar),
        "btnClose phải là con của Layout_wndTitle"
    );

    // btnConfirm, btnCancel thuộc Layout_wndRibbon
    let btn_confirm = tree.find("btnConfirm").expect("phải có btnConfirm");
    let btn_cancel = tree.find("btnCancel").expect("phải có btnCancel");
    assert_eq!(
        tree.widget(btn_confirm).unwrap().parent,
        Some(ribbon),
        "btnConfirm phải là con của Layout_wndRibbon"
    );
    assert_eq!(
        tree.widget(btn_cancel).unwrap().parent,
        Some(ribbon),
        "btnCancel phải là con của Layout_wndRibbon"
    );

    // 2. Chạy layout pass
    tree.apply_layout(LayoutViewport::new(1024, 768));

    // 3. Toạ độ tuyệt đối không được co cụm về cùng một điểm (200, 80)
    let help_rect = tree.widget(btn_help).unwrap().absolute;
    let close_rect = tree.widget(btn_close).unwrap().absolute;
    let confirm_rect = tree.widget(btn_confirm).unwrap().absolute;
    let cancel_rect = tree.widget(btn_cancel).unwrap().absolute;

    assert_ne!(
        (help_rect.x, help_rect.y),
        (confirm_rect.x, confirm_rect.y),
        "btnHelp và btnConfirm không được trùng toạ độ (200, 80)"
    );
    assert_ne!((help_rect.x, help_rect.y), (close_rect.x, close_rect.y));
    assert_ne!(
        (confirm_rect.x, confirm_rect.y),
        (cancel_rect.x, cancel_rect.y)
    );

    // Ribbon neo đáy phải nằm thấp hơn Title neo đỉnh
    let title_rect = tree.widget(title_bar).unwrap().absolute;
    let ribbon_rect = tree.widget(ribbon).unwrap().absolute;
    assert!(
        ribbon_rect.y > title_rect.y,
        "Layout_wndRibbon (y={}) phải nằm dưới Layout_wndTitle (y={})",
        ribbon_rect.y,
        title_rect.y
    );
}

#[test]
fn dock_layout_0x342936ac_golden_test() {
    let Some(pak) = open_ui_pak() else {
        return;
    };
    let layouts = load_all_layouts_from_pak(&pak);
    let doc = layouts
        .iter()
        .find(|d| d.hash == 0x3429_36AC)
        .expect("phải tìm thấy layout 0x342936AC trong ui.pak");

    let mut tree = UiTree::from_layout(doc);
    tree.apply_layout(LayoutViewport::new(1024, 768));

    let search = tree
        .widget(tree.find("Search_wndLayOut").expect("Search_wndLayOut"))
        .unwrap();
    let attr = tree
        .widget(
            tree.find("Attribute_jigsawBkg")
                .expect("Attribute_jigsawBkg"),
        )
        .unwrap();
    let toolbar = tree
        .widget(tree.find("Toolbar_wndLayOut").expect("Toolbar_wndLayOut"))
        .unwrap();

    assert!(
        search.absolute.y <= attr.absolute.y,
        "Search panel (Top) phải ở trên Attribute panel"
    );
    assert!(
        attr.absolute.y < toolbar.absolute.y,
        "Attribute panel phải ở trên Toolbar panel (Bottom)"
    );
    assert!(
        attr.local.height > 0,
        "Attribute panel phải có chiều cao > 0 sau layout"
    );
}
