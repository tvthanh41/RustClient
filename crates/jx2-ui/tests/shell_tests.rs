//! Kiểm thử `DawnUiShell` ở **đúng tầng lắp ráp**: nạp màn hình thật/synthetic, kiểm
//! tra hành vi quan sát được (màn hình nào còn sống, cửa sổ có dời không, cái gì được
//! vẽ ra), không chỉ kiểm tra lại giá trị nội bộ vừa tạo.
//!
//! Nguyên tắc (DoD Task-10-11): mỗi test phải **đỏ** khi bug tương ứng quay lại.

mod common;

use common::{open_ui_pak, CLIENT_DATA_DIR};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::shell::cursor::{cursor_for, CursorKind};
use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::edit::{edit_spec, FixedMetrics};
use jx2_ui::widgets::scroll::ScrollBinding;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    button_spec, parse_layout, DawnUiShell, LayoutDoc, PointI, RectI, UiEvent, UiTree, WidgetFlags,
    WidgetState,
};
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

fn doc(hash: u32, ini: &str) -> LayoutDoc {
    parse_layout(ini.as_bytes(), hash)
}

fn synthetic(docs: Vec<LayoutDoc>) -> DawnUiShell {
    shell(LayoutLoader::from_docs(docs))
}

fn left_down(pos: PointI) -> UiEvent {
    UiEvent::MouseDown {
        pos,
        button: jx2_app::input::MouseButton::Left,
    }
}

fn left_up(pos: PointI) -> UiEvent {
    UiEvent::MouseUp {
        pos,
        button: jx2_app::input::MouseButton::Left,
    }
}

fn move_to(pos: PointI) -> UiEvent {
    UiEvent::MouseMove { pos }
}

fn esc() -> UiEvent {
    UiEvent::Key {
        code: jx2_app::keycodes::KeyCode::Escape,
        pressed: true,
        repeat: false,
        modifiers: jx2_ui::Modifiers::default(),
    }
}

/// Hash của các màn hình còn sống, theo thứ tự dưới → trên.
fn hashes(shell: &DawnUiShell) -> Vec<u32> {
    shell.screens().iter().map(|screen| screen.hash).collect()
}

// ---------------------------------------------------------------------------
// Dữ liệu thật
// ---------------------------------------------------------------------------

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
    assert_eq!(hashes(&shell), vec![LUCKY, RANKING, INVENTORY]);

    let now = 1000u32;
    let list = shell.draw_list(now);
    println!(
        "draw list 3 màn hình: {} mục ({} quad, {} chữ)",
        list.len(),
        list.stats.quads,
        list.stats.texts
    );
    assert!(!list.is_empty());

    // Đóng lần lượt theo LIFO.
    assert_eq!(shell.close_top(), Some(INVENTORY));
    assert_eq!(hashes(&shell), vec![LUCKY, RANKING]);
    assert_eq!(shell.close_top(), Some(RANKING));
    assert_eq!(hashes(&shell), vec![LUCKY]);
}

#[test]
fn multi_screen_draw_covers_every_open_screen() {
    let Some(loader) = loader() else { return };
    let mut shell = shell(loader);
    assert!(shell.open(RANKING));
    let top_only = shell.draw_list(0).len();
    assert!(shell.open(INVENTORY));
    let both = shell.draw_list(0).len();
    assert!(
        both > top_only,
        "draw_list phải vẽ CẢ HAI màn hình (trước đây chỉ vẽ màn hình trên cùng): \
         {top_only} → {both}"
    );
}

#[test]
fn real_button_with_open_screen_script_opens_help() {
    let Some(loader) = loader() else { return };
    if loader.by_hash(RICH).is_none() {
        return;
    }
    let mut shell = shell(loader);
    assert!(shell.open(RICH));

    // Tìm nút có script Open(...) trong dữ liệu thật.
    let mut found = None;
    for widget in shell.screens()[0].tree.arena().iter() {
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

    let center = PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2);

    shell.handle(&left_down(center), 0);
    let result = shell.handle(&left_up(center), 10);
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

// ---------------------------------------------------------------------------
// #1 — Định danh màn hình & LIFO (mọi cây đều có root WidgetId(0,0))
// ---------------------------------------------------------------------------

#[test]
fn close_top_and_smart_esc_preserve_lifo_order_in_screens_slice() {
    let mut shell = synthetic(vec![
        doc(0xA1, "[Main]\nLeft=10\nTop=10\nWidth=200\nHeight=100\n"),
        doc(0xB2, "[Main]\nLeft=20\nTop=20\nWidth=200\nHeight=100\n"),
        doc(0xC3, "[Main]\nLeft=30\nTop=30\nWidth=200\nHeight=100\n"),
    ]);
    assert!(shell.open(0xA1));
    assert!(shell.open_modal(0xB2));
    assert!(shell.open_modal(0xC3));
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2, 0xC3]);
    // Mọi màn hình đều có root trùng WidgetId(0,0) ⇒ chỉ ScreenId phân biệt được.
    let roots: Vec<_> = shell.screens().iter().map(|screen| screen.root).collect();
    assert!(
        roots.windows(2).all(|pair| pair[0] == pair[1]),
        "tiền đề của bug #1: mọi root đều là cùng một WidgetId"
    );

    let first = shell.handle(&esc(), 0);
    assert_eq!(first.closed, Some(0xC3));
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2], "phải đóng màn hình ĐỈNH");

    let second = shell.handle(&esc(), 10);
    assert_eq!(second.closed, Some(0xB2));
    assert_eq!(hashes(&shell), vec![0xA1]);

    let third = shell.handle(&esc(), 20);
    assert_eq!(third.closed, Some(0xA1));
    assert!(shell.screens().is_empty());
}

#[test]
fn closing_middle_screen_by_id_leaves_the_rest_intact() {
    let mut shell = synthetic(vec![
        doc(0xA1, "[Main]\nWidth=120\nHeight=80\n"),
        doc(0xB2, "[Main]\nWidth=120\nHeight=80\n"),
        doc(0xC3, "[Main]\nWidth=120\nHeight=80\n"),
    ]);
    for hash in [0xA1, 0xB2, 0xC3] {
        assert!(shell.open(hash));
    }
    let middle = shell.screens()[1].id;
    assert_eq!(shell.close(middle), Some(0xB2));
    assert_eq!(hashes(&shell), vec![0xA1, 0xC3]);
    // Đóng theo id không tồn tại ⇒ no-op.
    assert_eq!(shell.close(middle), None);
    assert_eq!(hashes(&shell), vec![0xA1, 0xC3]);
}

#[test]
fn opening_the_same_layout_twice_brings_it_to_front_without_duplicating() {
    let mut shell = synthetic(vec![
        doc(0xA1, "[Main]\nWidth=120\nHeight=80\n"),
        doc(0xB2, "[Main]\nWidth=120\nHeight=80\n"),
    ]);
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2]);
    assert!(shell.open(0xA1), "mở lại cùng hash vẫn trả true");
    assert_eq!(
        hashes(&shell),
        vec![0xB2, 0xA1],
        "mở trùng phải đưa bản đang có lên trên, không tạo bản sao"
    );
}

// ---------------------------------------------------------------------------
// #3 — Kéo cửa sổ `Moveable=1` trong shell
// ---------------------------------------------------------------------------

