//! Hộp nhập liệu `WndEdit` — caret nhấp nháy, chọn khối, `MaxLen`, `Password`, IME.
//!
//! ## Nguyên tắc
//! - **Chỉ số theo ký tự Unicode** (`Vec<char>`), không theo byte: tiếng Việt có dấu là
//!   1 hoặc 2 `char`, cắt theo byte sẽ làm vỡ dấu.
//! - **Không xử lý Telex/VNI** ở tầng này: IME của OS đã ghép dấu và gửi
//!   `TextInput`/`ImeCommit`; nhận nguyên chuỗi ⇒ không mất dấu.
//! - Trạng thái tách khỏi cây widget: [`EditText`] là máy trạng thái thuần, test được
//!   không cần GPU/font.
//!
//! ## U14
//! `Type=2` (2/4 section `WndEdit` thật) **chưa rõ ngữ nghĩa**. Ở đây `Type=1` là số,
//! `Type=2` và mọi giá trị khác được xử lý như `Any` (không lọc) — không tự bịa quy tắc.

use std::collections::HashMap;
use std::sync::Arc;

use jx2_app::keycodes::KeyCode;

use crate::event::{Modifiers, UiAction, UiEvent};
use crate::geometry::RectI;
use crate::tree::{UiTree, WidgetId};
use crate::widgets::clipboard::ClipboardSink;

/// Loại lọc nhập liệu (khoá `Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditType {
    /// Không lọc.
    Any,
    /// Chỉ chữ số (0-9).
    Number,
    /// Giá trị chưa rõ — xử lý như [`EditType::Any`].
    Unknown(i32),
}

impl EditType {
    /// Đọc từ giá trị `Type` (U14: chỉ `1` được suy đoán là số).
    pub fn from_prop(value: Option<i32>) -> Self {
        match value {
            None | Some(0) => Self::Any,
            Some(1) => Self::Number,
            Some(other) => Self::Unknown(other),
        }
    }

    /// Ký tự có được chấp nhận không.
    pub fn accepts(self, ch: char) -> bool {
        match self {
            Self::Number => ch.is_ascii_digit(),
            _ => true,
        }
    }

    /// `true` nếu có lọc.
    pub fn filters(self) -> bool {
        matches!(self, Self::Number)
    }
}

/// Chu kỳ nhấp nháy caret mặc định (U3 — chưa đo từ client gốc).
pub const CARET_BLINK_MS: u32 = 500;

/// Ký tự mặt nạ mật khẩu.
pub const PASSWORD_MASK: char = '*';

/// Nháy caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretBlink {
    /// Chu kỳ (ms).
    pub period_ms: u32,
    /// Mốc chu kỳ bắt đầu (ms).
    pub reset_at: u32,
}

impl Default for CaretBlink {
    fn default() -> Self {
        Self::new(CARET_BLINK_MS)
    }
}

impl CaretBlink {
    /// Tạo với chu kỳ.
    pub fn new(period_ms: u32) -> Self {
        Self {
            period_ms: period_ms.max(1),
            reset_at: 0,
        }
    }

    /// Đặt lại chu kỳ (mỗi thao tác gõ phím làm caret hiện ngay).
    pub fn reset(&mut self, now_ms: u32) {
        self.reset_at = now_ms;
    }

    /// Caret có hiện tại thời điểm `now_ms` không.
    pub fn visible(&self, now_ms: u32) -> bool {
        let elapsed = now_ms.saturating_sub(self.reset_at);
        (elapsed / self.period_ms).is_multiple_of(2)
    }
}

/// Máy trạng thái nội dung ô nhập.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditText {
    chars: Vec<char>,
    caret: usize,
    anchor: Option<usize>,
    max_len: Option<usize>,
    password: bool,
}

impl EditText {
    /// Tạo từ nội dung ban đầu (`$Text`).
    pub fn new(initial: &str, max_len: Option<usize>, password: bool) -> Self {
        let mut text = Self {
            chars: Vec::new(),
            caret: 0,
            anchor: None,
            max_len,
            password,
        };
        text.set_text(initial);
        text
    }

