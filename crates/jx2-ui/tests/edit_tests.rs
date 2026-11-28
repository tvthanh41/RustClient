//! Kiểm thử `WndEdit` (Task-10-07): bàn phím, chọn khối, `MaxLen`, `Password`, caret.

mod common;

use common::tree_from;
use jx2_ui::event::{UiAction, UiEvent};
use jx2_ui::widgets::clipboard::MemoryClipboard;
use jx2_ui::widgets::edit::{
    edit_spec, EditInteraction, EditText, EditType, FixedMetrics, CARET_BLINK_MS,
};
use jx2_ui::{Modifiers, PointI, RectI, UiTree};

const FONT_PX: i32 = 7;

fn edit_tree(extra: &str) -> UiTree {
    let ini = format!(
        "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\n{extra}"
    );
    let mut tree = tree_from(&ini);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, RectI::new(0, 0, 300, 120));
    tree.apply_layout(jx2_ui::LayoutViewport::new(300, 120));
    tree
}

fn center(tree: &UiTree) -> PointI {
    let id = tree.find("Input").unwrap();
    let rect = tree.widget(id).unwrap().absolute;
    PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn type_text(edit: &mut EditInteraction, tree: &mut UiTree, text: &str) -> usize {
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    let mut changed = 0;
    for ch in text.chars() {
        let result = edit.handle(
            tree,
            &UiEvent::TextInput(ch.to_string()),
            0,
            &metrics,
            &mut clipboard,
        );
        if result.changed {
            changed += 1;
        }
    }
    changed
}

fn press(
    edit: &mut EditInteraction,
    tree: &mut UiTree,
    code: jx2_app::keycodes::KeyCode,
    modifiers: Modifiers,
    clipboard: &mut MemoryClipboard,
) -> jx2_ui::widgets::edit::EditResult {
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        tree,
        &UiEvent::Key {
            code,
            pressed: true,
            repeat: false,
            modifiers,
        },
        10,
        &metrics,
        clipboard,
    )
}

#[test]
fn focus_on_click_and_caret_from_x() {
    let mut tree = edit_tree("$Text=abcdef\n");
    let mut edit = EditInteraction::new();
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };

    // Click vào vị trí ký tự thứ 3 (x = 3*7 = 21px kể từ mép trái ô).
    let id = tree.find("Input").unwrap();
    let rect = tree.widget(id).unwrap().absolute;
    let pos = PointI::new(rect.x + 21, rect.y + 10);
    let result = edit.handle(
        &mut tree,
        &UiEvent::MouseDown {
            pos,
            button: jx2_ui::MouseButton::Left,
        },
        0,
        &metrics,
        &mut clipboard,
    );
    assert!(result.changed);
    assert_eq!(edit.focused(), Some(id));
    assert_eq!(edit.state().caret(), 3);
    assert_eq!(tree.focus(), Some(id));
}

#[test]
fn click_outside_blurs_and_commits() {
    let mut tree = edit_tree("$Text=abc\n");
    let mut edit = EditInteraction::new();
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    let id = tree.find("Input").unwrap();
    let pos = center(&tree);
    edit.handle(
        &mut tree,
        &UiEvent::MouseDown {
            pos,
            button: jx2_ui::MouseButton::Left,
        },
        0,
        &metrics,
        &mut clipboard,
    );
    let result = edit.handle(
        &mut tree,
        &UiEvent::MouseDown {
            pos: PointI::new(900, 900),
            button: jx2_ui::MouseButton::Left,
        },
        5,
        &metrics,
        &mut clipboard,
    );
    assert!(result.blurred);
    assert_eq!(
        result.actions,
        vec![UiAction::TextCommitted {
            widget: id,
            text: "abc".into()
        }]
    );
    assert!(edit.focused().is_none());
}