const DRAG_WINDOW: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=200\nHeight=120\n\
    Moveable=1\nImage=win.spr\n\
    [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=150\nTop=90\nWidth=40\nHeight=20\n$Label=go\nScript=Open(\"help\")\n";

#[test]
fn window_drag_in_shell_moves_window_and_smart_esc_cancels_drag_first() {
    let mut shell = synthetic(vec![doc(0xA1, DRAG_WINDOW)]);
    assert!(shell.open(0xA1));
    let root = shell.screens()[0].root;

    // Nhấn lên nền cửa sổ (không phải nút) rồi kéo.
    let first = shell.handle(&left_down(PointI::new(20, 20)), 0);
    assert!(first.redraw);
    assert!(
        shell.screens()[0].tree.is_dragging(),
        "nhấn nền cửa sổ Moveable=1 phải bắt đầu kéo (bug #3: shell chưa nối dispatch)"
    );
    assert_eq!(shell.cursor().as_str(), "SizeAll");

    shell.handle(&move_to(PointI::new(50, 35)), 16);
    assert_eq!(
        shell.screens()[0].tree.window_position(root),
        Some(PointI::new(30, 15)),
        "cửa sổ phải dời đúng delta con trỏ"
    );

    // `Esc` lần 1: huỷ kéo, KHÔNG đóng màn hình.
    let cancelled = shell.handle(&esc(), 32);
    assert_eq!(cancelled.closed, None, "Esc khi đang kéo không được đóng");
    assert!(cancelled.redraw);
    assert!(!shell.screens()[0].tree.is_dragging(), "phải nhả kéo");
    assert_eq!(hashes(&shell), vec![0xA1], "màn hình vẫn còn");

    // `Esc` lần 2: đóng màn hình.
    let closed = shell.handle(&esc(), 48);
    assert_eq!(closed.closed, Some(0xA1));
}

#[test]
fn clicking_a_control_does_not_start_window_drag() {
    let mut shell = synthetic(vec![doc(0xA1, DRAG_WINDOW)]);
    assert!(shell.open(0xA1));

    // Tâm nút `go` nằm ở (170, 100).
    let result = shell.handle(&left_down(PointI::new(170, 100)), 0);
    assert!(
        !shell.screens()[0].tree.is_dragging(),
        "nhấn nút không được kéo cửa sổ"
    );
    let result_up = shell.handle(&left_up(PointI::new(170, 100)), 10);
    assert!(
        result
            .actions
            .iter()
            .chain(result_up.actions.iter())
            .any(|action| matches!(action, jx2_ui::UiAction::OpenScreen(name) if name == "help")),
        "nút vẫn phải phát hành động"
    );
}

// ---------------------------------------------------------------------------
// #4 — Đa màn hình: vẽ + định tuyến + bring-to-front + rào chắn modal
// ---------------------------------------------------------------------------

const SCREEN_LEFT: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=240\nHeight=160\nImage=a.spr\n\
    [BtnA]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=10\nTop=10\nWidth=80\nHeight=30\n$Label=A\nScript=Open(\"a\")\n";

const SCREEN_RIGHT: &str = "[Main]\n\
    Left=400\nTop=300\nWidth=240\nHeight=160\nImage=b.spr\n\
    [BtnB]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=10\nTop=10\nWidth=80\nHeight=30\n$Label=B\nScript=Open(\"b\")\n";

const SCREEN_MODAL: &str = "[Main]\n\
    Left=400\nTop=300\nWidth=240\nHeight=160\nImage=m.spr\n\
    [BtnM]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=10\nTop=10\nWidth=80\nHeight=30\n$Label=M\nScript=Open(\"m\")\n";

/// Điểm nằm trong nút của màn hình trái/phải (theo toạ độ tuyệt đối).
const POINT_A: PointI = PointI::new(30, 25);
const POINT_B: PointI = PointI::new(430, 325);
const POINT_M: PointI = PointI::new(430, 325);

fn open_screen_action(result: &jx2_ui::ShellResult, name: &str) -> bool {
    result
        .actions
        .iter()
        .any(|action| matches!(action, jx2_ui::UiAction::OpenScreen(value) if value == name))
}

#[test]
fn multi_screen_input_route_across_non_modal_and_bring_to_front() {
    let mut shell = synthetic(vec![
        doc(0xA1, SCREEN_LEFT),
        doc(0xB2, SCREEN_RIGHT),
        doc(0xC3, SCREEN_MODAL),
    ]);
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2]);

    // Bấm vào nút của màn hình BÊN DƯỚI (A) ở vùng không bị B che.
    let down = shell.handle(&left_down(POINT_A), 0);
    let up = shell.handle(&left_up(POINT_A), 10);
    assert!(
        open_screen_action(&down, "a") || open_screen_action(&up, "a"),
        "click phải xuyên qua màn hình non-modal phía trên (bug #4)"
    );
    assert_eq!(
        hashes(&shell),
        vec![0xB2, 0xA1],
        "bấm vào màn hình dưới ⇒ bring-to-front"
    );

    // Bấm vào B ⇒ B lên trên.
    let down = shell.handle(&left_down(POINT_B), 20);
    let up = shell.handle(&left_up(POINT_B), 30);
    assert!(open_screen_action(&down, "b") || open_screen_action(&up, "b"));
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2]);
}

#[test]
fn modal_blocks_input_to_screens_below_but_still_receives_its_own() {
    let mut shell = synthetic(vec![
        doc(0xA1, SCREEN_LEFT),
        doc(0xB2, SCREEN_RIGHT),
        doc(0xC3, SCREEN_MODAL),
    ]);
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert!(shell.open_modal(0xC3));
    let modal_id = shell.screens()[2].id;
    let below = shell.screens()[0].id;
    assert!(shell.accepts_input(modal_id));
    assert!(
        !shell.accepts_input(below),
        "mọi màn hình dưới modal trên cùng bị chặn"
    );

    // Click vào nút của màn hình nền (A) ⇒ KHÔNG phát hành động, không bring-to-front.
    let down = shell.handle(&left_down(POINT_A), 0);
    let up = shell.handle(&left_up(POINT_A), 10);
    assert!(
        !open_screen_action(&down, "a") && !open_screen_action(&up, "a"),
        "modal phải chặn input của màn hình nền"
    );
    assert_eq!(hashes(&shell), vec![0xA1, 0xB2, 0xC3], "không đổi z-order");

    // Chứng minh cùng thao tác trên ĐÚNG màn hình modal thì CÓ tác dụng
    // (nếu không, test âm ở trên là vô nghĩa).
    let down = shell.handle(&left_down(POINT_M), 20);
    let up = shell.handle(&left_up(POINT_M), 30);
    assert!(
        open_screen_action(&down, "m") || open_screen_action(&up, "m"),
        "modal phải nhận được click của chính nó"
    );
}

// ---------------------------------------------------------------------------
// #5a/#5b — Lớp phủ ô nhập & hộp tooltip trong draw list của shell
// ---------------------------------------------------------------------------

