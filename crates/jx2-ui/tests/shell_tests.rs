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
    assert_eq!(shell.hovered_tip(1499), None, "chưa đủ 500 ms");
    // `tick` phải báo cần vẽ lại đúng lúc tooltip vượt ngưỡng.
    let ticked = shell.tick(1500);
    assert!(ticked.redraw, "tooltip vừa hiện ⇒ redraw");
    let tip = shell
        .hovered_tip(1500)
        .expect("tooltip phải hiện sau 500 ms hover");
    let list = shell.draw_list(1500);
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
    // "Đóng" = 4 ký tự ⇒ 4*10 + 2*TOOLTIP_PADDING_X(4) = 48. Nếu đo cả thẻ
    // `<color=gold></color>` thì bề rộng sẽ lớn hơn rất nhiều.
    assert_eq!(
        background.dst.width, 48,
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
// Task-10-14 — S1: `<bar>_Btn` do **CPU** sở hữu (không còn nút ma ở góc cửa sổ)
// ---------------------------------------------------------------------------

/// Thanh cuộn tổ hợp + thanh cuộn không hoạt động trên dữ liệu thật `0x76CBE8C8`.
#[test]
fn ranking_composite_and_active_scroll_buttons_have_no_ghost_at_origin() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(RANKING));
    let tree = &shell.screens()[0].tree;

    // (1) `[menuList_Scroll]` không khai báo `._WndType` vẫn phải được nhận là thanh
    //     cuộn, và `[menuList_Scroll_Btn]` phải là CON của nó (RE `VA 0x00717180`).
    let menu_bar = tree.find("menuList_Scroll").expect("menuList_Scroll");
    let menu_button = tree
        .find("menuList_Scroll_Btn")
        .expect("menuList_Scroll_Btn");
    assert_eq!(
        tree.widget(menu_button).unwrap().parent,
        Some(menu_bar),
        "nút con chạy phải là con của thanh cuộn trên cây CPU"
    );
    assert!(
        jx2_ui::widgets::scroll::is_scroll_bar(tree, menu_bar),
        "thanh cuộn tổ hợp (không `._WndType`) phải được nhận diện"
    );
    // Toạ độ tuyệt đối của thanh không đổi sau khi chuẩn hoá cha–con.
    assert_eq!(
        tree.widget(menu_bar).unwrap().absolute,
        RectI::new(98, 88, 15, 263),
        "chuẩn hoá cha–con không được dời thanh cuộn"
    );

    // (2) Thanh `[menuList_Scroll]` không cuộn được (Max=20, PageSize=20) ⇒ nút bị ẨN
    //     theo `AutoHideSlideButton` mặc định = 1 (RE `VA 0x0071722d`).
    assert!(
        tree.widget(menu_button)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN),
        "nút của thanh cuộn không hoạt động phải bị ẩn"
    );
    let list = shell.draw_list(0);
    assert!(
        !list.quads().any(|quad| quad.widget == menu_button),
        "nút bị ẩn không được phát sinh UiQuad (trước đây là rác tại (8, 70))"
    );
    assert!(
        shell.screens()[0]
            .tree
            .hit_test_interactive(PointI::new(12, 75))
            .is_none(),
        "góc (12,75) không còn control nào (trước đây là nút con chạy ma)"
    );

    // (3) Thanh đang hoạt động: nút nằm đúng rãnh, kích thước theo `.spr` thật (17×25),
    //     và `widget.absolute` trùng khít `UiQuad.dst`.
    let bar = tree.find("scrollListData").expect("scrollListData");
    let button = tree.find("scrollListData_Btn").expect("scrollListData_Btn");
    let bar_rect = shell.screens()[0].tree.widget(bar).unwrap().absolute;
    let button_rect = shell.screens()[0].tree.widget(button).unwrap().absolute;
    assert_eq!(
        button_rect.y,
        bar_rect.y + 7,
        "nút phải neo tại `SlideBegin=7` của rãnh"
    );
    assert_eq!(button_rect.x, bar_rect.x, "canh mép thanh cuộn");
    assert_eq!(
        button_rect.height, 25,
        "chiều cao lấy từ `.spr` thật (17×25), không phải 15 khai báo trong INI"
    );
    let quad = list
        .quads()
        .find(|quad| quad.widget == button)
        .expect("nút đang hoạt động phải được vẽ");
    assert_eq!(
        quad.dst, button_rect,
        "CPU (`widget.absolute`) và GPU (`UiQuad.dst`) phải trùng khít"
    );
    assert!(
        !list
            .quads()
            .any(|quad| quad.widget == bar && quad.tint == [220, 220, 220, 255]),
        "đã có nút con chạy thật thì không vẽ khối SOLID"
    );
}

/// Bấm **nửa dưới** sprite con chạy (ngoài `thumb_range` cũ 8–15 px) phải kéo thumb.
#[test]
fn clicking_lower_half_of_tall_thumb_sprite_drags_instead_of_page_jumping() {
    let Some(loader) = loader() else { return };
    let Some(mut shell) = real_shell(loader) else {
        return;
    };
    assert!(shell.open(RANKING));
    let button = shell.screens()[0].tree.find("scrollListData_Btn").unwrap();
    let rect = shell.screens()[0].tree.widget(button).unwrap().absolute;
    // Điểm nằm trong sprite (25 px) nhưng **ngoài** `thumb_range` cũ (8..15).
    let grab = PointI::new(rect.center().x, rect.bottom() - 2);
    let before = quad_rect(&shell, button);

    // Rê chuột lên con chạy ⇒ nút thật phải sáng `Hover` (trước đây nút nằm ở (8,70)
    // nên không bao giờ nhận trạng thái này).
    shell.handle(&move_to(rect.center()), 0);
    assert_eq!(
        shell.screens()[0].tree.widget(button).unwrap().state,
        WidgetState::Hover,
        "con chạy thật phải nhận hover (OverFrame)"
    );

    shell.handle(&left_down(grab), 1);
    assert_eq!(
        shell.screens()[0].tree.widget(button).unwrap().state,
        WidgetState::Pressed,
        "nhấn lên con chạy thật phải vào DownFrame"
    );
    assert_eq!(
        shell.cursor(),
        CursorKind::SizeAll,
        "phải BẮT ĐẦU KÉO thumb, không nhảy trang (PageStep)"
    );
    assert_eq!(
        quad_rect(&shell, button),
        before,
        "vừa nhấn chưa di chuyển ⇒ vị trí con chạy không đổi"
    );

    shell.handle(&move_to(PointI::new(grab.x, grab.y + 12)), 16);
    let after = quad_rect(&shell, button);
    assert!(
        after.y > before.y,
        "kéo xuống ⇒ con chạy dời xuống: {:?} → {after:?}",
        before
    );
    shell.handle(&left_up(PointI::new(grab.x, grab.y + 12)), 32);
    assert_ne!(shell.cursor(), CursorKind::SizeAll, "nhả chuột ⇒ hết kéo");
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

    // pos = 0 ⇒ thumb ở đầu rãnh: nút phải nằm tại đúng góc thanh cuộn, không phải
    // góc trên-trái cửa sổ (0,0) và không lệch ngang.
    let at_top = quad_rect(&shell, button);
    assert_eq!(
        at_top,
        RectI::new(bar_rect.x, bar_rect.y, 15, 15),
        "nút thumb phải bám đầu thanh cuộn (trước đây vẽ ở góc trên-trái cửa sổ)"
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