    /// Nội dung thật.
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    /// Nội dung hiển thị (mặt nạ nếu `Password=1`).
    pub fn display(&self) -> String {
        if self.password {
            self.chars.iter().map(|_| PASSWORD_MASK).collect()
        } else {
            self.text()
        }
    }

    /// Số ký tự.
    pub fn len(&self) -> usize {
        self.chars.len()
    }

    /// Chuỗi rỗng.
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// Vị trí caret (char index).
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Giới hạn ký tự.
    pub fn max_len(&self) -> Option<usize> {
        self.max_len
    }

    /// Chế độ mật khẩu.
    pub fn is_password(&self) -> bool {
        self.password
    }

    /// Đặt nội dung (cắt theo `MaxLen`, caret về cuối).
    pub fn set_text(&mut self, text: &str) {
        self.chars = text.chars().collect();
        if let Some(max) = self.max_len {
            self.chars.truncate(max);
        }
        self.caret = self.chars.len();
        self.anchor = None;
    }

    /// Vùng chọn đã sắp xếp `(start, end)`.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.caret {
            return None;
        }
        Some((anchor.min(self.caret), anchor.max(self.caret)))
    }

    /// Chuỗi đang chọn (rỗng nếu không chọn).
    pub fn selected_text(&self) -> String {
        match self.selection() {
            Some((start, end)) => self.chars[start..end].iter().collect(),
            None => String::new(),
        }
    }

    /// Bỏ vùng chọn.
    pub fn clear_selection(&mut self) {
        self.anchor = None;
    }

    /// Chọn toàn bộ.
    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.chars.len();
    }

    /// Đặt caret (kẹp biên); `keep_anchor = false` thì bỏ vùng chọn.
    pub fn set_caret(&mut self, index: usize, keep_anchor: bool) {
        let index = index.min(self.chars.len());
        if !keep_anchor {
            self.anchor = None;
        } else if self.anchor.is_none() {
            self.anchor = Some(self.caret);
        }
        self.caret = index;
    }

    /// Xoá vùng chọn (nếu có) — trả `true` nếu đã xoá.
    pub fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.selection() else {
            return false;
        };
        self.chars.drain(start..end);
        self.caret = start;
        self.anchor = None;
        true
    }

    /// Chèn chuỗi tại caret (xoá vùng chọn trước, tôn trọng `MaxLen` và `Type`).
    ///
    /// Trả số ký tự **thực sự** được chèn.
    pub fn insert_str(&mut self, text: &str, edit_type: EditType) -> usize {
        self.delete_selection();
        let room = match self.max_len {
            Some(max) => max.saturating_sub(self.chars.len()),
            None => usize::MAX,
        };
        if room == 0 {
            return 0;
        }
        let accepted: Vec<char> = text
            .chars()
            .filter(|ch| edit_type.accepts(*ch))
            .take(room)
            .collect();
        let inserted = accepted.len();
        self.chars.splice(self.caret..self.caret, accepted);
        self.caret += inserted;
        self.anchor = None;
        inserted
    }

    /// Backspace: xoá vùng chọn, nếu không thì xoá ký tự trước caret.
    pub fn backspace(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
        if self.caret == 0 {
            return false;
        }
        self.chars.remove(self.caret - 1);
        self.caret -= 1;
        true
    }

    /// Delete: xoá vùng chọn, nếu không thì xoá ký tự sau caret.
    pub fn delete_forward(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
        if self.caret >= self.chars.len() {
            return false;
        }
        self.chars.remove(self.caret);
        true
    }

    /// Cắt vùng chọn ra khỏi nội dung (dùng cho Ctrl+X).
    pub fn cut_selection(&mut self) -> String {
        let selected = self.selected_text();
        if !selected.is_empty() {
            self.delete_selection();
        }
        selected
    }

    /// Di chuyển caret sang trái; `select` = giữ Shift.
    pub fn move_left(&mut self, select: bool) {
        if !select {
            if let Some((start, _)) = self.selection() {
                self.caret = start;
                self.anchor = None;
                return;
            }
        }
        let next = self.caret.saturating_sub(1);
        self.set_caret(next, select);
    }

    /// Di chuyển caret sang phải; `select` = giữ Shift.
    pub fn move_right(&mut self, select: bool) {
        if !select {
            if let Some((_, end)) = self.selection() {
                self.caret = end;
                self.anchor = None;
                return;
            }
        }
        let next = (self.caret + 1).min(self.chars.len());
        self.set_caret(next, select);
    }

    /// Về đầu dòng.
    pub fn home(&mut self, select: bool) {
        self.set_caret(0, select);
    }

    /// Về cuối dòng.
    pub fn end(&mut self, select: bool) {
        let end = self.chars.len();
        self.set_caret(end, select);
    }

    /// Chuỗi hiển thị của `count` ký tự đầu.
    fn shown_prefix(&self, count: usize) -> String {
        let count = count.min(self.chars.len());
        if self.password {
            self.chars[..count].iter().map(|_| PASSWORD_MASK).collect()
        } else {
            self.chars[..count].iter().collect()
        }
    }

    /// Toạ độ X (px) của caret theo hàm đo `advance`.
    pub fn caret_x(&self, advance: impl Fn(&str) -> i32) -> i32 {
        advance(&self.shown_prefix(self.caret))
    }

    /// Vị trí char index gần nhất với toạ độ X (dùng cho click).
    pub fn index_at_x(&self, x: i32, advance: impl Fn(&str) -> i32) -> usize {
        let mut best = 0usize;
        let mut best_distance = i32::MAX;
        for index in 0..=self.chars.len() {
            let distance = (advance(&self.shown_prefix(index)) - x).abs();
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        best
    }
}