const EDIT_AND_TIP: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=320\nHeight=200\nImage=bg.spr\n\
    [Edit]\n._WndType=WndEdit\n._Parent=Main\n\
    Left=20\nTop=20\nWidth=160\nHeight=22\n$Text=abc\nMaxLen=10\n\
    [TipBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=20\nTop=80\nWidth=100\nHeight=30\n$Label=tip\n$Tip=Gợi ý thật\n";

fn solid_quads(shell: &DawnUiShell, now: u32) -> usize {
    shell
        .draw_list(now)
        .quads()
        .filter(|quad| quad.key == jx2_ui::SpriteKey::SOLID)
        .count()
}

#[test]
fn edit_overlay_and_tooltip_render_in_shell_draw_list() {
    let mut shell = synthetic(vec![doc(0xA1, EDIT_AND_TIP)]);
    assert!(shell.open(0xA1));

    // --- Caret của ô nhập ---
    let before = solid_quads(&shell, 0);
    shell.handle(&left_down(PointI::new(30, 30)), 0);
    shell.handle(&left_up(PointI::new(30, 30)), 1);
    let after = solid_quads(&shell, 0);
    assert!(
        after > before,
        "ô nhập đang focus phải vẽ caret (bug #5a): {before} → {after}"
    );

    // Blur ⇒ caret biến mất.
    shell.handle(
        &UiEvent::Key {
            code: jx2_app::keycodes::KeyCode::Tab,
            pressed: true,
            repeat: false,
            modifiers: jx2_ui::Modifiers::default(),
        },
        2,
    );
    assert_eq!(solid_quads(&shell, 0), before, "blur phải xoá caret");

    // --- Tooltip ---
    let over_tip = PointI::new(40, 90);
    shell.handle(&move_to(over_tip), 1000);
    assert_eq!(shell.hovered_tip(1399), None, "chưa đủ 400 ms");
    // `tick` phải báo cần vẽ lại đúng lúc tooltip vượt ngưỡng.
    let ticked = shell.tick(1400);
    assert!(ticked.redraw, "tooltip vừa hiện ⇒ redraw");
    let tip = shell
        .hovered_tip(1400)
        .expect("tooltip phải hiện sau 400 ms hover");
    let list = shell.draw_list(1400);
    let has_tip_text = list.texts().any(|cmd| cmd.text.as_ref() == "Gợi ý thật");
    assert!(has_tip_text, "draw list phải có chữ tooltip (bug #5b)");
    let background = list
        .quads()
        .find(|quad| quad.key == jx2_ui::SpriteKey::SOLID && quad.tint == [18, 20, 28, 235])
        .expect("phải vẽ nền tooltip bằng quad SOLID");
    assert!(background.dst.width > 0 && background.dst.height > 0);
    assert!(
        background.dst.x >= 0
            && background.dst.y >= 0
            && background.dst.right() <= 1280
            && background.dst.bottom() <= 720,
        "tooltip phải bị kẹp trong viewport: {:?}",
        background.dst
    );
    assert_eq!(
        tip.1,
        shell.screens()[0].tree.find("TipBtn").unwrap(),
        "tooltip phải trỏ đúng widget đang hover"
    );
    assert_eq!(tip.0, shell.screens()[0].id);

    // Rời chuột ⇒ tooltip tắt.
    shell.handle(&move_to(PointI::new(900, 700)), 1600);
    let list = shell.draw_list(1600);
    assert!(
        !list.texts().any(|cmd| cmd.text.as_ref() == "Gợi ý thật"),
        "rời chuột phải ẩn tooltip"
    );
}

// ---------------------------------------------------------------------------
// #6 — tick: lặp `SendHoldMsg` và nháy caret khi không có sự kiện chuột
// ---------------------------------------------------------------------------

const HOLD_BUTTON: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=200\nHeight=100\nImage=bg.spr\n\
    [Hold]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=40\nTop=30\nWidth=80\nHeight=30\n$Label=+\n\
    SendHoldMsg=1\nSendMsgInterval=100\nScript=Open(\"hold\")\n";

#[test]
fn shell_tick_repeats_hold_message() {
    let mut shell = synthetic(vec![doc(0xA1, HOLD_BUTTON)]);
    assert!(shell.open(0xA1));
    let center = PointI::new(80, 45);

    shell.handle(&left_down(center), 0);
    assert!(
        shell.tick(99).actions.is_empty(),
        "chưa tới chu kỳ 100 ms thì chưa lặp"
    );
    let repeated = shell.tick(100);
    assert!(
        open_screen_action(&repeated, "hold"),
        "giữ nút SendHoldMsg=1 phải lặp hành động mỗi 100 ms (bug #6)"
    );
    assert!(repeated.redraw, "có hành động ⇒ phải vẽ lại");

    // Nhả chuột ⇒ dừng lặp.
    shell.handle(&left_up(center), 110);
    assert!(
        shell.tick(500).actions.is_empty(),
        "nhả chuột phải dừng lặp"
    );
}

#[test]
fn shell_tick_advances_caret_blink() {
    let mut shell = synthetic(vec![doc(0xA1, EDIT_AND_TIP)]);
    assert!(shell.open(0xA1));
    shell.handle(&left_down(PointI::new(30, 30)), 0);
    shell.handle(&left_up(PointI::new(30, 30)), 1);

    // Caret hiện ở 2 ms, tắt ở 502 ms (chu kỳ 500 ms) ⇒ `tick` phải báo redraw
    // ngay cả khi KHÔNG có sự kiện chuột nào.
    let lit = solid_quads(&shell, 2);
    let dark = solid_quads(&shell, 502);
    assert_ne!(lit, dark, "caret phải nháy theo thời gian");
    let (mut redraws, mut previous) = (0, lit);
    for now in (2..=1000).step_by(2) {
        if shell.tick(now).redraw {
            redraws += 1;
        }
        let now_visible = solid_quads(&shell, now);
        if now_visible != previous {
            previous = now_visible;
        }
    }
    assert!(
        redraws >= 2,
        "tick phải phát redraw khi caret đảo pha (nhận {redraws})"
    );
    assert_eq!(shell.last_now_ms(), 1000);
}

#[test]
fn escape_in_edit_does_not_close_the_screen() {
    let mut shell = synthetic(vec![doc(0xA1, EDIT_AND_TIP)]);
    assert!(shell.open(0xA1));
    shell.handle(&left_down(PointI::new(30, 30)), 0);
    shell.handle(&left_up(PointI::new(30, 30)), 1);

    let first = shell.handle(&esc(), 10);
    assert_eq!(
        first.closed, None,
        "Esc khi ô nhập focus chỉ được blur, không đóng màn hình"
    );
    assert_eq!(hashes(&shell), vec![0xA1]);

    let second = shell.handle(&esc(), 20);
    assert_eq!(second.closed, Some(0xA1), "Esc lần hai mới đóng");
}

// ---------------------------------------------------------------------------
// Dữ liệu thật — hồi quy hành vi cũ
// ---------------------------------------------------------------------------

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
}

#[test]
fn shell_cursor_follows_window_drag() {
    let mut shell = synthetic(vec![doc(0xA1, DRAG_WINDOW)]);
    assert!(shell.open(0xA1));
    assert_eq!(shell.cursor(), CursorKind::Arrow);
    shell.handle(&left_down(PointI::new(20, 20)), 0);
    shell.handle(&move_to(PointI::new(30, 30)), 16);
    assert_eq!(
        shell.cursor(),
        CursorKind::SizeAll,
        "đang kéo cửa sổ ⇒ con trỏ SizeAll"
    );
    shell.handle(&left_up(PointI::new(30, 30)), 32);
}

#[test]
fn edit_cursor_is_text() {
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
    tree.set_local_rect(root, RectI::new(10, 10, 600, 360));
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));

    let Some((bar_id, rect)) = tree
        .arena()
        .iter()
        .find(|widget| jx2_ui::widgets::scroll::scroll_bar_spec(&tree, widget.id).is_some())
        .map(|widget| (widget.id, widget.absolute))
    else {
        return;
    };
    let spec = jx2_ui::widgets::scroll::scroll_bar_spec(&tree, bar_id).unwrap();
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

    let result = scrolls.handle(&tree, &left_down(start), start);
    println!(
        "sau MouseDown: changed={} drag={}",
        result.changed,
        scrolls.is_dragging()
    );
    assert!(scrolls.is_dragging(), "bấm đúng thumb phải bắt đầu kéo");

    let target = PointI::new(rect.x + rect.width / 2, rect.y + rect.height - 4);
    let result = scrolls.handle(&tree, &move_to(target), target);
    assert!(result.changed);
    let pos_after = scrolls.model(bar_id).unwrap().pos;
    println!("sau kéo: pos={pos_after}");
    assert!(pos_after > 0, "kéo xuống phải tăng pos");

    scrolls.handle(&tree, &left_up(target), target);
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
        shell.handle(&move_to(point), now);
        shell.tick(now);
        let list = shell.draw_list(now);
        assert!(!list.is_empty());
    }
    let elapsed = start.elapsed();
    let per_frame = elapsed / frames;
    println!(
        "{frames} frame (handle + tick + draw_list): {:?} tổng, {:?}/frame, ~{:.0} FPS",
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

// ---------------------------------------------------------------------------
// Task-10-12 — B1: kích thước tự nhiên `.spr` phải lên `UiTree` (CPU), không chỉ GPU
// ---------------------------------------------------------------------------

/// Shell có nguồn kích thước `.spr` thật (như production: `shell_demo`/`jx2-app`).
fn real_shell(loader: LayoutLoader) -> Option<DawnUiShell> {
    let dimensions = PakSpriteSource::from_data_dir(Path::new(CLIENT_DATA_DIR)).ok()?;
    let mut shell = shell(loader);
    shell.set_sprite_dimensions(Box::new(dimensions));
    Some(shell)
}

#[test]
fn zero_size_close_button_in_real_inventory_is_clickable_and_emits_label() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(INVENTORY));

    let tree = &shell.screens()[0].tree;
    let close = tree.find("btnClose").expect("btnClose trong 0x2B542C79");
    let close_rect = tree.widget(close).unwrap();
    assert!(
        close_rect.local.width > 0 && close_rect.local.height > 0,
        "nút [X] khai báo Width=0/Height=0 phải được điền kích thước từ .spr, nhận {:?}",
        close_rect.local
    );
    let close_center = close_rect.absolute.center();
    assert_eq!(
        tree.hit_test_interactive(close_center),
        Some(close),
        "nút [X] phải bấm được (trước đây 0×0 nên contains() luôn false)"
    );

    // Nhãn của [btnFilterWnd] (`Width=90, Height=0`) phải được vẽ.
    let filter = tree.find("btnFilterWnd").expect("btnFilterWnd");
    assert!(tree.widget(filter).unwrap().local.height > 0);
    let filter_label = tree
        .widget(filter)
        .unwrap()
        .props
        .get_text("$Label")
        .expect("$Label")
        .to_string();
    let list = shell.draw_list(0);
    assert!(
        list.texts().any(|cmd| cmd.text.as_ref() == filter_label),
        "nhãn {filter_label:?} phải có UiTextCmd (trước đây bị bỏ vì khung cao 0)"
    );

    // Không còn widget tương tác nào có Image mà vẫn 0 kích thước trên màn hình này.
    for widget in shell.screens()[0].tree.arena().iter() {
        let has_image = widget
            .props
            .get_bytes("Image")
            .is_some_and(|path| !path.is_empty());
        if widget.flags.contains(WidgetFlags::INTERACTIVE) && has_image {
            assert!(
                widget.local.width > 0 && widget.local.height > 0,
                "nút [{:?}] vẫn 0 kích thước",
                widget.name
            );
        }
    }

    // Bấm/nhả thật trong shell: nút phải đi qua Pressed → Hover.
    shell.handle(&left_down(close_center), 0);
    assert_eq!(
        shell.screens()[0].tree.widget(close).unwrap().state,
        WidgetState::Pressed,
        "click vào [X] phải thật sự nhấn được"
    );
    shell.handle(&left_up(close_center), 10);
    assert_eq!(
        shell.screens()[0].tree.widget(close).unwrap().state,
        WidgetState::Hover
    );
}

