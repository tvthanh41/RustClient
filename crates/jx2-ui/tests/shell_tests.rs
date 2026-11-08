//! Kiểm thử `DawnUiShell`: nạp màn hình thật, định tuyến hành động, modal, SmartEsc,
//! con trỏ, cuộn — không cần GPU.

mod common;

use common::{open_ui_pak, CLIENT_DATA_DIR};
use jx2_ui::shell::cursor::{cursor_for, CursorKind};
use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::edit::edit_spec;
use jx2_ui::widgets::scroll::ScrollBinding;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{button_spec, DawnUiShell, PointI, UiEvent, UiTree};
use std::path::Path;

const LUCKY: u32 = 0x002F_184F;
const RANKING: u32 = 0x76CB_E8C8;
const INVENTORY: u32 = 0x2B54_2C79;
const RICH: u32 = 0x3FE8_B771;

fn loader() -> Option<LayoutLoader> {
    let pak = open_ui_pak()?;
    Some(LayoutLoader::from_pak(&pak))
}

fn shell(loader: LayoutLoader) -> DawnUiShell {
    DawnUiShell::new(loader, (1280, 720), Box::new(MemoryClipboard::default()))
}

#[test]
fn loader_indexes_real_ui_pak() {
    let Some(pak) = open_ui_pak() else { return };
    let loader = LayoutLoader::from_pak(&pak);
    println!(
        "layout: {}, bỏ qua: {}, thống kê: {:?}",
        loader.len(),
        loader.skipped(),
        loader.stats()
    );
    assert!(loader.len() > 200, "phải nạp hơn 200 layout");
    for hash in [LUCKY, RANKING, INVENTORY, RICH] {
        assert!(loader.by_hash(hash).is_some(), "thiếu layout 0x{hash:08X}");
    }
    assert!(loader.by_hash(0xDEAD_BEEF).is_none());
}

#[test]
fn opens_three_real_screens_and_draws() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    for hash in [LUCKY, RANKING, INVENTORY] {
        assert!(shell.open(hash), "không mở được 0x{hash:08X}");
    }
    assert_eq!(shell.screens().len(), 3);
    assert_eq!(shell.stack().len(), 3);

    let now = 1000u32;
    let list = shell.draw_list(now);
    println!(
        "draw list màn hình trên cùng: {} mục, {} widget",
        list.len(),
        shell.screens().last().unwrap().tree.len()
    );
    assert!(!list.is_empty());

    // Đóng lần lượt.
    assert_eq!(shell.close_top(), Some(INVENTORY));
    assert_eq!(shell.screens().len(), 2);
}

#[test]
fn real_button_with_open_screen_script_opens_help() {
    let Some(loader) = loader() else { return };
    let Some(rich) = loader.by_hash(RICH) else {
        return;
    };
    let tree = UiTree::from_layout(rich);

    // Tìm nút có script Open(...) trong dữ liệu thật.
    let mut found = None;
    for widget in tree.arena().iter() {
        if let Some(spec) = button_spec(widget) {
            if let Some(raw) = spec.script_raw.as_deref() {
                let lower = raw.to_ascii_lowercase();
                if lower.contains("open") {
                    found = Some((widget.id, widget.absolute, raw.to_string()));
                    break;
                }
            }
        }
    }
    let Some((id, rect, raw)) = found else {
        println!("layout 0x{RICH:08X} không có nút Open(...)");
        return;
    };
    println!("nút {id:?} script {raw:?} tại {rect:?}");

    let mut shell = shell(loader);
    assert!(shell.open(RICH));
    let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);

    let mut result = shell.handle(
        &UiEvent::MouseDown {
            pos: center,
            button: jx2_app::input::MouseButton::Left,
        },
        0,
    );
    result.actions.clear();
    let result = shell.handle(
        &UiEvent::MouseUp {
            pos: center,
            button: jx2_app::input::MouseButton::Left,
        },
        10,
    );
    println!("hành động sau click: {:?}", result.actions);
    assert!(
        result.actions.iter().any(|action| matches!(
            action,
            jx2_ui::UiAction::OpenScreen(name) if name == "help"
        )),
        "phải phát OpenScreen(\"help\"), nhận {:?}",
        result.actions
    );
}