/// Kết quả xử lý một sự kiện của ô nhập.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditResult {
    /// Hành động cho tầng trên.
    pub actions: Vec<UiAction>,
    /// `true` nếu nội dung/caret đổi (cần vẽ lại).
    pub changed: bool,
    /// `true` nếu ô nhập vừa mất focus.
    pub blurred: bool,
}

/// Active IME preedit composition overlay placed at the caret.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPreeditOverlay {
    /// Active IME composition text.
    pub text: String,
    /// Absolute X coordinate where preedit begins.
    pub x: i32,
    /// Measured pixel width of `text`.
    pub width: i32,
    /// Font size.
    pub font: u16,
    /// RGBA color.
    pub color: [u8; 4],
}

/// Lớp phủ cần vẽ thêm cho ô nhập (caret + nền vùng chọn), toạ độ **tuyệt đối**.
#[derive(Debug, Clone, PartialEq)]
pub struct EditOverlay {
    /// Khung ô nhập.
    pub rect: RectI,
    /// Toạ độ X của caret (tuyệt đối).
    pub caret_x: i32,
    /// Caret đang hiện (theo chu kỳ nháy).
    pub caret_visible: bool,
    /// Vùng chọn `(x0, x1)` tuyệt đối.
    pub selection: Option<(i32, i32)>,
    /// Màu caret RGBA.
    pub caret_color: [u8; 4],
    /// Màu nền vùng chọn RGBA.
    pub selection_color: [u8; 4],
    /// Vùng cắt hiệu lực.
    pub scissor: RectI,
    /// Active IME preedit composition overlay, if any.
    pub preedit: Option<EditPreeditOverlay>,
}

/// Đọc thuộc tính `WndEdit` từ widget.
#[derive(Debug, Clone, PartialEq)]
pub struct EditSpec {
    /// Nội dung ban đầu (`$Text`).
    pub initial: Arc<str>,
    /// Cỡ font.
    pub font: u16,
    /// Màu chữ.
    pub color: [u8; 3],
    /// Màu viền.
    pub border: Option<[u8; 3]>,
    /// Màu nền khi focus (`FocusBKColor`).
    pub focus_background: Option<[u8; 3]>,
    /// Màu nền vùng chọn (`SelectedTextBkColor`).
    pub selection_background: Option<[u8; 3]>,
    /// `MaxLen`.
    pub max_len: Option<usize>,
    /// `Password=1`.
    pub password: bool,
    /// Loại lọc (`Type`).
    pub edit_type: EditType,
    /// Căn ngang.
    pub h_align: u8,
    /// Căn dọc.
    pub v_align: u8,
}

