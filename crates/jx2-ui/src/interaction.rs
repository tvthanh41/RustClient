//! Máy trạng thái tương tác của **nút bấm**: hover → nhấn → nhả trong/ngoài, toggle
//! `CheckBox`, lặp khi giữ chuột (`SendHoldMsg`), phát SFX và sinh [`UiAction`].
//!
//! Tầng này **không** vẽ và **không** phụ thuộc GPU: nó chỉ dựa trên `hit_test` của
//! [`UiTree`] (Task-10-02) + `button_spec` (Task-10-06), nên test được 100% không
//! cần thiết bị.
//!
//! ## Quy tắc click (chốt bằng test — AC-3)
//! - Nhấn trong nút rồi **nhả trong nút** ⇒ **1** hành động.
//! - Nhấn trong nút rồi **nhả ngoài** ⇒ **0** hành động (huỷ).
//! - Nhấn trong, kéo ra ngoài rồi **quay lại trong** rồi nhả ⇒ **1** hành động
//!   (giống Windows: trạng thái nhấn bám theo widget đã capture, không theo vị trí
//!   tại thời điểm nhả).
//! - `IgnoreClick=1` ⇒ vẫn hover/đổi khung nhưng **không** phát hành động.
//! - Nút bị `DISABLED` ⇒ không làm gì (kể cả âm thanh hover).

use std::collections::BTreeMap;

use crate::audio::{SfxName, SfxSink};
use crate::event::{MouseButton, UiAction, UiEvent};
use crate::script_action::ScriptAction;
use crate::tree::{UiTree, WidgetFlags, WidgetId, WidgetState};
use crate::widgets::button::{button_spec, is_checked};

/// Kết quả một lượt xử lý sự kiện.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InteractionResult {
    /// Hành động phát ra cho tầng trên.
    pub actions: Vec<UiAction>,
    /// `true` nếu trạng thái hiển thị thay đổi (cần vẽ lại).
    pub redraw: bool,
    /// Widget vừa được bấm (nếu có).
    pub clicked: Option<WidgetId>,
}

impl InteractionResult {
    /// Có hành động nào không.
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty() && self.clicked.is_none()
    }
}

/// Máy trạng thái tương tác nút.
#[derive(Debug, Default, Clone)]
pub struct ButtonInteraction {
    pressed: Option<WidgetId>,
    hovered: Option<WidgetId>,
    hold: Option<(WidgetId, u32)>,
    checked: BTreeMap<u32, bool>,
}

impl ButtonInteraction {
    /// Tạo máy trạng thái rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Widget đang bị giữ chuột.
    pub fn pressed(&self) -> Option<WidgetId> {
        self.pressed
    }

    /// Widget đang được trỏ.
    pub fn hovered(&self) -> Option<WidgetId> {
        self.hovered
    }

    /// Widget đang hover có `$Tip` (dùng cho [`crate::widgets::tooltip`]).
    ///
    /// Đọc `$Tip` của **chính widget đang hover** (không chỉ nút) — dữ liệu thật có
    /// 252 section `$Tip=` không thuộc họ button (Task-10-12 B6).
    pub fn hovered_with_tip(&self, tree: &UiTree) -> Option<WidgetId> {
        let id = self.hovered?;
        let widget = tree.widget(id)?;
        crate::widgets::tooltip::tip_text(widget).map(|_| id)
    }

    /// Trạng thái "đã chọn" của một widget (đồng bộ với cờ `CHECKED` trên cây).
    pub fn is_checked(&self, id: WidgetId) -> bool {
        self.checked.get(&id.index()).copied().unwrap_or(false)
    }

    /// Synchronize a widget's checked state in both `UiTree` flags and `ButtonInteraction`.
    pub fn set_checked(&mut self, tree: &mut UiTree, id: WidgetId, checked: bool) {
        if let Some(widget) = tree.widget_mut(id) {
            widget.flags.set(WidgetFlags::CHECKED, checked);
        }
        self.checked.insert(id.index(), checked);
    }

