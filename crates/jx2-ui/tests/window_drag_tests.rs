//! Kiểm thử kéo cửa sổ (`Moveable=1`), mouse capture và tính an toàn khi xoá widget
//! trong lúc kéo.

mod common;

use common::tree_from;
use jx2_ui::{MouseButton, PointI, RectI, UiEvent};

fn down(x: i32, y: i32) -> UiEvent {
    UiEvent::MouseDown {
        pos: PointI::new(x, y),
        button: MouseButton::Left,
    }
}

fn move_to(x: i32, y: i32) -> UiEvent {
    UiEvent::MouseMove {
        pos: PointI::new(x, y),
    }
}

fn up(x: i32, y: i32) -> UiEvent {
    UiEvent::MouseUp {
        pos: PointI::new(x, y),
        button: MouseButton::Left,
    }
}

#[test]
fn dragging_background_moves_window_by_exact_delta() {
    let mut tree = tree_from(
        "[Main]\n\
         Left=100\n\
         Top=50\n\
         Width=200\n\
         Height=150\n\
         Moveable=1\n\
         [Bg]\n\
         ._WndType=WndImage\n\
         ._Parent=Main\n\
         Left=0\n\
         Top=0\n\
         Width=200\n\
         Height=150\n",
    );
    let main = tree.find("Main").unwrap();
    let bg = tree.find("Bg").unwrap();

    tree.dispatch(&down(110, 60));
    assert!(tree.is_dragging(), "nhấn lên nền (ảnh) phải bắt đầu kéo");
    assert_eq!(tree.dragging_window(), Some(main));

    tree.dispatch(&move_to(130, 75));
    assert_eq!(tree.window_position(main), Some(PointI::new(120, 65)));
    assert_eq!(
        tree.widget(main).unwrap().absolute,
        RectI::new(120, 65, 200, 150)
    );
    assert_eq!(
        tree.widget(bg).unwrap().absolute,
        RectI::new(120, 65, 200, 150),
        "con dời theo cửa sổ"
    );

    // Delta tiếp theo cộng dồn chính xác.
    tree.dispatch(&move_to(140, 105));
    assert_eq!(tree.window_position(main), Some(PointI::new(130, 95)));
}

#[test]
fn interactive_control_blocks_window_drag() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=40\nHeight=20\n",
    );
    let main = tree.find("Main").unwrap();
    tree.dispatch(&down(20, 20));
    assert!(!tree.is_dragging(), "nhấn nút không được kéo cửa sổ");

    tree.dispatch(&move_to(60, 60));
    assert_eq!(tree.window_position(main), Some(PointI::new(0, 0)));
}

#[test]
fn window_without_moveable_flag_does_not_drag() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    let main = tree.find("Main").unwrap();
    tree.dispatch(&down(10, 10));
    assert!(!tree.is_dragging());
    tree.dispatch(&move_to(50, 50));
    assert_eq!(tree.window_position(main), Some(PointI::new(0, 0)));
}

#[test]
fn drag_continues_outside_window_bounds() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    let main = tree.find("Main").unwrap();
    let bg = tree.find("Bg").unwrap();
    tree.dispatch(&down(10, 10));
    // Ra ngoài hoàn toàn (âm) — mouse capture vẫn giữ.
    tree.dispatch(&move_to(-500, -400));
    assert!(tree.is_dragging());
    assert_eq!(
        tree.window_position(main),
        Some(PointI::new(-510, -410)),
        "vẫn kéo tiếp khi con trỏ ra ngoài cửa sổ"
    );
    assert_eq!(
        tree.captured(),
        Some(bg),
        "mouse capture thuộc widget bị nhấn (nền), còn trạng thái kéo thuộc cửa sổ"
    );
    assert_eq!(tree.dragging_window(), Some(main));
}

#[test]
fn mouse_up_ends_drag() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    let main = tree.find("Main").unwrap();
    tree.dispatch(&down(10, 10));
    tree.dispatch(&move_to(30, 20));
    tree.dispatch(&up(30, 20));
    assert!(!tree.is_dragging());

    tree.dispatch(&move_to(100, 100));
    assert_eq!(
        tree.window_position(main),
        Some(PointI::new(20, 10)),
        "sau khi thả, di chuyển chuột không dời cửa sổ"
    );
}

#[test]
fn removing_window_during_drag_is_safe() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    let main = tree.find("Main").unwrap();
    tree.dispatch(&down(10, 10));
    assert!(tree.is_dragging());

    tree.remove_subtree(main);
    assert!(!tree.is_dragging(), "xoá cửa sổ phải dọn trạng thái kéo");
    assert_eq!(tree.dragging_window(), None);
    assert_eq!(tree.len(), 0);

    // Sự kiện tiếp theo không được panic.
    let result = tree.dispatch(&move_to(10, 10));
    assert_eq!(result.target, None);
    tree.dispatch(&up(10, 10));
}

#[test]
fn follow_move_child_keeps_relative_offset() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n\
         [Badge]\n._WndType=WndImage\n._Parent=Main\nLeft=150\nTop=120\nWidth=30\nHeight=20\nFollowMove=1,1\n",
    );
    let main = tree.find("Main").unwrap();
    let badge = tree.find("Badge").unwrap();
    let before = tree.widget(badge).unwrap().absolute;

    tree.dispatch(&down(10, 10));
    tree.dispatch(&move_to(40, 35));
    let after = tree.widget(badge).unwrap().absolute;
    assert_eq!(after.x - before.x, 30);
    assert_eq!(after.y - before.y, 25);
    assert_eq!(
        tree.window_position(main),
        Some(PointI::new(30, 25)),
        "con giữ nguyên vị trí tương đối"
    );
}

#[test]
fn focus_lost_cancels_drag() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    let main = tree.find("Main").unwrap();
    tree.dispatch(&down(10, 10));
    assert!(tree.is_dragging());
    tree.dispatch(&UiEvent::FocusLost);
    assert!(!tree.is_dragging());
    tree.dispatch(&move_to(50, 50));
    assert_eq!(tree.window_position(main), Some(PointI::new(0, 0)));
}

#[test]
fn set_window_position_reflows_children() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\n\
         [Child]\n._Parent=Main\nLeft=10\nTop=10\nWidth=20\nHeight=20\n",
    );
    let main = tree.find("Main").unwrap();
    let child = tree.find("Child").unwrap();
    tree.set_window_position(main, PointI::new(-20, 40));
    assert_eq!(
        tree.widget(main).unwrap().local,
        RectI::new(-20, 40, 200, 150)
    );
    assert_eq!(
        tree.widget(child).unwrap().absolute,
        RectI::new(-10, 50, 20, 20)
    );
}

#[test]
fn right_button_does_not_start_drag() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\nMoveable=1\n\
         [Bg]\n._WndType=WndImage\n._Parent=Main\nWidth=200\nHeight=150\n",
    );
    tree.dispatch(&UiEvent::MouseDown {
        pos: PointI::new(10, 10),
        button: MouseButton::Right,
    });
    assert!(!tree.is_dragging(), "chỉ chuột trái kéo cửa sổ");
}