/// Đọc thuộc tính ô nhập từ widget; `None` nếu không phải `WndEdit`.
pub fn edit_spec(widget: &crate::tree::Widget) -> Option<EditSpec> {
    if !matches!(widget.class, crate::layout::WndClass::WndEdit) {
        return None;
    }
    let edit_type = EditType::from_prop(widget.props.get_i32("Type"));
    Some(EditSpec {
        initial: Arc::from(widget.props.get_text("$Text").as_deref().unwrap_or("")),
        font: widget
            .props
            .get_i32("Font")
            .map(|value| value.clamp(1, 200) as u16)
            .unwrap_or(12),
        color: widget.props.get_color("Color").unwrap_or([255, 255, 255]),
        border: widget.props.get_color("BorderColor"),
        focus_background: widget.props.get_color("FocusBKColor"),
        selection_background: widget.props.get_color("SelectedTextBkColor"),
        max_len: widget
            .props
            .get_i32("MaxLen")
            .filter(|value| *value > 0)
            .map(|value| value as usize),
        password: widget.props.get_bool("Password").unwrap_or(false),
        edit_type,
        h_align: widget
            .props
            .get_i32("HAlign")
            .map(|value| value.clamp(0, 2) as u8)
            .unwrap_or(0),
        v_align: widget
            .props
            .get_i32("VAlign")
            .map(|value| value.clamp(0, 2) as u8)
            .unwrap_or(0),
    })
}

/// Đo chữ để tính vị trí caret — cho phép test dùng thước đo giả.
pub trait TextMetrics {
    /// Bề rộng (px) của chuỗi với cỡ font.
    fn advance(&self, text: &str, font: u16) -> i32;
}

/// Thước đo giả: mỗi ký tự rộng cố định — dùng trong test.
#[derive(Debug, Clone, Copy)]
pub struct FixedMetrics {
    /// Bề rộng mỗi ký tự.
    pub per_char: i32,
}

impl TextMetrics for FixedMetrics {
    fn advance(&self, text: &str, _font: u16) -> i32 {
        text.chars().count() as i32 * self.per_char
    }
}

/// Bộ điều khiển ô nhập: focus, gõ, chọn, clipboard, caret nháy.
#[derive(Debug)]
pub struct EditInteraction {
    focused: Option<WidgetId>,
    state: EditText,
    spec: Option<EditSpec>,
    blink: CaretBlink,
    stored_values: HashMap<WidgetId, String>,
    preedit: Option<(String, Option<(usize, usize)>)>,
}

impl Default for EditInteraction {
    fn default() -> Self {
        Self::new()
    }
}

impl EditInteraction {
    /// Tạo bộ điều khiển rỗng.
    pub fn new() -> Self {
        Self {
            focused: None,
            state: EditText::default(),
            spec: None,
            blink: CaretBlink::default(),
            stored_values: HashMap::new(),
            preedit: None,
        }
    }

    /// Returns `true` if a non-empty IME preedit composition string is active.
    pub fn has_active_preedit(&self) -> bool {
        self.preedit.as_ref().is_some_and(|(t, _)| !t.is_empty())
    }

    /// Returns the active non-empty IME preedit text, if any.
    pub fn preedit_text(&self) -> Option<&str> {
        self.preedit
            .as_ref()
            .filter(|(t, _)| !t.is_empty())
            .map(|(t, _)| t.as_str())
    }

    /// Widget đang focus.
    pub fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Máy trạng thái nội dung (đọc).
    pub fn state(&self) -> &EditText {
        &self.state
    }

    /// Máy trạng thái nội dung (ghi) — dùng cho test và thao tác của tầng trên.
    pub fn state_mut(&mut self) -> &mut EditText {
        &mut self.state
    }

    /// Caret có hiện không.
    pub fn caret_visible(&self, now_ms: u32) -> bool {
        self.focused.is_some() && self.blink.visible(now_ms)
    }