// ---------------------------------------------------------------------------
// Task-10-12 — B2: Jigsaw2 không còn INTERACTIVE, ảnh trang trí không kéo cửa sổ
// ---------------------------------------------------------------------------

#[test]
fn jigsaw2_moveable_window_drags_and_shows_arrow_cursor_on_background() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(INVENTORY));
    let root = shell.screens()[0].root;

    // Tìm một điểm trên nền cửa sổ: có widget (hit_test) nhưng không có control.
    let background = {
        let tree = &shell.screens()[0].tree;
        let rect = tree.widget(root).unwrap().absolute;
        let mut found = None;
        for y in (rect.y + 4..rect.bottom() - 4).step_by(5) {
            for x in (rect.x + 4..rect.right() - 4).step_by(5) {
                let point = PointI::new(x, y);
                if tree.hit_test(point).is_some() && tree.hit_test_interactive(point).is_none() {
                    found = Some(point);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        found.expect("phải có vùng nền trống trên cửa sổ Jigsaw2")
    };

    // Chỉ rê chuột: nền Jigsaw2 phải là Arrow, không phải Hand.
    shell.handle(&move_to(background), 0);
    assert_eq!(
        shell.cursor(),
        CursorKind::Arrow,
        "nền Jigsaw2 không phải control ⇒ con trỏ Arrow (trước đây Hand)"
    );

    // Nhấn + kéo: cửa sổ phải dời đúng delta.
    shell.handle(&left_down(background), 10);
    assert!(
        shell.screens()[0].tree.is_dragging(),
        "0x2B542C79 là Jigsaw2 + Moveable=1 ⇒ phải kéo được"
    );
    assert_eq!(shell.cursor(), CursorKind::SizeAll);

    let before = shell.screens()[0]
        .tree
        .window_position(root)
        .expect("vị trí cửa sổ");
    shell.handle(
        &move_to(PointI::new(background.x + 30, background.y + 20)),
        20,
    );
    let after = shell.screens()[0].tree.window_position(root).unwrap();
    assert_eq!(
        after,
        PointI::new(before.x + 30, before.y + 20),
        "cửa sổ phải dời đúng delta con trỏ"
    );
    shell.handle(
        &left_up(PointI::new(background.x + 30, background.y + 20)),
        30,
    );
    assert!(!shell.screens()[0].tree.is_dragging());
}

/// Cửa sổ `Moveable=1` có 1 nút, và một **ảnh trang trí khai báo SAU** phủ lên nút.
const WINDOW_WITH_DECOR_OVER_BUTTON: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=300\nHeight=200\nMoveable=1\nImage=bg.spr\n\
    [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=100\nTop=80\nWidth=80\nHeight=30\n$Label=go\nScript=Open(\"help\")\n\
    [Decor]\n._WndType=WndImage\n._Parent=Main\n\
    Left=60\nTop=40\nWidth=180\nHeight=120\nImage=decor.spr\n";

#[test]
fn decorative_image_over_button_clicks_button_without_dragging_window() {
    let mut shell = synthetic(vec![doc(0xA1, WINDOW_WITH_DECOR_OVER_BUTTON)]);
    assert!(shell.open(0xA1));
    let tree = &shell.screens()[0].tree;
    let button = tree.find("Btn").expect("Btn");
    let decor = tree.find("Decor").expect("Decor");
    let center = tree.widget(button).unwrap().absolute.center();

    // Tiền đề của bug: hit-test thường trả ảnh trang trí (khai báo sau), còn
    // hit-test tương tác vẫn thấy nút bên dưới.
    assert_eq!(
        tree.hit_test(center),
        Some(decor),
        "ảnh trang trí khai báo sau phải nằm trên nút"
    );
    assert_eq!(
        tree.hit_test_interactive(center),
        Some(button),
        "nút phải xuyên qua ảnh trang trí"
    );

    let down = shell.handle(&left_down(center), 0);
    assert!(
        !shell.screens()[0].tree.is_dragging(),
        "bấm nút dưới ảnh trang trí KHÔNG được kéo cửa sổ (B2b)"
    );
    let up = shell.handle(&left_up(center), 10);
    let actions: Vec<_> = down.actions.into_iter().chain(up.actions).collect();
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, jx2_ui::UiAction::OpenScreen(name) if name == "help")),
        "nút vẫn phải phát OpenScreen(\\\"help\\\"), nhận {actions:?}"
    );
}

// ---------------------------------------------------------------------------
// Task-10-12 — B3: bất biến z-order modal/non-modal
// ---------------------------------------------------------------------------

#[test]
fn non_modals_opened_above_modal_still_reorder_on_click() {
    let mut shell = synthetic(vec![
        doc(0xA1, SCREEN_LEFT),
        doc(0xB2, SCREEN_RIGHT),
        doc(0xC3, SCREEN_MODAL),
    ]);
    // Mở modal trước, rồi mở 2 màn hình non-modal lên trên (mô phỏng mở trợ giúp
    // từ một hộp thoại modal).
    assert!(shell.open_modal(0xC3));
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert_eq!(hashes(&shell), vec![0xC3, 0xA1, 0xB2]);

    let down = shell.handle(&left_down(POINT_A), 0);
    let up = shell.handle(&left_up(POINT_A), 10);
    assert!(open_screen_action(&down, "a") || open_screen_action(&up, "a"));
    assert_eq!(
        hashes(&shell),
        vec![0xC3, 0xB2, 0xA1],
        "A phải nổi lên trước B nhưng KHÔNG vượt qua modal C"
    );
}

#[test]
fn opening_same_hash_as_non_modal_then_modal_promotes_without_duplicating() {
    let mut shell = synthetic(vec![doc(0xA1, SCREEN_LEFT), doc(0xB2, SCREEN_RIGHT)]);
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert!(shell.open_modal(0xA1), "mở modal cùng hash phải thành công");
    assert_eq!(
        hashes(&shell),
        vec![0xB2, 0xA1],
        "bản non-modal được nâng thành modal và lên đỉnh, không nhân bản"
    );
    assert!(shell.screens()[1].modal);

    // Ngược lại: đang là modal thì gọi `open` không được hạ cấp/nhân bản.
    let mut other = synthetic(vec![doc(0xA1, SCREEN_LEFT)]);
    assert!(other.open_modal(0xA1));
    assert!(other.open(0xA1));
    assert_eq!(hashes(&other), vec![0xA1]);
    assert!(
        other.screens()[0].modal,
        "không được hạ cấp modal thành non-modal"
    );
}

// ---------------------------------------------------------------------------
// Task-10-12 — B4/B5: Esc huỷ kéo, pressed sạch, con trỏ không kẹt
// ---------------------------------------------------------------------------

#[test]
fn esc_during_window_drag_clears_pressed_state_on_root_and_resets_cursor() {
    let mut shell = synthetic(vec![doc(0xA1, DRAG_WINDOW)]);
    assert!(shell.open(0xA1));
    let root = shell.screens()[0].root;

    shell.handle(&left_down(PointI::new(20, 20)), 0);
    assert!(shell.screens()[0].tree.is_dragging());
    assert_eq!(shell.cursor(), CursorKind::SizeAll);
    assert_eq!(
        shell.screens()[0].tree.widget(root).unwrap().state,
        WidgetState::Pressed
    );

    let cancelled = shell.handle(&esc(), 10);
    assert_eq!(cancelled.closed, None, "Esc đang kéo chỉ huỷ kéo");
    assert!(!shell.screens()[0].tree.is_dragging());
    assert_eq!(
        shell.screens()[0].tree.pressed(),
        None,
        "không còn widget nào giữ pressed (B4)"
    );
    assert_ne!(
        shell.screens()[0].tree.widget(root).unwrap().state,
        WidgetState::Pressed,
        "root không được kẹt Pressed (B4: cancel_drag_and_capture xoá pressed sai thứ tự)"
    );
    assert_eq!(
        shell.cursor(),
        CursorKind::Arrow,
        "con trỏ phải cập nhật ngay sau Esc, không cần MouseMove (B5a)"
    );
    assert_eq!(hashes(&shell), vec![0xA1]);
}

const SCROLL_SCREEN: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=300\nHeight=320\nImage=bg.spr\n\
    [scrollData]\n._WndType=WndScrollBar\n._Parent=Main\n\
    Left=20\nTop=20\nWidth=15\nHeight=200\n\
    Min=0\nMax=100\nPageSize=10\nSlideBegin=0\nSlideEnd=200\n";

#[test]
fn scroll_drag_outside_window_keeps_size_all_cursor() {
    let mut shell = synthetic(vec![doc(0xA1, SCROLL_SCREEN)]);
    assert!(shell.open(0xA1));
    let bar = shell.screens()[0].tree.find("scrollData").unwrap();
    let bar_rect = shell.screens()[0].tree.widget(bar).unwrap().absolute;
    // Thumb ở đầu rãnh: khoảng (0..20) theo trục dọc.
    let grab = PointI::new(bar_rect.x + bar_rect.width / 2, bar_rect.y + 10);

    shell.handle(&left_down(grab), 0);
    assert_eq!(
        shell.cursor(),
        CursorKind::SizeAll,
        "đang kéo thumb ⇒ SizeAll"
    );

    // Rê chuột ra ngoài hẳn cửa sổ: vẫn phải giữ SizeAll (B5b).
    shell.handle(&move_to(PointI::new(900, 700)), 16);
    assert_eq!(
        shell.cursor(),
        CursorKind::SizeAll,
        "kéo thumb ra ngoài biên vẫn phải SizeAll"
    );

    shell.handle(&left_up(PointI::new(900, 700)), 32);
    assert_ne!(
        shell.cursor(),
        CursorKind::SizeAll,
        "nhả chuột ⇒ hết SizeAll"
    );
}

// ---------------------------------------------------------------------------
// Task-10-12 — B6: tooltip đo bằng metrics + bóc thẻ rich-text, đọc $Tip mọi lớp
// ---------------------------------------------------------------------------

const TAGGED_TIP: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=320\nHeight=200\nImage=bg.spr\n\
    [TipBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
    Left=20\nTop=80\nWidth=140\nHeight=30\n$Label=tip\n\
    Font=12\n$Tip=<color=gold>Đóng</color>\n";

#[test]
fn tooltip_box_uses_text_metrics_and_strips_inline_color_tags() {
    let mut shell = synthetic(vec![doc(0xA1, TAGGED_TIP)]);
    assert!(shell.open(0xA1));
    shell.handle(&move_to(PointI::new(40, 90)), 1000);
    assert!(shell.tick(1500).redraw, "tooltip vừa hiện ⇒ redraw");

    let metrics = FixedMetrics { per_char: 10 };
    let list = shell.draw_list_with(1500, &metrics);
    let background = list
        .quads()
        .find(|quad| quad.tint == [18, 20, 28, 235])
        .expect("phải có nền tooltip");
    // "Đóng" = 4 ký tự (40 px + 2 * TOOLTIP_PADDING_X(6) = 52 px) clamps to TOOLTIP_MIN_WIDTH (156).
    assert_eq!(
        background.dst.width, 156,
        "hộp tooltip phải đo bằng metrics SAU khi bóc thẻ: {:?}",
        background.dst
    );
    assert!(
        list.texts().any(|cmd| cmd.text.contains("Đóng")),
        "vẫn phải vẽ chữ tooltip"
    );
}

#[test]
fn hover_on_edit_focus_still_syncs_button_hover_and_tooltip() {
    let mut shell = synthetic(vec![doc(0xA1, EDIT_AND_TIP)]);
    assert!(shell.open(0xA1));

    // Focus ô nhập.
    shell.handle(&left_down(PointI::new(30, 30)), 0);
    shell.handle(&left_up(PointI::new(30, 30)), 1);

    // Rê lên nút có $Tip trong khi ô nhập còn focus.
    let tip_button = shell.screens()[0].tree.find("TipBtn").unwrap();
    shell.handle(&move_to(PointI::new(40, 90)), 1000);
    assert_eq!(
        shell.screens()[0].tree.widget(tip_button).unwrap().state,
        WidgetState::Hover,
        "nút phải sáng Hover"
    );
    shell.tick(1500);
    assert!(
        shell.hovered_tip(1500).is_some(),
        "hover của nút phải đồng bộ với ButtonInteraction để tooltip hoạt động (B7b)"
    );
}

// ---------------------------------------------------------------------------
// Task-10-12 — B7c: nút thumb `[<bar>_Btn]` phải bám theo ScrollModel
// ---------------------------------------------------------------------------

const SCROLL_WITH_THUMB_BUTTON: &str = "[Main]\n\
    Left=0\nTop=0\nWidth=320\nHeight=320\nImage=bg.spr\n\
    [scrollData]\n._WndType=WndScrollBar\n._Parent=Main\n\
    Left=20\nTop=20\nWidth=15\nHeight=200\n\
    Min=0\nMax=100\nPageSize=10\nSlideBegin=0\nSlideEnd=200\n\
    [scrollData_Btn]\n._WndType=WndButton\n._Parent=Main\n\
    Left=0\nTop=0\nWidth=15\nHeight=15\nImage=thumb.spr\n";

fn quad_rect(shell: &DawnUiShell, widget: jx2_ui::WidgetId) -> RectI {
    shell
        .draw_list(0)
        .quads()
        .find(|quad| quad.widget == widget)
        .map(|quad| quad.dst)
        .expect("phải có quad của widget")
}

#[test]
fn scroll_bar_thumb_button_follows_model_and_replaces_solid_thumb() {
    let mut shell = synthetic(vec![doc(0xA1, SCROLL_WITH_THUMB_BUTTON)]);
    assert!(shell.open(0xA1));
    let bar = shell.screens()[0].tree.find("scrollData").unwrap();
    let button = shell.screens()[0].tree.find("scrollData_Btn").unwrap();
    let bar_rect = shell.screens()[0].tree.widget(bar).unwrap().absolute;

    // pos = 0, `SlideBegin = 0` ⇒ tâm nút tại mép trên thanh cuộn, nên khung nút bắt đầu
    // cao hơn `bar.y` đúng nửa chiều cao (RE `SetSlideBtnPos`: `y = offset - height/2`).
    // Trước đây nút bị vẽ ở góc trên-trái cửa sổ `(0, 0)` (Task-10-12 B7c).
    let at_top = quad_rect(&shell, button);
    assert_eq!(
        at_top,
        RectI::new(bar_rect.x, bar_rect.y - 15 / 2, 15, 15),
        "nút thumb phải canh TÂM tại đầu thanh cuộn"
    );
    assert_eq!(
        at_top.y + at_top.height / 2,
        bar_rect.y,
        "tâm nút đúng bằng mép trên thanh cuộn khi pos = 0 và SlideBegin = 0"
    );
    assert!(
        !shell
            .draw_list(0)
            .quads()
            .any(|quad| quad.widget == bar && quad.tint == [220, 220, 220, 255]),
        "đã có nút thumb thật thì không vẽ đè khối SOLID xám"
    );

    // Cuộn xuống ⇒ nút dời theo thumb.
    shell.handle(
        &UiEvent::Wheel {
            pos: PointI::new(bar_rect.x + 7, bar_rect.y + 100),
            delta: -1,
        },
        10,
    );
    let after = quad_rect(&shell, button);
    assert!(
        after.y > at_top.y,
        "cuộn xuống ⇒ nút thumb phải dời xuống: {at_top:?} → {after:?}"
    );
    assert_eq!(after.x, at_top.x, "không được lệch ngang khi cuộn dọc");
}

// ---------------------------------------------------------------------------
// Task-10-14 — S1 (làm lại): con lăn phải nằm TRONG rãnh, không ở góc cửa sổ
// ---------------------------------------------------------------------------

/// Dữ liệu thật `0x76CBE8C8`: `[menuList_Scroll]` là thanh cuộn **tổ hợp**
/// (không `._WndType`) đang **không cuộn được** (`Max=20`, `PageSize=20`).
///
/// `shell_76CBE8C8.png` trước đây có sprite con lăn ở góc `(8, 70)` (ngoài khung) vì
/// `draw_list_with` bỏ qua mọi thanh `!is_active()`. RE `SetValueRange`
/// (`VA 0x00717740`) chỉ ẩn con lăn khi **phạm vi rỗng** (`max - min <= 0`) ⇒ phải
/// hiện nó ở đầu rãnh (`SlideBegin=7`).
#[test]
fn left_list_thumb_is_drawn_inside_its_groove() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(RANKING));
    let tree = &shell.screens()[0].tree;
    let bar = tree.find("menuList_Scroll").expect("menuList_Scroll");
    let button = tree
        .find("menuList_Scroll_Btn")
        .expect("menuList_Scroll_Btn");
    let spec = jx2_ui::widgets::scroll::scroll_bar_spec(tree, bar).expect("thanh cuộn tổ hợp");
    assert!(
        !spec.model().is_active(),
        "Max=20 / PageSize=20 ⇒ không cuộn được (nhưng vẫn phải HIỆN con lăn)"
    );

    let bar_rect = tree.widget(bar).unwrap().absolute;
    let thumb = tree.widget(button).unwrap();
    assert_eq!(
        thumb.parent,
        Some(bar),
        "con lăn phải là con của thanh cuộn trên cây CPU"
    );
    assert!(
        !thumb.flags.contains(WidgetFlags::HIDDEN),
        "con lăn phải HIỆN (RE SetValueRange chỉ ẩn khi phạm vi rỗng)"
    );
    // Vị trí theo RE `SetSlideBtnPos` (`VA 0x00717020`): `offset = slide_begin +
    // pos*span/range` rồi đặt **TÂM** nút tại `offset` ⇒ mép trên = `offset - height/2`.
    // `pos = 0` ⇒ offset = `SlideBegin` = 7, `height = 15` ⇒ nút ở `bar.y + 0`.
    assert_eq!(
        thumb.absolute,
        RectI::new(
            bar_rect.x,
            bar_rect.y + spec.slide_begin - thumb.absolute.height / 2,
            15,
            15
        ),
        "con lăn phải canh TÂM tại `slide_begin` (không đặt mép trên, không ở góc (8, 70))"
    );
    assert_eq!(
        thumb.absolute.y + thumb.absolute.height / 2,
        bar_rect.y + spec.slide_begin,
        "tâm con lăn đúng bằng `bar.y + SlideBegin`"
    );
    // Rãnh và con lăn phải **cùng cột với hai nút mũi tên**.
    // Đây là bất biến User dùng để phát hiện lỗi: INI khai báo `[menuList_Scroll]`
    // `Left=90, Top=18` trong hệ `[menuList]` (16, 84) ⇒ thanh ở (106, 102); nếu hiểu
    // nhầm trong hệ `[Main]` (8, 70) thì thanh ở (98, 88) — lệch 8 px ngang.
    let up = tree.find("btnTreeScrollUp").expect("btnTreeScrollUp");
    let up_rect = tree.widget(up).unwrap().absolute;
    assert_eq!(
        bar_rect.x, up_rect.x,
        "cột của rãnh phải trùng cột nút mũi tên (106), không phải gốc `[Main]` + 90 = 98"
    );
    assert_eq!(thumb.absolute.x, up_rect.x, "con lăn phải cùng cột mũi tên");
    assert!(
        thumb.absolute.y < up_rect.bottom(),
        "với canh-tâm, mép trên nút nằm ngay dưới mũi tên (đè nhẹ lên đáy mũi tên là đúng \
         vì mũi tên vẽ SAU thanh cuộn): {:?} vs mũi tên {up_rect:?}",
        thumb.absolute
    );
    let list = shell.draw_list(0);
    let quad = list
        .quads()
        .find(|quad| quad.widget == button)
        .expect("con lăn phải được vẽ");
    assert_eq!(quad.dst, thumb.absolute, "CPU và GPU phải trùng khít");
    assert_eq!(
        shell.screens()[0]
            .tree
            .hit_test_interactive(thumb.absolute.center()),
        Some(button),
        "con lăn phải hover/click được ở đúng vị trí đã vẽ"
    );
    // Không còn quad nào của nút này ở góc cửa sổ.
    assert!(
        quad.dst.x >= bar_rect.x && quad.dst.y >= bar_rect.y,
        "không được vẽ ra ngoài thanh cuộn: {:?} vs {bar_rect:?}",
        quad.dst
    );
    // Vùng bấm phủ canvas `.spr` (17×25) chứ không chỉ widget 15×15.
    let hit = shell.screens()[0]
        .scrolls()
        .thumb_hit(bar)
        .expect("sync_tree phải ghi vùng bấm");
    assert!(
        hit.height >= thumb.absolute.height,
        "vùng bấm phải phủ ít nhất khung widget: {hit:?}"
    );
    assert!(
        hit.contains(PointI::new(
            thumb.absolute.x + 1,
            thumb.absolute.y + thumb.absolute.height - 1
        )),
        "vùng bấm phải phủ đáy widget: {hit:?}"
    );
}

