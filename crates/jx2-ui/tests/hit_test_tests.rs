//! Kiểm thử hit-test theo z-order, các cờ loại trừ và điều phối sự kiện
//! (capture/bubble, mouse capture, wheel, focus).

mod common;

use common::tree_from;
use jx2_ui::{MouseButton, PointI, UiEvent};

fn mouse(pos: (i32, i32)) -> PointI {
    PointI::new(pos.0, pos.1)
}

#[test]
fn topmost_sibling_wins() {
    let tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=100\n\
         [Below]\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=50\n\
         [Above]\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=50\n",
    );
    let below = tree.find("Below").unwrap();
    let above = tree.find("Above").unwrap();
    assert_eq!(
        tree.hit_test(mouse((20, 20))),
        Some(above),
        "widget khai báo sau nằm trên và phải thắng"
    );
    assert_ne!(tree.hit_test(mouse((20, 20))), Some(below));
}

#[test]
fn click_outside_root_returns_none() {
    let tree = tree_from("[Main]\nLeft=10\nTop=10\nWidth=20\nHeight=20\n");
    assert_eq!(tree.hit_test(mouse((5, 5))), None);
    assert_eq!(tree.hit_test(mouse((30, 30))), None);
    assert!(tree.hit_test(mouse((10, 10))).is_some());
}

#[test]
fn hidden_and_dummy_subtrees_do_not_receive_mouse() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Hidden]\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=30\nHide=1\n\
         [HiddenChild]\n._Parent=Hidden\nLeft=0\nTop=0\nWidth=30\nHeight=30\n\
         [Dummy]\n._Parent=Main\nLeft=50\nTop=50\nWidth=30\nHeight=30\nDummyWnd=1\n\
         [DummyChild]\n._Parent=Dummy\nLeft=0\nTop=0\nWidth=30\nHeight=30\n",
    );
    let hidden_child = tree.find("HiddenChild").unwrap();
    let dummy_child = tree.find("DummyChild").unwrap();
    assert_ne!(tree.hit_test(mouse((20, 20))), Some(hidden_child));
    assert_ne!(tree.hit_test(mouse((60, 60))), Some(dummy_child));
    // Con của widget ẩn/giữ chỗ cũng không nhận.
    assert_eq!(tree.hit_test(mouse((20, 20))), tree.root());
}

#[test]
fn virtual_widget_is_transparent_but_children_receive() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Virt]\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=80\nVirtual=1\n\
         [Inner]\n._Parent=Virt\nLeft=5\nTop=5\nWidth=20\nHeight=20\n",
    );
    let virt = tree.find("Virt").unwrap();
    let inner = tree.find("Inner").unwrap();
    assert_eq!(tree.hit_test(mouse((20, 20))), Some(inner), "con vẫn nhận");
    assert_eq!(
        tree.hit_test(mouse((80, 80))),
        tree.root(),
        "vùng của Virtual nhưng ngoài con ⇒ rơi xuống cửa sổ"
    );
    assert_ne!(tree.hit_test(mouse((80, 80))), Some(virt));
}

#[test]
fn penetrable_and_disabled_widgets_do_not_receive() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Pen]\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=30\nPenetrable=1\n\
         [Off]\n._Parent=Main\nLeft=50\nTop=10\nWidth=30\nHeight=30\nDisable=1\n",
    );
    let pen = tree.find("Pen").unwrap();
    let off = tree.find("Off").unwrap();
    assert_ne!(tree.hit_test(mouse((20, 20))), Some(pen));
    assert_ne!(tree.hit_test(mouse((60, 20))), Some(off));
    assert_eq!(tree.hit_test(mouse((20, 20))), tree.root());
}

#[test]
fn ignore_click_widget_is_still_hit_for_hover() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Clickless]\n._Parent=Main\n._WndType=WndButton\nLeft=10\nTop=10\nWidth=30\nHeight=30\nIgnoreClick=1\n",
    );
    let clickless = tree.find("Clickless").unwrap();
    assert_eq!(
        tree.hit_test(mouse((20, 20))),
        Some(clickless),
        "IgnoreClick chỉ bỏ click, vẫn phải hit để hover (Task-10-06)"
    );
}