#[test]
fn modal_blocks_input_to_screen_below() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(LUCKY));
    let base_screen = shell.screens()[0].id;

    // Tìm một nút trên màn hình nền.
    let button = shell.screens()[0]
        .tree
        .arena()
        .iter()
        .find(|widget| button_spec(widget).is_some())
        .map(|widget| (widget.id, widget.absolute));
    let Some((_, rect)) = button else { return };
    let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);

    assert!(shell.open_modal(RANKING));
    let modal_root = shell.screens()[1].root;
    assert!(
        !shell.stack().accepts_input(base_screen),
        "modal phải chặn nền"
    );
    let _ = modal_root;

    // Click vào vị trí nút của màn hình nền: không được phát hành động nào.
    shell.handle(
        &UiEvent::MouseDown {
            pos: center,
            button: jx2_app::input::MouseButton::Left,
        },
        0,
    );
    let result = shell.handle(
        &UiEvent::MouseUp {
            pos: center,
            button: jx2_app::input::MouseButton::Left,
        },
        10,
    );
    let _ = result;
    // Màn hình nền không được nhận chuột (không capture, không pressed).
    let base_tree = &shell.screens()[0].tree;
    assert!(base_tree.pressed().is_none(), "nền không được nhận press");
    assert!(
        base_tree.captured().is_none(),
        "nền không được capture chuột"
    );
    assert!(!shell.stack().accepts_input(base_screen));
}

#[test]
fn smart_esc_closes_one_modal_at_a_time() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(LUCKY));
    assert!(shell.open_modal(RICH));
    assert!(shell.open_modal(RANKING));
    assert_eq!(shell.screens().len(), 3);

    let esc = |pressed: bool| UiEvent::Key {
        code: jx2_app::keycodes::KeyCode::Escape,
        pressed,
        repeat: false,
        modifiers: jx2_ui::Modifiers::default(),
    };
    let first = shell.handle(&esc(true), 0);
    assert_eq!(first.closed, Some(RANKING), "Esc đóng đúng modal trên cùng");
    assert_eq!(shell.screens().len(), 2);

    let second = shell.handle(&esc(true), 10);
    assert_eq!(second.closed, Some(RICH));
    assert_eq!(shell.screens().len(), 1);

    let third = shell.handle(&esc(true), 20);
    assert_eq!(third.closed, Some(LUCKY), "đóng nốt màn hình nền");
    assert_eq!(shell.screens().len(), 0);
}

#[test]
fn cursor_reflects_hit_test() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(INVENTORY));
    let tree = &shell.screens()[0].tree;

    let button = tree
        .arena()
        .iter()
        .find(|widget| button_spec(widget).is_some())
        .map(|widget| widget.absolute);
    if let Some(rect) = button {
        let point = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
        assert_eq!(cursor_for(tree, point, false), CursorKind::Hand);
    }
    assert_eq!(
        cursor_for(tree, PointI::new(-50, -50), false),
        CursorKind::Arrow
    );
    assert_eq!(
        cursor_for(tree, PointI::new(1, 1), true),
        CursorKind::SizeAll,
        "đang kéo ⇒ SizeAll"
    );
}

#[test]
fn edit_cursor_is_text() {
    // Ô nhập thật (0xEDFA442B) — mở qua loader.
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(0xEDFA_442B));
    let tree = &shell.screens()[0].tree;
    let edit = tree
        .arena()
        .iter()
        .find(|widget| edit_spec(widget).is_some())
        .map(|widget| widget.absolute);
    let Some(rect) = edit else { return };
    let point = PointI::new(rect.x + 5, rect.y + rect.height / 2);
    assert_eq!(cursor_for(tree, point, false), CursorKind::Text);
}

