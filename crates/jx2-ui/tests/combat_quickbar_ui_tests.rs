use jx2_app::input::MouseButton;
use jx2_app::keycodes::KeyCode;
use jx2_combat::{QuickBarSlotEntry, QuickBarSlotView, QUICKBAR_COLS};
use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    parse_layout, DawnUiShell, Modifiers, PointI, QuickBarHudModel, RectI, SpriteKey, UiEvent,
    WidgetId,
};

fn shell_from_ini(ini: &str) -> DawnUiShell {
    let doc = parse_layout(ini.as_bytes(), 0x1234_5678);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0x1234_5678));
    shell
}

fn shell_with_screen_and_edit() -> DawnUiShell {
    shell_from_ini(
        "\
[Main]
._WndType=WndWindow
Left=10
Top=10
Width=200
Height=120

[Input]
._WndType=WndEdit
._Parent=Main
Left=20
Top=20
Width=140
Height=24
MaxLen=32
",
    )
}

#[test]
fn shell_handle_sets_consumed_and_tracks_focused_edit() {
    let mut shell = shell_with_screen_and_edit();

    // Key and TextInput do not consume input when no edit control is focused.
    let key_unfocused = shell.handle(
        &UiEvent::Key {
            code: KeyCode::KeyA,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        5,
    );
    assert!(!key_unfocused.consumed);
    assert!(!shell.has_focused_edit());

    let text_unfocused = shell.handle(&UiEvent::TextInput("x".to_string()), 6);
    assert!(!text_unfocused.consumed);
    assert!(!shell.has_focused_edit());

    // Clicking empty viewport background does not consume input.
    let bg_click = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(500, 500),
            button: MouseButton::Left,
        },
        10,
    );
    assert!(!bg_click.consumed);
    assert!(!shell.is_input_consumed_at(PointI::new(500, 500)));
    assert!(!shell.has_focused_edit());

    // Clicking inside the open screen widget consumes input.
    let panel_click = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(15, 15),
            button: MouseButton::Left,
        },
        20,
    );
    assert!(panel_click.consumed);
    assert!(shell.is_input_consumed_at(PointI::new(15, 15)));
    assert!(!shell.has_focused_edit());

    // Clicking the edit control focuses it and consumes input.
    let edit_click = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(40, 35),
            button: MouseButton::Left,
        },
        30,
    );
    assert!(edit_click.consumed);
    assert!(shell.has_focused_edit());

    // Typing while edit is focused consumes text input.
    let typed = shell.handle(&UiEvent::TextInput("a".to_string()), 40);
    assert!(typed.consumed);
    assert!(shell.has_focused_edit());

    // Pressing Escape blurs the edit without closing the screen.
    let esc = shell.handle(
        &UiEvent::Key {
            code: KeyCode::Escape,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        50,
    );
    assert!(esc.consumed);
    assert_eq!(esc.closed, None);
    assert!(!shell.has_focused_edit());

    // Subsequent Key / TextInput return consumed == false once the edit is blurred.
    let key_after_blur = shell.handle(
        &UiEvent::Key {
            code: KeyCode::KeyA,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        60,
    );
    assert!(!key_after_blur.consumed);

    let text_after_blur = shell.handle(&UiEvent::TextInput("b".to_string()), 70);
    assert!(!text_after_blur.consumed);
}

#[test]
fn shell_handle_consumes_modal_and_ignores_focus_lost() {
    let doc = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=200\nHeight=120\n",
        0x2233_4455,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_modal(0x2233_4455));

    let bg = PointI::new(500, 500);
    assert!(shell.is_input_consumed_at(bg));

    let bg_click = shell.handle(
        &UiEvent::MouseDown {
            pos: bg,
            button: MouseButton::Left,
        },
        10,
    );
    assert!(bg_click.consumed);

    let bg_move = shell.handle(&UiEvent::MouseMove { pos: bg }, 20);
    assert!(bg_move.consumed);

    let key = shell.handle(
        &UiEvent::Key {
            code: KeyCode::KeyA,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        30,
    );
    assert!(key.consumed);

    let focus_lost = shell.handle(&UiEvent::FocusLost, 40);
    assert!(!focus_lost.consumed);
}

#[test]
fn shell_handle_transparent_widgets_pass_through_except_opaque_children() {
    let mut shell = shell_from_ini(
        "\
[Main]
._WndType=WndWindow
Left=0
Top=0
Width=200
Height=200
Virtual=1

[PenLayer]
._WndType=WndImage
._Parent=Main
Left=10
Top=10
Width=80
Height=80
Penetrable=1

[OpaqueInPen]
._WndType=WndImage
._Parent=PenLayer
Left=10
Top=10
Width=30
Height=30

[OpaqueChild]
._WndType=WndImage
._Parent=Main
Left=120
Top=20
Width=40
Height=40
",
    );

    // Virtual root area outside children passes through.
    let virtual_bg = PointI::new(150, 150);
    assert!(!shell.is_input_consumed_at(virtual_bg));
    assert!(
        !shell
            .handle(
                &UiEvent::MouseDown {
                    pos: virtual_bg,
                    button: MouseButton::Left,
                },
                10,
            )
            .consumed
    );

    // Penetrable child outside its own opaque child passes through.
    let pen_bg = PointI::new(15, 15);
    assert!(!shell.is_input_consumed_at(pen_bg));
    assert!(
        !shell
            .handle(
                &UiEvent::MouseDown {
                    pos: pen_bg,
                    button: MouseButton::Left,
                },
                20,
            )
            .consumed
    );

    // Opaque child inside Penetrable=1 still hits and consumes input.
    let opaque_in_pen = PointI::new(30, 30);
    assert!(shell.is_input_consumed_at(opaque_in_pen));
    assert!(
        shell
            .handle(
                &UiEvent::MouseDown {
                    pos: opaque_in_pen,
                    button: MouseButton::Left,
                },
                30,
            )
            .consumed
    );

    // Opaque child inside Virtual=1 still hits and consumes input.
    let opaque_child = PointI::new(130, 30);
    assert!(shell.is_input_consumed_at(opaque_child));
    assert!(
        shell
            .handle(
                &UiEvent::MouseDown {
                    pos: opaque_child,
                    button: MouseButton::Left,
                },
                40,
            )
            .consumed
    );
}

#[test]
fn shell_handle_consumes_active_drag_and_capture_outside_bounds() {
    let outside = PointI::new(650, 520);

    // 1. Moveable window drag moving and ending outside screen bounds.
    let mut drag_shell = shell_from_ini(
        "\
[Main]
._WndType=WndWindow
Left=10
Top=10
Width=120
Height=100
Moveable=1
",
    );
    assert!(
        drag_shell
            .handle(
                &UiEvent::MouseDown {
                    pos: PointI::new(20, 20),
                    button: MouseButton::Left,
                },
                10,
            )
            .consumed
    );
    assert!(drag_shell.screens()[0].tree.is_dragging());
    assert!(
        drag_shell
            .handle(&UiEvent::MouseMove { pos: outside }, 20)
            .consumed
    );
    let outside_moved = PointI::new(20, 20);
    assert!(!drag_shell.is_input_consumed_at(outside_moved));
    assert!(
        drag_shell
            .handle(
                &UiEvent::Wheel {
                    pos: outside_moved,
                    delta: 120,
                },
                25,
            )
            .consumed
    );
    assert!(
        drag_shell
            .handle(
                &UiEvent::MouseUp {
                    pos: outside_moved,
                    button: MouseButton::Left,
                },
                30,
            )
            .consumed
    );
    assert!(!drag_shell.screens()[0].tree.is_dragging());
    assert!(
        !drag_shell
            .handle(&UiEvent::MouseMove { pos: outside_moved }, 40)
            .consumed
    );

    // 2. Held button press/capture moving and releasing outside screen bounds.
    let mut btn_shell = shell_from_ini(
        "\
[Main]
._WndType=WndWindow
Left=10
Top=10
Width=120
Height=100

[Btn]
._WndType=WndButton
._Parent=Main
Left=10
Top=10
Width=60
Height=30
",
    );
    assert!(
        btn_shell
            .handle(
                &UiEvent::MouseDown {
                    pos: PointI::new(30, 30),
                    button: MouseButton::Left,
                },
                10,
            )
            .consumed
    );
    assert!(btn_shell.screens()[0].buttons().pressed().is_some());
    assert!(
        btn_shell
            .handle(&UiEvent::MouseMove { pos: outside }, 20)
            .consumed
    );
    assert!(
        btn_shell
            .handle(
                &UiEvent::Wheel {
                    pos: outside,
                    delta: -120,
                },
                25,
            )
            .consumed
    );
    assert!(
        btn_shell
            .handle(
                &UiEvent::MouseUp {
                    pos: outside,
                    button: MouseButton::Left,
                },
                30,
            )
            .consumed
    );
    assert!(btn_shell.screens()[0].buttons().pressed().is_none());
    assert!(
        !btn_shell
            .handle(&UiEvent::MouseMove { pos: outside }, 40)
            .consumed
    );

    // 3. Active scrollbar thumb drag moving and ending outside screen bounds.
    let mut scroll_shell = shell_from_ini(
        "\
[Main]
._WndType=WndWindow
Left=10
Top=10
Width=160
Height=140

[Scroll]
._WndType=WndScrollBar
._Parent=Main
Left=120
Top=10
Width=20
Height=100
Type=1
Min=0
Max=10
PageSize=2
SlideBegin=10
SlideEnd=90

[Scroll_Btn]
._WndType=WndButton
._Parent=Scroll
Left=0
Top=0
Width=20
Height=20
",
    );
    assert!(
        scroll_shell
            .handle(
                &UiEvent::MouseDown {
                    pos: PointI::new(135, 25),
                    button: MouseButton::Left,
                },
                10,
            )
            .consumed
    );
    assert!(scroll_shell.screens()[0].scrolls().is_dragging());
    assert!(
        scroll_shell
            .handle(
                &UiEvent::MouseMove {
                    pos: PointI::new(650, 70),
                },
                20,
            )
            .consumed
    );
    assert!(
        scroll_shell
            .handle(
                &UiEvent::MouseUp {
                    pos: PointI::new(650, 70),
                    button: MouseButton::Left,
                },
                30,
            )
            .consumed
    );
    assert!(!scroll_shell.screens()[0].scrolls().is_dragging());
    assert!(
        !scroll_shell
            .handle(&UiEvent::MouseMove { pos: outside }, 40)
            .consumed
    );
}

#[test]
fn quickbar_hud_model_builds_cooldown_quads() {
    let slot_rect = RectI::new(100, 500, 36, 40);
    let model = QuickBarHudModel {
        slot_rects: [slot_rect; QUICKBAR_COLS],
        widget: WidgetId::new(0, 0),
    };
    let scissor = RectI::new(0, 0, 800, 600);

    let ready_view = QuickBarSlotView {
        page: 0,
        col: 0,
        entry: Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 10,
        }),
        cooldown_fraction: 0.0,
    };
    let nan_cd_view = QuickBarSlotView {
        page: 0,
        col: 1,
        entry: None,
        cooldown_fraction: f32::NAN,
    };
    let negative_cd_view = QuickBarSlotView {
        page: 0,
        col: 1,
        entry: None,
        cooldown_fraction: -0.25,
    };
    assert!(model
        .build_cooldown_quads(&[ready_view, nan_cd_view, negative_cd_view], scissor)
        .is_empty());

    let half_cd_view = QuickBarSlotView {
        page: 0,
        col: 2,
        entry: Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 11,
        }),
        cooldown_fraction: 0.5,
    };
    let clamped_cd_view = QuickBarSlotView {
        page: 0,
        col: 3,
        entry: Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 0,
            entry_id: 12,
        }),
        cooldown_fraction: 1.5,
    };
    let out_of_bounds_view = QuickBarSlotView {
        page: 0,
        col: QUICKBAR_COLS as u8,
        entry: None,
        cooldown_fraction: 0.75,
    };

    let quads = model.build_cooldown_quads(
        &[
            ready_view,
            half_cd_view,
            clamped_cd_view,
            out_of_bounds_view,
        ],
        scissor,
    );
    assert_eq!(quads.len(), 2);

    let half_quad = &quads[0];
    assert_eq!(half_quad.key, SpriteKey::SOLID);
    assert_eq!(half_quad.dst.height, slot_rect.height / 2);
    assert_eq!(half_quad.dst.width, slot_rect.width);
    assert_eq!(half_quad.dst.x, slot_rect.x);
    assert_eq!(half_quad.dst.y, slot_rect.y + slot_rect.height / 2);
    assert_eq!(half_quad.tint, [0, 0, 0, 160]);
    assert_eq!(half_quad.scissor, scissor);
    assert!(half_quad.stretch);
    assert_eq!(half_quad.src, None);

    let clamped_quad = &quads[1];
    assert_eq!(clamped_quad.key, SpriteKey::SOLID);
    assert_eq!(clamped_quad.dst.height, slot_rect.height);
    assert_eq!(clamped_quad.dst.width, slot_rect.width);
    assert_eq!(clamped_quad.dst.x, slot_rect.x);
    assert_eq!(clamped_quad.dst.y, slot_rect.y);
    assert_eq!(clamped_quad.tint, [0, 0, 0, 160]);
    assert_eq!(clamped_quad.scissor, scissor);
    assert!(clamped_quad.stretch);
    assert_eq!(clamped_quad.src, None);
}