    /// Returns the unmasked text value for `id`.
    pub fn value(&self, tree: &UiTree, id: WidgetId) -> String {
        if self.focused == Some(id) {
            return self.state.text();
        }
        if let Some(stored) = self.stored_values.get(&id) {
            return stored.clone();
        }
        tree.widget(id)
            .and_then(edit_spec)
            .map(|spec| spec.initial.to_string())
            .unwrap_or_default()
    }

    /// Clears stored, active, and displayed text for `id`.
    pub fn clear_widget(&mut self, tree: &mut UiTree, id: WidgetId) {
        self.stored_values.remove(&id);
        if self.focused == Some(id) {
            self.state.set_text("");
            self.preedit = None;
        }
        if let Some(widget) = tree.widget_mut(id) {
            widget
                .props
                .insert("$Text", crate::layout::RawValue::text(""));
        }
    }

    /// Sets stored, active (if focused), and displayed text for `id`.
    pub fn set_text(&mut self, tree: &mut UiTree, id: WidgetId, text: &str) {
        let Some(spec) = tree.widget(id).and_then(edit_spec) else {
            return;
        };
        let edit = EditText::new(text, spec.max_len, spec.password);
        if self.focused == Some(id) {
            self.state = edit;
            self.preedit = None;
            self.sync_props(tree, id);
        } else {
            self.stored_values.insert(id, edit.text());
            if let Some(widget) = tree.widget_mut(id) {
                widget
                    .props
                    .insert("$Text", crate::layout::RawValue::text(edit.display()));
            }
        }
    }

    /// Focus vào một ô nhập (nạp nội dung hiện có trong cây).
    pub fn focus(&mut self, tree: &mut UiTree, id: WidgetId, now_ms: u32) -> bool {
        let Some(widget) = tree.widget(id) else {
            return false;
        };
        let Some(spec) = edit_spec(widget) else {
            return false;
        };
        let initial = self
            .stored_values
            .get(&id)
            .map(String::as_str)
            .unwrap_or(&spec.initial);
        self.state = EditText::new(initial, spec.max_len, spec.password);
        self.focused = Some(id);
        self.spec = Some(spec);
        self.preedit = None;
        self.blink.reset(now_ms);
        tree.set_focus(Some(id));
        true
    }

    /// Bỏ focus (commit nội dung).
    pub fn blur(&mut self, tree: &mut UiTree) -> Option<UiAction> {
        let id = self.focused.take()?;
        self.preedit = None;
        self.sync_props(tree, id);
        tree.set_focus(None);
        Some(UiAction::TextCommitted {
            widget: id,
            text: self.state.text(),
        })
    }

    /// Ghi nội dung hiện tại trở lại `$Text` để tầng vẽ hiển thị.
    fn sync_props(&mut self, tree: &mut UiTree, id: WidgetId) {
        self.stored_values.insert(id, self.state.text());
        if let Some(widget) = tree.widget_mut(id) {
            widget
                .props
                .insert("$Text", crate::layout::RawValue::text(self.state.display()));
        }
    }

