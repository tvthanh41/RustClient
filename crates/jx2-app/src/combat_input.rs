//! Combat input routing and 9-slot skill shortcut bindings.
//!
//! Routes raw [`InputEvent`] and [`Modifiers`] through a configurable [`ShortcutProfile`]
//! (defaulting to the sampled `UiConfig.ini` map) with `ui_consumed` gating and
//! [`SkillShortcutBindings`] sibling-slot deduplication.

use crate::input::{InputEvent, Modifiers, MouseButton};
use crate::keycodes::KeyCode;

/// Number of skill shortcut slots (`0..=8`). Legacy anchor: `0x00703e96`.
pub const SKILL_SHORTCUT_SLOTS: usize = 9;

/// Screen identifier for the Party management panel (`KUiTeamManage`, `P` hotkey).
pub const SCREEN_ID_PARTY: u8 = 12;

/// High-level combat and UI actions produced by [`CombatInputRouter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CombatAction {
    ShortcutSkill(u8),
    DirectShortcutSkill(u8),
    ShortcutUseItem(u8),
    ShortcutUseItemByPage { slot: u8, page: u8 },
    MouseAction { logical: (f32, f32) },
    MouseForce1 { logical: (f32, f32) },
    MouseForce1Continue { logical: (f32, f32) },
    OpenScreen(u8),
}

/// 9-slot skill shortcut binding table with sibling-slot deduplication.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillShortcutBindings {
    slots: [Option<u16>; SKILL_SHORTCUT_SLOTS],
}

impl SkillShortcutBindings {
    /// Binds `skill_id` to `slot` and clears identical bindings from sibling slots (`0x00703fd0..0x007040b2`).
    ///
    /// Returns `false` if `slot` is out of range (`>= SKILL_SHORTCUT_SLOTS`).
    pub fn bind_direct(&mut self, slot: u8, skill_id: u16) -> bool {
        let idx = slot as usize;
        if idx >= SKILL_SHORTCUT_SLOTS {
            return false;
        }
        for (i, entry) in self.slots.iter_mut().enumerate() {
            if i != idx && *entry == Some(skill_id) {
                *entry = None;
            }
        }
        self.slots[idx] = Some(skill_id);
        true
    }

    /// Returns the skill ID bound to `slot`, or `None` if unbound or out of range.
    pub fn get(&self, slot: u8) -> Option<u16> {
        self.slots.get(slot as usize).copied().flatten()
    }

    /// Clears all skill shortcut bindings.
    pub fn clear_all(&mut self) {
        self.slots = [None; SKILL_SHORTCUT_SLOTS];
    }

    /// Retains only shortcut bindings for which `keep(skill_id)` returns `true`.
    pub fn retain<F: FnMut(u16) -> bool>(&mut self, mut keep: F) {
        for entry in &mut self.slots {
            if let Some(skill_id) = *entry {
                if !keep(skill_id) {
                    *entry = None;
                }
            }
        }
    }
}

/// Configurable key-binding profile mapping `(KeyCode, Modifiers)` to [`CombatAction`].
#[derive(Debug, Clone, PartialEq)]
pub struct ShortcutProfile {
    key_bindings: Vec<(KeyCode, Modifiers, CombatAction)>,
}

impl Default for ShortcutProfile {
    fn default() -> Self {
        Self::sampled_default()
    }
}

impl ShortcutProfile {
    /// Creates an empty shortcut profile with no key bindings.
    pub fn new() -> Self {
        Self {
            key_bindings: Vec::new(),
        }
    }

    /// Binds or replaces a `(code, modifiers)` mapping to `action`.
    pub fn bind_key(&mut self, code: KeyCode, modifiers: Modifiers, action: CombatAction) {
        if let Some((_, _, existing)) = self
            .key_bindings
            .iter_mut()
            .find(|(c, m, _)| *c == code && *m == modifiers)
        {
            *existing = action;
        } else {
            self.key_bindings.push((code, modifiers, action));
        }
    }

    /// Looks up the action bound to `(code, modifiers)`.
    pub fn lookup_key(&self, code: KeyCode, modifiers: Modifiers) -> Option<CombatAction> {
        self.key_bindings
            .iter()
            .find(|(c, m, _)| *c == code && *m == modifiers)
            .map(|(_, _, action)| *action)
    }

