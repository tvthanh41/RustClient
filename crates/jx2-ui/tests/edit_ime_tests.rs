//! Kiểm thử nhập tiếng Việt / IME của `WndEdit` (Task-10-07).

mod common;

use common::open_ui_pak;
use common::tree_from;
use jx2_ui::event::UiEvent;
use jx2_ui::widgets::clipboard::MemoryClipboard;
use jx2_ui::widgets::edit::{edit_spec, EditInteraction, FixedMetrics};
use jx2_ui::{load_all_layouts_from_pak, RectI, UiTree};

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

fn focused(extra: &str) -> (UiTree, EditInteraction, jx2_ui::WidgetId) {
    let mut tree = edit_tree(extra);
    let id = tree.find("Input").unwrap();
    let mut edit = EditInteraction::new();
    edit.focus(&mut tree, id, 0);
    (tree, edit, id)
}

fn send_text(edit: &mut EditInteraction, tree: &mut UiTree, text: &str) {
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    for ch in text.chars() {
        edit.handle(
            tree,
            &UiEvent::TextInput(ch.to_string()),
            0,
            &metrics,
            &mut clipboard,
        );
    }
}

fn commit_via_ime(edit: &mut EditInteraction, tree: &mut UiTree, text: &str) -> String {
    // `ImeCommit` của winit được ánh xạ thành `UiEvent::TextInput` (một chuỗi đã ghép dấu).
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        tree,
        &UiEvent::TextInput(text.to_string()),
        0,
        &metrics,
        &mut clipboard,
    );
    edit.state().text()
}

#[test]
fn nfc_vietnamese_typing_preserves_bytes() {
    for sample in ["Võ Lâm Truyền Kỳ", "Nguyễn Hoàng Ấn", "Đặng Thị Ẩm"] {
        let (mut tree, mut edit, _) = focused("$Text=\n");
        send_text(&mut edit, &mut tree, sample);
        assert_eq!(edit.state().text(), sample, "không được mất dấu");
        assert_eq!(edit.state().text().as_bytes(), sample.as_bytes());
        assert_eq!(edit.state().caret(), sample.chars().count());
    }
}

#[test]
fn ime_commit_inserts_whole_grapheme_sequence() {
    let (mut tree, mut edit, _) = focused("$Text=\n");
    send_text(&mut edit, &mut tree, "Võ");
    let after = commit_via_ime(&mut edit, &mut tree, " Lâm");
    assert_eq!(after, "Võ Lâm");
    assert_eq!(edit.state().caret(), 6);
}

#[test]
fn nfd_combining_marks_count_as_separate_chars() {
    // Dấu rời: "Vo\u{0303}" = 'V','o','\u{0303}' ⇒ 3 char. Đây là **giới hạn đã biết**:
    // tầng này đếm theo `char`, chưa gộp cụm grapheme.
    let nfd = "Vo\u{0303} La\u{0302}m";
    let (mut tree, mut edit, _) = focused("$Text=\n");
    send_text(&mut edit, &mut tree, nfd);
    assert_eq!(edit.state().text(), nfd, "nội dung không đổi");
    assert_eq!(edit.state().caret(), nfd.chars().count());
    assert_eq!(nfd.chars().count(), 8);

    // Lùi 1 bước chỉ xoá dấu rời, không xoá nguyên âm — ghi rõ hành vi.
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        &mut tree,
        &UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::Backspace,
            pressed: true,
            repeat: false,
            modifiers: jx2_ui::Modifiers::default(),
        },
        0,
        &metrics,
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "Vo\u{0303} La\u{0302}");
}

#[test]
fn raw_telex_ascii_is_accepted_as_plain_text() {
    let (mut tree, mut edit, _) = focused("$Text=\n");
    send_text(&mut edit, &mut tree, "Voo Laam");
    assert_eq!(edit.state().text(), "Voo Laam");
}

