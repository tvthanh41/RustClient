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

fn shell_with_focused_edit() -> (jx2_ui::DawnUiShell, jx2_ui::WidgetId) {
    let ini = "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\n$Text=\n";
    let doc = jx2_ui::parse_layout(ini.as_bytes(), 0x1234_5678);
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(vec![doc]);
    let mut shell =
        jx2_ui::DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0x1234_5678));
    let edit_id = shell.screens()[0].tree.find("Input").unwrap();
    assert!(shell.screens_mut()[0].focus_edit(edit_id, 0));
    (shell, edit_id)
}

fn dispatch_input(
    shell: &mut jx2_ui::DawnUiShell,
    input: &jx2_app::input::InputEvent,
    now_ms: u32,
) -> jx2_ui::shell::ShellResult {
    let event = UiEvent::from_input_with_modifiers(
        input,
        jx2_ui::PointI::new(0, 0),
        jx2_ui::Modifiers::default(),
    )
    .expect("input event must map to UiEvent");
    shell.handle_with(&event, now_ms, &FixedMetrics { per_char: FONT_PX })
}

#[test]
fn ime_preedit_blocks_enter_commit_until_ime_commit() {
    let (mut shell, edit_id) = shell_with_focused_edit();

    let preedit_res = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("chao".into(), Some((0, 4))),
        10,
    );
    assert!(preedit_res.consumed);
    assert!(preedit_res.redraw);
    assert!(shell.has_active_ime_preedit());
    assert_eq!(shell.screens()[0].edit_value(edit_id), "");

    let draw_list = shell.draw_list_with(10, &FixedMetrics { per_char: FONT_PX });
    let has_preedit_text = draw_list.items.iter().any(|item| match item {
        jx2_ui::render::draw_list::DrawItem::Text(cmd) => cmd.text.as_ref() == "chao",
        _ => false,
    });
    assert!(
        has_preedit_text,
        "draw list should contain active preedit text"
    );
    let has_preedit_underline = draw_list.items.iter().any(|item| match item {
        jx2_ui::render::draw_list::DrawItem::Quad(quad) => {
            quad.key == jx2_ui::render::draw_list::SpriteKey::SOLID
                && quad.dst.height == 1
                && quad.dst.width == 4 * FONT_PX
                && quad.dst.x == 20
        }
        _ => false,
    });
    assert!(
        has_preedit_underline,
        "draw list should contain active preedit underline quad"
    );

    let enter_during_preedit = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Enter,
            is_repeat: false,
        },
        20,
    );
    assert!(enter_during_preedit.consumed);
    assert!(
        !enter_during_preedit
            .actions
            .iter()
            .any(|a| matches!(a, jx2_ui::UiAction::TextCommitted { .. })),
        "Enter during active preedit must not emit TextCommitted"
    );
    assert!(shell.has_focused_edit());
    assert!(shell.has_active_ime_preedit());

    let commit_res = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImeCommit("chào".into()),
        30,
    );
    assert!(commit_res.consumed);
    assert!(!shell.has_active_ime_preedit());
    assert_eq!(shell.screens()[0].edit_value(edit_id), "chào");

    let enter_after_commit = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Enter,
            is_repeat: false,
        },
        40,
    );
    assert!(enter_after_commit.consumed);
    let committed: Vec<&str> = enter_after_commit
        .actions
        .iter()
        .filter_map(|a| match a {
            jx2_ui::UiAction::TextCommitted { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(committed, vec!["chào"]);
}

#[test]
fn escape_cancels_preedit_before_blurring() {
    let (mut shell, _edit_id) = shell_with_focused_edit();

    dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("xin".into(), Some((0, 3))),
        10,
    );
    assert!(shell.has_active_ime_preedit());
    assert!(shell.has_focused_edit());

    let first_esc = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Escape,
            is_repeat: false,
        },
        20,
    );
    assert!(first_esc.consumed);
    assert!(first_esc.redraw);
    assert!(first_esc.closed.is_none());
    assert!(!shell.has_active_ime_preedit());
    assert!(shell.has_focused_edit());

    let second_esc = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Escape,
            is_repeat: false,
        },
        30,
    );
    assert!(second_esc.consumed);
    assert!(second_esc.closed.is_none());
    assert!(!shell.has_focused_edit());

    let third_esc = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::KeyDown {
            code: jx2_app::keycodes::KeyCode::Escape,
            is_repeat: false,
        },
        40,
    );
    assert!(third_esc.consumed);
    assert!(third_esc.redraw);
    assert_eq!(third_esc.closed, Some(0x1234_5678));
    assert!(shell.screens().is_empty());
}