    /// Returns the sampled `UiConfig.ini` shortcut profile.
    // TODO(FEAT-13-17-DEFAULTS): Verify shipped defaults from the UI archive (U-13-17.2).
    pub fn sampled_default() -> Self {
        let mut profile = Self::new();
        let none = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };

        const SKILL_KEYS: [KeyCode; SKILL_SHORTCUT_SLOTS] = [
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
        for (slot, &key) in SKILL_KEYS.iter().enumerate() {
            let slot = slot as u8;
            profile.bind_key(key, none, CombatAction::ShortcutSkill(slot));
            profile.bind_key(key, alt, CombatAction::DirectShortcutSkill(slot));
        }

        const ITEM_KEYS: [KeyCode; 8] = [
            KeyCode::Num1,
            KeyCode::Num2,
            KeyCode::Num3,
            KeyCode::Num4,
            KeyCode::Num5,
            KeyCode::Num6,
            KeyCode::Num7,
            KeyCode::Num8,
        ];
        for (slot, &key) in ITEM_KEYS.iter().enumerate() {
            let slot = slot as u8;
            profile.bind_key(key, none, CombatAction::ShortcutUseItem(slot));
            profile.bind_key(
                key,
                shift,
                CombatAction::ShortcutUseItemByPage { slot, page: 2 },
            );
            profile.bind_key(
                key,
                ctrl,
                CombatAction::ShortcutUseItemByPage { slot, page: 3 },
            );
        }

        const SCREEN_KEYS: [KeyCode; 8] = [
            KeyCode::F1,
            KeyCode::F2,
            KeyCode::F3,
            KeyCode::F4,
            KeyCode::F5,
            KeyCode::F6,
            KeyCode::F7,
            KeyCode::F8,
        ];
        for (idx, &key) in SCREEN_KEYS.iter().enumerate() {
            profile.bind_key(key, none, CombatAction::OpenScreen((idx + 1) as u8));
        }

        // Legacy autoexec: AddCommand("F11", "", "Open([[tasknote]])"); see docs/evidence/quest-log-screen-contract.md §2.2.
        profile.bind_key(KeyCode::F11, none, CombatAction::OpenScreen(11));

        // Legacy autoexec: AddCommand("P", "", "Open([[team]])"); see docs/evidence/party-guild-screen-contract.md §2.1.
        profile.bind_key(
            KeyCode::KeyP,
            none,
            CombatAction::OpenScreen(SCREEN_ID_PARTY),
        );

        profile
    }
}

/// Routes configured skill, binding, and mouse actions through their input owners.
///
/// Legacy anchor: `0x00703f7d`.
#[derive(Debug, Clone, Default)]
pub struct CombatInputRouter {
    profile: ShortcutProfile,
}

impl CombatInputRouter {
    /// Creates a new [`CombatInputRouter`] using the given [`ShortcutProfile`].
    pub fn new(profile: ShortcutProfile) -> Self {
        Self { profile }
    }

    /// Returns a reference to the active [`ShortcutProfile`].
    pub fn profile(&self) -> &ShortcutProfile {
        &self.profile
    }

    /// Routes an [`InputEvent`] with current [`Modifiers`] to a [`CombatAction`].
    ///
    /// Returns `None` immediately when `ui_consumed` is `true` or on key repeat.
    pub fn route(
        &self,
        event: &InputEvent,
        modifiers: Modifiers,
        ui_consumed: bool,
    ) -> Option<CombatAction> {
        if ui_consumed {
            return None;
        }

        match event {
            InputEvent::KeyDown { code, is_repeat } => {
                if *is_repeat {
                    return None;
                }
                self.profile.lookup_key(*code, modifiers)
            }
            InputEvent::MouseDown {
                button: MouseButton::Left,
                logical,
            } => Some(CombatAction::MouseAction { logical: *logical }),
            InputEvent::MouseDown {
                button: MouseButton::Right,
                logical,
            } => {
                if modifiers.shift {
                    Some(CombatAction::MouseForce1Continue { logical: *logical })
                } else {
                    Some(CombatAction::MouseForce1 { logical: *logical })
                }
            }
            _ => None,
        }
    }
}