#[test]
fn quickbar_model_build_cooldown_sweeps_emits_legacy_tint_and_progress() {
    let slot_rect_0 = RectI::new(100, 500, 36, 36);
    let slot_rect_1 = RectI::new(140, 500, 36, 36);
    let slot_rect_2 = RectI::new(180, 500, 36, 36);
    let mut slot_rects = [RectI::new(0, 0, 0, 0); QUICKBAR_COLS];
    slot_rects[0] = slot_rect_0;
    slot_rects[1] = slot_rect_1;
    slot_rects[2] = slot_rect_2;
    let mut scissors = [RectI::new(0, 0, 0, 0); QUICKBAR_COLS];
    scissors[0] = RectI::new(100, 500, 36, 36);
    scissors[1] = RectI::new(140, 500, 36, 36);
    scissors[2] = RectI::new(180, 500, 36, 36);

    let model = QuickBarHudModel {
        slot_rects,
        widget: WidgetId::new(12, 0),
    };

    let views = [
        QuickBarSlotView {
            page: 0,
            col: 0,
            entry: None,
            cooldown_fraction: 0.0,
        },
        QuickBarSlotView {
            page: 0,
            col: 1,
            entry: Some(QuickBarSlotEntry {
                entry_type: 4,
                sub_param: 0,
                entry_id: 10,
            }),
            cooldown_fraction: 0.25,
        },
        QuickBarSlotView {
            page: 0,
            col: 2,
            entry: Some(QuickBarSlotEntry {
                entry_type: 4,
                sub_param: 0,
                entry_id: 11,
            }),
            cooldown_fraction: 1.0,
        },
        QuickBarSlotView {
            page: 0,
            col: QUICKBAR_COLS as u8,
            entry: None,
            cooldown_fraction: 0.5,
        },
    ];

    let sweeps = model.build_cooldown_sweeps(&views, &scissors);
    assert_eq!(sweeps.len(), 2);

    assert_eq!(sweeps[0].widget, WidgetId::new(12, 0));
    assert_eq!(sweeps[0].dst, slot_rect_1);
    assert_eq!(sweeps[0].scissor, scissors[1]);
    assert_eq!(sweeps[0].tint, [0, 0, 0, 128]);
    assert!((sweeps[0].progress - 0.75).abs() < 1e-6);

    assert_eq!(sweeps[1].widget, WidgetId::new(12, 0));
    assert_eq!(sweeps[1].dst, slot_rect_2);
    assert_eq!(sweeps[1].scissor, scissors[2]);
    assert_eq!(sweeps[1].tint, [0, 0, 0, 128]);
    assert!((sweeps[1].progress - 0.0).abs() < 1e-6);
}