/// Bất biến RE: kéo con lăn xuống hết rãnh thì tâm nút phải đi gần **toàn bộ** quãng rãnh
/// (`span = slide_end - slide_begin`), không phải `span - kích thước nút`; và vị trí luôn
/// đúng công thức `slide_begin + pos*span/range`.
#[test]
fn thumb_centre_travels_the_whole_track_when_dragged_to_the_end() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(RANKING));
    let bar = shell.screens()[0].tree.find("scrollListData").unwrap();
    let button = shell.screens()[0].tree.find("scrollListData_Btn").unwrap();
    let spec = jx2_ui::widgets::scroll::scroll_bar_spec(&shell.screens()[0].tree, bar)
        .expect("thanh cuộn");
    let bar_rect = shell.screens()[0].tree.widget(bar).unwrap().absolute;
    let span = spec.slide_end - spec.slide_begin;
    let range = (spec.max - spec.min).max(1);

    // pos = 0 ⇒ tâm ở `slide_begin`.
    let start = shell.screens()[0].tree.widget(button).unwrap().absolute;
    assert_eq!(
        start.y + start.height / 2,
        bar_rect.y + spec.slide_begin,
        "pos=0 ⇒ tâm ở đầu rãnh"
    );

    // Kéo con lăn xuống đáy rãnh bằng chuột thật (đi qua `handle` + `sync_tree`).
    let grab = PointI::new(start.x + 2, start.y + 2);
    shell.handle(&left_down(grab), 0);
    let bottom = PointI::new(bar_rect.x + 2, bar_rect.bottom() - 1);
    shell.handle(&move_to(bottom), 1);
    shell.handle(&left_up(bottom), 2);

    let pos = shell.screens()[0].scrolls().model(bar).unwrap().pos;
    let end = shell.screens()[0].tree.widget(button).unwrap().absolute;
    let expected_centre = bar_rect.y + spec.slide_begin + (pos - spec.min) * span / range;
    assert_eq!(
        end.y + end.height / 2,
        expected_centre,
        "vị trí phải đúng công thức RE: slide_begin + pos*span/range (pos={pos})"
    );
    let travelled = (end.y + end.height / 2) - (start.y + start.height / 2);
    // `max_pos = max - page` nên không chạm tuyệt đối `slide_end`; sai số tối đa
    // `span/range` (≈4 px). Điều quan trọng: **không** bị trừ kích thước nút (15 px).
    assert!(
        travelled >= span - span / range - 1,
        "quãng chạy phải gần đủ {span} px (không trừ 15 px kích thước nút), nhận {travelled}"
    );
    assert!(
        travelled > span - 15,
        "nếu trừ kích thước nút thì quãng chạy chỉ còn {} px, nhận {travelled}",
        span - 15
    );
}