#[test]
fn typing_inserts_at_caret_and_updates_widget_text() {
    let mut tree = edit_tree("$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    type_text(&mut edit, &mut tree, "Xin chào");
    assert_eq!(edit.state().text(), "Xin chào");
    assert_eq!(edit.state().caret(), 8);
    let shown = tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .unwrap()
        .to_string();
    assert_eq!(shown, "Xin chào", "nội dung phải đồng bộ về widget để vẽ");
}

#[test]
fn backspace_delete_and_boundaries() {
    let mut tree = edit_tree("$Text=abc\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    edit.state_mut().set_caret(1, false);
    let mut clipboard = MemoryClipboard::default();

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Backspace,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "bc");
    assert_eq!(edit.state().caret(), 0);
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Delete,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "c");
    // Caret ở đầu chuỗi ⇒ Backspace không xoá gì.
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Backspace,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "c");
    // Về cuối rồi Backspace ⇒ xoá.
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::End,
        Modifiers::default(),
        &mut clipboard,
    );
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Backspace,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "");
    // Đã rỗng: không panic, không đổi.
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Backspace,
        Modifiers::default(),
        &mut clipboard,
    );
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Delete,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "");
}

#[test]
fn arrows_home_end_and_shift_selection() {
    let mut tree = edit_tree("$Text=abcd\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    let mut clipboard = MemoryClipboard::default();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Home,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().caret(), 0);
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::ArrowRight,
        shift,
        &mut clipboard,
    );
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::ArrowRight,
        shift,
        &mut clipboard,
    );
    assert_eq!(edit.state().selection(), Some((0, 2)));
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::End,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(edit.state().caret(), 4);
    assert!(edit.state().selection().is_none());
}

#[test]
fn ctrl_a_c_x_v_flow() {
    let mut tree = edit_tree("$Text=hello\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    let mut clipboard = MemoryClipboard::default();
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyA,
        ctrl,
        &mut clipboard,
    );
    assert_eq!(edit.state().selection(), Some((0, 5)));

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyC,
        ctrl,
        &mut clipboard,
    );
    assert_eq!(clipboard.content(), Some("hello"));

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyX,
        ctrl,
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "");
    assert_eq!(clipboard.content(), Some("hello"));

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyV,
        ctrl,
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "hello");
}

#[test]
fn enter_commits_and_escape_blurs() {
    let mut tree = edit_tree("$Text=abc\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    let mut clipboard = MemoryClipboard::default();

    let enter = press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Enter,
        Modifiers::default(),
        &mut clipboard,
    );
    assert_eq!(
        enter.actions,
        vec![UiAction::TextCommitted {
            widget: id,
            text: "abc".into()
        }]
    );
    assert!(edit.focused().is_some(), "Enter chỉ commit, không blur");

    let esc = press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::Escape,
        Modifiers::default(),
        &mut clipboard,
    );
    assert!(esc.blurred);
    assert!(edit.focused().is_none());
}

#[test]
fn max_len_enforced_on_paste() {
    let mut tree = edit_tree("MaxLen=6\n$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    let mut clipboard = MemoryClipboard::with("Nguyễn Hoàng");

    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyV,
        Modifiers {
            control: true,
            ..Modifiers::default()
        },
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "Nguyễn");
    assert_eq!(edit.state().len(), 6);
}

#[test]
fn password_masks_display_and_blocks_copy() {
    let mut tree = edit_tree("Password=1\n$Text=abc\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    assert_eq!(edit.state().display(), "***");

    let mut clipboard = MemoryClipboard::default();
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyA,
        ctrl,
        &mut clipboard,
    );
    press(
        &mut edit,
        &mut tree,
        jx2_app::keycodes::KeyCode::KeyC,
        ctrl,
        &mut clipboard,
    );
    assert!(
        clipboard.content().is_none(),
        "ô mật khẩu không được copy ra"
    );

    // Widget hiển thị mặt nạ.
    let shown = tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .unwrap()
        .to_string();
    assert_eq!(shown, "***");
}

#[test]
fn caret_blink_cycle_and_reset_by_typing() {
    let mut tree = edit_tree("$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    assert!(edit.caret_visible(0));
    assert!(edit.caret_visible(499));
    assert!(!edit.caret_visible(500));
    assert!(!edit.caret_visible(999));
    assert!(edit.caret_visible(1000));

    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        &mut tree,
        &UiEvent::TextInput("x".into()),
        750,
        &metrics,
        &mut clipboard,
    );
    assert!(edit.caret_visible(750), "gõ phím làm caret hiện lại");
    assert!(!edit.caret_visible(1250));
}

