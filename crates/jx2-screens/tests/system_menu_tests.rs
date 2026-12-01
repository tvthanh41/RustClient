use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_screens::host::{startup_shell, ScreenHost, STARTUP_HASH};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, LayoutDoc, LayoutLoader};

#[path = "support/panel_backdrop.rs"]
mod panel_backdrop;
use panel_backdrop::assert_panel_backdrop;

const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const VIEWPORT: (u32, u32) = (800, 600);

fn screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
}

fn drawn_texts(host: &ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> Vec<String> {
    host.draw_list(now_ms, metrics)
        .texts()
        .map(|cmd| cmd.text.to_string())
        .collect()
}

fn system_menu_doc() -> LayoutDoc {
    startup_shell(VIEWPORT)
        .loader()
        .by_hash(SYSTEM_MENU_HASH)
        .cloned()
        .expect("system menu layout should be registered in startup_shell")
}

fn synthetic_shell(docs: Vec<LayoutDoc>) -> DawnUiShell {
    let mut all_docs = vec![system_menu_doc()];
    all_docs.extend(docs);
    DawnUiShell::new(
        LayoutLoader::from_docs(all_docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    )
}

fn esc_down(is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown {
        code: KeyCode::Escape,
        is_repeat,
    }
}

fn esc_up() -> InputEvent {
    InputEvent::KeyUp {
        code: KeyCode::Escape,
    }
}

#[test]
fn escape_arbitrates_shell_before_menu() {
    let metrics = FixedMetrics { per_char: 8 };
    let mut now = 10u32;
    let mut next_ts = || {
        now += 10;
        now
    };

    // 1. Registration & toggle
    let mut host = ScreenHost::new(VIEWPORT, startup_shell(VIEWPORT));
    assert_eq!(screen_hashes(&host), vec![STARTUP_HASH]);
    assert_panel_backdrop(&host, 0, &metrics, STARTUP_HASH, "READY");

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.closed, Some(STARTUP_HASH));
    assert!(screen_hashes(&host).is_empty());

    let res = host.handle_input(&esc_down(true), next_ts(), &metrics);
    assert!(res.consumed);
    assert!(screen_hashes(&host).is_empty());

    let res = host.handle_input(&esc_up(), next_ts(), &metrics);
    assert_eq!(res.opened, None);
    assert!(screen_hashes(&host).is_empty());

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.opened, Some(SYSTEM_MENU_HASH));
    assert!(res.consumed);
    assert!(res.redraw);
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);
    let menu_screen = &host.shell().screens()[0];
    assert!(menu_screen.modal);
    assert!(menu_screen.closable);
    assert_panel_backdrop(&host, next_ts(), &metrics, SYSTEM_MENU_HASH, "SYSTEM MENU");
    let texts = drawn_texts(&host, next_ts(), &metrics);
    assert!(texts.iter().any(|t| t == "SYSTEM MENU"));
    assert!(texts.iter().any(|t| t == "ESC TO RESUME"));

    let res = host.handle_input(&esc_down(true), next_ts(), &metrics);
    assert!(res.consumed);
    assert_eq!(res.closed, None);
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.closed, Some(SYSTEM_MENU_HASH));
    assert!(screen_hashes(&host).is_empty());
    let texts = drawn_texts(&host, next_ts(), &metrics);
    assert!(!texts.iter().any(|t| t == "SYSTEM MENU"));
    assert!(!texts.iter().any(|t| t == "ESC TO RESUME"));

    // 2a. LIFO modal + non-modal close before empty-stack menu open
    let win_a1 = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=120\n",
        0xA1,
    );
    let win_b2 = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=120\n",
        0xB2,
    );
    let mut shell = synthetic_shell(vec![win_a1, win_b2]);
    assert!(shell.open(0xA1));
    assert!(shell.open_modal(0xB2));
    let mut host = ScreenHost::new(VIEWPORT, shell);

    let res = host.handle_input(&esc_down(true), next_ts(), &metrics);
    assert!(res.consumed);
    assert_eq!(screen_hashes(&host), vec![0xA1, 0xB2]);

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.closed, Some(0xB2));
    assert_eq!(res.opened, None);
    assert_eq!(screen_hashes(&host), vec![0xA1]);

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.closed, Some(0xA1));
    assert_eq!(res.opened, None);
    assert!(screen_hashes(&host).is_empty());

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(res.opened, Some(SYSTEM_MENU_HASH));
    assert_eq!(screen_hashes(&host), vec![SYSTEM_MENU_HASH]);

    // 2b. Edit focus precedence
    let edit_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=120\n\
          [Input]\n._WndType=WndEdit\n._Parent=Main\nLeft=20\nTop=20\nWidth=100\nHeight=22\n$Text=abc\n",
        0xA1,
    );
    let mut shell = synthetic_shell(vec![edit_doc]);
    assert!(shell.open(0xA1));
    let mut host = ScreenHost::new(VIEWPORT, shell);

    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (30.0, 30.0),
        },
        next_ts(),
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (30.0, 30.0),
        },
        next_ts(),
        &metrics,
    );
    assert!(host.shell().has_focused_edit());

    let res = host.handle_input(&esc_down(true), next_ts(), &metrics);
    assert!(res.consumed);
    assert!(host.shell().has_focused_edit());

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert!(res.consumed);
    assert!(!host.shell().has_focused_edit());
    assert_eq!(screen_hashes(&host), vec![0xA1]);
    assert_eq!(res.closed, None);
    assert_eq!(res.opened, None);

    // 2c. Drag capture precedence
    let drag_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=120\nMoveable=1\n",
        0xA1,
    );
    let mut shell = synthetic_shell(vec![drag_doc]);
    assert!(shell.open(0xA1));
    let mut host = ScreenHost::new(VIEWPORT, shell);

    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (20.0, 20.0),
        },
        next_ts(),
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (50.0, 35.0),
            logical: (50.0, 35.0),
        },
        next_ts(),
        &metrics,
    );
    let root_pos = |h: &ScreenHost| {
        let s = &h.shell().screens()[0];
        let r = s.tree.widget(s.root).unwrap().local;
        (r.x, r.y)
    };
    assert_eq!(root_pos(&host), (30, 15));

    let res = host.handle_input(&esc_down(true), next_ts(), &metrics);
    assert!(res.consumed);
    assert_eq!(root_pos(&host), (30, 15));

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert!(res.consumed);
    assert_eq!(root_pos(&host), (30, 15));
    assert_eq!(screen_hashes(&host), vec![0xA1]);
    assert_eq!(res.closed, None);
    assert_eq!(res.opened, None);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (70.0, 55.0),
            logical: (70.0, 55.0),
        },
        next_ts(),
        &metrics,
    );
    assert_eq!(root_pos(&host), (30, 15));

    // 2d. Non-closable top screen
    let non_closable_doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=200\nHeight=120\n",
        0xA1,
    );
    let mut shell = synthetic_shell(vec![non_closable_doc]);
    assert!(shell.open_full(0xA1, false, false));
    let mut host = ScreenHost::new(VIEWPORT, shell);

    let res = host.handle_input(&esc_down(false), next_ts(), &metrics);
    assert_eq!(screen_hashes(&host), vec![0xA1]);
    assert_eq!(res.closed, None);
    assert_eq!(res.opened, None);
}