#[test]
fn empty_preedit_and_focus_lost_clear_composition() {
    let (mut shell, _edit_id) = shell_with_focused_edit();

    dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("xin".into(), Some((0, 3))),
        10,
    );
    assert!(shell.has_active_ime_preedit());

    let empty_res = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit(String::new(), None),
        20,
    );
    assert!(empty_res.consumed);
    assert!(empty_res.redraw);
    assert!(!shell.has_active_ime_preedit());
    assert!(shell.has_focused_edit());

    dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("chao".into(), Some((0, 4))),
        30,
    );
    assert!(shell.has_active_ime_preedit());

    let focus_lost_res = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::WindowFocusChanged(false),
        40,
    );
    assert!(focus_lost_res.redraw);
    assert!(!shell.has_active_ime_preedit());
    assert!(!shell.has_focused_edit());
}

#[test]
fn unfocused_ime_preedit_on_non_modal_screen_is_ignored() {
    let ini = "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\n$Text=\n";
    let doc = jx2_ui::parse_layout(ini.as_bytes(), 0x1234_5678);
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(vec![doc]);
    let mut shell =
        jx2_ui::DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0x1234_5678));
    assert!(!shell.has_focused_edit());

    let res = dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("xin".into(), Some((0, 3))),
        10,
    );
    assert!(!res.consumed);
    assert!(!res.redraw);
    assert!(!shell.has_active_ime_preedit());
}

#[test]
fn preedit_cursor_moves_caret_x_and_clamps_utf8_boundaries() {
    let (mut tree, mut edit, _id) = focused("$Text=ab\n");
    let metrics = FixedMetrics { per_char: FONT_PX };
    let mut clipboard = MemoryClipboard::default();
    let base_caret_x = 20 + 2 * FONT_PX;

    let mut send_preedit = |cursor: Option<(usize, usize)>| {
        edit.handle(
            &mut tree,
            &UiEvent::ImePreedit {
                text: "chào".into(),
                cursor,
            },
            10,
            &metrics,
            &mut clipboard,
        );
        edit.overlay(&tree, 10, &metrics).expect("focused overlay")
    };

    let at_start = send_preedit(Some((0, 0)));
    assert_eq!(at_start.caret_x, base_caret_x);
    assert!(at_start.selection.is_none());

    let at_mid = send_preedit(Some((2, 2)));
    assert_eq!(at_mid.caret_x, base_caret_x + 2 * FONT_PX);
    assert!(at_mid.selection.is_none());

    // Byte offset 3 lands inside multi-byte 'à' (bytes 2..4); must floor to byte 2.
    let at_mid_utf8 = send_preedit(Some((3, 3)));
    assert_eq!(at_mid_utf8.caret_x, base_caret_x + 2 * FONT_PX);

    let after_accent = send_preedit(Some((4, 4)));
    assert_eq!(after_accent.caret_x, base_caret_x + 3 * FONT_PX);

    let ranged = send_preedit(Some((1, 4)));
    assert_eq!(ranged.caret_x, base_caret_x + 3 * FONT_PX);
    assert_eq!(
        ranged.selection,
        Some((base_caret_x + FONT_PX, base_caret_x + 3 * FONT_PX))
    );

    let out_of_bounds = send_preedit(Some((99, 200)));
    assert_eq!(out_of_bounds.caret_x, base_caret_x + 4 * FONT_PX);

    let no_cursor = send_preedit(None);
    assert_eq!(no_cursor.caret_x, base_caret_x);
}

#[test]
fn password_edit_masks_preedit_and_measures_masked_cursor() {
    struct AsymmetricMetrics;
    impl jx2_ui::widgets::edit::TextMetrics for AsymmetricMetrics {
        fn advance(&self, text: &str, _font: u16) -> i32 {
            text.chars()
                .map(|ch| {
                    if ch == jx2_ui::widgets::edit::PASSWORD_MASK {
                        5
                    } else {
                        13
                    }
                })
                .sum()
        }
    }

    let ini = "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\nPassword=1\n$Text=a\n";
    let doc = jx2_ui::parse_layout(ini.as_bytes(), 0x1234_5678);
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(vec![doc]);
    let mut shell =
        jx2_ui::DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0x1234_5678));
    let edit_id = shell.screens()[0].tree.find("Input").unwrap();
    assert!(shell.screens_mut()[0].focus_edit(edit_id, 0));

    let event = UiEvent::ImePreedit {
        text: "chào".into(),
        cursor: Some((4, 4)),
    };
    let res = shell.handle_with(&event, 10, &AsymmetricMetrics);
    assert!(res.consumed);
    assert!(res.redraw);

    let overlay = shell.screens()[0]
        .edits()
        .overlay(&shell.screens()[0].tree, 10, &AsymmetricMetrics)
        .expect("focused password overlay");
    let pre = overlay.preedit.expect("preedit overlay");
    assert_eq!(pre.text, "****");
    assert_eq!(pre.width, 4 * 5);
    assert_eq!(pre.x, 20 + 5);
    // Byte 4 ("chà" = 3 chars) measured with PASSWORD_MASK width 5, not plaintext width 13.
    assert_eq!(overlay.caret_x, 20 + 5 + 3 * 5);

    let draw_list = shell.draw_list_with(10, &AsymmetricMetrics);
    let has_masked_preedit = draw_list.items.iter().any(|item| match item {
        jx2_ui::render::draw_list::DrawItem::Text(cmd) => cmd.text.as_ref() == "****",
        _ => false,
    });
    assert!(has_masked_preedit);
    let leaks_plaintext = draw_list.items.iter().any(|item| match item {
        jx2_ui::render::draw_list::DrawItem::Text(cmd) => {
            cmd.text.contains("chào") || cmd.text.contains('a')
        }
        _ => false,
    });
    assert!(
        !leaks_plaintext,
        "password draw list must not expose plaintext"
    );
}