#[test]
fn types_are_safe_for_unknown_and_number() {
    let mut tree = edit_tree("Type=1\n$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    type_text(&mut edit, &mut tree, "a1b2c3");
    assert_eq!(edit.state().text(), "123");

    let mut tree = edit_tree("Type=sdbrank\n$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    edit.focus(&mut tree, id, 0);
    type_text(&mut edit, &mut tree, "abc");
    assert_eq!(edit.state().text(), "abc", "Type lạ ⇒ xử lý như Any");
}

#[test]
fn edit_spec_reads_real_properties() {
    let tree = edit_tree("Type=2\nMaxLen=6\nPassword=1\nFont=14\nColor=166,255,202\nBorderColor=0,0,0\nFocusBKColor=10,20,30\nSelectedTextBkColor=40,50,60\n$Text=test\n");
    let id = tree.find("Input").unwrap();
    let spec = edit_spec(tree.widget(id).unwrap()).unwrap();
    assert_eq!(spec.initial.as_ref(), "test");
    assert_eq!(spec.font, 14);
    assert_eq!(spec.color, [166, 255, 202]);
    assert_eq!(spec.border, Some([0, 0, 0]));
    assert_eq!(spec.focus_background, Some([10, 20, 30]));
    assert_eq!(spec.selection_background, Some([40, 50, 60]));
    assert_eq!(spec.max_len, Some(6));
    assert!(spec.password);
    assert_eq!(spec.edit_type, EditType::Unknown(2));
}

#[test]
fn unfocused_edit_ignores_text_input() {
    let mut tree = edit_tree("$Text=abc\n");
    let mut edit = EditInteraction::new();
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    let result = edit.handle(
        &mut tree,
        &UiEvent::TextInput("z".into()),
        0,
        &metrics,
        &mut clipboard,
    );
    assert!(!result.changed);
    assert_eq!(edit.state().text(), "");
}

#[test]
fn edit_text_helper_exposes_limits() {
    let text = EditText::new("Nguyễn Hoàng", Some(6), true);
    assert_eq!(text.len(), 6);
    assert_eq!(text.max_len(), Some(6));
    assert!(text.is_password());
    assert_eq!(text.caret(), 6);
    assert_eq!(
        CARET_BLINK_MS, 500,
        "chu kỳ mặc định (U3: chưa đo từ client gốc)"
    );
}

#[test]
fn password_blur_preserves_secret_and_clear_erases_it() {
    let mut tree = edit_tree("Password=1\n$Text=\n");
    let mut edit = EditInteraction::new();
    let id = tree.find("Input").unwrap();
    assert!(edit.focus(&mut tree, id, 0));

    type_text(&mut edit, &mut tree, "sec");
    assert_eq!(
        tree.widget(id).unwrap().props.get_text("$Text").as_deref(),
        Some("***")
    );

    let blurred = edit.blur(&mut tree);
    assert_eq!(
        blurred,
        Some(UiAction::TextCommitted {
            widget: id,
            text: "sec".into(),
        })
    );
    assert_eq!(edit.value(&tree, id), "sec");

    assert!(edit.focus(&mut tree, id, 10));
    assert_eq!(edit.value(&tree, id), "sec");
    assert_eq!(edit.state().text(), "sec");

    edit.clear_widget(&mut tree, id);
    assert_eq!(edit.value(&tree, id), "");
    assert_eq!(
        tree.widget(id).unwrap().props.get_text("$Text").as_deref(),
        Some("")
    );

    type_text(&mut edit, &mut tree, "abc");
    assert_eq!(
        edit.blur(&mut tree),
        Some(UiAction::TextCommitted {
            widget: id,
            text: "abc".into(),
        })
    );
    assert_eq!(edit.value(&tree, id), "abc");

    edit.clear_widget(&mut tree, id);
    assert_eq!(edit.value(&tree, id), "");
    assert_eq!(
        tree.widget(id).unwrap().props.get_text("$Text").as_deref(),
        Some("")
    );
    assert!(edit.focus(&mut tree, id, 20));
    assert_eq!(edit.value(&tree, id), "");
    assert_eq!(edit.state().text(), "");
}
