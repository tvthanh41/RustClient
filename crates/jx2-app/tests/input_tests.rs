use winit::dpi::PhysicalPosition;
use winit::event::{
    ElementState, Ime, MouseButton as WinitMouseButton, MouseScrollDelta, WindowEvent,
};
use winit::keyboard::{KeyCode as WinitCode, PhysicalKey};

use jx2_app::input::{InputEvent, InputPipeline, MouseButton, VirtualCanvas};
use jx2_app::keycodes::{from_winit_key, KeyCode};

#[test]
fn test_jx2_hotkeys_mapping() {
    let f_keys = [
        (WinitCode::F1, KeyCode::F1),
        (WinitCode::F2, KeyCode::F2),
        (WinitCode::F3, KeyCode::F3), // KUiAttrib (F3 Character)
        (WinitCode::F4, KeyCode::F4), // KUiBag (F4 Inventory)
        (WinitCode::F5, KeyCode::F5), // KUiSkill (F5 Martial Arts)
        (WinitCode::F6, KeyCode::F6),
        (WinitCode::F7, KeyCode::F7),
        (WinitCode::F8, KeyCode::F8), // KUiTask (F8 Quests)
        (WinitCode::F9, KeyCode::F9),
        (WinitCode::F10, KeyCode::F10),
        (WinitCode::F11, KeyCode::F11),
        (WinitCode::F12, KeyCode::F12),
        (WinitCode::Escape, KeyCode::Escape), // SmartEsc
        (WinitCode::Space, KeyCode::Space),
        (WinitCode::Enter, KeyCode::Enter),
        (WinitCode::ShiftLeft, KeyCode::ShiftLeft),
        (WinitCode::ControlLeft, KeyCode::ControlLeft),
        (WinitCode::AltLeft, KeyCode::AltLeft),
    ];

    for (winit_code, expected_code) in f_keys {
        assert_eq!(
            from_winit_key(PhysicalKey::Code(winit_code)),
            expected_code,
            "Mapping failed for {:?}",
            winit_code
        );
    }
}

#[test]
fn test_printscreen_numpad_decimal_and_f13_to_f24_mapping() {
    let cases = [
        (WinitCode::PrintScreen, KeyCode::PrintScreen),
        (WinitCode::NumpadDecimal, KeyCode::NumpadDecimal),
        (WinitCode::F13, KeyCode::F13),
        (WinitCode::F14, KeyCode::F14),
        (WinitCode::F15, KeyCode::F15),
        (WinitCode::F16, KeyCode::F16),
        (WinitCode::F17, KeyCode::F17),
        (WinitCode::F18, KeyCode::F18),
        (WinitCode::F19, KeyCode::F19),
        (WinitCode::F20, KeyCode::F20),
        (WinitCode::F21, KeyCode::F21),
        (WinitCode::F22, KeyCode::F22),
        (WinitCode::F23, KeyCode::F23),
        (WinitCode::F24, KeyCode::F24),
    ];

    for (winit_code, expected_code) in cases {
        assert_eq!(
            from_winit_key(PhysicalKey::Code(winit_code)),
            expected_code,
            "Mapping failed for {:?}",
            winit_code
        );
    }
}

#[test]
fn test_keyboard_pipeline_and_modifiers() {
    let mut pipeline = InputPipeline::new(VirtualCanvas::default(), 800, 600);

    // Press ShiftLeft
    let ev = pipeline.process_key(KeyCode::ShiftLeft, true, false);
    assert_eq!(
        ev,
        InputEvent::KeyDown {
            code: KeyCode::ShiftLeft,
            is_repeat: false
        }
    );
    assert!(pipeline.state().is_key_down(KeyCode::ShiftLeft));
    assert!(pipeline.state().modifiers().shift);

    // Press F3 (open Character panel)
    let ev2 = pipeline.process_key(KeyCode::F3, true, false);
    assert_eq!(
        ev2,
        InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false
        }
    );
    assert!(pipeline.state().is_key_down(KeyCode::F3));

    // Release ShiftLeft
    let ev3 = pipeline.process_key(KeyCode::ShiftLeft, false, false);
    assert_eq!(
        ev3,
        InputEvent::KeyUp {
            code: KeyCode::ShiftLeft
        }
    );
    assert!(!pipeline.state().is_key_down(KeyCode::ShiftLeft));
    assert!(!pipeline.state().modifiers().shift);
}

#[test]
fn test_anti_sticky_keys_on_lost_focus() {
    let mut pipeline = InputPipeline::new(VirtualCanvas::default(), 800, 600);

    // User holds W (walk forward) and Space (jump)
    pipeline.process_key(KeyCode::KeyW, true, false);
    pipeline.process_key(KeyCode::Space, true, false);
    pipeline.handle_window_event(&WindowEvent::MouseInput {
        device_id: unsafe { std::mem::zeroed() },
        state: ElementState::Pressed,
        button: WinitMouseButton::Left,
    });

    assert!(pipeline.state().is_key_down(KeyCode::KeyW));
    assert!(pipeline.state().is_key_down(KeyCode::Space));
    assert!(pipeline.state().is_mouse_down(MouseButton::Left));

    // User Alt+Tabs away: Window focus lost
    let ev = pipeline.handle_window_event(&WindowEvent::Focused(false));
    assert_eq!(ev, Some(InputEvent::WindowFocusChanged(false)));
    assert!(!pipeline.state().is_focused());

    // ALL held keys and mouse buttons MUST be cleared immediately
    assert!(
        !pipeline.state().is_key_down(KeyCode::KeyW),
        "KeyW remained stuck after focus lost!"
    );
    assert!(
        !pipeline.state().is_key_down(KeyCode::Space),
        "Space remained stuck after focus lost!"
    );
    assert!(
        !pipeline.state().is_mouse_down(MouseButton::Left),
        "Mouse left remained stuck after focus lost!"
    );
}