// ---------------------------------------------------------------------------
// Task-10-14 — S1/S2/S3/S4/S5: Modal Z-order, Tooltip đa dòng, Nút thumb nửa dưới, Đồng bộ rebind
// ---------------------------------------------------------------------------

#[test]
fn clicking_modal_below_non_modal_help_keeps_help_on_top_and_interactive() {
    let mut shell = synthetic(vec![doc(0xC3, SCREEN_MODAL), doc(0xA1, SCREEN_LEFT)]);
    assert!(shell.open_modal(0xC3));
    assert!(shell.open(0xA1));
    assert_eq!(hashes(&shell), vec![0xC3, 0xA1]);
    let help_id = shell.screens()[1].id;
    assert!(shell.accepts_input(help_id));

    // Bấm vào vùng của modal C3 không bị Help A1 che (POINT_M)
    let _ = shell.handle(&left_down(POINT_M), 0);
    let _ = shell.handle(&left_up(POINT_M), 10);

    // BẤT BIẾN Z-ORDER 3: Modal C3 KHÔNG được nhảy vọt lên đè Help A1!
    assert_eq!(
        hashes(&shell),
        vec![0xC3, 0xA1],
        "modal C3 phải giữ nguyên vị trí, không đè lên Help A1 (Task-10-14 S2)"
    );
    assert!(
        shell.accepts_input(help_id),
        "Help A1 vẫn phải nhận được input sau khi click vào modal"
    );

    // Mở lại modal bằng open(0xC3) cũng không được đẩy C3 lên đè Help
    assert!(shell.open(0xC3));
    assert_eq!(hashes(&shell), vec![0xC3, 0xA1]);
    assert!(shell.accepts_input(help_id));
}