    /// Xử lý một sự kiện; trả về hành động + cờ cần vẽ lại.
    pub fn handle(
        &mut self,
        tree: &mut UiTree,
        event: &UiEvent,
        now_ms: u32,
        sfx: &mut dyn SfxSink,
    ) -> InteractionResult {
        let mut result = InteractionResult::default();

        match event {
            UiEvent::MouseMove { pos } => {
                let hit = tree.hit_test_interactive(*pos);
                self.update_hover(tree, hit, sfx, &mut result);
            }
            UiEvent::MouseDown { pos, button } => {
                self.update_hover(tree, tree.hit_test_interactive(*pos), sfx, &mut result);
                if *button != MouseButton::Left {
                    return result;
                }
                let Some(id) = resolve_button(tree, tree.hit_test_interactive(*pos)) else {
                    return result;
                };
                let Some(widget) = tree.widget(id) else {
                    return result;
                };
                let Some(spec) = button_spec(widget) else {
                    return result;
                };
                if widget.flags.contains(WidgetFlags::DISABLED) {
                    return result;
                }
                self.pressed = Some(id);
                set_state(tree, id, WidgetState::Pressed);
                result.redraw = true;
                self.hold = if spec.send_hold {
                    Some((id, now_ms.saturating_add(spec.hold_interval_ms)))
                } else {
                    None
                };
            }
            UiEvent::MouseUp { pos, button } => {
                if *button != MouseButton::Left {
                    return result;
                }
                self.hold = None;
                let hit = tree.hit_test_interactive(*pos);
                let target = resolve_button(tree, hit);
                let pressed = self.pressed.take();
                if let Some(pressed) = pressed {
                    // Nhả chuột: về Hover nếu còn trên nút, ngược lại Normal.
                    let next = if target == Some(pressed) {
                        WidgetState::Hover
                    } else {
                        WidgetState::Normal
                    };
                    set_state(tree, pressed, next);
                    result.redraw = true;
                }
                self.update_hover(tree, hit, sfx, &mut result);

                let (Some(pressed), Some(target)) = (pressed, target) else {
                    return result;
                };
                if pressed != target {
                    return result; // nhả ngoài ⇒ huỷ
                }
                self.activate(tree, pressed, sfx, &mut result);
            }
            UiEvent::FocusLost => {
                // Trả widget đang hover/nhấn về trạng thái thường trước khi xoá id,
                // nếu không nút sẽ "sáng" mãi tới lần MouseMove kế tiếp.
                if let Some(hovered) = self.hovered {
                    if self.pressed != Some(hovered) {
                        set_state(tree, hovered, WidgetState::Normal);
                    }
                }
                if let Some(pressed) = self.pressed {
                    set_state(tree, pressed, WidgetState::Normal);
                }
                self.pressed = None;
                self.hold = None;
                self.hovered = None;
                result.redraw = true;
            }
            UiEvent::Wheel { .. }
            | UiEvent::Key { .. }
            | UiEvent::TextInput(_)
            | UiEvent::ImePreedit { .. } => {}
        }

        result
    }

    /// Lặp hành động khi giữ chuột (`SendHoldMsg`) — gọi mỗi frame.
    pub fn tick(
        &mut self,
        tree: &mut UiTree,
        now_ms: u32,
        sfx: &mut dyn SfxSink,
    ) -> InteractionResult {
        let mut result = InteractionResult::default();
        let Some((id, next_at)) = self.hold else {
            return result;
        };
        if now_ms < next_at {
            return result;
        }

        let Some(widget) = tree.widget(id) else {
            self.hold = None;
            return result;
        };
        // Dừng khi nút bị vô hiệu giữa chừng.
        if widget.flags.contains(WidgetFlags::DISABLED) {
            self.hold = None;
            return result;
        }
        let Some(spec) = button_spec(widget) else {
            self.hold = None;
            return result;
        };
        if spec.ignore_click {
            return result;
        }

        push_button_actions(&spec, &mut result.actions);
        sfx.play(&SfxName::Click);
        result.clicked = Some(id);
        self.hold = Some((id, now_ms.saturating_add(spec.hold_interval_ms)));
        result
    }

    /// Xoá trạng thái hover (khi con trỏ rời màn hình này sang màn hình khác).
    ///
    /// Trả `true` nếu trạng thái hiển thị đổi (cần vẽ lại).
    pub fn clear_hover(&mut self, tree: &mut UiTree) -> bool {
        let Some(previous) = self.hovered.take() else {
            return false;
        };
        if self.pressed != Some(previous) {
            set_state(tree, previous, WidgetState::Normal);
        }
        true
    }