#[test]
fn test_virtual_canvas_coordinate_projection() {
    let canvas = VirtualCanvas::new(800.0, 600.0);

    // 1:1 window size (800x600)
    let (lx, ly) = canvas.project_coordinates(400.0, 300.0, 800, 600);
    assert_eq!((lx, ly), (400.0, 300.0));

    // Scaled window: 1600x1200 (2x physical resolution)
    // Clicking at physical (800, 600) should project to center of 800x600 canvas (400, 300)
    let (lx2, ly2) = canvas.project_coordinates(800.0, 600.0, 1600, 1200);
    assert_eq!((lx2, ly2), (400.0, 300.0));

    // 1080p window: 1920x1080
    // Clicking at bottom-right (1920, 1080) should project to (800, 600)
    let (lx3, ly3) = canvas.project_coordinates(1920.0, 1080.0, 1920, 1080);
    assert!((lx3 - 800.0).abs() < 0.001);
    assert!((ly3 - 600.0).abs() < 0.001);

    // Negative or beyond bounds should be clamped safely
    let (lx_clamped, ly_clamped) = canvas.project_coordinates(2500.0, 1500.0, 1920, 1080);
    assert_eq!((lx_clamped, ly_clamped), (800.0, 600.0));
}

#[test]
fn test_mouse_events_and_wheel() {
    let mut pipeline = InputPipeline::new(VirtualCanvas::new(800.0, 600.0), 1600, 1200);

    // Move mouse to physical (800, 600) -> logical (400, 300)
    let ev_move = pipeline.handle_window_event(&WindowEvent::CursorMoved {
        device_id: unsafe { std::mem::zeroed() },
        position: PhysicalPosition::new(800.0, 600.0),
    });
    assert_eq!(
        ev_move,
        Some(InputEvent::MouseMove {
            physical: (800.0, 600.0),
            logical: (400.0, 300.0)
        })
    );
    assert_eq!(pipeline.state().cursor_logical(), (400.0, 300.0));

    // Press right button (e.g. use active martial art skill)
    let ev_down = pipeline.handle_window_event(&WindowEvent::MouseInput {
        device_id: unsafe { std::mem::zeroed() },
        state: ElementState::Pressed,
        button: WinitMouseButton::Right,
    });
    assert_eq!(
        ev_down,
        Some(InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: (400.0, 300.0)
        })
    );
    assert!(pipeline.state().is_mouse_down(MouseButton::Right));

    // Scroll wheel down
    let ev_scroll = pipeline.handle_window_event(&WindowEvent::MouseWheel {
        device_id: unsafe { std::mem::zeroed() },
        delta: MouseScrollDelta::LineDelta(0.0, -1.0),
        phase: winit::event::TouchPhase::Moved,
    });
    assert_eq!(
        ev_scroll,
        Some(InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0
        })
    );
}

#[test]
fn test_ime_vietnamese_input() {
    let mut pipeline = InputPipeline::new(VirtualCanvas::default(), 800, 600);

    // IME Preedit typing
    let ev_preedit = pipeline.handle_window_event(&WindowEvent::Ime(Ime::Preedit(
        "Võ Lâm".to_string(),
        Some((6, 6)),
    )));
    assert_eq!(
        ev_preedit,
        Some(InputEvent::ImePreedit("Võ Lâm".to_string(), Some((6, 6))))
    );

    // IME Commit
    let ev_commit = pipeline.handle_window_event(&WindowEvent::Ime(Ime::Commit(
        "Võ Lâm Truyền Kỳ 2".to_string(),
    )));
    assert_eq!(
        ev_commit,
        Some(InputEvent::ImeCommit("Võ Lâm Truyền Kỳ 2".to_string()))
    );

    // Check buffered events draining
    let events: Vec<InputEvent> = pipeline.drain_events().collect();
    assert_eq!(events.len(), 2);
}

#[test]
fn ime_disabled_clears_preedit() {
    let mut pipeline = InputPipeline::new(VirtualCanvas::default(), 800, 600);

    let _ = pipeline.handle_window_event(&WindowEvent::Ime(Ime::Preedit(
        "Võ".to_string(),
        Some((2, 2)),
    )));
    let disabled = pipeline.handle_window_event(&WindowEvent::Ime(Ime::Disabled));
    let enabled = pipeline.handle_window_event(&WindowEvent::Ime(Ime::Enabled));

    assert_eq!(disabled, Some(InputEvent::ImePreedit(String::new(), None)));
    assert_eq!(enabled, None);
    assert_eq!(
        pipeline.drain_events().collect::<Vec<_>>(),
        vec![
            InputEvent::ImePreedit("Võ".to_string(), Some((2, 2))),
            InputEvent::ImePreedit(String::new(), None),
        ]
    );
}