#[test]
fn multiline_rich_tooltip_renders_all_lines_without_raw_tags() {
    const MULTI_TIP: &str = "[Main]\n\
        Left=0\nTop=0\nWidth=320\nHeight=200\nImage=bg.spr\n\
        [TipBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
        Left=20\nTop=80\nWidth=140\nHeight=30\n$Label=tip\n\
        Font=12\n$Tip=<color=yellow>Dòng 1</color><enter>Dòng 2\n";

    let mut shell = synthetic(vec![doc(0xA1, MULTI_TIP)]);
    assert!(shell.open(0xA1));
    shell.handle(&move_to(PointI::new(40, 90)), 1000);
    assert!(shell.tick(1400).redraw, "tooltip vừa hiện ⇒ redraw");

    let metrics = FixedMetrics { per_char: 10 };
    let list = shell.draw_list_with(1400, &metrics);
    let cmd = list
        .texts()
        .find(|cmd| cmd.text.contains("Dòng 1"))
        .expect("phải có chữ tooltip");

    assert!(
        cmd.multiline,
        "tooltip đa dòng phải kích hoạt multiline: true"
    );
    assert_eq!(cmd.v_align, 0, "tooltip phải canh top v_align: 0");
    assert_eq!(
        cmd.row_space,
        jx2_ui::widgets::tooltip::TOOLTIP_ROW_SPACE,
        "tooltip phải dùng TOOLTIP_ROW_SPACE"
    );
    assert_eq!(
        cmd.text.as_ref(),
        "<color=yellow>Dòng 1</color><enter>Dòng 2",
        "append_tooltip phải giữ nguyên thẻ rich-text cho UiRenderer::text_vertices"
    );
    let parsed = jx2_text::RichText::parse(&cmd.text, &jx2_text::TextContext::default());
    let plain: String = parsed.spans.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(
        plain, "Dòng 1\nDòng 2",
        "thẻ <enter> phải chuyển thành ký tự xuống dòng: {plain:?}"
    );
}

#[test]
fn scroll_drag_suppresses_tooltip_updates() {
    const SCROLL_AND_TIP: &str = "[Main]\n\
        Left=0\nTop=0\nWidth=320\nHeight=200\n\
        [Bar]\n._WndType=WndScrollBar\n._Parent=Main\n\
        Left=10\nTop=10\nWidth=20\nHeight=100\nMin=0\nMax=100\nPageSize=10\n\
        [TipBtn]\n._WndType=WndLabeledBtn\n._Parent=Main\n\
        Left=50\nTop=10\nWidth=100\nHeight=30\n$Tip=Hello\n";

    let mut shell = synthetic(vec![doc(0xA1, SCROLL_AND_TIP)]);
    assert!(shell.open(0xA1));

    // Bắt đầu kéo thumb tại (20, 15)
    shell.handle(&left_down(PointI::new(20, 15)), 1000);
    assert!(
        shell.screens()[0].scrolls().is_dragging(),
        "phải đang kéo thanh cuộn"
    );

    // Di chuột sang nút có $Tip trong khi đang kéo thanh cuộn
    shell.handle(&move_to(PointI::new(80, 25)), 1100);
    shell.tick(1700);

    // Không được kích hoạt tooltip khi đang kéo thanh cuộn!
    assert!(
        shell.hovered_tip(1700).is_none(),
        "kéo thanh cuộn phải chặn cập nhật tooltip (Task-10-14 S3)"
    );
}

/// Bấm vào **nửa dưới sprite** (cao 25 px) của con lăn phải bắt đầu kéo, không nhảy trang.
///
/// Đi qua đúng tầng lắp ráp `DawnUiShell` (có `SpriteDimensions`) để vùng bấm được tính từ
/// canvas `.spr` trong `sync_tree` — không dùng hằng số và không tự gọi `sync_tree(None)`
/// (khi đó vùng bấm chỉ còn 15 px và test sẽ đo sai thứ cần đo).
#[test]
fn clicking_lower_half_of_tall_thumb_sprite_drags_instead_of_page_jumping() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(RANKING));
    let bar_id = shell.screens()[0]
        .tree
        .find("scrollListData")
        .expect("scrollListData");
    let button_id = shell.screens()[0]
        .tree
        .find("scrollListData_Btn")
        .expect("scrollListData_Btn");
    let thumb = shell.screens()[0].tree.widget(button_id).unwrap().absolute;
    let hit = shell.screens()[0]
        .scrolls()
        .thumb_hit(bar_id)
        .expect("sync_tree phải ghi vùng bấm từ canvas `.spr`");
    assert!(
        hit.height > thumb.height,
        "vùng bấm phải cao hơn khung widget 15 px nhờ canvas sprite: hit={hit:?}, widget={thumb:?}"
    );

    // Điểm nằm ngoài khung widget 15 px nhưng trong canvas sprite 25 px.
    let click_point = PointI::new(thumb.x + 5, thumb.y + thumb.height + 4);
    assert!(
        hit.contains(click_point),
        "điểm bấm phải nằm trong vùng bấm"
    );
    let initial_pos = shell.screens()[0].scrolls().model(bar_id).unwrap().pos;

    shell.handle(&left_down(click_point), 0);

    assert!(
        shell.screens()[0].scrolls().is_dragging(),
        "bấm nửa dưới của sprite con chạy phải bắt đầu kéo thumb (Task-10-14 S1)"
    );
    assert_eq!(
        shell.screens()[0].scrolls().model(bar_id).unwrap().pos,
        initial_pos,
        "không được rơi vào nhánh nhảy trang PageStep"
    );
    shell.handle(&left_up(click_point), 10);
}