    /// Xử lý một sự kiện.
    pub fn handle(
        &mut self,
        tree: &mut UiTree,
        event: &UiEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        clipboard: &mut dyn ClipboardSink,
    ) -> EditResult {
        let mut result = EditResult::default();

        match event {
            UiEvent::MouseDown { pos, button } => {
                if *button != jx2_app::input::MouseButton::Left {
                    return result;
                }
                let target = tree.hit_test_interactive(*pos).filter(|id| {
                    tree.widget(*id)
                        .map(|widget| edit_spec(widget).is_some())
                        .unwrap_or(false)
                });

                match target {
                    Some(id) => {
                        if self.focused != Some(id) {
                            if self.focused.is_some() {
                                if let Some(action) = self.blur(tree) {
                                    result.actions.push(action);
                                }
                            }
                            self.focus(tree, id, now_ms);
                            result.changed = true;
                        }
                        if let (Some(spec), Some(rect)) = (
                            self.spec.clone(),
                            tree.widget(id).map(|widget| widget.absolute),
                        ) {
                            let local_x = pos.x - rect.x;
                            let index = self
                                .state
                                .index_at_x(local_x, |text| metrics.advance(text, spec.font));
                            self.state.set_caret(index, false);
                            self.blink.reset(now_ms);
                            result.changed = true;
                        }
                    }
                    None => {
                        if self.focused.is_some() {
                            if let Some(action) = self.blur(tree) {
                                result.actions.push(action);
                            }
                            result.blurred = true;
                            result.changed = true;
                        }
                    }
                }
            }
            UiEvent::TextInput(text) => {
                if self.focused.is_none() {
                    return result;
                }
                if self.preedit.take().is_some() {
                    result.changed = true;
                    self.blink.reset(now_ms);
                }
                let edit_type = self
                    .spec
                    .as_ref()
                    .map(|spec| spec.edit_type)
                    .unwrap_or(EditType::Any);
                if self.state.insert_str(text, edit_type) > 0 {
                    result.changed = true;
                    self.blink.reset(now_ms);
                    if let Some(id) = self.focused {
                        self.sync_props(tree, id);
                    }
                }
            }
            UiEvent::ImePreedit { text, cursor } => {
                if self.focused.is_none() {
                    return result;
                }
                if text.is_empty() {
                    if self.preedit.take().is_some() {
                        result.changed = true;
                        self.blink.reset(now_ms);
                    }
                } else {
                    self.preedit = Some((text.clone(), *cursor));
                    self.blink.reset(now_ms);
                    result.changed = true;
                }
            }
            UiEvent::Key {
                code,
                pressed,
                modifiers,
                ..
            } => {
                if !*pressed || self.focused.is_none() {
                    return result;
                }
                self.handle_key(tree, *code, *modifiers, now_ms, clipboard, &mut result);
            }
            UiEvent::FocusLost => {
                if let Some(action) = self.blur(tree) {
                    result.actions.push(action);
                    result.blurred = true;
                    result.changed = true;
                }
            }
            _ => {}
        }

        result
    }
    #[allow(clippy::too_many_arguments)]
    fn handle_key(
        &mut self,
        tree: &mut UiTree,
        code: KeyCode,
        modifiers: Modifiers,
        now_ms: u32,
        clipboard: &mut dyn ClipboardSink,
        result: &mut EditResult,
    ) {
        let shift = modifiers.shift;
        let ctrl = modifiers.control;

        match code {
            KeyCode::Backspace => result.changed = self.state.backspace(),
            KeyCode::Delete => result.changed = self.state.delete_forward(),
            KeyCode::ArrowLeft => {
                self.state.move_left(shift);
                result.changed = true;
            }
            KeyCode::ArrowRight => {
                self.state.move_right(shift);
                result.changed = true;
            }
            KeyCode::Home => {
                self.state.home(shift);
                result.changed = true;
            }
            KeyCode::End => {
                self.state.end(shift);
                result.changed = true;
            }
            KeyCode::KeyA if ctrl => {
                self.state.select_all();
                result.changed = true;
            }
            KeyCode::KeyC if ctrl => {
                // `Password=1` ⇒ không cho copy ra ngoài.
                if !self.state.is_password() {
                    let selected = self.state.selected_text();
                    if !selected.is_empty() {
                        clipboard.set(&selected);
                    }
                }
            }
            KeyCode::KeyX if ctrl => {
                if !self.state.is_password() {
                    let cut = self.state.cut_selection();
                    if !cut.is_empty() {
                        clipboard.set(&cut);
                        result.changed = true;
                    }
                }
            }
            KeyCode::KeyV if ctrl => {
                if let Some(text) = clipboard.get() {
                    let edit_type = self
                        .spec
                        .as_ref()
                        .map(|spec| spec.edit_type)
                        .unwrap_or(EditType::Any);
                    if self.state.insert_str(&text, edit_type) > 0 {
                        result.changed = true;
                    }
                }
            }
            KeyCode::Escape => {
                if self.has_active_preedit() {
                    self.preedit = None;
                    result.changed = true;
                    self.blink.reset(now_ms);
                    return;
                }
                if let Some(action) = self.blur(tree) {
                    result.actions.push(action);
                }
                result.blurred = true;
                result.changed = true;
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if self.has_active_preedit() {
                    self.blink.reset(now_ms);
                    return;
                }
                if let Some(id) = self.focused {
                    let text = self.state.text();
                    self.sync_props(tree, id);
                    result
                        .actions
                        .push(UiAction::TextCommitted { widget: id, text });
                }
                self.blink.reset(now_ms);
            }
            KeyCode::Tab => {
                if let Some(action) = self.blur(tree) {
                    result.actions.push(action);
                }
                result.blurred = true;
                result.changed = true;
            }
            _ => {}
        }

        if result.changed {
            self.blink.reset(now_ms);
            if let Some(id) = self.focused {
                self.sync_props(tree, id);
            }
        }
    }

