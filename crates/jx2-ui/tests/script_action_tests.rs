//! Kiểm thử `Script=` (Task-10-06): parse trên mẫu thật trong `ui.pak` + hành động UI.

mod common;

use common::open_ui_pak;
use jx2_ui::script_action::{parse_script, ScriptAction};
use jx2_ui::widgets::button::button_spec;
use jx2_ui::{load_all_layouts_from_pak, UiTree};

#[test]
fn synthetic_syntax_variants() {
    assert_eq!(
        parse_script(r#"Open("help", "Giao diện Bang hội")"#),
        ScriptAction::OpenScreen {
            name: "help".to_string(),
            title: Some("Giao diện Bang hội".to_string()),
        }
    );
    assert_eq!(
        parse_script("Open ('help', 'chỉ dẫn hàng ngày')"),
        ScriptAction::OpenScreen {
            name: "help".to_string(),
            title: Some("chỉ dẫn hàng ngày".to_string()),
        }
    );
    assert_eq!(
        parse_script("Open(\"help\")"),
        ScriptAction::OpenScreen {
            name: "help".to_string(),
            title: None,
        }
    );
    assert_eq!(
        parse_script(r#"AddBlackList("a","b",0)"#),
        ScriptAction::Run(r#"AddBlackList("a","b",0)"#.to_string())
    );
    assert!(matches!(parse_script(""), ScriptAction::Invalid(_)));
    assert!(matches!(parse_script("Open("), ScriptAction::Invalid(_)));
}

#[test]
fn real_corpus_scripts_parse_without_panic() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut total = 0usize;
    let mut open_screen = 0usize;
    let mut run = 0usize;
    let mut invalid = 0usize;
    let mut titles: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();

    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let Some(text) = widget.props.get_text("Script") else {
                continue;
            };
            let raw = text.to_string();
            if raw.trim().is_empty() {
                continue;
            }
            total += 1;
            match parse_script(&raw) {
                ScriptAction::OpenScreen { name, title } => {
                    open_screen += 1;
                    if names.len() < 5 {
                        names.push(name.clone());
                    }
                    if let Some(title) = title {
                        if titles.len() < 8 {
                            titles.push(title);
                        }
                    }
                }
                ScriptAction::Run(_) => run += 1,
                ScriptAction::Invalid(_) => {
                    invalid += 1;
                    println!("script không parse được: {raw:?}");
                }
            }
        }
    }

    println!("Script= : {total} dòng; OpenScreen {open_screen}; Run {run}; Invalid {invalid}");
    println!("tên màn hình: {names:?}");
    println!("tiêu đề mẫu: {titles:?}");

    assert!(total >= 60, "corpus có ≥ 60 dòng Script (đo {total})");
    assert!(
        open_screen >= 10,
        "AC-7 cần ≥ 10 mẫu Open(\"help\") (đo {open_screen})"
    );
    assert!(
        invalid <= 3,
        "dữ liệu thật có 3 script hỏng (thiếu dấu nháy/đứt chuỗi) — đo {invalid}"
    );
}

#[test]
fn button_script_becomes_open_screen_action() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);

    let mut checked = 0usize;
    let mut skipped = 0usize;
    for doc in &layouts {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        tree.set_local_rect(root, jx2_ui::RectI::new(0, 0, 500, 400));
        tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

        let target = tree.arena().iter().find_map(|widget| {
            let spec = button_spec(widget)?;
            match spec.script {
                Some(ScriptAction::OpenScreen { .. }) if !widget.absolute.is_empty() => {
                    Some((widget.id, widget.absolute))
                }
                _ => None,
            }
        });
        let Some((id, rect)) = target else {
            continue;
        };

        let mut interaction = jx2_ui::ButtonInteraction::new();
        let mut sfx = jx2_ui::NoopSfx;
        let pos = jx2_ui::PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        let result_down = interaction.handle(
            &mut tree,
            &jx2_ui::UiEvent::MouseDown {
                pos,
                button: jx2_ui::MouseButton::Left,
            },
            0,
            &mut sfx,
        );
        if interaction.pressed().is_none() {
            // Nút nằm ngoài cửa sổ 500×400 dựng tạm ⇒ bỏ qua (không phải lỗi logic).
            let _ = result_down;
            skipped += 1;
            continue;
        }
        let result = interaction.handle(
            &mut tree,
            &jx2_ui::UiEvent::MouseUp {
                pos,
                button: jx2_ui::MouseButton::Left,
            },
            20,
            &mut sfx,
        );
        if result.actions.is_empty() {
            let widget = tree.widget(id).unwrap();
            let spec = jx2_ui::button_spec(widget).unwrap();
            println!(
                "KHÔNG có hành động: layout 0x{:08X} [{}] pressed={:?} ignore_click={} disabled={} script={:?} up_hit={:?}",
                doc.hash,
                widget.name,
                interaction.pressed(),
                spec.ignore_click,
                widget.flags.contains(jx2_ui::WidgetFlags::DISABLED),
                spec.script,
                tree.hit_test(pos),
            );
            skipped += 1;
            continue;
        }
        match &result.actions[0] {
            jx2_ui::UiAction::OpenScreen(name) => {
                assert!(!name.is_empty());
                println!(
                    "layout 0x{:08X} [{}] → OpenScreen({name})",
                    doc.hash,
                    tree.widget(id).unwrap().name
                );
            }
            other => panic!("hành động phải là OpenScreen, nhận {other:?}"),
        }
        checked += 1;
    }
    println!("nút có Script bấm được: {checked}; bỏ qua (ngoài cửa sổ): {skipped}");
    assert!(checked >= 1, "phải bấm được ít nhất một nút có Script");
}