#[test]
fn set_sprite_dimensions_after_open_updates_scrollbars_and_thumb_buttons() {
    let Some(pak) = open_ui_pak() else { return };
    let loader = LayoutLoader::from_pak(&pak);
    let mut shell = shell(loader);

    // Mở màn hình RANKING TRƯỚC KHI gắn sprite dimensions
    assert!(shell.open(RANKING));
    let bar_id = shell.screens()[0]
        .tree
        .find("scrollListData")
        .expect("scrollListData");
    let button_id = shell.screens()[0]
        .tree
        .find("scrollListData_Btn")
        .expect("scrollListData_Btn");
    let bar_rect = shell.screens()[0].tree.widget(bar_id).unwrap().absolute;

    // Cuộn một đoạn qua lăn chuột
    let wheel_point = PointI::new(bar_rect.x + 5, bar_rect.y + 5);
    shell.handle(
        &UiEvent::Wheel {
            pos: wheel_point,
            delta: -1,
        },
        0,
    );

    let pos_before = shell.screens()[0].scrolls().model(bar_id).unwrap().pos;
    assert!(pos_before > 0, "lăn chuột phải tăng pos");

    // Gắn sprite dimensions và resize sau khi đã mở màn hình
    let Some(dimensions) = PakSpriteSource::from_data_dir(Path::new(CLIENT_DATA_DIR)).ok() else {
        return;
    };
    shell.set_sprite_dimensions(Box::new(dimensions));
    shell.resize((1024, 768));

    // Kiểm chứng: pos vẫn bảo toàn, không bị reset về 0 (S5)
    let screen_after = &shell.screens()[0];
    let pos_after = screen_after.scrolls().model(bar_id).unwrap().pos;
    assert_eq!(
        pos_after, pos_before,
        "set_sprite_dimensions muộn và resize phải bảo toàn vị trí pos đang cuộn (Task-10-14 S5)"
    );

    // Con chạy <bar>_Btn vẫn được đồng bộ toạ độ trên UiTree
    let thumb_widget = screen_after.tree.widget(button_id).unwrap();
    assert!(
        !thumb_widget.is_hidden(),
        "con lăn vẫn phải hiển thị sau rebind"
    );
}

#[test]
fn set_scroll_range_keeps_props_and_model_in_sync_and_reaches_slide_end() {
    const SCROLL_DOC: &str = "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=200\n\
        [Bar]\n._WndType=WndScrollBar\n._Parent=Main\n\
        Left=10\nTop=10\nWidth=15\nHeight=100\n\
        Min=0\nMax=10\nPageSize=1\nSlideBegin=5\nSlideEnd=95\nType=1\n\
        [Bar_Btn]\n._WndType=WndButton\n._Parent=Bar\n\
        Left=0\nTop=0\nWidth=15\nHeight=15\n";

    #[derive(Default)]
    struct FixedBarDims;
    impl jx2_ui::render::SpriteDimensions for FixedBarDims {
        fn canvas_size(&mut self, _key_hash: u32) -> Option<(u16, u16)> {
            Some((17, 25))
        }
    }

    let mut shell = synthetic(vec![doc(0xA1, SCROLL_DOC)]);
    shell.set_sprite_dimensions(Box::new(FixedBarDims));
    assert!(shell.open(0xA1));

    let screen_id = shell.screens()[0].id;
    let bar = shell.screens()[0].tree.find("Bar").unwrap();
    let btn = shell.screens()[0].tree.find("Bar_Btn").unwrap();
    let bar_rect = shell.screens()[0].tree.widget(bar).unwrap().absolute;

    // Give Bar_Btn an Image= prop so FixedBarDims provides 17x25 canvas size.
    shell.screens_mut()[0]
        .tree
        .widget_mut(btn)
        .unwrap()
        .props
        .insert("Image", jx2_ui::layout::RawValue::text("thumb.spr"));

    // Empty range (0..=0, page=0) hides thumb and updates widget props + model.
    assert!(shell.set_scroll_range(screen_id, bar, 0, 0, 0, 0));
    {
        let screen = &shell.screens()[0];
        let spec = jx2_ui::widgets::scroll::scroll_bar_spec(&screen.tree, bar).unwrap();
        let model = screen.scrolls().model(bar).unwrap();
        assert_eq!((spec.min, spec.max, spec.page), (0, 0, 0));
        assert_eq!((model.min, model.max, model.page, model.pos), (0, 0, 0, 0));
        assert!(screen.tree.widget(btn).unwrap().is_hidden());
        let hit = screen.scrolls().thumb_hit(bar).unwrap();
        assert_eq!((hit.width, hit.height), (17, 25));
    }

    // Active range (0..=3, page=0, pos=3) shows thumb and places its center at slide_end.
    assert!(shell.set_scroll_range(screen_id, bar, 0, 3, 0, 3));
    {
        let screen = &shell.screens()[0];
        let spec = jx2_ui::widgets::scroll::scroll_bar_spec(&screen.tree, bar).unwrap();
        let model = screen.scrolls().model(bar).unwrap();
        let thumb = screen.tree.widget(btn).unwrap();
        assert_eq!((spec.min, spec.max, spec.page), (0, 3, 0));
        assert_eq!((model.min, model.max, model.page, model.pos), (0, 3, 0, 3));
        assert!(!thumb.is_hidden());
        assert_eq!(
            thumb.absolute.y + thumb.absolute.height / 2,
            bar_rect.y + 95
        );
    }

    // Calling OpenScreen::set_scroll_range with dimensions=None preserves thumb_hit canvas size,
    // and rebinding from UiTree preserves the updated range.
    shell.screens_mut()[0].set_scroll_range(bar, 0, 3, 0, 1, None);
    {
        let screen = &shell.screens()[0];
        let hit = screen.scrolls().thumb_hit(bar).unwrap();
        assert_eq!((hit.width, hit.height), (17, 25));
        let mut rebound = jx2_ui::widgets::scroll::ScrollInteraction::new();
        rebound.rebind(&screen.tree);
        let rebound_model = rebound.model(bar).unwrap();
        assert_eq!(
            (rebound_model.min, rebound_model.max, rebound_model.page),
            (0, 3, 0)
        );
    }
}

#[test]
fn hidden_scrollbar_and_hidden_ancestor_do_not_shadow_visible_scrollbar() {
    const OVERLAPPING_TABS: &str = "[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=200\n\
        [PageA]\n._Parent=Main\nLeft=0\nTop=0\nWidth=100\nHeight=200\nHide=1\n\
        [PageA_Scroll]\n._WndType=WndScrollBar\n._Parent=PageA\n\
        Left=10\nTop=10\nWidth=15\nHeight=100\n\
        Min=0\nMax=4\nPageSize=0\nSlideBegin=5\nSlideEnd=95\nType=1\n\
        [PageA_Scroll_Btn]\n._WndType=WndButton\n._Parent=PageA_Scroll\n\
        Left=0\nTop=0\nWidth=15\nHeight=15\n\
        [PageB]\n._Parent=Main\nLeft=0\nTop=0\nWidth=100\nHeight=200\n\
        [PageB_Scroll]\n._WndType=WndScrollBar\n._Parent=PageB\n\
        Left=10\nTop=10\nWidth=15\nHeight=100\n\
        Min=0\nMax=4\nPageSize=0\nSlideBegin=5\nSlideEnd=95\nType=1\n\
        [PageB_Scroll_Btn]\n._WndType=WndButton\n._Parent=PageB_Scroll\n\
        Left=0\nTop=0\nWidth=15\nHeight=15\n";

    let mut shell = synthetic(vec![doc(0xA2, OVERLAPPING_TABS)]);
    assert!(shell.open(0xA2));
    let bar_a = shell.screens()[0].tree.find("PageA_Scroll").unwrap();
    let bar_b = shell.screens()[0].tree.find("PageB_Scroll").unwrap();
    let btn_b = shell.screens()[0].tree.find("PageB_Scroll_Btn").unwrap();

    // Track click below thumb must route to visible PageB_Scroll, not hidden PageA_Scroll.
    shell.handle(&left_down(PointI::new(17, 80)), 10);
    shell.handle(&left_up(PointI::new(17, 80)), 12);
    assert_eq!(shell.screens()[0].scrolls().model(bar_a).unwrap().pos, 0);
    assert_eq!(shell.screens()[0].scrolls().model(bar_b).unwrap().pos, 1);

    // Drag PageB_Scroll_Btn to bottom of track.
    let thumb_b = shell.screens()[0].tree.widget(btn_b).unwrap().absolute;
    shell.handle(&left_down(thumb_b.center()), 20);
    shell.handle(&move_to(PointI::new(17, 108)), 22);
    shell.handle(&left_up(PointI::new(17, 108)), 24);
    assert_eq!(shell.screens()[0].scrolls().model(bar_a).unwrap().pos, 0);
    assert_eq!(shell.screens()[0].scrolls().model(bar_b).unwrap().pos, 4);

    // Wheel over scrollbar skips hidden PageA_Scroll and scrolls PageB_Scroll.
    shell.handle(
        &UiEvent::Wheel {
            pos: PointI::new(17, 50),
            delta: 1,
        },
        30,
    );
    assert_eq!(shell.screens()[0].scrolls().model(bar_a).unwrap().pos, 0);
    assert_eq!(shell.screens()[0].scrolls().model(bar_b).unwrap().pos, 3);
}