#[test]
fn open_screen_set_edit_text_and_blur_edit_clamp_and_clear_preedit() {
    let ini = "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\nMaxLen=5\n$Text=\n\
         [Secret]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=50\nWidth=200\nHeight=20\nMaxLen=5\nPassword=1\n$Text=\n\
         [Label]\n._WndType=WndText\n._Parent=Main\nLeft=20\nTop=80\nWidth=200\nHeight=20\n$Text=keep\n";
    let doc = jx2_ui::parse_layout(ini.as_bytes(), 0x1234_5678);
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(vec![doc]);
    let mut shell =
        jx2_ui::DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0x1234_5678));

    let edit_id = shell.screens()[0].tree.find("Input").unwrap();
    let secret_id = shell.screens()[0].tree.find("Secret").unwrap();
    let label_id = shell.screens()[0].tree.find("Label").unwrap();

    // Unfocused set_edit_text must clamp to MaxLen and mask password display.
    shell.screens_mut()[0].set_edit_text(edit_id, "123456789");
    assert_eq!(shell.screens()[0].edit_value(edit_id), "12345");
    assert_eq!(
        shell.screens()[0]
            .tree
            .widget(edit_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("12345")
    );

    shell.screens_mut()[0].set_edit_text(secret_id, "abcdefg");
    assert_eq!(shell.screens()[0].edit_value(secret_id), "abcde");
    assert_eq!(
        shell.screens()[0]
            .tree
            .widget(secret_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("*****")
    );

    // Non-WndEdit widget id must be ignored cleanly.
    shell.screens_mut()[0].set_edit_text(label_id, "overwritten");
    assert_eq!(
        shell.screens()[0]
            .tree
            .widget(label_id)
            .unwrap()
            .props
            .get_text("$Text")
            .as_deref(),
        Some("keep")
    );

    // Focused set_edit_text must clamp to MaxLen, place caret at end, and clear active preedit.
    assert!(shell.screens_mut()[0].focus_edit(edit_id, 0));
    dispatch_input(
        &mut shell,
        &jx2_app::input::InputEvent::ImePreedit("xy".into(), Some((0, 2))),
        10,
    );
    assert!(shell.has_active_ime_preedit());

    shell.screens_mut()[0].set_edit_text(edit_id, "Nguyễn Hoàng");
    assert_eq!(shell.screens()[0].edit_value(edit_id), "Nguyễ");
    assert_eq!(shell.screens()[0].edits().state().caret(), 5);
    assert!(!shell.has_active_ime_preedit());

    let committed = shell.screens_mut()[0].blur_edit();
    assert_eq!(
        committed,
        Some(jx2_ui::UiAction::TextCommitted {
            widget: edit_id,
            text: "Nguyễ".into(),
        })
    );
    assert!(!shell.has_focused_edit());
}

#[test]
fn shell_ime_state_tracks_focus_rect_and_password_flag() {
    let ini = "[Main]\nWidth=300\nHeight=120\n\
         [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=200\nHeight=20\n$Text=\n\
         [Secret]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=60\nWidth=200\nHeight=20\nPassword=1\n$Text=\n";
    let doc = jx2_ui::parse_layout(ini.as_bytes(), 0x1234_5678);
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(vec![doc]);
    let mut shell =
        jx2_ui::DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0x1234_5678));

    let normal_id = shell.screens()[0].tree.find("Input").unwrap();
    let password_id = shell.screens()[0].tree.find("Secret").unwrap();

    assert_eq!(shell.ime_state(), None);

    assert!(shell.screens_mut()[0].focus_edit(normal_id, 0));
    assert_eq!(
        shell.ime_state(),
        Some((RectI::new(20, 20, 200, 20), false))
    );

    assert!(shell.screens_mut()[0].focus_edit(password_id, 0));
    assert_eq!(shell.ime_state(), Some((RectI::new(20, 60, 200, 20), true)));

    let _ = shell.screens_mut()[0].blur_edit();
    assert_eq!(shell.ime_state(), None);
}
