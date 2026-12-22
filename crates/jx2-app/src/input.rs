//! Unified cross-platform input processing pipeline for mouse, keyboard, and IME.
//!
//! Provides coordinate normalization with Virtual Canvas projection (e.g. projecting
//! an 800x600 logical coordinate grid onto any resized window) and anti-sticky key recovery.

use std::collections::{HashSet, VecDeque};
use tracing::debug;
use winit::event::{
    ElementState, Ime, MouseButton as WinitMouseButton, MouseScrollDelta, WindowEvent,
};

use crate::keycodes::{from_winit_key, KeyCode};

/// Mouse button representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

impl From<WinitMouseButton> for MouseButton {
    fn from(b: WinitMouseButton) -> Self {
        match b {
            WinitMouseButton::Left => MouseButton::Left,
            WinitMouseButton::Right => MouseButton::Right,
            WinitMouseButton::Middle => MouseButton::Middle,
            WinitMouseButton::Back => MouseButton::Back,
            WinitMouseButton::Forward => MouseButton::Forward,
            WinitMouseButton::Other(val) => MouseButton::Other(val),
        }
    }
}

/// Modifier keys state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub super_key: bool,
}

/// Strongly typed input events produced by the application window.
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    /// A physical key was pressed down.
    KeyDown { code: KeyCode, is_repeat: bool },
    /// A physical key was released.
    KeyUp { code: KeyCode },
    /// Text character received (for normal text input).
    CharReceived(char),
    /// Mouse pointer moved.
    MouseMove {
        physical: (f64, f64),
        logical: (f32, f32),
    },
    /// A mouse button was pressed.
    MouseDown {
        button: MouseButton,
        logical: (f32, f32),
    },
    /// A mouse button was released.
    MouseUp {
        button: MouseButton,
        logical: (f32, f32),
    },
    /// Mouse wheel scrolled (values normalized to scroll steps).
    MouseWheel { delta_x: f32, delta_y: f32 },
    /// IME text composition committed (e.g. completed Vietnamese phrase).
    ImeCommit(String),
    /// IME text composition in-progress preedit text.
    ImePreedit(String, Option<(usize, usize)>),
    /// Window was resized to new physical dimensions.
    WindowResized { width: u32, height: u32 },
    /// Window focus gained (true) or lost (false).
    WindowFocusChanged(bool),
}

/// Virtual canvas configuration for coordinate normalization and scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualCanvas {
    pub logical_width: f32,
    pub logical_height: f32,
}

impl Default for VirtualCanvas {
    fn default() -> Self {
        Self {
            logical_width: 800.0,
            logical_height: 600.0,
        }
    }
}

impl VirtualCanvas {
    /// Creates a new virtual canvas with specific dimensions (e.g. 800x600, 1024x768).
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            logical_width: width.max(1.0),
            logical_height: height.max(1.0),
        }
    }

    /// Projects physical pixel coordinates `(x, y)` to logical coordinates within the canvas.
    pub fn project_coordinates(
        &self,
        physical_x: f64,
        physical_y: f64,
        window_width: u32,
        window_height: u32,
    ) -> (f32, f32) {
        if window_width == 0 || window_height == 0 {
            return (0.0, 0.0);
        }

        let scale_x = self.logical_width / window_width as f32;
        let scale_y = self.logical_height / window_height as f32;

        let logical_x = (physical_x as f32 * scale_x).clamp(0.0, self.logical_width);
        let logical_y = (physical_y as f32 * scale_y).clamp(0.0, self.logical_height);

        (logical_x, logical_y)
    }
}

/// Stores continuous input states (keys currently held, mouse position, button states).
#[derive(Debug, Clone, Default)]
pub struct InputState {
    pressed_keys: HashSet<KeyCode>,
    pressed_mouse_buttons: HashSet<MouseButton>,
    physical_cursor: (f64, f64),
    logical_cursor: (f32, f32),
    modifiers: Modifiers,
    is_focused: bool,
}

impl InputState {
    /// Returns whether a specific key is currently held down.
    pub fn is_key_down(&self, code: KeyCode) -> bool {
        self.pressed_keys.contains(&code)
    }

    /// Returns whether a specific mouse button is currently held down.
    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.pressed_mouse_buttons.contains(&button)
    }

    /// Returns the current logical cursor coordinates on the virtual canvas.
    pub fn cursor_logical(&self) -> (f32, f32) {
        self.logical_cursor
    }

    /// Returns the current raw physical pixel coordinates of the cursor.
    pub fn cursor_physical(&self) -> (f64, f64) {
        self.physical_cursor
    }

    /// Returns the current active keyboard modifier keys.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Returns whether the window currently has keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.is_focused
    }

    /// Resets all pressed keys and buttons to prevent sticky keys when losing focus.
    pub fn reset_keys(&mut self) {
        self.pressed_keys.clear();
        self.pressed_mouse_buttons.clear();
        self.modifiers = Modifiers::default();
    }
}

/// Application input pipeline that converts `winit` window events into engine `InputEvent`s.
#[derive(Debug, Clone)]
pub struct InputPipeline {
    canvas: VirtualCanvas,
    state: InputState,
    window_size: (u32, u32),
    event_queue: VecDeque<InputEvent>,
}

impl Default for InputPipeline {
    fn default() -> Self {
        Self::new(VirtualCanvas::default(), 800, 600)
    }
}