#[test]
fn zero_size_widget_is_not_hittable() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Zero]\n._Parent=Main\nLeft=10\nTop=10\nWidth=0\nHeight=0\n",
    );
    let zero = tree.find("Zero").unwrap();
    assert_ne!(tree.hit_test(mouse((10, 10))), Some(zero));
}

#[test]
fn clipping_parent_blocks_children_outside_clip() {
    let tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
         [Scroll]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=50\n\
         [Row]\n._WndType=WndText\n._Parent=Scroll\nLeft=60\nTop=0\nWidth=20\nHeight=20\n",
    );
    let row = tree.find("Row").unwrap();
    let scroll = tree.find("Scroll").unwrap();
    // Row nằm ngoài khung scroll (x=70 > 60) ⇒ bị cắt.
    assert_ne!(tree.hit_test(mouse((75, 15))), Some(row));
    assert_eq!(tree.hit_test(mouse((75, 15))), tree.root());
    assert_eq!(tree.hit_test(mouse((15, 15))), Some(scroll));
}

#[test]
fn non_clipping_parent_allows_decorations_outside_its_rect() {
    let tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=100\n\
         [Decor]\n._Parent=Main\nLeft=-13\nTop=-13\nWidth=30\nHeight=30\n",
    );
    let decor = tree.find("Decor").unwrap();
    assert_eq!(
        tree.hit_test(mouse((0, 0))),
        Some(decor),
        "trang trí tràn khung vẫn nhận chuột (dữ liệu thật có Left=-13)"
    );
    assert_eq!(
        tree.hit_test(mouse((-5, -5))),
        Some(decor),
        "non-clipping parent allows hitting child outside parent bounds"
    );
    assert_eq!(tree.hit_test(mouse((-20, -20))), None);
}

#[test]
fn dispatch_reports_capture_and_bubble_paths() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
         [Panel]\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Panel\nLeft=5\nTop=5\nWidth=40\nHeight=20\n",
    );
    let main = tree.find("Main").unwrap();
    let panel = tree.find("Panel").unwrap();
    let btn = tree.find("Btn").unwrap();

    let result = tree.dispatch(&UiEvent::MouseDown {
        pos: mouse((20, 20)),
        button: MouseButton::Left,
    });
    assert_eq!(result.target, Some(btn));
    assert_eq!(result.capture_path, vec![main, panel, btn]);
    assert_eq!(result.bubble_path, vec![btn, panel, main]);
    assert!(
        !result.consumed,
        "Task-10-02 chưa có control tiêu thụ sự kiện"
    );

    assert_eq!(tree.hovered(), Some(btn));
    assert_eq!(tree.captured(), Some(btn));
    assert_eq!(tree.pressed(), Some(btn));
    assert_eq!(
        tree.widget(btn).unwrap().state,
        jx2_ui::WidgetState::Pressed
    );

    // Di chuyển khi đang giữ: vẫn gửi cho widget đã bắt (mouse capture).
    let move_result = tree.dispatch(&UiEvent::MouseMove {
        pos: mouse((300, 300)),
    });
    assert_eq!(
        move_result.target,
        Some(btn),
        "capture giữ đích khi ra ngoài"
    );
    assert_eq!(tree.hovered(), None, "hover cập nhật theo vị trí thật");

    // Nhả ngoài: kết thúc capture, không còn pressed.
    let up = tree.dispatch(&UiEvent::MouseUp {
        pos: mouse((300, 300)),
        button: MouseButton::Left,
    });
    assert_eq!(tree.captured(), None);
    assert_eq!(tree.pressed(), None);
    assert_eq!(up.target, None);
    assert_eq!(tree.widget(btn).unwrap().state, jx2_ui::WidgetState::Normal);
}