#[test]
fn scroll_interaction_drags_real_bar() {
    let Some(pak) = open_ui_pak() else { return };
    let Some(loader) = LayoutLoader::from_pak(&pak).by_hash(RANKING).cloned() else {
        return;
    };
    let mut tree = UiTree::from_layout(&loader);
    let root = tree.root().unwrap();
    tree.set_local_rect(root, jx2_ui::RectI::new(10, 10, 600, 360));
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

    let Some((bar_id, rect)) = tree
        .arena()
        .iter()
        .find(|widget| jx2_ui::widgets::scroll::scroll_bar_spec(widget).is_some())
        .map(|widget| (widget.id, widget.absolute))
    else {
        return;
    };
    let spec = jx2_ui::widgets::scroll::scroll_bar_spec(tree.widget(bar_id).unwrap()).unwrap();
    let model = spec.model();
    let mut scrolls = jx2_ui::widgets::scroll::ScrollInteraction::new();
    scrolls.bind(
        ScrollBinding {
            bar: bar_id,
            target: bar_id,
        },
        model,
    );
    println!("bar {bar_id:?} {rect:?} model {:?}", scrolls.model(bar_id));

    let (begin, end) = scrolls.model(bar_id).unwrap().thumb_range();
    let grab = (begin + end) / 2;
    let start = PointI::new(rect.x + rect.width / 2, rect.y + grab);

    let result = scrolls.handle(
        &tree,
        &UiEvent::MouseDown {
            pos: start,
            button: jx2_app::input::MouseButton::Left,
        },
        start,
    );
    println!(
        "sau MouseDown: changed={} drag={}",
        result.changed,
        scrolls.is_dragging()
    );
    assert!(scrolls.is_dragging(), "bấm đúng thumb phải bắt đầu kéo");

    let target = PointI::new(rect.x + rect.width / 2, rect.y + rect.height - 4);
    let result = scrolls.handle(&tree, &UiEvent::MouseMove { pos: target }, target);
    assert!(result.changed);
    let pos_after = scrolls.model(bar_id).unwrap().pos;
    println!("sau kéo: pos={pos_after}");
    assert!(pos_after > 0, "kéo xuống phải tăng pos");

    scrolls.handle(
        &tree,
        &UiEvent::MouseUp {
            pos: target,
            button: jx2_app::input::MouseButton::Left,
        },
        target,
    );
    assert!(!scrolls.is_dragging());

    // Wheel trên thanh cuộn: đưa về đầu rồi lăn xuống.
    scrolls.model_mut(bar_id).unwrap().set_pos(0);
    let before = scrolls.model(bar_id).unwrap().pos;
    let result = scrolls.handle(
        &tree,
        &UiEvent::Wheel {
            pos: start,
            delta: -1,
        },
        start,
    );
    assert!(result.changed);
    let after = scrolls.model(bar_id).unwrap().pos;
    println!("wheel: {before} → {after}");
    assert_ne!(before, after);
}

#[test]
fn frame_loop_performance() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(RANKING));
    let start = std::time::Instant::now();
    let frames = 120u32;
    for frame in 0..frames {
        let now = frame * 16;
        let point = PointI::new(100 + (frame as i32 % 200), 120);
        shell.handle(&UiEvent::MouseMove { pos: point }, now);
        let list = shell.draw_list(now);
        assert!(!list.is_empty());
    }
    let elapsed = start.elapsed();
    let per_frame = elapsed / frames;
    println!(
        "{frames} frame (handle + draw_list): {:?} tổng, {:?}/frame, ~{:.0} FPS",
        elapsed,
        per_frame,
        1.0 / per_frame.as_secs_f64()
    );
    assert!(
        per_frame < std::time::Duration::from_millis(16),
        "{per_frame:?}/frame"
    );
    assert!(Path::new(CLIENT_DATA_DIR).exists());
}