    /// Huỷ nhấn đang giữ (dùng cho `Esc`/`FocusLost`); trả `true` nếu có huỷ.
    pub fn cancel_press(&mut self, tree: &mut UiTree) -> bool {
        let had = self.pressed.is_some() || self.hold.is_some();
        if let Some(pressed) = self.pressed.take() {
            set_state(tree, pressed, WidgetState::Normal);
        }
        self.hold = None;
        had
    }

    fn update_hover(
        &mut self,
        tree: &mut UiTree,
        hit: Option<WidgetId>,
        sfx: &mut dyn SfxSink,
        result: &mut InteractionResult,
    ) {
        if self.hovered == hit {
            return;
        }
        // Trả widget cũ về trạng thái thường (nếu không đang bị giữ).
        if let Some(previous) = self.hovered {
            if self.pressed != Some(previous) {
                set_state(tree, previous, WidgetState::Normal);
            }
        }
        self.hovered = hit;
        result.redraw = true;

        let Some(id) = hit else { return };
        set_state(tree, id, WidgetState::Hover);

        let Some(widget) = tree.widget(id) else {
            return;
        };
        let Some(spec) = button_spec(widget) else {
            return;
        };
        if widget.flags.contains(WidgetFlags::DISABLED) {
            return;
        }
        if !spec.no_over_sound {
            sfx.play(&SfxName::Hover);
        }
    }

    fn activate(
        &mut self,
        tree: &mut UiTree,
        id: WidgetId,
        sfx: &mut dyn SfxSink,
        result: &mut InteractionResult,
    ) {
        let Some(widget) = tree.widget(id) else {
            return;
        };
        let Some(spec) = button_spec(widget) else {
            return;
        };
        if widget.flags.contains(WidgetFlags::DISABLED) || spec.ignore_click {
            return;
        }

        // Toggle checkbox (nếu có) — cập nhật cả cờ trên cây và bản sao cục bộ.
        if spec.checkbox {
            let checked = !is_checked(widget);
            if let Some(widget) = tree.widget_mut(id) {
                if checked {
                    widget.flags.insert(WidgetFlags::CHECKED);
                } else {
                    widget.flags.remove(WidgetFlags::CHECKED);
                }
            }
            self.checked.insert(id.index(), checked);
            result.redraw = true;
        }

        push_button_actions(&spec, &mut result.actions);
        sfx.play(&SfxName::Click);
        result.clicked = Some(id);
    }
}

/// Tìm nút gần nhất tính từ widget trúng hit-test đi lên (giống "bong bóng" sự kiện).
///
/// Cần thiết vì dữ liệu thật có nút chứa widget con (ảnh/viền) nằm trên: click vào
/// con vẫn phải kích hoạt nút cha.
fn resolve_button(tree: &UiTree, hit: Option<WidgetId>) -> Option<WidgetId> {
    let mut current = hit;
    let mut guard = 0;
    while let Some(id) = current {
        guard += 1;
        if guard > 64 {
            return None;
        }
        let widget = tree.widget(id)?;
        if button_spec(widget).is_some() {
            return Some(id);
        }
        current = widget.parent;
    }
    None
}

/// Đặt trạng thái hiển thị (không đổi widget bị vô hiệu).
fn set_state(tree: &mut UiTree, id: WidgetId, state: WidgetState) {
    if let Some(widget) = tree.widget_mut(id) {
        if widget.flags.contains(WidgetFlags::DISABLED) {
            return;
        }
        widget.state = state;
    }
}

fn push_script_actions(script: &ScriptAction, actions: &mut Vec<UiAction>) {
    match script {
        ScriptAction::OpenScreen { name, .. } => actions.push(UiAction::OpenScreen(name.clone())),
        ScriptAction::Run(raw) => actions.push(UiAction::RunScript(raw.clone())),
        ScriptAction::Invalid(_) => {}
    }
}