#[test]
fn hover_moves_between_widgets() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [A]\n._Parent=Main\nLeft=0\nTop=0\nWidth=40\nHeight=40\n\
         [B]\n._Parent=Main\nLeft=50\nTop=50\nWidth=40\nHeight=40\n",
    );
    let a = tree.find("A").unwrap();
    let b = tree.find("B").unwrap();

    tree.dispatch(&UiEvent::MouseMove {
        pos: mouse((10, 10)),
    });
    assert_eq!(tree.hovered(), Some(a));
    assert_eq!(tree.widget(a).unwrap().state, jx2_ui::WidgetState::Hover);

    tree.dispatch(&UiEvent::MouseMove {
        pos: mouse((60, 60)),
    });
    assert_eq!(tree.hovered(), Some(b));
    assert_eq!(
        tree.widget(a).unwrap().state,
        jx2_ui::WidgetState::Normal,
        "widget cũ trả về Normal"
    );
    assert_eq!(tree.widget(b).unwrap().state, jx2_ui::WidgetState::Hover);
}

#[test]
fn wheel_targets_widget_under_cursor_and_bubbles_to_root() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [List]\n._WndType=WndList\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=50\n",
    );
    let main = tree.find("Main").unwrap();
    let list = tree.find("List").unwrap();
    let result = tree.dispatch(&UiEvent::Wheel {
        pos: mouse((20, 20)),
        delta: 3,
    });
    assert_eq!(result.target, Some(list));
    assert_eq!(
        result.bubble_path,
        vec![list, main],
        "wheel nổi bọt lên tổ tiên"
    );
}

#[test]
fn key_events_go_to_focused_widget() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Edit]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=50\nHeight=20\n",
    );
    let edit = tree.find("Edit").unwrap();
    assert_eq!(
        tree.dispatch(&UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::KeyA,
            pressed: true,
            repeat: false,
            modifiers: jx2_ui::Modifiers::default(),
        })
        .target,
        None,
        "chưa focus thì không có đích"
    );

    tree.set_focus(Some(edit));
    let result = tree.dispatch(&UiEvent::TextInput("Võ".to_string()));
    assert_eq!(result.target, Some(edit));
    assert_eq!(result.capture_path, vec![tree.root().unwrap(), edit]);
}

#[test]
fn focus_lost_clears_capture_and_press() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=20\n",
    );
    tree.dispatch(&UiEvent::MouseDown {
        pos: mouse((15, 15)),
        button: MouseButton::Left,
    });
    assert!(tree.captured().is_some());

    tree.dispatch(&UiEvent::FocusLost);
    assert_eq!(tree.captured(), None);
    assert_eq!(tree.pressed(), None);
    assert!(!tree.is_dragging());
    // Trạng thái HÌNH ẢNH cũng phải sạch: không thì nút sáng mãi tới MouseMove sau.
    let btn = tree.find("Btn").unwrap();
    assert_eq!(tree.hovered(), None, "mất focus ⇒ không còn hover");
    assert_eq!(
        tree.widget(btn).unwrap().state,
        jx2_ui::WidgetState::Normal,
        "widget phải về Normal, không kẹt Hover/Pressed"
    );
}

#[test]
fn clear_hover_resets_visual_state() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=20\n",
    );
    let btn = tree.find("Btn").unwrap();
    tree.dispatch(&UiEvent::MouseMove {
        pos: mouse((15, 15)),
    });
    assert_eq!(tree.widget(btn).unwrap().state, jx2_ui::WidgetState::Hover);
    assert!(tree.clear_hover(), "phải báo có thay đổi");
    assert_eq!(tree.widget(btn).unwrap().state, jx2_ui::WidgetState::Normal);
    assert!(!tree.clear_hover(), "lần hai không còn gì để xoá");
}