    /// Tính lớp phủ để vẽ cho ô đang focus (nếu có).
    pub fn overlay(
        &self,
        tree: &UiTree,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> Option<EditOverlay> {
        let id = self.focused?;
        let widget = tree.widget(id)?;
        let spec = self.spec.as_ref()?;
        let rect = widget.absolute;
        let font = spec.font;

        let x_of = |index: usize| -> i32 {
            let prefix: String = if self.state.password {
                self.state.chars[..index.min(self.state.chars.len())]
                    .iter()
                    .map(|_| PASSWORD_MASK)
                    .collect()
            } else {
                self.state.chars[..index.min(self.state.chars.len())]
                    .iter()
                    .collect()
            };
            rect.x + metrics.advance(&prefix, font)
        };

        let mut selection = self
            .state
            .selection()
            .map(|(start, end)| (x_of(start), x_of(end)));
        let selection_color = spec.selection_background.unwrap_or([40, 60, 120]);
        let base_caret_x = x_of(self.state.caret);
        let mut caret_x = base_caret_x;
        let preedit =
            self.preedit
                .as_ref()
                .filter(|(t, _)| !t.is_empty())
                .map(|(raw_text, cursor)| {
                    let display_text = if spec.password {
                        mask_str(raw_text)
                    } else {
                        raw_text.clone()
                    };
                    let preedit_x_at = |clamped_byte: usize| -> i32 {
                        let prefix = &raw_text[..clamped_byte];
                        let advance = if spec.password {
                            metrics.advance(&mask_str(prefix), font)
                        } else {
                            metrics.advance(prefix, font)
                        };
                        base_caret_x + advance
                    };
                    if let Some((start, end)) = *cursor {
                        let start = floor_char_boundary(raw_text, start);
                        let end = floor_char_boundary(raw_text, end);
                        caret_x = preedit_x_at(end);
                        let (lo, hi) = if start <= end {
                            (start, end)
                        } else {
                            (end, start)
                        };
                        if hi > lo {
                            selection = Some((preedit_x_at(lo), preedit_x_at(hi)));
                        }
                    }
                    let width = metrics.advance(&display_text, font);
                    EditPreeditOverlay {
                        text: display_text,
                        x: base_caret_x,
                        width,
                        font,
                        color: [spec.color[0], spec.color[1], spec.color[2], 255],
                    }
                });

        Some(EditOverlay {
            rect,
            caret_x,
            caret_visible: self.blink.visible(now_ms),
            selection,
            caret_color: [255, 255, 255, 255],
            selection_color: [
                selection_color[0],
                selection_color[1],
                selection_color[2],
                160,
            ],
            scissor: widget.clip,
            preedit,
        })
    }
}

fn mask_str(text: &str) -> String {
    text.chars().map(|_| PASSWORD_MASK).collect()
}

fn floor_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str) -> EditText {
        EditText::new(text, None, false)
    }

    #[test]
    fn insert_and_caret() {
        let mut edit = state("");
        edit.insert_str("abc", EditType::Any);
        assert_eq!(edit.text(), "abc");
        assert_eq!(edit.caret(), 3);
        edit.set_caret(1, false);
        edit.insert_str("X", EditType::Any);
        assert_eq!(edit.text(), "aXbc");
        assert_eq!(edit.caret(), 2);
    }

    #[test]
    fn max_len_counts_chars_not_bytes() {
        let mut edit = EditText::new("", Some(6), false);
        assert_eq!(edit.insert_str("Nguyễn Hoàng", EditType::Any), 6);
        assert_eq!(edit.text(), "Nguyễn");
        assert_eq!(edit.len(), 6);
        assert_eq!(edit.insert_str("x", EditType::Any), 0, "đã đầy");
    }

    #[test]
    fn backspace_and_delete_at_boundaries() {
        let mut edit = state("ab");
        edit.set_caret(0, false);
        assert!(!edit.backspace(), "đầu chuỗi không xoá được");
        assert!(edit.delete_forward());
        assert_eq!(edit.text(), "b");

        edit.set_caret(1, false);
        assert!(edit.backspace());
        assert_eq!(edit.text(), "");
        assert!(!edit.delete_forward(), "rỗng thì không xoá");
    }

    #[test]
    fn selection_and_replacement() {
        let mut edit = state("abcdef");
        edit.set_caret(1, false);
        edit.set_caret(4, true);
        assert_eq!(edit.selection(), Some((1, 4)));
        assert_eq!(edit.selected_text(), "bcd");
        edit.insert_str("Z", EditType::Any);
        assert_eq!(edit.text(), "aZef");
        assert_eq!(edit.caret(), 2);
        assert!(edit.selection().is_none());
    }

    #[test]
    fn reversed_selection_does_not_panic() {
        let mut edit = state("abc");
        edit.set_caret(3, false);
        edit.set_caret(0, true);
        assert_eq!(edit.selection(), Some((0, 3)));
        assert!(edit.backspace());
        assert_eq!(edit.text(), "");
    }

    #[test]
    fn shift_arrows_extend_selection() {
        let mut edit = state("abc");
        edit.move_left(true);
        assert_eq!(edit.selection(), Some((2, 3)));
        edit.move_right(true);
        assert!(edit.selection().is_none(), "về lại anchor thì bỏ chọn");
    }

    #[test]
    fn password_display_masks() {
        let edit = EditText::new("mật khẩu", None, true);
        assert_eq!(edit.display().chars().count(), 8);
        assert!(edit.display().chars().all(|ch| ch == PASSWORD_MASK));
        assert_eq!(edit.text(), "mật khẩu");
    }

    #[test]
    fn number_filter_rejects_letters() {
        let mut edit = state("");
        assert_eq!(edit.insert_str("a1b2", EditType::Number), 2);
        assert_eq!(edit.text(), "12");
    }

    #[test]
    fn caret_blink_toggles_every_period() {
        let mut blink = CaretBlink::new(500);
        blink.reset(0);
        assert!(blink.visible(0));
        assert!(blink.visible(499));
        assert!(!blink.visible(500));
        assert!(!blink.visible(999));
        assert!(blink.visible(1000));
        blink.reset(700);
        assert!(blink.visible(700));
        assert!(blink.visible(1100));
        assert!(!blink.visible(1200));
    }

    #[test]
    fn caret_x_and_index_at_x() {
        let metrics = FixedMetrics { per_char: 7 };
        let mut edit = state("abc");
        edit.set_caret(2, false);
        assert_eq!(edit.caret_x(|text| metrics.advance(text, 12)), 14);
        assert_eq!(edit.index_at_x(13, |text| metrics.advance(text, 12)), 2);
        assert_eq!(edit.index_at_x(0, |text| metrics.advance(text, 12)), 0);
        assert_eq!(edit.index_at_x(999, |text| metrics.advance(text, 12)), 3);
    }

    #[test]
    fn edit_type_mapping() {
        assert_eq!(EditType::from_prop(None), EditType::Any);
        assert_eq!(EditType::from_prop(Some(0)), EditType::Any);
        assert_eq!(EditType::from_prop(Some(1)), EditType::Number);
        assert_eq!(EditType::from_prop(Some(2)), EditType::Unknown(2));
        assert_eq!(EditType::from_prop(Some(99)), EditType::Unknown(99));
        assert!(EditType::Unknown(2).accepts('a'));
    }
}