fn push_button_actions(spec: &crate::widgets::ButtonSpec, actions: &mut Vec<UiAction>) {
    let before = actions.len();
    if let Some(script) = &spec.script {
        push_script_actions(script, actions);
    }
    // KWndHelpButton stores raw "Script" at [+0x22c] even when Open(...) syntax is malformed.
    // See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.4).
    if actions.len() == before {
        if let Some(raw) = &spec.help_script {
            actions.push(UiAction::RunScript(raw.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::RecordingSfx;
    use crate::geometry::{PointI, RectI};
    use crate::layout::LayoutViewport;

    fn button_tree(extra: &[(&str, &str)]) -> UiTree {
        let mut ini = String::from(
            "[Main]\nWidth=200\nHeight=100\n\
             [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=40\nTop=30\nWidth=80\nHeight=30\n$Label=OK\n",
        );
        for (key, value) in extra {
            ini.push_str(key);
            ini.push('=');
            ini.push_str(value);
            ini.push('\n');
        }
        let mut tree = UiTree::from_layout(&crate::parse_layout(ini.as_bytes(), 1));
        let root = tree.root().unwrap();
        tree.set_local_rect(root, RectI::new(0, 0, 200, 100));
        tree.apply_layout(LayoutViewport::new(200, 100));
        tree
    }

    fn center(tree: &UiTree, id: WidgetId) -> PointI {
        let rect = tree.widget(id).unwrap().absolute;
        PointI::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
    }

    fn down(pos: PointI) -> UiEvent {
        UiEvent::MouseDown {
            pos,
            button: MouseButton::Left,
        }
    }

    fn up(pos: PointI) -> UiEvent {
        UiEvent::MouseUp {
            pos,
            button: MouseButton::Left,
        }
    }

    fn move_to(pos: PointI) -> UiEvent {
        UiEvent::MouseMove { pos }
    }

    #[test]
    fn click_inside_emits_one_action() {
        let mut tree = button_tree(&[("Script", r#"Open("help", "x")"#)]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);

        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        assert_eq!(tree.widget(id).unwrap().state, WidgetState::Pressed);
        let result = interaction.handle(&mut tree, &up(pos), 10, &mut sfx);

        assert_eq!(
            result.actions,
            vec![UiAction::OpenScreen("help".to_string())]
        );
        assert_eq!(result.clicked, Some(id));
        assert_eq!(sfx.clicks(), 1);
        assert_eq!(sfx.hovers(), 1);
        assert_eq!(tree.widget(id).unwrap().state, WidgetState::Hover);
    }

    #[test]
    fn release_outside_cancels() {
        let mut tree = button_tree(&[("Script", r#"Open("help")"#)]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let inside = center(&tree, id);
        let outside = PointI::new(900, 900);

        interaction.handle(&mut tree, &down(inside), 0, &mut sfx);
        let result = interaction.handle(&mut tree, &up(outside), 10, &mut sfx);
        assert!(result.actions.is_empty(), "nhả ngoài ⇒ không hành động");
        assert_eq!(sfx.clicks(), 0);
        assert_eq!(tree.widget(id).unwrap().state, WidgetState::Normal);
    }

    #[test]
    fn drag_out_and_back_still_clicks() {
        let mut tree = button_tree(&[("Script", r#"Open("help")"#)]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let inside = center(&tree, id);
        let outside = PointI::new(900, 900);

        interaction.handle(&mut tree, &down(inside), 0, &mut sfx);
        interaction.handle(&mut tree, &move_to(outside), 5, &mut sfx);
        interaction.handle(&mut tree, &move_to(inside), 8, &mut sfx);
        let result = interaction.handle(&mut tree, &up(inside), 10, &mut sfx);

        assert_eq!(
            result.actions,
            vec![UiAction::OpenScreen("help".to_string())],
            "quay lại trong nút rồi nhả vẫn tính click (giống Windows)"
        );
    }

    #[test]
    fn checkbox_toggles_and_reports_checked() {
        let mut tree = button_tree(&[("CheckBox", "1")]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);

        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        interaction.handle(&mut tree, &up(pos), 10, &mut sfx);
        assert!(interaction.is_checked(id));
        assert!(tree
            .widget(id)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));

        interaction.handle(&mut tree, &down(pos), 20, &mut sfx);
        interaction.handle(&mut tree, &up(pos), 30, &mut sfx);
        assert!(!interaction.is_checked(id), "click lần hai quay về ban đầu");
        assert!(!tree
            .widget(id)
            .unwrap()
            .flags
            .contains(WidgetFlags::CHECKED));
    }

    #[test]
    fn ignore_click_still_hovers_but_does_not_activate() {
        let mut tree = button_tree(&[("IgnoreClick", "1"), ("Script", r#"Open("help")"#)]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);

        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        let result = interaction.handle(&mut tree, &up(pos), 10, &mut sfx);
        assert!(result.actions.is_empty());
        assert_eq!(sfx.clicks(), 0);
        assert_eq!(sfx.hovers(), 1, "vẫn phát hover");
    }

    #[test]
    fn disabled_button_ignores_everything() {
        let mut tree = button_tree(&[("Script", r#"Open("help")"#)]);
        let id = tree.find("Btn").unwrap();
        tree.widget_mut(id)
            .unwrap()
            .flags
            .insert(WidgetFlags::DISABLED);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let pos = center(&tree, id);

        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        let result = interaction.handle(&mut tree, &up(pos), 10, &mut sfx);
        assert!(result.actions.is_empty());
        assert_eq!(sfx.clicks(), 0);
        assert_eq!(sfx.hovers(), 0, "nút disabled không phát hover");
        assert_ne!(tree.widget(id).unwrap().state, WidgetState::Pressed);
    }

    #[test]
    fn no_over_sound_suppresses_hover_audio() {
        let mut tree = button_tree(&[("NoOverSound", "1")]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);
        interaction.handle(&mut tree, &move_to(pos), 0, &mut sfx);
        assert_eq!(sfx.hovers(), 0);
    }

    #[test]
    fn hold_repeats_after_interval() {
        let mut tree = button_tree(&[
            ("SendHoldMsg", "1"),
            ("SendMsgInterval", "1000"),
            ("Script", r#"Open("help")"#),
        ]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);

        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        assert!(interaction
            .tick(&mut tree, 999, &mut sfx)
            .actions
            .is_empty());
        let repeat = interaction.tick(&mut tree, 1000, &mut sfx);
        assert_eq!(
            repeat.actions,
            vec![UiAction::OpenScreen("help".to_string())]
        );
        assert_eq!(repeat.clicked, Some(id));
        // Nhả chuột dừng lặp.
        interaction.handle(&mut tree, &up(pos), 1100, &mut sfx);
        assert!(interaction
            .tick(&mut tree, 5000, &mut sfx)
            .actions
            .is_empty());
    }

    #[test]
    fn hold_stops_when_button_becomes_disabled() {
        let mut tree = button_tree(&[("SendHoldMsg", "1"), ("SendMsgInterval", "100")]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);
        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        tree.widget_mut(id)
            .unwrap()
            .flags
            .insert(WidgetFlags::DISABLED);
        assert!(interaction
            .tick(&mut tree, 200, &mut sfx)
            .actions
            .is_empty());
    }

    #[test]
    fn hover_tracks_cursor_movement() {
        let mut tree = button_tree(&[]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let inside = center(&tree, id);

        let enter = interaction.handle(&mut tree, &move_to(inside), 0, &mut sfx);
        assert!(enter.redraw);
        assert_eq!(interaction.hovered(), Some(id));

        let leave = interaction.handle(&mut tree, &move_to(PointI::new(900, 900)), 5, &mut sfx);
        assert!(leave.redraw);
        assert_eq!(interaction.hovered(), None);
        assert_eq!(sfx.hovers(), 1);
    }

    #[test]
    fn focus_lost_clears_press_state() {
        let mut tree = button_tree(&[]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);
        interaction.handle(&mut tree, &down(pos), 0, &mut sfx);
        assert!(interaction.pressed().is_some());
        interaction.handle(&mut tree, &UiEvent::FocusLost, 1, &mut sfx);
        assert!(interaction.pressed().is_none());
    }

    #[test]
    fn focus_lost_resets_visual_state() {
        let mut tree = button_tree(&[]);
        let mut interaction = ButtonInteraction::new();
        let mut sfx = RecordingSfx::default();
        let id = tree.find("Btn").unwrap();
        let pos = center(&tree, id);
        interaction.handle(&mut tree, &move_to(pos), 0, &mut sfx);
        assert_eq!(tree.widget(id).unwrap().state, WidgetState::Hover);

        interaction.handle(&mut tree, &UiEvent::FocusLost, 1, &mut sfx);
        assert!(interaction.hovered().is_none());
        assert_eq!(
            tree.widget(id).unwrap().state,
            WidgetState::Normal,
            "mất focus OS phải trả nút về Normal (không kẹt Hover)"
        );
    }
}