#[test]
fn hit_test_respects_generation_after_removal() {
    let mut tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=30\nHeight=20\n",
    );
    let btn = tree.find("Btn").unwrap();
    tree.dispatch(&UiEvent::MouseMove {
        pos: mouse((15, 15)),
    });
    assert_eq!(tree.hovered(), Some(btn));

    tree.remove_subtree(btn);
    assert_eq!(
        tree.hovered(),
        None,
        "trạng thái hover dọn theo widget bị xoá"
    );
    assert!(tree.hit_test(mouse((15, 15))).is_some(), "còn cửa sổ gốc");
}

#[test]
fn trans_image_pixel_alpha_hit_test_rejects_transparent_and_hits_opaque() {
    use jx2_ui::render::{SpriteDimensions, SpriteKey};
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader};

    let alpha_hash = SpriteKey::from_path("\\spr\\alpha.spr", 0).hash;
    let dds_hash = SpriteKey::from_path("\\spr\\dds.spr", 0).hash;

    struct AlphaDims {
        alpha_hash: u32,
        dds_hash: u32,
    }

    impl SpriteDimensions for AlphaDims {
        fn canvas_size(&mut self, _hash: u32) -> Option<(u16, u16)> {
            Some((20, 20))
        }

        fn pixel_alpha(&mut self, key: SpriteKey, x: i32, y: i32) -> Option<u8> {
            if key.hash == self.alpha_hash {
                if (x, y) == (1, 1) {
                    Some(0)
                } else {
                    Some(255)
                }
            } else if key.hash == self.dds_hash {
                None
            } else {
                Some(255)
            }
        }
    }

    let mut dims = AlphaDims {
        alpha_hash,
        dds_hash,
    };

    let tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=100\n\
         [Under]\n._WndType=WndImage\n._Parent=Main\nLeft=0\nTop=0\nWidth=20\nHeight=20\nImage=\\spr\\under.spr\n\
         [TransOverlay]\n._WndType=WndImage\n._Parent=Main\nLeft=0\nTop=0\nWidth=20\nHeight=20\nTrans=1\nImage=\\spr\\alpha.spr\n\
         [OpaqueOverlay]\n._WndType=WndImage\n._Parent=Main\nLeft=30\nTop=0\nWidth=20\nHeight=20\nTrans=0\nImage=\\spr\\alpha.spr\n\
         [DdsOverlay]\n._WndType=WndImage\n._Parent=Main\nLeft=60\nTop=0\nWidth=20\nHeight=20\nTrans=1\nImage=\\spr\\dds.spr\n",
    );
    let under = tree.find("Under").unwrap();
    let trans_overlay = tree.find("TransOverlay").unwrap();
    let opaque_overlay = tree.find("OpaqueOverlay").unwrap();
    let dds_overlay = tree.find("DdsOverlay").unwrap();

    assert_eq!(
        tree.hit_test_with_alpha(mouse((1, 1)), &mut dims),
        Some(under),
        "transparent pixel on Trans=1 overlay must fall through to underlying sibling"
    );
    assert_eq!(
        tree.hit_test_with_alpha(mouse((5, 5)), &mut dims),
        Some(trans_overlay),
        "opaque pixel on Trans=1 overlay must hit overlay"
    );
    assert_eq!(
        tree.hit_test_with_alpha(mouse((31, 1)), &mut dims),
        Some(opaque_overlay),
        "Trans=0 image must ignore alpha and hit at (1, 1)"
    );
    assert_eq!(
        tree.hit_test_with_alpha(mouse((61, 1)), &mut dims),
        Some(dds_overlay),
        "DDS fallback (pixel_alpha == None) must hit opaque rect"
    );

    let root_doc = parse_layout(
        b"[Main]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=20\nHeight=20\nTrans=1\nImage=\\spr\\alpha.spr\n",
        0x101504,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![root_doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(AlphaDims {
        alpha_hash,
        dds_hash,
    }));
    assert!(shell.open(0x101504));
    assert!(
        !shell.is_input_consumed_at(mouse((1, 1))),
        "shell must not consume input on transparent pixel of Trans=1 root image"
    );
    assert!(
        shell.is_input_consumed_at(mouse((5, 5))),
        "shell must consume input on opaque pixel of Trans=1 root image"
    );
}
