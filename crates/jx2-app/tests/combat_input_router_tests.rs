use jx2_app::input::{InputEvent, Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{
    CombatAction, CombatInputRouter, ShortcutProfile, SkillShortcutBindings, SKILL_SHORTCUT_SLOTS,
};

#[test]
fn sampled_profile_maps_qweasdzxc_to_shortcut_skills_and_alt_direct() {
    let router = CombatInputRouter::new(ShortcutProfile::sampled_default());
    let none = Modifiers::default();
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };

    let expected_keys = [
        KeyCode::KeyQ,
        KeyCode::KeyW,
        KeyCode::KeyE,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyZ,
        KeyCode::KeyX,
        KeyCode::KeyC,
    ];

    assert_eq!(expected_keys.len(), SKILL_SHORTCUT_SLOTS);
    for (slot, &code) in expected_keys.iter().enumerate() {
        let ev = InputEvent::KeyDown {
            code,
            is_repeat: false,
        };
        assert_eq!(
            router.route(&ev, none, false),
            Some(CombatAction::ShortcutSkill(slot as u8))
        );
        assert_eq!(
            router.route(&ev, alt, false),
            Some(CombatAction::DirectShortcutSkill(slot as u8))
        );

        let repeat_ev = InputEvent::KeyDown {
            code,
            is_repeat: true,
        };
        assert_eq!(router.route(&repeat_ev, none, false), None);
    }
}

#[test]
fn sampled_profile_maps_num_row_and_function_keys() {
    let router = CombatInputRouter::new(ShortcutProfile::sampled_default());
    let none = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    let ctrl = Modifiers {
        control: true,
        ..Default::default()
    };

    let num_keys = [
        KeyCode::Num1,
        KeyCode::Num2,
        KeyCode::Num3,
        KeyCode::Num4,
        KeyCode::Num5,
        KeyCode::Num6,
        KeyCode::Num7,
        KeyCode::Num8,
    ];
    for (slot, &code) in num_keys.iter().enumerate() {
        let ev = InputEvent::KeyDown {
            code,
            is_repeat: false,
        };
        assert_eq!(
            router.route(&ev, none, false),
            Some(CombatAction::ShortcutUseItem(slot as u8))
        );
        assert_eq!(
            router.route(&ev, shift, false),
            Some(CombatAction::ShortcutUseItemByPage {
                slot: slot as u8,
                page: 2
            })
        );
        assert_eq!(
            router.route(&ev, ctrl, false),
            Some(CombatAction::ShortcutUseItemByPage {
                slot: slot as u8,
                page: 3
            })
        );
    }

    let fn_keys = [
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
    ];
    for (idx, &code) in fn_keys.iter().enumerate() {
        let ev = InputEvent::KeyDown {
            code,
            is_repeat: false,
        };
        assert_eq!(
            router.route(&ev, none, false),
            Some(CombatAction::OpenScreen((idx + 1) as u8))
        );
    }
}

#[test]
fn mouse_buttons_route_and_ui_consumed_blocks_all_actions() {
    let router = CombatInputRouter::new(ShortcutProfile::sampled_default());
    let none = Modifiers::default();

    let left_down = InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: (120.0, 240.0),
    };
    let right_down = InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: (300.0, 400.0),
    };
    let key_q = InputEvent::KeyDown {
        code: KeyCode::KeyQ,
        is_repeat: false,
    };
    let key_f5 = InputEvent::KeyDown {
        code: KeyCode::F5,
        is_repeat: false,
    };

    assert_eq!(
        router.route(&left_down, none, false),
        Some(CombatAction::MouseAction {
            logical: (120.0, 240.0)
        })
    );
    assert_eq!(
        router.route(&right_down, none, false),
        Some(CombatAction::MouseForce1 {
            logical: (300.0, 400.0)
        })
    );
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    assert_eq!(
        router.route(&right_down, shift, false),
        Some(CombatAction::MouseForce1Continue {
            logical: (300.0, 400.0)
        })
    );

    assert_eq!(router.route(&left_down, none, true), None);
    assert_eq!(router.route(&right_down, none, true), None);
    assert_eq!(router.route(&key_q, none, true), None);
    assert_eq!(router.route(&key_f5, none, true), None);
}

#[test]
fn skill_shortcut_bindings_deduplicate_sibling_slots_and_clear() {
    let mut bindings = SkillShortcutBindings::default();

    assert!(bindings.bind_direct(0, 101));
    assert!(bindings.bind_direct(4, 202));
    assert_eq!(bindings.get(0), Some(101));
    assert_eq!(bindings.get(4), Some(202));

    // Rebinding 101 to slot 8 clears slot 0.
    assert!(bindings.bind_direct(8, 101));
    assert_eq!(bindings.get(0), None);
    assert_eq!(bindings.get(8), Some(101));
    assert_eq!(bindings.get(4), Some(202));

    // Out-of-range slot is rejected without modifying existing bindings.
    assert!(!bindings.bind_direct(9, 303));
    assert_eq!(bindings.get(9), None);
    assert_eq!(bindings.get(8), Some(101));

    bindings.clear_all();
    for slot in 0..SKILL_SHORTCUT_SLOTS as u8 {
        assert_eq!(bindings.get(slot), None);
    }
}