#[test]
fn max_len_counts_vietnamese_chars_not_bytes() {
    let (mut tree, mut edit, _) = focused("MaxLen=6\n$Text=\n");
    send_text(&mut edit, &mut tree, "Nguyễn Hoàng");
    assert_eq!(edit.state().text(), "Nguyễn");
    assert_eq!(edit.state().len(), 6);
    assert_eq!("Nguyễn".chars().count(), 6);
    assert_eq!(
        "Nguyễn".len(),
        8,
        "byte > char: nếu cắt theo byte sẽ hỏng dấu"
    );
}

#[test]
fn paste_long_vietnamese_truncates_by_chars() {
    let (mut tree, mut edit, _) = focused("MaxLen=10\n$Text=\n");
    let mut clipboard = MemoryClipboard::with("Đặng Thị Ẩm và những người bạn");
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        &mut tree,
        &UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::KeyV,
            pressed: true,
            repeat: false,
            modifiers: jx2_ui::Modifiers {
                control: true,
                ..Default::default()
            },
        },
        0,
        &metrics,
        &mut clipboard,
    );
    assert_eq!(edit.state().len(), 10);
    assert_eq!(edit.state().text(), "Đặng Thị Ẩ");
}

#[test]
fn initial_password_text_is_masked() {
    let (tree, edit, id) = focused("Password=1\n$Text=mậtkhẩu\n");
    assert_eq!(edit.state().display().chars().count(), 7);
    assert!(edit.state().display().chars().all(|ch| ch == '*'));
    let shown = tree
        .widget(id)
        .unwrap()
        .props
        .get_text("$Text")
        .unwrap()
        .to_string();
    assert_eq!(shown, "mậtkhẩu", "chưa gõ thì widget vẫn giữ nội dung gốc");
}

#[test]
fn real_edit_widgets_are_handled() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut found = 0usize;
    let mut checked = 0usize;
    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        tree.set_local_rect(root, RectI::new(0, 0, 800, 600));
        tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

        let edits: Vec<(jx2_ui::WidgetId, _)> = tree
            .arena()
            .iter()
            .filter_map(|widget| edit_spec(widget).map(|spec| (widget.id, spec)))
            .collect();
        for (id, spec) in edits {
            found += 1;
            let mut edit = EditInteraction::new();
            if !edit.focus(&mut tree, id, 0) {
                continue;
            }
            // Gõ thử tiếng Việt + kiểm tra giới hạn.
            send_text(&mut edit, &mut tree, "Võ Lâm 123");
            let text = edit.state().text();
            if let Some(max) = spec.max_len {
                assert!(
                    text.chars().count() <= max,
                    "[{:?}] vượt MaxLen",
                    spec.max_len
                );
            }
            if spec.password {
                assert!(edit.state().display().chars().all(|ch| ch == '*'));
            }
            println!(
                "layout 0x{:08X} id {id}: max_len={:?} password={} type={:?} → gõ được {:?}",
                doc.hash, spec.max_len, spec.password, spec.edit_type, text
            );
            checked += 1;
        }
    }

    println!("WndEdit tìm thấy: {found}, focus được: {checked}");
    assert_eq!(found, 4, "dữ liệu thật có đúng 4 section WndEdit");
    assert_eq!(checked, found);
}

#[test]
fn emoji_and_cjk_are_single_chars() {
    let (mut tree, mut edit, _) = focused("$Text=\n");
    send_text(&mut edit, &mut tree, "a😀中");
    assert_eq!(edit.state().len(), 3);
    assert_eq!(edit.state().caret(), 3);
    let mut clipboard = MemoryClipboard::default();
    let metrics = FixedMetrics { per_char: FONT_PX };
    edit.handle(
        &mut tree,
        &UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::Backspace,
            pressed: true,
            repeat: false,
            modifiers: jx2_ui::Modifiers::default(),
        },
        0,
        &metrics,
        &mut clipboard,
    );
    assert_eq!(edit.state().text(), "a😀");
}