impl InputPipeline {
    /// Creates a new input pipeline with a virtual canvas and initial window dimensions.
    pub fn new(canvas: VirtualCanvas, initial_width: u32, initial_height: u32) -> Self {
        Self {
            canvas,
            state: InputState {
                is_focused: true,
                ..Default::default()
            },
            window_size: (initial_width.max(1), initial_height.max(1)),
            event_queue: VecDeque::with_capacity(128),
        }
    }

    /// Ingests a raw key event. Useful for synthetic events, script injection, and testing.
    pub fn process_key(&mut self, code: KeyCode, is_pressed: bool, is_repeat: bool) -> InputEvent {
        match code {
            KeyCode::ShiftLeft | KeyCode::ShiftRight => self.state.modifiers.shift = is_pressed,
            KeyCode::ControlLeft | KeyCode::ControlRight => {
                self.state.modifiers.control = is_pressed
            }
            KeyCode::AltLeft | KeyCode::AltRight => self.state.modifiers.alt = is_pressed,
            KeyCode::SuperLeft | KeyCode::SuperRight => self.state.modifiers.super_key = is_pressed,
            _ => {}
        }

        let ev = if is_pressed {
            self.state.pressed_keys.insert(code);
            InputEvent::KeyDown { code, is_repeat }
        } else {
            self.state.pressed_keys.remove(&code);
            InputEvent::KeyUp { code }
        };

        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests cursor movement coordinates.
    pub fn process_mouse_move(&mut self, physical_x: f64, physical_y: f64) -> InputEvent {
        self.state.physical_cursor = (physical_x, physical_y);
        let logical = self.canvas.project_coordinates(
            physical_x,
            physical_y,
            self.window_size.0,
            self.window_size.1,
        );
        self.state.logical_cursor = logical;

        let ev = InputEvent::MouseMove {
            physical: (physical_x, physical_y),
            logical,
        };
        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests a mouse button press or release.
    pub fn process_mouse_button(&mut self, button: MouseButton, is_pressed: bool) -> InputEvent {
        let logical = self.state.logical_cursor;
        let ev = if is_pressed {
            self.state.pressed_mouse_buttons.insert(button);
            InputEvent::MouseDown { button, logical }
        } else {
            self.state.pressed_mouse_buttons.remove(&button);
            InputEvent::MouseUp { button, logical }
        };

        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests a mouse wheel scroll.
    pub fn process_mouse_wheel(&mut self, delta_x: f32, delta_y: f32) -> InputEvent {
        let ev = InputEvent::MouseWheel { delta_x, delta_y };
        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests a window focus change.
    pub fn process_focus_changed(&mut self, focused: bool) -> InputEvent {
        self.state.is_focused = focused;
        if !focused {
            debug!("Window lost focus: resetting all pressed keys to avoid sticky keys");
            self.state.reset_keys();
        }
        let ev = InputEvent::WindowFocusChanged(focused);
        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests a window resize event.
    pub fn process_resized(&mut self, width: u32, height: u32) -> InputEvent {
        self.window_size = (width.max(1), height.max(1));
        let ev = InputEvent::WindowResized { width, height };
        self.event_queue.push_back(ev.clone());
        ev
    }

    /// Ingests a raw `winit::event::WindowEvent` and returns an engine `InputEvent` if applicable.
    pub fn handle_window_event(&mut self, event: &WindowEvent) -> Option<InputEvent> {
        match event {
            WindowEvent::Resized(size) => Some(self.process_resized(size.width, size.height)),

            WindowEvent::Focused(focused) => Some(self.process_focus_changed(*focused)),

            WindowEvent::KeyboardInput { event, .. } => {
                let code = from_winit_key(event.physical_key);
                let is_pressed = event.state == ElementState::Pressed;
                Some(self.process_key(code, is_pressed, event.repeat))
            }

            WindowEvent::CursorMoved { position, .. } => {
                Some(self.process_mouse_move(position.x, position.y))
            }

            WindowEvent::MouseInput { state, button, .. } => {
                let btn = MouseButton::from(*button);
                let is_pressed = *state == ElementState::Pressed;
                Some(self.process_mouse_button(btn, is_pressed))
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (*x, *y),
                    MouseScrollDelta::PixelDelta(pos) => {
                        ((pos.x / 20.0) as f32, (pos.y / 20.0) as f32)
                    }
                };
                Some(self.process_mouse_wheel(dx, dy))
            }

            WindowEvent::Ime(ime) => match ime {
                Ime::Commit(text) => {
                    let ev = InputEvent::ImeCommit(text.clone());
                    self.event_queue.push_back(ev.clone());
                    Some(ev)
                }
                Ime::Preedit(text, cursor) => {
                    let ev = InputEvent::ImePreedit(text.clone(), *cursor);
                    self.event_queue.push_back(ev.clone());
                    Some(ev)
                }
                Ime::Disabled => {
                    // Clear stale preedit composition when the OS disables IME.
                    // See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §7.
                    let ev = InputEvent::ImePreedit(String::new(), None);
                    self.event_queue.push_back(ev.clone());
                    Some(ev)
                }
                Ime::Enabled => None,
            },

            _ => None,
        }
    }

    /// Access the current snapshot of all active input states.
    pub fn state(&self) -> &InputState {
        &self.state
    }

    /// Access the virtual canvas.
    pub fn canvas(&self) -> &VirtualCanvas {
        &self.canvas
    }

    /// Updates the virtual canvas dimensions.
    pub fn set_canvas(&mut self, canvas: VirtualCanvas) {
        self.canvas = canvas;
    }

    /// Drains all buffered events queued since the last poll.
    pub fn drain_events(&mut self) -> impl Iterator<Item = InputEvent> + '_ {
        self.event_queue.drain(..)
    }
}
